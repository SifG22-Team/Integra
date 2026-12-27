//! Cálculo numérico: valor decimal de una expresión, funciones especiales, raíces de
//! ecuaciones, integrales definidas y raíces de polinomios.

use crate::expr::Expr;
use crate::num::Num;
use crate::simplify;

/// Valor de una función elemental con argumentos decimales.
pub fn apply_float(name: &str, a: &[f64]) -> Option<f64> {
    let x = *a.first()?;
    let v = match (name, a.len()) {
        ("sin", 1) => x.sin(),
        ("cos", 1) => x.cos(),
        ("tan", 1) => x.tan(),
        ("cot", 1) => 1.0 / x.tan(),
        ("sec", 1) => 1.0 / x.cos(),
        ("csc", 1) => 1.0 / x.sin(),
        ("asin", 1) => x.asin(),
        ("acos", 1) => x.acos(),
        ("atan", 1) => x.atan(),
        ("atan2", 2) => x.atan2(a[1]),
        ("sinh", 1) => x.sinh(),
        ("cosh", 1) => x.cosh(),
        ("tanh", 1) => x.tanh(),
        ("asinh", 1) => x.asinh(),
        ("acosh", 1) => x.acosh(),
        ("atanh", 1) => x.atanh(),
        ("log", 1) => x.ln(),
        ("log", 2) => x.ln() / a[1].ln(),
        ("exp", 1) => x.exp(),
        ("sqrt", 1) => x.sqrt(),
        ("abs", 1) => x.abs(),
        ("sign", 1) => {
            if x == 0.0 {
                0.0
            } else {
                x.signum()
            }
        }
        ("floor", 1) => x.floor(),
        ("ceil", 1) => x.ceil(),
        ("round", 1) => x.round(),
        ("truncate", 1) => x.trunc(),
        ("factorial", 1) => gamma(x + 1.0),
        ("gamma", 1) => gamma(x),
        ("erf", 1) => erf(x),
        ("erfc", 1) => erfc(x),
        ("erfi", 1) => erfi(x),
        ("zeta", 1) => zeta(x),
        ("Si", 1) => sine_integral(x),
        ("Ci", 1) => cosine_integral(x),
        ("Ei", 1) => exp_integral(x),
        ("li", 1) => log_integral(x),
        ("fresnel_s", 1) => fresnel_s(x),
        ("fresnel_c", 1) => fresnel_c(x),
        ("bessel_j", 2) => bessel_j(x, a[1]),
        ("beta", 2) => beta_fn(x, a[1]),
        ("lambertw", 1) => lambertw(x),
        ("elliptic_k", 1) => elliptic_k(x),
        ("elliptic_e", 1) => elliptic_e(x),
        ("dilog", 1) => dilog(x),
        ("normal_pdf", 1) => normal_pdf(x),
        ("normal_cdf", 1) => normal_cdf(x),
        ("normal_inv", 1) => normal_inv(x),
        ("digamma", 1) => digamma(x),
        ("chi2_cdf", 2) => chi2_cdf(x, a[1]),
        ("student_t_cdf", 2) => student_t_cdf(x, a[1]),
        ("poisson_pmf", 2) => poisson_pmf(x, a[1]),
        ("poisson_cdf", 2) => poisson_cdf(x, a[1]),
        ("binomial_pmf", 3) => binomial_pmf(x, a[1], a[2]),
        ("binomial_cdf", 3) => binomial_cdf(x, a[1], a[2]),
        ("unit_step", 1) => if x >= 0.0 { 1.0 } else { 0.0 },
        ("mod", 2) => x - (x / a[1]).floor() * a[1],
        ("charfun2", 3) => ((a[1] <= x && x < a[2]) as i64) as f64,
        ("max", _) => a.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        ("min", _) => a.iter().cloned().fold(f64::INFINITY, f64::min),
        _ => return crate::especiales::apply(name, a),
    };
    Some(v)
}

/// Función gamma (aproximación de Lanczos, unas 15 cifras).
pub fn gamma(x: f64) -> f64 {
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    const G: f64 = 7.0;
    const C: [f64; 9] = [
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
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + G + 0.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

/// ζ(s) de Riemann para s > 1: los 19 primeros términos y la cola por Euler-Maclaurin.
pub fn zeta(s: f64) -> f64 {
    if s == 1.0 {
        return f64::INFINITY;
    }
    if s < -1.0 {
        // Ecuación funcional: ζ(s) = 2ˢ·π^(s−1)·sin(πs/2)·Γ(1−s)·ζ(1−s).
        if s % 2.0 == 0.0 {
            return 0.0;
        }
        let pi = std::f64::consts::PI;
        return 2f64.powf(s) * pi.powf(s - 1.0) * (pi * s / 2.0).sin() * gamma(1.0 - s) * zeta(1.0 - s);
    }
    // (Euler–Maclaurin: vale también entre −1 y 1)
    let n = 20.0_f64;
    let head: f64 = (1..20).map(|k| (k as f64).powf(-s)).sum();
    head + n.powf(1.0 - s) / (s - 1.0) + n.powf(-s) / 2.0 + s * n.powf(-s - 1.0) / 12.0
        - s * (s + 1.0) * (s + 2.0) * n.powf(-s - 3.0) / 720.0
        + s * (s + 1.0) * (s + 2.0) * (s + 3.0) * (s + 4.0) * n.powf(-s - 5.0) / 30240.0
}

/// Constante de Euler-Mascheroni γ.
#[allow(clippy::approx_constant)]
const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;

/// Nodos y pesos de Gauss-Legendre de 5 puntos en [−1, 1].
const GL5: [(f64, f64); 5] = [
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683, 0.478_628_670_499_366_5),
    (-0.538_469_310_105_683, 0.478_628_670_499_366_5),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
    (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
];

fn gl5_panels(f: impl Fn(f64) -> f64, a: f64, b: f64, max_h: f64) -> f64 {
    let panels = ((b - a).abs() / max_h).ceil().max(1.0) as usize;
    let h = (b - a) / panels as f64;
    let mut total = 0.0;
    for p in 0..panels {
        let mid = a + (p as f64 + 0.5) * h;
        total += GL5.iter().map(|(t, w)| w * f(mid + t * h * 0.5)).sum::<f64>() * h * 0.5;
    }
    total
}

/// Integral del seno, Si(x) = ∫₀ˣ sen(t)/t dt: la serie hasta |x| = 8 y, más allá, lo que
/// falta por cuadratura de Gauss-Legendre en tramos de medio punto.
pub fn sine_integral(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x.is_infinite() {
        return std::f64::consts::FRAC_PI_2.copysign(x);
    }
    let ax = x.abs();
    let series = |z: f64| {
        let (mut term, mut sum) = (z, z);
        let mut n = 0.0;
        while term.abs() > 1e-18 * sum.abs() && n < 200.0 {
            n += 1.0;
            term *= -z * z / ((2.0 * n) * (2.0 * n + 1.0));
            sum += term / (2.0 * n + 1.0);
        }
        sum
    };
    if ax <= 8.0 {
        return series(ax).copysign(x);
    }
    if ax > 1e5 {
        return (std::f64::consts::FRAC_PI_2 - ax.cos() / ax).copysign(x);
    }
    (series(8.0) + gl5_panels(|u| u.sin() / u, 8.0, ax, 0.5)).copysign(x)
}

/// Integral del coseno, Ci(x) = γ + ln(x) + ∫₀ˣ (cos(t) − 1)/t dt, para x > 0.
pub fn cosine_integral(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return 0.0;
    }
    let series = |z: f64| {
        let mut sum = EULER_GAMMA + z.ln();
        let mut term = 1.0;
        let mut n = 0.0;
        while n < 200.0 {
            n += 1.0;
            term *= -z * z / ((2.0 * n - 1.0) * (2.0 * n));
            let add = term / (2.0 * n);
            sum += add;
            if add.abs() <= 1e-17 * sum.abs().max(1.0) {
                break;
            }
        }
        sum
    };
    if x <= 8.0 {
        return series(x);
    }
    if x > 1e5 {
        return x.sin() / x;
    }
    series(8.0) + gl5_panels(|u| u.cos() / u, 8.0, x, 0.5)
}

/// Integral exponencial, Ei(x) = −∫₋ₓ^∞ e⁻ᵗ/t dt (valor principal para x > 0).
pub fn exp_integral(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -2.0 {
        // Ei(x) = −E₁(−x) con fracción continua de Laguerre (la serie pierde cifras por
        // cancelación con x negativos: con −9,5 se quedaba en 9 cifras).
        let z = -x;
        let mut f = 0.0;
        for k in (1..=60).rev() {
            let kf = k as f64;
            f = kf / (z + f);
            f = kf / (1.0 + f);
        }
        return -((-z).exp() / (z + f));
    }
    let series = |z: f64| {
        let mut sum = EULER_GAMMA + z.abs().ln();
        let mut term = 1.0;
        let mut n = 0.0;
        while n < 300.0 {
            n += 1.0;
            term *= z / n;
            let add = term / n;
            sum += add;
            if add.abs() <= 1e-17 * sum.abs().max(1.0) {
                break;
            }
        }
        sum
    };
    if x <= 12.0 {
        return series(x);
    }
    if x > 40.0 {
        let mut sum = 1.0;
        let mut term = 1.0;
        for k in 1..=35 {
            let next = term * k as f64 / x;
            if next > term {
                break;
            }
            term = next;
            sum += term;
            if term < 1e-16 * sum {
                break;
            }
        }
        return x.exp() / x * sum;
    }
    series(12.0) + gl5_panels(|u| u.exp() / u, 12.0, x, 0.25)
}

/// Integral logarítmica, li(x) = ∫₀ˣ dt / ln(t) = Ei(ln(x)).
pub fn log_integral(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    if x == 1.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return f64::INFINITY;
    }
    exp_integral(x.ln())
}

/// Función de error complementaria, erfc(x) = 1 − erf(x).
pub fn erfc(x: f64) -> f64 {
    if x < 2.5 {
        return 1.0 - erf(x);
    }
    let mut f = 0.0;
    for k in (1..60).rev() {
        f = (k as f64 / 2.0) / (x + f);
    }
    (-x * x).exp() / std::f64::consts::PI.sqrt() / (x + f)
}

/// Función de error imaginaria, erfi(x) = (2/√π) ∫₀ˣ e^(t²) dt.
pub fn erfi(x: f64) -> f64 {
    if x.is_nan() || x.is_infinite() {
        return x;
    }
    let ax = x.abs();
    let c = 2.0 / std::f64::consts::PI.sqrt();
    let series = |z: f64| {
        let mut sum = 0.0;
        let mut term = z;
        let mut n = 0.0;
        while n < 300.0 {
            let add = term / (2.0 * n + 1.0);
            sum += add;
            if add.abs() <= 1e-17 * sum.abs().max(1.0) {
                break;
            }
            n += 1.0;
            term *= z * z / n;
        }
        c * sum
    };
    if ax <= 4.0 {
        return series(ax).copysign(x);
    }
    if ax > 26.5 {
        return f64::INFINITY.copysign(x);
    }
    if ax > 8.0 {
        let inv2x2 = 0.5 / (ax * ax);
        let mut sum = 1.0;
        let mut term = 1.0;
        for k in 0..30 {
            let next = term * (2 * k + 1) as f64 * inv2x2;
            if next > term {
                break;
            }
            term = next;
            sum += term;
            if term < 1e-16 * sum {
                break;
            }
        }
        return ((ax * ax).exp() / (std::f64::consts::PI.sqrt() * ax) * sum).copysign(x);
    }
    (series(4.0) + c * gl5_panels(|u| (u * u).exp(), 4.0, ax, 0.1)).copysign(x)
}

/// Integral de Fresnel S(x) = ∫₀ˣ sen(π t² / 2) dt.
pub fn fresnel_s(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x.is_infinite() {
        return 0.5_f64.copysign(x);
    }
    let ax = x.abs();
    let half_pi = std::f64::consts::FRAC_PI_2;
    let series = |z: f64| {
        let mut sum = 0.0;
        let mut term = half_pi * z * z * z;
        let mut n = 0.0;
        while n < 200.0 {
            let add = term / (4.0 * n + 3.0);
            sum += add;
            if add.abs() <= 1e-17 * sum.abs().max(1.0) {
                break;
            }
            n += 1.0;
            let k = 2.0 * n;
            term *= -(half_pi * z * z) * (half_pi * z * z) / (k * (k + 1.0));
        }
        sum
    };
    if ax <= 2.5 {
        return series(ax).copysign(x);
    }
    if ax > 20.0 {
        let (f, g) = fresnel_asymp(ax);
        let t = half_pi * ax * ax;
        return (0.5 - f * t.cos() - g * t.sin()).copysign(x);
    }
    (series(2.5) + gl5_panels(|u| (half_pi * u * u).sin(), 2.5, ax, 0.025)).copysign(x)
}

/// Integral de Fresnel C(x) = ∫₀ˣ cos(π t² / 2) dt.
pub fn fresnel_c(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x.is_infinite() {
        return 0.5_f64.copysign(x);
    }
    let ax = x.abs();
    let half_pi = std::f64::consts::FRAC_PI_2;
    let series = |z: f64| {
        let mut sum = 0.0;
        let mut term = z;
        let mut n = 0.0;
        while n < 200.0 {
            let add = term / (4.0 * n + 1.0);
            sum += add;
            if add.abs() <= 1e-17 * sum.abs().max(1.0) {
                break;
            }
            n += 1.0;
            let k = 2.0 * n;
            term *= -(half_pi * z * z) * (half_pi * z * z) / ((k - 1.0) * k);
        }
        sum
    };
    if ax <= 2.5 {
        return series(ax).copysign(x);
    }
    if ax > 20.0 {
        let (f, g) = fresnel_asymp(ax);
        let t = half_pi * ax * ax;
        return (0.5 + f * t.sin() - g * t.cos()).copysign(x);
    }
    (series(2.5) + gl5_panels(|u| (half_pi * u * u).cos(), 2.5, ax, 0.025)).copysign(x)
}

fn fresnel_asymp(x: f64) -> (f64, f64) {
    let pi = std::f64::consts::PI;
    let u = pi * x * x;
    let u2 = u * u;
    let f = (1.0 / (pi * x)) * (1.0 - 3.0 / u2 + 105.0 / (u2 * u2) - 10395.0 / (u2 * u2 * u2));
    let g = (1.0 / (pi * pi * x * x * x)) * (1.0 - 15.0 / u2 + 945.0 / (u2 * u2) - 135135.0 / (u2 * u2 * u2));
    (f, g)
}

/// Función de Bessel de primera especie J_ν(x).
pub fn bessel_j(nu: f64, x: f64) -> f64 {
    if nu.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if x.is_infinite() {
        return 0.0;
    }
    let is_int = (nu - nu.round()).abs() < 1e-12;
    if is_int {
        let n = nu.round() as i64;
        if n < 0 {
            let s = if (-n) % 2 == 0 { 1.0 } else { -1.0 };
            return s * bessel_j((-n) as f64, x);
        }
        if x < 0.0 {
            let s = if n % 2 == 0 { 1.0 } else { -1.0 };
            return s * bessel_j(n as f64, -x);
        }
        if x == 0.0 {
            return if n == 0 { 1.0 } else { 0.0 };
        }
        let nf = n as f64;
        if x <= 12.0 {
            // Serie de potencias: sin cancelación apreciable hasta x = 12.
            let half = 0.5 * x;
            let mut fact = 1.0;
            for k in 2..=n {
                fact *= k as f64;
            }
            let mut term = half.powi(n as i32) / fact;
            let mut sum = term;
            for k in 1..200 {
                let kf = k as f64;
                term *= -(half * half) / (kf * (kf + nf));
                sum += term;
                if term.abs() <= 1e-17 * sum.abs().max(1e-30) {
                    break;
                }
            }
            return sum;
        }
        if x <= 25.0 + nf {
            // Representación integral de Bessel: J_n(x) = (1/π) ∫₀^π cos(n·t − x·sen(t)) dt
            let pi = std::f64::consts::PI;
            let max_h = (pi / (10.0 + 2.0 * (x + nf))).min(0.1);
            return gl5_panels(|t| (nf * t - x * t.sin()).cos(), 0.0, pi, max_h) / pi;
        }
        return bessel_j_hankel(nf, x);
    }
    if x == 0.0 {
        return if nu > 0.0 { 0.0 } else { f64::NAN };
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x <= 14.0 {
        let half = 0.5 * x;
        let mut term = half.powf(nu) / gamma(nu + 1.0);
        let mut sum = term;
        for k in 1..200 {
            let kf = k as f64;
            term *= -(half * half) / (kf * (kf + nu));
            sum += term;
            if term.abs() <= 1e-17 * sum.abs().max(1e-30) {
                break;
            }
        }
        sum
    } else {
        bessel_j_hankel(nu, x)
    }
}

/// Expansión asintótica de Hankel para J_ν(x) con x grande (A&S 9.2.5–9.2.10).
fn bessel_j_hankel(nu: f64, x: f64) -> f64 {
    let pi = std::f64::consts::PI;
    let mu = 4.0 * nu * nu;
    let chi = x - (0.5 * nu + 0.25) * pi;
    let inv8x = 1.0 / (8.0 * x);
    let mut p = 1.0;
    let mut q = 0.0;
    let mut term = 1.0;
    for k in 1..=12 {
        let m = (2 * k - 1) as f64;
        term *= (mu - m * m) * inv8x / (k as f64);
        if k % 2 == 1 {
            let sign = if ((k - 1) / 2) % 2 == 0 { 1.0 } else { -1.0 };
            q += sign * term;
        } else {
            let sign = if (k / 2) % 2 == 0 { 1.0 } else { -1.0 };
            p += sign * term;
        }
        if term.abs() < 1e-16 {
            break;
        }
    }
    (2.0 / (pi * x)).sqrt() * (p * chi.cos() - q * chi.sin())
}

/// Función Beta de Euler: B(a, b) = Γ(a)·Γ(b) / Γ(a + b).
pub fn beta_fn(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let ga = gamma(a);
    let gb = gamma(b);
    let gab = gamma(a + b);
    if ga.is_finite() && gb.is_finite() && gab.is_finite() && gab != 0.0 {
        return ga * gb / gab;
    }
    if a > 0.0 && b > 0.0 {
        return (ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b)).exp();
    }
    f64::NAN
}

/// ln(Γ(x)) para x > 0 (Lanczos).
pub fn ln_gamma(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NAN;
    }
    const G: f64 = 7.0;
    const C: [f64; 9] = [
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
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + G + 0.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// Rama principal W₀(x) de la función W de Lambert (W(x)·e^W(x) = x) por Halley.
pub fn lambertw(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    let inv_e = -std::f64::consts::E.recip();
    if x < inv_e - 1e-15 {
        return f64::NAN;
    }
    if (x - inv_e).abs() <= 1e-15 {
        return -1.0;
    }
    if x == 0.0 {
        return 0.0;
    }
    if x.is_infinite() {
        return f64::INFINITY;
    }
    let mut w = if x < -0.3 {
        let p = (2.0 * (std::f64::consts::E * x + 1.0)).max(0.0).sqrt();
        -1.0 + p * (1.0 + p * (-1.0 / 3.0 + p * 11.0 / 72.0))
    } else if x <= 2.0 {
        (1.0 + x).ln() * 0.65
    } else {
        let l1 = x.ln();
        let l2 = l1.ln();
        l1 - l2 + l2 / l1
    };
    for _ in 0..40 {
        let ew = w.exp();
        let wew = w * ew;
        let f = wew - x;
        let denom = ew * (w + 1.0) - (w + 2.0) * f / (2.0 * w + 2.0);
        if denom == 0.0 || !denom.is_finite() {
            break;
        }
        let dw = f / denom;
        w -= dw;
        if dw.abs() <= 1e-15 * (1.0 + w.abs()) {
            break;
        }
    }
    w
}

/// Integral elíptica completa de primera especie K(k) = ∫₀^(π/2) dt / √(1 − k² sen² t)
/// mediante la media aritmético-geométrica (AGM) de Gauss (16 cifras en ~6 iteraciones).
pub fn elliptic_k(k: f64) -> f64 {
    if k.is_nan() || k.abs() > 1.0 {
        return f64::NAN;
    }
    if (k.abs() - 1.0).abs() < 1e-15 {
        return f64::INFINITY;
    }
    let mut a = 1.0;
    let mut b = (1.0 - k * k).sqrt();
    for _ in 0..30 {
        let an = 0.5 * (a + b);
        let bn = (a * b).sqrt();
        if (a - b).abs() <= 1e-15 * a {
            a = an;
            break;
        }
        a = an;
        b = bn;
    }
    std::f64::consts::FRAC_PI_2 / a
}

/// Integral elíptica completa de segunda especie E(k) = ∫₀^(π/2) √(1 − k² sen² t) dt (AGM).
pub fn elliptic_e(k: f64) -> f64 {
    if k.is_nan() || k.abs() > 1.0 {
        return f64::NAN;
    }
    if (k.abs() - 1.0).abs() < 1e-15 {
        return 1.0;
    }
    let mut a = 1.0;
    let mut b = (1.0 - k * k).sqrt();
    let mut c_sum = 0.5 * k * k;
    let mut pow2 = 1.0;
    for _ in 0..30 {
        let c = 0.5 * (a - b);
        let an = 0.5 * (a + b);
        let bn = (a * b).sqrt();
        c_sum += pow2 * c * c;
        pow2 *= 2.0;
        if c.abs() <= 1e-15 * an {
            a = an;
            break;
        }
        a = an;
        b = bn;
    }
    (std::f64::consts::FRAC_PI_2 / a) * (1.0 - c_sum)
}

/// Dilogaritmo Li₂(x) = −∫₀^x ln(1 − t)/t dt = Σ_{k≥1} x^k / k² (para x ≤ 1).
pub fn dilog(x: f64) -> f64 {
    if x.is_nan() || x > 1.0 {
        return f64::NAN;
    }
    let pi2_6 = std::f64::consts::PI * std::f64::consts::PI / 6.0;
    if x == 0.0 {
        return 0.0;
    }
    if x == 1.0 {
        return pi2_6;
    }
    if x < -1.0 {
        // Li₂(x) + Li₂(1/x) = −π²/6 − ½ ln²(−x)
        let lx = (-x).ln();
        return -pi2_6 - 0.5 * lx * lx - dilog(1.0 / x);
    }
    if x > 0.5 {
        // Reflexión de Euler: Li₂(x) + Li₂(1 − x) = π²/6 − ln(x)·ln(1 − x)
        return pi2_6 - x.ln() * (1.0 - x).ln() - dilog(1.0 - x);
    }
    if x < -0.5 {
        // Transformación de Landen: Li₂(x) = −Li₂(x/(x − 1)) − ½ ln²(1 − x)
        let l1mx = (1.0 - x).ln();
        return -dilog(x / (x - 1.0)) - 0.5 * l1mx * l1mx;
    }
    // Serie directa (|x| ≤ 0.5): converge en ~50 términos a 16 cifras.
    let mut sum = 0.0;
    let mut xp = x;
    for k in 1..=100 {
        let kf = k as f64;
        let term = xp / (kf * kf);
        sum += term;
        if term.abs() <= 1e-17 * sum.abs().max(1e-30) {
            break;
        }
        xp *= x;
    }
    sum
}

/// Densidad normal estándar φ(x) = e^(−x²/2) / √(2π).
pub fn normal_pdf(x: f64) -> f64 {
    (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

/// Función de distribución acumulada normal estándar Φ(x) = ½(1 + erf(x/√2)).
pub fn normal_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf(x / std::f64::consts::SQRT_2))
}

/// Cuantil normal estándar Φ⁻¹(p) para p ∈ (0, 1) (aproximación racional de Acklam + refinamiento de Halley).
pub fn normal_inv(p: f64) -> f64 {
    if p.is_nan() || p < 0.0 || p > 1.0 {
        return f64::NAN;
    }
    if p == 0.0 {
        return f64::NEG_INFINITY;
    }
    if p == 1.0 {
        return f64::INFINITY;
    }
    if (p - 0.5).abs() < 1e-16 {
        return 0.0;
    }
    // Aproximación inicial de Beasley-Springer-Moro / Acklam
    let q = if p < 0.5 { p } else { 1.0 - p };
    let t = (-2.0 * q.ln()).sqrt();
    let mut x = t - (2.515_517 + 0.802_853 * t + 0.010_328 * t * t) / (1.0 + 1.432_788 * t + 0.189_269 * t * t + 0.001_308 * t * t * t);
    if p < 0.5 {
        x = -x;
    }
    // Refinamiento de Halley (llega a 15–16 cifras en 2 pasos)
    for _ in 0..5 {
        let e = normal_cdf(x) - p;
        let d = normal_pdf(x);
        if d <= 0.0 {
            break;
        }
        let u = e / d;
        let dx = u / (1.0 + 0.5 * x * u);
        x -= dx;
        if dx.abs() <= 1e-15 * (1.0 + x.abs()) {
            break;
        }
    }
    x
}

/// Función digamma ψ(x) = Γ'(x)/Γ(x) con reflexión, recurrencia y serie asintótica (15–16 cifras).
pub fn digamma(mut x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x <= 0.0 && (x - x.round()).abs() < 1e-14 {
        return f64::NAN;
    }
    let mut acc = 0.0;
    if x <= 0.0 {
        let pi = std::f64::consts::PI;
        return digamma(1.0 - x) - pi / (pi * x).tan();
    }
    while x < 10.0 {
        acc -= 1.0 / x;
        x += 1.0;
    }
    let inv = 1.0 / x;
    let inv2 = inv * inv;
    // ψ(x) ~ ln(x) − 1/(2x) − 1/(12x²) + 1/(120x⁴) − 1/(252x⁶) + 1/(240x⁸) − 1/(132x¹⁰)
    acc + x.ln()
        - 0.5 * inv
        - inv2 * (1.0 / 12.0 - inv2 * (1.0 / 120.0 - inv2 * (1.0 / 252.0 - inv2 * (1.0 / 240.0 - inv2 / 132.0))))
}

/// ln Γ(x) para x > 0 mediante aproximación de Lanczos.
pub fn lgamma(x: f64) -> f64 {
    if x <= 0.0 || x.is_nan() {
        return f64::NAN;
    }
    const G: f64 = 7.0;
    const C: [f64; 9] = [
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
    let z = x - 1.0;
    let mut a = C[0];
    let t = z + G + 0.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (z + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (z + 0.5) * t.ln() - t + a.ln()
}

/// Gamma incompleta inferior regularizada P(a, x) = γ(a, x)/Γ(a) para a > 0, x ≥ 0.
pub fn gamma_p(a: f64, x: f64) -> f64 {
    if a <= 0.0 || x < 0.0 || a.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    let gln = lgamma(a);
    if x < a + 1.0 {
        // Desarrollo en serie
        let mut ap = a;
        let mut sum = 1.0 / a;
        let mut del = sum;
        for _ in 0..300 {
            ap += 1.0;
            del *= x / ap;
            sum += del;
            if del.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        (sum * (-x + a * x.ln() - gln).exp()).clamp(0.0, 1.0)
    } else {
        // Fracción continua de Lentz para Q(a, x) = 1 − P(a, x)
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / 1e-30;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..=300 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < 1e-30 { d = 1e-30; }
            c = b + an / c;
            if c.abs() < 1e-30 { c = 1e-30; }
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1e-15 {
                break;
            }
        }
        let q = ((-x + a * x.ln() - gln).exp() * h).clamp(0.0, 1.0);
        (1.0 - q).clamp(0.0, 1.0)
    }
}

/// Beta incompleta regularizada I_x(a, b) para 0 ≤ x ≤ 1, a > 0, b > 0 (fracción continua de Lentz).
pub fn beta_inc(x: f64, a: f64, b: f64) -> f64 {
    if a <= 0.0 || b <= 0.0 || x < 0.0 || x > 1.0 || x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    if x == 1.0 {
        return 1.0;
    }
    let bt = (lgamma(a + b) - lgamma(a) - lgamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    let cf = |x: f64, a: f64, b: f64| -> f64 {
        let qab = a + b;
        let qap = a + 1.0;
        let qam = a - 1.0;
        let mut c = 1.0;
        let mut d = 1.0 - qab * x / qap;
        if d.abs() < 1e-30 { d = 1e-30; }
        d = 1.0 / d;
        let mut h = d;
        for m in 1..=300 {
            let mf = m as f64;
            let m2 = 2.0 * mf;
            // Paso par
            let aa = mf * (b - mf) * x / ((qam + m2) * (a + m2));
            d = 1.0 + aa * d;
            if d.abs() < 1e-30 { d = 1e-30; }
            c = 1.0 + aa / c;
            if c.abs() < 1e-30 { c = 1e-30; }
            d = 1.0 / d;
            h *= d * c;
            // Paso impar
            let aa = -(a + mf) * (qab + mf) * x / ((a + m2) * (qap + m2));
            d = 1.0 + aa * d;
            if d.abs() < 1e-30 { d = 1e-30; }
            c = 1.0 + aa / c;
            if c.abs() < 1e-30 { c = 1e-30; }
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1e-15 {
                break;
            }
        }
        h
    };
    if x < (a + 1.0) / (a + b + 2.0) {
        (bt * cf(x, a, b) / a).clamp(0.0, 1.0)
    } else {
        (1.0 - bt * cf(1.0 - x, b, a) / b).clamp(0.0, 1.0)
    }
}

/// Función de masa binomial P(X = k) para X ~ Bin(n, p).
pub fn binomial_pmf(k: f64, n: f64, p: f64) -> f64 {
    if n < 0.0 || p < 0.0 || p > 1.0 || (k - k.round()).abs() > 1e-9 || (n - n.round()).abs() > 1e-9 {
        return f64::NAN;
    }
    let (ki, ni) = (k.round() as i64, n.round() as i64);
    if ki < 0 || ki > ni {
        return 0.0;
    }
    if p == 0.0 { return if ki == 0 { 1.0 } else { 0.0 }; }
    if p == 1.0 { return if ki == ni { 1.0 } else { 0.0 }; }
    let log_c = lgamma(ni as f64 + 1.0) - lgamma(ki as f64 + 1.0) - lgamma((ni - ki) as f64 + 1.0);
    (log_c + (ki as f64) * p.ln() + ((ni - ki) as f64) * (1.0 - p).ln()).exp()
}

/// Función de distribución acumulada binomial P(X ≤ k) para X ~ Bin(n, p).
pub fn binomial_cdf(k: f64, n: f64, p: f64) -> f64 {
    if n < 0.0 || p < 0.0 || p > 1.0 || (n - n.round()).abs() > 1e-9 {
        return f64::NAN;
    }
    let kf = k.floor();
    if kf < 0.0 {
        return 0.0;
    }
    if kf >= n.round() {
        return 1.0;
    }
    beta_inc(1.0 - p, n.round() - kf, kf + 1.0)
}

/// Función de masa de Poisson P(X = k) = λ^k e^(−λ) / k!.
pub fn poisson_pmf(k: f64, lam: f64) -> f64 {
    if lam < 0.0 || (k - k.round()).abs() > 1e-9 {
        return f64::NAN;
    }
    let ki = k.round() as i64;
    if ki < 0 {
        return 0.0;
    }
    if lam == 0.0 {
        return if ki == 0 { 1.0 } else { 0.0 };
    }
    ((ki as f64) * lam.ln() - lam - lgamma(ki as f64 + 1.0)).exp()
}

/// Función de distribución acumulada de Poisson P(X ≤ k) = 1 − P(⌊k⌋+1, λ).
pub fn poisson_cdf(k: f64, lam: f64) -> f64 {
    if lam < 0.0 {
        return f64::NAN;
    }
    let kf = k.floor();
    if kf < 0.0 {
        return 0.0;
    }
    if lam == 0.0 {
        return 1.0;
    }
    1.0 - gamma_p(kf + 1.0, lam)
}

/// CDF de la distribución chi-cuadrado χ²(df) en x.
pub fn chi2_cdf(x: f64, df: f64) -> f64 {
    if df <= 0.0 || x.is_nan() {
        return f64::NAN;
    }
    if x <= 0.0 {
        return 0.0;
    }
    gamma_p(0.5 * df, 0.5 * x)
}

/// CDF de la distribución t de Student con `df` grados de libertad en t.
pub fn student_t_cdf(t: f64, df: f64) -> f64 {
    if df <= 0.0 || t.is_nan() {
        return f64::NAN;
    }
    if t == 0.0 {
        return 0.5;
    }
    let x = df / (df + t * t);
    let ib = beta_inc(x, 0.5 * df, 0.5);
    if t > 0.0 { 1.0 - 0.5 * ib } else { 0.5 * ib }
}

/// Transformada de Fourier discreta (Cooley-Tukey O(N log N) para potencias de 2, DFT exacta en general).
pub fn fft(re: &[f64], im: &[f64], inverse: bool) -> (Vec<f64>, Vec<f64>) {
    let n = re.len();
    if n == 0 {
        return (vec![], vec![]);
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let two_pi = 2.0 * std::f64::consts::PI;
    if n.is_power_of_two() {
        let mut a_re = re.to_vec();
        let mut a_im = im.to_vec();
        // Permutación por inversión de bits
        let mut j = 0usize;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                a_re.swap(i, j);
                a_im.swap(i, j);
            }
        }
        let mut len = 2usize;
        while len <= n {
            let ang = sign * two_pi / len as f64;
            let (wlen_re, wlen_im) = (ang.cos(), ang.sin());
            for i in (0..n).step_by(len) {
                let (mut w_re, mut w_im) = (1.0, 0.0);
                for k in 0..(len / 2) {
                    let u_re = a_re[i + k];
                    let u_im = a_im[i + k];
                    let v_re = a_re[i + k + len / 2] * w_re - a_im[i + k + len / 2] * w_im;
                    let v_im = a_re[i + k + len / 2] * w_im + a_im[i + k + len / 2] * w_re;
                    a_re[i + k] = u_re + v_re;
                    a_im[i + k] = u_im + v_im;
                    a_re[i + k + len / 2] = u_re - v_re;
                    a_im[i + k + len / 2] = u_im - v_im;
                    let nw_re = w_re * wlen_re - w_im * wlen_im;
                    let nw_im = w_re * wlen_im + w_im * wlen_re;
                    w_re = nw_re;
                    w_im = nw_im;
                }
            }
            len <<= 1;
        }
        if inverse {
            let inv_n = 1.0 / n as f64;
            for x in &mut a_re { *x *= inv_n; }
            for x in &mut a_im { *x *= inv_n; }
        }
        return (a_re, a_im);
    }
    let mut out_re = vec![0.0; n];
    let mut out_im = vec![0.0; n];
    for k in 0..n {
        let mut sr = 0.0;
        let mut si = 0.0;
        for j in 0..n {
            let ang = sign * two_pi * (k * j) as f64 / n as f64;
            let (c, s) = (ang.cos(), ang.sin());
            sr += re[j] * c - im[j] * s;
            si += re[j] * s + im[j] * c;
        }
        if inverse {
            out_re[k] = sr / n as f64;
            out_im[k] = si / n as f64;
        } else {
            out_re[k] = sr;
            out_im[k] = si;
        }
    }
    (out_re, out_im)
}

/// Función de error (Abramowitz y Stegun 7.1.26 refinada con una serie para |x| < 2).
pub fn erf(x: f64) -> f64 {
    if x.abs() < 2.5 {
        // Serie de Taylor: erf x = 2/√π Σ (−1)^n x^(2n+1) / (n! (2n+1))
        let mut sum = 0.0;
        let mut term = x;
        let mut n = 0.0;
        while term.abs() > 1e-17 && n < 200.0 {
            sum += term / (2.0 * n + 1.0);
            n += 1.0;
            term *= -x * x / n;
        }
        return 2.0 / std::f64::consts::PI.sqrt() * sum;
    }
    // Fracción continua para la cola.
    let z = x.abs();
    let mut f = 0.0;
    for k in (1..60).rev() {
        f = (k as f64 / 2.0) / (z + f);
    }
    let erfc = (-z * z).exp() / std::f64::consts::PI.sqrt() / (z + f);
    (1.0 - erfc).copysign(x)
}

/// Valor decimal de una expresión sin variables (π, e, funciones…). `None` si tiene
/// variables libres, la unidad imaginaria o algo que no es un número.
pub fn approx(e: &Expr) -> Option<f64> {
    eval_with(e, &|_| None)
}

/// Valor decimal con una variable sustituida.
pub fn eval_at(e: &Expr, var: &str, value: f64) -> Option<f64> {
    eval_with(e, &|s| (s == var).then_some(value))
}

pub fn eval_with(e: &Expr, vars: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
    Some(match e {
        Expr::Num(n) => n.to_f64(),
        Expr::Sym(s) => match s.as_str() {
            "pi" => std::f64::consts::PI,
            "e" => std::f64::consts::E,
            "gamma_euler" | "%gamma" | "euler_gamma" => EULER_GAMMA,
            "catalan" => vars(s).unwrap_or(crate::especiales::CATALAN),
            "inf" => f64::INFINITY,
            "minf" => f64::NEG_INFINITY,
            _ => vars(s)?,
        },
        Expr::Add(v) => {
            let mut s = 0.0;
            for t in v {
                s += eval_with(t, vars)?;
            }
            s
        }
        Expr::Mul(v) => {
            let mut p = 1.0;
            for t in v {
                p *= eval_with(t, vars)?;
            }
            p
        }
        Expr::Pow(b, x) => {
            let xb = eval_with(b, vars)?;
            if let Some(k) = x.as_i64().filter(|k| (-1000..=1000).contains(k)) {
                return Some(match k {
                    0 => 1.0,
                    1 => xb,
                    2 => xb * xb,
                    3 => xb * xb * xb,
                    -1 => 1.0 / xb,
                    _ => xb.powi(k as i32),
                });
            }
            let xe = eval_with(x, vars)?;
            if xb < 0.0 && xe.fract() != 0.0 {
                // Raíz impar de un negativo (x^(1/3)): real, como en las gráficas de clase.
                if let Expr::Num(Num::Rat(r)) = &**x {
                    if r.denom() % 2u32 == num_bigint::BigInt::from(1) {
                        let m = (-xb).powf(xe);
                        // Numerador impar (también negativo: el resto de −1 entre 2 es −1).
                        return Some(if r.numer() % 2u32 != num_bigint::BigInt::from(0) { -m } else { m });
                    }
                }
                return Some(f64::NAN);
            }
            xb.powf(xe)
        }
        Expr::Fun(f, a) if f == "if" && a.len() >= 2 => {
            let c = eval_cond(&a[0], vars)?;
            if c {
                eval_with(&a[1], vars)?
            } else {
                eval_with(a.get(2)?, vars)?
            }
        }
        Expr::Fun(f, a) if f == "§bigfloat" && a.len() == 2 => eval_with(&a[1], vars)?,
        Expr::Fun(f, a) => {
            if f == "integrate" && a.len() == 4 {
                // Integral definida sin primitiva: por cuadratura.
                let Expr::Sym(x) = &a[1] else { return None };
                let lo = eval_with(&a[2], vars)?;
                let hi = eval_with(&a[3], vars)?;
                if let Some(fast) = FastExpr::compile(&a[0], &[x.as_str()]) {
                    return integrate_expr(&a[0], x, &|t| fast.eval(&[t]), lo, hi);
                }
                let body = a[0].clone();
                let x = x.clone();
                return integrate_expr(&body, &x, &|t| eval_with(&body, &|s| if s == x { Some(t) } else { vars(s) }).unwrap_or(f64::NAN), lo, hi);
            }
            let mut xs = Vec::with_capacity(a.len());
            for t in a {
                xs.push(eval_with(t, vars)?);
            }
            apply_float(f, &xs)?
        }
        _ => return None,
    })
}

/// Verdad de una condición con números (para `if` al calcular en decimal).
pub fn eval_cond(c: &Expr, vars: &dyn Fn(&str) -> Option<f64>) -> Option<bool> {
    use crate::expr::Rel;
    match c {
        Expr::Bool(b) => Some(*b),
        Expr::Rel(r, a, b) => {
            let (x, y) = (eval_with(a, vars)?, eval_with(b, vars)?);
            Some(match r {
                Rel::Eq => x == y,
                Rel::Ne => x != y,
                Rel::Lt => x < y,
                Rel::Le => x <= y,
                Rel::Gt => x > y,
                Rel::Ge => x >= y,
            })
        }
        Expr::Fun(f, a) if f == "and" && a.len() == 2 => Some(eval_cond(&a[0], vars)? && eval_cond(&a[1], vars)?),
        Expr::Fun(f, a) if f == "or" && a.len() == 2 => Some(eval_cond(&a[0], vars)? || eval_cond(&a[1], vars)?),
        Expr::Fun(f, a) if f == "not" && a.len() == 1 => Some(!eval_cond(&a[0], vars)?),
        _ => None,
    }
}

/// Convierte en decimales todo lo que se pueda (la orden `float`).
pub fn to_float(e: &Expr) -> Expr {
    match e {
        Expr::Num(n) => Expr::float(n.to_f64()),
        Expr::Sym(s) if s == "pi" => Expr::float(std::f64::consts::PI),
        Expr::Sym(s) if s == "e" => Expr::float(std::f64::consts::E),
        Expr::Sym(s) if s == "gamma_euler" || s == "%gamma" || s == "euler_gamma" => Expr::float(EULER_GAMMA),
        Expr::Sym(s) if s == "catalan" => Expr::float(crate::especiales::CATALAN),
        Expr::Fun(f, a) if f == "integrate" && a.len() == 4 => match approx(e) {
            Some(v) if v.is_finite() => Expr::float(v),
            _ => e.clone(),
        },
        Expr::Pow(b, x) => {
            // Las potencias de exponente entero se quedan enteras: x^2, no x^2.0.
            let b = to_float(b);
            let x = if x.is_integer() { (**x).clone() } else { to_float(x) };
            simplify::pow(b, x)
        }
        Expr::Add(v) => simplify::add(v.iter().map(to_float).collect()),
        Expr::Mul(v) => simplify::mul(v.iter().map(to_float).collect()),
        Expr::Fun(f, a) => simplify::func(f, a.iter().map(to_float).collect()),
        other => other.map(to_float),
    }
}

/// Integral definida por cuadratura adaptativa de Gauss-Kronrod (7-15), con cambio de
/// variable si algún límite es infinito.
pub fn integrate_numeric(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<f64> {
    if a == b {
        return Some(0.0);
    }
    if a > b {
        return integrate_numeric(f, b, a).map(|v| -v);
    }
    if a.is_infinite() || b.is_infinite() {
        // x = t / (1 − t²), t en (−1, 1)
        let g = |t: f64| {
            let d = 1.0 - t * t;
            let x = t / d;
            f(x) * (1.0 + t * t) / (d * d)
        };
        let ta = if a.is_infinite() { -1.0 } else { to_t(a) };
        let tb = if b.is_infinite() { 1.0 } else { to_t(b) };
        let mut budget = BUDGET;
        return adaptive(&g, ta, tb, 1e-10, 0, &mut budget);
    }
    let mut budget = BUDGET;
    adaptive(f, a, b, 1e-10 * (1.0 + (b - a).abs()), 0, &mut budget)
}

/// `integrate_numeric` para los valores `f` de una expresión `e`: si da varias vueltas, media onda cada
/// vez. De una vez, los nodos pueden caer todos en el mismo punto de la onda y converger a un valor
/// falso (∫₀^20π max(sen x, 0) dx daba 0).
pub fn integrate_expr(e: &Expr, x: &str, f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<f64> {
    let n = if a.is_finite() && b.is_finite() { (2.0 * crate::polos::turns(e, &Expr::sym(x), a, b)).ceil() } else { 0.0 };
    if n < 4.0 {
        return integrate_numeric(f, a, b);
    }
    let n = n.min(4000.0) as usize;
    let at = |k: usize| if k == n { b } else { a + (b - a) * k as f64 / n as f64 };
    (0..n).map(|k| integrate_numeric(f, at(k), at(k + 1))).sum()
}

/// Cuadratura corta para contrastar un resultado exacto: tolerancia holgada y pocos tramos
/// (como mucho unas 3 000 evaluaciones). `None` si no converge con ese presupuesto, y entonces
/// no dice nada sobre la integral.
pub fn integrate_check(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<f64> {
    if a == b {
        return Some(0.0);
    }
    if a > b {
        return integrate_check(f, b, a).map(|v| -v);
    }
    let mut budget = 200;
    if a.is_infinite() || b.is_infinite() {
        let g = |t: f64| {
            let d = 1.0 - t * t;
            let x = t / d;
            f(x) * (1.0 + t * t) / (d * d)
        };
        let ta = if a.is_infinite() { -1.0 } else { to_t(a) };
        let tb = if b.is_infinite() { 1.0 } else { to_t(b) };
        return adaptive(&g, ta, tb, 1e-9, 0, &mut budget);
    }
    adaptive(f, a, b, 1e-9 * (1.0 + (b - a).abs()), 0, &mut budget)
}

/// Dos reglas de Gauss de paso fijo que coinciden en cuatro cifras, o `None`: no exige converger a
/// ninguna tolerancia, así que solo vale para descartar un valor que no se parece.
pub fn integrate_rough(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<f64> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let rule = |n: usize| -> f64 {
        let h = (b - a) / n as f64;
        let d = 0.5 * 0.6f64.sqrt();
        (0..n).map(|k| {
            let m = a + h * (k as f64 + 0.5);
            h * (5.0 * f(m - d * h) + 8.0 * f(m) + 5.0 * f(m + d * h)) / 18.0
        }).sum()
    };
    let (u, v) = (rule(1201), rule(3203));
    ((u - v).abs() <= 1e-4 * (1.0 + v.abs())).then_some(v)
}

/// Lo mismo que `integrate_check` para lo que da muchas vueltas: el intervalo, en `n` trozos. De una vez, los nodos caían
/// todos en el mismo punto de la onda.
pub fn integrate_in_pieces(f: &dyn Fn(f64) -> f64, a: f64, b: f64, n: usize) -> Option<f64> {
    let h = (b - a) / n as f64;
    (0..n).map(|k| integrate_check(f, a + h * k as f64, a + h * (k + 1) as f64)).sum()
}

/// Máximo de tramos de Gauss-Kronrod por integral (unas 60 000 evaluaciones): si no
/// converge antes, la integral se da por divergente en vez de dejar el programa pensando.
const BUDGET: u32 = 4000;

fn to_t(x: f64) -> f64 {
    if x == 0.0 {
        0.0
    } else {
        (-1.0 + (1.0 + 4.0 * x * x).sqrt()) / (2.0 * x)
    }
}

const XGK: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_5,
    0.0,
];
const WGK: [f64; 8] = [
    0.022_935_322_010_529_22,
    0.063_092_092_629_978_55,
    0.104_790_010_322_250_2,
    0.140_653_259_715_525_9,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_8,
];
const WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];

fn kronrod(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64) {
    let c = 0.5 * (a + b);
    let h = 0.5 * (b - a);
    let fc = f(c);
    let mut k = WGK[7] * fc;
    let mut g = WG[3] * fc;
    for j in 0..7 {
        let x = h * XGK[j];
        let s = f(c - x) + f(c + x);
        k += WGK[j] * s;
        if j % 2 == 1 {
            g += WG[j / 2] * s;
        }
    }
    (k * h, (k - g).abs() * h)
}

fn adaptive(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tol: f64, depth: u32, budget: &mut u32) -> Option<f64> {
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    crate::reloj::tick();
    let (v, err) = kronrod(f, a, b);
    if !v.is_finite() {
        // Singularidad integrable en un extremo: se aparta un poco.
        if depth < 30 {
            let m = 0.5 * (a + b);
            return Some(adaptive(f, a, m, tol / 2.0, depth + 1, budget)? + adaptive(f, m, b, tol / 2.0, depth + 1, budget)?);
        }
        return None;
    }
    if err <= tol.max(1e-15 * v.abs()) {
        return Some(v);
    }
    if depth >= 40 {
        // Junto a una singularidad: si lo que queda es despreciable, la integral converge
        // (1/√x); si no, diverge (1/x daba «34,76» sumando trozos sin fin).
        return (err <= 1e-7 * (1.0 + v.abs())).then_some(v);
    }
    let m = 0.5 * (a + b);
    Some(adaptive(f, a, m, tol / 2.0, depth + 1, budget)? + adaptive(f, m, b, tol / 2.0, depth + 1, budget)?)
}

/// Raíz de f en [a, b] (`None` si f no cambia de signo). Regla falsa con la corrección de
/// Illinois: si el mismo extremo se queda quieto dos pasos seguidos, su valor cuenta la mitad,
/// para que la secante no se arrime siempre por el mismo lado (con una función convexa, la regla
/// falsa sola se queda clavada en un extremo: `x^2 = 50 x log2 x` en [10, 10000] daba 5196.49,
/// que no es raíz). Y si en tres pasos el intervalo no se ha reducido a la mitad, bisección: nunca
/// va más despacio que ella.
pub fn find_root(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> Option<f64> {
    let (mut fa, mut fb) = (f(a), f(b));
    if !fa.is_finite() || !fb.is_finite() {
        return None;
    }
    if fa == 0.0 {
        return Some(a);
    }
    if fb == 0.0 {
        return Some(b);
    }
    if fa.signum() == fb.signum() {
        return None;
    }
    // Qué extremo se movió en el paso anterior: -1 el a, 1 el b (0 al empezar).
    let mut moved = 0i8;
    let (mut steps, mut checkpoint) = (0, (b - a).abs());
    for _ in 0..500 {
        steps += 1;
        let slow = steps >= 3 && (b - a).abs() > 0.5 * checkpoint;
        let s = b - fb * (b - a) / (fb - fa);
        let x = if !slow && s.is_finite() && s > a.min(b) && s < a.max(b) { s } else { 0.5 * (a + b) };
        let fx = f(x);
        if fx == 0.0 {
            return Some(x);
        }
        if !fx.is_finite() {
            return None;
        }
        if fx.signum() == fa.signum() {
            a = x;
            fa = fx;
            if moved == -1 {
                fb *= 0.5;
            }
            moved = -1;
        } else {
            b = x;
            fb = fx;
            if moved == 1 {
                fa *= 0.5;
            }
            moved = 1;
        }
        if steps >= 3 {
            steps = 0;
            checkpoint = (b - a).abs();
        }
        if (b - a).abs() <= 1e-15 * (1.0 + x.abs()) {
            return Some(x);
        }
    }
    Some(0.5 * (a + b))
}

/// Raíces (complejas) de un polinomio de coeficientes reales, de menor a mayor grado,
/// por el método de Aberth. Devuelve pares (parte real, parte imaginaria).
pub fn poly_roots(coeffs: &[f64]) -> Vec<(f64, f64)> {
    let mut c: Vec<f64> = coeffs.to_vec();
    while c.len() > 1 && c.last() == Some(&0.0) {
        c.pop();
    }
    let n = c.len().saturating_sub(1);
    if n == 0 {
        return vec![];
    }
    let lead = c[n];
    let a: Vec<f64> = c.iter().map(|x| x / lead).collect();
    // Puntos de partida en un círculo con el radio de Cauchy.
    let radius = 1.0 + a[..n].iter().fold(0.0f64, |m, x| m.max(x.abs()));
    let mut z: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let t = 2.0 * std::f64::consts::PI * k as f64 / n as f64 + 0.4;
            (radius * 0.5 * t.cos(), radius * 0.5 * t.sin())
        })
        .collect();
    let eval = |x: (f64, f64)| -> ((f64, f64), (f64, f64)) {
        // Horner para p y p'
        let mut p = (a[n], 0.0);
        let mut d = (0.0, 0.0);
        for k in (0..n).rev() {
            d = cadd(cmul(d, x), p);
            p = cadd(cmul(p, x), (a[k], 0.0));
        }
        (p, d)
    };
    for _ in 0..500 {
        let mut moved = 0.0f64;
        for i in 0..n {
            let (p, d) = eval(z[i]);
            if p.0 == 0.0 && p.1 == 0.0 {
                continue;
            }
            let ratio = cdiv(p, d);
            let mut s = (0.0, 0.0);
            for (j, zj) in z.iter().enumerate() {
                if i != j {
                    s = cadd(s, cdiv((1.0, 0.0), csub(z[i], *zj)));
                }
            }
            let w = cdiv(ratio, csub((1.0, 0.0), cmul(ratio, s)));
            if w.0.is_finite() && w.1.is_finite() {
                z[i] = csub(z[i], w);
                moved = moved.max(w.0.hypot(w.1));
            }
        }
        if moved < 1e-15 {
            break;
        }
    }
    // Pule: partes imaginarias diminutas a cero.
    for r in &mut z {
        if r.1.abs() < 1e-10 * (1.0 + r.0.abs()) {
            r.1 = 0.0;
        }
    }
    z.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal).then(p.1.partial_cmp(&q.1).unwrap_or(std::cmp::Ordering::Equal)));
    z
}

fn cadd(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}
fn csub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}
fn cmul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}
fn cdiv(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let d = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
}

// ---------------------------------------------------------------------------
// Evaluador compilado (bytecode plano sin asignaciones) para gráficas, rk y cuadratura
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Op {
    Const(f64),
    Var(u8),
    Add,
    Mul,
    Pow,
    PowI(i32),
    Sqrt,
    OddRoot(f64, bool), // (exponente racional p/q con q impar, p impar)
    Exp,
    Ln,
    Sin,
    Cos,
    Tan,
    Cot,
    Sec,
    Csc,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
    Abs,
    Sign,
    Floor,
    Ceil,
    Round,
    Trunc,
    Gamma,
    Erf,
    Erfc,
    Erfi,
    Si,
    Ci,
    Ei,
    Li,
    FresnelS,
    FresnelC,
    LambertW,
    Atan2,
    Mod,
    BesselJ,
    Beta,
    /// Función de `especiales` con sus argumentos.
    Special(&'static str, u8),
    Cmp(crate::expr::Rel),
    And,
    Or,
    Not,
    /// Quita la condición: si es falsa salta al primer sitio («no»); si no es un número, el
    /// resultado tampoco, y salta al segundo (el final).
    Branch(u32, u32),
    Jump(u32),
    /// Si la parte repetida ya está calculada, la pone y salta al sitio indicado.
    Load(u8, u32),
    /// Guarda el valor de una parte repetida (y lo deja en la pila).
    Store(u8),
}

/// Partes de una expresión que salen varias veces: cada una se calcula una sola vez por punto,
/// y solo si hace falta.
struct Scope<'a> {
    names: &'a [&'a str],
    /// Número de cada nodo (por su dirección): iguales, el mismo número.
    ids: std::collections::HashMap<usize, u32>,
    slots: std::collections::HashMap<u32, u8>,
}

const SLOTS: usize = 64;

impl<'a> Scope<'a> {
    fn new(e: &Expr, names: &'a [&'a str]) -> Scope<'a> {
        #[derive(Default)]
        struct Seen {
            keys: std::collections::HashMap<(String, Vec<u32>), u32>,
            ids: std::collections::HashMap<usize, u32>,
            /// (veces que se usa, lo que cuesta calcularlo)
            info: Vec<(u32, u32)>,
        }
        fn walk(e: &Expr, s: &mut Seen) -> u32 {
            let (tag, kids, own): (String, Vec<&Expr>, u32) = match e {
                Expr::Add(v) => ("+".into(), v.iter().collect(), v.len() as u32),
                Expr::Mul(v) => ("*".into(), v.iter().collect(), v.len() as u32),
                Expr::Pow(b, x) => ("^".into(), vec![b, x], if x.as_i64().is_some() { 1 } else { 12 }),
                Expr::Rel(r, a, b) => (format!("{r:?}"), vec![a, b], 1),
                Expr::Fun(f, a) => (format!("f {f}"), a.iter().collect(), if crate::especiales::numeric_name(f).is_some() { 100 } else { 12 }),
                other => (format!("{other:?}"), vec![], 0),
            };
            let kids: Vec<u32> = kids.into_iter().map(|k| walk(k, s)).collect();
            let cost = kids.iter().fold(own, |c, k| c.saturating_add(s.info[*k as usize].1));
            let next = s.info.len() as u32;
            let id = *s.keys.entry((tag, kids.clone())).or_insert(next);
            if id == next {
                // Nuevo: usa cada una de sus partes una vez más.
                s.info.push((0, cost));
                for k in kids {
                    s.info[k as usize].0 += 1;
                }
            }
            s.ids.insert(e as *const Expr as usize, id);
            id
        }
        let mut s = Seen::default();
        walk(e, &mut s);
        let mut many: Vec<(u32, u32)> = s.info.iter().enumerate().filter(|(_, (n, cost))| *n > 1 && *cost >= 10).map(|(id, (_, cost))| (*cost, id as u32)).collect();
        many.sort_unstable_by(|a, b| b.cmp(a));
        let slots = many.iter().take(SLOTS).enumerate().map(|(k, (_, id))| (*id, k as u8)).collect();
        Scope { names, ids: s.ids, slots }
    }

    fn slot(&self, e: &Expr) -> Option<u8> {
        self.slots.get(self.ids.get(&(e as *const Expr as usize))?).copied()
    }
}

/// Expresión compilada a una secuencia plana de instrucciones: se evalúa en un bucle sin
/// recursión, sin comparaciones de texto ni asignaciones en el heap.
#[derive(Clone, Debug)]
pub struct FastExpr {
    ops: Vec<Op>,
    /// ¿Guarda partes repetidas?
    shared: bool,
}

impl FastExpr {
    /// Compila `e` para las variables en `vars`. Devuelve `None` si la expresión usa
    /// construcciones que requieren el evaluador general (`if`, `integrate`, etc.).
    pub fn compile(e: &Expr, vars: &[&str]) -> Option<FastExpr> {
        if vars.len() > 255 {
            return None;
        }
        let mut ops = Vec::new();
        let mut depth = 0usize;
        let mut max_depth = 0usize;
        let scope = Scope::new(e, vars);
        Self::emit(e, &scope, &mut ops, &mut depth, &mut max_depth)?;
        if max_depth > 64 {
            return None;
        }
        Some(FastExpr { ops, shared: !scope.slots.is_empty() })
    }

    fn emit(e: &Expr, vars: &Scope, ops: &mut Vec<Op>, depth: &mut usize, max_depth: &mut usize) -> Option<()> {
        let Some(slot) = vars.slot(e) else { return Self::emit_node(e, vars, ops, depth, max_depth) };
        let load = ops.len();
        ops.push(Op::Load(slot, 0));
        Self::emit_node(e, vars, ops, depth, max_depth)?;
        ops.push(Op::Store(slot));
        ops[load] = Op::Load(slot, ops.len() as u32);
        Some(())
    }

    fn emit_node(e: &Expr, vars: &Scope, ops: &mut Vec<Op>, depth: &mut usize, max_depth: &mut usize) -> Option<()> {
        let push = |op: Op, ops: &mut Vec<Op>, depth: &mut usize, max_depth: &mut usize| {
            ops.push(op);
            *depth += 1;
            if *depth > *max_depth {
                *max_depth = *depth;
            }
        };
        match e {
            Expr::Num(n) => push(Op::Const(n.to_f64()), ops, depth, max_depth),
            Expr::Sym(s) => match s.as_str() {
                "pi" => push(Op::Const(std::f64::consts::PI), ops, depth, max_depth),
                "e" => push(Op::Const(std::f64::consts::E), ops, depth, max_depth),
                "inf" => push(Op::Const(f64::INFINITY), ops, depth, max_depth),
                "minf" => push(Op::Const(f64::NEG_INFINITY), ops, depth, max_depth),
                _ => {
                    let idx = vars.names.iter().position(|&v| v == s)?;
                    push(Op::Var(idx as u8), ops, depth, max_depth);
                }
            },
            Expr::Add(v) => {
                if v.is_empty() {
                    push(Op::Const(0.0), ops, depth, max_depth);
                    return Some(());
                }
                Self::emit(&v[0], vars, ops, depth, max_depth)?;
                for t in &v[1..] {
                    Self::emit(t, vars, ops, depth, max_depth)?;
                    ops.push(Op::Add);
                    *depth -= 1;
                }
            }
            Expr::Mul(v) => {
                if v.is_empty() {
                    push(Op::Const(1.0), ops, depth, max_depth);
                    return Some(());
                }
                Self::emit(&v[0], vars, ops, depth, max_depth)?;
                for t in &v[1..] {
                    Self::emit(t, vars, ops, depth, max_depth)?;
                    ops.push(Op::Mul);
                    *depth -= 1;
                }
            }
            Expr::Pow(b, x) => {
                if b.is_sym("e") {
                    Self::emit(x, vars, ops, depth, max_depth)?;
                    ops.push(Op::Exp);
                    return Some(());
                }
                Self::emit(b, vars, ops, depth, max_depth)?;
                if let Some(k) = x.as_i64().filter(|k| (-1000..=1000).contains(k)) {
                    ops.push(Op::PowI(k as i32));
                    return Some(());
                }
                if let Expr::Num(Num::Rat(r)) = &**x {
                    if *r == num_rational::BigRational::new(1.into(), 2.into()) {
                        ops.push(Op::Sqrt);
                        return Some(());
                    }
                    if r.denom() % 2u32 == num_bigint::BigInt::from(1) {
                        let odd_num = r.numer() % 2u32 != num_bigint::BigInt::from(0);
                        ops.push(Op::OddRoot(Num::Rat(r.clone()).to_f64(), odd_num));
                        return Some(());
                    }
                }
                Self::emit(x, vars, ops, depth, max_depth)?;
                ops.push(Op::Pow);
                *depth -= 1;
            }
            Expr::Bool(b) => push(Op::Const(f64::from(*b)), ops, depth, max_depth),
            Expr::Rel(r, a, b) => {
                Self::emit(a, vars, ops, depth, max_depth)?;
                Self::emit(b, vars, ops, depth, max_depth)?;
                ops.push(Op::Cmp(*r));
                *depth -= 1;
            }
            Expr::Fun(f, a) if f == "if" && (a.len() == 2 || a.len() == 3) => {
                if !matches!(&a[0], Expr::Rel(..) | Expr::Bool(_)) && !matches!(&a[0], Expr::Fun(n, _) if matches!(n.as_str(), "and" | "or" | "not")) {
                    return None;
                }
                // Solo se calcula la rama que toca.
                Self::emit(&a[0], vars, ops, depth, max_depth)?;
                let branch = ops.len();
                ops.push(Op::Branch(0, 0));
                *depth -= 1;
                Self::emit(&a[1], vars, ops, depth, max_depth)?;
                let jump = ops.len();
                ops.push(Op::Jump(0));
                *depth -= 1;
                match a.get(2) {
                    Some(b) => Self::emit(b, vars, ops, depth, max_depth)?,
                    None => push(Op::Const(f64::NAN), ops, depth, max_depth),
                }
                let end = ops.len() as u32;
                ops[branch] = Op::Branch(jump as u32 + 1, end);
                ops[jump] = Op::Jump(end);
            }
            Expr::Fun(f, a) if crate::especiales::numeric_name(f).is_some() => {
                let name = crate::especiales::numeric_name(f)?;
                for u in a {
                    Self::emit(u, vars, ops, depth, max_depth)?;
                }
                ops.push(Op::Special(name, a.len() as u8));
                *depth -= a.len().checked_sub(1)?;
            }
            Expr::Fun(f, a) if a.len() == 1 => {
                if f == "not" {
                    Self::emit(&a[0], vars, ops, depth, max_depth)?;
                    ops.push(Op::Not);
                    return Some(());
                }
                let op = match f.as_str() {
                    "sin" => Op::Sin,
                    "cos" => Op::Cos,
                    "tan" => Op::Tan,
                    "cot" => Op::Cot,
                    "sec" => Op::Sec,
                    "csc" => Op::Csc,
                    "asin" => Op::Asin,
                    "acos" => Op::Acos,
                    "atan" => Op::Atan,
                    "sinh" => Op::Sinh,
                    "cosh" => Op::Cosh,
                    "tanh" => Op::Tanh,
                    "asinh" => Op::Asinh,
                    "acosh" => Op::Acosh,
                    "atanh" => Op::Atanh,
                    "log" => Op::Ln,
                    "exp" => Op::Exp,
                    "sqrt" => Op::Sqrt,
                    "abs" => Op::Abs,
                    "sign" => Op::Sign,
                    "floor" => Op::Floor,
                    "ceil" => Op::Ceil,
                    "round" => Op::Round,
                    "truncate" => Op::Trunc,
                    "gamma" => Op::Gamma,
                    "erf" => Op::Erf,
                    "erfc" => Op::Erfc,
                    "erfi" => Op::Erfi,
                    "Si" => Op::Si,
                    "Ci" => Op::Ci,
                    "Ei" => Op::Ei,
                    "li" => Op::Li,
                    "fresnel_s" => Op::FresnelS,
                    "fresnel_c" => Op::FresnelC,
                    "lambertw" => Op::LambertW,
                    _ => return None,
                };
                Self::emit(&a[0], vars, ops, depth, max_depth)?;
                ops.push(op);
            }
            Expr::Fun(f, a) if a.len() == 2 => {
                let op = match f.as_str() {
                    "atan2" => Op::Atan2,
                    "mod" => Op::Mod,
                    "bessel_j" => Op::BesselJ,
                    "beta" => Op::Beta,
                    "and" => Op::And,
                    "or" => Op::Or,
                    _ => return None,
                };
                Self::emit(&a[0], vars, ops, depth, max_depth)?;
                Self::emit(&a[1], vars, ops, depth, max_depth)?;
                ops.push(op);
                *depth -= 1;
            }
            _ => return None,
        }
        Some(())
    }

    #[inline]
    pub fn eval(&self, vals: &[f64]) -> f64 {
        if self.shared { self.run(vals, &mut [0.0; SLOTS]) } else { self.run(vals, &mut []) }
    }

    #[inline]
    fn run(&self, vals: &[f64], saved: &mut [f64]) -> f64 {
        let mut stack = [0.0f64; 64];
        let mut sp = 0usize;
        let mut have = 0u64;
        let mut pc = 0usize;
        while let Some(&op) = self.ops.get(pc) {
            pc += 1;
            match op {
                Op::Const(v) => {
                    stack[sp] = v;
                    sp += 1;
                }
                Op::Var(i) => {
                    stack[sp] = vals[i as usize];
                    sp += 1;
                }
                Op::Add => {
                    sp -= 1;
                    stack[sp - 1] += stack[sp];
                }
                Op::Mul => {
                    sp -= 1;
                    stack[sp - 1] *= stack[sp];
                }
                Op::Pow => {
                    sp -= 1;
                    let b = stack[sp - 1];
                    let e = stack[sp];
                    stack[sp - 1] = if b < 0.0 && e.fract() != 0.0 { f64::NAN } else { b.powf(e) };
                }
                Op::PowI(k) => {
                    let v = stack[sp - 1];
                    stack[sp - 1] = match k {
                        0 => 1.0,
                        1 => v,
                        2 => v * v,
                        3 => v * v * v,
                        -1 => 1.0 / v,
                        _ => v.powi(k),
                    };
                }
                Op::Sqrt => stack[sp - 1] = stack[sp - 1].sqrt(),
                Op::OddRoot(e, odd_num) => {
                    let b = stack[sp - 1];
                    stack[sp - 1] = if b < 0.0 {
                        let m = (-b).powf(e);
                        if odd_num { -m } else { m }
                    } else {
                        b.powf(e)
                    };
                }
                Op::Exp => stack[sp - 1] = stack[sp - 1].exp(),
                Op::Ln => stack[sp - 1] = stack[sp - 1].ln(),
                Op::Sin => stack[sp - 1] = stack[sp - 1].sin(),
                Op::Cos => stack[sp - 1] = stack[sp - 1].cos(),
                Op::Tan => stack[sp - 1] = stack[sp - 1].tan(),
                Op::Cot => stack[sp - 1] = 1.0 / stack[sp - 1].tan(),
                Op::Sec => stack[sp - 1] = 1.0 / stack[sp - 1].cos(),
                Op::Csc => stack[sp - 1] = 1.0 / stack[sp - 1].sin(),
                Op::Asin => stack[sp - 1] = stack[sp - 1].asin(),
                Op::Acos => stack[sp - 1] = stack[sp - 1].acos(),
                Op::Atan => stack[sp - 1] = stack[sp - 1].atan(),
                Op::Sinh => stack[sp - 1] = stack[sp - 1].sinh(),
                Op::Cosh => stack[sp - 1] = stack[sp - 1].cosh(),
                Op::Tanh => stack[sp - 1] = stack[sp - 1].tanh(),
                Op::Asinh => stack[sp - 1] = stack[sp - 1].asinh(),
                Op::Acosh => stack[sp - 1] = stack[sp - 1].acosh(),
                Op::Atanh => stack[sp - 1] = stack[sp - 1].atanh(),
                Op::Abs => stack[sp - 1] = stack[sp - 1].abs(),
                Op::Sign => {
                    let x = stack[sp - 1];
                    stack[sp - 1] = if x == 0.0 { 0.0 } else { x.signum() };
                }
                Op::Floor => stack[sp - 1] = stack[sp - 1].floor(),
                Op::Ceil => stack[sp - 1] = stack[sp - 1].ceil(),
                Op::Round => stack[sp - 1] = stack[sp - 1].round(),
                Op::Trunc => stack[sp - 1] = stack[sp - 1].trunc(),
                Op::Gamma => stack[sp - 1] = gamma(stack[sp - 1]),
                Op::Erf => stack[sp - 1] = erf(stack[sp - 1]),
                Op::Erfc => stack[sp - 1] = erfc(stack[sp - 1]),
                Op::Erfi => stack[sp - 1] = erfi(stack[sp - 1]),
                Op::Si => stack[sp - 1] = sine_integral(stack[sp - 1]),
                Op::Ci => stack[sp - 1] = cosine_integral(stack[sp - 1]),
                Op::Ei => stack[sp - 1] = exp_integral(stack[sp - 1]),
                Op::Li => stack[sp - 1] = log_integral(stack[sp - 1]),
                Op::FresnelS => stack[sp - 1] = fresnel_s(stack[sp - 1]),
                Op::FresnelC => stack[sp - 1] = fresnel_c(stack[sp - 1]),
                Op::LambertW => stack[sp - 1] = lambertw(stack[sp - 1]),
                Op::Atan2 => {
                    sp -= 1;
                    stack[sp - 1] = stack[sp - 1].atan2(stack[sp]);
                }
                Op::Mod => {
                    sp -= 1;
                    let x = stack[sp - 1];
                    let m = stack[sp];
                    stack[sp - 1] = x - (x / m).floor() * m;
                }
                Op::BesselJ => {
                    sp -= 1;
                    stack[sp - 1] = bessel_j(stack[sp - 1], stack[sp]);
                }
                Op::Beta => {
                    sp -= 1;
                    stack[sp - 1] = beta_fn(stack[sp - 1], stack[sp]);
                }
                Op::Special(name, n) => {
                    let n = n as usize;
                    let v = crate::especiales::apply(name, &stack[sp - n..sp]).unwrap_or(f64::NAN);
                    sp -= n - 1;
                    stack[sp - 1] = v;
                }
                Op::Cmp(r) => {
                    use crate::expr::Rel;
                    sp -= 1;
                    let (x, y) = (stack[sp - 1], stack[sp]);
                    // (con un valor que no existe no hay respuesta)
                    stack[sp - 1] = if x.is_nan() || y.is_nan() {
                        f64::NAN
                    } else {
                        f64::from(match r {
                            Rel::Eq => x == y,
                            Rel::Ne => x != y,
                            Rel::Lt => x < y,
                            Rel::Le => x <= y,
                            Rel::Gt => x > y,
                            Rel::Ge => x >= y,
                        })
                    };
                }
                Op::And => {
                    sp -= 1;
                    stack[sp - 1] *= stack[sp];
                }
                Op::Or => {
                    sp -= 1;
                    stack[sp - 1] = stack[sp - 1] + stack[sp] - stack[sp - 1] * stack[sp];
                }
                Op::Not => stack[sp - 1] = 1.0 - stack[sp - 1],
                Op::Branch(no, end) => {
                    sp -= 1;
                    let c = stack[sp];
                    if c.is_nan() {
                        stack[sp] = f64::NAN;
                        sp += 1;
                        pc = end as usize;
                    } else if c == 0.0 {
                        pc = no as usize;
                    }
                }
                Op::Jump(to) => pc = to as usize,
                Op::Load(k, to) => {
                    if have >> k & 1 == 1 {
                        stack[sp] = saved[k as usize];
                        sp += 1;
                        pc = to as usize;
                    }
                }
                Op::Store(k) => {
                    saved[k as usize] = stack[sp - 1];
                    have |= 1 << k;
                }
            }
        }
        if sp > 0 { stack[0] } else { f64::NAN }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partes_repetidas_y_ramas() {
        // Lo mismo que el evaluador general, con partes repetidas dentro y fuera de los «if».
        for src in [
            "sin(x*y)^2 + cos(x*y)^2 + sin(x*y)*exp(sin(x*y))",
            "if x > 0 then log(x) + sqrt(x^2 + y^2) else sqrt(x^2 + y^2) - log(1 - x)",
            "sqrt(x^2 + y^2) + (if x > y then (if y > 0 then sqrt(x^2 + y^2) else erf(x)) else erf(x)) + erf(x)",
            "(if x < 0 then exp(sin(y)) else 1) * exp(sin(y)) + (if y < 0 then exp(sin(y)) else 2)",
        ] {
            let e = crate::simplify::simplify(&crate::parse::parse_expr(src).unwrap());
            let fast = FastExpr::compile(&e, &["x", "y"]).unwrap_or_else(|| panic!("{src}: no se compila"));
            for i in -7..8 {
                for j in -7..8 {
                    let (x, y) = (i as f64 * 0.37 + 0.01, j as f64 * 0.29 + 0.02);
                    let want = eval_with(&e, &|s| if s == "x" { Some(x) } else if s == "y" { Some(y) } else { None }).unwrap_or(f64::NAN);
                    let got = fast.eval(&[x, y]);
                    assert!((want - got).abs() < 1e-12 || (want.is_nan() && got.is_nan()), "{src} en ({x}, {y}): {got} ≠ {want}");
                }
            }
        }
    }

    #[test]
    fn funciones_especiales() {
        assert!((gamma(5.0) - 24.0).abs() < 1e-9);
        assert!((gamma(0.5) - std::f64::consts::PI.sqrt()).abs() < 1e-12);
        assert!((erf(1.0) - 0.842_700_792_949_714_9).abs() < 1e-13);
        assert!((erf(3.0) - 0.999_977_909_503_001_4).abs() < 1e-13);
        assert!((erfc(3.0) - 2.209_049_699_858_544e-5).abs() < 1e-13);
        assert!((erfi(1.0) - 1.650_425_758_797_542_8).abs() < 1e-12);
        assert!((cosine_integral(1.0) - 0.337_403_922_900_968_13).abs() < 1e-12);
        assert!((cosine_integral(10.0) - (-0.045_456_433_004_455_37)).abs() < 1e-10);
        assert!((exp_integral(1.0) - 1.895_117_816_355_936_8).abs() < 1e-12);
        assert!((exp_integral(-15.0) - (-1.918_627_892_139_541_3e-8)).abs() < 1e-14);
        assert!((log_integral(2.0) - 1.045_163_780_117_493).abs() < 1e-12);
        assert!((fresnel_s(1.0) - 0.438_259_147_390_354_8).abs() < 1e-12);
        assert!((fresnel_c(1.0) - 0.779_893_400_376_822_8).abs() < 1e-12);
        assert!((fresnel_s(5.0) - 0.499_191_381_917_117_4).abs() < 1e-8);
        assert!((fresnel_c(5.0) - 0.563_631_188_704_012_2).abs() < 1e-8);
        assert!((bessel_j(0.0, 2.0) - 0.223_890_779_141_235_67).abs() < 1e-12);
        assert!((bessel_j(0.0, 2.5) - (-0.048_383_776_468_197_87)).abs() < 1e-12);
        assert!((bessel_j(1.0, 1.0) - 0.440_050_585_744_933_55).abs() < 1e-12);
        assert!((bessel_j(0.0, 20.0) - 0.167_024_664_340_583_2).abs() < 1e-10);
        assert!((beta_fn(2.0, 3.0) - 1.0 / 12.0).abs() < 1e-12);
        assert!((lambertw(std::f64::consts::E) - 1.0).abs() < 1e-13);
        assert!((lambertw(1.0) - 0.567_143_290_409_783_8).abs() < 1e-13);
        // FastExpr coincide con eval_with
        let e = crate::simplify::simplify(&crate::parse::parse_expr("sin(x^2)*cos(y) + e^(-x) + (x + y)^(1/3)").unwrap());
        let fast = FastExpr::compile(&e, &["x", "y"]).unwrap();
        for (x, y) in [(-1.5, 0.3), (0.0, 2.0), (1.7, -2.1)] {
            let a = eval_with(&e, &|s| match s { "x" => Some(x), "y" => Some(y), _ => None }).unwrap();
            let b = fast.eval(&[x, y]);
            assert!((a - b).abs() < 1e-14, "FastExpr difiere: {a} vs {b}");
        }
    }

    #[test]
    fn cuadratura_y_raices() {
        let v = integrate_numeric(&|x: f64| x.sin(), 0.0, std::f64::consts::PI).unwrap();
        assert!((v - 2.0).abs() < 1e-12);
        let g = integrate_numeric(&|x: f64| (-x * x).exp(), f64::NEG_INFINITY, f64::INFINITY).unwrap();
        // Divergente en un extremo: se rinde pronto, sin quedarse pensando.
        let t = std::time::Instant::now();
        let _ = integrate_numeric(&|x: f64| x * x / (x * x - 1.0), 0.0, 1.0);
        assert!(t.elapsed().as_secs_f64() < 2.0);
        assert!((g - std::f64::consts::PI.sqrt()).abs() < 1e-8);
        let r = find_root(&|x: f64| x.cos() - x, 0.0, 1.0).unwrap();
        assert!((r - 0.739_085_133_215_160_7).abs() < 1e-12);
        // Funciones convexas: la regla falsa sola se quedaba clavada en un extremo.
        let r = find_root(&|x: f64| x * x - 50.0 * x * x.log2(), 10.0, 10_000.0).unwrap();
        assert!((r - 50.0 * r.log2()).abs() < 1e-9 && (r - 438.884_949_325).abs() < 1e-6, "{r}");
        let r = find_root(&|x: f64| x.exp() - 1000.0, -50.0, 50.0).unwrap();
        assert!((r - 1000f64.ln()).abs() < 1e-12, "{r}");
        let r = find_root(&|x: f64| x.powi(9) - 1e-3, 0.0, 30.0).unwrap();
        assert!((r - 1e-3f64.powf(1.0 / 9.0)).abs() < 1e-12, "{r}");
        // x³ − 6x² + 11x − 6 = (x−1)(x−2)(x−3)
        let roots = poly_roots(&[-6.0, 11.0, -6.0, 1.0]);
        assert_eq!(roots.len(), 3);
        for (r, want) in roots.iter().zip([1.0, 2.0, 3.0]) {
            assert!((r.0 - want).abs() < 1e-9 && r.1 == 0.0);
        }
        // x² + 1: ±i
        let roots = poly_roots(&[1.0, 0.0, 1.0]);
        assert!(roots.iter().all(|r| r.0.abs() < 1e-12 && (r.1.abs() - 1.0).abs() < 1e-12));
    }
}
