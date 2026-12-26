//! Integrales definidas que salen con una idea en lugar de con una primitiva: la función gamma y
//! sus derivadas (con parámetros), Frullani, desarrollar en serie y sumar, simetrías del
//! intervalo, integrales elípticas y de Bessel, y funciones a trozos (parte entera, máximo…).
//!
//! `calculus::definite` contrasta después cada resultado con una cuadratura; si hay parámetros,
//! dándoles valores.

use std::cell::Cell;

use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive};

use crate::calculus::{definite_inner, diff, sum};
use crate::expr::Expr;
use crate::num::Num;
use crate::numeric;
use crate::poly::{coeffs, expand};
use crate::reloj::Level;
use crate::simplify::{add, div, func, ln, mul, neg, pow, recip, simplify, sqrt, sub, subst};

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// Lo que se lleva el integrando en `x^p·lnᵐx·(…)`.
struct Parts {
    c: Expr,
    /// Exponente de x.
    p: Expr,
    /// Exponente de ln x.
    m: u32,
    rest: Vec<Expr>,
}

fn parts(f: &Expr, x: &Expr) -> Parts {
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        o => vec![o.clone()],
    };
    let lx = ln(x.clone());
    let (mut c, mut p, mut m, mut rest) = (vec![], vec![], 0, vec![]);
    for u in fs {
        match &u {
            _ if u.free_of(x) => c.push(u),
            _ if u == *x => p.push(Expr::int(1)),
            Expr::Pow(b, e) if **b == *x && e.free_of(x) => p.push((**e).clone()),
            _ if u == lx => m += 1,
            Expr::Pow(b, e) if **b == lx && e.as_i64().is_some_and(|e| e > 0) => m += e.as_i64().unwrap_or(0) as u32,
            _ => rest.push(u),
        }
    }
    Parts { c: mul(c), p: add(p), m, rest }
}

fn terms(f: &Expr) -> Vec<Expr> {
    match expand(f) {
        Expr::Add(v) => v,
        o => vec![o],
    }
}

fn is_const(e: &Expr) -> bool {
    numeric::approx(e).is_some()
}

/// ¿Es seguro negativo o nulo? (con letras se supone que no).
fn not_positive(e: &Expr) -> bool {
    match numeric::approx(e) {
        Some(v) => v <= 0.0,
        None => e.is_negative_term(),
    }
}

/// c·x^q (q ≠ 0): devuelve (c, q).
fn monomial(e: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let p = parts(e, x);
    (p.rest.is_empty() && p.m == 0 && !p.p.is_zero()).then_some((p.c, p.p))
}

/// u = d + g·x^q: (d, g, q).
fn binomial(u: &Expr, x: &Expr) -> Option<(Expr, Expr, Expr)> {
    let Expr::Add(v) = u else { return None };
    let (d, rest): (Vec<Expr>, Vec<Expr>) = v.iter().cloned().partition(|t| t.free_of(x));
    if d.is_empty() || rest.len() != 1 {
        return None;
    }
    let (g, q) = monomial(&rest[0], x)?;
    Some((add(d), g, q))
}

fn gamma(s: Expr) -> Expr {
    func("gamma", vec![s])
}

/// B(a, b) con las gammas simplificadas.
fn beta(a: Expr, b: Expr) -> Expr {
    let s = simplify(&add(vec![a.clone(), b.clone()]));
    if s.is_one() && !(is_const(&a) && a.is_num() && a.as_num().is_some_and(|n| n.denom().is_some_and(|d| d == 2.into()))) {
        return div(Expr::pi(), func("sin", vec![mul(vec![Expr::pi(), a])]));
    }
    if !a.is_num() || !b.is_num() {
        return Expr::fun("beta", vec![a, b]);
    }
    // Las gammas de p/q > 1/2, con la reflexión (Γ(3/4) = π√2/Γ(1/4)).
    let g = |s: Expr| -> Expr {
        let Some(mut r) = s.as_num().and_then(|n| n.as_rational().cloned()) else { return gamma(s) };
        let one = BigRational::from_integer(1.into());
        let mut k = vec![];
        while r > one {
            r -= &one;
            k.push(Expr::Num(Num::Rat(r.clone())));
        }
        let small = r.is_positive() && r < one && r.denom() > &2.into() && &r * BigRational::from_integer(2.into()) > one;
        let v = if small {
            let z = Expr::Num(Num::Rat(&one - &r));
            div(Expr::pi(), mul(vec![func("sin", vec![mul(vec![Expr::pi(), z.clone()])]), gamma(z)]))
        } else {
            gamma(Expr::Num(Num::Rat(r)))
        };
        k.push(v);
        mul(k)
    };
    div(mul(vec![g(a), g(b)]), g(s))
}

/// dᵐ/dpᵐ de `value`(p), en p = p0.
fn log_powers(value: impl Fn(&Expr) -> Expr, p0: &Expr, m: u32) -> Expr {
    if m == 0 {
        return value(p0);
    }
    let p = Expr::sym("§p");
    let mut v = value(&p);
    for _ in 0..m {
        v = diff(&v, &p);
    }
    simplify(&expand(&simplify(&subst(&v, &p, p0))))
}

/// Punto de entrada: `None` si ninguna idea sirve.
pub(crate) fn clever(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    let level = Level::enter(&DEPTH);
    if level.depth() > 3 {
        return None;
    }
    let half_line = a.is_zero() && b.is_sym("inf");
    let unit = a.is_zero() && b.is_one();
    let v = piecewise(f, x, a, b)
        .or_else(|| if half_line { mellin(f, x).or_else(|| frullani(f, x)).or_else(|| beta_line(f, x)).or_else(|| split_trig(f, x, b)) } else { None })
        .or_else(|| if unit { beta_unit(f, x).or_else(|| over_log(f, x)).or_else(|| termwise(f, x)) } else { None })
        .or_else(|| angular(f, x, a, b))
        .or_else(|| symmetric(f, x, a, b))
        .or_else(|| if unit || half_line { tangent_change(f, x, half_line) } else { None })
        .or_else(|| {
            // x → 1 − x
            if !unit || level.depth() > 1 {
                return None;
            }
            let g = simplify(&subst(f, x, &sub(Expr::int(1), x.clone())));
            let g = simplify(&g.map(|u| u.map(expand)));
            if g == *f { None } else { termwise(&g, x).or_else(|| termwise(&expand(&g), x)) }
        })?;
    (!v.contains_und() && !v.contains_fun_named("diff") && !v.contains_fun_named("integrate")).then_some(v)
}

/// ∫₀^∞ x^p·lnᵐx·e^(−a·x^q) dx = dᵐ/dpᵐ Γ((p + 1)/q)/(q·a^((p+1)/q)), término a término.
fn mellin(f: &Expr, x: &Expr) -> Option<Expr> {
    let one = |t: &Expr| -> Option<Expr> {
        let p = parts(t, x);
        let [Expr::Pow(base, e)] = p.rest.as_slice() else { return None };
        if !base.is_sym("e") {
            return None;
        }
        let (k, q) = monomial(&expand(e), x)?;
        let a = simplify(&neg(k));
        let s0 = simplify(&div(add(vec![p.p.clone(), Expr::int(1)]), q.clone()));
        if not_positive(&a) || not_positive(&q) || not_positive(&s0) || p.m > 4 {
            return None;
        }
        let v = |p: &Expr| {
            let s = div(add(vec![p.clone(), Expr::int(1)]), q.clone());
            div(gamma(simplify(&expand(&s))), mul(vec![q.clone(), pow(a.clone(), s)]))
        };
        Some(mul(vec![p.c, log_powers(v, &p.p, p.m)]))
    };
    one(f).or_else(|| Some(add(terms(f).iter().map(one).collect::<Option<Vec<_>>>()?))).map(|v| simplify(&v))
}

/// ∫₀^∞ x^p·(d + g·x^q)^(−n) dx = g^(−s)·d^(s−n)·B(s, n − s)/q, s = (p + 1)/q.
fn beta_line(f: &Expr, x: &Expr) -> Option<Expr> {
    let p = parts(f, x);
    let [Expr::Pow(b, e)] = p.rest.as_slice() else { return None };
    let (d, g, q) = binomial(b, x)?;
    let n = simplify(&neg((**e).clone()));
    if !n.free_of(x) || not_positive(&d) || not_positive(&g) || not_positive(&q) || p.m > 3 {
        return None;
    }
    let n_plain = n.clone();
    let v = |p: &Expr| {
        let s = simplify(&expand(&div(add(vec![p.clone(), Expr::int(1)]), q.clone())));
        let r = simplify(&expand(&sub(n.clone(), s.clone())));
        // Para derivar con ln x hacen falta las gammas (o el seno, si s + r = 1).
        let b = match beta(s.clone(), r.clone()) {
            Expr::Fun(n, _) if n == "beta" && p.is_sym("§p") => div(mul(vec![gamma(s.clone()), gamma(r.clone())]), gamma(n_plain.clone())),
            b => b,
        };
        div(mul(vec![pow(g.clone(), neg(s)), pow(d.clone(), neg(r)), b]), q.clone())
    };
    let s = simplify(&div(add(vec![p.p.clone(), Expr::int(1)]), q.clone()));
    if not_positive(&s) || not_positive(&sub(n.clone(), s)) {
        return None;
    }
    Some(simplify(&mul(vec![p.c, log_powers(v, &p.p, p.m)])))
}

/// ∫₀¹ x^p·lnᵐx·(1 − x^q)^r dx = dᵐ/dpᵐ B((p + 1)/q, r + 1)/q.
fn beta_unit(f: &Expr, x: &Expr) -> Option<Expr> {
    let p = parts(f, x);
    let (b, e) = match p.rest.as_slice() {
        [Expr::Pow(b, e)] if e.free_of(x) => ((**b).clone(), (**e).clone()),
        [u @ Expr::Add(_)] => (u.clone(), Expr::int(1)),
        _ => return None,
    };
    let (d, g, q) = binomial(&b, x)?;
    if !simplify(&add(vec![d.clone(), g])).is_zero() || not_positive(&d) || not_positive(&q) || p.m > 3 || e.as_i64().is_some_and(|e| e < 0) {
        return None;
    }
    let r1 = simplify(&add(vec![e.clone(), Expr::int(1)]));
    if not_positive(&r1) || not_positive(&add(vec![p.p.clone(), Expr::int(1)])) {
        return None;
    }
    let v = |p: &Expr| div(beta(simplify(&expand(&div(add(vec![p.clone(), Expr::int(1)]), q.clone()))), r1.clone()), q.clone());
    if p.m > 0 {
        // Con ln x hace falta escribirla con gammas para derivar.
        let w = |p: &Expr| {
            let s = simplify(&expand(&div(add(vec![p.clone(), Expr::int(1)]), q.clone())));
            div(mul(vec![gamma(s.clone()), gamma(r1.clone())]), mul(vec![q.clone(), gamma(add(vec![s, r1.clone()]))]))
        };
        return Some(simplify(&mul(vec![p.c, pow(d, e), log_powers(w, &p.p, p.m)])));
    }
    Some(simplify(&mul(vec![p.c, pow(d, e), v(&p.p)])))
}

/// ∫₀¹ Σ cₚ·x^p/ln x dx = Σ cₚ·ln(p + 1), con Σ cₚ = 0.
fn over_log(f: &Expr, x: &Expr) -> Option<Expr> {
    let g = simplify(&mul(vec![f.clone(), ln(x.clone())]));
    let (mut total, mut out) = (vec![], vec![]);
    for t in terms(&g) {
        let p = parts(&t, x);
        if !p.rest.is_empty() || p.m > 0 {
            return None;
        }
        total.push(p.c.clone());
        out.push(mul(vec![p.c, ln(add(vec![p.p, Expr::int(1)]))]));
    }
    simplify(&add(total)).is_zero().then(|| simplify(&add(out)))
}

/// ∫₀^∞ Σ cᵢ·e^(−aᵢx)·{cos, sen}(bᵢx)/x dx (Frullani): los cosenos dan −½·Σ cᵢ·ln(aᵢ² + bᵢ²),
/// con Σ cᵢ = 0, y los senos, cᵢ·atan(bᵢ/aᵢ).
fn frullani(f: &Expr, x: &Expr) -> Option<Expr> {
    let g = expand(&simplify(&mul(vec![f.clone(), x.clone()])));
    let (mut total, mut out) = (vec![], vec![]);
    for t in terms(&g) {
        let p = parts(&t, x);
        if p.m > 0 || !p.p.is_zero() {
            return None;
        }
        let (mut a, mut wave) = (Expr::int(0), None);
        for u in &p.rest {
            match u {
                Expr::Pow(b, e) if b.is_sym("e") => {
                    let (k, q) = monomial(e, x)?;
                    if !q.is_one() {
                        return None;
                    }
                    a = add(vec![a, neg(k)]);
                }
                Expr::Fun(n, v) if (n == "cos" || n == "sin") && wave.is_none() => {
                    let (k, q) = monomial(&v[0], x)?;
                    if !q.is_one() {
                        return None;
                    }
                    wave = Some((n == "sin", k));
                }
                _ => return None,
            }
        }
        if !a.is_zero() && not_positive(&a) {
            return None;
        }
        match wave {
            Some((true, w)) => {
                let v = if a.is_zero() {
                    if w.is_negative_term() { mul(vec![Expr::frac(-1, 2), Expr::pi()]) } else { mul(vec![Expr::frac(1, 2), Expr::pi()]) }
                } else {
                    func("atan", vec![div(w, a)])
                };
                out.push(mul(vec![p.c, v]));
            }
            other => {
                let size = match other {
                    Some((_, w)) if a.is_zero() => ln(simplify(&func("abs", vec![w])).map_abs()),
                    Some((_, w)) => mul(vec![Expr::frac(1, 2), ln(add(vec![pow(a, Expr::int(2)), pow(w, Expr::int(2))]))]),
                    None if a.is_zero() => return None,
                    None => ln(a),
                };
                total.push(p.c.clone());
                out.push(neg(mul(vec![p.c, size])));
            }
        }
    }
    simplify(&add(total)).is_zero().then(|| simplify(&add(out)))
}

trait PlainAbs {
    fn map_abs(&self) -> Expr;
}

impl PlainAbs for Expr {
    /// |b| con b una letra: se toma positiva.
    fn map_abs(&self) -> Expr {
        match self {
            Expr::Fun(n, a) if n == "abs" && !is_const(&a[0]) => a[0].clone(),
            o => o.map(|u| u.map_abs()),
        }
    }
}

/// R(x)·sen(ωx) con R racional: por fracciones simples.
fn split_trig(f: &Expr, x: &Expr, b: &Expr) -> Option<Expr> {
    let Expr::Sym(xn) = x else { return None };
    let Expr::Mul(fs) = f else { return None };
    let (waves, r): (Vec<Expr>, Vec<Expr>) = fs.iter().cloned().partition(|u| u.is_fun("sin") || u.is_fun("cos"));
    if waves.len() != 1 {
        return None;
    }
    let Expr::Add(ts) = crate::poly::partfrac(&mul(r), xn)? else { return None };
    let mut out = Vec::new();
    for t in ts {
        let v = definite_inner(&simplify(&mul(vec![t, waves[0].clone()])), x, &Expr::int(0), b).ok()?;
        if v.is_infinite() || v.contains_und() {
            return None;
        }
        out.push(v);
    }
    Some(simplify(&add(out)))
}

/// Desarrollo en serie de `u` en potencias de x: (coeficiente en j, exponente en j, primer j).
fn power_series(u: &Expr, x: &Expr, j: &Expr) -> Option<(Expr, Expr, i64)> {
    let sign = |g: &Expr| -> Option<Expr> { if g.is_one() { Some(Expr::int(-1)) } else if *g == Expr::int(-1) { Some(Expr::int(1)) } else { None } };
    match u {
        Expr::Fun(n, a) if n == "log" && a.len() == 1 => {
            // ln|1 − x| en (0, 1) es ln(1 − x)
            let (d, g, q) = match &a[0] {
                Expr::Fun(n, w) if n == "abs" => {
                    let (d, g, q) = binomial(&w[0], x)?;
                    if d == Expr::int(-1) { (neg(d), neg(g), q) } else { (d, g, q) }
                }
                u => binomial(u, x)?,
            };
            let s = d.is_one().then(|| sign(&g)).flatten()?;
            Some((neg(div(pow(s, j.clone()), j.clone())), mul(vec![q, j.clone()]), 1))
        }
        Expr::Pow(b, e) => {
            let (d, g, q) = binomial(b, x)?;
            // −1/(x − 1) = 1/(1 − x)
            let (g, flip) = if d == Expr::int(-1) { (neg(g), true) } else { (g, false) };
            if !flip && !d.is_one() {
                return None;
            }
            let s = sign(&g)?;
            let c = match e.as_i64()? {
                -1 => Expr::int(if flip { -1 } else { 1 }),
                -2 => add(vec![j.clone(), Expr::int(1)]),
                _ => return None,
            };
            Some((mul(vec![c, pow(s, j.clone())]), mul(vec![q, j.clone()]), 0))
        }
        Expr::Fun(n, a) if (n == "atan" || n == "atanh") && a.len() == 1 => {
            let (c, q) = monomial(&a[0], x)?;
            if !c.is_one() {
                return None;
            }
            let odd = add(vec![mul(vec![Expr::int(2), j.clone()]), Expr::int(1)]);
            Some((div(pow(Expr::int(if n == "atan" { -1 } else { 1 }), j.clone()), odd.clone()), mul(vec![q, odd]), 0))
        }
        Expr::Fun(n, a) if n == "dilog" && a.len() == 1 => {
            let (c, q) = monomial(&a[0], x)?;
            Some((div(pow(neg(sign(&c)?), j.clone()), pow(j.clone(), Expr::int(2))), mul(vec![q, j.clone()]), 1))
        }
        _ => None,
    }
}

/// ∫₀¹ x^p·lnᵐx·g(x) dx con g desarrollada en serie: ∫₀¹ x^(P−1)·lnᵐx = (−1)ᵐ·m!/P^(m+1).
fn termwise(f: &Expr, x: &Expr) -> Option<Expr> {
    let one = |t: &Expr| -> Option<Expr> {
        let p = parts(t, x);
        let [u] = p.rest.as_slice() else { return None };
        if p.m > 6 || !p.p.is_num() {
            return None;
        }
        let j = Expr::sym("§j");
        let (c, e, start) = power_series(u, x, &j)?;
        let big = simplify(&expand(&add(vec![e, p.p.clone(), Expr::int(1)])));
        let fact: i64 = (1..=p.m as i64).product();
        let term = simplify(&mul(vec![c, Expr::int(if p.m.is_multiple_of(2) { fact } else { -fact }), pow(big, Expr::int(-(p.m as i64) - 1))]));
        let v = sum(&term, "§j", &Expr::int(start), &Expr::inf())?;
        if v.is_infinite() || v.contains_und() || !v.free_of(&j) {
            return None;
        }
        Some(mul(vec![p.c, v]))
    };
    one(f).or_else(|| match f {
        Expr::Add(ts) => Some(add(ts.iter().map(one).collect::<Option<Vec<_>>>()?)),
        _ => None,
    })
    .map(|v| simplify(&expand(&v)))
}

/// Integrales entre 0 y π, 2π o π/2 con funciones de Bessel, elípticas y 1/(a + b·cos x).
fn angular(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    let pi = Expr::pi();
    let half_pi = mul(vec![Expr::frac(1, 2), pi.clone()]);
    // Cuántas medias vueltas (0..π cuenta 1).
    let turns = if a.is_zero() && *b == pi {
        1
    } else if (a.is_zero() && *b == mul(vec![Expr::int(2), pi.clone()])) || (*a == neg(pi.clone()) && *b == pi) {
        2
    } else if a.is_zero() && *b == half_pi {
        0
    } else {
        return None;
    };
    let p = parts(f, x);
    let wave = |u: &Expr| -> Option<(String, Expr)> {
        let mut c = vec![];
        let mut w = None;
        let fs = match u {
            Expr::Mul(v) => v.clone(),
            o => vec![o.clone()],
        };
        for t in fs {
            match &t {
                _ if t.free_of(x) => c.push(t),
                Expr::Fun(n, a) if (n == "sin" || n == "cos") && a[0] == *x && w.is_none() => w = Some(n.clone()),
                _ => return None,
            }
        }
        Some((w?, mul(c)))
    };
    if turns == 0 {
        if p.m > 0 {
            return None;
        }
        // Tabla de x/sen x, x/tan x y (x/sen x)²
        let (s, t) = (func("sin", vec![x.clone()]), func("tan", vec![x.clone()]));
        if p.p.is_one() && p.rest == [recip(s.clone())] {
            return Some(mul(vec![p.c, Expr::int(2), Expr::sym("catalan")]));
        }
        let cot = [func("cos", vec![x.clone()]), recip(s.clone())];
        if p.p.is_one() && (p.rest == [recip(t)] || p.rest.len() == 2 && cot.iter().all(|u| p.rest.contains(u))) {
            return Some(mul(vec![p.c, half_pi, ln(Expr::int(2))]));
        }
        if p.p == Expr::int(2) && p.rest == [pow(s, Expr::int(-2))] {
            return Some(mul(vec![p.c, pi, ln(Expr::int(2))]));
        }
        if !p.p.is_zero() {
            return None;
        }
        // senᵖx·cos^q x
        let mut e = [Expr::int(0), Expr::int(0)];
        let mut only = true;
        for u in &p.rest {
            let (g, k) = match u {
                Expr::Pow(g, k) if k.free_of(x) => ((**g).clone(), (**k).clone()),
                g => (g.clone(), Expr::int(1)),
            };
            match &g {
                Expr::Fun(n, a) if a[0] == *x && n == "sin" => e[0] = add(vec![e[0].clone(), k]),
                Expr::Fun(n, a) if a[0] == *x && n == "cos" => e[1] = add(vec![e[1].clone(), k]),
                Expr::Fun(n, a) if a[0] == *x && n == "tan" => {
                    e[0] = add(vec![e[0].clone(), k.clone()]);
                    e[1] = sub(e[1].clone(), k);
                }
                _ => only = false,
            }
        }
        if only {
            let [u, v] = e.map(|k| simplify(&mul(vec![Expr::frac(1, 2), add(vec![k, Expr::int(1)])])));
            if not_positive(&u) || not_positive(&v) {
                return None;
            }
            return Some(simplify(&mul(vec![p.c, Expr::frac(1, 2), beta(u, v)])));
        }
        // (1 − k²·sen²x)^(±1/2)
        let [Expr::Pow(g, k)] = p.rest.as_slice() else { return None };
        let kind = if **k == Expr::frac(1, 2) { "elliptic_e" } else if **k == Expr::frac(-1, 2) { "elliptic_k" } else { return None };
        let (sx, cx) = (Expr::sym("§s"), pow(func("cos", vec![x.clone()]), Expr::int(2)));
        let g = simplify(&g.replace(&pow(func("sin", vec![x.clone()]), Expr::int(2)), &sx).replace(&cx, &sx));
        let cs = coeffs(&g, &sx).filter(|c| c.len() == 2 && c.iter().all(|c| c.free_of(x)))?;
        // d·(1 − m·s) con m < 1; si m < 0 se cambia x por π/2 − x.
        let (mut d, mut m) = (cs[0].clone(), simplify(&neg(div(cs[1].clone(), cs[0].clone()))));
        if m.is_negative_term() || numeric::approx(&m).is_some_and(|v| v < 0.0) {
            d = simplify(&add(vec![cs[0].clone(), cs[1].clone()]));
            m = simplify(&div(cs[1].clone(), d.clone()));
        }
        if numeric::approx(&m).is_some_and(|v| v >= 1.0) || not_positive(&d) {
            return None;
        }
        return Some(simplify(&mul(vec![p.c, pow(d, (**k).clone()), Expr::fun(kind, vec![simplify(&sqrt(m)).map_abs()])])));
    }
    if !p.p.is_zero() || p.m > 0 {
        return None;
    }
    let k = Expr::int(turns);
    let n_of = |u: &Expr| -> Option<i64> {
        let Expr::Fun(n, a) = u else { return None };
        let (c, q) = monomial(&a[0], x)?;
        (n == "cos" && q.is_one()).then(|| c.as_i64()).flatten().map(i64::abs)
    };
    match p.rest.as_slice() {
        // e^(z·cos x)·cos(nx) → π·Iₙ(z)
        [Expr::Pow(e, g), more @ ..] | [more @ .., Expr::Pow(e, g)] if e.is_sym("e") && more.len() <= 1 => {
            let (w, z) = wave(g)?;
            let n = match more { [] => 0, [u] => n_of(u)?, _ => return None };
            if w != "cos" && (turns != 2 || n != 0) {
                return None;
            }
            Some(mul(vec![p.c, k, pi, func("bessel_i", vec![Expr::int(n), z])]))
        }
        // cos(z·sen x) y cos(z·cos x) → π·J₀(z); cos(n·x − z·sen x) → π·Jₙ(z)
        [Expr::Fun(c, g)] if c == "cos" => {
            let g = expand(&g[0]);
            let (n, z) = match &g {
                Expr::Add(v) if v.len() == 2 => {
                    let i = v.iter().position(|t| wave(t).is_some())?;
                    let (w, z) = wave(&v[i])?;
                    let (n, q) = monomial(&v[1 - i], x)?;
                    if w != "sin" || !q.is_one() {
                        return None;
                    }
                    let n = n.as_i64()?;
                    if n >= 0 { (n, neg(z)) } else { (-n, z) }
                }
                g => (0, wave(g)?.1),
            };
            let z = simplify(&z);
            let z = if n == 0 && z.is_negative_term() { neg(z) } else { z };
            Some(mul(vec![p.c, k, pi, func("bessel_j", vec![Expr::int(n), z])]))
        }
        // 1/(a + b·cos x)ⁿ, a > |b|, n = 1 o 2
        [Expr::Pow(g, n)] => {
            let n = n.as_i64().filter(|n| (-2..=-1).contains(n))?;
            let Expr::Add(v) = &**g else { return None };
            let (d, r): (Vec<Expr>, Vec<Expr>) = v.iter().cloned().partition(|t| t.free_of(x));
            let (w, z) = wave(&add(r))?;
            if w == "sin" && turns != 2 {
                return None;
            }
            let d = add(d);
            if let (Some(p), Some(q)) = (numeric::approx(&d), numeric::approx(&z)) {
                if p <= q.abs() {
                    return None;
                }
            }
            let disc = simplify(&sub(pow(d.clone(), Expr::int(2)), pow(z, Expr::int(2))));
            let v = if n == -1 { pow(disc, Expr::frac(-1, 2)) } else { mul(vec![d, pow(disc, Expr::frac(-3, 2))]) };
            Some(simplify(&mul(vec![p.c, k, pi, v])))
        }
        _ => None,
    }
}

/// Simetrías del intervalo: x ↔ a + b − x.
fn symmetric(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    let (va, vb) = (numeric::approx(a)?, numeric::approx(b)?);
    let Expr::Sym(xn) = x else { return None };
    if !va.is_finite() || !vb.is_finite() || va >= vb {
        return None;
    }
    let at = |g: &Expr, t: f64| numeric::eval_at(g, xn, t).filter(|v| v.is_finite());
    let ts: Vec<f64> = [0.071, 0.133, 0.227, 0.311, 0.389, 0.443].iter().map(|t| va + t * (vb - va)).collect();
    let pairs: Vec<(f64, f64)> = ts.iter().map(|t| Some((at(f, *t)?, at(f, va + vb - t)?))).collect::<Option<_>>()?;
    let close = |p: f64, q: f64| (p - q).abs() < 1e-11 * (1.0 + p.abs().max(q.abs()));
    let s0 = pairs[0].0 + pairs[0].1;
    if pairs.iter().all(|(p, q)| close(p + q, s0)) {
        // f(x) + f(a + b − x) constante: el doble del valor en el centro.
        let mid = simplify(&mul(vec![Expr::frac(1, 2), add(vec![a.clone(), b.clone()])]));
        let c = simplify(&subst(f, x, &mid));
        if s0.abs() < 1e-11 {
            return Some(Expr::int(0));
        }
        let v = numeric::approx(&c)?;
        return close(2.0 * v, s0).then(|| simplify(&mul(vec![sub(b.clone(), a.clone()), c])));
    }
    // x·φ(x) con φ simétrica: (a + b)/2·∫φ
    let phi = simplify(&div(f.clone(), x.clone()));
    if phi.size() < f.size() {
        let even = ts.iter().all(|t| matches!((at(&phi, *t), at(&phi, va + vb - t)), (Some(p), Some(q)) if close(p, q)));
        if even {
            let v = definite_inner(&phi, x, a, b).ok().or_else(|| crate::definidas::known(&phi, x, a, b)).or_else(|| clever(&phi, x, a, b))?;
            if !v.is_infinite() && !v.contains_und() {
                return Some(simplify(&mul(vec![Expr::frac(1, 2), add(vec![a.clone(), b.clone()]), v])));
            }
        }
    }
    None
}

/// Con un factor 1/(1 + x²): x = tan t, y se mira la simetría.
fn tangent_change(f: &Expr, x: &Expr, half_line: bool) -> Option<Expr> {
    let q = add(vec![Expr::int(1), pow(x.clone(), Expr::int(2))]);
    let g = simplify(&mul(vec![f.clone(), q]));
    if g.size() >= f.size() {
        return None;
    }
    let g = simplify(&subst(&g, x, &func("tan", vec![x.clone()])));
    symmetric(&g, x, &Expr::int(0), &mul(vec![Expr::frac(1, if half_line { 2 } else { 4 }), Expr::pi()]))
}

/// Parte entera, máximo, mínimo, signo y resto: se parte el intervalo donde cambian.
fn piecewise(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    const NAMES: [&str; 7] = ["floor", "ceil", "round", "max", "min", "sign", "mod"];
    fn find(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        for o in e.operands() {
            find(o, x, out);
        }
        if matches!(e, Expr::Fun(n, _) if NAMES.contains(&n.as_str())) && !e.free_of(x) && !out.contains(e) {
            out.push(e.clone());
        }
    }
    let mut pieces = Vec::new();
    find(f, x, &mut pieces);
    if pieces.is_empty() {
        return None;
    }
    let Expr::Sym(xn) = x else { return None };
    let (va, vb) = (numeric::approx(a)?, numeric::approx(b)?);
    if !va.is_finite() || !vb.is_finite() || va >= vb {
        return None;
    }
    let grid: Vec<f64> = (0..=400).map(|k| va + (vb - va) * k as f64 / 400.0).collect();
    let mut cuts: Vec<(f64, Expr)> = Vec::new();
    let mut solve = |g: &Expr| -> Option<()> {
        let s = crate::solve::solve_one(g, xn).ok()?;
        for v in s.values {
            if let Some(t) = numeric::approx(&v) {
                if t > va + 1e-10 && t < vb - 1e-10 {
                    if v.is_num() && v.as_num().is_some_and(|n| n.is_float()) {
                        return None;
                    }
                    cuts.push((t, v));
                }
            }
        }
        Some(())
    };
    for p in &pieces {
        let Expr::Fun(n, u) = p else { continue };
        match n.as_str() {
            "floor" | "ceil" | "round" | "mod" => {
                let g = if n == "mod" { div(u[0].clone(), u[1].clone()) } else { u[0].clone() };
                let vals: Vec<f64> = grid.iter().filter_map(|t| numeric::eval_at(&g, xn, *t)).filter(|v| v.is_finite()).collect();
                let (lo, hi) = vals.iter().fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
                if vals.len() + 2 < grid.len() || hi - lo > 60.0 {
                    return None;
                }
                for k in lo.floor() as i64..=hi.ceil() as i64 {
                    let level = if n == "round" { add(vec![Expr::int(k), Expr::frac(1, 2)]) } else { Expr::int(k) };
                    solve(&sub(g.clone(), level))?;
                }
            }
            "sign" => solve(&u[0])?,
            _ => {
                for i in 0..u.len() {
                    for j in 0..i {
                        solve(&sub(u[i].clone(), u[j].clone()))?;
                    }
                }
            }
        }
    }
    cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
    cuts.dedup_by(|p, q| (p.0 - q.0).abs() < 1e-9);
    let mut ends = vec![(va, a.clone())];
    ends.extend(cuts);
    ends.push((vb, b.clone()));
    let mut out = Vec::new();
    for w in ends.windows(2) {
        let mid = 0.5 * (w[0].0 + w[1].0);
        let mut g = f.clone();
        for p in &pieces {
            let Expr::Fun(n, u) = p else { continue };
            let v = numeric::eval_at(p, xn, mid)?;
            let r = match n.as_str() {
                "max" | "min" => u.iter().min_by(|s, t| {
                    let d = |e: &Expr| numeric::eval_at(e, xn, mid).map_or(f64::MAX, |w| (w - v).abs());
                    d(s).total_cmp(&d(t))
                })?.clone(),
                "mod" => {
                    let k = (numeric::eval_at(&u[0], xn, mid)? / numeric::eval_at(&u[1], xn, mid)?).floor();
                    sub(u[0].clone(), mul(vec![Expr::int(k.to_i64()?), u[1].clone()]))
                }
                _ => Expr::int(v.to_i64()?),
            };
            g = g.replace(p, &r);
        }
        let g = simplify(&g);
        out.push(definite_inner(&g, x, &w[0].1, &w[1].1).ok()?);
    }
    Some(simplify(&add(out)))
}
