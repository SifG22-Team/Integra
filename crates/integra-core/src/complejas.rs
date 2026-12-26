//! Evaluación rápida de funciones complejas f(z) y su coloreado de dominio: el tono es el
//! argumento de f(z) y los anillos marcan cada vez que se dobla su módulo.

use crate::expr::Expr;
use crate::numeric;
use std::f64::consts::PI;

/// Un número complejo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

/// a + b·i
pub const fn c(re: f64, im: f64) -> C {
    C { re, im }
}

impl std::ops::Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        c(self.re + o.re, self.im + o.im)
    }
}

impl std::ops::Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        c(self.re - o.re, self.im - o.im)
    }
}

impl std::ops::Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        c(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

impl std::ops::Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let m = o.re * o.re + o.im * o.im;
        c((self.re * o.re + self.im * o.im) / m, (self.im * o.re - self.re * o.im) / m)
    }
}

impl C {
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    fn scale(self, k: f64) -> C {
        c(self.re * k, self.im * k)
    }

    fn exp(self) -> C {
        let m = self.re.exp();
        c(m * self.im.cos(), m * self.im.sin())
    }

    fn ln(self) -> C {
        c(self.abs().ln(), self.arg())
    }

    fn powi(self, n: i32) -> C {
        let (mut r, mut b, mut k) = (c(1.0, 0.0), self, n.unsigned_abs());
        while k > 0 {
            if k & 1 == 1 {
                r = r * b;
            }
            b = b * b;
            k >>= 1;
        }
        if n < 0 { c(1.0, 0.0) / r } else { r }
    }

    fn pow(self, w: C) -> C {
        if self == c(0.0, 0.0) {
            return if w.re > 0.0 { c(0.0, 0.0) } else { c(f64::INFINITY, 0.0) };
        }
        (self.ln() * w).exp()
    }

    fn sqrt(self) -> C {
        let m = self.abs();
        let re = ((m + self.re) / 2.0).max(0.0).sqrt();
        let im = ((m - self.re) / 2.0).max(0.0).sqrt();
        c(re, if self.im < 0.0 { -im } else { im })
    }

    fn sinh(self) -> C {
        c(self.re.sinh() * self.im.cos(), self.re.cosh() * self.im.sin())
    }

    fn cosh(self) -> C {
        c(self.re.cosh() * self.im.cos(), self.re.sinh() * self.im.sin())
    }

    /// i·z
    fn turn(self) -> C {
        c(-self.im, self.re)
    }

    fn sin(self) -> C {
        c(self.re.sin() * self.im.cosh(), self.re.cos() * self.im.sinh())
    }

    fn cos(self) -> C {
        c(self.re.cos() * self.im.cosh(), -self.re.sin() * self.im.sinh())
    }
}

/// Γ(z) (Lanczos, con la fórmula de reflexión a la izquierda).
pub fn gamma(z: C) -> C {
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if z.re < 0.5 {
        return c(PI, 0.0) / (z.scale(PI).sin() * gamma(c(1.0, 0.0) - z));
    }
    let w = z - c(1.0, 0.0);
    let mut s = c(G[0], 0.0);
    for (k, g) in G.iter().enumerate().skip(1) {
        s = s + c(*g, 0.0) / (w + c(k as f64, 0.0));
    }
    let t = w + c(7.5, 0.0);
    ((w + c(0.5, 0.0)) * t.ln() - t).exp().scale((2.0 * PI).sqrt()) * s
}

/// ζ(s): método de Borwein, y la ecuación funcional a la izquierda de Re s = 1/2.
pub fn zeta(s: C) -> C {
    const N: usize = 60;
    thread_local! {
        /// d_k/d_n − 1 de Borwein, ya calculados.
        static D: Vec<f64> = {
            let mut t = 1.0 / N as f64;
            let mut sum = t;
            let mut d = vec![sum];
            for i in 0..N {
                // término (n + i − 1)!·4^i/((n − i)!·(2i)!)
                t *= 4.0 * (N + i) as f64 * (N - i) as f64 / ((2 * i + 1) as f64 * (2 * i + 2) as f64);
                sum += t;
                d.push(sum);
            }
            let last = d[N];
            d.iter().map(|v| v / last - 1.0).collect()
        };
    }
    let one = c(1.0, 0.0);
    if s.re < 0.5 {
        let f = c(2.0, 0.0).pow(s) * c(PI, 0.0).pow(s - one) * s.scale(PI / 2.0).sin() * gamma(one - s);
        return f * zeta(one - s);
    }
    let sum = D.with(|d| {
        let mut sum = c(0.0, 0.0);
        for (k, v) in d.iter().take(N).enumerate() {
            let t = (s.scale(-((k + 1) as f64).ln())).exp().scale(*v);
            sum = if k % 2 == 0 { sum + t } else { sum - t };
        }
        sum
    });
    let den = one - c(2.0, 0.0).pow(one - s);
    c(0.0, 0.0) - sum / den
}

enum Node {
    Z,
    K(C),
    Add(Vec<Node>),
    Mul(Vec<Node>),
    Int(Box<Node>, i32),
    Pow(Box<Node>, Box<Node>),
    Exp(Box<Node>),
    Fun(fn(C) -> C, Box<Node>),
}

/// f(z) preparada para evaluarse muchas veces.
pub struct Function {
    root: Node,
}

fn build(e: &Expr, z: &str) -> Option<Node> {
    if e.free_of_sym(z) && e.free_of_sym("i") {
        return numeric::approx(e).map(|v| Node::K(c(v, 0.0)));
    }
    let list = |v: &[Expr]| v.iter().map(|u| build(u, z)).collect::<Option<Vec<_>>>();
    Some(match e {
        Expr::Sym(s) if s == z => Node::Z,
        Expr::Sym(s) if s == "i" => Node::K(c(0.0, 1.0)),
        Expr::Add(v) => Node::Add(list(v)?),
        Expr::Mul(v) => Node::Mul(list(v)?),
        Expr::Pow(b, k) if b.is_sym("e") => Node::Exp(Box::new(build(k, z)?)),
        Expr::Pow(b, k) => match k.as_i64() {
            Some(n) if n.abs() < 1000 => Node::Int(Box::new(build(b, z)?), n as i32),
            _ if **k == Expr::frac(1, 2) => Node::Fun(C::sqrt, Box::new(build(b, z)?)),
            _ => Node::Pow(Box::new(build(b, z)?), Box::new(build(k, z)?)),
        },
        Expr::Fun(n, a) if a.len() == 1 => {
            let f: fn(C) -> C = match n.as_str() {
                "log" => C::ln,
                "sin" => C::sin,
                "cos" => C::cos,
                "tan" => |w| w.sin() / w.cos(),
                "cot" => |w| w.cos() / w.sin(),
                "sec" => |w| c(1.0, 0.0) / w.cos(),
                "csc" => |w| c(1.0, 0.0) / w.sin(),
                "sinh" => C::sinh,
                "cosh" => C::cosh,
                "tanh" => |w| w.sinh() / w.cosh(),
                "sqrt" => C::sqrt,
                "abs" => |w| c(w.abs(), 0.0),
                "gamma" => gamma,
                "factorial" => |w| gamma(w + c(1.0, 0.0)),
                "zeta" => zeta,
                // atan z = (ln(1 + iz) − ln(1 − iz))/(2i)
                "atan" => |w| ((c(1.0, 0.0) + w.turn()).ln() - (c(1.0, 0.0) - w.turn()).ln()) / c(0.0, 2.0),
                // asin z = −i·ln(iz + √(1 − z²))
                "asin" => |w| c(0.0, -1.0) * (w.turn() + (c(1.0, 0.0) - w * w).sqrt()).ln(),
                "acos" => |w| c(PI / 2.0, 0.0) - c(0.0, -1.0) * (w.turn() + (c(1.0, 0.0) - w * w).sqrt()).ln(),
                "conjugate" => |w| c(w.re, -w.im),
                "realpart" | "re" => |w| c(w.re, 0.0),
                "imagpart" | "im" => |w| c(w.im, 0.0),
                _ => return None,
            };
            Node::Fun(f, Box::new(build(&a[0], z)?))
        }
        _ => return None,
    })
}

fn run(n: &Node, z: C) -> C {
    match n {
        Node::Z => z,
        Node::K(k) => *k,
        Node::Add(v) => v.iter().fold(c(0.0, 0.0), |s, u| s + run(u, z)),
        Node::Mul(v) => v.iter().fold(c(1.0, 0.0), |s, u| s * run(u, z)),
        Node::Int(b, k) => run(b, z).powi(*k),
        Node::Pow(b, k) => run(b, z).pow(run(k, z)),
        Node::Exp(k) => run(k, z).exp(),
        Node::Fun(f, u) => f(run(u, z)),
    }
}

impl Function {
    /// `None` si `e` usa algo que no se sabe calcular con números complejos.
    pub fn compile(e: &Expr, z: &str) -> Option<Function> {
        build(e, z).map(|root| Function { root })
    }

    pub fn eval(&self, z: C) -> C {
        run(&self.root, z)
    }
}

/// Color de un valor complejo: tono según el argumento; los ceros se van a negro, los polos
/// a blanco, y los anillos y radios finos marcan |f| = 2ᵏ y arg f = kπ/6.
pub fn domain_color(w: C) -> [f32; 3] {
    let m = w.abs();
    if m.is_nan() {
        return [0.5, 0.5, 0.5];
    }
    if m.is_infinite() {
        return [1.0, 1.0, 1.0];
    }
    if m == 0.0 {
        return [0.0, 0.0, 0.0];
    }
    let h = (w.arg() / (2.0 * PI)).rem_euclid(1.0);
    let l = m.log2();
    let ring = l - l.floor();
    let ray = (h * 12.0).fract();
    // Dientes de sierra suaves: dan relieve sin esconder el tono.
    let shade = 0.74 + 0.18 * ring + 0.08 * ray;
    // Rueda de color con luminosidad más pareja que la de HSV.
    let wave = |s: f64| 0.5 + 0.5 * (2.0 * PI * (h - s)).cos();
    let mut rgb = [wave(0.0), wave(0.36), wave(0.67)].map(|v| (0.10 + 0.90 * v.powf(0.85)) * shade);
    // Hacia blanco en los polos (sin llegar: que se siga viendo el tono donde f es enorme) y hacia negro en los ceros, despacio.
    let far = (l / 9.0).clamp(-1.0, 1.0);
    let k = far.abs().powi(2);
    for v in &mut rgb {
        *v = if far > 0.0 { *v + (1.0 - *v) * k * 0.8 } else { *v * (1.0 - 0.92 * k) };
    }
    rgb.map(|v| v.clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(src: &str, re: f64, im: f64) -> C {
        let e = crate::simplify::simplify(&crate::parse::parse_expr(src).unwrap());
        Function::compile(&e, "z").unwrap().eval(c(re, im))
    }

    fn close(a: C, re: f64, im: f64) {
        assert!((a - c(re, im)).abs() < 1e-9 * (1.0 + a.abs()), "{a:?} ≠ {re} + {im}i");
    }

    #[test]
    fn valores_complejos() {
        close(at("z^2 + 1", 0.0, 1.0), 0.0, 0.0);
        close(at("exp(z)", 0.0, PI), -1.0, 0.0);
        close(at("sin(z)^2 + cos(z)^2", 1.3, -0.7), 1.0, 0.0);
        close(at("sin(asin(z))", 0.4, 0.9), 0.4, 0.9);
        close(at("tan(atan(z))", 0.4, 0.3), 0.4, 0.3);
        close(at("i^z", 1.0, 0.0), 0.0, 1.0);
        // Γ(5) = 24, Γ(1/2) = √π, Γ(z + 1) = z·Γ(z)
        close(gamma(c(5.0, 0.0)), 24.0, 0.0);
        close(gamma(c(0.5, 0.0)), PI.sqrt(), 0.0);
        let z = c(-1.3, 0.8);
        close(gamma(z + c(1.0, 0.0)) - z * gamma(z), 0.0, 0.0);
        // ζ(2) = π²/6, ζ(−1) = −1/12, y el primer cero no trivial
        close(zeta(c(2.0, 0.0)), PI * PI / 6.0, 0.0);
        close(zeta(c(-1.0, 0.0)), -1.0 / 12.0, 0.0);
        assert!(zeta(c(0.5, 14.134_725_141_734_693)).abs() < 1e-9);
    }

    #[test]
    fn el_tono_es_el_argumento() {
        // Positivo real, rojo; los ceros, negros; los polos, blancos.
        let [r, g, b] = domain_color(c(1.0, 0.0));
        assert!(r > g && r > b);
        assert_eq!(domain_color(c(0.0, 0.0)), [0.0; 3]);
        assert_eq!(domain_color(c(f64::INFINITY, 0.0)), [1.0; 3]);
    }
}
