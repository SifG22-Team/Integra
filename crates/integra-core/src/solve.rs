//! Resolver ecuaciones y sistemas.
//!
//! - Polinomios: grados 1 y 2 con fórmula (también con parámetros), raíces racionales,
//!   bicuadradas y, si no hay forma exacta, raíces aproximadas.
//! - Productos igualados a cero, fracciones (sin las raíces del denominador).
//! - Ecuaciones en una sola «pieza» no polinómica (e^x, sin x, log x, x^(1/2)…):
//!   se resuelve en esa pieza y se invierte (e^(2x) − 3e^x + 2 = 0).
//! - Una raíz cuadrada aislada: se eleva al cuadrado y se comprueban las soluciones.
//! - Sistemas: sustitución (lineales de cualquier tamaño y algunos no lineales).
//! - Si nada de eso sirve: raíces aproximadas buscando cambios de signo.

use crate::calculus::ratsimp_if_smaller;
use crate::expr::{Expr, Rel};
use crate::numeric;
use crate::poly::{coeffs, expand, factor, irreducible_factors, ratsimp, together, Poly};
use crate::simplify::{add, div, func, mul, neg, num_den, pow, simplify, sqrt, sub, subst};

/// Resultado: soluciones exactas, o aproximadas (decimales) con un aviso.
#[derive(Clone, Debug, PartialEq)]
pub struct Solutions {
    pub values: Vec<Expr>,
    pub approximate: bool,
    /// Todas las x valen (la ecuación es una identidad).
    pub all: bool,
}

fn exact(values: Vec<Expr>) -> Solutions {
    Solutions { values, approximate: false, all: false }
}

/// Pasa `a = b` a `a − b` (y una expresión sola se iguala a 0).
pub fn to_zero(eq: &Expr) -> Expr {
    match eq {
        Expr::Rel(Rel::Eq, a, b) => sub((**a).clone(), (**b).clone()),
        other => other.clone(),
    }
}

/// Soluciones de una ecuación en una variable.
pub fn solve_one(eq: &Expr, x: &str) -> Result<Solutions, String> {
    let xe = Expr::sym(x);
    let f = prime_bases(&to_zero(eq), &xe);
    let t = together(&f);
    let (n, d) = num_den(&t);
    let mut sols = solve_zero(&n, &xe, 0)?;
    if sols.all {
        return Ok(sols);
    }
    // Fuera las que anulan el denominador, y las falsas (al elevar al cuadrado).
    sols.values.retain(|s| {
        if !d.free_of(&xe) {
            let dv = subst(&d, &xe, s);
            if dv.is_zero() || dv.contains_und() {
                return false;
            }
        }
        check_numeric(&f, x, s)
    });
    sols.values = dedup(sols.values);
    // De menor a mayor si todas son números reales.
    let approx: Vec<Option<f64>> = sols.values.iter().map(numeric::approx).collect();
    if approx.iter().all(|v| v.is_some()) {
        let mut pairs: Vec<(f64, Expr)> = approx.into_iter().flatten().zip(sols.values.drain(..)).collect();
        pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        sols.values = pairs.into_iter().map(|(_, e)| e).collect();
    }
    Ok(sols)
}

/// Si todas las piezas son potencias de la misma base con exponentes múltiplos de uno
/// de ellos (e^(2x) y e^x), las escribe como potencias de esa: (e^x)².
fn unify_powers(g: &Expr, ks: &[Expr], x: &Expr) -> Option<(Expr, Expr)> {
    if ks.len() < 2 {
        return None;
    }
    let mut parts = Vec::new();
    for k in ks {
        let Expr::Pow(b, n) = k else { return None };
        if !b.free_of(x) || n.free_of(x) {
            return None;
        }
        parts.push(((**b).clone(), (**n).clone()));
    }
    let base = parts[0].0.clone();
    if parts.iter().any(|(b, _)| *b != base) {
        return None;
    }
    'cand: for (_, unit) in &parts {
        let mut repl = Vec::new();
        for (_, n) in &parts {
            let r = ratsimp(&div(n.clone(), unit.clone()));
            match r.as_i64() {
                Some(k) if k >= 1 => repl.push(k),
                _ => continue 'cand,
            }
        }
        let kernel = pow(base.clone(), unit.clone());
        let t = Expr::sym("§k");
        let mut h = g.clone();
        for ((b, n), k) in parts.iter().zip(&repl) {
            h = h.replace(&pow(b.clone(), n.clone()), &pow(t.clone(), Expr::int(*k)));
        }
        let h = simplify(&h);
        if h.free_of(x) {
            return Some((kernel, h));
        }
    }
    None
}

/// Si todas las piezas son potencias fraccionarias de la misma base, la de exponente 1/q y la
/// ecuación escrita con ella.
fn unify_roots(g: &Expr, ks: &[Expr]) -> Option<(Expr, Expr)> {
    use num_integer::Integer;
    if ks.len() < 2 {
        return None;
    }
    let mut parts = Vec::new();
    for k in ks {
        let Expr::Pow(b, n) = k else { return None };
        parts.push(((**b).clone(), n.as_num()?.as_rational()?.clone()));
    }
    let base = parts[0].0.clone();
    if parts.iter().any(|p| p.0 != base) {
        return None;
    }
    let q = parts.iter().fold(num_bigint::BigInt::from(1), |l, p| l.lcm(p.1.denom()));
    let q = i64::try_from(q).ok().filter(|q| *q <= 60)?;
    let t = Expr::sym("§k");
    let mut h = g.clone();
    for (k, p) in ks.iter().zip(&parts) {
        let e = &p.1 * num_rational::BigRational::from_integer(q.into());
        h = h.replace(k, &pow(t.clone(), Expr::Num(crate::num::Num::Rat(e))));
    }
    let h = simplify(&h.replace(&base, &pow(t, Expr::int(q))));
    let (n, _) = num_den(&together(&h));
    Some((Expr::Pow(Box::new(base), Box::new(Expr::frac(1, q))), expand(&n)))
}

/// sen x + sen 2x = 0, 3 sen x + 4 cos x = 5…: con t = tan(w/2) queda un polinomio. Da las
/// soluciones de (−π, π] para el ángulo `w` (el mayor del que todos son múltiplos).
fn trig_equation(g: &Expr, ks: &[Expr], x: &Expr, depth: u32) -> Option<Solutions> {
    use num_integer::Integer;
    // Producto de seno y coseno: a veces es un solo ángulo (sen x·cos x = 1/4 → sen 2x = 1/2).
    let reduced = crate::simplify::trigreduce(g);
    if reduced != *g {
        let mut k2 = Vec::new();
        kernels(&reduced, x, &mut k2);
        if k2.len() == 1 {
            return solve_zero(&reduced, x, depth + 1).ok();
        }
    }
    // Todos los ángulos, múltiplos racionales de x.
    let mut unit: Option<num_rational::BigRational> = None;
    for k in ks {
        let Expr::Fun(_, a) = k else { return None };
        let cs = coeffs(&a[0], x)?;
        if cs.len() != 2 || !cs[0].is_zero() {
            return None;
        }
        let s = cs[1].as_num()?.as_rational()?.clone();
        unit = Some(match unit {
            None => s,
            Some(u) => num_rational::BigRational::new(u.numer().gcd(s.numer()), u.denom().lcm(s.denom())),
        });
    }
    let unit = Expr::Num(crate::num::Num::Rat(unit?));
    let y = Expr::sym("§w");
    let h = simplify(&subst(g, x, &div(y.clone(), unit.clone())));
    let h = expand(&crate::eval::trigexpand(&h));
    let t = Expr::sym("§t");
    let one_t2 = add(vec![Expr::int(1), pow(t.clone(), Expr::int(2))]);
    let (s, c) = (div(mul(vec![Expr::int(2), t.clone()]), one_t2.clone()), div(sub(Expr::int(1), pow(t.clone(), Expr::int(2))), one_t2));
    let p = h
        .replace(&func("tan", vec![y.clone()]), &div(s.clone(), c.clone()))
        .replace(&func("sin", vec![y.clone()]), &s)
        .replace(&func("cos", vec![y.clone()]), &c);
    if !p.free_of(&y) {
        return None;
    }
    let (n, _) = num_den(&together(&simplify(&p)));
    let n = expand(&n);
    let cs = coeffs(&n, &t)?;
    let st = solve_polynomial(&n, &cs, &t, depth + 1).ok()?;
    let mut angles: Vec<Expr> = Vec::new();
    // w = π se escapa al cambio de variable.
    if numeric::eval_at(&h, "§w", std::f64::consts::PI).is_some_and(|v| v.abs() < 1e-12) {
        angles.push(Expr::pi());
    }
    let mut approximate = false;
    for v in st.values {
        if numeric::approx(&v).is_none() && v.symbols().is_empty() {
            continue; // compleja
        }
        let w = simplify(&mul(vec![Expr::int(2), func("atan", vec![v])]));
        // Un múltiplo sencillo de π se da exacto, si de verdad cumple la ecuación.
        let turn = numeric::approx(&w).and_then(|a| {
            let r = a / std::f64::consts::PI;
            (1..=60i64).find(|q| (r * *q as f64 - (r * *q as f64).round()).abs() < 1e-11).map(|q| mul(vec![Expr::frac((r * q as f64).round() as i64, q), Expr::pi()]))
        });
        match turn.filter(|t| simplify(&subst(&h, &y, t)).is_zero()) {
            Some(t) => angles.push(t),
            None => {
                approximate |= w.is_num();
                angles.push(w);
            }
        }
    }
    Some(Solutions { values: angles.into_iter().map(|w| simplify(&div(w, unit.clone()))).collect(), approximate, all: false })
}

/// Potencias de números que son a su vez potencias: 4ˣ = 2²ˣ, para poder juntarlas.
fn prime_bases(e: &Expr, x: &Expr) -> Expr {
    if let Expr::Pow(b, n) = e {
        if let (Some(k), false) = (b.as_num().and_then(|b| b.as_integer()), n.free_of(x)) {
            if k > num_bigint::BigInt::from(3) {
                let fs = crate::num::factor_integer(&k);
                if let [(p, m)] = fs.as_slice() {
                    if *m > 1 {
                        return pow(Expr::Num(crate::num::Num::big(p.clone())), mul(vec![Expr::int(*m as i64), (**n).clone()]));
                    }
                }
            }
        }
    }
    simplify(&e.map(|u| prime_bases(u, x)))
}

/// Comprueba en decimal una solución real (las complejas o con parámetros se aceptan).
fn check_numeric(f: &Expr, x: &str, s: &Expr) -> bool {
    let Some(v) = numeric::approx(s) else { return true };
    match numeric::eval_at(f, x, v) {
        Some(r) if r.is_finite() => r.abs() < 1e-6 * (1.0 + v.abs()),
        Some(_) => false,
        None => true,
    }
}

fn dedup(v: Vec<Expr>) -> Vec<Expr> {
    let mut out: Vec<Expr> = Vec::new();
    for s in v {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// Piezas no polinómicas que contienen x.
fn kernels(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
    if e.free_of(x) {
        return;
    }
    match e {
        Expr::Fun(..) => {
            if !out.contains(e) {
                out.push(e.clone());
            }
        }
        Expr::Pow(b, n) => {
            if !n.free_of(x) || !n.is_integer() {
                if !out.contains(e) {
                    out.push(e.clone());
                }
            } else {
                kernels(b, x, out);
            }
        }
        Expr::Add(_) | Expr::Mul(_) => {
            for o in e.operands() {
                kernels(o, x, out);
            }
        }
        _ => {}
    }
}

fn solve_zero(g: &Expr, x: &Expr, depth: u32) -> Result<Solutions, String> {
    if depth > 8 {
        return Err("la ecuación es demasiado complicada".into());
    }
    let g = simplify(g);
    if g.free_of(x) {
        return Ok(if g.is_zero() { Solutions { values: vec![], approximate: false, all: true } } else { exact(vec![]) });
    }
    if let Some(cs) = coeffs(&g, x) {
        return solve_polynomial(&g, &cs, x, depth);
    }
    // Producto: cada factor a cero
    if let Expr::Mul(fs) = &g {
        let mut out = Vec::new();
        let mut approx = false;
        for f in fs.iter().filter(|f| !f.free_of(x)) {
            // Los factores con exponente negativo no se anulan.
            if let Expr::Pow(_, n) = f {
                if n.is_negative_term() {
                    continue;
                }
            }
            let s = solve_zero(f, x, depth + 1)?;
            approx |= s.approximate;
            out.extend(s.values);
        }
        return Ok(Solutions { values: out, approximate: approx, all: false });
    }
    if let Expr::Pow(b, n) = &g {
        if n.free_of(x) && numeric::approx(n).is_some_and(|v| v > 0.0) {
            return solve_zero(b, x, depth + 1);
        }
    }
    let mut ks = Vec::new();
    kernels(&g, x, &mut ks);
    // Varios logaritmos: log(x) + log(x − 1) − log(6) = 0 → log(x(x − 1)/6) = 0.
    if ks.iter().filter(|k| k.is_fun("log")).count() >= 2 {
        let contracted = crate::eval::logcontract(&g);
        if contracted != g {
            return solve_zero(&contracted, x, depth + 1);
        }
    }
    // Potencias de la misma base: polinomio en la de menor exponente.
    if let Some((k, gt)) = unify_powers(&g, &ks, x) {
        let t = Expr::sym("§k");
        if let Some(cs) = coeffs(&gt, &t) {
            let st = solve_polynomial(&gt, &cs, &t, depth)?;
            let mut out = Vec::new();
            for v in st.values {
                out.extend(invert(&k, &v, x, depth)?);
            }
            return Ok(Solutions { values: out, approximate: st.approximate, all: false });
        }
    }
    // Raíces distintas de lo mismo: x^(1/3) + x^(1/6) = 6 es un polinomio en x^(1/6).
    if let Some((k, gt)) = unify_roots(&g, &ks) {
        let t = Expr::sym("§k");
        if let Some(cs) = coeffs(&gt, &t).filter(|_| gt.free_of(x)) {
            let st = solve_polynomial(&gt, &cs, &t, depth)?;
            let mut out = Vec::new();
            for v in st.values.iter().filter(|v| numeric::approx(v).is_some_and(|v| v >= 0.0)) {
                out.extend(invert(&k, v, x, depth)?);
            }
            return Ok(Solutions { values: out, approximate: st.approximate, all: false });
        }
    }
    // Una sola pieza: polinomio en ella
    if ks.len() == 1 {
        let k = ks[0].clone();
        let t = Expr::sym("§k");
        let gt = simplify(&g.replace(&k, &t));
        if gt.free_of(x) {
            if let Some(cs) = coeffs(&gt, &t) {
                let st = solve_polynomial(&gt, &cs, &t, depth)?;
                let mut out = Vec::new();
                for v in st.values {
                    for s in invert(&k, &v, x, depth)? {
                        out.push(s);
                    }
                }
                return Ok(Solutions { values: out, approximate: st.approximate, all: false });
            }
        }
    }
    // Varios senos y cosenos: polinomio en la tangente del ángulo mitad.
    if depth < 4 && ks.iter().all(|k| matches!(k, Expr::Fun(n, _) if matches!(n.as_str(), "sin" | "cos" | "tan"))) {
        if let Some(s) = trig_equation(&g, &ks, x, depth) {
            return Ok(s);
        }
    }
    // Una raíz cuadrada aislada: c·√b + q = 0 → c²·b − q² = 0
    for k in &ks {
        if let Expr::Pow(b, n) = k {
            if **n == Expr::frac(1, 2) {
                let t = Expr::sym("§r");
                let gt = simplify(&g.replace(k, &t));
                if let Some(cs) = coeffs(&gt, &t) {
                    if cs.len() == 2 {
                        let (q, c) = (cs[0].clone(), cs[1].clone());
                        let squared = expand(&sub(mul(vec![pow(c, Expr::int(2)), (**b).clone()]), pow(q, Expr::int(2))));
                        return solve_zero(&squared, x, depth + 1);
                    }
                }
            }
        }
    }
    // Múltiples valores absolutos: |x − 1| + |x + 2| = 5 → dividir la recta en los ceros interiores.
    let abs_ks: Vec<Expr> = ks
        .iter()
        .filter_map(|k| match k {
            Expr::Fun(n, a) if n == "abs" && a.len() == 1 => Some(a[0].clone()),
            _ => None,
        })
        .collect();
    if abs_ks.len() >= 2 && depth < 4 {
        if let Some(sols) = solve_multi_abs(&g, &abs_ks, x, depth) {
            return Ok(sols);
        }
    }
    // Ecuaciones tipo Lambert W: (a·x + b)·e^(c·x + d) − k = 0  (o e^(c·x + d) = a·x + b)
    if depth < 4 {
        if let Some(sols) = try_lambertw(&g, x) {
            return Ok(sols);
        }
    }
    // Factorizar puede separar piezas (x·e^x − x = x(e^x − 1)).
    let fg = factor(&g);
    if fg != g && matches!(fg, Expr::Mul(_)) {
        return solve_zero(&fg, x, depth + 1);
    }
    numeric_scan(&g, x)
}

/// Resuelve ecuaciones con varios `abs(u_i)` dividiendo la recta real en los ceros de cada `u_i`.
fn solve_multi_abs(g: &Expr, inners: &[Expr], x: &Expr, depth: u32) -> Option<Solutions> {
    let Expr::Sym(xn) = x else { return None };
    let mut cuts: Vec<f64> = Vec::new();
    for u in inners {
        if let Ok(s) = solve_one(u, xn) {
            for v in s.values {
                if let Some(fv) = numeric::approx(&v) {
                    if fv.is_finite() {
                        cuts.push(fv);
                    }
                }
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
    if cuts.is_empty() || cuts.len() > 12 {
        return None;
    }
    // Puntos de muestra en cada intervalo (−∞, c₀), (c₀, c₁), …, (c_{k-1}, +∞)
    let mut intervals: Vec<(f64, f64, f64)> = Vec::new();
    intervals.push((f64::NEG_INFINITY, cuts[0], cuts[0] - 1.0));
    for w in cuts.windows(2) {
        intervals.push((w[0], w[1], 0.5 * (w[0] + w[1])));
    }
    let last = *cuts.last()?;
    intervals.push((last, f64::INFINITY, last + 1.0));

    fn resolve_abs_at(e: &Expr, x: &Expr, xn: &str, pt: f64) -> Option<Expr> {
        match e {
            Expr::Fun(n, a) if n == "abs" && a.len() == 1 && !a[0].free_of(x) => {
                let inner = resolve_abs_at(&a[0], x, xn, pt)?;
                let v = numeric::eval_at(&inner, xn, pt)?;
                Some(if v >= 0.0 { inner } else { neg(inner) })
            }
            other => {
                let mut ok = true;
                let mapped = other.map(|u| match resolve_abs_at(u, x, xn, pt) {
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

    let mut values = Vec::new();
    let mut approximate = false;
    for (lo, hi, mid) in intervals {
        let Some(piece) = resolve_abs_at(g, x, xn, mid) else { continue };
        if let Ok(sols) = solve_zero(&piece, x, depth + 1) {
            approximate |= sols.approximate;
            for v in sols.values {
                if let Some(fv) = numeric::approx(&v) {
                    if fv >= lo - 1e-7 && fv <= hi + 1e-7 && check_numeric(g, xn, &v) {
                        values.push(v);
                    }
                }
            }
        }
    }
    Some(Solutions { values: dedup(values), approximate, all: false })
}

/// Resuelve ecuaciones reducibles a la función W de Lambert:
/// `(a·x + b)·e^(c·x + d) + k = 0`  =>  `x = (W(−c·k·e^(c·b/a − d) / a) − c·b/a) / c`.
fn try_lambertw(g: &Expr, x: &Expr) -> Option<Solutions> {
    // Encuentra una única pieza e^(c·x + d) con c ≠ 0
    let mut ks = Vec::new();
    kernels(g, x, &mut ks);
    if ks.len() != 1 {
        return None;
    }
    let Expr::Pow(eb, exp_arg) = &ks[0] else { return None };
    if !eb.is_sym("e") {
        return None;
    }
    let ec = coeffs(exp_arg, x)?;
    if ec.len() != 2 || ec[1].is_zero() {
        return None;
    }
    let (d, c) = (ec[0].clone(), ec[1].clone());
    // g lineal en e^(c·x + d): P(x)·e^(c·x + d) + Q(x) = 0
    let t = Expr::sym("§ew");
    let gt = simplify(&g.replace(&ks[0], &t));
    let cs = coeffs(&gt, &t)?;
    if cs.len() != 2 {
        return None;
    }
    let (q, p) = (cs[0].clone(), cs[1].clone());
    // Caso 1: P(x) = a·x + b (a ≠ 0) y Q(x) = k (constante ≠ 0)
    // Caso 2: P(x) = k (constante ≠ 0) y Q(x) = a·x + b (a ≠ 0) -> (a·x + b)·e^(−c·x − d) + k = 0
    let (a, b, k, c_eff, d_eff) = if q.free_of(x) && !q.is_zero() {
        let pc = coeffs(&p, x)?;
        if pc.len() != 2 || pc[1].is_zero() {
            return None;
        }
        (pc[1].clone(), pc[0].clone(), q, c, d)
    } else if p.free_of(x) && !p.is_zero() {
        let qc = coeffs(&q, x)?;
        if qc.len() != 2 || qc[1].is_zero() {
            return None;
        }
        (qc[1].clone(), qc[0].clone(), p, neg(c), neg(d))
    } else {
        return None;
    };
    // (a·x + b)·e^(c_eff·x + d_eff) = −k
    // Sea u = c_eff·(x + b/a): u·e^u = (−k·c_eff/a)·e^(c_eff·b/a − d_eff)
    let rhs_w = simplify(&mul(vec![
        div(mul(vec![neg(k), c_eff.clone()]), a.clone()),
        pow(Expr::sym("e"), sub(div(mul(vec![c_eff.clone(), b.clone()]), a.clone()), d_eff)),
    ]));
    // Comprueba que está en el dominio real de W₀ (≥ −1/e) si es numérico.
    if let Some(rv) = numeric::approx(&rhs_w) {
        if rv < -std::f64::consts::E.recip() - 1e-12 {
            return Some(exact(vec![]));
        }
    }
    let w = func("lambertw", vec![rhs_w]);
    let sol = simplify(&ratsimp_if_smaller(&sub(div(w, c_eff), div(b, a))));
    Some(exact(vec![sol]))
}

/// Invierte k = v para despejar x.
fn invert(k: &Expr, v: &Expr, x: &Expr, depth: u32) -> Result<Vec<Expr>, String> {
    let targets: Vec<(Expr, Expr)> = match k {
        Expr::Fun(name, a) if a.len() == 1 => {
            let u = a[0].clone();
            match name.as_str() {
                "sin" => {
                    let p = func("asin", vec![v.clone()]);
                    vec![(u.clone(), p.clone()), (u, sub(Expr::pi(), p))]
                }
                "cos" => {
                    let p = func("acos", vec![v.clone()]);
                    vec![(u.clone(), p.clone()), (u, neg(p))]
                }
                "tan" => vec![(u, func("atan", vec![v.clone()]))],
                "asin" => vec![(u, func("sin", vec![v.clone()]))],
                "acos" => vec![(u, func("cos", vec![v.clone()]))],
                "atan" => vec![(u, func("tan", vec![v.clone()]))],
                "log" => vec![(u, pow(Expr::sym("e"), v.clone()))],
                "abs" => vec![(u.clone(), v.clone()), (u, neg(v.clone()))],
                "sinh" => vec![(u, func("asinh", vec![v.clone()]))],
                "cosh" => vec![(u, func("acosh", vec![v.clone()]))],
                "tanh" => vec![(u, func("atanh", vec![v.clone()]))],
                _ => return Err(format!("no sé despejar dentro de «{name}»")),
            }
        }
        Expr::Pow(b, n) if n.free_of(x) => {
            // b^n = v → b = v^(1/n)
            let inv = div(Expr::int(1), (**n).clone());
            let mut t = vec![((**b).clone(), pow(v.clone(), inv.clone()))];
            if n.as_num().and_then(|q| q.as_rational()).is_some_and(|q| q.numer() % 2u32 == num_bigint::BigInt::from(0)) {
                t.push(((**b).clone(), neg(pow(v.clone(), inv))));
            }
            t
        }
        Expr::Pow(b, n) if b.free_of(x) => {
            // b^n = v → n = log_b(v)
            if numeric::approx(v).is_some_and(|w| w <= 0.0) {
                return Ok(vec![]);
            }
            let l = if b.is_sym("e") { func("log", vec![v.clone()]) } else { func("log", vec![v.clone(), (**b).clone()]) };
            vec![((**n).clone(), l)]
        }
        // uᵘ = v → u = e^(W(ln v))
        Expr::Pow(b, n) if b == n => vec![((**b).clone(), pow(Expr::sym("e"), func("lambertw", vec![func("log", vec![v.clone()])])))],
        _ => return Err("no sé despejar la incógnita".into()),
    };
    let mut out = Vec::new();
    for (u, val) in targets {
        if val.contains_und() {
            continue;
        }
        let s = solve_zero(&sub(u, val), x, depth + 1)?;
        out.extend(s.values);
    }
    Ok(out)
}

fn solve_polynomial(g: &Expr, cs: &[Expr], x: &Expr, depth: u32) -> Result<Solutions, String> {
    let deg = cs.len() - 1;
    if deg == 1 {
        return Ok(exact(vec![ratsimp_if_smaller(&neg(div(cs[0].clone(), cs[1].clone())))]));
    }
    let numeric_coeffs = cs.iter().all(|c| c.as_num().and_then(|n| n.as_rational()).is_some());
    if !numeric_coeffs {
        if deg == 2 {
            return Ok(exact(quadratic(&cs[2], &cs[1], &cs[0])));
        }
        // π·x⁵ − π·x: dividiendo por el primer coeficiente puede quedar con fracciones.
        let lead = cs[deg].clone();
        let scaled: Vec<Expr> = cs.iter().map(|c| ratsimp_if_smaller(&div(c.clone(), lead.clone()))).collect();
        if scaled.iter().all(|c| c.as_num().and_then(|n| n.as_rational()).is_some()) {
            let h = add(scaled.iter().enumerate().map(|(k, c)| mul(vec![c.clone(), pow(x.clone(), Expr::int(k as i64))])).collect());
            return solve_polynomial(&h, &scaled, x, depth + 1);
        }
        // Con parámetros: factorizar puede ayudar (si de verdad separa algo).
        let fg = factor(g);
        if let Expr::Mul(fs) = &fg {
            let pieces = fs.iter().filter(|f| !f.free_of(x)).count();
            if pieces > 1 && depth < 6 {
                return solve_zero(&fg, x, depth + 1);
            }
        }
        // Coeficientes complejos (z³ = 8·i): raíces exactas de binomios y cuadráticas complejas.
        if !g.free_of_sym("i") {
            if let Expr::Sym(name) = x {
                let _ = name;
                // zⁿ = w: las n raíces |w|^(1/n)·(cos((θ + 2kπ)/n) + i·sen((θ + 2kπ)/n)).
                if (2..=12).contains(&deg) && scaled[1..deg].iter().all(|c| c.is_zero()) {
                    let (re, im) = crate::complex::split_re_im(&neg(scaled[0].clone()));
                    let (re, im) = (simplify(&re), simplify(&im));
                    if let (Some(rv), Some(iv)) = (numeric::approx(&re), numeric::approx(&im)) {
                        let modulus = simplify(&sqrt(add(vec![pow(re.clone(), Expr::int(2)), pow(im.clone(), Expr::int(2))])));
                        let half_pi = div(Expr::pi(), Expr::int(2));
                        let theta = if iv == 0.0 {
                            if rv >= 0.0 { Expr::int(0) } else { Expr::pi() }
                        } else if rv == 0.0 {
                            if iv > 0.0 { half_pi } else { neg(half_pi) }
                        } else {
                            let base = func("atan", vec![div(im.clone(), re.clone())]);
                            if rv > 0.0 { base } else { add(vec![base, Expr::pi()]) }
                        };
                        let n = Expr::int(deg as i64);
                        let radius = pow(modulus, div(Expr::int(1), n.clone()));
                        let values = (0..deg as i64)
                            .map(|k| {
                                let angle = simplify(&div(add(vec![theta.clone(), mul(vec![Expr::int(2 * k), Expr::pi()])]), n.clone()));
                                let unit = add(vec![func("cos", vec![angle.clone()]), mul(vec![Expr::sym("i"), func("sin", vec![angle])])]);
                                simplify(&crate::poly::expand(&mul(vec![radius.clone(), unit])))
                            })
                            .collect();
                        return Ok(exact(values));
                    }
                }
            }
        }
        // Coeficientes que son números (π, √2…): raíces aproximadas.
        if let Some(cf) = cs.iter().map(numeric::approx).collect::<Option<Vec<f64>>>() {
            let values = numeric::poly_roots(&cf)
                .into_iter()
                .map(|(re, im)| if im == 0.0 { Expr::float(re) } else { add(vec![Expr::float(re), mul(vec![Expr::float(im), Expr::sym("i")])]) })
                .collect();
            return Ok(Solutions { values, approximate: true, all: false });
        }
        return Err("con parámetros solo sé resolver ecuaciones de grado 1 y 2".into());
    }
    let Expr::Sym(xn) = x else { return Err("incógnita no válida".into()) };
    let p = Poly::from_expr(g, xn).ok_or("polinomio no válido")?;
    let mut values = Vec::new();
    let mut approximate = false;
    let mut factors = irreducible_factors(&p.primitive().1);
    // xᵈ = c entero (x⁵ = 32): las raíces por ángulos, no factor a factor.
    let d = p.degree();
    if (3..=24).contains(&d) && !p.c[0].is_zero_r() && (1..d).all(|k| p.c[k].is_zero_r()) && factors.iter().any(|f| f.0.degree() > 2) {
        factors = vec![(p.primitive().1, 1)];
    }
    for (f, _) in factors {
        let r = |k: usize| Expr::Num(crate::num::Num::Rat(f.c[k].clone()));
        match f.degree() {
            1 => values.push(div(neg(r(0)), r(1))),
            2 => values.extend(quadratic(&r(2), &r(1), &r(0))),
            4 if f.c[1].is_zero_r() && f.c[3].is_zero_r() && !f.c[2].is_zero_r() => {
                // Bicuadrada: y = x²
                for y in quadratic(&r(4), &r(2), &r(0)) {
                    let s = sqrt(y);
                    values.push(neg(s.clone()));
                    values.push(s);
                }
            }
            d if d >= 3 && (1..d).all(|k| f.c[k].is_zero_r()) => {
                // Binomia a·x^d + c = 0 → x^d = −c/a: la raíz real y las complejas, por ángulos.
                let rhs = simplify(&div(neg(r(0)), r(d)));
                if d % 2 == 1 {
                    let rv = numeric::approx(&rhs).unwrap_or(1.0);
                    let root = if rv < 0.0 {
                        neg(pow(neg(rhs), Expr::frac(1, d as i64)))
                    } else {
                        pow(rhs, Expr::frac(1, d as i64))
                    };
                    values.push(root);
                    if d <= 24 {
                        values.extend(turns(&pow(simplify(&func("abs", vec![div(neg(r(0)), r(d))])), Expr::frac(1, d as i64)), d as i64, rv < 0.0));
                    }
                } else if numeric::approx(&rhs).is_some_and(|v| v > 0.0) {
                    let root = pow(rhs, Expr::frac(1, d as i64));
                    values.push(neg(root.clone()));
                    values.push(root.clone());
                    if d <= 24 {
                        values.extend(turns(&root, d as i64, false));
                    }
                } else {
                    values.extend(turns(&pow(neg(rhs), Expr::frac(1, d as i64)), d as i64, true));
                }
            }
            d if d >= 4 && exponent_step(&f) > 1 && d / exponent_step(&f) <= 2 => {
                // Polinomio de grado 2 en xᵏ: primero y = xᵏ y luego las raíces de cada y.
                let k = exponent_step(&f);
                for y in quadratic(&r(2 * k), &r(k), &r(0)) {
                    let s = solve_polynomial(&sub(pow(x.clone(), Expr::int(k as i64)), y.clone()), &[neg(y)].into_iter().chain((1..k).map(|_| Expr::int(0))).chain([Expr::int(1)]).collect::<Vec<_>>(), x, depth + 1)?;
                    approximate |= s.approximate;
                    values.extend(s.values);
                }
            }
            _ => {
                approximate = true;
                let cf: Vec<f64> = f.c.iter().map(crate::num::rat_to_f64).collect();
                for (re, im) in numeric::poly_roots(&cf) {
                    values.push(if im == 0.0 { Expr::float(re) } else { add(vec![Expr::float(re), mul(vec![Expr::float(im), Expr::sym("i")])]) });
                }
            }
        }
    }
    let values = values.into_iter().map(|v| simplify(&v)).collect();
    Ok(Solutions { values, approximate, all: false })
}

trait IsZeroR {
    fn is_zero_r(&self) -> bool;
}
impl IsZeroR for num_rational::BigRational {
    fn is_zero_r(&self) -> bool {
        num_traits::Zero::is_zero(self)
    }
}

/// Máximo común divisor de los exponentes de un polinomio (x⁶ − x³ − 1 → 3).
fn exponent_step(f: &Poly) -> usize {
    use num_integer::Integer;
    f.c.iter().enumerate().skip(1).filter(|(_, c)| !c.is_zero_r()).fold(0, |g, (k, _)| g.gcd(&k))
}

/// Las raíces d-ésimas que no son reales, de módulo `radius` (de un número negativo si `minus`).
fn turns(radius: &Expr, d: i64, minus: bool) -> Vec<Expr> {
    (0..d)
        .map(|k| if minus { 2 * k + 1 } else { 2 * k })
        .filter(|s| s % d != 0)
        .map(|s| {
            let angle = simplify(&mul(vec![Expr::frac(s, d), Expr::pi()]));
            let part = |name: &str| mul(vec![radius.clone(), func(name, vec![angle.clone()])]);
            simplify(&add(vec![part("cos"), mul(vec![Expr::sym("i"), part("sin")])]))
        })
        .collect()
}

/// Raíces de a x² + b x + c.
fn quadratic(a: &Expr, b: &Expr, c: &Expr) -> Vec<Expr> {
    let disc = simplify(&sub(pow(b.clone(), Expr::int(2)), mul(vec![Expr::int(4), a.clone(), c.clone()])));
    let two_a = mul(vec![Expr::int(2), a.clone()]);
    if disc.is_zero() {
        return vec![ratsimp_if_smaller(&neg(div(b.clone(), two_a)))];
    }
    let s = sqrt(disc);
    // Sin letras, desarrolladas: (−2 ± 4i)/2 = −1 ± 2i, (−2 ± 2√2)/2 = −1 ± √2.
    let tidy = |e: Expr| if e.symbols().is_empty() { crate::poly::expand(&e) } else { ratsimp_if_smaller(&e) };
    let mut v = vec![tidy(div(sub(neg(b.clone()), s.clone()), two_a.clone())), tidy(div(add(vec![neg(b.clone()), s]), two_a))];
    // Ordenadas de menor a mayor si son números reales.
    if let (Some(p), Some(q)) = (numeric::approx(&v[0]), numeric::approx(&v[1])) {
        if p > q {
            v.swap(0, 1);
        }
    }
    v
}

/// Último recurso: raíces aproximadas en [−100, 100] buscando cambios de signo.
fn numeric_scan(g: &Expr, x: &Expr) -> Result<Solutions, String> {
    let Expr::Sym(xn) = x else { return Err("incógnita no válida".into()) };
    let f = |t: f64| numeric::eval_at(g, xn, t).unwrap_or(f64::NAN);
    if numeric::eval_at(g, xn, 0.5).is_none() {
        return Err("no sé resolver esta ecuación (tiene otras letras además de la incógnita)".into());
    }
    let mut roots: Vec<f64> = Vec::new();
    let n = 4000;
    let (lo, hi) = (-100.0, 100.0);
    let step = (hi - lo) / n as f64;
    let mut prev = (lo, f(lo));
    for i in 1..=n {
        let t = lo + step * i as f64;
        let v = f(t);
        if prev.1.is_finite() && v.is_finite() && prev.1.signum() != v.signum() {
            if let Some(r) = numeric::find_root(&f, prev.0, t) {
                // Un salto (polo) cambia de signo sin raíz: se comprueba.
                if f(r).abs() < 1e-8 * (1.0 + r.abs()) && !roots.iter().any(|q| (q - r).abs() < 1e-9) {
                    roots.push(r);
                }
            }
        } else if v == 0.0 && !roots.iter().any(|q| (q - t).abs() < 1e-9) {
            roots.push(t);
        }
        prev = (t, v);
    }
    if roots.is_empty() {
        return Err("no he encontrado soluciones (ni exactas ni aproximadas entre −100 y 100)".into());
    }
    // Un entero que cumple la ecuación exactamente se da como entero (2ˣ = x² en 2 y 4).
    let mut approximate = false;
    let values = roots
        .into_iter()
        .map(|r| {
            if (r - r.round()).abs() < 1e-9 {
                let k = Expr::int(r.round() as i64);
                if simplify(&subst(g, x, &k)).is_zero() {
                    return k;
                }
            }
            approximate = true;
            Expr::float(r)
        })
        .collect();
    Ok(Solutions { values, approximate, all: false })
}

// ---------------------------------------------------------------------------
// Sistemas
// ---------------------------------------------------------------------------

/// Resuelve un sistema por sustitución; si es no lineal sin despeje algebraico,
/// intenta Newton-Raphson multivariable numérico.
pub fn solve_system(eqs: &[Expr], vars: &[String]) -> Result<Vec<Vec<(String, Expr)>>, String> {
    let zs: Vec<Expr> = eqs.iter().map(|e| simplify(&to_zero(e))).collect();
    if let Some(sols) = polynomial_system(&zs, vars) {
        return Ok(sols);
    }
    match system_rec(zs.clone(), vars.to_vec(), 0) {
        Ok(mut sols) => {
            for s in &mut sols {
                for (_, v) in s.iter_mut() {
                    *v = ratsimp_if_smaller(v);
                }
                s.sort_by_key(|(n, _)| vars.iter().position(|v| v == n).unwrap_or(usize::MAX));
            }
            Ok(sols)
        }
        Err(err) => {
            if zs.len() == vars.len() && (1..=6).contains(&vars.len()) {
                if let Some(num_sols) = newton_system(&zs, vars) {
                    return Ok(num_sols);
                }
            }
            Err(err)
        }
    }
}

/// Sistema polinómico no lineal con coeficientes racionales: todas sus soluciones, con bases de
/// Gröbner. `None` si no es de ese tipo, si tiene infinitas o si no acaba a tiempo.
fn polynomial_system(zs: &[Expr], vars: &[String]) -> Option<Vec<Vec<(String, Expr)>>> {
    use crate::mpoly::MPoly;
    if vars.len() < 2 || zs.len() < vars.len() {
        return None;
    }
    let fr: Vec<(MPoly, MPoly)> = zs.iter().map(|e| MPoly::fraction(e, vars)).collect::<Option<_>>()?;
    let ps: Vec<MPoly> = fr.iter().map(|f| f.0.clone()).filter(|p| !p.is_zero()).collect();
    if ps.iter().all(|p| p.total_degree() <= 1) {
        return None;
    }
    let mut sols = crate::reloj::within(std::time::Duration::from_secs(12), || crate::groebner::solve(&ps)).flatten()?;
    // Fuera las que anulan un denominador.
    let ve: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
    for (_, d) in fr.iter().filter(|f| !f.1.is_const()) {
        let d = d.to_expr(&ve);
        sols.retain(|s| {
            let v = simplify(&expand(&ve.iter().zip(&s.values).fold(d.clone(), |e, (x, v)| subst(&e, x, v))));
            let size = numeric::approx(&v).map(f64::abs).or_else(|| crate::complex::eval_complex_f64(&v).map(|c| c.0.hypot(c.1)));
            size.is_none_or(|a| a > 1e-9)
        });
    }
    // Primero las reales, de menor a mayor.
    let key = |s: &crate::groebner::Solution| -> (bool, Vec<f64>) {
        let real: Option<Vec<f64>> = s.values.iter().map(numeric::approx).collect();
        match real {
            Some(v) => (false, v),
            None => (true, s.values.iter().flat_map(|e| numeric::approx(e).map(|v| (v, 0.0)).or_else(|| crate::complex::eval_complex_f64(e)).map(|c| [c.0, c.1]).unwrap_or([0.0; 2])).collect()),
        }
    };
    let mut keyed: Vec<_> = sols.into_iter().map(|s| (key(&s), s)).collect();
    keyed.sort_by(|a, b| a.0 .0.cmp(&b.0 .0).then_with(|| a.0 .1.iter().zip(&b.0 .1).map(|(p, q)| p.total_cmp(q)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)));
    Some(keyed.into_iter().map(|(_, s)| vars.iter().cloned().zip(s.values).collect()).collect())
}

/// Newton-Raphson multivariable para sistemas no lineales F(x) = 0 con varios arranques.
fn newton_system(fs: &[Expr], vars: &[String]) -> Option<Vec<Vec<(String, Expr)>>> {
    let n = vars.len();
    // Comprueba que no haya símbolos desconocidos aparte de las incógnitas.
    let probe = vec![0.37; n];
    let eval_f = |pt: &[f64]| -> Option<Vec<f64>> {
        fs.iter()
            .map(|f| numeric::eval_with(f, &|s| vars.iter().position(|v| v == s).map(|i| pt[i])).filter(|v| v.is_finite()))
            .collect()
    };
    eval_f(&probe)?;
    // Jacobiana simbólica
    let jac: Vec<Vec<Expr>> = fs
        .iter()
        .map(|f| vars.iter().map(|v| crate::calculus::diff(f, &Expr::sym(v))).collect())
        .collect();
    let eval_j = |pt: &[f64]| -> Option<Vec<Vec<f64>>> {
        jac.iter()
            .map(|row| {
                row.iter()
                    .map(|e| numeric::eval_with(e, &|s| vars.iter().position(|v| v == s).map(|i| pt[i])).filter(|v| v.is_finite()))
                    .collect()
            })
            .collect()
    };
    let mut starts: Vec<Vec<f64>> = vec![vec![0.5; n], vec![-0.5; n], vec![1.5; n], vec![-1.5; n], vec![0.1; n]];
    if n == 2 {
        for &a in &[-2.0, 0.0, 2.0] {
            for &b in &[-2.0, 0.0, 2.0] {
                starts.push(vec![a + 0.13, b - 0.17]);
            }
        }
    }
    let mut found: Vec<Vec<f64>> = Vec::new();
    for s0 in starts {
        let mut x = s0;
        for _ in 0..80 {
            let Some(fx) = eval_f(&x) else { break };
            let norm_f: f64 = fx.iter().map(|v| v * v).sum::<f64>().sqrt();
            if norm_f < 1e-11 {
                if !found.iter().any(|p| p.iter().zip(&x).all(|(a, b)| (a - b).abs() < 1e-6)) {
                    found.push(x);
                }
                break;
            }
            let Some(jx) = eval_j(&x) else { break };
            let Some(dx) = solve_linear_f64(jx, fx.iter().map(|v| -v).collect()) else { break };
            let step_norm: f64 = dx.iter().map(|v| v * v).sum::<f64>().sqrt();
            if !step_norm.is_finite() || step_norm > 1e6 {
                break;
            }
            // Búsqueda lineal simple (amortiguación)
            let mut alpha = 1.0;
            let mut accepted = false;
            for _ in 0..6 {
                let cand: Vec<f64> = x.iter().zip(&dx).map(|(xi, di)| xi + alpha * di).collect();
                if let Some(fc) = eval_f(&cand) {
                    let nc: f64 = fc.iter().map(|v| v * v).sum::<f64>().sqrt();
                    if nc < norm_f || alpha <= 0.125 {
                        x = cand;
                        accepted = true;
                        break;
                    }
                }
                alpha *= 0.5;
            }
            if !accepted {
                break;
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    Some(
        found
            .into_iter()
            .map(|pt| {
                vars.iter()
                    .zip(pt)
                    .map(|(v, val)| {
                        let clean = if (val - val.round()).abs() < 1e-10 { Expr::int(val.round() as i64) } else { Expr::float(val) };
                        (v.clone(), clean)
                    })
                    .collect()
            })
            .collect(),
    )
}

fn solve_linear_f64(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let mut piv = col;
        for r in (col + 1)..n {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        if a[piv][col].abs() < 1e-14 {
            return None;
        }
        a.swap(col, piv);
        b.swap(col, piv);
        let d = a[col][col];
        for v in &mut a[col][col..n] {
            *v /= d;
        }
        b[col] /= d;
        let piv_row = a[col].clone();
        let pb = b[col];
        for r in 0..n {
            if r != col {
                let factor = a[r][col];
                for c in col..n {
                    a[r][c] -= factor * piv_row[c];
                }
                b[r] -= factor * pb;
            }
        }
    }
    Some(b)
}

// ---------------------------------------------------------------------------
// Inecuaciones en una variable (<, <=, >, >=)
// ---------------------------------------------------------------------------

/// Resultado de una inecuación: `all` (toda la recta real) o una lista de intervalos/condiciones.
#[derive(Clone, Debug, PartialEq)]
pub struct IneqSolution {
    pub intervals: Vec<Expr>,
    pub all: bool,
}

/// Resuelve una inecuación en una variable (`x^2 - 4 < 0`, `|x - 2| <= 3`, `(x-1)/(x+2) >= 0`…).
pub fn solve_ineq(rel: &Expr, x: &str) -> Result<IneqSolution, String> {
    let Expr::Rel(op, lhs, rhs) = rel else {
        return Err("No es una inecuación.".into());
    };
    let (want_pos, allow_zero) = match op {
        Rel::Gt => (true, false),
        Rel::Ge => (true, true),
        Rel::Lt => (false, false),
        Rel::Le => (false, true),
        _ => return Err("Se esperaba <, <=, > o >=.".into()),
    };
    let xe = Expr::sym(x);
    let f = simplify(&sub((**lhs).clone(), (**rhs).clone()));
    if f.free_of(&xe) {
        let Some(v) = numeric::approx(&f) else {
            return Err("No puedo decidir el signo de una expresión con parámetros.".into());
        };
        let holds = if want_pos {
            if allow_zero { v >= 0.0 } else { v > 0.0 }
        } else if allow_zero {
            v <= 0.0
        } else {
            v < 0.0
        };
        return Ok(IneqSolution { intervals: vec![], all: holds });
    }
    // Puntos críticos: ceros de f, polos del denominador y puntos de cambio de abs(u).
    let mut crit: Vec<(f64, Expr)> = Vec::new();
    let mut push_roots = |e: &Expr| {
        if let Ok(sols) = solve_one(e, x) {
            for s in sols.values {
                if let Some(v) = numeric::approx(&s) {
                    if v.is_finite() {
                        crit.push((v, s));
                    }
                }
            }
        }
    };
    push_roots(&f);
    let (_, den) = num_den(&together(&f));
    if !den.free_of(&xe) {
        push_roots(&den);
    }
    fn collect_abs_inner(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Fun(n, a) if n == "abs" && a.len() == 1 && !a[0].free_of(x) => {
                out.push(a[0].clone());
                collect_abs_inner(&a[0], x, out);
            }
            _ => {
                for o in e.operands() {
                    collect_abs_inner(o, x, out);
                }
            }
        }
    }
    let mut abs_inners = Vec::new();
    collect_abs_inner(&f, &xe, &mut abs_inners);
    for u in &abs_inners {
        push_roots(u);
    }
    crit.sort_by(|a, b| a.0.total_cmp(&b.0));
    crit.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-8);

    let satisfies = |val: f64| -> bool {
        if !val.is_finite() {
            return false;
        }
        if want_pos {
            if allow_zero { val >= -1e-11 } else { val > 1e-11 }
        } else if allow_zero {
            val <= 1e-11
        } else {
            val < -1e-11
        }
    };
    let eval_ok = |pt: f64| -> bool { numeric::eval_at(&f, x, pt).is_some_and(satisfies) };
    let is_pole = |expr_pt: &Expr, val_pt: f64| -> bool {
        if !den.free_of(&xe) {
            let dv = subst(&den, &xe, expr_pt);
            if dv.is_zero() || dv.contains_und() || numeric::eval_at(&den, x, val_pt).is_some_and(|v| v.abs() < 1e-11) {
                return true;
            }
        }
        numeric::eval_at(&f, x, val_pt).is_none_or(|v| !v.is_finite())
    };

    if crit.is_empty() {
        let holds = eval_ok(0.37) && eval_ok(-1.23);
        return Ok(IneqSolution { intervals: vec![], all: holds });
    }
    // Evalúa en cada intervalo abierto y en cada punto crítico.
    let k = crit.len();
    let mut open_ok = vec![false; k + 1];
    let mut pt_ok = vec![false; k];
    open_ok[0] = eval_ok(crit[0].0 - 1.0);
    for i in 0..k {
        pt_ok[i] = !is_pole(&crit[i].1, crit[i].0) && eval_ok(crit[i].0);
        if i + 1 < k {
            open_ok[i + 1] = eval_ok(0.5 * (crit[i].0 + crit[i + 1].0));
        }
    }
    open_ok[k] = eval_ok(crit[k - 1].0 + 1.0);

    if open_ok.iter().all(|&b| b) && pt_ok.iter().all(|&b| b) {
        return Ok(IneqSolution { intervals: vec![], all: true });
    }

    // Construye intervalos fusionando adyacentes cuando el punto intermedio también se cumple.
    #[derive(Clone)]
    enum Bound {
        NegInf,
        PosInf,
        Val(Expr, bool), // (valor, cerrado)
    }
    let mut runs: Vec<(Bound, Bound)> = Vec::new();
    let mut i = 0usize;
    while i <= k {
        if open_ok[i] {
            let lo = if i == 0 { Bound::NegInf } else { Bound::Val(crit[i - 1].1.clone(), pt_ok[i - 1]) };
            let mut j = i;
            while j < k && pt_ok[j] && open_ok[j + 1] {
                j += 1;
            }
            let hi = if j == k { Bound::PosInf } else { Bound::Val(crit[j].1.clone(), pt_ok[j]) };
            runs.push((lo, hi));
            i = j + 1;
        } else {
            // Punto aislado que cumple (p. ej. x^2 <= 0 → x = 0)
            if i < k && pt_ok[i] && !open_ok[i + 1] {
                runs.push((Bound::Val(crit[i].1.clone(), true), Bound::Val(crit[i].1.clone(), true)));
            }
            i += 1;
        }
    }

    let intervals: Vec<Expr> = runs
        .into_iter()
        .map(|(lo, hi)| match (lo, hi) {
            (Bound::NegInf, Bound::Val(b, closed)) => Expr::Rel(if closed { Rel::Le } else { Rel::Lt }, Box::new(xe.clone()), Box::new(b)),
            (Bound::Val(a, closed), Bound::PosInf) => Expr::Rel(if closed { Rel::Ge } else { Rel::Gt }, Box::new(xe.clone()), Box::new(a)),
            (Bound::Val(a, true), Bound::Val(b, true)) if a == b => Expr::eq(xe.clone(), a),
            (Bound::Val(a, c1), Bound::Val(b, c2)) => {
                let left = Expr::Rel(if c1 { Rel::Le } else { Rel::Lt }, Box::new(a), Box::new(xe.clone()));
                let right = Expr::Rel(if c2 { Rel::Le } else { Rel::Lt }, Box::new(xe.clone()), Box::new(b));
                Expr::fun("and", vec![left, right])
            }
            _ => Expr::sym("all"),
        })
        .collect();
    Ok(IneqSolution { intervals, all: false })
}

fn system_rec(eqs: Vec<Expr>, vars: Vec<String>, depth: u32) -> Result<Vec<Vec<(String, Expr)>>, String> {
    if depth > 12 {
        return Err("el sistema es demasiado complicado".into());
    }
    // Quita identidades; una ecuación imposible deja la rama sin soluciones.
    let mut list = Vec::new();
    for e in eqs {
        let e = ratsimp(&e);
        let (n, _) = num_den(&together(&e));
        let n = expand(&n);
        if n.is_zero() {
            continue;
        }
        if vars.iter().all(|v| n.free_of_sym(v)) {
            return Ok(vec![]);
        }
        list.push(n);
    }
    if list.is_empty() || vars.is_empty() {
        return Ok(vec![vec![]]);
    }
    // 1. Una ecuación lineal en alguna incógnita con coeficiente numérico.
    let mut best: Option<(usize, String, Expr)> = None;
    for (i, e) in list.iter().enumerate() {
        for v in &vars {
            let ve = Expr::sym(v);
            if let Some(cs) = coeffs(e, &ve) {
                if cs.len() == 2 && cs[1].is_num() && !cs[1].is_zero() {
                    best = Some((i, v.clone(), simplify(&neg(div(cs[0].clone(), cs[1].clone())))));
                    break;
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    // 2. Lineal con coeficiente simbólico (que no dependa de las incógnitas).
    if best.is_none() {
        'outer: for (i, e) in list.iter().enumerate() {
            for v in &vars {
                let ve = Expr::sym(v);
                if let Some(cs) = coeffs(e, &ve) {
                    if cs.len() == 2 && vars.iter().all(|w| cs[1].free_of_sym(w)) && !cs[1].is_zero() {
                        best = Some((i, v.clone(), simplify(&neg(div(cs[0].clone(), cs[1].clone())))));
                        break 'outer;
                    }
                }
            }
        }
    }
    if let Some((i, v, val)) = best {
        let ve = Expr::sym(&v);
        let rest: Vec<Expr> = list.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, e)| subst(e, &ve, &val)).collect();
        let others: Vec<String> = vars.iter().filter(|w| **w != v).cloned().collect();
        let subs = system_rec(rest, others, depth + 1)?;
        return Ok(subs
            .into_iter()
            .map(|mut s| {
                let mut value = val.clone();
                for (n, x) in &s {
                    value = subst(&value, &Expr::sym(n), x);
                }
                s.push((v.clone(), value));
                s
            })
            .collect());
    }
    // 3. Una ecuación con una sola incógnita.
    for (i, e) in list.iter().enumerate() {
        let present: Vec<&String> = vars.iter().filter(|v| !e.free_of_sym(v)).collect();
        if present.len() == 1 {
            let v = present[0].clone();
            let s = solve_one(e, &v)?;
            let ve = Expr::sym(&v);
            let others: Vec<String> = vars.iter().filter(|w| **w != v).cloned().collect();
            let mut out = Vec::new();
            for val in s.values {
                let rest: Vec<Expr> = list.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, e)| subst(e, &ve, &val)).collect();
                for mut sub_sol in system_rec(rest, others.clone(), depth + 1)? {
                    sub_sol.push((v.clone(), val.clone()));
                    out.push(sub_sol);
                }
            }
            return Ok(out);
        }
    }
    // 3b. Una ecuación factorizable en producto de factores no constantes: A·B = 0 → A = 0 ó B = 0.
    for (i, e) in list.iter().enumerate() {
        let fac = crate::poly::factor(e);
        if let Expr::Mul(fs) = fac {
            let mut non_const: Vec<Expr> = Vec::new();
            for f in fs {
                let base = match f {
                    Expr::Pow(b, k) if k.as_num().is_some_and(|n| n.is_positive()) => *b,
                    other => other,
                };
                if vars.iter().any(|v| !base.free_of_sym(v)) && !non_const.contains(&base) {
                    non_const.push(base);
                }
            }
            if non_const.len() >= 2 {
                let mut out: Vec<Vec<(String, Expr)>> = Vec::new();
                for f in non_const {
                    let mut branch = list.clone();
                    branch[i] = f;
                    if let Ok(sols) = system_rec(branch, vars.clone(), depth + 1) {
                        for s in sols {
                            if !out.contains(&s) {
                                out.push(s);
                            }
                        }
                    }
                }
                return Ok(out);
            }
        }
    }
    // 4. Polinómica de grado 2 en alguna incógnita: se despeja con la fórmula.
    for (i, e) in list.iter().enumerate() {
        for v in &vars {
            let ve = Expr::sym(v);
            if let Some(cs) = coeffs(e, &ve) {
                if cs.len() == 3 && vars.iter().all(|w| cs[2].free_of_sym(w)) {
                    let others: Vec<String> = vars.iter().filter(|w| *w != v).cloned().collect();
                    let mut out = Vec::new();
                    for val in quadratic(&cs[2], &cs[1], &cs[0]) {
                        let rest: Vec<Expr> = list.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, e)| subst(e, &ve, &val)).collect();
                        for mut sub_sol in system_rec(rest, others.clone(), depth + 1)? {
                            let mut value = val.clone();
                            for (n, x) in &sub_sol {
                                value = subst(&value, &Expr::sym(n), x);
                            }
                            sub_sol.push((v.clone(), value));
                            out.push(sub_sol);
                        }
                    }
                    return Ok(out);
                }
            }
        }
    }
    Err("no sé resolver este sistema".into())
}

/// Lista de ecuaciones `x = valor` para mostrar.
pub fn as_equations(x: &str, s: &Solutions) -> Expr {
    Expr::List(s.values.iter().map(|v| Expr::eq(Expr::sym(x), v.clone())).collect())
}

/// Fórmula exacta de Cardano-Viète para una ecuación cúbica a·x³ + b·x² + c·x + d = 0.
/// Devuelve las raíces en forma radical exacta (si Δ₀ ≥ 0) o trigonométrica de Viète
/// (si Δ₀ < 0, casus irreducibilis con 3 raíces reales distintas).
pub fn solve_cubic_exact(eq: &Expr, x: &str) -> Result<Vec<Expr>, String> {
    let f = expand(&to_zero(eq));
    let xe = Expr::sym(x);
    let cs = coeffs(&f, &xe).ok_or("cardano necesita un polinomio de grado 3.")?;
    if cs.len() != 4 || cs[3].is_zero() {
        return Err("cardano necesita una ecuación cúbica (grado 3).".into());
    }
    // Si tiene factores racionales, usa las raíces exactas directas.
    if let Ok(s) = solve_one(&f, x) {
        if !s.approximate && !s.values.is_empty() {
            return Ok(s.values);
        }
    }
    let (d, c, b, a) = (cs[0].clone(), cs[1].clone(), cs[2].clone(), cs[3].clone());
    // x = u − b/(3a) → u³ + p·u + q = 0
    let shift = div(neg(b.clone()), mul(vec![Expr::int(3), a.clone()]));
    let p = ratsimp(&div(sub(mul(vec![Expr::int(3), a.clone(), c.clone()]), pow(b.clone(), Expr::int(2))), mul(vec![Expr::int(3), pow(a.clone(), Expr::int(2))])));
    let q = ratsimp(&div(
        add(vec![
            mul(vec![Expr::int(2), pow(b.clone(), Expr::int(3))]),
            neg(mul(vec![Expr::int(9), a.clone(), b, c])),
            mul(vec![Expr::int(27), pow(a.clone(), Expr::int(2)), d]),
        ]),
        mul(vec![Expr::int(27), pow(a, Expr::int(3))]),
    ));
    let half_q = div(q.clone(), Expr::int(2));
    let third_p = div(p.clone(), Expr::int(3));
    let delta0 = ratsimp(&add(vec![pow(half_q.clone(), Expr::int(2)), pow(third_p.clone(), Expr::int(3))]));
    let real_cbrt = |e: Expr| -> Expr {
        if let Some(v) = numeric::approx(&e) {
            if v < 0.0 {
                return neg(pow(neg(e), Expr::frac(1, 3)));
            }
        }
        pow(e, Expr::frac(1, 3))
    };
    if let Some(dv) = numeric::approx(&delta0) {
        if dv < -1e-12 {
            // Casus irreducibilis (3 raíces reales): fórmula trigonométrica exacta de Viète
            let r = mul(vec![Expr::int(2), sqrt(neg(third_p.clone()))]);
            let arg_acos = ratsimp(&mul(vec![div(mul(vec![Expr::int(3), q]), mul(vec![Expr::int(2), p.clone()])), sqrt(div(Expr::int(-3), p))]));
            let theta = div(func("acos", vec![arg_acos]), Expr::int(3));
            let mut roots = Vec::with_capacity(3);
            for k in 0..3 {
                let ang = if k == 0 {
                    theta.clone()
                } else {
                    sub(theta.clone(), mul(vec![Expr::frac(2 * k, 3), Expr::pi()]))
                };
                roots.push(simplify(&add(vec![shift.clone(), mul(vec![r.clone(), func("cos", vec![ang])])])));
            }
            return Ok(roots);
        }
    }
    // Δ₀ ≥ 0 (o simbólico): fórmula radical de Cardano
    let sd = sqrt(delta0);
    let u = real_cbrt(simplify(&add(vec![neg(half_q.clone()), sd.clone()])));
    let v = real_cbrt(simplify(&sub(neg(half_q), sd)));
    let r1 = simplify(&add(vec![shift.clone(), u.clone(), v.clone()]));
    let half_sum = div(add(vec![u.clone(), v.clone()]), Expr::int(2));
    let imag_part = mul(vec![div(sqrt(Expr::int(3)), Expr::int(2)), sub(u, v), Expr::sym("i")]);
    let r2 = simplify(&add(vec![shift.clone(), neg(half_sum.clone()), imag_part.clone()]));
    let r3 = simplify(&add(vec![shift, neg(half_sum), neg(imag_part)]));
    Ok(vec![r1, r2, r3])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;

    fn ev(s: &str) -> Expr {
        simplify(&parse_expr(s).unwrap())
    }

    fn sol(s: &str) -> Vec<Expr> {
        solve_one(&ev(s), "x").unwrap_or_else(|e| panic!("{s}: {e}")).values
    }

    #[test]
    fn polinomicas() {
        assert_eq!(sol("2x + 3 = 7"), vec![Expr::int(2)]);
        assert_eq!(sol("x^2 = 4"), vec![Expr::int(-2), Expr::int(2)]);
        assert_eq!(sol("x^2 - 2 = 0"), vec![ev("-sqrt(2)"), ev("sqrt(2)")]);
        assert_eq!(sol("x^2 + 1 = 0").len(), 2);
        assert_eq!(sol("x^3 - 6x^2 + 11x - 6 = 0"), vec![Expr::int(1), Expr::int(2), Expr::int(3)]);
        assert_eq!(sol("x^4 - 5x^2 + 4 = 0").len(), 4);
        let s = solve_one(&ev("x^3 - 2x - 5 = 0"), "x").unwrap();
        assert!(s.approximate);
        assert!(s.values.iter().any(|v| numeric::approx(v).is_some_and(|r| (r - 2.094_551_481_542_327).abs() < 1e-9)));
    }

    #[test]
    fn con_parametros() {
        let s = solve_one(&ev("a x^2 + b x + c = 0"), "x").unwrap();
        assert_eq!(s.values.len(), 2);
        let s = solve_one(&ev("a x + b = 0"), "x").unwrap();
        assert_eq!(s.values, vec![ev("-b/a")]);
    }

    #[test]
    fn no_polinomicas() {
        assert_eq!(sol("e^x = 5"), vec![ev("log(5)")]);
        assert_eq!(sol("2^x = 8"), vec![Expr::int(3)]);
        assert_eq!(sol("log(x) = 2"), vec![ev("e^2")]);
        assert_eq!(sol("e^(2x) - 3e^x + 2 = 0"), vec![Expr::int(0), ev("log(2)")]);
        assert_eq!(sol("sqrt(x + 1) = 3"), vec![Expr::int(8)]);
        // √(x+1) = x − 1 → x = 3 (x = 0 es falsa)
        assert_eq!(sol("sqrt(x+1) = x - 1"), vec![Expr::int(3)]);
        assert_eq!(sol("(x - 1)/(x^2 - 1) = 0"), Vec::<Expr>::new());
        let s = sol("sin(x) = 1/2");
        assert!(s.contains(&ev("pi/6")) && s.contains(&ev("5 pi/6")));
        let s = solve_one(&ev("cos(x) = x"), "x").unwrap();
        assert!(s.approximate && s.values.len() == 1);
    }

    #[test]
    fn sistemas() {
        let s = solve_system(&[ev("x + y = 3"), ev("x - y = 1")], &["x".into(), "y".into()]).unwrap();
        assert_eq!(s, vec![vec![("x".into(), Expr::int(2)), ("y".into(), Expr::int(1))]]);
        let s = solve_system(&[ev("x + y + z = 6"), ev("2x - y + z = 3"), ev("x + 2y - z = 2")], &["x".into(), "y".into(), "z".into()]).unwrap();
        assert_eq!(s, vec![vec![("x".into(), Expr::int(1)), ("y".into(), Expr::int(2)), ("z".into(), Expr::int(3))]]);
        let s = solve_system(&[ev("x^2 + y^2 = 25"), ev("x - y = 1")], &["x".into(), "y".into()]).unwrap();
        assert_eq!(s.len(), 2);
        // Incompatible
        let s = solve_system(&[ev("x + y = 1"), ev("x + y = 2")], &["x".into(), "y".into()]).unwrap();
        assert!(s.is_empty());
    }
}
