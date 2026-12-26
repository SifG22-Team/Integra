//! Más funciones especiales: poligamma, polilogaritmo, Bessel I, Y y K, y Airy. De cada una, el
//! valor en decimal, los valores exactos conocidos y la derivada.

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::expr::Expr;
use crate::num::Num;
use crate::numeric::{bessel_j, digamma, gamma, zeta};
use crate::simplify::{add, div, func, ln, mul, neg, pow, sqrt, sub};

const PI: f64 = std::f64::consts::PI;

/// Constante de Catalan, G = 1 − 1/9 + 1/25 − …
pub const CATALAN: f64 = 0.915_965_594_177_219;

/// Valor en decimal, si la función es de aquí.
pub fn apply(name: &str, a: &[f64]) -> Option<f64> {
    Some(match (name, a) {
        ("polygamma", [m, x]) if *m >= 0.0 && m.fract() == 0.0 => polygamma(*m as u32, *x),
        ("polylog", [s, x]) if s.fract() == 0.0 => polylog(*s as i32, *x),
        ("bessel_i", [n, x]) => bessel_i(*n, *x),
        ("bessel_y", [n, x]) => bessel_y(*n, *x),
        ("bessel_k", [n, x]) => bessel_k(*n, *x),
        ("binomial", [n, k]) if *k >= 0.0 && k.fract() == 0.0 && *k < 400.0 => {
            // Con el lado corto: C(60, 58) = C(60, 2).
            let m = if n.fract() == 0.0 && *n >= *k { k.min(n - k) } else { *k };
            (0..m as i64).fold(1.0, |a, j| a * (n - j as f64) / (j as f64 + 1.0))
        }
        ("binomial", [n, k]) => gamma(n + 1.0) / (gamma(k + 1.0) * gamma(n - k + 1.0)),
        ("harmonic", [n]) => digamma(n + 1.0) + std::f64::consts::EULER_GAMMA,
        ("jacobi_sn", [u, k]) => jacobi(*u, *k)[0],
        ("jacobi_cn", [u, k]) => jacobi(*u, *k)[1],
        ("jacobi_dn", [u, k]) => jacobi(*u, *k)[2],
        ("elliptic_f", [p, k]) => elliptic_incomplete(*p, *k)[0],
        ("elliptic_ei", [p, k]) => elliptic_incomplete(*p, *k)[1],
        ("elliptic_k", [k]) => crate::numeric::elliptic_k(*k),
        ("elliptic_e", [k]) => crate::numeric::elliptic_e(*k),
        ("airy_ai", [x]) => airy(*x)[0],
        ("airy_dai", [x]) => airy(*x)[1],
        ("airy_bi", [x]) => airy(*x)[2],
        ("airy_dbi", [x]) => airy(*x)[3],
        _ => return None,
    })
}

/// El nombre fijo de una función de aquí que solo se calcula con `apply` (lo usa `FastExpr`).
pub fn numeric_name(name: &str) -> Option<&'static str> {
    const LIST: [&str; 18] = [
        "polygamma", "polylog", "bessel_i", "bessel_y", "bessel_k", "binomial", "harmonic", "airy_ai", "airy_dai", "airy_bi", "airy_dbi", "jacobi_sn", "jacobi_cn", "jacobi_dn", "elliptic_f", "elliptic_ei",
        "elliptic_k", "elliptic_e",
    ];
    LIST.iter().find(|n| **n == name).copied()
}

/// sn, cn y dn de Jacobi de módulo k (0 ≤ k ≤ 1), por la media aritmético-geométrica.
pub fn jacobi(u: f64, k: f64) -> [f64; 3] {
    if !(k.abs() <= 1.0 && u.is_finite()) {
        return [f64::NAN; 3];
    }
    if 1.0 - k.abs() < 1e-14 {
        let s = 1.0 / u.cosh();
        return [u.tanh(), s, s];
    }
    let (mut a, mut b) = (1.0f64, (1.0 - k * k).sqrt());
    let mut cs = [0.0f64; 12];
    let mut aa = [0.0f64; 12];
    let mut n = 0;
    let mut c = k.abs();
    (cs[0], aa[0]) = (c, a);
    while c.abs() > 1e-16 * a && n < 11 {
        c = 0.5 * (a - b);
        (a, b) = (0.5 * (a + b), (a * b).sqrt());
        n += 1;
        (cs[n], aa[n]) = (c, a);
    }
    let mut phi = (1u64 << n) as f64 * a * u;
    let mut last = phi;
    for j in (1..=n).rev() {
        last = phi;
        phi = 0.5 * (phi + (cs[j] / aa[j] * phi.sin()).clamp(-1.0, 1.0).asin());
    }
    let (s, co) = phi.sin_cos();
    let d = (last - phi).cos();
    // dn = cos φ/cos(φ₁ − φ₀), salvo cerca de cn = 0.
    let dn = if n > 0 && d.abs() > 0.1 { co / d } else { (1.0 - k * k * s * s).sqrt() };
    [s, co, dn]
}

/// Integrales elípticas incompletas F(φ, k) y E(φ, k), con las formas de Carlson.
pub fn elliptic_incomplete(phi: f64, k: f64) -> [f64; 2] {
    if !phi.is_finite() || !k.is_finite() {
        return [f64::NAN; 2];
    }
    // Se reduce a |φ| ≤ π/2: F(φ + nπ) = F(φ) + 2nK.
    let turns = (phi / PI).round();
    let r = phi - turns * PI;
    let (s, c) = r.sin_cos();
    let q = 1.0 - k * k * s * s;
    if q < 0.0 {
        return [f64::NAN; 2];
    }
    let f = s * carlson_rf(c * c, q, 1.0);
    let e = f - k * k * s * s * s * carlson_rd(c * c, q, 1.0) / 3.0;
    if turns == 0.0 {
        return [f, e];
    }
    [f + 2.0 * turns * crate::numeric::elliptic_k(k), e + 2.0 * turns * crate::numeric::elliptic_e(k)]
}

fn carlson_rf(mut x: f64, mut y: f64, mut z: f64) -> f64 {
    loop {
        let l = (x * y).sqrt() + (y * z).sqrt() + (z * x).sqrt();
        (x, y, z) = (0.25 * (x + l), 0.25 * (y + l), 0.25 * (z + l));
        let m = (x + y + z) / 3.0;
        let (dx, dy, dz) = (1.0 - x / m, 1.0 - y / m, 1.0 - z / m);
        if dx.abs().max(dy.abs()).max(dz.abs()) < 1e-3 || m.is_nan() {
            let (e2, e3) = (dx * dy - dz * dz, dx * dy * dz);
            return (1.0 - e2 / 10.0 + e3 / 14.0 + e2 * e2 / 24.0 - 3.0 * e2 * e3 / 44.0) / m.sqrt();
        }
    }
}

fn carlson_rd(mut x: f64, mut y: f64, mut z: f64) -> f64 {
    let (mut sum, mut f) = (0.0, 1.0);
    loop {
        let l = (x * y).sqrt() + (y * z).sqrt() + (z * x).sqrt();
        sum += f / (z.sqrt() * (z + l));
        f *= 0.25;
        (x, y, z) = (0.25 * (x + l), 0.25 * (y + l), 0.25 * (z + l));
        let m = (x + y + 3.0 * z) / 5.0;
        let (dx, dy, dz) = (1.0 - x / m, 1.0 - y / m, 1.0 - z / m);
        if dx.abs().max(dy.abs()).max(dz.abs()) < 1e-3 || m.is_nan() {
            let (ea, eb) = (dx * dy, dz * dz);
            let (ec, ed) = (ea - eb, ea - 6.0 * eb);
            let ee = ed + 2.0 * ec;
            let t = 1.0 + ed * (-3.0 / 14.0 + 9.0 / 88.0 * ed - 9.0 / 52.0 * dz * ee) + dz * (ee / 6.0 + dz * (-9.0 / 22.0 * ec + 3.0 / 26.0 * dz * ea));
            return 3.0 * sum + f * t / (m * m.sqrt());
        }
    }
}

/// ψₘ(x) = dᵐψ/dxᵐ.
pub fn polygamma(m: u32, mut x: f64) -> f64 {
    if m == 0 {
        return digamma(x);
    }
    if x <= 0.0 && x.fract() == 0.0 {
        return f64::NAN;
    }
    // Se sube el argumento con ψₘ(x) = ψₘ(x + 1) + s·m!/x^(m+1) y allí vale el desarrollo asintótico.
    let mf = m as f64;
    let mut head = 0.0;
    while x < 20.0 + mf {
        head += x.powi(-(m as i32 + 1));
        x += 1.0;
    }
    let fact = gamma(mf + 1.0);
    const B: [f64; 8] = [1.0 / 6.0, -1.0 / 30.0, 1.0 / 42.0, -1.0 / 30.0, 5.0 / 66.0, -691.0 / 2730.0, 7.0 / 6.0, -3617.0 / 510.0];
    let mut s = fact / mf * x.powi(-(m as i32)) + fact / 2.0 * x.powi(-(m as i32 + 1));
    let mut c = fact; // (2j + m − 1)!/(2j)!
    for (j, b) in B.iter().enumerate() {
        let k = 2.0 * (j as f64 + 1.0);
        c *= if j == 0 { (mf + 1.0) / 2.0 } else { (k + mf - 1.0) * (k + mf - 2.0) / (k * (k - 1.0)) };
        s += b * c * x.powf(-(k + mf));
    }
    let v = s + fact * head;
    if m.is_multiple_of(2) { -v } else { v }
}

/// Liₛ(x) = Σ xᵏ/kˢ para x ≤ 1.
pub fn polylog(s: i32, x: f64) -> f64 {
    if x > 1.0 || (x < -1.0 && s > 1) {
        return f64::NAN;
    }
    if s <= 0 {
        // (x·d/dx)^(−s) de x/(1 − x), con los números eulerianos.
        let n = (-s) as usize;
        if n == 0 {
            return x / (1.0 - x);
        }
        let mut e = vec![1.0];
        for k in 2..=n {
            let mut f = vec![0.0; k];
            for (j, v) in f.iter_mut().enumerate() {
                *v = (j as f64 + 1.0) * e.get(j).copied().unwrap_or(0.0) + (k as f64 - j as f64) * if j > 0 { e[j - 1] } else { 0.0 };
            }
            e = f;
        }
        return x * e.iter().rev().fold(0.0, |a, c| a * x + c) / (1.0 - x).powi(n as i32 + 1);
    }
    if s == 1 {
        return -(1.0 - x).ln();
    }
    if x == 1.0 {
        return zeta(s as f64);
    }
    if x < -0.5 {
        return 2f64.powi(1 - s) * polylog(s, x * x) - polylog(s, -x);
    }
    if x <= 0.5 {
        let (mut t, mut sum) = (1.0, 0.0);
        for k in 1..200 {
            t *= x;
            let d = t / (k as f64).powi(s);
            sum += d;
            if d.abs() < 1e-18 * sum.abs() {
                break;
            }
        }
        return sum;
    }
    // Cerca de 1, en potencias de ln x.
    let mu = x.ln();
    let (mut t, mut sum) = (1.0, 0.0);
    for k in 0..60 {
        if k > 0 {
            t *= mu / k as f64;
        }
        if k == s - 1 {
            let h: f64 = (1..s).map(|j| 1.0 / j as f64).sum();
            sum += t * (h - (-mu).ln());
        } else {
            sum += t * zeta_int(s - k);
        }
    }
    sum
}

/// ζ(n) con n entero: en los negativos, −B₁₋ₙ/(1 − n).
fn zeta_int(n: i32) -> f64 {
    match n {
        0 => -0.5,
        n if n > 0 => zeta(n as f64),
        n if n % 2 == 0 => 0.0,
        n => {
            // |ζ(1 − 2k)| = 2·(2k − 1)!·ζ(2k)/(2π)^(2k)
            let k = (1 - n) / 2;
            let m = 2.0 * k as f64;
            let v = 2.0 * gamma(m) * zeta(m) / (2.0 * PI).powf(m);
            if k % 2 == 0 { v } else { -v }
        }
    }
}

/// Iᵥ(x), por su serie (todos los términos del mismo signo).
pub fn bessel_i(nu: f64, x: f64) -> f64 {
    if nu < 0.0 && nu.fract() == 0.0 {
        return bessel_i(-nu, x);
    }
    if x < 0.0 {
        return if nu.fract() == 0.0 { if nu % 2.0 == 0.0 { bessel_i(nu, -x) } else { -bessel_i(nu, -x) } } else { f64::NAN };
    }
    if x == 0.0 {
        return if nu == 0.0 { 1.0 } else if nu > 0.0 { 0.0 } else { f64::INFINITY };
    }
    let h = x / 2.0;
    let mut t = h.powf(nu) / gamma(nu + 1.0);
    let mut s = t;
    for k in 1..2000 {
        t *= h * h / (k as f64 * (k as f64 + nu));
        s += t;
        if t.abs() < 1e-17 * s.abs() {
            break;
        }
    }
    s
}

/// Regla del trapecio en [0, t]: con un integrando que decae como estos, casi exacta.
fn trapezoid(f: impl Fn(f64) -> f64, t: f64, n: usize) -> f64 {
    let h = t / n as f64;
    h * (0.5 * (f(0.0) + f(t)) + (1..n).map(|k| f(k as f64 * h)).sum::<f64>())
}

/// Kᵥ(x) = ∫₀^∞ e^(−x·cosh t)·cosh(ν t) dt.
pub fn bessel_k(nu: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return if x == 0.0 { f64::INFINITY } else { f64::NAN };
    }
    let top = ((750.0 + 40.0 * nu.abs()) / x).max(1.0).acosh().max(1.0);
    trapezoid(|t| (-x * t.cosh()).exp() * (nu * t).cosh(), top, 1200)
}

/// Yᵥ(x) para x > 0.
pub fn bessel_y(nu: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return if x == 0.0 { f64::NEG_INFINITY } else { f64::NAN };
    }
    if nu.fract() != 0.0 && x < 12.0 {
        return (bessel_j_real(nu, x) * (nu * PI).cos() - bessel_j_real(-nu, x)) / (nu * PI).sin();
    }
    // Representación integral de Schläfli.
    let first = gauss(&|t| (x * t.sin() - nu * t).sin(), 0.0, PI, 16 + (x / 4.0) as usize);
    let top = ((750.0 + 40.0 * nu.abs()) / x).asinh().max(1.0);
    let second = gauss(&|t| ((nu * t).exp() + (-nu * t).exp() * (nu * PI).cos()) * (-x * t.sinh()).exp(), 0.0, top, 60);
    (first - second) / PI
}

/// Jᵥ(x) también con ν negativo no entero.
fn bessel_j_real(nu: f64, x: f64) -> f64 {
    if nu >= 0.0 {
        return bessel_j(nu, x);
    }
    let h = x / 2.0;
    let mut t = h.powf(nu) / gamma(nu + 1.0);
    let mut s = t;
    for k in 1..400 {
        t *= -h * h / (k as f64 * (k as f64 + nu));
        s += t;
        if t.abs() < 1e-18 * s.abs() && k as f64 > h {
            break;
        }
    }
    s
}

/// Gauss–Legendre de 10 puntos en `n` trozos.
fn gauss(f: &dyn Fn(f64) -> f64, a: f64, b: f64, n: usize) -> f64 {
    const X: [f64; 5] = [0.148_874_338_981_631_2, 0.433_395_394_129_247_2, 0.679_409_568_299_024_4, 0.865_063_366_688_984_5, 0.973_906_528_517_171_7];
    const W: [f64; 5] = [0.295_524_224_714_752_9, 0.269_266_719_309_996_4, 0.219_086_362_515_982_04, 0.149_451_349_150_580_6, 0.066_671_344_308_688_14];
    let h = (b - a) / n as f64;
    (0..n)
        .map(|k| {
            let c = a + (k as f64 + 0.5) * h;
            X.iter().zip(&W).map(|(x, w)| w * (f(c - x * h / 2.0) + f(c + x * h / 2.0))).sum::<f64>()
        })
        .sum::<f64>()
        * h
        / 2.0
}

/// [Ai, Ai′, Bi, Bi′] en `x`.
pub fn airy(x: f64) -> [f64; 4] {
    if x.is_nan() {
        return [f64::NAN; 4];
    }
    if x.abs() <= 3.0 {
        // Series de las dos soluciones de y″ = x·y.
        let c1 = 0.355_028_053_887_817_2;
        let c2 = 0.258_819_403_792_806_8;
        let x3 = x * x * x;
        let (mut f, mut df, mut g, mut dg) = (1.0, 0.0, x, 1.0);
        let (mut tf, mut tg) = (1.0, x);
        for k in 1..60 {
            let k3 = 3.0 * k as f64;
            // Las derivadas, sin dividir entre x.
            let (pf, pg) = (tf, tg);
            tf *= x3 / (k3 * (k3 - 1.0));
            tg *= x3 / (k3 * (k3 + 1.0));
            f += tf;
            g += tg;
            df += pf * x * x / (k3 - 1.0);
            dg += pg * x * x / k3;
            if tf.abs() + tg.abs() < 1e-18 {
                break;
            }
        }
        let r3 = 3f64.sqrt();
        return [c1 * f - c2 * g, c1 * df - c2 * dg, r3 * (c1 * f + c2 * g), r3 * (c1 * df + c2 * dg)];
    }
    let r = x.abs().sqrt();
    let z = 2.0 / 3.0 * x.abs() * r;
    let (t, s) = (1.0 / 3.0, 2.0 / 3.0);
    let r3 = 3f64.sqrt();
    if x > 0.0 {
        let (k1, k2) = (bessel_k(t, z), bessel_k(s, z));
        // I₋ᵥ = Iᵥ + (2/π)·sen(νπ)·Kᵥ
        let (i1, i2) = (bessel_i(t, z), bessel_i(s, z));
        let (m1, m2) = (i1 + 2.0 / PI * (t * PI).sin() * k1, i2 + 2.0 / PI * (s * PI).sin() * k2);
        [r / (PI * r3) * k1, -x / (PI * r3) * k2, r / r3 * (i1 + m1), x / r3 * (i2 + m2)]
    } else {
        let u = -x;
        let (j1, y1, j2, y2) = (bessel_j(t, z), bessel_y(t, z), bessel_j(s, z), bessel_y(s, z));
        let (m1, m2) = (j1 * (t * PI).cos() - y1 * (t * PI).sin(), j2 * (s * PI).cos() - y2 * (s * PI).sin());
        [r / 3.0 * (j1 + m1), u / 3.0 * (j2 - m2), r / r3 * (m1 - j1), u / r3 * (m2 + j2)]
    }
}

fn rat(r: BigRational) -> Expr {
    Expr::Num(Num::Rat(r))
}

fn int_fact(n: u32) -> BigInt {
    (1..=n).fold(BigInt::one(), |a, k| a * k)
}

/// ζ(p) exacto con p par, y si no ζ(p).
pub fn zeta_value(p: u32) -> Expr {
    if p.is_multiple_of(2) {
        if let Ok(Expr::Num(Num::Rat(b))) = crate::special::bernoulli(p as usize) {
            // ζ(2m) = |B₂ₘ|·(2π)^(2m)/(2·(2m)!)
            let c = b.abs() * BigRational::new(BigInt::one() << (p - 1), int_fact(p));
            return mul(vec![rat(c), pow(Expr::pi(), Expr::int(p as i64))]);
        }
    }
    Expr::fun("zeta", vec![Expr::int(p as i64)])
}

/// ψ(p/q) por el teorema de Gauss (0 < p/q ≤ 1).
fn gauss_digamma(z: &BigRational) -> Option<Expr> {
    let q = z.denom().to_i64().filter(|q| *q <= 12)?;
    let p = z.numer().to_i64()?;
    let mut t = vec![neg(Expr::sym("gamma_euler"))];
    if q > 1 {
        let angle = |k: i64, d: i64| mul(vec![Expr::frac(k, d), Expr::pi()]);
        t.push(neg(ln(Expr::int(2 * q))));
        let (s, c) = (func("sin", vec![angle(p, q)]), func("cos", vec![angle(p, q)]));
        t.push(mul(vec![Expr::frac(-1, 2), Expr::pi(), crate::poly::ratsimp(&div(c, s))]));
        for n in 1..=(q - 1) / 2 {
            t.push(mul(vec![Expr::int(2), func("cos", vec![angle(2 * n * p, q)]), ln(func("sin", vec![angle(n, q)]))]));
        }
        let e = add(t.clone());
        // En 1/2, 1/3, 1/4 y 1/6 los logaritmos se juntan.
        let ln_part = match q {
            2 => Some(mul(vec![Expr::int(-2), ln(Expr::int(2))])),
            3 => Some(mul(vec![Expr::frac(-3, 2), ln(Expr::int(3))])),
            4 => Some(mul(vec![Expr::int(-3), ln(Expr::int(2))])),
            6 => Some(add(vec![mul(vec![Expr::int(-2), ln(Expr::int(2))]), mul(vec![Expr::frac(-3, 2), ln(Expr::int(3))])])),
            _ => None,
        };
        return Some(match ln_part {
            Some(l) => add(vec![t[0].clone(), t[2].clone(), l]),
            None => e,
        });
    }
    Some(add(t))
}

/// ψₘ(z) con z racional en (0, 1], si tiene una forma conocida.
pub fn polygamma_unit(m: u32, z: &BigRational) -> Option<Expr> {
    if m == 0 {
        return gauss_digamma(z);
    }
    let sign = if m.is_multiple_of(2) { -1 } else { 1 };
    let fact = rat(BigRational::from_integer(int_fact(m) * sign));
    let two = BigInt::one() << (m + 1);
    if z.is_one() {
        return Some(mul(vec![fact, zeta_value(m + 1)]));
    }
    if *z.denom() == BigInt::from(2) {
        return Some(mul(vec![fact, rat(BigRational::from_integer(two - 1)), zeta_value(m + 1)]));
    }
    if *z.denom() == BigInt::from(4) {
        // ψₘ(1/4) ± ψₘ(3/4), con la función beta de Dirichlet β(m + 1).
        let first = z.numer().is_one();
        let half = rat(BigRational::from_integer(BigInt::one() << m));
        let zeta_part = mul(vec![fact, half.clone(), rat(BigRational::from_integer(two - 1)), zeta_value(m + 1)]);
        let beta = if m == 1 {
            Expr::sym("catalan")
        } else if m.is_multiple_of(2) {
            // β(2k + 1) = |E₂ₖ|·π^(2k+1)/(4^(k+1)·(2k)!)
            let e = euler_number(m)?;
            mul(vec![rat(BigRational::new(e, int_fact(m) * (BigInt::one() << (m + 2)))), pow(Expr::pi(), Expr::int(m as i64 + 1))])
        } else {
            return None;
        };
        // Σ 1/(k + 1/4)^p = 4^p·Σ 1/(4k + 1)^p y Σ1/(4k+1)^p − Σ1/(4k+3)^p = β(p).
        let beta_part = mul(vec![rat(BigRational::from_integer(int_fact(m) * sign)), rat(BigRational::from_integer(BigInt::one() << (2 * m + 1))), beta]);
        return Some(if first { add(vec![zeta_part, beta_part]) } else { sub(zeta_part, beta_part) });
    }
    None
}

/// |Eₘ| (m par): 1, 1, 5, 61, 1385…
fn euler_number(m: u32) -> Option<BigInt> {
    if m > 40 {
        return None;
    }
    let n = (m / 2) as usize;
    let mut e = vec![BigInt::one()];
    for k in 1..=n {
        let mut s = BigInt::zero();
        for (j, v) in e.iter().enumerate() {
            let c = num_integer::binomial(BigInt::from(2 * k), BigInt::from(2 * j));
            s -= c * v;
        }
        e.push(s);
    }
    Some(e[n].abs())
}

/// Valores exactos y simplificaciones; `None` deja la función como está.
pub fn exact(name: &str, a: &[Expr]) -> Option<Expr> {
    let half = Expr::frac(1, 2);
    match (name, a) {
        ("jacobi_sn", [u, k]) => match () {
            _ if u.is_zero() => Some(Expr::int(0)),
            _ if k.is_zero() => Some(func("sin", vec![u.clone()])),
            _ if k.is_one() => Some(func("tanh", vec![u.clone()])),
            _ => None,
        },
        ("jacobi_cn" | "jacobi_dn", [u, k]) => match () {
            _ if u.is_zero() => Some(Expr::int(1)),
            _ if k.is_zero() => Some(if name == "jacobi_cn" { func("cos", vec![u.clone()]) } else { Expr::int(1) }),
            _ if k.is_one() => Some(pow(func("cosh", vec![u.clone()]), Expr::int(-1))),
            _ => None,
        },
        ("elliptic_f" | "elliptic_ei", [p, k]) => match () {
            _ if p.is_zero() || k.is_zero() => Some(p.clone()),
            _ if *p == mul(vec![half, Expr::pi()]) => Some(func(if name == "elliptic_f" { "elliptic_k" } else { "elliptic_e" }, vec![k.clone()])),
            _ => None,
        },
        ("polygamma", [m, x]) => {
            let m = m.as_i64().filter(|m| (0..=60).contains(m))? as u32;
            if m == 0 {
                return Some(func("digamma", vec![x.clone()]));
            }
            let r = x.as_num()?.as_rational()?.clone();
            if !r.is_positive() || r > BigRational::from_integer(BigInt::from(60)) {
                return None;
            }
            let (z, head) = to_unit(&r, m + 1);
            let v = polygamma_unit(m, &z)?;
            // ψₘ(z + n) = ψₘ(z) − (−1)^(m+1)·m!·Σ 1/(z + j)^(m+1)
            let k = BigRational::from_integer(int_fact(m) * if m.is_multiple_of(2) { 1 } else { -1 });
            Some(add(vec![v, rat(head * k)]))
        }
        ("digamma", [x]) => {
            let r = x.as_num()?.as_rational()?.clone();
            if !r.is_positive() || r.is_integer() || r > BigRational::from_integer(BigInt::from(60)) || *r.denom() > BigInt::from(6) || *r.denom() == BigInt::from(5) {
                return None;
            }
            let (z, head) = to_unit(&r, 1);
            Some(add(vec![gauss_digamma(&z)?, rat(head)]))
        }
        ("polylog", [s, x]) => {
            let s = s.as_i64().filter(|s| s.abs() <= 60)?;
            if x.is_zero() {
                return Some(Expr::int(0));
            }
            match s {
                2 => return Some(func("dilog", vec![x.clone()])),
                1 => return Some(neg(ln(sub(Expr::int(1), x.clone())))),
                0 => return Some(div(x.clone(), sub(Expr::int(1), x.clone()))),
                _ => {}
            }
            if s > 2 && x.is_one() {
                return Some(zeta_value(s as u32));
            }
            if s > 2 && *x == Expr::int(-1) {
                return Some(mul(vec![rat(BigRational::new(BigInt::one(), BigInt::one() << (s - 1)) - BigRational::one()), zeta_value(s as u32)]));
            }
            if s == 3 && *x == half {
                let l = ln(Expr::int(2));
                return Some(add(vec![
                    mul(vec![Expr::frac(7, 8), zeta_value(3)]),
                    mul(vec![Expr::frac(-1, 12), pow(Expr::pi(), Expr::int(2)), l.clone()]),
                    mul(vec![Expr::frac(1, 6), pow(l, Expr::int(3))]),
                ]));
            }
            None
        }
        ("bessel_i", [n, x]) if x.is_zero() && n.is_zero() => Some(Expr::int(1)),
        ("bessel_i", [n, x]) if x.is_zero() && n.as_num().is_some_and(|n| n.is_positive()) => Some(Expr::int(0)),
        // Las de orden ±1/2 son elementales.
        ("bessel_i" | "bessel_y" | "bessel_k", [n, x]) if *n == half || *n == neg(half.clone()) => {
            let plus = *n == half;
            let c = sqrt(div(Expr::int(2), mul(vec![Expr::pi(), x.clone()])));
            Some(match (name, plus) {
                ("bessel_i", true) => mul(vec![c, func("sinh", vec![x.clone()])]),
                ("bessel_i", false) => mul(vec![c, func("cosh", vec![x.clone()])]),
                ("bessel_y", true) => neg(mul(vec![c, func("cos", vec![x.clone()])])),
                ("bessel_y", false) => mul(vec![c, func("sin", vec![x.clone()])]),
                _ => mul(vec![sqrt(div(Expr::pi(), mul(vec![Expr::int(2), x.clone()]))), crate::simplify::exp(neg(x.clone()))]),
            })
        }
        ("airy_ai" | "airy_bi" | "airy_dai" | "airy_dbi", [x]) if x.is_zero() => {
            let g = |p: i64| func("gamma", vec![Expr::frac(p, 3)]);
            let t = |p: i64, q: i64| pow(Expr::int(3), Expr::frac(p, q));
            Some(match name {
                "airy_ai" => div(t(-2, 3), g(2)),
                "airy_bi" => div(t(-1, 6), g(2)),
                "airy_dai" => neg(div(t(-1, 3), g(1))),
                _ => div(t(1, 6), g(1)),
            })
        }
        ("airy_ai" | "airy_dai", [x]) if x.is_sym("inf") || x.is_sym("minf") && name == "airy_ai" => Some(Expr::int(0)),
        _ => None,
    }
}

/// Lleva z a (0, 1]: devuelve la parte fraccionaria y Σ 1/(z₀ + j)^p de los términos saltados.
pub fn to_unit(r: &BigRational, p: u32) -> (BigRational, BigRational) {
    let mut z = r.clone();
    let mut head = BigRational::zero();
    while z > BigRational::one() {
        z -= BigRational::one();
        head += num_traits::pow(z.recip(), p as usize);
    }
    (z, head)
}

/// Derivada respecto del último argumento.
pub fn derivative(name: &str, a: &[Expr]) -> Option<Expr> {
    let f = |n: &str, v: Vec<Expr>| func(n, v);
    Some(match (name, a) {
        ("jacobi_sn", [u, k]) => mul(vec![f("jacobi_cn", vec![u.clone(), k.clone()]), f("jacobi_dn", vec![u.clone(), k.clone()])]),
        ("jacobi_cn", [u, k]) => neg(mul(vec![f("jacobi_sn", vec![u.clone(), k.clone()]), f("jacobi_dn", vec![u.clone(), k.clone()])])),
        ("jacobi_dn", [u, k]) => neg(mul(vec![pow(k.clone(), Expr::int(2)), f("jacobi_sn", vec![u.clone(), k.clone()]), f("jacobi_cn", vec![u.clone(), k.clone()])])),
        // Respecto del primer argumento, φ.
        ("elliptic_f" | "elliptic_ei", [p, k]) => {
            let q = sqrt(sub(Expr::int(1), mul(vec![pow(k.clone(), Expr::int(2)), pow(func("sin", vec![p.clone()]), Expr::int(2))])));
            if name == "elliptic_f" { pow(q, Expr::int(-1)) } else { q }
        }
        ("digamma", [x]) => f("polygamma", vec![Expr::int(1), x.clone()]),
        ("polygamma", [m, x]) => f("polygamma", vec![add(vec![m.clone(), Expr::int(1)]), x.clone()]),
        ("polylog", [s, x]) => div(f("polylog", vec![sub(s.clone(), Expr::int(1)), x.clone()]), x.clone()),
        ("bessel_i", [n, x]) if n.is_zero() => f("bessel_i", vec![Expr::int(1), x.clone()]),
        ("bessel_k", [n, x]) if n.is_zero() => neg(f("bessel_k", vec![Expr::int(1), x.clone()])),
        ("bessel_y", [n, x]) if n.is_zero() => neg(f("bessel_y", vec![Expr::int(1), x.clone()])),
        ("bessel_i" | "bessel_k" | "bessel_y", [n, x]) => {
            let low = f(name, vec![sub(n.clone(), Expr::int(1)), x.clone()]);
            let high = f(name, vec![add(vec![n.clone(), Expr::int(1)]), x.clone()]);
            let e = if name == "bessel_y" { sub(low, high) } else { add(vec![low, high]) };
            mul(vec![Expr::frac(if name == "bessel_k" { -1 } else { 1 }, 2), e])
        }
        ("airy_ai", [x]) => f("airy_dai", vec![x.clone()]),
        ("airy_bi", [x]) => f("airy_dbi", vec![x.clone()]),
        ("airy_dai", [x]) => mul(vec![x.clone(), f("airy_ai", vec![x.clone()])]),
        ("airy_dbi", [x]) => mul(vec![x.clone(), f("airy_bi", vec![x.clone()])]),
        _ => return None,
    })
}

/// mcd de enteros pequeños (lo usan las series).
pub fn gcd_i64(a: i64, b: i64) -> i64 {
    a.gcd(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jacobi_y_elipticas() {
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-11, "{a} ≠ {b}");
        for k in [0.0, 0.2, 0.7, 0.95, 0.999_9, 1.0] {
            for u in [-2.3, 0.0, 0.4, 1.7, 3.1] {
                let [s, c, d] = jacobi(u, k);
                near(s * s + c * c, 1.0);
                near(d * d + k * k * s * s, 1.0);
                // La derivada de sn es cn·dn.
                let h = 1e-5;
                assert!(((jacobi(u + h, k)[0] - jacobi(u - h, k)[0]) / (2.0 * h) - c * d).abs() < 1e-8);
            }
            // sn es la inversa de F, y F(π/2) = K
            for p in [0.3, 1.1, -0.8] {
                near(jacobi(elliptic_incomplete(p, k)[0], k)[0], p.sin());
            }
        }
        // E(φ, k) contra su integral
        let (p, k) = (1.1, 0.8);
        let n = 2000;
        let g = |t: f64| (1.0f64 - k * k * t.sin().powi(2)).sqrt();
        let h = p / n as f64;
        let sum: f64 = (0..=n).map(|i| g(i as f64 * h) * if i == 0 || i == n { 1.0 } else if i % 2 == 1 { 4.0 } else { 2.0 }).sum();
        near(elliptic_incomplete(p, k)[1], sum * h / 3.0);
        near(elliptic_incomplete(PI / 2.0 + PI, k)[0], 3.0 * crate::numeric::elliptic_k(k));
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-11 * (1.0 + b.abs()), "{a} ≠ {b}");
    }

    #[test]
    fn valores_de_tabla() {
        close(polygamma(1, 1.0), PI * PI / 6.0);
        close(polygamma(1, 0.25), PI * PI + 8.0 * CATALAN);
        close(polygamma(2, 1.0), -2.404_113_806_319_188_6);
        close(polygamma(3, 0.5), PI.powi(4));
        close(polylog(3, 0.5), 0.537_213_193_608_040_2);
        close(polylog(3, 0.9), (1..400).map(|k| 0.9f64.powi(k) / (k as f64).powi(3)).sum());
        close(polylog(4, 0.99), (1..6000).map(|k| 0.99f64.powi(k) / (k as f64).powi(4)).sum());
        close(polylog(2, -1.0), -PI * PI / 12.0);
        close(bessel_i(0.0, 1.0), 1.266_065_877_752_008_4);
        close(bessel_i(1.0, 10.0), 2_670.988_303_701_254_7);
        close(bessel_k(0.0, 1.0), 0.421_024_438_240_708_34);
        close(bessel_k(1.0, 0.1), 9.853_844_780_870_606);
        close(bessel_y(0.0, 1.0), 0.088_256_964_215_676_96);
        close(bessel_y(1.0, 20.0), -0.165_511_614_362_521_3);
        close(bessel_y(1.0 / 3.0, 5.0), (bessel_j(1.0 / 3.0, 5.0) * (PI / 3.0).cos() - bessel_j_real(-1.0 / 3.0, 5.0)) / (PI / 3.0).sin());
        close(airy(1.0)[0], 0.135_292_416_312_881_42);
        close(airy(1.0)[2], 1.207_423_594_952_871_3);
        close(airy(5.0)[0], 1.083_444_281_360_744_2e-4);
        close(airy(-5.0)[0], 0.350_761_009_024_114_3);
        close(airy(-5.0)[2], -0.138_369_134_901_600_1);
        // El wronskiano vale 1/π en todas partes.
        for x in [-12.0, -5.0, -2.9, -3.1, 0.0, 2.9, 3.1, 7.0] {
            let [a, da, b, db] = airy(x);
            assert!((a * db - da * b - 1.0 / PI).abs() < 1e-10, "x = {x}: {}", a * db - da * b);
        }
    }

    #[test]
    fn exactos_y_decimales_coinciden() {
        for m in 0..6u32 {
            for (p, q) in [(1, 1), (1, 2), (1, 3), (2, 3), (1, 4), (3, 4), (1, 5), (5, 6), (3, 8)] {
                let z = BigRational::new(BigInt::from(p), BigInt::from(q));
                if let Some(e) = polygamma_unit(m, &z) {
                    let v = crate::numeric::approx(&e).expect("un número");
                    close(v, polygamma(m, p as f64 / q as f64));
                }
            }
        }
        for p in [2u32, 4, 6, 8, 10] {
            close(crate::numeric::approx(&zeta_value(p)).unwrap(), zeta(p as f64));
        }
    }
}
