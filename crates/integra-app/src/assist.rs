//! Ventanas: asistentes (piden los datos de una orden, con vista previa de lo que se
//! va a calcular), la referencia de funciones (F1) y «Acerca de».

use eframe::egui::{self, vec2, Key, RichText};
use integra_core::{help, layout, parse};

use crate::app::App;
use crate::mathview;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Diff,
    Integrate,
    Limit,
    Taylor,
    Sum,
    Subst,
    PartFrac,
    Solve,
    System,
    FindRoot,
    Matrix,
    Plot,
    Parametric,
    Implicit,
    Points,
    Surface,
    Parametric3D,
    PlotDf,
    Ode,
    Laplace,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Diff => "Derivar…",
            Kind::Integrate => "Integrar…",
            Kind::Limit => "Límite…",
            Kind::Taylor => "Serie de Taylor…",
            Kind::Sum => "Sumatorio…",
            Kind::Subst => "Sustituir…",
            Kind::PartFrac => "Fracciones simples…",
            Kind::Solve => "Resolver una ecuación…",
            Kind::System => "Sistema de ecuaciones…",
            Kind::FindRoot => "Raíz aproximada en un intervalo…",
            Kind::Matrix => "Nueva matriz…",
            Kind::Plot => "Gráfica de funciones…",
            Kind::Parametric => "Curva paramétrica…",
            Kind::Implicit => "Curva implícita…",
            Kind::Points => "Puntos…",
            Kind::Surface => "Superficie 3D…",
            Kind::Parametric3D => "Curva 3D…",
            Kind::PlotDf => "Campo de direcciones…",
            Kind::Ode => "Ecuación diferencial (EDO)…",
            Kind::Laplace => "Transformada de Laplace…",
        }
    }

    /// El icono o el signo que lo acompaña en los menús y en la barra.
    pub fn lead(self) -> crate::icons::Lead<'static> {
        use crate::icons::{Icon, Lead};
        match self {
            Kind::Diff => Lead::Glyph("∂"),
            Kind::Integrate => Lead::Glyph("∫"),
            Kind::Limit => Lead::Glyph("lím"),
            Kind::Taylor => Lead::Glyph("xⁿ"),
            Kind::Sum => Lead::Glyph("Σ"),
            Kind::Subst => Lead::Icon(Icon::Replace),
            Kind::PartFrac => Lead::Glyph("½"),
            Kind::Solve => Lead::Glyph("x ="),
            Kind::System => Lead::Glyph("x, y"),
            Kind::FindRoot => Lead::Glyph("≈"),
            Kind::Matrix => Lead::Icon(Icon::Matrix),
            Kind::Plot => Lead::Icon(Icon::Chart),
            Kind::Parametric => Lead::Icon(Icon::Loop),
            Kind::Implicit => Lead::Icon(Icon::Ring),
            Kind::Points => Lead::Icon(Icon::Dots),
            Kind::Surface => Lead::Icon(Icon::Cube),
            Kind::Parametric3D => Lead::Icon(Icon::Cube),
            Kind::PlotDf => Lead::Glyph("↗"),
            Kind::Ode => Lead::Glyph("y'"),
            Kind::Laplace => Lead::Glyph("ℒ"),
        }
    }
}

pub struct Assistant {
    pub kind: Kind,
    pub fields: Vec<(&'static str, String)>,
    pub definite: bool,
    pub side: usize,
    pub rows: usize,
    pub cols: usize,
    pub grid: Vec<Vec<String>>,
    first_frame: bool,
}

impl Assistant {
    pub fn new(kind: Kind, last: Option<&str>) -> Assistant {
        let e = last.unwrap_or("").to_string();
        let f = |v: &[(&'static str, &str)]| v.iter().map(|(l, s)| (*l, s.to_string())).collect::<Vec<_>>();
        let fields = match kind {
            Kind::Diff => {
                let mut v = f(&[("Expresión", ""), ("Variable", "x"), ("Orden", "1")]);
                v[0].1 = e;
                v
            }
            Kind::Integrate => {
                let mut v = f(&[("Expresión", ""), ("Variable", "x"), ("Desde", "0"), ("Hasta", "1")]);
                v[0].1 = e;
                v
            }
            Kind::Limit => {
                let mut v = f(&[("Expresión", ""), ("Variable", "x"), ("Tiende a", "0")]);
                v[0].1 = e;
                v
            }
            Kind::Taylor => {
                let mut v = f(&[("Expresión", ""), ("Variable", "x"), ("En el punto", "0"), ("Grado", "5")]);
                v[0].1 = e;
                v
            }
            Kind::Sum => f(&[("Término", "1/k^2"), ("Índice", "k"), ("Desde", "1"), ("Hasta", "inf")]),
            Kind::Subst => {
                let mut v = f(&[("Expresión", ""), ("Sustituciones", "x = 2")]);
                v[0].1 = e;
                v
            }
            Kind::PartFrac => {
                let mut v = f(&[("Fracción", ""), ("Variable", "x")]);
                v[0].1 = e;
                v
            }
            Kind::Solve => f(&[("Ecuación", "x^2 - 5x + 6 = 0"), ("Incógnita", "x")]),
            Kind::System => f(&[("Ecuaciones (una por línea)", "x + y = 3\n2x - y = 0"), ("Incógnitas", "x, y")]),
            Kind::FindRoot => f(&[("Función o ecuación", "cos(x) = x"), ("Variable", "x"), ("Desde", "0"), ("Hasta", "1")]),
            Kind::Matrix => f(&[("Nombre (opcional)", "A")]),
            Kind::Plot => {
                let v = if e.is_empty() || e.contains('=') || e.starts_with('[') { "sin(x), cos(x)".to_string() } else { e };
                vec![("Funciones (separadas por comas)", v), ("Variable", "x".into()), ("Desde", "-5".into()), ("Hasta", "5".into())]
            }
            Kind::Parametric => f(&[("x(t)", "cos(3t)"), ("y(t)", "sin(2t)"), ("Parámetro", "t"), ("Desde", "0"), ("Hasta", "2 pi")]),
            Kind::Implicit => f(&[("Ecuación en x e y", "x^2 + y^2 = 4"), ("x desde", "-3"), ("x hasta", "3"), ("y desde", "-3"), ("y hasta", "3")]),
            Kind::Points => f(&[("Puntos [x, y]", "[1, 1], [2, 4], [3, 9], [4, 16]")]),
            Kind::Surface => f(&[("z = f(x, y)", "sin(x)*cos(y)"), ("x desde", "-3"), ("x hasta", "3"), ("y desde", "-3"), ("y hasta", "3")]),
            Kind::Parametric3D => f(&[("x(t)", "cos(t)"), ("y(t)", "sin(t)"), ("z(t)", "t/4"), ("Parámetro", "t"), ("Desde", "0"), ("Hasta", "6*pi")]),
            Kind::PlotDf => f(&[("y' = f(x, y) o [P, Q]", "x - y"), ("x desde", "-4"), ("x hasta", "4"), ("y desde", "-4"), ("y hasta", "4")]),
            Kind::Ode => f(&[("Ecuación diferencial", "'diff(y, x, 2) + y = 0"), ("Función", "y"), ("Variable", "x")]),
            Kind::Laplace => f(&[("Función f(t)", "e^(-2*t)*sin(3*t)"), ("Variable origen", "t"), ("Variable destino", "s")]),
        };
        Assistant { kind, fields, definite: false, side: 0, rows: 2, cols: 2, grid: vec![vec![String::new(); 2]; 2], first_frame: true }
    }

    fn v(&self, i: usize) -> String {
        let s = self.fields.get(i).map(|f| f.1.trim().to_string()).unwrap_or_default();
        if s.is_empty() {
            "?".into()
        } else {
            s
        }
    }

    /// La orden que se escribirá en la celda.
    pub fn command(&self) -> String {
        let v = |i| self.v(i);
        match self.kind {
            Kind::Diff => {
                if v(2) == "1" {
                    format!("diff({}, {})", v(0), v(1))
                } else {
                    format!("diff({}, {}, {})", v(0), v(1), v(2))
                }
            }
            Kind::Integrate => {
                if self.definite {
                    format!("integrate({}, {}, {}, {})", v(0), v(1), v(2), v(3))
                } else {
                    format!("integrate({}, {})", v(0), v(1))
                }
            }
            Kind::Limit => match self.side {
                1 => format!("limit({}, {}, {}, plus)", v(0), v(1), v(2)),
                2 => format!("limit({}, {}, {}, minus)", v(0), v(1), v(2)),
                _ => format!("limit({}, {}, {})", v(0), v(1), v(2)),
            },
            Kind::Taylor => format!("taylor({}, {}, {}, {})", v(0), v(1), v(2), v(3)),
            Kind::Sum => format!("sum({}, {}, {}, {})", v(0), v(1), v(2), v(3)),
            Kind::Subst => format!("subst([{}], {})", v(1), v(0)),
            Kind::PartFrac => format!("partfrac({}, {})", v(0), v(1)),
            Kind::Solve => format!("solve({}, {})", v(0), v(1)),
            Kind::System => {
                let eqs: Vec<&str> = self.fields[0].1.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
                format!("solve([{}], [{}])", eqs.join(", "), v(1))
            }
            Kind::FindRoot => format!("find_root({}, {}, {}, {})", v(0), v(1), v(2), v(3)),
            Kind::Matrix => {
                let rows: Vec<String> = self.grid.iter().map(|r| format!("[{}]", r.iter().map(|c| if c.trim().is_empty() { "0".to_string() } else { c.trim().to_string() }).collect::<Vec<_>>().join(", "))).collect();
                let m = format!("matrix({})", rows.join(", "));
                let name = self.fields[0].1.trim();
                if name.is_empty() {
                    m
                } else {
                    format!("{name}: {m}")
                }
            }
            Kind::Plot => {
                let fs: Vec<&str> = self.fields[0].1.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                let f = if fs.len() == 1 { fs[0].to_string() } else { format!("[{}]", fs.join(", ")) };
                format!("plot({f}, {}, {}, {})", v(1), v(2), v(3))
            }
            Kind::Parametric => format!("parametric({}, {}, {}, {}, {})", v(0), v(1), v(2), v(3), v(4)),
            Kind::Implicit => format!("implicit({}, x, {}, {}, y, {}, {})", v(0), v(1), v(2), v(3), v(4)),
            Kind::Points => format!("points([{}])", v(0)),
            Kind::Surface => format!("plot3d({}, [x, {}, {}], [y, {}, {}])", v(0), v(1), v(2), v(3), v(4)),
            Kind::Parametric3D => format!("parametric3d({}, {}, {}, {}, {}, {})", v(0), v(1), v(2), v(3), v(4), v(5)),
            Kind::PlotDf => format!("plotdf({}, [x, {}, {}], [y, {}, {}])", v(0), v(1), v(2), v(3), v(4)),
            Kind::Ode => format!("ode2({}, {}, {})", v(0), v(1), v(2)),
            Kind::Laplace => format!("laplace({}, {}, {})", v(0), v(1), v(2)),
        }
    }
}

/// Pinta las ventanas abiertas.
pub fn windows(app: &mut App, ctx: &egui::Context) {
    assistant_window(app, ctx);
    help_window(app, ctx);
    about_window(app, ctx);
    shortcuts_window(app, ctx);
    icons_window(app, ctx);
}

/// Ayuda → Atajos de teclado: lo que se puede hacer sin soltar el teclado, por grupos.
fn shortcuts_window(app: &mut App, ctx: &egui::Context) {
    use crate::icons::{self, Icon, Lead};
    if !app.show_shortcuts {
        return;
    }
    let pal = app.pal.clone();
    let mut open = true;
    type Row = (&'static [&'static [&'static str]], &'static str);
    let groups: [(Icon, &str, &[Row]); 5] = [
        (
            Icon::Play,
            "Calcular",
            &[
                (&[&["Mayús", "Intro"]], "Calcular la celda y pasar a la siguiente"),
                (&[&["Ctrl", "Intro"]], "Calcular y quedarse en la celda"),
                (&[&["Ctrl", "R"]], "Calcular todo el cuaderno desde el principio"),
                (&[&["Ctrl", "Espacio"]], "Lista de funciones (Tab o Intro eligen)"),
                (&[&["F1"]], "Referencia de funciones"),
            ],
        ),
        (
            Icon::Notebook,
            "Celdas",
            &[
                (&[&["Alt", "Intro"]], "Celda nueva debajo"),
                (&[&["↑"], &["↓"]], "Pasar a la celda de arriba o de abajo"),
                (&[&["Alt", "↑"], &["Alt", "↓"]], "Mover la celda"),
                (&[&["Alt", "←"], &["Alt", "→"]], "Plegar y desplegar la sección"),
                (&[&["Ctrl", "1"], &["…"], &["5"]], "Cálculo, texto, título, sección, subsección"),
                (&[&["Ctrl", "Inicio"], &["Ctrl", "Fin"]], "Primera y última celda"),
                (&[&["Ctrl", "Z"], &["Ctrl", "Y"]], "Deshacer y rehacer"),
            ],
        ),
        (
            Icon::Text,
            "Texto y resultados",
            &[
                (&[&["Ctrl", "B"], &["Ctrl", "I"]], "Negrita y cursiva en una celda de texto"),
                (&[&["Ctrl", "C"]], "Copiar el resultado elegido con un clic"),
                (&[&["Ctrl", "Mayús", "C"]], "Copiarlo como LaTeX"),
                (&[&["Esc"]], "Soltar el resultado, cerrar la lista o la búsqueda"),
            ],
        ),
        (
            Icon::Search,
            "Buscar",
            &[
                (&[&["Ctrl", "F"], &["Ctrl", "H"]], "Buscar y reemplazar"),
                (&[&["F3"], &["Mayús", "F3"]], "Aparición siguiente y anterior"),
            ],
        ),
        (
            Icon::Folder,
            "Archivo y vista",
            &[
                (&[&["Ctrl", "N"], &["Ctrl", "O"]], "Cuaderno nuevo y abrir"),
                (&[&["Ctrl", "S"], &["Ctrl", "Mayús", "S"]], "Guardar y guardar como"),
                (&[&["Ctrl", "P"]], "Exportar a PDF"),
                (&[&["Ctrl", "G"]], "Cuaderno o modo gráficas"),
                (&[&["Ctrl", ","]], "Preferencias"),
                (&[&["Ctrl", "+"], &["Ctrl", "−"]], "Todo más grande o más pequeño"),
            ],
        ),
    ];
    let room = (ctx.screen_rect().height() - 150.0).max(200.0);
    let win = egui::Window::new("Atajos de teclado").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.set_width(500.0);
        egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            for (k, (icon, title, rows)) in groups.into_iter().enumerate() {
                if k > 0 {
                    ui.add_space(8.0);
                }
                icons::header(ui, &pal, Lead::Icon(icon), title);
                ui.add_space(2.0);
                for (alternatives, what) in rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        // Las teclas, en una columna de ancho fijo: los textos quedan alineados.
                        ui.allocate_ui_with_layout(vec2(196.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(196.0);
                            ui.add_space(22.0);
                            for (n, keys) in alternatives.iter().enumerate() {
                                if n > 0 {
                                    ui.add_space(5.0);
                                }
                                icons::keys(ui, &pal, keys);
                            }
                        });
                        ui.label(RichText::new(*what).size(12.5).color(pal.text));
                    });
                }
            }
        });
    });
    if let Some(w) = win {
        app.marks.push(("atajos:ventana", w.response.rect));
    }
    if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.show_shortcuts = false;
    }
}

/// Hoja con todos los iconos de los botones, en dos tamaños (`--abrir iconos`): es para
/// revisarlos en una captura, en claro y en oscuro.
fn icons_window(app: &mut App, ctx: &egui::Context) {
    use crate::icons::{self, Icon, Lead, Tone};
    if !app.show_icons {
        return;
    }
    let pal = app.pal.clone();
    let mut open = true;
    egui::Window::new("Iconos").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.set_width(560.0);
        ui.horizontal_wrapped(|ui| {
            for icon in Icon::ALL {
                let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 6.0, pal.button);
                icons::paint(ui.painter(), rect.shrink(6.0), icon, pal.text);
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for icon in Icon::ALL {
                icons::mini_button(ui, &pal, icon, false);
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            icons::tool_button(ui, &pal, Lead::Icon(Icon::Play), "Calcular", Tone::Primary);
            icons::tool_button(ui, &pal, Lead::Icon(Icon::PlayAll), "Todo", Tone::Normal);
            icons::tool_button(ui, &pal, Lead::Glyph("∫"), "Integrar", Tone::Normal);
            icons::tool_button(ui, &pal, Lead::Icon(Icon::PanelLeft), "", Tone::Quiet(true));
            icons::tool_button(ui, &pal, Lead::Icon(Icon::Moon), "", Tone::Quiet(false));
            ui.add_enabled_ui(false, |ui| icons::tool_button(ui, &pal, Lead::Icon(Icon::Undo), "Desactivado", Tone::Normal));
            icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Stop), "Parar", Tone::Normal, 22.0);
        });
    });
    if !open {
        app.show_icons = false;
    }
}

fn assistant_window(app: &mut App, ctx: &egui::Context) {
    let Some(mut a) = app.assistant.take() else { return };
    let mut open = true;
    let mut run = false;
    let mut cancel = false;
    let pal = app.pal.clone();
    let math_size = app.prefs.math_size;
    egui::Window::new(a.kind.title().trim_end_matches('…'))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 90.0])
        .show(ctx, |ui| {
            egui::Grid::new("campos").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                let n = a.fields.len();
                for k in 0..n {
                    let skip_bounds = a.kind == Kind::Integrate && !a.definite && k >= 2;
                    if skip_bounds {
                        continue;
                    }
                    ui.label(a.fields[k].0);
                    let multi = a.kind == Kind::System && k == 0;
                    let r = if multi {
                        ui.add(egui::TextEdit::multiline(&mut a.fields[k].1).font(egui::TextStyle::Monospace).margin(egui::Margin::symmetric(8, 5)).desired_rows(3).desired_width(300.0))
                    } else {
                        ui.add(egui::TextEdit::singleline(&mut a.fields[k].1).font(egui::TextStyle::Monospace).margin(egui::Margin::symmetric(8, 5)).desired_width(300.0))
                    };
                    if k == 0 && a.first_frame {
                        r.request_focus();
                    }
                    ui.end_row();
                }
            });
            a.first_frame = false;
            match a.kind {
                Kind::Integrate => {
                    ui.checkbox(&mut a.definite, "Integral definida (entre dos valores; también inf y minf)");
                }
                Kind::Limit => {
                    ui.horizontal(|ui| {
                        ui.label("Lado:");
                        ui.radio_value(&mut a.side, 0, "los dos");
                        ui.radio_value(&mut a.side, 1, "por la derecha");
                        ui.radio_value(&mut a.side, 2, "por la izquierda");
                    });
                }
                Kind::Matrix => {
                    ui.horizontal(|ui| {
                        ui.label("Filas");
                        ui.add(egui::DragValue::new(&mut a.rows).range(1..=8));
                        ui.label("Columnas");
                        ui.add(egui::DragValue::new(&mut a.cols).range(1..=8));
                    });
                    a.grid.resize(a.rows, vec![String::new(); a.cols]);
                    for r in &mut a.grid {
                        r.resize(a.cols, String::new());
                    }
                    egui::Grid::new("matriz").spacing(vec2(4.0, 4.0)).show(ui, |ui| {
                        for r in 0..a.rows {
                            for c in 0..a.cols {
                                ui.add(egui::TextEdit::singleline(&mut a.grid[r][c]).desired_width(52.0).margin(egui::Margin::symmetric(6, 4)).hint_text("0").font(egui::TextStyle::Monospace));
                            }
                            ui.end_row();
                        }
                    });
                }
                _ => {}
            }
            ui.separator();
            let cmd = a.command();
            ui.label(RichText::new("Se calculará").size(11.5).color(pal.label));
            ui.label(RichText::new(&cmd).monospace().color(pal.syn_function));
            if let Ok(stmts) = parse::parse(&cmd) {
                if let Some(s) = stmts.first() {
                    let b = layout::layout(&crate::app::preview(&s.expr));
                    mathview::show(ui, &b, math_size * 0.9, pal.preview, 420.0);
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let r = crate::icons::tool_button(ui, &pal, crate::icons::Lead::Icon(crate::icons::Icon::Play), "Calcular", crate::icons::Tone::Primary);
                app.marks.push(("asistente:calcular", r.rect));
                if r.clicked() {
                    run = true;
                }
                let r = crate::icons::tool_button(ui, &pal, crate::icons::Lead::None, "Cancelar", crate::icons::Tone::Normal);
                app.marks.push(("asistente:cancelar", r.rect));
                if r.clicked() {
                    cancel = true;
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Intro calcula · Esc cierra").size(11.5).color(pal.label));
            });
            if ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift) && a.kind != Kind::System {
                run = true;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                cancel = true;
            }
        });
    if cancel {
        open = false;
    }
    if run {
        let cmd = a.command();
        app.run_command(&cmd);
        return;
    }
    if open {
        app.assistant = Some(a);
    }
}

fn help_window(app: &mut App, ctx: &egui::Context) {
    if !app.show_help {
        return;
    }
    let mut open = true;
    let mut run: Option<String> = None;
    let pal = app.pal.clone();
    let room = ctx.screen_rect().size() - vec2(80.0, 140.0);
    egui::Window::new("Referencia de funciones")
        .open(&mut open)
        .default_size(vec2(600.0_f32.min(room.x), 560.0_f32.min(room.y)))
        .max_size(room)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                crate::icons::inline(ui, crate::icons::Icon::Search, 15.0, pal.text_dim);
                let r = ui.add(egui::TextEdit::singleline(&mut app.help_query).hint_text("Buscar: integral, matriz, derivar…").margin(egui::Margin::symmetric(8, 5)).desired_width(300.0));
                app.marks.push(("ayuda:buscar", r.rect));
                if !app.help_query.is_empty() && crate::icons::mini_button(ui, &pal, crate::icons::Icon::Close, false).on_hover_text("Borrar la búsqueda").clicked() {
                    app.help_query.clear();
                }
            });
            ui.label(RichText::new("En español o en inglés: puedes escribir derivar(…) o diff(…), sen o sin. «Probar» lo calcula en una celda nueva.").size(11.5).color(pal.label));
            ui.separator();
            let q = fold(&app.help_query);
            let mut found = false;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for cat in help::CATEGORIES {
                    let items: Vec<&help::HelpEntry> = help::ENTRIES
                        .iter()
                        .filter(|e| e.category == cat)
                        .filter(|e| q.is_empty() || fold(e.name).contains(&q) || fold(e.alias).contains(&q) || fold(e.summary).contains(&q) || fold(cat).contains(&q))
                        .collect();
                    if items.is_empty() {
                        continue;
                    }
                    found = true;
                    egui::CollapsingHeader::new(RichText::new(cat).strong()).default_open(true).id_salt(cat).show(ui, |ui| {
                        for e in items {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(e.signature).monospace().color(pal.syn_function));
                                if !e.alias.is_empty() {
                                    ui.label(RichText::new(format!("(también {})", e.alias)).size(11.5).color(pal.label));
                                }
                            });
                            ui.label(e.summary);
                            ui.horizontal(|ui| {
                                if crate::icons::tool_button_h(ui, &pal, crate::icons::Lead::Icon(crate::icons::Icon::Play), "Probar", crate::icons::Tone::Normal, 22.0).on_hover_text("Lo calcula en una celda nueva").clicked() {
                                    run = Some(e.example.to_string());
                                }
                                ui.label(RichText::new(e.example).monospace().size(12.5).color(pal.text_dim));
                            });
                            ui.add_space(8.0);
                        }
                    });
                }
                if !found {
                    ui.add_space(12.0);
                    ui.label(RichText::new(format!("No hay ninguna función con «{}». Prueba con otra palabra (suma, raíz, matriz…).", app.help_query.trim())).color(pal.text_dim));
                }
            });
        });
    if !open {
        app.show_help = false;
    }
    if let Some(cmd) = run {
        app.run_command(&cmd);
    }
}

fn about_window(app: &mut App, ctx: &egui::Context) {
    if !app.show_about {
        return;
    }
    let mut open = true;
    let logo = app.logo(ctx, 84.0);
    egui::Window::new("Acerca de Integra").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            ui.add(egui::Image::new(logo));
            ui.add_space(4.0);
            ui.label(RichText::new("Integra").size(30.0).strong().color(app.pal.text));
            ui.label(RichText::new(format!("Versión {}", env!("CARGO_PKG_VERSION"))).color(app.pal.text_dim));
            ui.add_space(8.0);
            ui.label("Cuaderno de cálculo simbólico: álgebra, cálculo, ecuaciones, matrices y gráficas.");
            ui.label("Abre y guarda los cuadernos de Maxima (.wxmx y .wxm) y entiende su forma de escribir.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                // Centrado a mano: una fila horizontal dentro de `vertical_centered` empieza
                // a la izquierda.
                let font = egui::TextStyle::Body.resolve(ui.style());
                let width = |ui: &egui::Ui, s: &str| ui.fonts(|f| f.layout_no_wrap(s.to_string(), font.clone(), egui::Color32::WHITE).size().x);
                let total = width(ui, "Un programa de SifG22 · ") + width(ui, "www.sifg.net");
                ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label("Un programa de SifG22 · ");
                let link = ui.link("www.sifg.net").on_hover_text("Abrir https://www.sifg.net en el navegador");
                app.mark("acerca:web", &link);
                // En las pruebas no se abre nada de fuera (el guion de azar pulsa donde sea).
                if link.clicked() && crate::app::native_dialogs(app) {
                    ui.ctx().open_url(egui::OpenUrl::new_tab("https://www.sifg.net"));
                }
            });
            ui.label(RichText::new("Motor de cálculo propio, escrito en Rust. Código abierto, licencia GPL-3.0.").small().weak());
            ui.add_space(4.0);
        });
    });
    if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.show_about = false;
    }
}

fn fold(s: &str) -> String {
    s.to_lowercase().replace(['á', 'à'], "a").replace('é', "e").replace('í', "i").replace('ó', "o").replace(['ú', 'ü'], "u")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada asistente escribe una orden que se lee y se calcula sin errores.
    #[test]
    fn los_asistentes_escriben_ordenes_validas() {
        let kinds = [
            Kind::Diff,
            Kind::Integrate,
            Kind::Limit,
            Kind::Taylor,
            Kind::Sum,
            Kind::Subst,
            Kind::PartFrac,
            Kind::Solve,
            Kind::System,
            Kind::FindRoot,
            Kind::Matrix,
            Kind::Plot,
            Kind::Parametric,
            Kind::Implicit,
            Kind::Points,
            Kind::Surface,
            Kind::Parametric3D,
            Kind::PlotDf,
            Kind::Ode,
            Kind::Laplace,
        ];
        for k in kinds {
            let mut a = Assistant::new(k, Some("x^2/(x^2 - 1)"));
            if k == Kind::Integrate {
                a.definite = true;
            }
            if k == Kind::Matrix {
                a.grid = vec![vec!["1".into(), "2".into()], vec!["3".into(), "4".into()]];
            }
            let cmd = a.command();
            let mut s = integra_core::Session::new();
            let r = s.eval_cell(&cmd);
            assert!(r.error.is_none(), "{k:?}: {cmd} → {:?}", r.error);
        }
    }
}
