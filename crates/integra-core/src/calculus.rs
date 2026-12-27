//! Derivadas, primitivas, integrales definidas, límites, series de Taylor y sumas.

use num_rational::BigRational;
use num_traits::ToPrimitive;

use crate::expr::Expr;
use crate::num::Num;
use crate::numeric;
use crate::poly::{coeffs, expand, partial_fractions, ratsimp, together, Poly};
use crate::simplify::{add, cos, div, exp, func, ln, mul, neg, num_den, pow, recip, simplify, sin, sqrt, sub, subst};

// ---------------------------------------------------------------------------
// Derivadas
// ---------------------------------------------------------------------------

pub fn diff(e: &Expr, x: &Expr) -> Expr {
    if e == x {
        return Expr::int(1);
    }
    if e.free_of(x) {
        return Expr::int(0);
    }
    match e {
        Expr::Add(t) => add(t.iter().map(|u| diff(u, x)).collect()),
        Expr::Mul(f) => {
            let mut terms = Vec::new();
            for i in 0..f.len() {
                if f[i].free_of(x) {
                    continue;
                }
                let mut g = f.clone();
                g[i] = diff(&f[i], x);
                terms.push(mul(g));
            }
            add(terms)
        }
        Expr::Pow(b, n) => {
            let (b, n) = (&**b, &**n);
            if n.free_of(x) {
                mul(vec![n.clone(), pow(b.clone(), sub(n.clone(), Expr::int(1))), diff(b, x)])
            } else if b.free_of(x) {
                mul(vec![e.clone(), ln(b.clone()), diff(n, x)])
            } else {
                mul(vec![e.clone(), add(vec![mul(vec![diff(n, x), ln(b.clone())]), mul(vec![n.clone(), diff(b, x), recip(b.clone())])])])
            }
        }
        // sn(u, k), F(φ, k)…: la variable es el primer argumento.
        Expr::Fun(name, a) if a.len() == 2 && (name.starts_with("jacobi_") || matches!(name.as_str(), "elliptic_f" | "elliptic_ei")) => {
            match crate::especiales::derivative(name, a) {
                Some(d) if a[1].free_of(x) => mul(vec![d, diff(&a[0], x)]),
                _ => noun_diff(e, x),
            }
        }
        Expr::Fun(name, a) if a.last().is_some_and(|u| a[..a.len() - 1].iter().all(|p| p.free_of(x)) && crate::especiales::derivative(name, a).is_some() && !u.free_of(x)) => {
            let u = &a[a.len() - 1];
            mul(vec![crate::especiales::derivative(name, a).expect("comprobado"), diff(u, x)])
        }
        Expr::Fun(name, a) if a.len() == 1 => {
            let u = a[0].clone();
            let du = diff(&u, x);
            let outer = match name.as_str() {
                "sin" => cos(u),
                "cos" => neg(sin(u)),
                "tan" => pow(func("sec", vec![u]), Expr::int(2)),
                "cot" => neg(pow(func("csc", vec![u]), Expr::int(2))),
                "sec" => mul(vec![func("sec", vec![u.clone()]), func("tan", vec![u])]),
                "csc" => neg(mul(vec![func("csc", vec![u.clone()]), func("cot", vec![u])])),
                "asin" => recip(sqrt(sub(Expr::int(1), pow(u, Expr::int(2))))),
                "acos" => neg(recip(sqrt(sub(Expr::int(1), pow(u, Expr::int(2)))))),
                "atan" => recip(add(vec![Expr::int(1), pow(u, Expr::int(2))])),
                "sinh" => func("cosh", vec![u]),
                "cosh" => func("sinh", vec![u]),
                "tanh" => sub(Expr::int(1), pow(func("tanh", vec![u]), Expr::int(2))),
                "asinh" => recip(sqrt(add(vec![pow(u, Expr::int(2)), Expr::int(1)]))),
                "acosh" => recip(sqrt(sub(pow(u, Expr::int(2)), Expr::int(1)))),
                "atanh" => recip(sub(Expr::int(1), pow(u, Expr::int(2)))),
                "log" => recip(u),
                "abs" => div(u.clone(), func("abs", vec![u])),
                "erf" => mul(vec![Expr::int(2), recip(sqrt(Expr::pi())), exp(neg(pow(u, Expr::int(2))))]),
                "erfc" => neg(mul(vec![Expr::int(2), recip(sqrt(Expr::pi())), exp(neg(pow(u, Expr::int(2))))])),
                "erfi" => mul(vec![Expr::int(2), recip(sqrt(Expr::pi())), exp(pow(u, Expr::int(2)))]),
                "Si" => div(sin(u.clone()), u),
                "Ci" => div(cos(u.clone()), u),
                "Ei" => div(exp(u.clone()), u),
                "li" => recip(ln(u)),
                "fresnel_s" => sin(mul(vec![Expr::frac(1, 2), Expr::pi(), pow(u, Expr::int(2))])),
                "fresnel_c" => cos(mul(vec![Expr::frac(1, 2), Expr::pi(), pow(u, Expr::int(2))])),
                "lambertw" => {
                    // W' = 1/(e^W·(1 + W)) = 1/(u + e^W): así no queda 0/0 en u = 0 (serie de Taylor).
                    let w = func("lambertw", vec![u.clone()]);
                    recip(add(vec![u, exp(w)]))
                }
                "dilog" => neg(div(ln(sub(Expr::int(1), u.clone())), u)),
                "normal_cdf" => func("normal_pdf", vec![u]),
                "normal_pdf" => neg(mul(vec![u.clone(), func("normal_pdf", vec![u])])),
                "elliptic_k" => div(sub(func("elliptic_e", vec![u.clone()]), mul(vec![sub(Expr::int(1), pow(u.clone(), Expr::int(2))), func("elliptic_k", vec![u.clone()])])), mul(vec![u.clone(), sub(Expr::int(1), pow(u, Expr::int(2)))])),
                "elliptic_e" => div(sub(func("elliptic_e", vec![u.clone()]), func("elliptic_k", vec![u.clone()])), u),
                "gamma" => mul(vec![func("gamma", vec![u.clone()]), func("digamma", vec![u])]),
                _ => return noun_diff(e, x),
            };
            mul(vec![outer, du])
        }
        Expr::Fun(name, a) if name == "bessel_j" && a.len() == 2 && a[0].free_of(x) => {
            let nu = a[0].clone();
            let u = a[1].clone();
            let du = diff(&u, x);
            let outer = if nu.is_zero() {
                neg(func("bessel_j", vec![Expr::int(1), u]))
            } else {
                mul(vec![
                    Expr::frac(1, 2),
                    sub(func("bessel_j", vec![sub(nu.clone(), Expr::int(1)), u.clone()]), func("bessel_j", vec![add(vec![nu, Expr::int(1)]), u])),
                ])
            };
            mul(vec![outer, du])
        }
        Expr::Fun(name, a) if name == "integrate" && a.len() == 2 && &a[1] == x => a[0].clone(),
        // Integral definida que no se ha calculado: regla de Leibniz (con el teorema
        // fundamental como caso particular: d/dx ∫ₐˣ f(t) dt = f(x)).
        Expr::Fun(name, a) if name == "integrate" && a.len() == 4 => {
            let (g, t, lo, hi) = (&a[0], &a[1], &a[2], &a[3]);
            let mut terms = Vec::new();
            if !hi.free_of(x) {
                terms.push(mul(vec![subst(g, t, hi), diff(hi, x)]));
            }
            if !lo.free_of(x) {
                terms.push(neg(mul(vec![subst(g, t, lo), diff(lo, x)])));
            }
            if t != x {
                let inside = diff(g, x);
                if !inside.is_zero() {
                    terms.push(Expr::fun("integrate", vec![inside, t.clone(), lo.clone(), hi.clone()]));
                }
            }
            add(terms)
        }
        // Constante a trozos: derivada nula (salvo en los saltos).
        Expr::Fun(name, _) if name == "charfun2" => Expr::int(0),
        Expr::Rel(r, a, b) => Expr::Rel(*r, Box::new(diff(a, x)), Box::new(diff(b, x))),
        Expr::List(_) | Expr::Matrix(_) => e.map(|u| diff(u, x)),
        _ => noun_diff(e, x),
    }
}

/// La derivada que se queda indicada: d/dx de diff(f, x, k) es diff(f, x, k + 1).
fn noun_diff(e: &Expr, x: &Expr) -> Expr {
    if let Expr::Fun(n, a) = e {
        if n == "diff" && a.len() >= 2 && a[1] == *x {
            if let Some(k) = a.get(2).map_or(Some(1), |k| k.as_i64()) {
                return Expr::fun("diff", vec![a[0].clone(), x.clone(), Expr::int(k + 1)]);
            }
        }
    }
    Expr::fun("diff", vec![e.clone(), x.clone(), Expr::int(1)])
}

pub fn diff_n(e: &Expr, x: &Expr, n: usize) -> Expr {
    let mut r = e.clone();
    for _ in 0..n {
        r = diff(&r, x);
    }
    r
}

// ---------------------------------------------------------------------------
// Primitivas
// ---------------------------------------------------------------------------

/// Primitiva de `f` respecto de `x`, o `None` si no se encuentra.
pub fn integrate(f: &Expr, x: &Expr) -> Option<Expr> {
    integ(f, x, 0).or_else(|| crate::primitivas::last_resort(f, x)).map(|r| simplify(&r))
}

/// Integrales impropias y definidas célebres sin primitiva elemental (o más directas):
/// - Dirichlet: ∫₀^∞ sen(cx)/x = π/2·sgn(c), ∫₋∞^∞ = π·sgn(c)
/// - Fejér: ∫₀^∞ sen²(cx)/x² = π|c|/2, ∫₋∞^∞ = π|c|
/// - Gamma: ∫₀^∞ x^p e^(−a x) dx = Γ(p+1) / a^(p+1)
/// - Gaussiana general: ∫₀^∞ x^p e^(−a x²) dx = Γ((p+1)/2) / (2 a^((p+1)/2))
/// - Frullani: ∫₀^∞ (e^(−a x) − e^(−b x))/x dx = ln(b/a)
/// - Euler / Mellin: ∫₀^∞ x^p / (1 + c·x^q) dx = π / (q·c^((p+1)/q)·sin(π(p+1)/q))
/// - Beta: ∫₀^1 x^p (1 − x)^q dx = B(p+1, q+1)
fn known_improper(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    let zero_to_inf = a.is_zero() && b.is_sym("inf");
    let all_real = a.is_sym("minf") && b.is_sym("inf");
    let minf_to_zero = a.is_sym("minf") && b.is_zero();
    let zero_to_one = a.is_zero() && b.is_one();
    let zero_to_half_pi = a.is_zero() && *b == div(Expr::pi(), Expr::int(2));
    let zero_to_pi = a.is_zero() && *b == Expr::pi();

    // Bose-Einstein / Stefan-Boltzmann y Fermi-Dirac: ∫₀^∞ c · x^p / (e^(k·x) ∓ 1) dx
    if zero_to_inf {
        let (num, den) = num_den(&together(f));
        if let Expr::Add(dt) = &den {
            if dt.len() == 2 {
                let is_bose = dt.contains(&Expr::int(-1));
                let is_fermi = dt.contains(&Expr::int(1));
                if is_bose || is_fermi {
                    let other = dt.iter().find(|t| **t != Expr::int(-1) && **t != Expr::int(1));
                    if let Some(Expr::Pow(eb, ex)) = other {
                        if eb.is_sym("e") {
                            if let Some((k, k0)) = linear(ex, x) {
                                if k0.is_zero() && numeric::approx(&k).is_some_and(|v| v > 0.0) {
                                    // Extrae num = c · x^p con p entero ≥ 1
                                    let fs: Vec<Expr> = match &num {
                                        Expr::Mul(v) => v.clone(),
                                        o => vec![o.clone()],
                                    };
                                    let (mut cs, mut p_int, mut ok) = (Vec::new(), 0i64, true);
                                    for u in fs {
                                        if u.free_of(x) {
                                            cs.push(u);
                                        } else if u == *x {
                                            p_int += 1;
                                        } else if let Expr::Pow(bb, ee) = u {
                                            if *bb == *x {
                                                if let Some(ei) = ee.as_i64() { p_int += ei; } else { ok = false; }
                                            } else { ok = false; }
                                        } else { ok = false; }
                                    }
                                    if ok && (1..=7).contains(&p_int) {
                                        let g = func("factorial", vec![Expr::int(p_int)]);
                                        let z = func("zeta", vec![Expr::int(p_int + 1)]);
                                        let base = div(mul(vec![mul(cs), g, z]), pow(k, Expr::int(p_int + 1)));
                                        if is_bose {
                                            return Some(simplify(&base));
                                        }
                                        let fd_fac = sub(Expr::int(1), pow(Expr::int(2), Expr::int(-p_int)));
                                        return Some(simplify(&mul(vec![fd_fac, base])));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Integrales logarítmicas célebres: Euler log(sin), Basel log(x)/(1∓x), Serret log(1+x)/(1+x²), ∫₀^∞ log(x)/(1+x²) = 0
    if zero_to_half_pi && (*f == ln(sin(x.clone())) || *f == ln(cos(x.clone()))) {
        return Some(simplify(&mul(vec![Expr::frac(-1, 2), Expr::pi(), ln(Expr::int(2))])));
    }
    if zero_to_pi && *f == ln(sin(x.clone())) {
        return Some(simplify(&neg(mul(vec![Expr::pi(), ln(Expr::int(2))]))));
    }
    if zero_to_one {
        let one_m_x = sub(Expr::int(1), x.clone());
        let one_p_x = add(vec![Expr::int(1), x.clone()]);
        let one_p_x2 = add(vec![Expr::int(1), pow(x.clone(), Expr::int(2))]);
        let lx = ln(x.clone());
        if *f == div(lx.clone(), one_m_x.clone()) || *f == div(ln(one_m_x.clone()), x.clone()) {
            return Some(simplify(&neg(div(pow(Expr::pi(), Expr::int(2)), Expr::int(6)))));
        }
        if *f == div(lx.clone(), one_p_x.clone()) {
            return Some(simplify(&neg(div(pow(Expr::pi(), Expr::int(2)), Expr::int(12)))));
        }
        if *f == div(ln(one_p_x.clone()), x.clone()) {
            return Some(simplify(&div(pow(Expr::pi(), Expr::int(2)), Expr::int(12))));
        }
        if *f == div(ln(one_p_x), one_p_x2) {
            // Integral de Serret: ∫₀¹ ln(1+x)/(1+x²) dx = (π/8)·ln(2)
            return Some(simplify(&mul(vec![Expr::frac(1, 8), Expr::pi(), ln(Expr::int(2))])));
        }
    }
    if zero_to_inf && *f == div(ln(x.clone()), add(vec![Expr::int(1), pow(x.clone(), Expr::int(2))])) {
        return Some(Expr::int(0));
    }

    // Fórmulas de Wallis: ∫₀^(π/2) c · sin(x)^m · cos(x)^n dx = c/2 · B((m+1)/2, (n+1)/2)
    if zero_to_half_pi {
        let fs: Vec<Expr> = match f {
            Expr::Mul(v) => v.clone(),
            other => vec![other.clone()],
        };
        let (mut m, mut n, mut cs, mut ok) = (0i64, 0i64, Vec::new(), true);
        for u in &fs {
            if u.free_of(x) {
                cs.push(u.clone());
            } else if *u == sin(x.clone()) {
                m += 1;
            } else if *u == cos(x.clone()) {
                n += 1;
            } else if let Expr::Pow(b, e) = u {
                if let Some(k) = e.as_i64().filter(|&k| (1..=30).contains(&k)) {
                    if **b == sin(x.clone()) {
                        m += k;
                    } else if **b == cos(x.clone()) {
                        n += k;
                    } else {
                        ok = false;
                    }
                } else {
                    ok = false;
                }
            } else {
                ok = false;
            }
        }
        if ok && (m + n >= 2) {
            let bval = func("beta", vec![Expr::frac(m + 1, 2), Expr::frac(n + 1, 2)]);
            return Some(simplify(&mul(vec![mul(cs), Expr::frac(1, 2), bval])));
        }
    }

    // Frullani: ∫₀^∞ (e^(−a x) − e^(−b x)) / x dx = ln(b/a)
    if zero_to_inf {
        let (num, den) = num_den(&together(f));
        if den == *x {
            let ex = expand(&num);
            if let Expr::Add(ts) = ex {
                if ts.len() == 2 {
                    let parse_exp = |t: &Expr| -> Option<(f64, Expr)> {
                        let (sgn, base) = match t {
                            Expr::Mul(fs) if fs.len() == 2 && fs[0].as_i64() == Some(-1) => (-1.0, &fs[1]),
                            other => (1.0, other),
                        };
                        let Expr::Pow(eb, earg) = base else { return None };
                        if !eb.is_sym("e") {
                            return None;
                        }
                        let (c, c0) = linear(earg, x)?;
                        if !c0.is_zero() {
                            return None;
                        }
                        let cv = numeric::approx(&c)?;
                        if cv >= 0.0 {
                            return None;
                        }
                        Some((sgn, neg(c)))
                    };
                    if let (Some((s1, a1)), Some((s2, a2))) = (parse_exp(&ts[0]), parse_exp(&ts[1])) {
                        if s1 * s2 < 0.0 {
                            let (pos_a, neg_a) = if s1 > 0.0 { (a1, a2) } else { (a2, a1) };
                            return Some(simplify(&ln(div(neg_a, pos_a))));
                        }
                    }
                }
            }
        }
    }

    // Beta: ∫₀¹ x^p (1 − x)^q dx = B(p + 1, q + 1)
    if zero_to_one {
        let fs: Vec<Expr> = match f {
            Expr::Mul(v) => v.clone(),
            other => vec![other.clone()],
        };
        let (mut p_exp, mut q_exp, mut consts) = (Expr::int(0), Expr::int(0), Vec::new());
        let mut ok = true;
        let one_minus_x = sub(Expr::int(1), x.clone());
        for u in &fs {
            if u == x {
                p_exp = add(vec![p_exp, Expr::int(1)]);
            } else if *u == one_minus_x {
                q_exp = add(vec![q_exp, Expr::int(1)]);
            } else if let Expr::Pow(base, ex) = u {
                if **base == *x && ex.free_of(x) {
                    p_exp = add(vec![p_exp, (**ex).clone()]);
                } else if **base == one_minus_x && ex.free_of(x) {
                    q_exp = add(vec![q_exp, (**ex).clone()]);
                } else if u.free_of(x) {
                    consts.push(u.clone());
                } else {
                    ok = false;
                }
            } else if u.free_of(x) {
                consts.push(u.clone());
            } else {
                ok = false;
            }
        }
        if ok && (!p_exp.is_integer() || !q_exp.is_integer()) {
            if let (Some(pv), Some(qv)) = (numeric::approx(&p_exp), numeric::approx(&q_exp)) {
                if pv > -1.0 && qv > -1.0 {
                    let bval = func("beta", vec![add(vec![p_exp, Expr::int(1)]), add(vec![q_exp, Expr::int(1)])]);
                    return Some(simplify(&mul(vec![mul(consts), bval])));
                }
            }
        }
    }

    // Euler/Mellin: ∫₀^∞ c0 · x^p / (c1 + c2·x^q) dx = c0/c1 · (c1/c2)^((p+1)/q) · π / (q·sin(π(p+1)/q))
    if zero_to_inf {
        let (num, den) = num_den(&together(f));
        if let Expr::Add(dt) = &den {
            if dt.len() == 2 {
                let (c_term, x_term) = if dt[0].free_of(x) && !dt[1].free_of(x) {
                    (&dt[0], &dt[1])
                } else if dt[1].free_of(x) && !dt[0].free_of(x) {
                    (&dt[1], &dt[0])
                } else {
                    (&dt[0], &dt[0])
                };
                if c_term != x_term {
                    let split_pow = |e: &Expr| -> Option<(Expr, Expr)> {
                        if e.free_of(x) {
                            return Some((e.clone(), Expr::int(0)));
                        }
                        if e == x {
                            return Some((Expr::int(1), Expr::int(1)));
                        }
                        let fs: Vec<Expr> = match e {
                            Expr::Mul(v) => v.clone(),
                            other => vec![other.clone()],
                        };
                        let (mut cs, mut exp_sum) = (Vec::new(), Expr::int(0));
                        for u in fs {
                            if u.free_of(x) {
                                cs.push(u);
                            } else if u == *x {
                                exp_sum = add(vec![exp_sum, Expr::int(1)]);
                            } else if let Expr::Pow(b, k) = u {
                                if *b == *x && k.free_of(x) {
                                    exp_sum = add(vec![exp_sum, *k]);
                                } else {
                                    return None;
                                }
                            } else {
                                return None;
                            }
                        }
                        Some((mul(cs), exp_sum))
                    };
                    if let (Some((c0, p)), Some((c2, q))) = (split_pow(&num), split_pow(x_term)) {
                        if let (Some(c1v), Some(c2v), Some(pv), Some(qv)) = (
                            numeric::approx(c_term),
                            numeric::approx(&c2),
                            numeric::approx(&p),
                            numeric::approx(&q),
                        ) {
                            if c1v > 0.0 && c2v > 0.0 && qv > 0.0 && pv + 1.0 > 0.0 && pv + 1.0 < qv {
                                let ratio = div(add(vec![p, Expr::int(1)]), q.clone());
                                let scale = mul(vec![div(c0, c_term.clone()), pow(div(c_term.clone(), c2), ratio.clone())]);
                                let sin_term = sin(mul(vec![Expr::pi(), ratio]));
                                return Some(simplify(&mul(vec![scale, div(Expr::pi(), mul(vec![q, sin_term]))])));
                            }
                        }
                    }
                }
            }
        }
    }

    // Gamma y Gaussiana general: c · x^p · e^(−k·x) o c · x^p · e^(−k·x²) en [0, ∞) o (−∞, ∞)
    if zero_to_inf || all_real {
        let fs: Vec<Expr> = match f {
            Expr::Mul(v) => v.clone(),
            other => vec![other.clone()],
        };
        let (mut p_exp, mut exp_pow, mut consts) = (Expr::int(0), None, Vec::new());
        let mut ok = true;
        for u in &fs {
            if u == x {
                p_exp = add(vec![p_exp, Expr::int(1)]);
            } else if let Expr::Pow(base, ex) = u {
                if base.is_sym("e") && exp_pow.is_none() {
                    exp_pow = Some((**ex).clone());
                } else if **base == *x && ex.free_of(x) {
                    p_exp = add(vec![p_exp, (**ex).clone()]);
                } else if u.free_of(x) {
                    consts.push(u.clone());
                } else {
                    ok = false;
                }
            } else if u.free_of(x) {
                consts.push(u.clone());
            } else {
                ok = false;
            }
        }
        if ok {
            if let Some(ex) = exp_pow {
                if let Some(cs) = coeffs(&ex, x) {
                    // e^(−k·x) en [0, ∞)
                    if zero_to_inf && cs.len() == 2 && cs[0].is_zero() {
                        if let (Some(kv), Some(pv)) = (numeric::approx(&cs[1]), numeric::approx(&p_exp)) {
                            if kv < 0.0 && pv > -1.0 {
                                let k = neg(cs[1].clone());
                                let p1 = add(vec![p_exp, Expr::int(1)]);
                                return Some(simplify(&mul(vec![mul(consts), div(func("gamma", vec![p1.clone()]), pow(k, p1))])));
                            }
                        }
                    }
                    // e^(−k·x²) en [0, ∞) o (−∞, ∞)
                    if cs.len() == 3 && cs[0].is_zero() && cs[1].is_zero() {
                        if let (Some(kv), Some(pv)) = (numeric::approx(&cs[2]), numeric::approx(&p_exp)) {
                            if kv < 0.0 && pv > -1.0 {
                                let k = neg(cs[2].clone());
                                if all_real {
                                    if let Some(pi) = p_exp.as_i64() {
                                        if pi % 2 != 0 {
                                            return Some(Expr::int(0));
                                        }
                                        let half_p1 = div(add(vec![p_exp, Expr::int(1)]), Expr::int(2));
                                        return Some(simplify(&mul(vec![mul(consts), div(func("gamma", vec![half_p1.clone()]), pow(k, half_p1))])));
                                    }
                                } else if zero_to_inf {
                                    let half_p1 = div(add(vec![p_exp, Expr::int(1)]), Expr::int(2));
                                    return Some(simplify(&mul(vec![
                                        mul(consts),
                                        div(func("gamma", vec![half_p1.clone()]), mul(vec![Expr::int(2), pow(k, half_p1)])),
                                    ])));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Dirichlet (sin(cx)/x) y Fejér (sin(cx)^2/x^2)
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        _ => return None,
    };
    let mut inv_x_pow = 0i64;
    let mut sine: Option<(Expr, i64)> = None;
    let mut rest = Vec::new();
    for u in fs {
        match &u {
            Expr::Pow(base, e) if **base == *x && e.as_i64().is_some_and(|k| k == -1 || k == -2) => inv_x_pow += -e.as_i64()?,
            Expr::Fun(n, args) if n == "sin" && args.len() == 1 && sine.is_none() => sine = Some((args[0].clone(), 1)),
            Expr::Pow(base, e) if e.as_i64() == Some(2) && sine.is_none() => {
                if let Expr::Fun(n, args) = &**base {
                    if n == "sin" && args.len() == 1 {
                        sine = Some((args[0].clone(), 2));
                        continue;
                    }
                }
                return None;
            }
            _ if u.free_of(x) => rest.push(u.clone()),
            _ => return None,
        }
    }
    let (arg, spow) = sine?;
    let (c, c0) = linear(&arg, x)?;
    if !c0.is_zero() || inv_x_pow != spow {
        return None;
    }
    let cv = numeric::approx(&c)?;
    let half = if zero_to_inf || minf_to_zero {
        1
    } else if all_real {
        2
    } else {
        return None;
    };
    if spow == 1 {
        Some(simplify(&mul(vec![mul(rest), Expr::frac(half * cv.signum() as i64, 2), Expr::pi()])))
    } else {
        let abs_c = if cv >= 0.0 { c } else { neg(c) };
        Some(simplify(&mul(vec![mul(rest), abs_c, Expr::frac(half, 2), Expr::pi()])))
    }
}

/// Coeficientes (a, b) si `u = a·x + b` con a ≠ 0.
pub(crate) fn linear(u: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let c = coeffs(u, x)?;
    if c.len() != 2 || c[1].is_zero() {
        return None;
    }
    Some((c[1].clone(), c[0].clone()))
}

pub(crate) fn integ(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    if depth > 12 {
        return None;
    }
    if f.free_of(x) {
        return Some(mul(vec![f.clone(), x.clone()]));
    }
    if f == x {
        return Some(mul(vec![Expr::frac(1, 2), pow(x.clone(), Expr::int(2))]));
    }
    // Linealidad
    if let Expr::Add(t) = f {
        let mut out = Vec::new();
        for u in t {
            out.push(integ(u, x, depth + 1)?);
        }
        return Some(add(out));
    }
    if let Expr::Mul(fs) = f {
        let (consts, vars): (Vec<Expr>, Vec<Expr>) = fs.iter().cloned().partition(|u| u.free_of(x));
        if !consts.is_empty() {
            let rest = mul(vars);
            return Some(mul(vec![mul(consts), integ(&rest, x, depth + 1)?]));
        }
    }
    if let Some(r) = table(f, x) {
        return Some(r);
    }
    if let Some(r) = special_integrals(f, x) {
        return Some(r);
    }
    if let Some(r) = gaussian(f, x) {
        return Some(r);
    }
    if let Some(r) = gaussian_poly(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = square_substitution(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = rational(f, x) {
        return Some(r);
    }
    if let Some(r) = trig_powers(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = exp_trig(f, x) {
        return Some(r);
    }
    if let Some(r) = by_parts(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = substitution(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = quadratic_radical(f, x) {
        return Some(r);
    }
    if let Some(r) = poly_quadratic_radical(f, x) {
        return Some(r);
    }
    if let Some(r) = power_times_log(f, x) {
        return Some(r);
    }
    if let Some(r) = poly_log_power(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = linear_root_substitution(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = rational_root_substitution(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = radical_substitution(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = even_radical_substitution(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = tangent_substitution(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = log_substitution(f, x, depth) {
        return Some(r);
    }
    let ex = expand(f);
    if ex != *f && matches!(ex, Expr::Add(_)) {
        return integ(&ex, x, depth + 1);
    }
    if let Some(r) = power_reduction(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = exp_substitution(f, x, depth) {
        return Some(r);
    }
    if let Some(r) = weierstrass_trig_substitution(f, x, depth) {
        return Some(r);
    }
    // Reescribe funciones hiperbólicas en exponenciales como último recurso (e^(ax)·sinh(bx), sinh^m·cosh^n…).
    if depth < 6 && contains_fun(f, &["sinh", "cosh", "tanh"]) {
        let rew = simplify(&hyp_to_exp(f));
        if rew != *f {
            if let Some(r) = integ(&rew, x, depth + 3) {
                return Some(r);
            }
        }
    }
    // Reescribe sec/csc/cot en términos de sin/cos cuando están en productos (p. ej. sin(x)*sec(x), cos(x)*sec(x)).
    if depth < 6 && contains_fun(f, &["sec", "csc", "cot", "tan"]) {
        let rew = simplify(&trig_to_sin_cos(f));
        if rew != *f {
            if let Some(r) = integ(&rew, x, depth + 3) {
                return Some(r);
            }
        }
    }
    // Ángulos dobles en una fracción (sen 2x / cos x, sec x · sen 2x): se desarrollan
    // (sen 2x = 2 sen x cos x) y se simplifica antes de volver a probar.
    if depth < 6 && contains_fun(f, &["sin", "cos"]) && has_trig_denominator(f) {
        let ex = simplify(&crate::eval::trigexpand(f));
        if ex != *f {
            if let Some(r) = integ(&ex, x, depth + 4) {
                return Some(r);
            }
        }
    }
    // Productos y potencias de senos y cosenos que no han salido (x·cos² x, sen x·sen 2x):
    // se pasan a senos y cosenos de ángulos múltiples.
    if depth < 6 && contains_fun(f, &["sin", "cos"]) {
        let reduced = crate::simplify::trigreduce(f);
        if reduced != *f {
            return integ(&reduced, x, depth + 4);
        }
    }
    None
}

/// Primitivas que piden funciones especiales:
/// - ∫ sen(a·x)/x = Si(a·x), ∫ cos(a·x)/x = Ci(a·x), ∫ e^(a·x)/x = Ei(a·x)
/// - ∫ 1/ln(a·x) = li(a·x)/a
/// - ∫ sen(c·x²) y ∫ cos(c·x²) con integrales de Fresnel fresnel_s y fresnel_c
fn special_integrals(f: &Expr, x: &Expr) -> Option<Expr> {
    // 1 / log(a·x) → li(a·x) / a
    if let Expr::Pow(b, e) = f {
        if e.as_i64() == Some(-1) {
            if let Expr::Fun(name, args) = &**b {
                if name == "log" && args.len() == 1 {
                    let (a, b0) = linear(&args[0], x)?;
                    if b0.is_zero() {
                        return Some(div(func("li", vec![args[0].clone()]), a));
                    }
                }
            }
        }
    }
    // sin(c·x²) y cos(c·x²) → Fresnel S y C
    if let Expr::Fun(name, args) = f {
        if (name == "sin" || name == "cos") && args.len() == 1 {
            if let Some(c) = coeffs(&args[0], x) {
                if c.len() == 3 && c[0].is_zero() && c[1].is_zero() {
                    if let Some(cv) = numeric::approx(&c[2]).filter(|v| *v != 0.0) {
                        let abs_c = if cv > 0.0 { c[2].clone() } else { neg(c[2].clone()) };
                        let scale = sqrt(div(Expr::pi(), mul(vec![Expr::int(2), abs_c.clone()])));
                        let arg = mul(vec![sqrt(div(mul(vec![Expr::int(2), abs_c]), Expr::pi())), x.clone()]);
                        let fname = if name == "sin" { "fresnel_s" } else { "fresnel_c" };
                        let res = mul(vec![scale, func(fname, vec![arg])]);
                        return Some(if name == "sin" && cv < 0.0 { neg(res) } else { res });
                    }
                }
            }
        }
    }
    // f(a·x) / x con f ∈ {sin, cos, exp}
    let Expr::Mul(fs) = f else { return None };
    let [p, q] = fs.as_slice() else { return None };
    let is_inv_x = |e: &Expr| matches!(e, Expr::Pow(b, e) if **b == *x && e.as_i64() == Some(-1));
    let other = if is_inv_x(p) {
        q
    } else if is_inv_x(q) {
        p
    } else {
        return None;
    };
    match other {
        Expr::Fun(name, args) if (name == "sin" || name == "cos") && args.len() == 1 => {
            let (_, b0) = linear(&args[0], x)?;
            let fname = if name == "sin" { "Si" } else { "Ci" };
            b0.is_zero().then(|| func(fname, vec![args[0].clone()]))
        }
        Expr::Pow(b, e) if b.is_sym("e") => {
            let (_, b0) = linear(e, x)?;
            b0.is_zero().then(|| func("Ei", vec![(**e).clone()]))
        }
        _ => None,
    }
}

/// Raíz de un binomio cuadrático √(a·x² + c) con x en potencia par en el denominador
/// (como 1/(x²·√(x² − 1)), 1/(x⁴·√(x² + 1)), √(x² − 1)/x⁴): con t = √(a·x² + c)/x es
/// x² = c/(t² − a) y dx/(x²·√(a·x² + c)) = −dt/c, sin ambigüedad de signo.
fn even_radical_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    fn find_root(e: &Expr, x: &Expr) -> Option<Expr> {
        if let Expr::Pow(b, n) = e {
            if !n.is_integer() && n.as_num().is_some() && !b.free_of(x) {
                return Some((**b).clone());
            }
        }
        e.operands().into_iter().find_map(|o| find_root(o, x))
    }
    fn half_powers(e: &Expr, u: &Expr) -> bool {
        matches!(e, Expr::Pow(b, n) if **b == *u && !n.is_integer()) || e.operands().into_iter().any(|o| half_powers(o, u))
    }
    if depth > 6 {
        return None;
    }
    let q = find_root(f, x)?;
    let c = coeffs(&q, x)?;
    if c.len() != 3 || !c[1].is_zero() || c[0].is_zero() || !c[0].free_of(x) {
        return None;
    }
    let (c0, a) = (c[0].clone(), c[2].clone());
    // h(x) = f(x) · x² · √(a·x² + c): tiene que depender solo de x².
    let h = simplify(&mul(vec![f.clone(), pow(x.clone(), Expr::int(2)), sqrt(q.clone())]));
    let x2_sym = Expr::sym("§x2");
    let g = simplify(&subst(&h, x, &sqrt(x2_sym.clone())));
    if !g.free_of(x) || half_powers(&g, &x2_sym) {
        return None;
    }
    let t = Expr::sym("§t");
    let x2_of_t = div(c0.clone(), sub(pow(t.clone(), Expr::int(2)), a));
    let integrand = ratsimp(&mul(vec![subst(&g, &x2_sym, &x2_of_t), neg(recip(c0))]));
    if !integrand.free_of(x) {
        return None;
    }
    let r = integ(&integrand, &t, depth + 3)?;
    Some(simplify(&subst(&r, &t, &div(sqrt(q), x.clone()))))
}

/// Raíz de un binomio cuadrático, √(a·x² + c), con lo demás racional y con x en potencia
/// impar (1/(x·√(x² − 1)), x³/√(x² + 1)): con w = √(a·x² + c) es x² = (w² − c)/a y
/// x dx = w dw/a, y queda una función racional de w.
fn radical_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    fn find_root(e: &Expr, x: &Expr) -> Option<Expr> {
        if let Expr::Pow(b, n) = e {
            if !n.is_integer() && n.as_num().is_some() && !b.free_of(x) {
                return Some((**b).clone());
            }
        }
        e.operands().into_iter().find_map(|o| find_root(o, x))
    }
    fn to_w(e: &Expr, q: &Expr, w: &Expr) -> Option<Expr> {
        match e {
            Expr::Pow(b, n) if **b == *q => {
                let twice = mul(vec![Expr::int(2), (**n).clone()]).as_i64()?;
                Some(pow(w.clone(), Expr::int(twice)))
            }
            Expr::Add(v) => Some(add(v.iter().map(|t| to_w(t, q, w)).collect::<Option<Vec<_>>>()?)),
            Expr::Mul(v) => Some(mul(v.iter().map(|t| to_w(t, q, w)).collect::<Option<Vec<_>>>()?)),
            Expr::Pow(b, n) if n.as_i64().is_some() => Some(pow(to_w(b, q, w)?, (**n).clone())),
            Expr::Num(_) | Expr::Sym(_) => Some(e.clone()),
            _ => None,
        }
    }
    if depth > 6 {
        return None;
    }
    let q = find_root(f, x)?;
    let c = coeffs(&q, x)?;
    if c.len() != 3 || !c[1].is_zero() || c[0].is_zero() || !c[0].free_of(x) {
        return None;
    }
    let (c0, a) = (c[0].clone(), c[2].clone());
    let w = Expr::sym("§w");
    // f dx = (f/x)·x dx, y f/x tiene que quedar solo con potencias pares de x.
    let h = to_w(&simplify(&div(f.clone(), x.clone())), &q, &w)?;
    let x2 = div(sub(pow(w.clone(), Expr::int(2)), c0), a.clone());
    let g = simplify(&subst(&h, x, &sqrt(Expr::sym("§x2"))));
    fn half_powers(e: &Expr, u: &Expr) -> bool {
        matches!(e, Expr::Pow(b, n) if **b == *u && !n.is_integer()) || e.operands().into_iter().any(|o| half_powers(o, u))
    }
    if !g.free_of(x) || half_powers(&g, &Expr::sym("§x2")) {
        return None;
    }
    let g = ratsimp(&mul(vec![subst(&g, &Expr::sym("§x2"), &x2), w.clone(), recip(a)]));
    let r = integ(&g, &w, depth + 3)?;
    Some(simplify(&subst(&r, &w, &sqrt(q))))
}

/// sen^m(u)·cos^n(u) con exponentes negativos y m + n par y ≤ −2 (1/(sen x·cos x), 1/cos⁴ x):
/// con t = tan u queda t^m·(1 + t²)^(−(m+n)/2 − 1), que es un polinomio en t y 1/t.
fn tangent_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    let factors: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let mut u: Option<Expr> = None;
    let (mut m, mut n) = (0i64, 0i64);
    for fac in &factors {
        let (base, k) = match fac {
            Expr::Pow(b, k) => ((**b).clone(), k.as_i64()?),
            other => (other.clone(), 1),
        };
        let Expr::Fun(name, a) = &base else { return None };
        if a.len() != 1 || u.as_ref().is_some_and(|u0| *u0 != a[0]) {
            return None;
        }
        u = Some(a[0].clone());
        match name.as_str() {
            "sin" => m += k,
            "cos" => n += k,
            "tan" => {
                m += k;
                n -= k;
            }
            "sec" => n -= k,
            "csc" => m -= k,
            "cot" => {
                m -= k;
                n += k;
            }
            _ => return None,
        }
    }
    let u = u?;
    let (a, _) = linear(&u, x)?;
    if (m + n) % 2 != 0 || m + n > -2 || (m >= 0 && n >= 0) || m.abs() > 12 || n.abs() > 12 {
        return None;
    }
    let t = Expr::sym("§t");
    let g = expand(&mul(vec![pow(t.clone(), Expr::int(m)), pow(add(vec![Expr::int(1), pow(t.clone(), Expr::int(2))]), Expr::int(-(m + n) / 2 - 1))]));
    let r = integ(&g, &t, depth + 2)?;
    Some(div(simplify(&subst(&r, &t, &func("tan", vec![u]))), a))
}

/// Senos y cosenos de ln x (∫cos(ln x) dx): con x = e^v queda e^v·cos v, que sale por partes.
fn log_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    fn trig_of_log(e: &Expr, lx: &Expr) -> bool {
        matches!(e, Expr::Fun(n, a) if (n == "sin" || n == "cos") && a.len() == 1 && !a[0].free_of(lx) && contains_expr(&a[0], lx))
            || e.operands().into_iter().any(|o| trig_of_log(o, lx))
    }
    fn contains_expr(e: &Expr, what: &Expr) -> bool {
        e == what || e.operands().into_iter().any(|o| contains_expr(o, what))
    }
    if depth > 5 {
        return None;
    }
    let lx = ln(x.clone());
    if !trig_of_log(f, &lx) {
        return None;
    }
    let v = Expr::sym("§v");
    let ev = exp(v.clone());
    let g = simplify(&mul(vec![subst(&subst(f, &lx, &v), x, &ev), ev.clone()]));
    if !g.free_of(x) {
        return None;
    }
    let r = integ(&g, &v, depth + 3)?;
    let back = simplify(&subst(&subst(&r, &ev, x), &v, &lx));
    back.free_of(&v).then_some(back)
}

/// Fórmulas de reducción: ∫tanⁿ u = tanⁿ⁻¹ u/((n − 1)·a) − ∫tanⁿ⁻² u (u = ax + b) y
/// ∫logⁿ x = x·logⁿ x − n·∫logⁿ⁻¹ x.
fn power_reduction(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    let Expr::Pow(base, n) = f else { return None };
    let n = n.as_i64().filter(|n| (2..=12).contains(n))?;
    let Expr::Fun(name, args) = &**base else { return None };
    let [u] = args.as_slice() else { return None };
    match name.as_str() {
        "tan" => {
            let (a, _) = linear(u, x)?;
            let lower = pow((**base).clone(), Expr::int(n - 2));
            let rest = integ(&lower, x, depth + 1)?;
            Some(sub(div(pow((**base).clone(), Expr::int(n - 1)), mul(vec![Expr::int(n - 1), a])), rest))
        }
        "log" if u == x => {
            let lower = pow((**base).clone(), Expr::int(n - 1));
            let rest = integ(&lower, x, depth + 1)?;
            Some(sub(mul(vec![x.clone(), f.clone()]), mul(vec![Expr::int(n), rest])))
        }
        _ => None,
    }
}

/// Función racional de eˣ: con u = eˣ queda ∫R(u)/u du (∫1/(eˣ + 1) = x − log(eˣ + 1)).
fn exp_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    fn to_u(e: &Expr, x: &Expr, u: &Expr) -> Option<Expr> {
        if e.free_of(x) {
            return Some(e.clone());
        }
        match e {
            Expr::Pow(b, ex) if b.is_sym("e") => {
                let (p, q) = linear(ex, x)?;
                let k = p.as_i64()?;
                Some(mul(vec![pow(u.clone(), Expr::int(k)), pow(Expr::sym("e"), q)]))
            }
            Expr::Add(v) => Some(add(v.iter().map(|t| to_u(t, x, u)).collect::<Option<Vec<_>>>()?)),
            Expr::Mul(v) => Some(mul(v.iter().map(|t| to_u(t, x, u)).collect::<Option<Vec<_>>>()?)),
            Expr::Pow(b, n) if n.free_of(x) => Some(pow(to_u(b, x, u)?, (**n).clone())),
            _ => None,
        }
    }
    if depth > 6 {
        return None;
    }
    let u = Expr::sym("§u");
    let g = ratsimp(&div(to_u(f, x, &u)?, u.clone()));
    let r = integ(&g, &u, depth + 3)?;
    Some(simplify(&subst(&r, &u, &pow(Expr::sym("e"), x.clone()))))
}

/// Polinomio por (a x + b)^r con r fraccionario (x·√(x + 1)): con w = a x + b queda una suma
/// de potencias de w.
fn linear_root_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let mut root = None;
    let mut poly = Vec::new();
    for u in fs {
        match &u {
            Expr::Pow(b, r) if root.is_none() && !b.free_of(x) && r.as_num().is_some_and(|n| !n.is_float()) && !r.is_integer() => {
                let (a, c) = linear(b, x)?;
                root = Some((a, c, (**r).clone()));
            }
            _ => poly.push(u.clone()),
        }
    }
    let (a, c, r) = root?;
    let p = mul(poly);
    if p.free_of(x) || coeffs(&p, x).is_none() {
        return None;
    }
    let w = Expr::sym("§w");
    let back = div(sub(w.clone(), c.clone()), a.clone());
    let g = expand(&div(mul(vec![subst(&p, x, &back), pow(w.clone(), r)]), a.clone()));
    let gi = integ(&g, &w, depth + 2)?;
    Some(subst(&gi, &w, &add(vec![mul(vec![a, x.clone()]), c])))
}

/// Si f(x)/x solo depende de x² (x³·√(1 + x²), x/(1 + x⁴)), con u = x²: ∫ f dx = ½ ∫ g(u) du.
fn square_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    let u = Expr::sym("§u");
    let h = simplify(&div(f.clone(), x.clone()));
    let g = simplify(&subst(&h, x, &sqrt(u.clone())));
    // Quedan raíces de u si había potencias impares de x: entonces no vale.
    fn half_powers(e: &Expr, u: &Expr) -> bool {
        matches!(e, Expr::Pow(b, n) if **b == *u && !n.is_integer()) || e.operands().into_iter().any(|o| half_powers(o, u))
    }
    if !g.free_of(x) || half_powers(&g, &u) || g == *f {
        return None;
    }
    let gi = integ(&g, &u, depth + 2)?;
    Some(simplify(&mul(vec![Expr::frac(1, 2), subst(&gi, &u, &pow(x.clone(), Expr::int(2)))])))
}

/// Tabla de primitivas inmediatas con argumento lineal (a·x + b).
fn table(f: &Expr, x: &Expr) -> Option<Expr> {
    match f {
        // sec²(u) = 1/cos²(u) → tan(u); csc²(u) = 1/sin²(u) → −cot(u)
        Expr::Pow(b, n) if matches!(&**b, Expr::Fun(g, ga) if ga.len() == 1 && ["sec", "csc", "cos", "sin"].contains(&g.as_str())) && n.as_i64().is_some_and(|k| k.abs() == 2) => {
            let Expr::Fun(g, ga) = &**b else { return None };
            let k = n.as_i64()?;
            let u = ga[0].clone();
            let (a, _) = linear(&u, x)?;
            let r = match (g.as_str(), k) {
                ("sec", 2) | ("cos", -2) => func("tan", vec![u]),
                ("csc", 2) | ("sin", -2) => neg(func("cot", vec![u])),
                _ => return None,
            };
            Some(div(r, a))
        }
        // sec·tan → sec; csc·cot → −csc
        Expr::Mul(fs) if fs.len() == 2 => {
            let names: Vec<(&str, &Expr)> = fs.iter().filter_map(|f| if let Expr::Fun(g, ga) = f { (ga.len() == 1).then(|| (g.as_str(), &ga[0])) } else { None }).collect();
            if names.len() != 2 || names[0].1 != names[1].1 {
                return None;
            }
            let u = names[0].1.clone();
            let (a, _) = linear(&u, x)?;
            let mut pair = [names[0].0, names[1].0];
            pair.sort_unstable();
            let r = match pair {
                ["sec", "tan"] => func("sec", vec![u]),
                ["cot", "csc"] => neg(func("csc", vec![u])),
                _ => return None,
            };
            Some(div(r, a))
        }
        Expr::Pow(b, n) => {
            // 1/cos(u) = sec(u) y 1/sin(u) = csc(u)
            if n.as_num().is_some_and(|k| k.is_minus_one() && !k.is_float()) {
                if let Expr::Fun(g, ga) = &**b {
                    if ga.len() == 1 && (g == "cos" || g == "sin") {
                        return table(&Expr::Fun(if g == "cos" { "sec" } else { "csc" }.into(), ga.clone()), x);
                    }
                }
            }
            if n.free_of(x) {
                let (a, _) = linear(b, x)?;
                if n.as_num().is_some_and(|k| k.is_minus_one() && !k.is_float()) {
                    return Some(div(ln(func("abs", vec![(**b).clone()])), a));
                }
                let n1 = add(vec![(**n).clone(), Expr::int(1)]);
                return Some(div(pow((**b).clone(), n1.clone()), mul(vec![a, n1])));
            }
            if b.free_of(x) {
                // c^(a x + b)
                let (a, _) = linear(n, x)?;
                return Some(div(f.clone(), mul(vec![a, ln((**b).clone())])));
            }
            None
        }
        Expr::Fun(name, args) if args.len() == 1 => {
            let u = args[0].clone();
            let (a, _) = linear(&u, x)?;
            let r = match name.as_str() {
                "sin" => neg(cos(u)),
                "cos" => sin(u),
                "tan" => neg(ln(func("abs", vec![cos(u)]))),
                "cot" => ln(func("abs", vec![sin(u)])),
                "sec" => ln(func("abs", vec![add(vec![func("sec", vec![u.clone()]), func("tan", vec![u])])])),
                "csc" => neg(ln(func("abs", vec![add(vec![func("csc", vec![u.clone()]), func("cot", vec![u])])]))),
                "sinh" => func("cosh", vec![u]),
                "cosh" => func("sinh", vec![u]),
                "tanh" => ln(func("cosh", vec![u])),
                "log" => sub(mul(vec![u.clone(), ln(u.clone())]), u),
                "asin" => add(vec![mul(vec![u.clone(), func("asin", vec![u.clone()])]), sqrt(sub(Expr::int(1), pow(u, Expr::int(2))))]),
                "acos" => sub(mul(vec![u.clone(), func("acos", vec![u.clone()])]), sqrt(sub(Expr::int(1), pow(u, Expr::int(2))))),
                "atan" => sub(mul(vec![u.clone(), func("atan", vec![u.clone()])]), mul(vec![Expr::frac(1, 2), ln(add(vec![Expr::int(1), pow(u, Expr::int(2))]))])),
                "asinh" => sub(mul(vec![u.clone(), func("asinh", vec![u.clone()])]), sqrt(add(vec![pow(u, Expr::int(2)), Expr::int(1)]))),
                "acosh" => sub(mul(vec![u.clone(), func("acosh", vec![u.clone()])]), sqrt(sub(pow(u, Expr::int(2)), Expr::int(1)))),
                "atanh" => add(vec![mul(vec![u.clone(), func("atanh", vec![u.clone()])]), mul(vec![Expr::frac(1, 2), ln(sub(Expr::int(1), pow(u, Expr::int(2))))])]),
                "abs" => mul(vec![Expr::frac(1, 2), u.clone(), func("abs", vec![u])]),
                _ => return None,
            };
            Some(div(r, a))
        }
        _ => None,
    }
}

/// Reescribe sec/csc/cot/tan en términos de sin y cos para cancelar productos como cos(x)*sec(x).
fn trig_to_sin_cos(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) if a.len() == 1 => {
            let u = trig_to_sin_cos(&a[0]);
            match n.as_str() {
                "sec" => recip(cos(u)),
                "csc" => recip(sin(u)),
                "tan" => div(sin(u.clone()), cos(u)),
                "cot" => div(cos(u.clone()), sin(u)),
                _ => func(n, vec![u]),
            }
        }
        other => other.map(trig_to_sin_cos),
    }
}

/// Momentos gaussianos: ∫ x^n · e^(c·x²) dx por reducción por partes (n ≥ 2 entero).
fn gaussian_poly(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    if depth > 8 {
        return None;
    }
    let Expr::Mul(fs) = f else { return None };
    let [p, q] = fs.as_slice() else { return None };
    let (xp, ex) = if matches!(p, Expr::Pow(b, _) if b.is_sym("e")) { (q, p) } else { (p, q) };
    let Expr::Pow(eb, eq) = ex else { return None };
    if !eb.is_sym("e") {
        return None;
    }
    let ec = coeffs(eq, x)?;
    if ec.len() != 3 || !ec[0].is_zero() || !ec[1].is_zero() || ec[2].is_zero() {
        return None;
    }
    let c = ec[2].clone();
    let n = if xp == x {
        1i64
    } else if let Expr::Pow(b, k) = xp {
        if **b == *x { k.as_i64()? } else { return None }
    } else {
        return None;
    };
    if !(2..=12).contains(&n) {
        return None;
    }
    // ∫ x^n e^(c x²) dx = x^(n−1) e^(c x²) / (2c) − (n−1)/(2c) ∫ x^(n−2) e^(c x²) dx
    let two_c = mul(vec![Expr::int(2), c]);
    let head = div(mul(vec![pow(x.clone(), Expr::int(n - 1)), ex.clone()]), two_c.clone());
    let lower = mul(vec![pow(x.clone(), Expr::int(n - 2)), ex.clone()]);
    let rest = integ(&lower, x, depth + 1)?;
    Some(sub(head, mul(vec![div(Expr::int(n - 1), two_c), rest])))
}

/// e^(a x² + b x + d): erf si a < 0, erfi si a > 0 (completando el cuadrado).
fn gaussian(f: &Expr, x: &Expr) -> Option<Expr> {
    let Expr::Pow(b, q) = f else { return None };
    if !b.is_sym("e") {
        return None;
    }
    let c = coeffs(q, x)?;
    if c.len() != 3 {
        return None;
    }
    let av = numeric::approx(&c[2])?;
    if av == 0.0 {
        return None;
    }
    let (d, b1, a) = (c[0].clone(), c[1].clone(), c[2].clone());
    // a·x² + b₁·x + d = a·(x + b₁/(2a))² + (d − b₁²/(4a))
    let shift = add(vec![x.clone(), div(b1.clone(), mul(vec![Expr::int(2), a.clone()]))]);
    let rem = sub(d, div(pow(b1, Expr::int(2)), mul(vec![Expr::int(4), a.clone()])));
    let pre = if rem.is_zero() { Expr::int(1) } else { exp(rem) };
    let (k, fname) = if av < 0.0 { (neg(a), "erf") } else { (a, "erfi") };
    Some(mul(vec![pre, sqrt(Expr::pi()), recip(mul(vec![Expr::int(2), sqrt(k.clone())])), func(fname, vec![mul(vec![sqrt(k), shift])])]))
}

/// Funciones racionales: fracciones simples.
fn rational(f: &Expr, x: &Expr) -> Option<Expr> {
    let Expr::Sym(xn) = x else { return None };
    let t = together(f);
    let (n, d) = num_den(&t);
    if d.is_one() {
        // Polinomio
        let p = Poly::from_expr(&expand(&n), xn)?;
        let terms: Vec<Expr> = p
            .c
            .iter()
            .enumerate()
            .map(|(k, a)| mul(vec![Expr::Num(Num::Rat(a.clone())), Expr::frac(1, k as i64 + 1), pow(x.clone(), Expr::int(k as i64 + 1))]))
            .collect();
        return Some(add(terms));
    }
    let pn = Poly::from_expr(&expand(&n), xn)?;
    let pd = Poly::from_expr(&expand(&d), xn)?;
    let (q, parts) = partial_fractions(&pn, &pd)?;
    let whole = integ(&q.to_expr(x), x, 0)?;
    let mut out = vec![whole.clone()];
    for part in parts {
        let Some(t) = partial_term(&part.numer, &part.factor, part.power, x) else {
            // Raíces de la unidad: mejor con el denominador entero (1/(x⁵ + 1)) que por trozos.
            if let Some(r) = crate::primitivas::binomial_denominator(&pn.divmod(&pd).1, &pd, x) {
                return Some(add(vec![whole, r]));
            }
            if part.power > 1 {
                return None;
            }
            out.push(crate::primitivas::binomial_denominator(&part.numer, &part.factor, x)?);
            continue;
        };
        out.push(t);
    }
    Some(add(out))
}

/// ∫ numer / factor^power, con factor de grado 1, 2 o bicuadrático de grado 4.
fn partial_term(numer: &Poly, factor: &Poly, power: u32, x: &Expr) -> Option<Expr> {
    let fx = factor.to_expr(x);
    let r = |p: &num_rational::BigRational| Expr::Num(Num::Rat(p.clone()));
    match factor.degree() {
        1 => {
            let a = r(&factor.c[1]);
            let k = r(&numer.c[0]);
            if power == 1 {
                Some(mul(vec![k, recip(a), ln(func("abs", vec![fx]))]))
            } else {
                let p1 = 1 - power as i64;
                Some(mul(vec![k, recip(mul(vec![a, Expr::int(p1)])), pow(fx, Expr::int(p1))]))
            }
        }
        2 => {
            let (c, b, a) = (r(&factor.c[0]), r(&factor.c[1]), r(&factor.c[2]));
            let bn = numer.c.get(1).map(r).unwrap_or(Expr::int(0));
            let cn = numer.c.first().map(r).unwrap_or(Expr::int(0));
            integrate_quadratic_expr(&bn, &cn, &a, &b, &c, power, x)
        }
        // Reducción para potencias de binomios bicuadráticos: ∫ c0 / (a·x⁴ + c)^power dx (power ≥ 2).
        4 if power >= 2
            && numer.degree() == 0
            && factor.c[1] == BigRational::from_integer(0.into())
            && factor.c[2] == BigRational::from_integer(0.into())
            && factor.c[3] == BigRational::from_integer(0.into())
            && factor.c[0] != BigRational::from_integer(0.into()) =>
        {
            let k_num = r(&numer.c[0]);
            let c = r(&factor.c[0]);
            let n = power as i64;
            let p1 = n - 1;
            let four_p1_c = mul(vec![Expr::int(4 * p1), c]);
            let head = div(x.clone(), mul(vec![four_p1_c.clone(), pow(fx, Expr::int(p1))]));
            let coef = div(Expr::int(4 * n - 5), four_p1_c);
            let prev = partial_term(&Poly::constant(BigRational::from_integer(1.into())), factor, power - 1, x)?;
            Some(mul(vec![k_num, add(vec![head, mul(vec![coef, prev])])]))
        }
        // Bicuadrático irreducible sobre Q: a·x⁴ + b·x² + c (como x⁴ + 1, x⁴ + 4, x⁴ − 2…).
        4 if power == 1 && factor.c[1] == BigRational::from_integer(0.into()) && factor.c[3] == BigRational::from_integer(0.into()) => {
            let (c, b, a) = (r(&factor.c[0]), r(&factor.c[2]), r(&factor.c[4]));
            let c0 = numer.c.first().map(r).unwrap_or(Expr::int(0));
            let c1 = numer.c.get(1).map(r).unwrap_or(Expr::int(0));
            let c2 = numer.c.get(2).map(r).unwrap_or(Expr::int(0));
            let c3 = numer.c.get(3).map(r).unwrap_or(Expr::int(0));
            let (av, bv, cv) = (numeric::approx(&a)?, numeric::approx(&b)?, numeric::approx(&c)?);
            let disc_q = bv * bv - 4.0 * av * cv;
            if disc_q < 0.0 && av > 0.0 && cv > 0.0 {
                // a·x⁴ + b·x² + c = (p·x² − r·x + q)(p·x² + r·x + q) con p=√a, q=√c, r=√(2√(ac)−b)
                let p = sqrt(a.clone());
                let q = sqrt(c.clone());
                let rv = sqrt(sub(mul(vec![Expr::int(2), sqrt(mul(vec![a, c]))]), b));
                let half = Expr::frac(1, 2);
                let c3p = div(c3, p.clone());
                let c0q = div(c0, q.clone());
                let da = div(sub(c2, mul(vec![p.clone(), c0q.clone()])), rv.clone());
                let db = div(sub(c1, mul(vec![q.clone(), c3p.clone()])), rv.clone());
                let aa = mul(vec![half.clone(), add(vec![c3p.clone(), da.clone()])]);
                let cc = mul(vec![half.clone(), sub(c3p, da)]);
                let bb = mul(vec![half.clone(), add(vec![c0q.clone(), db.clone()])]);
                let dd = mul(vec![half, sub(c0q, db)]);
                let q1 = add(vec![mul(vec![p.clone(), pow(x.clone(), Expr::int(2))]), neg(mul(vec![rv.clone(), x.clone()])), q.clone()]);
                let q2 = add(vec![mul(vec![p.clone(), pow(x.clone(), Expr::int(2))]), mul(vec![rv.clone(), x.clone()]), q.clone()]);
                let h1 = div(aa.clone(), mul(vec![Expr::int(2), p.clone()]));
                let h2 = div(cc.clone(), mul(vec![Expr::int(2), p.clone()]));
                let r1 = sub(bb, mul(vec![h1.clone(), neg(rv.clone())]));
                let r2 = sub(dd, mul(vec![h2.clone(), rv.clone()]));
                let disc = sub(mul(vec![Expr::int(4), p.clone(), q.clone()]), pow(rv.clone(), Expr::int(2)));
                let i1 = inverse_quadratic(&p, &neg(rv.clone()), &q, &disc, 1, x)?;
                let i2 = inverse_quadratic(&p, &rv, &q, &disc, 1, x)?;
                // Si los dos logaritmos tienen coeficientes opuestos (como en 1/(x⁴ + 1)), se
                // juntan en un único log(q₂/q₁) para que el límite en ±∞ salga exacto (log 1 = 0).
                let logs = if add(vec![h1.clone(), h2.clone()]).is_zero() {
                    if h2.is_zero() {
                        Expr::int(0)
                    } else {
                        mul(vec![h2, ln(div(q2, q1))])
                    }
                } else {
                    add(vec![mul(vec![h1, ln(q1)]), mul(vec![h2, ln(q2)])])
                };
                return Some(add(vec![logs, mul(vec![r1, i1]), mul(vec![r2, i2])]));
            }
            if disc_q > 0.0 {
                // a·x⁴ + b·x² + c = a·(x² − r₁)(x² − r₂)
                let sdisc = sqrt(sub(pow(b.clone(), Expr::int(2)), mul(vec![Expr::int(4), a.clone(), c])));
                let r1 = div(add(vec![neg(b.clone()), sdisc.clone()]), mul(vec![Expr::int(2), a.clone()]));
                let r2 = div(sub(neg(b), sdisc.clone()), mul(vec![Expr::int(2), a]));
                let aa = div(add(vec![mul(vec![c3.clone(), r1.clone()]), c1.clone()]), sdisc.clone());
                let cc = neg(div(add(vec![mul(vec![c3, r2.clone()]), c1]), sdisc.clone()));
                let bb = div(add(vec![mul(vec![c2.clone(), r1.clone()]), c0.clone()]), sdisc.clone());
                let dd = neg(div(add(vec![mul(vec![c2, r2.clone()]), c0]), sdisc));
                let t1 = integrate_quadratic_expr(&aa, &bb, &Expr::int(1), &Expr::int(0), &neg(r1), 1, x)?;
                let t2 = integrate_quadratic_expr(&cc, &dd, &Expr::int(1), &Expr::int(0), &neg(r2), 1, x)?;
                return Some(add(vec![t1, t2]));
            }
            None
        }
        _ => None,
    }
}

/// ∫ (B·x + C) / (a·x² + b·x + c)^power dx, con coeficientes cualesquiera (también con raíces).
fn integrate_quadratic_expr(bn: &Expr, cn: &Expr, a: &Expr, b: &Expr, c: &Expr, power: u32, x: &Expr) -> Option<Expr> {
    let fx = add(vec![mul(vec![a.clone(), pow(x.clone(), Expr::int(2))]), mul(vec![b.clone(), x.clone()]), c.clone()]);
    let half = div(bn.clone(), mul(vec![Expr::int(2), a.clone()]));
    let rest = sub(cn.clone(), mul(vec![half.clone(), b.clone()]));
    let log_part = if half.is_zero() {
        Expr::int(0)
    } else if power == 1 {
        let arg = if numeric::approx(&sub(mul(vec![Expr::int(4), a.clone(), c.clone()]), pow(b.clone(), Expr::int(2)))).is_some_and(|d| d > 0.0) && numeric::approx(a).is_some_and(|av| av > 0.0) {
            fx.clone()
        } else {
            func("abs", vec![fx.clone()])
        };
        mul(vec![half, ln(arg)])
    } else {
        let p1 = 1 - power as i64;
        mul(vec![half, recip(Expr::int(p1)), pow(fx, Expr::int(p1))])
    };
    if rest.is_zero() {
        return Some(log_part);
    }
    let disc = sub(mul(vec![Expr::int(4), a.clone(), c.clone()]), pow(b.clone(), Expr::int(2)));
    let i = inverse_quadratic(a, b, c, &disc, power, x)?;
    Some(add(vec![log_part, mul(vec![rest, i])]))
}

/// ∫ dx / (a x² + b x + c)^n, con disc = 4ac − b² (positivo o negativo, no nulo).
fn inverse_quadratic(a: &Expr, b: &Expr, c: &Expr, disc: &Expr, n: u32, x: &Expr) -> Option<Expr> {
    let q = add(vec![mul(vec![a.clone(), pow(x.clone(), Expr::int(2))]), mul(vec![b.clone(), x.clone()]), c.clone()]);
    let lin = add(vec![mul(vec![Expr::int(2), a.clone(), x.clone()]), b.clone()]);
    if n == 1 {
        let d = numeric::approx(disc)?;
        if d.abs() < 1e-14 {
            return None;
        }
        if d > 0.0 {
            let s = sqrt(disc.clone());
            let arg = expand(&div(lin, s.clone()));
            return Some(mul(vec![Expr::int(2), recip(s), func("atan", vec![arg])]));
        }
        // Raíces reales irracionales: (1/√D) ln|(2ax + b − √D)/(2ax + b + √D)|
        let s = sqrt(neg(disc.clone()));
        let num = sub(lin.clone(), s.clone());
        let den = add(vec![lin, s.clone()]);
        return Some(mul(vec![recip(s), ln(func("abs", vec![div(num, den)]))]));
    }
    // Reducción: I_n = (2ax+b)/((n−1) D q^(n−1)) + 2(2n−3)a/((n−1) D) I_{n−1}
    let k = Expr::int(n as i64 - 1);
    let first = div(lin, mul(vec![k.clone(), disc.clone(), pow(q, k.clone())]));
    let coef = div(mul(vec![Expr::int(2), Expr::int(2 * n as i64 - 3), a.clone()]), mul(vec![k, disc.clone()]));
    Some(add(vec![first, mul(vec![coef, inverse_quadratic(a, b, c, disc, n - 1, x)?])]))
}

/// Potencias de seno y coseno (con el mismo argumento lineal).
fn trig_powers(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    // Recoge sin(u)^m · cos(u)^n
    let factors: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let mut u: Option<Expr> = None;
    let (mut m, mut n) = (0i64, 0i64);
    for fac in &factors {
        let (base, k) = match fac {
            Expr::Pow(b, k) => ((**b).clone(), k.as_i64()?),
            other => (other.clone(), 1),
        };
        let Expr::Fun(name, a) = &base else { return None };
        if a.len() != 1 {
            return None;
        }
        if let Some(u0) = &u {
            if *u0 != a[0] {
                return None;
            }
        } else {
            u = Some(a[0].clone());
        }
        match name.as_str() {
            "sin" => m += k,
            "cos" => n += k,
            _ => return None,
        }
    }
    let u = u?;
    let (a, _) = linear(&u, x)?;
    // Con un exponente impar (también negativo: sin² x / cos x, sec³ x) el cambio t = cos u o
    // t = sin u deja una función racional de t. Con los dos pares, solo si no son negativos.
    let odd_m = m.rem_euclid(2) == 1;
    let odd_n = n.rem_euclid(2) == 1;
    // Con los dos negativos (1/(sen x · cos x)) dan mejor forma otras reglas (log|tan x|).
    if (!odd_m && !odd_n && (m < 0 || n < 0)) || (m < 0 && n < 0) {
        return None;
    }
    if m >= 0 && n >= 0 && m + n < 2 {
        return None;
    }
    let s = sin(u.clone());
    let c = cos(u.clone());
    // (1 − t²)^k · t^j, desarrollado si es un polinomio y, si no, en una sola fracción.
    let integrand = |k: i64, j: i64, t: &Expr| {
        let e = mul(vec![pow(sub(Expr::int(1), pow(t.clone(), Expr::int(2))), Expr::int(k)), pow(t.clone(), Expr::int(j))]);
        if k >= 0 && j >= 0 {
            expand(&e)
        } else {
            ratsimp(&e)
        }
    };
    let res = if odd_m {
        // sin^m cos^n = sin · (1 − cos²)^((m−1)/2) · cos^n ; t = cos u
        let t = Expr::sym("§t");
        let it = integ(&integrand((m - 1).div_euclid(2), n, &t), &t, depth + 1)?;
        neg(subst(&it, &t, &c))
    } else if odd_n {
        let t = Expr::sym("§t");
        let it = integ(&integrand((n - 1).div_euclid(2), m, &t), &t, depth + 1)?;
        subst(&it, &t, &s)
    } else {
        // Las dos pares: sin² = 1 − cos², y cada cos^k por reducción.
        let t = Expr::sym("§t");
        let poly = expand(&mul(vec![pow(sub(Expr::int(1), pow(t.clone(), Expr::int(2))), Expr::int(m / 2)), pow(t.clone(), Expr::int(n))]));
        let cs = coeffs(&poly, &t)?;
        let mut out = Vec::new();
        for (k, ck) in cs.iter().enumerate() {
            if !ck.is_zero() {
                out.push(mul(vec![ck.clone(), cos_power(&u, k as i64)]));
            }
        }
        add(out)
    };
    Some(div(res, a))
}

/// ∫ cos(u)^k du (k ≥ 0) por la fórmula de reducción.
fn cos_power(u: &Expr, k: i64) -> Expr {
    match k {
        0 => u.clone(),
        1 => sin(u.clone()),
        _ => {
            let c = cos(u.clone());
            let first = div(mul(vec![pow(c, Expr::int(k - 1)), sin(u.clone())]), Expr::int(k));
            add(vec![first, mul(vec![Expr::frac(k - 1, k), cos_power(u, k - 2)])])
        }
    }
}

/// e^(a x + b) · sin/cos(c x + d)
fn exp_trig(f: &Expr, x: &Expr) -> Option<Expr> {
    let Expr::Mul(v) = f else { return None };
    if v.len() != 2 {
        return None;
    }
    let (e, t) = if v[0].is_fun("sin") || v[0].is_fun("cos") { (&v[1], &v[0]) } else { (&v[0], &v[1]) };
    let Expr::Pow(base, ex) = e else { return None };
    if !base.is_sym("e") {
        return None;
    }
    let (a, _) = linear(ex, x)?;
    let Expr::Fun(name, args) = t else { return None };
    let (c, _) = linear(&args[0], x)?;
    let den = add(vec![pow(a.clone(), Expr::int(2)), pow(c.clone(), Expr::int(2))]);
    let s = sin(args[0].clone());
    let co = cos(args[0].clone());
    let inner = match name.as_str() {
        "sin" => sub(mul(vec![a, s]), mul(vec![c, co])),
        "cos" => add(vec![mul(vec![a, co]), mul(vec![c, s])]),
        _ => return None,
    };
    Some(div(mul(vec![e.clone(), inner]), den))
}

/// Por partes: polinomio · (exponencial, seno, coseno) o (log, atan, asin, acos) · polinomio.
fn by_parts(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    let factors: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let (poly, other): (Vec<Expr>, Vec<Expr>) = factors.into_iter().partition(|u| crate::poly::is_polynomial(u, x));
    // Polinomio · e^(a·x) · sen/cos(b·x) (x·eˣ·sen x): u = polinomio, dv = la exponencial por el
    // seno, cuya primitiva ya se sabe; lo que queda baja de grado.
    if other.len() == 2 {
        let p = mul(poly.clone());
        if !p.free_of(x) {
            if let Some(gi) = exp_trig(&mul(other.clone()), x) {
                if let Some(rest) = integ(&expand(&mul(vec![diff(&p, x), gi.clone()])), x, depth + 1) {
                    return Some(sub(mul(vec![p, gi]), rest));
                }
            }
        }
    }
    if other.len() != 1 {
        // Caso x^(-k)·atan(x) (y log, asin, acos...) con k entero > 1: x^(-k) no es polinomio,
        // pero su primitiva es racional y por partes queda una racional integrable.
        let (log_like, rest_f): (Vec<Expr>, Vec<Expr>) = other
            .into_iter()
            .partition(|u| matches!(u, Expr::Fun(n, _) if matches!(n.as_str(), "log" | "atan" | "asin" | "acos" | "asinh" | "acosh" | "atanh")));
        let neg_pow = |u: &Expr| matches!(u, Expr::Pow(b, k) if **b == *x && k.as_i64().is_some_and(|m| m <= -2));
        if log_like.len() == 1 && !rest_f.is_empty() && rest_f.iter().all(neg_pow) {
            let mut p_factors = poly;
            p_factors.extend(rest_f);
            let p = mul(p_factors);
            let g = &log_like[0];
            let pi = integ(&p, x, depth + 1)?;
            let rest = integ(&ratsimp(&mul(vec![pi.clone(), diff(g, x)])), x, depth + 1)?;
            return Some(sub(mul(vec![pi, g.clone()]), rest));
        }
        return None;
    }
    let p = mul(poly);
    let g = &other[0];
    let is_exp_like = match g {
        Expr::Pow(b, e) => b.free_of(x) && linear(e, x).is_some(),
        Expr::Fun(n, a) => matches!(n.as_str(), "sin" | "cos" | "sinh" | "cosh") && linear(&a[0], x).is_some(),
        _ => false,
    };
    if is_exp_like && !p.free_of(x) {
        // ∫ p·g = p·G − ∫ p'·G
        let gi = table(g, x)?;
        let rest = integ(&mul(vec![diff(&p, x), gi.clone()]), x, depth + 1)?;
        return Some(sub(mul(vec![p, gi]), rest));
    }
    let is_log_like = matches!(g, Expr::Fun(n, _) if matches!(n.as_str(), "log" | "atan" | "asin" | "acos" | "asinh" | "acosh" | "atanh"));
    if is_log_like {
        // ∫ p·L = P·L − ∫ P·L'
        let pi = integ(&p, x, depth + 1)?;
        let rest = integ(&ratsimp(&mul(vec![pi.clone(), diff(g, x)])), x, depth + 1)?;
        return Some(sub(mul(vec![pi, g.clone()]), rest));
    }
    None
}

/// Cambio de variable u = g(x) cuando f = h(u)·u′ (la derivada «divide»).
fn substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    let mut cands = Vec::new();
    collect_candidates(f, x, &mut cands);
    let t = Expr::sym(&format!("§u{depth}"));
    for u in cands {
        let du = diff(&u, x);
        if du.is_zero() {
            continue;
        }
        let q = simplify(&div(f.clone(), du.clone()));
        let mut r = q.replace(&u, &t);
        if !r.free_of(x) {
            r = ratsimp(&q).replace(&u, &t);
        }
        if !r.free_of(x) {
            continue;
        }
        let r = simplify(&r);
        if let Some(it) = integ(&r, &t, depth + 1) {
            return Some(subst(&it, &t, &u));
        }
    }
    None
}

fn collect_candidates(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
    let push = |u: &Expr, out: &mut Vec<Expr>| {
        if u != x && !u.free_of(x) && !out.contains(u) && linear(u, x).is_none() {
            out.push(u.clone());
        }
    };
    match e {
        Expr::Fun(_, a) => {
            push(e, out);
            for u in a {
                push(u, out);
                collect_candidates(u, x, out);
            }
        }
        Expr::Pow(b, n) => {
            push(b, out);
            push(n, out);
            push(e, out);
            collect_candidates(b, x, out);
            collect_candidates(n, x, out);
        }
        Expr::Add(_) | Expr::Mul(_) => {
            for u in e.operands() {
                collect_candidates(u, x, out);
            }
        }
        _ => {}
    }
}

/// Reducción de Chebyshev para ∫ P(x)·Q(x)^(m/2) dx con Q = a x² + b x + c y m impar (√Q,
/// 1/√Q, Q^(3/2), 1/Q^(3/2)…). Con m ≥ −1 es P·Q^(m/2) = P·Q^((m+1)/2)/√Q, y toda integral
/// ∫ P/√Q vale R(x)·√Q(x) + K·∫ dx/√Q(x) con deg(R) = deg(P) − 1. Con m ≤ −3 se va bajando el
/// exponente dividiendo P entre Q. Así las primitivas salen con arcoseno o logaritmo, que no
/// saltan dentro del dominio (el cambio t = √Q/x deja atan(√Q/x), que salta en x = 0 y daba
/// ∫₋₁¹ (1 − x²)^(3/2) dx = 0).
fn poly_quadratic_radical(f: &Expr, x: &Expr) -> Option<Expr> {
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let mut quad: Option<(Expr, i64)> = None;
    let mut poly_parts = Vec::new();
    for u in fs {
        if quad.is_none() {
            if let Expr::Pow(q, n) = &u {
                let twice = mul(vec![Expr::int(2), (**n).clone()]).as_i64().filter(|m| m % 2 != 0 && m.abs() <= 13);
                if let (Some(m), false) = (twice, q.free_of(x)) {
                    if let Some(cs) = coeffs(q, x) {
                        if cs.len() == 3 && !cs[2].is_zero() {
                            quad = Some(((**q).clone(), m));
                            continue;
                        }
                    }
                }
            }
        }
        poly_parts.push(u);
    }
    let (q, m) = quad?;
    let qc = coeffs(&q, x)?;
    let p_in = mul(poly_parts);
    if m <= -3 {
        let pc = coeffs(&expand(&p_in), x)?;
        return poly_over_radical_power(pc, (-m - 1) / 2, &q, &qc, x);
    }
    // P(x)·Q^(k + 1/2) = P(x)·Q^(k + 1) / √Q
    let p_expr = if m >= 1 { expand(&mul(vec![p_in, pow(q.clone(), Expr::int((m + 1) / 2))])) } else { expand(&p_in) };
    let pc = coeffs(&p_expr, x)?;
    if pc.len() < 2 {
        return None;
    }
    chebyshev_reduce(&pc, &q, &qc, x)
}

/// ∫ P(x)/√Q(x) dx = R(x)·√Q(x) + K·∫ dx/√Q(x), con `pc` los coeficientes de P y `qc` los de Q.
fn chebyshev_reduce(pc: &[Expr], q: &Expr, qc: &[Expr], x: &Expr) -> Option<Expr> {
    let (c, b, a) = (qc[0].clone(), qc[1].clone(), qc[2].clone());
    let d = pc.len().checked_sub(1)?;
    if d == 0 {
        if pc[0].is_zero() {
            return Some(Expr::int(0));
        }
        return Some(mul(vec![pc[0].clone(), quadratic_radical(&pow(q.clone(), Expr::frac(-1, 2)), x)?]));
    }
    // P(x) = R'(x)·(a x² + b x + c) + ½·R(x)·(2 a x + b) + K
    // Coeficiente de x^k: k·a·r_{k-1} + ((2k+1)/2)·b·r_k + (k+1)·c·r_{k+1} = p_k  (k = d..1)
    let mut r = vec![Expr::int(0); d];
    for k in (1..=d).rev() {
        let mut rhs = pc[k].clone();
        if k < d {
            rhs = sub(rhs, mul(vec![Expr::frac(2 * k as i64 + 1, 2), b.clone(), r[k].clone()]));
        }
        if k + 1 < d {
            rhs = sub(rhs, mul(vec![Expr::int(k as i64 + 1), c.clone(), r[k + 1].clone()]));
        }
        r[k - 1] = ratsimp_if_smaller(&div(rhs, mul(vec![Expr::int(k as i64), a.clone()])));
    }
    // Término independiente: p_0 = ½·b·r_0 + c·r_1 + K
    let mut big_k = sub(pc[0].clone(), mul(vec![Expr::frac(1, 2), b, r[0].clone()]));
    if d >= 2 {
        big_k = sub(big_k, mul(vec![c, r[1].clone()]));
    }
    big_k = ratsimp_if_smaller(&big_k);
    let r_poly = add(
        r.into_iter()
            .enumerate()
            .filter(|(_, coef)| !coef.is_zero())
            .map(|(k, coef)| if k == 0 { coef } else { mul(vec![coef, pow(x.clone(), Expr::int(k as i64))]) })
            .collect(),
    );
    let first = mul(vec![r_poly, sqrt(q.clone())]);
    if big_k.is_zero() {
        return Some(first);
    }
    let inv = quadratic_radical(&pow(q.clone(), Expr::frac(-1, 2)), x)?;
    Some(add(vec![first, mul(vec![big_k, inv])]))
}

/// ∫ P(x) / Q(x)^(n + 1/2) dx con n ≥ 0. Si P = S·Q + α x + β, la parte S·Q baja a n − 1, la de
/// α x se integra sola (2 a x + b es la derivada de Q) y queda un múltiplo de ∫ dx/Q^(n + 1/2).
fn poly_over_radical_power(mut pc: Vec<Expr>, n: i64, q: &Expr, qc: &[Expr], x: &Expr) -> Option<Expr> {
    while pc.last().is_some_and(|k| k.is_zero()) {
        pc.pop();
    }
    if pc.is_empty() {
        return Some(Expr::int(0));
    }
    if n == 0 {
        return chebyshev_reduce(&pc, q, qc, x);
    }
    let (c, b, a) = (qc[0].clone(), qc[1].clone(), qc[2].clone());
    let mut s = vec![Expr::int(0); pc.len().saturating_sub(2)];
    for k in (2..pc.len()).rev() {
        let t = ratsimp_if_smaller(&div(pc[k].clone(), a.clone()));
        if t.is_zero() {
            continue;
        }
        pc[k - 1] = ratsimp_if_smaller(&sub(pc[k - 1].clone(), mul(vec![t.clone(), b.clone()])));
        pc[k - 2] = ratsimp_if_smaller(&sub(pc[k - 2].clone(), mul(vec![t.clone(), c.clone()])));
        s[k - 2] = t;
    }
    let alpha = pc.get(1).cloned().unwrap_or_else(|| Expr::int(0));
    let beta = pc[0].clone();
    let mut out = vec![poly_over_radical_power(s, n - 1, q, qc, x)?];
    if !alpha.is_zero() {
        let coef = neg(div(alpha.clone(), mul(vec![a.clone(), Expr::int(2 * n - 1)])));
        out.push(mul(vec![coef, pow(q.clone(), Expr::frac(-(2 * n - 1), 2))]));
    }
    let gamma = ratsimp_if_smaller(&sub(beta, div(mul(vec![alpha, b]), mul(vec![Expr::int(2), a]))));
    if !gamma.is_zero() {
        out.push(mul(vec![gamma, inverse_radical_power(n, q, qc, x)?]));
    }
    Some(add(out))
}

/// Jₙ = ∫ dx / Q^(n + 1/2) = 2/((2n − 1)·Δ) · [(2 a x + b)/Q^(n − 1/2) + 4 a (n − 1)·Jₙ₋₁], con
/// Δ = 4 a c − b² (J₁ = 2 (2 a x + b)/(Δ·√Q): de ahí ∫ dx/(1 − x²)^(3/2) = x/√(1 − x²)).
fn inverse_radical_power(n: i64, q: &Expr, qc: &[Expr], x: &Expr) -> Option<Expr> {
    if n <= 0 {
        return quadratic_radical(&pow(q.clone(), Expr::frac(-1, 2)), x);
    }
    let (c, b, a) = (qc[0].clone(), qc[1].clone(), qc[2].clone());
    let delta = ratsimp_if_smaller(&sub(mul(vec![Expr::int(4), a.clone(), c]), pow(b.clone(), Expr::int(2))));
    if delta.is_zero() {
        return None;
    }
    let lin = add(vec![mul(vec![Expr::int(2), a.clone(), x.clone()]), b]);
    let mut inner = vec![mul(vec![lin, pow(q.clone(), Expr::frac(-(2 * n - 1), 2))])];
    if n > 1 {
        inner.push(mul(vec![Expr::int(4 * (n - 1)), a, inverse_radical_power(n - 1, q, qc, x)?]));
    }
    Some(mul(vec![div(Expr::int(2), mul(vec![Expr::int(2 * n - 1), delta])), add(inner)]))
}

/// ∫ c·xᵖ·lnⁿ(x) dx con p ≠ −1 cualquiera (ln x/x², √x·ln x): por partes repetidas,
/// x^(p+1)·Σⱼ (−1)ʲ·n!/(n − j)!·ln^(n−j)(x)/(p + 1)^(j+1).
fn power_times_log(f: &Expr, x: &Expr) -> Option<Expr> {
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let lx = ln(x.clone());
    let (mut c, mut p, mut n) = (Vec::new(), Expr::int(0), 0i64);
    for u in fs {
        if u.free_of(x) {
            c.push(u);
        } else if u == *x {
            p = add(vec![p, Expr::int(1)]);
        } else if u == lx {
            n += 1;
        } else if let Expr::Pow(b, e) = &u {
            if **b == *x && e.as_num().is_some() {
                p = add(vec![p, (**e).clone()]);
            } else if **b == lx {
                n += e.as_i64().filter(|k| *k >= 1)?;
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
    // Con p entero ≥ 0 ya salía por partes, con la forma desarrollada de siempre.
    if p.as_i64().is_some_and(|k| k >= 0) {
        return None;
    }
    let p1 = add(vec![p, Expr::int(1)]);
    if !(1..=20).contains(&n) || p1.is_zero() {
        return None;
    }
    let mut terms = Vec::new();
    let mut coef = Expr::int(1);
    for j in 0..=n {
        terms.push(mul(vec![coef.clone(), pow(lx.clone(), Expr::int(n - j)), pow(p1.clone(), Expr::int(-(j + 1)))]));
        coef = mul(vec![coef, Expr::int(-(n - j))]);
    }
    Some(simplify(&mul(vec![mul(c), pow(x.clone(), p1), add(terms)])))
}

/// ∫ P(x) · ln(x)^n dx por partes repetidas (n entero ≥ 2, P polinomio en x).
fn poly_log_power(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    if depth > 8 {
        return None;
    }
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        _ => return None,
    };
    let mut log_pow: Option<i64> = None;
    let mut rest = Vec::new();
    for u in fs {
        if log_pow.is_none() {
            if let Expr::Pow(b, n) = &u {
                if let (Expr::Fun(name, args), Some(k)) = (&**b, n.as_i64()) {
                    if name == "log" && args.len() == 1 && args[0] == *x && (2..=10).contains(&k) {
                        log_pow = Some(k);
                        continue;
                    }
                }
            }
        }
        rest.push(u);
    }
    let n = log_pow?;
    let p = mul(rest);
    if !crate::poly::is_polynomial(&p, x) {
        return None;
    }
    let pi = integ(&p, x, depth + 1)?;
    let lower = mul(vec![ratsimp(&div(pi.clone(), x.clone())), pow(ln(x.clone()), Expr::int(n - 1))]);
    let rest_int = integ(&lower, x, depth + 1)?;
    Some(sub(mul(vec![pi, pow(ln(x.clone()), Expr::int(n))]), mul(vec![Expr::int(n), rest_int])))
}

/// Sustitución racional de raíces de argumento lineal: ∫ R(x, (a·x + b)^(1/q)) dx con w = (a·x + b)^(1/q).
/// Resuelve por ejemplo ∫ 1/(√x·(1 + x)) dx = 2·atan(√x), ∫ 1/(1 + √x) dx, ∫ 1/(x^(1/2) + x^(1/3)) dx.
fn rational_root_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    use num_integer::Integer;
    if depth > 5 {
        return None;
    }
    fn collect_roots(e: &Expr, x: &Expr, base: &mut Option<Expr>, lcm_q: &mut i64) -> bool {
        if e.free_of(x) || e == x {
            return true;
        }
        match e {
            Expr::Pow(b, n) if !n.is_integer() => {
                let Some(Num::Rat(r)) = n.as_num() else { return false };
                let Some(q) = r.denom().to_i64().filter(|&q| (2..=6).contains(&q)) else { return false };
                if linear(b, x).is_none() {
                    return false;
                }
                if let Some(prev) = base {
                    if prev != &**b {
                        return false;
                    }
                } else {
                    *base = Some((**b).clone());
                }
                *lcm_q = lcm_q.lcm(&q);
                *lcm_q <= 6
            }
            Expr::Add(v) | Expr::Mul(v) => v.iter().all(|u| collect_roots(u, x, base, lcm_q)),
            Expr::Pow(b, n) if n.is_integer() => collect_roots(b, x, base, lcm_q),
            _ => false,
        }
    }
    let mut base = None;
    let mut q = 1i64;
    if !collect_roots(f, x, &mut base, &mut q) || q < 2 {
        return None;
    }
    let base = base?;
    let (a, c) = linear(&base, x)?;
    let w = Expr::sym("§rw");
    let x_of_w = div(sub(pow(w.clone(), Expr::int(q)), c), a.clone());
    // Sustituye (a·x + b)^(p/d) por w^(p * (q/d)) y x por (w^q - c)/a.
    fn rewrite(e: &Expr, x: &Expr, base: &Expr, x_of_w: &Expr, w: &Expr, q: i64) -> Expr {
        if e.free_of(x) {
            return e.clone();
        }
        if e == x {
            return x_of_w.clone();
        }
        if let Expr::Pow(b, n) = e {
            if **b == *base {
                if let Some(Num::Rat(r)) = n.as_num() {
                    if let (Some(p), Some(d)) = (r.numer().to_i64(), r.denom().to_i64()) {
                        if q % d == 0 {
                            return pow(w.clone(), Expr::int(p * (q / d)));
                        }
                    }
                }
            }
        }
        simplify(&e.map(|u| rewrite(u, x, base, x_of_w, w, q)))
    }
    let dx_dw = div(mul(vec![Expr::int(q), pow(w.clone(), Expr::int(q - 1))]), a);
    let g = ratsimp(&mul(vec![rewrite(f, x, &base, &x_of_w, &w, q), dx_dw]));
    if !g.free_of(x) {
        return None;
    }
    let res = integ(&g, &w, depth + 3)?;
    Some(simplify(&subst(&res, &w, &pow(base, Expr::frac(1, q)))))
}

/// Sustitución universal de Weierstrass t = tan(u/2) para funciones racionales de sen(u) y cos(u)
/// con u = a·x + b (por ejemplo 1/(2 + cos x), 1/(1 + sen x + cos x)).
fn weierstrass_trig_substitution(f: &Expr, x: &Expr, depth: u32) -> Option<Expr> {
    if depth > 5 || !contains_fun(f, &["sin", "cos", "tan", "sec", "csc", "cot"]) {
        return None;
    }
    let rew = simplify(&trig_to_sin_cos(f));
    fn find_linear_trig_arg(e: &Expr, x: &Expr, out: &mut Option<Expr>) -> bool {
        if e.free_of(x) {
            return true;
        }
        match e {
            Expr::Fun(n, a) if (n == "sin" || n == "cos") && a.len() == 1 => {
                if linear(&a[0], x).is_none() {
                    return false;
                }
                if let Some(prev) = out {
                    prev == &a[0]
                } else {
                    *out = Some(a[0].clone());
                    true
                }
            }
            Expr::Add(v) | Expr::Mul(v) => v.iter().all(|u| find_linear_trig_arg(u, x, out)),
            Expr::Pow(b, n) if n.is_integer() => find_linear_trig_arg(b, x, out),
            _ => false,
        }
    }
    let mut u_opt = None;
    if !find_linear_trig_arg(&rew, x, &mut u_opt) {
        return None;
    }
    let u = u_opt?;
    let (a, _) = linear(&u, x)?;
    let t = Expr::sym("§wt");
    let one_p_t2 = add(vec![Expr::int(1), pow(t.clone(), Expr::int(2))]);
    let sin_t = div(mul(vec![Expr::int(2), t.clone()]), one_p_t2.clone());
    let cos_t = div(sub(Expr::int(1), pow(t.clone(), Expr::int(2))), one_p_t2.clone());
    fn to_t(e: &Expr, sin_t: &Expr, cos_t: &Expr) -> Expr {
        match e {
            Expr::Fun(n, a) if n == "sin" && a.len() == 1 => sin_t.clone(),
            Expr::Fun(n, a) if n == "cos" && a.len() == 1 => cos_t.clone(),
            other => simplify(&other.map(|u| to_t(u, sin_t, cos_t))),
        }
    }
    let dx_dt = div(Expr::int(2), mul(vec![a, one_p_t2]));
    let g = ratsimp(&mul(vec![to_t(&rew, &sin_t, &cos_t), dx_dt]));
    if !g.free_of(x) {
        return None;
    }
    let res = rational(&g, &t)?;
    Some(simplify(&subst(&res, &t, &func("tan", vec![div(u, Expr::int(2))]))))
}

/// Reescribe sinh/cosh/tanh en exponenciales para integrar productos y potencias hiperbólicas.
pub(crate) fn hyp_to_exp(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) if a.len() == 1 => {
            let u = hyp_to_exp(&a[0]);
            match n.as_str() {
                "sinh" => div(sub(exp(u.clone()), exp(neg(u))), Expr::int(2)),
                "cosh" => div(add(vec![exp(u.clone()), exp(neg(u))]), Expr::int(2)),
                "tanh" => div(sub(exp(u.clone()), exp(neg(u.clone()))), add(vec![exp(u.clone()), exp(neg(u))])),
                _ => func(n, vec![u]),
            }
        }
        other => other.map(hyp_to_exp),
    }
}

/// ∫ (a x² + b x + c)^(−1/2): arcoseno o logaritmo. Y ∫ √(a x² + b x + c) por la fórmula de
/// reducción ∫√Q = X·√Q/2 + (k/2)·∫1/√Q, con X = x + b/(2a) y k = c − b²/(4a) (así salen
/// ∫√(1 − x²), ∫√(x² + 1) y ∫√(x² − 1) de los libros).
fn quadratic_radical(f: &Expr, x: &Expr) -> Option<Expr> {
    let Expr::Pow(q, n) = f else { return None };
    let root_itself = **n == Expr::frac(1, 2);
    if **n != Expr::frac(-1, 2) && !root_itself {
        return None;
    }
    let c = coeffs(q, x)?;
    if c.len() != 3 {
        return None;
    }
    let (cc, b, a) = (c[0].clone(), c[1].clone(), c[2].clone());
    let an = a.as_num()?.clone();
    // completar el cuadrado: a (x + b/(2a))² + (c − b²/(4a))
    let h = div(b.clone(), mul(vec![Expr::int(2), a.clone()]));
    let k = sub(cc, div(pow(b, Expr::int(2)), mul(vec![Expr::int(4), a.clone()])));
    let xs = add(vec![x.clone(), h]);
    let root = sqrt(q.as_ref().clone());
    let inverse = if an.is_negative() {
        // √(k − |a| X²): asin(X √(|a|/k)) / √|a|
        let aa = neg(a);
        div(func("asin", vec![mul(vec![xs.clone(), sqrt(div(aa.clone(), k.clone()))])]), sqrt(aa))
    } else {
        // ln|X √a + √(a X² + k)| / √a
        div(ln(func("abs", vec![add(vec![mul(vec![xs.clone(), sqrt(a.clone())]), root.clone()])])), sqrt(a))
    };
    if root_itself {
        return Some(add(vec![div(mul(vec![xs, root]), Expr::int(2)), mul(vec![div(k, Expr::int(2)), inverse])]));
    }
    Some(inverse)
}

/// Lo que dice la cuadratura sobre un valor exacto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Contrast {
    /// Coinciden.
    Agrees,
    /// La cuadratura converge (dos veces, por caminos distintos) y da otra cosa.
    Differs,
    /// No se puede decir: hay parámetros, la integral no es finita o la cuadratura no converge.
    Unknown,
}

/// Compara un valor exacto de ∫ₐᵇ f dx con una cuadratura corta. Solo dice `Differs` si la
/// cuadratura converge, una segunda más fina (partida por un punto que no es el centro, para
/// que no engañe una simetría) da lo mismo y las dos quedan lejos del valor exacto.
fn contrast_definite(f: &Expr, xn: &str, a: &Expr, b: &Expr, value: &Expr) -> Contrast {
    if value.is_infinite() || value.contains_und() {
        return Contrast::Unknown;
    }
    let (Some(exact), Some(va), Some(vb)) = (numeric::approx(value), numeric::approx(a), numeric::approx(b)) else {
        return Contrast::Unknown;
    };
    if !exact.is_finite() || va.is_nan() || vb.is_nan() || va == vb {
        return Contrast::Unknown;
    }
    let g = |t: f64| numeric::eval_at(f, xn, t).unwrap_or(f64::NAN);
    // Si hay una singularidad integrable en los extremos (p. ej. 1/√(1 − x²) en [−1, 1]), el
    // cambio trigonométrico t = m + r·sin(u) en [−π/2, π/2] la elimina por completo.
    let trig_sub = |check_only: bool| -> Option<f64> {
        if !(va.is_finite() && vb.is_finite()) {
            return None;
        }
        let (m, r) = (0.5 * (va + vb), 0.5 * (vb - va));
        let h = |u: f64| g(m + r * u.sin()) * r * u.cos();
        let half_pi = std::f64::consts::FRAC_PI_2;
        if check_only {
            numeric::integrate_check(&h, -half_pi, half_pi)
        } else {
            numeric::integrate_numeric(&h, -half_pi, half_pi)
        }
    };
    // Con muchas vueltas, a trozos: de una vez, los nodos caen todos en el mismo punto de la onda.
    let turns = if va.is_finite() && vb.is_finite() { crate::polos::turns(f, &Expr::sym(xn), va, vb) } else { 0.0 };
    // Si la cuadratura fina no converge (el redondeo junto a un cero de una raíz), una gruesa basta
    // para ver que un valor no se parece en nada.
    let rough = || match numeric::integrate_rough(&g, va, vb) {
        Some(v) if (v - exact).abs() > 1e-2 * (1.0 + v.abs().max(exact.abs())) => Contrast::Differs,
        _ => Contrast::Unknown,
    };
    if turns > 2.0 {
        return match numeric::integrate_in_pieces(&g, va, vb, (2.0 * turns).ceil().min(1000.0) as usize) {
            Some(v) if v.is_finite() => if (v - exact).abs() > 1e-6 * (1.0 + v.abs().max(exact.abs())) { Contrast::Differs } else { Contrast::Agrees },
            _ => rough(),
        };
    }
    let Some(quick) = numeric::integrate_check(&g, va, vb).or_else(|| trig_sub(true)) else {
        return rough();
    };
    let far = |p: f64, q: f64| (p - q).abs() > 1e-6 * (1.0 + p.abs().max(q.abs()));
    if !quick.is_finite() {
        return Contrast::Unknown;
    }
    if !far(quick, exact) {
        return Contrast::Agrees;
    }
    // Antes de dar por malo un resultado exacto, la cuadratura completa por otro camino.
    let fine = if va.is_finite() && vb.is_finite() {
        let m = va + (vb - va) * 0.381_966_011_250_105;
        numeric::integrate_numeric(&g, va, m)
            .zip(numeric::integrate_numeric(&g, m, vb))
            .map(|(p, q)| p + q)
            .or_else(|| trig_sub(false))
    } else {
        numeric::integrate_numeric(&g, va, vb)
    };
    match fine {
        Some(v) if v.is_finite() && !far(v, quick) => Contrast::Differs,
        _ => Contrast::Unknown,
    }
}

/// Puntos racionales de (lo, hi) donde se anula un denominador de la primitiva: ahí la
/// primitiva puede dar un salto aunque el integrando sea continuo (atan(√(1 − x²)/x) en 0).
fn antiderivative_breaks(big_f: &Expr, x: &Expr, xn: &str, lo: f64, hi: f64) -> Vec<BigRational> {
    fn walk(e: &Expr, x: &Expr, xn: &str, lo: f64, hi: f64, out: &mut Vec<BigRational>) {
        if e.free_of(x) {
            return;
        }
        if let Expr::Pow(base, n) = e {
            if n.as_num().is_some_and(|k| k.is_negative()) {
                if let Some(p) = Poly::from_expr(&expand(base), xn) {
                    let tol = 1e-12 * (1.0 + lo.abs().max(hi.abs()));
                    for r in p.rational_roots() {
                        let v = crate::num::rat_to_f64(&r);
                        if v > lo + tol && v < hi - tol && !out.contains(&r) {
                            out.push(r);
                        }
                    }
                }
            }
        }
        for o in e.operands() {
            walk(o, x, xn, lo, hi, out);
        }
    }
    let mut out = Vec::new();
    walk(big_f, x, xn, lo, hi, &mut out);
    out.sort();
    out
}

/// Regla de Barrow por trozos: parte el intervalo por los puntos donde la primitiva puede
/// saltar y en cada trozo toma los límites laterales de la primitiva.
fn definite_by_pieces(f: &Expr, x: &Expr, xn: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    let (va, vb) = numeric::approx(a).zip(numeric::approx(b))?;
    if !va.is_finite() || !vb.is_finite() || va == vb {
        return None;
    }
    let big_f = integrate(f, x)?;
    let breaks = antiderivative_breaks(&big_f, x, xn, va.min(vb), va.max(vb));
    if breaks.is_empty() || breaks.len() > 12 {
        return None;
    }
    let (start, end) = if va <= vb { (a, b) } else { (b, a) };
    let mut pts = vec![start.clone()];
    pts.extend(breaks.into_iter().map(|r| Expr::Num(Num::Rat(r))));
    pts.push(end.clone());
    let mut parts = Vec::new();
    for w in pts.windows(2) {
        let lo_v = limit(&big_f, xn, &w[0], Dir::Plus)?;
        let hi_v = limit(&big_f, xn, &w[1], Dir::Minus)?;
        if lo_v.contains_und() || hi_v.contains_und() || lo_v.is_infinite() || hi_v.is_infinite() {
            return None;
        }
        parts.push(sub(hi_v, lo_v));
    }
    let total = ratsimp_if_smaller(&add(parts));
    // Un límite que solo salió en decimal no vale como resultado exacto.
    if has_float(&total) && !(has_float(f) || has_float(a) || has_float(b)) {
        return None;
    }
    Some(if va <= vb { total } else { neg(total) })
}

fn has_float(e: &Expr) -> bool {
    matches!(e, Expr::Num(n) if n.is_float()) || e.operands().into_iter().any(has_float)
}

#[allow(clippy::result_unit_err)]
/// Integral definida. `Ok(valor)` exacto, o `Err(())` si no hay primitiva o la integral es
/// impropia con un polo dentro (se deja sin evaluar y se calcula en decimal si se pide).
///
/// El valor exacto se contrasta siempre con una cuadratura corta. Si no cuadra (una primitiva
/// con un salto dentro del intervalo), se vuelve a calcular partiendo por los saltos; y si aun
/// así no cuadra, se devuelve `Err(())`: mejor sin calcular que un valor exacto equivocado.
pub fn definite(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Expr, ()> {
    // Un polo de dentro se salta la regla de Barrow, y junto a él la cuadratura no decide: se mira
    // antes, y así tampoco se busca una primitiva que no hace falta.
    if let Expr::Sym(xn) = x {
        if let Some(v) = crate::polos::divergence(f, xn, a, b) {
            return Ok(v);
        }
    }
    // Lo que no sale por el camino normal se busca entre las integrales clásicas de tabla.
    let value = match definite_inner(f, x, a, b) {
        // Un límite de la primitiva que solo salió en decimal (y con pocas cifras) no vale.
        Ok(v) if !has_float(&v) || has_float(f) || has_float(a) || has_float(b) => v,
        _ => match crate::definidas::known(f, x, a, b) {
            Some(v) => v,
            None => {
                let v = crate::reloj::within(std::time::Duration::from_secs(8), || crate::definidas2::clever(f, x, a, b)).flatten().ok_or(())?;
                if !holds_with_values(f, x, a, b, &v) {
                    return Err(());
                }
                v
            }
        },
    };
    let Expr::Sym(xn) = x else { return Ok(value) };
    if contrast_definite(f, xn, a, b, &value) != Contrast::Differs {
        return Ok(value);
    }
    match definite_by_pieces(f, x, xn, a, b) {
        Some(v) if contrast_definite(f, xn, a, b, &v) == Contrast::Agrees => Ok(v),
        _ => Err(()),
    }
}

/// Con letras en la integral: ¿cuadra dándoles valores? (sin letras, que lo diga `definite`).
fn holds_with_values(f: &Expr, x: &Expr, a: &Expr, b: &Expr, value: &Expr) -> bool {
    let Expr::Sym(xn) = x else { return true };
    let mut names = Expr::List(vec![f.clone(), a.clone(), b.clone(), value.clone()]).symbols();
    names.retain(|s| s != xn && !matches!(s.as_str(), "pi" | "e" | "gamma_euler" | "catalan" | "inf" | "minf"));
    if names.is_empty() {
        return true;
    }
    let sets: [[(i64, i64); 4]; 4] = [[(27, 10), (13, 10), (8, 10), (5, 10)], [(4, 10), (3, 10), (7, 10), (2, 10)], [(13, 10), (27, 10), (19, 10), (4, 10)], [(7, 10), (5, 10), (3, 10), (9, 10)]];
    let mut seen = false;
    for set in sets {
        let put = |e: &Expr| names.iter().zip(set.iter().cycle()).fold(e.clone(), |e, (n, (p, q))| subst(&e, &Expr::sym(n), &Expr::frac(*p, *q)));
        match contrast_definite(&put(f), xn, &put(a), &put(b), &put(value)) {
            Contrast::Agrees => return true,
            Contrast::Differs => seen = true,
            Contrast::Unknown => {}
        }
    }
    !seen
}

#[allow(clippy::result_unit_err)]
/// La integral definida sin el contraste numérico de [`definite`].
pub(crate) fn definite_inner(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Expr, ()> {
    let Expr::Sym(xn) = x else { return Err(()) };
    if let Some(v) = known_improper(f, x, a, b) {
        return Ok(v);
    }
    // √(1 ± cos t) es √2·|cos(t/2)|: la primitiva con raíces salta donde se anula.
    if let Some(v) = half_angle(f, x).and_then(|g| definite_inner(&g, x, a, b).ok()) {
        return Ok(v);
    }
    // Racional par con denominador de grado alto en toda la recta: el doble de ∫₀^∞, que sale
    // por la fórmula de Euler (los residuos de 1/(x⁸ + 1) no acaban a tiempo).
    if a.is_sym("minf") && b.is_sym("inf") {
        let (_, d) = num_den(&together(f));
        if Poly::from_expr(&expand(&d), xn).is_some_and(|p| p.degree() >= 7) && crate::definidas::is_even(f, x) {
            if let Some(v) = known_improper(f, x, &Expr::int(0), b) {
                return Ok(simplify(&mul(vec![Expr::int(2), v])));
            }
        }
    }
    if let Some(v) = crate::complex::residue_definite(f, x, a, b) {
        return Ok(v);
    }
    let order = numeric::approx(a).zip(numeric::approx(b));
    // Integrales definidas con `abs(...)` en intervalos finitos: partimos en los ceros del interior.
    if contains_fun(f, &["abs", "sign", "signum"]) {
        if let Some((va, vb)) = order {
            if va != vb {
                if let Some(res) = definite_with_abs(f, x, xn, a, b, va, vb) {
                    return res;
                }
            }
        }
    }
    // Integrales definidas de funciones a trozos `if(cond, e1, e2)` en intervalos finitos.
    if contains_fun(f, &["if"]) {
        if let Some((va, vb)) = order {
            if va.is_finite() && vb.is_finite() && va != vb {
                if let Some(res) = definite_piecewise(f, x, xn, a, b, va, vb) {
                    return res;
                }
            }
        }
    }
    // Polos dentro del intervalo (denominador que se anula): no se sigue. Si el polo está en un
    // extremo, la integral es impropia y se calcula con el límite de la primitiva por dentro
    // (∫₀¹ 1/x = ∞: diverge; ∫₀¹ 1/√x = 2).
    let order = numeric::approx(a).zip(numeric::approx(b));
    if let Some((lo, hi)) = order {
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        let (_, d) = num_den(&together(f));
        if let Some(pd) = Poly::from_expr(&expand(&d), xn) {
            let cs: Vec<f64> = pd.c.iter().map(crate::num::rat_to_f64).collect();
            let tol = 1e-12 * (1.0 + lo.abs().max(hi.abs()));
            let mut inside: Vec<f64> = numeric::poly_roots(&cs).iter().filter(|r| r.1 == 0.0 && r.0 > lo + tol && r.0 < hi - tol && lo.is_finite() && hi.is_finite()).map(|r| r.0).collect();
            inside.sort_by(f64::total_cmp);
            inside.dedup_by(|p, q| (*p - *q).abs() < 1e-9);
            if !inside.is_empty() {
                // Polos racionales: se parte el intervalo por ellos (cada trozo es impropio en
                // un extremo). ∫₋₁¹ 1/x² = ∞; ∫₋₁¹ 1/x diverge (−∞ + ∞).
                let mut exact: Vec<BigRational> = pd.rational_roots().into_iter().filter(|r| {
                    let v = crate::num::rat_to_f64(r);
                    v > lo + tol && v < hi - tol
                }).collect();
                if exact.len() != inside.len() {
                    return Err(());
                }
                exact.sort();
                let (va, vb) = order.unwrap_or((lo, hi));
                let (start, end) = if va <= vb { (a, b) } else { (b, a) };
                let mut pts = vec![start.clone()];
                pts.extend(exact.into_iter().map(|r| Expr::Num(Num::Rat(r))));
                pts.push(end.clone());
                let mut parts = Vec::new();
                for w in pts.windows(2) {
                    parts.push(definite_inner(f, x, &w[0], &w[1])?);
                }
                let infinite: Vec<&Expr> = parts.iter().filter(|p| p.is_infinite()).collect();
                let total = if parts.iter().any(|p| p.contains_und()) {
                    Expr::und()
                } else if infinite.is_empty() {
                    ratsimp_if_smaller(&add(parts.clone()))
                } else if infinite.iter().all(|p| *p == infinite[0]) {
                    infinite[0].clone()
                } else {
                    Expr::und()
                };
                return Ok(if va <= vb {
                    total
                } else if total.is_infinite() {
                    neg_inf(&total)
                } else if total.contains_und() {
                    total
                } else {
                    neg(total)
                });
            }
        }
    }
    let big_f = integrate(f, x).ok_or(())?;
    // Si la primitiva usa tan(a·x + b) (p. ej. sustitución de Weierstrass tan(x/2)) y el intervalo
    // cruza un polo de tan(a·x + b) en π/2 + kπ, partimos el intervalo por esos polos para que
    // la regla de Barrow sume los saltos de ±π/2 correctamente.
    if let Some((va, vb)) = order {
        if va.is_finite() && vb.is_finite() && contains_fun(&big_f, &["tan"]) {
            {
                let splits = weierstrass_splits(&big_f, x, va.min(vb), va.max(vb)).ok_or(())?;
                if !splits.is_empty() {
                    let (start, end) = if va <= vb { (a, b) } else { (b, a) };
                    let mut pts = vec![start.clone()];
                    pts.extend(splits);
                    pts.push(end.clone());
                    let mut total_parts = Vec::new();
                    for w in pts.windows(2) {
                        let lo_v = limit(&big_f, xn, &w[0], Dir::Plus).ok_or(())?;
                        let hi_v = limit(&big_f, xn, &w[1], Dir::Minus).ok_or(())?;
                        if lo_v.contains_und() || hi_v.contains_und() || lo_v.is_infinite() || hi_v.is_infinite() {
                            return Err(());
                        }
                        total_parts.push(sub(hi_v, lo_v));
                    }
                    let total = ratsimp_if_smaller(&add(total_parts));
                    return Ok(if va <= vb { total } else { neg(total) });
                }
            }
        }
        // Primitiva con atan(…/denom) que salta en un polo interior (p. ej. 1/((1+x²)√(1−x²)) en [−1, 1]):
        // se parte directamente por los ceros racionales del denominador.
        if va.is_finite() && vb.is_finite() && contains_fun(&big_f, &["atan"]) && !antiderivative_breaks(&big_f, x, xn, va.min(vb), va.max(vb)).is_empty() {
            if let Some(total) = definite_by_pieces(f, x, xn, a, b) {
                return Ok(total);
            }
        }
    }
    // Por qué lado se llega a cada extremo (desde dentro del intervalo).
    let (dir_a, dir_b) = match order {
        Some((va, vb)) if va > vb => (Dir::Minus, Dir::Plus),
        Some(_) => (Dir::Plus, Dir::Minus),
        None => (Dir::Both, Dir::Both),
    };
    let at = |p: &Expr, side: Dir| -> Result<Expr, ()> {
        if p.is_infinite() {
            let dir = if p.is_sym("inf") { Dir::Minus } else { Dir::Plus };
            return limit(&big_f, xn, p, dir).filter(|v| !v.contains_und()).ok_or(());
        }
        let v = subst(&big_f, x, p);
        if v.contains_und() || v.is_infinite() {
            return limit(&big_f, xn, p, side).filter(|v| !v.contains_und() && (side != Dir::Both || !v.is_infinite())).ok_or(());
        }
        Ok(v)
    };
    let fb = at(b, dir_b)?;
    let fa = at(a, dir_a)?;
    if fb.is_infinite() || fa.is_infinite() {
        return Ok(if fb == fa { Expr::und() } else if fb.is_infinite() { fb } else { neg_inf(&fa) });
    }
    Ok(ratsimp_if_smaller(&sub(fb, fa)))
}

/// √(A ± A·cos u) y √(A ± A·sin u), con u de primer grado, escritos con el ángulo mitad.
fn half_angle(f: &Expr, x: &Expr) -> Option<Expr> {
    fn root(base: &Expr, x: &Expr) -> Option<Expr> {
        if base.free_of(x) || !contains_fun(base, &["sin", "cos"]) || contains_fun(base, &["tan", "log", "abs"]) {
            return None;
        }
        let shorter = crate::eval::trigsimp(base);
        let direct = simplify(&sqrt(shorter.clone()));
        if contains_fun(&direct, &["abs"]) && !matches!(&direct, Expr::Pow(..)) {
            // 1 − cos²x = sen²x
            return Some(direct);
        }
        one_wave(&expand(base), x).or_else(|| one_wave(&expand(&shorter), x)).or_else(|| one_wave(&expand(&crate::simplify::trigreduce(base)), x))
    }
    fn one_wave(base: &Expr, x: &Expr) -> Option<Expr> {
        let Expr::Add(terms) = base.clone() else { return None };
        let (k, wave): (Vec<Expr>, Vec<Expr>) = terms.into_iter().partition(|t| t.free_of(x));
        let (k, [wave]) = (add(k), wave.as_slice()) else { return None };
        let factors = if let Expr::Mul(v) = wave { v.clone() } else { vec![wave.clone()] };
        let (amp, trig): (Vec<Expr>, Vec<Expr>) = factors.into_iter().partition(|t| t.free_of(x));
        let [Expr::Fun(name, arg)] = trig.as_slice() else { return None };
        let [u] = arg.as_slice() else { return None };
        linear(u, x)?;
        let ratio = ratsimp(&div(mul(amp), k.clone()));
        let plus = if ratio.is_one() { true } else if ratio == Expr::int(-1) { false } else { return None };
        if numeric::approx(&k).is_some_and(|k| k <= 0.0) {
            return None;
        }
        let half = expand(&div(u.clone(), Expr::int(2)));
        let shifted = add(vec![half.clone(), div(Expr::pi(), Expr::int(4))]);
        // Sin pasar por `simplify`, que volvería a escribir el seno con el ángulo desplazado.
        let inner = match (name.as_str(), plus) {
            ("cos", true) => cos(half),
            ("cos", false) => sin(half),
            ("sin", true) => sin(shifted),
            ("sin", false) => cos(shifted),
            _ => return None,
        };
        Some(mul(vec![simplify(&sqrt(mul(vec![Expr::int(2), k]))), func("abs", vec![inner])]))
    }
    fn go(e: &Expr, x: &Expr, found: &mut bool) -> Expr {
        if let Expr::Pow(b, n) = e {
            let k = mul(vec![Expr::int(2), (**n).clone()]);
            if k.as_i64().is_some_and(|k| k > 0 && k % 2 == 1) {
                if let Some(r) = root(b, x) {
                    *found = true;
                    return pow(r, k);
                }
            }
        }
        if e.free_of(x) { e.clone() } else { e.map(|u| go(u, x, found)) }
    }
    if !contains_fun(f, &["sin", "cos"]) {
        return None;
    }
    let mut found = false;
    let g = go(f, x, &mut found);
    found.then(|| simplify(&g))
}

fn neg_inf(e: &Expr) -> Expr {
    if e.is_sym("inf") {
        Expr::minf()
    } else {
        Expr::inf()
    }
}

/// Parte ∫ₐᵇ f(x) dx cuando f contiene `abs(g(x))` o `sign(g(x))`, buscando los ceros de g en (a, b).
/// `None` si no es el caso (o hay letras) y `Some(Err)` si lo es y no se puede: seguir con la primitiva
/// daría un valor equivocado.
fn definite_with_abs(f: &Expr, x: &Expr, xn: &str, a: &Expr, b: &Expr, va: f64, vb: f64) -> Option<Result<Expr, ()>> {
    fn collect_abs(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Fun(n, args) if matches!(n.as_str(), "abs" | "sign" | "signum") && args.len() == 1 && !args[0].free_of(x) => {
                if !out.contains(&args[0]) {
                    out.push(args[0].clone());
                }
                collect_abs(&args[0], x, out);
            }
            _ => {
                for o in e.operands() {
                    collect_abs(o, x, out);
                }
            }
        }
    }
    let mut inners = Vec::new();
    collect_abs(f, x, &mut inners);
    if inners.is_empty() || inners.iter().any(|g| numeric::FastExpr::compile(g, &[xn]).is_none()) {
        return None;
    }
    let (lo, hi) = (va.min(vb), va.max(vb));
    // En un intervalo infinito, si no hay ondas, los ceros caen en un trozo.
    if !(lo.is_finite() && hi.is_finite()) && inners.iter().any(|g| crate::polos::turns(g, x, 0.0, 1.0) > 0.0) {
        return None;
    }
    // Se mira de cerca y, si el intervalo es infinito, también muy lejos (|x − 2000|/x³ de 1 a ∞).
    let window = |w: f64| (if lo.is_finite() { lo } else { hi.min(0.0) - w }, if hi.is_finite() { hi } else { lo.max(0.0) + w });
    let windows = if lo.is_finite() && hi.is_finite() { vec![(lo, hi)] } else { vec![window(1e3), window(1e9)] };
    let mut splits: Vec<(f64, Expr)> = Vec::new();
    for g in &inners {
        for (from, to) in &windows {
            match crate::polos::exact_zeros(g, xn, *from, *to) {
                Some(zeros) => splits.extend(zeros),
                None => return Some(Err(())),
            }
        }
    }
    splits.sort_by(|p, q| p.0.total_cmp(&q.0));
    splits.dedup_by(|p, q| (p.0 - q.0).abs() < 1e-8);
    let (start, end) = if va <= vb { (a, b) } else { (b, a) };
    let mut pts: Vec<(f64, Expr)> = vec![(lo, start.clone())];
    pts.extend(splits);
    pts.push((hi, end.clone()));
    fn resolve_abs(e: &Expr, x: &Expr, xn: &str, mid: f64) -> Option<Expr> {
        match e {
            Expr::Fun(n, args) if n == "abs" && args.len() == 1 && !args[0].free_of(x) => {
                let inner = resolve_abs(&args[0], x, xn, mid)?;
                let v = numeric::eval_at(&inner, xn, mid)?;
                Some(if v >= 0.0 { inner } else { neg(inner) })
            }
            Expr::Fun(n, args) if matches!(n.as_str(), "sign" | "signum") && args.len() == 1 && !args[0].free_of(x) => {
                let v = numeric::eval_at(&resolve_abs(&args[0], x, xn, mid)?, xn, mid)?;
                Some(Expr::int(if v > 0.0 { 1 } else if v < 0.0 { -1 } else { 0 }))
            }
            other => {
                let mut ok = true;
                let mapped = other.map(|u| match resolve_abs(u, x, xn, mid) {
                    Some(v) => v,
                    None => {
                        ok = false;
                        u.clone()
                    }
                });
                ok.then(|| simplify(&mapped))
            }
        }
    }
    let mut parts = Vec::new();
    for w in pts.windows(2) {
        let mid = match (w[0].0.is_finite(), w[1].0.is_finite()) {
            (true, true) => 0.5 * (w[0].0 + w[1].0),
            (true, false) => w[0].0 + 1.0,
            (false, true) => w[1].0 - 1.0,
            _ => 0.0,
        };
        let piece = resolve_abs(f, x, xn, mid)?;
        if contains_fun(&piece, &["abs"]) && !contains_fun(f, &["if"]) {
            return None;
        }
        match definite_inner(&piece, x, &w[0].1, &w[1].1) {
            Ok(v) => parts.push(v),
            Err(()) => return Some(Err(())),
        }
    }
    let total = ratsimp_if_smaller(&add(parts));
    Some(Ok(if va <= vb { total } else { neg(total) }))
}

/// Parte ∫ₐᵇ f(x) dx cuando f es una función a trozos `if(cond, e1, e2)`.
fn definite_piecewise(f: &Expr, x: &Expr, xn: &str, a: &Expr, b: &Expr, va: f64, vb: f64) -> Option<Result<Expr, ()>> {
    fn collect_breaks(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Fun(n, args) if n == "if" && args.len() >= 2 => {
                collect_cond_breaks(&args[0], x, out);
                for u in &args[1..] {
                    collect_breaks(u, x, out);
                }
            }
            _ => {
                for o in e.operands() {
                    collect_breaks(o, x, out);
                }
            }
        }
    }
    fn collect_cond_breaks(c: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        match c {
            Expr::Rel(_, l, r) => {
                let diff_e = sub((**l).clone(), (**r).clone());
                if !diff_e.free_of(x) && !out.contains(&diff_e) {
                    out.push(diff_e);
                }
            }
            Expr::Fun(_, args) => {
                for u in args {
                    collect_cond_breaks(u, x, out);
                }
            }
            _ => {}
        }
    }
    let (lo, hi) = (va.min(vb), va.max(vb));
    let tol = 1e-9 * (1.0 + lo.abs().max(hi.abs()));
    let (mut conds, mut splits) = (Vec::new(), Vec::new());
    collect_breaks(f, x, &mut conds);
    for g in conds.iter().filter(|g| numeric::FastExpr::compile(g, &[xn]).is_some()) {
        match crate::polos::exact_zeros(g, xn, lo, hi) {
            Some(zeros) => splits.extend(zeros),
            None => return Some(Err(())),
        }
    }
    splits.retain(|(v, _)| *v > lo + tol && *v < hi - tol);
    splits.sort_by(|p, q| p.0.total_cmp(&q.0));
    splits.dedup_by(|p, q| (p.0 - q.0).abs() < 1e-8);
    let (start, end) = if va <= vb { (a, b) } else { (b, a) };
    let mut pts = vec![(lo, start.clone())];
    pts.extend(splits);
    pts.push((hi, end.clone()));
    fn resolve_if(e: &Expr, xn: &str, mid: f64) -> Expr {
        match e {
            Expr::Fun(n, args) if n == "if" && args.len() >= 2 => match numeric::eval_cond(&args[0], &|s| (s == xn).then_some(mid)) {
                Some(true) => resolve_if(&args[1], xn, mid),
                Some(false) => args.get(2).map(|b| resolve_if(b, xn, mid)).unwrap_or(Expr::int(0)),
                None => e.clone(),
            },
            other => simplify(&other.map(|u| resolve_if(u, xn, mid))),
        }
    }
    let mut parts = Vec::new();
    for w in pts.windows(2) {
        let mid = 0.5 * (w[0].0 + w[1].0);
        let piece = resolve_if(f, xn, mid);
        if contains_fun(&piece, &["if"]) {
            return None;
        }
        match definite_inner(&piece, x, &w[0].1, &w[1].1) {
            Ok(v) => parts.push(v),
            Err(()) => return Some(Err(())),
        }
    }
    let total = ratsimp_if_smaller(&add(parts));
    Some(Ok(if va <= vb { total } else { neg(total) }))
}

/// Busca polos de `tan(c·x + d)` dentro de (lo, hi) para dividir la regla de Barrow.
fn weierstrass_splits(e: &Expr, x: &Expr, lo: f64, hi: f64) -> Option<Vec<Expr>> {
    fn find_tan(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Fun(n, args) if n == "tan" && args.len() == 1 && !args[0].free_of(x) => {
                out.push(args[0].clone());
            }
            _ => {
                for o in e.operands() {
                    find_tan(o, x, out);
                }
            }
        }
    }
    let mut args = Vec::new();
    find_tan(e, x, &mut args);
    let mut pts: Vec<(f64, Expr)> = Vec::new();
    let pi = std::f64::consts::PI;
    for arg in args {
        let Some((c, d)) = linear(&arg, x) else { continue };
        let (Some(cv), Some(dv)) = (numeric::approx(&c), numeric::approx(&d)) else { continue };
        if cv.abs() < 1e-12 {
            continue;
        }
        // c·x + d = π/2 + k·π  =>  x = (π/2 + k·π − d) / c
        let v1 = (cv * lo + dv - 0.5 * pi) / pi;
        let v2 = (cv * hi + dv - 0.5 * pi) / pi;
        let kmin = v1.min(v2).floor() as i64 - 1;
        let kmax = v1.max(v2).ceil() as i64 + 1;
        if kmax - kmin > 400 {
            return None;
        }
        for k in kmin..=kmax {
            let xk_val = ((k as f64 + 0.5) * pi - dv) / cv;
            if xk_val > lo + 1e-9 && xk_val < hi - 1e-9 {
                let num_pi = mul(vec![Expr::frac(2 * k + 1, 2), Expr::pi()]);
                let xk = simplify(&div(sub(num_pi, d.clone()), c.clone()));
                pts.push((xk_val, xk));
            }
        }
    }
    pts.sort_by(|p, q| p.0.total_cmp(&q.0));
    pts.dedup_by(|p, q| (p.0 - q.0).abs() < 1e-8);
    Some(pts.into_iter().map(|(_, e)| e).collect())
}

/// ¿Tiene fracciones o productos sin desarrollar que `ratsimp` podría simplificar?
fn needs_ratsimp(e: &Expr) -> bool {
    match e {
        Expr::Num(_) | Expr::Sym(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Plot(_) => false,
        // Una potencia de una suma también: 3·(x + 1)² − 3·x² se queda en 6·x + 3.
        Expr::Pow(b, n) => n.is_negative_term() || n.as_num().is_some_and(|k| k.is_negative()) || matches!(**b, Expr::Add(_)) || needs_ratsimp(b),
        Expr::Mul(fs) => fs.iter().any(|f| matches!(f, Expr::Add(_)) || needs_ratsimp(f)),
        Expr::Add(ts) => ts.iter().any(needs_ratsimp),
        Expr::Fun(_, a) | Expr::List(a) => a.iter().any(needs_ratsimp),
        Expr::Matrix(rows) => rows.iter().any(|r| r.iter().any(needs_ratsimp)),
        Expr::Rel(_, a, b) => needs_ratsimp(a) || needs_ratsimp(b),
    }
}

/// Simplifica con `ratsimp` solo si el resultado es más corto.
pub fn ratsimp_if_smaller(e: &Expr) -> Expr {
    if !needs_ratsimp(e) {
        return e.clone();
    }
    let r = ratsimp(e);
    if r.size() < e.size() {
        r
    } else {
        e.clone()
    }
}

// ---------------------------------------------------------------------------
// Límites
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir {
    Both,
    Plus,
    Minus,
}

#[derive(Clone, Debug, PartialEq)]
enum L {
    Fin(Expr),
    PInf,
    NInf,
    /// Acotada pero sin límite: oscila (sen x en ∞, cos(1/x) en 0). Multiplicada por algo
    /// que tiende a 0 da 0; sola, el límite no existe.
    Bounded,
    Und,
}

struct Lim<'a> {
    x: &'a Expr,
    xn: &'a str,
    /// Punto: finito o ±∞.
    at: Expr,
    dir: Dir,
}

/// Límite de `f` cuando `x` tiende a `a` (número, expresión, `inf` o `minf`).
///
/// Si el cálculo directo no sale, se prueba por el único lado en que la función es real
/// (x^x en 0) y, con productos de potencias de exponente variable, por el límite del exponente
/// ((1 + 1/n)^(n²)·e^(−n) = e^(n²·ln(1 + 1/n) − n) → e^(−1/2)).
pub fn limit(f: &Expr, x: &str, a: &Expr, dir: Dir) -> Option<Expr> {
    let xe = Expr::sym(x);
    let expanded;
    let f = if a.is_sym("inf") && contains_fun(f, &["harmonic"]) {
        expanded = harmonic_asymptotic(f, &xe);
        &expanded
    } else {
        f
    };
    // Los caminos de reserva solo se prueban en la llamada de fuera: dentro de un cálculo más
    // largo, un límite que no sale tiene que fallar rápido.
    let depth = LIMIT_DEPTH.with(|d| d.get());
    let _level = crate::reloj::Level::enter(&LIMIT_DEPTH);
    // ln(A + eᵘ) con u → ∞ es u + ln(1 + A·e^(−u)): sin esto, (ln(1 + eˣ) − x)·eˣ no acababa.
    let tamed;
    let f = if depth == 0 && (a.is_sym("inf") || a.is_sym("minf")) && contains_fun(f, &["log"]) {
        tamed = dominant_logs(f, &xe, a);
        &tamed
    } else {
        f
    };
    // Con una singularidad esencial en el punto (e^(−1/x²)/x¹⁰⁰), x = a ± 1/t con t → ∞.
    let by_inverse = || {
        let side = |s: i64| {
            let g = simplify(&subst(f, &xe, &add(vec![a.clone(), mul(vec![Expr::int(s), pow(xe.clone(), Expr::int(-1))])])));
            limit_core(&g, x, &Expr::inf(), Dir::Minus)
        };
        match dir {
            Dir::Plus => side(1),
            Dir::Minus => side(-1),
            Dir::Both => side(1).filter(|r| side(-1).as_ref() == Some(r)),
        }
    };
    let finite = depth == 0 && numeric::approx(a).is_some_and(|v| v.is_finite());
    if finite && essential_at(f, &xe, a) {
        if let Some(v) = by_inverse() {
            return Some(v);
        }
    }
    let direct = limit_core(f, x, a, dir);
    if direct.is_some() || depth > 0 {
        return direct;
    }
    let mut out = None;
    if dir == Dir::Both {
        out = only_real_side(f, x, a).and_then(|side| limit_core(f, x, a, side));
    }
    if out.is_none() {
        out = exponent_limit(f, &xe, x, a, dir);
    }
    out
}

/// c·x^r·(ln x)^s·e^(p(x)) con p un polinomio, en ±∞: manda la exponencial (x¹⁰⁰/e^(x²) → 0 sin
/// derivar cien veces).
fn exponential_wins(f: &Expr, x: &Expr, a: &Expr) -> Option<Expr> {
    let up = a.is_sym("inf");
    if !up && !a.is_sym("minf") {
        return None;
    }
    let Expr::Mul(fs) = f else { return None };
    let (mut p, mut sign) = (Vec::new(), 1.0f64);
    for u in fs {
        let (b, k) = match u {
            Expr::Pow(b, k) => ((**b).clone(), (**k).clone()),
            o => (o.clone(), Expr::int(1)),
        };
        if u.free_of(x) {
            sign *= numeric::approx(u).filter(|v| *v != 0.0)?.signum();
        } else if b.is_sym("e") {
            p.push(k);
        } else if k.is_num() && (b == *x || up && matches!(&b, Expr::Fun(n, v) if n == "log" && v[0] == *x)) {
            if !up {
                // (−∞)^k: hace falta k entero para saber el signo.
                sign *= if k.as_i64()? % 2 == 0 { 1.0 } else { -1.0 };
            }
        } else {
            return None;
        }
    }
    let c = coeffs(&expand(&add(p)), x).filter(|c| c.len() > 1)?;
    let mut lead = numeric::approx(c.last()?).filter(|v| *v != 0.0)?;
    if !up && c.len() % 2 == 0 {
        lead = -lead;
    }
    Some(if lead < 0.0 { Expr::int(0) } else if sign > 0.0 { Expr::inf() } else { Expr::minf() })
}

/// ¿Hay un e^u con u racional que se va a infinito en `a`?
fn essential_at(e: &Expr, x: &Expr, a: &Expr) -> bool {
    match e {
        Expr::Pow(b, k) if b.is_sym("e") && !k.free_of(x) => {
            let (n, d) = num_den(&together(k));
            coeffs(&expand(&n), x).is_some() && coeffs(&expand(&d), x).is_some_and(|c| c.len() > 1) && simplify(&subst(&d, x, a)).is_zero()
        }
        Expr::Add(v) | Expr::Mul(v) | Expr::Fun(_, v) => v.iter().any(|u| essential_at(u, x, a)),
        Expr::Pow(b, k) => essential_at(b, x, a) || essential_at(k, x, a),
        _ => false,
    }
}

/// ln(c·eᵘ + A) → u + ln(c + A·e^(−u)) cuando u es lineal en x y crece hacia `a`.
fn dominant_logs(e: &Expr, x: &Expr, a: &Expr) -> Expr {
    let toward = if a.is_sym("inf") { 1.0 } else { -1.0 };
    if let Expr::Fun(n, v) = e {
        if let (true, Some(Expr::Add(ts))) = (n == "log", v.first()) {
            let grow = |t: &Expr| -> Option<(f64, Expr)> {
                let fs = match t {
                    Expr::Mul(v) => v.clone(),
                    o => vec![o.clone()],
                };
                fs.iter().find_map(|u| match u {
                    Expr::Pow(b, k) if b.is_sym("e") => {
                        let s = numeric::approx(&linear(k, x)?.0)? * toward;
                        (s > 0.0).then(|| (s, (**k).clone()))
                    }
                    _ => None,
                })
            };
            if let Some((_, u)) = ts.iter().filter_map(grow).max_by(|p, q| p.0.total_cmp(&q.0)) {
                let back = exp(neg(u.clone()));
                let inner = add(ts.iter().map(|t| simplify(&mul(vec![t.clone(), back.clone()]))).collect());
                return add(vec![u, ln(inner)]);
            }
        }
    }
    simplify(&e.map(|u| dominant_logs(u, x, a)))
}

thread_local! {
    static LIMIT_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// ¿Es `u` positiva cerca de `a` por los lados por los que se toma el límite?
fn positive_near(u: &Expr, x: &str, a: &Expr, dir: Dir) -> bool {
    let points: Vec<f64> = if a.is_sym("inf") {
        vec![1e3, 1e5]
    } else if a.is_sym("minf") {
        vec![-1e3, -1e5]
    } else {
        let Some(va) = numeric::approx(a).filter(|v| v.is_finite()) else { return false };
        let step = |d: f64| d * (1.0 + va.abs());
        let right = [va + step(1e-3), va + step(1e-5)];
        let left = [va - step(1e-3), va - step(1e-5)];
        match dir {
            Dir::Plus => right.to_vec(),
            Dir::Minus => left.to_vec(),
            Dir::Both => [right, left].concat(),
        }
    };
    points.iter().all(|t| numeric::eval_at(u, x, *t).is_some_and(|v| v > 0.0))
}

/// Hₙ = ln n + γ + 1/(2n) − 1/(12n²) + 1/(120n⁴) + O(1/n⁶), para los límites en +∞.
fn harmonic_asymptotic(e: &Expr, x: &Expr) -> Expr {
    match e {
        Expr::Fun(name, args) if name == "harmonic" && args.len() == 1 && !args[0].free_of(x) => {
            let u = harmonic_asymptotic(&args[0], x);
            let term = |p: i64, q: i64, k: i64| mul(vec![Expr::frac(p, q), pow(u.clone(), Expr::int(-k))]);
            add(vec![ln(u.clone()), Expr::sym("gamma_euler"), term(1, 2, 1), term(-1, 12, 2), term(1, 120, 4)])
        }
        other => simplify(&other.map(|u| harmonic_asymptotic(u, x))),
    }
}

/// El lado por el que `f` es real cerca de `a`, si solo lo es por uno.
fn only_real_side(f: &Expr, x: &str, a: &Expr) -> Option<Dir> {
    let va = numeric::approx(a).filter(|v| v.is_finite())?;
    let real = |sign: f64| [1e-2, 1e-4, 1e-6].iter().all(|d| numeric::eval_at(f, x, va + sign * d * (1.0 + va.abs())).is_some_and(|v| v.is_finite()));
    let none = |sign: f64| [1e-2, 1e-4, 1e-6].iter().all(|d| numeric::eval_at(f, x, va + sign * d * (1.0 + va.abs())).is_none_or(|v| !v.is_finite()));
    if real(1.0) && none(-1.0) {
        Some(Dir::Plus)
    } else if real(-1.0) && none(1.0) {
        Some(Dir::Minus)
    } else {
        None
    }
}

/// Producto de potencias con exponente variable: e^(límite de Σ exponente·ln base).
fn exponent_limit(f: &Expr, xe: &Expr, x: &str, a: &Expr, dir: Dir) -> Option<Expr> {
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        Expr::Pow(..) => vec![f.clone()],
        _ => return None,
    };
    let mut variable = false;
    let mut terms = Vec::new();
    for u in &fs {
        // ln de una base que no es positiva por ese lado no vale (z·e^(1/z) en 0 no tiene límite).
        let base = match u {
            Expr::Pow(b, _) if !b.is_sym("e") => Some(&**b),
            Expr::Pow(..) => None,
            other => Some(other),
        };
        if base.is_some_and(|b| !b.free_of(xe) && !positive_near(b, x, a, dir)) {
            return None;
        }
        match u {
            Expr::Pow(b, e) if !e.free_of(xe) => {
                variable = true;
                terms.push(if b.is_sym("e") { (**e).clone() } else { mul(vec![(**e).clone(), ln((**b).clone())]) });
            }
            _ if u.free_of(xe) => {
                if !numeric::approx(u).is_some_and(|v| v > 0.0) {
                    return None;
                }
                terms.push(ln(u.clone()));
            }
            Expr::Pow(b, e) => terms.push(mul(vec![(**e).clone(), ln((**b).clone())])),
            _ => terms.push(ln(u.clone())),
        }
    }
    if !variable {
        return None;
    }
    let l = limit_core(&add(terms), x, a, dir)?;
    if l.contains_und() {
        None
    } else if l.is_sym("inf") {
        Some(Expr::inf())
    } else if l.is_sym("minf") {
        Some(Expr::int(0))
    } else {
        Some(simplify(&exp(l)))
    }
}

/// El límite sin los caminos de reserva de [`limit`]: para quien necesita el límite por los
/// dos lados de verdad (series de Taylor, residuos).
pub(crate) fn limit_core(f: &Expr, x: &str, a: &Expr, dir: Dir) -> Option<Expr> {
    let xe = Expr::sym(x);
    let dir = if a.is_sym("inf") {
        Dir::Minus
    } else if a.is_sym("minf") {
        Dir::Plus
    } else {
        dir
    };
    let ctx = Lim { x: &xe, xn: x, at: a.clone(), dir };
    let side = match dir {
        Dir::Plus => 1,
        Dir::Minus => -1,
        Dir::Both => 0,
    };
    // Funciones a trozos `if(...)` o valor absoluto: resolvemos por cada lado del punto.
    if contains_fun(f, &["if"]) {
        return limit_piecewise(f, x, a, dir);
    }
    if contains_fun(f, &["abs"]) {
        if let Some(v) = limit_with_abs(f, x, a, dir) {
            return Some(v);
        }
    }
    // Límites con sumatorios dentro (sumas de Riemann, sumas parciales, Stolz-Cesàro).
    if a.is_sym("inf") && contains_fun(f, &["sum"]) {
        if let Some(v) = limit_with_sum(f, &xe) {
            return Some(v);
        }
    }
    if let Some(v) = exponential_wins(f, &xe, a) {
        return Some(v);
    }
    // (1 + 1/n)ⁿ y parecidos: con series (L'Hôpital haría derivadas cada vez más grandes).
    if crate::series::has_variable_power(f, &xe) {
        if let Some(v) = crate::series::limit(f, x, a, side) {
            return Some(v);
        }
    }
    match ctx.lim(f, 0) {
        L::Fin(v) => Some(simplify(&v)),
        L::PInf => Some(Expr::inf()),
        L::NInf => Some(Expr::minf()),
        // Oscila: no hay límite (si los números lo confirman).
        L::Bounded => {
            if ctx.oscillates(f) {
                Some(Expr::und())
            } else {
                ctx.numeric_guess(f)
            }
        }
        L::Und => ctx
            .ratio_test(f)
            .or_else(|| ctx.stirling_limit(f))
            .or_else(|| crate::series::limit(f, x, a, side))
            .or_else(|| ctx.numeric_guess(f)),
    }
}

/// Límite de una expresión con `if(cond, a, b)` eligiendo la rama activa a cada lado.
fn limit_piecewise(f: &Expr, x: &str, a: &Expr, dir: Dir) -> Option<Expr> {
    fn resolve_side(e: &Expr, x: &str, probe: f64) -> Expr {
        match e {
            Expr::Fun(n, args) if n == "if" && args.len() >= 2 => match numeric::eval_cond(&args[0], &|s| (s == x).then_some(probe)) {
                Some(true) => resolve_side(&args[1], x, probe),
                Some(false) => args.get(2).map(|b| resolve_side(b, x, probe)).unwrap_or(Expr::Bool(false)),
                None => e.clone(),
            },
            other => simplify(&other.map(|u| resolve_side(u, x, probe))),
        }
    }
    let probe_for = |side: f64| -> Option<f64> {
        if a.is_sym("inf") {
            Some(1e6)
        } else if a.is_sym("minf") {
            Some(-1e6)
        } else {
            let av = numeric::approx(a)?;
            Some(av + side * 1e-6 * (1.0 + av.abs()))
        }
    };
    if dir == Dir::Both && !a.is_infinite() {
        let lp = limit_piecewise(f, x, a, Dir::Plus)?;
        let lm = limit_piecewise(f, x, a, Dir::Minus)?;
        if lp == lm || crate::poly::same(&lp, &lm) {
            return Some(lp);
        }
        return Some(Expr::und());
    }
    let side = if dir == Dir::Minus { -1.0 } else { 1.0 };
    let p = probe_for(side)?;
    let branch = resolve_side(f, x, p);
    if contains_fun(&branch, &["if"]) {
        return None;
    }
    limit(&branch, x, a, dir)
}

/// Resuelve `abs(u)` por cada lado del punto según el signo de `u` cerca de `a`.
fn limit_with_abs(f: &Expr, x: &str, a: &Expr, dir: Dir) -> Option<Expr> {
    let xe = Expr::sym(x);
    let ctx = Lim { x: &xe, xn: x, at: a.clone(), dir };
    fn strip_abs(e: &Expr, ctx: &Lim<'_>, changed: &mut bool) -> Expr {
        match e {
            Expr::Fun(n, args) if n == "abs" && args.len() == 1 && !args[0].free_of(ctx.x) => {
                let inner = strip_abs(&args[0], ctx, changed);
                if let Some(s) = ctx.sign_near(&inner) {
                    *changed = true;
                    return if s > 0.0 { inner } else { neg(inner) };
                }
                func("abs", vec![inner])
            }
            other => simplify(&other.map(|u| strip_abs(u, ctx, changed))),
        }
    }
    if dir == Dir::Both && !a.is_infinite() {
        let mut c1 = false;
        let ctx_p = Lim { x: &xe, xn: x, at: a.clone(), dir: Dir::Plus };
        let ctx_m = Lim { x: &xe, xn: x, at: a.clone(), dir: Dir::Minus };
        let fp = strip_abs(f, &ctx_p, &mut c1);
        let mut c2 = false;
        let fm = strip_abs(f, &ctx_m, &mut c2);
        if !c1 && !c2 {
            return None;
        }
        // Si los dos lados dan la misma expresión sin abs, seguimos sin dividir.
        if fp == fm {
            return limit(&fp, x, a, Dir::Both);
        }
        let lp = limit(&fp, x, a, Dir::Plus)?;
        let lm = limit(&fm, x, a, Dir::Minus)?;
        return Some(if lp == lm || crate::poly::same(&lp, &lm) { lp } else { Expr::und() });
    }
    let mut changed = false;
    let stripped = strip_abs(f, &ctx, &mut changed);
    if !changed {
        return None;
    }
    limit(&stripped, x, a, dir)
}

/// Límites en +∞ con `sum(...)` dentro:
/// 1) `lim_{n→∞} sum(a_k, k, a, n) = sum(a_k, k, a, inf)`
/// 2) Sumas de Riemann: `lim_{n→∞} (b−a)/n · sum(f(a + k(b−a)/n), k, lo, c·n + d) = ∫₀ᶜ h(t) dt`
/// 3) Criterio de Stolz-Cesàro: `lim_{n→∞} sum(a_k, k, k0, n) / b(n) = lim_{n→∞} a_{n+1} / (b(n+1) − b(n))`.
fn limit_with_sum(f: &Expr, n: &Expr) -> Option<Expr> {
    let Expr::Sym(nn) = n else { return None };
    // Extrae factor externo * sum(body, k, lo, hi)
    let (outer, body, k, lo, hi) = match f {
        Expr::Fun(name, a) if name == "sum" && a.len() == 4 => (Expr::int(1), a[0].clone(), a[1].clone(), a[2].clone(), a[3].clone()),
        Expr::Mul(fs) => {
            let idx = fs.iter().position(|u| matches!(u, Expr::Fun(name, a) if name == "sum" && a.len() == 4))?;
            let Expr::Fun(_, a) = &fs[idx] else { return None };
            let rest: Vec<Expr> = fs.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, u)| u.clone()).collect();
            (mul(rest), a[0].clone(), a[1].clone(), a[2].clone(), a[3].clone())
        }
        _ => return None,
    };
    let Expr::Sym(kn) = &k else { return None };
    // 1) Serie infinita si outer no depende de n, body no depende de n y hi = c·n + d con c > 0
    if outer.free_of(n) && body.free_of(n) && lo.free_of(n) {
        if let Some((c, _)) = linear(&hi, n) {
            if numeric::approx(&c).is_some_and(|v| v > 0.0) {
                if let Some(s) = sum(&body, kn, &lo, &Expr::inf()) {
                    return Some(simplify(&mul(vec![outer, s])));
                }
            }
        }
    }
    // 2) Stolz-Cesàro: sum(a_k, k, k0, n) / b(n) con b(n) → +∞ y a_k independiente de n.
    if body.free_of(n) && lo.free_of(n) && hi == *n {
        let (num_o, den_o) = num_den(&outer);
        if num_o.free_of(n) && !den_o.free_of(n) && limit(&den_o, nn, &Expr::inf(), Dir::Both) == Some(Expr::inf()) {
            let n1 = add(vec![n.clone(), Expr::int(1)]);
            let a_next = subst(&body, &k, &n1);
            let db = sub(subst(&den_o, n, &n1), den_o);
            let q = simplify(&mul(vec![num_o, div(a_next, db)]));
            if let Some(v) = limit(&q, nn, &Expr::inf(), Dir::Both) {
                if !v.contains_und() {
                    return Some(v);
                }
            }
        }
    }
    // 3) Suma de Riemann: hi = c·n + d (c > 0), lo constante; sustituimos k = t·n y multiplicamos por n.
    if lo.free_of(n) {
        if let Some((c, _)) = linear(&hi, n) {
            if numeric::approx(&c).is_some_and(|v| v > 0.0) {
                let t = Expr::sym("§rt");
                let full = mul(vec![outer.clone(), body.clone()]);
                let scaled = ratsimp(&mul(vec![n.clone(), subst(&full, &k, &mul(vec![t.clone(), n.clone()]))]));
                let integrand = if scaled.free_of(n) {
                    Some(scaled)
                } else {
                    limit(&scaled, nn, &Expr::inf(), Dir::Both).filter(|v| v.free_of(n) && !v.is_zero() && !v.contains_und() && !v.is_infinite())
                };
                if let Some(h) = integrand {
                    if let Ok(val) = definite(&h, &t, &Expr::int(0), &c) {
                        if !val.contains_und() {
                            return Some(val);
                        }
                    }
                }
            }
        }
    }
    None
}

impl Lim<'_> {
    /// Puntos de prueba cerca del límite, por el lado que toca.
    fn probes(&self, side: f64) -> Vec<f64> {
        // En ±∞, mezclando pares e impares: (−1)ⁿ no se confunde con 1.
        if self.at.is_sym("inf") {
            return vec![1e3 + 1.0, 1e5, 1e7 + 1.0];
        }
        if self.at.is_sym("minf") {
            return vec![-1e3 - 1.0, -1e5, -1e7 - 1.0];
        }
        let a = numeric::approx(&self.at).unwrap_or(0.0);
        [1e-3, 1e-5, 1e-7].iter().map(|h| a + side * h * (1.0 + a.abs())).collect()
    }

    fn sides(&self) -> Vec<f64> {
        match self.dir {
            Dir::Plus => vec![1.0],
            Dir::Minus => vec![-1.0],
            Dir::Both => vec![1.0, -1.0],
        }
    }

    /// Signo de `e` al acercarse (para un denominador que tiende a 0). `None` si cambia.
    fn sign_near(&self, e: &Expr) -> Option<f64> {
        let mut sign = None;
        for side in self.sides() {
            for p in self.probes(side) {
                let v = numeric::eval_at(e, self.xn, p)?;
                if v == 0.0 || !v.is_finite() {
                    return None;
                }
                let s = v.signum();
                match sign {
                    None => sign = Some(s),
                    Some(t) if t != s => return None,
                    _ => {}
                }
            }
        }
        sign
    }

    /// Cada lado tiene un signo fijo, pero distinto del otro (1/x en 0).
    fn sides_disagree(&self, e: &Expr) -> bool {
        if self.dir != Dir::Both {
            return false;
        }
        let side_sign = |side: f64| -> Option<f64> {
            let vals: Vec<f64> = self.probes(side).iter().map(|p| numeric::eval_at(e, self.xn, *p)).collect::<Option<_>>()?;
            let s = vals[0].signum();
            (vals.iter().all(|v| v.signum() == s && *v != 0.0)).then_some(s)
        };
        matches!((side_sign(1.0), side_sign(-1.0)), (Some(a), Some(b)) if a != b)
    }

    /// ¿Sigue moviéndose arriba y abajo al acercarse? (sen(1/x) en 0, sen x en ∞)
    fn oscillates(&self, f: &Expr) -> bool {
        for side in self.sides() {
            let pts: Vec<f64> = if self.at.is_sym("inf") || self.at.is_sym("minf") {
                // Enteros (también vale para sucesiones como (−1)ⁿ).
                let s = if self.at.is_sym("inf") { 1.0 } else { -1.0 };
                (0..60).map(|j| s * (100.0 * 1.31f64.powi(j)).round()).collect()
            } else {
                let a = numeric::approx(&self.at).unwrap_or(0.0);
                (0..60).map(|j| a + side * 1e-2 * 0.83f64.powi(j) * (1.0 + a.abs())).collect()
            };
            let vals: Vec<f64> = pts.iter().filter_map(|p| numeric::eval_at(f, self.xn, *p)).filter(|v| v.is_finite()).collect();
            if vals.len() < 30 {
                return false;
            }
            let tail = &vals[vals.len() / 2..];
            let (lo, hi) = tail.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            if hi - lo > 1e-3 * (1.0 + hi.abs().max(lo.abs())) {
                return true;
            }
        }
        false
    }

    /// Sustitución asintótica de Stirling: u! ~ √(2πu) · u^u · e^(−u) para límites en +∞.
    fn stirling_limit(&self, f: &Expr) -> Option<Expr> {
        if !self.at.is_sym("inf") || !contains_fun(f, &["factorial", "binomial", "gamma"]) {
            return None;
        }
        // binomial(a, b) = a!/(b!·(a − b)!) y Γ(u) = (u − 1)!, para que entren en la sustitución.
        fn to_factorials(e: &Expr, x: &Expr) -> Expr {
            let fact = |u: Expr| func("factorial", vec![u]);
            match e {
                Expr::Fun(name, args) if name == "binomial" && args.len() == 2 && !e.free_of(x) => {
                    let (a, b) = (to_factorials(&args[0], x), to_factorials(&args[1], x));
                    div(fact(a.clone()), mul(vec![fact(b.clone()), fact(simplify(&sub(a, b)))]))
                }
                Expr::Fun(name, args) if name == "gamma" && args.len() == 1 && !e.free_of(x) => fact(simplify(&sub(to_factorials(&args[0], x), Expr::int(1)))),
                other => simplify(&other.map(|u| to_factorials(u, x))),
            }
        }
        let rewritten = to_factorials(f, self.x);
        let f = &rewritten;
        fn expand_stirling(e: &Expr, x: &Expr, replaced: &mut bool) -> Expr {
            match e {
                Expr::Fun(name, args) if name == "factorial" && args.len() == 1 && !args[0].free_of(x) => {
                    if let Some((c, d)) = linear(&args[0], x) {
                        if numeric::approx(&c).is_some_and(|v| v > 0.0) {
                            *replaced = true;
                            // Γ(c·x + d + 1) ~ √(2π)·(c·x)^(c·x + d + 1/2)·e^(−c·x), con
                            // (c·x)^(c·x) = c^(c·x)·x^(c·x) para que potencias como 4^n y (2n)! se
                            // cancelen exactamente; el desplazamiento d solo deja (c·x)^d.
                            let cx = mul(vec![c.clone(), x.clone()]);
                            return mul(vec![
                                sqrt(mul(vec![Expr::int(2), Expr::pi(), cx.clone()])),
                                pow(pow(c.clone(), c.clone()), x.clone()),
                                pow(x.clone(), cx.clone()),
                                pow(cx.clone(), d.clone()),
                                exp(neg(cx)),
                            ]);
                        }
                    }
                    e.clone()
                }
                Expr::Pow(b, n) => {
                    let sb = expand_stirling(b, x, replaced);
                    let sn = expand_stirling(n, x, replaced);
                    let flat_pow = |base: Expr, exp_e: Expr| -> Expr {
                        if let Expr::Pow(inner_b, inner_e) = base {
                            pow(*inner_b, simplify(&mul(vec![*inner_e, exp_e])))
                        } else {
                            pow(base, exp_e)
                        }
                    };
                    // Distribuye potencias sobre productos positivos de Stirling para cancelar factores.
                    if let Expr::Mul(fs) = &sb {
                        if *replaced {
                            return simplify(&mul(fs.iter().map(|u| flat_pow(u.clone(), sn.clone())).collect()));
                        }
                    }
                    flat_pow(sb, sn)
                }
                other => simplify(&other.map(|u| expand_stirling(u, x, replaced))),
            }
        }
        let mut replaced = false;
        let g = simplify(&expand_stirling(f, self.x, &mut replaced));
        if !replaced || contains_fun(&g, &["factorial"]) {
            return None;
        }
        limit(&g, self.xn, &self.at, self.dir)
    }

    /// Criterio del cociente para sucesiones en ∞ (con factoriales o potencias n^n): si
    /// a(n+1)/a(n) tiende a r < 1 la sucesión (de signo fijo) tiende a 0; si r > 1, a ±∞.
    fn ratio_test(&self, f: &Expr) -> Option<Expr> {
        if !self.at.is_sym("inf") || !(contains_fun(f, &["factorial"]) || has_exp(f, self.x)) {
            return None;
        }
        let next = subst(f, self.x, &add(vec![self.x.clone(), Expr::int(1)]));
        let r = simplify(&div(next, f.clone()));
        let rl = match self.lim(&r, 1) {
            L::Fin(v) => numeric::approx(&v)?,
            L::PInf => f64::INFINITY,
            _ => return None,
        };
        // Signo fijo de la sucesión (se mira en unos cuantos términos).
        let signs: Vec<f64> = [8.0, 12.0, 17.0, 25.0].iter().filter_map(|n| numeric::eval_at(f, self.xn, *n)).filter(|v| v.is_finite() && *v != 0.0).map(f64::signum).collect();
        if signs.len() < 3 || signs.iter().any(|s| *s != signs[0]) {
            return None;
        }
        if rl.abs() < 1.0 - 1e-9 {
            Some(Expr::int(0))
        } else if rl > 1.0 + 1e-9 {
            Some(if signs[0] > 0.0 { Expr::inf() } else { Expr::minf() })
        } else {
            None
        }
    }

    fn numeric_guess(&self, f: &Expr) -> Option<Expr> {
        let mut results = Vec::new();
        for side in self.sides() {
            let vals: Vec<f64> = self.probes(side).iter().filter_map(|p| numeric::eval_at(f, self.xn, *p)).collect();
            if vals.len() < 3 {
                return None;
            }
            let (v1, v2) = (vals[1], vals[2]);
            if v2.abs() > 1e6 && v2.abs() > 10.0 * v1.abs() && v1.signum() == v2.signum() {
                results.push(if v2 > 0.0 { f64::INFINITY } else { f64::NEG_INFINITY });
            } else if (v1 - v2).abs() <= 1e-4 * (1.0 + v2.abs()) {
                results.push(v2);
            } else {
                return None;
            }
        }
        let first = results[0];
        // Con infinitos no vale restar (∞ − (−∞) no es mayor que una tolerancia infinita):
        // +∞ por un lado y −∞ por el otro, como tan x en π/2, es que no hay límite.
        let same = |r: f64| if r.is_infinite() || first.is_infinite() { r == first } else { (r - first).abs() <= 1e-4 * (1.0 + first.abs()) };
        if results.iter().any(|r| !same(*r)) {
            return Some(Expr::und());
        }
        Some(if first == f64::INFINITY {
            Expr::inf()
        } else if first == f64::NEG_INFINITY {
            Expr::minf()
        } else {
            // Redondea a un racional sencillo si lo parece.
            let r = (first * 1e6).round() / 1e6;
            Expr::float(r)
        })
    }

    fn lim(&self, e: &Expr, depth: u32) -> L {
        if depth > 14 {
            return L::Und;
        }
        if e.free_of(self.x) {
            return match e {
                Expr::Sym(s) if s == "inf" => L::PInf,
                Expr::Sym(s) if s == "minf" => L::NInf,
                _ => L::Fin(e.clone()),
            };
        }
        if e == self.x {
            return match &self.at {
                Expr::Sym(s) if s == "inf" => L::PInf,
                Expr::Sym(s) if s == "minf" => L::NInf,
                a => L::Fin(a.clone()),
            };
        }
        // Cocientes
        let (n, d) = num_den(e);
        if !d.is_one() && !d.free_of(self.x) {
            return self.quotient(&n, &d, depth);
        }
        match e {
            Expr::Add(t) => {
                let mut fin = Vec::new();
                let (mut p, mut m) = (false, false);
                let mut bounded = 0;
                for u in t {
                    match self.lim(u, depth + 1) {
                        L::Fin(v) if v.contains_und() => return self.retry_together(e, depth),
                        L::Fin(v) => fin.push(v),
                        L::PInf => p = true,
                        L::NInf => m = true,
                        L::Bounded => bounded += 1,
                        L::Und => return self.retry_together(e, depth),
                    }
                }
                match (p, m) {
                    (true, true) => self.retry_together(e, depth),
                    (true, false) => L::PInf,
                    (false, true) => L::NInf,
                    // Partes acotadas y lo demás con límite: acotada (si de verdad oscila o no,
                    // lo dicen al final los números: sen² + cos² no oscila).
                    _ if bounded > 0 => L::Bounded,
                    _ => L::Fin(add(fin)),
                }
            }
            Expr::Mul(fs) => {
                let mut fin = Vec::new();
                let mut infs: Vec<(Expr, f64)> = Vec::new();
                let mut zeros: Vec<Expr> = Vec::new();
                let mut fin_factors = Vec::new();
                let mut bounded = false;
                for u in fs {
                    match self.lim(u, depth + 1) {
                        L::Fin(v) if v.contains_und() => return L::Und,
                        L::Fin(v) => {
                            if is_zero_value(&v) {
                                zeros.push(u.clone());
                            } else {
                                fin_factors.push(u.clone());
                            }
                            fin.push(v);
                        }
                        L::PInf => infs.push((u.clone(), 1.0)),
                        L::NInf => infs.push((u.clone(), -1.0)),
                        L::Bounded => bounded = true,
                        L::Und => return L::Und,
                    }
                }
                if bounded {
                    // Acotada por algo que tiende a 0 da 0 (x·sen(1/x) en 0).
                    return if !infs.is_empty() {
                        L::Und
                    } else if !zeros.is_empty() {
                        L::Fin(Expr::int(0))
                    } else {
                        L::Bounded
                    };
                }
                if infs.is_empty() {
                    return L::Fin(mul(fin));
                }
                if !zeros.is_empty() {
                    // 0·∞ como cociente para L'Hôpital. Arriba va lo que «crece despacio»
                    // (logaritmos), abajo las exponenciales: x·ln x = ln x / (1/x),
                    // x·e^(−x) = x / e^x, x·ln(1 + 1/x) = ln(1 + 1/x) / (1/x).
                    let inf_part = mul(infs.iter().map(|(u, _)| u.clone()).collect());
                    let zero_part = mul(zeros);
                    let has_log = |e: &Expr| contains_fun(e, &["log", "atan", "asin", "acos"]);
                    let zero_first = has_log(&zero_part) || (!has_log(&inf_part) && !has_exp(&zero_part, self.x));
                    let (a, b) = if zero_first { (zero_part.clone(), inf_part.clone()) } else { (inf_part.clone(), zero_part.clone()) };
                    let mut q = self.quotient(&a, &recip(b), depth + 1);
                    if q == L::Und {
                        q = self.quotient(&zero_part, &recip(inf_part), depth + 1);
                    }
                    return self.times(q, &mul(fin_factors));
                }
                let sign: f64 = infs.iter().map(|(_, s)| s).product();
                let c = mul(fin);
                let cs = numeric::approx(&c).filter(|v| *v != 0.0).map(|v| v.signum());
                match cs {
                    Some(s) if s * sign > 0.0 => L::PInf,
                    Some(_) => L::NInf,
                    None => L::Und,
                }
            }
            Expr::Pow(b, n) => self.power(b, n, depth),
            Expr::Fun(name, a) if a.len() == 1 => self.function(name, &a[0], depth),
            _ => L::Und,
        }
    }

    fn times(&self, l: L, c: &Expr) -> L {
        match l {
            // Por el límite de c, no por c (antes n·(e − (1 + 1/n)ⁿ) daba (1 + 1/n)ⁿ/2).
            L::Fin(v) if c.free_of(self.x) => L::Fin(mul(vec![v, c.clone()])),
            L::Fin(v) => match self.lim(c, 1) {
                L::Fin(w) => L::Fin(mul(vec![v, w])),
                L::Bounded if is_zero_value(&v) => L::Fin(Expr::int(0)),
                L::Bounded => L::Bounded,
                inf @ (L::PInf | L::NInf) => match numeric::approx(&v) {
                    Some(s) if s != 0.0 => {
                        if (s > 0.0) == (inf == L::PInf) {
                            L::PInf
                        } else {
                            L::NInf
                        }
                    }
                    _ => L::Und,
                },
                L::Und => L::Und,
            },
            L::Bounded => match self.lim(c, 1) {
                L::Fin(v) if is_zero_value(&v) => L::Fin(Expr::int(0)),
                L::Fin(_) => L::Bounded,
                _ => L::Und,
            },
            L::PInf | L::NInf => {
                let base = if l == L::PInf { 1.0 } else { -1.0 };
                match self.lim(c, 1) {
                    L::Fin(v) => match numeric::approx(&v) {
                        Some(s) if s > 0.0 => if base > 0.0 { L::PInf } else { L::NInf },
                        Some(s) if s < 0.0 => if base > 0.0 { L::NInf } else { L::PInf },
                        _ => L::Und,
                    },
                    _ => L::Und,
                }
            }
            L::Und => L::Und,
        }
    }

    fn retry_together(&self, e: &Expr, depth: u32) -> L {
        let t = ratsimp(e);
        if t != *e {
            let (n, d) = num_den(&t);
            if !d.is_one() {
                return self.quotient(&n, &d, depth + 1);
            }
            return self.lim(&t, depth + 1);
        }
        if contains_fun(e, &["log"]) {
            let lc = crate::eval::logcontract(e);
            if lc != *e {
                return self.lim(&lc, depth + 1);
            }
        }
        // ∞ − ∞ con raíces: multiplicar por el conjugado (√(x²+x) − x).
        if let Expr::Add(t) = e {
            if t.len() == 2 {
                let conj = sub(t[0].clone(), t[1].clone());
                let num = expand(&sub(pow(t[0].clone(), Expr::int(2)), pow(t[1].clone(), Expr::int(2))));
                return self.quotient(&num, &conj, depth + 1);
            }
        }
        L::Und
    }

    fn quotient(&self, n: &Expr, d: &Expr, depth: u32) -> L {
        // a^e / b^e = (a/b)^e: nⁿ/(n+1)ⁿ = (n/(n+1))ⁿ, una forma 1^∞.
        if let (Expr::Pow(b1, e1), Expr::Pow(b2, e2)) = (n, d) {
            if e1 == e2 && !e1.free_of(self.x) {
                return self.power(&ratsimp(&div((**b1).clone(), (**b2).clone())), e1, depth + 1);
            }
        }
        if let Some(l) = self.dominant_ratio(n, d) {
            return l;
        }
        if let Some(l) = self.dominant_exponential(n, d, depth) {
            return l;
        }
        let ln_ = self.lim(n, depth + 1);
        let ld = self.lim(d, depth + 1);
        match (&ln_, &ld) {
            (L::Bounded, L::PInf | L::NInf) => L::Fin(Expr::int(0)),
            (L::Bounded, L::Fin(b)) if !is_zero_value(b) => L::Bounded,
            (L::Bounded, _) | (_, L::Bounded) => L::Und,
            (L::Fin(a), L::Und) if !is_zero_value(a) => L::Und,
            (L::Und, L::Fin(b)) if !is_zero_value(b) => L::Und,
            (_, L::Und) | (L::Und, _) => self.lhopital(n, d, depth),
            (L::Fin(a), L::Fin(b)) => {
                if !is_zero_value(b) {
                    return L::Fin(div(a.clone(), b.clone()));
                }
                if is_zero_value(a) {
                    return self.lhopital(n, d, depth);
                }
                // c / 0: infinito con el signo de c / d cerca del punto; si cada lado
                // da un signo, el límite no existe.
                let Some(sd) = self.sign_near(d) else {
                    return if self.sides_disagree(d) { L::Fin(Expr::und()) } else { L::Und };
                };
                match numeric::approx(a) {
                    Some(sa) if sa * sd > 0.0 => L::PInf,
                    Some(sa) if sa * sd < 0.0 => L::NInf,
                    _ => L::Und,
                }
            }
            (L::Fin(_), _) => L::Fin(Expr::int(0)),
            (L::PInf | L::NInf, L::Fin(b)) => {
                let s = if ln_ == L::PInf { 1.0 } else { -1.0 };
                let sb = if is_zero_value(b) { self.sign_near(d) } else { numeric::approx(b).filter(|v| *v != 0.0).map(f64::signum) };
                match sb {
                    Some(v) if v * s > 0.0 => L::PInf,
                    Some(v) if v * s < 0.0 => L::NInf,
                    _ => L::Und,
                }
            }
            _ => self.lhopital(n, d, depth),
        }
    }

    /// En ±∞, cociente de expresiones algebraicas (polinomios y raíces): se comparan
    /// el grado y el coeficiente principal (√(x² + x) se comporta como x).
    fn dominant_ratio(&self, n: &Expr, d: &Expr) -> Option<L> {
        let flip = if self.at.is_sym("inf") {
            false
        } else if self.at.is_sym("minf") {
            true
        } else {
            return None;
        };
        let fix = |e: &Expr| if flip { subst(e, self.x, &neg(self.x.clone())) } else { e.clone() };
        let (dn, an) = asymptotic(&fix(n), self.x)?;
        let (dd, ad) = asymptotic(&fix(d), self.x)?;
        let ratio = simplify(&div(an, ad));
        if (dn - dd).abs() < 1e-12 {
            return Some(L::Fin(ratio));
        }
        if dn < dd {
            return Some(L::Fin(Expr::int(0)));
        }
        let s = numeric::approx(&ratio)?;
        Some(if s > 0.0 { L::PInf } else { L::NInf })
    }

    /// En +∞, cociente de sumas de exponenciales (2ⁿ + 3ⁿ arriba y abajo): se divide todo
    /// por la que crece más deprisa, así las demás tienden a 0.
    fn dominant_exponential(&self, n: &Expr, d: &Expr, depth: u32) -> Option<L> {
        if !self.at.is_sym("inf") {
            return None;
        }
        // Base efectiva b^p (en x → −∞ cuenta b^(−p)) de cada exponencial de un término.
        let base_of = |t: &Expr| -> Option<Expr> {
            let fs: Vec<Expr> = match t {
                Expr::Mul(f) => f.clone(),
                other => vec![other.clone()],
            };
            let mut parts = Vec::new();
            for f in &fs {
                if let Expr::Pow(b, e) = f {
                    if b.free_of(self.x) && !e.free_of(self.x) {
                        let (p, _) = linear(e, self.x)?;
                        parts.push(pow((**b).clone(), p));
                    }
                }
            }
            (!parts.is_empty()).then(|| simplify(&mul(parts)))
        };
        let terms = |e: &Expr| -> Vec<Expr> {
            match expand(e) {
                Expr::Add(t) => t,
                other => vec![other],
            }
        };
        let (tn, td) = (terms(n), terms(d));
        let bases: Vec<(f64, Expr)> = tn.iter().chain(td.iter()).filter_map(base_of).filter_map(|b| numeric::approx(&b).map(|v| (v, b))).collect();
        let has_n = tn.iter().any(|t| base_of(t).is_some_and(|b| numeric::approx(&b).is_some_and(|v| v > 1.0)));
        let has_d = td.iter().any(|t| base_of(t).is_some_and(|b| numeric::approx(&b).is_some_and(|v| v > 1.0)));
        if !(has_n && has_d) {
            return None;
        }
        let (bv, big) = bases.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
        if bv <= 1.0 {
            return None;
        }
        // Cada término c·b^(p x + q) pasa a c·b^q·(b^p / B)^x.
        let scale = |ts: &[Expr]| -> Option<Expr> {
            let mut out = Vec::new();
            for t in ts {
                let fs: Vec<Expr> = match t {
                    Expr::Mul(f) => f.clone(),
                    other => vec![other.clone()],
                };
                let mut rest = Vec::new();
                let mut base = Vec::new();
                for f in fs {
                    match &f {
                        Expr::Pow(b, e) if b.free_of(self.x) && !e.free_of(self.x) => {
                            let (p, q) = linear(e, self.x)?;
                            base.push(pow((**b).clone(), p));
                            rest.push(pow((**b).clone(), q));
                        }
                        _ => rest.push(f),
                    }
                }
                let b = simplify(&div(mul(base), big.clone()));
                rest.push(pow(b, self.x.clone()));
                out.push(mul(rest));
            }
            Some(add(out))
        };
        let (n2, d2) = (scale(&tn)?, scale(&td)?);
        let ln_ = self.lim(&n2, depth + 1);
        let ld = self.lim(&d2, depth + 1);
        match (ln_, ld) {
            (L::Fin(a), L::Fin(b)) if !is_zero_value(&b) => Some(L::Fin(div(a, b))),
            _ => None,
        }
    }

    fn lhopital(&self, n: &Expr, d: &Expr, depth: u32) -> L {
        if depth > 8 || n.size() > 250 || d.size() > 250 || contains_fun(n, &["factorial"]) || contains_fun(d, &["factorial"]) {
            return L::Und;
        }
        let dn = diff(n, self.x);
        let dd = diff(d, self.x);
        if dd.is_zero() || dn.size() > 600 || dd.size() > 600 || contains_fun(&dn, &["diff"]) || contains_fun(&dd, &["diff"]) {
            return L::Und;
        }
        let q = ratsimp_if_smaller(&div(dn, dd));
        self.lim(&q, depth + 2)
    }

    fn power(&self, b: &Expr, n: &Expr, depth: u32) -> L {
        if n.free_of(self.x) {
            return match self.lim(b, depth + 1) {
                L::Fin(c) => {
                    let v = pow(c, n.clone());
                    if v.contains_und() {
                        L::Und
                    } else {
                        L::Fin(v)
                    }
                }
                L::PInf => match numeric::approx(n) {
                    Some(k) if k > 0.0 => L::PInf,
                    Some(k) if k < 0.0 => L::Fin(Expr::int(0)),
                    _ => L::Und,
                },
                L::NInf => match n.as_i64() {
                    Some(k) if k > 0 && k % 2 == 0 => L::PInf,
                    Some(k) if k > 0 => L::NInf,
                    Some(k) if k < 0 => L::Fin(Expr::int(0)),
                    _ => L::Und,
                },
                L::Bounded => match numeric::approx(n) {
                    Some(k) if k > 0.0 => L::Bounded,
                    _ => L::Und,
                },
                L::Und => L::Und,
            };
        }
        if b.free_of(self.x) {
            let bv = numeric::approx(b);
            return match (self.lim(n, depth + 1), bv) {
                (L::Fin(c), _) => L::Fin(pow(b.clone(), c)),
                (L::PInf, Some(v)) if v > 1.0 => L::PInf,
                (L::PInf, Some(v)) if v > 0.0 && v < 1.0 => L::Fin(Expr::int(0)),
                (L::NInf, Some(v)) if v > 1.0 => L::Fin(Expr::int(0)),
                (L::NInf, Some(v)) if v > 0.0 && v < 1.0 => L::PInf,
                (L::Bounded, Some(v)) if v > 0.0 => L::Bounded,
                // (−1)ⁿ oscila; rⁿ con −1 < r < 0 tiende a 0.
                (L::PInf | L::NInf, Some(-1.0)) => L::Bounded,
                (L::PInf, Some(v)) if v > -1.0 && v < 0.0 => L::Fin(Expr::int(0)),
                (L::NInf, Some(v)) if v < -1.0 => L::Fin(Expr::int(0)),
                _ => L::Und,
            };
        }
        // f^g = e^(g·ln f)
        match self.lim(&mul(vec![n.clone(), ln(b.clone())]), depth + 1) {
            L::Fin(c) => L::Fin(exp(c)),
            L::PInf => L::PInf,
            L::NInf => L::Fin(Expr::int(0)),
            L::Bounded => L::Bounded,
            L::Und => L::Und,
        }
    }

    fn function(&self, name: &str, u: &Expr, depth: u32) -> L {
        let mut lu = self.lim(u, depth + 1);
        // Un argumento sin límite (1/x en 0 da «indefinido»: cada lado a un infinito).
        if matches!(&lu, L::Fin(c) if c.contains_und()) {
            lu = L::Und;
        }
        match lu {
            L::Fin(c) => {
                if name == "log" && is_zero_value(&c) {
                    return L::NInf;
                }
                // Funciones con saltos: el valor en el punto no dice nada del límite (la parte
                // entera en 1 vale 1, pero por la izquierda tiende a 0): se mira con números.
                if matches!(name, "floor" | "ceil" | "round" | "truncate" | "sign" | "signum") {
                    return L::Und;
                }
                let v = func(name, vec![c.clone()]);
                if v.contains_und() {
                    // tan(π/2), cot(0)…: polo; si el signo es fijo por el lado pedido, ±∞.
                    if matches!(name, "tan" | "cot" | "sec" | "csc") {
                        let full = func(name, vec![u.clone()]);
                        if let Some(s) = self.sign_near(&full) {
                            return if s > 0.0 { L::PInf } else { L::NInf };
                        }
                        if self.sides_disagree(&full) {
                            return L::Fin(Expr::und());
                        }
                    }
                    return L::Und;
                }
                L::Fin(v)
            }
            // Seno y coseno de algo sin límite (que se va a ±∞ o no se sabe): están entre −1 y 1.
            L::PInf | L::NInf | L::Und | L::Bounded if name == "sin" || name == "cos" => L::Bounded,
            L::Und | L::Bounded if name == "atan" || name == "tanh" => L::Bounded,
            L::Bounded => match name {
                "abs" | "erf" | "erfc" | "Si" | "fresnel_s" | "fresnel_c" => L::Bounded,
                _ => L::Und,
            },
            L::PInf => match name {
                "atan" => L::Fin(mul(vec![Expr::frac(1, 2), Expr::pi()])),
                "log" | "sinh" | "cosh" | "asinh" | "acosh" | "abs" | "factorial" | "gamma" | "floor" | "ceil" | "Ei" | "li" | "erfi" => L::PInf,
                "tanh" | "erf" => L::Fin(Expr::int(1)),
                "erfc" | "Ci" => L::Fin(Expr::int(0)),
                "Si" => L::Fin(div(Expr::pi(), Expr::int(2))),
                "fresnel_s" | "fresnel_c" => L::Fin(Expr::frac(1, 2)),
                "bessel_j" => L::Fin(Expr::int(0)),
                "lambertw" => L::PInf,
                _ => L::Und,
            },
            L::NInf => match name {
                "atan" => L::Fin(mul(vec![Expr::frac(-1, 2), Expr::pi()])),
                "sinh" | "asinh" | "floor" | "ceil" | "erfi" => L::NInf,
                "cosh" | "abs" => L::PInf,
                "tanh" | "erf" => L::Fin(Expr::int(-1)),
                "erfc" => L::Fin(Expr::int(2)),
                "Ei" => L::Fin(Expr::int(0)),
                "Si" => L::Fin(neg(div(Expr::pi(), Expr::int(2)))),
                "fresnel_s" | "fresnel_c" => L::Fin(Expr::frac(-1, 2)),
                "bessel_j" => L::Fin(Expr::int(0)),
                _ => L::Und,
            },
            L::Und => L::Und,
        }
    }
}

/// Comportamiento en +∞ de una expresión algebraica: (grado, coeficiente principal).
/// `None` si hay funciones trascendentes o si los términos principales se anulan.
fn asymptotic(e: &Expr, x: &Expr) -> Option<(f64, Expr)> {
    if e.free_of(x) {
        return if e.is_zero() { None } else { Some((0.0, e.clone())) };
    }
    if e == x {
        return Some((1.0, Expr::int(1)));
    }
    match e {
        Expr::Add(t) => {
            let parts: Vec<(f64, Expr)> = t.iter().map(|u| asymptotic(u, x)).collect::<Option<_>>()?;
            let top = parts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
            let lead = simplify(&add(parts.iter().filter(|p| (p.0 - top).abs() < 1e-12).map(|p| p.1.clone()).collect()));
            if lead.is_zero() {
                return None;
            }
            Some((top, lead))
        }
        Expr::Mul(f) => {
            let parts: Vec<(f64, Expr)> = f.iter().map(|u| asymptotic(u, x)).collect::<Option<_>>()?;
            Some((parts.iter().map(|p| p.0).sum(), mul(parts.into_iter().map(|p| p.1).collect())))
        }
        Expr::Pow(b, n) => {
            let k = n.as_num()?.to_f64();
            let (db, lb) = asymptotic(b, x)?;
            if !n.is_integer() && numeric::approx(&lb).is_none_or(|v| v <= 0.0) {
                return None;
            }
            Some((db * k, pow(lb, (**n).clone())))
        }
        _ => None,
    }
}

fn contains_fun(e: &Expr, names: &[&str]) -> bool {
    matches!(e, Expr::Fun(n, _) if names.contains(&n.as_str())) || e.operands().into_iter().any(|o| contains_fun(o, names))
}

/// ¿Divide por un seno o un coseno y tiene un ángulo múltiple (sen 2x / cos x)?
fn has_trig_denominator(e: &Expr) -> bool {
    fn divides(e: &Expr) -> bool {
        matches!(e, Expr::Pow(b, k) if k.as_num().is_some_and(|k| k.is_negative()) && (b.is_fun("sin") || b.is_fun("cos")))
            || e.operands().into_iter().any(divides)
    }
    fn multiple(e: &Expr) -> bool {
        let here = match e {
            Expr::Fun(n, a) if (n == "sin" || n == "cos") && a.len() == 1 => {
                matches!(&a[0], Expr::Mul(fs) if fs.first().and_then(|c| c.as_i64()).is_some_and(|k| (2..=4).contains(&k)))
            }
            _ => false,
        };
        here || e.operands().into_iter().any(multiple)
    }
    divides(e) && multiple(e)
}

/// ¿Tiene una potencia con la variable en el exponente (e^x, 2^x)?
fn has_exp(e: &Expr, x: &Expr) -> bool {
    matches!(e, Expr::Pow(_, n) if !n.free_of(x)) || e.operands().into_iter().any(|o| has_exp(o, x))
}

fn is_zero_value(e: &Expr) -> bool {
    e.is_zero() || numeric::approx(e).is_some_and(|v| v == 0.0)
}

// ---------------------------------------------------------------------------
// Taylor
// ---------------------------------------------------------------------------

/// Polinomio de Taylor de grado `n` en torno a `a`.
pub fn taylor(f: &Expr, x: &str, a: &Expr, n: usize) -> Option<Expr> {
    let xe = Expr::sym(x);
    // En un punto donde la función no se puede sustituir ((1 + x)^(1/x), sen x / x) o con
    // potencias como (1 + x)^(1/x), con series: derivar y tomar límites no acaba nunca.
    if crate::series::has_variable_power(f, &xe) || subst(f, &xe, a).contains_und() {
        if let Some(s) = crate::series::taylor(f, x, a, n) {
            return Some(s);
        }
    }
    let mut d = f.clone();
    let mut terms = Vec::new();
    let mut fact = num_bigint::BigInt::from(1);
    for k in 0..=n {
        if k > 0 {
            d = diff(&d, &xe);
            fact *= k;
            if d.size() > 4000 {
                d = ratsimp_if_smaller(&d);
            }
        }
        let mut v = subst(&d, &xe, a);
        if v.contains_und() {
            v = limit_core(&d, x, a, Dir::Both)?;
            if v.contains_und() || v.is_infinite() {
                return None;
            }
        }
        let shift = if a.is_zero() { xe.clone() } else { sub(xe.clone(), a.clone()) };
        terms.push(mul(vec![v, Expr::Num(Num::rat(num_bigint::BigInt::from(1), fact.clone())), pow(shift, Expr::int(k as i64))]));
    }
    Some(add(terms))
}

// ---------------------------------------------------------------------------
// Sumas
// ---------------------------------------------------------------------------

/// Σ f(k) para k de a a b. `None` si no se sabe hacer (se deja sin evaluar).
pub fn sum(f: &Expr, k: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    let ke = Expr::sym(k);
    if let (Some(lo), Some(hi)) = (a.as_num().and_then(|n| n.as_integer()), b.as_num().and_then(|n| n.as_integer())) {
        let count = (&hi - &lo).to_i64()?;
        if count < 0 {
            return Some(Expr::int(0));
        }
        if count <= 20_000 {
            let mut terms = Vec::with_capacity(count as usize + 1);
            let mut i = lo;
            while i <= hi {
                terms.push(subst(f, &ke, &Expr::Num(Num::big(i.clone()))));
                i += 1;
            }
            return Some(add(terms));
        }
    }
    // Series que se saben sumar enteras (antes de partir en términos: 1/k − 1/(k+1) por
    // separado serían ∞ − ∞).
    if b.is_sym("inf") {
        if let Some(v) = series_inf(f, &ke, a).or_else(|| crate::sumas::series(f, k, a)) {
            return Some(v);
        }
    } else {
        // Telescópica simbólica finita (p. ej. sum(1/(k*(k+1)), k, 1, n) = n/(n+1))
        if let Some(v) = finite_telescoping(f, k, a, b) {
            return Some(ratsimp_if_smaller(&crate::poly::factor(&v)));
        }
        // Teorema del binomio: sum(binomial(n, k) * u^k * v^(n-k), k, 0, n) = (u + v)^n
        if let Some(v) = binomial_sum(f, &ke, a, b).or_else(|| crate::sumas::finite(f, k, a, b)) {
            return Some(v);
        }
    }
    // Lineal: constantes fuera, suma término a término
    if let Expr::Add(t) = f {
        let mut out = Vec::new();
        for u in t {
            out.push(sum(u, k, a, b)?);
        }
        return Some(add(out));
    }
    if f.free_of(&ke) {
        if b.is_sym("inf") {
            return if f.is_zero() { Some(Expr::int(0)) } else { None };
        }
        return Some(mul(vec![f.clone(), add(vec![sub(b.clone(), a.clone()), Expr::int(1)])]));
    }
    if let Expr::Mul(fs) = f {
        let (c, v): (Vec<Expr>, Vec<Expr>) = fs.iter().cloned().partition(|u| u.free_of(&ke));
        if !c.is_empty() {
            return Some(mul(vec![mul(c), sum(&mul(v), k, a, b)?]));
        }
    }
    // Geométrica: r^(p k + q)
    if let Expr::Pow(r, e) = f {
        if r.free_of(&ke) {
            let (p, _) = linear(e, &ke)?;
            let ratio = pow((**r).clone(), p);
            let first = subst(f, &ke, a);
            if b.is_sym("inf") {
                let rv = numeric::approx(&ratio)?;
                if rv <= -1.0 {
                    return Some(Expr::und());
                }
                if rv >= 1.0 {
                    return Some(Expr::inf());
                }
                return Some(div(first, sub(Expr::int(1), ratio)));
            }
            let last_next = subst(f, &ke, &add(vec![b.clone(), Expr::int(1)]));
            return Some(ratsimp_if_smaller(&div(sub(last_next, first), sub(ratio, Expr::int(1)))));
        }
    }
    // Series conocidas
    if b.is_sym("inf") && a.is_one() {
        if let Expr::Pow(base, e) = f {
            if **base == ke {
                match e.as_i64() {
                    Some(-2) => return Some(div(pow(Expr::pi(), Expr::int(2)), Expr::int(6))),
                    Some(-4) => return Some(div(pow(Expr::pi(), Expr::int(4)), Expr::int(90))),
                    Some(-1) => return Some(Expr::inf()),
                    _ => {}
                }
                // Σ 1/k^p con p ≤ 1 (1/√k…) y las potencias positivas divergen.
                if e.as_num().is_some_and(|p| p.to_f64() >= -1.0) {
                    return Some(Expr::inf());
                }
            }
        }
    }
    if b.is_sym("inf") && a.is_zero() && *f == recip(func("factorial", vec![ke.clone()])) {
        return Some(Expr::sym("e"));
    }
    // Polinomio por geométrica con límite simbólico: Σ k·2ᵏ
    if !b.is_sym("inf") {
        if let Some(v) = poly_geometric_finite(f, &ke, a, b) {
            return Some(v);
        }
    }
    // Polinomio en k: suma por la antidiferencia (Faulhaber)
    let cs = coeffs(f, &ke)?;
    if b.is_sym("inf") {
        return None;
    }
    let mut out = Vec::new();
    for (j, c) in cs.iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let fj = power_antidifference(j, &ke);
        let s = sub(subst(&fj, &ke, &add(vec![b.clone(), Expr::int(1)])), subst(&fj, &ke, a));
        out.push(mul(vec![c.clone(), s]));
    }
    let total = ratsimp(&add(out));
    // Con límites numéricos sale un número: se deja tal cual (factorizado serían sus primos).
    Some(if matches!(total, Expr::Num(_)) { total } else { crate::poly::factor(&total) })
}

fn rat(n: BigRational) -> Expr {
    Expr::Num(Num::Rat(n))
}

/// Σ_{k=k0}^∞ f(k) para las series que se saben sumar:
/// - racionales en k, por fracciones simples: las telescópicas (1/(k(k+1)) = 1/k − 1/(k+1))
///   y las de 1/(k+s)^p con p par (ζ(2) = π²/6, ζ(4) = π⁴/90…); si el término va como 1/k,
///   divergen;
/// - de potencias P(k)·rᵏ con |r| < 1 (Σ k/2ᵏ = 2), rᵏ/k (Σ (−1)ᵏ/k = −ln 2) y rᵏ/k!
///   (Σ xᵏ/k! = eˣ).
fn series_inf(f: &Expr, k: &Expr, a: &Expr) -> Option<Expr> {
    let k0 = a.as_i64()?;
    let kn = match k {
        Expr::Sym(s) => s.clone(),
        _ => return None,
    };
    // f = c·rᵏ·resto
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let (mut rs, mut cs, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for u in fs {
        match &u {
            Expr::Pow(b, e) if b.free_of(k) && !e.free_of(k) => {
                let (p, q) = linear(e, k)?;
                rs.push(pow((**b).clone(), p));
                cs.push(pow((**b).clone(), q));
            }
            _ if u.free_of(k) => cs.push(u.clone()),
            _ => rest.push(u.clone()),
        }
    }
    let r = simplify(&mul(rs));
    let c = simplify(&mul(cs));
    let rest = simplify(&mul(rest));
    if r.is_one() {
        if let Some(v) = rational_series(&rest, &c, &kn, k0) {
            return Some(v);
        }
    }
    // Σ_{k ≥ 1} 1/(k² + q) = (π·√q·coth(π·√q) − 1)/(2q), q > 0 (por residuos de π·cot(πz)).
    if r.is_one() && (k0 == 0 || k0 == 1) {
        if let Expr::Pow(base, e) = &rest {
            if e.as_i64() == Some(-1) {
                if let Some(q) = coeffs(base, k).filter(|q| q.len() == 3 && q[2].is_one() && q[1].is_zero() && numeric::approx(&q[0]).is_some_and(|v| v > 0.0)) {
                    let w = mul(vec![Expr::pi(), sqrt(q[0].clone())]);
                    let coth = div(func("cosh", vec![w.clone()]), func("sinh", vec![w.clone()]));
                    let from_one = div(sub(mul(vec![w, coth]), Expr::int(1)), mul(vec![Expr::int(2), q[0].clone()]));
                    let total = if k0 == 0 { add(vec![from_one, recip(q[0].clone())]) } else { from_one };
                    return Some(simplify(&mul(vec![c, total])));
                }
            }
        }
    }
    if r == Expr::int(-1) {
        if let Some(v) = alternating_zeta(&rest, &c, k, k0) {
            return Some(v);
        }
    }
    if let Some(v) = trig_hyperbolic_series(&r, &c, &rest, k, k0) {
        return Some(v);
    }
    series_power(&r, &c, &rest, k, k0)
}

/// Suma simbólica finita de series telescópicas racionales: Σ_{k=a}^b R(k).
fn finite_telescoping(f: &Expr, kn: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    use num_bigint::BigInt;
    let ke = Expr::sym(kn);
    if !a.free_of(&ke) || !b.free_of(&ke) {
        return None;
    }
    let (n, d) = num_den(&together(f));
    if d.is_one() || d.free_of(&ke) {
        return None;
    }
    let pn = Poly::from_expr(&expand(&n), kn)?;
    let pd = Poly::from_expr(&expand(&d), kn)?;
    let (q, terms) = partial_fractions(&pn, &pd)?;
    if !q.is_zero() || terms.is_empty() {
        return None;
    }
    let zero = || BigRational::from_integer(BigInt::from(0));
    let mut simple: Vec<(BigRational, BigRational)> = Vec::new();
    for t in terms {
        if t.power != 1 || t.factor.degree() != 1 || t.numer.degree() != 0 {
            return None;
        }
        let (beta, alpha) = (t.factor.c[0].clone(), t.factor.c[1].clone());
        let s = beta / alpha.clone();
        let coef = t.numer.c.first().cloned().unwrap_or_else(zero) / alpha;
        simple.push((s, coef));
    }
    // Cada clase con misma parte fraccionaria de s debe sumar 0 en coeficientes.
    let mut out = Vec::new();
    while let Some((s_first, _)) = simple.first().cloned() {
        let frac = |v: &BigRational| v.clone() - v.floor();
        let class: Vec<(BigRational, BigRational)> = simple.iter().filter(|(s, _)| frac(s) == frac(&s_first)).cloned().collect();
        simple.retain(|(s, _)| frac(s) != frac(&s_first));
        let sum_c = class.iter().fold(zero(), |acc, (_, c)| acc + c.clone());
        if sum_c != zero() {
            return None;
        }
        let s0 = class.iter().map(|(s, _)| s.clone()).min()?;
        for (s, coef) in class {
            let d_int = (s - s0.clone()).to_integer().to_i64()?;
            for j in 0..d_int {
                let shift_lo = add(vec![a.clone(), rat(s0.clone()), Expr::int(j)]);
                let shift_hi = add(vec![b.clone(), rat(s0.clone()), Expr::int(j + 1)]);
                out.push(mul(vec![rat(coef.clone()), sub(recip(shift_hi), recip(shift_lo))]));
            }
        }
    }
    Some(ratsimp_if_smaller(&add(out)))
}

/// Teorema del binomio: Σ_{k=0}^n C(n, k)·u^k·v^(n−k) = (u + v)^n.
fn binomial_sum(f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    if !a.is_zero() || b.is_num() {
        return None;
    }
    let n = b;
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let mut has_binom = false;
    let mut u_factors = Vec::new();
    let mut v_factors = Vec::new();
    let mut consts = Vec::new();
    for fac in fs {
        match &fac {
            Expr::Fun(name, args) if name == "binomial" && args.len() == 2 && args[0] == *n && args[1] == *k && !has_binom => {
                has_binom = true;
            }
            Expr::Pow(base, exp_e) if base.free_of(k) => {
                if **exp_e == *k {
                    u_factors.push((**base).clone());
                } else if simplify(&sub((**exp_e).clone(), sub(n.clone(), k.clone()))).is_zero() {
                    v_factors.push((**base).clone());
                } else if exp_e.free_of(k) {
                    consts.push(fac);
                } else {
                    return None;
                }
            }
            _ if fac.free_of(k) => consts.push(fac),
            _ => return None,
        }
    }
    if !has_binom {
        return None;
    }
    let u = mul(u_factors);
    let v = mul(v_factors);
    Some(simplify(&mul(vec![mul(consts), pow(add(vec![u, v]), n.clone())])))
}

/// Series alternadas tipo Dirichlet η(p): Σ_{k=k0}^∞ c·(−1)^k / (k + s)^p con p par (2, 4, 6, 8).
fn alternating_zeta(rest: &Expr, c: &Expr, k: &Expr, k0: i64) -> Option<Expr> {
    let Expr::Pow(base, exp_e) = rest else { return None };
    let p = exp_e.as_i64().filter(|&p| matches!(p, -2 | -4 | -6 | -8))?;
    let p_pos = (-p) as u32;
    let (alpha, beta) = linear(base, k)?;
    if !alpha.is_one() {
        return None;
    }
    let s = beta.as_i64()?;
    let m0 = k0 + s;
    if !(1..=100).contains(&m0) {
        return None;
    }
    // Σ_{m=1}^∞ (−1)^m / m^p = −η(p) = −(1 − 2^(1−p))·ζ(p)
    let zp = match p_pos {
        2 => div(pow(Expr::pi(), Expr::int(2)), Expr::int(6)),
        4 => div(pow(Expr::pi(), Expr::int(4)), Expr::int(90)),
        6 => div(pow(Expr::pi(), Expr::int(6)), Expr::int(945)),
        8 => div(pow(Expr::pi(), Expr::int(8)), Expr::int(9450)),
        _ => return None,
    };
    let factor = sub(Expr::int(1), pow(Expr::int(2), Expr::int(1 - p_pos as i64)));
    let full = neg(mul(vec![factor, zp])); // Σ_{m=1}^∞ (-1)^m / m^p
    let head: Vec<Expr> = (1..m0)
        .map(|m| div(Expr::int(if m % 2 == 0 { 1 } else { -1 }), pow(Expr::int(m), Expr::int(p_pos as i64))))
        .collect();
    // Como k = m − s, (−1)^k = (−1)^s · (−1)^m
    let sign_s = Expr::int(if s.rem_euclid(2) == 0 { 1 } else { -1 });
    Some(simplify(&mul(vec![c.clone(), sign_s, sub(full, add(head))])))
}

/// Series infinitas de sen, cos, senh, cosh y atan:
/// - Σ (−1)^k x^(2k+1)/(2k+1)! = sen x,  Σ (−1)^k x^(2k)/(2k)! = cos x
/// - Σ x^(2k+1)/(2k+1)! = senh x,        Σ x^(2k)/(2k)! = cosh x
/// - Σ (−1)^k x^(2k+1)/(2k+1) = atan x   (|x| ≤ 1)
fn trig_hyperbolic_series(r: &Expr, c: &Expr, rest: &Expr, k: &Expr, k0: i64) -> Option<Expr> {
    if !(0..=30).contains(&k0) {
        return None;
    }
    // En `series_inf`, (−1)^k · x^(2k+1) llega como r = −x², c = x (o c = c0·x).
    let (alt, r_pos) = if let Expr::Mul(fs) = r {
        if fs.first().and_then(|u| u.as_i64()) == Some(-1) {
            (true, simplify(&neg(r.clone())))
        } else {
            (false, r.clone())
        }
    } else if r.as_num().is_some_and(|n| n.is_negative()) {
        (true, simplify(&neg(r.clone())))
    } else {
        (false, r.clone())
    };
    // x tal que x² = r_pos
    let x_var = match &r_pos {
        Expr::Pow(b, e) if e.as_i64() == Some(2) => (**b).clone(),
        _ if r_pos.is_one() => Expr::int(1),
        _ => sqrt(r_pos.clone()),
    };
    let Expr::Pow(base, e) = rest else { return None };
    if e.as_i64() != Some(-1) {
        return None;
    }
    match &**base {
        Expr::Fun(fname, args) if fname == "factorial" && args.len() == 1 => {
            let (a2, b2) = linear(&args[0], k)?;
            if a2.as_i64() != Some(2) {
                return None;
            }
            match b2.as_i64() {
                Some(0) => {
                    // cos(x) o cosh(x)
                    let full = if alt { cos(x_var.clone()) } else { func("cosh", vec![x_var.clone()]) };
                    let head: Vec<Expr> = (0..k0)
                        .map(|j| {
                            let sgn = if alt && j % 2 != 0 { Expr::int(-1) } else { Expr::int(1) };
                            div(mul(vec![sgn, pow(x_var.clone(), Expr::int(2 * j))]), func("factorial", vec![Expr::int(2 * j)]))
                        })
                        .collect();
                    Some(simplify(&mul(vec![c.clone(), sub(full, add(head))])))
                }
                Some(1) => {
                    // Σ (±1)^k (x²)^k / (2k+1)! = (sin(x) o sinh(x)) / x
                    if x_var.is_zero() {
                        return None;
                    }
                    let full = div(if alt { sin(x_var.clone()) } else { func("sinh", vec![x_var.clone()]) }, x_var.clone());
                    let head: Vec<Expr> = (0..k0)
                        .map(|j| {
                            let sgn = if alt && j % 2 != 0 { Expr::int(-1) } else { Expr::int(1) };
                            div(mul(vec![sgn, pow(r_pos.clone(), Expr::int(j))]), func("factorial", vec![Expr::int(2 * j + 1)]))
                        })
                        .collect();
                    Some(simplify(&mul(vec![c.clone(), sub(full, add(head))])))
                }
                _ => None,
            }
        }
        // 1/(2k + 1) → atan(x)/x si alternada y |x| ≤ 1; atanh(x)/x si |x| < 1
        lin => {
            let (a2, b2) = linear(lin, k)?;
            if a2.as_i64() != Some(2) || b2.as_i64() != Some(1) {
                return None;
            }
            if x_var.is_zero() {
                return None;
            }
            if let Some(xv) = numeric::approx(&x_var) {
                if alt && xv.abs() > 1.0 + 1e-12 {
                    return None;
                }
                if !alt && xv.abs() >= 1.0 - 1e-12 {
                    return Some(Expr::inf());
                }
            }
            let full = div(func(if alt { "atan" } else { "atanh" }, vec![x_var.clone()]), x_var.clone());
            let head: Vec<Expr> = (0..k0)
                .map(|j| {
                    let sgn = if alt && j % 2 != 0 { Expr::int(-1) } else { Expr::int(1) };
                    div(mul(vec![sgn, pow(r_pos.clone(), Expr::int(j))]), Expr::int(2 * j + 1))
                })
                .collect();
            Some(simplify(&mul(vec![c.clone(), sub(full, add(head))])))
        }
    }
}

/// Σ_{k=k0}^∞ c·g(k) con g racional en k (ver `series_inf`).
fn rational_series(g: &Expr, c: &Expr, kn: &str, k0: i64) -> Option<Expr> {
    use num_bigint::BigInt;
    {
        let (n, d) = num_den(&together(g));
        let pn = Poly::from_expr(&expand(&n), kn)?;
        let pd = Poly::from_expr(&expand(&d), kn)?;
        if pd.degree() == 0 {
            return None;
        }
        if pn.degree() + 1 >= pd.degree() {
            // El término no baja más deprisa que 1/k: diverge (con el signo del término).
            let lead = crate::num::rat_to_f64(&pn.lead()) / crate::num::rat_to_f64(&pd.lead()) * numeric::approx(c)?;
            return Some(if lead > 0.0 { Expr::inf() } else { Expr::minf() });
        }
        let (q, terms) = partial_fractions(&pn, &pd)?;
        if !q.is_zero() {
            return None;
        }
        let zero = || BigRational::from_integer(BigInt::from(0));
        let one = || BigRational::from_integer(BigInt::from(1));
        let mut total = zero();
        let mut zeta: Vec<Expr> = Vec::new();
        // Términos c/(k + s) (los de 1/k): (s, c)
        let mut simple: Vec<(BigRational, BigRational)> = Vec::new();
        for t in terms {
            // c/(α k + β)^p = (c/α^p) / (k + β/α)^p
            if t.factor.degree() != 1 || t.numer.degree() != 0 {
                return None;
            }
            let (beta, alpha) = (t.factor.c[0].clone(), t.factor.c[1].clone());
            let s = beta / alpha.clone();
            let coef = t.numer.c.first().cloned().unwrap_or_else(zero) / num_traits::pow(alpha, t.power as usize);
            if t.power == 1 {
                simple.push((s, coef));
                continue;
            }
            // Σ_{k≥k0} 1/(k+s)^p con s entero o semientero (para 1/(2k-1)² = π²/8)
            let z_val = |p: u32| match p {
                2 => div(pow(Expr::pi(), Expr::int(2)), Expr::int(6)),
                4 => div(pow(Expr::pi(), Expr::int(4)), Expr::int(90)),
                6 => div(pow(Expr::pi(), Expr::int(6)), Expr::int(945)),
                8 => div(pow(Expr::pi(), Expr::int(8)), Expr::int(9450)),
                p => func("zeta", vec![Expr::int(p as i64)]),
            };
            if s.is_integer() {
                let m = k0 + s.to_integer().to_i64()?;
                if m < 1 {
                    return None;
                }
                let mut head = zero();
                for j in 1..m {
                    head += BigRational::new(BigInt::from(1), num_traits::pow(BigInt::from(j), t.power as usize));
                }
                zeta.push(mul(vec![rat(coef.clone()), z_val(t.power)]));
                total -= coef * head;
            } else if *s.denom() == BigInt::from(2) {
                // s = u/2 impar: Σ 1/(k + u/2)^p = 2^p · Σ 1/(2k + u)^p
                let u = s.numer().to_i64()?;
                let odd_start = 2 * k0 + u;
                if odd_start < 1 {
                    return None;
                }
                let p_u = t.power as usize;
                let pow2 = BigInt::from(1i64 << t.power);
                let mut head = zero();
                let mut odd = 1i64;
                while odd < odd_start {
                    head += BigRational::new(pow2.clone(), num_traits::pow(BigInt::from(odd), p_u));
                    odd += 2;
                }
                // 2^p · (1 − 2^(−p)) · ζ(p) = (2^p − 1) · ζ(p)
                let mult = BigRational::from_integer(pow2 - BigInt::from(1));
                zeta.push(mul(vec![rat(coef.clone() * mult), z_val(t.power)]));
                total -= coef * head;
            } else {
                return None;
            }
        }
        // Telescópica: los c/(k + s) cuyas s se diferencian en enteros, con Σc = 0. Tomando
        // s0 la menor, el de s = s0 + d aporta −c·Σ_{j<d} 1/(k0 + s0 + j).
        while let Some((s_first, _)) = simple.first().cloned() {
            let frac = |v: &BigRational| v.clone() - v.floor();
            let class: Vec<(BigRational, BigRational)> = simple.iter().filter(|(s, _)| frac(s) == frac(&s_first)).cloned().collect();
            simple.retain(|(s, _)| frac(s) != frac(&s_first));
            let sum_c = class.iter().fold(zero(), |acc, (_, c)| acc + c.clone());
            if sum_c != zero() {
                return None;
            }
            let s0 = class.iter().map(|(s, _)| s.clone()).min()?;
            if BigRational::from_integer(BigInt::from(k0)) + s0.clone() <= zero() {
                return None;
            }
            for (s, coef) in class {
                let d = (s - s0.clone()).to_integer().to_i64()?;
                let mut head = zero();
                for j in 0..d {
                    head += one() / (BigRational::from_integer(BigInt::from(k0 + j)) + s0.clone());
                }
                total -= coef * head;
            }
        }
        let mut parts = zeta;
        parts.push(rat(total));
        Some(simplify(&mul(vec![c.clone(), add(parts)])))
    }
}

/// Σ_{k=k0}^∞ c·rᵏ·resto(k) con resto 1/k!, 1/k o un polinomio (ver `series_inf`).
fn series_power(r: &Expr, c: &Expr, rest: &Expr, k: &Expr, k0: i64) -> Option<Expr> {
    let (r, c, rest) = (r.clone(), c.clone(), rest.clone());
    let fact_k = func("factorial", vec![k.clone()]);
    // rᵏ/k!: e^r menos los términos que faltan
    if let Expr::Pow(base, e) = &rest {
        if **base == fact_k && e.as_i64() == Some(-1) && k0 >= 0 {
            let head: Vec<Expr> = (0..k0).map(|j| div(pow(r.clone(), Expr::int(j)), func("factorial", vec![Expr::int(j)]))).collect();
            return Some(simplify(&mul(vec![c, sub(exp(r.clone()), add(head))])));
        }
        // rᵏ/k: −ln(1 − r) menos los términos que faltan (−1 ≤ r < 1)
        if **base == *k && e.as_i64() == Some(-1) && k0 >= 1 {
            // Con la razón simbólica (Σ xᵏ/k) se da la suma formal, que vale si |x| < 1.
            let rv = match numeric::approx(&r) {
                Some(v) => v,
                None if has_free_symbol(&r) => 0.0,
                None => return None,
            };
            if (rv - 1.0).abs() < 1e-15 {
                return Some(if numeric::approx(&c)? > 0.0 { Expr::inf() } else { Expr::minf() });
            }
            if !(-1.0..1.0).contains(&rv) {
                return None;
            }
            let head: Vec<Expr> = (1..k0).map(|j| div(pow(r.clone(), Expr::int(j)), Expr::int(j))).collect();
            // −ln(1 − r), escrito como ln(1/(1 − r)) si eso es más de 1 (Σ (1/2)ᵏ/k = ln 2).
            let q = simplify(&sub(Expr::int(1), r.clone()));
            let log_part = if numeric::approx(&q).is_some_and(|v| v < 1.0) { ln(simplify(&recip(q))) } else { neg(ln(q)) };
            return Some(simplify(&mul(vec![c, sub(log_part, add(head))])));
        }
    }
    // P(k)·rᵏ/k!: Σ kʲ tᵏ/k! = (t d/dt)ʲ eᵗ (Σ k²/k! = 2e), menos los términos que faltan.
    if let Expr::Mul(fs) = &rest {
        let is_inv_fact = |u: &Expr| matches!(u, Expr::Pow(b, e) if **b == fact_k && e.as_i64() == Some(-1));
        if k0 >= 0 && fs.iter().filter(|u| is_inv_fact(u)).count() == 1 {
            let poly = mul(fs.iter().filter(|u| !is_inv_fact(u)).cloned().collect());
            if let Some(pc) = coeffs(&expand(&poly), k) {
                let t = Expr::sym("§t");
                let mut g = exp(t.clone());
                let mut out = Vec::new();
                for (j, cj) in pc.iter().enumerate() {
                    if j > 0 {
                        g = mul(vec![t.clone(), diff(&g, &t)]);
                    }
                    if !cj.is_zero() {
                        out.push(mul(vec![cj.clone(), subst(&g, &t, &r)]));
                    }
                }
                let head: Vec<Expr> = (0..k0)
                    .map(|j| mul(vec![subst(&poly, k, &Expr::int(j)), pow(r.clone(), Expr::int(j)), recip(func("factorial", vec![Expr::int(j)]))]))
                    .collect();
                return Some(simplify(&ratsimp(&mul(vec![c, sub(add(out), add(head))]))));
            }
        }
    }
    // P(k)·rᵏ con |r| < 1: derivando la geométrica, Σ kʲ tᵏ = (t d/dt)ʲ (t^k0/(1 − t)).
    let pc = coeffs(&rest, k)?;
    let rv = match numeric::approx(&r) {
        Some(v) => v,
        None if has_free_symbol(&r) => 0.0,
        None => return None,
    };
    if rv.abs() >= 1.0 {
        return None;
    }
    let t = Expr::sym("§t");
    let mut g = div(pow(t.clone(), Expr::int(k0)), sub(Expr::int(1), t.clone()));
    let mut out = Vec::new();
    for (j, cj) in pc.iter().enumerate() {
        if j > 0 {
            g = mul(vec![t.clone(), diff(&g, &t)]);
        }
        if !cj.is_zero() {
            out.push(mul(vec![cj.clone(), subst(&g, &t, &r)]));
        }
    }
    Some(simplify(&ratsimp(&mul(vec![c, add(out)]))))
}

/// ¿Queda alguna variable libre (no una constante como π o e)?
fn has_free_symbol(e: &Expr) -> bool {
    match e {
        Expr::Sym(s) => !matches!(s.as_str(), "pi" | "e" | "i" | "inf" | "minf" | "und" | "gamma_euler" | "catalan"),
        _ => e.operands().into_iter().any(has_free_symbol),
    }
}

/// Σ_{k=a}^{b} P(k)·r^(p k + q) con P polinomio y r ≠ 1: si Q cumple r^p·Q(k + 1) − Q(k) = P(k),
/// la suma es Q(b + 1)·R^(b+1) − Q(a)·R^a con R = r^p (Σ k·2ᵏ = (n − 1)·2ⁿ⁺¹ + 2).
fn poly_geometric_finite(f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        _ => return None,
    };
    let (mut rs, mut cs, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for u in fs {
        match &u {
            Expr::Pow(base, e) if base.free_of(k) && !e.free_of(k) => {
                let (p, q) = linear(e, k)?;
                rs.push(pow((**base).clone(), p));
                cs.push(pow((**base).clone(), q));
            }
            _ if u.free_of(k) => cs.push(u.clone()),
            _ => rest.push(u.clone()),
        }
    }
    if rs.is_empty() || rest.is_empty() {
        return None;
    }
    let r = simplify(&mul(rs));
    let r1 = simplify(&sub(r.clone(), Expr::int(1)));
    if r1.is_zero() {
        return None;
    }
    let pc = coeffs(&expand(&mul(rest)), k)?;
    let d = pc.len().checked_sub(1)?;
    if d == 0 || d > 30 {
        return None;
    }
    // Coeficiente de kʲ: r·Σ_{m ≥ j} q_m·C(m, j) − q_j = p_j
    let mut q = vec![Expr::int(0); d + 1];
    for j in (0..=d).rev() {
        let mut rhs = pc[j].clone();
        let mut binom = 1i64;
        for (m, qm) in q.iter().enumerate().skip(j + 1) {
            binom = binom * m as i64 / (m - j) as i64;
            rhs = sub(rhs, mul(vec![r.clone(), Expr::int(binom), qm.clone()]));
        }
        q[j] = ratsimp_if_smaller(&div(rhs, r1.clone()));
    }
    let q_at = |t: &Expr| add(q.iter().enumerate().map(|(j, c)| mul(vec![c.clone(), pow(t.clone(), Expr::int(j as i64))])).collect());
    let next = add(vec![b.clone(), Expr::int(1)]);
    let total = sub(mul(vec![q_at(&next), pow(r.clone(), next.clone())]), mul(vec![q_at(a), pow(r, a.clone())]));
    Some(ratsimp_if_smaller(&simplify(&mul(vec![mul(cs), total]))))
}

/// F(k) con F(k+1) − F(k) = k^j (polinomio de grado j+1 sin término independiente).
fn power_antidifference(j: usize, k: &Expr) -> Expr {
    use num_rational::BigRational;
    // Incógnitas c_1..c_{j+1}: Σ c_m ((k+1)^m − k^m) = k^j
    let n = j + 1;
    let mut m: Vec<Vec<BigRational>> = vec![vec![BigRational::from_integer(0.into()); n + 1]; n];
    for col in 1..=n {
        // (k+1)^col − k^col = Σ_{i<col} C(col, i) k^i
        let mut binom = num_bigint::BigInt::from(1);
        for (i, row) in m.iter_mut().enumerate().take(col) {
            row[col - 1] = BigRational::from_integer(binom.clone());
            binom = binom * (col - i) / (i + 1);
        }
    }
    m[j][n] = BigRational::from_integer(1.into());
    let sol = crate::poly::solve_rational_system(&mut m, n).unwrap_or_default();
    let mut c = vec![BigRational::from_integer(0.into())];
    c.extend(sol);
    Poly::new(c).to_expr(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;
    use crate::poly::same;

    fn ev(s: &str) -> Expr {
        simplify(&parse_expr(s).unwrap())
    }

    fn x() -> Expr {
        Expr::sym("x")
    }

    #[test]
    fn derivadas() {
        assert_eq!(diff(&ev("x^3"), &x()), ev("3x^2"));
        assert_eq!(diff(&ev("sin(x)"), &x()), ev("cos(x)"));
        assert_eq!(diff(&ev("e^(2x)"), &x()), ev("2 e^(2x)"));
        assert!(same(&diff(&ev("x sin(x)"), &x()), &ev("sin(x) + x cos(x)")));
        assert!(same(&diff(&ev("log(x^2+1)"), &x()), &ev("2x/(x^2+1)")));
        assert!(same(&diff(&ev("x^x"), &x()), &ev("x^x * (log(x) + 1)")));
        assert_eq!(diff_n(&ev("x^4"), &x(), 2), ev("12 x^2"));
    }

    /// La derivada de la primitiva tiene que devolver la función.
    fn check_integral(s: &str) {
        let f = ev(s);
        let big_f = integrate(&f, &x()).unwrap_or_else(|| panic!("sin primitiva: {s}"));
        let back = diff(&big_f, &x());
        // Se compara en varios puntos (las formas pueden ser distintas).
        for p in [0.3, 0.7, 1.3, 2.1] {
            let b = numeric::eval_at(&f, "x", p).unwrap();
            if !b.is_finite() {
                continue; // fuera del dominio
            }
            let a = numeric::eval_at(&back, "x", p).unwrap();
            assert!((a - b).abs() < 1e-8 * (1.0 + b.abs()), "{s}: F' = {a}, f = {b}");
        }
    }

    #[test]
    fn primitivas() {
        for s in [
            "x^2",
            "3x^2 + 2x + 1",
            "1/x",
            "sin(3x)",
            "e^(2x+1)",
            "x e^x",
            "x^2 sin(x)",
            "log(x)",
            "x log(x)",
            "1/(x^2+1)",
            "1/(x^2-1)",
            "x/(x^2+1)",
            "(2x+3)/(x^2+2x+5)",
            "1/(x^2-2)",
            "1/(x^2+1)^2",
            "x e^(x^2)",
            "e^(-x^2)",
            "e^(-3 x^2)",
            "sin(x) cos(x)",
            "sin(x)^2",
            "cos(x)^3",
            "sin(x)^2 cos(x)^2",
            "tan(x)",
            "e^x sin(x)",
            "atan(x)",
            "1/sqrt(1-x^2)",
            "1/sqrt(x^2+4)",
            "sqrt(2x+1)",
            "2^x",
            "cos(x) e^(sin(x))",
            "log(x)/x",
            "(x^3+1)/(x+1)",
            "sec(x)^2",
            "1/cos(2x)^2",
            "sec(x) tan(x)",
            "x^3 sqrt(1 + x^2)",
            "x sqrt(x + 1)",
            "x^2/sqrt(2x - 1)",
            "x/(1 + x^4)",
            "x^3 e^(x^2)",
        ] {
            check_integral(s);
        }
    }

    #[test]
    fn integrales_definidas() {
        assert_eq!(definite(&ev("x^2"), &x(), &Expr::int(0), &Expr::int(1)), Ok(Expr::frac(1, 3)));
        assert_eq!(definite(&ev("sin(x)"), &x(), &Expr::int(0), &Expr::pi()), Ok(Expr::int(2)));
        assert_eq!(definite(&ev("e^(-x)"), &x(), &Expr::int(0), &Expr::inf()), Ok(Expr::int(1)));
        assert_eq!(definite(&ev("1/(1+x^2)"), &x(), &Expr::minf(), &Expr::inf()), Ok(Expr::pi()));
        // Polo dentro: se parte por él. ∫₋₁¹ 1/x² = ∞; ∫₋₁¹ 1/x diverge (−∞ + ∞).
        assert_eq!(definite(&ev("1/x^2"), &x(), &Expr::int(-1), &Expr::int(1)), Ok(Expr::inf()));
        assert_eq!(definite(&ev("1/x^2"), &x(), &Expr::int(1), &Expr::int(-1)), Ok(Expr::minf()));
        assert!(definite(&ev("1/x"), &x(), &Expr::int(-1), &Expr::int(1)).is_ok_and(|v| v.contains_und()));
        // Polo en un extremo: por el límite de la primitiva.
        assert_eq!(definite(&ev("1/x"), &x(), &Expr::int(0), &Expr::int(1)), Ok(Expr::inf()));
        assert_eq!(definite(&ev("1/sqrt(x)"), &x(), &Expr::int(0), &Expr::int(1)), Ok(Expr::int(2)));
        assert_eq!(definite(&ev("log(x)"), &x(), &Expr::int(0), &Expr::int(1)), Ok(Expr::int(-1)));
        // erf en ±∞
        assert!(same(&definite(&ev("e^(-x^2)"), &x(), &Expr::minf(), &Expr::inf()).unwrap(), &ev("sqrt(pi)")));
        // 1/cos y 1/sin
        assert!(integrate(&ev("1/cos(x)"), &x()).is_some() && integrate(&ev("1/sin(x)"), &x()).is_some());
        // e^(−x)·sen x en [0, ∞): exacta (la primitiva acotada por algo que tiende a 0)
        assert_eq!(definite(&ev("e^(-x) sin(x)"), &x(), &Expr::int(0), &Expr::inf()), Ok(Expr::frac(1, 2)));
        // Dirichlet
        assert!(same(&definite(&ev("sin(x)/x"), &x(), &Expr::int(0), &Expr::inf()).unwrap(), &ev("pi/2")));
        assert!(same(&definite(&ev("3 sin(-2x)/x"), &x(), &Expr::minf(), &Expr::inf()).unwrap(), &ev("-3 pi")));
    }

    #[test]
    fn la_cuadratura_no_da_valor_a_lo_que_diverge() {
        assert_eq!(numeric::integrate_numeric(&|x| 1.0 / x, 0.0, 1.0), None);
        assert!(numeric::integrate_numeric(&|x: f64| 1.0 / x.sqrt(), 0.0, 1.0).is_some_and(|v| (v - 2.0).abs() < 1e-6));
    }

    #[test]
    fn limites() {
        let l = |s: &str, a: Expr| limit(&ev(s), "x", &a, Dir::Both);
        assert_eq!(l("sin(x)/x", Expr::int(0)), Some(Expr::int(1)));
        assert_eq!(l("(x^2-1)/(x-1)", Expr::int(1)), Some(Expr::int(2)));
        assert_eq!(l("(1+1/x)^x", Expr::inf()), Some(Expr::sym("e")));
        assert_eq!(l("(3x^2+1)/(x^2-5)", Expr::inf()), Some(Expr::int(3)));
        assert_eq!(l("x e^(-x)", Expr::inf()), Some(Expr::int(0)));
        assert_eq!(l("e^x", Expr::minf()), Some(Expr::int(0)));
        assert_eq!(l("(1-cos(x))/x^2", Expr::int(0)), Some(Expr::frac(1, 2)));
        assert_eq!(limit(&ev("1/x"), "x", &Expr::int(0), Dir::Plus), Some(Expr::inf()));
        assert_eq!(limit(&ev("1/x"), "x", &Expr::int(0), Dir::Minus), Some(Expr::minf()));
        assert_eq!(l("1/x", Expr::int(0)), Some(Expr::und()));
        assert_eq!(limit(&ev("x log(x)"), "x", &Expr::int(0), Dir::Plus), Some(Expr::int(0)));
        assert_eq!(l("atan(x)", Expr::inf()), Some(ev("pi/2")));
        assert_eq!(l("sqrt(x^2+x) - x", Expr::inf()), Some(Expr::frac(1, 2)));
        assert_eq!(l("x^2", Expr::int(3)), Some(Expr::int(9)));
    }

    #[test]
    fn taylor_y_sumas() {
        let t = taylor(&ev("e^x"), "x", &Expr::int(0), 3).unwrap();
        assert_eq!(t, ev("1 + x + x^2/2 + x^3/6"));
        let t = taylor(&ev("sin(x)/x"), "x", &Expr::int(0), 2).unwrap();
        assert_eq!(t, ev("1 - x^2/6"));
        let k = "k";
        assert_eq!(sum(&ev("k"), k, &Expr::int(1), &Expr::int(100)), Some(Expr::int(5050)));
        let n = Expr::sym("n");
        let s = sum(&ev("k^2"), k, &Expr::int(1), &n).unwrap();
        assert!(same(&s, &ev("n*(n+1)*(2n+1)/6")));
        assert_eq!(sum(&ev("(1/2)^k"), k, &Expr::int(0), &Expr::inf()), Some(Expr::int(2)));
        assert_eq!(sum(&ev("1/k^2"), k, &Expr::int(1), &Expr::inf()), Some(ev("pi^2/6")));
    }

    #[test]
    fn series_de_clase() {
        let k = "k";
        let s = |e: &str, a: i64| sum(&ev(e), k, &Expr::int(a), &Expr::inf());
        // Telescópicas
        assert_eq!(s("1/(k*(k+1))", 1), Some(Expr::int(1)));
        assert_eq!(s("1/k - 1/(k+1)", 1), Some(Expr::int(1)));
        assert_eq!(s("1/(k^2 - 1)", 2), Some(Expr::frac(3, 4)));
        assert_eq!(s("1/((2k-1)*(2k+1))", 1), Some(Expr::frac(1, 2)));
        assert_eq!(s("1/k!", 0), Some(Expr::sym("e")));
        // ζ(2) desplazada: Σ_{k≥2} 1/k² = π²/6 − 1
        assert!(same(&s("1/k^2", 2).unwrap(), &ev("pi^2/6 - 1")));
        assert!(same(&s("1/(k+1)^2", 0).unwrap(), &ev("pi^2/6")));
        // Divergentes
        assert_eq!(s("1/(k+1)", 1), Some(Expr::inf()));
        assert_eq!(s("(k+1)/k^2", 1), Some(Expr::inf()));
        // Potencias
        assert!(same(&s("(-1)^k/k", 1).unwrap(), &ev("-log(2)")));
        assert!(same(&s("(-1)^(k+1)/k", 1).unwrap(), &ev("log(2)")));
        assert!(same(&s("x^k/k!", 0).unwrap(), &ev("e^x")));
        assert!(same(&s("2^k/k!", 1).unwrap(), &ev("e^2 - 1")));
        assert_eq!(s("k/2^k", 1), Some(Expr::int(2)));
        assert_eq!(s("k^2/2^k", 1), Some(Expr::int(6)));
        assert!(same(&s("(1/2)^k/k", 1).unwrap(), &ev("log(2)")));
        // Las de potencia impar no tienen forma cerrada: quedan como ζ(3)
        assert_eq!(s("1/k^3", 1), Some(ev("zeta(3)")));
        // Las que no se saben se quedan sin hacer
        assert_eq!(s("1/(k^3+2)", 1), None);
        // Σ 1/(k² + q) sale con la cotangente hiperbólica (12-12-2026)
        assert!(same(&s("1/(k^2+1)", 1).unwrap(), &ev("(pi*cosh(pi)/sinh(pi) - 1)/2")));
    }

    #[test]
    fn limites_de_sucesiones_y_oscilantes() {
        let n = |s: &str| limit(&ev(s), "n", &Expr::inf(), Dir::Both);
        let x0 = |s: &str| limit(&ev(s), "x", &Expr::int(0), Dir::Both);
        assert!(same(&n("n^n/(n+1)^n").unwrap(), &ev("e^(-1)")));
        assert_eq!(n("n!/n^n"), Some(Expr::int(0)));
        assert_eq!(n("2^n/n!"), Some(Expr::int(0)));
        assert_eq!(n("n!/2^n"), Some(Expr::inf()));
        assert_eq!(n("(2^n + 3^n)^(1/n)"), Some(Expr::int(3)));
        assert!(same(&n("(2^n + 3^(n+1))/(3^n + 5)").unwrap(), &ev("3")));
        assert_eq!(n("sin(n)/n"), Some(Expr::int(0)));
        assert_eq!(n("n^2/2^n"), Some(Expr::int(0)));
        // Acotada por algo que tiende a 0
        assert_eq!(x0("x*sin(1/x)"), Some(Expr::int(0)));
        assert_eq!(x0("x^2*cos(1/x)"), Some(Expr::int(0)));
        // Oscila: no existe
        assert_eq!(x0("sin(1/x)"), Some(Expr::und()));
        assert_eq!(n("(-1)^n"), Some(Expr::und()));
        assert_eq!(n("(-1)^n/n"), Some(Expr::int(0)));
        assert_eq!(n("(-1/2)^n"), Some(Expr::int(0)));
        assert_eq!(n("cos(n)"), Some(Expr::und()));
        assert_eq!(n("sin(n) + 1/n"), Some(Expr::und()));
        // Lo de siempre sigue igual
        assert_eq!(x0("sin(x)/x"), Some(Expr::int(1)));
        assert_eq!(n("(1 + 1/n)^n"), Some(Expr::sym("e")));
    }

    #[test]
    fn funciones_especiales_y_primitivas_nuevas() {
        let x = Expr::sym("x");
        // Verifica numéricamente que d/dx integrate(f, x) == f(x) en varios puntos.
        let check = |src: &str, pts: &[f64]| {
            let f = ev(src);
            let p = integrate(&f, &x).unwrap_or_else(|| panic!("no encontró primitiva de {src}"));
            let dp = diff(&p, &x);
            for &t in pts {
                let a = numeric::eval_at(&f, "x", t).unwrap();
                let b = numeric::eval_at(&dp, "x", t).unwrap();
                assert!((a - b).abs() < 1e-8 * (1.0 + a.abs()), "fallo en {src} en x={t}: f={a}, F'={b}, F={p:?}");
            }
        };
        check("1/(x^4 + 1)", &[-1.5, -0.3, 0.0, 0.7, 2.2]);
        check("x^2/(x^4 + 1)", &[-1.2, 0.4, 1.8]);
        check("(x + 1)/(x^4 + 4)", &[-1.0, 0.5, 2.0]);
        check("1/(x^4 - 2)", &[0.2, 0.8, 2.5]);
        check("1/(x^2 * sqrt(x^2 - 1))", &[-2.5, 1.5, 3.0]);
        check("cos(x)/x", &[0.5, 2.0]);
        check("e^(2*x)/x", &[0.5, 1.5]);
        check("1/log(x)", &[0.3, 2.5]);
        check("e^(x^2)", &[-1.0, 0.5, 1.2]);
        check("e^(-x^2 + 2*x)", &[-0.5, 1.0, 2.0]);
        check("sin(x^2)", &[-1.0, 0.5, 1.5]);
        check("cos(2*x^2)", &[-0.8, 0.4, 1.2]);
        // Límites de las nuevas funciones especiales
        assert_eq!(limit(&ev("Ci(x)"), "x", &Expr::inf(), Dir::Both), Some(Expr::int(0)));
        assert_eq!(limit(&ev("Ei(x)"), "x", &Expr::minf(), Dir::Both), Some(Expr::int(0)));
        assert_eq!(limit(&ev("erfc(x)"), "x", &Expr::inf(), Dir::Both), Some(Expr::int(0)));
        assert_eq!(limit(&ev("fresnel_s(x)"), "x", &Expr::inf(), Dir::Both), Some(Expr::frac(1, 2)));
        assert_eq!(limit(&ev("fresnel_c(x)"), "x", &Expr::minf(), Dir::Both), Some(Expr::frac(-1, 2)));
    }
}
