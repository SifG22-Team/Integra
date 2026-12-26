//! Sumas y productos en forma cerrada.
//!
//! - **Gosper**: antidiferencia de un término hipergeométrico (k·k! → (n + 1)! − 1).
//! - **Zeilberger** (telescopado creativo): una recurrencia en n para Σₖ F(n, k); si es de primer
//!   orden, la suma sale en forma cerrada (Σ C(n, k)² = C(2n, n)).
//! - **Series racionales** Σ R(k) y Σ (−1)ᵏ·R(k) por residuos y la función poligamma, con polos
//!   reales y complejos (Σ 1/(k⁴ + 4), Σ (−1)ᵏ/(2k + 1)³…).
//! - Σ R(k)·rᵏ con polilogaritmos, series con C(2k, k), con números armónicos y trigonométricas.
//! - Productos infinitos de funciones racionales, con la función gamma.
//!
//! Las formas cerradas de las series se contrastan sumando términos antes de darlas.

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::calculus::{definite, diff, limit, linear, Dir};
use crate::especiales::{polygamma_unit, to_unit, zeta_value};
use crate::expr::Expr;
use crate::factores::factor_mpoly;
use crate::mpoly::{reduce, MPoly};
use crate::num::Num;
use crate::numeric;
use crate::poly::{coeffs, expand, partial_fractions, ratsimp, together, Poly};
use crate::reloj::{check, within};
use crate::simplify::{add, div, func, ln, mul, neg, num_den, pow, recip, simplify, sqrt, sub, subst};

const BUDGET: std::time::Duration = std::time::Duration::from_secs(6);

fn rat(r: BigRational) -> Expr {
    Expr::Num(Num::Rat(r))
}

fn ratio(p: i64, q: i64) -> BigRational {
    BigRational::new(BigInt::from(p), BigInt::from(q))
}

fn factors(f: &Expr) -> Vec<Expr> {
    match f {
        Expr::Mul(v) => v.clone(),
        o => vec![o.clone()],
    }
}

fn fact(u: Expr) -> Expr {
    func("factorial", vec![u])
}

// ---------------------------------------------------------------------------
// Términos hipergeométricos
// ---------------------------------------------------------------------------

/// f(x + 1)/f(x) como expresión racional, si f es hipergeométrica en x.
fn shift_ratio(f: &Expr, x: &Expr) -> Option<Expr> {
    if f.free_of(x) {
        return Some(Expr::int(1));
    }
    // (u + p)!/u! con p entero
    let rising = |u: &Expr| -> Option<Expr> {
        if u.free_of(x) {
            return Some(Expr::int(1));
        }
        let (p, _) = linear(u, x)?;
        let p = p.as_i64().filter(|p| p.abs() <= 12)?;
        let g: Vec<Expr> = if p >= 0 { (1..=p).map(|i| add(vec![u.clone(), Expr::int(i)])).collect() } else { (0..-p).map(|i| recip(sub(u.clone(), Expr::int(i)))).collect() };
        Some(mul(g))
    };
    match f {
        Expr::Mul(v) => Some(mul(v.iter().map(|u| shift_ratio(u, x)).collect::<Option<Vec<_>>>()?)),
        Expr::Pow(b, e) if e.free_of(x) => {
            let r = shift_ratio(b, x)?;
            e.is_integer().then(|| pow(r, (**e).clone()))
        }
        Expr::Pow(b, e) if b.free_of(x) => {
            let (p, _) = linear(e, x)?;
            p.is_integer().then(|| pow((**b).clone(), p))
        }
        Expr::Fun(n, a) if n == "factorial" && a.len() == 1 => rising(&a[0]),
        Expr::Fun(n, a) if n == "gamma" && a.len() == 1 => rising(&sub(a[0].clone(), Expr::int(1))),
        Expr::Fun(n, a) if n == "binomial" && a.len() == 2 => {
            Some(div(rising(&a[0])?, mul(vec![rising(&a[1])?, rising(&sub(a[0].clone(), a[1].clone()))?])))
        }
        _ => {
            let e = div(subst(f, x, &add(vec![x.clone(), Expr::int(1)])), f.clone());
            Some(e)
        }
    }
}

/// p(x) con la variable `i` cambiada por x + h.
fn shift(p: &MPoly, i: usize, h: i64) -> MPoly {
    if h == 0 {
        return p.clone();
    }
    p.compose(i, &MPoly::var(p.n, i).add(&MPoly::constant(p.n, BigInt::from(h))))
}

/// Un h ≥ 0 entero con f(k) = c·g(k + h), para f y g irreducibles.
fn dispersion(f: &MPoly, g: &MPoly, k: usize) -> Option<i64> {
    let d = f.degree(k);
    if d == 0 || d != g.degree(k) {
        return None;
    }
    let (cf, cg) = (f.coeffs_in(k), g.coeffs_in(k));
    let (lf, lg) = (&cf[d as usize], &cg[d as usize]);
    // Coeficientes de grado d − 1: f₁/lf = g₁/lg + d·h
    let num = cf[d as usize - 1].mul(lg).sub(&cg[d as usize - 1].mul(lf));
    let den = lf.mul(lg).scale(&BigInt::from(d));
    let h = if num.is_zero() { BigInt::zero() } else { num.div_exact(&den)?.as_const()? };
    let h = h.to_i64().filter(|h| (0..=400).contains(h))?;
    let s = shift(g, k, h);
    (f.mul(lg) == s.mul(lf)).then_some(h)
}

/// Descomposición de Gosper de A(k)/B(k) = a(k)/b(k)·c(k + 1)/c(k), con mcd(a(k), b(k + h)) = 1
/// para todo h ≥ 0.
fn gosper_form(num: MPoly, den: MPoly, k: usize) -> (MPoly, MPoly, MPoly) {
    let (mut a, mut b) = (num, den);
    let mut c = MPoly::one(a.n);
    let fa = factor_mpoly(&a);
    let fb = factor_mpoly(&b);
    let mut hs: Vec<i64> = fa.iter().flat_map(|(f, _)| fb.iter().filter_map(move |(g, _)| dispersion(f, g, k))).collect();
    hs.sort_unstable();
    hs.dedup();
    for h in hs {
        loop {
            let g = a.gcd(&shift(&b, k, h));
            if g.degree(k) == 0 {
                break;
            }
            a = a.div_exact(&g).expect("divide");
            b = b.div_exact(&shift(&g, k, -h)).expect("divide");
            for i in 1..=h {
                c = c.mul(&shift(&g, k, -i));
            }
        }
    }
    (a, b, c)
}

/// Vector no nulo del núcleo de una matriz de polinomios (filas), con las primeras columnas como
/// pivotes: la última componente no nula es la primera columna, de `from` en adelante, que
/// depende de las anteriores.
fn null_vector(mut m: Vec<Vec<MPoly>>, cols: usize, from: usize) -> Option<Vec<MPoly>> {
    let n = m.first()?.first()?.n;
    let clean = |r: &mut Vec<MPoly>| {
        let mut g = MPoly::zero(n);
        for p in r.iter().filter(|p| !p.is_zero()) {
            g = g.gcd(p);
            if g.is_const() {
                g = MPoly::constant(n, r.iter().fold(BigInt::zero(), |a, p| a.gcd(&p.content())));
                break;
            }
        }
        if !g.is_zero() && !g.is_one() {
            for p in r.iter_mut() {
                *p = p.div_exact(&g).expect("divide");
            }
        }
    };
    let mut pivots: Vec<usize> = Vec::new();
    for c in 0..cols {
        check();
        let row = pivots.len();
        // El pivote más corto.
        let Some(p) = (row..m.len()).filter(|i| !m[*i][c].is_zero()).min_by_key(|i| m[*i][c].t.len()) else {
            if c < from {
                continue;
            }
            // Columna libre: v[c] = 1 y se despejan los pivotes.
            let mut dens = MPoly::one(n);
            for (r, _) in pivots.iter().enumerate() {
                dens = dens.lcm(&m[r][pivots[r]]);
            }
            let mut v = vec![MPoly::zero(n); cols];
            for (r, pc) in pivots.iter().enumerate() {
                v[*pc] = m[r][c].mul(&dens.div_exact(&m[r][*pc]).expect("divide")).neg();
            }
            v[c] = dens;
            clean(&mut v);
            return Some(v);
        };
        m.swap(row, p);
        clean(&mut m[row]);
        let pr = m[row].clone();
        for (i, r) in m.iter_mut().enumerate() {
            if i != row && !r[c].is_zero() {
                check();
                let g = r[c].gcd(&pr[c]);
                let (kr, kp) = (pr[c].div_exact(&g).expect("divide"), r[c].div_exact(&g).expect("divide"));
                for j in 0..cols {
                    r[j] = r[j].mul(&kr).sub(&pr[j].mul(&kp));
                }
                clean(r);
            }
        }
        pivots.push(c);
    }
    None
}

/// Resultado del telescopado: Σⱼ aⱼ·F(n + j, k) = T(k + 1) − T(k), con T = cert·F.
pub struct Telescoped {
    /// a₀(n)…a_J(n)
    pub coefs: Vec<Expr>,
    /// Certificado T/F, racional en k.
    pub cert: Expr,
}

/// Telescopado creativo de orden `order` (con 0 es el algoritmo de Gosper).
pub fn telescope(f: &Expr, k: &str, n: Option<&str>, order: usize) -> Option<Telescoped> {
    let ke = Expr::sym(k);
    let rk = shift_ratio(f, &ke)?;
    let rn = match n {
        Some(n) => shift_ratio(f, &Expr::sym(n))?,
        None => Expr::int(1),
    };
    let mut vars: Vec<String> = vec![k.to_string()];
    if let Some(n) = n {
        vars.push(n.to_string());
    }
    for s in Expr::List(vec![rk.clone(), rn.clone()]).symbols() {
        if !vars.contains(&s) {
            vars.push(s);
        }
    }
    let nv = vars.len();
    let (ku, kv) = MPoly::fraction(&rk, &vars)?;
    let (nu, nw) = MPoly::fraction(&rn, &vars)?;
    if ku.is_zero() || nu.is_zero() {
        return None;
    }
    // F(n + j, k)/F(n, k) = nums[j]/dens[j]
    let (mut nums, mut dens) = (vec![MPoly::one(nv)], vec![MPoly::one(nv)]);
    for j in 0..order {
        let (a, b) = reduce(nums[j].mul(&shift(&nu, 1, j as i64)), dens[j].mul(&shift(&nw, 1, j as i64)));
        nums.push(a);
        dens.push(b);
    }
    let common = dens.iter().fold(MPoly::one(nv), |l, d| l.lcm(d));
    let nums: Vec<MPoly> = nums.iter().zip(&dens).map(|(a, d)| a.mul(&common.div_exact(d).expect("divide"))).collect();
    let (ra, rb) = reduce(ku.mul(&common), kv.mul(&shift(&common, 0, 1)));
    let (a, b, c) = gosper_form(ra, rb, 0);
    let b1 = shift(&b, 0, -1);
    // a(k)·x(k + 1) − b(k − 1)·x(k) = c(k)·Σ aⱼ·numⱼ(k)
    let right: Vec<MPoly> = nums.iter().map(|p| p.mul(&c)).collect();
    let dc = right.iter().map(|p| p.degree(0)).max()? as i64;
    let (da, db) = (a.degree(0) as i64, b1.degree(0) as i64);
    let (ca, cb) = (a.coeffs_in(0), b1.coeffs_in(0));
    let degree = if da != db || ca.last() != cb.last() {
        dc - da.max(db)
    } else {
        let lower = |c: &[MPoly]| if da >= 1 { c[da as usize - 1].clone() } else { MPoly::zero(nv) };
        let extra = lower(&cb).sub(&lower(&ca)).div_exact(ca.last()?).and_then(|p| p.as_const()).and_then(|v| v.to_i64());
        (dc - da + 1).max(extra.unwrap_or(-1))
    };
    if !(0..=60).contains(&degree) {
        return None;
    }
    let mut columns: Vec<MPoly> = Vec::new();
    let kp = MPoly::var(nv, 0);
    let k1 = shift(&kp, 0, 1);
    let (mut p, mut q) = (MPoly::one(nv), MPoly::one(nv));
    for _ in 0..=degree {
        columns.push(a.mul(&q).sub(&b1.mul(&p)));
        p = p.mul(&kp);
        q = q.mul(&k1);
    }
    columns.extend(right.iter().map(|r| r.neg()));
    let rows = columns.iter().map(|c| c.degree(0)).max()? as usize + 1;
    let split: Vec<Vec<MPoly>> = columns.iter().map(|c| c.coeffs_in(0)).collect();
    let m: Vec<Vec<MPoly>> = (0..rows).map(|r| split.iter().map(|c| c.get(r).cloned().unwrap_or_else(|| MPoly::zero(nv))).collect()).collect();
    let nx = degree as usize + 1;
    let v = null_vector(m, columns.len(), nx)?;
    if v[nx..].iter().all(|p| p.is_zero()) {
        return None;
    }
    let mut x = MPoly::zero(nv);
    for p in v[..nx].iter().rev() {
        x = x.mul(&kp).add(p);
    }
    let syms: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
    let (cn, cd) = reduce(b1.mul(&x), c.mul(&common));
    let show = |p: &MPoly| crate::poly::factor(&p.to_expr(&syms));
    Some(Telescoped { coefs: v[nx..].iter().map(show).collect(), cert: div(show(&cn), show(&cd)) })
}

/// Antidiferencia T con T(k + 1) − T(k) = f(k), por el algoritmo de Gosper.
pub fn gosper(f: &Expr, k: &str) -> Option<Expr> {
    let t = telescope(f, k, None, 0)?;
    Some(tidy(&mul(vec![div(t.cert, t.coefs[0].clone()), f.clone()])))
}

/// Junta la parte racional de un producto (lo demás, factoriales y potencias, se queda).
fn tidy(e: &Expr) -> Expr {
    let e = simplify(e);
    let (mut rest, mut rational) = (Vec::new(), Vec::new());
    for u in factors(&e) {
        let hyper = |u: &Expr| match u {
            Expr::Fun(..) => true,
            Expr::Pow(b, k) => !k.is_integer() || matches!(**b, Expr::Fun(..)),
            _ => false,
        };
        if hyper(&u) { rest.push(u) } else { rational.push(u) }
    }
    rest.push(crate::poly::factor(&together(&mul(rational))));
    absorb_powers(&absorb_factorials(&simplify(&mul(rest))))
}

/// 2·2ⁿ → 2^(n + 1), y 2ⁿ/2 → 2^(n − 1).
fn absorb_powers(e: &Expr) -> Expr {
    let mut fs = factors(e);
    let Some(c) = fs.first().and_then(|f| f.as_num()).and_then(|n| n.as_rational().cloned()) else { return e.clone() };
    for i in 1..fs.len() {
        let Expr::Pow(b, k) = &fs[i] else { continue };
        let Some(b) = b.as_num().and_then(|n| n.as_integer()).filter(|b| *b > BigInt::one()) else { continue };
        if k.is_num() {
            continue;
        }
        let (mut c, mut j) = (c.clone(), 0i64);
        while (c.numer() % &b).is_zero() {
            c /= BigRational::from_integer(b.clone());
            j += 1;
        }
        if j > 0 {
            fs[i] = pow(rat(BigRational::from_integer(b)), add(vec![(**k).clone(), Expr::int(j)]));
            fs[0] = rat(c);
            return mul(fs);
        }
    }
    e.clone()
}

/// (n + 1)·n! → (n + 1)!, y n!/n → (n − 1)!.
fn absorb_factorials(e: &Expr) -> Expr {
    let mut fs = factors(e);
    loop {
        let mut changed = false;
        'search: for i in 0..fs.len() {
            let Expr::Fun(name, a) = &fs[i] else { continue };
            if name != "factorial" || a[0].is_num() {
                continue;
            }
            let u = a[0].clone();
            let up = simplify(&add(vec![u.clone(), Expr::int(1)]));
            for j in 0..fs.len() {
                if fs[j] == up {
                    fs[i] = fact(up);
                    fs.remove(j);
                    changed = true;
                    break 'search;
                }
                if fs[j] == recip(u.clone()) {
                    fs[i] = fact(simplify(&sub(u, Expr::int(1))));
                    fs.remove(j);
                    changed = true;
                    break 'search;
                }
            }
        }
        if !changed {
            return mul(fs);
        }
    }
}

/// Σ_{k=a}^{b} f(k) con `b` simbólico (o infinito) por Gosper.
fn gosper_sum(f: &Expr, k: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    let ke = Expr::sym(k);
    let t = telescope(f, k, None, 0)?;
    let cert = div(t.cert, t.coefs[0].clone());
    // T(a), o T(a + 1) − f(a) si el certificado tiene un polo en a.
    let (_, cd) = num_den(&together(&cert));
    let mut lower = None;
    for j in 0..4 {
        let at = simplify(&add(vec![a.clone(), Expr::int(j)]));
        if !simplify(&expand(&subst(&cd, &ke, &at))).is_zero() {
            let head: Vec<Expr> = (0..j).map(|i| subst(f, &ke, &add(vec![a.clone(), Expr::int(i)]))).collect();
            lower = Some(sub(mul(vec![subst(&cert, &ke, &at), subst(f, &ke, &at)]), add(head)));
            break;
        }
    }
    let lower = simplify(&lower?);
    let upper = if b.is_sym("inf") {
        let v = limit(&tidy(&mul(vec![cert, f.clone()])), k, &Expr::inf(), Dir::Both)?;
        if v.contains_und() || v.contains_fun_named("limit") {
            return None;
        }
        v
    } else {
        // T(b + 1) = cert(b + 1)·(f(b + 1)/f(b))·f(b)
        let step = shift_ratio(f, &ke)?;
        let r = mul(vec![subst(&cert, &ke, &add(vec![ke.clone(), Expr::int(1)])), step]);
        let (n, d) = num_den(&together(&r));
        let r = div(crate::poly::factor(&expand(&n)), crate::poly::factor(&expand(&d)));
        tidy(&subst(&mul(vec![simplify(&r), f.clone()]), &ke, b))
    };
    let e = simplify(&sub(upper, lower));
    // Sin factoriales ni potencias se puede dejar factorizado.
    Some(if e.contains_fun_named("factorial") || e.contains_fun_named("binomial") { e } else { shorter(crate::poly::factor(&e), e) })
}

fn shorter(a: Expr, b: Expr) -> Expr {
    let len = |e: &Expr| crate::text::linear(e).len();
    if len(&a) <= len(&b) { a } else { b }
}

/// Σ_{k=a}^{b(n)} F(n, k) por Zeilberger, si la recurrencia es de primer orden.
fn zeilberger_sum(f: &Expr, k: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    let ke = Expr::sym(k);
    let a0 = a.as_i64()?;
    // La variable de la recurrencia: la del límite, y si no otra que salga en f.
    let mut names = b.symbols();
    names.extend(f.symbols());
    names.retain(|s| s != k && !matches!(s.as_str(), "pi" | "e" | "i" | "inf"));
    names.dedup();
    let others: Vec<String> = names.clone();
    // Suma directa con todas las letras cambiadas por enteros.
    let direct = |n: &str, v: i64, params: &[(String, i64)]| -> Option<Expr> {
        let put = |e: &Expr| {
            let e = subst(e, &Expr::sym(n), &Expr::int(v));
            params.iter().filter(|p| p.0 != n).fold(e, |e, (s, v)| subst(&e, &Expr::sym(s), &Expr::int(*v)))
        };
        let (g, hi) = (put(f), if b.is_sym("inf") { return None } else { put(b).as_i64()? });
        Some(simplify(&add((a0..=hi).map(|j| simplify(&subst(&g, &ke, &Expr::int(j)))).collect())))
    };
    for n in &names {
        let ne = Expr::sym(n);
        let Some(t) = telescope(f, k, Some(n), 1) else { continue };
        // S(n + 1) = −a₀/a₁·S(n)
        let r = simplify(&neg(div(t.coefs[0].clone(), t.coefs[1].clone())));
        for start in 0..3i64 {
            // S(start) con las demás letras: solo se sabe si el límite es n o si no hay más.
            let hi = subst(b, &ne, &Expr::int(start));
            let Some(hi) = hi.as_i64().filter(|h| *h - a0 < 40) else { continue };
            let s0 = simplify(&add((a0..=hi).map(|j| simplify(&subst(&subst(f, &ne, &Expr::int(start)), &ke, &Expr::int(j)))).collect()));
            if s0.is_zero() || s0.contains_und() {
                continue;
            }
            let ahead = simplify(&subst(&r, &ne, &add(vec![ne.clone(), Expr::int(start)])));
            let Some(p) = product_of_ratio(&ahead, n) else { continue };
            let p = subst(&p, &ne, &simplify(&sub(ne.clone(), Expr::int(start))));
            let v = simplify(&mul(vec![s0, p]));
            // Contraste con sumas hechas a mano (con las otras letras en 5, 7, 11…).
            let params: Vec<(String, i64)> = others.iter().filter(|s| *s != n).cloned().zip([5, 7, 11, 13]).collect();
            let ok = (start..start + 6).all(|m| {
                let e = params.iter().fold(subst(&v, &ne, &Expr::int(m)), |e, (s, v)| subst(&e, &Expr::sym(s), &Expr::int(*v)));
                match (numeric::approx(&simplify(&e)), direct(n, m, &params).as_ref().and_then(numeric::approx)) {
                    (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * (1.0 + y.abs()),
                    _ => false,
                }
            });
            if ok {
                return Some(v);
            }
        }
    }
    None
}

/// Π_{j=0}^{n−1} R(j) con R racional en n: factoriales, potencias y coeficientes binomiales.
fn product_of_ratio(r: &Expr, n: &str) -> Option<Expr> {
    let ne = Expr::sym(n);
    let (num, den) = num_den(&together(r));
    let mut vars = vec![n.to_string()];
    for s in r.symbols() {
        if !vars.contains(&s) {
            vars.push(s);
        }
    }
    let (pn, pd) = (MPoly::fraction(&num, &vars)?, MPoly::fraction(&den, &vars)?);
    let (pn, pd) = reduce(pn.0.mul(&pd.1), pn.1.mul(&pd.0));
    let syms: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
    // z·Π(n + α)/Π(n + β)
    let mut z = vec![rat(BigRational::new(pn.content(), pd.content()))];
    let mut plain: Vec<(BigRational, i64)> = vec![];
    let mut symbolic: Vec<(Expr, i64)> = vec![];
    let sign = |p: &MPoly| if p.lead().is_some_and(|l| l.1.is_negative()) { -1 } else { 1 };
    z.push(Expr::int(sign(&pn) * sign(&pd)));
    for (p, side) in [(&pn, 1i64), (&pd, -1)] {
        for (f, m) in factor_mpoly(p) {
            let m = m as i64 * side;
            match f.degree(0) {
                0 => z.push(pow(f.to_expr(&syms), Expr::int(m))),
                1 => {
                    let c = f.coeffs_in(0);
                    let lead = c[1].as_const()?;
                    z.push(pow(rat(BigRational::from_integer(lead.clone())), Expr::int(m)));
                    match c[0].as_const() {
                        Some(v) => plain.push((BigRational::new(v, lead), m)),
                        None => symbolic.push((div(c[0].to_expr(&syms), rat(BigRational::from_integer(lead))), m)),
                    }
                }
                _ => return None,
            }
        }
    }
    // Pasar por un cero o por un polo no vale.
    if plain.iter().any(|(a, _)| a.is_integer() && !a.is_positive()) {
        return None;
    }
    let mut out = Vec::new();
    // Π_{j=0}^{n−1}(j + α): se reduce a α en (0, 1] y el resto es racional en n.
    let mut classes: std::collections::BTreeMap<BigRational, i64> = Default::default();
    let mut tail: Vec<Expr> = Vec::new();
    for (alpha, m) in plain {
        let shift = (alpha.ceil() - BigRational::one()).to_integer().to_i64()?;
        let base = &alpha - ratio(shift, 1);
        // Π_{j<n}(j + base + s) = Π_{j<n}(j + base)·Π_{i<s}(n + base + i)/(base + i)
        let (count, s) = (shift.abs(), shift.signum());
        for i in 0..count {
            let at = if s > 0 { &base + ratio(i, 1) } else { &base - ratio(i + 1, 1) };
            tail.push(pow(add(vec![ne.clone(), rat(at.clone())]), Expr::int(m * s)));
            if !at.is_zero() {
                tail.push(pow(rat(at), Expr::int(-m * s)));
            } else {
                return None;
            }
        }
        *classes.entry(base).or_insert(0) += m;
    }
    let mut e = |p: i64, q: i64, take: i64| -> i64 {
        let v = classes.entry(ratio(p, q)).or_insert(0);
        let old = *v;
        *v -= take;
        old
    };
    // (qn)! = q^(qn)·Π_{j=1}^{q} Π_{i<n}(i + j/q)
    let mut fs: Vec<(i64, i64)> = Vec::new(); // (q, exponente de (qn)!)
    let mut base_pow = BigRational::one();
    let put = |q: i64, m: i64, fs: &mut Vec<(i64, i64)>| if m != 0 { fs.push((q, m)) };
    let six = e(1, 6, 0);
    if six != 0 && six == e(5, 6, 0) {
        // {1/6, 5/6} = (6n)!·n!/((2n)!·(3n)!·432ⁿ)
        e(1, 6, six);
        e(5, 6, six);
        for (q, m) in [(6, six), (1, six), (2, -six), (3, -six)] {
            put(q, m, &mut fs);
        }
        base_pow /= num_traits::pow(ratio(432, 1), six.unsigned_abs() as usize).pow(six.signum() as i32);
    }
    let four = e(1, 4, 0);
    if four != 0 && four == e(3, 4, 0) {
        e(1, 4, four);
        e(3, 4, four);
        put(4, four, &mut fs);
        put(2, -four, &mut fs);
        base_pow /= num_traits::pow(ratio(64, 1), four.unsigned_abs() as usize).pow(four.signum() as i32);
    }
    let three = e(1, 3, 0);
    if three != 0 && three == e(2, 3, 0) {
        e(1, 3, three);
        e(2, 3, three);
        put(3, three, &mut fs);
        put(1, -three, &mut fs);
        base_pow /= num_traits::pow(ratio(27, 1), three.unsigned_abs() as usize).pow(three.signum() as i32);
    }
    let two = e(1, 2, 0);
    if two != 0 {
        e(1, 2, two);
        put(2, two, &mut fs);
        put(1, -two, &mut fs);
        base_pow /= num_traits::pow(ratio(4, 1), two.unsigned_abs() as usize).pow(two.signum() as i32);
    }
    let one = e(1, 1, 0);
    e(1, 1, one);
    put(1, one, &mut fs);
    let mut exps: std::collections::BTreeMap<i64, i64> = Default::default();
    for (q, m) in fs {
        *exps.entry(q).or_insert(0) += m;
    }
    for (a, m) in &classes {
        if *m != 0 {
            let g = |u: Expr| func("gamma", vec![u]);
            out.push(pow(div(g(add(vec![ne.clone(), rat(a.clone())])), g(rat(a.clone()))), Expr::int(*m)));
        }
    }
    // (2n)!/n!² es C(2n, n).
    while exps.get(&2).is_some_and(|v| *v > 0) && exps.get(&1).is_some_and(|v| *v <= -2) {
        *exps.get_mut(&2)? -= 1;
        *exps.get_mut(&1)? += 2;
        out.push(func("binomial", vec![mul(vec![Expr::int(2), ne.clone()]), ne.clone()]));
    }
    while exps.get(&2).is_some_and(|v| *v < 0) && exps.get(&1).is_some_and(|v| *v >= 2) {
        *exps.get_mut(&2)? += 1;
        *exps.get_mut(&1)? -= 2;
        out.push(recip(func("binomial", vec![mul(vec![Expr::int(2), ne.clone()]), ne.clone()])));
    }
    for (q, m) in exps {
        out.push(pow(fact(mul(vec![Expr::int(q), ne.clone()])), Expr::int(m)));
    }
    for (a, m) in symbolic {
        if a.is_negative_term() || matches!(&a, Expr::Add(v) if v.iter().filter(|t| t.is_negative_term()).count() * 2 > v.len()) {
            // Π(b − j) = b!/(b − n)!, con b = −a
            let b = simplify(&expand(&neg(a)));
            z.push(Expr::int(if m % 2 == 0 { 1 } else { -1 }));
            out.push(pow(div(fact(b.clone()), fact(sub(b, ne.clone()))), Expr::int(m)));
            continue;
        }
        // Π(j + a) = (n + a − 1)!/(a − 1)!
        let top = fact(add(vec![ne.clone(), a.clone(), Expr::int(-1)]));
        let low = fact(add(vec![a, Expr::int(-1)]));
        out.push(pow(div(top, low), Expr::int(m)));
    }
    z.push(rat(base_pow));
    let z = simplify(&mul(z));
    out.push(match z.as_num().and_then(|n| n.as_rational()) {
        // (−1/4)ⁿ = (−1)ⁿ/4ⁿ
        Some(r) if r.numer().abs().is_one() && !r.denom().is_one() => {
            mul(vec![pow(rat(BigRational::from_integer(r.numer().clone())), ne.clone()), pow(rat(BigRational::from_integer(r.denom().clone())), neg(ne.clone()))])
        }
        _ => pow(z, ne.clone()),
    });
    out.push(crate::poly::factor(&simplify(&mul(tail))));
    Some(binomials(&simplify(&mul(out))))
}

/// (a + b)!/(a!·b!) → C(a + b, a).
fn binomials(e: &Expr) -> Expr {
    let mut fs = factors(e);
    loop {
        let arg = |f: &Expr, want: i64| match f {
            Expr::Fun(n, a) if n == "factorial" && want == 1 => Some(a[0].clone()),
            Expr::Pow(b, k) if k.as_i64() == Some(-1) && want == -1 => match &**b {
                Expr::Fun(n, a) if n == "factorial" => Some(a[0].clone()),
                _ => None,
            },
            _ => None,
        };
        let mut found = None;
        'search: for i in 0..fs.len() {
            let Some(top) = arg(&fs[i], 1) else { continue };
            for j in 0..fs.len() {
                for l in j + 1..fs.len() {
                    if let (Some(p), Some(q)) = (arg(&fs[j], -1), arg(&fs[l], -1)) {
                        if simplify(&sub(top.clone(), add(vec![p.clone(), q.clone()]))).is_zero() {
                            let low = if crate::text::linear(&p).len() <= crate::text::linear(&q).len() { p } else { q };
                            found = Some((i, j, l, Expr::fun("binomial", vec![top, low])));
                            break 'search;
                        }
                    }
                }
            }
        }
        match found {
            Some((i, j, l, c)) => {
                let mut k = 0;
                fs.retain(|_| {
                    k += 1;
                    k - 1 != i && k - 1 != j && k - 1 != l
                });
                fs.push(c);
            }
            None => return mul(fs),
        }
    }
}

// ---------------------------------------------------------------------------
// Series infinitas
// ---------------------------------------------------------------------------

/// Σ_{j ≥ j₀, j ≡ j₀ mod 1} 1/(j² + b²)ᵐ, con j₀ = 1 o 1/2 y `q` = b² (negativo: b imaginario).
fn square_sum(half: bool, q: &Expr, m: u32) -> Option<Expr> {
    let neg_q = q.is_negative_term() || numeric::approx(q).is_some_and(|v| v < 0.0);
    let t = Expr::sym("§b");
    let w = mul(vec![Expr::pi(), t.clone()]);
    let two_t = mul(vec![Expr::int(2), t.clone()]);
    let h = |n: &str| func(n, vec![w.clone()]);
    // En función de b (b² = q, o b² = −q con seno y coseno).
    let mut s = match (half, neg_q) {
        (false, false) => sub(div(mul(vec![Expr::pi(), h("cosh")]), mul(vec![two_t, h("sinh")])), div(Expr::frac(1, 2), pow(t.clone(), Expr::int(2)))),
        (true, false) => div(mul(vec![Expr::pi(), h("sinh")]), mul(vec![two_t, h("cosh")])),
        (false, true) => sub(div(Expr::frac(1, 2), pow(t.clone(), Expr::int(2))), div(mul(vec![Expr::pi(), h("cos")]), mul(vec![two_t, h("sin")]))),
        (true, true) => div(mul(vec![Expr::pi(), h("sin")]), mul(vec![two_t, h("cos")])),
    };
    // d/db de 1/(j² ± b²)^m = ∓2mb/(j² ± b²)^(m+1)
    for i in 1..m {
        let k = Expr::int(if neg_q { 2 } else { -2 } * i as i64);
        s = simplify(&expand(&div(diff(&s, &t), mul(vec![k, t.clone()]))));
        let one = add(vec![Expr::int(1), if neg_q { neg(pow(h("sin"), Expr::int(2))) } else { pow(h("sinh"), Expr::int(2)) }]);
        s = simplify(&expand(&s.replace(&pow(h(if neg_q { "cos" } else { "cosh" }), Expr::int(2)), &one)));
    }
    let b = strip_abs(&simplify(&sqrt(if neg_q { neg(q.clone()) } else { q.clone() })));
    Some(simplify(&subst(&s, &t, &b)))
}

/// Las fórmulas en b son pares: |a| se puede cambiar por a.
fn strip_abs(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) if n == "abs" && a.len() == 1 => a[0].clone(),
        _ => e.map(strip_abs),
    }
}

/// Σ_{k ≥ k0} R(k) con R racional de coeficientes racionales.
fn rational(n: &Poly, d: &Poly, k0: i64) -> Option<Expr> {
    if n.degree() + 2 > d.degree() {
        return None;
    }
    let (q, terms) = partial_fractions(n, d)?;
    if !q.is_zero() {
        return None;
    }
    let mut out: Vec<Expr> = Vec::new();
    let mut exact = BigRational::zero();
    // (p, z) → c en Σ c/(k + z)ᵖ, z en (0, 1]
    let mut real: std::collections::BTreeMap<(u32, BigRational), BigRational> = Default::default();
    // (¿semientero?, b²) → coeficiente de Σ j/(j² + b²), que tiene que anularse
    let mut odd: std::collections::BTreeMap<(bool, BigRational), BigRational> = Default::default();
    for t in terms {
        let c = &t.factor.c;
        match t.factor.degree() {
            1 => {
                let s = &c[0] / &c[1];
                let coef = t.numer.c.first()? / num_traits::pow(c[1].clone(), t.power as usize);
                let mut z = s + ratio(k0, 1);
                if !z.is_positive() {
                    if z.is_integer() {
                        return None; // un polo entre los términos
                    }
                    while !z.is_positive() {
                        exact += &coef * num_traits::pow(z.recip(), t.power as usize);
                        z += BigRational::one();
                    }
                }
                let (u, head) = to_unit(&z, t.power);
                exact -= &coef * head;
                *real.entry((t.power, u)).or_insert_with(BigRational::zero) += coef;
            }
            2 => {
                // (u·k + v)/(α(k + h)² + α·b²)ᵐ
                let lead = num_traits::pow(c[2].clone(), t.power as usize);
                let h = &c[1] / (&c[2] * ratio(2, 1));
                let b2 = &c[0] / &c[2] - &h * &h;
                let u = t.numer.c.get(1).cloned().unwrap_or_else(BigRational::zero) / &lead;
                let v = t.numer.c.first().cloned().unwrap_or_else(BigRational::zero) / &lead - &u * &h;
                let j0 = &h + ratio(k0, 1);
                let half = *j0.denom() == BigInt::from(2);
                if !half && !j0.is_integer() {
                    return None;
                }
                let unit = if half { ratio(1, 2) } else { BigRational::one() };
                let value = |j: &BigRational| (&u * j + &v) / num_traits::pow(j * j + &b2, t.power as usize);
                let mut j = j0;
                while j > unit {
                    j -= BigRational::one();
                    exact -= value(&j);
                }
                while j < unit {
                    exact += value(&j);
                    j += BigRational::one();
                }
                if !u.is_zero() {
                    if t.power > 1 {
                        return None;
                    }
                    *odd.entry((half, b2.clone())).or_insert_with(BigRational::zero) += &u;
                }
                if !v.is_zero() {
                    out.push(mul(vec![rat(v), square_sum(half, &rat(b2), t.power)?]));
                }
            }
            _ => return None,
        }
    }
    if odd.values().any(|c| !c.is_zero()) {
        return None;
    }
    let simple: BigRational = real.iter().filter(|((p, _), _)| *p == 1).map(|(_, c)| c.clone()).sum();
    if !simple.is_zero() {
        return None;
    }
    while let Some(((p, z), c)) = real.pop_first() {
        if c.is_zero() {
            continue;
        }
        let m = p - 1;
        let mut fact = BigInt::one();
        for i in 2..=m {
            fact *= i;
        }
        // Σ 1/(k + z)ᵖ = (−1)ᵖ/(p − 1)!·ψ_{p−1}(z)
        let k = &c * BigRational::new(BigInt::from(if p % 2 == 0 { 1 } else { -1 }), fact);
        if let Some(v) = polygamma_unit(m, &z) {
            out.push(mul(vec![rat(k), v]));
            continue;
        }
        // Con el simétrico: ψₘ(1 − z) + (−1)^(m+1)·ψₘ(z) = (−1)ᵐ·π·dᵐ/dzᵐ cot(πz)
        let mirror = BigRational::one() - &z;
        let other = real.remove(&(p, mirror)).unwrap_or_else(BigRational::zero);
        let want = if m % 2 == 1 { c.clone() } else { -c.clone() };
        if other == want {
            let x = Expr::sym("§z");
            let w = mul(vec![Expr::pi(), x.clone()]);
            let mut g = div(func("cos", vec![w.clone()]), func("sin", vec![w]));
            for _ in 0..m {
                g = diff(&g, &x);
            }
            // c·ψ(z) + c′·ψ(1 − z), con c′ = (−1)^(m+1)·c: (−1)^(m+1)·c·[ψ(1 − z) + (−1)^(m+1)ψ(z)]
            let s = if m % 2 == 1 { 1 } else { -1 } * if m % 2 == 0 { 1 } else { -1 };
            let v = ratsimp(&simplify(&subst(&g, &x, &rat(z))));
            out.push(mul(vec![rat(k * ratio(s, 1)), Expr::pi(), v]));
            continue;
        }
        let psi = |z: BigRational| Expr::fun("polygamma", vec![Expr::int(m as i64), rat(z)]);
        if m == 0 {
            return None;
        }
        out.push(mul(vec![rat(k.clone()), psi(z.clone())]));
        if !other.is_zero() {
            out.push(mul(vec![rat(k / c * other), psi(BigRational::one() - z)]));
        }
    }
    out.push(rat(exact));
    Some(simplify(&expand(&add(out))))
}

/// Coeficientes de R(k) = n/d con `k` cambiada por `a·j + b`.
fn compose_linear(p: &Poly, a: i64, b: i64) -> Poly {
    let q = Poly::new(vec![ratio(b, 1), ratio(a, 1)]);
    p.c.iter().rev().fold(Poly::zero(), |acc, c| acc.mul(&q).add(&Poly::constant(c.clone())))
}

/// Σ_{k ≥ k0} (−1)ᵏ·R(k): se juntan los términos de dos en dos.
fn alternating(n: &Poly, d: &Poly, k0: i64) -> Option<Expr> {
    if n.degree() + 1 > d.degree() {
        return None;
    }
    // (−1)ᵏ/((k + h)² + b²) con h entero: cosecante hiperbólica.
    let start = k0.div_euclid(2);
    let odd = k0.rem_euclid(2) == 1;
    let (s, o1, o2) = if odd { (-1i64, 1, 2) } else { (1, 0, 1) };
    let (n1, d1) = (compose_linear(n, 2, o1), compose_linear(d, 2, o1));
    let (n2, d2) = (compose_linear(n, 2, o2), compose_linear(d, 2, o2));
    let num = n1.mul(&d2).sub(&n2.mul(&d1)).scale(&ratio(s, 1));
    let v = rational(&num, &d1.mul(&d2), start)?;
    Some(half_angles(&v))
}

/// coth u − tanh u = 2/senh 2u (y cot u + tan u = 2/sen 2u): Σ (−1)ᵏ/(k² + 1) queda corta.
fn half_angles(e: &Expr) -> Expr {
    let Expr::Add(ts) = e else { return e.clone() };
    let mut ts = ts.clone();
    for (s, c, sign) in [("sinh", "cosh", -1i64), ("sin", "cos", 1)] {
        let mut i = 0;
        while i < ts.len() {
            let fs = factors(&ts[i]);
            let hit = fs.iter().find_map(|f| match f {
                Expr::Fun(n, a) if n == c && fs.contains(&recip(func(s, a.clone()))) => Some(a[0].clone()),
                _ => None,
            });
            if let Some(u) = hit {
                let coth = div(func(c, vec![u.clone()]), func(s, vec![u.clone()]));
                let tanh = div(func(s, vec![u.clone()]), func(c, vec![u.clone()]));
                let coef = simplify(&div(ts[i].clone(), coth));
                let other = simplify(&mul(vec![Expr::int(sign), coef.clone(), tanh]));
                if let Some(j) = ts.iter().position(|t| *t == other) {
                    let r = mul(vec![Expr::int(2), coef, recip(func(s, vec![simplify(&mul(vec![Expr::int(2), u]))]))]);
                    ts[i] = r;
                    ts.remove(j);
                    i = 0;
                    continue;
                }
            }
            i += 1;
        }
    }
    simplify(&add(ts))
}

/// Σ_{k ≥ k0} R(k)·rᵏ con los polos de R enteros o (los simples) semienteros.
fn with_powers(n: &Poly, d: &Poly, r: &Expr, k0: i64) -> Option<Expr> {
    let (q, terms) = partial_fractions(n, d)?;
    if !q.is_zero() {
        return None;
    }
    let mut out = Vec::new();
    for t in terms {
        if t.factor.degree() != 1 {
            return None;
        }
        let c = &t.factor.c;
        let coef = t.numer.c.first()? / num_traits::pow(c[1].clone(), t.power as usize);
        let s = &c[0] / &c[1];
        let z = &s + ratio(k0, 1);
        if !z.is_positive() {
            return None;
        }
        let head = |unit: BigRational| -> Expr {
            // los términos que faltan para empezar en `unit`
            let mut j = unit;
            let mut v = Vec::new();
            while j < z {
                v.push(mul(vec![rat(num_traits::pow(j.recip(), t.power as usize)), pow(r.clone(), rat(&j - &s))]));
                j += BigRational::one();
            }
            add(v)
        };
        let shift = pow(r.clone(), rat(-s.clone()));
        let full = if s.is_integer() {
            let li = match t.power {
                1 => neg(ln(sub(Expr::int(1), r.clone()))),
                2 => func("dilog", vec![r.clone()]),
                p => func("polylog", vec![Expr::int(p as i64), r.clone()]),
            };
            sub(mul(vec![shift, li]), head(BigRational::one()))
        } else if *s.denom() == BigInt::from(2) && t.power == 1 {
            // Σ_{j≥0} rʲ/(j + 1/2) = 2·atanh(√r)/√r
            let negative = r.is_negative_term();
            let w = sqrt(if negative { neg(r.clone()) } else { r.clone() });
            let base = div(mul(vec![Expr::int(2), func(if negative { "atan" } else { "atanh" }, vec![w.clone()])]), w);
            let low = &s - ratio(1, 2);
            sub(mul(vec![pow(r.clone(), rat(-low)), base]), head(ratio(1, 2)))
        } else {
            return None;
        };
        out.push(mul(vec![rat(coef), full]));
    }
    Some(simplify(&expand(&add(out))))
}

/// Σ_{k ≥ k0} P(k)·rᵏ·C(2k, k)^(±1), con P un polinomio de Laurent sencillo.
fn central_binomial(rest: &[Expr], r: &Expr, k: &Expr, k0: i64) -> Option<Expr> {
    let two_k = mul(vec![Expr::int(2), k.clone()]);
    let c = Expr::fun("binomial", vec![two_k, k.clone()]);
    let pos = rest.iter().position(|u| *u == c || *u == recip(c.clone()))?;
    let inverse = rest[pos] != c;
    let p = simplify(&mul(rest.iter().enumerate().filter(|(i, _)| *i != pos).map(|(_, u)| u.clone()).collect()));
    let first = if inverse && !p.free_of(k) && simplify(&num_den(&together(&p)).1) != Expr::int(1) { 1 } else { 0 };
    let term = |j: i64| subst(&mul(vec![p.clone(), pow(r.clone(), k.clone()), rest[pos].clone()]), k, &Expr::int(j));
    let y = Expr::sym("§y");
    let total = if inverse {
        // Σ_{k≥1} yᵏ/(k²·C(2k, k)) = 2·asen²(√y/2), y θ = y·d/dy multiplica por k.
        let kk = simplify(&expand(&mul(vec![p.clone(), pow(k.clone(), Expr::int(2))])));
        let cs = coeffs(&kk, k)?;
        let negative = numeric::approx(r).is_some_and(|v| v < 0.0);
        let w = mul(vec![Expr::frac(1, 2), sqrt(if negative { neg(y.clone()) } else { y.clone() })]);
        let mut g = if negative { mul(vec![Expr::int(-2), pow(func("asinh", vec![w]), Expr::int(2))]) } else { mul(vec![Expr::int(2), pow(func("asin", vec![w]), Expr::int(2))]) };
        let mut out = Vec::new();
        for (i, c) in cs.iter().enumerate() {
            if i > 0 {
                g = mul(vec![y.clone(), diff(&g, &y)]);
            }
            out.push(mul(vec![c.clone(), subst(&g, &y, r)]));
        }
        let from_one = simplify(&expand(&add(out)));
        if k0 == 0 && first == 0 { add(vec![from_one, term(0)]) } else { sub(from_one, add((1..k0).map(term).collect())) }
    } else {
        if k0 < 0 {
            return None;
        }
        let (n, d) = num_den(&together(&p));
        let base = pow(sub(Expr::int(1), mul(vec![Expr::int(4), y.clone()])), Expr::frac(-1, 2));
        let full = if d.free_of(k) {
            let cs = coeffs(&expand(&p), k)?;
            let mut g = base;
            let mut out = Vec::new();
            for (i, c) in cs.iter().enumerate() {
                if i > 0 {
                    g = mul(vec![y.clone(), diff(&g, &y)]);
                }
                out.push(mul(vec![c.clone(), subst(&g, &y, r)]));
            }
            simplify(&add(out))
        } else {
            // 1/(k + s) = ∫₀¹ t^(k+s−1) dt
            let (al, be) = linear(&d, k)?;
            let s = simplify(&div(be, al.clone()));
            if !n.free_of(k) || !s.as_num().is_some_and(|s| s.is_positive()) {
                return None;
            }
            let t = Expr::sym("§t");
            // t = u² quita la raíz cuando s es semientero.
            let f = mul(vec![Expr::int(2), pow(t.clone(), sub(mul(vec![Expr::int(2), s]), Expr::int(1))), subst(&base, &y, &mul(vec![r.clone(), pow(t.clone(), Expr::int(2))]))]);
            mul(vec![div(n, al), definite(&simplify(&f), &t, &Expr::int(0), &Expr::int(1)).ok()?])
        };
        sub(full, add((0..k0).map(term).collect()))
    };
    Some(simplify(&total))
}

/// Series con números armónicos: Σ Hₖ·rᵏ, Σ Hₖ/kᵠ (Euler).
fn harmonic_series(rest: &[Expr], r: &Expr, k: &Expr, k0: i64) -> Option<Expr> {
    if !(0..=1).contains(&k0) {
        return None;
    }
    let h = Expr::fun("harmonic", vec![k.clone()]);
    let pos = rest.iter().position(|u| *u == h)?;
    let p = simplify(&mul(rest.iter().enumerate().filter(|(i, _)| *i != pos).map(|(_, u)| u.clone()).collect()));
    if p.is_one() && !r.is_one() {
        let one_r = sub(Expr::int(1), r.clone());
        return Some(simplify(&neg(div(ln(one_r.clone()), one_r))));
    }
    if r.is_one() {
        if let Expr::Pow(b, e) = &p {
            let q = -e.as_i64()?;
            if **b == *k && (2..=20).contains(&q) {
                let mut v = vec![mul(vec![Expr::frac(q + 2, 2), zeta_value(q as u32 + 1)])];
                for j in 1..=q - 2 {
                    v.push(mul(vec![Expr::frac(-1, 2), zeta_value(j as u32 + 1), zeta_value((q - j) as u32)]));
                }
                return Some(simplify(&add(v)));
            }
        }
    }
    None
}

/// Σ rᵏ·sen(kx), Σ rᵏ·cos(kx) y Σ (±1)ᵏ·cos(kx)/k^(2m), Σ (±1)ᵏ·sen(kx)/k^(2m+1) (con 0 ≤ x ≤ 2π).
fn fourier_series(rest: &[Expr], r: &Expr, k: &Expr, k0: i64) -> Option<Expr> {
    let pos = rest.iter().position(|u| matches!(u, Expr::Fun(n, _) if n == "sin" || n == "cos"))?;
    let Expr::Fun(name, a) = &rest[pos] else { return None };
    let is_sin = name == "sin";
    let (x, phase) = linear(&a[0], k)?;
    if !phase.is_zero() || !(0..=1).contains(&k0) {
        return None;
    }
    let p = simplify(&mul(rest.iter().enumerate().filter(|(i, _)| *i != pos).map(|(_, u)| u.clone()).collect()));
    if p.is_one() {
        if numeric::approx(r).is_some_and(|v| v.abs() >= 1.0) {
            return None;
        }
        let d = add(vec![Expr::int(1), mul(vec![Expr::int(-2), r.clone(), func("cos", vec![x.clone()])]), pow(r.clone(), Expr::int(2))]);
        let n = if is_sin {
            mul(vec![r.clone(), func("sin", vec![x])])
        } else {
            let c = mul(vec![r.clone(), func("cos", vec![x])]);
            if k0 == 0 { sub(Expr::int(1), c) } else { sub(c, pow(r.clone(), Expr::int(2))) }
        };
        return Some(simplify(&div(n, d)));
    }
    if k0 != 1 {
        return None;
    }
    let q = match &p {
        Expr::Pow(b, e) if **b == *k => -e.as_i64()?,
        _ => return None,
    };
    if !(1..=20).contains(&q) {
        return None;
    }
    // (−1)ᵏ desplaza media vuelta.
    let x = if *r == Expr::int(-1) { add(vec![x, Expr::pi()]) } else if r.is_one() { x } else { return None };
    let turn = simplify(&div(x.clone(), mul(vec![Expr::int(2), Expr::pi()])));
    let turn = match numeric::approx(&turn) {
        Some(v) => simplify(&sub(turn, Expr::int(v.floor() as i64))),
        None => turn,
    };
    if is_sin == (q % 2 == 1) {
        // Polinomio de Bernoulli: Σ cos(2πkt)/k^(2m) = (−1)^(m+1)·(2π)^(2m)·B₂ₘ(t)/(2·(2m)!)
        let b = bernoulli_polynomial(q as usize, &turn)?;
        let m = if is_sin { (q + 1) / 2 } else { q / 2 + 1 };
        let mut f = BigInt::one();
        for i in 2..=q {
            f *= i;
        }
        let c = BigRational::new(BigInt::from(if m % 2 == 0 { 1 } else { -1 }), f * 2);
        return Some(simplify(&expand(&mul(vec![rat(c), pow(mul(vec![Expr::int(2), Expr::pi()]), Expr::int(q)), b]))));
    }
    if q == 1 {
        return Some(neg(ln(mul(vec![Expr::int(2), func("sin", vec![simplify(&div(x, Expr::int(2)))])]))));
    }
    None
}

/// Bₙ(t).
fn bernoulli_polynomial(n: usize, t: &Expr) -> Option<Expr> {
    let mut v = Vec::new();
    for j in 0..=n {
        let mut b = crate::special::bernoulli(j).ok()?;
        if j == 1 {
            b = Expr::frac(-1, 2);
        }
        let c = num_integer::binomial(BigInt::from(n), BigInt::from(j));
        v.push(mul(vec![rat(BigRational::from_integer(c)), b, pow(t.clone(), Expr::int((n - j) as i64))]));
    }
    Some(add(v))
}

/// ¿Cuadra `value` con la suma de los primeros términos? (con letras, dándoles valores).
fn agrees(f: &Expr, k: &str, k0: i64, value: &Expr) -> bool {
    let probe = [0.31, 0.43, 0.27, 0.39, 0.35];
    let mut names = f.symbols();
    names.retain(|s| s != k && !matches!(s.as_str(), "pi" | "e" | "gamma_euler" | "catalan"));
    let env = |s: &str| names.iter().position(|n| n == s).map(|i| probe[i % probe.len()]);
    let Some(v) = numeric::eval_with(value, &env).filter(|v| v.is_finite()) else { return false };
    let term = |j: i64| numeric::eval_with(f, &|s| if s == k { Some(j as f64) } else { env(s) });
    let (mut s, mut last) = (0.0, 0.0);
    let top = 6000;
    let mut count = 0;
    let mut previous = 0.0;
    // Suma parcial media de la segunda mitad (series que oscilan) y cambios de signo.
    let (mut mean, mut turns, mut largest) = (0.0, 0, 0.0f64);
    for j in k0..k0 + top {
        // Un término que ya no cabe en un f64 (0·∞) es despreciable en una serie que converge.
        let Some(t) = term(j) else { return false };
        if !t.is_finite() {
            break;
        }
        s += t;
        count += 1;
        if j >= k0 + top / 2 {
            mean += s / (top - top / 2) as f64;
            turns += (t * last < 0.0) as i64;
            largest = largest.max(t.abs());
        }
        previous = last;
        last = t;
    }
    if turns > top / 100 && (mean - v).abs() <= 3.0 * largest + 1e-9 * (1.0 + v.abs()) && largest < 0.01 * (1.0 + v.abs()) {
        return true;
    }
    // Lo que falta: como mucho del orden de N·f(N) (series como 1/kᵖ, p ≥ 2).
    let tail = last.abs().max(previous.abs()) * count as f64;
    (s - v).abs() <= 2.5 * tail + 1e-9 * (1.0 + v.abs()) && tail < 0.05 * (1.0 + v.abs())
}

/// Σ_{k ≥ k0} f(k): lo que no sabe `calculus::series_inf`.
pub fn series(f: &Expr, k: &str, k0: &Expr) -> Option<Expr> {
    let start = k0.as_i64()?;
    let v = within(BUDGET, || series_inner(f, k, start)).flatten()?;
    if v.is_infinite() || agrees(f, k, start, &v) { Some(v) } else { None }
}

fn series_inner(f: &Expr, k: &str, k0: i64) -> Option<Expr> {
    let ke = Expr::sym(k);
    let f = simplify(f);
    // c·rᵏ·resto
    let (mut c, mut r, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for u in factors(&f) {
        match &u {
            _ if u.free_of(&ke) => c.push(u),
            Expr::Pow(b, e) if b.free_of(&ke) && linear(e, &ke).is_some() => {
                let (p, q) = linear(e, &ke)?;
                r.push(pow((**b).clone(), p));
                c.push(pow((**b).clone(), q));
            }
            _ => rest.push(u),
        }
    }
    let (c, r) = (simplify(&mul(c)), simplify(&mul(r)));
    let done = |v: Expr| Some(simplify(&mul(vec![c.clone(), v])));
    let g = simplify(&mul(rest.clone()));
    let (n, d) = num_den(&together(&g));
    if let (Some(pn), Some(pd)) = (Poly::from_expr(&expand(&n), k), Poly::from_expr(&expand(&d), k)) {
        if pd.degree() > 0 {
            let v = if r.is_one() {
                rational(&pn, &pd, k0)
            } else if r == Expr::int(-1) {
                alternating(&pn, &pd, k0).or_else(|| with_powers(&pn, &pd, &r, k0))
            } else {
                with_powers(&pn, &pd, &r, k0)
            };
            if let Some(v) = v {
                return done(v);
            }
        }
    }
    // 1/(k² + a²)ᵐ con a simbólica
    if let (Expr::Pow(b, e), true) = (&g, r.is_one() || r == Expr::int(-1)) {
        if let (Some(m), Some(q)) = (e.as_i64().filter(|m| (-6..0).contains(m)), coeffs(b, &ke)) {
            if q.len() == 3 && q[1].is_zero() && q[2].free_of(&ke) && (0..=1).contains(&k0) {
                let a2 = simplify(&div(q[0].clone(), q[2].clone()));
                let scale = pow(q[2].clone(), Expr::int(m));
                let first = if k0 == 0 { pow(a2.clone(), Expr::int(m)) } else { Expr::int(0) };
                let m = -m as u32;
                let v = if r.is_one() {
                    square_sum(false, &a2, m)?
                } else {
                    // Los pares menos los impares: 2·Σ_pares − Σ_todos.
                    let even = mul(vec![Expr::frac(2, 1i64 << (2 * m)), square_sum(false, &div(a2.clone(), Expr::int(4)), m)?]);
                    half_angles(&simplify(&expand(&sub(even, square_sum(false, &a2, m)?))))
                };
                return done(mul(vec![scale, add(vec![v, first])]));
            }
        }
    }
    if let Some(v) = central_binomial(&rest, &r, &ke, k0) {
        return done(v);
    }
    if let Some(v) = harmonic_series(&rest, &r, &ke, k0) {
        return done(v);
    }
    if let Some(v) = fourier_series(&rest, &r, &ke, k0) {
        return done(v);
    }
    gosper_sum(&f, k, &Expr::int(k0), &Expr::inf())
}

/// Σ_{k=a}^{b} f(k) con `b` simbólico.
pub fn finite(f: &Expr, k: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    let ke = Expr::sym(k);
    // sen(kx + φ), cos(kx + φ)
    if let Expr::Fun(name, u) = f {
        if (name == "sin" || name == "cos") && u.len() == 1 {
            let (x, phase) = linear(&u[0], &ke)?;
            if numeric::approx(&x).is_some_and(|v| (v / std::f64::consts::PI / 2.0).fract().abs() < 1e-12) {
                return None;
            }
            let half = |e: Expr| simplify(&expand(&mul(vec![Expr::frac(1, 2), e, x.clone()])));
            let count = add(vec![b.clone(), neg(a.clone()), Expr::int(1)]);
            let mid = add(vec![half(add(vec![a.clone(), b.clone()])), phase]);
            return Some(div(mul(vec![func("sin", vec![crate::poly::factor(&half(count))]), func(name, vec![crate::poly::factor(&mid)])]), func("sin", vec![half(Expr::int(1))])));
        }
    }
    let hyper = |e: &Expr| e.contains_fun_named("factorial") || e.contains_fun_named("binomial") || e.contains_fun_named("gamma");
    // Σ C(n, k)·xᵏ/(k + 1) = ((1 + x)ⁿ⁺¹ − 1)/((n + 1)·x)
    if a.is_zero() {
        let k1 = add(vec![ke.clone(), Expr::int(1)]);
        let c = Expr::fun("binomial", vec![b.clone(), ke.clone()]);
        let rest = simplify(&div(mul(vec![f.clone(), k1]), c));
        let x = simplify(&div(subst(&rest, &ke, &add(vec![ke.clone(), Expr::int(1)])), rest.clone()));
        if x.free_of(&ke) && subst(&rest, &ke, &Expr::int(0)).is_one() && !x.contains_fun_named("binomial") {
            let n1 = add(vec![b.clone(), Expr::int(1)]);
            let base = add(vec![Expr::int(1), x.clone()]);
            let first = if base.is_zero() { Expr::int(0) } else { pow(base, n1.clone()) };
            return Some(simplify(&div(sub(first, Expr::int(1)), mul(vec![n1, x]))));
        }
    }
    if a.is_one() && *f == recip(ke.clone()) {
        return Some(Expr::fun("harmonic", vec![b.clone()]));
    }
    if !hyper(f) && crate::poly::is_polynomial(f, &ke) {
        return None; // Faulhaber lo hace mejor
    }
    within(BUDGET, || gosper_sum(f, k, a, b).or_else(|| if hyper(f) { zeilberger_sum(f, k, a, b) } else { None })).flatten()
}

// ---------------------------------------------------------------------------
// Productos
// ---------------------------------------------------------------------------

/// Π_{k=a}^{b} f(k) con `b` simbólico o infinito.
pub fn product(f: &Expr, k: &str, a: &Expr, b: &Expr) -> Option<Expr> {
    let ke = Expr::sym(k);
    let f = simplify(f);
    if f.free_of(&ke) {
        if b.is_sym("inf") {
            return f.is_one().then(|| Expr::int(1));
        }
        return Some(pow(f, add(vec![b.clone(), neg(a.clone()), Expr::int(1)])));
    }
    let start = a.as_i64()?;
    if !b.is_sym("inf") {
        // Con el índice llevado a n = b + 1: Π_{j=a}^{b}.
        return match &f {
            _ if f == ke && start == 1 => Some(fact(b.clone())),
            Expr::Mul(v) => Some(mul(v.iter().map(|u| product(u, k, a, b)).collect::<Option<Vec<_>>>()?)),
            Expr::Pow(c, e) if c.free_of(&ke) => Some(pow((**c).clone(), crate::calculus::sum(e, k, a, b)?)),
            Expr::Pow(c, e) if e.free_of(&ke) => Some(pow(product(c, k, a, b)?, (**e).clone())),
            _ => {
                // Con el índice desde 0: Π_{j<n} f(a + j), n = b − a + 1.
                let n = "§n";
                let r = simplify(&subst(&f, &ke, &add(vec![Expr::sym(n), a.clone()])));
                let v = product_of_ratio(&r, n)?;
                Some(tidy(&subst(&v, &Expr::sym(n), &simplify(&add(vec![b.clone(), Expr::int(1 - start)])))))
            }
        };
    }
    let v = within(BUDGET, || infinite_product(&f, k, start)).flatten()?;
    // Contraste con los primeros factores.
    let mut names = f.symbols();
    names.retain(|s| s != k && !matches!(s.as_str(), "pi" | "e"));
    let env = |s: &str| names.iter().position(|n| n == s).map(|i| 0.3 + 0.1 * i as f64);
    let exact = numeric::eval_with(&v, &env)?;
    let mut p = 1.0;
    let mut last = 1.0;
    for j in start..start + 4000 {
        last = numeric::eval_with(&f, &|s| if s == k { Some(j as f64) } else { env(s) })?;
        p *= last;
    }
    let tail = 1.5 * (last - 1.0).abs() * 4000.0 * p.abs();
    ((p - exact).abs() <= tail + 1e-9 * (1.0 + exact.abs())).then_some(v)
}

fn infinite_product(f: &Expr, k: &str, start: i64) -> Option<Expr> {
    let ke = Expr::sym(k);
    // Π cos(x/2ᵏ) = sen x/x (Viète)
    if let Expr::Fun(n, a) = f {
        if n == "cos" && a.len() == 1 {
            let r = simplify(&div(subst(&a[0], &ke, &add(vec![ke.clone(), Expr::int(1)])), a[0].clone()));
            if r == Expr::frac(1, 2) {
                let x = simplify(&mul(vec![Expr::int(2), subst(&a[0], &ke, &Expr::int(start))]));
                return Some(div(func("sin", vec![x.clone()]), x));
            }
        }
    }
    let (n, d) = num_den(&together(f));
    // Con una letra: Π(1 ± x²/k²)
    let roots = |p: &Expr| -> Option<(Expr, Vec<(Expr, u32)>)> {
        let cs = coeffs(&expand(p), &ke)?;
        let lead = cs.last()?.clone();
        let mut v = Vec::new();
        for g in factors(&crate::poly::factor(p)) {
            let (b, m) = match &g {
                Expr::Pow(b, e) if e.as_i64().is_some_and(|e| e > 0) => ((**b).clone(), e.as_i64()? as u32),
                o => (o.clone(), 1),
            };
            if b.free_of(&ke) {
                continue;
            }
            let c = coeffs(&expand(&b), &ke)?;
            match c.len() {
                2 => v.push((simplify(&neg(div(c[0].clone(), c[1].clone()))), m)),
                3 => {
                    let s = crate::solve::solve_one(&b, k).ok()?;
                    if s.approximate || s.values.len() != 2 {
                        return None;
                    }
                    v.extend(s.values.into_iter().map(|r| (r, m)));
                }
                5 if c[1].is_zero() && c[3].is_zero() => {
                    let s = crate::solve::solve_one(&b, k).ok()?;
                    if s.approximate || s.values.len() != 4 {
                        return None;
                    }
                    v.extend(s.values.into_iter().map(|r| (r, m)));
                }
                _ => return None,
            }
        }
        Some((lead, v))
    };
    let ((ln_, rn), (ld, rd)) = (roots(&n)?, roots(&d)?);
    let count = |v: &[(Expr, u32)]| v.iter().map(|r| r.1).sum::<u32>();
    let total = |v: &[(Expr, u32)]| add(v.iter().map(|(r, m)| mul(vec![Expr::int(*m as i64), r.clone()])).collect());
    if count(&rn) != count(&rd) || !simplify(&sub(ln_, ld)).is_zero() || !simplify(&expand(&sub(total(&rn), total(&rd)))).is_zero() {
        return None;
    }
    // Π (k − a)/(k − b) = Π Γ(start − b)/Γ(start − a)
    let mut num: Vec<Expr> = Vec::new();
    let mut den: Vec<Expr> = Vec::new();
    for (list, out) in [(&rd, &mut num), (&rn, &mut den)] {
        for (r, m) in list.iter() {
            for _ in 0..*m {
                out.push(simplify(&sub(Expr::int(start), r.clone())));
            }
        }
    }
    // Un factor nulo anula el producto.
    if den.iter().any(|z| z.as_i64().is_some_and(|v| v <= 0)) {
        return Some(Expr::int(0));
    }
    if num.iter().any(|z| z.as_i64().is_some_and(|v| v <= 0)) {
        return None;
    }
    let mut out = Vec::new();
    for (list, sign) in [(num, 1i64), (den, -1)] {
        out.extend(gammas(list, sign));
    }
    let v = simplify(&mul(out));
    if v.free_of_sym("i") {
        return Some(v);
    }
    let (re, im) = crate::complex::split_re_im(&v);
    (numeric::approx(&im).is_none_or(|v| v.abs() < 1e-12)).then(|| simplify(&re))
}

/// Π Γ(z), juntando parejas con Γ(1 + u)·Γ(1 − u) = πu/sen(πu) (y senh con u imaginario).
fn gammas(mut zs: Vec<Expr>, sign: i64) -> Vec<Expr> {
    let mut out = Vec::new();
    while let Some(z) = zs.pop() {
        if z.is_num() {
            out.push(pow(func("gamma", vec![z]), Expr::int(sign)));
            continue;
        }
        // La pareja: z + z' entero.
        let hit = zs.iter().enumerate().find_map(|(i, w)| simplify(&expand(&add(vec![z.clone(), w.clone()]))).as_i64().map(|s| (i, s)));
        match hit {
            Some((i, s)) if (0..=12).contains(&s) => {
                zs.remove(i);
                // Γ(z)·Γ(s − z) = π/sen(πz)·Π_{j<s−1}(j + 1 − z)
                let mut t = vec![reflected_sine(&z)];
                for j in 1..s {
                    t.push(sub(Expr::int(j), z.clone()));
                }
                if s == 0 {
                    t.push(recip(neg(z.clone())));
                }
                out.push(pow(simplify(&mul(t)), Expr::int(sign)));
            }
            _ => out.push(pow(func("gamma", vec![z]), Expr::int(sign))),
        }
    }
    out
}

/// π/sen(πz), con z = n ± i·b escrito con el seno hiperbólico.
fn reflected_sine(z: &Expr) -> Expr {
    let cs = coeffs(&expand(z), &Expr::sym("i"));
    if let Some([re, im]) = cs.as_deref() {
        if let Some(n) = re.as_i64() {
            // sen(π(n + ib)) = (−1)ⁿ·i·senh(πb)
            let s = if n.rem_euclid(2) == 0 { 1 } else { -1 };
            return div(mul(vec![Expr::int(-s), Expr::sym("i"), Expr::pi()]), func("sinh", vec![mul(vec![Expr::pi(), im.clone()])]));
        }
        if let Some(n) = simplify(&sub(re.clone(), Expr::frac(1, 2))).as_i64() {
            let s = if n.rem_euclid(2) == 0 { 1 } else { -1 };
            return div(mul(vec![Expr::int(s), Expr::pi()]), func("cosh", vec![mul(vec![Expr::pi(), im.clone()])]));
        }
    }
    let (n, rest) = match z {
        Expr::Add(v) if v[0].as_i64().is_some() => (v[0].as_i64().unwrap_or(0), sub(z.clone(), v[0].clone())),
        _ => (0, z.clone()),
    };
    let s = if n.rem_euclid(2) == 0 { 1 } else { -1 };
    div(mul(vec![Expr::int(s), Expr::pi()]), func("sin", vec![mul(vec![Expr::pi(), rest])]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gosper_y_zeilberger() {
        let k = |s: &str| simplify(&crate::parse::parse_expr(s).expect("expresión"));
        let t = gosper(&k("k*factorial(k)"), "k").expect("tiene antidiferencia");
        let d = simplify(&sub(subst(&t, &Expr::sym("k"), &Expr::int(6)), subst(&t, &Expr::sym("k"), &Expr::int(5))));
        assert_eq!(d, Expr::int(600));
        // 1/k no la tiene.
        assert!(gosper(&k("1/k"), "k").is_none());
        // Los números de Apéry cumplen una recurrencia de segundo orden.
        let z = telescope(&k("binomial(n,k)^2*binomial(n+k,k)^2"), "k", Some("n"), 2).expect("recurrencia");
        let n = Expr::sym("n");
        let at = |v: i64| z.coefs.iter().map(|c| numeric::approx(&subst(c, &n, &Expr::int(v))).unwrap()).collect::<Vec<_>>();
        let a = [1.0, 5.0, 73.0, 1445.0, 33001.0];
        for v in 0..3 {
            let c = at(v as i64);
            let s = c[0] * a[v] + c[1] * a[v + 1] + c[2] * a[v + 2];
            assert!(s.abs() < 1e-6 * c[2].abs() * a[v + 2], "{c:?}");
        }
    }
}
