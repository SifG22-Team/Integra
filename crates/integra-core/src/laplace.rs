//! Transformada de Laplace (`laplace`) e inversa (`ilt`), con soporte para
//! funciones elementales, desplazamientos, derivación en frecuencia, `delta` y `unit_step`.

use crate::calculus::{diff_n, ratsimp_if_smaller};
use crate::eval::trigexpand;
use crate::expr::Expr;
use crate::num::Num;
use crate::numeric;
use crate::poly::{coeffs, expand, partial_fractions, ratsimp, together, Poly};
use crate::simplify::{add, cos, div, exp, func, mul, neg, num_den, pow, recip, simplify, sin, sqrt, sub, subst, trigreduce};

/// Transformada de Laplace L{f(t)}(s).
pub fn laplace(f: &Expr, t: &str, s: &str) -> Option<Expr> {
    let te = Expr::sym(t);
    let se = Expr::sym(s);
    lap(f, &te, &se, 0).map(|r| ratsimp_if_smaller(&simplify(&r)))
}

fn is_negative_number(e: &Expr) -> bool {
    numeric::approx(e).is_some_and(|v| v < 0.0)
}

fn linear(u: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let c = coeffs(u, x)?;
    if c.len() != 2 || c[1].is_zero() {
        return None;
    }
    Some((c[1].clone(), c[0].clone()))
}

fn lap(f: &Expr, t: &Expr, s: &Expr, depth: u32) -> Option<Expr> {
    if depth > 10 {
        return None;
    }
    // Constante c → c / s
    if f.free_of(t) {
        return Some(div(f.clone(), s.clone()));
    }
    // Linealidad en sumas
    if let Expr::Add(terms) = f {
        let mut out = Vec::with_capacity(terms.len());
        for u in terms {
            out.push(lap(u, t, s, depth + 1)?);
        }
        return Some(add(out));
    }
    // Factor constante fuera
    if let Expr::Mul(fs) = f {
        let (consts, vars): (Vec<Expr>, Vec<Expr>) = fs.iter().cloned().partition(|u| u.free_of(t));
        if !consts.is_empty() {
            return Some(mul(vec![mul(consts), lap(&mul(vars), t, s, depth + 1)?]));
        }
    }
    // t → 1/s²
    if f == t {
        return Some(pow(s.clone(), Expr::int(-2)));
    }
    // Potencias: t^n o e^(a·t + b)
    if let Expr::Pow(b, e) = f {
        if **b == *t && e.free_of(t) {
            if let Some(n) = e.as_i64().filter(|n| (0..=20).contains(n)) {
                let fact = func("factorial", vec![Expr::int(n)]);
                return Some(div(fact, pow(s.clone(), Expr::int(n + 1))));
            }
            if numeric::approx(e).is_some_and(|v| v > -1.0) {
                let g = func("gamma", vec![add(vec![(**e).clone(), Expr::int(1)])]);
                return Some(div(g, pow(s.clone(), add(vec![(**e).clone(), Expr::int(1)]))));
            }
        }
        if b.is_sym("e") {
            if let Some((a, b0)) = linear(e, t) {
                let pre = if b0.is_zero() { Expr::int(1) } else { exp(b0) };
                return Some(div(pre, sub(s.clone(), a)));
            }
        }
    }
    // Funciones elementales y distribuciones
    if let Expr::Fun(name, args) = f {
        // J₀(a·t) → 1/√(s² + a²), Jₙ(a·t) → (√(s² + a²) − s)ⁿ/(aⁿ·√(s² + a²))
        if (name == "bessel_j" || name == "bessel_i") && args.len() == 2 {
            let n = args[0].as_i64().filter(|n| *n >= 0)?;
            let (a, b) = linear(&args[1], t)?;
            if !b.is_zero() {
                return None;
            }
            let a2 = pow(a.clone(), Expr::int(2));
            let r = sqrt(if name == "bessel_j" { add(vec![pow(s.clone(), Expr::int(2)), a2]) } else { sub(pow(s.clone(), Expr::int(2)), a2) });
            let top = if name == "bessel_j" { sub(r.clone(), s.clone()) } else { sub(s.clone(), r.clone()) };
            return Some(div(pow(div(top, a), Expr::int(n)), r));
        }
        if args.len() == 1 {
            let arg = &args[0];
            match name.as_str() {
                // ⌊t/T⌋ → 1/(s·(e^(sT) − 1))
                "floor" => {
                    let (k, b) = linear(arg, t)?;
                    if !b.is_zero() || is_negative_number(&k) {
                        return None;
                    }
                    return Some(recip(mul(vec![s.clone(), sub(exp(div(s.clone(), k)), Expr::int(1))])));
                }
                // erf(√(a·t)) → √a/(s·√(s + a))
                "erf" => {
                    if let Some((a, b)) = linear(&simplify(&pow(arg.clone(), Expr::int(2))), t) {
                        return if b.is_zero() { Some(div(sqrt(a.clone()), mul(vec![s.clone(), sqrt(add(vec![s.clone(), a]))]))) } else { None };
                    }
                    let (a, b) = linear(arg, t)?;
                    if !b.is_zero() {
                        return None;
                    }
                    let u = div(s.clone(), mul(vec![Expr::int(2), a]));
                    return Some(div(mul(vec![exp(pow(u.clone(), Expr::int(2))), func("erfc", vec![u])]), s.clone()));
                }
                "sin" | "cos" => {
                    let (w, phi) = linear(arg, t)?;
                    if !phi.is_zero() {
                        let ex = trigexpand(f);
                        if ex != *f {
                            return lap(&ex, t, s, depth + 1);
                        }
                        return None;
                    }
                    let den = add(vec![pow(s.clone(), Expr::int(2)), pow(w.clone(), Expr::int(2))]);
                    let num = if name == "sin" { w } else { s.clone() };
                    return Some(div(num, den));
                }
                "sinh" | "cosh" => {
                    let (w, phi) = linear(arg, t)?;
                    if !phi.is_zero() {
                        // sinh(w·t + phi) = (e^(wt+phi) − e^(−wt−phi))/2
                        let e1 = exp(arg.clone());
                        let e2 = exp(neg(arg.clone()));
                        let rew = if name == "sinh" { div(sub(e1, e2), Expr::int(2)) } else { div(add(vec![e1, e2]), Expr::int(2)) };
                        return lap(&rew, t, s, depth + 1);
                    }
                    let den = sub(pow(s.clone(), Expr::int(2)), pow(w.clone(), Expr::int(2)));
                    let num = if name == "sinh" { w } else { s.clone() };
                    return Some(div(num, den));
                }
                "delta" => {
                    // delta(t − a) → e^(−a·s)
                    let (k, b0) = linear(arg, t)?;
                    if k.is_one() || k.as_i64() == Some(-1) {
                        let a = if k.is_one() { neg(b0) } else { b0 };
                        if a.is_zero() {
                            return Some(Expr::int(1));
                        }
                        // El impulso está antes de t = 0: fuera de [0, ∞).
                        if is_negative_number(&a) {
                            return Some(Expr::int(0));
                        }
                        return Some(exp(neg(mul(vec![a, s.clone()]))));
                    }
                }
                "unit_step" | "heaviside" => {
                    // unit_step(t − a) → e^(−a·s) / s
                    let (k, b0) = linear(arg, t)?;
                    if k.is_one() {
                        let a = neg(b0);
                        // unit_step(t + 1) vale 1 en todo [0, ∞).
                        if a.is_zero() || is_negative_number(&a) {
                            return Some(recip(s.clone()));
                        }
                        return Some(div(exp(neg(mul(vec![a, s.clone()]))), s.clone()));
                    }
                }
                _ => {}
            }
        }
    }
    // Productos: desplazamiento en frecuencia e^(a·t)·g(t), derivación t^n·g(t), escalón unit_step(t−a)·g(t)
    if let Expr::Mul(fs) = f {
        // 1. e^(a·t + b) · g(t) → e^b · L{g}(s − a)
        for (idx, fac) in fs.iter().enumerate() {
            if let Expr::Pow(b, e) = fac {
                if b.is_sym("e") {
                    if let Some((a, b0)) = linear(e, t) {
                        let rest = mul(fs.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, u)| u.clone()).collect());
                        if let Some(lg) = lap(&rest, t, s, depth + 1) {
                            let shifted = subst(&lg, s, &sub(s.clone(), a));
                            let pre = if b0.is_zero() { Expr::int(1) } else { exp(b0) };
                            return Some(mul(vec![pre, shifted]));
                        }
                    }
                }
            }
        }
        // 2. unit_step(t − a) · g(t) → e^(−a·s) · L{g(t + a)}(s)
        for (idx, fac) in fs.iter().enumerate() {
            if let Expr::Fun(name, args) = fac {
                if (name == "unit_step" || name == "heaviside") && args.len() == 1 {
                    if let Some((k, b0)) = linear(&args[0], t) {
                        if k.is_one() {
                            let a = neg(b0);
                            let rest = mul(fs.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, u)| u.clone()).collect());
                            if is_negative_number(&a) {
                                // El escalón ya vale 1 en todo [0, ∞).
                                return lap(&rest, t, s, depth + 1);
                            }
                            let shifted_g = subst(&rest, t, &add(vec![t.clone(), a.clone()]));
                            if let Some(lg) = lap(&shifted_g, t, s, depth + 1) {
                                let factor = if a.is_zero() { Expr::int(1) } else { exp(neg(mul(vec![a, s.clone()]))) };
                                return Some(mul(vec![factor, lg]));
                            }
                        }
                    }
                }
            }
        }
        // 3. t^n · g(t) → (−1)^n · d^n/ds^n L{g}(s)
        for (idx, fac) in fs.iter().enumerate() {
            let pow_n = if fac == t {
                Some(1i64)
            } else if let Expr::Pow(b, n) = fac {
                (**b == *t).then(|| n.as_i64().filter(|k| (1..=8).contains(k))).flatten()
            } else {
                None
            };
            if let Some(n) = pow_n {
                let rest = mul(fs.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, u)| u.clone()).collect());
                if let Some(lg) = lap(&rest, t, s, depth + 1) {
                    let d = diff_n(&lg, s, n as usize);
                    return Some(if n % 2 == 1 { neg(d) } else { d });
                }
            }
        }
    }
    // f(t)/t: L{f/t}(s) = ∫ₛ^∞ F(u) du (sen t/t → π/2 − atan s). Si f(0) ≠ 0 la integral
    // diverge y no se devuelve nada.
    if let Expr::Mul(fs) = f {
        if let Some(idx) = fs.iter().position(|u| matches!(u, Expr::Pow(b, e) if **b == *t && e.as_i64() == Some(-1))) {
            let g = mul(fs.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, u)| u.clone()).collect());
            if let Some(big_g) = lap(&g, t, s, depth + 1) {
                let u = Expr::sym("§u");
                if let Some(anti) = crate::calculus::integrate(&subst(&big_g, s, &u), &u) {
                    if let Some(top) = crate::calculus::limit(&anti, "§u", &Expr::inf(), crate::calculus::Dir::Minus) {
                        if !top.contains_und() && !top.is_infinite() {
                            return Some(simplify(&sub(top, subst(&anti, &u, s))));
                        }
                    }
                }
            }
        }
    }
    // Hiperbólicas como exponenciales: senh(a·t)·sen(a·t) = (e^(a·t) − e^(−a·t))·sen(a·t)/2
    fn has_hyperbolic(e: &Expr) -> bool {
        matches!(e, Expr::Fun(n, _) if matches!(n.as_str(), "sinh" | "cosh" | "tanh")) || e.operands().into_iter().any(has_hyperbolic)
    }
    if has_hyperbolic(f) {
        let rew = expand(&simplify(&crate::calculus::hyp_to_exp(f)));
        if rew != *f && !has_hyperbolic(&rew) {
            if let Some(r) = lap(&rew, t, s, depth + 2) {
                return Some(crate::calculus::ratsimp_if_smaller(&r));
            }
        }
    }
    // Desarrollar productos de sumas o reducir potencias trigonométricas (sin²(t), sin(a·t)·cos(b·t))
    let ex = expand(f);
    if ex != *f {
        if let Some(r) = lap(&ex, t, s, depth + 1) {
            return Some(r);
        }
    }
    let tr = trigreduce(f);
    if tr != *f {
        if let Some(r) = lap(&tr, t, s, depth + 2) {
            return Some(r);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Transformada inversa de Laplace (`ilt`)
// ---------------------------------------------------------------------------

/// Transformada inversa de Laplace L⁻¹{F(s)}(t).
pub fn ilt(f: &Expr, s: &str, t: &str) -> Option<Expr> {
    let se = Expr::sym(s);
    let te = Expr::sym(t);
    inv_lap(f, &se, &te, 0).map(|r| ratsimp_if_smaller(&simplify(&r)))
}

fn inv_lap(f: &Expr, s: &Expr, t: &Expr, depth: u32) -> Option<Expr> {
    if depth > 10 {
        return None;
    }
    if f.is_zero() {
        return Some(Expr::int(0));
    }
    // Constante c → c · delta(t)
    if f.free_of(s) {
        return Some(mul(vec![f.clone(), func("delta", vec![t.clone()])]));
    }
    // s^(−a) con a > 0 no entero → t^(a − 1)/Γ(a) (1/√s → 1/√(π·t))
    if let Expr::Pow(b, e) = f {
        if **b == *s && e.as_i64().is_none() && numeric::approx(e).is_some_and(|v| v < 0.0) {
            let a = neg((**e).clone());
            return Some(div(pow(t.clone(), sub(a.clone(), Expr::int(1))), func("gamma", vec![a])));
        }
    }
    // Linealidad en sumas
    if let Expr::Add(terms) = f {
        let mut out = Vec::with_capacity(terms.len());
        for u in terms {
            out.push(inv_lap(u, s, t, depth + 1)?);
        }
        return Some(add(out));
    }
    // Constante multiplicativa fuera
    if let Expr::Mul(fs) = f {
        let (consts, vars): (Vec<Expr>, Vec<Expr>) = fs.iter().cloned().partition(|u| u.free_of(s));
        if !consts.is_empty() {
            return Some(mul(vec![mul(consts), inv_lap(&mul(vars), s, t, depth + 1)?]));
        }
        // Retardo temporal: e^(−a·s) · G(s) → unit_step(t − a) · g(t − a)
        for (idx, fac) in fs.iter().enumerate() {
            if let Expr::Pow(b, e) = fac {
                if b.is_sym("e") {
                    if let Some((k, b0)) = linear(e, s) {
                        let a = neg(k);
                        let rest = mul(fs.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, u)| u.clone()).collect());
                        if let Some(g) = inv_lap(&rest, s, t, depth + 1) {
                            let pre = if b0.is_zero() { Expr::int(1) } else { exp(b0) };
                            let shifted = subst(&g, t, &sub(t.clone(), a.clone()));
                            return Some(mul(vec![pre, func("unit_step", vec![sub(t.clone(), a)]), shifted]));
                        }
                    }
                }
            }
        }
    }
    // e^(−a·s) solo → delta(t − a)
    if let Expr::Pow(b, e) = f {
        if b.is_sym("e") {
            if let Some((k, b0)) = linear(e, s) {
                let a = neg(k);
                let pre = if b0.is_zero() { Expr::int(1) } else { exp(b0) };
                return Some(mul(vec![pre, func("delta", vec![sub(t.clone(), a)])]));
            }
        }
    }
    // Intento directo como fracción racional en s (con o sin parámetros)
    let tf = together(f);
    let (num, den) = num_den(&tf);
    if let Some(r) = inv_rational_numeric(&num, &den, s, t) {
        return Some(r);
    }
    if let Some(r) = inv_rational_symbolic(&num, &den, s, t) {
        return Some(r);
    }
    if let Some(r) = inv_simple_poles(&num, &den, s, t) {
        return Some(r);
    }
    // c/√(a·s² + b·s + c) → J₀ o I₀
    if let Expr::Pow(b, e) = f {
        if **e == Expr::frac(-1, 2) {
            if let Some(c) = coeffs(&expand(b), s).filter(|c| c.len() == 3) {
                let h = div(c[1].clone(), mul(vec![Expr::int(2), c[2].clone()]));
                let k = ratsimp(&sub(div(c[0].clone(), c[2].clone()), pow(h.clone(), Expr::int(2))));
                let (up, down) = (is_manifestly_positive(&k), is_manifestly_positive(&neg(k.clone())));
                if up || down {
                    let w = strip_abs(&simplify(&sqrt(if up { k } else { neg(k) })));
                    let g = func(if up { "bessel_j" } else { "bessel_i" }, vec![Expr::int(0), mul(vec![w, t.clone()])]);
                    return Some(div(mul(vec![exp(neg(mul(vec![h, t.clone()]))), g]), sqrt(c[2].clone())));
                }
            }
        }
    }
    // Logaritmos y arcotangentes: L⁻¹{F} = −L⁻¹{F′}/t
    if f.contains_fun_named("log") || f.contains_fun_named("atan") {
        let g = together(&crate::calculus::diff(f, s));
        if !g.contains_fun_named("log") && !g.contains_fun_named("atan") {
            return Some(neg(div(inv_lap(&g, s, t, depth + 1)?, t.clone())));
        }
    }
    None
}

/// Polos simples α ± iβ exactos de un denominador que no se factoriza sobre los racionales
/// (1/(s⁴ + 1)): cada pareja da 2·e^(αt)·(Re c·cos βt − Im c·sen βt).
fn inv_simple_poles(num: &Expr, den: &Expr, s: &Expr, t: &Expr) -> Option<Expr> {
    let Expr::Sym(sn) = s else { return None };
    let (nc, dc) = (coeffs(&expand(num), s)?, coeffs(&expand(den), s)?);
    if dc.len() <= nc.len() || dc.len() > 9 || !dc.iter().all(|c| numeric::approx(c).is_some()) {
        return None;
    }
    let sols = crate::solve::solve_one(&expand(den), sn).ok()?;
    if sols.approximate || sols.values.len() + 1 != dc.len() {
        return None;
    }
    let i = Expr::sym("i");
    let dd = crate::calculus::diff(&expand(den), s);
    let mut out = Vec::new();
    for r in &sols.values {
        let c = coeffs(&expand(r), &i).filter(|c| c.len() <= 2)?;
        let (al, be) = (c[0].clone(), c.get(1).cloned().unwrap_or(Expr::int(0)));
        let sign = numeric::approx(&be)?;
        if sign < 0.0 {
            continue;
        }
        let k = crate::eval::rectform(&div(subst(num, s, r), subst(&dd, s, r)));
        let kc = coeffs(&expand(&k), &i).filter(|c| c.len() <= 2)?;
        let (re, im) = (ratsimp(&kc[0]), ratsimp(&kc.get(1).cloned().unwrap_or(Expr::int(0))));
        let e = exp(mul(vec![al, t.clone()]));
        if sign == 0.0 {
            out.push(mul(vec![re, e]));
        } else {
            let bt = mul(vec![be, t.clone()]);
            out.push(mul(vec![Expr::int(2), e, sub(mul(vec![re, cos(bt.clone())]), mul(vec![im, sin(bt)]))]));
        }
    }
    // Contraste: F(3) = ∫ e^(−3t)·f(t) dt.
    let f = simplify(&add(out));
    let Expr::Sym(tn) = t else { return None };
    let at = 3.0 + sols.values.iter().filter_map(numeric::approx).fold(0.0, f64::max);
    let h = 0.005;
    let g = |u: f64| numeric::eval_at(&f, tn, u).map(|v| v * (-at * u).exp());
    let mut sum = g(0.0)?;
    for j in 1..2400 {
        sum += g(j as f64 * h)? * if j % 2 == 1 { 4.0 } else { 2.0 };
    }
    let want = numeric::eval_at(&div(num.clone(), den.clone()), sn, at)?;
    ((sum * h / 3.0 - want).abs() < 1e-7 * (1.0 + want.abs())).then_some(f)
}

/// Inversa de una función racional de coeficientes numéricos exactos usando `partial_fractions`.
fn inv_rational_numeric(num: &Expr, den: &Expr, s: &Expr, t: &Expr) -> Option<Expr> {
    let Expr::Sym(sn) = s else { return None };
    let pn = Poly::from_expr(&expand(num), sn)?;
    let pd = Poly::from_expr(&expand(den), sn)?;
    let (q, parts) = partial_fractions(&pn, &pd)?;
    let mut out = Vec::new();
    if !q.is_zero() {
        // Parte polinómica solo si es constante (delta)
        if q.degree() == 0 {
            out.push(mul(vec![Expr::Num(Num::Rat(q.c[0].clone())), func("delta", vec![t.clone()])]));
        } else {
            return None;
        }
    }
    let to_e = |r: &num_rational::BigRational| Expr::Num(Num::Rat(r.clone()));
    for part in parts {
        match part.factor.degree() {
            1 => {
                // k / (a·s + b)^m = (k / a^m) / (s + b/a)^m
                let a = to_e(&part.factor.c[1]);
                let b = to_e(&part.factor.c[0]);
                let k = to_e(&part.numer.c[0]);
                let root = neg(div(b, a.clone()));
                let scale = div(k, pow(a, Expr::int(part.power as i64)));
                out.push(mul(vec![scale, inv_linear_pole(&root, part.power, t)]));
            }
            2 => {
                let (c, b, a) = (to_e(&part.factor.c[0]), to_e(&part.factor.c[1]), to_e(&part.factor.c[2]));
                let bn = part.numer.c.get(1).map(to_e).unwrap_or(Expr::int(0));
                let cn = part.numer.c.first().map(to_e).unwrap_or(Expr::int(0));
                out.push(inv_quadratic_pole(&bn, &cn, &a, &b, &c, part.power, t)?);
            }
            _ => return None,
        }
    }
    Some(add(out))
}

/// L⁻¹{1 / (s − r)^m} = t^(m−1) / (m−1)! · e^(r·t)
fn inv_linear_pole(r: &Expr, m: u32, t: &Expr) -> Expr {
    let e_part = if r.is_zero() { Expr::int(1) } else { exp(mul(vec![r.clone(), t.clone()])) };
    if m == 1 {
        return e_part;
    }
    let m1 = m as i64 - 1;
    let fact = func("factorial", vec![Expr::int(m1)]);
    mul(vec![pow(t.clone(), Expr::int(m1)), recip(fact), e_part])
}

/// ¿Es `e` manifiestamente positivo para parámetros reales (p. ej. w², 4·a² + 1)?
fn is_manifestly_positive(e: &Expr) -> bool {
    if numeric::approx(e).is_some_and(|v| v > 0.0) {
        return true;
    }
    let is_even_pow = |f: &Expr| match f {
        Expr::Pow(b, n) => b.free_of_sym("i") && n.as_i64().is_some_and(|k| k > 0 && k % 2 == 0),
        _ => false,
    };
    match e {
        Expr::Pow(..) => is_even_pow(e),
        Expr::Mul(fs) => {
            let (first_ok, rest) = match fs.first() {
                Some(Expr::Num(n)) => (n.is_positive(), &fs[1..]),
                _ => (true, fs.as_slice()),
            };
            first_ok && !rest.is_empty() && rest.iter().all(is_even_pow)
        }
        Expr::Add(ts) => !ts.is_empty() && ts.iter().all(is_manifestly_positive),
        _ => false,
    }
}

fn strip_abs(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) if n == "abs" && a.len() == 1 => a[0].clone(),
        other => other.map(strip_abs),
    }
}

/// L⁻¹{(B·s + C) / (a·s² + b·s + c)^power} para power = 1 o 2 (también con parámetros).
fn inv_quadratic_pole(bn: &Expr, cn: &Expr, a: &Expr, b: &Expr, c: &Expr, power: u32, t: &Expr) -> Option<Expr> {
    // Normaliza a: s² + p·s + q = (s + h)² + k
    let p = div(b.clone(), a.clone());
    let q = div(c.clone(), a.clone());
    let h = div(p.clone(), Expr::int(2));
    let k = ratsimp(&sub(q, pow(h.clone(), Expr::int(2))));
    let scale = recip(pow(a.clone(), Expr::int(power as i64)));
    // B·s + C = B·(s + h) + (C − B·h)
    let c1 = bn.clone();
    let c2 = ratsimp(&sub(cn.clone(), mul(vec![bn.clone(), h.clone()])));
    let damp = if h.is_zero() { Expr::int(1) } else { exp(neg(mul(vec![h, t.clone()]))) };

    if k.is_zero() {
        // Polo doble (s + h)^(2·power)
        let r = neg(div(p, Expr::int(2)));
        let t1 = if c1.is_zero() { Expr::int(0) } else { mul(vec![c1, inv_linear_pole(&r, 2 * power - 1, t)]) };
        let t2 = if c2.is_zero() { Expr::int(0) } else { mul(vec![c2, inv_linear_pole(&r, 2 * power, t)]) };
        return Some(mul(vec![scale, add(vec![t1, t2])]));
    }

    let kv = numeric::approx(&k);
    let pos = kv.is_some_and(|v| v > 0.0) || is_manifestly_positive(&k);
    let neg_k = kv.is_some_and(|v| v < 0.0) || (!pos && is_manifestly_positive(&neg(k.clone())));

    if pos {
        let w = strip_abs(&simplify(&sqrt(k)));
        let wt = mul(vec![w.clone(), t.clone()]);
        match power {
            1 => {
                let term1 = mul(vec![c1, cos(wt.clone())]);
                let term2 = div(mul(vec![c2, sin(wt)]), w);
                return Some(mul(vec![scale, damp, add(vec![term1, term2])]));
            }
            2 => {
                // L⁻¹{(s+h)/((s+h)²+w²)²} = e^(−ht)·t·sin(wt)/(2w)
                // L⁻¹{1/((s+h)²+w²)²} = e^(−ht)·(sin(wt) − wt·cos(wt))/(2w³)
                let term1 = div(mul(vec![c1, t.clone(), sin(wt.clone())]), mul(vec![Expr::int(2), w.clone()]));
                let term2 = div(mul(vec![c2, sub(sin(wt.clone()), mul(vec![wt.clone(), cos(wt)]))]), mul(vec![Expr::int(2), pow(w, Expr::int(3))]));
                return Some(mul(vec![scale, damp, add(vec![term1, term2])]));
            }
            _ => {
                // 1/(s² + k)^(n+1) = −(1/n)·d/dk 1/(s² + k)ⁿ
                let kk = Expr::sym("§k");
                let rt = mul(vec![sqrt(kk.clone()), t.clone()]);
                let (mut g1, mut g2) = (cos(rt.clone()), div(sin(rt), sqrt(kk.clone())));
                for n in 1..power as i64 {
                    g1 = ratsimp(&mul(vec![Expr::frac(-1, n), crate::calculus::diff(&g1, &kk)]));
                    g2 = ratsimp(&mul(vec![Expr::frac(-1, n), crate::calculus::diff(&g2, &kk)]));
                }
                let put = |g: &Expr| subst(g, &kk, &pow(w.clone(), Expr::int(2)));
                let sum = strip_abs(&simplify(&add(vec![mul(vec![c1, put(&g1)]), mul(vec![c2, put(&g2)])])));
                return Some(mul(vec![scale, damp, ratsimp_if_smaller(&sum)]));
            }
        }
    }
    if neg_k && power == 1 {
        let w = strip_abs(&simplify(&sqrt(neg(k))));
        let wt = mul(vec![w.clone(), t.clone()]);
        let term1 = mul(vec![c1, func("cosh", vec![wt.clone()])]);
        let term2 = div(mul(vec![c2, func("sinh", vec![wt])]), w);
        return Some(mul(vec![scale, damp, add(vec![term1, term2])]));
    }
    None
}

/// Inversa simbólica con parámetros: 1/(s − a)^m, (Bs + C)/(a·s² + b·s + c)^m, o producto
/// de dos factores distintos F1·F2 (descomposición simbólica rápida).
fn inv_rational_symbolic(num: &Expr, den: &Expr, s: &Expr, t: &Expr) -> Option<Expr> {
    // 1. Denominador es (a·s + b)^m o (a·s² + b·s + c)^m
    let (base, m) = match den {
        Expr::Pow(b, e) => ((**b).clone(), e.as_i64().filter(|k| (1..=10).contains(k))? as u32),
        other => (other.clone(), 1),
    };
    if let Some(dc) = coeffs(&base, s) {
        let nc = coeffs(num, s)?;
        if dc.len() == 2 && nc.len() == 1 && !dc[1].is_zero() {
            let root = neg(div(dc[0].clone(), dc[1].clone()));
            let scale = div(nc[0].clone(), pow(dc[1].clone(), Expr::int(m as i64)));
            return Some(mul(vec![scale, inv_linear_pole(&root, m, t)]));
        }
        // N(s)/(a·s + b)^m: N en potencias de (s − raíz).
        if dc.len() == 2 && nc.len() as u32 <= m && !dc[1].is_zero() {
            let root = neg(div(dc[0].clone(), dc[1].clone()));
            let scale = pow(dc[1].clone(), Expr::int(-(m as i64)));
            let sh = coeffs(&expand(&subst(num, s, &add(vec![s.clone(), root.clone()]))), s)?;
            let ts = sh.iter().enumerate().map(|(j, c)| mul(vec![c.clone(), inv_linear_pole(&root, m - j as u32, t)])).collect();
            return Some(mul(vec![scale, add(ts)]));
        }
        if dc.len() == 3 && nc.len() <= 2 && !dc[2].is_zero() {
            let bn = nc.get(1).cloned().unwrap_or(Expr::int(0));
            let cn = nc.first().cloned().unwrap_or(Expr::int(0));
            // Si el signo del discriminante no se sabe (como en (s − a)(s − b)), se sigue
            // con el producto de factores lineales de abajo.
            if let Some(r) = inv_quadratic_pole(&bn, &cn, &dc[2], &dc[1], &dc[0], m, t) {
                return Some(r);
            }
        }
    }
    // 2. Producto de dos factores lineales distintos: c / ((s − r1)(s − r2))
    if let Expr::Mul(fs) = den {
        if fs.len() == 2 {
            let c1 = coeffs(&fs[0], s)?;
            let c2 = coeffs(&fs[1], s)?;
            let nc = coeffs(num, s)?;
            if c1.len() == 2 && c2.len() == 2 && nc.len() <= 2 {
                let r1 = neg(div(c1[0].clone(), c1[1].clone()));
                let r2 = neg(div(c2[0].clone(), c2[1].clone()));
                let diff_r = ratsimp(&sub(r1.clone(), r2.clone()));
                if !diff_r.is_zero() {
                    let lead = mul(vec![c1[1].clone(), c2[1].clone()]);
                    let n_r1 = subst(num, s, &r1);
                    let n_r2 = subst(num, s, &r2);
                    let a1 = div(n_r1, mul(vec![lead.clone(), diff_r.clone()]));
                    let a2 = neg(div(n_r2, mul(vec![lead, diff_r])));
                    return Some(add(vec![mul(vec![a1, inv_linear_pole(&r1, 1, t)]), mul(vec![a2, inv_linear_pole(&r2, 1, t)])]));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::Session;

    fn run(s: &str) -> Expr {
        let mut ses = Session::new();
        let out = ses.eval_cell(s);
        assert!(out.error.is_none(), "error en «{s}»: {:?}", out.error);
        out.outputs.last().unwrap().value.clone()
    }

    fn same(a: &Expr, b: &Expr, var: &str) -> bool {
        for x in [0.4, 1.1, 2.3] {
            let va = numeric::eval_at(a, var, x).unwrap();
            let vb = numeric::eval_at(b, var, x).unwrap();
            if (va - vb).abs() > 1e-8 * (1.0 + va.abs()) {
                return false;
            }
        }
        true
    }

    #[test]
    fn laplace_e_inversa() {
        // Directas
        assert!(same(&run("laplace(t^3, t, s)"), &run("6/s^4"), "s"));
        assert!(same(&run("laplace(e^(2*t)*sin(3*t), t, s)"), &run("3/((s - 2)^2 + 9)"), "s"));
        assert!(same(&run("laplace(t*cos(2*t), t, s)"), &run("(s^2 - 4)/(s^2 + 4)^2"), "s"));
        assert!(same(&run("laplace(sinh(2*t), t, s)"), &run("2/(s^2 - 4)"), "s"));
        // Inversas (ida y vuelta)
        assert!(same(&run("ilt(1/(s^2 + 9), s, t)"), &run("sin(3*t)/3"), "t"));
        assert!(same(&run("ilt(s/(s^2 + 4)^2, s, t)"), &run("t*sin(2*t)/4"), "t"));
        assert!(same(&run("ilt((2*s + 5)/(s^2 + 4*s + 13), s, t)"), &run("e^(-2*t)*(2*cos(3*t) + sin(3*t)/3)"), "t"));
        assert!(same(&run("ilt(1/(s*(s + 2)), s, t)"), &run("(1 - e^(-2*t))/2"), "t"));
        // Con parámetros
        let l = run("laplace(sin(w*t), t, s)");
        let back = run("ilt(w/(s^2 + w^2), s, t)");
        assert_eq!(l, run("w/(s^2 + w^2)"));
        assert_eq!(back, run("sin(w*t)"));
    }
}
