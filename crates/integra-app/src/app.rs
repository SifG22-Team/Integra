//! Estado de la aplicación, el cuaderno de celdas, los menús, los paneles y los atajos.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, vec2, Color32, FontId, Key, Modifiers, Rect, RichText, Stroke};
use integra_core::eval::{CellResult, Session};
use integra_core::expr::Expr;
use integra_core::notebook::{hidden_cells, section_end, Cell, CellKind, Notebook};
use integra_core::{help, layout, markup, maxima, parse, text};
use serde::{Deserialize, Serialize};

use crate::assist::{self, Assistant};
use crate::explorer::{self, Explorer};
use crate::find::{self, Find};
use crate::icons::{self, Icon, Lead, Tone};
use crate::plotview::{self, PlotView};
use crate::theme::{Palette, ThemeMode};
use crate::{highlight, mathview, richtext, selftest};

/// Opciones de arranque (línea de órdenes).
#[derive(Default)]
pub struct StartOptions {
    pub file: Option<PathBuf>,
    pub shot: Option<PathBuf>,
    pub size: Option<(f32, f32)>,
    pub scale: Option<f32>,
    pub dark: bool,
    pub selftest: Option<String>,
    pub open: Vec<String>,
    /// Cuaderno de prueba que se abre sin nombre (capturas; ver `selftest::open_test_notebook`).
    pub test_notebook: Option<String>,
    pub hidden: bool,
    /// Bajar hasta esta celda al arrancar (para revisar en captura).
    pub goto: Option<usize>,
    /// Exportar a PDF y salir (sin ventana).
    pub pdf: Option<PathBuf>,
    /// Cómo quedó la ventana la última vez, si hay que recordarlo (no en las autopruebas, las
    /// capturas ni con un tamaño fijado para revisar la interfaz).
    pub window: Option<WindowState>,
}

/// Cómo estaba la ventana al cerrar Integra: maximizada o no, y el tamaño y la posición que
/// tiene sin maximizar (en puntos), con el tamaño de la pantalla de entonces. Se guarda en
/// `%APPDATA%\Integra\ventana.json` y al abrir se pone igual (como en Voltio).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub maximized: bool,
    pub size: [f32; 2],
    pub pos: Option<[f32; 2]>,
    pub monitor: Option<[f32; 2]>,
    /// Lo que mide por dentro y dónde está (su esquina de fuera) cuando está maximizada: con
    /// eso se abre ya a ese tamaño y luego se maximiza, sin que se note (ver `main`).
    #[serde(default)]
    pub max_size: Option<[f32; 2]>,
    #[serde(default)]
    pub max_pos: Option<[f32; 2]>,
}

impl Default for WindowState {
    fn default() -> Self {
        WindowState { maximized: false, size: [1360.0, 860.0], pos: None, monitor: None, max_size: None, max_pos: None }
    }
}

impl WindowState {
    fn path() -> Option<PathBuf> {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Integra").join("ventana.json"))
    }

    /// Lo guardado la última vez, si se puede leer y tiene sentido.
    pub fn load() -> Option<WindowState> {
        WindowState::from_json(&std::fs::read_to_string(Self::path()?).ok()?)
    }

    fn from_json(text: &str) -> Option<WindowState> {
        let s: WindowState = serde_json::from_str(text).ok()?;
        let sane = |v: f32| v.is_finite() && (-20_000.0..20_000.0).contains(&v);
        let ok = s.size.iter().all(|&v| sane(v) && v > 0.0) && s.pos.is_none_or(|p| p.iter().all(|&v| sane(v)));
        let mut s = ok.then_some(s)?;
        // La medida de maximizada, solo si tiene sentido (si no, se arranca sin ella).
        if !(s.max_size.is_some_and(|m| m.iter().all(|&v| sane(v) && v >= 200.0)) && s.max_pos.is_some_and(|p| p.iter().all(|&v| sane(v)))) {
            s.max_size = None;
            s.max_pos = None;
        }
        Some(s)
    }

    fn save(&self) {
        let Some(p) = Self::path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, text);
        }
    }

    /// La posición guardada, solo si la ventana cabía entera en la pantalla de entonces: así
    /// no se abre en una pantalla que ya no está conectada.
    pub fn safe_pos(&self) -> Option<[f32; 2]> {
        let (p, m) = (self.pos?, self.monitor?);
        let inside = p[0] >= -10.0 && p[1] >= -10.0 && p[0] + self.size[0] <= m[0] + 10.0 && p[1] + self.size[1] <= m[1] + 10.0;
        inside.then_some(p)
    }
}

/// Cuántos archivos recientes se recuerdan.
const RECENT_MAX: usize = 8;

/// Ajustes que se recuerdan (en %APPDATA%\Integra\ajustes.json).
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Claro, oscuro o como esté Windows.
    pub theme: ThemeMode,
    pub spanish_trig: bool,
    pub show_palette: bool,
    pub show_side: bool,
    pub math_size: f32,
    pub code_size: f32,
    /// Guardar solo, cada poco, los cuadernos que ya tienen nombre .integra.
    pub autosave: bool,
    /// Cada cuántos segundos se guarda solo (y la copia de recuperación).
    pub autosave_secs: u32,
    /// Carpeta de las copias de recuperación (si no, %APPDATA%\Integra\recuperacion).
    pub recovery_folder: Option<String>,
    /// Tiempo máximo de un cálculo, en segundos (después se para solo).
    pub time_limit_secs: u32,
    /// Vista previa de la fórmula mientras se escribe.
    pub preview: bool,
    /// Potencias bonitas: `x^2` se ve x² al escribir en las celdas, en los paneles y en las
    /// leyendas (lo escrito no cambia).
    pub pretty_powers: bool,
    /// Cómo se exporta a PDF (papel, orientación, entradas, índice, abrirlo).
    pub pdf: crate::report::PdfOptions,
    /// Los últimos archivos abiertos o guardados (el primero, el más reciente).
    pub recent: Vec<String>,
    /// Buscar versiones nuevas al abrir Integra.
    pub auto_update: bool,
    /// «Ahora no»: hasta cuándo no se vuelve a avisar de la versión nueva (segundos Unix).
    pub update_later_until: u64,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            theme: ThemeMode::System,
            spanish_trig: false,
            show_palette: true,
            show_side: true,
            math_size: 19.0,
            code_size: 15.0,
            autosave: true,
            autosave_secs: 20,
            recovery_folder: None,
            time_limit_secs: 60,
            preview: true,
            pretty_powers: true,
            pdf: crate::report::PdfOptions::default(),
            recent: Vec::new(),
            auto_update: true,
            update_later_until: 0,
        }
    }
}

/// Lo definido en la sesión, ya en texto: se guarda aparte para que el panel de variables
/// y el autocompletado sigan funcionando mientras la sesión está en el hilo de cálculo.
#[derive(Clone, Default, PartialEq)]
pub struct Defs {
    /// Variables: nombre y valor (recortado).
    pub vars: Vec<(String, String)>,
    /// Funciones: nombre, parámetros y cuerpo (recortado).
    pub funcs: Vec<(String, Vec<String>, String)>,
    /// Cuántos resultados lleva la sesión.
    pub results: usize,
    /// El último resultado, si sirve para rellenar un asistente.
    pub last: Option<String>,
}

impl Defs {
    pub fn of(s: &Session) -> Defs {
        Defs {
            vars: s.vars.iter().map(|(n, v)| (n.clone(), text::linear(v).chars().take(120).collect())).collect(),
            funcs: s.funcs.iter().map(|(n, p, b)| (n.clone(), p.clone(), maxima::as_written(b).replace('\n', " ").chars().take(120).collect())).collect(),
            results: s.history.len(),
            last: s.history.last().filter(|e| !e.symbols().is_empty() && !matches!(e, Expr::Plot(_) | Expr::List(_) | Expr::Str(_))).map(text::linear).filter(|s| s.chars().count() <= 80),
        }
    }
}

/// Lo que mira una autoprueba del estilo de egui y de las fuentes.
pub struct Probe {
    pub visuals_dark: bool,
    pub panel: Color32,
    pub window: Color32,
    pub field: Color32,
    pub text: Color32,
    /// Símbolos de la interfaz que ninguna fuente tiene (saldrían como cuadros).
    pub missing_glyphs: String,
    pub screen: Rect,
}

/// Símbolos que usa la interfaz fuera de las letras corrientes, por tipo de letra.
const UI_GLYPHS: &str = "…·«»↑↓→−×≤≥≠áéíóúñ¿¡";
const MATH_GLYPHS: &str = "∂∫∞πΣ√ⁿ²ˣᵀ⁻¹ₐᵇλαβγδθμσφω∈−·≈½ƒ";

/// El cuaderno tal como estaba antes de una operación con celdas (para deshacerla).
#[derive(Clone)]
struct Snapshot {
    cells: Vec<CellState>,
    active: usize,
    /// Qué se hizo («borrar una celda»…), para decirlo al deshacer.
    what: &'static str,
    /// También se deshace el texto de las celdas (reemplazar).
    texts: bool,
}

/// Cuántas operaciones con celdas se pueden deshacer.
const UNDO_LIMIT: usize = 100;

/// Carpeta de las copias de recuperación (%APPDATA%\Integra\recuperacion).
fn recovery_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Integra").join("recuperacion"))
}

/// Copia de recuperación: el cuaderno sin guardar y dónde estaba.
#[derive(Serialize, Deserialize)]
pub struct Recovery {
    pub ruta: Option<PathBuf>,
    pub cuaderno: Notebook,
}


fn prefs_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Integra").join("ajustes.json"))
}

impl Prefs {
    fn load() -> Prefs {
        let Some(text) = prefs_path().and_then(|p| std::fs::read_to_string(p).ok()) else { return Prefs::default() };
        Prefs::from_json(&text)
    }

    /// Lee los ajustes; los de versiones anteriores tenían «dark: true/false» en vez del tema.
    fn from_json(text: &str) -> Prefs {
        let mut prefs: Prefs = serde_json::from_str(text).unwrap_or_default();
        if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text) {
            if !map.contains_key("theme") {
                if let Some(dark) = map.get("dark").and_then(|d| d.as_bool()) {
                    prefs.theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
                }
            }
        }
        prefs
    }

    fn save(&self) {
        if let Some(p) = prefs_path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(p, serde_json::to_string_pretty(self).unwrap_or_default());
        }
    }
}

#[derive(Clone)]
pub struct CellState {
    pub id: u64,
    pub kind: CellKind,
    pub input: String,
    pub result: Option<CellResult>,
    /// Número de la evaluación ([3]).
    pub count: Option<usize>,
    /// Cambiada desde la última vez que se calculó.
    pub stale: bool,
    /// Vino de un archivo de Maxima y no se ha tocado: se guarda tal cual.
    pub from_maxima: bool,
    /// Título plegado: lo que tiene debajo no se ve (hasta el siguiente título de su nivel).
    pub folded: bool,
}

/// Un cálculo en marcha en otro hilo (la ventana sigue respondiendo y se puede parar).
pub struct Job {
    rx: Receiver<JobMsg>,
    cancel: Arc<AtomicBool>,
    /// Celdas que faltan, en orden (la primera es la que se está calculando).
    pub remaining: VecDeque<u64>,
    started: Instant,
    /// Es «Calcular todo» (al acabar se resume cuántas celdas dieron error).
    all: bool,
    /// Se ha pedido pararlo.
    stopped: bool,
}

enum JobMsg {
    Cell(u64, CellResult, u128, Defs),
    Done(Box<Session>),
}

pub struct Completion {
    pub cell: u64,
    pub start: usize,
    pub end: usize,
    pub items: Vec<(String, String, String)>,
    pub sel: usize,
}

#[derive(Clone, PartialEq)]
pub enum Pending {
    New,
    Open,
    /// Abrir este archivo (soltado en la ventana).
    OpenFile(PathBuf),
    Close,
    /// Cerrar y abrir Integra otra vez (después de actualizarse).
    Restart,
}

enum Act {
    Eval(usize, bool),
    Up(usize),
    Down(usize),
    Delete(usize),
    Duplicate(usize),
    Insert(usize, CellKind),
    /// Pasar el cursor a la celda de arriba (−1) o de abajo (+1).
    Go(usize, i32),
    Copy(String),
    NewWith(usize, String),
    SavePlot(Rect),
    SaveSvg(String),
    SavePlotSvg(usize, usize, Rect),
    Stop,
    /// Plegar (true) o desplegar el título.
    Fold(usize, bool),
    /// Elegir el resultado k de la celda i (para copiarlo con Ctrl+C).
    Pick(usize, usize),
    /// Abrir la gráfica k de la celda i en el modo gráficas.
    ToGraphs(usize, usize),
}

/// Marca de las capturas pedidas para guardar una gráfica (no son las de `--shot`).
struct PlotShot;

/// Marca de las capturas de los primeros fotogramas (`INTEGRA_ARRANQUE=carpeta`): cuál es.
struct StartShot(u64);

/// La parte de `rect` (en puntos) que cae dentro de una captura de `size` píxeles; `None` si no se ve
/// nada. Recortar por fuera de la captura cerraba el programa.
fn visible_part(rect: Rect, size: [usize; 2], ppp: f32) -> Option<Rect> {
    let r = rect.intersect(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32) / ppp));
    (r.width() * ppp >= 1.0 && r.height() * ppp >= 1.0).then_some(r)
}

fn is_plot_shot(u: &egui::UserData) -> bool {
    u.data.as_ref().is_some_and(|d| d.downcast_ref::<PlotShot>().is_some())
}

pub struct App {
    pub cells: Vec<CellState>,
    next_id: u64,
    pub session: Session,
    /// Lo definido en la sesión (se ve también mientras se calcula).
    pub defs: Defs,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Se ha escrito en alguna celda desde la última operación con celdas: Ctrl+Z
    /// deshace entonces el texto y no la operación.
    typed_since: bool,
    eval_count: usize,
    pub job: Option<Job>,
    /// Celdas pedidas mientras había otro cálculo en marcha.
    pub queued: Vec<u64>,
    pub active: usize,
    /// Pide el foco para una celda (y, si se da, pone el cursor ahí).
    pub focus: Option<(u64, Option<usize>)>,
    /// Última posición del cursor: (celda, carácter).
    pub cursor: Option<(u64, usize)>,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub pal: Palette,
    pub prefs: Prefs,
    pub plots: HashMap<(u64, usize), PlotView>,
    pub completion: Option<Completion>,
    pub assistant: Option<Assistant>,
    pub show_help: bool,
    pub help_query: String,
    pub show_about: bool,
    /// La ventana con los atajos de teclado (Ayuda → Atajos de teclado).
    pub show_shortcuts: bool,
    /// Hoja con todos los iconos (para revisarlos en captura).
    pub show_icons: bool,
    pub pending: Option<Pending>,
    allow_close: bool,
    /// La actualización automática: su estado, si la última búsqueda se pidió a mano, el
    /// último estado visto y si ya se buscó al abrir.
    pub updater: crate::update::Updater,
    pub update_manual: bool,
    update_last: crate::update::Status,
    update_started: bool,
    pub status: String,
    scroll_to: Option<u64>,
    cell_rects: HashMap<u64, Rect>,
    last_title: String,
    // Pruebas y capturas
    pub script: Option<selftest::Script>,
    pub marks: Vec<(&'static str, Rect)>,
    pub frame: u64,
    pub shot: Option<PathBuf>,
    pub shot_at: u64,
    pub report_path: Option<PathBuf>,
    start_size: Option<(f32, f32)>,
    start_scale: Option<f32>,
    open_later: Vec<String>,
    goto_later: Option<usize>,
    /// Gráfica que se va a guardar como PNG: zona, archivo y si ya se ha pedido la captura.
    pub plot_shot: Option<(Rect, PathBuf, bool)>,
    /// Donde se ve el cuaderno: lo que cae fuera no es de la gráfica (la barra de abajo).
    plot_clip: Rect,
    pdf_cli: Option<PathBuf>,
    /// Carpeta de las copias de recuperación (en las autopruebas, la del informe).
    pub recovery_dir: Option<PathBuf>,
    /// Archivo de la copia de esta ventana.
    recovery_file: Option<PathBuf>,
    last_autosave: Instant,
    last_snapshot: String,
    /// Copia de una sesión anterior que se cerró sin guardar (se ofrece recuperarla).
    pub offered: Option<(PathBuf, Recovery, u64)>,
    remember: bool,
    pub test_clock: Option<(f64, u64)>,
    /// Ajustes tal como están en el disco (para guardarlos en cuanto cambian).
    saved_prefs: String,
    prefs_changed_at: Option<Instant>,
    /// Tema que se le ha pedido a la ventana (barra de título) y si tenía el foco.
    window_theme: Option<(ThemeMode, bool)>,
    was_focused: bool,
    /// Veces que se ha pedido el tema de la ventana (autopruebas).
    pub window_theme_sent: u32,
    /// El logotipo, ya como textura, por tamaño en píxeles.
    logos: HashMap<usize, egui::TextureHandle>,
    /// Tamaño de la lista de autocompletado la última vez que se pintó.
    completion_size: egui::Vec2,
    /// La lista de autocompletado se ha abierto hacia arriba (autopruebas).
    pub completion_above: bool,
    /// Es una autoprueba, una captura o una exportación sin ventana: no se abren diálogos
    /// de Windows ni se tocan el portapapeles ni el registro.
    pub testing: bool,
    pub probe: Probe,
    /// Dónde dejar la celda a la que se va (autopruebas: abajo del todo).
    pub scroll_align: Option<egui::Align>,
    /// Lo último «copiado» en una autoprueba (no se toca el portapapeles de verdad).
    pub copied: Option<String>,
    /// Barra de buscar y reemplazar (Ctrl+F / Ctrl+H) y las apariciones de este fotograma.
    pub find: Option<Find>,
    pub hits: Vec<find::Hit>,
    /// Trozo que se selecciona al dar el foco a una celda: (celda, desde, hasta) en caracteres.
    pub select: Option<(u64, usize, usize)>,
    /// Cómo está la ventana, para dejarla igual la próxima vez (ver `WindowState`).
    window: Option<WindowState>,
    /// La ventana de Preferencias.
    pub show_prefs: bool,
    /// La ventanita de Exportar a PDF (opciones antes de elegir el archivo).
    pub pdf_dialog: bool,
    /// Resultado elegido con un clic: (celda, número de salida). Ctrl+C lo copia.
    pub picked: Option<(u64, usize)>,
    /// Modo gráficas (una calculadora gráfica en lugar del cuaderno) y lo que tiene.
    pub graph_mode: bool,
    pub graphs: Explorer,
    /// Arrancó maximizada y aún no se le ha puesto su tamaño de sin maximizar: `Some(false)`
    /// hasta que se la ve maximizada, `Some(true)` desde entonces (ver `track_window`).
    restore_normal: Option<bool>,
    /// Carpeta donde dejar una captura de cada uno de los primeros fotogramas (para ver si
    /// algo parpadea al arrancar): variable de entorno `INTEGRA_ARRANQUE`.
    startup_shots: Option<PathBuf>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: StartOptions) -> App {
        crate::theme::install_fonts(&cc.egui_ctx);
        let testing = opts.selftest.is_some() || opts.shot.is_some() || opts.pdf.is_some();
        let mut prefs = if testing { Prefs::default() } else { Prefs::load() };
        if testing {
            // En las pruebas y capturas el tema no depende del que tenga Windows.
            prefs.theme = ThemeMode::Light;
        }
        if opts.dark {
            prefs.theme = ThemeMode::Dark;
        }
        let saved_prefs = serde_json::to_string(&prefs).unwrap_or_default();
        let chosen_recovery = prefs.recovery_folder.clone().map(PathBuf::from);
        let system_dark = cc.egui_ctx.system_theme().map(|t| t == egui::Theme::Dark);
        let pal = Palette::of(prefs.theme.is_dark(system_dark));
        pal.apply(&cc.egui_ctx);
        layout::SPANISH_TRIG.store(prefs.spanish_trig, std::sync::atomic::Ordering::Relaxed);
        crate::pretty::set(prefs.pretty_powers);
        let mut app = App {
            cells: Vec::new(),
            next_id: 1,
            session: Session::new(),
            defs: Defs::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            typed_since: false,
            eval_count: 0,
            job: None,
            queued: Vec::new(),
            active: 0,
            focus: None,
            cursor: None,
            path: None,
            dirty: false,
            pal,
            prefs,
            plots: HashMap::new(),
            completion: None,
            assistant: None,
            show_help: false,
            help_query: String::new(),
            show_about: false,
            show_shortcuts: false,
            show_icons: false,
            pending: None,
            allow_close: false,
            updater: crate::update::Updater::default(),
            update_manual: false,
            update_last: crate::update::Status::Idle,
            update_started: false,
            status: "Listo. Escribe un cálculo y pulsa Mayús + Intro.".into(),
            scroll_to: None,
            cell_rects: HashMap::new(),
            last_title: String::new(),
            script: None,
            marks: Vec::new(),
            frame: 0,
            shot: opts.shot.clone(),
            shot_at: 45,
            report_path: None,
            start_size: opts.size,
            start_scale: opts.scale,
            open_later: opts.open.clone(),
            goto_later: opts.goto,
            plot_shot: None,
            plot_clip: Rect::EVERYTHING,
            pdf_cli: opts.pdf.clone(),
            recovery_dir: if testing { None } else { chosen_recovery.or_else(recovery_dir) },
            recovery_file: None,
            last_autosave: Instant::now(),
            last_snapshot: String::new(),
            offered: None,
            remember: !testing && !opts.hidden,
            test_clock: None,
            saved_prefs,
            prefs_changed_at: None,
            window_theme: None,
            was_focused: false,
            window_theme_sent: 0,
            logos: HashMap::new(),
            completion_size: vec2(320.0, 200.0),
            completion_above: false,
            testing,
            probe: Probe { visuals_dark: false, panel: Color32::WHITE, window: Color32::WHITE, field: Color32::WHITE, text: Color32::BLACK, missing_glyphs: String::new(), screen: Rect::NOTHING },
            scroll_align: None,
            copied: None,
            find: None,
            hits: Vec::new(),
            select: None,
            window: opts.window,
            show_prefs: false,
            pdf_dialog: false,
            picked: None,
            graph_mode: false,
            graphs: Explorer::new(),
            restore_normal: opts.window.filter(|w| w.maximized).map(|_| false),
            startup_shots: std::env::var_os("INTEGRA_ARRANQUE").map(PathBuf::from),
        };
        app.load_notebook(Notebook::default(), None, false);
        app.find_recovery();
        if let Some(n) = &opts.test_notebook {
            selftest::open_test_notebook(&mut app, n);
        }
        if let Some(f) = &opts.file {
            app.open_path(f);
        }
        if let Some(name) = &opts.selftest {
            match selftest::Script::named(name) {
                Some(s) => {
                    app.script = Some(s);
                    let report = opts.shot.clone().unwrap_or_else(|| PathBuf::from(format!("{name}.png"))).with_extension("txt");
                    // Si el programa falla por dentro durante la prueba, que quede escrito.
                    let panic_file = report.with_extension("panico.txt");
                    let _ = std::fs::remove_file(&panic_file);
                    std::panic::set_hook(Box::new(move |info| {
                        let _ = std::fs::write(&panic_file, format!("{info}\n"));
                    }));
                    app.report_path = Some(report);
                    app.shot_at = u64::MAX;
                }
                None => eprintln!("no existe el guion de autoprueba «{name}»"),
            }
        }
        app
    }

    // -----------------------------------------------------------------------
    // Celdas
    // -----------------------------------------------------------------------

    fn new_cell(&mut self, kind: CellKind, input: &str) -> CellState {
        let id = self.next_id;
        self.next_id += 1;
        CellState { id, kind, input: input.to_string(), result: None, count: None, stale: true, from_maxima: false, folded: false }
    }

    pub fn insert_cell(&mut self, at: usize, kind: CellKind, input: &str) -> usize {
        self.insert_cell_as(at, kind, input, "añadir una celda")
    }

    fn insert_cell_as(&mut self, at: usize, kind: CellKind, input: &str, what: &'static str) -> usize {
        self.checkpoint(what);
        let c = self.new_cell(kind, input);
        let id = c.id;
        let at = at.min(self.cells.len());
        self.cells.insert(at, c);
        // Si cae dentro de una sección plegada, se despliega.
        self.reveal(at);
        self.active = at;
        self.focus = Some((id, Some(input.chars().count())));
        self.dirty = true;
        at
    }

    // -----------------------------------------------------------------------
    // Deshacer y rehacer las operaciones con celdas
    // -----------------------------------------------------------------------

    /// Guarda el cuaderno como está, antes de una operación con celdas.
    fn checkpoint(&mut self, what: &'static str) {
        self.checkpoint_with(what, false);
    }

    /// Como `checkpoint`; con `texts`, al deshacer vuelve también el texto de las celdas.
    fn checkpoint_with(&mut self, what: &'static str, texts: bool) {
        self.undo.push(Snapshot { cells: self.cells.clone(), active: self.active, what, texts });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.typed_since = false;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Qué desharía Ctrl+Z ahora.
    pub fn undo_name(&self) -> Option<&'static str> {
        self.undo.last().map(|s| s.what)
    }

    pub fn redo_name(&self) -> Option<&'static str> {
        self.redo.last().map(|s| s.what)
    }

    /// Pone las celdas de `snap` y devuelve cómo estaba el cuaderno (para el otro sentido).
    /// Lo escrito y lo calculado en las celdas que siguen existiendo se respeta: aquí solo
    /// se deshace qué celdas hay, su orden y su tipo (y el texto, si fue un reemplazo).
    fn restore(&mut self, snap: Snapshot) -> Snapshot {
        let texts = snap.texts;
        let before = Snapshot { cells: std::mem::take(&mut self.cells), active: self.active, what: snap.what, texts };
        let now: HashMap<u64, &CellState> = before.cells.iter().map(|c| (c.id, c)).collect();
        self.cells = snap
            .cells
            .into_iter()
            .map(|mut c| {
                if let Some(cur) = now.get(&c.id) {
                    let text_changed = texts && c.input != cur.input;
                    if !texts {
                        c.input = cur.input.clone();
                        c.from_maxima = cur.from_maxima;
                    }
                    c.result = cur.result.clone();
                    c.count = cur.count;
                    c.folded = cur.folded;
                    c.stale = cur.stale || (text_changed && cur.count.is_some());
                }
                c
            })
            .collect();
        if self.cells.is_empty() {
            let c = self.new_cell(CellKind::Math, "");
            self.cells.push(c);
        }
        self.active = snap.active.min(self.cells.len() - 1);
        self.reveal(self.active);
        let alive: std::collections::HashSet<u64> = self.cells.iter().map(|c| c.id).collect();
        self.plots.retain(|(id, _), _| alive.contains(id));
        self.cell_rects.retain(|id, _| alive.contains(id));
        self.refresh_hits();
        self.queued.retain(|id| alive.contains(id));
        self.picked = self.picked.filter(|(id, _)| alive.contains(id));
        self.completion = None;
        self.cursor = None;
        let id = self.cells[self.active].id;
        self.focus = Some((id, None));
        self.scroll_to = Some(id);
        self.dirty = true;
        self.typed_since = false;
        before
    }

    /// Deshace la última operación con celdas (borrar, mover, duplicar, añadir, cambiar el tipo).
    pub fn undo_cells(&mut self) {
        let Some(snap) = self.undo.pop() else {
            self.status = "No hay nada que deshacer.".into();
            return;
        };
        let what = snap.what;
        let back = self.restore(snap);
        self.redo.push(back);
        self.status = format!("Deshecho: {what}. Ctrl+Y lo vuelve a hacer.");
    }

    pub fn redo_cells(&mut self) {
        let Some(snap) = self.redo.pop() else {
            self.status = "No hay nada que rehacer.".into();
            return;
        };
        let what = snap.what;
        let back = self.restore(snap);
        self.undo.push(back);
        self.status = format!("Rehecho: {what}.");
    }

    pub fn load_notebook(&mut self, nb: Notebook, path: Option<PathBuf>, from_maxima: bool) {
        self.stop_job();
        self.job = None;
        self.queued.clear();
        self.session = Session::new();
        self.defs = Defs::default();
        self.undo.clear();
        self.redo.clear();
        self.typed_since = false;
        self.cells.clear();
        self.plots.clear();
        self.cell_rects.clear();
        self.cursor = None;
        self.picked = None;
        self.graphs = Explorer::load(&nb.graphs);
        self.eval_count = 0;
        for c in nb.cells {
            let mut s = self.new_cell(c.kind, &c.input);
            s.from_maxima = from_maxima;
            s.folded = c.folded;
            self.cells.push(s);
        }
        if self.cells.is_empty() {
            let c = self.new_cell(CellKind::Math, "");
            self.cells.push(c);
        }
        self.active = 0;
        self.path = path;
        self.dirty = false;
        self.completion = None;
        // El cursor va a la primera celda de cálculo que se vea (lo plegado sigue plegado).
        let hidden = self.hidden();
        let first_math = (0..self.cells.len()).find(|&k| self.cells[k].kind == CellKind::Math && !hidden[k]).unwrap_or(0);
        self.focus = Some((self.cells[first_math].id, None));
    }

    pub fn notebook(&self) -> Notebook {
        Notebook { version: 1, cells: self.cells.iter().map(|c| Cell { kind: c.kind, input: c.input.clone(), folded: c.folded }).collect(), graphs: self.graphs.saved() }
    }

    /// Pide calcular la celda i (en otro hilo; si hay un cálculo en marcha, va a la cola).
    pub fn eval_cell(&mut self, i: usize) {
        let Some(c) = self.cells.get(i) else { return };
        if c.kind != CellKind::Math {
            return;
        }
        let id = c.id;
        if self.job.is_some() {
            if !self.queued.contains(&id) && !self.job.as_ref().is_some_and(|j| j.remaining.contains(&id)) {
                self.queued.push(id);
            }
            self.status = "En cola: se calculará al acabar lo que está en marcha.".into();
            return;
        }
        self.start_job(vec![id], false);
    }

    /// Calcula todo el cuaderno desde el principio (con la sesión vacía).
    pub fn eval_all(&mut self) {
        self.stop_job();
        self.job = None;
        self.queued.clear();
        self.session = Session::new();
        self.defs = Defs::default();
        self.eval_count = 0;
        self.plots.clear();
        let mut ids = Vec::new();
        for c in &mut self.cells {
            if c.kind == CellKind::Math && !c.input.trim().is_empty() {
                ids.push(c.id);
            } else {
                c.result = None;
            }
        }
        self.start_job(ids, true);
    }

    /// Arranca el hilo que calcula las celdas `ids`, en orden, con la sesión actual.
    fn start_job(&mut self, ids: Vec<u64>, all: bool) {
        let inputs: Vec<(u64, String)> = ids.iter().filter_map(|id| self.cells.iter().find(|c| c.id == *id).map(|c| (c.id, c.input.clone()))).collect();
        if inputs.is_empty() {
            self.status = if all { "No hay nada que calcular.".into() } else { self.status.clone() };
            return;
        }
        let mut session = std::mem::take(&mut self.session);
        session.time_limit = Some(Duration::from_secs(self.prefs.time_limit_secs.clamp(1, 3600) as u64));
        let cancel = Arc::new(AtomicBool::new(false));
        session.cancel = Some(cancel.clone());
        let (tx, rx) = channel();
        let flag = cancel.clone();
        let spawned = std::thread::Builder::new().name("calculo".into()).stack_size(64 << 20).spawn(move || {
            for (id, input) in inputs {
                if flag.load(Ordering::Relaxed) {
                    break;
                }
                let t0 = Instant::now();
                let r = session.eval_cell(&input);
                let defs = Defs::of(&session);
                if tx.send(JobMsg::Cell(id, r, t0.elapsed().as_millis(), defs)).is_err() {
                    return;
                }
            }
            session.cancel = None;
            let _ = tx.send(JobMsg::Done(Box::new(session)));
        });
        if spawned.is_err() {
            self.session = Session::new();
            self.status = "No se ha podido empezar el cálculo.".into();
            return;
        }
        self.job = Some(Job { rx, cancel, remaining: ids.into_iter().collect(), started: Instant::now(), all, stopped: false });
    }

    /// Pide parar el cálculo en marcha (y vacía la cola).
    pub fn stop_job(&mut self) {
        if let Some(j) = &mut self.job {
            j.cancel.store(true, Ordering::Relaxed);
            j.stopped = true;
            self.status = "Parando el cálculo…".into();
        }
        self.queued.clear();
    }

    /// Recoge lo que haya terminado el hilo de cálculo.
    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.job else { return };
        let mut done: Option<Option<Session>> = None;
        let mut results = Vec::new();
        let mut crashed = None;
        loop {
            match job.rx.try_recv() {
                Ok(JobMsg::Cell(id, r, ms, defs)) => {
                    job.remaining.retain(|c| *c != id);
                    results.push((id, r, ms));
                    self.defs = defs;
                }
                Ok(JobMsg::Done(sess)) => {
                    done = Some(Some(*sess));
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // El hilo de cálculo ha muerto sin avisar: un fallo interno del motor.
                    crashed = Some(job.remaining.front().copied());
                    done = Some(None);
                    break;
                }
            }
        }
        let all = job.all;
        let stopped = job.stopped;
        let elapsed = job.started.elapsed();
        for (id, r, ms) in results {
            self.apply_result(id, r, ms);
        }
        match done {
            Some(sess) => {
                self.session = sess.unwrap_or_default();
                self.defs = Defs::of(&self.session);
                self.job = None;
                if let Some(cell) = crashed {
                    if let Some(c) = cell.and_then(|id| self.cells.iter_mut().find(|c| c.id == id)) {
                        let msg = "Error interno al calcular esta celda. Lo definido hasta ahora se ha perdido: pulsa «Todo» para recalcular el cuaderno.";
                        c.result = Some(CellResult { outputs: Vec::new(), error: Some(integra_core::eval::CellError { msg: msg.into(), pos: None }) });
                        c.stale = false;
                    }
                    self.queued.clear();
                    self.status = "Error interno al calcular: la sesión se ha reiniciado.".into();
                    ctx.request_repaint();
                    return;
                }
                if all {
                    let errors = self.cells.iter().filter(|c| c.result.as_ref().is_some_and(|r| r.error.is_some())).count();
                    self.status = format!("Todo calculado en {} ms{}", elapsed.as_millis(), if errors > 0 { format!(" · {errors} celda(s) con error") } else { String::new() });
                }
                if stopped {
                    self.status = "Cálculo parado.".into();
                }
                if !self.queued.is_empty() {
                    let q = std::mem::take(&mut self.queued);
                    self.start_job(q, false);
                }
                ctx.request_repaint();
            }
            None => ctx.request_repaint_after(Duration::from_millis(40)),
        }
    }

    fn apply_result(&mut self, id: u64, res: CellResult, ms: u128) {
        let Some(i) = self.cells.iter().position(|c| c.id == id) else { return };
        if self.picked.is_some_and(|(p, _)| p == id) {
            self.picked = None;
        }
        self.eval_count += 1;
        self.plots.retain(|(cid, _), _| *cid != id);
        for (k, o) in res.outputs.iter().enumerate() {
            if let Expr::Plot(p) = &o.value {
                self.plots.insert((id, k), PlotView::new(p));
            }
        }
        self.status = match &res.error {
            Some(e) => format!("Error en la celda: {}", e.msg),
            None => format!("Calculado en {ms} ms"),
        };
        let c = &mut self.cells[i];
        c.result = Some(res);
        c.count = Some(self.eval_count);
        c.stale = false;
    }

    /// ¿Hay algo calculándose o en cola?
    pub fn busy(&self) -> bool {
        self.job.is_some() || !self.queued.is_empty()
    }

    /// Calcula la celda y pasa a la siguiente (creándola si es la última).
    pub fn eval_and_advance(&mut self, i: usize) {
        self.eval_cell(i);
        let hidden = self.hidden();
        let next = (i + 1..self.cells.len()).find(|&k| self.cells[k].kind == CellKind::Math && !hidden[k]);
        match next {
            Some(k) => {
                self.active = k;
                self.focus = Some((self.cells[k].id, None));
            }
            None => {
                self.insert_cell_as(i + 1, CellKind::Math, "", "pasar a una celda nueva");
            }
        }
        self.scroll_to = Some(self.cells[self.active].id);
    }

    /// Cambia el tipo de la celda (cálculo, texto, título…).
    pub fn set_kind(&mut self, i: usize, kind: CellKind) {
        let Some(c) = self.cells.get(i) else { return };
        if c.kind == kind {
            return;
        }
        self.checkpoint("cambiar el tipo de la celda");
        let c = &mut self.cells[i];
        c.kind = kind;
        c.stale = true;
        c.from_maxima = false;
        if kind != CellKind::Math {
            c.result = None;
            c.count = None;
            let id = c.id;
            self.plots.retain(|(cid, _), _| *cid != id);
            self.queued.retain(|q| *q != id);
        }
        // Con otro tipo puede quedar dentro de la sección plegada de encima: se despliega.
        self.reveal(i);
        self.completion = None;
        self.dirty = true;
    }

    /// Lleva el cursor a la celda de arriba (`dir` −1, al final) o de abajo (+1, al principio).
    fn go_to_cell(&mut self, from: usize, dir: i32) {
        // Lo que está plegado se salta.
        let hidden = self.hidden();
        let mut to = from as i64 + dir as i64;
        while to >= 0 && (to as usize) < self.cells.len() && hidden[to as usize] {
            to += dir as i64;
        }
        if to < 0 || to as usize >= self.cells.len() {
            return;
        }
        let to = to as usize;
        self.active = to;
        let c = &self.cells[to];
        self.focus = Some((c.id, if dir < 0 { None } else { Some(0) }));
        self.scroll_to = Some(c.id);
        self.completion = None;
    }

    /// Nueva celda de cálculo con una orden, después de la activa, y la calcula.
    pub fn run_command(&mut self, cmd: &str) {
        let at = if self.cells.get(self.active).is_some_and(|c| c.input.trim().is_empty() && c.kind == CellKind::Math) {
            self.cells[self.active].input = cmd.to_string();
            self.active
        } else {
            self.insert_cell(self.active + 1, CellKind::Math, cmd)
        };
        self.cells[at].stale = true;
        self.dirty = true;
        self.eval_and_advance(at);
        self.scroll_to = Some(self.cells[at].id);
    }

    /// Inserta texto en la celda donde estaba el cursor. «|» marca dónde queda el cursor.
    pub fn insert_text(&mut self, template: &str) {
        let (cell_idx, pos) = match self.cursor.and_then(|(id, p)| self.cells.iter().position(|c| c.id == id && c.kind == CellKind::Math).map(|i| (i, p))) {
            Some(x) => x,
            None => {
                let i = self.cells.get(self.active).filter(|c| c.kind == CellKind::Math).map(|_| self.active);
                match i {
                    Some(i) => (i, self.cells[i].input.chars().count()),
                    None => {
                        let i = self.insert_cell(self.active + 1, CellKind::Math, "");
                        (i, 0)
                    }
                }
            }
        };
        let caret = template.find('|');
        let clean = template.replace('|', "");
        let cell = &mut self.cells[cell_idx];
        let chars: Vec<char> = cell.input.chars().collect();
        let pos = pos.min(chars.len());
        let mut s: String = chars[..pos].iter().collect();
        s.push_str(&clean);
        s.extend(&chars[pos..]);
        cell.input = s;
        cell.stale = true;
        cell.from_maxima = false;
        let new_pos = pos + caret.map(|c| template[..c].chars().count()).unwrap_or(clean.chars().count());
        self.active = cell_idx;
        self.focus = Some((cell.id, Some(new_pos)));
        self.cursor = Some((cell.id, new_pos));
        self.dirty = true;
    }

    fn apply(&mut self, act: Act, ctx: &egui::Context) {
        match act {
            Act::Eval(i, advance) => {
                if advance {
                    self.eval_and_advance(i);
                } else {
                    self.eval_cell(i);
                }
            }
            Act::Up(i) if i > 0 && i < self.cells.len() => self.move_up(i),
            Act::Down(i) if i + 1 < self.cells.len() => self.move_down(i),
            Act::Delete(i) if i < self.cells.len() => {
                // Un título plegado se ve como un bloque: se borra con lo que oculta.
                let end = if self.is_folded(i) { section_end(&self.kinds(), i) } else { i + 1 };
                let section = end > i + 1;
                self.checkpoint(if section { "borrar una sección" } else { "borrar una celda" });
                let gone: std::collections::HashSet<u64> = self.cells.drain(i..end).map(|c| c.id).collect();
                self.plots.retain(|(c, _), _| !gone.contains(c));
                self.cell_rects.retain(|c, _| !gone.contains(c));
                self.queued.retain(|q| !gone.contains(q));
                if self.completion.as_ref().is_some_and(|c| gone.contains(&c.cell)) {
                    self.completion = None;
                }
                if self.cursor.is_some_and(|(c, _)| gone.contains(&c)) {
                    self.cursor = None;
                }
                if self.picked.is_some_and(|(c, _)| gone.contains(&c)) {
                    self.picked = None;
                }
                if self.cells.is_empty() {
                    let c = self.new_cell(CellKind::Math, "");
                    self.cells.push(c);
                }
                self.active = i.min(self.cells.len() - 1);
                self.unhide_active();
                self.dirty = true;
                self.status = if section { format!("Sección borrada con las {} celdas que tenía plegadas. Ctrl+Z la recupera.", end - i - 1) } else { "Celda borrada. Ctrl+Z la recupera.".into() };
            }
            Act::Duplicate(i) if i < self.cells.len() => {
                if self.is_folded(i) {
                    // Una sección plegada se duplica entera y la copia va justo después.
                    let end = section_end(&self.kinds(), i);
                    self.checkpoint("duplicar una sección");
                    let mut copies = Vec::new();
                    for k in i..end {
                        let (kind, input, folded) = (self.cells[k].kind, self.cells[k].input.clone(), self.cells[k].folded);
                        let mut c = self.new_cell(kind, &input);
                        c.folded = folded;
                        copies.push(c);
                    }
                    let id = copies[0].id;
                    self.cells.splice(end..end, copies);
                    self.active = end;
                    self.focus = Some((id, None));
                    self.scroll_to = Some(id);
                    self.dirty = true;
                    self.status = format!("Sección duplicada con sus {} celdas.", end - i - 1);
                } else {
                    let (k, s) = (self.cells[i].kind, self.cells[i].input.clone());
                    self.insert_cell_as(i + 1, k, &s, "duplicar una celda");
                }
            }
            Act::Fold(i, folded) => self.set_folded(i, folded),
            Act::ToGraphs(i, k) => self.plot_to_graphs(i, k),
            Act::Insert(after, kind) => {
                self.insert_cell(after + 1, kind, "");
            }
            Act::Go(i, dir) => self.go_to_cell(i, dir),
            Act::Stop => self.stop_job(),
            Act::SavePlot(rect) => {
                if native_dialogs(self) {
                    if let Some(p) = rfd::FileDialog::new().set_file_name("grafica.png").add_filter("Imagen PNG", &["png"]).save_file() {
                        self.plot_shot = Some((rect, p, false));
                    }
                }
            }
            Act::SaveSvg(svg) => {
                if native_dialogs(self) {
                    if let Some(p) = rfd::FileDialog::new().set_file_name("grafica.svg").add_filter("Imagen vectorial SVG", &["svg"]).save_file() {
                        match std::fs::write(&p, svg) {
                            Ok(()) => self.status = format!("Gráfica guardada en {}.", p.display()),
                            Err(e) => self.status = format!("No he podido guardar el SVG: {e}"),
                        }
                    }
                }
            }
            Act::SavePlotSvg(i, k, rect) => {
                if let Some(c) = self.cells.get(i) {
                    if let Some(Expr::Plot(spec)) = c.result.as_ref().and_then(|r| r.outputs.get(k)).map(|o| &o.value) {
                        let view = self.plots.get(&(c.id, k)).cloned().unwrap_or_else(|| PlotView::new(spec));
                        let svg = crate::svg::plot_to_svg(spec, &view, &self.pal, rect.width().max(640.0), rect.height().max(400.0));
                        self.apply(Act::SaveSvg(svg), ctx);
                    }
                }
            }
            Act::Copy(s) => self.copy_out(ctx, s, "Copiado al portapapeles."),
            Act::Pick(i, k) => {
                let Some(c) = self.cells.get(i) else { return };
                let label = c.result.as_ref().and_then(|r| r.outputs.get(k)).map(|o| o.label).unwrap_or(0);
                self.picked = Some((c.id, k));
                self.active = i;
                self.completion = None;
                // Deja de escribirse en la celda: Ctrl+C es ahora del resultado.
                ctx.memory_mut(|m| m.stop_text_input());
                let name = if label > 0 { format!("(%o{label}) ") } else { String::new() };
                self.status = format!("Resultado {name}elegido: Ctrl+C lo copia como texto y Ctrl+Mayús+C como LaTeX. Esc lo suelta.");
            }
            Act::NewWith(after, s) => {
                self.insert_cell(after + 1, CellKind::Math, &s);
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Preferencias
    // -----------------------------------------------------------------------

    /// Abre Preferencias (y cierra las demás ventanas: nunca hay dos a la vez).
    pub fn open_prefs(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.assistant = None;
        self.show_about = false;
        self.show_help = false;
        self.show_shortcuts = false;
        self.pdf_dialog = false;
        self.show_prefs = true;
    }

    /// Abre la ventana de los atajos de teclado.
    pub fn open_shortcuts(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.assistant = None;
        self.show_about = false;
        self.show_prefs = false;
        self.pdf_dialog = false;
        self.show_shortcuts = true;
    }

    /// Carpeta de las copias de recuperación que se usa (la elegida o la de siempre).
    fn recovery_folder_shown(&self) -> String {
        self.prefs.recovery_folder.clone().or_else(|| recovery_dir().map(|p| p.to_string_lossy().to_string())).unwrap_or_else(|| "(no disponible)".into())
    }

    fn prefs_window(&mut self, ctx: &egui::Context) {
        if !self.show_prefs {
            return;
        }
        let pal = self.pal.clone();
        let mut open = true;
        let mut theme = None;
        let mut factory = false;
        let mut close = false;
        let win = egui::Window::new("Preferencias").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(470.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let section = |ui: &mut egui::Ui, icon: Icon, title: &str| {
                ui.add_space(4.0);
                icons::header(ui, &pal, Lead::Icon(icon), title);
                ui.add_space(2.0);
            };
            // Con desplazamiento si la pantalla es pequeña (1280×720 al 150 % no la cabe entera);
            // los botones de abajo, siempre a la vista.
            let room = (ctx.screen_rect().height() - 150.0).max(160.0);
            egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).show(ui, |ui| {
                section(ui, Icon::Sun, "Aspecto");
                ui.horizontal(|ui| {
                    ui.label("Tema");
                    ui.add_space(4.0);
                    icons::segmented(ui, &pal, |ui| {
                        for (mode, icon) in [(ThemeMode::Light, Icon::Sun), (ThemeMode::Dark, Icon::Moon), (ThemeMode::System, Icon::Auto)] {
                            let r = icons::tool_button_h(ui, &pal, Lead::Icon(icon), mode.name(), Tone::Segment(self.prefs.theme == mode), 24.0);
                            if mode == ThemeMode::Dark {
                                self.marks.push(("prefs:oscuro", r.rect));
                            }
                            if r.clicked() {
                                theme = Some(mode);
                            }
                        }
                    });
                });
                egui::Grid::new("prefs-tamanos").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Tamaño de las fórmulas");
                    ui.add(egui::Slider::new(&mut self.prefs.math_size, 13.0..=32.0).integer());
                    ui.end_row();
                    ui.label("Tamaño del texto que escribes");
                    ui.add(egui::Slider::new(&mut self.prefs.code_size, 11.0..=24.0).integer());
                    ui.end_row();
                });
                if ui.checkbox(&mut self.prefs.spanish_trig, "Notación española (sen, tg, arcsen)").changed() {
                    layout::SPANISH_TRIG.store(self.prefs.spanish_trig, std::sync::atomic::Ordering::Relaxed);
                }
                ui.checkbox(&mut self.prefs.preview, "Vista previa de la fórmula mientras se escribe");
                if ui.checkbox(&mut self.prefs.pretty_powers, "Potencias como x² (en lugar de x^2)").on_hover_text("Al escribir en una celda, x^2 se ve con el exponente arriba (lo escrito no cambia: al poner el cursor en la potencia vuelve a verse el ^), y también en el panel de variables y en las leyendas de las gráficas. Sin marcar, todo se ve como se teclea: x^2").changed() {
                    crate::pretty::set(self.prefs.pretty_powers);
                }
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.prefs.show_palette, "Paleta de símbolos");
                    ui.checkbox(&mut self.prefs.show_side, "Índice y variables");
                });
                ui.separator();
                section(ui, Icon::Save, "Guardar");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.prefs.autosave, "Guardar solos los cuadernos .integra, cada");
                    ui.add(egui::DragValue::new(&mut self.prefs.autosave_secs).range(5..=600).suffix(" s"));
                });
                ui.label(RichText::new("Aunque no se guarden solos, siempre se hace una copia de recuperación por si Integra o el ordenador se cierran de golpe; está en:").size(12.5).color(pal.text_dim));
                ui.label(RichText::new(self.recovery_folder_shown()).monospace().size(12.0));
                ui.horizontal(|ui| {
                    if ui.button("Cambiar…").on_hover_text("Elegir otra carpeta para las copias de recuperación").clicked() && native_dialogs(self) {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            self.prefs.recovery_folder = Some(dir.to_string_lossy().to_string());
                            self.recovery_dir = Some(dir);
                        }
                    }
                    if ui.button("Abrir la carpeta").clicked() && native_dialogs(self) {
                        let dir = PathBuf::from(self.recovery_folder_shown());
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::process::Command::new("explorer").arg(dir).spawn();
                    }
                    if self.prefs.recovery_folder.is_some() && ui.button("La de siempre").clicked() {
                        self.prefs.recovery_folder = None;
                        if !self.testing {
                            self.recovery_dir = recovery_dir();
                        }
                    }
                });
                ui.separator();
                section(ui, Icon::Reset, "Actualizaciones");
                let r = ui.checkbox(&mut self.prefs.auto_update, "Buscar versiones nuevas al abrir Integra");
                self.marks.push(("prefs:actualizar", r.rect));
                ui.label(RichText::new(format!("Mira en github.com si hay una versión posterior a la {} y la baja; no se envía ningún dato. Solo se instala cuando tú lo aceptas. También está en Ayuda → Buscar actualizaciones.", crate::update::CURRENT)).size(12.5).color(pal.text_dim));
                ui.separator();
                section(ui, Icon::Clock, "Cálculo");
                ui.horizontal(|ui| {
                    ui.label("Tiempo máximo de un cálculo:");
                    ui.add(egui::DragValue::new(&mut self.prefs.time_limit_secs).range(1..=3600).suffix(" s"));
                });
                ui.label(RichText::new("Pasado ese tiempo se para solo (también se puede parar antes con el botón «Parar»).").size(12.5).color(pal.text_dim));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let r = icons::tool_button(ui, &pal, Lead::Icon(Icon::Reset), "Valores de fábrica", Tone::Normal).on_hover_text("Todo como al instalar Integra (la lista de recientes se queda)");
                self.marks.push(("prefs:fabrica", r.rect));
                if r.clicked() {
                    factory = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = icons::tool_button(ui, &pal, Lead::Icon(Icon::Check), "Listo", Tone::Primary).on_hover_text("Los cambios ya están aplicados y se recuerdan (Esc)");
                    self.marks.push(("prefs:cerrar", r.rect));
                    if r.clicked() {
                        close = true;
                    }
                });
            });
        });
        if let Some(w) = win {
            self.marks.push(("prefs:ventana", w.response.rect));
        }
        if factory {
            let recent = std::mem::take(&mut self.prefs.recent);
            self.prefs = Prefs { recent, ..Prefs::default() };
            layout::SPANISH_TRIG.store(false, std::sync::atomic::Ordering::Relaxed);
            crate::pretty::set(self.prefs.pretty_powers);
            if !self.testing {
                self.recovery_dir = recovery_dir();
            }
            theme = Some(self.prefs.theme);
            self.status = "Preferencias como al instalar Integra.".into();
        }
        if let Some(mode) = theme {
            self.set_theme(mode, ctx);
        }
        if !open || close || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.show_prefs = false;
        }
    }

    // -----------------------------------------------------------------------
    // Modo gráficas
    // -----------------------------------------------------------------------

    /// Pasa del cuaderno al modo gráficas o al revés.
    pub fn set_graph_mode(&mut self, on: bool) {
        self.graph_mode = on;
        self.completion = None;
        self.picked = None;
        if on && self.graphs.lines.is_empty() {
            self.graphs.focus_new = true;
        }
        self.status = if on { "Modo gráficas: escribe a la izquierda; arrastra el lienzo para moverte y usa la rueda para acercar.".into() } else { "Cuaderno.".into() };
    }

    /// «Llevar al cuaderno»: la gráfica en una celda (calculada) y de vuelta al cuaderno.
    pub fn graphs_to_notebook(&mut self) {
        let Some(cmd) = self.graphs.to_command() else {
            self.status = "No hay nada que llevar al cuaderno.".into();
            return;
        };
        self.set_graph_mode(false);
        self.run_command(&cmd);
        self.status = "La gráfica está en el cuaderno, en una celda nueva.".into();
    }

    /// Abre una gráfica del cuaderno en el modo gráficas (se añade a lo que ya hubiera).
    pub fn plot_to_graphs(&mut self, i: usize, k: usize) {
        use integra_core::plot::Curve;
        use integra_core::simplify::subst;
        let Some(c) = self.cells.get(i) else { return };
        let id = c.id;
        let Some(Expr::Plot(spec)) = c.result.as_ref().and_then(|r| r.outputs.get(k)).map(|o| o.value.clone()) else { return };
        let ren = |e: &Expr, from: &str, to: &str| if from == to { e.clone() } else { subst(e, &Expr::sym(from), &Expr::sym(to)) };
        let num = |v: f64| crate::plotview::fmt(v).replace('−', "-");
        let mut added = 0;
        let mut surface = false;
        let mut field = false;
        for curve in &spec.curves {
            let line = match curve {
                Curve::Function { expr, var, .. } => text::linear(&ren(expr, var, "x")),
                Curve::Parametric { x, y, var, t0, t1, .. } => format!("[{}, {}, {}, {}]", text::linear(&ren(x, var, "t")), text::linear(&ren(y, var, "t")), num(*t0), num(*t1)),
                Curve::Points { pts, .. } => format!("[{}]", pts.iter().map(|(a, b)| format!("[{}, {}]", num(*a), num(*b))).collect::<Vec<_>>().join(", ")),
                Curve::Implicit { expr, xvar, yvar, .. } => format!("{} = 0", text::linear(&ren(&ren(expr, xvar, "x"), yvar, "y"))),
                Curve::Surface { .. } | Curve::ParametricSurface { .. } | Curve::Parametric3D { .. } | Curve::Points3D { .. } | Curve::Implicit3D { .. } => {
                    surface = true;
                    continue;
                }
                Curve::VectorField { .. } | Curve::Contour { .. } | Curve::Density { .. } | Curve::Domain { .. } => {
                    field = true;
                    continue;
                }
            };
            self.graphs.add_line(&line);
            added += 1;
        }
        if added == 0 {
            self.status = if surface {
                "Las gráficas en 3D no se abren en el modo gráficas (es de dos dimensiones).".into()
            } else if field {
                "Los campos de direcciones, las curvas de nivel y los mapas de color no se abren en el modo gráficas.".into()
            } else {
                "Esa gráfica no tiene nada que abrir.".into()
            };
            return;
        }
        let v = match self.plots.get(&(id, k)) {
            Some(pv) => [pv.x0, pv.x1, pv.y0, pv.y1],
            None => {
                let (y0, y1) = spec.y_range.unwrap_or((-6.0, 6.0));
                [spec.x0, spec.x1, y0, y1]
            }
        };
        if v.iter().all(|x| x.is_finite()) && v[1] > v[0] && v[3] > v[2] {
            self.graphs.view = v;
            self.graphs.equal = false;
        }
        self.graphs.rebuild();
        self.dirty = true;
        self.set_graph_mode(true);
        if field {
            // Antes se quedaba fuera sin avisar (plotdf con trayectorias: solo salían las curvas).
            self.status = "Se han abierto las curvas; el campo de direcciones o las curvas de nivel no se pueden abrir en el modo gráficas.".into();
        }
    }

    /// El modo gráficas en la ventana: la lista a la izquierda y el lienzo.
    fn graphs_ui(&mut self, ctx: &egui::Context) {
        let pal = self.pal.clone();
        self.graphs.animate(ctx);
        self.graphs.rebuild();
        let mut marks = Vec::new();
        // Mientras se guarda como imagen, el lienzo va sin controles ni coordenadas.
        self.graphs.clean = self.plot_shot.is_some();
        let changed = egui::SidePanel::left("graficas").resizable(true).default_width(310.0).width_range(250.0..=520.0).show(ctx, |ui| self.graphs.side_ui(ui, &pal, &mut marks)).inner;
        self.graphs.rebuild();
        let (canvas_changed, canvas) = egui::CentralPanel::default().frame(egui::Frame::NONE.fill(pal.plot_bg)).show(ctx, |ui| self.graphs.canvas_ui(ui, &pal, &mut marks)).inner;
        self.marks.extend(marks);
        if changed || canvas_changed {
            self.dirty = true;
        }
        match canvas {
            Some(explorer::Action::SavePng(r)) => self.apply(Act::SavePlot(r), ctx),
            Some(explorer::Action::SaveSvg) => {
                let r = self.graphs.canvas;
                let svg = self.graphs.export_svg(&pal, r.width().max(800.0), r.height().max(520.0));
                self.apply(Act::SaveSvg(svg), ctx);
            }
            Some(explorer::Action::Copy(s, msg)) => self.copy_out(ctx, s, &msg),
            Some(explorer::Action::ToNotebook(cmd, msg)) => {
                self.set_graph_mode(false);
                self.run_command(&cmd);
                self.status = msg;
            }
            None => {}
        }
    }

    /// Copia al portapapeles (en las pruebas, solo lo apunta).
    fn copy_out(&mut self, ctx: &egui::Context, s: String, status: &str) {
        if self.testing {
            self.copied = Some(s);
        } else {
            ctx.copy_text(s);
        }
        self.status = status.into();
    }

    /// El resultado elegido, si sigue existiendo (las gráficas no se eligen).
    fn picked_value(&self) -> Option<Expr> {
        let (id, k) = self.picked?;
        let o = self.cells.iter().find(|c| c.id == id)?.result.as_ref()?.outputs.get(k)?;
        (!matches!(o.value, Expr::Plot(_))).then(|| o.value.clone())
    }

    /// Ctrl+C con un resultado elegido lo copia (con Mayús, como LaTeX); Esc lo suelta. Se
    /// suelta también al escribir en cualquier sitio o si el resultado deja de existir.
    fn picked_keys(&mut self, ctx: &egui::Context, dialog: bool) {
        if self.picked.is_none() {
            return;
        }
        let value = self.picked_value();
        let Some(v) = value.filter(|_| !ctx.wants_keyboard_input()) else {
            self.picked = None;
            return;
        };
        let (copy, shift) = ctx.input(|i| (i.events.iter().any(|e| matches!(e, egui::Event::Copy)), i.modifiers.shift));
        if copy {
            if shift {
                self.copy_out(ctx, text::latex(&v), "Resultado copiado como LaTeX.");
            } else {
                self.copy_out(ctx, text::linear(&v), "Resultado copiado como texto (con Ctrl+Mayús+C, como LaTeX).");
            }
        }
        if !dialog && self.find.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.picked = None;
            self.status = "Listo.".into();
        }
    }

    // -----------------------------------------------------------------------
    // Plegar secciones
    // -----------------------------------------------------------------------

    fn kinds(&self) -> Vec<CellKind> {
        self.cells.iter().map(|c| c.kind).collect()
    }

    /// Qué celdas no se ven porque están bajo un título plegado.
    pub fn hidden(&self) -> Vec<bool> {
        hidden_cells(self.cells.iter().map(|c| (c.kind, c.folded)))
    }

    /// ¿La celda i es un título plegado que oculta algo?
    pub fn is_folded(&self, i: usize) -> bool {
        self.cells.get(i).is_some_and(|c| c.folded && c.kind.is_heading()) && section_end(&self.kinds(), i) > i + 1
    }

    /// Pliega o despliega el título i. Si el cursor estaba en lo que se oculta, pasa al título.
    pub fn set_folded(&mut self, i: usize, folded: bool) {
        let Some(c) = self.cells.get(i) else { return };
        if !c.kind.is_heading() || c.folded == folded {
            return;
        }
        let end = section_end(&self.kinds(), i);
        if folded && end == i + 1 {
            self.status = "Debajo de este título no hay nada que plegar.".into();
            return;
        }
        self.cells[i].folded = folded;
        self.dirty = true;
        if !folded {
            self.status = "Sección desplegada.".into();
            return;
        }
        let inside: std::collections::HashSet<u64> = self.cells[i + 1..end].iter().map(|c| c.id).collect();
        if (i + 1..end).contains(&self.active) || self.cursor.is_some_and(|(c, _)| inside.contains(&c)) {
            self.active = i;
            self.focus = Some((self.cells[i].id, None));
            self.cursor = None;
            self.completion = None;
        }
        let n = end - i - 1;
        self.status = format!("Sección plegada: {n} celda{} oculta{}. El triángulo o Alt+→ la despliega.", plural(n), plural(n));
    }

    /// Despliega lo necesario para que se vea la celda i (todos los títulos plegados que la contienen).
    pub fn reveal(&mut self, i: usize) {
        let mut need = self.cells.get(i).and_then(|c| c.kind.level()).unwrap_or(3);
        for j in (0..i.min(self.cells.len())).rev() {
            if need == 0 {
                break;
            }
            if let Some(l) = self.cells[j].kind.level().filter(|l| *l < need) {
                need = l;
                if self.cells[j].folded {
                    self.cells[j].folded = false;
                    self.dirty = true;
                }
            }
        }
    }

    /// El título de la sección en la que está la celda i (el más cercano que la contiene).
    fn enclosing_heading(&self, i: usize) -> Option<usize> {
        let need = self.cells.get(i).and_then(|c| c.kind.level()).unwrap_or(3);
        (0..i.min(self.cells.len())).rev().find(|&j| self.cells[j].kind.level().is_some_and(|l| l < need))
    }

    /// Alt+←: pliega el título activo o, si ya lo está o no es un título, la sección en la que está.
    pub fn fold_here(&mut self) {
        let i = self.active;
        let own = self.cells.get(i).is_some_and(|c| c.kind.is_heading() && !c.folded) && section_end(&self.kinds(), i) > i + 1;
        match if own { Some(i) } else { self.enclosing_heading(i) } {
            Some(j) => {
                self.set_folded(j, true);
                self.active = j;
                let id = self.cells[j].id;
                self.focus = Some((id, None));
                self.scroll_to = Some(id);
            }
            None => self.status = "Esta celda no está en ninguna sección: no hay nada que plegar.".into(),
        }
    }

    /// Alt+→: despliega el título activo.
    pub fn unfold_here(&mut self) {
        let i = self.active;
        if self.cells.get(i).is_some_and(|c| c.folded) {
            self.set_folded(i, false);
        }
    }

    /// Pliega todas las secciones y subsecciones (queda a la vista el guion: los títulos y
    /// las secciones; si no hay secciones, se pliegan los títulos) o lo despliega todo.
    pub fn fold_all(&mut self, folded: bool) {
        let kinds = self.kinds();
        let foldable: Vec<usize> = (0..self.cells.len()).filter(|&i| kinds[i].is_heading() && section_end(&kinds, i) > i + 1).collect();
        let targets: Vec<usize> = if !folded {
            foldable
        } else {
            let sections: Vec<usize> = foldable.iter().copied().filter(|&i| kinds[i] != CellKind::Title).collect();
            if sections.is_empty() {
                foldable
            } else {
                sections
            }
        };
        let mut n = 0;
        for i in targets {
            if self.cells[i].folded != folded {
                self.cells[i].folded = folded;
                n += 1;
            }
        }
        if n > 0 {
            self.dirty = true;
        }
        self.unhide_active();
        self.status = match (folded, n) {
            (_, 0) => "No había nada que cambiar.".into(),
            (true, n) => format!("{n} seccion{} plegada{}. Pulsa el triángulo de una para ver lo que tiene.", if n == 1 { "" } else { "es" }, plural(n)),
            (false, _) => "Todo desplegado.".into(),
        };
    }

    /// La celda activa nunca queda oculta: si lo está, pasa al título plegado que la oculta.
    fn unhide_active(&mut self) {
        let hidden = self.hidden();
        if hidden.get(self.active) != Some(&true) {
            return;
        }
        if let Some(j) = (0..self.active).rev().find(|&k| !hidden[k]) {
            self.active = j;
            let id = self.cells[j].id;
            if self.cursor.is_some_and(|(c, _)| c != id) {
                self.cursor = None;
            }
            self.completion = None;
        }
    }

    /// Antes de pintar: los pliegues que ya no ocultan nada se quitan, se despliega lo que
    /// tiene que verse (la celda que recibe el foco o a la que se va) y la celda activa no
    /// queda oculta.
    fn prepare_folds(&mut self) {
        let kinds = self.kinds();
        for i in 0..self.cells.len() {
            if self.cells[i].folded && section_end(&kinds, i) == i + 1 {
                self.cells[i].folded = false;
            }
        }
        let wanted: Vec<u64> = [self.focus.map(|f| f.0), self.scroll_to].into_iter().flatten().collect();
        for id in wanted {
            if let Some(i) = self.cells.iter().position(|c| c.id == id) {
                self.reveal(i);
            }
        }
        self.unhide_active();
    }

    /// Sube la celda i. Un título plegado sube con lo que oculta, por encima de la sección
    /// anterior de su nivel.
    fn move_up(&mut self, i: usize) {
        let kinds = self.kinds();
        if self.is_folded(i) {
            let level = kinds[i].level().unwrap_or(0);
            let prev = (0..i).rev().find(|&k| kinds[k].level().is_some_and(|l| l <= level));
            let Some(j) = prev.filter(|&j| kinds[j].level() == Some(level)) else {
                self.status = "Es la primera sección de su nivel: no puede subir más.".into();
                return;
            };
            let end = section_end(&kinds, i);
            self.checkpoint("subir una sección");
            self.cells[j..end].rotate_left(i - j);
            self.after_move(j);
            return;
        }
        if self.hidden()[i - 1] {
            // Encima queda lo oculto de una sección plegada: se despliega para ver dónde va.
            self.reveal(i - 1);
        }
        self.checkpoint("subir una celda");
        self.cells.swap(i, i - 1);
        self.after_move(i - 1);
    }

    /// Baja la celda i. Un título plegado baja con lo que oculta, por debajo de la sección
    /// siguiente de su nivel; y una celda que baja sobre una sección plegada la salta entera.
    fn move_down(&mut self, i: usize) {
        let kinds = self.kinds();
        let n = self.cells.len();
        if self.is_folded(i) {
            let level = kinds[i].level().unwrap_or(0);
            let end = section_end(&kinds, i);
            if end >= n || kinds[end].level() != Some(level) {
                self.status = "Es la última sección de su nivel: no puede bajar más.".into();
                return;
            }
            let end2 = section_end(&kinds, end);
            self.checkpoint("bajar una sección");
            self.cells[i..end2].rotate_left(end - i);
            self.after_move(i + end2 - end);
            return;
        }
        let next = if self.is_folded(i + 1) { section_end(&kinds, i + 1) } else { i + 2 };
        self.checkpoint("bajar una celda");
        self.cells[i..next].rotate_left(1);
        self.after_move(next - 1);
    }

    fn after_move(&mut self, to: usize) {
        // Si ha ido a parar dentro de una sección plegada, se despliega.
        self.reveal(to);
        self.active = to;
        self.scroll_to = Some(self.cells[to].id);
        self.dirty = true;
    }

    /// Triángulo para plegar un título (en el margen, a su izquierda) y, si está plegado,
    /// el aviso de lo que oculta. Devuelve el rectángulo de la celda con el aviso.
    fn fold_ui(&mut self, ui: &mut egui::Ui, i: usize, rect: Rect, mid_y: f32, acts: &mut Vec<Act>) -> Rect {
        let end = section_end(&self.kinds(), i);
        if end == i + 1 {
            return rect;
        }
        let pal = self.pal.clone();
        let folded = self.cells[i].folded;
        let id = self.cells[i].id;
        let hit = Rect::from_center_size(egui::pos2(rect.left() - 10.0, mid_y), vec2(20.0, 22.0));
        let r = ui.interact(hit, egui::Id::new(("plegar", id)), egui::Sense::click());
        let r = r.on_hover_text(if folded { "Desplegar la sección (Alt+→)" } else { "Plegar la sección: oculta lo que tiene debajo hasta el siguiente título de su nivel (Alt+←)" });
        if r.hovered() {
            ui.painter().rect_filled(hit.shrink(1.0), 5.0, pal.button_hover);
        }
        let color = if r.hovered() || folded { pal.accent } else { pal.text_dim };
        fold_arrow(ui.painter(), hit.center(), 4.5, folded, color);
        if i == self.active {
            self.marks.push(("celda:plegar", hit));
        }
        if r.clicked() {
            acts.push(Act::Fold(i, !folded));
        }
        if !folded {
            return rect;
        }
        // Aviso bajo el título: cuántas celdas oculta y si alguna dio error.
        let n = end - i - 1;
        let errors = self.cells[i + 1..end].iter().filter(|c| c.result.as_ref().is_some_and(|r| r.error.is_some())).count();
        let mut job = egui::text::LayoutJob::default();
        let fmt = |color: Color32| egui::TextFormat { font_id: FontId::proportional(12.5), color, ..Default::default() };
        job.append(&format!("{n} celda{} plegada{}", plural(n), plural(n)), 0.0, fmt(pal.text_dim));
        if errors > 0 {
            job.append(&format!(" · {errors} con error"), 0.0, fmt(pal.error));
        }
        let resp = ui
            .horizontal(|ui| {
                ui.add_space(10.0);
                ui.add(egui::Button::new(job).fill(pal.button).corner_radius(10.0).min_size(vec2(0.0, 20.0)))
            })
            .inner
            .on_hover_text("Pulsa para verlas (o Alt+→)");
        if i == self.active {
            self.marks.push(("celda:plegadas", resp.rect));
        }
        if resp.clicked() {
            acts.push(Act::Fold(i, false));
        }
        rect.union(resp.rect)
    }

    // -----------------------------------------------------------------------
    // Archivos
    // -----------------------------------------------------------------------

    pub fn file_name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Sin título".into())
    }

    pub fn open_path(&mut self, path: &Path) {
        let name = path.to_string_lossy().to_string();
        match std::fs::read(path) {
            Ok(bytes) => match Notebook::from_file_bytes(&name, &bytes) {
                Ok(nb) => {
                    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    let maxima_file = matches!(ext.as_str(), "wxmx" | "wxm" | "mac" | "max");
                    self.load_notebook(nb, Some(path.to_path_buf()), maxima_file);
                    self.eval_all();
                    self.add_recent(path);
                }
                Err(e) => self.status = format!("No se pudo abrir: {e}"),
            },
            Err(e) => self.status = format!("No se pudo leer el archivo: {e}"),
        }
    }

    /// Pone el archivo el primero de la lista de recientes (como mucho `RECENT_MAX`).
    pub fn add_recent(&mut self, path: &Path) {
        let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let s = full.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        self.prefs.recent.retain(|r| !r.eq_ignore_ascii_case(&s));
        self.prefs.recent.insert(0, s);
        self.prefs.recent.truncate(RECENT_MAX);
    }

    /// Archivo → Recientes.
    fn recent_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = self.pal.clone();
        if self.prefs.recent.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Todavía no hay ninguno").color(pal.label));
            });
            return;
        }
        let mut open = None;
        for r in &self.prefs.recent {
            let p = Path::new(r);
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| r.clone());
            // A la derecha y en gris, la carpeta en la que está.
            let folder = p.parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
            let integra = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("integra"));
            let lead = Lead::Icon(if integra { Icon::Notebook } else { Icon::New });
            if icons::menu_item(ui, &pal, lead, &name, &folder).on_hover_text(r).clicked() {
                open = Some(r.clone());
            }
        }
        ui.separator();
        if icons::menu_item(ui, &pal, Lead::Icon(Icon::Trash), "Vaciar la lista", "").clicked() {
            ui.close_menu();
            self.prefs.recent.clear();
        }
        if let Some(r) = open {
            ui.close_menu();
            if Path::new(&r).exists() {
                self.request(Pending::OpenFile(PathBuf::from(r)), ctx);
            } else {
                self.status = format!("Ya no existe: {r}");
                self.prefs.recent.retain(|x| *x != r);
            }
        }
    }

    /// Apunta cómo está la ventana: maximizada o no y, sin maximizar, su tamaño y posición.
    fn track_window(&mut self, ctx: &egui::Context) {
        let Some(state) = &mut self.window else { return };
        let v = ctx.input(|i| i.viewport().clone());
        if v.minimized == Some(true) {
            return;
        }
        if v.maximized == Some(true) || v.fullscreen == Some(true) {
            state.maximized = true;
            if self.restore_normal == Some(false) {
                self.restore_normal = Some(true);
            }
            // Cuánto mide y dónde queda maximizada, para abrirla así la próxima vez.
            if v.fullscreen != Some(true) {
                if let (Some(inner), Some(outer)) = (v.inner_rect, v.outer_rect) {
                    state.max_size = Some([inner.width(), inner.height()]);
                    state.max_pos = Some([outer.min.x, outer.min.y]);
                }
            }
            return;
        }
        if v.maximized == Some(false) {
            // Tocaba abrirla maximizada (se maximiza al acabar el primer fotograma: ver `update` y
            // `main`): hasta que no se vea maximizada no se apunta nada, y la primera vez que
            // se desmaximiza se le pone el tamaño y el sitio que tenía guardados.
            match self.restore_normal {
                Some(false) if self.frame < 240 => return,
                Some(true) => {
                    self.restore_normal = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(state.size[0], state.size[1])));
                    if let Some(p) = state.safe_pos() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(p[0], p[1])));
                    }
                    state.maximized = false;
                    return;
                }
                _ => self.restore_normal = None,
            }
            state.maximized = false;
            if let Some(r) = v.inner_rect {
                state.size = [r.width(), r.height()];
            }
            state.pos = v.outer_rect.map(|r| [r.min.x, r.min.y]);
            state.monitor = v.monitor_size.map(|m| [m.x, m.y]);
        }
    }

    /// Guarda en el formato que diga la extensión (.integra, .wxmx o .wxm).
    pub fn save_to(&mut self, path: &Path) -> Result<(), String> {
        let nb = self.notebook();
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let keep: Vec<bool> = self.cells.iter().map(|c| c.from_maxima).collect();
        let bytes = match ext.as_str() {
            "wxmx" => maxima::to_wxmx(&maxima::convert_cells(&nb, &keep)),
            "wxm" => maxima::to_wxm(&maxima::convert_cells(&nb, &keep)).into_bytes(),
            _ => nb.to_json().into_bytes(),
        };
        std::fs::write(path, bytes).map_err(|e| e.to_string())?;
        self.add_recent(path);
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        self.drop_recovery();
        self.status = format!("Guardado {}", self.file_name());
        Ok(())
    }

    pub fn save(&mut self) -> bool {
        match self.path.clone() {
            Some(p) => match self.save_to(&p) {
                Ok(()) => true,
                Err(e) => {
                    self.status = format!("No se pudo guardar: {e}");
                    false
                }
            },
            None => self.save_as(),
        }
    }

    pub fn save_as(&mut self) -> bool {
        if !native_dialogs(self) {
            return false;
        }
        let stem = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "cuaderno".into());
        let pick = rfd::FileDialog::new()
            .set_file_name(format!("{stem}.integra"))
            .add_filter("Cuaderno de Integra (*.integra)", &["integra"])
            .add_filter("Cuaderno de Maxima (*.wxmx)", &["wxmx"])
            .add_filter("Cuaderno de Maxima, texto (*.wxm)", &["wxm"])
            .save_file();
        match pick {
            Some(p) => match self.save_to(&p) {
                Ok(()) => true,
                Err(e) => {
                    self.status = format!("No se pudo guardar: {e}");
                    false
                }
            },
            None => false,
        }
    }

    fn pick_and_open(&mut self) {
        if !native_dialogs(self) {
            return;
        }
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Cuadernos (*.integra, *.wxmx, *.wxm, *.mac)", &["integra", "wxmx", "wxm", "mac"])
            .add_filter("Todos los archivos", &["*"])
            .pick_file()
        {
            self.open_path(&p);
        }
    }

    // -----------------------------------------------------------------------
    // Autoguardado y recuperación
    // -----------------------------------------------------------------------

    /// Busca una copia de recuperación de una sesión que no se cerró bien (la más nueva
    /// que lleve un rato sin tocarse: no es de otra ventana abierta).
    pub fn find_recovery(&mut self) {
        let Some(dir) = self.recovery_dir.clone() else { return };
        let Ok(entries) = std::fs::read_dir(&dir) else { return };
        let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let Ok(m) = e.metadata().and_then(|m| m.modified()) else { continue };
            let age = std::time::SystemTime::now().duration_since(m).unwrap_or_default();
            if age < Duration::from_secs(90) {
                continue;
            }
            if best.as_ref().is_none_or(|(t, _)| m > *t) {
                best = Some((m, p));
            }
        }
        let Some((when, path)) = best else { return };
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        match serde_json::from_str::<Recovery>(&text) {
            Ok(r) => {
                let mins = std::time::SystemTime::now().duration_since(when).unwrap_or_default().as_secs() / 60;
                self.offered = Some((path, r, mins));
            }
            Err(_) => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    pub fn recover(&mut self) {
        let Some((file, r, _)) = self.offered.take() else { return };
        let _ = std::fs::remove_file(&file);
        self.load_notebook(r.cuaderno, r.ruta, false);
        self.dirty = true;
        self.status = "Cuaderno recuperado. Guárdalo para no perderlo.".into();
        self.eval_all();
    }

    pub fn discard_recovery(&mut self) {
        if let Some((file, _, _)) = self.offered.take() {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Cada poco, si hay cambios: copia de recuperación y, si el cuaderno es un .integra
    /// con nombre y está activado, guardado en su archivo.
    fn autosave(&mut self, ctx: &egui::Context) {
        if !self.dirty {
            return;
        }
        let every = self.autosave_every();
        ctx.request_repaint_after(every);
        if self.last_autosave.elapsed() < every {
            return;
        }
        self.autosave_now();
    }

    /// Cada cuánto se guarda solo (Preferencias; entre 5 s y 10 min).
    pub fn autosave_every(&self) -> Duration {
        Duration::from_secs(self.prefs.autosave_secs.clamp(5, 600) as u64)
    }

    pub fn autosave_now(&mut self) {
        self.last_autosave = Instant::now();
        let nb = self.notebook();
        let json = nb.to_json();
        if json == self.last_snapshot {
            return;
        }
        self.last_snapshot = json;
        let is_integra = self.path.as_ref().and_then(|p| p.extension()).is_some_and(|e| e.eq_ignore_ascii_case("integra"));
        if self.prefs.autosave && is_integra {
            if let Some(p) = self.path.clone() {
                if self.save_to(&p).is_ok() {
                    self.status = format!("Guardado automáticamente ({})", self.file_name());
                    return;
                }
            }
        }
        let Some(dir) = self.recovery_dir.clone() else { return };
        let file = self.recovery_file.get_or_insert_with(|| {
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            dir.join(format!("cuaderno-{stamp}-{}.json", std::process::id()))
        });
        let r = Recovery { ruta: self.path.clone(), cuaderno: nb };
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(file, serde_json::to_string(&r).unwrap_or_default());
        }
    }

    /// Ya no hace falta la copia (se ha guardado o se ha salido a propósito).
    fn drop_recovery(&mut self) {
        if let Some(f) = self.recovery_file.take() {
            let _ = std::fs::remove_file(f);
        }
    }

    fn recovery_banner(&mut self, ctx: &egui::Context) {
        let Some((_, r, mins)) = &self.offered else { return };
        let name = r.ruta.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Sin título".into());
        let cells = r.cuaderno.cells.len();
        let when = if *mins == 0 { "hace un momento".to_string() } else if *mins < 120 { format!("hace {mins} min") } else { format!("hace {} h", mins / 60) };
        let mut choice = 0;
        let pal = self.pal.clone();
        egui::TopBottomPanel::top("recuperar").frame(egui::Frame::default().fill(pal.note_bg).inner_margin(egui::Margin::symmetric(12, 6))).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                icons::inline(ui, Icon::Warning, 15.0, pal.note);
                ui.label(RichText::new(format!("Integra se cerró sin guardar «{name}» ({cells} celda{}, {when}).", plural(cells))).color(pal.text));
                let r = icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Reset), "Recuperarlo", Tone::Primary, 24.0).on_hover_text("Abre la copia que se guardó sola antes de cerrarse");
                self.marks.push(("recuperar", r.rect));
                if r.clicked() {
                    choice = 1;
                }
                if icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Trash), "Descartar", Tone::Normal, 24.0).on_hover_text("Borra esa copia: no se podrá recuperar").clicked() {
                    choice = 2;
                }
            });
        });
        match choice {
            1 => self.recover(),
            2 => self.discard_recovery(),
            _ => {}
        }
    }

    /// Exporta el cuaderno a PDF (con lo que se ve: resultados, gráficas con su encuadre…).
    pub fn export_pdf_to(&mut self, path: &Path) -> Result<usize, String> {
        if self.busy() {
            return Err("espera a que termine el cálculo".into());
        }
        let n = crate::report::export_pdf(self, path)?;
        self.status = format!("PDF guardado: {} ({n} hoja{})", path.display(), if n == 1 { "" } else { "s" });
        // Abrirlo al terminar (con el programa de PDF de Windows); nunca en las pruebas.
        if self.prefs.pdf.open && !self.testing {
            let _ = std::process::Command::new("explorer").arg(path).spawn();
        }
        Ok(n)
    }

    /// Exportar a PDF: primero la ventanita de opciones.
    fn export_pdf(&mut self) {
        if self.busy() {
            self.status = "Espera a que termine el cálculo para exportar.".into();
            return;
        }
        if self.pending.is_some() {
            return;
        }
        self.assistant = None;
        self.show_about = false;
        self.show_prefs = false;
        self.show_shortcuts = false;
        self.pdf_dialog = true;
    }

    /// La ventanita de Exportar a PDF: papel, orientación, con o sin lo escrito, índice y abrirlo.
    fn pdf_dialog_window(&mut self, ctx: &egui::Context) {
        if !self.pdf_dialog {
            return;
        }
        let mut open = true;
        let mut go = false;
        let mut cancel = false;
        let pal = self.pal.clone();
        let win = egui::Window::new("Exportar a PDF").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.spacing_mut().item_spacing.y = 7.0;
            let o = &mut self.prefs.pdf;
            ui.horizontal(|ui| {
                ui.label("Papel:");
                ui.radio_value(&mut o.a3, false, "A4");
                ui.radio_value(&mut o.a3, true, "A3");
            });
            ui.horizontal(|ui| {
                ui.label("Hoja:");
                ui.radio_value(&mut o.landscape, false, "Vertical");
                let r = ui.radio_value(&mut o.landscape, true, "Apaisada");
                self.marks.push(("pdf:apaisada", r.rect));
            });
            let r = ui.checkbox(&mut o.inputs, "Con lo que se escribe en las celdas de cálculo");
            self.marks.push(("pdf:entradas", r.rect));
            ui.label(RichText::new("Sin ello salen solo los textos y los resultados, como para entregar.").size(12.0).color(pal.text_dim));
            let r = ui.checkbox(&mut o.toc, "Índice al principio (títulos y secciones, con su hoja)");
            self.marks.push(("pdf:indice", r.rect));
            ui.checkbox(&mut o.open, "Abrir el PDF al terminar");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = icons::tool_button(ui, &pal, Lead::Icon(Icon::Pdf), "Exportar…", Tone::Primary).on_hover_text("Elegir dónde se guarda el PDF");
                    self.marks.push(("pdf:exportar", r.rect));
                    if r.clicked() {
                        go = true;
                    }
                    if icons::tool_button(ui, &pal, Lead::None, "Cancelar", Tone::Normal).clicked() {
                        cancel = true;
                    }
                });
            });
        });
        if let Some(w) = win {
            self.marks.push(("pdf:dialogo", w.response.rect));
        }
        if !open || cancel || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.pdf_dialog = false;
            return;
        }
        if go {
            self.pdf_dialog = false;
            if !native_dialogs(self) {
                return;
            }
            let stem = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "cuaderno".into());
            if let Some(p) = rfd::FileDialog::new().set_file_name(format!("{stem}.pdf")).add_filter("PDF", &["pdf"]).save_file() {
                if let Err(e) = self.export_pdf_to(&p) {
                    self.status = format!("No se pudo exportar a PDF: {e}");
                }
            }
        }
    }

    fn export_latex(&mut self) {
        if !native_dialogs(self) {
            return;
        }
        let results: Vec<Vec<String>> = self
            .cells
            .iter()
            .map(|c| c.result.as_ref().map(|r| r.outputs.iter().filter(|o| !matches!(o.value, Expr::Plot(_))).map(|o| text::latex(&o.value)).collect()).unwrap_or_default())
            .collect();
        let tex = self.notebook().to_latex(&results);
        // Con el nombre del cuaderno, como el PDF (antes proponía siempre «cuaderno.tex»).
        let stem = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "cuaderno".into());
        if let Some(p) = rfd::FileDialog::new().set_file_name(format!("{stem}.tex")).add_filter("LaTeX", &["tex"]).save_file() {
            match std::fs::write(&p, tex) {
                Ok(()) => self.status = format!("Exportado a {}", p.display()),
                Err(e) => self.status = format!("No se pudo exportar: {e}"),
            }
        }
    }

    /// Hace lo pendiente después de preguntar por los cambios sin guardar.
    fn do_pending(&mut self, p: Pending, ctx: &egui::Context) {
        match p {
            Pending::New => {
                self.load_notebook(Notebook::default(), None, false);
                self.status = "Cuaderno nuevo.".into();
            }
            Pending::Open => self.pick_and_open(),
            Pending::OpenFile(p) => self.open_path(&p),
            // En las autopruebas no se cierra la ventana aunque se pulse «Salir».
            Pending::Close if self.testing => self.status = "(autoprueba: no se sale)".into(),
            Pending::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Pending::Restart if self.testing => self.status = "(autoprueba: no se reinicia)".into(),
            Pending::Restart => {
                if self.remember {
                    self.prefs.save();
                }
                crate::update::relaunch(self.path.as_deref());
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Actualización
    // -----------------------------------------------------------------------

    /// Busca una versión nueva: a mano (Ayuda → Buscar actualizaciones) o sola al abrir.
    /// En las autopruebas no se sale a la red.
    pub fn check_updates(&mut self, ctx: &egui::Context, manual: bool) {
        self.update_manual = manual;
        if self.testing {
            if manual {
                self.status = "(autoprueba: no se buscan actualizaciones)".into();
            }
            return;
        }
        if manual {
            self.status = "Buscando actualizaciones…".into();
        }
        self.updater.check(ctx);
    }

    /// Al abrir, limpia lo de la actualización anterior y busca si hay otra; después, cuenta
    /// en la barra de estado cómo acabó la búsqueda que se pidió a mano.
    fn update_tick(&mut self, ctx: &egui::Context) {
        use crate::update::Status;
        if !self.update_started && self.frame >= 2 {
            self.update_started = true;
            if !self.testing && self.script.is_none() && self.shot.is_none() {
                crate::update::clean_up();
                if self.prefs.auto_update && crate::update::allowed() {
                    self.check_updates(ctx, false);
                }
            }
        }
        let now = self.updater.status();
        if now != self.update_last {
            if self.update_manual {
                match &now {
                    Status::UpToDate => self.status = format!("Integra está al día (versión {}).", crate::update::CURRENT),
                    Status::Failed(e) => self.status = format!("No se pudo actualizar: {e}. Las versiones están en {}", crate::update::RELEASES_PAGE),
                    Status::Ready { version, .. } => self.status = format!("Integra {version} está lista para instalarse."),
                    _ => {}
                }
            }
            self.update_last = now;
        }
    }

    /// El aviso de que hay una versión nueva ya bajada, o de que ya está puesta y falta
    /// reiniciar. No es una ventana: no estorba y se puede seguir trabajando.
    fn update_banner(&mut self, ctx: &egui::Context) {
        use crate::update::Status;
        let status = self.updater.status();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let show = match &status {
            Status::Ready { .. } => self.update_manual || now >= self.prefs.update_later_until,
            Status::Installed { .. } => true,
            _ => false,
        };
        if !show {
            return;
        }
        let pal = self.pal.clone();
        let mut choice = 0;
        egui::TopBottomPanel::top("actualizacion").frame(egui::Frame::default().fill(pal.note_bg).inner_margin(egui::Margin::symmetric(12, 6))).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                icons::inline(ui, Icon::Info, 15.0, pal.accent);
                match &status {
                    Status::Ready { version, notes, .. } => {
                        let text = format!("Hay una versión nueva de Integra: la {version} (tienes la {}).", crate::update::CURRENT);
                        let label = ui.label(RichText::new(text).color(pal.text));
                        if !notes.is_empty() {
                            label.on_hover_text(format!("Novedades:\n{notes}"));
                        }
                        let r = icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Check), "Actualizar", Tone::Primary, 24.0)
                            .on_hover_text("Ya está bajada y comprobada: la pone en el sitio de esta. Después se puede reiniciar Integra o seguir trabajando");
                        self.marks.push(("actualizar", r.rect));
                        if r.clicked() {
                            choice = 1;
                        }
                        let r = icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Clock), "Ahora no", Tone::Normal, 24.0).on_hover_text("Vuelve a avisar mañana");
                        self.marks.push(("actualizar:luego", r.rect));
                        if r.clicked() {
                            choice = 2;
                        }
                    }
                    Status::Installed { version } => {
                        ui.label(RichText::new(format!("Integra {version} ya está instalada: se usará la próxima vez que abras Integra.")).color(pal.text));
                        let r = icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Reset), "Reiniciar ahora", Tone::Primary, 24.0)
                            .on_hover_text("Cierra Integra y la abre otra vez con este cuaderno (si hay cambios sin guardar, pregunta antes)");
                        self.marks.push(("actualizar:reiniciar", r.rect));
                        if r.clicked() {
                            choice = 3;
                        }
                        if icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Close), "Más tarde", Tone::Normal, 24.0).clicked() {
                            choice = 4;
                        }
                    }
                    _ => {}
                }
            });
        });
        match choice {
            1 => self.install_update(),
            2 => {
                self.prefs.update_later_until = now + 24 * 3600;
                self.update_manual = false;
            }
            3 => self.request(Pending::Restart, ctx),
            4 => self.updater.set(Status::Idle),
            _ => {}
        }
    }

    /// Pone la versión bajada en el sitio de esta. En las autopruebas no se toca el
    /// ejecutable: solo se pasa al aviso de reiniciar.
    fn install_update(&mut self) {
        use crate::update::Status;
        let Status::Ready { version, file, .. } = self.updater.status() else { return };
        if self.testing {
            self.status = "(autoprueba: no se cambia el ejecutable)".into();
            self.updater.set(Status::Installed { version });
            return;
        }
        match crate::update::install(&file) {
            Ok(()) => {
                self.status = format!("Integra {version} instalada.");
                self.updater.set(Status::Installed { version });
            }
            Err(e) => {
                self.status = format!("No se pudo actualizar: {e}. Descárgala de {}", crate::update::RELEASES_PAGE);
                self.updater.set(Status::Failed(e));
            }
        }
    }

    pub fn request(&mut self, p: Pending, ctx: &egui::Context) {
        if self.dirty && self.script.as_ref().is_none_or(|s| s.asks_to_save()) {
            // Una sola ventana de diálogo cada vez.
            self.assistant = None;
            self.show_about = false;
            self.show_prefs = false;
            self.show_shortcuts = false;
            self.pdf_dialog = false;
            self.pending = Some(p);
        } else {
            self.do_pending(p, ctx);
        }
    }

    /// Asocia `.integra` con este ejecutable para el usuario actual (sin permisos de
    /// administrador): icono de cuaderno, doble clic para abrir, y «Abrir con → Integra»
    /// para los cuadernos de Maxima (`.wxmx`, `.wxm`).
    pub fn register_file_type() -> Result<(), String> {
        #[cfg(windows)]
        {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
            crate::setup::apply_reg(&crate::setup::file_type_ops(&exe))?;
            // Que el Explorador vuelva a leer los iconos.
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("ie4uinit.exe").arg("-show").creation_flags(0x0800_0000).status();
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Err("la asociación automática solo está disponible en Windows".to_string())
        }
    }

    /// Va a la celda i: la deja activa, con el cursor, y a la vista.
    pub fn show_cell(&mut self, i: usize) {
        let Some(c) = self.cells.get(i) else { return };
        self.active = i;
        self.focus = Some((c.id, None));
        self.scroll_to = Some(c.id);
    }

    /// Tema que se le ha pedido a la ventana (barra de título): modo y si es oscuro.
    pub fn window_theme(&self) -> Option<(ThemeMode, bool)> {
        self.window_theme
    }

    /// Actualiza lo que miran las autopruebas del estilo y de las fuentes.
    fn update_probe(&mut self, ctx: &egui::Context) {
        let v = ctx.style().visuals.clone();
        self.probe.visuals_dark = v.dark_mode;
        self.probe.panel = v.panel_fill;
        self.probe.window = v.window_fill;
        self.probe.field = v.extreme_bg_color;
        self.probe.text = v.text_color();
        self.probe.screen = ctx.screen_rect();
        if self.frame == 8 {
            let mut missing = String::new();
            ctx.fonts(|f| {
                for (family, glyphs) in [(egui::FontFamily::Proportional, UI_GLYPHS), (egui::FontFamily::Monospace, UI_GLYPHS), (crate::theme::math_family(), MATH_GLYPHS)] {
                    let font = FontId::new(14.0, family);
                    for c in glyphs.chars() {
                        if !f.has_glyph(&font, c) && !missing.contains(c) {
                            missing.push(c);
                        }
                    }
                }
            });
            self.probe.missing_glyphs = missing;
        }
    }

    /// Lleva la vista al principio del cuaderno (autopruebas).
    pub fn scroll_top(&mut self) {
        if let Some(c) = self.cells.first() {
            self.scroll_to = Some(c.id);
        }
    }

    pub fn mark(&mut self, name: &'static str, r: &egui::Response) {
        self.marks.push((name, r.rect));
    }

    // -----------------------------------------------------------------------
    // Interfaz
    // -----------------------------------------------------------------------

    /// Cambia el tema (claro, oscuro o como Windows); se recuerda para la próxima vez.
    pub fn set_theme(&mut self, mode: ThemeMode, ctx: &egui::Context) {
        self.prefs.theme = mode;
        self.sync_theme(ctx);
        self.status = format!("Tema: {}.", mode.name().to_lowercase());
    }

    /// Pone los colores que tocan y pide a Windows la barra de título a juego.
    fn sync_theme(&mut self, ctx: &egui::Context) {
        let system_dark = ctx.system_theme().map(|t| t == egui::Theme::Dark);
        let dark = self.prefs.theme.is_dark(system_dark);
        if dark != self.pal.dark {
            self.pal = Palette::of(dark);
            self.pal.apply(ctx);
        }
        // La barra de título (nombre y botones de cerrar) la pinta Windows: hay que pedirle
        // el tema aparte. Se repite al recuperar el foco porque Windows la devuelve a su
        // tema cuando cambia algún ajuste del sistema.
        let focused = ctx.input(|i| i.focused);
        let regained = focused && !self.was_focused;
        self.was_focused = focused;
        let want = (self.prefs.theme, dark);
        if self.window_theme != Some(want) || regained {
            let theme = match self.prefs.theme {
                ThemeMode::System => egui::SystemTheme::SystemDefault,
                _ if dark => egui::SystemTheme::Dark,
                _ => egui::SystemTheme::Light,
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(theme));
            self.window_theme = Some(want);
            self.window_theme_sent += 1;
        }
    }

    /// Guarda los ajustes en cuanto cambian (antes solo se guardaban al salir).
    fn save_prefs_if_changed(&mut self, ctx: &egui::Context) {
        if !self.remember {
            return;
        }
        let now = serde_json::to_string(&self.prefs).unwrap_or_default();
        if now == self.saved_prefs {
            self.prefs_changed_at = None;
            return;
        }
        // Un momento de espera: al arrastrar un deslizador cambian muchas veces seguidas.
        let since = *self.prefs_changed_at.get_or_insert_with(Instant::now);
        if since.elapsed() >= Duration::from_millis(400) {
            self.prefs.save();
            self.saved_prefs = now;
            self.prefs_changed_at = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(450));
        }
    }

    /// El logotipo como textura, a `points` puntos de lado (dibujado a su tamaño en píxeles).
    pub fn logo(&mut self, ctx: &egui::Context, points: f32) -> egui::load::SizedTexture {
        let n = ((points * ctx.pixels_per_point()).round() as usize).clamp(8, 512);
        let tex = self.logos.entry(n).or_insert_with(|| {
            let image = egui::ColorImage::from_rgba_unmultiplied([n, n], &crate::icon::icon_rgba(n));
            ctx.load_texture(format!("logo-{n}"), image, egui::TextureOptions::LINEAR)
        });
        egui::load::SizedTexture::new(tex.id(), vec2(points, points))
    }

    fn global_keys(&mut self, ctx: &egui::Context) {
        let ctrl = Modifiers::COMMAND;
        let shift_ctrl = Modifiers { command: true, ctrl: true, shift: true, ..Modifiers::NONE };
        // Deshacer y rehacer operaciones con celdas. Si se está escribiendo y lo último ha
        // sido texto, Ctrl+Z es del editor (deshace lo escrito).
        let dialog = self.assistant.is_some() || self.show_help || self.pending.is_some() || self.show_prefs || self.pdf_dialog;
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Comma)) {
            if self.show_prefs {
                self.show_prefs = false;
            } else {
                self.open_prefs();
            }
        }
        let typing = ctx.wants_keyboard_input() && self.typed_since;
        // En el modo gráficas no se ve el cuaderno: sus atajos de celdas no hacen nada (si no,
        // se cambiaría sin verlo).
        let graphs = self.graph_mode;
        if !dialog && !typing && !graphs {
            let (z, y, shift) = ctx.input(|i| (i.modifiers.command && i.key_pressed(Key::Z), i.modifiers.command && i.key_pressed(Key::Y), i.modifiers.shift));
            let redo = (y || (z && shift)) && self.can_redo();
            let undo = z && !shift && self.can_undo();
            if redo || undo {
                ctx.input_mut(|i| {
                    i.consume_key(shift_ctrl, Key::Z);
                    i.consume_key(ctrl, Key::Z);
                    i.consume_key(ctrl, Key::Y);
                });
                if redo {
                    self.redo_cells();
                } else {
                    self.undo_cells();
                }
            }
        }
        self.picked_keys(ctx, dialog);
        if ctx.input_mut(|i| i.consume_key(ctrl, Key::P)) {
            self.export_pdf();
        }
        if !dialog && ctx.input_mut(|i| i.consume_key(ctrl, Key::G)) {
            self.set_graph_mode(!self.graph_mode);
        }
        // Buscar y reemplazar (Ctrl+H se coge antes que los editores, que lo usan para borrar).
        let (find_key, replace_key, f3_back, f3) = ctx.input_mut(|i| (i.consume_key(ctrl, Key::F), i.consume_key(ctrl, Key::H), i.consume_key(Modifiers::SHIFT, Key::F3), i.consume_key(Modifiers::NONE, Key::F3)));
        if (find_key || replace_key) && !graphs {
            self.open_find(replace_key, ctx);
        }
        if (f3 || f3_back) && !graphs {
            if self.find.is_none() {
                self.open_find(false, ctx);
            } else {
                self.find_step(if f3_back { -1 } else { 1 });
            }
        }
        let (n, o, s, ss, r, f1) = ctx.input_mut(|i| {
            (
                i.consume_key(ctrl, Key::N),
                i.consume_key(ctrl, Key::O),
                i.consume_key(shift_ctrl, Key::S),
                i.consume_key(ctrl, Key::S),
                i.consume_key(ctrl, Key::R),
                i.consume_key(Modifiers::NONE, Key::F1),
            )
        });
        if n {
            self.request(Pending::New, ctx);
        }
        if o {
            self.request(Pending::Open, ctx);
        }
        if s {
            self.save_as();
        } else if ss {
            self.save();
        }
        if r {
            self.eval_all();
        }
        if f1 {
            self.show_help = !self.show_help;
        }
        if !graphs {
            // Tipo de celda: Ctrl+1…5
            let kinds = [(Key::Num1, CellKind::Math), (Key::Num2, CellKind::Text), (Key::Num3, CellKind::Title), (Key::Num4, CellKind::Section), (Key::Num5, CellKind::Subsection)];
            for (k, kind) in kinds {
                if ctx.input_mut(|i| i.consume_key(ctrl, k)) {
                    self.set_kind(self.active, kind);
                }
            }
            // Ctrl+Inicio / Ctrl+Fin: a la primera o a la última celda.
            let (home, end) = ctx.input_mut(|i| (i.consume_key(ctrl, Key::Home), i.consume_key(ctrl, Key::End)));
            if home || end {
                let hidden = self.hidden();
                let i = if home { 0 } else { (0..self.cells.len()).rev().find(|&k| !hidden[k]).unwrap_or(0) };
                let id = self.cells[i].id;
                self.active = i;
                self.focus = Some((id, if home { Some(0) } else { None }));
                self.scroll_to = Some(id);
            }
            // Mover celdas: Alt+↑ / Alt+↓
            let alt = Modifiers::ALT;
            if ctx.input_mut(|i| i.consume_key(alt, Key::ArrowUp)) {
                let a = self.active;
                self.apply(Act::Up(a), ctx);
            }
            if ctx.input_mut(|i| i.consume_key(alt, Key::ArrowDown)) {
                let a = self.active;
                self.apply(Act::Down(a), ctx);
            }
            // Plegar y desplegar secciones: Alt+← / Alt+→
            let (fold, unfold) = ctx.input_mut(|i| (i.consume_key(alt, Key::ArrowLeft), i.consume_key(alt, Key::ArrowRight)));
            if fold {
                self.fold_here();
            }
            if unfold {
                self.unfold_here();
            }
            // Nueva celda debajo: Alt+Intro
            if ctx.input_mut(|i| i.consume_key(alt, Key::Enter)) {
                let a = self.active;
                self.apply(Act::Insert(a, CellKind::Math), ctx);
            }
        }
        // Archivos soltados en la ventana (preguntando antes por lo que esté sin guardar)
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if let Some(p) = dropped.into_iter().next() {
            self.request(Pending::OpenFile(p), ctx);
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Sin logotipo aquí: ya está en la barra de título de Windows, justo encima.
        let pal = self.pal.clone();
        // Una opción: devuelve si se ha pulsado (y cierra el menú).
        let item = |ui: &mut egui::Ui, lead: Lead, text: &str, shortcut: &str, tip: &str| -> bool {
            let r = icons::menu_item(ui, &pal, lead, text, shortcut);
            let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
            if r.clicked() {
                ui.close_menu();
            }
            r.clicked()
        };
        // Lo mismo, desactivada si no se puede usar ahora (con el porqué al pasar el ratón).
        let item_if = |ui: &mut egui::Ui, can: bool, lead: Lead, text: &str, shortcut: &str, why_not: &str| -> bool {
            let r = ui.add_enabled_ui(can, |ui| icons::menu_item(ui, &pal, lead, text, shortcut)).inner;
            let r = if why_not.is_empty() { r } else { r.on_disabled_hover_text(why_not) };
            if r.clicked() {
                ui.close_menu();
            }
            r.clicked()
        };
        // Opción que se marca y se desmarca.
        let check = |ui: &mut egui::Ui, on: bool, text: &str, shortcut: &str, tip: &str| -> bool {
            let r = icons::menu_check(ui, &pal, on, text, shortcut);
            let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
            if r.clicked() {
                ui.close_menu();
            }
            r.clicked()
        };
        let has_result = self.defs.results > 0;
        let no_result = "Actúa sobre el último resultado: calcula algo antes";
        egui::menu::bar(ui, |ui| {
            let r = ui.menu_button("Archivo", |ui| {
                icons::menu_style(ui);
                if item(ui, Lead::Icon(Icon::New), "Nuevo", "Ctrl+N", "") {
                    self.request(Pending::New, ctx);
                }
                if item(ui, Lead::Icon(Icon::Folder), "Abrir…", "Ctrl+O", "Cuadernos de Integra y de Maxima (.wxmx, .wxm, .mac)") {
                    self.request(Pending::Open, ctx);
                }
                let r = ui.menu_button(icons::submenu_text(&pal, "Recientes"), |ui| {
                    icons::menu_style(ui);
                    self.recent_menu(ui, ctx)
                });
                icons::submenu_icon(ui, &pal, &r.response, Icon::Clock);
                self.mark("menu:recientes", &r.response);
                ui.separator();
                if item(ui, Lead::Icon(Icon::Save), "Guardar", "Ctrl+S", "") {
                    self.save();
                }
                if item(ui, Lead::Icon(Icon::SaveAs), "Guardar como…", "Ctrl+Mayús+S", "También como cuaderno de Maxima (.wxmx o .wxm)") {
                    self.save_as();
                }
                if check(ui, self.prefs.autosave, "Guardar automáticamente", "", "Cada poco (en Preferencias se elige cada cuánto), si hay cambios, en su archivo .integra. Siempre se guarda además una copia de recuperación por si Integra o el ordenador se cierran de golpe.") {
                    self.prefs.autosave = !self.prefs.autosave;
                }
                ui.separator();
                if item(ui, Lead::Icon(Icon::Pdf), "Exportar a PDF…", "Ctrl+P", "Todo el cuaderno: textos, cálculos, fórmulas y gráficas en vectorial (A4 o A3, vertical o apaisado, con índice…)") {
                    self.export_pdf();
                }
                if item(ui, Lead::Icon(Icon::Tex), "Exportar a LaTeX…", "", "Un archivo .tex con los títulos, el texto, cada cálculo y su resultado") {
                    self.export_latex();
                }
                ui.separator();
                let r = icons::menu_item(ui, &pal, Lead::Icon(Icon::Settings), "Preferencias…", "Ctrl+,");
                self.mark("menu:preferencias", &r);
                if r.clicked() {
                    ui.close_menu();
                    self.open_prefs();
                }
                if item(ui, Lead::Icon(Icon::Link), "Asociar los .integra con Integra", "", "Doble clic en un .integra lo abre con Integra, con su icono; y «Abrir con» ofrece Integra para los .wxmx y .wxm") {
                    // En las autopruebas no se toca el registro de Windows.
                    if native_dialogs(self) {
                        self.status = match App::register_file_type() {
                            Ok(()) => "Listo: los archivos .integra se abren con Integra (doble clic).".into(),
                            Err(e) => format!("No se pudo asociar la extensión: {e}"),
                        };
                    }
                }
                ui.separator();
                if item(ui, Lead::Icon(Icon::Exit), "Salir", "Alt+F4", "") {
                    self.request(Pending::Close, ctx);
                }
            });
            self.mark("menu:archivo", &r.response);
            ui.menu_button("Editar", |ui| {
                icons::menu_style(ui);
                let undo = match self.undo_name() {
                    Some(w) => format!("Deshacer: {w}"),
                    None => "Deshacer".into(),
                };
                if item_if(ui, self.can_undo(), Lead::Icon(Icon::Undo), &undo, "Ctrl+Z", "No hay ninguna operación con celdas que deshacer") {
                    self.undo_cells();
                }
                let redo = match self.redo_name() {
                    Some(w) => format!("Rehacer: {w}"),
                    None => "Rehacer".into(),
                };
                if item_if(ui, self.can_redo(), Lead::Icon(Icon::Redo), &redo, "Ctrl+Y", "No hay nada que rehacer") {
                    self.redo_cells();
                }
                ui.separator();
                if item_if(ui, !self.graph_mode, Lead::Icon(Icon::Search), "Buscar…", "Ctrl+F", "Se busca en el cuaderno: sal antes del modo gráficas") {
                    self.open_find(false, ctx);
                }
                if item_if(ui, !self.graph_mode, Lead::Icon(Icon::Replace), "Reemplazar…", "Ctrl+H", "Se reemplaza en el cuaderno: sal antes del modo gráficas") {
                    self.open_find(true, ctx);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Deshace borrar, mover, duplicar o añadir celdas,\ncambiar su tipo y reemplazar. Mientras escribes en\nuna celda, Ctrl+Z deshace lo escrito.").size(11.5).color(pal.label));
                });
            });
            ui.menu_button("Celda", |ui| {
                icons::menu_style(ui);
                let a = self.active;
                if item(ui, Lead::Icon(Icon::Play), "Calcular", "Mayús+Intro", "Calcula la celda en la que estás y pasa a la siguiente (Ctrl+Intro: se queda en ella)") {
                    self.apply(Act::Eval(a, true), ctx);
                }
                if item(ui, Lead::Icon(Icon::PlayAll), "Calcular todo", "Ctrl+R", "Todo el cuaderno, desde el principio") {
                    self.eval_all();
                }
                if item_if(ui, self.busy(), Lead::Icon(Icon::Stop), "Parar el cálculo", "", "No hay ningún cálculo en marcha") {
                    self.stop_job();
                }
                ui.separator();
                if item(ui, Lead::Icon(Icon::Plus), "Nueva celda debajo", "Alt+Intro", "") {
                    self.apply(Act::Insert(a, CellKind::Math), ctx);
                }
                if item(ui, Lead::Icon(Icon::Copy), "Duplicar", "", "") {
                    self.apply(Act::Duplicate(a), ctx);
                }
                if item_if(ui, a > 0, Lead::Icon(Icon::Up), "Subir", "Alt+↑", "Ya es la primera") {
                    self.apply(Act::Up(a), ctx);
                }
                if item_if(ui, a + 1 < self.cells.len(), Lead::Icon(Icon::Down), "Bajar", "Alt+↓", "Ya es la última") {
                    self.apply(Act::Down(a), ctx);
                }
                if item(ui, Lead::Icon(Icon::Trash), "Borrar", "", "Se recupera con Ctrl+Z") {
                    self.apply(Act::Delete(a), ctx);
                }
                ui.separator();
                if item(ui, Lead::Icon(Icon::Fold), "Plegar la sección", "Alt+←", "Oculta lo que hay debajo del título hasta el siguiente de su nivel (también con el triángulo de su izquierda)") {
                    self.fold_here();
                }
                if item_if(ui, self.cells.get(a).is_some_and(|c| c.folded), Lead::Icon(Icon::Unfold), "Desplegar", "Alt+→", "La celda en la que estás no es un título plegado") {
                    self.unfold_here();
                }
                ui.separator();
                icons::menu_caption(ui, &pal, "Convertir en");
                let now = self.cells.get(a).map(|c| c.kind);
                for (k, (kind, lead)) in [
                    (CellKind::Math, Lead::Glyph("ƒ")),
                    (CellKind::Text, Lead::Icon(Icon::Text)),
                    (CellKind::Title, Lead::Glyph("H1")),
                    (CellKind::Section, Lead::Glyph("H2")),
                    (CellKind::Subsection, Lead::Glyph("H3")),
                ]
                .into_iter()
                .enumerate()
                {
                    if item_if(ui, now != Some(kind), lead, kind.name(), &format!("Ctrl+{}", k + 1), "La celda ya es de este tipo") {
                        self.set_kind(a, kind);
                    }
                }
            });
            ui.menu_button("Cálculo", |ui| {
                icons::menu_style(ui);
                for k in [assist::Kind::Diff, assist::Kind::Integrate, assist::Kind::Limit, assist::Kind::Taylor, assist::Kind::Sum, assist::Kind::Laplace] {
                    if item(ui, k.lead(), k.title(), "", "") {
                        self.open_assistant(k);
                    }
                }
            });
            ui.menu_button("Álgebra", |ui| {
                icons::menu_style(ui);
                for (lead, label, cmd) in [
                    (Lead::Icon(Icon::Wand), "Simplificar el resultado", "simplify(%)"),
                    (Lead::Icon(Icon::Expand), "Desarrollar", "expand(%)"),
                    (Lead::Icon(Icon::Compress), "Factorizar", "factor(%)"),
                    (Lead::Glyph("a/b"), "Común denominador", "together(%)"),
                    (Lead::Glyph("0,5"), "Decimal", "float(%)"),
                ] {
                    if item_if(ui, has_result, lead, label, "", no_result) {
                        self.run_command(cmd);
                    }
                }
                ui.separator();
                for k in [assist::Kind::Subst, assist::Kind::PartFrac] {
                    if item(ui, k.lead(), k.title(), "", "") {
                        self.open_assistant(k);
                    }
                }
            });
            ui.menu_button("Ecuaciones", |ui| {
                icons::menu_style(ui);
                for k in [assist::Kind::Solve, assist::Kind::System, assist::Kind::Ode, assist::Kind::FindRoot] {
                    if item(ui, k.lead(), k.title(), "", "") {
                        self.open_assistant(k);
                    }
                }
            });
            ui.menu_button("Numérico", |ui| {
                icons::menu_style(ui);
                for (lead, label, cmd, tip, needs) in [
                    (Lead::Glyph("0,5"), "Decimal del resultado", "float(%)", "float(%)", true),
                    (Lead::Glyph("π"), "Decimal con muchas cifras", "bfloat(%)", "bfloat(%): tantas cifras como diga fpprec", true),
                    (Lead::Glyph("50"), "Usar 50 cifras en bfloat", "fpprec: 50$", "fpprec: 50", false),
                    (Lead::Glyph("100"), "Usar 100 cifras en bfloat", "fpprec: 100$", "fpprec: 100", false),
                ] {
                    let r = ui.add_enabled_ui(has_result || !needs, |ui| icons::menu_item(ui, &pal, lead, label, "")).inner.on_hover_text(tip).on_disabled_hover_text(no_result);
                    if r.clicked() {
                        ui.close_menu();
                        self.run_command(cmd);
                    }
                }
                ui.separator();
                let k = assist::Kind::FindRoot;
                if item(ui, k.lead(), k.title(), "", "") {
                    self.open_assistant(k);
                }
            });
            ui.menu_button("Matrices", |ui| {
                icons::menu_style(ui);
                let k = assist::Kind::Matrix;
                if item(ui, k.lead(), k.title(), "", "") {
                    self.open_assistant(k);
                }
                ui.separator();
                for (lead, label, cmd) in [
                    (Lead::Glyph("|A|"), "Determinante del resultado", "determinant(%)"),
                    (Lead::Glyph("A⁻¹"), "Inversa", "invert(%)"),
                    (Lead::Glyph("Aᵀ"), "Traspuesta", "transpose(%)"),
                    (Lead::Glyph("rg"), "Rango", "rank(%)"),
                    (Lead::Glyph("λ"), "Autovalores", "eigenvalues(%)"),
                    (Lead::Glyph("eᴬ"), "Exponencial (expm)", "expm(%)"),
                    (Lead::Glyph("LU"), "Factorización LU", "lu(%)"),
                    (Lead::Glyph("QR"), "Factorización QR", "qr(%)"),
                    (Lead::Glyph("ker"), "Núcleo (nullspace)", "nullspace(%)"),
                    (Lead::Icon(Icon::Stairs), "Escalonada", "echelon(%)"),
                ] {
                    if item_if(ui, has_result, lead, label, "", no_result) {
                        self.run_command(cmd);
                    }
                }
            });
            ui.menu_button("Gráficas", |ui| {
                icons::menu_style(ui);
                for k in [assist::Kind::Plot, assist::Kind::Parametric, assist::Kind::Implicit, assist::Kind::Points, assist::Kind::PlotDf, assist::Kind::Surface, assist::Kind::Parametric3D] {
                    if item(ui, k.lead(), k.title(), "", "") {
                        self.open_assistant(k);
                    }
                }
                ui.separator();
                if check(ui, self.graph_mode, "Modo gráficas", "Ctrl+G", "Una calculadora gráfica: escribe funciones, ecuaciones y puntos, con deslizadores para los parámetros") {
                    self.set_graph_mode(!self.graph_mode);
                }
            });
            ui.menu_button("Ver", |ui| {
                icons::menu_style(ui);
                if check(ui, self.prefs.show_palette, "Paleta de símbolos y órdenes", "", "") {
                    self.prefs.show_palette = !self.prefs.show_palette;
                }
                if check(ui, self.prefs.show_side, "Índice y variables", "", "") {
                    self.prefs.show_side = !self.prefs.show_side;
                }
                if check(ui, self.graph_mode, "Modo gráficas", "Ctrl+G", "Una calculadora gráfica: escribe funciones, ecuaciones y puntos, con deslizadores para los parámetros") {
                    self.set_graph_mode(!self.graph_mode);
                }
                ui.separator();
                if item(ui, Lead::Icon(Icon::Fold), "Plegar todas las secciones", "", "Deja a la vista los títulos y las secciones; el triángulo de cada una enseña lo que tiene debajo") {
                    self.fold_all(true);
                }
                if item(ui, Lead::Icon(Icon::Unfold), "Desplegar todo", "", "") {
                    self.fold_all(false);
                }
                ui.separator();
                if item(ui, Lead::Icon(Icon::ZoomIn), "Más grande", "Ctrl +", "Agranda toda la interfaz") {
                    egui::gui_zoom::zoom_in(ctx);
                }
                if item(ui, Lead::Icon(Icon::ZoomOut), "Más pequeño", "Ctrl −", "") {
                    egui::gui_zoom::zoom_out(ctx);
                }
                if item_if(ui, (ctx.zoom_factor() - 1.0).abs() > 0.01, Lead::Icon(Icon::Reset), "Tamaño normal", "Ctrl+0", "Ya está al tamaño normal") {
                    ctx.set_zoom_factor(1.0);
                }
                ui.separator();
                icons::menu_caption(ui, &pal, "Tema");
                for mode in ThemeMode::ALL {
                    let tip = match mode {
                        ThemeMode::Light => "Fondo claro",
                        ThemeMode::Dark => "Fondo oscuro, también la barra de título de la ventana",
                        ThemeMode::System => "El que tenga Windows (Configuración → Personalización → Colores); cambia solo si lo cambias allí",
                    };
                    if check(ui, self.prefs.theme == mode, mode.name(), "", tip) {
                        self.set_theme(mode, ctx);
                    }
                }
                ui.separator();
                if item(ui, Lead::Icon(Icon::Settings), "Preferencias…", "Ctrl+,", "Tamaños de letra, notación española, guardar, tiempo máximo de un cálculo…") {
                    self.open_prefs();
                }
            });
            ui.menu_button("Ayuda", |ui| {
                icons::menu_style(ui);
                if item(ui, Lead::Icon(Icon::Book), "Referencia de funciones", "F1", "Todas las funciones, con un ejemplo que se prueba con un clic") {
                    self.show_help = true;
                }
                if item(ui, Lead::Icon(Icon::Help), "Atajos de teclado", "", "Lo que se puede hacer sin soltar el teclado") {
                    self.open_shortcuts();
                }
                ui.separator();
                if item(ui, Lead::Icon(Icon::Reset), "Buscar actualizaciones", "", "Mira si hay una versión nueva de Integra; si la hay, la baja y avisa") {
                    self.check_updates(ctx, true);
                }
                // La copia suelta (portable) se puede instalar: abre la ventana del instalador.
                let installed = std::env::current_exe().is_ok_and(|e| crate::setup::is_installed_exe(&e));
                if !installed && item(ui, Lead::Icon(Icon::Home), "Instalar en este equipo…", "", "Menú Inicio, escritorio, abrir los .integra con doble clic y desinstalar desde Configuración") {
                    if self.testing {
                        self.status = "(autoprueba: no se abre el instalador)".into();
                    } else if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe).arg("--instalar").spawn();
                    }
                }
                if item(ui, Lead::Icon(Icon::Info), "Acerca de Integra", "", "") {
                    self.assistant = None;
                    self.show_about = true;
                    self.show_prefs = false;
                    self.pdf_dialog = false;
                    self.show_shortcuts = false;
                }
            });
            // Cuaderno o modo gráficas, a la derecha de los menús (se colocan de derecha a izquierda).
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (g, c) = icons::segmented(ui, &pal, |ui| {
                    let g = icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Chart), "Gráficas", Tone::Segment(self.graph_mode), 24.0).on_hover_text("Modo gráficas: una calculadora gráfica con deslizadores (Ctrl+G)");
                    let c = icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Notebook), "Cuaderno", Tone::Segment(!self.graph_mode), 24.0).on_hover_text("El cuaderno (Ctrl+G cambia de uno a otro)");
                    (g, c)
                });
                self.mark("modo:graficas", &g);
                if g.clicked() && !self.graph_mode {
                    self.set_graph_mode(true);
                }
                self.mark("modo:cuaderno", &c);
                if c.clicked() && self.graph_mode {
                    self.set_graph_mode(false);
                }
            });
        });
    }

    pub fn open_assistant(&mut self, k: assist::Kind) {
        // Con la pregunta de «¿Guardar los cambios?» delante no se abre otra ventana.
        if self.pending.is_some() {
            return;
        }
        self.show_about = false;
        self.show_prefs = false;
        self.show_shortcuts = false;
        self.pdf_dialog = false;
        self.assistant = Some(Assistant::new(k, self.defs.last.as_deref()));
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = self.pal.clone();
        // Con sitio de sobra, los asistentes llevan su nombre; si no, solo el signo.
        let wide = ui.available_width() >= 1300.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            let a = self.active;
            let graphs = self.graph_mode;
            let quiet = |ui: &mut egui::Ui, icon: Icon, on: bool, tip: &str| icons::tool_button(ui, &pal, Lead::Icon(icon), "", Tone::Quiet(on)).on_hover_text(tip);
            let normal = |ui: &mut egui::Ui, lead: Lead, text: &str, tip: &str| icons::tool_button(ui, &pal, lead, text, Tone::Flat).on_hover_text(tip);
            // Raya fina entre grupos de botones.
            let sep = |ui: &mut egui::Ui| {
                let (r, _) = ui.allocate_exact_size(vec2(9.0, 28.0), egui::Sense::hover());
                ui.painter().line_segment([egui::pos2(r.center().x, r.top() + 6.0), egui::pos2(r.center().x, r.bottom() - 6.0)], Stroke::new(1.0_f32, pal.cell_border));
            };
            // Paleta (solo en el cuaderno) y archivo
            if !graphs {
                let shown = self.prefs.show_palette;
                let r = quiet(ui, Icon::PanelLeft, shown, if shown { "Ocultar la paleta de símbolos y órdenes" } else { "Mostrar la paleta de símbolos y órdenes" });
                self.mark("barra:paleta", &r);
                if r.clicked() {
                    self.prefs.show_palette = !shown;
                }
            }
            if quiet(ui, Icon::New, false, "Cuaderno nuevo (Ctrl+N)").clicked() {
                self.request(Pending::New, ctx);
            }
            if quiet(ui, Icon::Folder, false, "Abrir un cuaderno de Integra o de Maxima (Ctrl+O)").clicked() {
                self.request(Pending::Open, ctx);
            }
            let save_tip = if self.dirty { "Guardar (Ctrl+S): hay cambios sin guardar" } else { "Guardar (Ctrl+S)" };
            let r = quiet(ui, Icon::Save, false, save_tip);
            if self.dirty {
                // Un punto en la esquina: hay cambios sin guardar.
                ui.painter().circle_filled(r.rect.right_top() + vec2(-6.0, 6.0), 3.0, pal.accent);
            }
            if r.clicked() {
                self.save();
            }
            sep(ui);
            if graphs {
                self.graph_tools(ui, &pal, ctx);
            } else {
                // Deshacer y rehacer (operaciones con celdas)
                let tip = match self.undo_name() {
                    Some(w) => format!("Deshacer: {w} (Ctrl+Z)"),
                    None => "Deshacer (Ctrl+Z)".into(),
                };
                let r = ui.add_enabled_ui(self.can_undo(), |ui| quiet(ui, Icon::Undo, false, &tip).on_disabled_hover_text("No hay nada que deshacer")).inner;
                self.mark("barra:deshacer", &r);
                if r.clicked() {
                    self.undo_cells();
                }
                let tip = match self.redo_name() {
                    Some(w) => format!("Rehacer: {w} (Ctrl+Y)"),
                    None => "Rehacer (Ctrl+Y)".into(),
                };
                let r = ui.add_enabled_ui(self.can_redo(), |ui| quiet(ui, Icon::Redo, false, &tip).on_disabled_hover_text("No hay nada que rehacer")).inner;
                self.mark("barra:rehacer", &r);
                if r.clicked() {
                    self.redo_cells();
                }
                sep(ui);
                // Celdas nuevas
                let r = normal(ui, Lead::Icon(Icon::Plus), "Cálculo", "Nueva celda de cálculo debajo (Alt+Intro)");
                self.mark("barra:calculo", &r);
                if r.clicked() {
                    self.apply(Act::Insert(a, CellKind::Math), ctx);
                }
                let r = normal(ui, Lead::Icon(Icon::Text), "Texto", "Nueva celda de texto debajo: explicaciones, conclusiones…");
                self.mark("barra:texto", &r);
                if r.clicked() {
                    self.apply(Act::Insert(a, CellKind::Text), ctx);
                }
                let r = normal(ui, Lead::Icon(Icon::Heading), "Título", "Nueva sección debajo (sale en el índice)");
                self.mark("barra:titulo", &r);
                if r.clicked() {
                    self.apply(Act::Insert(a, CellKind::Section), ctx);
                }
                sep(ui);
                // Calcular (y, mientras se calcula, parar)
                let r = icons::tool_button(ui, &pal, Lead::Icon(Icon::Play), "Calcular", Tone::Primary).on_hover_text("Calcula la celda activa y pasa a la siguiente (Mayús+Intro)");
                self.mark("barra:calcular", &r);
                if r.clicked() {
                    self.apply(Act::Eval(a, true), ctx);
                }
                if self.busy() {
                    if normal(ui, Lead::Icon(Icon::Stop), "Parar", "Detiene el cálculo en marcha (y lo que esté en cola)").clicked() {
                        self.stop_job();
                    }
                } else {
                    let r = normal(ui, Lead::Icon(Icon::PlayAll), "Todo", "Calcula todo el cuaderno desde el principio (Ctrl+R)");
                    self.mark("barra:todo", &r);
                    if r.clicked() {
                        self.eval_all();
                    }
                }
                sep(ui);
                // Asistentes
                for (label, k, tip, mark) in [
                    ("Derivar", assist::Kind::Diff, "Derivada", "barra:derivar"),
                    ("Integrar", assist::Kind::Integrate, "Primitiva o integral definida", "barra:integrar"),
                    ("Límite", assist::Kind::Limit, "Límite", "barra:limite"),
                    ("Resolver", assist::Kind::Solve, "Resolver una ecuación", "barra:resolver"),
                    ("Matriz", assist::Kind::Matrix, "Escribir una matriz", "barra:matriz"),
                    ("Gráfica", assist::Kind::Plot, "Dibujar funciones", "barra:grafica"),
                ] {
                    // Solo el signo (∂, ∫, lím, x =…): el nombre sale al pasar el ratón. Con los
                    // seis nombres la barra no cabía en una fila.
                    let name = if wide && k != assist::Kind::Limit { label } else { "" };
                    let r = normal(ui, k.lead(), name, &format!("{label} ({}): pide los datos y enseña la fórmula antes de calcular", tip.to_lowercase()));
                    self.mark(mark, &r);
                    if r.clicked() {
                        self.open_assistant(k);
                    }
                }
            }
            sep(ui);
            // Vista y ayuda
            let (icon, next) = match self.prefs.theme {
                ThemeMode::Light => (Icon::Sun, ThemeMode::Dark),
                ThemeMode::Dark => (Icon::Moon, ThemeMode::System),
                ThemeMode::System => (Icon::Auto, ThemeMode::Light),
            };
            let r = quiet(ui, icon, false, &format!("Tema: {}. Pulsa para pasar a «{}»", self.prefs.theme.name().to_lowercase(), next.name().to_lowercase()));
            self.mark("barra:tema", &r);
            if r.clicked() {
                self.set_theme(next, ctx);
            }
            if !graphs {
                let side = self.prefs.show_side;
                let r = quiet(ui, Icon::PanelRight, side, if side { "Ocultar el índice y las variables" } else { "Mostrar el índice y las variables" });
                self.mark("barra:indice", &r);
                if r.clicked() {
                    self.prefs.show_side = !side;
                }
                let r = quiet(ui, Icon::Search, self.find.is_some(), "Buscar y reemplazar en el cuaderno (Ctrl+F)");
                self.mark("barra:buscar", &r);
                if r.clicked() {
                    if self.find.is_some() {
                        self.close_find(false);
                    } else {
                        self.open_find(false, ctx);
                    }
                }
            }
            let r = quiet(ui, Icon::Settings, self.show_prefs, "Preferencias: tamaños de letra, guardar, tiempo máximo de un cálculo… (Ctrl+,)");
            self.mark("barra:preferencias", &r);
            if r.clicked() {
                if self.show_prefs {
                    self.show_prefs = false;
                } else {
                    self.open_prefs();
                }
            }
            let r = quiet(ui, Icon::Help, self.show_help, "Referencia de funciones (F1)");
            self.mark("barra:ayuda", &r);
            if r.clicked() {
                self.show_help = !self.show_help;
            }
        });
    }

    /// Los botones del modo gráficas en la barra: la vista, los puntos notables y llevarse la
    /// gráfica (al cuaderno o a una imagen).
    fn graph_tools(&mut self, ui: &mut egui::Ui, pal: &Palette, ctx: &egui::Context) {
        let normal = |ui: &mut egui::Ui, lead: Lead, text: &str, tip: &str| icons::tool_button(ui, pal, lead, text, Tone::Flat).on_hover_text(tip);
        let r = normal(ui, Lead::Icon(Icon::Fit), "Encuadrar", "Ajusta la vista a lo que se dibuja");
        self.mark("graficas:encuadrar", &r);
        if r.clicked() {
            self.graphs.fit();
            self.dirty = true;
        }
        let r = icons::tool_button(ui, pal, Lead::Glyph("1:1"), "", if self.graphs.equal { Tone::Quiet(true) } else { Tone::Flat }).on_hover_text("Misma escala en los dos ejes (los círculos, redondos)");
        if r.clicked() {
            self.graphs.equal = true;
            self.dirty = true;
        }
        if normal(ui, Lead::Icon(Icon::Home), "Inicio", "La vista de partida: x de −10 a 10 (también doble clic en el lienzo)").clicked() {
            self.graphs.reset_view();
            self.dirty = true;
        }
        let on = self.graphs.notable;
        let r = icons::tool_button(ui, pal, Lead::Icon(Icon::Target), "Puntos notables", Tone::Quiet(on)).on_hover_text(if on {
            "Se marcan las raíces, los máximos y mínimos y los cortes; pasa el ratón por uno para ver sus coordenadas. Pulsa para ocultarlos"
        } else {
            "Marcar las raíces, los máximos y mínimos y los cortes entre curvas"
        });
        if r.clicked() {
            self.graphs.notable = !on;
        }
        let (r, _) = ui.allocate_exact_size(vec2(9.0, 28.0), egui::Sense::hover());
        ui.painter().line_segment([egui::pos2(r.center().x, r.top() + 6.0), egui::pos2(r.center().x, r.bottom() - 6.0)], Stroke::new(1.0_f32, pal.cell_border));
        let has = !self.graphs.lines.is_empty();
        let r = ui
            .add_enabled_ui(has, |ui| normal(ui, Lead::Icon(Icon::ToNotebook), "Al cuaderno", "Una celda nueva con esta gráfica (los parámetros, con su valor de ahora)").on_disabled_hover_text("Escribe antes algo que dibujar"))
            .inner;
        self.mark("graficas:cuaderno", &r);
        if r.clicked() {
            self.graphs_to_notebook();
        }
        let r = ui.add_enabled_ui(has, |ui| normal(ui, Lead::Icon(Icon::Image), "Imagen", "Guardar lo que se ve como imagen PNG").on_disabled_hover_text("Escribe antes algo que dibujar")).inner;
        if r.clicked() {
            let rect = self.graphs.canvas;
            self.apply(Act::SavePlot(rect), ctx);
        }
    }

    fn palette_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                icons::header(ui, &pal, Lead::Glyph("π"), "Paleta");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = icons::mini_button(ui, &pal, Icon::Close, false).on_hover_text("Ocultar la paleta (vuelve con el primer botón de la barra o en Ver)");
                    self.marks.push(("paleta:cerrar", r.rect));
                    if r.clicked() {
                        self.prefs.show_palette = false;
                    }
                });
            });
            ui.label(RichText::new("Pulsa un botón y se escribe donde está el cursor.").size(11.5).color(pal.label));
            ui.add_space(4.0);
            // Cada grupo: nombre, ancho mínimo de sus botones y (lo que se ve, lo que se escribe
            // con «|» donde queda el cursor, qué es).
            type Group<'a> = (&'a str, f32, &'a [(&'a str, &'a str, &'a str)]);
            let groups: [Group; 8] = [
                (
                    "Básico",
                    40.0,
                    &[
                        ("x^2", "^2", "Al cuadrado"),
                        ("x^n", "^|", "Potencia"),
                        ("√", "sqrt(|)", "Raíz cuadrada"),
                        ("^n√", "(|)^(1/n)", "Raíz n-ésima"),
                        ("a/b", "(|)/()", "Fracción"),
                        ("|x|", "abs(|)", "Valor absoluto"),
                        ("π", "pi", "Pi"),
                        ("e", "e", "Número e"),
                        ("i", "i", "Unidad imaginaria"),
                        ("∞", "inf", "Infinito"),
                        ("n!", "!", "Factorial"),
                        ("=", " = ", "Igual (ecuaciones)"),
                    ],
                ),
                (
                    "Cálculo",
                    54.0,
                    &[
                        ("d/dx", "diff(|, x)", "Derivada"),
                        ("d^2/dx^2", "diff(|, x, 2)", "Derivada segunda"),
                        ("∫", "integrate(|, x)", "Primitiva"),
                        ("∫_a^b", "integrate(|, x, a, b)", "Integral definida"),
                        ("lím", "limit(|, x, 0)", "Límite"),
                        ("Σ", "sum(|, k, 1, n)", "Sumatorio"),
                        ("Taylor", "taylor(|, x, 0, 5)", "Polinomio de Taylor"),
                        ("EDO", "ode2('diff(y, x) + | = 0, y, x)", "Ecuación diferencial"),
                        ("ℒ", "laplace(|, t, s)", "Transformada de Laplace"),
                        ("ℒ^{−1}", "ilt(|, s, t)", "Laplace inversa"),
                        ("∇", "grad(|, [x, y, z])", "Gradiente"),
                        ("pasos", "pasos(|)", "Resolución paso a paso"),
                    ],
                ),
                (
                    "Álgebra",
                    76.0,
                    &[
                        ("resolver", "solve(|, x)", "Resolver ecuación"),
                        ("factorizar", "factor(|)", "Factorizar"),
                        ("desarrollar", "expand(|)", "Desarrollar"),
                        ("simplificar", "simplify(|)", "Simplificar"),
                        ("sustituir", "subst(x = |, )", "Sustituir"),
                        ("decimal", "float(|)", "Valor decimal"),
                    ],
                ),
                (
                    "Funciones",
                    54.0,
                    &[
                        ("sin", "sin(|)", "Seno"),
                        ("cos", "cos(|)", "Coseno"),
                        ("tan", "tan(|)", "Tangente"),
                        ("ln", "log(|)", "Logaritmo neperiano"),
                        ("e^x", "exp(|)", "Exponencial"),
                        ("arctan", "atan(|)", "Arcotangente"),
                    ],
                ),
                (
                    "Matrices",
                    54.0,
                    &[
                        ("matriz", "matrix([|, ], [, ])", "Matriz 2×2"),
                        ("det", "determinant(|)", "Determinante"),
                        ("A^{−1}", "invert(|)", "Inversa"),
                        ("A^T", "transpose(|)", "Traspuesta"),
                        ("λ", "eigenvalues(|)", "Autovalores"),
                        ("e^A", "expm(|)", "Exponencial matricial"),
                        ("LU", "lu(|)", "Factorización LU"),
                        ("QR", "qr(|)", "Factorización QR"),
                    ],
                ),
                (
                    "3D y campos",
                    76.0,
                    &[
                        ("superficie", "plot3d(|, [x, -3, 3], [y, -3, 3])", "Superficie z = f(x, y)"),
                        ("curva 3D", "parametric3d(cos(t), sin(t), |, t, 0, 6*pi)", "Curva paramétrica 3D"),
                        ("campo", "plotdf(|, [x, -4, 4], [y, -4, 4])", "Campo de direcciones"),
                        ("nivel", "contour_plot(|, [x, -3, 3], [y, -3, 3])", "Curvas de nivel"),
                        ("Fourier", "fourier(|, x, pi, 5)", "Serie de Fourier"),
                        ("RK4", "rk(|, y, 1, [x, 0, 2, 0.05])", "Runge-Kutta 4"),
                        ("ajuste", "polyfit(|, 2, x)", "Ajuste por mínimos cuadrados"),
                        ("f(z)", "plano_complejo(|, z, -3, 3, -3, 3)", "Función compleja en colores"),
                        ("calor", "densidad(|, [x, -3, 3], [y, -3, 3], \"fuego\")", "Mapa de calor de f(x, y)"),
                        ("implícita", "implicita3d(| = 0, [x, -2, 2], [y, -2, 2], [z, -2, 2])", "Superficie dada por una ecuación en x, y, z"),
                        ("juntar", "superponer(|, )", "Varias gráficas en la misma figura"),
                        ("estilo", "estilo(|, \"naranja\", 3)", "Color, grosor o escala de una gráfica"),
                    ],
                ),
                (
                    "Nivel avanzado",
                    76.0,
                    &[
                        ("Ricci", "ricci([|, ], [x, y])", "Tensor de Ricci de una métrica (matriz, o su diagonal como lista)"),
                        ("geodésicas", "geodesicas([|, ], [x, y])", "Ecuaciones de las geodésicas de una métrica"),
                        ("K Gauss", "curvatura_gauss(|, [x, y])", "Curvatura de Gauss de z = f(x, y) o de [X, Y, Z]"),
                        ("H media", "curvatura_media(|, [x, y])", "Curvatura media de una superficie"),
                        ("Lagrange", "euler_lagrange(|, q, t)", "Ecuaciones de Euler-Lagrange; las velocidades, 'diff(q, t)"),
                        ("Hamilton", "hamiltoniano(|, q, t)", "Hamiltoniano a partir del lagrangiano"),
                        ("Gröbner", "groebner([|, ], [x, y])", "Base de Gröbner de un sistema de polinomios"),
                        ("eliminar", "eliminar([x = |, y = ], [t])", "Quita variables de un sistema"),
                        ("residuo", "residuo(|, z, 0)", "Residuo de una función compleja"),
                        ("Zeilberger", "zeilberger(|, k, n)", "Recurrencia que cumple una suma"),
                        ("u_t", "calor(|, x, 1, 1)", "Ecuación del calor en [0, L]"),
                        ("u_{tt}", "ondas(|, 0, x, 1, 1)", "Cuerda vibrante en [0, L]"),
                    ],
                ),
                (
                    "Griego",
                    32.0,
                    &[("α", "alpha", ""), ("β", "beta", ""), ("γ", "gamma", ""), ("δ", "delta", ""), ("θ", "theta", ""), ("λ", "lambda", ""), ("μ", "mu", ""), ("σ", "sigma", ""), ("φ", "phi", ""), ("ω", "omega", "")],
                ),
            ];
            for (title, min_w, items) in groups {
                // Cabecera del grupo: toda la fila se pulsa para plegarlo o desplegarlo.
                let id = ui.make_persistent_id(("paleta", title));
                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, !matches!(title, "Griego" | "3D y campos" | "Nivel avanzado"));
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(row, 6.0, pal.button);
                }
                fold_arrow(ui.painter(), egui::pos2(row.left() + 10.0, row.center().y), 3.5, !state.is_open(), if resp.hovered() { pal.accent } else { pal.label });
                ui.painter().text(egui::pos2(row.left() + 22.0, row.center().y - 0.5), egui::Align2::LEFT_CENTER, title, FontId::proportional(12.5), pal.text_dim);
                if resp.clicked() {
                    state.toggle(ui);
                }
                state.show_body_unindented(ui, |ui| {
                    // Cuadrícula de botones iguales: tantas columnas como quepan.
                    let gap = 4.0;
                    let avail = ui.available_width();
                    let cols = (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, items.len());
                    let bw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
                    ui.spacing_mut().item_spacing = vec2(gap, gap);
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                    for row in items.chunks(cols) {
                        ui.horizontal(|ui| {
                            for (label, tpl, tip) in row {
                                // Los grupos de palabras, todas con la misma letra (más pequeña).
                                let size = if min_w > 70.0 { 13.0 } else { 15.0 };
                                // Los exponentes y subíndices del rótulo (x^2, ∫_a^b), de verdad: pequeños y arriba o abajo.
                                let btn = egui::Button::new(crate::pretty::label_job(label, size, crate::theme::math_family(), pal.text));
                                let r = ui.add_sized(vec2(bw, 30.0), btn);
                                let r = if tip.is_empty() { r.on_hover_text(format!("Escribe {tpl}")) } else { r.on_hover_text(format!("{tip}: {}", tpl.replace('|', ""))) };
                                if *label == "∫" {
                                    self.mark("paleta:integral", &r);
                                }
                                if r.clicked() {
                                    self.insert_text(tpl);
                                }
                            }
                        });
                    }
                    ui.add_space(4.0);
                });
            }
        });
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(6.0);
            icons::header(ui, &pal, Lead::Icon(Icon::List), "Índice");
            ui.add_space(3.0);
            let outline = self.notebook().outline();
            if outline.is_empty() {
                ui.label(RichText::new("Aquí salen los títulos y las secciones del cuaderno (botón «Título» de la barra): pulsa uno para ir a él.").size(11.5).color(pal.label));
            }
            // Con el triángulo se pliega o despliega desde aquí; lo que está oculto sale más claro.
            let hidden = self.hidden();
            let kinds = self.kinds();
            // El título de la parte en la que está el cursor va resaltado.
            let current = (0..=self.active.min(self.cells.len().saturating_sub(1))).rev().find(|&k| self.cells[k].kind.is_heading());
            let mut fold = None;
            let mut go = None;
            for (i, level, t) in outline {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::click());
                let here = current == Some(i);
                if here {
                    ui.painter().rect_filled(row, 6.0, pal.button_hover);
                } else if resp.hovered() {
                    ui.painter().rect_filled(row, 6.0, pal.button);
                }
                let x = row.left() + 4.0 + level as f32 * 12.0;
                // Triángulo de plegar (solo si tiene algo debajo)
                if section_end(&kinds, i) > i + 1 {
                    let zone = Rect::from_min_size(egui::pos2(x, row.top()), vec2(16.0, row.height()));
                    let arrow = ui.interact(zone, ui.id().with(("indice", i)), egui::Sense::click());
                    let folded = self.cells[i].folded;
                    let color = if arrow.hovered() || folded { pal.accent } else { pal.label };
                    fold_arrow(ui.painter(), zone.center(), 3.5, folded, color);
                    if arrow.on_hover_text(if folded { "Desplegar" } else { "Plegar" }).clicked() {
                        fold = Some((i, !folded));
                    }
                }
                let color = if hidden[i] {
                    pal.label
                } else if here {
                    pal.accent
                } else if level == 0 {
                    pal.text
                } else {
                    pal.text_dim
                };
                let family = if level == 0 { crate::theme::text_family(true, false) } else { egui::FontFamily::Proportional };
                let mut job = egui::text::LayoutJob::simple_singleline(t.clone(), FontId::new(12.5, family), color);
                job.wrap = egui::text::TextWrapping::truncate_at_width((row.right() - x - 22.0).max(20.0));
                let galley = ui.fonts(|f| f.layout_job(job));
                let cut = galley.elided;
                ui.painter().galley(egui::pos2(x + 18.0, row.center().y - galley.size().y / 2.0), galley, color);
                // Si no cabe entero, se lee al pasar el ratón.
                let resp = if cut { resp.on_hover_text(&t) } else { resp };
                if resp.clicked() {
                    go = Some(i);
                }
            }
            if let Some((i, f)) = fold {
                self.set_folded(i, f);
            }
            if let Some(i) = go {
                self.reveal(i);
                self.scroll_to = Some(self.cells[i].id);
                self.active = i;
            }
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);
            icons::header(ui, &pal, Lead::Glyph("x="), "Variables y funciones");
            ui.add_space(3.0);
            if self.defs.vars.is_empty() && self.defs.funcs.is_empty() {
                ui.label(RichText::new("Aquí verás lo que definas (a: 3, f(x) := …): pulsa una para escribir su nombre.").size(11.5).color(pal.label));
            }
            // Una fila por definición, en una sola línea (lo que no cabe se lee al pasar el ratón).
            let mut insert = None;
            let rows = self
                .defs
                .vars
                .iter()
                .map(|(n, val)| (n.clone(), " = ", crate::pretty::shown(val), n.clone(), false))
                .chain(self.defs.funcs.iter().map(|(n, p, body)| (format!("{n}({})", p.join(", ")), " := ", crate::pretty::shown(body), format!("{n}(|)"), true)))
                .collect::<Vec<_>>();
            for (name, eq, value, template, is_func) in rows {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 23.0), egui::Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(row, 6.0, pal.button);
                }
                let font = FontId::monospace(12.5);
                let mut job = egui::text::LayoutJob::default();
                job.append(&name, 0.0, egui::TextFormat { font_id: font.clone(), color: if is_func { pal.syn_function } else { pal.text }, ..Default::default() });
                job.append(eq, 0.0, egui::TextFormat { font_id: font.clone(), color: pal.label, ..Default::default() });
                job.append(&value, 0.0, egui::TextFormat { font_id: font, color: pal.text_dim, ..Default::default() });
                job.wrap = egui::text::TextWrapping::truncate_at_width((row.width() - 12.0).max(20.0));
                let galley = ui.fonts(|f| f.layout_job(job));
                ui.painter().galley(egui::pos2(row.left() + 6.0, row.center().y - galley.size().y / 2.0), galley, pal.text);
                let tip = format!("{name}{eq}{value}\n\nPulsa para escribir {} donde está el cursor", if is_func { "la función" } else { "su nombre" });
                if resp.on_hover_text(tip).clicked() {
                    insert = Some(template);
                }
            }
            if let Some(s) = insert {
                self.insert_text(&s);
            }
        });
    }

    fn cells_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut acts: Vec<Act> = Vec::new();
        let full = ui.available_width();
        let width = (full - 40.0).clamp(300.0, 1000.0);
        let margin = ((full - width) / 2.0).max(8.0);
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("cuaderno");
        if let Some(_id) = self.scroll_to {
            scroll = scroll.animated(true);
        }
        self.prepare_folds();
        let hidden = self.hidden();
        scroll.show(ui, |ui| {
            ui.add_space(14.0);
            for (i, &h) in hidden.iter().enumerate() {
                if h {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.add_space(margin);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        let r = self.cell_ui(ui, i, width, &mut acts, ctx);
                        self.cell_rects.insert(self.cells[i].id, r);
                        if self.scroll_to == Some(self.cells[i].id) {
                            ui.scroll_to_rect(r, Some(self.scroll_align.unwrap_or(egui::Align::Center)));
                            self.scroll_to = None;
                        }
                        // Barra para insertar entre celdas
                        let (bar, _) = ui.allocate_exact_size(vec2(width, 16.0), egui::Sense::hover());
                        // (con el ratón dentro de la franja, también encima de sus botones)
                        if ui.rect_contains_pointer(bar) {
                            let y = bar.center().y;
                            ui.painter().line_segment([egui::pos2(bar.left() + 40.0, y), egui::pos2(bar.right() - 40.0, y)], Stroke::new(1.0_f32, self.pal.accent.linear_multiply(0.5)));
                            // Tres botones centrados, con el fondo de la página para tapar la raya.
                            let pal = self.pal.clone();
                            let zone = Rect::from_center_size(bar.center(), vec2(228.0, 20.0));
                            ui.painter().rect_filled(zone.expand2(vec2(6.0, 0.0)), 0.0, pal.page);
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(zone).layout(egui::Layout::left_to_right(egui::Align::Center)));
                            child.spacing_mut().item_spacing.x = 4.0;
                            for (icon, text, kind, tip) in [
                                (Icon::Plus, "Cálculo", CellKind::Math, "Celda de cálculo nueva aquí"),
                                (Icon::Text, "Texto", CellKind::Text, "Celda de texto nueva aquí"),
                                (Icon::Heading, "Título", CellKind::Section, "Sección nueva aquí"),
                            ] {
                                if icons::tool_button_h(&mut child, &pal, Lead::Icon(icon), text, Tone::Normal, 20.0).on_hover_text(tip).clicked() {
                                    acts.push(Act::Insert(i, kind));
                                }
                            }
                        }
                    });
                });
            }
            // Con el cuaderno recién abierto y vacío: cuatro cosas para empezar.
            if self.cells.len() == 1 && self.cells[0].input.trim().is_empty() && self.cells[0].result.is_none() && !self.busy() {
                self.start_hints(ui, margin, width);
            }
            ui.add_space(ui.available_height().clamp(120.0, 260.0));
        });
        for a in acts {
            self.apply(a, ctx);
        }
    }

    /// Lo que se ve debajo de la celda en un cuaderno vacío: los atajos para empezar (no es
    /// una celda ni se guarda; desaparece en cuanto se escribe algo).
    fn start_hints(&mut self, ui: &mut egui::Ui, margin: f32, width: f32) {
        let pal = self.pal.clone();
        let w = width.min(470.0);
        ui.add_space(22.0);
        let block = ui.horizontal(|ui| {
            ui.add_space(margin + (width - w) / 2.0);
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 7.0;
                ui.label(RichText::new("Para empezar").size(13.5).strong().color(pal.text_dim));
                for (keys, what) in [
                    (&["Mayús", "Intro"][..], "calcula la celda y pasa a la siguiente"),
                    (&["Ctrl", "Espacio"][..], "lista de funciones, con lo que hace cada una"),
                    (&["Alt", "Intro"][..], "celda nueva debajo"),
                    (&["Ctrl", "G"][..], "modo gráficas: funciones con deslizadores"),
                    (&["F1"][..], "referencia de todas las funciones, con ejemplos"),
                ] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        // Las teclas, en una columna de ancho fijo para que los textos queden alineados.
                        ui.allocate_ui_with_layout(vec2(122.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(122.0);
                            icons::keys(ui, &pal, keys);
                        });
                        ui.label(RichText::new(what).size(12.5).color(pal.text_dim));
                    });
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Los cuadernos de Maxima (.wxmx, .wxm) se abren con Archivo → Abrir o soltándolos en la ventana.").size(12.0).color(pal.label));
            });
        });
        self.marks.push(("pistas", block.response.rect));
    }

    fn cell_ui(&mut self, ui: &mut egui::Ui, i: usize, width: f32, acts: &mut Vec<Act>, ctx: &egui::Context) -> Rect {
        let id = self.cells[i].id;
        let edit_id = egui::Id::new(("celda", id));
        let has_focus = ui.memory(|m| m.has_focus(edit_id));
        let rect = if self.cells[i].kind == CellKind::Math { self.math_cell_ui(ui, i, width, acts, ctx, has_focus) } else { self.text_cell_ui(ui, i, width, acts, has_focus) };
        self.cell_buttons(ui, i, rect, acts);
        rect
    }

    // -----------------------------------------------------------------------
    // Buscar y reemplazar (Ctrl+F / Ctrl+H)
    // -----------------------------------------------------------------------

    /// Abre la barra de buscar (con lo seleccionado en la celda, si es una línea corta).
    pub fn open_find(&mut self, replace: bool, ctx: &egui::Context) {
        let selected = self.selected_text(ctx);
        match &mut self.find {
            Some(f) => {
                f.show_replace |= replace;
                f.focus_query = true;
                if let Some(s) = selected {
                    f.query = s;
                }
            }
            None => self.find = Some(Find::new(selected.unwrap_or_default(), replace)),
        }
        self.refresh_hits();
        let first = find::first_from(&self.hits, self.active);
        if let Some(f) = &mut self.find {
            f.current = first;
        }
        self.go_to_hit();
    }

    /// Lo seleccionado en la celda activa, si es una línea corta.
    fn selected_text(&self, ctx: &egui::Context) -> Option<String> {
        let c = self.cells.get(self.active)?;
        let st = egui::TextEdit::load_state(ctx, egui::Id::new(("celda", c.id)))?;
        let r = st.cursor.char_range()?;
        let (a, b) = (r.primary.index.min(r.secondary.index), r.primary.index.max(r.secondary.index));
        if a == b {
            return None;
        }
        let s: String = c.input.chars().skip(a).take(b - a).collect();
        (!s.contains('\n') && s.chars().count() <= 80).then_some(s)
    }

    /// Recalcula las apariciones (cada fotograma: el texto cambia al escribir).
    fn refresh_hits(&mut self) {
        self.hits = match &self.find {
            Some(f) => find::find_all(self.cells.iter().map(|c| c.input.as_str()), &f.query, f.exact),
            None => Vec::new(),
        };
        let n = self.hits.len();
        if let Some(f) = &mut self.find {
            if f.current >= n {
                f.current = 0;
            }
        }
    }

    /// Lleva la vista a la aparición actual (sin quitar el foco a la caja de buscar).
    fn go_to_hit(&mut self) {
        let Some(f) = &self.find else { return };
        if let Some(h) = self.hits.get(f.current) {
            let i = h.cell;
            self.reveal(i);
            self.active = i;
            self.scroll_to = Some(self.cells[i].id);
        }
    }

    /// Siguiente (+1) o anterior (−1) aparición; al llegar al final vuelve al principio.
    pub fn find_step(&mut self, dir: i64) {
        self.refresh_hits();
        let n = self.hits.len() as i64;
        let Some(f) = &mut self.find else { return };
        if n == 0 {
            return;
        }
        f.current = (f.current as i64 + dir).rem_euclid(n) as usize;
        self.go_to_hit();
    }

    /// Cambia el texto de una celda al reemplazar (si estaba calculada, queda con «*»).
    fn set_input(&mut self, i: usize, text: String) {
        let c = &mut self.cells[i];
        if c.input != text {
            c.input = text;
            c.from_maxima = false;
            if c.count.is_some() {
                c.stale = true;
            }
            self.dirty = true;
        }
    }

    /// Reemplaza la aparición actual y pasa a la siguiente.
    pub fn replace_current(&mut self) {
        self.refresh_hits();
        let Some(f) = &self.find else { return };
        let Some(h) = self.hits.get(f.current).cloned() else { return };
        let with = f.replace.clone();
        self.checkpoint_with("reemplazar", true);
        let text = find::replace_ranges(&self.cells[h.cell].input, std::slice::from_ref(&h.range), &with);
        self.set_input(h.cell, text);
        self.refresh_hits();
        let next = find::next_after(&self.hits, h.cell, h.range.start + with.len());
        if let Some(f) = &mut self.find {
            f.current = next;
        }
        self.go_to_hit();
        self.status = "Reemplazado. Ctrl+Z lo deshace.".into();
    }

    /// Reemplaza todas las apariciones (Ctrl+Z las deshace de una vez).
    pub fn replace_all(&mut self) {
        self.refresh_hits();
        let Some(f) = &self.find else { return };
        if self.hits.is_empty() {
            return;
        }
        let with = f.replace.clone();
        let n = self.hits.len();
        self.checkpoint_with("reemplazar todo", true);
        let mut by_cell: std::collections::BTreeMap<usize, Vec<std::ops::Range<usize>>> = Default::default();
        for h in std::mem::take(&mut self.hits) {
            by_cell.entry(h.cell).or_default().push(h.range);
        }
        let m = by_cell.len();
        for (i, ranges) in by_cell {
            let text = find::replace_ranges(&self.cells[i].input, &ranges, &with);
            self.set_input(i, text);
        }
        self.refresh_hits();
        let s = |k: usize| if k == 1 { "" } else { "s" };
        self.status = format!("{n} reemplazo{} en {m} celda{}. Ctrl+Z lo deshace.", s(n), s(m));
    }

    /// Cierra la barra. Si tenía el foco, lo pasa a la celda de la aparición actual, con ella
    /// seleccionada (como en los editores).
    pub fn close_find(&mut self, to_hit: bool) {
        if to_hit {
            if let Some(h) = self.find.as_ref().and_then(|f| self.hits.get(f.current)) {
                let c = &self.cells[h.cell];
                let (a, b) = (find::char_index(&c.input, h.range.start), find::char_index(&c.input, h.range.end));
                self.active = h.cell;
                self.focus = Some((c.id, Some(b)));
                self.select = Some((c.id, a, b));
            }
        }
        self.find = None;
        self.hits.clear();
    }

    /// Qué resaltar en la celda `i` (nada si no hay apariciones en ella).
    fn hit_marks(&self, i: usize) -> Option<find::CellMarks> {
        let f = self.find.as_ref()?;
        let first = self.hits.iter().position(|h| h.cell == i)?;
        let current = f.current.checked_sub(first).filter(|k| self.hits.get(f.current).is_some_and(|h| h.cell == i) && *k < self.hits.len());
        Some(find::CellMarks {
            query: f.query.clone(),
            exact: f.exact,
            current,
            all: self.pal.accent.linear_multiply(if self.pal.dark { 0.35 } else { 0.22 }),
            now: Color32::from_rgba_unmultiplied(255, 190, 0, if self.pal.dark { 120 } else { 150 }),
        })
    }

    /// La barra de buscar: una franja encima del cuaderno (entre la paleta y el índice), con
    /// los controles a la derecha. No tapa nada.
    fn find_bar(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.find.take() else { return };
        let pal = self.pal.clone();
        let total = self.hits.len();
        let query_id = egui::Id::new("buscar:texto");
        let replace_id = egui::Id::new("buscar:reemplazo");
        let (mut step, mut do_replace, mut do_all, mut close, mut changed) = (0_i64, false, false, false, false);
        let mut marks: Vec<(&'static str, Rect)> = Vec::new();
        // Intro en las cajas: siguiente o reemplazar (sin que el editor pierda el foco).
        let (in_query, in_replace) = ctx.memory(|m| (m.has_focus(query_id), m.has_focus(replace_id)));
        if in_query {
            ctx.input_mut(|i| {
                if i.consume_key(Modifiers::SHIFT, Key::Enter) {
                    step = -1;
                } else if i.consume_key(Modifiers::NONE, Key::Enter) {
                    step = 1;
                }
            });
        }
        if in_replace && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            do_replace = true;
        }
        f.had_focus = in_query || in_replace;
        egui::TopBottomPanel::top("buscar").frame(egui::Frame::default().fill(pal.panel).inner_margin(egui::Margin::symmetric(12, 6))).show(ctx, |ui| {
            {
                // Caja de buscar lo más ancha que quepa (hasta 280) y todo pegado a la derecha.
                let avail = ui.available_width();
                let field_w = (avail - 290.0).clamp(120.0, 280.0);
                let pad = (avail - field_w - 266.0).max(0.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(pad);
                    icons::inline(ui, Icon::Search, 15.0, pal.text_dim);
                    let out = egui::TextEdit::singleline(&mut f.query).id(query_id).hint_text("Buscar en el cuaderno").desired_width(field_w).show(ui);
                    marks.push(("buscar:texto", out.response.rect));
                    if f.focus_query {
                        out.response.request_focus();
                        let mut st = out.state.clone();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(f.query.chars().count()))));
                        st.store(ui.ctx(), query_id);
                        f.focus_query = false;
                    }
                    changed |= out.response.changed();
                    let count = if f.query.is_empty() {
                        RichText::new("")
                    } else if total == 0 {
                        RichText::new("Sin resultados").color(pal.error)
                    } else {
                        RichText::new(format!("{} de {total}", f.current.min(total - 1) + 1)).color(pal.text_dim)
                    };
                    ui.add_sized(vec2(78.0, 20.0), egui::Label::new(count.size(12.5)));
                    let r = icons::mini_button(ui, &pal, Icon::Up, false).on_hover_text("Anterior (Mayús+Intro, Mayús+F3)");
                    if r.clicked() {
                        step = -1;
                    }
                    let r = icons::mini_button(ui, &pal, Icon::Down, false).on_hover_text("Siguiente (Intro, F3)");
                    marks.push(("buscar:siguiente", r.rect));
                    if r.clicked() {
                        step = 1;
                    }
                    let r = ui.selectable_label(f.exact, RichText::new("Aa").size(12.5)).on_hover_text("Distinguir mayúsculas y tildes");
                    marks.push(("buscar:exacto", r.rect));
                    if r.clicked() {
                        f.exact = !f.exact;
                        changed = true;
                    }
                    let r = icons::mini_button(ui, &pal, Icon::Pencil, false).on_hover_text(if f.show_replace { "Ocultar reemplazar" } else { "Reemplazar (Ctrl+H)" });
                    marks.push(("buscar:mostrar-reemplazar", r.rect));
                    if r.clicked() {
                        f.show_replace = !f.show_replace;
                    }
                    let r = icons::mini_button(ui, &pal, Icon::Close, false).on_hover_text("Cerrar (Esc)");
                    marks.push(("buscar:cerrar", r.rect));
                    if r.clicked() {
                        close = true;
                    }
                });
                if f.show_replace {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.add_space(pad + 19.0);
                        let r = ui.add(egui::TextEdit::singleline(&mut f.replace).id(replace_id).hint_text("Reemplazar por").desired_width(field_w));
                        marks.push(("buscar:reemplazo", r.rect));
                        let can = total > 0;
                        let r = ui.add_enabled(can, egui::Button::new("Reemplazar")).on_hover_text("Cambia la aparición resaltada y pasa a la siguiente (Intro)");
                        marks.push(("buscar:uno", r.rect));
                        if r.clicked() {
                            do_replace = true;
                        }
                        let r = ui.add_enabled(can, egui::Button::new("Todo")).on_hover_text("Cambia todas las apariciones (Ctrl+Z lo deshace)");
                        marks.push(("buscar:todo", r.rect));
                        if r.clicked() {
                            do_all = true;
                        }
                    });
                }
            }
        });
        self.marks.extend(marks);
        self.find = Some(f);
        if changed {
            self.refresh_hits();
            let first = find::first_from(&self.hits, self.active);
            if let Some(f) = &mut self.find {
                f.current = first;
            }
            self.go_to_hit();
        }
        if step != 0 {
            self.find_step(step);
        }
        if do_replace {
            self.replace_current();
        }
        if do_all {
            self.replace_all();
        }
        if close {
            self.close_find(true);
        }
    }

    /// Da el foco a la celda si se había pedido, con el cursor donde toque.
    fn give_focus(&mut self, ui: &egui::Ui, i: usize, edit_id: egui::Id, out: &egui::text_edit::TextEditOutput) {
        let id = self.cells[i].id;
        let Some((fid, pos)) = self.focus else { return };
        if fid != id {
            return;
        }
        out.response.request_focus();
        let len = self.cells[i].input.chars().count();
        let p = pos.unwrap_or(len).min(len);
        let mut st = out.state.clone();
        let range = match self.select.take_if(|s| s.0 == id) {
            Some((_, a, b)) => egui::text::CCursorRange::two(egui::text::CCursor::new(a.min(len)), egui::text::CCursor::new(b.min(len))),
            None => egui::text::CCursorRange::one(egui::text::CCursor::new(p)),
        };
        st.cursor.set_char_range(Some(range));
        st.store(ui.ctx(), edit_id);
        self.cursor = Some((id, p));
        self.focus = None;
    }

    /// ↑ en la primera línea pasa a la celda de arriba; ↓ en la última, a la de abajo.
    /// `before` es dónde estaba el cursor antes de pulsar la tecla.
    fn arrow_navigation(&self, ui: &egui::Ui, i: usize, before: Option<usize>, galley: &egui::Galley, acts: &mut Vec<Act>) {
        let Some(pos) = before else { return };
        let (up, down) = ui.input(|inp| (inp.key_pressed(Key::ArrowUp) && inp.modifiers.is_none(), inp.key_pressed(Key::ArrowDown) && inp.modifiers.is_none()));
        if !up && !down {
            return;
        }
        let row = galley.from_ccursor(egui::text::CCursor::new(pos)).rcursor.row;
        let last = galley.rows.len().saturating_sub(1);
        if up && row == 0 && i > 0 {
            acts.push(Act::Go(i, -1));
        }
        if down && row >= last && i + 1 < self.cells.len() {
            acts.push(Act::Go(i, 1));
        }
    }

    /// Celda de texto, título, sección o subsección.
    fn text_cell_ui(&mut self, ui: &mut egui::Ui, i: usize, width: f32, acts: &mut Vec<Act>, has_focus: bool) -> Rect {
        let pal = self.pal.clone();
        let is_active = i == self.active;
        let kind = self.cells[i].kind;
        let id = self.cells[i].id;
        let edit_id = egui::Id::new(("celda", id));
        // Mayús+Intro pasa a la celda siguiente (aquí no hay nada que calcular).
        if has_focus && ui.input_mut(|inp| inp.consume_key(Modifiers::SHIFT, Key::Enter)) {
            acts.push(Act::Go(i, 1));
        }
        let (size, strong) = match kind {
            CellKind::Title => (28.0, true),
            CellKind::Section => (21.0, true),
            CellKind::Subsection => (17.0, true),
            _ => (15.5, false),
        };
        let before = if has_focus { self.cursor.filter(|(c, _)| *c == id).map(|(_, p)| p) } else { None };
        // Las celdas de texto llevan formato (**negrita**, *cursiva*, $fórmulas$, listas): se
        // ven con él y, mientras se escribe en ellas (o hay algo que buscar dentro), tal cual.
        let formatted = kind == CellKind::Text;
        let marks = self.hit_marks(i);
        let color = if strong { pal.text } else { ui.visuals().widgets.inactive.text_color() };
        let st = richtext::Style::of(&pal, size, color);
        let editing = has_focus || self.focus.is_some_and(|(f, _)| f == id) || marks.is_some() || self.cells[i].input.trim().is_empty();
        if formatted && !editing {
            return self.text_view_ui(ui, i, width, &st);
        }
        if formatted && has_focus {
            let (b, it) = ui.input_mut(|inp| (inp.consume_key(Modifiers::COMMAND, Key::B), inp.consume_key(Modifiers::COMMAND, Key::I)));
            if b || it {
                self.toggle_format(i, if b { "**" } else { "*" }, ui.ctx());
            }
        }
        // Altura de la primera línea (para poner ahí el triángulo de plegar).
        let mut first_row = None;
        let inner = egui::Frame::default().inner_margin(egui::Margin::symmetric(10, 4)).corner_radius(8.0).fill(if is_active { pal.active_bg } else { Color32::TRANSPARENT }).show(ui, |ui| {
            let hint = match kind {
                CellKind::Title => "Título",
                CellKind::Section => "Sección",
                CellKind::Subsection => "Subsección",
                _ => "Texto: explicaciones, conclusiones… (**negrita**, *cursiva*, $x^2$, - lista)",
            };
            // Con apariciones de lo que se busca, se pintan con su fondo.
            let mut layouter = |ui: &egui::Ui, s: &str, wrap: f32| {
                let mut job = if formatted { richtext::editor_job(s, &st, wrap) } else { egui::text::LayoutJob::simple(s.to_owned(), FontId::proportional(size), color, wrap) };
                if let Some(m) = &marks {
                    highlight::mark(&mut job, &m.ranges(s));
                }
                ui.fonts(|f| f.layout_job(job))
            };
            let mut te = egui::TextEdit::multiline(&mut self.cells[i].input)
                .id(edit_id)
                .frame(false)
                .desired_width(width - 20.0)
                .desired_rows(1)
                .hint_text(hint)
                .font(FontId::proportional(size));
            if strong {
                te = te.text_color(pal.text);
            }
            if formatted || marks.is_some() {
                te = te.layouter(&mut layouter);
            }
            let out = te.show(ui);
            if out.response.changed() {
                self.dirty = true;
                self.typed_since = true;
                self.cells[i].from_maxima = false;
            }
            if out.response.has_focus() || out.response.clicked() || out.cursor_range.is_some() {
                self.active = i;
                let pos = out.cursor_range.map(|cr| cr.primary.ccursor.index).unwrap_or_else(|| self.cells[i].input.chars().count());
                self.cursor = Some((id, pos));
            }
            self.arrow_navigation(ui, i, before, &out.galley, acts);
            self.give_focus(ui, i, edit_id, &out);
            first_row = out.galley.rows.first().map(|r| out.galley_pos.y + r.rect.center().y);
        });
        let rect = inner.response.rect;
        if is_active {
            // La raya de color de la celda en la que se está (como en las de cálculo).
            let bar = Rect::from_min_max(rect.left_top() + vec2(0.0, 5.0), rect.left_bottom() + vec2(3.0, -5.0));
            ui.painter().rect_filled(bar, 1.5, self.pal.cell_active);
        }
        if kind.is_heading() {
            return self.fold_ui(ui, i, rect, first_row.unwrap_or(rect.top() + 18.0), acts);
        }
        rect
    }

    /// Celda de texto sin el cursor: el texto con su formato. Pulsar en ella la abre para escribir.
    fn text_view_ui(&mut self, ui: &mut egui::Ui, i: usize, width: f32, st: &richtext::Style) -> Rect {
        let is_active = i == self.active;
        let id = self.cells[i].id;
        let lines = markup::parse(&self.cells[i].input);
        let fill = if is_active { self.pal.active_bg } else { Color32::TRANSPARENT };
        let inner = egui::Frame::default().inner_margin(egui::Margin::symmetric(10, 4)).corner_radius(8.0).fill(fill).show(ui, |ui| {
            ui.set_width(width - 20.0);
            richtext::show(ui, &lines, st);
        });
        let rect = inner.response.rect;
        if is_active {
            // La raya de color de la celda en la que se está (como en las de cálculo).
            let bar = Rect::from_min_max(rect.left_top() + vec2(0.0, 5.0), rect.left_bottom() + vec2(3.0, -5.0));
            ui.painter().rect_filled(bar, 1.5, self.pal.cell_active);
        }
        // Encima de todo (también de las fórmulas): un clic en cualquier sitio abre el texto.
        let r = ui.interact(rect, egui::Id::new(("texto", id)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::Text);
        self.marks.push(("texto:vista", rect));
        if r.clicked() {
            self.active = i;
            self.focus = Some((id, None));
        }
        rect
    }

    /// Ctrl+B / Ctrl+I en una celda de texto: pone lo seleccionado entre `**` (negrita) o `*`
    /// (cursiva), o se lo quita si ya lo tenía; sin nada seleccionado, deja los signos con el
    /// cursor en medio.
    fn toggle_format(&mut self, i: usize, marker: &str, ctx: &egui::Context) {
        let id = self.cells[i].id;
        let chars: Vec<char> = self.cells[i].input.chars().collect();
        let len = chars.len();
        let range = egui::TextEdit::load_state(ctx, egui::Id::new(("celda", id))).and_then(|st| st.cursor.char_range());
        let (mut a, mut b) = match range {
            Some(r) => (r.primary.index.min(r.secondary.index).min(len), r.primary.index.max(r.secondary.index).min(len)),
            None => {
                let p = self.cursor.filter(|(c, _)| *c == id).map(|(_, p)| p.min(len)).unwrap_or(len);
                (p, p)
            }
        };
        // Los espacios de los bordes se quedan fuera (si no, no sería negrita).
        while a < b && chars[a].is_whitespace() {
            a += 1;
        }
        while b > a && chars[b - 1].is_whitespace() {
            b -= 1;
        }
        let m = marker.chars().count();
        let stars_before = chars[..a].iter().rev().take_while(|c| **c == '*').count();
        let stars_after = chars[b..].iter().take_while(|c| **c == '*').count();
        let has = a < b && if m == 2 { stars_before >= 2 && stars_after >= 2 } else { stars_before % 2 == 1 && stars_after % 2 == 1 };
        let (text, sel) = if has {
            let mut v = chars.clone();
            v.drain(b..b + m);
            v.drain(a - m..a);
            (v, (a - m, b - m))
        } else {
            let mut v: Vec<char> = chars[..a].to_vec();
            v.extend(marker.chars());
            v.extend(&chars[a..b]);
            v.extend(marker.chars());
            v.extend(&chars[b..]);
            (v, (a + m, b + m))
        };
        self.cells[i].input = text.into_iter().collect();
        self.cells[i].from_maxima = false;
        self.dirty = true;
        self.typed_since = true;
        self.select = Some((id, sel.0, sel.1));
        self.focus = Some((id, Some(sel.1)));
        self.cursor = Some((id, sel.1));
    }

    /// Celda de cálculo: lo que se escribe, la vista previa, los resultados y los errores.
    fn math_cell_ui(&mut self, ui: &mut egui::Ui, i: usize, width: f32, acts: &mut Vec<Act>, ctx: &egui::Context, has_focus: bool) -> Rect {
        let pal = self.pal.clone();
        let is_active = i == self.active;
        let id = self.cells[i].id;
        let edit_id = egui::Id::new(("celda", id));
        // Sin recuadro hasta que se usa: la celda activa lleva el borde de color y la que tiene
        // el ratón encima, uno gris fino. El grueso es el mismo para que nada se mueva.
        let hovered = self.cell_rects.get(&id).is_some_and(|r| ui.rect_contains_pointer(*r));
        let fill = if is_active { pal.active_bg } else if hovered { pal.panel } else { pal.page };
        // Atajos de la celda (antes de que el editor se coma las teclas)
        let mut completion_accept = false;
        let mut comp_open = false;
        if has_focus {
            comp_open = self.completion.as_ref().is_some_and(|c| c.cell == id);
            if comp_open {
                let (up, down, tab, enter, esc) = ui.input_mut(|inp| {
                    (
                        inp.consume_key(Modifiers::NONE, Key::ArrowUp),
                        inp.consume_key(Modifiers::NONE, Key::ArrowDown),
                        inp.consume_key(Modifiers::NONE, Key::Tab),
                        inp.consume_key(Modifiers::NONE, Key::Enter),
                        inp.consume_key(Modifiers::NONE, Key::Escape),
                    )
                });
                if let Some(c) = &mut self.completion {
                    let n = c.items.len().max(1);
                    if up {
                        c.sel = (c.sel + n - 1) % n;
                    }
                    if down {
                        c.sel = (c.sel + 1) % n;
                    }
                }
                if tab || enter {
                    completion_accept = true;
                }
                if esc {
                    self.completion = None;
                }
            }
            let (shift_enter, ctrl_enter, ctrl_space) = ui.input_mut(|inp| {
                (inp.consume_key(Modifiers::SHIFT, Key::Enter), inp.consume_key(Modifiers::COMMAND, Key::Enter), inp.consume_key(Modifiers::COMMAND, Key::Space))
            });
            if shift_enter {
                acts.push(Act::Eval(i, true));
                self.completion = None;
            }
            if ctrl_enter {
                acts.push(Act::Eval(i, false));
                self.completion = None;
            }
            if ctrl_space {
                self.open_completion(i, true);
            }
        }
        if completion_accept {
            self.accept_completion(i);
        }
        let before = if has_focus && !comp_open { self.cursor.filter(|(c, _)| *c == id).map(|(_, p)| p) } else { None };
        let frame = egui::Frame::default()
            .fill(fill)
            .corner_radius(8.0)
            .inner_margin(egui::Margin { left: 10, right: 12, top: 8, bottom: 8 });
        // Pulsar en un hueco de la celda lleva el cursor a ella. Se registra antes que lo de
        // dentro (con el sitio que tenía en el fotograma anterior) para quedar por debajo: si
        // no, egui le daría también los clics de los resultados y de sus botones.
        let background = self.cell_rects.get(&id).map(|r| ui.interact(*r, egui::Id::new(("fondo", id)), egui::Sense::click()));
        let inner = frame.show(ui, |ui| {
            ui.set_width(width - 22.0);
            let content = ui.max_rect();
            let label_w = 52.0;
            // Entrada
            ui.horizontal_top(|ui| {
                let count = self.cells[i].count;
                let stale = self.cells[i].stale;
                let label = match count {
                    Some(n) if !stale => format!("[{n}]"),
                    Some(n) => format!("[{n}]*"),
                    None => "[ ]".into(),
                };
                ui.allocate_ui(vec2(label_w, 24.0), |ui| {
                    ui.label(RichText::new(label).monospace().size(12.5).color(if is_active { pal.accent } else { pal.label })).on_hover_text("Número de cálculo. Con * : has cambiado la celda desde que se calculó");
                });
                let code_size = self.prefs.code_size;
                let pretty_powers = self.prefs.pretty_powers;
                let cursor_here = self.cursor.filter(|(c, _)| *c == id).map(|(_, p)| p);
                let marks = self.hit_marks(i);
                let mut layouter = |ui: &egui::Ui, s: &str, wrap: f32| {
                    let mut job = highlight::job(s, FontId::monospace(code_size), &pal, if has_focus { cursor_here } else { None }, pretty_powers);
                    if let Some(m) = &marks {
                        highlight::mark(&mut job, &m.ranges(s));
                    }
                    job.wrap.max_width = wrap;
                    ui.fonts(|f| f.layout_job(job))
                };
                let rows = self.cells[i].input.lines().count().max(1);
                let out = egui::TextEdit::multiline(&mut self.cells[i].input)
                    .id(edit_id)
                    .frame(false)
                    .desired_width(ui.available_width())
                    .desired_rows(rows)
                    .lock_focus(true)
                    .hint_text(RichText::new("Escribe un cálculo… por ejemplo  integrate(x^2, x)   ·   Mayús+Intro para calcular").color(pal.label))
                    .layouter(&mut layouter)
                    .show(ui);
                if i == 0 || is_active {
                    self.marks.push(("celda:entrada", out.response.rect));
                }
                // Con foco al procesar las teclas hay posición de cursor (el estado de foco
                // de la respuesta puede haber cambiado ya en este fotograma).
                if out.response.has_focus() || out.cursor_range.is_some() {
                    self.active = i;
                    let pos = out.cursor_range.map(|cr| cr.primary.ccursor.index).unwrap_or_else(|| self.cells[i].input.chars().count());
                    self.cursor = Some((id, pos));
                }
                if out.response.changed() {
                    self.dirty = true;
                    self.typed_since = true;
                    self.cells[i].stale = true;
                    self.cells[i].from_maxima = false;
                    self.open_completion(i, false);
                }
                self.arrow_navigation(ui, i, before, &out.galley, acts);
                self.give_focus(ui, i, edit_id, &out);
                // Lista de autocompletado junto al cursor
                if has_focus {
                    if let (Some(c), Some(cr)) = (&self.completion, out.cursor_range) {
                        if c.cell == id && !c.items.is_empty() {
                            let r = out.galley.pos_from_ccursor(cr.primary.ccursor);
                            let below = out.galley_pos + r.left_bottom().to_vec2() + vec2(0.0, 4.0);
                            let above = out.galley_pos + r.left_top().to_vec2() - vec2(0.0, 4.0);
                            self.completion_popup(ctx, below, above);
                        }
                    }
                }
            });
            // Ayuda de la función en la que está el cursor
            if has_focus {
                if let Some((_, p)) = self.cursor.filter(|(c, _)| *c == id) {
                    if let Some(e) = enclosing_function(&self.cells[i].input, p) {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(label_w + 6.0);
                            ui.label(RichText::new(e.signature).monospace().size(12.0).color(pal.syn_function));
                            ui.label(RichText::new(format!("— {}", e.summary)).size(12.0).color(pal.text_dim));
                        });
                    }
                }
            }
            // Vista previa mientras se escribe
            let c = &self.cells[i];
            if self.prefs.preview && c.stale && !c.input.trim().is_empty() && (has_focus || c.result.is_none()) {
                ui.horizontal(|ui| {
                    ui.add_space(label_w + 6.0);
                    match parse::parse(&c.input) {
                        Ok(stmts) => {
                            let boxes: Vec<layout::MBox> = stmts.iter().take(3).map(|s| layout::layout(&preview(&s.expr))).collect();
                            ui.vertical(|ui| {
                                for b in boxes {
                                    mathview::show(ui, &b, (self.prefs.math_size * 0.82).max(12.0), pal.preview, width - 100.0);
                                }
                            });
                        }
                        Err(e) => {
                            icons::inline(ui, Icon::Pencil, 12.0, pal.error.linear_multiply(0.8));
                            ui.label(RichText::new(&e.msg).size(12.5).color(pal.error.linear_multiply(0.8)));
                        }
                    }
                });
            }
            // Calculándose o en cola
            let running = self.job.as_ref().and_then(|j| j.remaining.front().copied()) == Some(id);
            let waiting = !running && (self.queued.contains(&id) || self.job.as_ref().is_some_and(|j| j.remaining.contains(&id)));
            if running || waiting {
                ui.horizontal(|ui| {
                    ui.add_space(label_w + 6.0);
                    if running {
                        ui.add(egui::Spinner::new().size(14.0).color(pal.accent));
                        ui.label(RichText::new("Calculando…").color(pal.accent));
                        if icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Stop), "Parar", Tone::Normal, 22.0).clicked() {
                            acts.push(Act::Stop);
                        }
                    } else {
                        icons::inline(ui, Icon::Clock, 13.0, pal.text_dim);
                        ui.label(RichText::new("En cola").color(pal.text_dim));
                    }
                });
            }
            // Resultados (se sacan de la celda mientras se pintan: así no se copian en cada fotograma)
            let outputs_w = width - label_w - 62.0;
            let res = self.cells[i].result.take();
            if let Some(res) = &res {
                for (k, o) in res.outputs.iter().enumerate() {
                    ui.add_space(2.0);
                    ui.horizontal_top(|ui| {
                        let lbl = if o.label > 0 { format!("(%o{})", o.label) } else { String::new() };
                        ui.allocate_ui(vec2(label_w, 22.0), |ui| {
                            ui.label(RichText::new(lbl).monospace().size(12.0).color(pal.label));
                        });
                        ui.vertical(|ui| {
                            match &o.value {
                                Expr::Plot(spec) => {
                                    let view = self.plots.entry((id, k)).or_insert_with(|| PlotView::new(spec));
                                    plotview::controls(ui, view, &pal);
                                    let r = plotview::show(ui, spec, view, &pal, outputs_w.min(760.0));
                                    let rect = r.rect;
                                    r.context_menu(|ui| {
                                        icons::menu_style(ui);
                                        if icons::menu_item(ui, &pal, Lead::Icon(Icon::Image), "Guardar como imagen PNG…", "").clicked() {
                                            acts.push(Act::SavePlot(rect));
                                            ui.close_menu();
                                        }
                                        if icons::menu_item(ui, &pal, Lead::Icon(Icon::Image), "Guardar como SVG…", "").clicked() {
                                            acts.push(Act::SavePlotSvg(i, k, rect));
                                            ui.close_menu();
                                        }
                                        if icons::menu_item(ui, &pal, Lead::Icon(Icon::Chart), "Abrir en el modo gráficas", "").on_hover_text("Para moverla, añadirle funciones, parámetros con deslizador y ver sus puntos notables").clicked() {
                                            acts.push(Act::ToGraphs(i, k));
                                            ui.close_menu();
                                        }
                                    });
                                    self.marks.push(("grafica", r.rect));
                                    self.plot_clip = ui.clip_rect();
                                }
                                value => {
                                    let b = layout::layout(value);
                                    let size = if o.label == 0 { self.prefs.math_size * 0.85 } else { self.prefs.math_size };
                                    let color = if o.label == 0 { pal.text } else { pal.math };
                                    // Solo las fórmulas que no caben llevan barra para desplazarlas, y solo si
                                    // están a la vista (egui pega al borde de la ventana la barra de las que
                                    // quedan fuera).
                                    let node = mathview::build_wrapped(ui.ctx(), &b, size, color, outputs_w);
                                    // Sitio para el fondo del resultado elegido (se pinta debajo de la fórmula).
                                    let bg = ui.painter().add(egui::Shape::Noop);
                                    let r = if node.w <= outputs_w {
                                        mathview::show_node(ui, &node, size, color)
                                    } else {
                                        let (top, clip) = (ui.cursor().top(), ui.clip_rect());
                                        let seen = top < clip.bottom() && top + node.height() + 12.0 > clip.top();
                                        let bar = if seen { egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded } else { egui::scroll_area::ScrollBarVisibility::AlwaysHidden };
                                        egui::ScrollArea::horizontal().id_salt(("res", id, k)).max_width(outputs_w).scroll_bar_visibility(bar).show(ui, |ui| mathview::show_node(ui, &node, size, color)).inner
                                    };
                                    if o.label > 0 {
                                        self.marks.push(("resultado", r.rect));
                                    }
                                    if self.picked == Some((id, k)) {
                                        // Solo lo que se ve de la fórmula (si es ancha, va en una franja que se desplaza).
                                        let x = egui::Rangef::new(r.rect.left().max(ui.max_rect().left()), r.rect.right().min(content.right() - 28.0));
                                        let zone = Rect::from_x_y_ranges(x, r.rect.y_range()).expand(3.0);
                                        ui.painter().set(bg, egui::Shape::rect_filled(zone, 6.0, pal.accent.linear_multiply(if pal.dark { 0.22 } else { 0.10 })));
                                        ui.painter().rect_stroke(zone, 6.0, Stroke::new(1.0_f32, pal.accent.linear_multiply(0.8)), egui::StrokeKind::Outside);
                                        self.marks.push(("resultado:elegido", zone));
                                    }
                                    if r.clicked() {
                                        acts.push(Act::Pick(i, k));
                                    }
                                    let lin = text::linear(value);
                                    let label = o.label;
                                    // Botón de copiar, a la derecha, al pasar el ratón por el resultado
                                    let band = Rect::from_min_max(egui::pos2(content.left(), r.rect.top()), egui::pos2(content.right(), r.rect.bottom().max(r.rect.top() + 22.0)));
                                    if ui.rect_contains_pointer(band) {
                                        let at = Rect::from_min_size(egui::pos2(content.right() - 26.0, r.rect.top()), vec2(26.0, 22.0));
                                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
                                        let b = icons::mini_button(&mut child, &pal, Icon::Copy, false).on_hover_text("Copiar el resultado (o pulsa en él y Ctrl+C; con el botón derecho: como LaTeX o para Maxima)");
                                        self.marks.push(("resultado:copiar", b.rect));
                                        if b.clicked() {
                                            acts.push(Act::Copy(lin.clone()));
                                        }
                                    }
                                    r.context_menu(|ui| {
                                        icons::menu_style(ui);
                                        if icons::menu_item(ui, &pal, Lead::Icon(Icon::Copy), "Copiar como texto", "Ctrl+C").clicked() {
                                            acts.push(Act::Copy(lin.clone()));
                                            ui.close_menu();
                                        }
                                        if icons::menu_item(ui, &pal, Lead::Icon(Icon::Tex), "Copiar como LaTeX", "Ctrl+Mayús+C").clicked() {
                                            acts.push(Act::Copy(text::latex(value)));
                                            ui.close_menu();
                                        }
                                        if icons::menu_item(ui, &pal, Lead::Glyph("%"), "Copiar para Maxima", "").clicked() {
                                            acts.push(Act::Copy(maxima::to_maxima(value)));
                                            ui.close_menu();
                                        }
                                        if label > 0 {
                                            ui.separator();
                                            if icons::menu_item(ui, &pal, Lead::Icon(Icon::Plus), &format!("Usar en una celda nueva (%o{label})"), "").clicked() {
                                                acts.push(Act::NewWith(i, format!("%o{label}")));
                                                ui.close_menu();
                                            }
                                        }
                                    });
                                }
                            }
                            if let Some(n) = &o.note {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    icons::inline(ui, Icon::Info, 13.0, pal.note);
                                    ui.label(RichText::new(n).size(12.5).italics().color(pal.note));
                                });
                            }
                        });
                    });
                }
                if let Some(e) = &res.error {
                    ui.add_space(4.0);
                    egui::Frame::default().fill(pal.error_bg).corner_radius(8.0).inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
                        ui.set_width(width - 60.0);
                        ui.horizontal_top(|ui| {
                            icons::inline(ui, Icon::Warning, 15.0, pal.error);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&e.msg).color(pal.error));
                                if let Some(p) = e.pos {
                                    let line = error_line(&self.cells[i].input, p);
                                    ui.label(RichText::new(line).monospace().size(12.5).color(pal.error));
                                }
                            });
                        });
                    });
                }
            }
            self.cells[i].result = res;
        });
        if background.is_some_and(|b| b.clicked()) {
            self.active = i;
            self.focus = Some((id, None));
        }
        if is_active {
            // Un hueco de la celda (en el margen de abajo a la izquierda), para las autopruebas.
            let r = inner.response.rect;
            // La raya de color que señala la celda en la que se está.
            let bar = Rect::from_min_max(r.left_top() + vec2(0.0, 7.0), r.left_bottom() + vec2(3.0, -7.0));
            ui.painter().rect_filled(bar, 1.5, pal.cell_active);
            self.marks.push(("celda:hueco", Rect::from_min_size(egui::pos2(r.left() + 3.0, r.bottom() - 7.0), vec2(4.0, 4.0))));
        }
        inner.response.rect
    }

    /// Barrita de la celda (calcular, subir, bajar, duplicar, borrar): va montada sobre el
    /// borde de arriba, a la derecha, fuera de lo escrito, para no tapar nunca el texto.
    /// Sale en la celda activa y al pasar el ratón.
    fn cell_buttons(&mut self, ui: &mut egui::Ui, i: usize, rect: Rect, acts: &mut Vec<Act>) {
        let pal = self.pal.clone();
        let is_active = i == self.active;
        let math = self.cells[i].kind == CellKind::Math;
        let n = if math { 5.0 } else { 4.0 };
        let (bw, gap) = (26.0, 1.0);
        let w = n * bw + (n - 1.0) * gap;
        let bar = Rect::from_min_size(egui::pos2(rect.right() - w - 12.0, rect.top() - 13.0), vec2(w, 22.0));
        if !(is_active || ui.rect_contains_pointer(rect.union(bar.expand(3.0)))) {
            return;
        }
        let edge = pal.cell_border;
        ui.painter().rect(bar.expand2(vec2(3.0, 1.0)), 8.0, pal.cell, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.spacing_mut().item_spacing.x = gap;
        if math {
            let r = icons::mini_button(&mut child, &pal, Icon::Play, false).on_hover_text("Calcular esta celda (Ctrl+Intro; con Mayús+Intro pasa además a la siguiente)");
            if is_active {
                self.marks.push(("celda:calcular", r.rect));
            }
            if r.clicked() {
                acts.push(Act::Eval(i, false));
            }
        }
        let r = icons::mini_button(&mut child, &pal, Icon::Up, false).on_hover_text("Subir la celda (Alt+↑)");
        if is_active {
            self.marks.push(("celda:subir", r.rect));
        }
        if r.clicked() {
            acts.push(Act::Up(i));
        }
        let r = icons::mini_button(&mut child, &pal, Icon::Down, false).on_hover_text("Bajar la celda (Alt+↓)");
        if is_active {
            self.marks.push(("celda:bajar", r.rect));
        }
        if r.clicked() {
            acts.push(Act::Down(i));
        }
        let r = icons::mini_button(&mut child, &pal, Icon::Copy, false).on_hover_text("Duplicar la celda");
        if is_active {
            self.marks.push(("celda:duplicar", r.rect));
        }
        if r.clicked() {
            acts.push(Act::Duplicate(i));
        }
        let r = icons::mini_button(&mut child, &pal, Icon::Trash, true).on_hover_text("Borrar la celda (se recupera con Ctrl+Z)");
        if is_active {
            self.marks.push(("celda:borrar", r.rect));
        }
        if r.clicked() {
            acts.push(Act::Delete(i));
        }
    }

    /// Abre (o actualiza) la lista de autocompletado para la palabra junto al cursor.
    fn open_completion(&mut self, i: usize, forced: bool) {
        let c = &self.cells[i];
        let Some((id, pos)) = self.cursor.filter(|(cid, _)| *cid == c.id) else {
            self.completion = None;
            return;
        };
        // Tras cambiar el texto el cursor de este fotograma va un carácter por detrás:
        // se usa el final de la palabra que acaba en la posición más cercana.
        let chars: Vec<char> = c.input.chars().collect();
        let mut end = pos.min(chars.len());
        while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
            end += 1;
        }
        let Some((start, word)) = parse::word_before(&c.input, end) else {
            self.completion = None;
            return;
        };
        if word.chars().count() < 2 && !forced {
            self.completion = None;
            return;
        }
        let mut items: Vec<(String, String, String)> = help::complete(&word).into_iter().map(|e| (e.name.to_string(), e.signature.to_string(), e.summary.to_string())).collect();
        for e in help::complete(&word) {
            if !e.alias.is_empty() && e.alias.starts_with(&word.to_lowercase()) && !items.iter().any(|x| x.0 == e.alias) {
                items.push((e.alias.to_string(), e.signature.to_string(), format!("Igual que {}: {}", e.name, e.summary)));
            }
        }
        for (n, p, _) in &self.defs.funcs {
            if n.starts_with(&word) {
                items.insert(0, (n.clone(), format!("{n}({})", p.join(", ")), "Función definida en el cuaderno".into()));
            }
        }
        for (n, _) in &self.defs.vars {
            if n.starts_with(&word) && n.len() > word.len() {
                items.push((n.clone(), n.clone(), "Variable del cuaderno".into()));
            }
        }
        items.dedup_by(|a, b| a.0 == b.0);
        items.truncate(12);
        // Si lo escrito ya es exactamente lo único que hay, no molesta.
        if items.is_empty() || (items.len() == 1 && items[0].0 == word && !forced) {
            self.completion = None;
            return;
        }
        let sel = self.completion.as_ref().filter(|c| c.cell == id).map(|c| c.sel.min(items.len() - 1)).unwrap_or(0);
        self.completion = Some(Completion { cell: id, start, end, items, sel });
    }

    pub fn accept_completion(&mut self, i: usize) {
        let Some(c) = self.completion.take() else { return };
        let Some((name, sig, _)) = c.items.get(c.sel).cloned() else { return };
        let cell = &mut self.cells[i];
        if cell.id != c.cell {
            return;
        }
        let chars: Vec<char> = cell.input.chars().collect();
        let (start, end) = (c.start.min(chars.len()), c.end.min(chars.len()));
        let is_fn = sig.contains('(');
        let already_paren = chars.get(end) == Some(&'(');
        let insert = if is_fn && !already_paren { format!("{name}()") } else { name.clone() };
        let mut s: String = chars[..start].iter().collect();
        s.push_str(&insert);
        s.extend(&chars[end..]);
        cell.input = s;
        cell.stale = true;
        let caret = start + name.chars().count() + usize::from(is_fn);
        self.focus = Some((cell.id, Some(caret)));
        self.cursor = Some((cell.id, caret));
        self.dirty = true;
    }

    /// Lista de autocompletado: debajo del cursor o, si ahí no cabe, encima.
    fn completion_popup(&mut self, ctx: &egui::Context, below: egui::Pos2, above: egui::Pos2) {
        let pal = self.pal.clone();
        let mut clicked = None;
        let screen = ctx.screen_rect();
        let (rows, sel) = self.completion.as_ref().map(|c| (c.items.len(), c.sel)).unwrap_or((0, 0));
        // Sitio que hay debajo del cursor (hasta la barra de estado) y encima.
        let (row_h, extra) = (26.0, 66.0);
        let room_below = screen.bottom() - 34.0 - below.y;
        let room_above = above.y - screen.top() - 8.0;
        let full = rows as f32 * row_h + extra;
        let up = full > room_below && room_above > room_below;
        self.completion_above = up;
        // Si no cabe entera ni arriba ni abajo, se enseñan las que quepan alrededor de la elegida.
        let room = if up { room_above } else { room_below };
        let fit = (((room - extra) / row_h).floor().max(3.0) as usize).min(rows.max(1));
        let first = if rows <= fit { 0 } else { sel.saturating_sub(fit / 2).min(rows - fit) };
        let (pos, pivot) = if up { (above, egui::Align2::LEFT_BOTTOM) } else { (below, egui::Align2::LEFT_TOP) };
        let area = egui::Area::new(egui::Id::new("autocompletar")).order(egui::Order::Foreground).pivot(pivot).fixed_pos(pos).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(460.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                if let Some(c) = &self.completion {
                    for (k, (name, sig, _)) in c.items.iter().enumerate().skip(first).take(fit) {
                        let selected = k == c.sel;
                        let rest = if sig.starts_with(name.as_str()) { &sig[name.len()..] } else { "" };
                        let mut job = egui::text::LayoutJob::default();
                        job.append(name, 0.0, egui::TextFormat { font_id: FontId::monospace(13.0), color: if selected { pal.accent } else { pal.text }, ..Default::default() });
                        job.append(rest, 6.0, egui::TextFormat { font_id: FontId::monospace(12.5), color: pal.text_dim, ..Default::default() });
                        let r = ui.add(egui::Button::new(job).fill(if selected { pal.accent.linear_multiply(if pal.dark { 0.25 } else { 0.16 }) } else { Color32::TRANSPARENT }).min_size(vec2(300.0, 0.0)));
                        if r.clicked() {
                            clicked = Some(k);
                        }
                    }
                    if rows > fit {
                        ui.label(RichText::new(format!("{} de {rows} · ↑ ↓ para ver más", c.sel + 1)).size(11.0).weak());
                    }
                    if let Some((_, _, summary)) = c.items.get(c.sel) {
                        ui.separator();
                        ui.label(RichText::new(summary).size(12.0).color(pal.text_dim));
                        ui.label(RichText::new("Tab o Intro para elegir · Esc para cerrar").size(11.0).weak());
                    }
                }
            });
        });
        self.completion_size = area.response.rect.size();
        self.marks.push(("autocompletar", area.response.rect));
        if let Some(k) = clicked {
            if let Some(c) = &mut self.completion {
                c.sel = k;
                let cell = c.cell;
                if let Some(i) = self.cells.iter().position(|x| x.id == cell) {
                    self.accept_completion(i);
                }
            }
        }
    }

    /// «3 celdas de cálculo · 5 resultados» (con sus singulares: «1 celda», «1 resultado»).
    pub fn counts_text(&self) -> String {
        let n = self.cells.iter().filter(|c| c.kind == CellKind::Math).count();
        let res = self.defs.results;
        format!("{n} celda{} de cálculo · {res} resultado{}", plural(n), plural(res))
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut go_error = None;
        let mut save_now = false;
        ui.horizontal(|ui| {
            ui.set_min_height(22.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            let running = self.job.as_ref().map(|j| (j.started.elapsed().as_secs_f32(), j.remaining.len() + self.queued.len()));
            if let Some((secs, left)) = running {
                ui.add(egui::Spinner::new().size(14.0).color(pal.accent));
                let more = if left > 1 { format!(" · quedan {left} celdas") } else { String::new() };
                ui.label(RichText::new(format!("Calculando… {secs:.1} s{more}")).size(12.5).color(pal.accent));
                let r = icons::tool_button_h(ui, &pal, Lead::Icon(Icon::Stop), "Parar", Tone::Normal, 22.0).on_hover_text("Detiene el cálculo en marcha (y lo que esté en cola)");
                self.marks.push(("parar", r.rect));
                if r.clicked() {
                    self.stop_job();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // A la derecha (se colocan de derecha a izquierda): guardado, errores y cuántas celdas.
                let small = |t: String, c: Color32| RichText::new(t).size(12.0).color(c);
                // ¿Hay ya algo a la derecha? (para poner el punto de separación solo entre dos cosas)
                let mut any = self.dirty || self.path.is_some();
                if self.dirty {
                    let r = ui.add(egui::Label::new(small("Sin guardar".into(), pal.text_dim)).sense(egui::Sense::click())).on_hover_text("Hay cambios sin guardar: pulsa para guardar (Ctrl+S)");
                    ui.painter().circle_filled(egui::pos2(r.rect.left() - 7.0, r.rect.center().y + 0.5), 3.0, pal.accent);
                    ui.add_space(10.0);
                    save_now = r.clicked();
                } else if self.path.is_some() {
                    ui.label(small("Guardado".into(), pal.label)).on_hover_text(self.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
                    icons::inline(ui, Icon::Check, 12.0, pal.label);
                }
                if !self.graph_mode {
                    let errors: Vec<usize> = self.cells.iter().enumerate().filter(|(_, c)| c.result.as_ref().is_some_and(|r| r.error.is_some())).map(|(i, _)| i).collect();
                    if let Some(&first) = errors.first() {
                        if any {
                            ui.label(small("·".into(), pal.label));
                        }
                        any = true;
                        let r = ui.add(egui::Label::new(small(format!("{} con error", errors.len()), pal.error)).sense(egui::Sense::click())).on_hover_text("Pulsa para ir a la primera celda con error");
                        icons::inline(ui, Icon::Warning, 12.0, pal.error);
                        self.marks.push(("estado:errores", r.rect));
                        if r.clicked() {
                            // La siguiente a la celda activa, y vuelta a empezar.
                            go_error = Some(errors.iter().copied().find(|&i| i > self.active).unwrap_or(first));
                        }
                    }
                    if any {
                        ui.label(small("·".into(), pal.label));
                    }
                    ui.label(small(self.counts_text(), pal.label));
                } else {
                    if any {
                        ui.label(small("·".into(), pal.label));
                    }
                    let n = self.graphs.lines.len();
                    ui.label(small(format!("{n} línea{} en la gráfica", plural(n)), pal.label));
                }
                if running.is_none() {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&self.status).size(12.5).color(pal.text_dim)).truncate());
                    });
                }
            });
        });
        if let Some(i) = go_error {
            self.reveal(i);
            let id = self.cells[i].id;
            self.active = i;
            self.focus = Some((id, None));
            self.scroll_to = Some(id);
        }
        if save_now {
            self.save();
        }
    }

    /// «¿Guardar los cambios?»: mientras está, lo de detrás no responde.
    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(p) = self.pending.clone() else { return };
        let pal = self.pal.clone();
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::new("guardar-cambios")).backdrop_color(Color32::from_black_alpha(if pal.dark { 130 } else { 70 })).show(ctx, |ui| {
            ui.set_width(400.0);
            // Qué se iba a hacer: así se sabe qué pasa después de contestar.
            let then = match &p {
                Pending::New => "antes de empezar un cuaderno nuevo",
                Pending::Open | Pending::OpenFile(_) => "antes de abrir otro cuaderno",
                Pending::Close => "antes de salir",
                Pending::Restart => "antes de reiniciar Integra",
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                icons::inline(ui, Icon::Save, 22.0, pal.accent);
                ui.label(RichText::new("¿Guardar los cambios?").size(17.0).strong().color(pal.text));
            });
            ui.add_space(4.0);
            ui.label(format!("«{}» tiene cambios sin guardar. ¿Los guardas {then}?", self.file_name()));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let r = icons::tool_button(ui, &pal, Lead::Icon(Icon::Save), "Guardar", Tone::Primary);
                self.marks.push(("confirmar:guardar", r.rect));
                if r.clicked() {
                    choice = Some(0);
                }
                let r = icons::tool_button(ui, &pal, Lead::Icon(Icon::Trash), "No guardar", Tone::Normal).on_hover_text("Se pierden los cambios");
                self.marks.push(("confirmar:no", r.rect));
                if r.clicked() {
                    choice = Some(1);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = icons::tool_button(ui, &pal, Lead::None, "Cancelar", Tone::Normal).on_hover_text("Seguir con el cuaderno como está (Esc)");
                    self.marks.push(("confirmar:cancelar", r.rect));
                    if r.clicked() {
                        choice = Some(2);
                    }
                });
            });
        });
        if choice.is_none() && modal.should_close() {
            choice = Some(2);
        }
        match choice {
            Some(0) => {
                self.pending = None;
                if self.save() {
                    self.dirty = false;
                    self.do_pending(p, ctx);
                }
            }
            Some(1) => {
                self.pending = None;
                self.dirty = false;
                self.do_pending(p, ctx);
            }
            Some(_) => self.pending = None,
            None => {}
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let t = format!("{}{} — Integra", self.file_name(), if self.dirty { " •" } else { "" });
        if t != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone()));
            self.last_title = t;
        }
    }

    fn apply_start_size(&mut self, ctx: &egui::Context) {
        if let Some(s) = self.start_scale {
            ctx.set_pixels_per_point(s);
        }
        if let Some((w, h)) = self.start_size {
            let ppp = self.start_scale.unwrap_or_else(|| ctx.pixels_per_point());
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(w / ppp, h / ppp)));
        }
    }

    fn open_for_review(&mut self, what: &str) {
        match what {
            "ayuda" => self.show_help = true,
            "acerca" => self.show_about = true,
            "actualizacion" => {
                self.update_manual = true;
                self.updater.set(crate::update::Status::Ready { version: "0.2.0".into(), notes: "• Novedades de la versión".into(), file: PathBuf::from("integra-0.2.0.descarga") });
            }
            "atajos" => self.open_shortcuts(),
            "iconos" => self.show_icons = true,
            "oscuro" => self.prefs.theme = ThemeMode::Dark,
            "indice" => self.prefs.show_side = true,
            "preferencias" => self.open_prefs(),
            "pdf" => self.pdf_dialog = true,
            "integrar" => self.open_assistant(assist::Kind::Integrate),
            "matriz" => self.open_assistant(assist::Kind::Matrix),
            "grafica" => self.open_assistant(assist::Kind::Plot),
            "resolver" => self.open_assistant(assist::Kind::Solve),
            "guardar" => self.pending = Some(Pending::Close),
            "buscar" => {
                let mut f = Find::new("f(x)".into(), true);
                f.replace = "g(x)".into();
                f.focus_query = false;
                self.find = Some(f);
                self.refresh_hits();
                if let Some(f) = &mut self.find {
                    f.current = 1.min(self.hits.len().saturating_sub(1));
                }
                self.go_to_hit();
            }
            _ => {}
        }
    }

    /// Guarda una gráfica: pide una captura de la ventana y recorta su zona.
    fn plot_screenshot(&mut self, ctx: &egui::Context) {
        let Some((rect, path, sent)) = self.plot_shot.clone() else { return };
        if !sent {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(PlotShot)));
            self.plot_shot = Some((rect, path, true));
            ctx.request_repaint();
            return;
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, user_data, .. } if is_plot_shot(user_data) => Some(image.clone()),
                _ => None,
            })
        });
        ctx.request_repaint();
        if let Some(image) = image {
            let ppp = ctx.pixels_per_point();
            self.plot_shot = None;
            let zone = if self.graph_mode { rect } else { rect.intersect(self.plot_clip) };
            let Some(seen) = visible_part(zone, image.size, ppp) else {
                self.status = "No se ha guardado: la gráfica no se ve en la ventana.".into();
                return;
            };
            let part = image.region(&seen, Some(ppp));
            let [w, h] = part.size;
            let bytes: Vec<u8> = part.pixels.iter().flat_map(|c| c.to_array()).collect();
            self.status = match image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8) {
                Ok(()) if seen != rect => format!("Gráfica guardada en {} (solo la parte que se ve en la ventana)", path.display()),
                Ok(()) => format!("Gráfica guardada en {}", path.display()),
                Err(e) => format!("No se pudo guardar la imagen: {e}"),
            };
        }
    }

    /// Guarda una captura de cada uno de los primeros fotogramas y cierra (`INTEGRA_ARRANQUE`).
    fn startup_screenshots(&mut self, ctx: &egui::Context) {
        const FRAMES: u64 = 16;
        let Some(dir) = self.startup_shots.clone() else { return };
        ctx.request_repaint();
        if self.frame <= FRAMES {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(StartShot(self.frame))));
        }
        // Con `INTEGRA_ARRANQUE_DESMAX`, a medio camino se desmaximiza (para ver que vuelve a
        // su tamaño guardado).
        if self.frame == 9 && std::env::var_os("INTEGRA_ARRANQUE_DESMAX").is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        }
        let shots: Vec<(u64, Arc<egui::ColorImage>)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Screenshot { image, user_data, .. } => user_data.data.as_ref().and_then(|d| d.downcast_ref::<StartShot>()).map(|s| (s.0, image.clone())),
                    _ => None,
                })
                .collect()
        });
        for (n, image) in shots {
            let [w, h] = image.size;
            let _ = std::fs::create_dir_all(&dir);
            let _ = image::save_buffer(dir.join(format!("f{n:02}.png")), image.as_raw(), w as u32, h as u32, image::ColorType::Rgba8);
        }
        if self.frame > FRAMES + 6 {
            self.allow_close = true;
            self.dirty = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot.clone() else { return };
        ctx.request_repaint();
        // Con un cuaderno que tarda, la captura espera a que acabe de calcular.
        if self.script.is_none() && self.busy() && self.frame + 90 >= self.shot_at {
            self.shot_at = self.frame + 90;
        }
        if self.frame == self.shot_at {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, user_data, .. } if !is_plot_shot(user_data) => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let [w, h] = image.size;
            if let Err(e) = image::save_buffer(&path, image.as_raw(), w as u32, h as u32, image::ColorType::Rgba8) {
                eprintln!("no se pudo guardar la captura: {e}");
            }
            self.shot = None;
            self.allow_close = true;
            self.dirty = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// ¿Se pueden abrir los diálogos de Windows? En las autopruebas no (se quedarían
/// esperando a que alguien pulse).
pub fn native_dialogs(app: &App) -> bool {
    !app.testing
}

/// La línea del error con una marca debajo de la posición.
fn error_line(src: &str, pos: usize) -> String {
    let mut line_start = 0;
    let mut count = 0;
    for (k, l) in src.split('\n').enumerate() {
        let len = l.chars().count();
        if pos <= count + len || k == src.split('\n').count() - 1 {
            let col = pos.saturating_sub(count);
            let _ = line_start;
            return format!("{l}\n{}^", " ".repeat(col));
        }
        count += len + 1;
        line_start = count;
    }
    String::new()
}

/// La función en cuyos paréntesis está el cursor (para enseñar su ayuda).
fn enclosing_function(src: &str, cursor: usize) -> Option<&'static help::HelpEntry> {
    let chars: Vec<char> = src.chars().collect();
    let mut depth = 0i32;
    let mut k = cursor.min(chars.len());
    while k > 0 {
        k -= 1;
        match chars[k] {
            ')' | ']' => depth += 1,
            '(' | '[' if depth > 0 => depth -= 1,
            '(' => {
                let (_, w) = parse::word_before(src, k)?;
                let canon = integra_core::eval::command_alias(integra_core::simplify::canonical_name(&w)).to_string();
                return help::find(&canon).or_else(|| help::find(&w));
            }
            '[' => return None,
            _ => {}
        }
    }
    None
}

/// Lo escrito, preparado para la vista previa: los nombres en su forma canónica (así
/// `integrar(x^2, x)` se ve como ∫ x² dx).
pub fn preview(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) => {
            let canon = integra_core::eval::command_alias(integra_core::simplify::canonical_name(n)).to_string();
            let mut args: Vec<Expr> = a.iter().map(preview).collect();
            if canon == "diff" && args.len() == 2 {
                args.push(Expr::int(1));
            }
            if canon == "diff" && args.len() == 1 {
                args.push(Expr::sym("x"));
                args.push(Expr::int(1));
            }
            Expr::Fun(canon, args)
        }
        other => other.map(preview),
    }
}

impl eframe::App for App {
    fn on_exit(&mut self) {
        if self.remember {
            self.prefs.save();
        }
        if let Some(state) = &self.window {
            state.save();
        }
        if !self.dirty || self.allow_close {
            self.drop_recovery();
        }
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.script.is_some() || self.test_clock.is_some() {
            let (t0, f0) = *self.test_clock.get_or_insert((raw.time.unwrap_or(0.0), self.frame));
            raw.time = Some(t0 + (self.frame - f0) as f64 / 60.0);
        }
        if self.script.is_some() && self.frame > 12 && selftest::inject(self, raw) {
            self.shot_at = self.frame + 8;
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame += 1;
        self.marks.clear();
        if self.frame == 1 {
            self.apply_start_size(ctx);
        }
        self.sync_theme(ctx);
        // Si la última vez se cerró maximizada, se pide ahora: eframe enseña la ventana al
        // acabar de pintar el primer fotograma y justo después atiende estas órdenes, así que
        // se enseña y se maximiza en el mismo instante. Pedirlo al crearla (oculta) hace que
        // Windows la enseñe un momento, la esconda y vuelva a salir: se veía parpadear.
        if self.frame == 1 && self.restore_normal == Some(false) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        self.save_prefs_if_changed(ctx);
        self.update_tick(ctx);
        if self.testing {
            self.update_probe(ctx);
        }
        if self.frame == 25 {
            for w in std::mem::take(&mut self.open_later) {
                self.open_for_review(&w);
            }
            if let Some(n) = self.goto_later.take() {
                if let Some(c) = self.cells.get(n.min(self.cells.len().saturating_sub(1))) {
                    self.scroll_to = Some(c.id);
                    self.active = n.min(self.cells.len() - 1);
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_close && self.script.is_none() && self.shot.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Close);
        }
        // Esc cierra la lista de autocompletado (egui ya ha quitado el foco al editor) y, si no
        // había lista, la barra de buscar.
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            let had_completion = self.completion.take().is_some();
            if let Some(f) = &self.find {
                if !had_completion || f.had_focus {
                    let to_hit = f.had_focus;
                    self.close_find(to_hit);
                }
            }
        }
        self.poll_job(ctx);
        self.autosave(ctx);
        // --pdf: cuando el cuaderno está calculado, se exporta y se sale (mientras tanto se
        // sigue redibujando: sin nadie delante, egui no pintaría más fotogramas).
        if self.pdf_cli.is_some() {
            ctx.request_repaint();
        }
        if self.frame > 5 && !self.busy() {
            if let Some(path) = self.pdf_cli.take() {
                if let Err(e) = crate::report::export_pdf(self, &path) {
                    eprintln!("no se pudo exportar el PDF: {e}");
                }
                if self.shot.is_none() && self.script.is_none() {
                    self.allow_close = true;
                    self.dirty = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        self.global_keys(ctx);
        let pal = self.pal.clone();
        egui::TopBottomPanel::top("menus").frame(egui::Frame::default().fill(pal.panel).inner_margin(egui::Margin::symmetric(10, 6))).show(ctx, |ui| {
            self.menus(ui, ctx);
            ui.add_space(3.0);
            self.toolbar(ui, ctx);
            ui.add_space(2.0);
        });
        self.recovery_banner(ctx);
        self.update_banner(ctx);
        egui::TopBottomPanel::bottom("estado").frame(egui::Frame::default().fill(pal.panel).inner_margin(egui::Margin::symmetric(10, 4))).show(ctx, |ui| {
            self.status_bar(ui);
        });
        if self.graph_mode {
            self.graphs_ui(ctx);
            assist::windows(self, ctx);
            self.prefs_window(ctx);
            self.pdf_dialog_window(ctx);
            self.confirm_dialog(ctx);
            self.update_title(ctx);
            self.track_window(ctx);
            self.plot_screenshot(ctx);
            self.screenshot(ctx);
            return;
        }
        let narrow = ctx.screen_rect().width() < 900.0;
        if self.prefs.show_palette {
            egui::SidePanel::left("paleta").resizable(true).default_width(if narrow { 168.0 } else { 204.0 }).width_range(150.0..=320.0).show(ctx, |ui| {
                self.palette_panel(ui);
            });
        }
        if self.prefs.show_side && !narrow {
            egui::SidePanel::right("indice").resizable(true).default_width(210.0).width_range(150.0..=360.0).show(ctx, |ui| {
                self.side_panel(ui);
            });
        }
        self.refresh_hits();
        self.find_bar(ctx);
        egui::CentralPanel::default().frame(egui::Frame::default().fill(pal.page)).show(ctx, |ui| {
            self.cells_ui(ui, ctx);
        });
        assist::windows(self, ctx);
        self.prefs_window(ctx);
        self.pdf_dialog_window(ctx);
        self.confirm_dialog(ctx);
        self.update_title(ctx);
        self.track_window(ctx);
        self.plot_screenshot(ctx);
        self.startup_screenshots(ctx);
        self.screenshot(ctx);
    }
}

/// «s» si hacen falta para el plural.
fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// Triángulo de plegar: hacia la derecha si está plegado, hacia abajo si no.
fn fold_arrow(painter: &egui::Painter, c: egui::Pos2, s: f32, folded: bool, color: Color32) {
    let pts = if folded { vec![c + vec2(-0.6 * s, -s), c + vec2(0.9 * s, 0.0), c + vec2(-0.6 * s, s)] } else { vec![c + vec2(-s, -0.6 * s), c + vec2(s, -0.6 * s), c + vec2(0.0, 0.9 * s)] };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_grafica_cortada_se_guarda_sin_salirse() {
        let (size, ppp) = ([300, 200], 1.25);
        let image = egui::ColorImage::new(size, egui::Color32::RED);
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
        let cut = |r: Rect| visible_part(r, size, ppp).map(|r| image.region(&r, Some(ppp)).size);
        // La ventana mide 240 × 160 puntos.
        assert_eq!(visible_part(at(8.0, 8.0, 80.0, 40.0), size, ppp), Some(at(8.0, 8.0, 80.0, 40.0)));
        assert_eq!(cut(at(8.0, 8.0, 80.0, 40.0)), Some([100, 50]));
        assert_eq!(cut(at(0.0, 120.0, 80.0, 400.0)), Some([100, 50]));
        assert_eq!(cut(at(-40.0, -80.0, 80.0, 120.0)), Some([50, 50]));
        assert_eq!(cut(at(-10.0, -10.0, 900.0, 900.0)), Some(size));
        for r in [at(0.0, 160.0, 80.0, 40.0), at(0.0, 500.0, 80.0, 40.0), at(-90.0, 0.0, 80.0, 40.0)] {
            assert_eq!(cut(r), None);
        }
        // En los bordes, con cualquier escala.
        for k in 1..400 {
            let ppp = 0.5 + k as f32 / 137.0;
            if let Some(r) = visible_part(at(k as f32 * 0.37, k as f32 * 0.21, 500.0, 500.0), size, ppp) {
                let [w, h] = image.region(&r, Some(ppp)).size;
                assert!(w <= size[0] && h <= size[1]);
            }
        }
    }

    /// Los ajustes de versiones anteriores («dark») se leen como tema, y el tema nuevo
    /// se guarda y se vuelve a leer.
    /// La ventana se abre como se cerró, pero lo que no tenga sentido no se usa.
    #[test]
    fn la_ventana_recuerda_su_sitio() {
        let s = WindowState { maximized: true, size: [1200.0, 800.0], pos: Some([40.0, 30.0]), monitor: Some([1536.0, 1024.0]), max_size: Some([1536.0, 945.0]), max_pos: Some([-7.5, -7.5]) };
        assert_eq!(WindowState::from_json(&serde_json::to_string(&s).unwrap()), Some(s));
        // Lo guardado por versiones anteriores (sin la medida de maximizada) se sigue leyendo.
        let old = WindowState::from_json(r#"{"maximized":true,"size":[1200.0,800.0],"pos":[40.0,30.0],"monitor":[1536.0,1024.0]}"#).unwrap();
        assert_eq!(old, WindowState { max_size: None, max_pos: None, ..s });
        // Y una medida de maximizada sin sentido no se usa.
        let raro = WindowState::from_json(r#"{"maximized":true,"size":[1200.0,800.0],"pos":null,"monitor":null,"max_size":[5.0,5.0],"max_pos":[0.0,0.0]}"#).unwrap();
        assert_eq!((raro.max_size, raro.max_pos), (None, None));
        assert_eq!(s.safe_pos(), Some([40.0, 30.0]));
        // En una pantalla que ya no está (fuera de la de entonces), sin posición.
        let lejos = WindowState { pos: Some([3000.0, 30.0]), ..s };
        assert_eq!(lejos.safe_pos(), None);
        assert_eq!(WindowState::from_json(r#"{"maximized":false,"size":[-5.0,800.0],"pos":null,"monitor":null}"#), None);
        assert_eq!(WindowState::from_json("no es json"), None);
        // Los ajustes antiguos, sin «recent», se leen con la lista vacía.
        assert!(Prefs::from_json(r#"{"theme":"Dark"}"#).recent.is_empty());
    }

    #[test]
    fn los_ajustes_recuerdan_el_tema() {
        assert_eq!(Prefs::from_json(r#"{"dark":true,"math_size":21.0}"#).theme, ThemeMode::Dark);
        assert_eq!(Prefs::from_json(r#"{"dark":false}"#).theme, ThemeMode::Light);
        assert_eq!(Prefs::from_json("{}").theme, ThemeMode::System);
        assert_eq!(Prefs::from_json("no es json").theme, ThemeMode::System);
        for mode in ThemeMode::ALL {
            let p = Prefs { theme: mode, ..Prefs::default() };
            assert_eq!(Prefs::from_json(&serde_json::to_string(&p).unwrap()).theme, mode);
        }
    }
}

