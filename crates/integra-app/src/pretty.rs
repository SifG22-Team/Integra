//! Potencias «bonitas»: que `x^2` se vea x² fuera de las fórmulas (que ya se pintan en 2D).
//!
//! - `shown` cambia el texto de una línea de los paneles y las leyendas (`x^3 + 4*x` → x³ + 4·x).
//! - `powers` dice qué trozos de lo escrito en una celda son un exponente, para que el
//!   editor los pinte pequeños y arriba sin cambiar lo escrito (ver `highlight::job`).
//! - `label_job` pinta los rótulos de la paleta con exponentes y subíndices de verdad.
//!
//! Se elige en Preferencias («Potencias como x²»): `set` y `on`.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{text::LayoutJob, Align, Color32, FontFamily, FontId, TextFormat};

static POWERS: AtomicBool = AtomicBool::new(true);

/// ¿Se quieren las potencias como x²? (Preferencias)
pub fn on() -> bool {
    POWERS.load(Ordering::Relaxed)
}

pub fn set(on: bool) {
    POWERS.store(on, Ordering::Relaxed);
}

/// El texto como se enseña: con las potencias bonitas si así se ha elegido.
pub fn shown(s: &str) -> String {
    if on() {
        text(s)
    } else {
        s.to_string()
    }
}

fn superscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '-' | '−' => '⁻',
        'n' => 'ⁿ',
        _ => return None,
    })
}

/// `x^2` → x², `x^(-1)` → x⁻¹, `x^n` → xⁿ y `2*x` → 2·x. Solo los exponentes que son un número
/// entero o `n` (los que tienen signo propio en cualquier letra); los demás se quedan con `^`.
/// Lo que va entre comillas no se toca.
pub fn text(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_' || *c == '.');
    let mut i = 0;
    let mut quoted = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if quoted {
            out.push(c);
            i += 1;
            continue;
        }
        if c == '*' && chars.get(i + 1) != Some(&'*') && (i == 0 || chars[i - 1] != '*') {
            out.push('·');
            i += 1;
            continue;
        }
        if c == '^' && chars.get(i + 1) != Some(&'^') && (i == 0 || chars[i - 1] != '^') {
            // El exponente: entero (con su signo), `n`, o eso mismo entre paréntesis.
            let paren = chars.get(i + 1) == Some(&'(');
            let mut j = i + 1 + usize::from(paren);
            let start = j;
            if matches!(chars.get(j), Some('-' | '−')) {
                j += 1;
            }
            let digits = j;
            while chars.get(j).is_some_and(|d| d.is_ascii_digit()) {
                j += 1;
            }
            if j == digits && chars.get(j) == Some(&'n') {
                j += 1;
            }
            let closed = if paren { chars.get(j) == Some(&')') } else { !word(chars.get(j)) && chars.get(j) != Some(&'(') };
            if j > digits && closed {
                out.extend(chars[start..j].iter().filter_map(|d| superscript(*d)));
                i = j + usize::from(paren);
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Un exponente escrito en una celda: dónde está el `^` y de dónde a dónde va lo que eleva
/// (en caracteres; `end` no entra).
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Power {
    pub caret: usize,
    pub end: usize,
}

/// Los exponentes sencillos de lo escrito: un número, un nombre (`x^n`), eso con signo
/// (`x^-1`) o un paréntesis corto de una línea (`x^(n+1)`). No los de dentro de comillas o
/// comentarios, ni `^^` (potencia de matrices), ni el que va seguido de una llamada (`x^f(a)`).
pub fn powers(chars: &[char]) -> Vec<Power> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '"' => {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    i += 1;
                }
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i += 1;
            }
            '^' if chars.get(i + 1) != Some(&'^') && (i == 0 || chars[i - 1] != '^') => {
                if let Some(end) = exponent_end(chars, i + 1) {
                    out.push(Power { caret: i, end });
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// Dónde acaba el exponente que empieza en `start` (justo después del `^`), si es sencillo.
fn exponent_end(chars: &[char], start: usize) -> Option<usize> {
    let mut j = start;
    if chars.get(j) == Some(&'(') {
        // Un paréntesis corto, en la misma línea y bien cerrado.
        let mut depth = 0;
        while j < chars.len() && j - start <= 24 {
            match chars[j] {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return (j > start + 1).then_some(j + 1);
                    }
                }
                '\n' | ';' | '$' | '"' => return None,
                _ => {}
            }
            j += 1;
        }
        return None;
    }
    if matches!(chars.get(j), Some('-' | '−')) {
        j += 1;
    }
    let body = j;
    if chars.get(j).is_some_and(|c| c.is_ascii_digit()) {
        while chars.get(j).is_some_and(|c| c.is_ascii_digit() || (*c == '.' && chars.get(j + 1).is_some_and(|d| d.is_ascii_digit()))) {
            j += 1;
        }
    } else if chars.get(j).is_some_and(|c| c.is_alphabetic() || *c == '%') {
        j += 1;
        while chars.get(j).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
            j += 1;
        }
        // Una llamada (`x^sin(a)`) no es un exponente sencillo: se deja como está.
        if chars.get(j) == Some(&'(') {
            return None;
        }
    }
    (j > body).then_some(j)
}

/// Rótulo con exponentes y subíndices de verdad (más pequeños, arriba o abajo): `x^2`,
/// `e^x`, `A^{-1}`, `∫_a^b`. Detrás de `^` o `_` va una letra o un grupo entre llaves.
pub fn label_job(label: &str, size: f32, family: FontFamily, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let normal = TextFormat { font_id: FontId::new(size, family.clone()), color, ..Default::default() };
    let small = |valign: Align| TextFormat { font_id: FontId::new((size * 0.72).round(), family.clone()), color, valign, ..Default::default() };
    let chars: Vec<char> = label.chars().collect();
    let mut i = 0;
    let mut plain = String::new();
    while i < chars.len() {
        let c = chars[i];
        if (c == '^' || c == '_') && i + 1 < chars.len() {
            if !plain.is_empty() {
                job.append(&plain, 0.0, normal.clone());
                plain.clear();
            }
            let (piece, next): (String, usize) = if chars[i + 1] == '{' {
                let close = chars[i + 2..].iter().position(|c| *c == '}').map(|p| i + 2 + p).unwrap_or(chars.len());
                (chars[i + 2..close].iter().collect(), (close + 1).min(chars.len()))
            } else {
                (chars[i + 1].to_string(), i + 2)
            };
            job.append(&piece, 0.5, small(if c == '^' { Align::TOP } else { Align::BOTTOM }));
            i = next;
            continue;
        }
        plain.push(c);
        i += 1;
    }
    if !plain.is_empty() {
        job.append(&plain, 0.0, normal);
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potencias_bonitas_en_el_texto() {
        assert_eq!(text("x^3 + 4*x - 10"), "x³ + 4·x - 10");
        assert_eq!(text("3*x^2 + 4"), "3·x² + 4");
        assert_eq!(text("x^(-1) + y^-2 + z^12"), "x⁻¹ + y⁻² + z¹²");
        assert_eq!(text("a^n + 2^(n)"), "aⁿ + 2ⁿ");
        // Lo que no tiene superíndice claro se queda como está.
        assert_eq!(text("x^k + x^(n+1) + x^2.5 + e^x + x^n1"), "x^k + x^(n+1) + x^2.5 + e^x + x^n1");
        assert_eq!(text("A^^2"), "A^^2");
        assert_eq!(text("2**3"), "2**3");
        assert_eq!(text("print(\"a*b^2\")"), "print(\"a*b^2\")");
        assert_eq!(text("if x < 0 then -x^2 else x^2 + 1"), "if x < 0 then -x² else x² + 1");
    }

    #[test]
    fn exponentes_de_lo_escrito() {
        let p = |s: &str| powers(&s.chars().collect::<Vec<_>>()).iter().map(|p| (p.caret, p.end)).collect::<Vec<_>>();
        assert_eq!(p("x^2 + y^10"), vec![(1, 3), (7, 10)]);
        assert_eq!(p("x^-1"), vec![(1, 4)]);
        assert_eq!(p("x^n + e^(2x)"), vec![(1, 3), (7, 12)]);
        assert_eq!(p("x^2.5"), vec![(1, 5)]);
        assert_eq!(p("2^3^4"), vec![(1, 3), (3, 5)]);
        // Ni matrices, ni llamadas, ni comillas, ni comentarios, ni exponentes sin acabar.
        assert_eq!(p("A^^2"), vec![]);
        assert_eq!(p("x^sin(a)"), vec![]);
        assert_eq!(p("\"x^2\" /* y^2 */ z^2"), vec![(17, 19)]);
        assert_eq!(p("x^"), vec![]);
        assert_eq!(p("x^(a"), vec![]);
        assert_eq!(p("x^()"), vec![]);
    }

    #[test]
    fn rotulos_con_exponentes() {
        let j = label_job("d^2/dx^2", 15.0, FontFamily::Proportional, Color32::BLACK);
        assert_eq!(j.text, "d2/dx2");
        assert_eq!(j.sections.len(), 4);
        let j = label_job("A^{−1}", 15.0, FontFamily::Proportional, Color32::BLACK);
        assert_eq!(j.text, "A−1");
        let j = label_job("∫_a^b", 15.0, FontFamily::Proportional, Color32::BLACK);
        assert_eq!(j.text, "∫ab");
    }
}
