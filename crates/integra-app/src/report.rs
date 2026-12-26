//! Exportar el cuaderno a PDF: títulos y textos, cada cálculo con lo que se escribió y sus
//! resultados como dibujo vectorial (las fórmulas y las gráficas salen igual que en
//! pantalla, nítidas a cualquier tamaño). Cabecera «SifG22 | Integra» con el título y pie
//! con «Hoja n de m».

use std::path::Path;

use eframe::egui::{self, epaint::ClippedShape, pos2, vec2, Color32, Pos2, Rect, Vec2};
use integra_core::expr::Expr;
use integra_core::layout;
use integra_core::markup::{self, LineKind};
use integra_core::notebook::CellKind;

use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::pdf::{self, Font, Info, Pdf, Picture, Place};
use crate::plotview::{self, PlotView};
use crate::richtext;
use crate::theme::Palette;

const ML: f32 = 50.0;
const MR: f32 = 50.0;
const TOP: f32 = 78.0;
const GUTTER: f32 = 36.0;

const INK: Color32 = Color32::from_rgb(0x1E, 0x22, 0x2A);
const DIM: Color32 = Color32::from_rgb(0x7A, 0x82, 0x90);
const NOTE: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x00);
const ERROR: Color32 = Color32::from_rgb(0xB0, 0x24, 0x24);
const CODE_BG: Color32 = Color32::from_rgb(0xF2, 0xF4, 0xF7);
const CODE: Color32 = Color32::from_rgb(0x2B, 0x3A, 0x55);
const ACCENT: Color32 = Color32::from_rgb(0x2F, 0x6F, 0xE0);

/// Pinta con un pintor de egui sin ventana y devuelve las figuras (como en Voltio).
fn offscreen(ctx: &egui::Context, size: Vec2, mut paint: impl FnMut(&egui::Painter)) -> Vec<ClippedShape> {
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size.max(vec2(1.0, 1.0)))), ..Default::default() };
    ctx.run(input, |ctx| {
        let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
        paint(&painter);
    })
    .shapes
}

/// Como `offscreen`, pero con un `Ui` de `width` puntos de ancho (para texto que se parte en
/// líneas). Devuelve también lo que ocupó.
fn offscreen_ui(ctx: &egui::Context, width: f32, mut add: impl FnMut(&mut egui::Ui)) -> (Vec<ClippedShape>, Vec2) {
    let mut used = Vec2::ZERO;
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 3000.0))), ..Default::default() };
    let shapes = ctx
        .run(input, |ctx| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                // El panel ocupa toda la «pantalla»: se mide solo lo de dentro.
                let r = ui.vertical(|ui| add(ui)).response.rect;
                used = vec2(r.right(), r.bottom());
            });
        })
        .shapes;
    (shapes, used)
}

/// Cómo se exporta a PDF (se elige en la ventanita de Exportar a PDF y se recuerda).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfOptions {
    /// A3 (si no, A4).
    pub a3: bool,
    /// Apaisado (si no, vertical).
    pub landscape: bool,
    /// Con lo que se escribe en las celdas de cálculo (si no, solo los resultados).
    pub inputs: bool,
    /// Índice con los títulos y secciones (y su hoja) al principio.
    pub toc: bool,
    /// Abrirlo al terminar.
    pub open: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        PdfOptions { a3: false, landscape: false, inputs: true, toc: false, open: true }
    }
}

impl PdfOptions {
    /// Ancho y alto de la hoja en puntos.
    pub fn size(&self) -> (f32, f32) {
        let (w, h) = if self.a3 { (841.89, 1190.55) } else { (595.28, 841.89) };
        if self.landscape {
            (h, w)
        } else {
            (w, h)
        }
    }
}

struct Writer<'a> {
    app: &'a App,
    w: f32,
    h: f32,
    opts: PdfOptions,
    /// Hoja de cada título y sección (en el orden del cuaderno), para el índice.
    heading_pages: Vec<usize>,
    ctx: egui::Context,
    pdf: Pdf,
    y: f32,
    pages: usize,
    total: usize,
    title: String,
    brand: Option<usize>,
    icon: Option<usize>,
    plots: std::collections::HashMap<(u64, usize), PlotView>,
}

impl Writer<'_> {
    fn bottom(&self) -> f32 {
        self.h - 52.0
    }

    /// Índice al principio: cada título y sección con su hoja (con `pages`, las de la primera
    /// pasada; sin ellas, el mismo sitio en blanco, para que todo quede igual de largo).
    fn toc(&mut self, pages: Option<&[usize]>) {
        let entries = toc_entries(self.app);
        if entries.is_empty() {
            return;
        }
        self.y += 4.0;
        self.paragraph(Font::Bold, 19.0, "Índice", INK, ML, self.width(), 26.0);
        self.y += 6.0;
        let right = self.w - MR;
        for (k, (level, text)) in entries.iter().enumerate() {
            let (font, size) = match level {
                0 => (Font::Bold, 11.5),
                1 => (Font::Regular, 11.0),
                _ => (Font::Regular, 10.0),
            };
            let x = ML + *level as f32 * 16.0;
            self.ensure(16.0);
            let base = self.y + size;
            let page = pages.and_then(|p| p.get(k)).map(|p| p.to_string()).unwrap_or_default();
            let pw = pdf::text_width(Font::Regular, size, "000");
            let label = pdf::ellipsize(font, size, text, right - x - pw - 24.0);
            let tw = self.pdf.text(font, size, pos2(x, base), &label, INK, 0.0);
            // Puntos hasta el número de la hoja
            let dots_from = x + tw + 6.0;
            let dots_to = right - pw - 4.0;
            if dots_to > dots_from {
                let n = ((dots_to - dots_from) / pdf::text_width(Font::Regular, size, " .")).floor() as usize;
                self.pdf.text(Font::Regular, size, pos2(dots_to, base), &" .".repeat(n), DIM, 1.0);
            }
            self.pdf.text(Font::Regular, size, pos2(right, base), &page, INK, 1.0);
            self.y += size + 6.0;
        }
        self.new_page();
    }

    fn width(&self) -> f32 {
        self.w - ML - MR
    }

    fn new_page(&mut self) {
        self.pdf.new_page();
        self.pages += 1;
        // Cabecera
        let mut x = ML;
        if let Some(b) = self.brand {
            let h = 20.0;
            let w = h * self.pdf.image_aspect(b);
            self.pdf.image(b, Rect::from_min_size(pos2(x, 30.0), vec2(w, h)));
            x += w + 6.0;
        }
        let w = self.pdf.text(Font::Bold, 11.0, pos2(x, 45.0), "SifG22", INK, 0.0);
        x += w + 6.0;
        self.pdf.text(Font::Regular, 11.0, pos2(x, 45.0), "|", DIM, 0.0);
        x += 10.0;
        if let Some(ic) = self.icon {
            self.pdf.image(ic, Rect::from_min_size(pos2(x, 32.0), vec2(16.0, 16.0)));
            x += 20.0;
        }
        self.pdf.text(Font::Bold, 11.0, pos2(x, 45.0), "Integra", ACCENT, 0.0);
        let title = pdf::ellipsize(Font::Regular, 10.0, &self.title, 300.0);
        self.pdf.text(Font::Regular, 10.0, pos2(self.w - MR, 45.0), &title, DIM, 1.0);
        self.pdf.line(pos2(ML, 58.0), pos2(self.w - MR, 58.0), 0.6, Color32::from_rgb(0xD0, 0xD4, 0xDC));
        // Pie
        let foot = if self.total > 0 { format!("Hoja {} de {}", self.pages, self.total) } else { format!("Hoja {}", self.pages) };
        self.pdf.text(Font::Regular, 9.0, pos2(self.w / 2.0, self.h - 30.0), &foot, DIM, 0.5);
        self.y = TOP;
    }

    /// Asegura sitio para `h` puntos; si no cabe, hoja nueva.
    fn ensure(&mut self, h: f32) {
        if self.y + h > self.bottom() && self.y > TOP + 1.0 {
            self.new_page();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paragraph(&mut self, font: Font, size: f32, text: &str, color: Color32, x: f32, width: f32, line: f32) {
        for raw in text.split('\n') {
            let lines = if raw.trim().is_empty() { vec![String::new()] } else { pdf::wrap(font, size, raw, width) };
            for l in lines {
                self.ensure(line);
                self.pdf.text(font, size, pos2(x, self.y + size), &l, color, 0.0);
                self.y += line;
            }
        }
    }

    /// Dibuja las figuras de egui en (x, y), reducidas si no caben en `max_w`.
    fn shapes(&mut self, shapes: &[ClippedShape], size: Vec2, x: f32, max_w: f32) {
        let avail_h = self.bottom() - TOP;
        let mut scale = if size.x > max_w { max_w / size.x } else { 1.0 };
        if size.y * scale > avail_h {
            scale = avail_h / size.y;
        }
        self.ensure(size.y * scale);
        pdf::draw_shapes(&mut self.pdf, shapes, Place { scale, offset: vec2(x, self.y) }, Color32::WHITE);
        self.y += size.y * scale;
    }

    /// Texto con formato (negrita, cursiva, listas, fórmulas), pintado como en pantalla. Va
    /// línea a línea, para que una hoja pueda acabar entre dos.
    fn rich_text(&mut self, text: &str, width: f32) {
        let st = richtext::Style { size: 10.5, text: INK, math: INK, dim: DIM, error: ERROR, code_bg: CODE_BG, math_source: INK };
        for line in markup::parse(text) {
            if line.kind == LineKind::Blank {
                self.y += 7.0;
                continue;
            }
            let ctx = self.ctx.clone();
            let (shapes, size) = offscreen_ui(&ctx, width, |ui| richtext::line(ui, &line, &st));
            self.shapes(&shapes, size, ML, width);
        }
    }

    fn math(&mut self, value: &Expr, size: f32, color: Color32, x: f32, max_w: f32) {
        let b = layout::layout(value);
        let mut dims = Vec2::ZERO;
        let ctx = self.ctx.clone();
        let shapes = offscreen(&ctx, vec2(max_w + 20.0, 2000.0), |p| {
            let node = crate::mathview::build_wrapped(p.ctx(), &b, size, color, max_w);
            node.paint(p, pos2(0.0, node.asc), color);
            dims = vec2(node.w, node.height());
        });
        self.shapes(&shapes, dims, x, max_w);
    }

    fn plot(&mut self, key: (u64, usize), spec: &integra_core::plot::PlotSpec, x: f32, max_w: f32) {
        let w = max_w.min(self.w * 0.72);
        let h = if spec.curves.iter().any(|c| c.is_3d()) { w * 0.62 } else { w * 0.56 };
        let pal = Palette::light();
        let mut view = self.plots.remove(&key).unwrap_or_else(|| PlotView::new(spec));
        let ctx = self.ctx.clone();
        let shapes = offscreen(&ctx, vec2(w + 4.0, h + 4.0), |p| plotview::paint_any(p, Rect::from_min_size(Pos2::ZERO, vec2(w, h)), spec, &mut view, &pal));
        self.plots.insert(key, view);
        self.shapes(&shapes, vec2(w, h), x, max_w);
    }

    fn cells(&mut self) {
        let app = self.app;
        let width = self.width();
        for c in &app.cells {
            match c.kind {
                CellKind::Title | CellKind::Section | CellKind::Subsection if !c.input.trim().is_empty() => {
                    let need = match c.kind {
                        CellKind::Title => 40.0,
                        CellKind::Section => 36.0,
                        _ => 30.0,
                    };
                    self.ensure(need);
                    self.heading_pages.push(self.pages);
                    self.heading(c);
                }
                CellKind::Title | CellKind::Section | CellKind::Subsection => self.heading(c),
                CellKind::Text => {
                    if c.input.trim().is_empty() {
                        continue;
                    }
                    self.rich_text(c.input.trim_end(), width);
                    self.y += 6.0;
                }
                CellKind::Math => {
                    if c.input.trim().is_empty() {
                        continue;
                    }
                    self.math_cell(c);
                    self.y += 10.0;
                }
            }
        }
    }

    fn heading(&mut self, c: &crate::app::CellState) {
        let width = self.width();
        {
            match c.kind {
                CellKind::Title => {
                    self.ensure(40.0);
                    self.y += 4.0;
                    self.paragraph(Font::Bold, 19.0, c.input.trim(), INK, ML, width, 24.0);
                    self.y += 8.0;
                }
                CellKind::Section => {
                    self.ensure(36.0);
                    self.y += 10.0;
                    self.paragraph(Font::Bold, 14.5, c.input.trim(), INK, ML, width, 19.0);
                    self.y += 4.0;
                }
                CellKind::Subsection => {
                    self.ensure(30.0);
                    self.y += 6.0;
                    self.paragraph(Font::Bold, 12.0, c.input.trim(), INK, ML, width, 16.0);
                    self.y += 2.0;
                }
                _ => {}
            }
        }
    }

    fn math_cell(&mut self, c: &crate::app::CellState) {
        let x0 = ML + GUTTER;
        let width = self.width() - GUTTER;
        // Entrada: recuadro gris con el texto en Courier
        let size = 9.0;
        let max_chars = ((width - 12.0) / (size * 0.6)).max(10.0) as usize;
        let mut lines: Vec<String> = Vec::new();
        for raw in c.input.trim_end().split('\n') {
            let chars: Vec<char> = raw.chars().collect();
            if chars.is_empty() {
                lines.push(String::new());
            }
            for chunk in chars.chunks(max_chars) {
                lines.push(chunk.iter().collect());
            }
        }
        let line_h = 11.5;
        if !self.opts.inputs {
            // Solo los resultados.
            lines.clear();
        }
        let box_h = lines.len() as f32 * line_h + 8.0;
        // Las entradas largas se pueden partir entre hojas; las cortas, no.
        if !lines.is_empty() {
            self.ensure(box_h.min(self.bottom() - TOP));
        }
        if let (Some(n), false) = (c.count, lines.is_empty()) {
            self.pdf.text(Font::Mono, 8.0, pos2(ML, self.y + 11.0), &format!("[{n}]"), DIM, 0.0);
        }
        let mut first = true;
        let mut start = 0;
        while start < lines.len() {
            let fit = (((self.bottom() - self.y - 8.0) / line_h).floor() as usize).max(1).min(lines.len() - start);
            if !first {
                self.new_page();
            }
            first = false;
            let h = fit as f32 * line_h + 8.0;
            self.pdf.rounded(Rect::from_min_size(pos2(x0 - 4.0, self.y), vec2(width + 4.0, h)), 4.0, Some(CODE_BG), None);
            for (k, l) in lines[start..start + fit].iter().enumerate() {
                self.pdf.text(Font::Mono, size, pos2(x0 + 2.0, self.y + 4.0 + size + k as f32 * line_h), l, CODE, 0.0);
            }
            self.y += h + 4.0;
            start += fit;
        }
        let Some(res) = &c.result else { return };
        for (k, o) in res.outputs.iter().enumerate() {
            self.ensure(18.0);
            let top = self.y;
            match &o.value {
                Expr::Plot(spec) => self.plot((c.id, k), spec, x0, width),
                v => {
                    let (size, color) = if o.label == 0 { (10.5, INK) } else { (12.5, Color32::BLACK) };
                    self.math(v, size, color, x0, width);
                }
            }
            if o.label > 0 {
                // La etiqueta va a la altura del principio del resultado (si cambió de hoja, arriba).
                let ly = if self.y < top { TOP } else { top };
                self.pdf.text(Font::Mono, 8.0, pos2(ML, ly + 10.0), &format!("(%o{})", o.label), DIM, 0.0);
            }
            if let Some(n) = &o.note {
                self.y += 2.0;
                self.paragraph(Font::Regular, 9.0, &format!("Nota: {n}"), NOTE, x0, width, 12.0);
            }
            self.y += 4.0;
        }
        if let Some(e) = &res.error {
            self.paragraph(Font::Regular, 9.5, &format!("Error: {}", e.msg), ERROR, x0, width, 12.5);
        }
    }
}

/// Los títulos y secciones que salen en el índice: (nivel, texto).
fn toc_entries(app: &App) -> Vec<(u8, String)> {
    app.cells
        .iter()
        .filter(|c| c.kind.is_heading() && !c.input.trim().is_empty())
        .map(|c| (c.kind.level().unwrap_or(0), c.input.trim().lines().next().unwrap_or("").to_string()))
        .collect()
}

/// Una pasada: el PDF, cuántas hojas tiene y la hoja de cada título.
fn render(app: &App, opts: PdfOptions, total: usize, toc_pages: Option<&[usize]>) -> (Vec<u8>, usize, Vec<usize>) {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let (pw, ph) = opts.size();
    let mut pdf = Pdf::new(pw, ph);
    let brand = Picture::from_png(pdf::brand_png(false), 120).map(|p| pdf.add_image(p));
    let icon = Picture::from_rgba(64, 64, &crate::icon::icon_rgba(64)).map(|p| pdf.add_image(p));
    let title = app
        .cells
        .iter()
        .find(|c| c.kind == CellKind::Title && !c.input.trim().is_empty())
        .map(|c| c.input.trim().lines().next().unwrap_or("").to_string())
        .unwrap_or_else(|| app.file_name());
    let mut w = Writer { app, w: pw, h: ph, opts, heading_pages: Vec::new(), ctx, pdf, y: TOP, pages: 0, total, title: title.clone(), brand, icon, plots: app.plots.clone() };
    w.new_page();
    if opts.toc {
        w.toc(toc_pages);
    }
    w.cells();
    let pages = w.pages;
    let heading_pages = std::mem::take(&mut w.heading_pages);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let info = Info { title, author: String::new(), subject: "Cuaderno de Integra".into(), date: pdf_date(now) };
    (w.pdf.finish(&info), pages, heading_pages)
}

/// Fecha del PDF (D:AAAAMMDDhhmmss, en UTC) a partir de los segundos desde 1970.
fn pdf_date(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Algoritmo de días civiles (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("D:{:04}{:02}{:02}{:02}{:02}{:02}", y, m, d, rem / 3600, (rem / 60) % 60, rem % 60)
}

/// Exporta el cuaderno a PDF con las opciones de `app.prefs.pdf`. Devuelve el número de hojas.
pub fn export_pdf(app: &App, path: &Path) -> Result<usize, String> {
    let opts = app.prefs.pdf;
    // En el PDF las leyendas van como se escriben (x^4): las fuentes del PDF no tienen todos
    // los exponentes pequeños (⁴, ⁿ…) y saldrían mal.
    let pretty = crate::pretty::on();
    crate::pretty::set(false);
    // Primera pasada: cuántas hojas y dónde cae cada título; la segunda ya lo sabe.
    let (_, pages, heading_pages) = render(app, opts, 0, None);
    let (bytes, pages2, _) = render(app, opts, pages, Some(&heading_pages));
    crate::pretty::set(pretty);
    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    Ok(pages2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fecha_del_pdf() {
        assert_eq!(pdf_date(0), "D:19700101000000");
        assert_eq!(pdf_date(1_795_564_800), "D:20261125000000");
    }
}
