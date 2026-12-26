//! Integrales definidas clásicas que no salen por la regla de Barrow: se prueban cuando el
//! camino normal de `calculus::definite` no encuentra nada. Cada regla solo se aplica con el
//! integrando exactamente de su forma, y `definite` contrasta después el valor con una
//! cuadratura, así que una regla mal aplicada no llega a mostrarse.
//!
//! - ∫₀¹ xᵖ·lnⁿx dx = (−1)ⁿ·n!/(p + 1)ⁿ⁺¹
//! - ∫ e^(−a x²)·cos(b x) dx = √(π/a)·e^(−b²/(4a)) en toda la recta (la mitad en [0, ∞))
//! - ∫₀^∞ e^(−a x)·sen(b x)/x dx = atan(b/a)
//! - ∫₀^∞ ln x/(x² + q), ln x/(x² + q)², ln²x/(x² + q) y ln(x² + p)/(x² + q)
//! - ∫₀^(π/2) tanᵖx dx = π/(2·cos(pπ/2)) con |p| < 1
//! - ∫₀^∞ xᵖ/senh(a x) dx = 2·p!·(1 − 2^(−p−1))·ζ(p + 1)/a^(p+1)
//! - ∫₀^∞ xˢ/(α x + d)ⁿ dx (función beta, con s no entero)
//! - ∫₀^∞ T(x)/xᵐ dx con T un polinomio trigonométrico que se anula m veces en 0
//!   (sen³x/x³, sen⁴x/x⁴, (1 − cos x)/x²…), integrando por partes hasta ∫ h(x)/x dx
//! - ∫ sobre un periodo de una función racional de senos y cosenos, por residuos en |z| = 1

use crate::calculus::linear;
use crate::complex;
use crate::expr::Expr;
use crate::numeric;
use crate::poly::{coeffs, expand};
use crate::simplify::{add, cos, div, exp, func, ln, mul, neg, pow, simplify, sqrt, sub, subst, trigreduce};

/// Los factores de un producto: la parte que no depende de `x` y los que sí.
fn split(f: &Expr, x: &Expr) -> (Expr, Vec<Expr>) {
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let (c, v): (Vec<Expr>, Vec<Expr>) = fs.into_iter().partition(|u| u.free_of(x));
    (mul(c), v)
}

/// El exponente con que aparece `base` en `u` (`base` solo es exponente 1).
fn power_of(u: &Expr, base: &Expr) -> Option<Expr> {
    match u {
        _ if u == base => Some(Expr::int(1)),
        Expr::Pow(b, e) if **b == *base && e.free_of(base) => Some((**e).clone()),
        _ => None,
    }
}

fn positive(e: &Expr) -> bool {
    numeric::approx(e).is_some_and(|v| v > 0.0)
}

/// `u = (x² + q)^(−m)` con q > 0: devuelve (q, m).
fn inverse_square_plus(u: &Expr, x: &Expr) -> Option<(Expr, i64)> {
    let Expr::Pow(b, e) = u else { return None };
    let m = -e.as_i64()?;
    let c = coeffs(b, x)?;
    (m >= 1 && c.len() == 3 && c[2].is_one() && c[1].is_zero() && positive(&c[0])).then(|| (c[0].clone(), m))
}

fn factorial(n: i64) -> Expr {
    func("factorial", vec![Expr::int(n)])
}

/// Punto de entrada: `None` si ninguna regla encaja.
pub(crate) fn known(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    let zero_to_inf = a.is_zero() && b.is_sym("inf");
    let all_real = a.is_sym("minf") && b.is_sym("inf");
    if a.is_zero() && b.is_one() {
        if let Some(v) = power_log(f, x) {
            return Some(v);
        }
    }
    if zero_to_inf || all_real {
        if let Some(v) = gaussian_cosine(f, x, all_real) {
            return Some(v);
        }
        if let Some(v) = trig_over_power(f, x, all_real) {
            return Some(v);
        }
    }
    if zero_to_inf {
        if let Some(v) = damped_sine(f, x).or_else(|| log_over_square(f, x)).or_else(|| power_over_sinh(f, x)).or_else(|| beta_type(f, x)) {
            return Some(v);
        }
    }
    if a.is_zero() && *b == div(Expr::pi(), Expr::int(2)) {
        if let Some(v) = tangent_power(f, x) {
            return Some(v);
        }
    }
    full_period(f, x, a, b)
}

/// ∫₀¹ Σ c·xᵖ·lnⁿx dx, término a término.
fn power_log(f: &Expr, x: &Expr) -> Option<Expr> {
    let lx = ln(x.clone());
    let one = |t: &Expr| -> Option<Expr> {
        let (c, v) = split(t, x);
        let (mut p, mut n) = (Expr::int(0), 0i64);
        for u in &v {
            if let Some(e) = power_of(u, x) {
                p = add(vec![p, e]);
            } else {
                n += power_of(u, &lx)?.as_i64().filter(|k| *k >= 1)?;
            }
        }
        let p1 = add(vec![p, Expr::int(1)]);
        if !(1..=40).contains(&n) || !positive(&p1) {
            return None;
        }
        let sign = if n % 2 == 0 { 1 } else { -1 };
        Some(mul(vec![c, Expr::int(sign), factorial(n), pow(p1, Expr::int(-(n + 1)))]))
    };
    if let Some(v) = one(f) {
        return Some(simplify(&v));
    }
    let Expr::Add(ts) = expand(f) else { return None };
    if ts.len() > 12 {
        return None;
    }
    let parts = ts.iter().map(one).collect::<Option<Vec<_>>>()?;
    Some(simplify(&add(parts)))
}

/// ∫ c·e^(−a x²)·cos(b x) dx en (−∞, ∞) o en [0, ∞).
fn gaussian_cosine(f: &Expr, x: &Expr, all_real: bool) -> Option<Expr> {
    let (c, v) = split(f, x);
    if v.len() != 2 {
        return None;
    }
    let (mut a, mut b) = (None, None);
    for u in &v {
        match u {
            Expr::Pow(base, q) if base.is_sym("e") => {
                let cs = coeffs(q, x)?;
                if cs.len() == 3 && cs[0].is_zero() && cs[1].is_zero() && positive(&neg(cs[2].clone())) {
                    a = Some(neg(cs[2].clone()));
                }
            }
            Expr::Fun(name, args) if name == "cos" && args.len() == 1 => {
                let (k, k0) = linear(&args[0], x)?;
                if k0.is_zero() {
                    b = Some(k);
                }
            }
            _ => return None,
        }
    }
    let (a, b) = (a?, b?);
    let whole = mul(vec![c, sqrt(div(Expr::pi(), a.clone())), exp(neg(div(pow(b, Expr::int(2)), mul(vec![Expr::int(4), a]))))]);
    Some(simplify(&if all_real { whole } else { div(whole, Expr::int(2)) }))
}

/// ∫₀^∞ c·e^(−a x)·sen(b x)/x dx = c·atan(b/a), a > 0.
fn damped_sine(f: &Expr, x: &Expr) -> Option<Expr> {
    let (c, v) = split(f, x);
    if v.len() != 3 {
        return None;
    }
    let (mut a, mut b, mut over_x) = (None, None, false);
    for u in &v {
        match u {
            Expr::Pow(base, q) if base.is_sym("e") => {
                let (k, k0) = linear(q, x)?;
                if k0.is_zero() && positive(&neg(k.clone())) {
                    a = Some(neg(k));
                }
            }
            Expr::Fun(name, args) if name == "sin" && args.len() == 1 => {
                let (k, k0) = linear(&args[0], x)?;
                if k0.is_zero() {
                    b = Some(k);
                }
            }
            _ if power_of(u, x).and_then(|e| e.as_i64()) == Some(-1) => over_x = true,
            _ => return None,
        }
    }
    if !over_x {
        return None;
    }
    Some(simplify(&mul(vec![c, func("atan", vec![div(b?, a?)])])))
}

/// ∫₀^∞ c·L(x)/(x² + q)ᵐ dx con L = ln x (m = 1, 2), ln²x (m = 1) o ln(x² + p) (m = 1).
fn log_over_square(f: &Expr, x: &Expr) -> Option<Expr> {
    let (c, v) = split(f, x);
    if v.len() != 2 {
        return None;
    }
    let (den, log) = match (inverse_square_plus(&v[0], x), inverse_square_plus(&v[1], x)) {
        (Some(d), None) => (d, &v[1]),
        (None, Some(d)) => (d, &v[0]),
        _ => return None,
    };
    let (q, m) = den;
    let root = sqrt(q.clone());
    let lx = ln(x.clone());
    let pi = Expr::pi();
    let value = match power_of(log, &lx).and_then(|e| e.as_i64()) {
        // π·ln a/(2a) con a = √q
        Some(1) if m == 1 => div(mul(vec![pi, ln(q)]), mul(vec![Expr::int(4), root])),
        // π·(ln a − 1)/(4a³)
        Some(1) if m == 2 => div(mul(vec![pi, sub(div(ln(q.clone()), Expr::int(2)), Expr::int(1))]), mul(vec![Expr::int(4), q, root])),
        // π·(4·ln²a + π²)/(8a)
        Some(2) if m == 1 => div(mul(vec![pi.clone(), add(vec![pow(ln(q), Expr::int(2)), pow(pi, Expr::int(2))])]), mul(vec![Expr::int(8), root])),
        Some(_) => return None,
        None => {
            // ln(x² + p)/(x² + q): π·ln(√q + √p)/√q
            let Expr::Fun(name, args) = log else { return None };
            if name != "log" || args.len() != 1 || m != 1 {
                return None;
            }
            let pc = coeffs(&args[0], x)?;
            if pc.len() != 3 || !pc[2].is_one() || !pc[1].is_zero() || !positive(&pc[0]) {
                return None;
            }
            div(mul(vec![pi, ln(add(vec![root.clone(), sqrt(pc[0].clone())]))]), root)
        }
    };
    Some(simplify(&mul(vec![c, value])))
}

/// ∫₀^(π/2) c·tanᵖx dx = c·π/(2·cos(pπ/2)), |p| < 1.
fn tangent_power(f: &Expr, x: &Expr) -> Option<Expr> {
    let (c, v) = split(f, x);
    if v.len() != 1 {
        return None;
    }
    let p = power_of(&v[0], &func("tan", vec![x.clone()]))?;
    let pv = numeric::approx(&p)?;
    if p.as_num().is_none() || pv.abs() >= 1.0 || pv == 0.0 {
        return None;
    }
    let angle = mul(vec![p, Expr::pi(), Expr::frac(1, 2)]);
    Some(simplify(&div(mul(vec![c, Expr::pi()]), mul(vec![Expr::int(2), cos(angle)]))))
}

/// ∫₀^∞ c·xᵖ/senh(a x) dx, p entero ≥ 1 y a > 0.
fn power_over_sinh(f: &Expr, x: &Expr) -> Option<Expr> {
    let (c, v) = split(f, x);
    let (mut p, mut a) = (0i64, None);
    for u in &v {
        if let Some(e) = power_of(u, x) {
            p += e.as_i64()?;
        } else if let Expr::Pow(base, e) = u {
            let Expr::Fun(name, args) = &**base else { return None };
            if name != "sinh" || args.len() != 1 || e.as_i64() != Some(-1) || a.is_some() {
                return None;
            }
            let (k, k0) = linear(&args[0], x)?;
            if !k0.is_zero() || !positive(&k) {
                return None;
            }
            a = Some(k);
        } else {
            return None;
        }
    }
    let a = a?;
    if !(1..=9).contains(&p) {
        return None;
    }
    let eta = sub(Expr::int(1), pow(Expr::int(2), Expr::int(-(p + 1))));
    let value = div(mul(vec![c, Expr::int(2), factorial(p), eta, func("zeta", vec![Expr::int(p + 1)])]), pow(a, Expr::int(p + 1)));
    Some(simplify(&value))
}

/// ∫₀^∞ c·xˢ/(α x + d)ⁿ dx = c·d^(s+1−n)/α^(s+1)·B(s + 1, n − s − 1), con s racional no entero,
/// α, d > 0 y 0 < s + 1 < n. Γ(u)·Γ(n − u) se baja a Γ(f)·Γ(1 − f) = π/sen(π f).
fn beta_type(f: &Expr, x: &Expr) -> Option<Expr> {
    let (c, v) = split(f, x);
    let (mut s, mut den) = (Expr::int(0), None);
    for u in &v {
        if let Some(e) = power_of(u, x) {
            s = add(vec![s, e]);
        } else if let Expr::Pow(base, e) = u {
            let n = -e.as_i64()?;
            let (alpha, d) = linear(base, x)?;
            if n < 1 || den.is_some() || !positive(&alpha) || !positive(&d) {
                return None;
            }
            den = Some((alpha, d, n));
        } else {
            return None;
        }
    }
    let (alpha, d, n) = den?;
    let u = add(vec![s, Expr::int(1)]);
    u.as_num()?;
    let uv = numeric::approx(&u)?;
    let m = uv.floor();
    if uv <= 0.0 || uv >= n as f64 || uv == m || n > 40 {
        return None;
    }
    let m = m as i64;
    let fr = sub(u.clone(), Expr::int(m));
    let mut prod = Vec::new();
    for j in 0..m {
        prod.push(add(vec![fr.clone(), Expr::int(j)]));
    }
    for j in 0..(n - m - 1) {
        prod.push(add(vec![sub(Expr::int(1), fr.clone()), Expr::int(j)]));
    }
    let gammas = div(mul(vec![Expr::pi(), mul(prod)]), func("sin", vec![mul(vec![Expr::pi(), fr])]));
    let scale = div(pow(d, sub(u.clone(), Expr::int(n))), pow(alpha, u));
    Some(simplify(&div(mul(vec![c, scale, gammas]), factorial(n - 1))))
}

/// Un término de un polinomio trigonométrico: coeficiente, frecuencia y si es seno
/// (la constante va como coseno de frecuencia 0).
struct Wave {
    coef: Expr,
    k: Expr,
    sine: bool,
}

/// Escribe `e` como Σ coef·sen(k x) + Σ coef·cos(k x) + constante, si se puede.
fn waves(e: &Expr, x: &Expr) -> Option<Vec<Wave>> {
    let lin = expand(&trigreduce(e));
    let terms: Vec<Expr> = match lin {
        Expr::Add(v) => v,
        other => vec![other],
    };
    let mut out = Vec::new();
    for t in terms {
        let (c, v) = split(&t, x);
        match v.as_slice() {
            [] => out.push(Wave { coef: c, k: Expr::int(0), sine: false }),
            [Expr::Fun(name, args)] if (name == "sin" || name == "cos") && args.len() == 1 => {
                let (k, k0) = linear(&args[0], x)?;
                if !k0.is_zero() || numeric::approx(&k).is_none() {
                    return None;
                }
                out.push(Wave { coef: c, k, sine: name == "sin" });
            }
            _ => return None,
        }
    }
    Some(out)
}

/// ∫₀^∞ T(x)/xᵐ dx (o en toda la recta si el integrando es par), con T un polinomio
/// trigonométrico que se anula al menos m veces en 0. Integrando por partes m − 1 veces queda
/// ∫₀^∞ h(x)/x dx con h = T^(m−1)/(m − 1)!, y ahí ∫ sen(k x)/x = (π/2)·sgn k y
/// ∫ Σ β·cos(k x)/x = −Σ β·ln|k| (Frullani, con Σ β = 0).
fn trig_over_power(f: &Expr, x: &Expr, all_real: bool) -> Option<Expr> {
    let (c, v) = split(f, x);
    let (mut m, mut num) = (0i64, Vec::new());
    for u in v {
        match power_of(&u, x) {
            Some(e) => m -= e.as_i64()?,
            None => num.push(u),
        }
    }
    if !(1..=12).contains(&m) || num.is_empty() {
        return None;
    }
    if all_real {
        let mirrored = simplify(&subst(f, x, &neg(x.clone())));
        if !simplify(&sub(mirrored, f.clone())).is_zero() {
            return None;
        }
    }
    let ws = waves(&mul(num), x)?;
    // Derivada j-ésima en 0 de sen(k x) y de cos(k x): kʲ por 0, 1, 0, −1 o por 1, 0, −1, 0.
    let at_zero = |w: &Wave, j: i64| -> Expr {
        let cycle = if w.sine { [0, 1, 0, -1] } else { [1, 0, -1, 0] };
        mul(vec![w.coef.clone(), pow(w.k.clone(), Expr::int(j)), Expr::int(cycle[(j % 4) as usize])])
    };
    for j in 0..m {
        let total = add(ws.iter().map(|w| if j == 0 && w.k.is_zero() { w.coef.clone() } else { at_zero(w, j) }).collect());
        if !simplify(&total).is_zero() {
            return None;
        }
    }
    // h = T^(m−1): cada onda pasa a seno o coseno con su signo.
    let j = m - 1;
    let mut parts = Vec::new();
    for w in &ws {
        if w.k.is_zero() {
            if j == 0 && !w.coef.is_zero() {
                return None;
            }
            continue;
        }
        let kv = numeric::approx(&w.k)?;
        let amp = mul(vec![w.coef.clone(), pow(w.k.clone(), Expr::int(j))]);
        // (signo, ¿queda seno?) tras j derivadas
        let (sign, sine) = match (w.sine, j % 4) {
            (true, 0) => (1, true),
            (true, 1) => (1, false),
            (true, 2) => (-1, true),
            (true, _) => (-1, false),
            (false, 0) => (1, false),
            (false, 1) => (-1, true),
            (false, 2) => (-1, false),
            (false, _) => (1, true),
        };
        parts.push(if sine {
            mul(vec![Expr::int(sign * if kv > 0.0 { 1 } else { -1 }), amp, Expr::pi(), Expr::frac(1, 2)])
        } else {
            mul(vec![Expr::int(-sign), amp, ln(func("abs", vec![w.k.clone()]))])
        });
    }
    let half = div(mul(vec![c, add(parts)]), factorial(j));
    Some(simplify(&if all_real { mul(vec![Expr::int(2), half]) } else { half }))
}

/// ∫ de una función racional de sen(k x) y cos(k x) (k entero) sobre un periodo entero de 2π:
/// con z = e^(i x) queda 2π·i·Σ de los residuos de R(z)/(i z) dentro del círculo unidad.
fn full_period(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    let (va, vb) = numeric::approx(a).zip(numeric::approx(b))?;
    let turns = (vb - va) / (2.0 * std::f64::consts::PI);
    if !(turns.is_finite() && turns >= 1.0 && (turns - turns.round()).abs() < 1e-12 && turns <= 64.0) {
        return None;
    }
    let z = Expr::sym("§z");
    let i = Expr::sym("i");
    fn to_z(e: &Expr, x: &Expr, z: &Expr, i: &Expr) -> Option<Expr> {
        if e.free_of(x) {
            return Some(e.clone());
        }
        match e {
            Expr::Add(v) => Some(add(v.iter().map(|t| to_z(t, x, z, i)).collect::<Option<Vec<_>>>()?)),
            Expr::Mul(v) => Some(mul(v.iter().map(|t| to_z(t, x, z, i)).collect::<Option<Vec<_>>>()?)),
            Expr::Pow(b, n) if n.as_i64().is_some() => Some(pow(to_z(b, x, z, i)?, (**n).clone())),
            Expr::Fun(name, args) if (name == "sin" || name == "cos") && args.len() == 1 => {
                let (k, k0) = linear(&args[0], x)?;
                let k = k.as_i64().filter(|k| k.abs() <= 12)?;
                if !k0.is_zero() {
                    return None;
                }
                let (up, down) = (pow(z.clone(), Expr::int(k)), pow(z.clone(), Expr::int(-k)));
                Some(if name == "cos" { div(add(vec![up, down]), Expr::int(2)) } else { div(sub(up, down), mul(vec![Expr::int(2), i.clone()])) })
            }
            _ => None,
        }
    }
    // Si todas las frecuencias son múltiplos de g, con u = g·x la integral sobre el periodo
    // no cambia y los polos son de grado menor (1/(sen⁴x + cos⁴x) = 4/(3 + cos 4x)).
    fn frequencies(e: &Expr, x: &Expr, out: &mut Vec<i64>) {
        if let Expr::Fun(name, args) = e {
            if (name == "sin" || name == "cos") && args.len() == 1 {
                if let Some(k) = linear(&args[0], x).and_then(|(k, _)| k.as_i64()) {
                    out.push(k.abs());
                }
                return;
            }
        }
        for o in e.operands() {
            frequencies(o, x, out);
        }
    }
    let reduce = |e: &Expr| -> Expr {
        let mut ks = Vec::new();
        frequencies(e, x, &mut ks);
        let g = ks.into_iter().fold(0i64, |a, b| if b == 0 { a } else { let (mut p, mut q) = (a, b); while q != 0 { (p, q) = (q, p % q); } p });
        if g > 1 { simplify(&subst(e, x, &div(x.clone(), Expr::int(g)))) } else { e.clone() }
    };
    let residues_of = |e: &Expr| -> Option<Expr> {
        let r = to_z(&reduce(e), x, &z, &i)?;
        let g = div(r, mul(vec![i.clone(), z.clone()]));
        let mut residues = Vec::new();
        for (z0, _) in complex::poles(&g, "§z").ok()? {
            let (re, im) = complex::eval_complex_f64(&z0)?;
            let modulus = re.hypot(im);
            if (modulus - 1.0).abs() < 1e-9 {
                return None;
            }
            if modulus < 1.0 {
                residues.push(complex::residue(&g, "§z", &z0).ok()?);
            }
        }
        Some(add(residues))
    };
    let sum = residues_of(f).or_else(|| {
        // `trigreduce` no entra en los denominadores: numerador y denominador por separado.
        let (n, d) = crate::simplify::num_den(&crate::poly::together(f));
        let lin = div(trigreduce(&n), trigreduce(&d));
        (lin != *f).then(|| residues_of(&lin)).flatten()
    })?;
    let total = complex::complex_simp(&mul(vec![Expr::int(2), Expr::pi(), i, sum, Expr::int(turns.round() as i64)]));
    let (re, im) = complex::split_re_im(&total);
    if numeric::approx(&im).is_none_or(|v| v.abs() > 1e-9) {
        return None;
    }
    Some(simplify(&re))
}

/// 1/(x² + q) y demás denominadores pares: para `definite`, que dobla ∫₀^∞ cuando el integrando
/// es par y el denominador es de grado alto (los residuos de x⁸ + 1 no acaban).
pub(crate) fn is_even(f: &Expr, x: &Expr) -> bool {
    let mirrored = simplify(&subst(f, x, &neg(x.clone())));
    simplify(&sub(mirrored, f.clone())).is_zero() || crate::poly::ratsimp(&sub(simplify(&subst(f, x, &neg(x.clone()))), f.clone())).is_zero()
}
