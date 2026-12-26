//! Escritor de PDF hecho a mano (el mismo de Voltio, ampliado): varias páginas, las fuentes
//! estándar que trae cualquier lector (Helvetica, Helvetica-Bold, Symbol, Courier y, para
//! las fórmulas, Times-Roman y Times-Italic) e imágenes y contenidos comprimidos con Flate.
//! No usa ninguna biblioteca de PDF.

// Es la misma pieza que en Voltio: algunas funciones (girar, recuadro de figuras) no se usan aquí.
#![allow(dead_code)]
//!
//! La API trabaja en puntos (1/72 de pulgada) con el origen arriba a la izquierda y la y
//! hacia abajo, como en la pantalla; el cambio a las coordenadas del PDF se hace aquí.
//! [`draw_shapes`] pasa a la página, como dibujo vectorial, las figuras que pinta egui.

use std::io::Write;

use eframe::egui::{epaint, pos2, vec2, Color32, FontFamily, Pos2, Rect, Shape, Vec2};
use flate2::write::ZlibEncoder;
use flate2::Compression;

/// Logotipo de SifG22 para fondo claro y para fondo oscuro.
const BRAND_LIGHT: &[u8] = include_bytes!("../assets/sifg22_claro.png");
const BRAND_DARK: &[u8] = include_bytes!("../assets/sifg22_oscuro.png");

pub fn brand_png(dark: bool) -> &'static [u8] {
    if dark {
        BRAND_DARK
    } else {
        BRAND_LIGHT
    }
}

/// Imagen RGB con transparencia opcional.
pub struct Picture {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
    alpha: Option<Vec<u8>>,
}

impl Picture {
    pub fn from_rgba(w: usize, h: usize, rgba: &[u8]) -> Option<Picture> {
        if w == 0 || h == 0 || rgba.len() < w * h * 4 {
            return None;
        }
        let mut rgb = Vec::with_capacity(w * h * 3);
        let mut alpha = Vec::with_capacity(w * h);
        for p in rgba[..w * h * 4].as_chunks::<4>().0 {
            rgb.extend_from_slice(&p[..3]);
            alpha.push(p[3]);
        }
        let opaque = alpha.iter().all(|a| *a == 255);
        Some(Picture {
            w,
            h,
            rgb,
            alpha: (!opaque).then_some(alpha),
        })
    }

    /// Lee un PNG y lo reduce si pasa de `max_h` píxeles de alto.
    pub fn from_png(bytes: &[u8], max_h: u32) -> Option<Picture> {
        let img = image::load_from_memory(bytes).ok()?;
        let img = if img.height() > max_h {
            img.resize(max_h.saturating_mul(8), max_h, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let rgba = img.to_rgba8();
        Picture::from_rgba(rgba.width() as usize, rgba.height() as usize, rgba.as_raw())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    Regular,
    Bold,
    Symbol,
    Mono,
    /// Times-Roman (fórmulas)
    Serif,
    /// Times-Italic (variables de las fórmulas)
    SerifItalic,
    /// Helvetica-Oblique (cursiva del texto con formato)
    Italic,
    /// Helvetica-BoldOblique
    BoldItalic,
}

impl Font {
    fn resource(self) -> &'static str {
        match self {
            Font::Regular => "F1",
            Font::Bold => "F2",
            Font::Symbol => "F3",
            Font::Mono => "F4",
            Font::Serif => "F5",
            Font::SerifItalic => "F6",
            Font::Italic => "F7",
            Font::BoldItalic => "F8",
        }
    }
}

// ---------------------------------------------------------------------------
// Texto: codificación WinAnsi, letras de Symbol y anchos de las fuentes estándar
// ---------------------------------------------------------------------------

/// Anchos de Helvetica (milésimas del cuerpo) de los caracteres 32 a 126.
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, // espacio … /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, // 0 … ?
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, // @ … O
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, // P … _
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, // ` … o
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, // p … ~
];

/// Anchos de Helvetica-Bold de los caracteres 32 a 126.
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, //
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, //
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, //
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, //
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, //
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, //
];

/// Byte WinAnsi de un carácter, si lo tiene.
fn winansi(ch: char) -> Option<u8> {
    Some(match ch {
        ' '..='~' => ch as u8,
        '\u{A0}'..='\u{FF}' => ch as u32 as u8,
        '€' => 0x80,
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '™' => 0x99,
        '−' => b'-',
        '∙' | '⋅' => 0xB7,
        '\t' => b' ',
        _ => return None,
    })
}

/// Código en la fuente Symbol de los signos que no están en WinAnsi.
fn symbol(ch: char) -> Option<u8> {
    Some(match ch {
        '≥' => 0xB3,
        '≤' => 0xA3,
        '≠' => 0xB9,
        '≈' => 0xBB,
        '∞' => 0xA5,
        '→' => 0xAE,
        '←' => 0xAC,
        '↑' => 0xAD,
        '↓' => 0xAF,
        '↔' => 0xAB,
        '⊕' => 0xC5,
        '⊗' => 0xC4,
        '∧' => 0xD9,
        '∨' => 0xDA,
        '√' => 0xD6,
        '∈' => 0xCE,
        '∫' => 0xF2,
        '∂' => 0xB6,
        '±' => 0xB1,
        '×' => 0xB4,
        '·' => 0xD7,
        '−' => b'-',
        '…' => 0xBC,
        'ρ' => b'r',
        'η' => b'h',
        'ξ' => b'x',
        'ζ' => b'z',
        'κ' => b'k',
        'ν' => b'n',
        'χ' => b'c',
        'ψ' => b'y',
        'Γ' => b'G',
        'Λ' => b'L',
        'Π' => b'P',
        'Θ' => b'Q',
        'Ψ' => b'Y',
        'α' => b'a',
        'β' => b'b',
        'γ' => b'g',
        'δ' => b'd',
        'ε' => b'e',
        'θ' => b'q',
        'λ' => b'l',
        'μ' => b'm',
        'π' => b'p',
        'σ' => b's',
        'τ' => b't',
        'φ' => b'f',
        'ω' => b'w',
        'Δ' => b'D',
        'Σ' => b'S',
        'Φ' => b'F',
        'Ω' => b'W',
        _ => return None,
    })
}

/// Ancho (milésimas del cuerpo) del byte `b` en la fuente indicada.
fn glyph_width(font: Font, b: u8) -> u16 {
    // Times: anchos aproximados (el texto se estira a la medida de la pantalla de todos modos).
    if matches!(font, Font::Serif | Font::SerifItalic) {
        return (glyph_width(Font::Regular, b) as f32 * 0.9) as u16;
    }
    // Las cursivas tienen los mismos anchos que su letra derecha.
    let bold = matches!(font, Font::Bold | Font::BoldItalic);
    match font {
        Font::Mono => 600,
        Font::Symbol => match b {
            0xB3 | 0xA3 | 0xB9 | 0xBB | 0xD6 | b'b' | b'l' | b'p' => 549,
            0xAE | 0xAC => 987,
            0xAD | 0xAF | 0xD9 | 0xDA | b's' => 603,
            0xAB => 1042,
            0xC5 | 0xC4 | b'W' => 768,
            0xA5 => 713,
            b'a' => 631,
            b'g' => 411,
            b'd' => 494,
            b'e' | b't' => 439,
            b'q' | b'f' => 521,
            b'm' => 576,
            b'w' => 686,
            b'D' => 612,
            b'S' => 592,
            b'F' => 763,
            _ => 600,
        },
        Font::Regular | Font::Bold | Font::Serif | Font::SerifItalic | Font::Italic | Font::BoldItalic => match b {
            32..=126 => {
                let t = if bold { &HELV_BOLD } else { &HELV };
                t[(b - 32) as usize]
            }
            0x80 | 0x96 => 556,
            0x85 | 0x97 | 0x99 => 1000,
            0x91 | 0x92 => {
                if bold {
                    278
                } else {
                    222
                }
            }
            0x93 | 0x94 => {
                if bold {
                    500
                } else {
                    333
                }
            }
            0x95 => 350,
            0xA0 | 0xB7 => 278,
            0xA1 | 0xA8 | 0xAD | 0xAF | 0xB2..=0xB4 | 0xB8 | 0xB9 => 333,
            0xA2..=0xA5 | 0xA7 | 0xAB | 0xBB => 556,
            0xA6 => {
                if bold {
                    280
                } else {
                    260
                }
            }
            0xA9 | 0xAE => 737,
            0xAA => 370,
            0xBA => 365,
            0xAC | 0xB1 | 0xD7 | 0xF7 => 584,
            0xB0 => 400,
            0xB5 => {
                if bold {
                    611
                } else {
                    556
                }
            }
            0xB6 => {
                if bold {
                    556
                } else {
                    537
                }
            }
            0xBC..=0xBE => 834,
            0xBF | 0xDF => 611,
            0xC0..=0xC5 => {
                if bold {
                    722
                } else {
                    667
                }
            }
            0xC6 => 1000,
            0xC7 | 0xD0 | 0xD1 | 0xD9..=0xDC => 722,
            0xC8..=0xCB | 0xDD | 0xDE => 667,
            0xCC..=0xCF | 0xEC..=0xEF => 278,
            0xD2..=0xD6 | 0xD8 => 778,
            0xE0..=0xE5 | 0xE8..=0xEB => 556,
            0xE6 => 889,
            0xE7 | 0xFD | 0xFF => {
                if bold {
                    556
                } else {
                    500
                }
            }
            0xF0..=0xF6 | 0xF9..=0xFC | 0xFE => {
                if bold {
                    611
                } else {
                    556
                }
            }
            0xF8 => 611,
            _ => 556,
        },
    }
}

/// Parte un texto en tramos de una sola fuente: lo que no está en WinAnsi se toma de
/// Symbol si lo tiene, y si no se sustituye por «?».
fn runs(font: Font, s: &str) -> Vec<(Font, Vec<u8>)> {
    let mut out: Vec<(Font, Vec<u8>)> = Vec::new();
    for ch in s.chars() {
        if ch == '\n' || ch == '\r' {
            continue;
        }
        let (f, b) = match (winansi(ch), symbol(ch)) {
            (Some(b), _) => (font, b),
            (None, Some(b)) => (Font::Symbol, b),
            (None, None) => (font, b'?'),
        };
        match out.last_mut() {
            Some((last, bytes)) if *last == f => bytes.push(b),
            _ => out.push((f, vec![b])),
        }
    }
    out
}

/// Ancho en puntos de un texto escrito con `font` a `size` puntos.
pub fn text_width(font: Font, size: f32, s: &str) -> f32 {
    let units: u32 = runs(font, s)
        .iter()
        .flat_map(|(f, bytes)| bytes.iter().map(move |b| glyph_width(*f, *b) as u32))
        .sum();
    units as f32 * size / 1000.0
}

/// Recorta un texto para que quepa en `width` puntos, terminándolo en «…».
pub fn ellipsize(font: Font, size: f32, s: &str, width: f32) -> String {
    if text_width(font, size, s) <= width {
        return s.to_string();
    }
    // Una sola pasada (la vista previa del diálogo lo llama en cada fotograma).
    let room = width - text_width(font, size, "…");
    if room < 0.0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0.0;
    let mut buf = [0u8; 4];
    for ch in s.chars() {
        let w = text_width(font, size, ch.encode_utf8(&mut buf));
        if used + w > room {
            break;
        }
        used += w;
        out.push(ch);
    }
    format!("{}…", out.trim_end())
}

/// Reparte un texto en líneas de como mucho `width` puntos (respeta los saltos de línea).
pub fn wrap(font: Font, size: f32, s: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_width(font, size, &candidate) <= width || line.is_empty() {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
            // Una palabra más larga que la línea se corta con «…».
            if text_width(font, size, &line) > width {
                line = ellipsize(font, size, &line, width);
            }
        }
        lines.push(line);
    }
    lines
}

/// Cadena PDF literal con los paréntesis y la barra escapados.
fn literal(out: &mut Vec<u8>, bytes: &[u8]) {
    out.push(b'(');
    for &b in bytes {
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.push(b')');
}

/// Cadena de texto del diccionario de información: UTF-16 con marca de orden, en hexadecimal.
fn info_text(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for unit in s.encode_utf16() {
        out.push_str(&format!("{unit:04X}"));
    }
    out.push('>');
    out
}

// ---------------------------------------------------------------------------
// Documento
// ---------------------------------------------------------------------------

/// Documento PDF en construcción. Cada página tiene el mismo tamaño.
pub struct Pdf {
    pub w: f32,
    pub h: f32,
    pages: Vec<Vec<u8>>,
    images: Vec<Picture>,
}

/// Datos del diccionario de información del documento.
#[derive(Default)]
pub struct Info {
    pub title: String,
    pub author: String,
    pub subject: String,
    /// Fecha de creación en el formato del PDF: `D:AAAAMMDDhhmmss`.
    pub date: String,
}

fn num(out: &mut Vec<u8>, v: f32) {
    let v = if v.is_finite() { v.clamp(-99_999.0, 99_999.0) } else { 0.0 };
    let s = format!("{v:.2}");
    // Siempre hay punto decimal: quitar los ceros del final no toca la parte entera.
    let s = s.trim_end_matches('0').trim_end_matches('.');
    out.extend_from_slice(if s == "-0" { b"0" } else { s.as_bytes() });
    out.push(b' ');
}

impl Pdf {
    pub fn new(w: f32, h: f32) -> Pdf {
        Pdf {
            w,
            h,
            pages: Vec::new(),
            images: Vec::new(),
        }
    }

    /// Registra una imagen; devuelve el número con el que se dibuja.
    pub fn add_image(&mut self, pic: Picture) -> usize {
        self.images.push(pic);
        self.images.len() - 1
    }

    /// Proporción ancho / alto de una imagen registrada.
    pub fn image_aspect(&self, n: usize) -> f32 {
        self.images.get(n).map_or(1.0, |p| p.w as f32 / p.h as f32)
    }

    pub fn new_page(&mut self) {
        // Uniones y extremos redondeados: los cables quedan como en pantalla.
        self.pages.push(b"1 j 1 J\n".to_vec());
    }

    fn out(&mut self) -> &mut Vec<u8> {
        if self.pages.is_empty() {
            self.new_page();
        }
        let last = self.pages.len() - 1;
        &mut self.pages[last]
    }

    /// Números seguidos de un operador.
    fn op(&mut self, nums: &[f32], op: &str) {
        let out = self.out();
        for v in nums {
            num(out, *v);
        }
        out.extend_from_slice(op.as_bytes());
        out.push(b'\n');
    }

    fn y(&self, y: f32) -> f32 {
        self.h - y
    }

    fn set_fill(&mut self, c: Color32) {
        self.op(&[c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0], "rg");
    }

    fn set_stroke(&mut self, width: f32, c: Color32) {
        self.op(&[c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0], "RG");
        self.op(&[width.max(0.1)], "w");
    }

    /// Prepara colores y devuelve el operador que pinta el trazado (o `None` si no hay nada que pintar).
    fn paint_op(&mut self, closed: bool, fill: Option<Color32>, stroke: Option<(f32, Color32)>) -> Option<&'static str> {
        if let Some(c) = fill {
            self.set_fill(c);
        }
        if let Some((w, c)) = stroke {
            self.set_stroke(w, c);
        }
        match (fill.is_some(), stroke.is_some()) {
            (true, true) => Some(if closed { "b" } else { "B" }),
            (true, false) => Some("f"),
            (false, true) => Some(if closed { "s" } else { "S" }),
            (false, false) => None,
        }
    }

    pub fn rect(&mut self, r: Rect, fill: Option<Color32>, stroke: Option<(f32, Color32)>) {
        if !r.is_finite() || r.width() < 0.0 || r.height() < 0.0 {
            return;
        }
        let Some(op) = self.paint_op(true, fill, stroke) else { return };
        let bottom = self.y(r.bottom());
        self.op(&[r.left(), bottom, r.width(), r.height()], "re");
        self.op(&[], op);
    }

    pub fn line(&mut self, a: Pos2, b: Pos2, width: f32, color: Color32) {
        self.path(&[a, b], false, None, Some((width, color)));
    }

    pub fn path(&mut self, pts: &[Pos2], closed: bool, fill: Option<Color32>, stroke: Option<(f32, Color32)>) {
        if pts.len() < 2 || pts.iter().any(|p| !p.is_finite()) {
            return;
        }
        // Un trazado abierto no se rellena (egui tampoco lo hace).
        let fill = fill.filter(|_| closed && pts.len() >= 3);
        let Some(op) = self.paint_op(closed, fill, stroke) else { return };
        let first_y = self.y(pts[0].y);
        self.op(&[pts[0].x, first_y], "m");
        for p in &pts[1..] {
            let y = self.y(p.y);
            self.op(&[p.x, y], "l");
        }
        self.op(&[], op);
    }

    /// Curva de Bézier cúbica.
    pub fn cubic(&mut self, p: [Pos2; 4], closed: bool, fill: Option<Color32>, stroke: Option<(f32, Color32)>) {
        if p.iter().any(|q| !q.is_finite()) {
            return;
        }
        let fill = fill.filter(|_| closed);
        let Some(op) = self.paint_op(closed, fill, stroke) else { return };
        let ys: Vec<f32> = p.iter().map(|q| self.y(q.y)).collect();
        self.op(&[p[0].x, ys[0]], "m");
        self.op(&[p[1].x, ys[1], p[2].x, ys[2], p[3].x, ys[3]], "c");
        self.op(&[], op);
    }

    /// Elipse (o círculo) con cuatro arcos de Bézier.
    pub fn ellipse(&mut self, c: Pos2, r: Vec2, fill: Option<Color32>, stroke: Option<(f32, Color32)>) {
        if !c.is_finite() || !r.is_finite() || r.x <= 0.0 || r.y <= 0.0 {
            return;
        }
        let Some(op) = self.paint_op(true, fill, stroke) else { return };
        const K: f32 = 0.552_284_8;
        let (x, y) = (c.x, self.y(c.y));
        let (kx, ky) = (r.x * K, r.y * K);
        self.op(&[x + r.x, y], "m");
        self.op(&[x + r.x, y + ky, x + kx, y + r.y, x, y + r.y], "c");
        self.op(&[x - kx, y + r.y, x - r.x, y + ky, x - r.x, y], "c");
        self.op(&[x - r.x, y - ky, x - kx, y - r.y, x, y - r.y], "c");
        self.op(&[x + kx, y - r.y, x + r.x, y - ky, x + r.x, y], "c");
        self.op(&[], op);
    }

    /// Rectángulo con las esquinas redondeadas.
    pub fn rounded(&mut self, r: Rect, radius: f32, fill: Option<Color32>, stroke: Option<(f32, Color32)>) {
        let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0);
        if rad.is_nan() || rad <= 0.2 {
            self.rect(r, fill, stroke);
            return;
        }
        if !r.is_finite() {
            return;
        }
        let Some(op) = self.paint_op(true, fill, stroke) else { return };
        const K: f32 = 0.552_284_8;
        let k = rad * (1.0 - K);
        let (l, rr) = (r.left(), r.right());
        let (t, b) = (self.y(r.top()), self.y(r.bottom()));
        self.op(&[l + rad, b], "m");
        self.op(&[rr - rad, b], "l");
        self.op(&[rr - k, b, rr, b + k, rr, b + rad], "c");
        self.op(&[rr, t - rad], "l");
        self.op(&[rr, t - k, rr - k, t, rr - rad, t], "c");
        self.op(&[l + rad, t], "l");
        self.op(&[l + k, t, l, t - k, l, t - rad], "c");
        self.op(&[l, b + rad], "l");
        self.op(&[l, b + k, l + k, b, l + rad, b], "c");
        self.op(&[], op);
    }

    pub fn image(&mut self, n: usize, r: Rect) {
        if n >= self.images.len() || !r.is_finite() {
            return;
        }
        let bottom = self.y(r.bottom());
        self.op(&[], "q");
        self.op(&[r.width(), 0.0, 0.0, r.height(), r.left(), bottom], "cm");
        let name = format!("/Im{} Do Q\n", n + 1);
        self.out().extend_from_slice(name.as_bytes());
    }

    /// Limita lo que se dibuje hasta el siguiente [`Pdf::restore`] al rectángulo `r`.
    pub fn clip(&mut self, r: Rect) {
        let bottom = self.y(r.bottom());
        self.op(&[], "q");
        self.op(&[r.left(), bottom, r.width().max(0.0), r.height().max(0.0)], "re W n");
    }

    pub fn restore(&mut self) {
        self.op(&[], "Q");
    }

    /// Dibuja lo que sigue (hasta `restore`) girado 90° en sentido antihorario dentro de
    /// `r`: lo que se dibuje en un marco de `r.height()` × `r.width()` con origen en (0, 0)
    /// queda en `r` con su lado de arriba contra el borde izquierdo (se lee girando la hoja
    /// a la derecha, como los planos apaisados en un documento vertical).
    pub fn rotate_into(&mut self, r: Rect) {
        let h = self.h;
        self.op(&[], "q");
        self.op(&[0.0, 1.0, -1.0, 0.0, r.left() + h, h - r.top() - r.height()], "cm");
    }

    /// Escribe un texto con la línea base en `at`. `stretch` es la escala horizontal (1 = normal).
    pub fn text_stretched(&mut self, font: Font, size: f32, at: Pos2, s: &str, color: Color32, stretch: f32) {
        let parts = runs(font, s);
        if parts.is_empty() || !at.is_finite() || size.is_nan() || size <= 0.0 {
            return;
        }
        let y = self.y(at.y);
        self.op(&[], "BT");
        self.set_fill(color);
        self.op(&[(stretch * 100.0).clamp(30.0, 300.0)], "Tz");
        self.op(&[1.0, 0.0, 0.0, 1.0, at.x, y], "Tm");
        for (f, bytes) in parts {
            let tf = format!("/{} ", f.resource());
            self.out().extend_from_slice(tf.as_bytes());
            self.op(&[size], "Tf");
            let out = self.out();
            literal(out, &bytes);
            out.extend_from_slice(b" Tj\n");
        }
        self.op(&[], "ET");
    }

    /// Escribe un texto. `align` = 0 lo apoya a la izquierda de `at`, 0,5 lo centra y 1 lo
    /// termina en `at`. Devuelve su ancho.
    pub fn text(&mut self, font: Font, size: f32, at: Pos2, s: &str, color: Color32, align: f32) -> f32 {
        let w = text_width(font, size, s);
        self.text_stretched(font, size, pos2(at.x - w * align, at.y), s, color, 1.0);
        w
    }

    /// El archivo PDF completo.
    pub fn finish(mut self, info: &Info) -> Vec<u8> {
        if self.pages.is_empty() {
            self.new_page();
        }
        // 1 catálogo, 2 árbol de páginas, 3 recursos, 4–7 fuentes, 8 información;
        // después las imágenes (con sus máscaras) y cada página con su contenido.
        // (y 11 y 12, las dos cursivas de Helvetica)
        let mut objs: Vec<Vec<u8>> = vec![Vec::new(); 12];
        let mut xobjects = String::new();
        for (i, pic) in self.images.iter().enumerate() {
            let n = add_picture(&mut objs, pic);
            xobjects.push_str(&format!("/Im{} {n} 0 R ", i + 1));
        }
        let mut kids = String::new();
        let mut page_numbers = Vec::new();
        for content in &self.pages {
            let page_n = objs.len() + 1;
            objs.push(Vec::new());
            objs.push(stream_obj("/Filter /FlateDecode", &deflate(content)));
            page_numbers.push(page_n);
            kids.push_str(&format!("{page_n} 0 R "));
        }
        for n in &page_numbers {
            let (w, h) = (fmt(self.w), fmt(self.h));
            objs[n - 1] = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources 3 0 R /Contents {} 0 R >>",
                n + 1
            )
            .into_bytes();
        }
        objs[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
        objs[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", self.pages.len()).into_bytes();
        objs[2] = format!("<< /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 7 0 R /F5 8 0 R /F6 9 0 R /F7 11 0 R /F8 12 0 R >> /XObject << {xobjects}>> >>").into_bytes();
        objs[3] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec();
        objs[4] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec();
        objs[5] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".to_vec();
        objs[6] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec();
        objs[7] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>".to_vec();
        objs[8] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Times-Italic /Encoding /WinAnsiEncoding >>".to_vec();
        objs[10] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Oblique /Encoding /WinAnsiEncoding >>".to_vec();
        objs[11] = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-BoldOblique /Encoding /WinAnsiEncoding >>".to_vec();
        let mut dict = format!(
            "<< /Title {} /Creator {} /Producer {}",
            info_text(&info.title),
            info_text("Integra (SifG22)"),
            info_text("Integra")
        );
        if !info.author.trim().is_empty() {
            dict.push_str(&format!(" /Author {}", info_text(&info.author)));
        }
        if !info.subject.trim().is_empty() {
            dict.push_str(&format!(" /Subject {}", info_text(&info.subject)));
        }
        if info.date.starts_with("D:") && info.date.len() == 16 && info.date[2..].bytes().all(|b| b.is_ascii_digit()) {
            dict.push_str(&format!(" /CreationDate ({})", info.date));
        }
        dict.push_str(" >>");
        objs[9] = dict.into_bytes();

        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(objs.len());
        for (i, body) in objs.iter().enumerate() {
            offsets.push(out.len());
            let _ = writeln!(out, "{} 0 obj", i + 1);
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
        for off in &offsets {
            let _ = writeln!(out, "{off:010} 00000 n ");
        }
        let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R /Info 10 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1);
        out
    }
}

fn fmt(v: f32) -> String {
    let mut out = Vec::new();
    num(&mut out, v);
    String::from_utf8_lossy(&out).trim().to_string()
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    // Escribir en un Vec no falla.
    let _ = enc.write_all(data);
    enc.finish().unwrap_or_default()
}

fn stream_obj(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut o = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    o.extend_from_slice(data);
    o.extend_from_slice(b"\nendstream");
    o
}

/// Añade una imagen (y su máscara de transparencia) a la lista de objetos; devuelve su número.
fn add_picture(objs: &mut Vec<Vec<u8>>, pic: &Picture) -> usize {
    let mask = pic.alpha.as_ref().map(|alpha| {
        let dict = format!(
            "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode",
            pic.w, pic.h
        );
        objs.push(stream_obj(&dict, &deflate(alpha)));
        objs.len()
    });
    let smask = mask.map(|n| format!(" /SMask {n} 0 R")).unwrap_or_default();
    let dict = format!(
        "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode{smask}",
        pic.w, pic.h
    );
    objs.push(stream_obj(&dict, &deflate(&pic.rgb)));
    objs.len()
}

// ---------------------------------------------------------------------------
// Figuras de egui → dibujo vectorial
// ---------------------------------------------------------------------------

/// Colocación de un dibujo en la página: punto = `offset` + unidad × `scale`.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub scale: f32,
    pub offset: Vec2,
}

impl Place {
    fn p(&self, q: Pos2) -> Pos2 {
        pos2(self.offset.x + q.x * self.scale, self.offset.y + q.y * self.scale)
    }

    fn r(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.p(r.min), self.p(r.max))
    }

    /// Grosor de línea en puntos; nunca tan fino que desaparezca al imprimir.
    fn w(&self, w: f32) -> f32 {
        (w * self.scale).max(0.25)
    }
}

/// Color opaco equivalente a `c` pintado sobre `paper` (`None` si es transparente).
pub fn solid(c: Color32, paper: Color32) -> Option<Color32> {
    if c.a() == 0 {
        return None;
    }
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    let mix = |v: u8, p: u8| ((v as u32 * a as u32 + p as u32 * (255 - a as u32)) / 255) as u8;
    Some(Color32::from_rgb(mix(r, paper.r()), mix(g, paper.g()), mix(b, paper.b())))
}

/// Recuadro que ocupan unas figuras (rectángulo vacío si no hay ninguna visible).
pub fn bounds(shapes: &[epaint::ClippedShape]) -> Rect {
    let mut acc = Rect::NOTHING;
    for s in shapes {
        if !s.clip_rect.is_positive() {
            continue;
        }
        let r = s.shape.visual_bounding_rect().intersect(s.clip_rect);
        if r.is_finite() && r.is_positive() {
            acc = acc.union(r);
        }
    }
    acc
}

/// Dibuja en la página actual las figuras que pintó egui, colocadas con `at`.
pub fn draw_shapes(pdf: &mut Pdf, shapes: &[epaint::ClippedShape], at: Place, paper: Color32) {
    for s in shapes {
        let clip = s.clip_rect;
        if !clip.is_positive() {
            continue;
        }
        // Solo se recorta si el recorte deja fuera algo de la figura.
        let bb = s.shape.visual_bounding_rect();
        let cut = clip.is_finite() && bb.is_finite() && !clip.contains_rect(bb);
        if cut {
            pdf.clip(at.r(clip));
        }
        draw_shape(pdf, &s.shape, at, paper);
        if cut {
            pdf.restore();
        }
    }
}

fn path_color(stroke: &epaint::PathStroke) -> Color32 {
    match &stroke.color {
        epaint::ColorMode::Solid(c) => *c,
        epaint::ColorMode::UV(_) => Color32::TRANSPARENT,
    }
}

fn draw_shape(pdf: &mut Pdf, shape: &Shape, at: Place, paper: Color32) {
    let stroke = |w: f32, c: Color32| if w > 0.0 { solid(c, paper).map(|c| (at.w(w), c)) } else { None };
    match shape {
        Shape::Noop | Shape::Callback(_) => {}
        Shape::Vec(list) => {
            for s in list {
                draw_shape(pdf, s, at, paper);
            }
        }
        Shape::Circle(c) => {
            let r = c.radius * at.scale;
            pdf.ellipse(at.p(c.center), vec2(r, r), solid(c.fill, paper), stroke(c.stroke.width, c.stroke.color));
        }
        Shape::Ellipse(e) => {
            pdf.ellipse(at.p(e.center), e.radius * at.scale, solid(e.fill, paper), stroke(e.stroke.width, e.stroke.color));
        }
        Shape::LineSegment { points, stroke: s } => {
            if let Some(st) = stroke(s.width, s.color) {
                pdf.path(&[at.p(points[0]), at.p(points[1])], false, None, Some(st));
            }
        }
        Shape::Path(p) => {
            let pts: Vec<Pos2> = p.points.iter().map(|q| at.p(*q)).collect();
            let fill = if p.closed { solid(p.fill, paper) } else { None };
            pdf.path(&pts, p.closed, fill, stroke(p.stroke.width, path_color(&p.stroke)));
        }
        Shape::Rect(r) => {
            let w = r.stroke.width;
            let rect = match r.stroke_kind {
                epaint::StrokeKind::Inside => r.rect.shrink(w / 2.0),
                epaint::StrokeKind::Outside => r.rect.expand(w / 2.0),
                epaint::StrokeKind::Middle => r.rect,
            };
            let cr = r.corner_radius;
            let radius = (cr.nw as f32 + cr.ne as f32 + cr.sw as f32 + cr.se as f32) / 4.0;
            // El relleno ocupa el rectángulo; el trazo, la línea calculada arriba.
            let fill = solid(r.fill, paper);
            let line = stroke(w, r.stroke.color);
            if fill.is_some() {
                pdf.rounded(at.r(r.rect), radius * at.scale, fill, None);
            }
            if line.is_some() {
                pdf.rounded(at.r(rect), radius * at.scale, None, line);
            }
        }
        Shape::Text(t) => draw_text(pdf, t, at, paper),
        Shape::Mesh(mesh) => {
            if let Some((w, h, rgba)) = crate::plotview::mesh_image(mesh) {
                if let Some(pic) = Picture::from_rgba(w, h, &rgba) {
                    let n = pdf.add_image(pic);
                    pdf.image(n, at.r(mesh.calc_bounds()));
                }
                return;
            }
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v: Vec<&epaint::Vertex> = tri.iter().filter_map(|i| mesh.vertices.get(*i as usize)).collect();
                if v.len() == 3 {
                    let pts = [at.p(v[0].pos), at.p(v[1].pos), at.p(v[2].pos)];
                    pdf.path(&pts, true, solid(v[0].color, paper), None);
                }
            }
        }
        Shape::QuadraticBezier(q) => {
            let [a, c, b] = q.points;
            let c1 = a + (c - a) * (2.0 / 3.0);
            let c2 = b + (c - b) * (2.0 / 3.0);
            let fill = if q.closed { solid(q.fill, paper) } else { None };
            pdf.cubic([at.p(a), at.p(c1), at.p(c2), at.p(b)], q.closed, fill, stroke(q.stroke.width, path_color(&q.stroke)));
        }
        Shape::CubicBezier(c) => {
            let p = c.points.map(|q| at.p(q));
            let fill = if c.closed { solid(c.fill, paper) } else { None };
            pdf.cubic(p, c.closed, fill, stroke(c.stroke.width, path_color(&c.stroke)));
        }
    }
}

/// Texto de egui: cada tramo de una fila se escribe con Helvetica (o Courier), en la
/// posición de su primera letra y estirado para que mida lo mismo que en pantalla.
fn draw_text(pdf: &mut Pdf, t: &epaint::TextShape, at: Place, paper: Color32) {
    let galley = &t.galley;
    let sections = &galley.job.sections;
    for row in &galley.rows {
        let glyphs: Vec<&epaint::text::Glyph> = row.glyphs.iter().filter(|g| !g.chr.is_control()).collect();
        let mut start = 0;
        while start < glyphs.len() {
            let section = glyphs[start].section_index;
            let mut end = start + 1;
            while end < glyphs.len() && glyphs[end].section_index == section {
                end += 1;
            }
            let run = &glyphs[start..end];
            start = end;
            let Some(sec) = sections.get(section as usize) else { continue };
            let text: String = run.iter().map(|g| g.chr).collect();
            if text.trim().is_empty() {
                continue;
            }
            let format = &sec.format;
            let font = match &format.font_id.family {
                FontFamily::Monospace => Font::Mono,
                FontFamily::Name(n) if &**n == "math-italic" => Font::SerifItalic,
                // Texto con formato (ver `theme::text_family`)
                FontFamily::Name(n) if &**n == "texto-negrita" => Font::Bold,
                FontFamily::Name(n) if &**n == "texto-cursiva" => Font::Italic,
                FontFamily::Name(n) if &**n == "texto-negrita-cursiva" => Font::BoldItalic,
                FontFamily::Name(n) if &**n == "math" => {
                    if format.italics {
                        Font::SerifItalic
                    } else {
                        Font::Serif
                    }
                }
                _ => Font::Regular,
            };
            let color = t.override_text_color.unwrap_or(if format.color == Color32::PLACEHOLDER {
                t.fallback_color
            } else {
                format.color
            });
            let color = if t.opacity_factor < 1.0 { color.gamma_multiply(t.opacity_factor.max(0.0)) } else { color };
            let Some(color) = solid(color, paper) else { continue };
            let size = format.font_id.size * at.scale;
            let first = run[0];
            let last = run[run.len() - 1];
            let width = (last.pos.x + last.advance_width - first.pos.x) * at.scale;
            let natural = text_width(font, size, &text);
            let stretch = if natural > 0.0 && width > 0.0 { width / natural } else { 1.0 };
            let base = at.p(t.pos + first.pos.to_vec2());
            pdf.text_stretched(font, size, base, &text, color, stretch.clamp(0.6, 1.6));
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Read;

    /// Texto del PDF con los flujos comprimidos ya descomprimidos (para buscar en él).
    pub fn inflate_all(pdf: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut rest = pdf;
        while let Some(i) = rest.windows(7).position(|w| w == b"stream\n") {
            out.extend_from_slice(&rest[..i + 7]);
            // Las imágenes se dejan como están: sus píxeles no son texto.
            let dict_start = rest[..i].windows(4).rposition(|w| w == b"obj\n").unwrap_or(0);
            let image = count(&rest[dict_start..i], b"/Subtype /Image") > 0;
            let body = &rest[i + 7..];
            let end = body.windows(10).position(|w| w == b"\nendstream").unwrap_or(body.len());
            let mut dec = flate2::read::ZlibDecoder::new(&body[..end]);
            let mut plain = Vec::new();
            if !image && dec.read_to_end(&mut plain).is_ok() {
                out.extend_from_slice(&plain);
            } else {
                out.extend_from_slice(&body[..end]);
            }
            // Se salta «endstream», que contiene la palabra que se busca.
            out.extend_from_slice(b"\nendstream");
            rest = &body[(end + 10).min(body.len())..];
        }
        out.extend_from_slice(rest);
        out
    }

    pub fn count(hay: &[u8], needle: &[u8]) -> usize {
        hay.windows(needle.len()).filter(|w| *w == needle).count()
    }

    /// Comprueba la tabla de referencias cruzadas: cada entrada apunta a su objeto.
    pub fn check_xref(pdf: &[u8]) {
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(pdf).to_string();
        let start: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(pdf[start..].starts_with(b"xref\n"));
        let table = String::from_utf8_lossy(&pdf[start..]).to_string();
        let mut lines = table.lines().skip(1);
        let n: usize = lines.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
        lines.next();
        for k in 1..n {
            let off: usize = lines.next().unwrap()[..10].parse().unwrap();
            assert!(pdf[off..].starts_with(format!("{k} 0 obj\n").as_bytes()), "objeto {k}");
        }
        // La longitud declarada de cada flujo es la real.
        let mut rest = pdf;
        while let Some(i) = rest.windows(8).position(|w| w == b"/Length ") {
            let after = &rest[i + 8..];
            let digits: String = after.iter().take_while(|b| b.is_ascii_digit()).map(|b| *b as char).collect();
            let len: usize = digits.parse().unwrap();
            let s = after.windows(7).position(|w| w == b"stream\n").unwrap() + 7;
            assert!(after[s + len..].starts_with(b"\nendstream"), "longitud de flujo");
            rest = &after[s + len..];
        }
    }

    #[test]
    fn varias_paginas_y_referencias() {
        let mut pdf = Pdf::new(595.0, 842.0);
        let logo = pdf.add_image(Picture::from_png(brand_png(false), 100).unwrap());
        let mut icon = vec![255u8; 8 * 8 * 4];
        icon[3] = 0;
        let small = pdf.add_image(Picture::from_rgba(8, 8, &icon).unwrap());
        for page in 0..3 {
            pdf.new_page();
            pdf.image(logo, Rect::from_min_size(pos2(30.0, 30.0), vec2(20.0, 20.0)));
            pdf.image(small, Rect::from_min_size(pos2(60.0, 30.0), vec2(20.0, 20.0)));
            pdf.text(Font::Bold, 12.0, pos2(30.0, 80.0), &format!("Hoja {page} (≥1) \\ α ☃"), Color32::BLACK, 0.0);
            pdf.rect(Rect::from_min_size(pos2(10.0, 10.0), vec2(5.0, f32::NAN)), Some(Color32::RED), None);
            pdf.path(&[pos2(0.0, 0.0), pos2(f32::INFINITY, 1.0)], false, None, Some((1.0, Color32::RED)));
            pdf.ellipse(pos2(100.0, 100.0), vec2(5.0, 5.0), Some(Color32::BLUE), Some((0.5, Color32::BLACK)));
            pdf.rounded(Rect::from_min_size(pos2(100.0, 200.0), vec2(50.0, 20.0)), 4.0, None, Some((0.5, Color32::BLACK)));
        }
        let bytes = pdf.finish(&Info {
            title: "Práctica (3) ≥ ☃".into(),
            author: "SifG22".into(),
            subject: String::new(),
            date: "D:20261117120000".into(),
        });
        check_xref(&bytes);
        let plain = inflate_all(&bytes);
        assert_eq!(count(&plain, b"/Type /Page "), 3);
        assert!(count(&plain, b"/Count 3") == 1);
        // Paréntesis y barra escapados, el ≥ y la α en Symbol y el muñeco de nieve como «?».
        assert_eq!(count(&plain, b"(Hoja 0 \\() Tj"), 1);
        assert_eq!(count(&plain, b"/F3 12 Tf\n(\xB3) Tj"), 3);
        assert_eq!(count(&plain, b"(1\\) \\\\ ) Tj"), 3);
        assert_eq!(count(&plain, b"( ?) Tj"), 3);
        // Ningún número imposible llega al PDF.
        assert_eq!(count(&plain, b"NaN"), 0);
        assert_eq!(count(&plain, b"inf"), 0);
        assert_eq!(count(&plain, b"/SMask"), 2, "logotipo y icono con transparencia");
        assert_eq!(count(&plain, b"/CreationDate (D:20261117120000)"), 1);
        assert_eq!(count(&plain, b"/Author <FEFF"), 1);
        assert_eq!(count(&plain, b"/Subject"), 0);
    }

    #[test]
    fn anchos_y_recortes() {
        // Valores de las métricas estándar de Helvetica.
        assert_eq!(text_width(Font::Regular, 1000.0, "A"), 667.0);
        assert_eq!(text_width(Font::Bold, 1000.0, "m"), 889.0);
        assert_eq!(text_width(Font::Regular, 10.0, "ñ"), 5.56);
        assert_eq!(text_width(Font::Mono, 10.0, "abc"), 18.0);
        let long = "Contador síncrono de cuatro bits con biestables";
        let cut = ellipsize(Font::Regular, 10.0, long, 80.0);
        assert!(cut.ends_with('…') && text_width(Font::Regular, 10.0, &cut) <= 80.001);
        // Un texto enorme sin espacios se recorta de una pasada y cabe.
        let huge = "W".repeat(4000);
        let cut = ellipsize(Font::Bold, 9.0, &huge, 200.0);
        assert!(cut.ends_with('…') && cut.len() > 10 && text_width(Font::Bold, 9.0, &cut) <= 200.001);
        assert_eq!(ellipsize(Font::Regular, 10.0, "corto", 80.0), "corto");
        assert_eq!(ellipsize(Font::Regular, 10.0, "WWW", 1.0), "");
        let lines = wrap(Font::Regular, 10.0, &format!("{long} {long}\n\notra"), 120.0);
        assert!(lines.len() >= 4 && lines.iter().all(|l| text_width(Font::Regular, 10.0, l) <= 120.0));
        assert!(lines.contains(&String::new()), "las líneas en blanco se conservan");
        assert_eq!(lines.last().unwrap(), "otra");
        assert!(wrap(Font::Regular, 10.0, "Supercalifragilísticoespialidoso", 30.0)[0].ends_with('…'));
    }

    #[test]
    fn mezcla_de_colores() {
        let paper = Color32::WHITE;
        assert_eq!(solid(Color32::TRANSPARENT, paper), None);
        assert_eq!(solid(Color32::from_rgb(10, 20, 30), paper), Some(Color32::from_rgb(10, 20, 30)));
        let half = Color32::from_rgb(0, 0, 0).gamma_multiply(0.5);
        let c = solid(half, paper).unwrap();
        assert!((120..=136).contains(&c.r()), "{c:?}");
    }

    #[test]
    fn imagenes_imposibles() {
        assert!(Picture::from_rgba(0, 5, &[]).is_none());
        assert!(Picture::from_rgba(4, 4, &[0; 10]).is_none());
        assert!(Picture::from_png(b"no es un png", 100).is_none());
        for dark in [false, true] {
            let logo = Picture::from_png(brand_png(dark), 120).unwrap();
            assert!(logo.h <= 120 && logo.w >= 8);
        }
        // Un documento sin páginas sale con una en blanco, no roto.
        check_xref(&Pdf::new(100.0, 100.0).finish(&Info::default()));
    }
}
