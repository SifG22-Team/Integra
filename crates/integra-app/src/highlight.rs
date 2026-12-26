//! Colores de lo que se escribe en una celda de cálculo: números, funciones conocidas,
//! palabras de control, cadenas y comentarios. Marca también el paréntesis que hace
//! pareja con el que está junto al cursor.

use eframe::egui::{text::LayoutJob, Color32, FontId, TextFormat};
use integra_core::eval::{command_alias, MATH_FUNCTIONS};
use integra_core::simplify::canonical_name;

use crate::theme::Palette;

const KEYWORDS: [&str; 19] = ["if", "then", "else", "elseif", "for", "do", "thru", "step", "while", "unless", "in", "from", "next", "and", "or", "not", "block", "return", "lambda"];

fn known_function(w: &str) -> bool {
    let c = command_alias(canonical_name(w));
    MATH_FUNCTIONS.contains(&c) || integra_core::help::find(c).is_some() || integra_core::help::find(w).is_some() || matches!(c, "plot" | "lagrange" | "cspline" | "linearinterpol" | "print" | "load" | "wxplot2d" | "kill" | "makelist" | "romberg" | "quad_qags" | "allroots" | "realroots")
}

fn is_constant(w: &str) -> bool {
    matches!(w, "pi" | "e" | "i" | "inf" | "minf" | "%pi" | "%e" | "%i" | "true" | "false" | "%")
}

/// Posición (en caracteres) del paréntesis pareja del que hay junto al cursor.
pub fn matching_paren(chars: &[char], cursor: usize) -> Option<(usize, usize)> {
    let at = |i: usize| chars.get(i).copied();
    let (start, open) = if cursor > 0 && matches!(at(cursor - 1), Some(')' | ']')) {
        (cursor - 1, false)
    } else if matches!(at(cursor), Some('(' | '[')) {
        (cursor, true)
    } else if cursor > 0 && matches!(at(cursor - 1), Some('(' | '[')) {
        (cursor - 1, true)
    } else {
        return None;
    };
    let mut depth = 0i32;
    if open {
        for (i, c) in chars.iter().enumerate().skip(start) {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((start, i));
                    }
                }
                _ => {}
            }
        }
    } else {
        for i in (0..=start).rev() {
            match chars[i] {
                ')' | ']' => depth += 1,
                '(' | '[' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((i, start));
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// Lo escrito, con sus colores. Con `pretty`, los exponentes sencillos (`x^2`, `x^n`,
/// `x^(n+1)`) se ven pequeños y arriba, como x², sin cambiar lo escrito; el que tiene el cursor
/// encima se ve tal cual, con su `^`, para poder corregirlo.
pub fn job(text: &str, font: FontId, pal: &Palette, cursor: Option<usize>, pretty: bool) -> LayoutJob {
    let mut job = colors(text, font.clone(), pal, cursor);
    if pretty && text.contains('^') {
        let chars: Vec<char> = text.chars().collect();
        let powers: Vec<crate::pretty::Power> = crate::pretty::powers(&chars).into_iter().filter(|p| !cursor.is_some_and(|c| c >= p.caret && c <= p.end)).collect();
        raise(&mut job, text, &powers, &font);
    }
    job
}

/// Pinta los exponentes de `powers` pequeños y arriba, y esconde su `^` (se queda en el texto,
/// con una letra diminuta y transparente: así el cursor sigue contando las mismas letras).
fn raise(job: &mut LayoutJob, text: &str, powers: &[crate::pretty::Power], font: &FontId) {
    if powers.is_empty() {
        return;
    }
    // De caracteres a bytes.
    let mut bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    bytes.push(text.len());
    let at = |c: usize| bytes[c.min(bytes.len() - 1)];
    // Trozos (en bytes): el `^` y lo elevado. Un exponente puede acabar donde empieza otro (2^3^4).
    let carets: Vec<std::ops::Range<usize>> = powers.iter().map(|p| at(p.caret)..at(p.caret + 1)).collect();
    let raised: Vec<std::ops::Range<usize>> = powers.iter().map(|p| at(p.caret + 1)..at(p.end)).collect();
    let mut cuts: Vec<usize> = carets.iter().chain(raised.iter()).flat_map(|r| [r.start, r.end]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut sections = Vec::with_capacity(job.sections.len() + cuts.len());
    for s in std::mem::take(&mut job.sections) {
        let mut start = s.byte_range.start;
        let end = s.byte_range.end;
        let inner: Vec<usize> = cuts.iter().copied().filter(|&c| c > start && c < end).collect();
        for c in inner {
            sections.push(eframe::egui::text::LayoutSection { byte_range: start..c, ..s.clone() });
            start = c;
        }
        sections.push(eframe::egui::text::LayoutSection { byte_range: start..end, ..s });
    }
    let inside = |ranges: &[std::ops::Range<usize>], s: &std::ops::Range<usize>| ranges.iter().any(|r| r.start <= s.start && s.end <= r.end && s.start < s.end);
    for s in &mut sections {
        if inside(&carets, &s.byte_range) {
            s.format.font_id = FontId::new(1.0, font.family.clone());
            s.format.color = Color32::TRANSPARENT;
            s.format.background = Color32::TRANSPARENT;
        } else if inside(&raised, &s.byte_range) {
            s.format.font_id = FontId::new((font.size * 0.74).round().max(8.0), font.family.clone());
            s.format.valign = eframe::egui::Align::TOP;
        }
    }
    job.sections = sections;
}

fn colors(text: &str, font: FontId, pal: &Palette, cursor: Option<usize>) -> LayoutJob {
    let mut job = LayoutJob::default();
    let chars: Vec<char> = text.chars().collect();
    let pair = cursor.and_then(|c| matching_paren(&chars, c));
    let fmt = |color: Color32, bg: bool| TextFormat {
        font_id: font.clone(),
        color,
        background: if bg { pal.accent.linear_multiply(0.25) } else { Color32::TRANSPARENT },
        ..Default::default()
    };
    let mut i = 0;
    let mut buf = String::new();
    let push = |job: &mut LayoutJob, s: &str, f: TextFormat| job.append(s, 0.0, f);
    while i < chars.len() {
        let c = chars[i];
        // comentario
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let mut j = i + 2;
            while j + 1 < chars.len() && !(chars[j] == '*' && chars[j + 1] == '/') {
                j += 1;
            }
            let end = (j + 2).min(chars.len());
            buf.clear();
            buf.extend(&chars[i..end]);
            push(&mut job, &buf, fmt(pal.syn_comment, false));
            i = end;
            continue;
        }
        if c == '"' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '"' {
                j += 1;
            }
            let end = (j + 1).min(chars.len());
            buf.clear();
            buf.extend(&chars[i..end]);
            push(&mut job, &buf, fmt(pal.syn_string, false));
            i = end;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
                j += 1;
            }
            // El exponente es parte del número: 6.67e-11
            if matches!(chars.get(j), Some('e' | 'E')) {
                let digits = j + 1 + usize::from(matches!(chars.get(j + 1), Some('+' | '-')));
                if chars.get(digits).is_some_and(|c| c.is_ascii_digit()) {
                    j = digits;
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                }
            }
            buf.clear();
            buf.extend(&chars[i..j]);
            push(&mut job, &buf, fmt(pal.syn_number, false));
            i = j;
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '%' {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            buf.clear();
            buf.extend(&chars[i..j]);
            let next_paren = chars[j..].iter().find(|c| !c.is_whitespace()) == Some(&'(');
            let color = if KEYWORDS.contains(&buf.as_str()) {
                pal.syn_keyword
            } else if is_constant(&buf) {
                pal.syn_number
            } else if next_paren && known_function(&buf) {
                pal.syn_function
            } else {
                pal.text
            };
            push(&mut job, &buf, fmt(color, false));
            i = j;
            continue;
        }
        let paired = pair.is_some_and(|(a, b)| a == i || b == i);
        let s = c.to_string();
        let color = if c.is_whitespace() { pal.text } else { pal.syn_op };
        push(&mut job, &s, fmt(if paired { pal.accent } else { color }, paired));
        i += 1;
    }
    job
}

/// Pinta el fondo de unos trozos del texto (en bytes), partiendo las secciones de `job` donde
/// haga falta (buscar: todas las apariciones y, más fuerte, la actual).
pub fn mark(job: &mut LayoutJob, ranges: &[(std::ops::Range<usize>, Color32)]) {
    if ranges.is_empty() {
        return;
    }
    let mut cuts: Vec<usize> = ranges.iter().flat_map(|(r, _)| [r.start, r.end]).collect();
    let mut sections = Vec::with_capacity(job.sections.len() + cuts.len());
    cuts.sort_unstable();
    cuts.dedup();
    for s in std::mem::take(&mut job.sections) {
        let mut start = s.byte_range.start;
        let end = s.byte_range.end;
        let inner: Vec<usize> = cuts.iter().copied().filter(|&c| c > start && c < end).collect();
        for c in inner {
            sections.push(eframe::egui::text::LayoutSection { byte_range: start..c, ..s.clone() });
            start = c;
        }
        sections.push(eframe::egui::text::LayoutSection { byte_range: start..end, ..s });
    }
    for s in &mut sections {
        if let Some((_, color)) = ranges.iter().find(|(r, _)| r.start <= s.byte_range.start && s.byte_range.end <= r.end && s.byte_range.start < s.byte_range.end) {
            s.format.background = *color;
        }
    }
    job.sections = sections;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pareja_de_parentesis() {
        let s: Vec<char> = "f(g(x), [1, 2])".chars().collect();
        assert_eq!(matching_paren(&s, 1), Some((1, 14)));
        assert_eq!(matching_paren(&s, 6), Some((3, 5)));
        assert_eq!(matching_paren(&s, 9), Some((8, 13)));
        assert_eq!(matching_paren(&s, 0), None);
    }

    /// Con las potencias bonitas el texto no cambia (el cursor cuenta las mismas letras): solo
    /// se encoge el `^` y sube el exponente; con el cursor en la potencia se ve tal cual.
    #[test]
    fn exponentes_arriba_sin_cambiar_lo_escrito() {
        let pal = Palette::light();
        let font = FontId::monospace(15.0);
        let src = "ñ^2 + sin(x)^(n+1)";
        let plain = job(src, font.clone(), &pal, None, false);
        let nice = job(src, font.clone(), &pal, None, true);
        assert_eq!(nice.text, src);
        assert_eq!(plain.text, src);
        // Las secciones cubren todo el texto, seguidas y en letras enteras.
        let mut at = 0;
        for s in &nice.sections {
            assert_eq!(s.byte_range.start, at);
            assert!(src.is_char_boundary(s.byte_range.end));
            at = s.byte_range.end;
        }
        assert_eq!(at, src.len());
        let size_of = |j: &LayoutJob, piece: &str| {
            let b = src.find(piece).unwrap();
            j.sections.iter().find(|s| s.byte_range.start <= b && b < s.byte_range.end).unwrap().format.font_id.size
        };
        assert_eq!(size_of(&plain, "2"), 15.0);
        assert!(size_of(&nice, "2") < 15.0);
        assert!(size_of(&nice, "(n+1)") < 15.0);
        assert_eq!(size_of(&nice, "^"), 1.0);
        assert_eq!(size_of(&nice, "sin"), 15.0);
        // Con el cursor justo detrás del 2, esa potencia se ve como se escribió.
        let editing = job(src, font, &pal, Some(3), true);
        assert_eq!(size_of(&editing, "2"), 15.0);
        assert!(size_of(&editing, "(n+1)") < 15.0);
    }
}
