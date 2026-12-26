//! Guion «azar» de las autopruebas: cientos de acciones al azar sobre la interfaz
//! (escribir expresiones bien y mal formadas, calcular, mover, duplicar y borrar celdas,
//! cambiar su tipo, deshacer, abrir y cerrar asistentes y la ayuda, cambiar el tema, pulsar
//! en cualquier sitio, «Parar»…) y, después de cada una, comprobaciones de que el programa
//! sigue entero. Sirve para encontrar fallos que nadie ha pensado en probar.
//!
//! La semilla se da con `INTEGRA_AZAR` (por defecto 1) y el número de acciones con
//! `INTEGRA_AZAR_N` (por defecto 600): la misma semilla repite la misma sesión.

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{self, vec2, Key, Modifiers, PointerButton, Pos2};
use integra_core::maxima;
use integra_core::notebook::Notebook;

use crate::app::App;
use crate::assist;
use crate::theme::ThemeMode;

/// Un paso pequeño (un fotograma) de una acción.
enum Micro {
    Events(Vec<egui::Event>, Modifiers),
    Wait(u32),
    Call(Box<dyn FnOnce(&mut App)>),
}

/// Lo que tiene que cumplirse siempre.
const INVARIANTS: [&str; 9] = [
    "el cuaderno siempre tiene celdas y una celda activa que existe",
    "nunca hay dos ventanas de diálogo a la vez",
    "el autocompletado, las gráficas y la cola son de celdas que existen",
    "guardado en memoria y vuelto a leer, el cuaderno es el mismo (.integra y .wxmx)",
    "guardado en un archivo y vuelto a abrir, el cuaderno es el mismo",
    "ningún cálculo se queda colgado: «Parar» lo detiene",
    "la ventana no se queda parada (ningún fotograma de más de 2 s)",
    "ningún error interno del programa",
    "la celda activa se ve (nunca queda dentro de una sección plegada)",
];

pub struct Azar {
    seed: u64,
    rng: u64,
    total: u32,
    done: u32,
    queue: VecDeque<Micro>,
    /// Fallos de cada comprobación (los primeros, con la acción que los provocó).
    fails: Vec<Vec<String>>,
    recent: VecDeque<String>,
    busy_frames: u32,
    stop_frames: Option<u32>,
    last_frame: Option<Instant>,
    worst_ms: u128,
    finishing: bool,
    file_checks: u32,
    screen: egui::Rect,
}

const GOOD: [&str; 44] = [
    "2+2",
    "x^2",
    "diff(sin(x)*x^2, x)",
    "integrate(x*e^x, x)",
    "integrate(1/(1+x^2), x, 0, 1)",
    "solve(x^2-5x+6=0, x)",
    "factor(x^4-1)",
    "expand((x+1)^5)",
    "limit(sin(x)/x, x, 0)",
    "taylor(cos(x), x, 0, 6)",
    "a: 3",
    "velocidad: 12.5",
    "f(x) := x^2+1",
    "f(2)",
    "matrix([1,2],[3,4])",
    "determinant(%)",
    "plot(sin(x), x, -pi, pi)",
    "plot([x^2, 2x], x, -2, 2)",
    "plot3d(x*y, [x,-1,1], [y,-1,1])",
    "sum(k^2, k, 1, 10)",
    "float(pi)",
    "bfloat(%pi)",
    "%",
    "%o1",
    "makelist(k^2, k, 1, 5)",
    "for i:1 thru 5 do print(i)",
    "lagrange([[1,1],[2,4],[3,9]])",
    "block([s:0], for k:1 thru 100 do s: s+k, s)",
    "100!",
    "kill(all)",
    "solve([x+y=3, x-y=1], [x,y])",
    "wxplot2d([x^2, 2x], [x,-2,2])$",
    "implicit(x^2+y^2=1, x, -2, 2, y, -2, 2)",
    "g(x) := if x > 0 then 1 else 2",
    "x: x+1",
    "integrate(e^(-x^2), x, minf, inf)",
    "partfrac(1/(x^2-1), x)",
    "sen(pi/6) + derivar(x^3, x)",
    "invert(matrix([2,1],[1,1]))",
    "sqrt(8) + 1/3",
    "points([[1,1],[2,4],[3,9]])",
    "parametric(cos(t), sin(t), t, 0, 2 pi)",
    "cspline([[0,0],[1,1],[2,0]])",
    "ratsimp((x^2-1)/(x-1))",
];

const BAD: [&str; 46] = [
    "(1+2",
    "2+*3",
    "integrat(x, x)",
    "]",
    "f(",
    "a:=",
    "1e999",
    "x^^2",
    ",,,",
    "\"sin cerrar",
    "/* comentario",
    "diff(",
    "sin()",
    "matrix([1,2],[3])",
    "solve(,x)",
    "∫∫",
    "%o999",
    "plot(1/0, x, 0, 1)",
    "\n\n",
    "    ",
    ";;;",
    "$",
    "ñandú: 3",
    "🙂",
    "a[1]: 2",
    "integrate(x^x, x)",
    "limit(1/x, x, 0)",
    "diff(f(x), x, -1)",
    "taylor(1/x, x, 0, 3)",
    "x^(1/0)",
    "0^0",
    "inf-inf",
    "1/0",
    "sqrt(-4)",
    "factor(0)",
    "invert(matrix([1,2],[2,4]))",
    "(((((((((((((((((((((x)))))))))))))))))))))",
    "sin(sin(sin(sin(sin(sin(sin(sin(x))))))))",
    "999999999999999999999^99",
    "2^3^4^5",
    "while true do 1",
    "block([i:0], while true do i: i+1)",
    "factor(2^67-1)",
    "f(x) := f(x)\nf(1)",
    "plot(x, x, 5, 5)",
    "sum(1/k, k, 1, 100000)",
];

/// Líneas del modo gráficas (también las raras: parámetros, implícitas, paramétricas, puntos).
const GRAPHS: [&str; 26] = [
    "x^2 - 1",
    "a*sin(b*x)",
    "y = m x + n",
    "x^2 + y^2 = 4",
    "x = 3",
    "(1, 2)",
    "[[0, 0], [1, 1], [2, 4]]",
    "[cos(t), sin(t)]",
    "[t, t^2, -2, 2]",
    "f(x) := x^3 - x",
    "f(x) + 1",
    "1/x",
    "tan(x)",
    "sin(1/x)",
    "a = 3",
    "sum(1/k, k, 1, 100000)",
    "tangente(x^2, a)",
    "tangente(1/x, 0)",
    "area(sin(x), 0, pi)",
    "trapecios(1/x, 0, 1, 4)",
    "simpson(x^2, 0, 1, 3)",
    "rectangulos(x, 0, 1, 1000)",
    "y < x^2",
    "x^2 + y^2 <= 4",
    "taylor(sin(x), 0, 5)",
    "taylor(exp(x), a, 3)",
];

const KEYS: [(Key, Modifiers); 38] = {
    const N: Modifiers = Modifiers::NONE;
    const S: Modifiers = Modifiers::SHIFT;
    const C: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    const A: Modifiers = Modifiers::ALT;
    [
        (Key::Enter, S),
        (Key::Enter, S),
        (Key::Enter, S),
        (Key::Enter, C),
        (Key::Enter, A),
        (Key::Enter, N),
        (Key::ArrowUp, A),
        (Key::ArrowDown, A),
        (Key::ArrowLeft, A),
        (Key::ArrowRight, A),
        (Key::G, C),
        (Key::Comma, C),
        (Key::Num1, C),
        (Key::Num2, C),
        (Key::Num3, C),
        (Key::Num4, C),
        (Key::Num5, C),
        (Key::Z, C),
        (Key::Z, C),
        (Key::Y, C),
        (Key::Space, C),
        (Key::Tab, N),
        (Key::Escape, N),
        (Key::Backspace, N),
        (Key::Delete, N),
        (Key::ArrowUp, N),
        (Key::ArrowDown, N),
        (Key::ArrowLeft, N),
        (Key::ArrowRight, N),
        (Key::Home, N),
        (Key::End, N),
        (Key::A, C),
        (Key::F1, N),
        (Key::R, C),
        (Key::N, C),
        (Key::S, C),
        (Key::O, C),
        (Key::P, C),
    ]
};

fn key(k: Key, pressed: bool, m: Modifiers) -> egui::Event {
    egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: m }
}

fn button(pos: Pos2, b: PointerButton, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: b, pressed, modifiers: Modifiers::NONE }
}

impl Azar {
    pub fn new() -> Azar {
        let seed = std::env::var("INTEGRA_AZAR").ok().and_then(|s| s.parse().ok()).unwrap_or(1u64);
        let total = std::env::var("INTEGRA_AZAR_N").ok().and_then(|s| s.parse().ok()).unwrap_or(600u32);
        Azar {
            seed,
            rng: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03,
            total,
            done: 0,
            queue: VecDeque::new(),
            fails: vec![Vec::new(); INVARIANTS.len()],
            recent: VecDeque::new(),
            busy_frames: 0,
            stop_frames: None,
            last_frame: None,
            worst_ms: 0,
            finishing: false,
            file_checks: 0,
            screen: egui::Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0)),
        }
    }

    fn next(&mut self) -> u64 {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }

    fn fail(&mut self, which: usize, detail: String) {
        if self.fails[which].len() < 3 {
            let recent: Vec<&str> = self.recent.iter().map(|s| s.as_str()).collect();
            self.fails[which].push(format!("acción {} (semilla {}): {detail} — últimas acciones: {}", self.done, self.seed, recent.join(" | ")));
        }
    }

    fn click(&mut self, pos: Pos2, b: PointerButton) {
        self.queue.push_back(Micro::Events(vec![egui::Event::PointerMoved(pos)], Modifiers::NONE));
        self.queue.push_back(Micro::Events(vec![button(pos, b, true)], Modifiers::NONE));
        self.queue.push_back(Micro::Events(vec![button(pos, b, false)], Modifiers::NONE));
        self.queue.push_back(Micro::Wait(1));
    }

    fn press(&mut self, k: Key, m: Modifiers) {
        self.queue.push_back(Micro::Events(vec![key(k, true, m)], m));
        self.queue.push_back(Micro::Events(vec![key(k, false, m)], m));
    }

    fn random_point(&mut self) -> Pos2 {
        let (w, h) = (self.screen.width().max(10.0) as usize, self.screen.height().max(10.0) as usize);
        egui::pos2(self.below(w) as f32, self.below(h) as f32)
    }

    fn mark_named(app: &App, name: &str) -> Option<Pos2> {
        app.marks.iter().find(|(n, _)| *n == name).map(|(_, r)| r.center())
    }

    /// Elige la acción siguiente y deja sus pasos en la cola.
    fn plan(&mut self, app: &App) -> String {
        // Con la pregunta de guardar delante, casi siempre se contesta.
        if app.pending.is_some() && self.chance(75) {
            let names = ["confirmar:guardar", "confirmar:no", "confirmar:cancelar"];
            let name = names[self.below(3)];
            if let Some(p) = Self::mark_named(app, name) {
                self.click(p, PointerButton::Primary);
                return format!("pulsar {name}");
            }
        }
        if app.assistant.is_some() && self.chance(35) {
            let name = if self.chance(60) { "asistente:calcular" } else { "asistente:cancelar" };
            if let Some(p) = Self::mark_named(app, name) {
                self.click(p, PointerButton::Primary);
                return format!("pulsar {name}");
            }
        }
        match self.below(100) {
            0..=24 => {
                // Escribir algo en la celda activa (a veces, borrando antes lo que hay).
                let i = app.active.min(app.cells.len().saturating_sub(1));
                let text: String = match self.below(10) {
                    0..=5 => GOOD[self.below(GOOD.len())].to_string(),
                    6..=8 => BAD[self.below(BAD.len())].to_string(),
                    _ => {
                        let alphabet: Vec<char> = "xyzabc0123456789+-*/^()[]{},;:=<>!%$.'\"\\ \n_#&|~πñ∞".chars().collect();
                        (0..1 + self.below(24)).map(|_| alphabet[self.below(alphabet.len())]).collect()
                    }
                };
                let clear = self.chance(60);
                let run = self.chance(55);
                let shown = text.replace('\n', "⏎");
                self.queue.push_back(Micro::Call(Box::new(move |a: &mut App| {
                    if let Some(c) = a.cells.get_mut(i) {
                        if clear || c.input.chars().count() > 300 {
                            c.input.clear();
                            c.stale = true;
                        }
                        let id = c.id;
                        a.active = i;
                        a.focus = Some((id, None));
                    }
                })));
                self.queue.push_back(Micro::Wait(2));
                self.queue.push_back(Micro::Events(vec![egui::Event::Text(text)], Modifiers::NONE));
                self.queue.push_back(Micro::Wait(1));
                if run {
                    self.press(Key::Enter, Modifiers::SHIFT);
                }
                format!("escribir «{shown}»{}", if run { " y Mayús+Intro" } else { "" })
            }
            25..=44 => {
                if self.chance(6) {
                    // Ctrl+C (Windows lo manda como «copiar», no como tecla)
                    let m = Modifiers { ctrl: true, command: true, shift: self.chance(30), ..Modifiers::NONE };
                    self.queue.push_back(Micro::Events(vec![egui::Event::Copy], m));
                    return "Ctrl+C".into();
                }
                let (k, m) = KEYS[self.below(KEYS.len())];
                let times = if matches!(k, Key::Backspace | Key::Delete | Key::ArrowLeft | Key::ArrowRight) { 1 + self.below(6) } else { 1 };
                for _ in 0..times {
                    self.press(k, m);
                }
                format!("tecla {}{}{}{}", if m.ctrl { "Ctrl+" } else { "" }, if m.shift { "Mayús+" } else { "" }, if m.alt { "Alt+" } else { "" }, k.name())
            }
            45..=64 => {
                // Pulsar un control de los que hay en pantalla.
                if app.marks.is_empty() {
                    return "nada".into();
                }
                let (name, rect) = app.marks[self.below(app.marks.len())];
                self.click(rect.center(), PointerButton::Primary);
                format!("pulsar «{name}»")
            }
            65..=76 => {
                let p = self.random_point();
                let b = if self.chance(20) { PointerButton::Secondary } else { PointerButton::Primary };
                self.click(p, b);
                if self.chance(10) {
                    self.click(p, b);
                }
                format!("clic {}en ({:.0}, {:.0})", if b == PointerButton::Secondary { "derecho " } else { "" }, p.x, p.y)
            }
            77..=80 => {
                // Arrastrar de un sitio a otro.
                let (a, b) = (self.random_point(), self.random_point());
                self.queue.push_back(Micro::Events(vec![egui::Event::PointerMoved(a)], Modifiers::NONE));
                self.queue.push_back(Micro::Events(vec![button(a, PointerButton::Primary, true)], Modifiers::NONE));
                for k in 1..=4 {
                    self.queue.push_back(Micro::Events(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 4.0))], Modifiers::NONE));
                }
                self.queue.push_back(Micro::Events(vec![button(b, PointerButton::Primary, false)], Modifiers::NONE));
                format!("arrastrar de ({:.0}, {:.0}) a ({:.0}, {:.0})", a.x, a.y, b.x, b.y)
            }
            81..=84 => {
                let p = self.random_point();
                let dy = (self.below(800) as f32) - 400.0;
                let zoom = self.chance(25);
                let m = if zoom { Modifiers { ctrl: true, command: true, ..Modifiers::NONE } } else { Modifiers::NONE };
                self.queue.push_back(Micro::Events(vec![egui::Event::PointerMoved(p)], Modifiers::NONE));
                self.queue.push_back(Micro::Events(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, dy), modifiers: m }], m));
                format!("rueda {dy:.0}{}", if zoom { " con Ctrl" } else { "" })
            }
            85..=88 => {
                let kinds = [
                    assist::Kind::Diff,
                    assist::Kind::Integrate,
                    assist::Kind::Limit,
                    assist::Kind::Taylor,
                    assist::Kind::Sum,
                    assist::Kind::Subst,
                    assist::Kind::PartFrac,
                    assist::Kind::Solve,
                    assist::Kind::System,
                    assist::Kind::FindRoot,
                    assist::Kind::Matrix,
                    assist::Kind::Plot,
                    assist::Kind::Parametric,
                    assist::Kind::Implicit,
                    assist::Kind::Points,
                    assist::Kind::Surface,
                ];
                let k = kinds[self.below(kinds.len())];
                self.queue.push_back(Micro::Call(Box::new(move |a: &mut App| a.open_assistant(k))));
                format!("abrir el asistente {k:?}")
            }
            89..=91 => {
                let mode = ThemeMode::ALL[self.below(3)];
                self.queue.push_back(Micro::Call(Box::new(move |a: &mut App| a.prefs.theme = mode)));
                format!("tema {}", mode.name())
            }
            92..=94 => {
                self.queue.push_back(Micro::Call(Box::new(|a: &mut App| a.stop_job())));
                "Parar".into()
            }
            95..=96 => {
                let undo = self.chance(60);
                self.queue.push_back(Micro::Call(Box::new(move |a: &mut App| if undo { a.undo_cells() } else { a.redo_cells() })));
                if undo { "deshacer".into() } else { "rehacer".into() }
            }
            97 => {
                let what = self.below(11);
                let pick = self.below(1000);
                // Para el modo gráficas: una línea buena, mala o de basura.
                let line: String = match self.below(4) {
                    0 => BAD[self.below(BAD.len())].to_string(),
                    1 => GRAPHS[self.below(GRAPHS.len())].to_string(),
                    2 => GOOD[self.below(GOOD.len())].to_string(),
                    _ => {
                        let alphabet: Vec<char> = "xyabt0123456789+-*/^()[]=,. ".chars().collect();
                        (0..1 + self.below(14)).map(|_| alphabet[self.below(alphabet.len())]).collect()
                    }
                };
                self.queue.push_back(Micro::Call(Box::new(move |a: &mut App| match what {
                    0 => a.show_help = !a.show_help,
                    1 => a.prefs.show_palette = !a.prefs.show_palette,
                    2 => a.prefs.show_side = !a.prefs.show_side,
                    3 => a.prefs.spanish_trig = !a.prefs.spanish_trig,
                    // Plegar o desplegar un título cualquiera, o todos.
                    4 | 5 => {
                        let n = a.cells.len();
                        let i = pick % n;
                        let folded = a.cells[i].folded;
                        a.set_folded(i, !folded);
                    }
                    6 => a.fold_all(true),
                    7 => a.fold_all(false),
                    // Modo gráficas: entrar o salir, y escribir una línea en la lista.
                    8 => a.set_graph_mode(!a.graph_mode),
                    9 => {
                        a.graphs.add_line(&line);
                        if a.graphs.lines.len() > 12 {
                            a.graphs.lines.remove(0);
                        }
                    }
                    _ => {
                        let n = a.graphs.lines.len();
                        if n > 0 {
                            a.graphs.lines.remove(pick % n);
                        }
                    }
                })));
                "cambiar paneles o ayuda, plegar o el modo gráficas".into()
            }
            98 => {
                self.queue.push_back(Micro::Call(Box::new(|a: &mut App| a.eval_all())));
                "calcular todo".into()
            }
            _ => {
                let name = crate::selftest::TEST_NOTEBOOKS[self.below(crate::selftest::TEST_NOTEBOOKS.len())];
                self.queue.push_back(Micro::Call(Box::new(move |a: &mut App| {
                    if a.pending.is_none() {
                        a.assistant = None;
                        crate::selftest::open_test_notebook(a, name);
                        a.dirty = false;
                    }
                })));
                format!("abrir el cuaderno de prueba {name}")
            }
        }
    }

    /// Comprueba que todo sigue en orden.
    fn verify(&mut self, app: &mut App) {
        // 0: celdas y celda activa
        if app.cells.is_empty() || app.active >= app.cells.len() {
            self.fail(0, format!("{} celdas, activa {}", app.cells.len(), app.active));
            return;
        }
        let ids: HashSet<u64> = app.cells.iter().map(|c| c.id).collect();
        if ids.len() != app.cells.len() {
            self.fail(0, "hay dos celdas con el mismo número interno".into());
        }
        // 1: ventanas
        let dialogs = usize::from(app.assistant.is_some()) + usize::from(app.show_about) + usize::from(app.pending.is_some()) + usize::from(app.show_prefs) + usize::from(app.pdf_dialog);
        if dialogs > 1 {
            self.fail(1, format!("asistente: {}, acerca de: {}, guardar: {}", app.assistant.is_some(), app.show_about, app.pending.is_some()));
        }
        // 2: referencias a celdas
        if let Some(c) = &app.completion {
            if !ids.contains(&c.cell) || c.items.is_empty() || c.sel >= c.items.len() {
                self.fail(2, "la lista de autocompletado es de una celda que ya no está (o está vacía)".into());
            }
        }
        if app.plots.keys().any(|(id, _)| !ids.contains(id)) {
            self.fail(2, "queda una gráfica de una celda borrada".into());
        }
        if app.queued.iter().any(|id| !ids.contains(id)) {
            self.fail(2, "queda en cola una celda borrada".into());
        }
        if app.picked.is_some_and(|(id, _)| !ids.contains(&id)) {
            self.fail(2, "queda elegido un resultado de una celda borrada".into());
        }
        // 8: la celda activa se ve
        if app.hidden().get(app.active) == Some(&true) {
            self.fail(8, format!("la celda activa ({}) está dentro de una sección plegada", app.active));
        }
        // 3: guardar y leer en memoria
        let nb = app.notebook();
        match Notebook::from_json(&nb.to_json()) {
            Ok(back) if back == nb => {}
            Ok(_) => self.fail(3, "el .integra leído no es igual al guardado".into()),
            Err(e) => self.fail(3, format!("el .integra guardado no se puede leer: {e}")),
        }
        if self.done.is_multiple_of(7) {
            let keep: Vec<bool> = app.cells.iter().map(|c| c.from_maxima).collect();
            let cells = maxima::convert_cells(&nb, &keep);
            let zip = maxima::to_wxmx(&cells);
            match Notebook::from_file_bytes("azar.wxmx", &zip) {
                Ok(back) => {
                    // Lo que vuelve, guardado otra vez, tiene que quedarse como está.
                    let again = Notebook::from_file_bytes("azar.wxmx", &maxima::to_wxmx(&maxima::convert_cells(&back, &vec![true; back.cells.len()])));
                    if again.as_ref().ok() != Some(&back) {
                        self.fail(3, "un .wxmx guardado, abierto y guardado otra vez cambia".into());
                    }
                }
                Err(e) => self.fail(3, format!("el .wxmx guardado no se puede leer: {e}")),
            }
            let wxm = maxima::to_wxm(&cells);
            if Notebook::from_file_text("azar.wxm", &wxm).is_err() {
                self.fail(3, "el .wxm guardado no se puede leer".into());
            }
        }
    }

    /// Guarda en un archivo de verdad, lo vuelve a abrir y compara.
    fn file_round_trip(&mut self, app: &mut App) {
        let Some(dir) = app.report_path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())) else { return };
        if app.pending.is_some() {
            return;
        }
        self.file_checks += 1;
        let before = app.notebook();
        let path: PathBuf = dir.join(format!("azar-{}.integra", self.seed));
        app.assistant = None;
        if let Err(e) = app.save_to(&path) {
            self.fail(4, format!("no se pudo guardar: {e}"));
            return;
        }
        app.open_path(&path);
        if app.notebook() != before {
            self.fail(4, "el cuaderno abierto no es el que se guardó".into());
        }
        // Que el guardado automático no escriba luego en este archivo de prueba.
        app.path = None;
        app.dirty = false;
    }

    /// Un fotograma del guion. Devuelve `true` cuando ha terminado.
    pub fn step(&mut self, app: &mut App, raw: &mut egui::RawInput) -> bool {
        if let Some(r) = raw.screen_rect {
            self.screen = r;
        }
        if let Some(t) = self.last_frame.replace(Instant::now()) {
            let ms = t.elapsed().as_millis();
            if ms > self.worst_ms {
                self.worst_ms = ms;
            }
            if ms > 2000 {
                self.fail(6, format!("un fotograma tardó {ms} ms"));
            }
        }
        if self.finishing {
            // Al final: parar lo que quede y esperar a que acabe.
            if !app.busy() {
                return true;
            }
            self.busy_frames += 1;
            if self.busy_frames == 1 {
                app.stop_job();
            }
            if self.busy_frames > 900 {
                self.fail(5, "al terminar, el cálculo no acaba ni con «Parar»".into());
                return true;
            }
            return false;
        }
        match self.queue.pop_front() {
            Some(Micro::Events(ev, m)) => {
                raw.modifiers = m;
                raw.events.extend(ev);
            }
            Some(Micro::Wait(n)) => {
                if n > 1 {
                    self.queue.push_front(Micro::Wait(n - 1));
                }
            }
            Some(Micro::Call(f)) => f(app),
            None => {
                self.verify(app);
                if self.done > 0 && self.done.is_multiple_of(60) {
                    self.file_round_trip(app);
                }
                if self.done >= self.total {
                    self.finishing = true;
                    self.busy_frames = 0;
                    return false;
                }
                self.done += 1;
                let what = self.plan(app);
                self.recent.push_back(what);
                if self.recent.len() > 6 {
                    self.recent.pop_front();
                }
            }
        }
        // Mientras se ejecutan los pasos de una acción también se vigila el cálculo.
        if app.busy() {
            self.busy_frames += 1;
            if let Some(n) = &mut self.stop_frames {
                *n += 1;
                if *n == 720 {
                    let running = app.job.as_ref().and_then(|j| j.remaining.front().copied()).and_then(|id| app.cells.iter().find(|c| c.id == id)).map(|c| c.input.clone()).unwrap_or_default();
                    self.fail(5, format!("«Parar» no detiene: {running}"));
                }
            } else if self.busy_frames > 420 {
                app.stop_job();
                self.stop_frames = Some(0);
            }
        } else {
            self.busy_frames = 0;
            self.stop_frames = None;
        }
        false
    }

    /// Resultado para el informe: (nombre, bien o mal, detalles).
    pub fn results(&mut self, app: &App) -> Vec<(String, bool, Vec<String>)> {
        // 7: errores internos (los deja escritos el aviso de pánico)
        if let Some(p) = app.report_path.as_ref().map(|p| p.with_extension("panico.txt")) {
            if let Ok(text) = std::fs::read_to_string(p) {
                self.fails[7].push(text.lines().take(4).collect::<Vec<_>>().join(" "));
            }
        }
        let mut out: Vec<(String, bool, Vec<String>)> = INVARIANTS.iter().enumerate().map(|(k, name)| (name.to_string(), self.fails[k].is_empty(), self.fails[k].clone())).collect();
        out.push((format!("{} acciones al azar con la semilla {} ({} veces guardado y abierto; fotograma más lento: {} ms)", self.done, self.seed, self.file_checks, self.worst_ms), true, Vec::new()));
        out
    }
}
