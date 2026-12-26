//! Texto con formato en las celdas de texto, a la manera de Markdown pero sencillo:
//! **negrita**, *cursiva* (o _cursiva_), `código`, fórmulas entre `$…$` escritas como en una
//! celda de cálculo (`$x^2 + 1$`, `$sqrt(2)/2$`), listas con «- », «* » o «1. » (con sangría,
//! una lista dentro de otra) y, en una línea sola, `$$…$$` para una fórmula centrada.
//!
//! Cada línea del texto es una línea (como se escribe; no se juntan como en Markdown) y una
//! línea en blanco separa párrafos. `\*`, `\_`, `\$` y `` \` `` escriben el signo tal cual. Un
//! asterisco o un guion bajo entre letras o números (`2*3*4`, `x_1`) no es cursiva, y un `$`
//! seguido de un espacio (`5$ y 3$`) no abre una fórmula.

use std::ops::Range;

/// Un trozo de una línea.
#[derive(Clone, Debug, PartialEq)]
pub enum Span {
    Text { text: String, bold: bool, italic: bool },
    /// `código`: se escribe tal cual, con letra de máquina.
    Code(String),
    /// Fórmula (lo que había entre los `$`).
    Math(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum LineKind {
    Plain,
    /// Línea en blanco (separa párrafos).
    Blank,
    /// Elemento de una lista con viñeta; el número es el nivel (0, 1, 2…).
    Bullet(u8),
    /// Elemento numerado: el nivel y el número como se escribió («1.», «2)»).
    Numbered(u8, String),
    /// Fórmula sola en su línea, centrada (`$$…$$`).
    Display,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub kind: LineKind,
    pub spans: Vec<Span>,
}

/// Cómo se ve cada trozo del texto mientras se escribe (para colorearlo en el editor).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// Los signos del formato (`**`, `$`, «- »…): se ven más claros.
    Marker,
    Text { bold: bool, italic: bool },
    Code,
    Math,
}

const SPECIAL: &str = "*_$`\\";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Code,
    Math,
    Marker,
}

/// Un trozo de una línea: qué es y dónde está (en caracteres del texto entero).
#[derive(Clone, Copy)]
struct Piece {
    kind: Kind,
    bold: bool,
    italic: bool,
    range: (usize, usize),
}

struct Analyzed {
    kind: LineKind,
    pieces: Vec<Piece>,
}

/// ¿Puede abrir aquí un `*` o un `_` de `m` signos? (no entre letras y con algo detrás)
fn can_open(c: &[char], i: usize, m: usize, from: usize, to: usize) -> bool {
    let after = (i + m < to).then(|| c[i + m]);
    let before = (i > from).then(|| c[i - 1]);
    after.is_some_and(|a| !a.is_whitespace() && a != c[i]) && before.is_none_or(|b| !b.is_alphanumeric())
}

/// Dónde se cierra lo que abre `m` signos `ch` (buscando desde `from`, antes de `to`).
/// Con `word`, el cierre no puede ir pegado a una letra o un número.
fn find_closer(c: &[char], from: usize, to: usize, ch: char, m: usize, word: bool) -> Option<usize> {
    let mut j = from;
    while j + m <= to {
        if c[j] == '\\' {
            j += 2;
            continue;
        }
        if (0..m).all(|k| c[j + k] == ch) {
            let longer = j + m < to && c[j + m] == ch;
            if m == 1 && longer {
                // «**» dentro de una cursiva: se salta entero.
                j += 2;
                continue;
            }
            let before_ok = j > from && !c[j - 1].is_whitespace();
            let after = (j + m < to).then(|| c[j + m]);
            let after_ok = !word || after.is_none_or(|a| !a.is_alphanumeric());
            if before_ok && after_ok && !longer {
                return Some(j);
            }
        }
        j += 1;
    }
    None
}

/// Parte `c[from..to]` en trozos (texto, código, fórmulas y los signos del formato).
fn scan(c: &[char], from: usize, to: usize, bold: bool, italic: bool, out: &mut Vec<Piece>) {
    let mut i = from;
    let mut text_start = from;
    let flush = |out: &mut Vec<Piece>, a: usize, b: usize| {
        if a < b {
            out.push(Piece { kind: Kind::Text, bold, italic, range: (a, b) });
        }
    };
    let marker = |a: usize, b: usize| Piece { kind: Kind::Marker, bold, italic, range: (a, b) };
    while i < to {
        let ch = c[i];
        if ch == '\\' && i + 1 < to && SPECIAL.contains(c[i + 1]) {
            i += 2;
            continue;
        }
        if ch == '`' {
            if let Some(j) = (i + 1..to).find(|&j| c[j] == '`').filter(|&j| j > i + 1) {
                flush(out, text_start, i);
                out.push(marker(i, i + 1));
                out.push(Piece { kind: Kind::Code, bold, italic, range: (i + 1, j) });
                out.push(marker(j, j + 1));
                i = j + 1;
                text_start = i;
                continue;
            }
        }
        if ch == '$' {
            let m = if i + 1 < to && c[i + 1] == '$' { 2 } else { 1 };
            if i + m < to && !c[i + m].is_whitespace() {
                if let Some(j) = find_closer(c, i + m, to, '$', m, false) {
                    flush(out, text_start, i);
                    out.push(marker(i, i + m));
                    out.push(Piece { kind: Kind::Math, bold, italic, range: (i + m, j) });
                    out.push(marker(j, j + m));
                    i = j + m;
                    text_start = i;
                    continue;
                }
            }
        }
        if ch == '*' && i + 1 < to && c[i + 1] == '*' && can_open(c, i, 2, from, to) {
            if let Some(j) = find_closer(c, i + 2, to, '*', 2, true) {
                flush(out, text_start, i);
                out.push(marker(i, i + 2));
                scan(c, i + 2, j, true, italic, out);
                out.push(marker(j, j + 2));
                i = j + 2;
                text_start = i;
                continue;
            }
        }
        if (ch == '*' || ch == '_') && can_open(c, i, 1, from, to) {
            if let Some(j) = find_closer(c, i + 1, to, ch, 1, true) {
                flush(out, text_start, i);
                out.push(marker(i, i + 1));
                scan(c, i + 1, j, bold, true, out);
                out.push(marker(j, j + 1));
                i = j + 1;
                text_start = i;
                continue;
            }
        }
        i += 1;
    }
    flush(out, text_start, to);
}

/// Analiza el texto línea a línea (posiciones en caracteres del texto entero).
fn analyze(text: &str) -> Vec<Analyzed> {
    let c: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start <= c.len() {
        let end = (start..c.len()).find(|&k| c[k] == '\n').unwrap_or(c.len());
        out.push(analyze_line(&c, start, end));
        start = end + 1;
    }
    out
}

fn analyze_line(c: &[char], start: usize, end: usize) -> Analyzed {
    let line: String = c[start..end].iter().collect();
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Analyzed { kind: LineKind::Blank, pieces: Vec::new() };
    }
    // Sangría: dos espacios (o un tabulador) por nivel.
    let indent_chars = c[start..end].iter().take_while(|ch| **ch == ' ' || **ch == '\t').count();
    let indent: usize = c[start..start + indent_chars].iter().map(|ch| if *ch == '\t' { 4 } else { 1 }).sum();
    let level = (indent / 2).min(4) as u8;
    let body = start + indent_chars;
    let rest: String = c[body..end].iter().collect();
    let mut pieces = Vec::new();
    // Fórmula sola, centrada: $$…$$
    if rest.trim_end().len() > 4 && rest.starts_with("$$") && rest.trim_end().ends_with("$$") {
        let last = body + rest.trim_end().chars().count();
        if !c[body + 2..last - 2].contains(&'$') {
            pieces.push(Piece { kind: Kind::Marker, bold: false, italic: false, range: (body, body + 2) });
            pieces.push(Piece { kind: Kind::Math, bold: false, italic: false, range: (body + 2, last - 2) });
            pieces.push(Piece { kind: Kind::Marker, bold: false, italic: false, range: (last - 2, last) });
            return Analyzed { kind: LineKind::Display, pieces };
        }
    }
    // Viñetas: «- », «* », «• »
    let first = c[body];
    if matches!(first, '-' | '*' | '•') && body + 1 < end && c[body + 1] == ' ' {
        pieces.push(Piece { kind: Kind::Marker, bold: false, italic: false, range: (body, body + 2) });
        scan(c, body + 2, end, false, false, &mut pieces);
        return Analyzed { kind: LineKind::Bullet(level), pieces };
    }
    // Numeradas: «1. », «2) »
    let digits = c[body..end].iter().take_while(|ch| ch.is_ascii_digit()).count();
    if (1..=3).contains(&digits) && body + digits + 1 < end && matches!(c[body + digits], '.' | ')') && c[body + digits + 1] == ' ' {
        let number: String = c[body..body + digits + 1].iter().collect();
        pieces.push(Piece { kind: Kind::Marker, bold: false, italic: false, range: (body, body + digits + 2) });
        scan(c, body + digits + 2, end, false, false, &mut pieces);
        return Analyzed { kind: LineKind::Numbered(level, number), pieces };
    }
    scan(c, start, end, false, false, &mut pieces);
    Analyzed { kind: LineKind::Plain, pieces }
}

/// Quita las barras que escapan un signo (`\*` → `*`).
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(ch) = it.next() {
        if ch == '\\' {
            if let Some(&n) = it.peek() {
                if SPECIAL.contains(n) {
                    out.push(n);
                    it.next();
                    continue;
                }
            }
        }
        out.push(ch);
    }
    out
}

/// Las líneas del texto con sus trozos ya con formato.
pub fn parse(text: &str) -> Vec<Line> {
    let c: Vec<char> = text.chars().collect();
    let piece_text = |p: &Piece| -> String { c[p.range.0..p.range.1].iter().collect() };
    analyze(text)
        .into_iter()
        .map(|a| {
            let mut spans: Vec<Span> = Vec::new();
            for p in &a.pieces {
                match p.kind {
                    Kind::Marker => {}
                    Kind::Code => spans.push(Span::Code(piece_text(p))),
                    Kind::Math => spans.push(Span::Math(piece_text(p).trim().to_string())),
                    Kind::Text => {
                        let t = unescape(&piece_text(p));
                        // Lo seguido con el mismo estilo va junto.
                        if let Some(Span::Text { text, bold, italic }) = spans.last_mut() {
                            if *bold == p.bold && *italic == p.italic {
                                text.push_str(&t);
                                continue;
                            }
                        }
                        spans.push(Span::Text { text: t, bold: p.bold, italic: p.italic });
                    }
                }
            }
            Line { kind: a.kind, spans }
        })
        .collect()
}

/// ¿Tiene el texto algo de formato? (si no, se ve igual escrito que pintado)
pub fn has_format(text: &str) -> bool {
    analyze(text).iter().any(|a| !matches!(a.kind, LineKind::Plain | LineKind::Blank) || a.pieces.iter().any(|p| p.kind != Kind::Text || p.bold || p.italic))
}

/// Cómo colorear el texto mientras se escribe: trozos en bytes con su aspecto (lo que no
/// sale es texto normal).
pub fn marks(text: &str) -> Vec<(Range<usize>, Mark)> {
    // De posición en caracteres a posición en bytes.
    let mut bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    bytes.push(text.len());
    let mut out = Vec::new();
    for a in analyze(text) {
        for p in a.pieces {
            let mark = match p.kind {
                Kind::Marker => Mark::Marker,
                Kind::Code => Mark::Code,
                Kind::Math => Mark::Math,
                Kind::Text if p.bold || p.italic => Mark::Text { bold: p.bold, italic: p.italic },
                Kind::Text => continue,
            };
            out.push((bytes[p.range.0]..bytes[p.range.1], mark));
        }
    }
    out
}

/// El texto en LaTeX: negrita, cursiva, listas (itemize y enumerate) y fórmulas.
pub fn to_latex(text: &str) -> String {
    let esc = crate::notebook::escape_latex;
    let span = |s: &Span| -> String {
        match s {
            Span::Text { text, bold, italic } => {
                let t = esc(text);
                match (bold, italic) {
                    (true, true) => format!("\\textbf{{\\emph{{{t}}}}}"),
                    (true, false) => format!("\\textbf{{{t}}}"),
                    (false, true) => format!("\\emph{{{t}}}"),
                    _ => t,
                }
            }
            Span::Code(c) => format!("\\texttt{{{}}}", esc(c)),
            Span::Math(m) => match crate::parse::parse_expr(m) {
                Ok(e) => format!("${}$", crate::text::latex(&e)),
                Err(_) => format!("\\texttt{{{}}}", esc(m)),
            },
        }
    };
    let mut out = String::new();
    // Listas abiertas: (nivel, numerada)
    let mut open: Vec<(u8, bool)> = Vec::new();
    let close_to = |open: &mut Vec<(u8, bool)>, out: &mut String, level: Option<(u8, bool)>| {
        while let Some(&(l, numbered)) = open.last() {
            let keep = level.is_some_and(|(lv, n)| l < lv || (l == lv && n == numbered));
            if keep {
                break;
            }
            open.pop();
            out.push_str(if numbered { "\\end{enumerate}\n" } else { "\\end{itemize}\n" });
        }
    };
    // Las líneas de texto seguidas se separan con un salto de línea de LaTeX.
    let mut prev_plain = false;
    for line in parse(text) {
        let body: String = line.spans.iter().map(span).collect();
        if prev_plain && line.kind != LineKind::Plain {
            out.push('\n');
        }
        match &line.kind {
            LineKind::Bullet(l) | LineKind::Numbered(l, _) => {
                let numbered = matches!(line.kind, LineKind::Numbered(..));
                close_to(&mut open, &mut out, Some((*l, numbered)));
                if open.last().is_none_or(|&(ol, _)| ol < *l) {
                    open.push((*l, numbered));
                    out.push_str(if numbered { "\\begin{enumerate}\n" } else { "\\begin{itemize}\n" });
                }
                out.push_str(&format!("  \\item {body}\n"));
            }
            LineKind::Blank => {
                close_to(&mut open, &mut out, None);
                out.push('\n');
            }
            LineKind::Display => {
                close_to(&mut open, &mut out, None);
                let inner = body.trim_matches('$');
                out.push_str(&format!("\\[ {inner} \\]\n"));
            }
            LineKind::Plain => {
                close_to(&mut open, &mut out, None);
                if prev_plain {
                    out.push_str("\\\\\n");
                }
                out.push_str(&body);
            }
        }
        prev_plain = line.kind == LineKind::Plain;
    }
    close_to(&mut open, &mut out, None);
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Span {
        Span::Text { text: s.into(), bold: false, italic: false }
    }

    #[test]
    fn negrita_cursiva_codigo_y_formulas() {
        let l = &parse("La **derivada** de *f* es $3x^2$ y se escribe `diff(f, x)`.")[0];
        assert_eq!(l.kind, LineKind::Plain);
        assert_eq!(
            l.spans,
            vec![
                t("La "),
                Span::Text { text: "derivada".into(), bold: true, italic: false },
                t(" de "),
                Span::Text { text: "f".into(), bold: false, italic: true },
                t(" es "),
                Span::Math("3x^2".into()),
                t(" y se escribe "),
                Span::Code("diff(f, x)".into()),
                t("."),
            ]
        );
        // Cursiva dentro de negrita y _cursiva_.
        let l = &parse("**muy *importante***, _otra_")[0];
        assert_eq!(l.spans[0], Span::Text { text: "muy ".into(), bold: true, italic: false });
        assert_eq!(l.spans[1], Span::Text { text: "importante".into(), bold: true, italic: true });
        assert_eq!(l.spans[3], Span::Text { text: "otra".into(), bold: false, italic: true });
    }

    #[test]
    fn lo_que_no_es_formato_se_queda_como_esta() {
        for s in ["2*3*4 = 24", "x_1 y x_2", "cuesta 5$ y 3$", "a * b", "un * suelto", "**sin cerrar", "$ x $", "f(x)=x^2"] {
            let l = &parse(s)[0];
            assert_eq!(l.spans, vec![t(s)], "{s}");
            assert!(!has_format(s), "{s}");
        }
        assert_eq!(parse(r"\*no\* es cursiva y \$5")[0].spans, vec![t("*no* es cursiva y $5")]);
    }

    #[test]
    fn listas_y_formulas_centradas() {
        let lines = parse("Pasos:\n- uno\n  - dentro\n2. dos\n\n$$integrate(f(x), x, a, b)$$");
        assert_eq!(lines[0].kind, LineKind::Plain);
        assert_eq!(lines[1], Line { kind: LineKind::Bullet(0), spans: vec![t("uno")] });
        assert_eq!(lines[2], Line { kind: LineKind::Bullet(1), spans: vec![t("dentro")] });
        assert_eq!(lines[3], Line { kind: LineKind::Numbered(0, "2.".into()), spans: vec![t("dos")] });
        assert_eq!(lines[4].kind, LineKind::Blank);
        assert_eq!(lines[5], Line { kind: LineKind::Display, spans: vec![Span::Math("integrate(f(x), x, a, b)".into())] });
        assert!(has_format("- uno"));
    }

    #[test]
    fn marcas_para_el_editor() {
        let s = "Ñu **sí** $x$";
        let m = marks(s);
        let piece = |r: &Range<usize>| &s[r.clone()];
        let got: Vec<(&str, Mark)> = m.iter().map(|(r, k)| (piece(r), *k)).collect();
        assert_eq!(got, vec![("**", Mark::Marker), ("sí", Mark::Text { bold: true, italic: false }), ("**", Mark::Marker), ("$", Mark::Marker), ("x", Mark::Math), ("$", Mark::Marker)]);
        let m = marks("a\n- b");
        assert_eq!(m, vec![(2..4, Mark::Marker)]);
    }

    /// Miles de textos al azar con los signos del formato y letras con tilde: nunca falla, y
    /// los trozos para colorear el editor están dentro del texto, en orden y sin cortar letras.
    #[test]
    fn textos_al_azar() {
        let alphabet: Vec<char> = "*_$`\\- 1.)\n\tñéá x^2(+)".chars().collect();
        let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..20_000 {
            let n = (next() % 40) as usize;
            let s: String = (0..n).map(|_| alphabet[(next() % alphabet.len() as u64) as usize]).collect();
            let _ = parse(&s);
            let _ = to_latex(&s);
            let _ = has_format(&s);
            let mut last = 0;
            for (r, _) in marks(&s) {
                assert!(r.start >= last && r.start <= r.end && r.end <= s.len(), "{s:?}: {r:?}");
                assert!(s.is_char_boundary(r.start) && s.is_char_boundary(r.end), "{s:?}: {r:?}");
                last = r.end;
            }
        }
    }

    #[test]
    fn a_latex() {
        let l = to_latex("Hola **mundo** y $x^2$\n- uno\n- dos\n\nFin & más");
        assert!(l.contains("\\textbf{mundo}"), "{l}");
        assert!(l.contains("^{2}$\n\\begin{itemize}"), "{l}");
        assert_eq!(to_latex("una\ndos"), "una\\\\\ndos");
        assert!(l.contains("\\begin{itemize}\n  \\item uno\n  \\item dos\n\\end{itemize}"), "{l}");
        assert!(l.contains("Fin \\& más"), "{l}");
    }
}
