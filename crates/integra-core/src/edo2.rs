//! Ecuaciones lineales de segundo orden y″ + p(x)·y′ + q(x)·y = 0 con coeficientes variables:
//! exactas, reducción a la forma normal u″ + I·u = 0 (Airy, Bessel, Euler, coeficientes
//! constantes) y soluciones del tipo x^ρ·e^(s(x))·P(x), con P un polinomio (Hermite, Laguerre,
//! Legendre, el oscilador cuántico, el átomo de hidrógeno…).

use crate::calculus::{diff, integrate};
use crate::expr::Expr;
use crate::numeric;
use crate::poly::{coeffs, expand, ratsimp};
use crate::simplify::{add, div, exp, func, mul, neg, num_den, pow, recip, simplify, sqrt, sub, subst};

/// Dos soluciones independientes, o `None`.
pub fn fundamental(p: &Expr, q: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let Expr::Sym(xn) = x else { return None };
    // Soluciones de la forma polinómica antes que nada: son las más sencillas.
    if let Some(y1) = polynomial(p, q, x, xn) {
        return second(&y1, p, x);
    }
    // Exacta: q = p′, (y′ + p·y)′ = 0.
    if ratsimp(&sub(q.clone(), diff(p, x))).is_zero() {
        let y1 = factor_exp(p, x, -1)?;
        return second(&y1, p, x);
    }
    // Forma normal: y = g·u con g = e^(−½∫p), u″ + I·u = 0.
    let g = simplify(&factor_exp(&mul(vec![crate::expr::Expr::frac(1, 2), p.clone()]), x, -1)?);
    let i = expand(&ratsimp(&sub(q.clone(), add(vec![mul(vec![Expr::frac(1, 4), pow(p.clone(), Expr::int(2))]), mul(vec![Expr::frac(1, 2), diff(p, x)])]))));
    let out = |u1: Expr, u2: Expr| Some((simplify(&mul(vec![g.clone(), u1])), simplify(&mul(vec![g.clone(), u2]))));
    let positive = |e: &Expr| numeric::approx(e).map_or(!e.is_negative_term(), |v| v > 0.0);
    if i.free_of(x) {
        if i.is_zero() {
            return out(Expr::int(1), x.clone());
        }
        let w = |k: Expr| simplify(&mul(vec![plain(&sqrt(k)), x.clone()]));
        return if positive(&i) {
            let w = w(i);
            out(func("sin", vec![w.clone()]), func("cos", vec![w]))
        } else {
            let w = w(neg(i));
            out(exp(w.clone()), exp(neg(w)))
        };
    }
    // Airy: I = α·x + β
    if let Some(c) = coeffs(&i, x) {
        if c.len() == 2 {
            let k = pow(simplify(&neg(c[1].clone())), Expr::frac(1, 3));
            let k = if positive(&neg(c[1].clone())) { k } else { neg(pow(c[1].clone(), Expr::frac(1, 3))) };
            let z = simplify(&mul(vec![k, add(vec![x.clone(), div(c[0].clone(), c[1].clone())])]));
            return out(func("airy_ai", vec![z.clone()]), func("airy_bi", vec![z]));
        }
    }
    // x^ρ·e^s·P(x)
    if let Some(u1) = liouville(&i, x, xn) {
        let (u1, u2) = second(&u1, &Expr::int(0), x)?;
        return out(u1, u2);
    }
    // Bessel: I = A·x^m + B/x²
    let ts = match &i {
        Expr::Add(v) => v.clone(),
        o => vec![o.clone()],
    };
    let mut v: Vec<(Expr, Expr)> = Vec::new();
    for t in &ts {
        let e = simplify(&div(mul(vec![x.clone(), diff(t, x)]), t.clone()));
        if !e.free_of(x) {
            return None;
        }
        let c = simplify(&div(t.clone(), pow(x.clone(), e.clone())));
        match v.iter_mut().find(|p| p.1 == e) {
            Some(p) => p.0 = add(vec![p.0.clone(), c]),
            None => v.push((c, e)),
        }
    }
    let two = Expr::int(-2);
    if v.len() == 1 && v[0].1 != two || v.len() == 2 && v.iter().any(|p| p.1 == two) {
        let b = v.iter().find(|t| t.1 == two).map(|t| t.0.clone()).unwrap_or(Expr::int(0));
        let (a, m) = v.iter().find(|t| t.1 != two)?.clone();
        let c = simplify(&mul(vec![Expr::frac(1, 2), add(vec![m, Expr::int(2)])]));
        let nu = simplify(&ratsimp(&div(plain(&simplify(&sqrt(fac(sub(Expr::frac(1, 4), b))))), c.clone())));
        let real = positive(&a);
        let k = plain(&simplify(&sqrt(if real { a } else { neg(a) })));
        let z = simplify(&mul(vec![div(k, c.clone()), pow(x.clone(), c)]));
        let root = sqrt(x.clone());
        let (f1, f2) = if real { ("bessel_j", "bessel_y") } else { ("bessel_i", "bessel_k") };
        let sol = |f: &str| mul(vec![root.clone(), func(f, vec![nu.clone(), z.clone()])]);
        return out(sol(f1), sol(f2));
    }
    None
}

/// Factorizado, salvo los números.
fn fac(e: Expr) -> Expr {
    let e = simplify(&expand(&e));
    if e.is_num() { e } else { crate::poly::factor(&e) }
}

/// y′ = a + b·y + c·y² (Riccati): y = −u′/(c·u), con u″ − (b + c′/c)·u′ + a·c·u = 0.
pub fn riccati(rhs: &Expr, y: &Expr, x: &Expr, k: &Expr) -> Option<Expr> {
    let v = coeffs(&expand(rhs), y).filter(|v| v.len() == 3 && v.iter().all(|e| e.free_of(y)))?;
    let (a, b, c) = (&v[0], &v[1], &v[2]);
    let p = ratsimp(&neg(add(vec![b.clone(), div(diff(c, x), c.clone())])));
    let q = ratsimp(&mul(vec![a.clone(), c.clone()]));
    let (u1, u2) = fundamental(&p, &q, x)?;
    let u = add(vec![mul(vec![k.clone(), u1]), u2]);
    Some(Expr::eq(y.clone(), simplify(&neg(div(diff(&u, x), mul(vec![c.clone(), u]))))))
}

/// |a| → a: las fórmulas valen con cualquiera de los dos signos.
fn plain(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) if n == "abs" => a[0].clone(),
        o => o.map(plain),
    }
}

/// e^(s·∫p dx), sin valores absolutos en los logaritmos.
fn factor_exp(p: &Expr, x: &Expr, s: i64) -> Option<Expr> {
    if p.is_zero() {
        return Some(Expr::int(1));
    }
    Some(simplify(&exp(expand(&mul(vec![Expr::int(s), plain(&integrate(p, x)?)])))))
}

/// La segunda solución por reducción de orden: y₂ = y₁·∫ e^(−∫p)/y₁² (se deja indicada si no
/// tiene primitiva).
fn second(y1: &Expr, p: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let w = factor_exp(p, x, -1)?;
    let f = simplify(&div(w, pow(y1.clone(), Expr::int(2))));
    let i = match integrate(&f, x) {
        Some(i) => plain(&i),
        None => Expr::fun("integrate", vec![f, x.clone()]),
    };
    // Con logaritmos y senos como si fueran letras se simplifican los cocientes.
    let y2 = mul(vec![y1.clone(), i]);
    let short = if y2.contains_fun_named("integrate") { simplify(&y2) } else { crate::calculus::ratsimp_if_smaller(&expand(&y2)) };
    Some((y1.clone(), simplify(&short)))
}

/// Polinomio que cumple y″ + p·y′ + q·y = 0, de grado 12 como mucho.
fn polynomial(p: &Expr, q: &Expr, x: &Expr, xn: &str) -> Option<Expr> {
    // Con denominador común: A·y″ + B·y′ + C·y = 0
    let (pn, pd) = num_den(&crate::poly::together(p));
    let (qn, qd) = num_den(&crate::poly::together(q));
    let a = mul(vec![pd.clone(), qd.clone()]);
    let b = mul(vec![pn, qd]);
    let c = mul(vec![qn, pd]);
    let ks = [a, b, c].map(|e| coeffs(&expand(&e), x));
    let [Some(a), Some(b), Some(c)] = ks else { return None };
    if c.iter().all(|e| e.is_zero()) {
        return Some(Expr::int(1));
    }
    // El término de mayor grado en xⁿ⁺ᵏ da el grado n.
    let top = |v: &[Expr], k: usize| v.get(k).cloned().unwrap_or(Expr::int(0));
    let k = [a.len() as i64 - 3, b.len() as i64 - 2, c.len() as i64 - 1].into_iter().max()?;
    let lead = |n: i64| {
        add(vec![
            mul(vec![Expr::int(n * (n - 1)), top(&a, (k + 2) as usize)]),
            mul(vec![Expr::int(n), if k + 1 >= 0 { top(&b, (k + 1) as usize) } else { Expr::int(0) }]),
            if k >= 0 { top(&c, k as usize) } else { Expr::int(0) },
        ])
    };
    for n in 1..=12i64 {
        if !simplify(&expand(&lead(n))).is_zero() {
            continue;
        }
        // y = xⁿ + c_{n−1}·xⁿ⁻¹ + …: se despejan los coeficientes de mayor a menor.
        let names: Vec<String> = (0..n).map(|j| format!("§c{j}")).collect();
        let mut y = vec![pow(x.clone(), Expr::int(n))];
        for (j, s) in names.iter().enumerate() {
            y.push(mul(vec![Expr::sym(s), pow(x.clone(), Expr::int(j as i64))]));
        }
        let y = add(y);
        let d1 = diff(&y, x);
        let poly = |v: &[Expr]| add(v.iter().enumerate().map(|(j, c)| mul(vec![c.clone(), pow(x.clone(), Expr::int(j as i64))])).collect());
        let e = expand(&add(vec![mul(vec![poly(&a), diff(&d1, x)]), mul(vec![poly(&b), d1]), mul(vec![poly(&c), y.clone()])]));
        let Some(eqs) = coeffs(&e, x) else { continue };
        let eqs: Vec<Expr> = eqs.into_iter().filter(|e| !e.is_zero()).collect();
        if eqs.is_empty() {
            return Some(y);
        }
        let Ok(sols) = crate::solve::solve_system(&eqs, &names) else { continue };
        if let Some(s) = sols.first() {
            let mut v = y;
            for (n, e) in s {
                v = subst(&v, &Expr::sym(n), e);
            }
            // Las que quedan libres no hacen falta.
            for n in &names {
                v = subst(&v, &Expr::sym(n), &Expr::int(0));
            }
            let _ = xn;
            return Some(fac(v));
        }
    }
    None
}

/// u = x^ρ·e^(s)·P con s polinómico: s′ es la parte entera de √(−I) en el infinito, y ρ sale
/// de la ecuación indicial.
fn liouville(i: &Expr, x: &Expr, xn: &str) -> Option<Expr> {
    // I como polinomio de Laurent
    let ts = match i {
        Expr::Add(v) => v.clone(),
        o => vec![o.clone()],
    };
    let mut c: std::collections::BTreeMap<i64, Vec<Expr>> = Default::default();
    for t in ts {
        let e = simplify(&div(mul(vec![x.clone(), diff(&t, x)]), t.clone())).as_i64()?;
        c.entry(e).or_default().push(simplify(&div(t, pow(x.clone(), Expr::int(e)))));
    }
    let c: std::collections::BTreeMap<i64, Expr> = c.into_iter().map(|(k, v)| (k, add(v))).collect();
    let (&low, _) = c.iter().next()?;
    let (&high, lead) = c.iter().next_back()?;
    if low < -2 || high < 0 || high % 2 != 0 || high > 6 {
        return None;
    }
    let at = |k: i64| c.get(&k).cloned().unwrap_or(Expr::int(0));
    // s′² = −I hasta donde llega un polinomio
    let m = high / 2;
    if numeric::approx(lead).is_some_and(|v| v > 0.0) || numeric::approx(lead).is_none() && !lead.is_negative_term() {
        return None;
    }
    let mut s = vec![Expr::int(0); m as usize + 1];
    s[m as usize] = simplify(&plain(&simplify(&sqrt(neg(lead.clone())))));
    for k in (0..m).rev() {
        // coeficiente de x^(m+k)
        let known: Vec<Expr> = (k + 1..m).map(|j| mul(vec![s[j as usize].clone(), s[(m + k - j) as usize].clone()])).collect();
        s[k as usize] = simplify(&div(sub(neg(at(m + k)), add(known)), mul(vec![Expr::int(2), s[m as usize].clone()])));
    }
    // ρ(ρ − 1) = −I₋₂
    let disc = fac(sub(Expr::frac(1, 4), at(-2)));
    let r = plain(&simplify(&sqrt(disc)));
    let mut rhos = vec![simplify(&add(vec![Expr::frac(1, 2), r.clone()])), simplify(&sub(Expr::frac(1, 2), r))];
    rhos.dedup();
    for sign in [-1i64, 1] {
        for rho in &rhos {
            let ds = add(s.iter().enumerate().map(|(k, c)| mul(vec![Expr::int(sign), c.clone(), pow(x.clone(), Expr::int(k as i64))])).collect());
            // P″ + 2(s′ + ρ/x)P′ + (s″ + s′² + 2ρ·s′/x + ρ(ρ − 1)/x² + I)P = 0
            let h = add(vec![ds.clone(), div(rho.clone(), x.clone())]);
            let p = simplify(&mul(vec![Expr::int(2), h.clone()]));
            let q = ratsimp(&add(vec![diff(&h, x), pow(h.clone(), Expr::int(2)), i.clone()]));
            let base = || {
                let e = add(s.iter().enumerate().map(|(k, c)| mul(vec![Expr::frac(sign, k as i64 + 1), c.clone(), pow(x.clone(), Expr::int(k as i64 + 1))])).collect());
                mul(vec![pow(x.clone(), rho.clone()), exp(e)])
            };
            if q.is_zero() {
                return Some(simplify(&base()));
            }
            if let Some(poly) = polynomial(&p, &q, x, xn) {
                return Some(simplify(&mul(vec![base(), poly])));
            }
        }
    }
    None
}

/// Sistema lineal y′ = A·y + b(t) con A constante: e^(At)·(c + ∫ e^(−As)·b ds).
pub fn linear_system(a: &crate::matrix::M, b: &[Expr], t: &str, c: &[Expr]) -> Result<Vec<Expr>, String> {
    let te = Expr::sym(t);
    let e = crate::matrix::expm(&crate::matrix::scale(a, &te))?;
    let mut col: Vec<Expr> = c.to_vec();
    if b.iter().any(|f| !f.is_zero()) {
        let inv = crate::matrix::expm(&crate::matrix::scale(a, &neg(te.clone())))?;
        let rows = crate::matrix::matmul(&inv, &b.iter().map(|f| vec![f.clone()]).collect())?;
        for (k, r) in rows.iter().enumerate() {
            let f = expand(&r[0]);
            let i = integrate(&f, &te).ok_or("No he encontrado la solución particular del sistema.")?;
            col[k] = add(vec![col[k].clone(), i]);
        }
    }
    let m = crate::matrix::matmul(&e, &col.into_iter().map(|v| vec![v]).collect())?;
    Ok(m.into_iter()
        .map(|r| {
            let e = crate::eval::trigsimp(&simplify(&expand(&r[0])));
            simplify(&expand(&e))
        })
        .collect())
}

/// Solución en serie de potencias en torno a `x0`, con los valores iniciales `y0` (y, y′…):
/// vale para ecuaciones no lineales. `rhs` es la derivada de mayor orden despejada, en función
/// de x y de los símbolos `ds` (y, y′…).
pub fn series(rhs: &Expr, x: &Expr, ds: &[Expr], x0: &Expr, y0: &[Expr], n: usize) -> Option<Expr> {
    let order = ds.len();
    let mut values: Vec<Expr> = y0.to_vec();
    let mut d = rhs.clone();
    let at = |e: &Expr| {
        let e = ds.iter().zip(y0).fold(subst(e, x, x0), |e, (s, v)| subst(&e, s, v));
        simplify(&e)
    };
    while values.len() <= n {
        let v = at(&d);
        if v.contains_und() {
            return None;
        }
        values.push(v);
        // Derivada total: y⁽ᵏ⁾ → la siguiente, y la última es `rhs`.
        let mut t = vec![diff(&d, x)];
        for (k, s) in ds.iter().enumerate() {
            let next = if k + 1 < order { ds[k + 1].clone() } else { rhs.clone() };
            t.push(mul(vec![diff(&d, s), next]));
        }
        d = expand(&simplify(&add(t)));
        if d.size() > 60_000 {
            return None;
        }
    }
    let h = simplify(&sub(x.clone(), x0.clone()));
    let mut fact = num_bigint::BigInt::from(1);
    let mut out = Vec::new();
    for (k, v) in values.into_iter().enumerate() {
        if k > 0 {
            fact *= k;
        }
        out.push(mul(vec![v, recip(Expr::Num(crate::num::Num::big(fact.clone()))), pow(h.clone(), Expr::int(k as i64))]));
    }
    Some(add(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(s: &str) -> Expr {
        simplify(&crate::parse::parse_expr(s).expect(s))
    }

    /// Las dos soluciones cumplen la ecuación y son independientes.
    fn check(p: &str, q: &str) -> (String, String) {
        let x = Expr::sym("x");
        let (p, q) = (e(p), e(q));
        let (y1, y2) = fundamental(&p, &q, &x).unwrap_or_else(|| panic!("sin solución: {p:?} {q:?}"));
        for y in [&y1, &y2] {
            let d1 = diff(y, &x);
            let r = add(vec![diff(&d1, &x), mul(vec![p.clone(), d1.clone()]), mul(vec![q.clone(), y.clone()])]);
            for t in [0.37, 0.71, 1.9] {
                let (v, s) = (numeric::eval_at(&r, "x", t), numeric::eval_at(&d1, "x", t));
                if let (Some(v), Some(s)) = (v, s) {
                    assert!(v.is_nan() || v.abs() < 1e-6 * (1.0 + s.abs()), "{} en {t}: {v}", crate::text::linear(y));
                }
            }
        }
        (crate::text::linear(&y1), crate::text::linear(&y2))
    }

    #[test]
    fn ecuaciones_con_nombre() {
        assert_eq!(check("0", "-x").0, "airy_ai(x)");
        assert_eq!(check("1/x", "1 - 1/x^2").0, "bessel_j(1, x)");
        assert_eq!(check("1/x", "-(1 + 4/x^2)").1, "bessel_k(2, x)");
        // Hermite de grado 3 y Legendre de grado 2
        check("-2*x", "6");
        check("-2*x/(1 - x^2)", "6/(1 - x^2)");
        // Oscilador cuántico, estado n = 2, e hidrógeno (l = 1)
        check("0", "5 - x^2");
        check("0", "-1/4 + 2/x - 2/x^2");
        check("x", "1");
        check("2/x", "1");
        check("0", "x^2");
    }
}
