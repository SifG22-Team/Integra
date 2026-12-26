//! Texto con formato de las celdas de texto (ver `integra_core::markup`): **negrita**,
//! *cursiva*, `código`, fórmulas entre `$…$` y listas. El mismo código pinta la pantalla y el
//! PDF (que lo pinta con egui sin ventana y lo pasa a vectorial). Mientras se escribe, el
//! texto se ve tal cual pero coloreado (`editor_job`).

use eframe::egui::{self, text::LayoutJob, vec2, Color32, FontId, RichText};
use integra_core::markup::{self, Line, LineKind, Mark, Span};
use integra_core::{layout, parse};

use crate::theme::{text_family, Palette};

#[derive(Clone, Copy)]
pub struct Style {
    pub size: f32,
    pub text: Color32,
    pub math: Color32,
    pub dim: Color32,
    pub error: Color32,
    pub code_bg: Color32,
    /// Color de las fórmulas mientras se escribe (para distinguirlas del texto).
    pub math_source: Color32,
}

impl Style {
    pub fn of(pal: &Palette, size: f32, text: Color32) -> Style {
        Style { size, text, math: pal.math, dim: pal.text_dim, error: pal.error, code_bg: pal.button, math_source: pal.syn_function }
    }
}

/// Viñetas por nivel (todas están en las fuentes del PDF).
const BULLETS: [&str; 3] = ["•", "–", "·"];

/// Pinta todas las líneas, una debajo de otra.
pub fn show(ui: &mut egui::Ui, lines: &[Line], st: &Style) {
    // Las líneas, tan juntas como al escribirlas (sin el espacio de la interfaz entre ellas).
    ui.spacing_mut().item_spacing.y = st.size * 0.12;
    for l in lines {
        line(ui, l, st);
    }
}

/// Pinta una línea (con lo que ocupe al partirse).
pub fn line(ui: &mut egui::Ui, l: &Line, st: &Style) {
    match &l.kind {
        LineKind::Blank => {
            ui.add_space(st.size * 0.6);
        }
        LineKind::Plain => wrapped(ui, &l.spans, st),
        LineKind::Display => {
            ui.vertical_centered(|ui| {
                for s in &l.spans {
                    span(ui, s, st, 1.25);
                }
            });
        }
        LineKind::Bullet(level) | LineKind::Numbered(level, _) => {
            let marker = match &l.kind {
                LineKind::Numbered(_, n) => n.clone(),
                _ => BULLETS[*level as usize % BULLETS.len()].to_string(),
            };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(st.size * 1.3 * *level as f32);
                // Columna de la viñeta: lo que sigue se parte con sangría, debajo del texto.
                let galley = ui.painter().layout_no_wrap(marker, FontId::proportional(st.size), st.text);
                let w = (galley.size().x + st.size * 0.6).max(st.size * 1.4);
                let (r, _) = ui.allocate_exact_size(vec2(w, galley.size().y), egui::Sense::hover());
                ui.painter().galley(r.left_top() + vec2(st.size * 0.2, 0.0), galley, st.text);
                ui.vertical(|ui| wrapped(ui, &l.spans, st));
            });
        }
    }
}

fn wrapped(ui: &mut egui::Ui, spans: &[Span], st: &Style) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        if spans.is_empty() {
            ui.label(RichText::new(" ").size(st.size));
        }
        for s in spans {
            span(ui, s, st, 1.0);
        }
    });
}

fn span(ui: &mut egui::Ui, s: &Span, st: &Style, scale: f32) {
    match s {
        Span::Text { text, bold, italic } => {
            ui.label(RichText::new(text).font(FontId::new(st.size, text_family(*bold, *italic))).color(st.text));
        }
        Span::Code(c) => {
            ui.label(RichText::new(c).font(FontId::monospace(st.size * 0.9)).color(st.text).background_color(st.code_bg));
        }
        Span::Math(src) => match parse::parse_expr(src) {
            Ok(e) => {
                let size = st.size * 1.1 * scale;
                let b = layout::layout(&crate::app::preview(&e));
                let node = crate::mathview::build_wrapped(ui.ctx(), &b, size, st.math, ui.available_width().max(80.0));
                crate::mathview::show_node(ui, &node, size, st.math);
            }
            Err(_) => {
                ui.label(RichText::new(format!("${src}$")).font(FontId::monospace(st.size * 0.9)).color(st.error))
                    .on_hover_text("Esta fórmula no se entiende: escríbela como en una celda de cálculo, por ejemplo $x^2 + 1$");
            }
        },
    }
}

/// El texto tal cual, coloreado mientras se escribe: la negrita y la cursiva con su letra,
/// las fórmulas del color de las fórmulas, el código con letra de máquina y los signos del
/// formato más claros.
pub fn editor_job(text: &str, st: &Style, wrap: f32) -> LayoutJob {
    let base = egui::TextFormat { font_id: FontId::proportional(st.size), color: st.text, ..Default::default() };
    if text.is_empty() {
        return LayoutJob::simple(String::new(), base.font_id, st.text, wrap);
    }
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let mut pos = 0;
    for (r, m) in markup::marks(text) {
        if r.start > pos {
            job.append(&text[pos..r.start], 0.0, base.clone());
        }
        let mut f = base.clone();
        match m {
            Mark::Marker => f.color = st.dim,
            Mark::Text { bold, italic } => f.font_id = FontId::new(st.size, text_family(bold, italic)),
            Mark::Code => {
                f.font_id = FontId::monospace(st.size * 0.9);
                f.background = st.code_bg;
            }
            Mark::Math => f.color = st.math_source,
        }
        job.append(&text[r.clone()], 0.0, f);
        pos = r.end;
    }
    if pos < text.len() {
        job.append(&text[pos..], 0.0, base);
    }
    job
}
