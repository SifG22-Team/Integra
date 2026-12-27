//! Modo gráficas: una calculadora gráfica dentro de Integra (lo que se escribe se entiende en
//! `integra_core::explore`). A la izquierda, una línea por cosa que se dibuja (con su color,
//! que al pulsarlo la oculta o la enseña) y los deslizadores de los parámetros; a la derecha,
//! el lienzo, que se mueve arrastrando y se acerca con la rueda. Los puntos notables (raíces,
//! máximos, mínimos, cortes) se marcan y dicen sus coordenadas al pasar el ratón.

use std::time::Instant;

use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Key, PointerButton, Pos2, Rect, RichText, Sense, Shape, Stroke};
use integra_core::explore::{self, Board, DragTarget, Figure, Kind, Notable, Rule};
use integra_core::notebook::{GraphLine, GraphParam, Graphs};
use integra_core::{numeric, plot};

use crate::icons::{self, Icon};
use crate::plotview::{fmt, nice_step, tick_label};
use crate::theme::Palette;

pub struct Line {
    pub text: String,
    pub visible: bool,
    pub color: usize,
}

pub struct Param {
    pub name: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    /// Se está moviendo solo (▶).
    pub playing: bool,
    dir: f64,
    /// La línea que le dio su valor de partida («a = 3»), tal como estaba escrita.
    source: Option<String>,
}

/// Lo escrito y los valores de los parámetros con que se entendió por última vez.
type BuildKey = (Vec<String>, Vec<(String, f64)>);

/// Lo que hay que hacer fuera del modo gráficas (lo pide el lienzo o su menú).
pub enum Action {
    SavePng(Rect),
    SaveSvg,
    /// Copiar texto al portapapeles y mostrar un aviso en la barra de estado.
    Copy(String, String),
    /// Llevar una orden al cuaderno y mostrar un aviso.
    ToNotebook(String, String),
}

/// Lo que se rellena de una línea.
#[derive(Clone, Default)]
enum Fill {
    #[default]
    None,
    /// Trozos de la curva entre a y b (se rellena hasta el eje x).
    Under(Vec<Vec<(f64, f64)>>),
    /// Rectángulos (x0, x1, y0, y1) donde se cumple la desigualdad.
    Cells(Vec<[f64; 4]>),
}

/// Cómo se pinta lo escrito en una línea: con los colores de las celdas y, si así se ha
/// elegido, las potencias como x² (la que tiene el cursor encima se ve tal cual, con su `^`).
fn line_layouter<'a>(ui: &egui::Ui, id: egui::Id, pal: &'a Palette) -> impl FnMut(&egui::Ui, &str, f32) -> std::sync::Arc<egui::Galley> + 'a {
    let cursor = if ui.memory(|m| m.has_focus(id)) { egui::TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index) } else { None };
    move |ui: &egui::Ui, s: &str, _wrap: f32| {
        let job = crate::highlight::job(s, FontId::monospace(14.0), pal, cursor, crate::pretty::on());
        ui.fonts(|f| f.layout_job(job))
    }
}

/// El color de una curva, transparente (para rellenar).
fn tint(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Rellena entre la poligonal `pts` y la horizontal `base` (pantalla).
fn fill_under(painter: &egui::Painter, pts: &[Pos2], base: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(a.x, base), color);
        mesh.colored_vertex(a, color);
        mesh.colored_vertex(b, color);
        mesh.colored_vertex(pos2(b.x, base), color);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    if !mesh.vertices.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// Encuadre de partida: x de −10 a 10 (y lo que corresponda con la misma escala).
const HOME: [f64; 4] = [-10.0, 10.0, -6.0, 6.0];

pub struct Explorer {
    pub lines: Vec<Line>,
    pub params: Vec<Param>,
    /// x mínima, x máxima, y mínima, y máxima.
    pub view: [f64; 4],
    /// Misma escala en los dos ejes (como en papel cuadriculado).
    pub equal: bool,
    pub notable: bool,
    pub new_text: String,
    pub focus_new: bool,
    next_color: usize,
    board: Board,
    built: Option<BuildKey>,
    version: u64,
    /// Puntos de cada línea y puntos notables, para el encuadre y la versión con que se hicieron.
    cache_key: Option<([u64; 4], u64, u32)>,
    samples: Vec<Vec<Vec<(f64, f64)>>>,
    /// Curva secundaria de cada línea (p. ej. el polinomio de Taylor frente a la función original).
    aux_samples: Vec<Vec<Vec<(f64, f64)>>>,
    /// Lo que se rellena de cada línea: el área bajo la curva o las casillas de una región.
    fills: Vec<Fill>,
    /// Rótulo de cada línea en el lienzo («∫ = 1/3», «m = 2», «T5»…), con dónde va.
    labels: Vec<Option<((f64, f64), String)>>,
    notables: Vec<(Notable, usize)>,
    /// Punto notable bajo el ratón al abrir el menú contextual.
    context_notable: Option<Notable>,
    /// Punto que se está arrastrando ahora mismo en el lienzo.
    dragging: Option<(usize, DragTarget)>,
    last_frame: Option<Instant>,
    /// Dónde está el lienzo en la ventana (para guardarlo como imagen desde la barra).
    pub canvas: Rect,
    /// Sin los controles ni las coordenadas del ratón: mientras se guarda como imagen.
    pub clean: bool,
}

impl Default for Explorer {
    fn default() -> Self {
        Explorer::new()
    }
}

impl Explorer {
    pub fn new() -> Explorer {
        Explorer {
            lines: Vec::new(),
            params: Vec::new(),
            view: HOME,
            equal: true,
            notable: true,
            new_text: String::new(),
            focus_new: false,
            next_color: 0,
            board: Board::default(),
            built: None,
            version: 0,
            cache_key: None,
            samples: Vec::new(),
            aux_samples: Vec::new(),
            fills: Vec::new(),
            labels: Vec::new(),
            notables: Vec::new(),
            context_notable: None,
            dragging: None,
            last_frame: None,
            canvas: Rect::NOTHING,
            clean: false,
        }
    }

    pub fn load(g: &Graphs) -> Explorer {
        let mut e = Explorer::new();
        for l in &g.lines {
            e.add_line(&l.text);
            if let Some(last) = e.lines.last_mut() {
                last.visible = l.visible;
            }
        }
        e.params = g.params.iter().map(|p| Param { name: p.name.clone(), value: p.value, min: p.min, max: p.max, playing: false, dir: 1.0, source: None }).collect();
        if let Some(v) = g.view.filter(|v| v.iter().all(|x| x.is_finite()) && v[1] > v[0] && v[3] > v[2]) {
            e.view = v;
            e.equal = false;
        }
        // Se entiende lo escrito con los deslizadores tal como se guardaron, sin tocarlos: los
        // valores de partida («a = 3») ya están puestos y no se vuelven a poner (si no, un
        // deslizador movido a 2 volvería a 3 al abrir). Se apunta de qué línea vino cada uno.
        let texts: Vec<String> = e.lines.iter().map(|l| l.text.clone()).collect();
        let values: Vec<(String, f64)> = e.params.iter().map(|p| (p.name.clone(), p.value)).collect();
        e.board = explore::build(&texts, &values);
        e.version += 1;
        for p in &mut e.params {
            if let Some((_, _, k)) = e.board.initial.iter().find(|(n, _, _)| *n == p.name) {
                p.source = e.lines.get(*k).map(|l| l.text.clone());
            }
        }
        e
    }

    /// Para guardarlo en el cuaderno (solo números finitos: el JSON no admite otros).
    pub fn saved(&self) -> Graphs {
        if self.lines.is_empty() {
            return Graphs::default();
        }
        let ok = |v: f64| if v.is_finite() { v } else { 0.0 };
        Graphs {
            lines: self.lines.iter().map(|l| GraphLine { text: l.text.clone(), visible: l.visible }).collect(),
            params: self.params.iter().map(|p| GraphParam { name: p.name.clone(), value: ok(p.value), min: ok(p.min), max: ok(p.max) }).collect(),
            view: (!self.lines.is_empty() && self.view.iter().all(|v| v.is_finite())).then_some(self.view),
        }
    }

    pub fn add_line(&mut self, text: &str) {
        self.lines.push(Line { text: text.to_string(), visible: true, color: self.next_color });
        self.next_color += 1;
    }

    pub fn set_param(&mut self, name: &str, value: f64) {
        if let Some(p) = self.params.iter_mut().find(|p| p.name == name) {
            p.value = value;
        }
    }

    pub fn param_names(&self) -> Vec<&str> {
        self.params.iter().map(|p| p.name.as_str()).collect()
    }

    /// Lo que dice la línea k debajo (el valor de una integral, la ecuación de una tangente…).
    pub fn note_of(&self, k: usize) -> Option<&str> {
        self.board.items.get(k).and_then(|r| r.as_ref().ok()).and_then(|i| i.note.as_deref())
    }

    /// El error de la línea k, si lo tiene.
    pub fn error_of(&self, k: usize) -> Option<&str> {
        self.board.items.get(k).and_then(|r| r.as_ref().err()).map(|s| s.as_str())
    }

    pub fn errors(&self) -> usize {
        self.board.items.iter().filter(|r| r.is_err()).count()
    }

    /// Lo que se dibuja de la línea k.
    pub fn figure(&self, k: usize) -> Option<&Figure> {
        self.board.items.get(k).and_then(|r| r.as_ref().ok()).map(|i| &i.figure)
    }

    /// El nombre de la función definida en la línea k (`f(x) := …`), si lo tiene.
    pub fn name_of(&self, k: usize) -> Option<&str> {
        self.board.items.get(k).and_then(|r| r.as_ref().ok()).and_then(|i| i.name.as_deref())
    }

    /// Si el punto de la línea k se puede arrastrar, qué modifica al moverlo.
    pub fn drag_of(&self, k: usize) -> Option<&DragTarget> {
        self.board.items.get(k).and_then(|r| r.as_ref().ok()).and_then(|i| i.drag.as_ref())
    }

    /// Coordenadas del punto arrastrable de la línea k, si existe.
    fn draggable_point(&self, k: usize) -> Option<(f64, f64)> {
        match self.figure(k)? {
            Figure::Points(p) if p.len() == 1 => Some(p[0]),
            Figure::Tangent { a, y, .. } | Figure::Taylor { a, y, .. } => Some((*a, *y)),
            _ => None,
        }
    }

    /// Punto arrastrable más cercano al puntero dentro de 11 píxeles.
    fn draggable_at(&self, pos: Pos2, rect: Rect, v: [f64; 4]) -> Option<(usize, DragTarget)> {
        let sx = |x: f64| rect.left() + ((x - v[0]) / (v[1] - v[0])) as f32 * rect.width();
        let sy = |y: f64| rect.bottom() - ((y - v[2]) / (v[3] - v[2])) as f32 * rect.height();
        (0..self.lines.len())
            .filter(|&k| self.lines[k].visible)
            .filter_map(|k| {
                let target = self.drag_of(k)?.clone();
                let (px, py) = self.draggable_point(k)?;
                let q = pos2(sx(px), sy(py));
                let d = pos.distance(q);
                (rect.contains(q) && d < 11.0).then_some((d, k, target))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, k, target)| (k, target))
    }

    /// Valor de la función de la línea k en x.
    pub fn value_at(&self, k: usize, x: f64) -> Option<f64> {
        match self.figure(k)? {
            Figure::Function(f) => numeric::eval_at(f, "x", x),
            _ => None,
        }
    }

    /// Puntos notables que se ven ahora, con la línea de cada uno.
    pub fn notables(&self) -> &[(Notable, usize)] {
        &self.notables
    }

    /// Vuelve a entender lo escrito si ha cambiado algo (y crea los deslizadores que falten).
    pub fn rebuild(&mut self) {
        for _ in 0..3 {
            let texts: Vec<String> = self.lines.iter().map(|l| l.text.clone()).collect();
            let values: Vec<(String, f64)> = self.params.iter().map(|p| (p.name.clone(), p.value)).collect();
            let key = (texts.clone(), values.clone());
            if self.built.as_ref() == Some(&key) {
                return;
            }
            self.board = explore::build(&texts, &values);
            self.built = Some(key);
            self.version += 1;
            let mut changed = false;
            // Valores de partida escritos («a = 3»): se ponen al escribirlos o cambiarlos.
            for (name, v, k) in self.board.initial.clone() {
                let src = self.lines.get(k).map(|l| l.text.clone());
                match self.params.iter_mut().find(|p| p.name == name) {
                    Some(p) => {
                        if p.source != src {
                            p.value = v;
                            p.min = p.min.min(v);
                            p.max = p.max.max(v);
                            p.source = src;
                            changed = true;
                        }
                    }
                    None => {
                        self.params.push(Param { name, value: v, min: (-5f64).min(v), max: 5f64.max(v), playing: false, dir: 1.0, source: src });
                        changed = true;
                    }
                }
            }
            for name in self.board.params.clone() {
                if !self.params.iter().any(|p| p.name == name) {
                    self.params.push(Param { name, value: 1.0, min: -5.0, max: 5.0, playing: false, dir: 1.0, source: None });
                    changed = true;
                }
            }
            // Los deslizadores de nombres que ya no se usan, fuera.
            let before = self.params.len();
            let texts_now = &texts;
            self.params.retain(|p| explore::mentioned(texts_now, &p.name));
            changed |= self.params.len() != before;
            if !changed {
                return;
            }
        }
    }

    pub fn reset_view(&mut self) {
        self.view = HOME;
        self.equal = true;
    }

    /// Encuadra lo que se dibuja: x de las curvas que tienen límites (puntos, paramétricas) o
    /// la de ahora, e y de lo que valen las funciones ahí.
    pub fn fit(&mut self) {
        let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut ys: Vec<f64> = Vec::new();
        for (k, l) in self.lines.iter().enumerate() {
            if !l.visible {
                continue;
            }
            match self.figure(k) {
                Some(Figure::Points(p)) => {
                    for (x, y) in p {
                        x0 = x0.min(*x);
                        x1 = x1.max(*x);
                        ys.push(*y);
                    }
                }
                Some(Figure::Parametric { x, y, t0, t1 }) => {
                    for seg in plot::sample_parametric(x, y, "t", *t0, *t1, 300) {
                        for (a, b) in seg {
                            x0 = x0.min(a);
                            x1 = x1.max(a);
                            ys.push(b);
                        }
                    }
                }
                Some(Figure::Area { a, b, .. } | Figure::Quadrature { a, b, .. }) => {
                    x0 = x0.min(a.min(*b));
                    x1 = x1.max(a.max(*b));
                    ys.push(0.0);
                }
                _ => {}
            }
        }
        if !(x0.is_finite() && x1.is_finite() && x1 > x0) {
            (x0, x1) = (self.view[0], self.view[1]);
        } else {
            let pad = (x1 - x0).max(1e-9) * 0.08;
            (x0, x1) = (x0 - pad, x1 + pad);
        }
        for (k, l) in self.lines.iter().enumerate() {
            if let (true, Some(Figure::Function(f) | Figure::Area { f, .. } | Figure::Quadrature { f, .. } | Figure::Tangent { f, .. } | Figure::Taylor { f, .. })) = (l.visible, self.figure(k)) {
                for seg in plot::sample_function(f, "x", x0, x1, 400) {
                    ys.extend(seg.iter().map(|p| p.1));
                }
            }
        }
        let (y0, y1) = if ys.is_empty() {
            (self.view[2], self.view[3])
        } else {
            let segs = vec![ys.iter().map(|y| (0.0, *y)).collect::<Vec<_>>()];
            plot::auto_y_range(&segs)
        };
        self.view = [x0, x1, y0, y1];
        self.equal = false;
    }

    // -----------------------------------------------------------------------
    // Lista de la izquierda
    // -----------------------------------------------------------------------

    /// La lista, los deslizadores y los botones. Devuelve si ha cambiado algo que se guarda y
    /// lo que se haya pedido.
    pub fn side_ui(&mut self, ui: &mut egui::Ui, pal: &Palette, marks: &mut Vec<(&'static str, Rect)>) -> bool {
        let mut changed = false;
        // Arriba, siempre a la vista: la línea nueva, en una caja grande (como la entrada de una
        // calculadora). Los botones de la vista y «Al cuaderno» están en la barra de herramientas.
        ui.add_space(8.0);
        let id = ui.id().with("linea-nueva");
        let focused = ui.memory(|m| m.has_focus(id));
        egui::Frame::default().fill(pal.cell).corner_radius(10.0).stroke(Stroke::new(1.2_f32, if focused { pal.accent } else { pal.field_border })).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // (el campo mide su ancho más sus márgenes: si no se descuentan, el panel crece solo)
                let field_w = ui.available_width() - 26.0 - 4.0 - 12.0;
                let mut layouter = line_layouter(ui, id, pal);
                let te = egui::TextEdit::singleline(&mut self.new_text).id(id).frame(false).desired_width(field_w).margin(egui::Margin::symmetric(6, 7)).font(FontId::monospace(14.5)).hint_text("x^2, sin(a x), (1, 2)…").layouter(&mut layouter);
                let resp = ui.add(te);
                marks.push(("graficas:nueva", resp.rect));
                if self.focus_new {
                    resp.request_focus();
                    self.focus_new = false;
                }
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let add = ui.add_enabled_ui(!self.new_text.trim().is_empty(), |ui| icons::mini_button(ui, pal, Icon::Plus, false).on_hover_text("Añadirlo (Intro)")).inner.clicked();
                if (enter || add) && !self.new_text.trim().is_empty() {
                    let t = std::mem::take(&mut self.new_text);
                    self.add_line(t.trim());
                    self.focus_new = true;
                    changed = true;
                }
            });
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut add: Option<&str> = None;
            if self.lines.is_empty() {
                // Sin nada todavía: unas cuantas cosas para empezar con un clic.
                ui.label(RichText::new("Una cosa por línea: funciones, ecuaciones, puntos… Las letras sueltas (a, b, k) son parámetros con deslizador.").size(12.0).color(pal.text_dim));
                ui.add_space(8.0);
                ui.label(RichText::new("Prueba con").size(11.5).color(pal.label));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                    for e in ["x^2 - 1", "sin(a*x)", "x^2 + y^2 = 9", "tangente(x^2, a)", "area(sin(x), 0, pi)"] {
                        if icons::tool_button_h(ui, pal, icons::Lead::None, e, icons::Tone::Normal, 24.0).on_hover_text("Pulsa para dibujarlo").clicked() {
                            add = Some(e);
                        }
                    }
                });
                ui.add_space(10.0);
            }
            // Cada línea, en su tarjeta: el color (que la oculta o la enseña), lo escrito y, debajo,
            // lo que se ha entendido o el error.
            let mut remove = None;
            for k in 0..self.lines.len() {
                let color = pal.curves[self.lines[k].color % pal.curves.len()];
                let failed = matches!(self.board.items.get(k), Some(Err(_)));
                let edge = if failed { pal.error.linear_multiply(0.55) } else { pal.cell_border };
                egui::Frame::default().fill(pal.cell).corner_radius(9.0).stroke(Stroke::new(1.0_f32, edge)).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let field_w = ui.available_width() - 18.0 - 26.0 - 8.0 - 8.0;
                        let (r, resp) = ui.allocate_exact_size(vec2(18.0, 24.0), Sense::click());
                        let c = r.center();
                        if self.lines[k].visible {
                            ui.painter().circle_filled(c, 6.5, color);
                        } else {
                            ui.painter().circle_stroke(c, 6.0, Stroke::new(1.6_f32, color));
                        }
                        let resp = resp.on_hover_text(if self.lines[k].visible { "Ocultar" } else { "Enseñar" });
                        if k == 0 {
                            marks.push(("graficas:color0", r));
                        }
                        if resp.clicked() {
                            self.lines[k].visible = !self.lines[k].visible;
                            changed = true;
                        }
                        let id = ui.id().with(("linea", k));
                        let mut layouter = line_layouter(ui, id, pal);
                        let te = egui::TextEdit::singleline(&mut self.lines[k].text).id(id).frame(false).desired_width(field_w).margin(egui::Margin::symmetric(4, 5)).font(FontId::monospace(14.0)).layouter(&mut layouter);
                        if ui.add(te).changed() {
                            changed = true;
                        }
                        if icons::mini_button(ui, pal, Icon::Trash, true).on_hover_text("Quitar").clicked() {
                            remove = Some(k);
                        }
                    });
                    let note = match self.board.items.get(k) {
                        Some(Err(e)) => Some((e.clone(), pal.error)),
                        Some(Ok(item)) => item.note.as_ref().map(|n| (crate::pretty::shown(n), pal.text_dim)),
                        None => None,
                    };
                    if let Some((text, ink)) = note {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(22.0);
                            ui.label(RichText::new(text).size(12.0).color(ink));
                        });
                        ui.add_space(2.0);
                    }
                });
                ui.add_space(1.0);
            }
            if let Some(k) = remove {
                self.lines.remove(k);
                changed = true;
            }
            // Deslizadores: nombre = valor, el deslizador a todo lo ancho y, debajo, los extremos.
            if !self.params.is_empty() {
                ui.add_space(10.0);
                icons::header(ui, pal, icons::Lead::Icon(Icon::Sliders), "Parámetros");
                ui.add_space(2.0);
                for p in &mut self.params {
                    egui::Frame::default().fill(pal.cell).corner_radius(9.0).stroke(Stroke::new(1.0_f32, pal.cell_border)).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                        let inner_w = ui.available_width();
                        let step = ((p.max - p.min) / 200.0).max(1e-6);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(RichText::new(&p.name).monospace().size(14.5).strong());
                            ui.label(RichText::new("=").size(13.0).color(pal.text_dim));
                            changed |= ui.add(egui::DragValue::new(&mut p.value).speed(step).max_decimals(3)).on_hover_text("Arrastra o escribe un valor").changed();
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let icon = if p.playing { Icon::Stop } else { Icon::Play };
                                if icons::mini_button(ui, pal, icon, false).on_hover_text(if p.playing { "Parar" } else { "Moverlo solo, de un extremo al otro" }).clicked() {
                                    p.playing = !p.playing;
                                }
                            });
                        });
                        ui.spacing_mut().slider_width = (inner_w - 2.0).max(50.0);
                        let r = ui.add(egui::Slider::new(&mut p.value, p.min..=p.max).clamping(egui::SliderClamping::Never).step_by(step).show_value(false));
                        if r.hovered() {
                            let (dy, shift) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.shift));
                            if dy.abs() > 0.0 {
                                let wheel_step = ((p.max - p.min) / if shift { 200.0 } else { 40.0 }).max(1e-6);
                                p.value = (p.value + (dy as f64 / 50.0) * wheel_step).clamp(p.min, p.max);
                                changed = true;
                            }
                        }
                        if r.on_hover_text("Arrastra o usa la rueda del ratón (Mayús: paso fino)").changed() {
                            changed = true;
                        }
                        // Los extremos, discretos, cada uno debajo de su lado del deslizador.
                        ui.horizontal(|ui| {
                            ui.visuals_mut().override_text_color = Some(pal.text_dim);
                            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                            changed |= ui.add(egui::DragValue::new(&mut p.min).speed(0.1).max_decimals(3)).on_hover_text("Valor mínimo").changed();
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                changed |= ui.add(egui::DragValue::new(&mut p.max).speed(0.1).max_decimals(3)).on_hover_text("Valor máximo").changed();
                            });
                        });
                    });
                    ui.add_space(1.0);
                    if p.max <= p.min {
                        p.max = p.min + 1.0;
                    }
                }
            }
            // Lo que se puede escribir, con ejemplos que se añaden con un clic.
            ui.add_space(10.0);
            egui::CollapsingHeader::new(RichText::new("Qué se puede escribir").size(12.5).color(pal.text_dim)).default_open(false).show(ui, |ui| {
                for (example, what) in [
                    ("x^2 - 1", "una función"),
                    ("y = m*x + 1", "una recta (m con deslizador)"),
                    ("f(x) := x^3 - 3x", "definir una función"),
                    ("x^2 + y^2 = 9", "una curva con x e y"),
                    ("(2, 3)", "un punto"),
                    ("[cos(t), sin(t)]", "una curva paramétrica"),
                    ("y < x^2 - 1", "una región"),
                    ("tangente(x^2, a)", "la recta tangente en x = a"),
                    ("taylor(sin(x), 0, 5)", "polinomio de Taylor de grado 5"),
                    ("area(sin(x), 0, pi)", "el área: la integral de 0 a π"),
                    ("rectangulos(x^2, 0, 1, 5)", "rectángulos (punto medio)"),
                    ("trapecios(exp(-x^2), 0, 1, 4)", "la regla de los trapecios"),
                    ("simpson(exp(-x^2), 0, 1, 2)", "la regla de Simpson"),
                ] {
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new(example).monospace().size(12.5)).frame(false)).on_hover_text("Pulsa para añadirlo").clicked() {
                            add = Some(example);
                        }
                        ui.label(RichText::new(what).size(11.5).color(pal.text_dim));
                    });
                }
            });
            if let Some(e) = add {
                self.add_line(e);
                changed = true;
            }
        });
        changed
    }

    /// Mueve los parámetros que están en marcha (▶): van y vuelven en unos 4 segundos.
    pub fn animate(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = self.last_frame.map(|t| (now - t).as_secs_f64()).unwrap_or(0.0).min(0.1);
        self.last_frame = Some(now);
        let mut any = false;
        for p in &mut self.params {
            if !p.playing {
                continue;
            }
            any = true;
            let span = p.max - p.min;
            p.value += p.dir * span * dt / 4.0;
            if p.value >= p.max {
                p.value = p.max;
                p.dir = -1.0;
            } else if p.value <= p.min {
                p.value = p.min;
                p.dir = 1.0;
            }
        }
        if any {
            ctx.request_repaint();
        }
    }

    // -----------------------------------------------------------------------
    // Lienzo
    // -----------------------------------------------------------------------

    /// Punto notable más cercano al puntero dentro de 9 píxeles.
    fn notable_at(&self, pos: Pos2, rect: Rect, v: [f64; 4]) -> Option<Notable> {
        if !self.notable {
            return None;
        }
        let sx = |x: f64| rect.left() + ((x - v[0]) / (v[1] - v[0])) as f32 * rect.width();
        let sy = |y: f64| rect.bottom() - ((y - v[2]) / (v[3] - v[2])) as f32 * rect.height();
        self.notables
            .iter()
            .filter_map(|(n, _)| {
                let q = pos2(sx(n.x), sy(n.y));
                let d = pos.distance(q);
                (rect.contains(q) && d < 9.0).then_some((d, *n))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, n)| n)
    }

    pub fn canvas_ui(&mut self, ui: &mut egui::Ui, pal: &Palette, marks: &mut Vec<(&'static str, Rect)>) -> (bool, Option<Action>) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        marks.push(("graficas:lienzo", rect));
        self.canvas = rect;
        if rect.width() < 60.0 || rect.height() < 60.0 {
            return (false, None);
        }
        let [mut x0, mut x1, mut y0, mut y1] = self.view;
        // Misma escala en los dos ejes: la y se ajusta al tamaño del lienzo.
        if self.equal {
            let cy = (y0 + y1) / 2.0;
            let half = (x1 - x0) / 2.0 * (rect.height() / rect.width()) as f64;
            y0 = cy - half;
            y1 = cy + half;
        }
        let to_data = |p: Pos2, v: [f64; 4]| -> (f64, f64) {
            let fx = ((p.x - rect.left()) / rect.width()) as f64;
            let fy = ((rect.bottom() - p.y) / rect.height()) as f64;
            (v[0] + fx * (v[1] - v[0]), v[2] + fy * (v[3] - v[2]))
        };
        let mut changed = false;
        let clean = |x: f64| fmt(if x.abs() < 1e-12 { 0.0 } else { x }).replace('−', "-");
        let round_drag = |val: f64, span: f64| -> f64 {
            if !val.is_finite() || !span.is_finite() || span <= 0.0 {
                return val;
            }
            let step = 10f64.powf((span / 80.0).log10().floor());
            if step.is_finite() && step > 0.0 {
                (val / step).round() * step
            } else {
                val
            }
        };
        if resp.double_clicked() {
            self.reset_view();
            return (false, None);
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos());
            self.dragging = origin.and_then(|p| self.draggable_at(p, rect, [x0, x1, y0, y1]));
        }
        if resp.dragged() {
            if let Some((k, target)) = self.dragging.clone() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let (mx, my) = to_data(pos, [x0, x1, y0, y1]);
                    let (rx, ry) = (round_drag(mx, x1 - x0), round_drag(my, y1 - y0));
                    match target {
                        DragTarget::Literal => {
                            if let Some(line) = self.lines.get_mut(k) {
                                let next = format!("({}, {})", clean(rx), clean(ry));
                                if line.text != next {
                                    line.text = next;
                                    changed = true;
                                }
                            }
                        }
                        DragTarget::Params { x, y } => {
                            let mut set = |name: Option<String>, val: f64| {
                                if let Some(name) = name {
                                    if let Some(p) = self.params.iter_mut().find(|p| p.name == name) {
                                        if (p.value - val).abs() > 1e-12 {
                                            p.value = val;
                                            p.min = p.min.min(val);
                                            p.max = p.max.max(val);
                                            changed = true;
                                        }
                                    }
                                }
                            };
                            set(x, rx);
                            set(y, ry);
                        }
                    }
                }
            } else {
                let d = resp.drag_delta();
                let dx = -(d.x as f64) * (x1 - x0) / rect.width() as f64;
                let dy = (d.y as f64) * (y1 - y0) / rect.height() as f64;
                (x0, x1, y0, y1) = (x0 + dx, x1 + dx, y0 + dy, y1 + dy);
            }
        } else if self.dragging.is_some() {
            self.dragging = None;
        }
        if resp.drag_stopped() {
            self.dragging = None;
        }
        if self.dragging.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if resp.hover_pos().is_some_and(|p| self.draggable_at(p, rect, [x0, x1, y0, y1]).is_some()) {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if let Some(hp) = resp.hover_pos() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = (-(scroll as f64) * 0.002).exp() / zoom as f64;
            if (factor - 1.0).abs() > 1e-6 {
                let (cx, cy) = to_data(hp, [x0, x1, y0, y1]);
                let span = (x1 - x0) * factor;
                if (1e-9..1e9).contains(&span) && ((y1 - y0) * factor).abs() > 1e-12 {
                    x0 = cx + (x0 - cx) * factor;
                    x1 = cx + (x1 - cx) * factor;
                    y0 = cy + (y0 - cy) * factor;
                    y1 = cy + (y1 - cy) * factor;
                }
            }
        }
        if [x0, x1, y0, y1].iter().all(|v| v.is_finite()) && x1 > x0 && y1 > y0 {
            self.view = [x0, x1, y0, y1];
        }
        let v = self.view;
        let mut action = None;
        // Un clic izquierdo sobre un punto notable copia sus coordenadas.
        if resp.clicked() {
            if let Some(n) = resp.interact_pointer_pos().and_then(|p| self.notable_at(p, rect, v)) {
                let pt = format!("({}, {})", clean(n.x), clean(n.y));
                action = Some(Action::Copy(pt, format!("Punto copiado: {} ({}, {})", n.kind.name(), fmt(n.x), fmt(n.y))));
            }
        }
        if resp.secondary_clicked() {
            self.context_notable = resp.interact_pointer_pos().and_then(|p| self.notable_at(p, rect, v));
        }
        resp.context_menu(|ui| {
            icons::menu_style(ui);
            if let Some(n) = self.context_notable {
                let pt = format!("({}, {})", clean(n.x), clean(n.y));
                let title = format!("{} ({}, {})", n.kind.name(), fmt(n.x), fmt(n.y));
                icons::menu_caption(ui, pal, &title);
                if icons::menu_item(ui, pal, icons::Lead::Icon(Icon::Copy), "Copiar coordenadas", "clic").clicked() {
                    action = Some(Action::Copy(pt.clone(), format!("Punto copiado: {title}")));
                    ui.close_menu();
                }
                if icons::menu_item(ui, pal, icons::Lead::Icon(Icon::Plus), "Fijar punto en la gráfica", "").clicked() {
                    self.add_line(&pt);
                    changed = true;
                    ui.close_menu();
                }
                if icons::menu_item(ui, pal, icons::Lead::Icon(Icon::ToNotebook), "Llevar punto al cuaderno", "").clicked() {
                    action = Some(Action::ToNotebook(format!("[{}, {}]", clean(n.x), clean(n.y)), format!("Punto ({}, {}) enviado al cuaderno.", fmt(n.x), fmt(n.y))));
                    ui.close_menu();
                }
                ui.separator();
            }
            if icons::menu_item(ui, pal, icons::Lead::Icon(Icon::Fit), "Encuadrar", "").clicked() {
                self.fit();
                ui.close_menu();
            }
            if icons::menu_item(ui, pal, icons::Lead::Icon(Icon::Home), "Vista de inicio", "doble clic").clicked() {
                self.reset_view();
                ui.close_menu();
            }
            ui.separator();
            if icons::menu_item(ui, pal, icons::Lead::Icon(Icon::Image), "Guardar como imagen PNG…", "").clicked() {
                action = Some(Action::SavePng(rect));
                ui.close_menu();
            }
            if icons::menu_item(ui, pal, icons::Lead::Icon(Icon::Image), "Guardar como SVG…", "").clicked() {
                action = Some(Action::SaveSvg);
                ui.close_menu();
            }
        });
        if changed {
            self.rebuild();
        }
        self.paint(ui, rect, v, pal, resp.hover_pos().filter(|_| !resp.dragged() && !self.clean), marks);
        // Abajo a la derecha, flotando sobre el lienzo: acercar, alejar y encuadrar.
        if !self.clean && rect.width() > 200.0 && rect.height() > 160.0 {
            let pill = Rect::from_min_size(pos2(rect.right() - 46.0, rect.bottom() - 92.0), vec2(32.0, 76.0));
            ui.painter().rect(pill, 9.0, pal.cell, Stroke::new(1.0_f32, pal.cell_border), egui::StrokeKind::Inside);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pill.shrink2(vec2(3.0, 4.0))).layout(egui::Layout::top_down(egui::Align::Center)));
            child.spacing_mut().item_spacing.y = 1.0;
            let mut zoom = None;
            if icons::mini_button(&mut child, pal, Icon::ZoomIn, false).on_hover_text("Acercar (también con la rueda del ratón)").clicked() {
                zoom = Some(0.7);
            }
            if icons::mini_button(&mut child, pal, Icon::ZoomOut, false).on_hover_text("Alejar").clicked() {
                zoom = Some(1.0 / 0.7);
            }
            if icons::mini_button(&mut child, pal, Icon::Fit, false).on_hover_text("Encuadrar lo que se dibuja").clicked() {
                self.fit();
            }
            if let Some(f) = zoom {
                let [x0, x1, y0, y1] = self.view;
                let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                let (hx, hy) = ((x1 - x0) / 2.0 * f, (y1 - y0) / 2.0 * f);
                if (1e-9..1e9).contains(&(2.0 * hx)) && hy > 1e-12 {
                    self.view = [cx - hx, cx + hx, cy - hy, cy + hy];
                }
            }
        }
        (changed, action)
    }

    /// Exporta la vista actual del modo gráficas a SVG vectorial.
    pub fn export_svg(&mut self, pal: &Palette, w: f32, h: f32) -> String {
        self.rebuild();
        let size = vec2(w.max(200.0), h.max(160.0));
        let rect = Rect::from_min_size(Pos2::ZERO, size);
        let [x0, x1, mut y0, mut y1] = self.view;
        if self.equal {
            let cy = (y0 + y1) / 2.0;
            let half = (x1 - x0) / 2.0 * (size.y / size.x) as f64;
            y0 = cy - half;
            y1 = cy + half;
        }
        let v = [x0, x1, y0, y1];
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
        let mut marks = Vec::new();
        let shapes = ctx
            .run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                    self.paint(ui, rect, v, pal, None, &mut marks);
                });
            })
            .shapes;
        crate::svg::from_shapes(&shapes, size, pal.plot_bg)
    }

    /// Vuelve a calcular los puntos si ha cambiado el encuadre o lo escrito.
    fn refresh(&mut self, v: [f64; 4], width: u32, height: u32) {
        let key = ([v[0].to_bits(), v[1].to_bits(), v[2].to_bits(), v[3].to_bits()], self.version, width * 10_000 + height);
        if self.cache_key == Some(key) && self.samples.len() == self.lines.len() {
            return;
        }
        self.cache_key = Some(key);
        let n = (width as usize).clamp(200, 1600);
        self.samples = (0..self.lines.len())
            .map(|k| match self.figure(k) {
                Some(Figure::Function(f) | Figure::Tangent { f, .. } | Figure::Taylor { f, .. } | Figure::Area { f, .. } | Figure::Quadrature { f, .. }) => plot::sample_function(f, "x", v[0], v[1], n),
                Some(Figure::Implicit(f) | Figure::Region { f, .. }) => plot::sample_implicit(f, "x", "y", v[0], v[1], v[2], v[3], 110),
                Some(Figure::Parametric { x, y, t0, t1 }) => plot::sample_parametric(x, y, "t", *t0, *t1, 800),
                Some(Figure::Points(p)) => vec![p.clone()],
                _ => Vec::new(),
            })
            .collect();
        self.aux_samples = (0..self.lines.len())
            .map(|k| match self.figure(k) {
                Some(Figure::Taylor { poly, .. }) => plot::sample_function(poly, "x", v[0], v[1], n),
                _ => Vec::new(),
            })
            .collect();
        // Rellenos y rótulos
        let (cols, rows) = ((width / 8).clamp(20, 400) as usize, (height / 8).clamp(20, 300) as usize);
        let mut fills = Vec::new();
        let mut labels = Vec::new();
        for k in 0..self.lines.len() {
            let (fill, label) = match self.figure(k) {
                Some(Figure::Area { f, a, b }) => {
                    let (lo, hi) = (a.min(*b).max(v[0]), a.max(*b).min(v[1]));
                    let under = if hi > lo { plot::sample_function(f, "x", lo, hi, (n / 2).max(60)) } else { Vec::new() };
                    let value = integra_core::numeric::integrate_expr(f, "x", &|x| integra_core::numeric::eval_at(f, "x", x).unwrap_or(f64::NAN), *a, *b);
                    let mid = (a + b) / 2.0;
                    let ym = integra_core::numeric::eval_at(f, "x", mid).unwrap_or(0.0) / 2.0;
                    (Fill::Under(under), value.map(|val| ((mid, ym), format!("∫ = {}", fmt(val)))))
                }
                Some(Figure::Quadrature { f, a, b, n, rule }) => {
                    let mid = (a + b) / 2.0;
                    let ym = integra_core::numeric::eval_at(f, "x", mid).unwrap_or(0.0) / 2.0;
                    (Fill::None, explore::quadrature(f, *a, *b, *n, *rule).map(|q| ((mid, ym), format!("≈ {}", fmt(q)))))
                }
                Some(Figure::Tangent { a, y, slope, .. }) => (Fill::None, Some(((*a, *y), format!("m = {}", fmt(*slope))))),
                Some(Figure::Taylor { a, y, n, .. }) => (Fill::None, Some(((*a, *y), format!("T{n}")))),
                Some(Figure::Region { f, less, .. }) => {
                    let (dx, dy) = ((v[1] - v[0]) / cols as f64, (v[3] - v[2]) / rows as f64);
                    let mut cells = Vec::new();
                    for j in 0..rows {
                        let y = v[2] + (j as f64 + 0.5) * dy;
                        let mut run: Option<usize> = None;
                        for i in 0..=cols {
                            let inside = i < cols && {
                                let x = v[0] + (i as f64 + 0.5) * dx;
                                integra_core::numeric::eval_with(f, &|s| match s {
                                    "x" => Some(x),
                                    "y" => Some(y),
                                    _ => None,
                                })
                                .is_some_and(|val| if *less { val < 0.0 } else { val > 0.0 })
                            };
                            match (inside, run) {
                                (true, None) => run = Some(i),
                                (false, Some(i0)) => {
                                    cells.push([v[0] + i0 as f64 * dx, v[0] + i as f64 * dx, y - dy / 2.0, y + dy / 2.0]);
                                    run = None;
                                }
                                _ => {}
                            }
                        }
                    }
                    (Fill::Cells(cells), None)
                }
                _ => (Fill::None, None),
            };
            fills.push(fill);
            labels.push(label);
        }
        self.fills = fills;
        self.labels = labels;
        self.notables.clear();
        let funcs: Vec<(usize, integra_core::expr::Expr)> = (0..self.lines.len()).filter(|k| self.lines[*k].visible).filter_map(|k| if let Some(Figure::Function(f)) = self.figure(k) { Some((k, f.clone())) } else { None }).collect();
        for (k, f) in &funcs {
            for p in explore::notable(f, v[0], v[1]) {
                self.notables.push((p, *k));
            }
        }
        for (i, (a, f)) in funcs.iter().enumerate() {
            for (_, g) in funcs.iter().skip(i + 1) {
                for p in explore::crossings(f, g, v[0], v[1]) {
                    self.notables.push((p, *a));
                }
            }
        }
    }

    fn paint(&mut self, ui: &mut egui::Ui, rect: Rect, v: [f64; 4], pal: &Palette, hover: Option<Pos2>, marks: &mut Vec<(&'static str, Rect)>) {
        self.refresh(v, rect.width() as u32, rect.height() as u32);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, pal.plot_bg);
        let sx = |x: f64| rect.left() + ((x - v[0]) / (v[1] - v[0])) as f32 * rect.width();
        let sy = |y: f64| rect.bottom() - ((y - v[2]) / (v[3] - v[2])) as f32 * rect.height();
        let to_screen = |p: &(f64, f64)| pos2(sx(p.0).clamp(-1e5, 1e5), sy(p.1).clamp(-1e5, 1e5));
        // Rejilla (con divisiones más finas) y números junto a los ejes.
        let font = FontId::proportional(12.0);
        let step_x = nice_step(v[1] - v[0], (rect.width() / 90.0).max(2.0) as f64);
        let step_y = nice_step(v[3] - v[2], (rect.height() / 70.0).max(2.0) as f64);
        let fine = pal.plot_grid.gamma_multiply(0.45);
        for (step, horizontal) in [(step_x, false), (step_y, true)] {
            if !(step.is_finite() && step > 0.0) {
                continue;
            }
            let (a, b) = if horizontal { (v[2], v[3]) } else { (v[0], v[1]) };
            let sub = step / 5.0;
            let mut t = (a / sub).ceil() * sub;
            let mut guard = 0;
            while t <= b && guard < 2000 {
                guard += 1;
                let major = ((t / step).round() * step - t).abs() < sub * 0.01;
                let stroke = Stroke::new(1.0_f32, if major { pal.plot_grid } else { fine });
                if horizontal {
                    painter.line_segment([pos2(rect.left(), sy(t)), pos2(rect.right(), sy(t))], stroke);
                } else {
                    painter.line_segment([pos2(sx(t), rect.top()), pos2(sx(t), rect.bottom())], stroke);
                }
                t += sub;
            }
        }
        let axis = Stroke::new(1.2_f32, pal.plot_axis);
        let axis_name = FontId::new(15.0, crate::theme::math_italic_family());
        let ax_y = sy(0.0).clamp(rect.top() + 2.0, rect.bottom() - 26.0);
        let ax_x = sx(0.0).clamp(rect.left() + 48.0, rect.right() - 2.0);
        if v[2] <= 0.0 && v[3] >= 0.0 {
            let y = sy(0.0);
            painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], axis);
            let tip = rect.right() - 1.0;
            painter.add(Shape::convex_polygon(vec![pos2(tip, y), pos2(tip - 9.0, y - 4.0), pos2(tip - 9.0, y + 4.0)], pal.plot_axis, Stroke::NONE));
            if y - 22.0 > rect.top() {
                painter.text(pos2(tip - 8.0, y - 6.0), Align2::RIGHT_BOTTOM, "x", axis_name.clone(), pal.plot_axis);
            }
        }
        if v[0] <= 0.0 && v[1] >= 0.0 {
            let x = sx(0.0);
            painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], axis);
            let tip = rect.top() + 1.0;
            painter.add(Shape::convex_polygon(vec![pos2(x, tip), pos2(x + 4.0, tip + 9.0), pos2(x - 4.0, tip + 9.0)], pal.plot_axis, Stroke::NONE));
            if x + 22.0 < rect.right() {
                painter.text(pos2(x + 9.0, tip + 3.0), Align2::LEFT_TOP, "y", axis_name.clone(), pal.plot_axis);
            }
        }
        // Rellenos (debajo de todo lo demás): regiones, áreas y reglas de integración.
        let base = sy(0.0).clamp(rect.top() - 10.0, rect.bottom() + 10.0);
        for (k, line) in self.lines.iter().enumerate() {
            if !line.visible {
                continue;
            }
            let color = pal.curves[line.color % pal.curves.len()];
            match self.fills.get(k) {
                Some(Fill::Under(segs)) => {
                    for seg in segs {
                        let pts: Vec<Pos2> = seg.iter().map(to_screen).collect();
                        fill_under(&painter, &pts, base, tint(color, 70));
                    }
                }
                Some(Fill::Cells(cells)) => {
                    for c in cells {
                        let r = Rect::from_min_max(pos2(sx(c[0]), sy(c[3])), pos2(sx(c[1]), sy(c[2])));
                        painter.rect_filled(r, 0.0, tint(color, 55));
                    }
                }
                _ => {}
            }
            if let Some(Figure::Quadrature { f, a, b, n, rule }) = self.figure(k) {
                let h = (b - a) / *n as f64;
                let fx = |x: f64| integra_core::numeric::eval_at(f, "x", x).filter(|y| y.is_finite());
                let edge = Stroke::new(1.2_f32, color);
                for i in 0..*n {
                    let (x0, x1) = (a + i as f64 * h, a + (i + 1) as f64 * h);
                    let pts: Vec<(f64, f64)> = match rule {
                        Rule::Midpoint => match fx((x0 + x1) / 2.0) {
                            Some(m) => vec![(x0, m), (x1, m)],
                            None => continue,
                        },
                        Rule::Trapezoid => match (fx(x0), fx(x1)) {
                            (Some(y0), Some(y1)) => vec![(x0, y0), (x1, y1)],
                            _ => continue,
                        },
                        Rule::Simpson => match (fx(x0), fx((x0 + x1) / 2.0), fx(x1)) {
                            // La parábola por los tres puntos (Lagrange).
                            (Some(y0), Some(ym), Some(y1)) => {
                                let xm = (x0 + x1) / 2.0;
                                (0..=16)
                                    .map(|j| {
                                        let t = x0 + (x1 - x0) * j as f64 / 16.0;
                                        let l0 = (t - xm) * (t - x1) / ((x0 - xm) * (x0 - x1));
                                        let lm = (t - x0) * (t - x1) / ((xm - x0) * (xm - x1));
                                        let l1 = (t - x0) * (t - xm) / ((x1 - x0) * (x1 - xm));
                                        (t, y0 * l0 + ym * lm + y1 * l1)
                                    })
                                    .collect()
                            }
                            _ => continue,
                        },
                    };
                    let scr: Vec<Pos2> = pts.iter().map(to_screen).collect();
                    fill_under(&painter, &scr, base, tint(color, 60));
                    painter.add(Shape::line(scr.clone(), edge));
                    painter.line_segment([pos2(scr[0].x, base), scr[0]], edge);
                    let last = scr[scr.len() - 1];
                    painter.line_segment([pos2(last.x, base), last], edge);
                }
            }
        }
        // Curvas
        for (k, segs) in self.samples.iter().enumerate() {
            let Some(line) = self.lines.get(k) else { continue };
            if !line.visible {
                continue;
            }
            let color = pal.curves[line.color % pal.curves.len()];
            match self.figure(k) {
                // La curva de una construcción, más fina (lo importante es lo que se construye).
                Some(Figure::Area { .. } | Figure::Quadrature { .. }) => {
                    for seg in segs {
                        let pts: Vec<Pos2> = seg.iter().map(to_screen).collect();
                        if pts.len() > 1 {
                            painter.add(Shape::line(pts, Stroke::new(1.6_f32, color)));
                        }
                    }
                }
                Some(Figure::Tangent { a, y, slope, .. }) => {
                    for seg in segs {
                        let pts: Vec<Pos2> = seg.iter().map(to_screen).collect();
                        if pts.len() > 1 {
                            painter.add(Shape::line(pts, Stroke::new(1.4_f32, tint(color, 140))));
                        }
                    }
                    let line_at = |x: f64| (x, y + slope * (x - a));
                    painter.line_segment([to_screen(&line_at(v[0])), to_screen(&line_at(v[1]))], Stroke::new(2.4_f32, color));
                    let q = to_screen(&(*a, *y));
                    if self.drag_of(k).is_some() && rect.contains(q) {
                        if marks.iter().all(|(m, _)| *m != "graficas:punto") {
                            marks.push(("graficas:punto", Rect::from_center_size(q, vec2(12.0, 12.0))));
                        }
                        if self.dragging.as_ref().is_some_and(|(dk, _)| *dk == k) || hover.is_some_and(|h| h.distance(q) < 11.0) {
                            painter.circle_stroke(q, 8.5, Stroke::new(2.0_f32, tint(color, 150)));
                        }
                    }
                    painter.circle_filled(q, 5.0, color);
                    painter.circle_stroke(q, 5.0, Stroke::new(1.2_f32, pal.plot_bg));
                }
                Some(Figure::Taylor { a, y, .. }) => {
                    for seg in segs {
                        let pts: Vec<Pos2> = seg.iter().map(to_screen).collect();
                        if pts.len() > 1 {
                            painter.add(Shape::line(pts, Stroke::new(1.4_f32, tint(color, 130))));
                        }
                    }
                    if let Some(poly_segs) = self.aux_samples.get(k) {
                        for seg in poly_segs {
                            let pts: Vec<Pos2> = seg.iter().map(to_screen).collect();
                            if pts.len() > 1 {
                                painter.add(Shape::line(pts, Stroke::new(2.4_f32, color)));
                            }
                        }
                    }
                    let q = to_screen(&(*a, *y));
                    if self.drag_of(k).is_some() && rect.contains(q) {
                        if marks.iter().all(|(m, _)| *m != "graficas:punto") {
                            marks.push(("graficas:punto", Rect::from_center_size(q, vec2(12.0, 12.0))));
                        }
                        if self.dragging.as_ref().is_some_and(|(dk, _)| *dk == k) || hover.is_some_and(|h| h.distance(q) < 11.0) {
                            painter.circle_stroke(q, 8.5, Stroke::new(2.0_f32, tint(color, 150)));
                        }
                    }
                    painter.circle_filled(q, 5.0, color);
                    painter.circle_stroke(q, 5.0, Stroke::new(1.2_f32, pal.plot_bg));
                }
                Some(Figure::Region { strict, .. }) => {
                    // El borde: más claro si no entra (< o >).
                    let stroke = Stroke::new(if *strict { 1.4_f32 } else { 2.2 }, if *strict { tint(color, 150) } else { color });
                    for seg in segs {
                        if seg.len() == 2 {
                            painter.line_segment([to_screen(&seg[0]), to_screen(&seg[1])], stroke);
                        }
                    }
                }
                Some(Figure::Points(_)) => {
                    for p in segs.iter().flatten() {
                        let q = to_screen(p);
                        if self.drag_of(k).is_some() && rect.contains(q) {
                            if marks.iter().all(|(m, _)| *m != "graficas:punto") {
                                marks.push(("graficas:punto", Rect::from_center_size(q, vec2(12.0, 12.0))));
                            }
                            if self.dragging.as_ref().is_some_and(|(dk, _)| *dk == k) || hover.is_some_and(|h| h.distance(q) < 11.0) {
                                painter.circle_stroke(q, 8.5, Stroke::new(2.0_f32, tint(color, 150)));
                            }
                        }
                        painter.circle_filled(q, 5.0, color);
                        painter.circle_stroke(q, 5.0, Stroke::new(1.2_f32, pal.plot_bg));
                    }
                }
                Some(Figure::Implicit(_)) => {
                    for seg in segs {
                        if seg.len() == 2 {
                            painter.line_segment([to_screen(&seg[0]), to_screen(&seg[1])], Stroke::new(2.4_f32, color));
                        }
                    }
                }
                _ => {
                    for seg in segs {
                        let pts: Vec<Pos2> = seg.iter().map(to_screen).collect();
                        if pts.len() > 1 {
                            painter.add(Shape::line(pts, Stroke::new(2.4_f32, color)));
                        }
                    }
                }
            }
        }
        // Números de los ejes: encima de las curvas y con un fondo detrás, para que se lean
        // aunque pase una curva por ahí; los que no caben enteros en el borde no se escriben
        // (antes «−10» salía cortado como «10»).
        let halo = pal.plot_bg.gamma_multiply(0.86);
        let number = |at: Pos2, anchor: Align2, text: String| {
            let g = painter.layout_no_wrap(text, font.clone(), pal.text_dim);
            let r = anchor.anchor_size(at, g.size());
            if r.left() < rect.left() + 2.0 || r.right() > rect.right() - 2.0 || r.top() < rect.top() + 2.0 || r.bottom() > rect.bottom() - 2.0 {
                return;
            }
            painter.rect_filled(r.expand2(vec2(2.0, 0.0)), 3.0, halo);
            painter.galley(r.min, g, pal.text_dim);
        };
        if step_x.is_finite() && step_x > 0.0 {
            let mut x = (v[0] / step_x).ceil() * step_x;
            while x <= v[1] {
                if x.abs() > step_x * 1e-6 {
                    number(pos2(sx(x), ax_y + 6.0), Align2::CENTER_TOP, tick_label(x, step_x));
                }
                x += step_x;
            }
        }
        if step_y.is_finite() && step_y > 0.0 {
            let mut y = (v[2] / step_y).ceil() * step_y;
            while y <= v[3] {
                if y.abs() > step_y * 1e-6 {
                    number(pos2(ax_x - 7.0, sy(y)), Align2::RIGHT_CENTER, tick_label(y, step_y));
                }
                y += step_y;
            }
        }
        // Rótulos de las construcciones («∫ = …», «≈ …», «m = …», «T5») y nombres junto a curvas definidas.
        let mut placed: Vec<Rect> = Vec::new();
        let mut place_tag = |at: Pos2, text: String, color: Color32, border: bool| -> Option<Rect> {
            let g = painter.layout_no_wrap(text, FontId::proportional(13.0), color);
            let sz = g.size() + vec2(10.0, 4.0);
            let inner = rect.shrink2(vec2(6.0, 6.0));
            for dy in [0.0_f32, -20.0, 20.0, -40.0, 40.0] {
                let c = pos2(
                    at.x.clamp(inner.left() + sz.x / 2.0, inner.right() - sz.x / 2.0),
                    (at.y + dy).clamp(inner.top() + sz.y / 2.0, inner.bottom() - sz.y / 2.0),
                );
                let r = Rect::from_center_size(c, sz);
                if placed.iter().all(|o| !o.intersects(r)) {
                    painter.rect_filled(r, 4.0, pal.plot_bg.gamma_multiply(0.92));
                    if border {
                        painter.rect_stroke(r, 4.0, Stroke::new(1.0_f32, tint(color, 110)), egui::StrokeKind::Inside);
                    }
                    painter.galley(r.min + vec2(5.0, 2.0), g, color);
                    placed.push(r);
                    return Some(r);
                }
            }
            None
        };
        for (k, label) in self.labels.iter().enumerate() {
            let (Some(Some(((x, y), text))), Some(line)) = (Some(label), self.lines.get(k)) else { continue };
            if !line.visible {
                continue;
            }
            let color = pal.curves[line.color % pal.curves.len()];
            let at = to_screen(&(*x, *y));
            if !rect.contains(at) {
                continue;
            }
            let at = if matches!(self.figure(k), Some(Figure::Tangent { .. } | Figure::Taylor { .. })) { at + vec2(10.0, -16.0) } else { at };
            let _ = place_tag(at, text.clone(), color, false);
        }
        // Rótulo con el nombre junto a cada función definida con nombre (`f(x) := …`).
        let safe = rect.shrink2(vec2(34.0, 24.0));
        let target_x = rect.left() + rect.width() * 0.84;
        for (k, line) in self.lines.iter().enumerate() {
            if !line.visible || !matches!(self.figure(k), Some(Figure::Function(_))) {
                continue;
            }
            let Some(name) = self.name_of(k) else { continue };
            let Some(segs) = self.samples.get(k) else { continue };
            let best = segs
                .iter()
                .flatten()
                .map(to_screen)
                .filter(|p| safe.contains(*p))
                .min_by(|a, b| (a.x - target_x).abs().total_cmp(&(b.x - target_x).abs()));
            if let Some(p) = best {
                let color = pal.curves[line.color % pal.curves.len()];
                if let Some(r) = place_tag(p + vec2(0.0, -16.0), name.to_string(), color, true) {
                    if marks.iter().all(|(m, _)| *m != "graficas:rotulo") {
                        marks.push(("graficas:rotulo", r));
                    }
                }
            }
        }
        // Puntos notables y, si el ratón está encima de uno, sus coordenadas.
        let mut over: Option<(Pos2, String)> = None;
        if self.notable {
            for (n, k) in &self.notables {
                let q = pos2(sx(n.x), sy(n.y));
                if !rect.contains(q) {
                    continue;
                }
                let color = pal.curves[self.lines.get(*k).map(|l| l.color).unwrap_or(0) % pal.curves.len()];
                match n.kind {
                    Kind::Max | Kind::Min => {
                        painter.circle_filled(q, 4.5, color);
                    }
                    Kind::Cross => {
                        painter.circle_filled(q, 4.5, pal.text);
                    }
                    _ => {
                        painter.circle_filled(q, 4.5, pal.plot_bg);
                        painter.circle_stroke(q, 4.5, Stroke::new(2.0_f32, color));
                    }
                }
                if marks.iter().all(|(m, _)| *m != "graficas:notable") {
                    marks.push(("graficas:notable", Rect::from_center_size(q, vec2(8.0, 8.0))));
                }
                if hover.is_some_and(|h| h.distance(q) < 8.0) {
                    over = Some((q, format!("{} ({}, {})", n.kind.name(), fmt(n.x), fmt(n.y))));
                }
            }
        }
        // Con el ratón cerca de una función: el punto de la curva en esa x, con sus coordenadas.
        if let (Some(h), None) = (hover, &over) {
            let x = v[0] + ((h.x - rect.left()) / rect.width()) as f64 * (v[1] - v[0]);
            let mut best: Option<(f32, Pos2, f64, Color32)> = None;
            for (k, line) in self.lines.iter().enumerate() {
                if !line.visible {
                    continue;
                }
                let Some(y) = self.value_at(k, x).filter(|y| y.is_finite()) else { continue };
                let q = pos2(h.x, sy(y));
                let d = (q.y - h.y).abs();
                if d < 16.0 && rect.contains(q) && best.is_none_or(|b| d < b.0) {
                    best = Some((d, q, y, pal.curves[line.color % pal.curves.len()]));
                }
            }
            if let Some((_, q, y, color)) = best {
                painter.circle_filled(q, 5.0, pal.plot_bg);
                painter.circle_stroke(q, 5.0, Stroke::new(2.0_f32, color));
                let g = painter.layout_no_wrap(format!("({}, {})", fmt(x), fmt(y)), FontId::proportional(12.5), pal.text);
                let size = g.size() + vec2(14.0, 8.0);
                let mut at = q + vec2(12.0, -size.y - 8.0);
                if at.x + size.x > rect.right() - 4.0 {
                    at.x = q.x - size.x - 12.0;
                }
                if at.y < rect.top() + 4.0 {
                    at.y = q.y + 12.0;
                }
                let bg = Rect::from_min_size(at, size);
                painter.rect(bg, 6.0, pal.cell, Stroke::new(1.0_f32, tint(color, 150)), egui::StrokeKind::Inside);
                painter.galley(at + vec2(7.0, 4.0), g, pal.text);
            }
        }
        // Coordenadas del ratón, abajo a la izquierda, en una pastilla.
        if let Some(h) = hover {
            let (x, y) = (v[0] + ((h.x - rect.left()) / rect.width()) as f64 * (v[1] - v[0]), v[2] + ((rect.bottom() - h.y) / rect.height()) as f64 * (v[3] - v[2]));
            let txt = format!("x = {}   y = {}", fmt(x), fmt(y));
            let g = painter.layout_no_wrap(txt, FontId::monospace(12.0), pal.text_dim);
            let at = pos2(rect.left() + 22.0, rect.bottom() - 22.0 - g.size().y);
            let bg = Rect::from_min_size(at - vec2(9.0, 5.0), g.size() + vec2(18.0, 10.0));
            painter.rect(bg, 8.0, pal.cell, Stroke::new(1.0_f32, pal.cell_border), egui::StrokeKind::Inside);
            painter.galley(at, g, pal.text_dim);
        }
        if let Some((q, label)) = over {
            let g = painter.layout_no_wrap(label, FontId::proportional(13.0), pal.text);
            let hint = painter.layout_no_wrap("Clic para copiar · botón derecho para más".into(), FontId::proportional(11.0), pal.text_dim);
            let box_w = g.size().x.max(hint.size().x);
            let box_h = g.size().y + hint.size().y + 2.0;
            let mut at = q + vec2(10.0, -box_h - 10.0);
            if at.x + box_w + 10.0 > rect.right() {
                at.x = q.x - box_w - 14.0;
            }
            if at.y < rect.top() + 4.0 {
                at.y = q.y + 10.0;
            }
            let bg = Rect::from_min_size(at - vec2(6.0, 4.0), vec2(box_w + 12.0, box_h + 8.0));
            painter.rect_filled(bg, 5.0, pal.cell);
            painter.rect_stroke(bg, 5.0, Stroke::new(1.0_f32, pal.cell_border), egui::StrokeKind::Inside);
            painter.galley(at, g, pal.text);
            painter.galley(at + vec2(0.0, box_h - hint.size().y), hint, pal.text_dim);
        }
        if self.lines.is_empty() {
            let c = rect.center();
            // (en una tarjeta: encima de los ejes y sus números no se leía)
            painter.rect(Rect::from_center_size(c, vec2(480.0, 124.0)), 12.0, pal.cell, Stroke::new(1.0_f32, pal.cell_border), egui::StrokeKind::Inside);
            icons::paint(&painter, Rect::from_center_size(c - vec2(0.0, 26.0), vec2(30.0, 30.0)), Icon::Chart, pal.label);
            painter.text(c + vec2(0.0, 6.0), Align2::CENTER_CENTER, "Escribe a la izquierda lo que quieras dibujar", FontId::proportional(15.0), pal.text_dim);
            painter.text(c + vec2(0.0, 28.0), Align2::CENTER_CENTER, "Arrastra para moverte · rueda para acercar · doble clic para volver al inicio", FontId::proportional(12.0), pal.label);
        }
        let _ = Color32::TRANSPARENT;
    }

    /// La orden para llevar la gráfica al cuaderno (con los parámetros ya puestos).
    pub fn to_command(&self) -> Option<String> {
        use integra_core::text::linear;
        let mut items: Vec<String> = Vec::new();
        let mut legend: Vec<String> = Vec::new();
        let mut implicit: Vec<String> = Vec::new();
        let num = |v: f64| fmt(v).replace('−', "-");
        for (k, l) in self.lines.iter().enumerate() {
            if !l.visible {
                continue;
            }
            match self.figure(k) {
                Some(Figure::Function(f)) => items.push(linear(f)),
                Some(Figure::Parametric { x, y, t0, t1 }) => items.push(format!("[parametric, {}, {}, [t, {}, {}]]", linear(x), linear(y), num(*t0), num(*t1))),
                Some(Figure::Points(p)) if !p.is_empty() => items.push(format!("[discrete, [{}]]", p.iter().map(|(a, b)| format!("[{}, {}]", num(*a), num(*b))).collect::<Vec<_>>().join(", "))),
                Some(Figure::Implicit(f)) => implicit.push(format!("implicit({} = 0, x, {}, {}, y, {}, {})", linear(f), num(self.view[0]), num(self.view[1]), num(self.view[2]), num(self.view[3]))),
                Some(Figure::Tangent { f, a, y, slope }) => {
                    items.push(linear(f));
                    legend.push(format!("\"{}\"", linear(f).replace('"', "'")));
                    items.push(format!("{} + {}*(x - {})", num(*y), num(*slope), num(*a)));
                }
                Some(Figure::Taylor { f, poly, .. }) => {
                    items.push(linear(f));
                    legend.push(format!("\"{}\"", linear(f).replace('"', "'")));
                    items.push(linear(poly));
                }
                Some(Figure::Area { f, a, b }) => {
                    items.push(linear(f));
                    implicit.push(format!("integrate({}, x, {}, {})", linear(f), num(*a), num(*b)));
                }
                _ => continue,
            }
            if matches!(self.figure(k), Some(Figure::Implicit(_))) {
                continue;
            }
            legend.push(format!("\"{}\"", l.text.replace('"', "'")));
        }
        let mut cmds = Vec::new();
        if !items.is_empty() {
            let [x0, x1, y0, y1] = self.view;
            cmds.push(format!("plot2d([{}], [x, {}, {}], [y, {}, {}], [legend, {}])", items.join(", "), num(x0), num(x1), num(y0), num(y1), legend.join(", ")));
        }
        cmds.extend(implicit);
        (!cmds.is_empty()).then(|| cmds.join("\n"))
    }
}
