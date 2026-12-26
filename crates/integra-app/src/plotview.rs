//! Gráficas dentro del cuaderno, interactivas: arrastrar mueve la vista, Ctrl+rueda (o el
//! pellizco) acerca y aleja alrededor del ratón, doble clic vuelve al encuadre de partida,
//! y al pasar el ratón se ven las coordenadas y el valor de cada función.

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke};
use integra_core::numeric;
use crate::raster::{self, Prim};
use integra_core::complejas;
use integra_core::plot::{self, Curve, PlotSpec, Scale, Style};

use crate::theme::Palette;

type FieldCache = (usize, Vec<(f64, f64, f64, f64)>);
type ContourCache = (usize, Vec<plot::ContourLevel>);

/// Mapa de calor o coloreado de dominio ya calculado: una rejilla de colores.
#[derive(Clone)]
struct ImageCache {
    nx: usize,
    ny: usize,
    colors: Vec<Color32>,
    /// Encuadre con el que se calculó.
    frame: (f64, f64, f64, f64),
    /// Intervalo de la barra de colores (mapas de calor).
    range: Option<(f64, f64, Scale)>,
    /// Si tardó en calcularse: cómo va la versión fina.
    later: Option<Later>,
}

/// La versión fina de una imagen lenta: se calcula en otro hilo cuando la gráfica lleva un
/// momento quieta.
#[derive(Clone)]
struct Later {
    curve: usize,
    since: std::time::Instant,
    result: Option<std::sync::Arc<std::sync::Mutex<Option<Vec<Color32>>>>>,
}

fn refine(im: &mut ImageCache, spec: &PlotSpec, ctx: &egui::Context) {
    const STILL: std::time::Duration = std::time::Duration::from_millis(250);
    let Some(later) = &mut im.later else { return };
    if let Some(slot) = &later.result {
        let done = slot.lock().ok().and_then(|mut r| r.take());
        if let Some(colors) = done {
            im.colors = colors;
            im.later = None;
        }
        return;
    }
    let still = later.since.elapsed();
    if still < STILL {
        ctx.request_repaint_after(STILL - still);
        return;
    }
    let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
    later.result = Some(slot.clone());
    let (c, st, frame, nx, ny, ctx) = (spec.curves[later.curve].clone(), spec.style(later.curve), im.frame, im.nx, im.ny, ctx.clone());
    std::thread::spawn(move || {
        let Some(fine) = sample_image(&c, &st, frame, 2 * nx, 2 * ny) else { return };
        if let Ok(mut r) = slot.lock() {
            *r = Some(halve(&fine.colors, nx, ny));
        }
        ctx.request_repaint();
    });
}

#[derive(Clone)]
pub struct PlotView {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    home: (f64, f64, f64, f64),
    /// Encuadre con el que se calcularon los puntos, y los puntos de cada curva.
    key: (f64, f64, f64, f64, u32),
    samples: Vec<Vec<Vec<(f64, f64)>>>,
    fields: Vec<FieldCache>,
    contours: Vec<ContourCache>,
    images: Vec<ImageCache>,
    /// Tamaño en puntos de cada casilla de los mapas de color.
    pixel: f32,
    /// Se dibuja para un PDF o un SVG.
    document: bool,
    equal_aspect: bool,
    aspect_done: bool,
    /// 3D: giro alrededor del eje vertical, elevación (radianes), zoom y la escena 3D.
    yaw: f32,
    pitch: f32,
    zoom3d: f32,
    surface: Option<Scene3D>,
    /// Esquina de la leyenda (0 arriba a la derecha, 1 arriba a la izquierda, 2 abajo a la
    /// derecha, 3 abajo a la izquierda): la que tape menos curva.
    legend_corner: usize,
}

type P3 = (f32, f32, f32);

/// Cara de una superficie (3 o 4 vértices), ya con luz.
#[derive(Clone)]
struct Face {
    p: [P3; 4],
    colors: [Color32; 4],
    corners: usize,
    edge: Option<Color32>,
}

#[derive(Clone)]
struct Segment {
    a: P3,
    b: P3,
    color: Color32,
    half: f32,
}

/// Escena 3D ya calculada: caras, tramos de curva y puntos en coordenadas de la caja.
#[derive(Clone)]
struct Scene3D {
    faces: Vec<Face>,
    segs: Vec<Segment>,
    dots: Vec<(P3, Color32, f32)>,
    min: [f64; 3],
    max: [f64; 3],
    z_box: f32,
    /// Escala de la barra de colores (si algo va coloreado por alturas).
    bar: Option<Scale>,
    prefix: &'static str,
    /// Color de cada figura en la leyenda.
    marks: Vec<Color32>,
    /// Cuánto se adelanta una curva para que no la tapen las caras en las que se apoya.
    lift: f32,
    /// Lo que ocupa a los lados y hacia arriba, se gire como se gire en horizontal.
    reach: (f32, f32),
}

impl Scene3D {
    /// Medio lado de la caja en el eje `k` (el mayor de los tres mide 1).
    fn side(&self, k: usize) -> f32 {
        ((self.max[k] - self.min[k]) / (0..3).map(|j| self.max[j] - self.min[j]).fold(1e-12, f64::max)) as f32
    }
}

const YAW: f32 = -0.75;
const PITCH: f32 = 0.55;

fn sample(spec: &PlotSpec, c: &Curve, x0: f64, x1: f64, y0: f64, y1: f64, n: usize) -> Vec<Vec<(f64, f64)>> {
    match c {
        Curve::Function { expr, var, .. } => plot::sample_function(expr, var, x0, x1, n),
        Curve::Parametric { x, y, var, t0, t1, .. } => plot::sample_parametric(x, y, var, *t0, *t1, n.max(400)),
        Curve::Points { pts, .. } => vec![pts.clone()],
        Curve::Implicit { expr, xvar, yvar, .. } => {
            let _ = spec;
            plot::sample_implicit(expr, xvar, yvar, x0, x1, y0, y1, 90)
        }
        Curve::Surface { .. } | Curve::ParametricSurface { .. } | Curve::Parametric3D { .. } | Curve::Points3D { .. } | Curve::VectorField { .. } | Curve::Contour { .. } | Curve::Density { .. } | Curve::Domain { .. } | Curve::Implicit3D { .. } => vec![],
    }
}

impl PlotView {
    pub fn is_3d(&self) -> bool {
        self.surface.is_some()
    }

    /// ¿Se ha girado desde la vista de partida?
    pub fn turned(&self) -> bool {
        (self.yaw - YAW).abs() > 0.05 || (self.pitch - PITCH).abs() > 0.05
    }

    pub fn new(spec: &PlotSpec) -> PlotView {
        let (x0, x1) = (spec.x0, spec.x1);
        let (y0, y1) = match spec.y_range {
            Some(r) => r,
            None if spec.curves.iter().any(|c| c.is_3d()) => (x0, x1),
            None => {
                let mut segs = Vec::new();
                for c in &spec.curves {
                    if !matches!(c, Curve::Implicit { .. }) {
                        segs.extend(sample(spec, c, x0, x1, -1.0, 1.0, 300));
                    }
                }
                if segs.is_empty() {
                    (x0, x1)
                } else {
                    plot::auto_y_range(&segs)
                }
            }
        };
        let ratio = ((x1 - x0) / (y1 - y0)).abs();
        let equal_aspect = spec.equal || !spec.curves.is_empty() && spec.curves.iter().all(|c| matches!(c, Curve::Parametric { .. } | Curve::Implicit { .. } | Curve::Contour { .. })) && (0.5..=2.0).contains(&ratio);
        let surface = build_scene_3d(spec, x0, x1, y0, y1);
        PlotView { x0, x1, y0, y1, home: (x0, x1, y0, y1), key: (0.0, 0.0, 0.0, 0.0, 0), samples: Vec::new(), fields: Vec::new(), contours: Vec::new(), images: Vec::new(), pixel: 2.0, document: false, equal_aspect, aspect_done: false, yaw: YAW, pitch: PITCH, zoom3d: 1.0, surface, legend_corner: 0 }
    }

    /// Dónde está la leyenda (autopruebas).
    pub fn legend_corner(&self) -> usize {
        self.legend_corner
    }

    fn reset(&mut self) {
        (self.x0, self.x1, self.y0, self.y1) = self.home;
    }

    fn zoom(&mut self, factor: f64, cx: f64, cy: f64) {
        self.x0 = cx + (self.x0 - cx) * factor;
        self.x1 = cx + (self.x1 - cx) * factor;
        self.y0 = cy + (self.y0 - cy) * factor;
        self.y1 = cy + (self.y1 - cy) * factor;
    }
}

/// Paso «redondo» (1, 2 o 5 por una potencia de 10) para unas `n` divisiones.
pub(crate) fn nice_step(range: f64, n: f64) -> f64 {
    let raw = range / n;
    let p = 10f64.powf(raw.abs().log10().floor());
    let m = raw / p;
    let k = if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    };
    k * p
}

pub(crate) fn tick_label(v: f64, step: f64) -> String {
    if v.abs() < step * 1e-6 {
        return "0".into();
    }
    if v.abs() >= 1e6 || v.abs() < 1e-4 {
        return format!("{v:.2e}");
    }
    let decimals = (-step.log10().floor()).max(0.0) as usize;
    let s = format!("{:.*}", decimals, v);
    s.replace('-', "−")
}

fn height_color(t: f32) -> [f32; 3] {
    Scale::Height.color(t)
}

fn rgb(c: [f32; 3]) -> Color32 {
    Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
}

fn with_alpha(c: Color32, alpha: Option<f32>) -> Color32 {
    match alpha {
        Some(a) if a < 1.0 => Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8),
        _ => c,
    }
}

/// Paleta con el fondo que pide la gráfica (los textos, claros u oscuros según el fondo).
fn themed(spec: &PlotSpec, pal: &Palette) -> Option<Palette> {
    let [r, g, b] = spec.background?;
    let dark = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 <= 128.0;
    let mut p = if dark == pal.dark { pal.clone() } else { Palette::of(dark) };
    p.plot_bg = Color32::from_rgb(r, g, b);
    Some(p)
}

fn bounds_3d(pts: impl Iterator<Item = (f64, f64, f64)>) -> (f64, f64, f64, f64, f64, f64) {
    let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut z0, mut z1) = (f64::INFINITY, f64::NEG_INFINITY);
    for (x, y, z) in pts {
        if x.is_finite() && y.is_finite() && z.is_finite() {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            z0 = z0.min(z);
            z1 = z1.max(z);
        }
    }
    let fix = |a: f64, b: f64| -> (f64, f64) {
        if !a.is_finite() || !b.is_finite() {
            (-1.0, 1.0)
        } else if (b - a).abs() < 1e-12 {
            (a - 1.0, b + 1.0)
        } else {
            (a, b)
        }
    };
    let (x0, x1) = fix(x0, x1);
    let (y0, y1) = fix(y0, y1);
    let (z0, z1) = fix(z0, z1);
    (x0, x1, y0, y1, z0, z1)
}

/// Lo que se dibuja de una curva o superficie, en sus coordenadas.
enum Raw {
    Grid { n: usize, pts: Vec<(f64, f64, f64)> },
    Tris(Vec<plot::Tri>),
    Lines(Vec<Vec<(f64, f64, f64)>>),
    Dots(Vec<(f64, f64, f64)>),
}

const LIGHT: P3 = (0.4193, -0.5241, 0.7412);

/// Color con luz: difusa por las dos caras y un brillo suave.
fn lit(base: [f32; 3], normal: P3, alpha: Option<f32>) -> Color32 {
    let d = (normal.0 * LIGHT.0 + normal.1 * LIGHT.1 + normal.2 * LIGHT.2).abs();
    let shade = 0.50 + 0.50 * d;
    // El negro se queda negro: sin brillo.
    let shine = if base[0] + base[1] + base[2] < 0.05 { 0.0 } else { 0.22 * d.powi(28) };
    with_alpha(rgb(base.map(|v| (v * shade + shine).min(1.0))), alpha)
}

fn cross(u: P3, v: P3) -> P3 {
    let n = (u.1 * v.2 - u.2 * v.1, u.2 * v.0 - u.0 * v.2, u.0 * v.1 - u.1 * v.0);
    let m = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt();
    if m > 1e-9 { (n.0 / m, n.1 / m, n.2 / m) } else { (0.0, 0.0, 1.0) }
}

fn finite3(p: &(f64, f64, f64)) -> bool {
    p.0.is_finite() && p.1.is_finite() && p.2.is_finite()
}

/// Tubo de radio `r` alrededor de una curva. El marco se transporta de un punto al siguiente
/// sin girar sobre la curva, así que el tubo no se retuerce ni donde la curva es recta.
fn tube(pts: &[P3], r: f32, color: &dyn Fn(usize) -> [f32; 3], alpha: Option<f32>) -> Vec<Face> {
    const SIDES: usize = 18;
    let minus = |a: P3, b: P3| (a.0 - b.0, a.1 - b.1, a.2 - b.2);
    let dot = |a: P3, b: P3| a.0 * b.0 + a.1 * b.1 + a.2 * b.2;
    let mut rings: Vec<([P3; SIDES], [Color32; SIDES])> = Vec::with_capacity(pts.len());
    let mut n: P3 = (0.0, 0.0, 0.0);
    for i in 0..pts.len() {
        let d = minus(pts[(i + 1).min(pts.len() - 1)], pts[i.saturating_sub(1)]);
        let m = dot(d, d).sqrt();
        if m < 1e-9 {
            continue;
        }
        let d = (d.0 / m, d.1 / m, d.2 / m);
        if rings.is_empty() {
            n = if d.2.abs() < 0.9 { (0.0, 0.0, 1.0) } else { (1.0, 0.0, 0.0) };
        }
        let k = dot(n, d);
        n = (n.0 - k * d.0, n.1 - k * d.1, n.2 - k * d.2);
        let m = dot(n, n).sqrt().max(1e-9);
        n = (n.0 / m, n.1 / m, n.2 / m);
        let b = cross(d, n);
        let normals: [P3; SIDES] = std::array::from_fn(|k| {
            let (sin, cos) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            (n.0 * cos + b.0 * sin, n.1 * cos + b.1 * sin, n.2 * cos + b.2 * sin)
        });
        let (p, c) = (pts[i], color(i));
        rings.push((normals.map(|v| (p.0 + v.0 * r, p.1 + v.1 * r, p.2 + v.2 * r)), normals.map(|v| lit(c, v, alpha))));
    }
    let mut out = Vec::with_capacity(rings.len() * SIDES);
    for w in rings.windows(2) {
        for k in 0..SIDES {
            let q = (k + 1) % SIDES;
            out.push(Face { p: [w[0].0[k], w[0].0[q], w[1].0[q], w[1].0[k]], colors: [w[0].1[k], w[0].1[q], w[1].1[q], w[1].1[k]], corners: 4, edge: None });
        }
    }
    out
}

/// Escena con todas las figuras 3D de la gráfica, a la misma escala.
fn build_scene_3d(spec: &PlotSpec, x0: f64, x1: f64, y0: f64, y1: f64) -> Option<Scene3D> {
    if !spec.curves.iter().any(|c| c.is_3d()) {
        return None;
    }
    let raws: Vec<Raw> = spec
        .curves
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let n = if spec.style(k).smooth { 72 } else { 44 };
            match c {
                Curve::Surface { expr, xvar, yvar, .. } => {
                    let z = plot::sample_surface(expr, xvar, yvar, x0, x1, y0, y1, n);
                    let at = |a: f64, b: f64, i: usize| a + (b - a) * i as f64 / n as f64;
                    Raw::Grid { n, pts: z.into_iter().enumerate().map(|(i, z)| (at(x0, x1, i % (n + 1)), at(y0, y1, i / (n + 1)), z)).collect() }
                }
                Curve::ParametricSurface { x, y, z, uvar, vvar, u0, u1, v0, v1, .. } => Raw::Grid { n, pts: plot::sample_parametric_surface(x, y, z, uvar, vvar, *u0, *u1, *v0, *v1, n) },
                Curve::Implicit3D { expr, vars, min, max, .. } => Raw::Tris(plot::sample_implicit3d(expr, vars, *min, *max, 34)),
                Curve::Parametric3D { x, y, z, var, t0, t1, .. } => Raw::Lines(plot::sample_parametric_3d(x, y, z, var, *t0, *t1, 600)),
                Curve::Points3D { pts, joined: false, .. } => Raw::Dots(pts.clone()),
                Curve::Points3D { pts, .. } => Raw::Lines(vec![pts.clone()]),
                _ => Raw::Dots(vec![]),
            }
        })
        .collect();
    // Caja y escala. z = f(x, y) sola se estira para llenar la caja; lo demás, a la misma
    // escala en los tres ejes.
    let graph = matches!(spec.curves.as_slice(), [Curve::Surface { .. }]);
    let (min, max) = if let (true, [Raw::Grid { pts, .. }]) = (graph, raws.as_slice()) {
        let mut v: Vec<f64> = pts.iter().map(|p| p.2).filter(|v| v.is_finite()).collect();
        v.sort_by(f64::total_cmp);
        let (z0, z1) = if v.is_empty() {
            (-1.0, 1.0)
        } else {
            let k = v.len() / 100;
            let (a, b) = (v[k], v[v.len() - 1 - k]);
            if (b - a).abs() < 1e-12 { (a - 1.0, b + 1.0) } else { (a, b) }
        };
        ([x0, y0, z0], [x1, y1, z1])
    } else {
        // (una superficie implícita ocupa la caja que se le ha dado)
        let boxes = spec.curves.iter().filter_map(|c| match c {
            Curve::Implicit3D { min, max, .. } => Some([(min[0], min[1], min[2]), (max[0], max[1], max[2])]),
            _ => None,
        });
        let pts = raws.iter().flat_map(|r| match r {
            Raw::Grid { pts, .. } | Raw::Dots(pts) => pts.clone(),
            Raw::Lines(v) => v.iter().flatten().copied().collect(),
            Raw::Tris(_) => vec![],
        });
        let (a, b, c, d, e, f) = bounds_3d(pts.chain(boxes.flatten()));
        ([a, c, e], [b, d, f])
    };
    let mid: [f64; 3] = std::array::from_fn(|k| 0.5 * (min[k] + max[k]));
    let half = (0..3).map(|k| 0.5 * (max[k] - min[k])).fold(1e-12, f64::max);
    let norm = |p: &(f64, f64, f64)| -> P3 {
        if !finite3(p) {
            return (f32::NAN, f32::NAN, f32::NAN);
        }
        if graph {
            let u = |v: f64, k: usize| ((v - mid[k]) / (0.5 * (max[k] - min[k]))) as f32;
            return (u(p.0, 0), u(p.1, 1), (u(p.2, 2) * 0.75).clamp(-0.9, 0.9));
        }
        (((p.0 - mid[0]) / half) as f32, ((p.1 - mid[1]) / half) as f32, ((p.2 - mid[2]) / half) as f32)
    };
    let height = |z: f64| ((z - min[2]) / (max[2] - min[2])) as f32;
    let mut s = Scene3D { faces: vec![], segs: vec![], dots: vec![], min, max, z_box: if graph { 0.75 } else { ((max[2] - min[2]) / (2.0 * half)) as f32 + 0.02 }, bar: None, prefix: if graph { "z = " } else { "" }, marks: vec![], lift: 0.0, reach: (0.1, 0.1) };
    for (k, raw) in raws.iter().enumerate() {
        let st = spec.style(k);
        let flat = st.color.map(|c| c.map(|v| v as f32 / 255.0));
        let scale = st.scale.unwrap_or_default();
        let base = |z: f64| flat.unwrap_or_else(|| scale.color(height(z)));
        s.marks.push(rgb(flat.unwrap_or_else(|| scale.color(0.6))));
        let by_height = flat.is_none() && (matches!(raw, Raw::Grid { .. } | Raw::Tris(_)) || st.scale.is_none());
        if by_height && s.bar.is_none() {
            s.bar = Some(scale);
        }
        match raw {
            Raw::Grid { n, pts } => {
                let n = *n;
                let v: Vec<P3> = pts.iter().map(&norm).collect();
                let id = |i: usize, j: usize| j * (n + 1) + i;
                let minus = |a: P3, b: P3| (a.0 - b.0, a.1 - b.1, a.2 - b.2);
                // Normal en cada vértice con sus vecinos.
                let colors: Vec<Color32> = (0..v.len())
                    .map(|q| {
                        let (i, j) = (q % (n + 1), q / (n + 1));
                        let near = |a: usize, b: usize| if v[a].0.is_finite() && v[a].2.is_finite() { a } else { b };
                        let (l, r) = (near(id(i.saturating_sub(1), j), q), near(id((i + 1).min(n), j), q));
                        let (d, u) = (near(id(i, j.saturating_sub(1)), q), near(id(i, (j + 1).min(n)), q));
                        lit(base(pts[q].2), cross(minus(v[r], v[l]), minus(v[u], v[d])), st.alpha)
                    })
                    .collect();
                for j in 0..n {
                    for i in 0..n {
                        let q = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
                        if q.iter().any(|&a| !(v[a].0.is_finite() && v[a].1.is_finite() && v[a].2.is_finite())) {
                            continue;
                        }
                        let c = colors[q[0]];
                        let edge = (!st.smooth).then(|| c.gamma_multiply(1.0)).map(|c| Color32::from_rgba_premultiplied((c.r() as f32 * 0.72) as u8, (c.g() as f32 * 0.72) as u8, (c.b() as f32 * 0.72) as u8, c.a()));
                        s.faces.push(Face { p: q.map(|a| v[a]), colors: q.map(|a| colors[a]), corners: 4, edge });
                    }
                }
            }
            Raw::Tris(ts) => {
                for t in ts {
                    let p = t.map(|(p, _)| norm(&(p[0], p[1], p[2])));
                    let c = t.map(|(p, m)| lit(base(p[2]), (m[0] as f32, m[1] as f32, m[2] as f32), st.alpha));
                    s.faces.push(Face { p: [p[0], p[1], p[2], p[2]], colors: [c[0], c[1], c[2], c[2]], corners: 3, edge: None });
                }
            }
            Raw::Lines(v) => {
                let half = st.width.unwrap_or(2.7) / 2.0;
                if st.tube {
                    for seg in v {
                        let pts: Vec<P3> = seg.iter().map(&norm).filter(|p| p.0.is_finite() && p.1.is_finite() && p.2.is_finite()).collect();
                        let total = pts.len().max(2) - 1;
                        let color = |i: usize| match (flat, st.scale) {
                            (Some(c), _) => c,
                            (None, Some(sc)) => sc.color(i as f32 / total as f32),
                            _ => scale.color((pts[i].2 / s.z_box.max(1e-6)) * 0.5 + 0.5),
                        };
                        s.faces.extend(tube(&pts, st.width.unwrap_or(10.0) * 0.005, &color, st.alpha));
                    }
                    continue;
                }
                for seg in v {
                    let total = seg.len().max(2) - 1;
                    for (i, w) in seg.windows(2).enumerate() {
                        if !finite3(&w[0]) || !finite3(&w[1]) {
                            continue;
                        }
                        // Con una escala puesta a mano, el degradado va a lo largo de la curva.
                        let c = match (flat, st.scale) {
                            (Some(c), _) => c,
                            (None, Some(sc)) => sc.color(i as f32 / total as f32),
                            _ => base(0.5 * (w[0].2 + w[1].2)).map(|v| v * 0.94),
                        };
                        s.segs.push(Segment { a: norm(&w[0]), b: norm(&w[1]), color: with_alpha(rgb(c), st.alpha), half });
                    }
                }
            }
            Raw::Dots(v) => {
                for p in v.iter().filter(|p| finite3(p)) {
                    s.dots.push((norm(p), with_alpha(rgb(base(p.2)), st.alpha), st.width.unwrap_or(6.0) / 2.0));
                }
            }
        }
    }
    let ends = s.faces.iter().flat_map(|f| f.p).chain(s.segs.iter().flat_map(|g| [g.a, g.b])).chain(s.dots.iter().map(|d| d.0));
    s.reach = ends.fold(s.reach, |(a, u), p| {
        let r = (p.0 * p.0 + p.1 * p.1).sqrt();
        (a.max(r), u.max(p.2.abs() * PITCH.cos() + r * PITCH.sin()))
    });
    // Medio lado de las caras más grandes (el 10 % mayor).
    let mut size: Vec<f32> = s.faces.iter().map(|f| ((f.p[0].0 - f.p[2].0).powi(2) + (f.p[0].1 - f.p[2].1).powi(2) + (f.p[0].2 - f.p[2].2).powi(2)).sqrt()).collect();
    size.sort_by(f32::total_cmp);
    s.lift = size.get(size.len() * 9 / 10).copied().unwrap_or(0.0) * 0.8 + 0.01;
    Some(s)
}

/// Marca de una malla que en realidad es una imagen de `nx` + 1 puntos de ancho (los colores
/// de sus vértices, de abajo arriba). El PDF y el SVG la guardan como imagen.
const IMAGE_MARK: u64 = 0x1_4E7E_6000_0000;

/// Si la malla es una imagen, su ancho y su alto en puntos y los colores RGBA de arriba abajo.
pub fn mesh_image(mesh: &egui::epaint::Mesh) -> Option<(usize, usize, Vec<u8>)> {
    let egui::TextureId::User(id) = mesh.texture_id else { return None };
    let w = id.checked_sub(IMAGE_MARK).filter(|w| *w < 1 << 20)? as usize + 1;
    let h = mesh.vertices.len() / w;
    let mut out = Vec::with_capacity(w * h * 4);
    for row in mesh.vertices.chunks(w).rev() {
        out.extend(row.iter().flat_map(|v| v.color.to_srgba_unmultiplied()));
    }
    Some((w, h, out))
}

/// Añade un segmento grueso en espacio de pantalla al `Mesh` compartido (para aristas o curvas 3D).
fn push_line_quad(mesh: &mut egui::epaint::Mesh, a: Pos2, b: Pos2, half_w: f32, color: Color32) {
    let d = b - a;
    let len = d.length();
    if len < 1e-4 {
        return;
    }
    let n = vec2(-d.y / len * half_w, d.x / len * half_w);
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(a + n, color);
    mesh.colored_vertex(a - n, color);
    mesh.colored_vertex(b - n, color);
    mesh.colored_vertex(b + n, color);
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

fn push_disc(mesh: &mut egui::epaint::Mesh, p: Pos2, r: f32, color: Color32) {
    let base = mesh.vertices.len() as u32;
    let n = 14u32;
    mesh.colored_vertex(p, color);
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(p + vec2(a.cos(), a.sin()) * r, color);
        mesh.add_triangle(base, base + 1 + i, base + 1 + (i + 1) % n);
    }
}

/// Barra vertical de colores (arriba, el valor más alto).
fn paint_bar(painter: &egui::Painter, bar: Rect, scale: Scale) {
    let steps = 32;
    for k in 0..steps {
        let t = k as f32 / steps as f32;
        let r = Rect::from_min_size(pos2(bar.left(), bar.top() + bar.height() * t), vec2(bar.width(), bar.height() / steps as f32 + 0.5));
        painter.rect_filled(r, 0.0, rgb(scale.color(1.0 - t)));
    }
}

/// Colores de un mapa de calor o de un coloreado de dominio con el encuadre de `v`. En pantalla,
/// si la función se calcula deprisa, con el doble de puntos por lado y la media de los vecinos:
/// los bordes salen suaves y dibujarlo cuesta lo mismo. Si tarda, eso se deja para `refine`.
fn build_image(c: &Curve, k: usize, st: &Style, v: &PlotView, area: Rect) -> Option<ImageCache> {
    let nx = ((area.width() / v.pixel) as usize).clamp(40, 1400);
    let ny = ((area.height() / v.pixel) as usize).clamp(30, 900);
    let frame = (v.x0, v.x1, v.y0, v.y1);
    let start = std::time::Instant::now();
    let image = sample_image(c, st, frame, nx, ny)?;
    let took = start.elapsed().as_millis();
    if v.document {
        return Some(image);
    }
    if took > 15 {
        // (si es lentísima, se queda como está)
        let later = (took < 2000).then(|| Later { curve: k, since: std::time::Instant::now(), result: None });
        return Some(ImageCache { later, ..image });
    }
    let fine = sample_image(c, st, frame, 2 * nx, 2 * ny)?;
    Some(ImageCache { colors: halve(&fine.colors, nx, ny), ..image })
}

/// De una rejilla de (2·nx + 1)×(2·ny + 1) colores a la de (nx + 1)×(ny + 1), con la media de los
/// vecinos (pesos 1, 2, 1).
fn halve(fine: &[Color32], nx: usize, ny: usize) -> Vec<Color32> {
    let mut out = Vec::with_capacity((nx + 1) * (ny + 1));
    for j in 0..=ny {
        for i in 0..=nx {
            let (mut sum, mut total) = ([0u32; 4], 0);
            for (dj, wj) in [(-1i64, 1u32), (0, 2), (1, 1)] {
                for (di, wi) in [(-1i64, 1u32), (0, 2), (1, 1)] {
                    let (x, y) = (2 * i as i64 + di, 2 * j as i64 + dj);
                    if x < 0 || y < 0 || x > 2 * nx as i64 || y > 2 * ny as i64 {
                        continue;
                    }
                    let c = fine[y as usize * (2 * nx + 1) + x as usize].to_array();
                    for (s, c) in sum.iter_mut().zip(c) {
                        *s += c as u32 * wi * wj;
                    }
                    total += wi * wj;
                }
            }
            let [r, g, b, a] = sum.map(|s| ((s + total / 2) / total) as u8);
            out.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    out
}

fn sample_image(c: &Curve, st: &Style, frame: (f64, f64, f64, f64), nx: usize, ny: usize) -> Option<ImageCache> {
    let (x0, x1, y0, y1) = frame;
    match c {
        Curve::Density { expr, xvar, yvar, .. } => {
            let (vals, lo, hi) = plot::sample_density(expr, xvar, yvar, x0, x1, y0, y1, nx, ny);
            let sc = st.scale.unwrap_or(Scale::Viridis);
            let colors = vals.iter().map(|z| if z.is_nan() { Color32::TRANSPARENT } else { with_alpha(rgb(sc.color(((z - lo) / (hi - lo)) as f32)), st.alpha) }).collect();
            Some(ImageCache { nx, ny, colors, frame, range: Some((lo, hi, sc)), later: None })
        }
        Curve::Domain { expr, var, .. } => {
            let f = complejas::Function::compile(expr, var)?;
            let mut colors = vec![Color32::TRANSPARENT; (nx + 1) * (ny + 1)];
            // Por franjas, en la mitad de los núcleos (ζ y Γ son caras).
            let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
            let rows = (ny + 1).div_ceil(threads);
            std::thread::scope(|s| {
                for (t, part) in colors.chunks_mut(rows * (nx + 1)).enumerate() {
                    let f = &f;
                    s.spawn(move || {
                        for (q, c) in part.iter_mut().enumerate() {
                            let (i, j) = (q % (nx + 1), t * rows + q / (nx + 1));
                            let z = complejas::c(x0 + (x1 - x0) * i as f64 / nx as f64, y0 + (y1 - y0) * j as f64 / ny as f64);
                            *c = rgb(complejas::domain_color(f.eval(z)));
                        }
                    });
                }
            });
            Some(ImageCache { nx, ny, colors, frame, range: None, later: None })
        }
        _ => None,
    }
}

/// Escena 3D (superficie, superficie paramétrica o curva 3D): se gira arrastrando, Ctrl+rueda acerca.
fn show_surface(ui: &mut egui::Ui, spec: &PlotSpec, view: &mut PlotView, pal: &Palette, width: f32) -> egui::Response {
    let height = (width * 0.62).clamp(260.0, 460.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    if resp.double_clicked() {
        view.yaw = YAW;
        view.pitch = PITCH;
        view.zoom3d = 1.0;
    } else if resp.dragged() {
        let d = resp.drag_delta();
        view.yaw -= d.x * 0.01;
        view.pitch = (view.pitch + d.y * 0.01).clamp(-1.5, 1.5);
    }
    if resp.hovered() {
        let zoom = ui.input(|i| i.zoom_delta());
        if zoom != 1.0 {
            view.zoom3d = (view.zoom3d * zoom).clamp(0.35, 3.5);
        }
    }
    paint_surface(&ui.painter_at(rect), rect, spec, view, pal);
    resp
}

/// La escena 3D como imagen, punto a punto y con profundidad (PDF y SVG).
fn paint_scene_image(painter: &egui::Painter, area: Rect, s: &Scene3D, project: &dyn Fn(P3) -> (Pos2, f32), scale: f32) {
    const DENSITY: f32 = 2.5;
    const FINE: usize = 2;
    let (w, h) = ((area.width() * DENSITY) as usize, (area.height() * DENSITY) as usize);
    if w < 2 || h < 2 {
        return;
    }
    let (kx, ky) = ((w * FINE) as f32 / area.width(), (h * FINE) as f32 / area.height());
    let at = |p: P3, lift: f32| -> raster::V {
        let (q, far) = project(p);
        ((q.x - area.left()) * kx, (q.y - area.top()) * ky, far - lift)
    };
    let k = 1.0 / (kx * scale);
    let mut prims = Vec::with_capacity(s.faces.len() * 4 + s.segs.len() + s.dots.len());
    for f in &s.faces {
        let p = f.p.map(|p| at(p, 0.0));
        prims.push(Prim::Tri { p: [p[0], p[1], p[2]], c: [f.colors[0], f.colors[1], f.colors[2]] });
        if f.corners == 4 {
            prims.push(Prim::Tri { p: [p[0], p[2], p[3]], c: [f.colors[0], f.colors[2], f.colors[3]] });
        }
        if let Some(c) = f.edge {
            let e = f.p.map(|p| at(p, 0.004));
            prims.push(Prim::Capsule { a: e[0], b: e[1], r: 0.3 * kx, k: 0.0, c });
            prims.push(Prim::Capsule { a: e[0], b: e[3], r: 0.3 * kx, k: 0.0, c });
        }
    }
    prims.extend(s.segs.iter().map(|g| Prim::Capsule { a: at(g.a, 0.012), b: at(g.b, 0.012), r: g.half * kx, k, c: g.color }));
    prims.extend(s.dots.iter().map(|(p, c, r)| Prim::Capsule { a: at(*p, 0.012), b: at(*p, 0.012), r: r * kx, k, c: *c }));
    let img = raster::render(w, h, FINE, &prims);
    let mut mesh = egui::epaint::Mesh::default();
    mesh.vertices.reserve(img.len());
    // (la imagen de una malla va de abajo arriba)
    for (j, row) in img.chunks(w).rev().enumerate() {
        for (i, c) in row.iter().enumerate() {
            mesh.colored_vertex(pos2(area.left() + area.width() * i as f32 / (w - 1) as f32, area.bottom() - area.height() * j as f32 / (h - 1) as f32), *c);
        }
    }
    // (la marca, al final: con ella puesta la malla ya no admite puntos de color)
    mesh.texture_id = egui::TextureId::User(IMAGE_MARK + w as u64 - 1);
    painter.add(Shape::mesh(mesh));
}

/// Dibuja la escena 3D en `rect` con el giro actual (en la pantalla, en un solo Mesh).
pub fn paint_surface(painter: &egui::Painter, rect: Rect, spec: &PlotSpec, view: &PlotView, pal: &Palette) {
    let Some(s) = &view.surface else { return };
    let own = themed(spec, pal);
    let pal = own.as_ref().unwrap_or(pal);
    painter.rect_filled(rect, 8.0, pal.plot_bg);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, pal.cell_border), egui::StrokeKind::Inside);
    let (cy, sy) = (view.yaw.cos(), view.yaw.sin());
    let (cp, sp) = (view.pitch.cos(), view.pitch.sin());
    let center = rect.center() + vec2(0.0, if spec.bare { 0.0 } else { 8.0 });
    let scale = rect.width().min(rect.height() * 1.25);
    // z = f(x, y) llena siempre la misma caja; lo demás se ajusta para que quepa se gire como
    // se gire en horizontal (con la inclinación de partida, para que no cambie al inclinar).
    let scale = if s.prefix.is_empty() {
        let (w, h) = (rect.width() / 2.0, rect.height() / 2.0);
        let fit = |(across, up): (f32, f32), margin: f32| ((w - margin) / across).min((h - margin) / up);
        let boxed = {
            let (bx, by) = (s.side(0), s.side(1));
            let across = (bx * bx + by * by).sqrt();
            (across, s.z_box * PITCH.cos() + across * PITCH.sin())
        };
        if spec.bare { fit(s.reach, 14.0).min(scale / 1.7) } else { fit(s.reach, 34.0).min(fit(boxed, 6.0)).min(scale / 3.2) }
    } else {
        scale / 3.6
    } * view.zoom3d;
    let zb = s.z_box;
    let project = |p: P3| -> (Pos2, f32) {
        let (x, y, z) = p;
        let x1 = x * cy - y * sy;
        let y1 = x * sy + y * cy;
        let up = z * cp + y1 * sp;
        let far = y1 * cp - z * sp;
        (center + vec2(x1 * scale, -up * scale), far)
    };
    // Recortado al marco: con zoom (hasta 3,5×) la caja se sale, y en el PDF el pintor no recorta.
    let clip = painter.with_clip_rect(rect.shrink(1.0));
    // Caja: aristas de fondo
    let (bx, by) = if s.prefix.is_empty() { (s.side(0), s.side(1)) } else { (1.0, 1.0) };
    if !spec.bare {
        let corners: Vec<P3> = [(-bx, -by), (bx, -by), (bx, by), (-bx, by)].iter().flat_map(|&(x, y)| [(x, y, -zb), (x, y, zb)]).collect();
        let edge = Stroke::new(1.0_f32, pal.plot_grid.gamma_multiply(1.6));
        for k in 0..4 {
            for (a, b) in [(2 * k, 2 * ((k + 1) % 4)), (2 * k + 1, 2 * ((k + 1) % 4) + 1), (2 * k, 2 * k + 1)] {
                clip.line_segment([project(corners[a]).0, project(corners[b]).0], edge);
            }
        }
    }
    // De lejos a cerca. Una curva apoyada en una superficie queda un poco por delante.
    #[derive(Clone, Copy)]
    enum Item {
        Face(usize),
        Seg(usize),
        Dot(usize),
    }
    let mut items: Vec<(f32, Item)> = Vec::with_capacity(s.faces.len() + s.segs.len() + s.dots.len());
    items.extend(s.faces.iter().enumerate().map(|(i, f)| (f.p[..f.corners].iter().map(|p| project(*p).1).sum::<f32>() / f.corners as f32, Item::Face(i))));
    items.extend(s.segs.iter().enumerate().map(|(i, g)| ((project(g.a).1 + project(g.b).1) * 0.5 - s.lift, Item::Seg(i))));
    items.extend(s.dots.iter().enumerate().map(|(i, d)| (project(d.0).1 - s.lift, Item::Dot(i))));
    items.sort_unstable_by(|p, q| q.0.total_cmp(&p.0));
    if view.document {
        paint_scene_image(&clip, rect.shrink(1.0), s, &project, scale);
        items.clear();
    }
    let mut mesh = egui::epaint::Mesh::default();
    mesh.vertices.reserve(items.len() * 8);
    mesh.indices.reserve(items.len() * 12);
    for (_, it) in &items {
        match *it {
            Item::Face(i) => {
                let f = &s.faces[i];
                let q = f.p.map(|p| project(p).0);
                let base = mesh.vertices.len() as u32;
                for (p, c) in q.iter().zip(f.colors).take(f.corners) {
                    mesh.colored_vertex(*p, c);
                }
                mesh.add_triangle(base, base + 1, base + 2);
                if f.corners == 4 {
                    mesh.add_triangle(base, base + 2, base + 3);
                }
                if let Some(c) = f.edge {
                    push_line_quad(&mut mesh, q[0], q[1], 0.35, c);
                    push_line_quad(&mut mesh, q[0], q[3], 0.35, c);
                }
            }
            Item::Seg(i) => {
                let g = &s.segs[i];
                push_line_quad(&mut mesh, project(g.a).0, project(g.b).0, g.half, g.color);
            }
            Item::Dot(i) => {
                let (p, color, r) = s.dots[i];
                push_disc(&mut mesh, project(p).0, r, color);
            }
        }
    }
    if !mesh.indices.is_empty() {
        clip.add(Shape::mesh(mesh));
    }
    if !spec.title.is_empty() {
        painter.text(pos2(rect.center().x, rect.top() + 6.0), Align2::CENTER_TOP, &spec.title, FontId::proportional(14.0), pal.text);
    }
    // Leyenda de colores
    let font = FontId::proportional(11.5);
    let bar = Rect::from_min_size(pos2(rect.right() - 26.0, rect.top() + 30.0), vec2(10.0, rect.height() - 70.0));
    let shown = if spec.bare { None } else { s.bar };
    if let Some(sc) = shown {
        paint_bar(painter, bar, sc);
    }
    let mut placed: Vec<Rect> = if shown.is_some() { vec![bar] } else { vec![] };
    let mut put = |pos: Pos2, align: Align2, text: String, font: FontId, color: Color32| {
        let galley = painter.layout_no_wrap(text, font, color);
        let mut r = align.anchor_size(pos, galley.size());
        let limit = rect.shrink(6.0);
        r = r.translate(vec2((limit.left() - r.left()).max(0.0) - (r.right() - limit.right()).max(0.0), (limit.top() - r.top()).max(0.0) - (r.bottom() - limit.bottom()).max(0.0)));
        for _ in 0..6 {
            let Some(hit) = placed.iter().find(|p| p.expand(2.0).intersects(r)).copied() else { break };
            let down = hit.bottom() + 3.0 - r.top();
            let up = hit.top() - 3.0 - r.bottom();
            r = if r.bottom() + down <= limit.bottom() { r.translate(vec2(0.0, down)) } else { r.translate(vec2(0.0, up)) };
        }
        placed.push(r);
        painter.galley(r.min, galley, color);
    };
    let top = rect.top() + if spec.title.is_empty() { 8.0 } else { 26.0 };
    if spec.legend {
        let short = |c: &Curve| -> String {
            let full = crate::pretty::shown(c.label());
            let mut l: String = full.chars().take(60).collect();
            if l.len() < full.len() {
                l.push('…');
            }
            l
        };
        if let [c] = spec.curves.as_slice() {
            put(pos2(rect.left() + 10.0, top), Align2::LEFT_TOP, format!("{}{}", s.prefix, short(c)), FontId::proportional(12.5), pal.text);
        } else {
            for (k, c) in spec.curves.iter().take(8).enumerate() {
                let y = top + 17.0 * k as f32;
                painter.circle_filled(pos2(rect.left() + 15.0, y + 8.0), 4.5, s.marks.get(k).copied().unwrap_or(pal.text));
                put(pos2(rect.left() + 25.0, y), Align2::LEFT_TOP, short(c), FontId::proportional(12.0), pal.text);
            }
        }
    }
    if spec.bare {
        return;
    }
    let ([x0, y0, z0], [x1, y1, z1]) = (s.min, s.max);
    if shown.is_some() {
        put(pos2(bar.center().x, bar.top() - 4.0), Align2::CENTER_BOTTOM, fmt(z1), font.clone(), pal.text_dim);
        put(pos2(bar.center().x, bar.bottom() + 4.0), Align2::CENTER_TOP, fmt(z0), font.clone(), pal.text_dim);
    }
    let inside = rect.shrink2(vec2(60.0, 16.0));
    let clamp = |p: Pos2| pos2(p.x.clamp(inside.left(), inside.right()), p.y.clamp(inside.top(), inside.bottom()));
    let near_y = if project((0.0, -1.0, -zb)).1 < project((0.0, 1.0, -zb)).1 { -1.0 } else { 1.0 };
    let near_x = if project((-1.0, 0.0, -zb)).1 < project((1.0, 0.0, -zb)).1 { -1.0 } else { 1.0 };
    let (px, _) = project((0.0, near_y * (by + 0.32), -zb));
    put(clamp(px), Align2::CENTER_CENTER, format!("{} ∈ [{}, {}]", spec.x_label, fmt(x0), fmt(x1)), font.clone(), pal.text_dim);
    let (py, _) = project((near_x * (bx + 0.32), 0.0, -zb));
    put(clamp(py), Align2::CENTER_CENTER, format!("{} ∈ [{}, {}]", spec.y_label, fmt(y0), fmt(y1)), font.clone(), pal.text_dim);
    let (pz, _) = project((-bx, -by, zb + 0.1));
    put(pz, Align2::CENTER_BOTTOM, format!("z ∈ [{}, {}]", fmt(z0), fmt(z1)), font.clone(), pal.text_dim);
}

pub fn show(ui: &mut egui::Ui, spec: &PlotSpec, view: &mut PlotView, pal: &Palette, width: f32) -> egui::Response {
    if view.surface.is_some() {
        return show_surface(ui, spec, view, pal, width);
    }
    let height = (width * 0.56).clamp(220.0, 420.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let area = plot_area(spec, rect);
    if area.width() < 40.0 || area.height() < 40.0 {
        return resp;
    }
    ensure_aspect(view, area);
    // Interacción
    if resp.double_clicked() {
        view.reset();
    } else if resp.dragged() {
        let d = resp.drag_delta();
        let dx = -(d.x as f64) * (view.x1 - view.x0) / area.width() as f64;
        let dy = (d.y as f64) * (view.y1 - view.y0) / area.height() as f64;
        view.x0 += dx;
        view.x1 += dx;
        view.y0 += dy;
        view.y1 += dy;
    }
    let to_data = |p: Pos2, v: &PlotView| -> (f64, f64) {
        let fx = ((p.x - area.left()) / area.width()) as f64;
        let fy = ((area.bottom() - p.y) / area.height()) as f64;
        (v.x0 + fx * (v.x1 - v.x0), v.y0 + fy * (v.y1 - v.y0))
    };
    if let Some(hp) = resp.hover_pos() {
        let zoom = ui.input(|i| i.zoom_delta());
        if zoom != 1.0 && area.contains(hp) {
            let (cx, cy) = to_data(hp, view);
            view.zoom(1.0 / zoom as f64, cx, cy);
        }
    }
    let hover = if resp.dragged() { None } else { resp.hover_pos() };
    paint_2d(&ui.painter_at(rect), rect, area, spec, view, pal, hover);
    resp
}

/// Zona de las curvas dentro del recuadro (sin márgenes de las marcas ni del título).
/// Nombre de un mapa de color que va solo: se escribe encima, donde iría el título.
fn map_name(spec: &PlotSpec) -> Option<String> {
    let [c @ (Curve::Density { .. } | Curve::Domain { .. })] = spec.curves.as_slice() else { return None };
    if !spec.legend {
        return None;
    }
    let full = crate::pretty::shown(c.label());
    let mut l: String = full.chars().take(72).collect();
    if l.len() < full.len() {
        l.push('…');
    }
    Some(l)
}

fn plot_area(spec: &PlotSpec, rect: Rect) -> Rect {
    let title_h = if spec.title.is_empty() && map_name(spec).is_none() { 0.0 } else { 20.0 };
    if spec.bare {
        return Rect::from_min_max(pos2(rect.left() + 6.0, rect.top() + 6.0 + title_h), rect.max - vec2(6.0, 6.0));
    }
    // Sitio para la barra de colores de un mapa de calor.
    let bar = if spec.curves.iter().any(|c| matches!(c, Curve::Density { .. })) { 58.0 } else { 12.0 };
    Rect::from_min_max(pos2(rect.left() + 54.0, rect.top() + 10.0 + title_h), pos2(rect.right() - bar, rect.bottom() - 30.0))
}

fn ensure_aspect(view: &mut PlotView, area: Rect) {
    // Misma escala en los dos ejes para curvas paramétricas e implícitas (un círculo, redondo).
    if view.equal_aspect && !view.aspect_done {
        let sx = (view.x1 - view.x0) / area.width() as f64;
        let sy = (view.y1 - view.y0) / area.height() as f64;
        let s = sx.max(sy);
        let (cx, cy) = ((view.x0 + view.x1) / 2.0, (view.y0 + view.y1) / 2.0);
        view.x0 = cx - s * area.width() as f64 / 2.0;
        view.x1 = cx + s * area.width() as f64 / 2.0;
        view.y0 = cy - s * area.height() as f64 / 2.0;
        view.y1 = cy + s * area.height() as f64 / 2.0;
        view.home = (view.x0, view.x1, view.y0, view.y1);
        view.aspect_done = true;
    }
}

/// Dibuja una gráfica (2D o 3D) en un recuadro cualquiera: la usa el PDF.
pub fn paint_any(painter: &egui::Painter, rect: Rect, spec: &PlotSpec, view: &mut PlotView, pal: &Palette) {
    view.document = true;
    if view.surface.is_some() {
        paint_surface(painter, rect, spec, view, pal);
        return;
    }
    let area = plot_area(spec, rect);
    if area.width() < 40.0 || area.height() < 40.0 {
        return;
    }
    ensure_aspect(view, area);
    // En un documento los mapas de color van como imagen, con más detalle.
    view.pixel = 0.4;
    paint_2d(painter, rect, area, spec, view, pal, None);
}

/// Color de la curva `k`: el de su estilo o el que le toca.
fn curve_color(spec: &PlotSpec, k: usize, pal: &Palette) -> Color32 {
    let st = spec.style(k);
    let c = match (st.color, st.scale, spec.curves.get(k)) {
        (Some([r, g, b]), ..) => Color32::from_rgb(r, g, b),
        (_, Some(s), _) => rgb(s.color(0.6)),
        (_, _, Some(Curve::Density { .. })) => rgb(Scale::Viridis.color(0.6)),
        _ => pal.curves[k % pal.curves.len()],
    };
    with_alpha(c, st.alpha)
}

/// Relleno: el recinto de una curva cerrada, o lo que hay entre y = f(x) y el eje.
fn fill_curve(clip: &egui::Painter, c: &Curve, segs: &[Vec<(f64, f64)>], to_screen: &dyn Fn(&(f64, f64)) -> Pos2, color: Color32) {
    for seg in segs.iter().filter(|s| s.len() > 2) {
        let mut mesh = egui::epaint::Mesh::default();
        if matches!(c, Curve::Function { .. }) {
            let soft = color.gamma_multiply(0.28);
            for w in seg.windows(2) {
                let base = mesh.vertices.len() as u32;
                for p in [w[0], w[1], (w[1].0, 0.0), (w[0].0, 0.0)] {
                    mesh.colored_vertex(to_screen(&p), soft);
                }
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base, base + 2, base + 3);
            }
        } else {
            // En abanico desde el centro (vale para recintos convexos o en estrella).
            let n = seg.len() as f64;
            let mid = seg.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
            mesh.colored_vertex(to_screen(&mid), color);
            for p in seg {
                mesh.colored_vertex(to_screen(p), color);
            }
            for i in 1..seg.len() as u32 {
                mesh.add_triangle(0, i, i + 1);
            }
        }
        clip.add(Shape::mesh(mesh));
    }
}

/// Dibuja la gráfica 2D con el encuadre de `view` (vuelve a muestrear si ha cambiado).
fn paint_2d(painter: &egui::Painter, rect: Rect, area: Rect, spec: &PlotSpec, view: &mut PlotView, pal: &Palette, hover: Option<Pos2>) {
    let own = themed(spec, pal);
    let pal = own.as_ref().unwrap_or(pal);
    let to_data = |p: Pos2, v: &PlotView| -> (f64, f64) {
        let fx = ((p.x - area.left()) / area.width()) as f64;
        let fy = ((area.bottom() - p.y) / area.height()) as f64;
        (v.x0 + fx * (v.x1 - v.x0), v.y0 + fy * (v.y1 - v.y0))
    };
    // Puntos para el encuadre actual
    let n = (area.width() as usize).clamp(200, 1600);
    let key = (view.x0, view.x1, view.y0, view.y1, n as u32);
    if key != view.key || view.samples.len() != spec.curves.len() {
        view.samples = spec.curves.iter().map(|c| sample(spec, c, view.x0, view.x1, view.y0, view.y1, n)).collect();
        view.fields.clear();
        view.contours.clear();
        for (idx, c) in spec.curves.iter().enumerate() {
            match c {
                Curve::VectorField { fx, fy, xvar, yvar, .. } => {
                    view.fields.push((idx, plot::sample_vector_field(fx, fy, xvar, yvar, view.x0, view.x1, view.y0, view.y1, 20, 14)));
                }
                Curve::Contour { expr, xvar, yvar, levels, .. } => {
                    view.contours.push((idx, plot::sample_contours(expr, xvar, yvar, view.x0, view.x1, view.y0, view.y1, 84, *levels)));
                }
                _ => {}
            }
        }
        view.images = spec.curves.iter().enumerate().filter_map(|(k, c)| build_image(c, k, &spec.style(k), view, area)).collect();
        view.key = key;
    }
    for im in &mut view.images {
        refine(im, spec, painter.ctx());
    }
    painter.rect_filled(rect, 8.0, pal.plot_bg);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, pal.cell_border), egui::StrokeKind::Inside);
    if !spec.title.is_empty() {
        painter.text(pos2(rect.center().x, rect.top() + 6.0), Align2::CENTER_TOP, &spec.title, FontId::proportional(14.0), pal.text);
    } else if let Some(name) = map_name(spec) {
        painter.text(pos2(area.center().x, rect.top() + 7.0), Align2::CENTER_TOP, name, FontId::proportional(12.5), pal.text_dim);
    }
    let sx = |x: f64| area.left() + ((x - view.x0) / (view.x1 - view.x0)) as f32 * area.width();
    let sy = |y: f64| area.bottom() - ((y - view.y0) / (view.y1 - view.y0)) as f32 * area.height();
    let clip = painter.with_clip_rect(area.expand(1.0));
    let step = |v: f64| if spec.bare { 0.0 } else { v };
    let step_x = step(nice_step(view.x1 - view.x0, (area.width() / 90.0).max(2.0) as f64));
    let step_y = step(nice_step(view.y1 - view.y0, (area.height() / 55.0).max(2.0) as f64));
    // Mapas de color, debajo de todo
    for im in &view.images {
        let (x0, x1, y0, y1) = im.frame;
        let (a, b) = (pos2(sx(x0), sy(y0)), pos2(sx(x1), sy(y1)));
        let mut mesh = egui::epaint::Mesh::default();
        mesh.vertices.reserve(im.colors.len());
        mesh.indices.reserve(im.nx * im.ny * 6);
        for (q, c) in im.colors.iter().enumerate() {
            let (i, j) = (q % (im.nx + 1), q / (im.nx + 1));
            mesh.colored_vertex(pos2(a.x + (b.x - a.x) * i as f32 / im.nx as f32, a.y + (b.y - a.y) * j as f32 / im.ny as f32), *c);
        }
        if view.document {
            mesh.texture_id = egui::TextureId::User(IMAGE_MARK + im.nx as u64);
            // (el PDF no tiene medias tintas: la rejilla se mezcla aquí con los colores)
            for v in &mut mesh.vertices {
                let near = |at: f32, a: f32, b: f32, lo: f64, hi: f64, step: f64| {
                    let u = lo + (hi - lo) * ((at - a) / (b - a)) as f64;
                    let wide = 0.5 * (hi - lo) / (b - a).abs() as f64;
                    let k = (u / step).round();
                    if step > 0.0 && (u - k * step).abs() <= wide { if k == 0.0 { 0.42f32 } else { 0.13 } } else { 0.0 }
                };
                let t = near(v.pos.x, a.x, b.x, x0, x1, step_x).max(near(v.pos.y, a.y, b.y, y0, y1, step_y));
                if t > 0.0 {
                    v.color = v.color.lerp_to_gamma(Color32::WHITE, t);
                }
            }
        }
        for j in 0..if view.document { 0 } else { im.ny } {
            for i in 0..im.nx {
                let q = (j * (im.nx + 1) + i) as u32;
                let up = q + im.nx as u32 + 1;
                mesh.add_triangle(q, q + 1, up + 1);
                mesh.add_triangle(q, up + 1, up);
            }
        }
        clip.add(Shape::mesh(mesh));
        if let (Some((lo, hi, sc)), false) = (im.range, spec.bare) {
            let bar = Rect::from_min_max(pos2(area.right() + 10.0, area.top() + 14.0), pos2(area.right() + 20.0, area.bottom() - 14.0));
            paint_bar(painter, bar, sc);
            let f = FontId::proportional(10.5);
            let right = rect.right() - 4.0;
            for (y, v, al) in [(bar.top() - 2.0, hi, Align2::RIGHT_BOTTOM), (bar.bottom() + 2.0, lo, Align2::RIGHT_TOP)] {
                painter.text(pos2(right, y), al, tick_label(v, (hi - lo) / 100.0), f.clone(), pal.text_dim);
            }
        }
    }
    // Sobre un mapa de color, la rejilla solo se insinúa.
    let covered = !view.images.is_empty();
    let grid = if covered && view.document { Color32::TRANSPARENT } else if covered { Color32::from_rgba_unmultiplied(255, 255, 255, 26) } else { pal.plot_grid };
    let axis_color = if covered && view.document { Color32::TRANSPARENT } else if covered { Color32::from_rgba_unmultiplied(255, 255, 255, 110) } else { pal.plot_axis };
    // Rejilla y marcas
    let font = FontId::proportional(11.5);
    // El nombre del eje x va al final de la fila de números; el número que caería debajo de
    // él no se escribe (antes se pisaban: «5» y «x» uno encima del otro).
    let name = painter.layout_no_wrap(spec.x_label.clone(), FontId::proportional(12.0), pal.text_dim);
    let name_left = area.right() - name.size().x;
    if step_x.is_finite() && step_x > 0.0 {
        let mut x = (view.x0 / step_x).ceil() * step_x;
        while x <= view.x1 {
            let px = sx(x);
            painter.line_segment([pos2(px, area.top()), pos2(px, area.bottom())], Stroke::new(1.0_f32, grid));
            let label = painter.layout_no_wrap(tick_label(x, step_x), font.clone(), pal.text_dim);
            if name.size().x == 0.0 || px + label.size().x / 2.0 < name_left - 6.0 {
                painter.galley(pos2(px - label.size().x / 2.0, area.bottom() + 4.0), label, pal.text_dim);
            }
            x += step_x;
        }
    }
    if step_y.is_finite() && step_y > 0.0 {
        let mut y = (view.y0 / step_y).ceil() * step_y;
        while y <= view.y1 {
            let py = sy(y);
            painter.line_segment([pos2(area.left(), py), pos2(area.right(), py)], Stroke::new(1.0_f32, grid));
            painter.text(pos2(area.left() - 6.0, py), Align2::RIGHT_CENTER, tick_label(y, step_y), font.clone(), pal.text_dim);
            y += step_y;
        }
    }
    // Ejes
    let axis = Stroke::new(1.3_f32, axis_color);
    if !spec.bare && view.y0 <= 0.0 && view.y1 >= 0.0 {
        painter.line_segment([pos2(area.left(), sy(0.0)), pos2(area.right(), sy(0.0))], axis);
    }
    if !spec.bare && view.x0 <= 0.0 && view.x1 >= 0.0 {
        painter.line_segment([pos2(sx(0.0), area.top()), pos2(sx(0.0), area.bottom())], axis);
    }
    if !spec.bare {
        painter.galley(pos2(name_left, area.bottom() + 3.0), name, pal.text_dim);
    }
    // Curvas
    let to_screen = |p: &(f64, f64)| {
        let x = sx(p.0);
        let y = sy(p.1);
        pos2(x.clamp(-1e5, 1e5), y.clamp(-1e5, 1e5))
    };
    for (k, (c, segs)) in spec.curves.iter().zip(&view.samples).enumerate() {
        let st = spec.style(k);
        let color = curve_color(spec, k, pal);
        let wide = |w: f32| st.width.unwrap_or(w);
        if st.fill {
            fill_curve(&clip, c, segs, &to_screen, color);
        }
        match c {
            Curve::Points { joined, markers, .. } if st.scale.is_none() || !*joined => {
                for seg in segs {
                    let pts: Vec<Pos2> = seg.iter().map(to_screen).collect();
                    if *joined && pts.len() > 1 {
                        clip.add(Shape::line(pts.clone(), Stroke::new(wide(2.0), color)));
                    }
                    if *markers || !*joined {
                        for p in pts {
                            let r = if *joined { 4.0 } else { wide(8.0) / 2.0 };
                            clip.circle_filled(p, r, color);
                            // El borde separa los puntos que se tocan; en los pequeños los taparía.
                            let edge = point_edge(r);
                            if edge > 0.0 {
                                clip.circle_stroke(p, r, Stroke::new(edge, pal.plot_bg));
                            }
                        }
                    }
                }
            }
            Curve::Implicit { .. } => {
                for seg in segs {
                    if seg.len() == 2 {
                        clip.line_segment([to_screen(&seg[0]), to_screen(&seg[1])], Stroke::new(wide(2.0), color));
                    }
                }
            }
            Curve::VectorField { .. } => {
                if let Some((_, vecs)) = view.fields.iter().find(|(i, _)| *i == k) {
                    let cell_px = (area.width() / 20.0).min(area.height() / 14.0) * 0.42;
                    let sx_scale = area.width() as f64 / (view.x1 - view.x0);
                    let sy_scale = area.height() as f64 / (view.y1 - view.y0);
                    let arrow_col = color.gamma_multiply(0.75);
                    let st = Stroke::new(1.3_f32, arrow_col);
                    for &(x, y, vx, vy) in vecs {
                        let dx = (vx * sx_scale) as f32;
                        let dy = -(vy * sy_scale) as f32;
                        let len = dx.hypot(dy);
                        if len < 1e-6 || !len.is_finite() {
                            continue;
                        }
                        let (ux, uy) = (dx / len, dy / len);
                        let p = to_screen(&(x, y));
                        let a = pos2(p.x - ux * cell_px, p.y - uy * cell_px);
                        let b = pos2(p.x + ux * cell_px, p.y + uy * cell_px);
                        clip.line_segment([a, b], st);
                        // Punta de flecha pequeña
                        let head = (cell_px * 0.35).min(5.0);
                        let h1 = pos2(b.x - ux * head - uy * head * 0.55, b.y - uy * head + ux * head * 0.55);
                        let h2 = pos2(b.x - ux * head + uy * head * 0.55, b.y - uy * head - ux * head * 0.55);
                        clip.line_segment([b, h1], st);
                        clip.line_segment([b, h2], st);
                    }
                }
            }
            Curve::Contour { .. } => {
                if let Some((_, lvls)) = view.contours.iter().find(|(i, _)| *i == k) {
                    for (t, segs) in lvls {
                        let c = st.scale.map_or_else(|| height_color(*t), |s| s.color(*t));
                        let col = if st.color.is_some() { color } else { rgb(c.map(|v| v * 0.9)) };
                        let st = Stroke::new(wide(1.7), col);
                        for (a, b) in segs {
                            clip.line_segment([to_screen(a), to_screen(b)], st);
                        }
                    }
                }
            }
            // Degradado a lo largo de la curva
            _ if st.scale.is_some() => {
                let sc = st.scale.unwrap_or_default();
                let half = wide(2.4) / 2.0;
                for seg in segs {
                    let total = seg.len().max(2) - 1;
                    let mut mesh = egui::epaint::Mesh::default();
                    for (i, w) in seg.windows(2).enumerate() {
                        let (a, b) = (to_screen(&w[0]), to_screen(&w[1]));
                        let col = with_alpha(rgb(sc.color(i as f32 / total as f32)), st.alpha);
                        push_line_quad(&mut mesh, a, b, half, col);
                        if half > 1.0 && st.alpha.is_none() {
                            push_disc(&mut mesh, b, half, col);
                        }
                    }
                    clip.add(Shape::mesh(mesh));
                }
            }
            _ => {
                for seg in segs {
                    let pts: Vec<Pos2> = seg.iter().map(to_screen).collect();
                    if pts.len() > 1 {
                        clip.add(Shape::line(pts, Stroke::new(wide(2.2), color)));
                    }
                }
            }
        }
    }
    // Leyenda
    if spec.legend && !spec.curves.is_empty() && map_name(spec).is_none() {
        let labels: Vec<(Color32, String)> = spec
            .curves
            .iter()
            .enumerate()
            .map(|(k, c)| {
                // (con las potencias como x² si así se ha elegido en Preferencias)
                let full = crate::pretty::shown(c.label());
                let mut l: String = full.chars().take(42).collect();
                if full.chars().count() > 42 {
                    l.push('…');
                }
                (curve_color(spec, k, pal), l)
            })
            .collect();
        let row_h = 17.0;
        let w = labels.iter().map(|(_, l)| painter.layout_no_wrap(l.clone(), FontId::proportional(12.0), pal.text).size().x).fold(0.0f32, f32::max) + 34.0;
        let h = row_h * labels.len() as f32 + 8.0;
        // La leyenda va en la esquina donde tape menos curva.
        let corners = [
            Rect::from_min_size(pos2(area.right() - w - 6.0, area.top() + 6.0), vec2(w, h)),
            Rect::from_min_size(pos2(area.left() + 6.0, area.top() + 6.0), vec2(w, h)),
            Rect::from_min_size(pos2(area.right() - w - 6.0, area.bottom() - h - 6.0), vec2(w, h)),
            Rect::from_min_size(pos2(area.left() + 6.0, area.bottom() - h - 6.0), vec2(w, h)),
        ];
        let mut hits = [0usize; 4];
        for segs in &view.samples {
            for seg in segs {
                for (j, p) in seg.iter().enumerate() {
                    let a = to_screen(p);
                    // También puntos intermedios del tramo (curvas con pocos puntos)
                    let b = seg.get(j + 1).map(to_screen).unwrap_or(a);
                    let steps = if (b - a).length() > 12.0 { 6 } else { 1 };
                    for s in 0..steps {
                        let q = a + (b - a) * (s as f32 / steps as f32);
                        for (c, r) in corners.iter().enumerate() {
                            if r.expand(4.0).contains(q) {
                                hits[c] += 1;
                            }
                        }
                    }
                }
            }
        }
        let best = (0..4).min_by_key(|&c| hits[c]).unwrap_or(0);
        // Solo cambia de esquina si mejora claramente (que no baile al mover la gráfica).
        let current = view.legend_corner.min(3);
        if hits[current] > 0 && hits[best] * 2 < hits[current] {
            view.legend_corner = best;
        }
        let box_rect = corners[view.legend_corner.min(3)];
        painter.rect_filled(box_rect, 6.0, pal.plot_bg.gamma_multiply(0.92));
        painter.rect_stroke(box_rect, 6.0, Stroke::new(1.0_f32, pal.cell_border), egui::StrokeKind::Inside);
        for (i, (col, l)) in labels.iter().enumerate() {
            let y = box_rect.top() + 4.0 + row_h * (i as f32 + 0.5);
            painter.line_segment([pos2(box_rect.left() + 6.0, y), pos2(box_rect.left() + 22.0, y)], Stroke::new(2.5_f32, *col));
            painter.text(pos2(box_rect.left() + 28.0, y), Align2::LEFT_CENTER, l, FontId::proportional(12.0), pal.text);
        }
    }
    // Ratón encima: coordenadas y valores
    if let Some(hp) = hover {
        if area.contains(hp) {
            let (x, y) = to_data(hp, view);
            clip.line_segment([pos2(hp.x, area.top()), pos2(hp.x, area.bottom())], Stroke::new(1.0_f32, pal.text_dim.gamma_multiply(0.5)));
            let mut lines = vec![format!("x = {}", fmt(x)), format!("y = {}", fmt(y))];
            for (k, c) in spec.curves.iter().enumerate() {
                if let Curve::Density { expr, xvar, yvar, .. } = c {
                    let v = numeric::eval_with(expr, &|s| if s == xvar { Some(x) } else if s == yvar { Some(y) } else { None });
                    if let Some(v) = v.filter(|v| v.is_finite()) {
                        lines.push(format!("f = {}", fmt(v)));
                    }
                }
                if let Curve::Domain { expr, var, .. } = c {
                    if let Some(w) = complejas::Function::compile(expr, var).map(|f| f.eval(complejas::c(x, y))).filter(|w| w.abs().is_finite()) {
                        lines.push(format!("f(z) = {} {} {}i", fmt(w.re), if w.im < 0.0 { "−" } else { "+" }, fmt(w.im.abs())));
                        lines.push(format!("|f(z)| = {}", fmt(w.abs())));
                    }
                }
                if let Curve::Function { expr, var, .. } = c {
                    if let Some(v) = numeric::eval_at(expr, var, x).filter(|v| v.is_finite()) {
                        let col = curve_color(spec, k, pal);
                        clip.circle_filled(pos2(hp.x, sy(v)), 4.5, col);
                        if spec.curves.len() > 1 {
                            lines.push(format!("f{} = {}", k + 1, fmt(v)));
                        } else {
                            lines.push(format!("f(x) = {}", fmt(v)));
                        }
                    }
                }
            }
            let text = lines.join("\n");
            let galley = painter.layout_no_wrap(text, FontId::monospace(12.0), pal.text);
            let mut pos = hp + vec2(14.0, 10.0);
            if pos.x + galley.size().x + 12.0 > area.right() {
                pos.x = hp.x - galley.size().x - 18.0;
            }
            if pos.y + galley.size().y + 10.0 > area.bottom() {
                pos.y = hp.y - galley.size().y - 14.0;
            }
            let bg = Rect::from_min_size(pos - vec2(6.0, 4.0), galley.size() + vec2(12.0, 8.0));
            painter.rect_filled(bg, 5.0, pal.cell.gamma_multiply(0.95));
            painter.rect_stroke(bg, 5.0, Stroke::new(1.0_f32, pal.cell_border), egui::StrokeKind::Inside);
            painter.galley(pos, galley, pal.text);
        }
    }
}

pub(crate) fn fmt(v: f64) -> String {
    if v.abs() >= 1e5 || (v.abs() < 1e-3 && v != 0.0) {
        format!("{v:.4e}")
    } else {
        let s = format!("{v:.5}");
        let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        if s.is_empty() || s == "-" {
            "0".into()
        } else {
            s
        }
    }
}

/// Botones pequeños para acercar, alejar y volver; van encima de la gráfica.
pub fn controls(ui: &mut egui::Ui, view: &mut PlotView, pal: &Palette) {
    use crate::icons::{mini_button, Icon};
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if view.surface.is_some() {
            if mini_button(ui, pal, Icon::ZoomIn, false).on_hover_text("Acercar (también Ctrl + rueda)").clicked() {
                view.zoom3d = (view.zoom3d * 1.25).clamp(0.35, 3.5);
            }
            if mini_button(ui, pal, Icon::ZoomOut, false).on_hover_text("Alejar").clicked() {
                view.zoom3d = (view.zoom3d / 1.25).clamp(0.35, 3.5);
            }
            if mini_button(ui, pal, Icon::Reset, false).on_hover_text("Volver a la vista de partida (también doble clic)").clicked() {
                view.yaw = YAW;
                view.pitch = PITCH;
                view.zoom3d = 1.0;
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Arrastra para girarla · Ctrl + rueda para acercar · doble clic: inicio").size(11.0).color(pal.label));
            return;
        }
        if mini_button(ui, pal, Icon::ZoomIn, false).on_hover_text("Acercar (también Ctrl + rueda)").clicked() {
            let (cx, cy) = ((view.x0 + view.x1) / 2.0, (view.y0 + view.y1) / 2.0);
            view.zoom(0.7, cx, cy);
        }
        if mini_button(ui, pal, Icon::ZoomOut, false).on_hover_text("Alejar").clicked() {
            let (cx, cy) = ((view.x0 + view.x1) / 2.0, (view.y0 + view.y1) / 2.0);
            view.zoom(1.0 / 0.7, cx, cy);
        }
        if mini_button(ui, pal, Icon::Reset, false).on_hover_text("Volver al encuadre de partida (también doble clic)").clicked() {
            view.reset();
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Arrastra para moverla · Ctrl + rueda para acercar").size(11.0).weak());
    });
}

/// Grosor del borde de un punto de radio `r`: 1 en los normales y nada en los de menos de
/// 1,5, que desaparecían debajo de él.
fn point_edge(r: f32) -> f32 {
    ((r - 1.5) / 1.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests_imagen {
    use super::*;

    #[test]
    fn media_de_vecinos() {
        // Todo de un color: igual, también en los bordes. La mitad de cada: un tono intermedio.
        let c = Color32::from_rgb(200, 100, 50);
        assert!(halve(&[c; 7 * 5], 3, 2).iter().all(|&x| x == c));
        let half: Vec<Color32> = (0..35).map(|k| if k % 7 < 3 { Color32::BLACK } else { Color32::WHITE }).collect();
        let row = &halve(&half, 3, 2)[..4];
        assert_eq!((row[0], row[3]), (Color32::BLACK, Color32::WHITE));
        assert!(row[1].r() > 40 && row[1].r() < 90 && row[2] == Color32::WHITE, "{row:?}");
    }
}
