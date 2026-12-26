//! Gráficas: qué se dibuja (funciones, curvas paramétricas, puntos) y el muestreo.
//!
//! La interfaz vuelve a muestrear al acercar o mover la vista, así que aquí solo hay
//! la descripción y la función que da los puntos de un intervalo.

use crate::expr::Expr;
use crate::numeric;

#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    /// y = f(x)
    Function { expr: Expr, var: String, label: String },
    /// (x(t), y(t)) con t en un intervalo
    Parametric { x: Expr, y: Expr, var: String, t0: f64, t1: f64, label: String },
    /// Puntos (unidos con líneas y/o con marcas)
    Points { pts: Vec<(f64, f64)>, joined: bool, markers: bool, label: String },
    /// Curva implícita f(x, y) = 0 (se dibuja por casillas)
    Implicit { expr: Expr, xvar: String, yvar: String, label: String },
    /// Superficie z = f(x, y) (3D); los intervalos son x0..x1 e y_range del PlotSpec.
    Surface { expr: Expr, xvar: String, yvar: String, label: String },
    /// Superficie paramétrica (x(u, v), y(u, v), z(u, v)) en 3D.
    ParametricSurface { x: Expr, y: Expr, z: Expr, uvar: String, vvar: String, u0: f64, u1: f64, v0: f64, v1: f64, label: String },
    /// Curva paramétrica en 3D: (x(t), y(t), z(t)) con t en [t0, t1].
    Parametric3D { x: Expr, y: Expr, z: Expr, var: String, t0: f64, t1: f64, label: String },
    /// Trayectoria o nube de puntos en 3D.
    Points3D { pts: Vec<(f64, f64, f64)>, joined: bool, label: String },
    /// Campo de direcciones / campo vectorial 2D: (fx(x, y), fy(x, y)).
    VectorField { fx: Expr, fy: Expr, xvar: String, yvar: String, label: String },
    /// Curvas de nivel f(x, y) = c_k en 2D.
    Contour { expr: Expr, xvar: String, yvar: String, levels: usize, label: String },
    /// Mapa de calor de f(x, y).
    Density { expr: Expr, xvar: String, yvar: String, label: String },
    /// Coloreado de dominio de una función compleja f(z), con z = x + iy.
    Domain { expr: Expr, var: String, label: String },
    /// Superficie implícita f(x, y, z) = 0 dentro de una caja.
    Implicit3D { expr: Expr, vars: [String; 3], min: [f64; 3], max: [f64; 3], label: String },
}

/// Escala de colores de una superficie, un mapa de calor o una curva con degradado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scale {
    /// Azul → turquesa → verde → amarillo → rojo.
    #[default]
    Height,
    /// Negro → granate → naranja → amarillo claro.
    Fire,
    /// Azul noche → turquesa → blanco.
    Sea,
    /// Morado → verde azulado → amarillo.
    Viridis,
    /// Los colores de Integra: turquesa → azul → violeta → magenta.
    Integra,
    Gray,
}

impl Scale {
    pub fn named(name: &str) -> Option<Scale> {
        Some(match name {
            "altura" | "arcoiris" => Scale::Height,
            "fuego" => Scale::Fire,
            "mar" => Scale::Sea,
            "viridis" => Scale::Viridis,
            "integra" => Scale::Integra,
            "grises" => Scale::Gray,
            _ => return None,
        })
    }

    /// Color en t (de 0 a 1).
    pub fn color(self, t: f32) -> [f32; 3] {
        let stops: &[[f32; 3]] = match self {
            Scale::Height => &[[0.19, 0.30, 0.75], [0.12, 0.62, 0.78], [0.30, 0.74, 0.40], [0.95, 0.80, 0.25], [0.86, 0.30, 0.22]],
            Scale::Fire => &[[0.01, 0.0, 0.03], [0.27, 0.04, 0.36], [0.62, 0.15, 0.33], [0.92, 0.41, 0.15], [0.99, 0.75, 0.20], [1.0, 0.98, 0.80]],
            Scale::Sea => &[[0.01, 0.03, 0.14], [0.03, 0.20, 0.42], [0.05, 0.47, 0.63], [0.35, 0.78, 0.80], [0.94, 1.0, 0.98]],
            Scale::Viridis => &[[0.27, 0.0, 0.33], [0.23, 0.32, 0.55], [0.13, 0.57, 0.55], [0.37, 0.79, 0.38], [0.99, 0.91, 0.14]],
            Scale::Integra => &[[0.133, 0.827, 0.847], [0.184, 0.467, 0.933], [0.416, 0.298, 0.886], [0.878, 0.267, 0.847]],
            Scale::Gray => &[[0.08, 0.08, 0.08], [0.95, 0.95, 0.95]],
        };
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 } * (stops.len() - 1) as f32;
        let i = (t.floor() as usize).min(stops.len() - 2);
        let f = t - i as f32;
        let (a, b) = (stops[i], stops[i + 1]);
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
    }
}

/// Aspecto de una curva o superficie. Lo que no se pone queda como siempre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub color: Option<[u8; 3]>,
    pub scale: Option<Scale>,
    /// Grosor de la línea en puntos.
    pub width: Option<f32>,
    /// Curva cerrada rellena.
    pub fill: bool,
    /// Superficie sin las líneas de la malla.
    pub smooth: bool,
    /// Curva 3D como un tubo con luz.
    pub tube: bool,
    /// Opacidad, de 0 a 1.
    pub alpha: Option<f32>,
}

/// Color por su nombre en español (o en inglés), o en hexadecimal: "#e044d8".
pub fn color_named(name: &str) -> Option<[u8; 3]> {
    if let Some(h) = name.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii()) {
        let at = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        return Some([at(0)?, at(2)?, at(4)?]);
    }
    Some(match name {
        "negro" | "black" => [0, 0, 0],
        "blanco" | "white" => [255, 255, 255],
        "gris" | "gray" | "grey" => [140, 146, 158],
        "rojo" | "red" => [229, 57, 63],
        "naranja" | "orange" => [247, 144, 30],
        "amarillo" | "yellow" => [250, 204, 40],
        "verde" | "green" => [46, 172, 90],
        "turquesa" | "cyan" => [34, 211, 216],
        "azul" | "blue" => [47, 119, 238],
        "violeta" | "morado" | "purple" => [106, 76, 226],
        "magenta" => [224, 68, 216],
        "rosa" | "pink" => [245, 130, 175],
        "marron" | "marrón" | "brown" => [140, 90, 50],
        "dorado" | "gold" => [218, 165, 45],
        _ => return None,
    })
}

impl Curve {
    pub fn is_3d(&self) -> bool {
        matches!(self, Curve::Surface { .. } | Curve::ParametricSurface { .. } | Curve::Parametric3D { .. } | Curve::Points3D { .. } | Curve::Implicit3D { .. })
    }

    pub fn label(&self) -> &str {
        match self {
            Curve::Function { label, .. }
            | Curve::Parametric { label, .. }
            | Curve::Points { label, .. }
            | Curve::Implicit { label, .. }
            | Curve::Surface { label, .. }
            | Curve::ParametricSurface { label, .. }
            | Curve::Parametric3D { label, .. }
            | Curve::Points3D { label, .. }
            | Curve::VectorField { label, .. }
            | Curve::Density { label, .. }
            | Curve::Domain { label, .. }
            | Curve::Implicit3D { label, .. }
            | Curve::Contour { label, .. } => label,
        }
    }

    pub fn set_label(&mut self, text: String) {
        match self {
            Curve::Function { label, .. }
            | Curve::Parametric { label, .. }
            | Curve::Points { label, .. }
            | Curve::Implicit { label, .. }
            | Curve::Surface { label, .. }
            | Curve::ParametricSurface { label, .. }
            | Curve::Parametric3D { label, .. }
            | Curve::Points3D { label, .. }
            | Curve::VectorField { label, .. }
            | Curve::Density { label, .. }
            | Curve::Domain { label, .. }
            | Curve::Implicit3D { label, .. }
            | Curve::Contour { label, .. } => *label = text,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlotSpec {
    pub curves: Vec<Curve>,
    pub x0: f64,
    pub x1: f64,
    /// Si es `None`, se ajusta a lo dibujado.
    pub y_range: Option<(f64, f64)>,
    pub title: String,
    pub x_label: String,
    pub y_label: String,
    /// Mostrar la leyenda (wxplot2d: [legend, false] la quita).
    pub legend: bool,
    /// Aspecto de cada curva, por su orden (puede haber menos que curvas).
    pub styles: Vec<Style>,
    /// La misma escala en los dos ejes.
    pub equal: bool,
    /// Color de fondo.
    pub background: Option<[u8; 3]>,
    /// Sin ejes, rejilla ni caja.
    pub bare: bool,
}

impl PlotSpec {
    pub fn style(&self, k: usize) -> Style {
        self.styles.get(k).cloned().unwrap_or_default()
    }
}

/// Valores de un mapa de calor en una rejilla de (nx + 1)×(ny + 1), por filas, y el intervalo
/// de color (sin el 1 % más bajo ni el más alto, que un polo se comería la escala).
#[allow(clippy::too_many_arguments)]
pub fn sample_density(e: &Expr, xv: &str, yv: &str, x0: f64, x1: f64, y0: f64, y1: f64, nx: usize, ny: usize) -> (Vec<f64>, f64, f64) {
    let f = numeric::FastExpr::compile(e, &[xv, yv]);
    let mut out = vec![f64::NAN; (nx + 1) * (ny + 1)];
    // Por franjas, en la mitad de los núcleos.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    let rows = (ny + 1).div_ceil(threads);
    std::thread::scope(|s| {
        for (t, part) in out.chunks_mut(rows * (nx + 1)).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (q, v) in part.iter_mut().enumerate() {
                    let x = x0 + (x1 - x0) * (q % (nx + 1)) as f64 / nx as f64;
                    let y = y0 + (y1 - y0) * (t * rows + q / (nx + 1)) as f64 / ny as f64;
                    *v = match f {
                        Some(c) => c.eval(&[x, y]),
                        None => numeric::eval_with(e, &|s| if s == xv { Some(x) } else if s == yv { Some(y) } else { None }).unwrap_or(f64::NAN),
                    };
                }
            });
        }
    });
    let mut v: Vec<f64> = out.iter().copied().filter(|v| v.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        return (out, 0.0, 1.0);
    }
    let k = v.len() / 100;
    let (lo, hi) = (v[k], v[v.len() - 1 - k]);
    if hi - lo < 1e-12 * (1.0 + hi.abs()) { (out, lo - 0.5, lo + 0.5) } else { (out, lo, hi) }
}

/// Un triángulo de una superficie: vértices y normales.
pub type Tri = [([f64; 3], [f64; 3]); 3];

/// Superficie f(x, y, z) = 0 en una caja, con n casillas por lado (cada cubo se parte en seis
/// tetraedros).
pub fn sample_implicit3d(e: &Expr, vars: &[String; 3], min: [f64; 3], max: [f64; 3], n: usize) -> Vec<Tri> {
    let names = [vars[0].as_str(), vars[1].as_str(), vars[2].as_str()];
    let fast = numeric::FastExpr::compile(e, &names);
    let f = |p: [f64; 3]| match &fast {
        Some(c) => c.eval(&p),
        None => numeric::eval_with(e, &|s| names.iter().position(|n| *n == s).map(|i| p[i])).unwrap_or(f64::NAN),
    };
    let step: [f64; 3] = std::array::from_fn(|k| (max[k] - min[k]) / n as f64);
    let at = |i: usize, j: usize, k: usize| [min[0] + step[0] * i as f64, min[1] + step[1] * j as f64, min[2] + step[2] * k as f64];
    let id = |i: usize, j: usize, k: usize| (k * (n + 1) + j) * (n + 1) + i;
    let mut v = Vec::with_capacity((n + 1).pow(3));
    for k in 0..=n {
        for j in 0..=n {
            for i in 0..=n {
                v.push(f(at(i, j, k)));
            }
        }
    }
    let normal = |p: [f64; 3]| {
        let g: [f64; 3] = std::array::from_fn(|k| {
            let h = step[k] * 1e-3;
            let (mut a, mut b) = (p, p);
            a[k] -= h;
            b[k] += h;
            (f(b) - f(a)) / (2.0 * h)
        });
        let m = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
        if m > 0.0 && m.is_finite() { g.map(|x| x / m) } else { [0.0, 0.0, 1.0] }
    };
    // Los seis tetraedros de un cubo, que comparten la diagonal 0–6.
    const CORNER: [[usize; 3]; 8] = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0], [0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]];
    const TETRA: [[usize; 4]; 6] = [[0, 5, 1, 6], [0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6]];
    let mut out = Vec::new();
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let cube: [([f64; 3], f64); 8] = std::array::from_fn(|c| {
                    let [a, b, d] = CORNER[c];
                    (at(i + a, j + b, k + d), v[id(i + a, j + b, k + d)])
                });
                if cube.iter().any(|c| !c.1.is_finite()) || cube.iter().all(|c| c.1 > 0.0) || cube.iter().all(|c| c.1 <= 0.0) {
                    continue;
                }
                for t in TETRA {
                    let (inside, outside): (Vec<usize>, Vec<usize>) = t.iter().partition(|c| cube[**c].1 <= 0.0);
                    let cut = |a: usize, b: usize| -> [f64; 3] {
                        let (p, q) = (cube[a], cube[b]);
                        let s = p.1 / (p.1 - q.1);
                        std::array::from_fn(|k| p.0[k] + (q.0[k] - p.0[k]) * s)
                    };
                    let mut push = |p: [[f64; 3]; 3]| out.push(p.map(|p| (p, normal(p))));
                    match (inside.as_slice(), outside.as_slice()) {
                        ([a], [b, c, d]) | ([b, c, d], [a]) => push([cut(*a, *b), cut(*a, *c), cut(*a, *d)]),
                        ([a, b], [c, d]) => {
                            let q = [cut(*a, *c), cut(*a, *d), cut(*b, *d), cut(*b, *c)];
                            push([q[0], q[1], q[2]]);
                            push([q[0], q[2], q[3]]);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    out
}

/// Tramos de una función en [a, b] con `n` puntos (más donde cambia rápido). Se corta
/// donde la función no existe (raíz de un negativo, log de 0…) o salta (tan x en π/2).
pub fn sample_function(expr: &Expr, var: &str, a: f64, b: f64, n: usize) -> Vec<Vec<(f64, f64)>> {
    let compiled = numeric::FastExpr::compile(expr, &[var]);
    let f = |x: f64| match &compiled {
        Some(c) => c.eval(&[x]),
        None => numeric::eval_at(expr, var, x).unwrap_or(f64::NAN),
    };
    let n = n.max(2);
    let mut xs: Vec<f64> = (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect();
    let mut ys: Vec<f64> = xs.iter().map(|&x| f(x)).collect();
    // Refina donde la curva gira mucho (dos pasadas).
    for _ in 0..2 {
        let mut nx = Vec::with_capacity(xs.len() * 2);
        let mut ny = Vec::with_capacity(xs.len() * 2);
        let span = robust_span(&ys);
        for i in 0..xs.len() {
            nx.push(xs[i]);
            ny.push(ys[i]);
            if i + 1 < xs.len() && nx.len() < 6000 {
                let (y0, y1) = (ys[i], ys[i + 1]);
                let jump = (y1 - y0).abs();
                let needs = !y0.is_finite() != !y1.is_finite() || (y0.is_finite() && y1.is_finite() && jump > 0.05 * span);
                if needs {
                    let xm = 0.5 * (xs[i] + xs[i + 1]);
                    nx.push(xm);
                    ny.push(f(xm));
                }
            }
        }
        xs = nx;
        ys = ny;
    }
    let span = robust_span(&ys);
    // Saltos de verdad: un cambio grande que no se hace pequeño al acercarse (bisección).
    let mut steps: Vec<f64> = ys.windows(2).filter(|w| w[0].is_finite() && w[1].is_finite()).map(|w| (w[1] - w[0]).abs()).collect();
    steps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let typical = steps.get(steps.len() / 2).copied().unwrap_or(0.0);
    let mut breaks: Vec<usize> = Vec::new();
    for i in 0..xs.len().saturating_sub(1) {
        let (ya, yb) = (ys[i], ys[i + 1]);
        if !ya.is_finite() || !yb.is_finite() {
            continue;
        }
        let jump = (yb - ya).abs();
        if jump <= 0.02 * span || jump <= 30.0 * typical {
            continue;
        }
        let (mut a, mut b) = (xs[i], xs[i + 1]);
        let (mut fa, mut fb) = (ya, yb);
        for _ in 0..40 {
            let m = 0.5 * (a + b);
            let fm = f(m);
            if !fm.is_finite() {
                break;
            }
            if (fm - fa).abs() > (fb - fm).abs() {
                b = m;
                fb = fm;
            } else {
                a = m;
                fa = fm;
            }
        }
        if (fb - fa).abs() > 0.5 * jump {
            breaks.push(i);
        }
    }
    let mut segs: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut cur: Vec<(f64, f64)> = Vec::new();
    for i in 0..xs.len() {
        let y = ys[i];
        if !y.is_finite() {
            if cur.len() > 1 {
                segs.push(std::mem::take(&mut cur));
            }
            cur.clear();
            continue;
        }
        if let Some(&(_, py)) = cur.last() {
            // Salto: cambio enorme comparado con lo que se ve (polo) o salto de verdad.
            if ((y - py).abs() > 2.0 * span && span > 0.0) || (i > 0 && breaks.contains(&(i - 1))) {
                if cur.len() > 1 {
                    segs.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
        cur.push((xs[i], y));
    }
    if cur.len() > 1 {
        segs.push(cur);
    }
    segs
}

/// Amplitud «normal» de los valores (del percentil 5 al 95), para no dejarse llevar
/// por los polos.
pub fn robust_span(ys: &[f64]) -> f64 {
    let mut v: Vec<f64> = ys.iter().cloned().filter(|y| y.is_finite()).collect();
    if v.len() < 2 {
        return 1.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let lo = v[v.len() / 20];
    let hi = v[v.len() - 1 - v.len() / 20];
    (hi - lo).max(1e-9)
}

/// Rango vertical cómodo para lo muestreado: percentiles con un margen.
pub fn auto_y_range(segs: &[Vec<(f64, f64)>]) -> (f64, f64) {
    let mut v: Vec<f64> = segs.iter().flatten().map(|p| p.1).filter(|y| y.is_finite()).collect();
    if v.is_empty() {
        return (-1.0, 1.0);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let k = v.len() / 50;
    let (mut lo, mut hi) = (v[k], v[v.len() - 1 - k]);
    // Si cabe todo sin recortar mucho, se ve todo.
    let (min, max) = (v[0], v[v.len() - 1]);
    if max - min <= 3.0 * (hi - lo).max(1e-9) {
        lo = min;
        hi = max;
    }
    if (hi - lo).abs() < 1e-12 {
        lo -= 1.0;
        hi += 1.0;
    }
    let pad = 0.06 * (hi - lo);
    (lo - pad, hi + pad)
}

/// Puntos de una curva paramétrica.
pub fn sample_parametric(x: &Expr, y: &Expr, var: &str, t0: f64, t1: f64, n: usize) -> Vec<Vec<(f64, f64)>> {
    let cx = numeric::FastExpr::compile(x, &[var]);
    let cy = numeric::FastExpr::compile(y, &[var]);
    let mut segs = Vec::new();
    let mut cur = Vec::new();
    for i in 0..=n {
        let t = t0 + (t1 - t0) * i as f64 / n as f64;
        let a = cx.as_ref().map(|c| c.eval(&[t])).or_else(|| numeric::eval_at(x, var, t));
        let b = cy.as_ref().map(|c| c.eval(&[t])).or_else(|| numeric::eval_at(y, var, t));
        match (a, b) {
            (Some(a), Some(b)) if a.is_finite() && b.is_finite() => cur.push((a, b)),
            _ => {
                if cur.len() > 1 {
                    segs.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() > 1 {
        segs.push(cur);
    }
    segs
}

#[allow(clippy::too_many_arguments)]
/// Curva implícita f(x, y) = 0 por «marching squares» en una rejilla: segmentos sueltos.
pub fn sample_implicit(e: &Expr, xv: &str, yv: &str, x0: f64, x1: f64, y0: f64, y1: f64, n: usize) -> Vec<Vec<(f64, f64)>> {
    let compiled = numeric::FastExpr::compile(e, &[xv, yv]);
    let f = |x: f64, y: f64| match &compiled {
        Some(c) => c.eval(&[x, y]),
        None => numeric::eval_with(e, &|s| if s == xv { Some(x) } else if s == yv { Some(y) } else { None }).unwrap_or(f64::NAN),
    };
    let (nx, ny) = (n, n);
    let dx = (x1 - x0) / nx as f64;
    let dy = (y1 - y0) / ny as f64;
    let stride = nx + 1;
    let mut grid = Vec::with_capacity(stride * (ny + 1));
    for j in 0..=ny {
        let y = y0 + j as f64 * dy;
        for i in 0..=nx {
            grid.push(f(x0 + i as f64 * dx, y));
        }
    }
    let mut segs = Vec::new();
    for j in 0..ny {
        let row0 = j * stride;
        let row1 = row0 + stride;
        let yj = y0 + j as f64 * dy;
        let yj1 = yj + dy;
        for i in 0..nx {
            let v = [grid[row0 + i], grid[row0 + i + 1], grid[row1 + i + 1], grid[row1 + i]];
            if !v[0].is_finite() || !v[1].is_finite() || !v[2].is_finite() || !v[3].is_finite() {
                continue;
            }
            let xi = x0 + i as f64 * dx;
            let xi1 = xi + dx;
            let p = [(xi, yj), (xi1, yj), (xi1, yj1), (xi, yj1)];
            let mut pts = [(0.0, 0.0); 4];
            let mut np = 0usize;
            for k in 0..4 {
                let (a, b) = (v[k], v[(k + 1) & 3]);
                if (a < 0.0) != (b < 0.0) && (a - b).abs() < 1e6 {
                    let t = a / (a - b);
                    let (pa, pb) = (p[k], p[(k + 1) & 3]);
                    pts[np] = (pa.0 + t * (pb.0 - pa.0), pa.1 + t * (pb.1 - pa.1));
                    np += 1;
                }
            }
            if np >= 2 {
                segs.push(vec![pts[0], pts[1]]);
            }
            if np == 4 {
                segs.push(vec![pts[2], pts[3]]);
            }
        }
    }
    segs
}

/// Rejilla de valores z = f(x, y): n+1 por n+1 puntos, fila a fila (y), NaN donde no existe.
#[allow(clippy::too_many_arguments)]
pub fn sample_surface(e: &Expr, xv: &str, yv: &str, x0: f64, x1: f64, y0: f64, y1: f64, n: usize) -> Vec<f64> {
    let compiled = numeric::FastExpr::compile(e, &[xv, yv]);
    let mut out = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        let y = y0 + (y1 - y0) * j as f64 / n as f64;
        for i in 0..=n {
            let x = x0 + (x1 - x0) * i as f64 / n as f64;
            let z = match &compiled {
                Some(c) => c.eval(&[x, y]),
                None => numeric::eval_with(e, &|s| if s == xv { Some(x) } else if s == yv { Some(y) } else { None }).unwrap_or(f64::NAN),
            };
            out.push(z);
        }
    }
    out
}

/// Rejilla de puntos (x(u, v), y(u, v), z(u, v)): (n+1)×(n+1), fila a fila (v).
#[allow(clippy::too_many_arguments)]
pub fn sample_parametric_surface(xe: &Expr, ye: &Expr, ze: &Expr, uv: &str, vv: &str, u0: f64, u1: f64, v0: f64, v1: f64, n: usize) -> Vec<(f64, f64, f64)> {
    let cx = numeric::FastExpr::compile(xe, &[uv, vv]);
    let cy = numeric::FastExpr::compile(ye, &[uv, vv]);
    let cz = numeric::FastExpr::compile(ze, &[uv, vv]);
    let mut out = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        let v = v0 + (v1 - v0) * j as f64 / n as f64;
        for i in 0..=n {
            let u = u0 + (u1 - u0) * i as f64 / n as f64;
            let env = |s: &str| if s == uv { Some(u) } else if s == vv { Some(v) } else { None };
            let px = cx.as_ref().map(|c| c.eval(&[u, v])).unwrap_or_else(|| numeric::eval_with(xe, &env).unwrap_or(f64::NAN));
            let py = cy.as_ref().map(|c| c.eval(&[u, v])).unwrap_or_else(|| numeric::eval_with(ye, &env).unwrap_or(f64::NAN));
            let pz = cz.as_ref().map(|c| c.eval(&[u, v])).unwrap_or_else(|| numeric::eval_with(ze, &env).unwrap_or(f64::NAN));
            out.push((px, py, pz));
        }
    }
    out
}

/// Puntos de una curva paramétrica en 3D: (x(t), y(t), z(t)).
pub fn sample_parametric_3d(xe: &Expr, ye: &Expr, ze: &Expr, var: &str, t0: f64, t1: f64, n: usize) -> Vec<Vec<(f64, f64, f64)>> {
    let cx = numeric::FastExpr::compile(xe, &[var]);
    let cy = numeric::FastExpr::compile(ye, &[var]);
    let cz = numeric::FastExpr::compile(ze, &[var]);
    let mut segs = Vec::new();
    let mut cur = Vec::new();
    for i in 0..=n {
        let t = t0 + (t1 - t0) * i as f64 / n as f64;
        let a = cx.as_ref().map(|c| c.eval(&[t])).or_else(|| numeric::eval_at(xe, var, t));
        let b = cy.as_ref().map(|c| c.eval(&[t])).or_else(|| numeric::eval_at(ye, var, t));
        let c = cz.as_ref().map(|c| c.eval(&[t])).or_else(|| numeric::eval_at(ze, var, t));
        match (a, b, c) {
            (Some(a), Some(b), Some(c)) if a.is_finite() && b.is_finite() && c.is_finite() => cur.push((a, b, c)),
            _ => {
                if cur.len() > 1 {
                    segs.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() > 1 {
        segs.push(cur);
    }
    segs
}

/// Muestrea un campo vectorial / de direcciones en una rejilla nx×ny: devuelve (x, y, vx, vy).
#[allow(clippy::too_many_arguments)]
pub fn sample_vector_field(fx: &Expr, fy: &Expr, xv: &str, yv: &str, x0: f64, x1: f64, y0: f64, y1: f64, nx: usize, ny: usize) -> Vec<(f64, f64, f64, f64)> {
    let cx = numeric::FastExpr::compile(fx, &[xv, yv]);
    let cy = numeric::FastExpr::compile(fy, &[xv, yv]);
    let mut out = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        let y = y0 + (y1 - y0) * (j as f64 + 0.5) / ny as f64;
        for i in 0..nx {
            let x = x0 + (x1 - x0) * (i as f64 + 0.5) / nx as f64;
            let env = |s: &str| if s == xv { Some(x) } else if s == yv { Some(y) } else { None };
            let vx = cx.as_ref().map(|c| c.eval(&[x, y])).unwrap_or_else(|| numeric::eval_with(fx, &env).unwrap_or(f64::NAN));
            let vy = cy.as_ref().map(|c| c.eval(&[x, y])).unwrap_or_else(|| numeric::eval_with(fy, &env).unwrap_or(f64::NAN));
            if vx.is_finite() && vy.is_finite() {
                out.push((x, y, vx, vy));
            }
        }
    }
    out
}

/// Un nivel de contorno: `(t_color_0_a_1, segmentos)`.
pub type ContourLevel = (f32, Vec<((f64, f64), (f64, f64))>);

/// Curvas de nivel f(x, y) = c_k: devuelve, por cada nivel, `(t_color_0_a_1, segmentos)`.
#[allow(clippy::too_many_arguments)]
pub fn sample_contours(e: &Expr, xv: &str, yv: &str, x0: f64, x1: f64, y0: f64, y1: f64, n: usize, levels: usize) -> Vec<ContourLevel> {
    let compiled = numeric::FastExpr::compile(e, &[xv, yv]);
    let f = |x: f64, y: f64| match &compiled {
        Some(c) => c.eval(&[x, y]),
        None => numeric::eval_with(e, &|s| if s == xv { Some(x) } else if s == yv { Some(y) } else { None }).unwrap_or(f64::NAN),
    };
    let dx = (x1 - x0) / n as f64;
    let dy = (y1 - y0) / n as f64;
    let stride = n + 1;
    let mut grid = Vec::with_capacity(stride * stride);
    let mut finite = Vec::with_capacity(stride * stride);
    for j in 0..=n {
        let y = y0 + j as f64 * dy;
        for i in 0..=n {
            let v = f(x0 + i as f64 * dx, y);
            grid.push(v);
            if v.is_finite() {
                finite.push(v);
            }
        }
    }
    if finite.len() < 4 {
        return vec![];
    }
    finite.sort_unstable_by(|a, b| a.total_cmp(b));
    let k = finite.len() / 33;
    let (lo, hi) = (finite[k], finite[finite.len() - 1 - k]);
    if (hi - lo).abs() < 1e-12 {
        return vec![];
    }
    let levels = levels.clamp(2, 30);
    // Un salto entre vecinos mucho mayor que el rango de niveles es un polo, no un corte.
    // Relativo al rango: con un tope fijo (1e6), contour_plot(10^8*(x^2 + y^2), …) salía vacío.
    let jump = 1e6 * (hi - lo);
    let mut out = Vec::with_capacity(levels);
    for l in 0..levels {
        let frac = (l as f64 + 0.5) / levels as f64;
        let c = lo + (hi - lo) * frac;
        let mut segs = Vec::new();
        for j in 0..n {
            let row0 = j * stride;
            let row1 = row0 + stride;
            let yj = y0 + j as f64 * dy;
            let yj1 = yj + dy;
            for i in 0..n {
                let v = [grid[row0 + i] - c, grid[row0 + i + 1] - c, grid[row1 + i + 1] - c, grid[row1 + i] - c];
                if !v[0].is_finite() || !v[1].is_finite() || !v[2].is_finite() || !v[3].is_finite() {
                    continue;
                }
                let xi = x0 + i as f64 * dx;
                let xi1 = xi + dx;
                let p = [(xi, yj), (xi1, yj), (xi1, yj1), (xi, yj1)];
                let mut pts = [(0.0, 0.0); 4];
                let mut np = 0usize;
                for m in 0..4 {
                    let (a, b) = (v[m], v[(m + 1) & 3]);
                    if (a < 0.0) != (b < 0.0) && (a - b).abs() < jump {
                        let t = a / (a - b);
                        let (pa, pb) = (p[m], p[(m + 1) & 3]);
                        pts[np] = (pa.0 + t * (pb.0 - pa.0), pa.1 + t * (pb.1 - pa.1));
                        np += 1;
                    }
                }
                if np >= 2 {
                    segs.push((pts[0], pts[1]));
                }
                if np == 4 {
                    segs.push((pts[2], pts[3]));
                }
            }
        }
        out.push((frac as f32, segs));
    }
    out
}

/// Integra una trayectoria de un campo vectorial (fx, fy) desde (x0, y0) hacia delante y hacia atrás
/// dentro de la ventana [xmin, xmax] × [ymin, ymax] con RK4 normalizado.
#[allow(clippy::too_many_arguments)]
pub fn trace_field_trajectory(fx: &Expr, fy: &Expr, xv: &str, yv: &str, x_start: f64, y_start: f64, xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> Vec<(f64, f64)> {
    let cx = numeric::FastExpr::compile(fx, &[xv, yv]);
    let cy = numeric::FastExpr::compile(fy, &[xv, yv]);
    let eval = |x: f64, y: f64| -> Option<(f64, f64)> {
        let env = |s: &str| if s == xv { Some(x) } else if s == yv { Some(y) } else { None };
        let vx = cx.as_ref().map(|c| c.eval(&[x, y])).unwrap_or_else(|| numeric::eval_with(fx, &env).unwrap_or(f64::NAN));
        let vy = cy.as_ref().map(|c| c.eval(&[x, y])).unwrap_or_else(|| numeric::eval_with(fy, &env).unwrap_or(f64::NAN));
        let mag = vx.hypot(vy);
        if !vx.is_finite() || !vy.is_finite() || mag < 1e-12 {
            return None;
        }
        Some((vx / mag, vy / mag))
    };
    let step = ((xmax - xmin).hypot(ymax - ymin)) / 250.0;
    let margin_x = 0.05 * (xmax - xmin);
    let margin_y = 0.05 * (ymax - ymin);
    let inside = |x: f64, y: f64| x >= xmin - margin_x && x <= xmax + margin_x && y >= ymin - margin_y && y <= ymax + margin_y;

    let trace = |dir: f64| -> Vec<(f64, f64)> {
        let h = step * dir;
        let (mut x, mut y) = (x_start, y_start);
        let mut pts = Vec::new();
        for _ in 0..400 {
            let Some((k1x, k1y)) = eval(x, y) else { break };
            let Some((k2x, k2y)) = eval(x + 0.5 * h * k1x, y + 0.5 * h * k1y) else { break };
            let Some((k3x, k3y)) = eval(x + 0.5 * h * k2x, y + 0.5 * h * k2y) else { break };
            let Some((k4x, k4y)) = eval(x + h * k3x, y + h * k3y) else { break };
            x += (h / 6.0) * (k1x + 2.0 * k2x + 2.0 * k3x + k4x);
            y += (h / 6.0) * (k1y + 2.0 * k2y + 2.0 * k3y + k4y);
            if !x.is_finite() || !y.is_finite() || !inside(x, y) {
                break;
            }
            pts.push((x, y));
        }
        pts
    };
    let mut back = trace(-1.0);
    back.reverse();
    back.push((x_start, y_start));
    back.extend(trace(1.0));
    back
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;
    use crate::simplify::simplify;

    #[test]
    fn tangente_se_corta_en_los_polos() {
        let e = simplify(&parse_expr("tan(x)").unwrap());
        let segs = sample_function(&e, "x", -4.0, 4.0, 400);
        // tan tiene polos en ±π/2 dentro de [−4, 4]: tres tramos.
        assert_eq!(segs.len(), 3);
        let e = simplify(&parse_expr("sqrt(x)").unwrap());
        let segs = sample_function(&e, "x", -1.0, 1.0, 100);
        assert_eq!(segs.len(), 1);
        assert!(segs[0][0].0 >= 0.0);
    }

    #[test]
    fn funcion_a_trozos_sin_raya_vertical() {
        let e = simplify(&parse_expr("if x < 0 then -x^2 else x^2 + 1").unwrap());
        let segs = sample_function(&e, "x", -1.0, 1.0, 400);
        assert_eq!(segs.len(), 2);
        // Una función continua y empinada no se corta.
        let e = simplify(&parse_expr("x^9").unwrap());
        assert_eq!(sample_function(&e, "x", -1.5, 1.5, 400).len(), 1);
    }

    #[test]
    fn circulo_implicito() {
        let e = simplify(&parse_expr("x^2 + y^2 - 1").unwrap());
        let segs = sample_implicit(&e, "x", "y", -2.0, 2.0, -2.0, 2.0, 40);
        assert!(segs.len() > 20);
        for s in segs {
            for (x, y) in s {
                assert!(((x * x + y * y).sqrt() - 1.0).abs() < 0.05);
            }
        }
    }

    #[test]
    fn graficas_3d_parametricas() {
        // Esfera paramétrica: todos los puntos tienen radio 1
        let xe = simplify(&parse_expr("sin(u)*cos(v)").unwrap());
        let ye = simplify(&parse_expr("sin(u)*sin(v)").unwrap());
        let ze = simplify(&parse_expr("cos(u)").unwrap());
        let pts = sample_parametric_surface(&xe, &ye, &ze, "u", "v", 0.0, std::f64::consts::PI, 0.0, 2.0 * std::f64::consts::PI, 16);
        assert_eq!(pts.len(), 17 * 17);
        for (x, y, z) in pts {
            assert!(((x * x + y * y + z * z).sqrt() - 1.0).abs() < 1e-12);
        }
        // Hélice 3D
        let hx = simplify(&parse_expr("cos(t)").unwrap());
        let hy = simplify(&parse_expr("sin(t)").unwrap());
        let hz = simplify(&parse_expr("t/4").unwrap());
        let segs = sample_parametric_3d(&hx, &hy, &hz, "t", 0.0, 6.0 * std::f64::consts::PI, 100);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].len(), 101);
        for &(x, y, _) in &segs[0] {
            assert!(((x * x + y * y).sqrt() - 1.0).abs() < 1e-12);
        }
    }
}
