//! Lo que hay dentro del intervalo de una integral definida y la regla de Barrow no ve: polos (con la
//! primitiva −ln|cos x|, ∫₀^π tan x dx daba 0, y diverge) y ceros de los valores absolutos (con los
//! de una sola vuelta, ∫₀^10π |sen x| dx daba 4, y son 20).

use crate::expr::Expr;
use crate::numeric::{self, FastExpr};
use crate::simplify::{add, div, mul, simplify};

/// Lo que se anula en un denominador de `e` (también los de la tangente, la secante…).
pub(crate) fn denominators(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
    if e.free_of(x) {
        return;
    }
    let found = match e {
        Expr::Pow(b, n) if n.as_num().is_some_and(|k| k.is_negative()) => Some((**b).clone()),
        Expr::Fun(f, a) if a.len() == 1 => match f.as_str() {
            "tan" | "sec" => Some(Expr::fun("cos", a.clone())),
            "cot" | "csc" => Some(Expr::fun("sin", a.clone())),
            "coth" | "csch" => Some(Expr::fun("sinh", a.clone())),
            _ => None,
        },
        _ => None,
    };
    if let Some(g) = found.filter(|g| !g.free_of(x) && !out.contains(g)) {
        out.push(g);
    }
    for u in e.operands() {
        denominators(u, x, out);
    }
}

/// Ceros de `g` en [lo, hi]: donde cambia de signo y donde solo toca el eje.
pub(crate) fn zeros(g: &dyn Fn(f64) -> f64, lo: f64, hi: f64, out: &mut Vec<f64>) {
    const N: usize = 640;
    let at = |k: usize| lo + (hi - lo) * k as f64 / N as f64;
    let v: Vec<f64> = (0..=N).map(|k| g(at(k))).collect();
    let size = v.iter().filter(|v| v.is_finite()).fold(0.0f64, |m, v| m.max(v.abs()));
    let mut add = |c: f64| {
        // (un cambio de signo por un salto o por un polo de `g` no es un cero)
        if g(c).abs() <= 1e-7 * size && !out.iter().any(|d| (d - c).abs() < 1e-6 * (hi - lo)) {
            out.push(c);
        }
    };
    for k in 0..=N {
        if v[k] == 0.0 {
            add(at(k));
        }
        if k < N && v[k] * v[k + 1] < 0.0 {
            let (mut a, mut b) = (at(k), at(k + 1));
            for _ in 0..70 {
                let m = 0.5 * (a + b);
                if g(m) * v[k] > 0.0 { a = m } else { b = m }
            }
            add(0.5 * (a + b));
        } else if k > 0 && k < N && v[k].abs() <= v[k - 1].abs() && v[k].abs() <= v[k + 1].abs() {
            let (mut a, mut b) = (at(k - 1), at(k + 1));
            for _ in 0..90 {
                let (p, q) = (a + (b - a) * 0.382, a + (b - a) * 0.618);
                if g(p).abs() < g(q).abs() { b = q } else { a = p }
            }
            add(0.5 * (a + b));
        }
    }
}

/// Cuántas vueltas da lo más rápido de `f` (senos, cosenos y tangentes de primer grado) entre `lo` y `hi`.
pub fn turns(f: &Expr, x: &Expr, lo: f64, hi: f64) -> f64 {
    let mut speeds = Vec::new();
    waves(f, x, &mut speeds);
    speeds.iter().fold(0.0f64, |m, c| m.max(c.0)) * (hi - lo).abs() / std::f64::consts::TAU
}

/// Las velocidades |c| de los sen(c·x + d), cos(c·x + d)… de `e`.
fn waves(e: &Expr, x: &Expr, out: &mut Vec<(f64, Expr)>) {
    if e.free_of(x) {
        return;
    }
    if let Expr::Fun(f, a) = e {
        if a.len() == 1 && matches!(f.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc") {
            if let Some((c, _)) = crate::calculus::linear(&a[0], x) {
                if let Some(v) = numeric::approx(&c).filter(|v| v.is_finite() && *v != 0.0) {
                    // (con la velocidad en positivo: sen(1 − x) va hacia el otro lado)
                    out.push((v.abs(), if v < 0.0 { mul(vec![Expr::int(-1), c]) } else { c }));
                }
            }
        }
    }
    for u in e.operands() {
        waves(u, x, out);
    }
}

/// Los ceros exactos de `g` entre `lo` y `hi`, los de todas las vueltas. `None` si con números se ve
/// un cambio de signo que no está entre ellos: entonces no se puede partir la integral.
pub fn exact_zeros(g: &Expr, xn: &str, lo: f64, hi: f64) -> Option<Vec<(f64, Expr)>> {
    const MOST: f64 = 400.0;
    let x = Expr::sym(xn);
    let fast = FastExpr::compile(g, &[xn])?;
    let at = |t: f64| fast.eval(&[t]);
    let mut factors = Vec::new();
    split_factors(g, &x, &mut factors);
    let tol = 1e-9 * (1.0 + lo.abs().max(hi.abs()));
    let mut out: Vec<(f64, Expr)> = Vec::new();
    for u in &factors {
        let Ok(sols) = crate::solve::solve_one(u, xn) else { continue };
        let zero = FastExpr::compile(u, &[xn])?;
        let zero = |t: f64| zero.eval(&[t]);
        let mut speeds = Vec::new();
        waves(u, &x, &mut speeds);
        // De media vuelta en media vuelta de la onda más lenta; se quedan las que son ceros.
        let slow = speeds.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
        for s in sols.values {
            let Some(v) = numeric::approx(&s) else { continue };
            let Some((c, exact)) = &slow else {
                out.push((v, s));
                continue;
            };
            let step = std::f64::consts::PI / c;
            let (first, last) = (((lo - v) / step).floor(), ((hi - v) / step).ceil());
            if last - first > 2.0 * MOST {
                return None;
            }
            let size = (0..16).map(|k| zero(v + step * k as f64 / 8.0)).filter(|v| v.is_finite()).fold(0.0f64, |m, v| m.max(v.abs()));
            for k in first as i64..=last as i64 {
                let t = v + step * k as f64;
                if k == 0 || zero(t).abs() <= 1e-9 * size * (1.0 + t.abs()) {
                    out.push((t, simplify(&add(vec![s.clone(), div(mul(vec![Expr::int(k), Expr::pi()]), exact.clone())]))));
                }
            }
        }
    }
    out.retain(|(v, _)| *v > lo + tol && *v < hi - tol);
    out.sort_by(|p, q| p.0.total_cmp(&q.0));
    out.dedup_by(|p, q| (p.0 - q.0).abs() < 1e-8);
    if out.len() as f64 > MOST {
        return None;
    }
    // Recuento con números: entre dos ceros seguidos no puede cambiar el signo.
    let ends: Vec<f64> = std::iter::once(lo).chain(out.iter().map(|p| p.0)).chain([hi]).collect();
    let samples = 24 + (32.0 * turns(g, &x, lo, hi) / (ends.len() - 1) as f64).min(4000.0) as usize;
    let steady = ends.windows(2).all(|w| {
        let mut seen = 0.0;
        (1..samples).all(|k| {
            // (la proporción áurea evita caer siempre en los mismos sitios)
            let v = at(w[0] + (w[1] - w[0]) * (k as f64 - 0.382) / (samples as f64 - 0.5));
            if !v.is_finite() || v == 0.0 || (w[1] - w[0]) < 1e-7 {
                return true;
            }
            seen = if seen == 0.0 { v.signum() } else { seen };
            v.signum() == seen
        })
    });
    steady.then_some(out)
}

fn split_factors(g: &Expr, x: &Expr, out: &mut Vec<Expr>) {
    match g {
        _ if g.free_of(x) => {}
        Expr::Mul(v) => v.iter().for_each(|u| split_factors(u, x, out)),
        Expr::Pow(b, n) if n.as_num().is_some_and(|n| !n.is_negative()) => split_factors(b, x, out),
        _ => out.push(g.clone()),
    }
}

/// ¿Diverge por este lado de `c`? Con f ≈ k/|x − c|ᵖ, diverge si p ≥ 1; devuelve el signo.
fn blows_up(f: &dyn Fn(f64) -> f64, c: f64, h: f64) -> Option<f64> {
    let v: Vec<f64> = (0..4).map(|k| f(c + h / 10f64.powi(k))).collect();
    let last = v[3];
    if v.iter().any(|v| v.is_nan()) || v.iter().any(|v| v.signum() != last.signum()) {
        return None;
    }
    if last.is_infinite() {
        // e^(1/x): crece más que cualquier potencia.
        return (v[0].is_finite() && v[1].abs() > 100.0 * v[0].abs()).then_some(last.signum());
    }
    let p: Vec<f64> = v.windows(2).map(|w| (w[1] / w[0]).abs().log10()).collect();
    // El exponente tiene que ser el mismo a todas las escalas: si no, es el redondeo de una
    // resta ((eˣ − 1 − x − x²/2 − x³/6)/x⁴ en 0 no tiene polo).
    (p.iter().all(|p| *p >= 0.97) && (p[0] - p[2]).abs() < 0.12).then_some(last.signum())
}

/// Si la integral de `f` entre `a` y `b` diverge por un polo de dentro: `inf`, `minf` o `und` (los dos
/// signos). `None` si no se ve ninguno o hay letras.
pub fn divergence(f: &Expr, xn: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    let x = Expr::sym(xn);
    let mut dens = Vec::new();
    denominators(f, &x, &mut dens);
    if dens.is_empty() {
        return None;
    }
    let (va, vb) = numeric::approx(a).zip(numeric::approx(b))?;
    let (lo, hi) = (va.min(vb), va.max(vb));
    let finite = lo.is_finite() && hi.is_finite();
    // En una recta entera se mira el trozo del centro.
    let (lo, hi) = match (lo.is_finite(), hi.is_finite()) {
        (true, true) => (lo, hi),
        (true, false) => (lo, lo + 40.0),
        (false, true) => (hi - 40.0, hi),
        _ => (-40.0, 40.0),
    };
    if hi <= lo {
        return None;
    }
    let real = |e: &Expr| FastExpr::compile(e, &[xn]);
    let fast = real(f)?;
    let f = |t: f64| fast.eval(&[t]);
    let mut points = Vec::new();
    for g in &dens {
        let g = real(g)?;
        zeros(&|t| g.eval(&[t]), lo, hi, &mut points);
    }
    points.sort_by(f64::total_cmp);
    let edge = 1e-9 * (1.0 + lo.abs().max(hi.abs()));
    let (mut signs, mut inside) = (Vec::new(), false);
    for (k, &c) in points.iter().enumerate() {
        // Sin llegar al polo de al lado ni salirse del intervalo.
        let room = |d: Option<&f64>, end: f64| 0.01 * d.map_or((end - c).abs(), |d| (d - c).abs()).min((end - c).abs()).min(1.0);
        let left = (c - lo > edge).then(|| blows_up(&f, c, -room(k.checked_sub(1).and_then(|k| points.get(k)), lo))).flatten();
        let right = (hi - c > edge).then(|| blows_up(&f, c, room(points.get(k + 1), hi))).flatten();
        inside |= c - lo > edge && hi - c > edge && (left.is_some() || right.is_some());
        signs.extend(left.into_iter().chain(right));
    }
    if !inside {
        return None;
    }
    let flip = if va <= vb { 1.0 } else { -1.0 };
    Some(match signs[0] * flip {
        _ if !finite || signs.iter().any(|s| *s != signs[0]) => Expr::und(),
        s if s > 0.0 => Expr::inf(),
        _ => Expr::minf(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;
    use crate::simplify::simplify;
    use crate::text::linear;

    #[test]
    fn ceros_de_todas_las_vueltas() {
        let zeros = |g: &str, lo: f64, hi: f64| exact_zeros(&simplify(&parse_expr(g).unwrap()), "x", lo, hi).map(|v| v.iter().map(|p| linear(&p.1)).collect::<Vec<_>>());
        assert_eq!(zeros("sin(x)", 0.0, 13.0).unwrap(), ["pi", "2*pi", "3*pi", "4*pi"]);
        assert_eq!(zeros("cos(3*x)", 0.0, 3.0).unwrap(), ["pi/6", "pi/2", "(5*pi)/6"]);
        assert_eq!(zeros("x*sin(x)", -4.0, 4.0).unwrap(), ["-pi", "0", "pi"]);
        assert_eq!(zeros("sin(x)*cos(x)", 1.0, 5.0).unwrap(), ["pi/2", "pi", "(3*pi)/2"]);
        assert_eq!(zeros("sin(1 - 2*x)", 0.0, 2.0).unwrap().len(), 1);
        assert_eq!(zeros("sin(1 - x)", 1.0, 30.0).unwrap().len(), 9);
        assert_eq!(zeros("x^2 - 2", 0.0, 2.0).unwrap(), ["sqrt(2)"]);
        assert_eq!(zeros("2 + cos(x)", 0.0, 50.0).unwrap().len(), 0);
    }

    fn div(f: &str, a: &str, b: &str) -> String {
        let e = |s: &str| simplify(&parse_expr(s).unwrap());
        divergence(&e(f), "x", &e(a), &e(b)).map_or("no".into(), |v| linear(&v))
    }

    #[test]
    fn polos_de_dentro() {
        for (f, a, b) in [("1/sin(x)^2", "-1", "1"), ("1/(x - 1)^2", "0", "2"), ("1/(x^2 - 2)^2", "0", "2"), ("sec(x)^2", "0", "pi"), ("1/abs(x)", "-1", "1"), ("1/(x*log(x)^2)", "1/2", "2"), ("1/(x - 1)^(4/3)", "0", "3")] {
            assert_eq!(div(f, a, b), "inf", "{f}");
        }
        assert_eq!(div("1/(x - 1)^2", "2", "0"), "minf");
        for (f, a, b) in [("tan(x)", "0", "pi"), ("1/x", "-1", "1"), ("1/sin(x)", "1", "4"), ("1/(x^2 - 1)", "0", "2"), ("tan(x)", "0", "inf")] {
            assert_eq!(div(f, a, b), "und", "{f}");
        }
    }

    #[test]
    fn lo_que_converge_no_se_toca() {
        for (f, a, b) in [
            ("sin(x)/x", "-1", "1"), ("1/sqrt(abs(x))", "-1", "1"), ("(1 - cos(x))/x^2", "-1", "1"), ("(e^x - 1 - x - x^2/2 - x^3/6)/x^4", "-1", "1"),
            ("(x - sin(x))/x^3", "-1", "2"), ("x/tan(x)", "-1", "1"), ("1/(2 + sin(x))", "0", "2*pi"), ("1/(x^2 + 1)", "minf", "inf"), ("(x^2 - 1)/(x - 1)", "0", "2"),
            ("1/x", "0", "1"), ("1/(x - 1)^(2/3)", "0", "3"), ("e^(-1/x^2)", "-1", "1"), ("tan(x)", "0", "1"), ("log(abs(x))", "-1", "1"), ("1/cosh(x)", "minf", "inf"),
        ] {
            assert_eq!(div(f, a, b), "no", "{f}");
        }
    }
}
