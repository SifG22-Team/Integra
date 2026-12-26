//! Buscar y reemplazar en todo el cuaderno (Ctrl+F / Ctrl+H): la lógica, sin interfaz.
//!
//! Sin «Distinguir mayúsculas» la búsqueda tampoco distingue tildes («funcion» encuentra
//! «función»), como los navegadores.

use std::ops::Range;

use eframe::egui::Color32;

/// Estado de la barra de buscar.
pub struct Find {
    pub query: String,
    pub replace: String,
    pub show_replace: bool,
    /// Distinguir mayúsculas, minúsculas y tildes.
    pub exact: bool,
    /// Resultado actual (índice en la lista de apariciones).
    pub current: usize,
    /// Dar el foco a la caja de buscar (y seleccionar lo escrito) en el próximo fotograma.
    pub focus_query: bool,
    /// La barra tenía el foco en el fotograma anterior (Esc lo quita antes de que se vea).
    pub had_focus: bool,
}

impl Find {
    pub fn new(query: String, show_replace: bool) -> Find {
        Find { query, replace: String::new(), show_replace, exact: false, current: 0, focus_query: true, had_focus: false }
    }
}

/// Una aparición: la celda y el trozo (en bytes) de su texto.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub cell: usize,
    pub range: Range<usize>,
}

/// Qué resaltar en una celda: lo que se busca y cuál de sus apariciones es la actual. Las
/// apariciones se vuelven a buscar en el texto que se pinta (si se está escribiendo en la
/// celda, el de este momento: los trozos de antes podrían partir una letra con tilde).
#[derive(Clone)]
pub struct CellMarks {
    pub query: String,
    pub exact: bool,
    pub current: Option<usize>,
    pub all: Color32,
    pub now: Color32,
}

impl CellMarks {
    pub fn ranges(&self, text: &str) -> Vec<(Range<usize>, Color32)> {
        find_in(text, &self.query, self.exact).into_iter().enumerate().map(|(k, r)| (r, if Some(k) == self.current { self.now } else { self.all })).collect()
    }
}

/// La letra como se compara: sin «exacto», en minúscula y sin tilde (la ñ se queda).
fn fold(c: char, exact: bool) -> char {
    if exact {
        return c;
    }
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'á' | 'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        other => other,
    }
}

/// Dónde aparece `query` en `text` (trozos en bytes, sin solaparse).
pub fn find_in(text: &str, query: &str, exact: bool) -> Vec<Range<usize>> {
    let q: Vec<char> = query.chars().map(|c| fold(c, exact)).collect();
    if q.is_empty() {
        return Vec::new();
    }
    let t: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + q.len() <= t.len() {
        if (0..q.len()).all(|k| fold(t[i + k].1, exact) == q[k]) {
            let end = t.get(i + q.len()).map(|(b, _)| *b).unwrap_or(text.len());
            out.push(t[i].0..end);
            i += q.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Todas las apariciones en las celdas, en orden.
pub fn find_all<'a>(texts: impl Iterator<Item = &'a str>, query: &str, exact: bool) -> Vec<Hit> {
    texts.enumerate().flat_map(|(cell, t)| find_in(t, query, exact).into_iter().map(move |range| Hit { cell, range })).collect()
}

/// `text` con los trozos `ranges` (en orden y sin solaparse) cambiados por `with`.
pub fn replace_ranges(text: &str, ranges: &[Range<usize>], with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for r in ranges {
        out.push_str(&text[last..r.start]);
        out.push_str(with);
        last = r.end;
    }
    out.push_str(&text[last..]);
    out
}

/// Posición en caracteres de un índice en bytes (el cursor del editor cuenta caracteres).
pub fn char_index(text: &str, byte: usize) -> usize {
    text.get(..byte).map(|s| s.chars().count()).unwrap_or_else(|| text.chars().count())
}

/// El primer resultado en la celda `cell` o después (si no hay, el primero de todos).
pub fn first_from(hits: &[Hit], cell: usize) -> usize {
    hits.iter().position(|h| h.cell >= cell).unwrap_or(0)
}

/// El primer resultado que empieza después de `byte` en la celda `cell` (o en una celda
/// posterior); si no hay, vuelve al principio.
pub fn next_after(hits: &[Hit], cell: usize, byte: usize) -> usize {
    hits.iter().position(|h| h.cell > cell || (h.cell == cell && h.range.start >= byte)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busca_sin_distinguir_mayusculas_ni_tildes() {
        assert_eq!(find_in("integrate(x^2, x) + X^2", "x^2", false), vec![10..13, 20..23]);
        assert_eq!(find_in("integrate(x^2, x) + X^2", "x^2", true), vec![10..13]);
        // «funcion» encuentra «Función» (con tilde: los trozos son en bytes)
        let t = "La Función f";
        let r = find_in(t, "funcion", false);
        assert_eq!(r.len(), 1);
        assert_eq!(&t[r[0].clone()], "Función");
        assert!(find_in(t, "funcion", true).is_empty());
        // la ñ no es una n
        assert!(find_in("año", "ano", false).is_empty());
        // sin solaparse
        assert_eq!(find_in("aaaa", "aa", false), vec![0..2, 2..4]);
        assert!(find_in("abc", "", false).is_empty());
    }

    #[test]
    fn reemplaza_y_cuenta_caracteres() {
        let t = "x^2 + sen(x^2)";
        let r = find_in(t, "x^2", false);
        assert_eq!(replace_ranges(t, &r, "t"), "t + sen(t)");
        assert_eq!(char_index("Función f", 9), 8);
        let hits = find_all(["a x", "b", "x x"].into_iter(), "x", false);
        assert_eq!(hits.len(), 3);
        assert_eq!(first_from(&hits, 1), 1);
        assert_eq!(next_after(&hits, 2, 1), 2);
        assert_eq!(next_after(&hits, 2, 3), 0);
    }
}
