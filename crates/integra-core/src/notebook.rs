//! El cuaderno: una lista de celdas (cálculo, texto, títulos). Se guarda como JSON propio
//! (`.integra`) y se pueden abrir los cuadernos `.wxm` y los `.mac` de Maxima.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CellKind {
    Math,
    Text,
    Title,
    Section,
    Subsection,
}

impl CellKind {
    pub fn name(self) -> &'static str {
        match self {
            CellKind::Math => "Cálculo",
            CellKind::Text => "Texto",
            CellKind::Title => "Título",
            CellKind::Section => "Sección",
            CellKind::Subsection => "Subsección",
        }
    }

    pub fn is_heading(self) -> bool {
        matches!(self, CellKind::Title | CellKind::Section | CellKind::Subsection)
    }

    /// Nivel del título: 0 el título, 1 la sección y 2 la subsección (las demás, ninguno).
    pub fn level(self) -> Option<u8> {
        match self {
            CellKind::Title => Some(0),
            CellKind::Section => Some(1),
            CellKind::Subsection => Some(2),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub kind: CellKind,
    pub input: String,
    /// Título plegado: lo que tiene debajo no se ve (ver `hidden_cells`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
}

impl Cell {
    pub fn math(s: &str) -> Cell {
        Cell::new(CellKind::Math, s)
    }

    pub fn new(kind: CellKind, s: &str) -> Cell {
        Cell { kind, input: s.to_string(), folded: false }
    }

    /// Un título plegado.
    pub fn folded(kind: CellKind, s: &str) -> Cell {
        Cell { kind, input: s.to_string(), folded: true }
    }
}

/// Qué celdas no se ven porque están bajo un título plegado: un título plegado oculta lo
/// que tiene debajo hasta el siguiente título de su nivel o de uno mayor (una sección
/// plegada llega hasta la siguiente sección o el siguiente título).
pub fn hidden_cells(cells: impl IntoIterator<Item = (CellKind, bool)>) -> Vec<bool> {
    let mut out = Vec::new();
    // Nivel del título plegado que está ocultando, si hay alguno.
    let mut fold: Option<u8> = None;
    for (kind, folded) in cells {
        let level = kind.level();
        if let (Some(f), Some(l)) = (fold, level) {
            if l <= f {
                fold = None;
            }
        }
        out.push(fold.is_some());
        if fold.is_none() && folded {
            fold = level;
        }
    }
    out
}

/// Dónde acaba la sección del título `i`: la primera celda que ya no es suya (la del
/// siguiente título de su nivel o de uno mayor, o el final). Si `i` no es un título, `i + 1`.
pub fn section_end(kinds: &[CellKind], i: usize) -> usize {
    let Some(level) = kinds.get(i).and_then(|k| k.level()) else { return i + 1 };
    (i + 1..kinds.len()).find(|&k| kinds[k].level().is_some_and(|l| l <= level)).unwrap_or(kinds.len())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notebook {
    /// Versión del formato.
    #[serde(default = "version")]
    pub version: u32,
    pub cells: Vec<Cell>,
    /// El modo gráficas (solo se guarda si se ha usado).
    #[serde(default, skip_serializing_if = "Graphs::is_empty")]
    pub graphs: Graphs,
}

/// El modo gráficas de un cuaderno: lo escrito, los parámetros y el encuadre.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Graphs {
    #[serde(default)]
    pub lines: Vec<GraphLine>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<GraphParam>,
    /// x mínima, x máxima, y mínima, y máxima.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<[f64; 4]>,
}

impl Graphs {
    /// Sin nada: no se escribe en el archivo (y al leerlo vuelve igual).
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.params.is_empty() && self.view.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphLine {
    pub text: String,
    #[serde(default = "shown", skip_serializing_if = "is_shown")]
    pub visible: bool,
}

fn shown() -> bool {
    true
}

fn is_shown(v: &bool) -> bool {
    *v
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphParam {
    pub name: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
}

fn version() -> u32 {
    1
}

impl Default for Notebook {
    fn default() -> Self {
        Notebook { version: 1, cells: vec![Cell::math("")], graphs: Default::default() }
    }
}

impl Notebook {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    pub fn from_json(s: &str) -> Result<Notebook, String> {
        let mut nb: Notebook = serde_json::from_str(s).map_err(|e| format!("el archivo no es un cuaderno de Integra válido: {e}"))?;
        if nb.cells.is_empty() {
            nb.cells.push(Cell::math(""));
        }
        Ok(nb)
    }

    /// Abre un archivo según su extensión (.integra, .wxm, .mac).
    pub fn from_file_text(name: &str, text: &str) -> Result<Notebook, String> {
        let lower = name.to_lowercase();
        if lower.ends_with(".wxm") {
            return Ok(from_wxm(text));
        }
        if lower.ends_with(".mac") || lower.ends_with(".max") {
            return Ok(from_mac(text));
        }
        Notebook::from_json(text)
    }

    /// Abre un archivo a partir de sus bytes (los .wxmx son zip).
    pub fn from_file_bytes(name: &str, bytes: &[u8]) -> Result<Notebook, String> {
        if name.to_lowercase().ends_with(".wxmx") {
            return crate::maxima::from_wxmx(bytes);
        }
        let text = String::from_utf8_lossy(bytes);
        Notebook::from_file_text(name, &text)
    }

    /// Títulos para el índice: (celda, nivel, texto).
    pub fn outline(&self) -> Vec<(usize, u8, String)> {
        self.cells
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let level = match c.kind {
                    CellKind::Title => 0,
                    CellKind::Section => 1,
                    CellKind::Subsection => 2,
                    _ => return None,
                };
                let text = c.input.lines().next().unwrap_or("").trim().to_string();
                Some((i, level, if text.is_empty() { "(sin título)".into() } else { text }))
            })
            .collect()
    }

    /// Qué celdas no se ven por estar bajo un título plegado.
    pub fn hidden(&self) -> Vec<bool> {
        hidden_cells(self.cells.iter().map(|c| (c.kind, c.folded)))
    }

    /// Exporta a LaTeX: los títulos como secciones, el texto tal cual y el cálculo con
    /// su resultado (los resultados los pasa quien llama, celda a celda).
    pub fn to_latex(&self, results: &[Vec<String>]) -> String {
        let mut s = String::from("\\documentclass[a4paper,11pt]{article}\n\\usepackage[utf8]{inputenc}\n\\usepackage[spanish]{babel}\n\\usepackage{amsmath,amssymb}\n\\begin{document}\n\n");
        for (i, c) in self.cells.iter().enumerate() {
            let text = escape_latex(c.input.trim());
            match c.kind {
                CellKind::Title => s.push_str(&format!("\\title{{{text}}}\n\\date{{}}\n\\maketitle\n\n")),
                CellKind::Section => s.push_str(&format!("\\section{{{text}}}\n\n")),
                CellKind::Subsection => s.push_str(&format!("\\subsection{{{text}}}\n\n")),
                CellKind::Text => s.push_str(&format!("{}\n\n", crate::markup::to_latex(c.input.trim()))),
                CellKind::Math => {
                    if c.input.trim().is_empty() {
                        continue;
                    }
                    s.push_str(&format!("\\begin{{verbatim}}\n{}\n\\end{{verbatim}}\n", c.input.trim()));
                    for r in results.get(i).into_iter().flatten() {
                        s.push_str(&format!("\\[ {r} \\]\n"));
                    }
                    s.push('\n');
                }
            }
        }
        s.push_str("\\end{document}\n");
        s
    }
}

pub(crate) fn escape_latex(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            _ => out.push(c),
        }
    }
    out
}

/// Lee un archivo `.wxm` (texto con marcas `/* [wxMaxima: input start ] */`).
pub fn from_wxm(text: &str) -> Notebook {
    let mut cells = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let l = line.trim();
        let Some(rest) = l.strip_prefix("/* [wxMaxima: ") else { continue };
        let kind_word = rest.split_whitespace().next().unwrap_or("");
        if !rest.contains("start") {
            continue;
        }
        // Lo plegado va entre «fold start» y «fold end», justo después de su título.
        if kind_word == "fold" {
            if let Some(last) = cells.last_mut().filter(|c: &&mut Cell| c.kind.is_heading()) {
                last.folded = true;
            }
            continue;
        }
        let kind = match kind_word {
            "input" => Some(CellKind::Math),
            "comment" => Some(CellKind::Text),
            "title" => Some(CellKind::Title),
            "section" => Some(CellKind::Section),
            "subsect" | "subsection" | "subsubsect" | "heading5" | "heading6" => Some(CellKind::Subsection),
            _ => None,
        };
        let mut body = Vec::new();
        for inner in lines.by_ref() {
            let t = inner.trim();
            if t.contains("[wxMaxima: ") && t.contains(" end ") {
                break;
            }
            body.push(inner.to_string());
        }
        let Some(kind) = kind else { continue };
        let content = body.join("\n");
        let content = content.trim().to_string();
        cells.push(Cell::new(kind, &content));
    }
    if cells.is_empty() {
        cells.push(Cell::math(""));
    }
    Notebook { version: 1, cells, graphs: Default::default() }
}

/// Un `.mac` de Maxima: cada orden terminada en `;` o `$` va a su celda.
pub fn from_mac(text: &str) -> Notebook {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_comment = false;
    let mut in_string = false;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        cur.push(c);
        if in_comment {
            if c == '*' && chars.get(i + 1) == Some(&'/') {
                cur.push('/');
                i += 1;
                in_comment = false;
            }
        } else if in_string {
            if c == '"' {
                in_string = false;
            }
        } else {
            match c {
                '/' if chars.get(i + 1) == Some(&'*') => in_comment = true,
                '"' => in_string = true,
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                ';' | '$' if depth <= 0 => {
                    let s = cur.trim().to_string();
                    if !s.is_empty() {
                        cells.push(Cell::math(&s));
                    }
                    cur.clear();
                }
                _ => {}
            }
        }
        i += 1;
    }
    if !cur.trim().is_empty() {
        cells.push(Cell::math(cur.trim()));
    }
    if cells.is_empty() {
        cells.push(Cell::math(""));
    }
    Notebook { version: 1, cells, graphs: Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guardar_y_abrir() {
        let nb = Notebook { version: 1, cells: vec![Cell::new(CellKind::Title, "Hola"), Cell::math("diff(x^2, x)")], graphs: Default::default() };
        let back = Notebook::from_json(&nb.to_json()).unwrap();
        assert_eq!(back, nb);
        assert_eq!(nb.outline(), vec![(0, 0, "Hola".to_string())]);
    }

    #[test]
    fn abrir_un_wxm() {
        let wxm = "/* [wxMaxima batch file version 1] [ DO NOT EDIT BY HAND! ]*/\n\
/* [ Created with wxMaxima version 24.02.1 ] */\n\
/* [wxMaxima: title   start ]\n\
Mi práctica\n\
   [wxMaxima: title   end   ] */\n\n\
/* [wxMaxima: comment start ]\n\
Una derivada:\n\
   [wxMaxima: comment end   ] */\n\n\
/* [wxMaxima: input   start ] */\n\
diff(%e^x*sin(x), x);\n\
/* [wxMaxima: input   end   ] */\n\n\
/* [wxMaxima: input   start ] */\n\
wxplot2d(sin(x), [x, -%pi, %pi])$\n\
/* [wxMaxima: input   end   ] */\n";
        let nb = from_wxm(wxm);
        assert_eq!(nb.cells.len(), 4);
        assert_eq!(nb.cells[0], Cell::new(CellKind::Title, "Mi práctica"));
        assert_eq!(nb.cells[1].kind, CellKind::Text);
        assert_eq!(nb.cells[2].input, "diff(%e^x*sin(x), x);");
        // Todo lo que trae se evalúa sin errores.
        let mut s = crate::eval::Session::new();
        for c in nb.cells.iter().filter(|c| c.kind == CellKind::Math) {
            assert!(s.eval_cell(&c.input).error.is_none(), "{}", c.input);
        }
    }

    #[test]
    fn plegar_secciones() {
        use CellKind::*;
        let nb = Notebook {
            version: 1,
            graphs: Default::default(),
            cells: vec![
                Cell::folded(Title, "Práctica"), // 0: oculta todo lo demás
                Cell::folded(Section, "Uno"),    // 1
                Cell::math("1"),                 // 2
                Cell::new(Subsection, "Uno.a"),  // 3
                Cell::math("2"),                 // 4
                Cell::new(Section, "Dos"),       // 5
                Cell::math("3"),                 // 6
            ],
        };
        assert_eq!(nb.hidden(), vec![false, true, true, true, true, true, true]);
        let mut nb2 = nb.clone();
        nb2.cells[0].folded = false;
        // La sección plegada llega hasta la siguiente sección (no se para en la subsección).
        assert_eq!(nb2.hidden(), vec![false, false, true, true, true, false, false]);
        nb2.cells[1].folded = false;
        nb2.cells[3].folded = true;
        assert_eq!(nb2.hidden(), vec![false, false, false, false, true, false, false]);
        // Plegar una celda que no es un título no oculta nada.
        nb2.cells[3].folded = false;
        nb2.cells[2].folded = true;
        assert!(nb2.hidden().iter().all(|h| !h));
        let kinds: Vec<CellKind> = nb.cells.iter().map(|c| c.kind).collect();
        assert_eq!(section_end(&kinds, 0), 7);
        assert_eq!(section_end(&kinds, 1), 5);
        assert_eq!(section_end(&kinds, 3), 5);
        assert_eq!(section_end(&kinds, 4), 5);
        // Se guarda en el .integra; los cuadernos de antes (sin «folded») se siguen abriendo.
        let json = nb.to_json();
        assert_eq!(Notebook::from_json(&json).unwrap(), nb);
        assert_eq!(json.matches("folded").count(), 2);
        let old = Notebook::from_json(r#"{"version":1,"cells":[{"kind":"section","input":"S"},{"kind":"math","input":"x"}]}"#).unwrap();
        assert!(!old.cells[0].folded);
    }

    #[test]
    fn el_modo_graficas_se_guarda_exacto() {
        // Números cualesquiera (los de acercar con la rueda) vuelven idénticos del JSON.
        let mut v = -10.0f64;
        let mut nb = Notebook::default();
        for _ in 0..3000 {
            v = v * 0.998_123_456_789 + 0.000_123_456_7;
            nb.graphs = Graphs { lines: vec![GraphLine { text: "x^2".into(), visible: false }], params: vec![GraphParam { name: "a".into(), value: v, min: v - 1.0, max: v * 3.1 }], view: Some([v, -v, v / 3.0, v * 7.7]) };
            assert_eq!(Notebook::from_json(&nb.to_json()).unwrap(), nb);
        }
        // Lo vacío no se escribe.
        nb.graphs = Graphs::default();
        assert!(!nb.to_json().contains("graphs"));
    }

    #[test]
    fn abrir_un_wxm_con_secciones_plegadas() {
        let wxm = "/* [wxMaxima batch file version 1] [ DO NOT EDIT BY HAND! ]*/
/* [wxMaxima: section start ]
Plegada
   [wxMaxima: section end   ] */

/* [wxMaxima: fold    start ] */
/* [wxMaxima: input   start ] */
x: 2;
/* [wxMaxima: input   end   ] */

/* [wxMaxima: comment start ]
Texto escondido
   [wxMaxima: comment end   ] */
/* [wxMaxima: fold    end   ] */

/* [wxMaxima: section start ]
Abierta
   [wxMaxima: section end   ] */

/* [wxMaxima: input   start ] */
x^2;
/* [wxMaxima: input   end   ] */
";
        let nb = from_wxm(wxm);
        assert_eq!(
            nb.cells,
            vec![Cell::folded(CellKind::Section, "Plegada"), Cell::math("x: 2;"), Cell::new(CellKind::Text, "Texto escondido"), Cell::new(CellKind::Section, "Abierta"), Cell::math("x^2;")]
        );
        assert_eq!(nb.hidden(), vec![false, true, true, false, false]);
    }

    #[test]
    fn abrir_un_mac() {
        let nb = from_mac("a: 3$ /* comentario; con punto y coma */ f(x) := x^2;\nf(a);");
        assert_eq!(nb.cells.len(), 3);
    }
}
