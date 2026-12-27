//! Autoprueba de la interfaz (`--selftest <guion>`): escribe y pulsa como una persona,
//! comprueba lo que sale y deja un informe `.txt` junto a la captura de `--shot`.
//!
//! Guiones: `basico` (calcular, pasar de celda, gráfica), `autocompletar`, `paleta`,
//! `grafica3d` (superficie que se gira, función a trozos), `parar` (cálculo sin fin que se para),
//! `pdf` (exportar la práctica 1), `autoguardado` (copia de recuperación y guardado solo),
//! `asistente`, `maxima` (abrir y guardar .wxmx y .wxm), `practicas` (los cuadernos de
//! prueba de `integra-core/tests/cuadernos` sin errores), `errores` (mensajes claros), `oscuro` (tema y barra de título),
//! `deshacer` (Ctrl+Z / Ctrl+Y de las operaciones con celdas), `interfaz` (botones de
//! la celda, variables mientras se calcula, autocompletado, flechas, paleta, leyenda,
//! símbolos) y `azar` (cientos de acciones al azar con comprobaciones: ver `azar.rs`).
//! `buscar` (Ctrl+F, Ctrl+H, reemplazar y deshacer), `recientes` (Archivo → Recientes,
//! Ctrl+Inicio y Ctrl+Fin), `plegar` (plegar secciones: triángulo, flechas, Alt+← y Alt+→,
//! mover, borrar y duplicar lo plegado, buscar dentro, guardar y abrir), `copiar` (elegir un
//! resultado con un clic y copiarlo con Ctrl+C o Ctrl+Mayús+C), `formato` (texto con formato:
//! verse pintado, abrirse al pulsar, Ctrl+B y Ctrl+I, LaTeX y PDF), `graficas` (el modo
//! gráficas: lo que se escribe, deslizadores, puntos notables, mover el lienzo, llevarlo al
//! cuaderno y traer una gráfica, guardar y abrir, Ctrl+G), `preferencias` (la ventana: tema,
//! cada cuánto se guarda, tiempo máximo de un cálculo, valores de fábrica). `menu`, `calculando`, `recuperar`, `elegido`, `editar_texto` y `ver_graficas` solo sirven para
//! capturas (un menú abierto, un cálculo en marcha, la franja de recuperación, un resultado
//! elegido, una celda de texto con formato mientras se escribe, el modo gráficas).

use eframe::egui::{self, Key, Modifiers, PointerButton, Pos2};
use integra_core::expr::Expr;
use integra_core::notebook::{Cell, CellKind, Notebook};
use integra_core::{maxima, parse, poly, simplify};

use crate::app::App;
use crate::azar::Azar;
use crate::theme::ThemeMode;

#[derive(Clone, Copy)]
pub enum Step {
    Type(&'static str),
    Press(Key, Modifiers),
    ClickUi(&'static str),
    Call(fn(&mut App)),
    Check(&'static str, fn(&App) -> bool),
    Wait(u32),
    /// Espera a que no quede nada calculándose (como mucho unos 20 s de fotogramas).
    WaitIdle,
    Focus(usize),
    /// Arrastra desde el centro de un control anotado, tantos puntos.
    DragUi(&'static str, f32, f32),
    /// Anota en el informe algo del estado (para estudiar un fallo).
    #[allow(dead_code)]
    Log(fn(&App) -> String),
    /// Acciones al azar con comprobaciones después de cada una.
    Azar,
    /// Ctrl+C (lo que manda Windows: un «copiar», no la tecla), con estas teclas pulsadas.
    Copy(Modifiers),
}

pub struct Script {
    steps: Vec<Step>,
    index: usize,
    phase: u32,
    log: String,
    checks: u32,
    fails: u32,
    target: Pos2,
    asks_to_save: bool,
    azar: Option<Azar>,
}

/// Dónde está en pantalla un control anotado.
fn mark(app: &App, name: &str) -> Option<egui::Rect> {
    app.marks.iter().find(|(n, _)| *n == name).map(|(_, r)| *r)
}

/// Claridad de un color (0 negro, 255 blanco).
fn lum(c: egui::Color32) -> u32 {
    (c.r() as u32 * 3 + c.g() as u32 * 6 + c.b() as u32) / 10
}

/// Ctrl como lo manda Windows.
const CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

fn fresh(app: &mut App) {
    app.load_notebook(Notebook::default(), None, false);
    app.dirty = false;
}

/// El último resultado de la celda i (con número).
fn result(app: &App, i: usize) -> Option<&Expr> {
    app.cells.get(i)?.result.as_ref()?.outputs.iter().rev().find(|o| o.label > 0).map(|o| &o.value)
}

fn equals(app: &App, i: usize, expected: &str) -> bool {
    let Some(v) = result(app, i) else { return false };
    let Ok(e) = parse::parse_expr(expected) else { return false };
    poly::same(v, &simplify::simplify(&e))
}

/// Cuántas celdas de texto se ven con formato (sin el cursor).
fn text_views(app: &App) -> usize {
    app.marks.iter().filter(|(n, _)| *n == "texto:vista").count()
}

/// Selecciona de `a` a `b` (caracteres) en la celda i y le da el foco.
fn select_in(app: &mut App, i: usize, a: usize, b: usize) {
    let id = app.cells[i].id;
    app.active = i;
    app.select = Some((id, a, b));
    app.focus = Some((id, Some(b)));
}

/// Las celdas plegadas.
fn folds(app: &App) -> Vec<usize> {
    (0..app.cells.len()).filter(|&k| app.cells[k].folded).collect()
}

/// Las celdas que se ven.
fn visible(app: &App) -> Vec<usize> {
    let h = app.hidden();
    (0..h.len()).filter(|&k| !h[k]).collect()
}

fn no_errors(app: &App) -> bool {
    app.cells.iter().all(|c| c.result.as_ref().is_none_or(|r| r.error.is_none()))
}

/// Cuadernos de prueba: las prácticas de clase y unos primeros pasos. No van dentro del
/// programa: se leen de `crates/integra-core/tests/cuadernos`, para las pruebas y las capturas.
pub const TEST_NOTEBOOKS: [&str; 5] = ["practica1", "practica2", "practica3", "practica4", "primeros_pasos"];

/// Dónde están los cuadernos de prueba: la carpeta de `INTEGRA_CUADERNOS` si se da, o
/// `crates/integra-core/tests/cuadernos` buscada hacia arriba desde la carpeta de trabajo y
/// desde la del ejecutable. Se busca al usarlos y no al compilar: así la ruta de este equipo
/// no queda escrita dentro del programa que se reparte.
fn test_notebooks_dir() -> Result<std::path::PathBuf, String> {
    if let Some(d) = std::env::var_os("INTEGRA_CUADERNOS") {
        return Ok(d.into());
    }
    let rel = std::path::Path::new("crates").join("integra-core").join("tests").join("cuadernos");
    for start in [std::env::current_dir().ok(), std::env::current_exe().ok()].into_iter().flatten() {
        if let Some(d) = start.ancestors().map(|a| a.join(&rel)).find(|d| d.is_dir()) {
            return Ok(d);
        }
    }
    Err(format!("no encuentro la carpeta de los cuadernos de prueba ({}): lanza Integra desde la carpeta del proyecto o da la ruta en INTEGRA_CUADERNOS", rel.display()))
}

pub fn test_notebook(name: &str) -> Result<Notebook, String> {
    let p = test_notebooks_dir()?.join(format!("{name}.integra"));
    let bytes = std::fs::read(&p).map_err(|e| format!("no está el cuaderno de prueba {}: {e}", p.display()))?;
    Notebook::from_file_bytes(&p.to_string_lossy(), &bytes)
}

/// Abre un cuaderno de prueba sin nombre (así nada lo guarda encima) y lo calcula.
pub fn open_test_notebook(app: &mut App, name: &str) {
    match test_notebook(name) {
        Ok(nb) => {
            app.load_notebook(nb, None, false);
            app.eval_all();
        }
        Err(e) => app.status = e,
    }
}

fn report_dir(app: &App) -> std::path::PathBuf {
    app.report_path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(std::env::temp_dir)
}

impl Script {
    pub fn named(name: &str) -> Option<Script> {
        use Step::*;
        let shift = Modifiers::SHIFT;
        let steps: Vec<Step> = match name {
            "basico" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("diff(x^3 sin(x), x)"),
                Wait(2),
                Check("mientras se escribe hay vista previa (la celda está sin calcular)", |a| a.cells[0].stale && a.cells[0].result.is_none()),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("Mayús+Intro calcula: 3x²·sin x + x³·cos x", |a| equals(a, 0, "3*x^2*sin(x) + x^3*cos(x)")),
                Check("y pasa a una celda nueva", |a| a.cells.len() == 2 && a.active == 1),
                Type("integrate(x^2, x, 0, 1)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("integral definida = 1/3", |a| equals(a, 1, "1/3")),
                Type("plot([sin(x), cos(x)], x, -pi, pi)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("la gráfica sale en el cuaderno", |a| matches!(result(a, 2), Some(Expr::Plot(_))) && a.marks.iter().any(|(n, _)| *n == "grafica")),
                Type("solve(x^2 - 5x + 6 = 0, x)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("resolver da x = 2 y x = 3", |a| matches!(result(a, 3), Some(Expr::List(v)) if v.len() == 2)),
                Check("ningún error", no_errors),
            ],
            "autocompletar" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("integ"),
                Wait(3),
                Check("al escribir «integ» aparece la lista con integrate, y el cursor va detrás", |a| a.cursor.is_some_and(|(_, p)| p == 5) && a.completion.as_ref().is_some_and(|c| c.items.first().is_some_and(|i| i.0 == "integrate"))),
                Press(Key::Tab, Modifiers::NONE),
                Wait(3),
                Check("Tab escribe integrate() con el cursor dentro", |a| a.cells[0].input == "integrate()" && a.cursor.is_some_and(|(_, p)| p == 10)),
                Type("x^2, x"),
                Wait(2),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("y calcula x³/3", |a| equals(a, 0, "x^3/3")),
                Focus(1),
                Wait(2),
                Type("deriv"),
                Wait(3),
                Check("también en español: «deriv» ofrece derivar", |a| a.completion.as_ref().is_some_and(|c| c.items.iter().any(|i| i.0 == "derivar"))),
                Press(Key::Escape, Modifiers::NONE),
                Wait(2),
                Check("Esc la cierra", |a| a.completion.is_none()),
            ],
            "paleta" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                ClickUi("paleta:integral"),
                Wait(3),
                Check("el botón ∫ escribe integrate(, x) con el cursor dentro", |a| a.cells[0].input == "integrate(, x)" && a.cursor.is_some_and(|(_, p)| p == 10)),
                Type("x e^x"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("calcula la primitiva de x·eˣ", |a| equals(a, 0, "(x - 1)*e^x")),
            ],
            "asistente" => vec![
                Call(fresh),
                Wait(3),
                ClickUi("barra:integrar"),
                Wait(3),
                Check("el botón Integrar abre el asistente", |a| a.assistant.is_some()),
                Call(|a| {
                    if let Some(asis) = &mut a.assistant {
                        asis.fields[0].1 = "1/(1 + x^2)".into();
                        asis.definite = true;
                        asis.fields[2].1 = "minf".into();
                        asis.fields[3].1 = "inf".into();
                    }
                }),
                Wait(3),
                ClickUi("asistente:calcular"),
                WaitIdle,
                Check("«Calcular» escribe la orden en una celda y da π", |a| a.assistant.is_none() && a.cells[0].input.starts_with("integrate(") && equals(a, 0, "pi")),
            ],
            "maxima" => vec![
                Call(|a| {
                    // Un .wxmx de fuera (la práctica 3 escrita en Maxima).
                    let nb = test_notebook("practica3").unwrap_or_default();
                    let zip = maxima::to_wxmx(&maxima::convert_cells(&nb, &[]));
                    let p = report_dir(a).join("prueba_practica3.wxmx");
                    let _ = std::fs::write(&p, zip);
                    a.open_path(&p);
                }),
                WaitIdle,
                Check("abre un .wxmx y lo calcula entero sin errores", |a| no_errors(a) && a.cells.iter().filter(|c| c.kind == CellKind::Math).count() >= 6),
                Check("lagrange y cspline dan resultado", |a| a.cells.iter().any(|c| c.input.starts_with("cspline") && c.result.as_ref().is_some_and(|r| !r.outputs.is_empty()))),
                Call(|a| {
                    let p = report_dir(a).join("prueba_guardada.wxm");
                    let _ = a.save_to(&p);
                    a.open_path(&p);
                }),
                WaitIdle,
                Check("guardado como .wxm y vuelto a abrir, igual y sin errores", |a| no_errors(a) && a.cells.len() >= 10),
                Call(|a| {
                    let p = report_dir(a).join("prueba_guardada.integra");
                    let before = a.notebook();
                    let _ = a.save_to(&p);
                    a.open_path(&p);
                    if a.notebook() != before {
                        a.path = None;
                    }
                }),
                WaitIdle,
                Check("guardado como .integra y vuelto a abrir, idéntico", |a| a.path.is_some() && no_errors(a)),
            ],
            "practicas" => {
                let mut v = vec![Wait(2)];
                for k in 0..TEST_NOTEBOOKS.len() {
                    v.push(Call(match k {
                        0 => |a: &mut App| open_test_notebook(a, TEST_NOTEBOOKS[0]),
                        1 => |a: &mut App| open_test_notebook(a, TEST_NOTEBOOKS[1]),
                        2 => |a: &mut App| open_test_notebook(a, TEST_NOTEBOOKS[2]),
                        3 => |a: &mut App| open_test_notebook(a, TEST_NOTEBOOKS[3]),
                        _ => |a: &mut App| open_test_notebook(a, TEST_NOTEBOOKS[4]),
                    }));
                    v.push(WaitIdle);
                    v.push(Check("el cuaderno de prueba se abre y se calcula sin errores", |a| a.cells.len() > 3 && no_errors(a)));
                }
                v
            }
            "grafica3d" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("wxplot3d(sin(2*x)*cos(y), [x,-5,5], [y,-5,5])$"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("la superficie se ve aunque la orden acabe en «$»", |a| a.plots.values().any(|v| v.is_3d())),
                Call(|a| a.scroll_top()),
                Wait(4),
                DragUi("grafica", 120.0, 40.0),
                Wait(3),
                Check("arrastrar la gira", |a| a.plots.values().any(|v| v.is_3d() && v.turned())),
                Call(|a| {
                    let p = report_dir(a).join("prueba_grafica3d.png");
                    let _ = std::fs::remove_file(&p);
                    if let Some((_, r)) = a.marks.iter().find(|(n, _)| *n == "grafica") {
                        a.plot_shot = Some((*r, p, false));
                    }
                }),
                Wait(6),
                Check("la gráfica se guarda como PNG con su tamaño", |a| {
                    let p = report_dir(a).join("prueba_grafica3d.png");
                    image::image_dimensions(&p).is_ok_and(|(w, h)| w > 200 && h > 150)
                }),
                Call(|a| {
                    // Como si la mitad de la gráfica quedara por debajo de la ventana.
                    let p = report_dir(a).join("prueba_grafica_cortada.png");
                    let _ = std::fs::remove_file(&p);
                    if let Some((_, r)) = a.marks.iter().find(|(n, _)| *n == "grafica") {
                        a.plot_shot = Some((r.translate(egui::vec2(0.0, a.probe.screen.height() - r.center().y)), p, false));
                    }
                }),
                Wait(6),
                Check("una gráfica cortada por el borde se guarda sin cerrar el programa, y lo dice", |a| {
                    let p = report_dir(a).join("prueba_grafica_cortada.png");
                    image::image_dimensions(&p).is_ok_and(|(w, h)| w > 200 && h > 50) && a.status.contains("solo la parte que se ve")
                }),
                Focus(1),
                Wait(2),
                Type("f(x) := if x < 0 then -x^2 else x^2 + 1$\nwxplot2d([f(x)], [x, -1, 1])$"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("una función a trozos con if se dibuja", |a| a.cells[1].result.as_ref().is_some_and(|r| r.error.is_none() && r.outputs.iter().any(|o| matches!(o.value, Expr::Plot(_))))),
            ],
            "parar" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("block([i: 0], while true do i: i + 1)"),
                Press(Key::Enter, shift),
                Wait(20),
                Check("un bucle sin fin no congela la ventana: se ve «Calculando…»", |a| a.busy() && a.marks.iter().any(|(n, _)| *n == "parar")),
                Type("2 + 2"),
                Press(Key::Enter, shift),
                Wait(3),
                Check("mientras, otra celda espera en la cola", |a| a.queued.len() == 1),
                ClickUi("parar"),
                WaitIdle,
                Check("«Parar» lo detiene con un aviso", |a| a.cells[0].result.as_ref().and_then(|r| r.error.as_ref()).is_some_and(|e| e.msg.contains("parado"))),
                Check("y la cola se vacía sin calcular", |a| a.cells[1].result.is_none()),
                Focus(1),
                Wait(2),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("después se sigue calculando con normalidad", |a| equals(a, 1, "4")),
            ],
            "pdf" => vec![
                Call(|a| open_test_notebook(a, "practica1")),
                WaitIdle,
                Call(|a| {
                    let p = report_dir(a).join("prueba_practica1.pdf");
                    let _ = std::fs::remove_file(&p);
                    if let Err(e) = a.export_pdf_to(&p) {
                        a.status = e;
                    }
                }),
                Wait(2),
                Check("la práctica 1 se exporta a PDF (varias hojas)", |a| {
                    let p = report_dir(a).join("prueba_practica1.pdf");
                    let bytes = std::fs::read(p).unwrap_or_default();
                    let pages = bytes.windows(12).filter(|w| *w == b"/Type /Page ").count();
                    bytes.starts_with(b"%PDF-1.4") && bytes.ends_with(b"%%EOF\n") && pages >= 3
                }),
                Check("con las fuentes de las fórmulas (Times) y la información del documento", |a| {
                    let bytes = std::fs::read(report_dir(a).join("prueba_practica1.pdf")).unwrap_or_default();
                    let has = |n: &[u8]| bytes.windows(n.len()).any(|w| w == n);
                    has(b"/BaseFont /Times-Italic") && has(b"/BaseFont /Times-Roman") && has(b"/Producer")
                }),
                // Opciones: la ventanita (Ctrl+P) y lo que cambia cada una.
                Press(Key::P, CTRL),
                Wait(3),
                Check("Ctrl+P abre las opciones del PDF", |a| a.pdf_dialog && mark(a, "pdf:dialogo").is_some()),
                ClickUi("pdf:indice"),
                Wait(2),
                Check("se marcan ahí (y se recuerdan en los ajustes)", |a| a.prefs.pdf.toc),
                Press(Key::Escape, Modifiers::NONE),
                Wait(2),
                Check("Esc la cierra", |a| !a.pdf_dialog),
                Call(|a| {
                    let d = report_dir(a);
                    let mut export = |name: &str, o: crate::report::PdfOptions| {
                        a.prefs.pdf = o;
                        let p = d.join(name);
                        let _ = std::fs::remove_file(&p);
                        let _ = a.export_pdf_to(&p);
                    };
                    let base = crate::report::PdfOptions { open: false, ..Default::default() };
                    export("opc_sin_entradas.pdf", crate::report::PdfOptions { inputs: false, ..base });
                    export("opc_indice.pdf", crate::report::PdfOptions { toc: true, ..base });
                    export("opc_apaisado.pdf", crate::report::PdfOptions { landscape: true, ..base });
                    export("opc_a3.pdf", crate::report::PdfOptions { a3: true, ..base });
                    a.prefs.pdf = crate::report::PdfOptions::default();
                }),
                Wait(2),
                Check("sin lo escrito, el PDF es más corto", |a| {
                    let d = report_dir(a);
                    let size = |n: &str| std::fs::metadata(d.join(n)).map(|m| m.len()).unwrap_or(0);
                    size("opc_sin_entradas.pdf") > 0 && size("opc_sin_entradas.pdf") < size("prueba_practica1.pdf")
                }),
                Check("con índice, una hoja más (con «Índice» y la hoja de cada sección)", |a| {
                    let d = report_dir(a);
                    let pages = |n: &str| std::fs::read(d.join(n)).unwrap_or_default().windows(12).filter(|w| *w == b"/Type /Page ").count();
                    pages("opc_indice.pdf") == pages("prueba_practica1.pdf") + 1
                }),
                Check("apaisado y A3 tienen su tamaño de hoja", |a| {
                    let d = report_dir(a);
                    let has = |n: &str, what: &[u8]| std::fs::read(d.join(n)).unwrap_or_default().windows(what.len()).any(|w| w == what);
                    has("opc_apaisado.pdf", b"/MediaBox [0 0 841.89 595.28]") && has("opc_a3.pdf", b"/MediaBox [0 0 841.89 1190.55]")
                }),
            ],
            "autoguardado" => vec![
                Call(|a| {
                    let dir = report_dir(a).join("recuperacion_prueba");
                    let _ = std::fs::remove_dir_all(&dir);
                    a.recovery_dir = Some(dir);
                }),
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("integrate(x^2, x)"),
                Wait(3),
                Call(|a| a.autosave_now()),
                Check("con cambios sin guardar se escribe una copia de recuperación", |a| {
                    let dir = report_dir(a).join("recuperacion_prueba");
                    std::fs::read_dir(dir).map(|d| d.flatten().count()).unwrap_or(0) == 1
                }),
                Call(|a| {
                    // Como si Integra se hubiera cerrado de golpe: la copia es «vieja» y otra
                    // ventana la encuentra al arrancar.
                    let dir = report_dir(a).join("recuperacion_prueba");
                    if let Some(f) = std::fs::read_dir(&dir).ok().and_then(|mut d| d.next()).and_then(|e| e.ok()) {
                        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
                        if let Ok(file) = std::fs::OpenOptions::new().write(true).open(f.path()) {
                            let _ = file.set_modified(old);
                        }
                    }
                    a.load_notebook(Notebook::default(), None, false);
                    a.find_recovery();
                }),
                Wait(3),
                Check("al volver a abrir se ofrece recuperarla", |a| a.offered.is_some() && a.marks.iter().any(|(n, _)| *n == "recuperar")),
                ClickUi("recuperar"),
                WaitIdle,
                Check("«Recuperarlo» devuelve lo escrito y lo calcula", |a| a.cells[0].input == "integrate(x^2, x)" && equals(a, 0, "x^3/3")),
                Check("y la copia ya usada se borra", |a| {
                    let dir = report_dir(a).join("recuperacion_prueba");
                    std::fs::read_dir(dir).map(|d| d.flatten().count()).unwrap_or(0) == 0
                }),
                Call(|a| {
                    let p = report_dir(a).join("prueba_autoguardado.integra");
                    let _ = a.save_to(&p);
                    a.cells[0].input = "diff(x^3, x)".into();
                    a.dirty = true;
                    a.autosave_now();
                }),
                Check("un .integra con nombre se guarda solo", |a| {
                    let text = std::fs::read_to_string(report_dir(a).join("prueba_autoguardado.integra")).unwrap_or_default();
                    text.contains("diff(x^3, x)") && !a.dirty
                }),
            ],
            "errores" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("integrat(x^2, x)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("un nombre mal escrito sugiere el bueno", |a| a.cells[0].result.as_ref().and_then(|r| r.error.as_ref()).is_some_and(|e| e.msg.contains("integrate"))),
                Type("(1 + 2"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("un paréntesis sin cerrar se explica y se señala", |a| a.cells[1].result.as_ref().and_then(|r| r.error.as_ref()).is_some_and(|e| e.pos.is_some() && e.msg.contains(')'))),
                Type("1/0"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("1/0 avisa de que no está definido", |a| a.cells[2].result.as_ref().is_some_and(|r| r.outputs.first().is_some_and(|o| o.note.is_some()))),
            ],
            "oscuro" => vec![
                Call(fresh),
                Wait(3),
                Check("en las pruebas arranca en claro (no depende del tema de Windows)", |a| !a.pal.dark && !a.probe.visuals_dark && lum(a.probe.panel) > 200),
                Call(|a| a.window_theme_sent = 0),
                ClickUi("barra:tema"),
                Wait(4),
                Check("el botón del tema pasa a oscuro", |a| a.prefs.theme == ThemeMode::Dark && a.pal.dark),
                Check("y se le pide a Windows la barra de título oscura", |a| a.window_theme_sent >= 1 && a.window_theme() == Some((ThemeMode::Dark, true))),
                Check("en oscuro nada se queda con los colores claros de serie (paneles, ventanas, campos, texto)", |a| {
                    let p = &a.probe;
                    p.visuals_dark && lum(p.panel) < 70 && lum(p.window) < 70 && lum(p.field) < 70 && lum(p.text) > 180
                }),
                Call(|a| {
                    a.show_help = true;
                    a.open_assistant(crate::assist::Kind::Integrate);
                }),
                Wait(4),
                Check("los asistentes y la ayuda se abren también en oscuro", |a| a.assistant.is_some() && a.show_help && a.probe.visuals_dark),
                Call(|a| {
                    a.show_help = false;
                    a.assistant = None;
                }),
                ClickUi("barra:tema"),
                Wait(4),
                Check("otra pulsación: «como Windows» (la barra de título sigue al sistema)", |a| a.prefs.theme == ThemeMode::System && a.window_theme() == Some((ThemeMode::System, a.pal.dark))),
                ClickUi("barra:tema"),
                Wait(4),
                Check("y otra: claro, con todo claro otra vez", |a| a.prefs.theme == ThemeMode::Light && !a.pal.dark && lum(a.probe.panel) > 200 && lum(a.probe.text) < 90 && a.window_theme() == Some((ThemeMode::Light, false))),
            ],
            "deshacer" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("1+1"),
                Press(Key::Enter, shift),
                WaitIdle,
                Type("2+2"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("hay tres celdas: dos calculadas y una nueva", |a| a.cells.len() == 3 && equals(a, 0, "2") && equals(a, 1, "4")),
                Focus(0),
                Wait(3),
                ClickUi("celda:borrar"),
                Wait(3),
                Check("la papelera de la celda la borra", |a| a.cells.len() == 2 && a.cells[0].input == "2+2"),
                Press(Key::Z, CTRL),
                Wait(3),
                Check("Ctrl+Z la recupera en su sitio, con su resultado", |a| a.cells.len() == 3 && a.cells[0].input == "1+1" && equals(a, 0, "2")),
                Press(Key::Y, CTRL),
                Wait(3),
                Check("Ctrl+Y la vuelve a borrar", |a| a.cells.len() == 2 && a.cells[0].input == "2+2"),
                ClickUi("barra:deshacer"),
                Wait(3),
                Check("el botón de deshacer de la barra hace lo mismo que Ctrl+Z", |a| a.cells.len() == 3 && a.cells[0].input == "1+1" && a.active == 0),
                Press(Key::ArrowDown, Modifiers::ALT),
                Wait(3),
                Check("Alt+↓ baja la celda", |a| a.cells[1].input == "1+1" && a.active == 1),
                Press(Key::Z, CTRL),
                Wait(3),
                Check("y Ctrl+Z la devuelve arriba", |a| a.cells[0].input == "1+1" && a.cells[1].input == "2+2"),
                Press(Key::Num2, CTRL),
                Wait(3),
                Check("Ctrl+2 convierte la celda en texto", |a| a.cells[a.active].kind == CellKind::Text),
                Press(Key::Z, CTRL),
                Wait(3),
                Check("y Ctrl+Z la deja otra vez de cálculo", |a| a.cells.iter().all(|c| c.kind == CellKind::Math)),
                ClickUi("celda:duplicar"),
                Wait(3),
                Check("duplicar añade una copia debajo", |a| a.cells.len() == 4 && a.cells[a.active].input == a.cells[a.active - 1].input),
                Type(" + 5"),
                Wait(2),
                Press(Key::Z, CTRL),
                Wait(3),
                Check("después de escribir, Ctrl+Z es del texto: no quita celdas", |a| a.cells.len() == 4),
                ClickUi("barra:deshacer"),
                Wait(3),
                Check("el botón de la barra sí deshace la operación con celdas (quita la copia)", |a| a.cells.len() == 3),
            ],
            "interfaz" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("integrate(x^2 + 3*x + 1, x) + diff(sin(x)*cos(x)*exp(x), x) + limit(sin(x)/x, x, 0) + taylor(cos(x), x, 0, 8) + sum(k, k, 1, 100) + 1"),
                Wait(3),
                Check("los botones de la celda no pisan lo escrito aunque la línea sea larga", |a| match (mark(a, "celda:calcular"), mark(a, "celda:borrar"), mark(a, "celda:entrada")) {
                    (Some(b), Some(d), Some(e)) => !b.intersects(e) && !d.intersects(e) && e.width() > 400.0,
                    _ => false,
                }),
                Check("todos los símbolos de la interfaz existen en las fuentes (ninguno sale como un cuadro)", |a| a.probe.missing_glyphs.is_empty()),
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("velocidad: 12"),
                Press(Key::Enter, shift),
                WaitIdle,
                Type("block([i: 0], while true do i: i + 1)"),
                Press(Key::Enter, shift),
                Wait(20),
                Check("mientras se calcula, el panel de variables sigue enseñando lo definido", |a| a.busy() && a.defs.vars.iter().any(|(n, _)| n == "velocidad")),
                Type("velo"),
                Wait(3),
                Check("y el autocompletado sigue ofreciendo las variables", |a| a.busy() && a.completion.as_ref().is_some_and(|c| c.items.iter().any(|i| i.0 == "velocidad"))),
                Press(Key::Escape, Modifiers::NONE),
                Wait(2),
                ClickUi("parar"),
                WaitIdle,
                Call(|a| {
                    if let Some(c) = a.cells.get_mut(2) {
                        c.input.clear();
                    }
                }),
                Focus(2),
                Wait(3),
                Type("2+3"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("después de parar, el cálculo siguiente dice «Calculado» (antes se quedaba en «Cálculo parado»)", |a| equals(a, 2, "5") && a.status.starts_with("Calculado")),
                Call(|a| {
                    let nb = Notebook { cells: (0..40).map(|k| Cell::math(&if k < 39 { format!("{k} + 1") } else { String::new() })).collect(), ..Default::default() };
                    a.load_notebook(nb, None, false);
                    a.scroll_align = Some(egui::Align::Max);
                    a.show_cell(39);
                }),
                Wait(10),
                Type("integ"),
                Wait(4),
                Check("al final de la ventana, la lista de autocompletado se abre hacia arriba y cabe entera", |a| a.completion_above && mark(a, "autocompletar").is_some_and(|r| a.probe.screen.contains_rect(r) && r.height() > 60.0)),
                Press(Key::Escape, Modifiers::NONE),
                Wait(2),
                Call(|a| {
                    a.scroll_align = None;
                    a.show_cell(5);
                }),
                Wait(8),
                Press(Key::ArrowDown, Modifiers::NONE),
                Wait(4),
                Check("↓ en la última línea de una celda pasa a la de abajo", |a| a.active == 6),
                Press(Key::ArrowUp, Modifiers::NONE),
                Wait(4),
                Press(Key::ArrowUp, Modifiers::NONE),
                Wait(4),
                Check("y ↑ en la primera, a la de arriba", |a| a.active == 4),
                ClickUi("barra:paleta"),
                Wait(3),
                Check("el botón de la barra pliega la paleta", |a| !a.prefs.show_palette && mark(a, "paleta:integral").is_none()),
                ClickUi("barra:paleta"),
                Wait(3),
                Check("y la vuelve a sacar", |a| a.prefs.show_palette && mark(a, "paleta:integral").is_some()),
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("plot(x, x, 0, 1)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Wait(6),
                Check("la leyenda de una gráfica se aparta de la esquina por donde pasa la curva", |a| a.plots.values().any(|v| v.legend_corner() != 0)),
                Call(|a| {
                    a.show_about = true;
                    a.open_assistant(crate::assist::Kind::Solve);
                }),
                Wait(3),
                Check("abrir un asistente cierra «Acerca de»: nunca hay dos ventanas de diálogo", |a| a.assistant.is_some() && !a.show_about),
                Call(|a| a.assistant = None),
            ],
            // El aviso de versión nueva, sin salir a la red: el estado se pone a mano.
            "actualizar" => vec![
                Call(|a| {
                    fresh(a);
                    a.updater.set(crate::update::Status::Ready { version: "9.9.9".into(), notes: "• Novedad de prueba".into(), file: std::path::PathBuf::from("no-existe.descarga") });
                }),
                Wait(3),
                Check("con una versión nueva ya bajada sale el aviso con «Actualizar»", |a| mark(a, "actualizar").is_some() && mark(a, "actualizar:luego").is_some()),
                ClickUi("actualizar:luego"),
                Wait(3),
                Check("«Ahora no» quita el aviso y lo deja para mañana", |a| mark(a, "actualizar").is_none() && a.prefs.update_later_until > 0),
                Call(|a| a.update_manual = true),
                Wait(3),
                Check("al buscarla a mano vuelve a salir", |a| mark(a, "actualizar").is_some()),
                ClickUi("actualizar"),
                Wait(3),
                Check("después de «Actualizar» se ofrece reiniciar (en las pruebas no se cambia el ejecutable)", |a| {
                    mark(a, "actualizar:reiniciar").is_some() && matches!(a.updater.status(), crate::update::Status::Installed { .. })
                }),
                ClickUi("actualizar:reiniciar"),
                Wait(3),
                Check("«Reiniciar ahora» no cierra la ventana en una autoprueba", |a| a.status.contains("no se reinicia")),
                Call(|a| a.check_updates(&egui::Context::default(), true)),
                Wait(2),
                Check("en las autopruebas no se sale a la red a buscar versiones", |a| a.status.contains("no se buscan") && matches!(a.updater.status(), crate::update::Status::Installed { .. })),
                Call(|a| {
                    a.updater.set(crate::update::Status::Idle);
                    a.open_prefs();
                }),
                Wait(3),
                Check("Preferencias tiene la casilla de buscar versiones al abrir, marcada de fábrica", |a| mark(a, "prefs:actualizar").is_some() && crate::app::Prefs::default().auto_update),
                Call(|a| a.show_prefs = false),
            ],
            "buscar" => vec![
                Call(|a| {
                    let cells = vec![Cell::new(CellKind::Math, "integrate(x^2, x)"), Cell::new(CellKind::Text, "La Función x^2 al cuadrado"), Cell::new(CellKind::Math, "diff(x^2, x)")];
                    a.load_notebook(Notebook { version: 1, cells, graphs: Default::default() }, None, false);
                    a.dirty = false;
                }),
                Wait(3),
                Focus(0),
                Wait(2),
                Press(Key::F, CTRL),
                Wait(3),
                Check("Ctrl+F abre la barra de buscar", |a| a.find.is_some() && mark(a, "buscar:texto").is_some()),
                Type("X^2"),
                Wait(3),
                Check("encuentra las 3 apariciones (sin distinguir mayúsculas, también en el texto)", |a| a.hits.len() == 3),
                Press(Key::Enter, Modifiers::NONE),
                Wait(3),
                Check("Intro pasa a la siguiente y la celda se marca", |a| a.find.as_ref().is_some_and(|f| f.current == 1) && a.active == 1),
                Press(Key::Enter, shift),
                Wait(2),
                Check("Mayús+Intro vuelve a la anterior", |a| a.find.as_ref().is_some_and(|f| f.current == 0) && a.active == 0),
                Press(Key::F3, Modifiers::NONE),
                Press(Key::F3, Modifiers::NONE),
                Press(Key::F3, Modifiers::NONE),
                Wait(2),
                Check("F3 da la vuelta al llegar al final", |a| a.find.as_ref().is_some_and(|f| f.current == 0)),
                Call(|a| {
                    if let Some(f) = &mut a.find {
                        f.query = "funcion".into();
                    }
                }),
                Wait(2),
                Check("«funcion» encuentra «Función» (sin tildes)", |a| a.hits.len() == 1 && a.hits[0].cell == 1),
                ClickUi("buscar:exacto"),
                Wait(2),
                Check("con «Aa» distingue las tildes", |a| a.hits.is_empty()),
                ClickUi("buscar:exacto"),
                Call(|a| {
                    if let Some(f) = &mut a.find {
                        f.query = "x^2".into();
                        f.current = 0;
                    }
                    // Ctrl+H va a la primera aparición desde la celda activa.
                    a.active = 0;
                }),
                Press(Key::H, CTRL),
                Wait(3),
                Check("Ctrl+H enseña reemplazar", |a| a.find.as_ref().is_some_and(|f| f.show_replace) && mark(a, "buscar:reemplazo").is_some()),
                ClickUi("buscar:reemplazo"),
                Wait(2),
                Type("t^3"),
                Wait(2),
                ClickUi("buscar:uno"),
                Wait(3),
                Check("«Reemplazar» cambia la primera y pasa a la siguiente", |a| a.cells[0].input == "integrate(t^3, x)" && a.cells[2].input == "diff(x^2, x)" && a.hits.len() == 2),
                ClickUi("buscar:todo"),
                Wait(3),
                Check("«Todo» cambia las demás", |a| a.cells[1].input == "La Función t^3 al cuadrado" && a.cells[2].input == "diff(t^3, x)" && a.hits.is_empty()),
                Press(Key::Z, CTRL),
                Wait(3),
                Check("Ctrl+Z deshace «Todo» de una vez", |a| a.cells[2].input == "diff(x^2, x)" && a.cells[1].input.contains("x^2") && a.cells[0].input == "integrate(t^3, x)"),
                Press(Key::Z, CTRL),
                Wait(3),
                Check("otra vez, el primer reemplazo", |a| a.cells[0].input == "integrate(x^2, x)"),
                Press(Key::Y, CTRL),
                Wait(3),
                Check("Ctrl+Y lo rehace", |a| a.cells[0].input == "integrate(t^3, x)"),
                ClickUi("buscar:texto"),
                Wait(3),
                Press(Key::Escape, Modifiers::NONE),
                Wait(4),
                Check("Esc cierra la barra y lleva el cursor a la aparición, seleccionada", |a| a.find.is_none() && a.select.is_none() && a.focus.is_none() && (a.active == 1 || a.active == 2)),
            ],
            "recientes" => vec![
                Call(|a| {
                    let cells = (1..=4).map(|k| Cell::new(CellKind::Math, &format!("{k} + {k}"))).collect();
                    a.load_notebook(Notebook { version: 1, cells, graphs: Default::default() }, None, false);
                    a.prefs.recent.clear();
                    let d = report_dir(a);
                    let _ = a.save_to(&d.join("reciente_a.integra"));
                    let _ = a.save_to(&d.join("reciente_b.wxm"));
                }),
                Wait(2),
                Check("guardar pone el archivo el primero de Recientes", |a| a.prefs.recent.len() == 2 && a.prefs.recent[0].ends_with("reciente_b.wxm") && a.prefs.recent[1].ends_with("reciente_a.integra")),
                Call(|a| {
                    let p = report_dir(a).join("reciente_a.integra");
                    a.open_path(&p);
                }),
                WaitIdle,
                Check("abrir lo sube y no lo repite", |a| a.prefs.recent.len() == 2 && a.prefs.recent[0].ends_with("reciente_a.integra")),
                ClickUi("menu:archivo"),
                Wait(3),
                ClickUi("menu:recientes"),
                Wait(3),
                Check("Archivo → Recientes enseña la lista", |a| mark(a, "menu:recientes").is_some()),
                Press(Key::Escape, Modifiers::NONE),
                Wait(2),
                Focus(1),
                Wait(2),
                Press(Key::End, CTRL),
                Wait(3),
                Check("Ctrl+Fin va a la última celda", |a| a.active == a.cells.len() - 1 && a.cells.len() == 4),
                Press(Key::Home, CTRL),
                Wait(3),
                Check("Ctrl+Inicio vuelve a la primera", |a| a.active == 0),
            ],
            "plegar" => vec![
                Call(|a| {
                    use CellKind::*;
                    let cells = vec![
                        Cell::new(Title, "Práctica"),        // 0
                        Cell::new(Section, "Ejercicio 1"),   // 1
                        Cell::math("a: 2"),                  // 2
                        Cell::new(Text, "texto del 1"),      // 3
                        Cell::new(Section, "Ejercicio 2"),   // 4
                        Cell::math("a + 1"),                 // 5
                        Cell::new(Subsection, "Apartado b"), // 6
                        Cell::math("a^2"),                   // 7
                        Cell::new(Section, "Ejercicio 3"),   // 8
                        Cell::math("zzz: 5"),                // 9
                    ];
                    a.load_notebook(Notebook { version: 1, cells, graphs: Default::default() }, None, false);
                    a.eval_all();
                    a.dirty = false;
                }),
                WaitIdle,
                Focus(1),
                Wait(3),
                ClickUi("celda:plegar"),
                Wait(3),
                Check("el triángulo pliega la sección: oculta lo que hay hasta la sección siguiente", |a| folds(a) == [1] && visible(a) == [0, 1, 4, 5, 6, 7, 8, 9]),
                Check("bajo el título sale el aviso de lo plegado", |a| mark(a, "celda:plegadas").is_some()),
                Check("plegar es un cambio del cuaderno (se guarda en el archivo)", |a| a.dirty),
                Focus(1),
                Wait(3),
                Press(Key::ArrowDown, Modifiers::NONE),
                Wait(3),
                Check("↓ salta lo plegado", |a| a.active == 4),
                Press(Key::ArrowUp, Modifiers::NONE),
                Wait(3),
                Check("↑ vuelve al título plegado", |a| a.active == 1),
                Press(Key::ArrowDown, Modifiers::ALT),
                Wait(3),
                Check("Alt+↓ baja la sección plegada entera, por debajo de la siguiente", |a| {
                    a.cells[1].input == "Ejercicio 2" && a.cells[5].input == "Ejercicio 1" && a.cells[5].folded && a.cells[6].input == "a: 2" && a.cells[7].input == "texto del 1" && a.active == 5
                }),
                Press(Key::Z, CTRL),
                Wait(3),
                Check("Ctrl+Z la deja donde estaba, plegada", |a| a.cells[1].input == "Ejercicio 1" && a.cells[2].input == "a: 2" && folds(a) == [1] && a.active == 1),
                Press(Key::ArrowRight, Modifiers::ALT),
                Wait(3),
                Check("Alt+→ la despliega", |a| folds(a).is_empty() && visible(a).len() == 10),
                Focus(7),
                Wait(3),
                Press(Key::ArrowLeft, Modifiers::ALT),
                Wait(3),
                Check("Alt+← en una celda pliega su apartado y el cursor pasa al título", |a| folds(a) == [6] && a.active == 6 && visible(a) == [0, 1, 2, 3, 4, 5, 6, 8, 9]),
                Press(Key::ArrowLeft, Modifiers::ALT),
                Wait(3),
                Check("otra vez, pliega la sección de fuera", |a| folds(a) == [4, 6] && a.active == 4 && visible(a) == [0, 1, 2, 3, 4, 8, 9]),
                Press(Key::F, CTRL),
                Wait(3),
                Type("a^2"),
                Wait(4),
                Check("buscar algo que está plegado lo despliega", |a| folds(a).is_empty() && a.active == 7),
                Press(Key::Escape, Modifiers::NONE),
                Wait(3),
                Call(|a| a.fold_all(true)),
                Wait(3),
                Check("«Plegar todas las secciones» deja a la vista el título y las secciones", |a| folds(a) == [1, 4, 6, 8] && visible(a) == [0, 1, 4, 8]),
                Call(|a| {
                    let d = report_dir(a);
                    for name in ["plegar.wxmx", "plegar.wxm", "plegar.integra"] {
                        let _ = a.save_to(&d.join(name));
                    }
                    a.open_path(&d.join("plegar.wxmx"));
                }),
                WaitIdle,
                Check("guardado como .wxmx y vuelto a abrir, sigue plegado igual", |a| a.cells.len() == 10 && folds(a) == [1, 4, 6, 8] && visible(a) == [0, 1, 4, 8]),
                Call(|a| a.open_path(&report_dir(a).join("plegar.wxm"))),
                WaitIdle,
                Check("también como .wxm", |a| a.cells.len() == 10 && folds(a) == [1, 4, 6, 8]),
                Call(|a| {
                    a.open_path(&report_dir(a).join("plegar.integra"));
                    a.path = None;
                }),
                WaitIdle,
                Check("y como .integra", |a| a.cells.len() == 10 && folds(a) == [1, 4, 6, 8] && a.cells[2].input == "a: 2"),
                Check("al abrir, lo plegado también se calcula", |a| a.cells.iter().filter(|c| c.kind == CellKind::Math).all(|c| c.count.is_some()) && no_errors(a)),
                Focus(8),
                Wait(3),
                ClickUi("celda:borrar"),
                Wait(3),
                Check("borrar una sección plegada la borra con lo que oculta", |a| a.cells.len() == 8 && !a.cells.iter().any(|c| c.input.contains("zzz"))),
                Press(Key::Z, CTRL),
                Wait(3),
                Check("y Ctrl+Z la recupera, plegada", |a| a.cells.len() == 10 && a.cells[8].folded && a.cells[9].input.contains("zzz")),
                Focus(1),
                Wait(3),
                ClickUi("celda:duplicar"),
                Wait(3),
                Check("duplicar una sección plegada la copia entera, justo después", |a| {
                    a.cells.len() == 13 && a.cells[4].input == "Ejercicio 1" && a.cells[4].folded && a.cells[5].input == "a: 2" && a.cells[7].input == "Ejercicio 2" && a.active == 4
                }),
                ClickUi("celda:plegadas"),
                Wait(3),
                Check("pulsar el aviso despliega", |a| !a.cells[4].folded && !a.hidden()[5]),
                Focus(5),
                Wait(3),
                Call(|a| a.set_folded(4, true)),
                Wait(3),
                Check("plegar con el cursor dentro lo lleva al título", |a| a.active == 4 && a.hidden()[5]),
                Focus(2),
                Wait(3),
                Check("dar el foco a una celda plegada (desde el índice, por ejemplo) la despliega", |a| !a.cells[1].folded && a.active == 2),
                Call(|a| a.fold_all(false)),
                Wait(3),
                Check("«Desplegar todo»", |a| folds(a).is_empty() && visible(a).len() == 13),
            ],
            "copiar" => vec![
                Call(fresh),
                Wait(3),
                Focus(0),
                Wait(2),
                Type("expand((x + 1)^2)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Type("integrate(x^2, x)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("dos resultados y el cursor escribiendo en la tercera celda", |a| a.cells.len() == 3 && a.active == 2 && a.picked.is_none()),
                ClickUi("resultado"),
                Wait(3),
                Check("un clic en un resultado lo elige (y la celda pasa a ser la activa)", |a| a.picked == Some((a.cells[0].id, 0)) && a.active == 0 && mark(a, "resultado:elegido").is_some()),
                Check("y deja de escribirse en la celda (Ctrl+C es del resultado)", |a| a.focus.is_none() && a.status.contains("Ctrl+C")),
                Copy(CTRL),
                Wait(2),
                Check("Ctrl+C lo copia como texto", |a| a.copied.is_some() && a.copied == result(a, 0).map(integra_core::text::linear)),
                Copy(Modifiers { shift: true, ..CTRL }),
                Wait(2),
                Check("Ctrl+Mayús+C, como LaTeX", |a| a.copied.is_some() && a.copied == result(a, 0).map(integra_core::text::latex)),
                Press(Key::Escape, Modifiers::NONE),
                Wait(2),
                Check("Esc lo suelta", |a| a.picked.is_none()),
                Call(|a| a.copied = None),
                ClickUi("resultado"),
                Wait(2),
                ClickUi("resultado:copiar"),
                Wait(2),
                Check("el botón de copiar que sale al pasar el ratón también lo copia", |a| a.copied.is_some() && a.copied == result(a, 0).map(integra_core::text::linear)),
                ClickUi("resultado"),
                Wait(3),
                Focus(1),
                Wait(3),
                Check("escribir en una celda lo suelta", |a| a.picked.is_none() && a.active == 1),
                ClickUi("resultado"),
                Wait(3),
                ClickUi("celda:hueco"),
                Wait(3),
                Check("pulsar en un hueco de la celda lleva el cursor a ella (y suelta el resultado)", |a| a.picked.is_none() && a.active == 0 && a.cursor.is_some_and(|(c, _)| c == a.cells[0].id)),
                Call(|a| a.copied = None),
                Copy(CTRL),
                Wait(2),
                Check("Ctrl+C mientras se escribe es del editor (no copia ningún resultado)", |a| a.copied.is_none()),
                ClickUi("resultado"),
                Wait(3),
                Call(|a| a.eval_cell(0)),
                WaitIdle,
                Check("al recalcular la celda, el resultado deja de estar elegido", |a| a.picked.is_none()),
            ],
            "formato" => vec![
                Call(|a| {
                    let cells = vec![
                        Cell::new(CellKind::Text, "La **derivada** de $x^3$ es $3 x^2$, y `diff` la calcula.\n- uno\n  - dentro\n2. dos\n\n$$integrate(x^2, x, 0, 1) = 1/3$$"),
                        Cell::new(CellKind::Text, "Hola mundo"),
                        Cell::math(""),
                    ];
                    a.load_notebook(Notebook { version: 1, cells, graphs: Default::default() }, None, false);
                    a.dirty = false;
                }),
                Wait(4),
                Check("sin el cursor, las celdas de texto se ven con formato", |a| a.active == 2 && text_views(a) == 2),
                ClickUi("texto:vista"),
                Wait(3),
                Check("al pulsar una, se escribe en ella (tal cual, con los signos)", |a| a.active == 0 && a.cursor.is_some_and(|(c, _)| c == a.cells[0].id) && text_views(a) == 1),
                Call(|a| select_in(a, 1, 5, 10)),
                Wait(3),
                Press(Key::B, CTRL),
                Wait(3),
                Check("Ctrl+B pone en negrita lo seleccionado", |a| a.cells[1].input == "Hola **mundo**"),
                Press(Key::B, CTRL),
                Wait(3),
                Check("otra vez Ctrl+B se la quita", |a| a.cells[1].input == "Hola mundo"),
                Call(|a| select_in(a, 1, 0, 4)),
                Wait(3),
                Press(Key::I, CTRL),
                Wait(3),
                Check("Ctrl+I, en cursiva", |a| a.cells[1].input == "*Hola* mundo"),
                Call(|a| {
                    let n = a.cells[1].input.chars().count();
                    select_in(a, 1, n, n);
                }),
                Wait(3),
                Type(" "),
                Press(Key::B, CTRL),
                Wait(3),
                Type("fin"),
                Wait(2),
                Check("sin nada seleccionado, Ctrl+B deja los signos y se escribe entre ellos", |a| a.cells[1].input == "*Hola* mundo **fin**"),
                Focus(2),
                Wait(3),
                Check("al salir, el texto vuelve a verse con formato", |a| text_views(a) == 2),
                Check("en LaTeX sale con su formato", |a| {
                    let l = a.notebook().to_latex(&[]);
                    l.contains("\\textbf{derivada}") && l.contains("\\begin{itemize}") && l.contains("\\textbf{fin}") && l.contains("\\emph{Hola}")
                }),
                Call(|a| {
                    let p = report_dir(a).join("formato.pdf");
                    a.status = match crate::report::export_pdf(a, &p) {
                        Ok(n) => format!("pdf {n}"),
                        Err(e) => e,
                    };
                }),
                Check("y se exporta a PDF (en una hoja)", |a| a.status == "pdf 1"),
            ],
            "graficas" => vec![
                Call(|a| {
                    fresh(a);
                    a.set_graph_mode(true);
                    for t in ["x^2 - 1", "a*sin(x)", "x^2 + y^2 = 4", "(1, 2)", "y = 2x + b"] {
                        a.graphs.add_line(t);
                    }
                }),
                Wait(4),
                Check("las cinco líneas se entienden y salen deslizadores para a y b", |a| a.graph_mode && a.graphs.errors() == 0 && a.graphs.param_names() == ["a", "b"]),
                Check("el lienzo enseña los puntos notables", |a| mark(a, "graficas:lienzo").is_some() && mark(a, "graficas:notable").is_some()),
                Check("de x² − 1: raíces en −1 y 1 y mínimo en (0, −1)", |a| {
                    let n: Vec<_> = a.graphs.notables().iter().filter(|(_, k)| *k == 0).map(|(p, _)| *p).collect();
                    let root = |x: f64| n.iter().any(|p| p.kind == integra_core::explore::Kind::Root && (p.x - x).abs() < 1e-6);
                    root(-1.0) && root(1.0) && n.iter().any(|p| p.kind == integra_core::explore::Kind::Min && p.x.abs() < 1e-5 && (p.y + 1.0).abs() < 1e-9)
                }),
                Call(|a| a.graphs.set_param("a", 2.0)),
                Wait(3),
                Check("mover el deslizador cambia la curva", |a| a.graphs.value_at(1, std::f64::consts::FRAC_PI_2).is_some_and(|v| (v - 2.0).abs() < 1e-9)),
                ClickUi("graficas:nueva"),
                Wait(2),
                Type("x^3"),
                Press(Key::Enter, Modifiers::NONE),
                Wait(3),
                Check("Intro añade la línea y deja el cursor para la siguiente", |a| a.graphs.lines.len() == 6 && a.graphs.lines[5].text == "x^3" && a.graphs.new_text.is_empty()),
                Type("x^2 +"),
                Press(Key::Enter, Modifiers::NONE),
                Wait(3),
                Check("un error se explica en su línea", |a| a.graphs.lines.len() == 7 && a.graphs.error_of(6).is_some()),
                ClickUi("graficas:color0"),
                Wait(2),
                Check("el punto de color oculta la curva", |a| !a.graphs.lines[0].visible),
                ClickUi("graficas:color0"),
                Call(|a| a.graphs.view = [-10.0, 10.0, -6.0, 6.0]),
                Wait(2),
                DragUi("graficas:lienzo", 120.0, 0.0),
                Wait(2),
                Check("arrastrar el lienzo mueve la vista", |a| a.graphs.view[0] < -10.5 && a.graphs.view[1] < 9.5),
                ClickUi("graficas:encuadrar"),
                Wait(2),
                Check("«Encuadrar» deja la vista ajustada a lo que se dibuja", |a| !a.graphs.equal && a.graphs.view[1] > a.graphs.view[0]),
                Call(|a| {
                    a.graphs.lines.truncate(6);
                    a.graphs.lines[2].visible = false;
                }),
                Wait(3),
                ClickUi("graficas:cuaderno"),
                WaitIdle,
                Check("«Llevar al cuaderno» deja la gráfica en una celda calculada, sin errores", |a| {
                    !a.graph_mode && a.cells.iter().any(|c| c.input.starts_with("plot2d(") && c.result.as_ref().is_some_and(|r| r.error.is_none() && r.outputs.iter().any(|o| matches!(o.value, Expr::Plot(_)))))
                }),
                Call(|a| {
                    let i = a.cells.iter().position(|c| c.input.starts_with("plot2d(")).unwrap_or(0);
                    a.graphs = crate::explorer::Explorer::new();
                    a.plot_to_graphs(i, 0);
                }),
                Wait(3),
                Check("y una gráfica del cuaderno se abre en el modo gráficas, sin errores", |a| a.graph_mode && a.graphs.lines.len() == 5 && a.graphs.errors() == 0),
                Call(|a| {
                    a.graphs.set_param("a", 0.5);
                    let p = report_dir(a).join("graficas.integra");
                    let _ = a.save_to(&p);
                    a.graphs = crate::explorer::Explorer::new();
                    a.open_path(&p);
                    a.path = None;
                    a.set_graph_mode(false);
                }),
                WaitIdle,
                Check("se guarda en el .integra y se vuelve a abrir igual", |a| a.graphs.lines.len() == 5 && a.graphs.errors() == 0),
                Press(Key::G, CTRL),
                Wait(3),
                Check("Ctrl+G pasa al modo gráficas", |a| a.graph_mode && mark(a, "graficas:lienzo").is_some()),
                Call(|a| a.copied = Some(a.notebook().to_json())),
                Press(Key::Num2, CTRL),
                Press(Key::ArrowDown, Modifiers::ALT),
                Press(Key::ArrowLeft, Modifiers::ALT),
                Press(Key::F, CTRL),
                Wait(3),
                Check("en el modo gráficas, los atajos de celdas no tocan el cuaderno (que no se ve)", |a| a.find.is_none() && a.copied.as_deref() == Some(a.notebook().to_json().as_str())),
                ClickUi("modo:cuaderno"),
                Wait(3),
                Check("y el selector de arriba vuelve al cuaderno", |a| !a.graph_mode && mark(a, "graficas:lienzo").is_none()),
                Call(|a| {
                    a.set_graph_mode(true);
                    a.graphs = crate::explorer::Explorer::new();
                    for t in ["tangente(x^2, 1)", "area(x^2, 0, 1)", "trapecios(x^2, 0, 1, 4)", "simpson(x^3, 0, 2)", "rectangulos(x^2, 0, 1, 2)", "y < x^2", "tangente(x^3, a)"] {
                        a.graphs.add_line(t);
                    }
                }),
                Wait(4),
                Check("tangente, área, reglas de integración y regiones se entienden (y la tangente con a tiene deslizador)", |a| a.graphs.errors() == 0 && a.graphs.param_names() == ["a"]),
                Check("cada construcción dice su valor", |a| {
                    a.graphs.note_of(0) == Some("Tangente en x = 1: y = 2·x − 1")
                        && a.graphs.note_of(1) == Some("Integral de 0 a 1: 0.333333")
                        && a.graphs.note_of(2).is_some_and(|n| n.starts_with("Trapecios con n = 4: 0.34375"))
                        && a.graphs.note_of(3).is_some_and(|n| n.starts_with("Simpson con n = 1: 4 "))
                }),
                Call(|a| a.graphs.set_param("a", 2.0)),
                Wait(3),
                Check("mover a mueve la tangente", |a| a.graphs.note_of(6) == Some("Tangente en x = 2: y = 12·x − 16")),
                ClickUi("graficas:cuaderno"),
                WaitIdle,
                Check("«Al cuaderno» lleva la tangente y la integral, sin errores", |a| {
                    !a.graph_mode && a.cells.iter().any(|c| c.input.contains("integrate(x^2, x, 0, 1)") && c.result.as_ref().is_some_and(|r| r.error.is_none()))
                }),
                Call(|a| {
                    a.set_graph_mode(true);
                    a.graphs = crate::explorer::Explorer::new();
                    a.graphs.add_line("a = 3");
                    a.graphs.add_line("a*x");
                    a.graphs.rebuild();
                    a.graphs.set_param("a", 2.0);
                    a.graphs.rebuild();
                    let p = report_dir(a).join("deslizador.integra");
                    let before = a.notebook();
                    let _ = a.save_to(&p);
                    a.open_path(&p);
                    a.path = None;
                    a.copied = Some(if a.notebook() == before { "igual" } else { "distinto" }.into());
                }),
                WaitIdle,
                Check("un deslizador movido se guarda y al abrir sigue donde estaba (aunque la línea diga a = 3)", |a| a.copied.as_deref() == Some("igual") && a.graphs.params.iter().any(|p| p.name == "a" && p.value == 2.0)),
                Wait(3),
                Check("y en el modo gráficas no vuelve al valor de partida", |a| a.graph_mode && a.graphs.params.iter().any(|p| p.name == "a" && p.value == 2.0)),
                Call(|a| {
                    a.graphs = crate::explorer::Explorer::new();
                    for t in ["f(x) = f(x - 1) + 1", "g(x) := g(x + 1)*g(x - 1)", "f(x)", "x^2"] {
                        a.graphs.add_line(t);
                    }
                }),
                Wait(4),
                Check("una función que se llama a sí misma sin fin da un aviso y no cierra el programa", |a| a.graphs.errors() >= 1 && a.graphs.errors() < 4),
                Call(|a| {
                    a.graphs = crate::explorer::Explorer::new();
                    a.copied = None;
                    for t in ["f(x) := cos(x)", "taylor(sin(x), 0, 5)"] {
                        a.graphs.add_line(t);
                    }
                }),
                Wait(4),
                Check("taylor(f, a, n) se entiende con su nota y la función nombrada lleva rótulo", |a| {
                    a.graphs.errors() == 0
                        && a.graphs.note_of(1).is_some_and(|n| n.starts_with("Taylor de grado 5 en x = 0:"))
                        && mark(a, "graficas:rotulo").is_some()
                }),
                ClickUi("graficas:notable"),
                Wait(3),
                Check("un clic sobre un punto notable copia sus coordenadas", |a| {
                    a.copied.as_deref().is_some_and(|s| s.starts_with('(') && s.ends_with(')') && s.contains(", "))
                        && a.status.starts_with("Punto copiado:")
                }),
                ClickUi("graficas:cuaderno"),
                WaitIdle,
                Check("«Al cuaderno» lleva el polinomio de Taylor sin errores", |a| {
                    !a.graph_mode && a.cells.iter().any(|c| c.input.contains("x^5/120") && c.result.as_ref().is_some_and(|r| r.error.is_none()))
                }),
                Call(|a| {
                    a.set_graph_mode(true);
                    a.graphs = crate::explorer::Explorer::new();
                    a.graphs.view = [-10.0, 10.0, -6.0, 6.0];
                    a.graphs.add_line("(1, 1)");
                }),
                Wait(4),
                DragUi("graficas:punto", 100.0, -60.0),
                Wait(3),
                Check("arrastrar un punto en el lienzo actualiza sus coordenadas sin mover la vista", |a| {
                    a.graphs.lines[0].text != "(1, 1)" && a.graphs.view[0] == -10.0 && a.graphs.view[1] == 10.0
                }),
                Call(|a| {
                    a.graphs = crate::explorer::Explorer::new();
                    a.graphs.view = [-10.0, 10.0, -6.0, 6.0];
                    a.graphs.add_line("a = 1");
                    a.graphs.add_line("tangente(x^2, a)");
                }),
                Wait(4),
                DragUi("graficas:punto", 80.0, 0.0),
                Wait(3),
                Check("arrastrar el punto de una tangente con parámetro mueve su deslizador", |a| {
                    a.graphs.params.iter().any(|p| p.name == "a" && p.value > 1.2)
                }),
                Check("y el modo gráficas se exporta a SVG vectorial válido", |a| {
                    let mut g = crate::explorer::Explorer::load(&a.graphs.saved());
                    let svg = g.export_svg(&a.pal, 800.0, 500.0);
                    svg.starts_with("<svg ") && svg.contains("<path ") && svg.contains("<circle ") && svg.contains("<text ") && svg.ends_with("</svg>\n")
                }),
            ],
            "preferencias" => vec![
                Call(fresh),
                Wait(3),
                Press(Key::Comma, CTRL),
                Wait(3),
                Check("Ctrl+, abre Preferencias", |a| a.show_prefs && mark(a, "prefs:ventana").is_some()),
                ClickUi("prefs:oscuro"),
                Wait(3),
                Check("el tema se cambia ahí", |a| a.prefs.theme == ThemeMode::Dark),
                Call(|a| {
                    a.prefs.autosave_secs = 7;
                    a.prefs.time_limit_secs = 1;
                }),
                Check("cada cuánto se guarda sale de Preferencias", |a| a.autosave_every() == std::time::Duration::from_secs(7)),
                Press(Key::Escape, Modifiers::NONE),
                Wait(2),
                Check("Esc la cierra", |a| !a.show_prefs),
                Focus(0),
                Wait(2),
                Type("block([i: 0], while true do i: i + 1)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Check("con 1 s de tiempo máximo, un bucle sin fin se para solo", |a| a.cells[0].result.as_ref().is_some_and(|r| r.error.as_ref().is_some_and(|e| e.msg.contains("tarda demasiado")))),
                ClickUi("barra:preferencias"),
                Wait(3),
                Check("el engranaje de la barra también la abre", |a| a.show_prefs),
                Call(|a| a.open_assistant(crate::assist::Kind::Diff)),
                Wait(2),
                Check("abrir un asistente la cierra (nunca hay dos ventanas)", |a| !a.show_prefs && a.assistant.is_some()),
                Call(|a| {
                    a.assistant = None;
                    a.open_prefs();
                }),
                Wait(3),
                ClickUi("prefs:fabrica"),
                Wait(3),
                Check("«Valores de fábrica» lo deja todo como al instalar", |a| a.prefs.time_limit_secs == 60 && a.prefs.autosave_secs == 20 && a.prefs.theme == ThemeMode::System && a.prefs.preview),
            ],
            // El aspecto y la comodidad: pistas del cuaderno vacío, la barra según el modo, la
            // barra de estado (singulares, ir al error), los atajos y las potencias como x².
            "aspecto" => vec![
                Call(fresh),
                Wait(4),
                Check("en un cuaderno vacío se ven las pistas para empezar", |a| mark(a, "pistas").is_some()),
                Check("la barra de estado dice «1 celda», no «1 celdas»", |a| a.counts_text() == "1 celda de cálculo · 0 resultados"),
                Check("la barra tiene los botones del cuaderno", |a| mark(a, "barra:calculo").is_some() && mark(a, "graficas:encuadrar").is_none()),
                Focus(0),
                Wait(2),
                Type("f(x) := x^2 + 3*x"),
                Wait(2),
                Check("al escribir, las pistas se van", |a| mark(a, "pistas").is_none()),
                Press(Key::Enter, shift),
                WaitIdle,
                Wait(3),
                Check("y cuenta bien al calcular", |a| a.counts_text() == "2 celdas de cálculo · 1 resultado"),
                Check("las potencias se ven como x² (opción puesta de serie)", |a| a.prefs.pretty_powers && crate::pretty::on() && crate::pretty::shown(&a.defs.funcs[0].2) == "x² + 3·x"),
                Check("sin cambiar lo escrito en la celda", |a| a.cells[0].input == "f(x) := x^2 + 3*x"),
                Call(|a| {
                    a.prefs.pretty_powers = false;
                    crate::pretty::set(false);
                }),
                Wait(2),
                Check("con la opción quitada se ven como se teclean", |a| crate::pretty::shown(&a.defs.funcs[0].2) == "x^2 + 3*x"),
                Call(|a| {
                    a.prefs.pretty_powers = true;
                    crate::pretty::set(true);
                }),
                Type("integrat(x)"),
                Press(Key::Enter, shift),
                WaitIdle,
                Wait(3),
                Check("una celda con error sale en la barra de estado", |a| mark(a, "estado:errores").is_some()),
                Focus(0),
                Wait(2),
                ClickUi("estado:errores"),
                Wait(3),
                Check("y al pulsarlo se va a ella", |a| a.active == 1 && a.cells[1].result.as_ref().is_some_and(|r| r.error.is_some())),
                Press(Key::G, CTRL),
                Wait(4),
                Check("en el modo gráficas la barra cambia a sus botones", |a| a.graph_mode && mark(a, "graficas:encuadrar").is_some() && mark(a, "barra:calculo").is_none() && mark(a, "barra:deshacer").is_none()),
                ClickUi("modo:cuaderno"),
                Wait(3),
                Check("y vuelve a los del cuaderno", |a| !a.graph_mode && mark(a, "barra:calculo").is_some()),
                Call(|a| a.open_shortcuts()),
                Wait(3),
                Check("Ayuda → Atajos de teclado abre su ventana", |a| a.show_shortcuts && mark(a, "atajos:ventana").is_some()),
                Press(Key::Escape, Modifiers::NONE),
                Wait(2),
                Check("Esc la cierra", |a| !a.show_shortcuts),
                Call(|a| a.open_shortcuts()),
                Wait(2),
                Call(|a| a.open_prefs()),
                Wait(2),
                Check("abrir Preferencias la cierra (nunca hay dos ventanas)", |a| a.show_prefs && !a.show_shortcuts),
            ],
            "azar" => vec![Call(fresh), Wait(3), Azar],
            // Solo para capturas (no comprueban nada): el modo gráficas vacío y con el ratón
            // encima de una curva (el punto de la curva con sus coordenadas).
            "graficas_vacio" => vec![
                Call(|a| {
                    fresh(a);
                    a.set_graph_mode(true);
                }),
                Wait(6),
            ],
            "trazo" => vec![
                Call(|a| {
                    fresh(a);
                    a.set_graph_mode(true);
                    for t in ["sin(x)", "x^2/4 - 2", "a*cos(x)"] {
                        a.graphs.add_line(t);
                    }
                    a.graphs.notable = false;
                }),
                Wait(4),
                ClickUi("graficas:lienzo"),
                Wait(6),
            ],
            // Solo para capturas (no comprueban nada): un menú abierto y un cálculo en marcha.
            "menu" => vec![
                Call(|a| a.prefs.recent = vec![r"C:\Users\alumno\Documents\AM\practica3.integra".into(), r"C:\Users\alumno\Downloads\Práctica2_AM33.wxmx".into()]),
                Wait(5),
                ClickUi("menu:archivo"),
                Wait(4),
                ClickUi("menu:recientes"),
                Wait(8),
            ],
            // Una celda de texto con formato mientras se escribe en ella (tal cual, coloreada).
            "editar_texto" => {
                let mut v = Script::named("formato")?.steps;
                v.truncate(4);
                v.push(Wait(6));
                v
            }
            // El modo gráficas con varias cosas y el ratón encima de un punto notable.
            "ver_graficas" => vec![
                Call(|a| {
                    fresh(a);
                    a.set_graph_mode(true);
                    for t in ["x^2 - 4", "a*sin(b*x)", "x^2 + y^2 = 9", "(2, 3)", "y = x/2 + 1"] {
                        a.graphs.add_line(t);
                    }
                }),
                Wait(3),
                Call(|a| a.graphs.set_param("a", 2.5)),
                Wait(5),
                ClickUi("graficas:notable"),
                Wait(8),
            ],
            // Las construcciones de Análisis en el modo gráficas.
            "ver_construcciones" => vec![
                Call(|a| {
                    fresh(a);
                    a.set_graph_mode(true);
                    for t in ["f(x) := sin(x) + x/2", "tangente(f, a)", "taylor(sin(x), 0, 5)", "trapecios(f, 1, 5, 4)", "y < -x^2/4 - 3"] {
                        a.graphs.add_line(t);
                    }
                }),
                Wait(3),
                Call(|a| {
                    a.graphs.set_param("a", -2.0);
                    a.graphs.view = [-6.0, 8.0, -6.0, 6.0];
                }),
                Wait(8),
            ],
            "elegido" => vec![Call(fresh), Wait(3), Focus(0), Wait(2), Type("expand((x + 1)^3)"), Press(Key::Enter, shift), WaitIdle, Type("integrate(x e^x, x)"), Press(Key::Enter, shift), WaitIdle, Press(Key::Home, CTRL), Wait(6), ClickUi("resultado"), Wait(8)],
            "calculando" => vec![Call(fresh), Wait(3), Focus(0), Wait(2), Type("block([i: 0], while true do i: i + 1)"), Press(Key::Enter, shift), Wait(20)],
            // La franja «Integra se cerró sin guardar…»: el guion de autoguardado hasta que se ofrece.
            "recuperar" => {
                let mut v = Script::named("autoguardado")?.steps;
                v.truncate(11);
                v.push(Wait(5));
                v
            }
            _ => return None,
        };
        let azar = (name == "azar").then(crate::azar::Azar::new);
        Some(Script { steps, index: 0, phase: 0, log: String::new(), checks: 0, fails: 0, target: Pos2::ZERO, asks_to_save: name == "azar", azar })
    }

    /// ¿Se pregunta por los cambios sin guardar durante este guion? (solo en el de azar)
    pub fn asks_to_save(&self) -> bool {
        self.asks_to_save
    }

    fn check(&mut self, name: &str, ok: bool) {
        self.checks += 1;
        if !ok {
            self.fails += 1;
        }
        self.log.push_str(&format!("{} {name}\n", if ok { "[OK]   " } else { "[FALLO]" }));
    }
}

fn button(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

fn key(k: Key, pressed: bool, m: Modifiers) -> egui::Event {
    egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: m }
}

/// Inyecta los eventos del paso actual. Devuelve `true` cuando el guion termina.
pub fn inject(app: &mut App, raw: &mut egui::RawInput) -> bool {
    let Some(mut s) = app.script.take() else { return false };
    raw.events.retain(|e| matches!(e, egui::Event::Screenshot { .. }));
    raw.dropped_files.clear();
    raw.modifiers = Modifiers::NONE;
    let mut next = false;
    match s.steps.get(s.index).copied() {
        None => {
            let verdict = if s.fails == 0 { format!("RESULTADO: OK ({} comprobaciones)\n", s.checks) } else { format!("RESULTADO: {} FALLOS de {} comprobaciones\n", s.fails, s.checks) };
            if let Some(p) = &app.report_path {
                let _ = std::fs::write(p, format!("{}{verdict}", s.log));
            }
            return true;
        }
        Some(Step::Type(t)) => {
            if s.phase == 0 {
                raw.events.push(egui::Event::Text(t.to_string()));
            } else {
                next = true;
            }
        }
        Some(Step::Press(k, m)) => {
            raw.modifiers = m;
            match s.phase {
                0 => raw.events.push(key(k, true, m)),
                1 => raw.events.push(key(k, false, m)),
                _ => next = true,
            }
        }
        Some(Step::ClickUi(name)) => {
            if s.phase < 1000 {
                match app.marks.iter().find(|(n, _)| *n == name) {
                    Some((_, r)) => {
                        s.target = r.center();
                        s.phase = 999;
                    }
                    None if s.phase > 90 => {
                        s.check(&format!("el control «{name}» está en pantalla"), false);
                        next = true;
                    }
                    None => {}
                }
            } else {
                match s.phase {
                    1000 => raw.events.push(egui::Event::PointerMoved(s.target)),
                    1001 => raw.events.push(button(s.target, true)),
                    1002 => raw.events.push(button(s.target, false)),
                    1003 | 1004 => {}
                    _ => next = true,
                }
            }
        }
        Some(Step::Call(f)) => {
            f(app);
            next = true;
        }
        Some(Step::Check(name, f)) => {
            let ok = f(app);
            s.check(name, ok);
            next = true;
        }
        Some(Step::Wait(n)) => next = s.phase >= n,
        Some(Step::WaitIdle) => {
            if s.phase > 2 && !app.busy() {
                next = true;
            } else if s.phase > 1200 {
                s.check("el cálculo termina", false);
                next = true;
            }
        }
        Some(Step::DragUi(name, dx, dy)) => {
            if s.phase < 1000 {
                match app.marks.iter().find(|(n, _)| *n == name) {
                    Some((_, r)) => {
                        s.target = r.center();
                        s.phase = 999;
                    }
                    None if s.phase > 90 => {
                        s.check(&format!("el control «{name}» está en pantalla"), false);
                        next = true;
                    }
                    None => {}
                }
            } else {
                let from = s.target;
                let to = from + egui::vec2(dx, dy);
                match s.phase {
                    1000 => raw.events.push(egui::Event::PointerMoved(from)),
                    1001 => raw.events.push(button(from, true)),
                    1002..=1009 => {
                        let t = (s.phase - 1001) as f32 / 8.0;
                        raw.events.push(egui::Event::PointerMoved(from + (to - from) * t));
                    }
                    1010 => raw.events.push(button(to, false)),
                    1011 | 1012 => {}
                    _ => next = true,
                }
            }
        }
        Some(Step::Log(f)) => {
            s.log.push_str(&format!("        {}
", f(app)));
            next = true;
        }
        Some(Step::Azar) => match s.azar.take() {
            Some(mut z) => {
                if z.step(app, raw) {
                    for (name, ok, details) in z.results(app) {
                        s.check(&name, ok);
                        for d in details {
                            s.log.push_str(&format!("        {d}\n"));
                        }
                    }
                    next = true;
                }
                s.azar = Some(z);
            }
            None => next = true,
        },
        Some(Step::Copy(m)) => {
            raw.modifiers = m;
            if s.phase == 0 {
                raw.events.push(egui::Event::Copy);
            } else {
                next = true;
            }
        }
        Some(Step::Focus(i)) => {
            if let Some(c) = app.cells.get(i) {
                app.focus = Some((c.id, None));
                app.active = i;
            }
            next = true;
        }
    }
    if next {
        s.index += 1;
        s.phase = 0;
    } else {
        s.phase += 1;
    }
    app.script = Some(s);
    false
}
