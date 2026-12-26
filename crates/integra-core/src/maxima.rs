//! Compatibilidad con Maxima y sus cuadernos:
//! - leer `.wxmx` (un zip con `content.xml`), además de `.wxm` y `.mac` (en `notebook`);
//! - escribir `.wxm` y `.wxmx` para abrirlos fuera de Integra, traduciendo lo que en Integra
//!   se escribe de forma más cómoda (`pi` → `%pi`, `2x` → `2*x`, `sen` → `sin`,
//!   `plot(f, x, a, b)` → `wxplot2d(f, [x, a, b])`…).

use std::io::Read;

use crate::eval::command_alias;
use crate::expr::Expr;
use crate::notebook::{Cell, CellKind, Notebook};
use crate::num::{format_float, Num};
use crate::parse;
use crate::simplify::canonical_name;

// ---------------------------------------------------------------------------
// Leer .wxmx
// ---------------------------------------------------------------------------

fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize)
}

fn u32_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?]) as usize)
}

/// Saca un archivo de un zip (sin cifrar; guardado o comprimido con «deflate»).
pub fn zip_entry(zip: &[u8], wanted: &str) -> Result<Vec<u8>, String> {
    // Fin del directorio central: firma 0x06054b50, buscada desde el final.
    let start = zip.len().saturating_sub(22 + 65_535);
    let eocd = (start..zip.len().saturating_sub(21)).rev().find(|&i| zip[i..i + 4] == [0x50, 0x4b, 0x05, 0x06]).ok_or("el archivo no es un zip válido")?;
    let count = u16_at(zip, eocd + 10).ok_or("zip dañado")?;
    let mut p = u32_at(zip, eocd + 16).ok_or("zip dañado")?;
    for _ in 0..count {
        if zip.get(p..p + 4) != Some(&[0x50, 0x4b, 0x01, 0x02]) {
            return Err("zip dañado (directorio central)".into());
        }
        let method = u16_at(zip, p + 10).ok_or("zip dañado")?;
        let csize = u32_at(zip, p + 20).ok_or("zip dañado")?;
        let name_len = u16_at(zip, p + 28).ok_or("zip dañado")?;
        let extra_len = u16_at(zip, p + 30).ok_or("zip dañado")?;
        let comment_len = u16_at(zip, p + 32).ok_or("zip dañado")?;
        let local = u32_at(zip, p + 42).ok_or("zip dañado")?;
        let name = String::from_utf8_lossy(zip.get(p + 46..p + 46 + name_len).ok_or("zip dañado")?).to_string();
        if name == wanted {
            if zip.get(local..local + 4) != Some(&[0x50, 0x4b, 0x03, 0x04]) {
                return Err("zip dañado (cabecera local)".into());
            }
            let ln = u16_at(zip, local + 26).ok_or("zip dañado")?;
            let le = u16_at(zip, local + 28).ok_or("zip dañado")?;
            let data_start = local + 30 + ln + le;
            let data = zip.get(data_start..data_start + csize).ok_or("zip dañado (datos)")?;
            return match method {
                0 => Ok(data.to_vec()),
                8 => {
                    let mut out = Vec::new();
                    flate2::read::DeflateDecoder::new(data).read_to_end(&mut out).map_err(|e| format!("no se pudo descomprimir: {e}"))?;
                    Ok(out)
                }
                m => Err(format!("compresión {m} no admitida")),
            };
        }
        p += 46 + name_len + extra_len + comment_len;
    }
    Err(format!("el zip no tiene «{wanted}»"))
}

fn unescape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(end) = tail.find(';') else {
            out.push_str(tail);
            return out;
        };
        let ent = &tail[1..end];
        let ch = match ent {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Celdas del `content.xml` de un `.wxmx`, en orden (también las que estaban plegadas).
pub fn from_wxmx_xml(xml: &str) -> Notebook {
    let mut cells = Vec::new();
    let mut pos = 0;
    while let Some(i) = xml[pos..].find("<cell") {
        let at = pos + i;
        let tag_end = match xml[at..].find('>') {
            Some(e) => at + e,
            None => break,
        };
        let tag = &xml[at..tag_end];
        let kind_word = tag.split("type=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("");
        pos = tag_end + 1;
        let kind = match kind_word {
            "code" => Some(CellKind::Math),
            "text" => Some(CellKind::Text),
            "title" => Some(CellKind::Title),
            "section" => Some(CellKind::Section),
            "subsection" | "subsubsection" | "heading5" | "heading6" => Some(CellKind::Subsection),
            "image" => Some(CellKind::Text),
            _ => None,
        };
        let Some(kind) = kind else { continue };
        // Primer editor de la celda (antes de la siguiente celda).
        let next_cell = xml[pos..].find("<cell").map(|k| pos + k).unwrap_or(xml.len());
        let Some(e0) = xml[pos..next_cell].find("<editor") else { continue };
        let e0 = pos + e0;
        let Some(e1) = xml[e0..].find("</editor>") else { continue };
        let e1 = e0 + e1;
        let body = &xml[e0..e1];
        let mut lines = Vec::new();
        let mut q = 0;
        while let Some(a) = body[q..].find("<line>") {
            let a = q + a + 6;
            let Some(b) = body[a..].find("</line>") else { break };
            lines.push(unescape_xml(&body[a..a + b]));
            q = a + b + 7;
        }
        if lines.is_empty() {
            // <line/> vacías o editor sin líneas
            if body.contains("<line/>") {
                lines.push(String::new());
            }
        }
        let mut text = lines.join("\n").replace('\u{a0}', " ");
        if kind_word == "image" {
            let name = xml[e1..next_cell].split("<image").nth(1).and_then(|r| r.split('>').nth(1)).and_then(|r| r.split('<').next()).unwrap_or("").trim().to_string();
            text = format!("[Imagen del cuaderno original{}{}]", if name.is_empty() { "" } else { ": " }, name);
        }
        // Un título plegado lleva lo que oculta dentro de <fold> (que no esté vacío).
        let after = &xml[e1..next_cell];
        let folded = kind.is_heading() && after.contains("<fold") && !after.contains("</fold");
        pos = e1;
        cells.push(Cell { kind, input: text.trim_end().to_string(), folded });
    }
    if cells.is_empty() {
        cells.push(Cell::math(""));
    }
    Notebook { version: 1, cells, graphs: Default::default() }
}

pub fn from_wxmx(bytes: &[u8]) -> Result<Notebook, String> {
    let xml = zip_entry(bytes, "content.xml")?;
    Ok(from_wxmx_xml(&String::from_utf8_lossy(&xml)))
}

// ---------------------------------------------------------------------------
// Sintaxis de Maxima
// ---------------------------------------------------------------------------

/// Una expresión tal como la escribe la persona, en sintaxis de Maxima (sin simplificar).
pub fn to_maxima(e: &Expr) -> String {
    mx(e, 0)
}

thread_local! {
    /// Nombres tal como se escribieron (`plot`, `pi`) y no los de Maxima (`wxplot2d`, `%pi`).
    static OWN_NAMES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// La expresión como la escribió la persona, para enseñarla en el programa: el cuerpo de una
/// función en el panel de variables, por ejemplo.
pub fn as_written(e: &Expr) -> String {
    OWN_NAMES.with(|o| o.set(true));
    let s = mx(e, 0);
    OWN_NAMES.with(|o| o.set(false));
    s
}

fn own_names() -> bool {
    OWN_NAMES.with(|o| o.get())
}

fn prec(e: &Expr) -> u8 {
    match e {
        Expr::Fun(n, _) if n == "assign" || n == ":=" || n == "define" => 0,
        Expr::Fun(n, _) if n == "or" => 1,
        Expr::Fun(n, _) if n == "and" => 2,
        Expr::Fun(n, _) if n == "not" => 3,
        Expr::Rel(..) => 4,
        Expr::Add(_) => 5,
        Expr::Mul(_) => 6,
        Expr::Num(n) if n.is_negative() => 6,
        Expr::Num(Num::Rat(r)) if !r.is_integer() => 6,
        Expr::Pow(..) => 8,
        Expr::Fun(n, _) if n == "if" || n == "loop" || n == "for_in" => 0,
        _ => 10,
    }
}

fn wrap(e: &Expr, min: u8) -> String {
    let s = mx(e, 0);
    if prec(e) < min {
        format!("({s})")
    } else {
        s
    }
}

fn mx_name(s: &str) -> String {
    match s {
        _ if own_names() => s.into(),
        "pi" => "%pi".into(),
        "e" => "%e".into(),
        "i" => "%i".into(),
        "gamma_euler" => "%gamma".into(),
        "catalan" => "%catalan".into(),
        "phi" => "%phi".into(),
        other => other.into(),
    }
}

fn fun_name(n: &str) -> String {
    if own_names() {
        return n.into();
    }
    let c = command_alias(canonical_name(n));
    match c {
        "plot" => "wxplot2d".into(),
        "simplify" => "fullratsimp".into(),
        "find_root" => "find_root".into(),
        "log" => "log".into(),
        // Las integrales especiales tienen otro nombre en Maxima (al leer se traducen al revés).
        "Si" => "expintegral_si".into(),
        "Ci" => "expintegral_ci".into(),
        "Ei" => "expintegral_ei".into(),
        "li" => "expintegral_li".into(),
        other => other.into(),
    }
}

fn list(v: &[Expr]) -> String {
    v.iter().map(|x| mx(x, 0)).collect::<Vec<_>>().join(", ")
}

fn mx(e: &Expr, _ctx: u8) -> String {
    match e {
        Expr::Num(Num::Float(f)) => format_float(*f),
        Expr::Num(n) => n.to_string(),
        Expr::Sym(s) => mx_name(s),
        Expr::Str(s) => format!("\"{}\"", s.replace('"', "\\\"")),
        Expr::Bool(b) => (if *b { "true" } else { "false" }).into(),
        Expr::Add(v) => {
            let mut s = String::new();
            for (i, t) in v.iter().enumerate() {
                let neg = match t {
                    Expr::Mul(f) => f.first().is_some_and(|x| x.is_sym("§neg") || matches!(x, Expr::Num(n) if n.is_minus_one() && !n.is_float())) && f.len() == 2,
                    _ => false,
                };
                if let (Expr::Num(n), true) = (t, i > 0) {
                    if n.is_negative() {
                        s.push_str(&format!(" - {}", mx(&Expr::Num(n.neg()), 0)));
                        continue;
                    }
                }
                if neg {
                    if let Expr::Mul(f) = t {
                        s.push_str(if i == 0 { "-" } else { " - " });
                        s.push_str(&wrap(&f[1], 6));
                    }
                } else {
                    if i > 0 {
                        s.push_str(" + ");
                    }
                    s.push_str(&wrap(t, 5));
                }
            }
            s
        }
        Expr::Mul(f) => {
            if f.len() == 2 && matches!(&f[0], Expr::Num(n) if n.is_minus_one() && !n.is_float()) {
                return format!("-{}", wrap(&f[1], 6));
            }
            let mut s = String::new();
            for (i, x) in f.iter().enumerate() {
                if let Expr::Pow(b, n) = x {
                    if n.as_i64() == Some(-1) && i > 0 {
                        s.push('/');
                        s.push_str(&wrap(b, 9));
                        continue;
                    }
                }
                if i > 0 {
                    s.push('*');
                }
                s.push_str(&wrap(x, 6));
            }
            s
        }
        Expr::Pow(b, n) => {
            if n.as_i64() == Some(-1) {
                return format!("1/{}", wrap(b, 9));
            }
            format!("{}^{}", wrap(b, 9), wrap(n, 9))
        }
        Expr::Rel(r, a, b) => format!("{} {} {}", wrap(a, 5), r.ascii(), wrap(b, 5)),
        Expr::List(v) => format!("[{}]", list(v)),
        Expr::Matrix(rows) => format!("matrix({})", rows.iter().map(|r| format!("[{}]", list(r))).collect::<Vec<_>>().join(", ")),
        Expr::Plot(_) => "done".into(),
        Expr::Fun(name, a) => match (name.as_str(), a.len()) {
            ("assign", 2) => format!("{}: {}", mx(&a[0], 0), mx(&a[1], 0)),
            (":=", 2) => format!("{} := {}", mx(&a[0], 0), mx(&a[1], 0)),
            ("factorial", 1) => format!("{}!", wrap(&a[0], 10)),
            ("matpow", 2) => format!("{}^^{}", wrap(&a[0], 10), wrap(&a[1], 10)),
            ("quote", 1) => format!("'{}", mx(&a[0], 0)),
            ("§evnow", 1) => format!("''({})", mx(&a[0], 0)),
            ("index", _) if a.len() >= 2 => format!("{}[{}]", wrap(&a[0], 10), list(&a[1..])),
            ("progn", _) => format!("({})", list(a)),
            ("and", 2) | ("or", 2) => format!("{} {name} {}", wrap(&a[0], prec(e)), wrap(&a[1], prec(e) + 1)),
            ("not", 1) => format!("not {}", wrap(&a[0], 4)),
            ("if", 2) => format!("if {} then {}", mx(&a[0], 0), mx(&a[1], 0)),
            ("if", 3) => format!("if {} then {} else {}", mx(&a[0], 0), mx(&a[1], 0), mx(&a[2], 0)),
            ("ev", _) if !a.is_empty() => list(a),
            ("set", _) => format!("{{{}}}", list(a)),
            ("for_in", 3) => format!("for {} in {} do {}", mx(&a[0], 0), mx(&a[1], 0), mx(&a[2], 0)),
            ("loop", 6) => {
                let none = |x: &Expr| x.is_sym("§none");
                let mut s = String::new();
                if !none(&a[0]) {
                    s.push_str(&format!("for {}: {}", mx(&a[0], 0), mx(&a[1], 0)));
                    if !none(&a[2]) {
                        match &a[2] {
                            Expr::Fun(n, v) if n == "§next" => s.push_str(&format!(" next {}", mx(&v[0], 0))),
                            st => s.push_str(&format!(" step {}", mx(st, 0))),
                        }
                    }
                    if !none(&a[3]) {
                        s.push_str(&format!(" thru {}", mx(&a[3], 0)));
                    }
                    if !none(&a[4]) {
                        s.push_str(&format!(" while {}", mx(&a[4], 0)));
                    }
                } else if !none(&a[4]) {
                    s.push_str(&format!("while {}", mx(&a[4], 0)));
                }
                s.push_str(&format!(" do {}", mx(&a[5], 0)));
                s
            }
            _ if own_names() && matches!(name.as_str(), "plot" | "parametric" | "implicit") => format!("{name}({})", list(a)),
            ("plot", 4) if matches!(a[1], Expr::Sym(_)) => format!("wxplot2d({}, [{}, {}, {}])", mx(&a[0], 0), mx(&a[1], 0), mx(&a[2], 0), mx(&a[3], 0)),
            ("plot", 1) => format!("wxplot2d({}, [x, -10, 10])", mx(&a[0], 0)),
            ("parametric", 5) => format!("wxplot2d([parametric, {}, {}, [{}, {}, {}]])", mx(&a[0], 0), mx(&a[1], 0), mx(&a[2], 0), mx(&a[3], 0), mx(&a[4], 0)),
            ("implicit", 7) => format!("load(implicit_plot)$ wximplicit_plot({}, [{}, {}, {}], [{}, {}, {}])", list(&a[0..1]), mx(&a[1], 0), mx(&a[2], 0), mx(&a[3], 0), mx(&a[4], 0), mx(&a[5], 0), mx(&a[6], 0)),
            ("abs", 1) => format!("abs({})", mx(&a[0], 0)),
            _ => format!("{}({})", fun_name(name), list(a)),
        },
    }
}

/// Una celda de cálculo en sintaxis de Maxima (cada orden con su «;» o «$»). Si no se
/// puede leer, se deja tal cual.
pub fn cell_to_maxima(src: &str) -> String {
    match parse::parse(src) {
        Ok(stmts) => stmts.iter().map(|s| format!("{}{}", to_maxima(&s.expr), if s.show { ";" } else { "$" })).collect::<Vec<_>>().join("\n"),
        Err(_) => src.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Escribir .wxm y .wxmx
// ---------------------------------------------------------------------------

fn wxm_kind(k: CellKind) -> &'static str {
    match k {
        CellKind::Math => "input",
        CellKind::Text => "comment",
        CellKind::Title => "title",
        CellKind::Section => "section",
        CellKind::Subsection => "subsect",
    }
}

/// Copia del cuaderno con las celdas de cálculo en sintaxis de Maxima. `keep[i]` deja la
/// celda i tal cual (por ejemplo, si vino de un cuaderno de Maxima y no se ha tocado).
pub fn convert_cells(nb: &Notebook, keep: &[bool]) -> Notebook {
    let cells = nb
        .cells
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if c.kind == CellKind::Math && !keep.get(i).copied().unwrap_or(false) {
                Cell { input: cell_to_maxima(&c.input), ..c.clone() }
            } else {
                c.clone()
            }
        })
        .collect();
    Notebook { version: nb.version, cells, graphs: Default::default() }
}

/// Recorre las celdas para guardarlas: `one(celda, plegadas)` escribe cada celda que no
/// está vacía y, si es un título plegado, `plegadas` son las celdas que oculta (que van
/// dentro de él en los `.wxmx` y `.wxm`). Lo plegado sin nada escrito no se pliega.
fn walk_folds(cells: &[Cell], one: &mut dyn FnMut(&Cell, Option<&[Cell]>)) {
    let kinds: Vec<CellKind> = cells.iter().map(|c| c.kind).collect();
    let mut i = 0;
    while i < cells.len() {
        let c = &cells[i];
        if c.input.trim().is_empty() {
            i += 1;
            continue;
        }
        let end = crate::notebook::section_end(&kinds, i);
        let inside = &cells[i + 1..end];
        if c.folded && c.kind.is_heading() && inside.iter().any(|d| !d.input.trim().is_empty()) {
            one(c, Some(inside));
            i = end;
        } else {
            one(c, None);
            i += 1;
        }
    }
}

fn wxm_cells(cells: &[Cell], s: &mut String) {
    walk_folds(cells, &mut |c, folded| {
        let k = wxm_kind(c.kind);
        if c.kind == CellKind::Math {
            s.push_str(&format!("\n/* [wxMaxima: input   start ] */\n{}\n/* [wxMaxima: input   end   ] */\n", c.input));
        } else {
            let text = c.input.replace("*/", "* /");
            s.push_str(&format!("\n/* [wxMaxima: {k} start ]\n{text}\n   [wxMaxima: {k} end   ] */\n"));
        }
        if let Some(inside) = folded {
            s.push_str("\n/* [wxMaxima: fold    start ] */\n");
            wxm_cells(inside, s);
            s.push_str("\n/* [wxMaxima: fold    end   ] */\n");
        }
    });
}

/// `.wxm` con las celdas tal cual (pásalas antes por `convert_cells`).
pub fn to_wxm(nb: &Notebook) -> String {
    let mut s = String::from("/* [wxMaxima batch file version 1] [ DO NOT EDIT BY HAND! ]*/\n/* [ Created with Integra ] */\n");
    wxm_cells(&nb.cells, &mut s);
    s.push_str("\n/* Old versions of Maxima abort on loading files that end in a comment. */\n\"Created with Integra\"$\n");
    s
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn wxmx_cells(cells: &[Cell], s: &mut String) {
    walk_folds(cells, &mut |c, folded| {
        let lines: String = c.input.lines().map(|l| format!("<line>{}</line>\n", escape_xml(l))).collect();
        match c.kind {
            CellKind::Math => s.push_str(&format!("\n<cell type=\"code\">\n<input>\n<editor type=\"input\">\n{lines}</editor>\n</input>\n</cell>\n")),
            k => {
                let t = match k {
                    CellKind::Title => "title",
                    CellKind::Section => "section",
                    CellKind::Subsection => "subsection",
                    _ => "text",
                };
                s.push_str(&format!("\n<cell type=\"{t}\">\n<editor type=\"{t}\">\n{lines}</editor>\n"));
                // Lo plegado va dentro del título, en <fold>, como pide el formato.
                if let Some(inside) = folded {
                    s.push_str("<fold>");
                    wxmx_cells(inside, s);
                    s.push_str("</fold>\n");
                }
                s.push_str("\n</cell>\n");
            }
        }
    });
}

pub fn to_wxmx_xml(nb: &Notebook) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\n<!--   Created using Integra   -->\n\n<wxMaximaDocument version=\"1.5\" zoom=\"100\">\n");
    wxmx_cells(&nb.cells, &mut s);
    s.push_str("\n</wxMaximaDocument>");
    s
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Zip sin comprimir («stored»), que vale igual que uno comprimido.
pub fn make_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let crc = crc32(data);
        let offset = out.len() as u32;
        let header = |sig: u32, central: bool| -> Vec<u8> {
            let mut h = Vec::new();
            h.extend(sig.to_le_bytes());
            if central {
                h.extend(20u16.to_le_bytes()); // versión que lo creó
            }
            h.extend(20u16.to_le_bytes()); // versión necesaria
            h.extend(0x0800u16.to_le_bytes()); // nombres en UTF-8
            h.extend(0u16.to_le_bytes()); // sin comprimir
            h.extend(0u16.to_le_bytes()); // hora
            h.extend(0x21u16.to_le_bytes()); // fecha (1980-01-01)
            h.extend(crc.to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes()); // extra
            if central {
                h.extend(0u16.to_le_bytes()); // comentario
                h.extend(0u16.to_le_bytes()); // disco
                h.extend(0u16.to_le_bytes()); // atributos internos
                h.extend(0u32.to_le_bytes()); // atributos externos
                h.extend(offset.to_le_bytes());
            }
            h.extend(name.as_bytes());
            h
        };
        out.extend(header(0x0403_4b50, false));
        out.extend(data);
        central.extend(header(0x0201_4b50, true));
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend(central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend(cd_size.to_le_bytes());
    out.extend(cd_offset.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// `.wxmx` con las celdas tal cual (pásalas antes por `convert_cells`).
pub fn to_wxmx(nb: &Notebook) -> Vec<u8> {
    make_zip(&[
        ("mimetype", b"text/x-wxmathml".to_vec()),
        ("format.txt", b"\nThis file contains a Maxima notebook in the .wxmx format.\nIt was written by Integra.\n".to_vec()),
        ("content.xml", to_wxmx_xml(nb).into_bytes()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sintaxis_de_maxima_al_exportar() {
        assert_eq!(cell_to_maxima("2x + pi"), "2*x + %pi;");
        assert_eq!(cell_to_maxima("a: sen(x)$"), "a: sin(x)$");
        assert_eq!(cell_to_maxima("f(x) := x^2 - 1"), "f(x) := x^2 - 1;");
        assert_eq!(cell_to_maxima("plot(sin(x), x, -pi, pi)"), "wxplot2d(sin(x), [x, -%pi, %pi]);");
        assert_eq!(cell_to_maxima("derivar(x^3, x)"), "diff(x^3, x);");
        let back = cell_to_maxima("block([s: 0], for k: 1 thru 10 do s: s + k, s)");
        assert_eq!(back, "block([s: 0], for k: 1 thru 10 do s: s + k, s);");
        // Lo exportado se vuelve a leer igual.
        for src in ["x/(2*y) - 1", "if a > 0 then 1 else -1", "float(%), numer", "(x + 1)^2/3"] {
            let once = cell_to_maxima(src);
            assert_eq!(cell_to_maxima(&once), once, "{src}");
        }
    }

    #[test]
    fn wxmx_de_ida_y_vuelta() {
        let nb = Notebook {
            version: 1,
            graphs: Default::default(),
            cells: vec![
                Cell::new(CellKind::Title, "Práctica 3 <interpolación> & splines"),
                Cell::new(CellKind::Text, "Dos líneas\nde texto"),
                Cell::math("puntos: [[1, 2], [3, 4]]$\nlagrange(puntos);"),
            ],
        };
        let zip = to_wxmx(&nb);
        let back = from_wxmx(&zip).unwrap();
        assert_eq!(back.cells, nb.cells);
        // El .wxm se vuelve a leer con las mismas celdas.
        let wxm = crate::notebook::from_wxm(&to_wxm(&nb));
        assert_eq!(wxm.cells, nb.cells);
    }

    #[test]
    fn secciones_plegadas_en_wxmx_y_wxm() {
        use CellKind::*;
        let nb = Notebook {
            version: 1,
            graphs: Default::default(),
            cells: vec![
                Cell::new(Title, "Práctica"),
                Cell::folded(Section, "Uno"),
                Cell::math("a: 1;"),
                Cell::folded(Subsection, "Uno.a"),
                Cell::new(Text, "dentro de las dos"),
                Cell::new(Section, "Dos"),
                Cell::math("a + 1;"),
                // Plegada, pero sin nada debajo: se guarda sin plegar.
                Cell::folded(Section, "Tres"),
            ],
        };
        let xml = to_wxmx_xml(&nb);
        // La subsección va dentro del <fold> de la sección y lleva el suyo.
        let uno = xml.find("<line>Uno</line>").unwrap();
        let dos = xml.find("<line>Dos</line>").unwrap();
        assert_eq!(xml[uno..dos].matches("<fold>").count(), 2);
        assert_eq!(xml[uno..dos].matches("</fold>").count(), 2);
        assert_eq!(xml.matches("<fold>").count(), 2);
        let mut expected = nb.cells.clone();
        expected[7].folded = false;
        assert_eq!(from_wxmx(&to_wxmx(&nb)).unwrap().cells, expected);
        let wxm = to_wxm(&nb);
        assert_eq!(wxm.matches("fold    start").count(), 2);
        assert_eq!(crate::notebook::from_wxm(&wxm).cells, expected);
        // Un <fold> vacío no pliega.
        let empty = "<cell type=\"section\">\n<editor type=\"section\">\n<line>S</line>\n</editor>\n<fold></fold>\n</cell>\n<cell type=\"code\">\n<input>\n<editor type=\"input\">\n<line>x;</line>\n</editor>\n</input>\n</cell>";
        assert_eq!(from_wxmx_xml(empty).cells, vec![Cell::new(Section, "S"), Cell::math("x;")]);
    }
}
