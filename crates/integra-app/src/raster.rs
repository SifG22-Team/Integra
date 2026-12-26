// Dibujo de escenas 3D punto a punto, con profundidad, para los documentos: en un PDF o un SVG
// miles de triángulos sueltos dejan costuras finas entre unos y otros, y una curva apoyada en
// una superficie se corta mal. Aquí cada punto de la imagen se queda con lo que está más cerca.

use eframe::egui::Color32;

/// Punto en la imagen (en puntos de imagen) y su distancia (mayor, más lejos).
pub type V = (f32, f32, f32);

pub enum Prim {
    Tri { p: [V; 3], c: [Color32; 3] },
    /// Tramo de curva redondo, de radio `r`; `k` pasa de puntos de imagen a distancia.
    Capsule { a: V, b: V, r: f32, k: f32, c: Color32 },
}

impl Prim {
    fn opaque(&self) -> bool {
        match self {
            Prim::Tri { c, .. } => c.iter().all(|c| c.a() == 255),
            Prim::Capsule { c, .. } => c.a() == 255,
        }
    }

    fn far(&self) -> f32 {
        match self {
            Prim::Tri { p, .. } => (p[0].2 + p[1].2 + p[2].2) / 3.0,
            Prim::Capsule { a, b, .. } => 0.5 * (a.2 + b.2),
        }
    }
}

/// Franja de filas de la imagen.
struct Band<'a> {
    w: usize,
    y0: usize,
    color: &'a mut [[f32; 4]],
    depth: &'a mut [f32],
}

fn channels(c: Color32) -> [f32; 4] {
    [c.r() as f32, c.g() as f32, c.b() as f32, c.a() as f32]
}

impl Band<'_> {
    fn rows(&self) -> usize {
        self.depth.len() / self.w
    }

    /// Columnas y filas de esta franja que toca un rectángulo.
    fn cover(&self, x0: f32, x1: f32, y0: f32, y1: f32) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let cut = |a: f32, b: f32, from: usize, n: usize| {
            let lo = (a - 0.5).ceil().max(from as f32) as usize;
            let hi = ((b - 0.5).floor() + 1.0).clamp(0.0, (from + n) as f32) as usize;
            lo..hi.max(lo)
        };
        (cut(x0, x1, 0, self.w), cut(y0, y1, self.y0, self.rows()))
    }

    fn put(&mut self, x: usize, y: usize, z: f32, c: [f32; 4], solid: bool) {
        let i = (y - self.y0) * self.w + x;
        if z > self.depth[i] {
            return;
        }
        if solid {
            self.depth[i] = z;
            self.color[i] = c;
        } else {
            let keep = 1.0 - c[3] / 255.0;
            for (d, s) in self.color[i].iter_mut().zip(c) {
                *d = s + *d * keep;
            }
        }
    }

    fn draw(&mut self, prim: &Prim) {
        let solid = prim.opaque();
        match prim {
            Prim::Tri { p, c } => {
                let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
                if !area.is_finite() || area.abs() < 1e-9 {
                    return;
                }
                let span = |f: fn(&V) -> f32| p.iter().map(f).fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
                let ((x0, x1), (y0, y1)) = (span(|v| v.0), span(|v| v.1));
                let c = c.map(channels);
                let (cols, rows) = self.cover(x0, x1, y0, y1);
                let edge = |a: V, b: V, x: f32, y: f32| ((b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)) / area;
                for y in rows {
                    for x in cols.clone() {
                        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                        let w = [edge(p[1], p[2], fx, fy), edge(p[2], p[0], fx, fy), edge(p[0], p[1], fx, fy)];
                        // Un pelo de margen: que entre dos triángulos vecinos no quede hueco.
                        if w.iter().any(|w| *w < -1e-4) {
                            continue;
                        }
                        let z = w[0] * p[0].2 + w[1] * p[1].2 + w[2] * p[2].2;
                        self.put(x, y, z, std::array::from_fn(|k| w[0] * c[0][k] + w[1] * c[1][k] + w[2] * c[2][k]), solid);
                    }
                }
            }
            Prim::Capsule { a, b, r, k, c } => {
                if ![a.0, a.1, a.2, b.0, b.1, b.2].iter().all(|v| v.is_finite()) {
                    return;
                }
                let c = channels(*c);
                let (cols, rows) = self.cover(a.0.min(b.0) - r, a.0.max(b.0) + r, a.1.min(b.1) - r, a.1.max(b.1) + r);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len2 = dx * dx + dy * dy;
                for y in rows {
                    for x in cols.clone() {
                        let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                        let t = if len2 > 0.0 { ((px * dx + py * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                        let off = (px - t * dx).powi(2) + (py - t * dy).powi(2);
                        if off <= r * r {
                            self.put(x, y, a.2 + (b.2 - a.2) * t - (r * r - off).sqrt() * k, c, solid);
                        }
                    }
                }
            }
        }
    }
}

/// Imagen de `w` × `h` puntos (de arriba abajo, con fondo transparente). `fine` puntos de
/// muestra por lado y punto de imagen; las coordenadas de `prims` ya van en puntos de muestra.
pub fn render(w: usize, h: usize, fine: usize, prims: &[Prim]) -> Vec<Color32> {
    let (sw, sh) = (w * fine, h * fine);
    let mut color = vec![[0.0f32; 4]; sw * sh];
    let mut depth = vec![f32::INFINITY; sw * sh];
    // Lo opaco, en cualquier orden; lo transparente, después y de lejos a cerca.
    let mut order: Vec<&Prim> = prims.iter().filter(|p| p.opaque()).collect();
    let mut glass: Vec<&Prim> = prims.iter().filter(|p| !p.opaque()).collect();
    glass.sort_by(|a, b| b.far().total_cmp(&a.far()));
    order.extend(glass);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    let rows = sh.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (t, (color, depth)) in color.chunks_mut(rows * sw).zip(depth.chunks_mut(rows * sw)).enumerate() {
            let order = &order;
            s.spawn(move || {
                let mut band = Band { w: sw, y0: t * rows, color, depth };
                for p in order {
                    band.draw(p);
                }
            });
        }
    });
    let n = (fine * fine) as f32;
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w * fine, i / w * fine);
            let mut sum = [0.0f32; 4];
            for j in 0..fine {
                for c in &color[(y + j) * sw + x..][..fine] {
                    for (s, v) in sum.iter_mut().zip(c) {
                        *s += v;
                    }
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / n).round().clamp(0.0, 255.0) as u8);
            Color32::from_rgba_premultiplied(r, g, b, a)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color32 = Color32::from_rgb(255, 0, 0);
    const BLUE: Color32 = Color32::from_rgb(0, 0, 255);

    fn square(z: f32, c: Color32) -> [Prim; 2] {
        let v = [(0.0, 0.0, z), (20.0, 0.0, z), (20.0, 20.0, z), (0.0, 20.0, z)];
        [Prim::Tri { p: [v[0], v[1], v[2]], c: [c; 3] }, Prim::Tri { p: [v[0], v[2], v[3]], c: [c; 3] }]
    }

    #[test]
    fn manda_lo_mas_cercano_y_no_quedan_costuras() {
        let mut prims: Vec<Prim> = square(1.0, RED).into();
        prims.extend(square(2.0, BLUE));
        let img = render(10, 10, 2, &prims);
        assert!(img.iter().all(|c| *c == RED), "{img:?}");
    }

    #[test]
    fn transparencia_y_tramos_redondos() {
        let glass = Color32::from_rgba_unmultiplied(255, 0, 0, 128);
        let mut prims: Vec<Prim> = square(1.0, glass).into();
        prims.extend(square(2.0, BLUE));
        let c = render(10, 10, 2, &prims)[25];
        assert!(c.r() > 100 && c.b() > 100 && c.a() == 255, "{c:?}");
        let line = [Prim::Capsule { a: (4.0, 10.0, 0.0), b: (16.0, 10.0, 0.0), r: 3.0, k: 0.01, c: RED }];
        let img = render(10, 10, 2, &line);
        assert_eq!(img[5 * 10 + 5], RED);
        assert_eq!(img[0], Color32::TRANSPARENT);
    }
}
