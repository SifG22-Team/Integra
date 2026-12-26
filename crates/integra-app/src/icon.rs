// Iconos de Integra, dibujados aquí (sin archivos de imagen) para la ventana, para el
// ejecutable y para el logotipo que se ve dentro del programa. El archivo se incluye
// también desde build.rs, así que no depende de nada más.
//
// El logotipo: un cuadrado de esquinas redondas con un degradado de azul a violeta, el
// «área bajo la curva» en claro al fondo y el signo de la integral en blanco, con sus
// remates redondos. En los tamaños pequeños (barra de tareas, pestañas) se quita el fondo
// y se engorda el trazo para que se lea.

/// Curva del signo ∫ (una cúbica de Bézier en el cuadro unidad, de arriba abajo).
const SPINE: [(f32, f32); 4] = [(0.685, 0.175), (0.47, -0.25), (0.53, 1.25), (0.315, 0.825)];

fn spine_point(t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let p = SPINE;
    (
        u * u * u * p[0].0 + 3.0 * u * u * t * p[1].0 + 3.0 * u * t * t * p[2].0 + t * t * t * p[3].0,
        u * u * u * p[0].1 + 3.0 * u * u * t * p[1].1 + 3.0 * u * t * t * p[2].1 + t * t * t * p[3].1,
    )
}

/// Cuánta «tinta» del signo ∫ cae en el punto (fx, fy) para un signo dentro del cuadro
/// [x0, x0 + w] × [y0, y0 + h]. `thick` es medio grosor del trazo en su parte más ancha y
/// `soft` lo que se difumina el borde (0,5 = un píxel de suavizado).
#[allow(clippy::too_many_arguments)]
fn integral_ink(fx: f32, fy: f32, x0: f32, y0: f32, w: f32, h: f32, thick: f32, soft: f32) -> f32 {
    let mut best = f32::MAX;
    let mut best_t = 0.0;
    for i in 0..=120 {
        let t = i as f32 / 120.0;
        let (x, y) = spine_point(t);
        let d = (x0 + x * w - fx).powi(2) + (y0 + y * h - fy).powi(2);
        if d < best {
            best = d;
            best_t = t;
        }
    }
    // Más grueso en el centro y fino hacia las puntas, como el signo impreso.
    let width = thick * (0.40 + 0.60 * (1.0 - (2.0 * best_t - 1.0).powi(4)));
    let mut ink = ((width - best.sqrt()) / (2.0 * soft) + 0.5).clamp(0.0, 1.0);
    // Remates redondos en los dos extremos.
    let ball = thick * 1.22;
    for end in [SPINE[0], SPINE[3]] {
        let d = ((x0 + end.0 * w - fx).powi(2) + (y0 + end.1 * h - fy).powi(2)).sqrt();
        ink = ink.max(((ball - d) / (2.0 * soft) + 0.5).clamp(0.0, 1.0));
    }
    ink
}

/// Cuánto del punto cae dentro de un cuadrado de lado `s` con las esquinas redondeadas.
fn squircle(fx: f32, fy: f32, s: f32, radius: f32) -> f32 {
    let dx = (fx - s / 2.0).abs() - (s / 2.0 - radius);
    let dy = (fy - s / 2.0).abs() - (s / 2.0 - radius);
    let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - radius;
    (0.5 - outside).clamp(0.0, 1.0)
}

/// Color del fondo del logotipo en el punto (u, v) del cuadro unidad.
fn brand_gradient(u: f32, v: f32) -> (f32, f32, f32) {
    // Diagonal de azul vivo (arriba a la izquierda) a violeta (abajo a la derecha).
    let t = ((u + v) / 2.0).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let (a, b) = ((58.0, 140.0, 255.0), (78.0, 62.0, 218.0));
    let mut c = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t);
    // Brillo suave arriba a la izquierda.
    let glow = (1.0 - ((u - 0.22).powi(2) + (v - 0.12).powi(2)).sqrt() / 0.75).clamp(0.0, 1.0);
    let k = 0.22 * glow * glow;
    c.0 += (255.0 - c.0) * k;
    c.1 += (255.0 - c.1) * k;
    c.2 += (255.0 - c.2) * k;
    c
}

/// Altura (en el cuadro unidad, hacia abajo) de la curva del fondo en la abscisa u.
fn backdrop_curve(u: f32) -> f32 {
    0.80 - 0.34 * (-((u - 0.70) / 0.26).powi(2)).exp() - 0.10 * (-((u - 0.22) / 0.20).powi(2)).exp()
}

/// Icono de la aplicación.
pub fn icon_rgba(n: usize) -> Vec<u8> {
    let mut px = vec![0u8; n * n * 4];
    let s = n as f32;
    let small = n < 40;
    let radius = 0.225 * s;
    // Trazo más gordo cuanto más pequeño es el icono.
    let thick = if n <= 20 { 0.072 } else if small { 0.062 } else { 0.049 } * s;
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = squircle(fx, fy, s, radius);
            if a <= 0.0 {
                continue;
            }
            let (u, v) = (fx / s, fy / s);
            let (mut r, mut g, mut b) = brand_gradient(u, v);
            if !small {
                // Área bajo la curva, en claro, y la curva.
                let curve = backdrop_curve(u) * s;
                let under = ((fy - curve) / 1.2 + 0.5).clamp(0.0, 1.0);
                let line = (1.0 - ((fy - curve).abs() - 0.008 * s).max(0.0) / 1.2).clamp(0.0, 1.0);
                let k = 0.13 * under + 0.20 * line;
                r += (255.0 - r) * k;
                g += (255.0 - g) * k;
                b += (255.0 - b) * k;
                // Sombra del signo, un poco abajo.
                let shadow = integral_ink(fx, fy - 0.022 * s, 0.0, 0.0, s, s, thick * 1.15, 0.035 * s);
                let k = 0.26 * shadow;
                r *= 1.0 - k;
                g *= 1.0 - k * 0.9;
                b *= 1.0 - k * 0.7;
            }
            let ink = integral_ink(fx, fy, 0.0, 0.0, s, s, thick, 0.5);
            let k = (y * n + x) * 4;
            px[k] = (r + (255.0 - r) * ink).clamp(0.0, 255.0) as u8;
            px[k + 1] = (g + (255.0 - g) * ink).clamp(0.0, 255.0) as u8;
            px[k + 2] = (b + (255.0 - b) * ink).clamp(0.0, 255.0) as u8;
            px[k + 3] = (a * 255.0) as u8;
        }
    }
    px
}

/// Icono de los cuadernos `.integra`: una hoja blanca con la esquina doblada, el signo
/// de la integral con los colores del logotipo y una franja abajo.
#[allow(dead_code)] // solo lo usa build.rs
pub fn doc_icon_rgba(n: usize) -> Vec<u8> {
    let mut px = vec![0u8; n * n * 4];
    let s = n as f32;
    let (left, right, top, bottom) = (0.16 * s, 0.84 * s, 0.04 * s, 0.96 * s);
    let fold = 0.22 * s;
    let border = (s / 40.0).max(1.0);
    let thick = if n < 40 { 0.062 } else { 0.048 } * s;
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if fx < left || fx > right || fy < top || fy > bottom {
                continue;
            }
            // Esquina doblada arriba a la derecha
            let cx = fx - (right - fold);
            let cy = fy - top;
            if cx > 0.0 && cy < fold && cx > cy {
                continue;
            }
            let in_fold = cx > 0.0 && cy < fold;
            let edge = (fx - left).min(right - fx).min(fy - top).min(bottom - fy).min(if in_fold { ((cx - cy) / std::f32::consts::SQRT_2).abs() } else { f32::MAX });
            let (mut r, mut g, mut b) = (255.0, 255.0, 255.0);
            if in_fold {
                (r, g, b) = (216.0, 224.0, 240.0);
            }
            let brand = brand_gradient((fx - left) / (right - left), fy / s);
            // Franja de color abajo
            if fy > bottom - 0.17 * s {
                (r, g, b) = brand;
            }
            let ink = integral_ink(fx, fy, 0.25 * s, 0.14 * s, 0.50 * s, 0.56 * s, thick, 0.5);
            r += (brand.0 - r) * ink;
            g += (brand.1 - g) * ink;
            b += (brand.2 - b) * ink;
            if edge < border {
                (r, g, b) = (126.0, 136.0, 160.0);
            }
            let k = (y * n + x) * 4;
            px[k] = r as u8;
            px[k + 1] = g as u8;
            px[k + 2] = b as u8;
            px[k + 3] = 255;
        }
    }
    px
}
