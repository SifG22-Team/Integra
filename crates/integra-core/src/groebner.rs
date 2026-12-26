//! Bases de Gröbner y sistemas de ecuaciones polinómicas.
//!
//! La base se calcula con el algoritmo de Buchberger en el orden de grado (el más rápido) y, si
//! hay un número finito de soluciones, se pasa al lexicográfico con FGLM: queda una ecuación en
//! una sola incógnita y las demás se van despejando. Las soluciones salen exactas si las raíces
//! tienen una fórmula corta, y si no, en decimal y afinadas con Newton.

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::expr::Expr;
use crate::factores::factor_mpoly;
use crate::mpoly::{MPoly, Mono};
use crate::num::rat_to_f64;
use crate::numeric;
use crate::poly::Poly;
use crate::reloj::{check, tick};
use crate::simplify::{add, mul, simplify, subst};

/// Términos de mayor a menor en el orden de grado inverso (grevlex).
type Terms = Vec<(Mono, BigInt)>;

fn grevlex(a: &Mono, b: &Mono) -> std::cmp::Ordering {
    let (da, db) = (a.iter().sum::<u32>(), b.iter().sum::<u32>());
    da.cmp(&db).then_with(|| {
        for (x, y) in a.iter().zip(b).rev() {
            if x != y {
                return y.cmp(x);
            }
        }
        std::cmp::Ordering::Equal
    })
}

fn sorted(p: &MPoly) -> Terms {
    let mut v: Terms = p.t.iter().map(|(m, c)| (m.clone(), c.clone())).collect();
    v.sort_by(|a, b| grevlex(&b.0, &a.0));
    primitive(v)
}

fn primitive(mut v: Terms) -> Terms {
    let mut g = BigInt::zero();
    for (_, c) in &v {
        g = g.gcd(c);
        if g.is_one() {
            break;
        }
    }
    if v.first().is_some_and(|t| t.1.is_negative()) {
        g = -g;
    }
    if !g.is_one() && !g.is_zero() {
        for t in &mut v {
            t.1 = &t.1 / &g;
        }
    }
    v
}

fn divides(a: &Mono, b: &Mono) -> bool {
    a.iter().zip(b).all(|(x, y)| x <= y)
}

fn lcm(a: &Mono, b: &Mono) -> Mono {
    a.iter().zip(b).map(|(x, y)| *x.max(y)).collect()
}

/// ka·a − kb·m·b, los dos ordenados.
fn combine(a: &[(Mono, BigInt)], ka: &BigInt, b: &[(Mono, BigInt)], kb: &BigInt, m: &Mono) -> Terms {
    tick();
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    let shift = |t: &(Mono, BigInt)| -> Mono { t.0.iter().zip(m).map(|(x, y)| x + y).collect() };
    let mut next = b.first().map(shift);
    while i < a.len() || next.is_some() {
        let ord = match (&next, a.get(i)) {
            (Some(n), Some(t)) => grevlex(&t.0, n),
            (None, _) => std::cmp::Ordering::Greater,
            (_, None) => std::cmp::Ordering::Less,
        };
        match ord {
            std::cmp::Ordering::Greater => {
                out.push((a[i].0.clone(), &a[i].1 * ka));
                i += 1;
            }
            std::cmp::Ordering::Less => {
                out.push((next.take().expect("hay término"), -(&b[j].1 * kb)));
                j += 1;
                next = b.get(j).map(shift);
            }
            std::cmp::Ordering::Equal => {
                let c = &a[i].1 * ka - &b[j].1 * kb;
                if !c.is_zero() {
                    out.push((a[i].0.clone(), c));
                }
                i += 1;
                j += 1;
                next = b.get(j).map(shift);
            }
        }
    }
    out
}

/// Resto de dividir `f` entre la base (`full`: reduce todos los términos, no solo el primero).
/// Devuelve también el número por el que se ha multiplicado `f`.
fn remainder(f: Terms, g: &[Terms], full: bool) -> (Terms, BigInt) {
    let mut f = f;
    let mut done: Terms = Vec::new();
    let mut factor = BigInt::one();
    while let Some((m, c)) = f.first() {
        match g.iter().filter(|p| !p.is_empty()).find(|p| divides(&p[0].0, m)) {
            Some(p) => {
                let e: Mono = m.iter().zip(&p[0].0).map(|(x, y)| x - y).collect();
                let k = c.gcd(&p[0].1);
                let (ka, kb) = (&p[0].1 / &k, c / &k);
                f = combine(&f, &ka, p, &kb, &e);
                if !ka.is_one() {
                    for t in &mut done {
                        t.1 *= &ka;
                    }
                    factor *= &ka;
                }
            }
            None => {
                if !full {
                    break;
                }
                done.push(f.remove(0));
            }
        }
    }
    done.extend(f);
    (done, factor)
}

/// Base de Gröbner reducida en el orden de grado.
fn buchberger(ps: &[MPoly]) -> Vec<Terms> {
    let mut g: Vec<Terms> = Vec::new();
    let mut pairs: Vec<(usize, usize, Mono)> = Vec::new();
    let mut alive: Vec<bool> = Vec::new();
    let mut queue: Vec<Terms> = ps.iter().filter(|p| !p.is_zero()).map(sorted).collect();
    queue.sort_by(|a, b| grevlex(&a[0].0, &b[0].0));
    queue.reverse();
    loop {
        check();
        let f = match queue.pop() {
            Some(f) => f,
            None => {
                let Some(k) = (0..pairs.len()).min_by(|a, b| grevlex(&pairs[*a].2, &pairs[*b].2)) else { break };
                let (i, j, l) = pairs.swap_remove(k);
                let (p, q) = (&g[i], &g[j]);
                let mi: Mono = l.iter().zip(&p[0].0).map(|(x, y)| x - y).collect();
                let mj: Mono = l.iter().zip(&q[0].0).map(|(x, y)| x - y).collect();
                let k = p[0].1.gcd(&q[0].1);
                let (kp, kq) = (&q[0].1 / &k, &p[0].1 / &k);
                let ps: Terms = p.iter().map(|(m, c)| (m.iter().zip(&mi).map(|(x, y)| x + y).collect(), c.clone())).collect();
                combine(&ps, &kp, q, &kq, &mj)
            }
        };
        let live: Vec<Terms> = g.iter().zip(&alive).filter(|(_, a)| **a).map(|(p, _)| p.clone()).collect();
        let r = primitive(remainder(primitive(f), &live, true).0);
        if r.is_empty() {
            continue;
        }
        if r[0].0.iter().all(|e| *e == 0) {
            return vec![r];
        }
        // Parejas nuevas, con los criterios de Gebauer y Möller.
        let k = g.len();
        let lead = r[0].0.clone();
        pairs.retain(|(i, j, l)| !(divides(&lead, l) && lcm(&g[*i][0].0, &lead) != *l && lcm(&g[*j][0].0, &lead) != *l));
        let mut fresh: Vec<(usize, Mono, bool)> = (0..k).filter(|i| alive[*i]).map(|i| {
            let l = lcm(&g[i][0].0, &lead);
            let coprime = g[i][0].0.iter().zip(&lead).all(|(x, y)| *x == 0 || *y == 0);
            (i, l, coprime)
        }).collect();
        fresh.sort_by(|a, b| grevlex(&a.1, &b.1).then(b.2.cmp(&a.2)));
        let mut kept: Vec<(usize, Mono, bool)> = Vec::new();
        for p in fresh {
            if !kept.iter().any(|q| divides(&q.1, &p.1)) {
                kept.push(p);
            }
        }
        pairs.extend(kept.into_iter().filter(|p| !p.2).map(|(i, l, _)| (i, k, l)));
        for i in 0..k {
            if alive[i] && divides(&lead, &g[i][0].0) {
                alive[i] = false;
            }
        }
        g.push(r);
        alive.push(true);
    }
    // Base reducida
    let mut g: Vec<Terms> = g.into_iter().zip(alive).filter(|(_, a)| *a).map(|(p, _)| p).collect();
    for i in 0..g.len() {
        let p = std::mem::take(&mut g[i]);
        let mut p = p;
        let head = p.remove(0);
        let (tail, k) = remainder(p, &g, true);
        let mut v = vec![(head.0, head.1 * k)];
        v.extend(tail);
        g[i] = primitive(v);
    }
    g.sort_by(|a, b| grevlex(&a[0].0, &b[0].0));
    g
}

fn from_terms(n: usize, t: &Terms) -> MPoly {
    MPoly { n, t: t.iter().cloned().collect() }
}

/// ¿Tiene un número finito de soluciones? (cada incógnita, una potencia como término principal).
fn finite(g: &[Terms], n: usize) -> bool {
    (0..n).all(|i| g.iter().any(|p| p[0].0.iter().enumerate().all(|(j, e)| (j == i) == (*e > 0))))
}

/// Base lexicográfica a partir de la de grado (Faugère, Gianni, Lazard y Mora), si hay un
/// número finito de soluciones: x₀ > x₁ > … > xₙ₋₁.
fn fglm(g: &[Terms], n: usize) -> Option<Vec<MPoly>> {
    use std::collections::BTreeMap;
    type Row = BTreeMap<Mono, BigRational>;
    let normal = |m: &Mono| -> Row {
        let (r, k) = remainder(vec![(m.clone(), BigInt::one())], g, true);
        r.into_iter().map(|(m, c)| (m, BigRational::new(c, k.clone()))).collect()
    };
    let mut basis: Vec<Mono> = Vec::new();
    // Filas ya reducidas: (pivote, forma normal, combinación de monomios de la base).
    let mut rows: Vec<(Mono, Row, Vec<BigRational>)> = Vec::new();
    let mut out: Vec<(Mono, MPoly)> = Vec::new();
    let mut pending: std::collections::BTreeSet<Mono> = [vec![0; n]].into();
    while let Some(m) = pending.pop_first() {
        check();
        if out.iter().any(|(l, _)| divides(l, &m)) {
            continue;
        }
        if basis.len() > 160 {
            return None;
        }
        let mut v = normal(&m);
        let mut comb = vec![BigRational::zero(); basis.len() + 1];
        comb[basis.len()] = BigRational::one();
        for (piv, row, c) in &rows {
            if let Some(k) = v.get(piv).cloned() {
                tick();
                for (mm, a) in row {
                    let e = v.entry(mm.clone()).or_insert_with(BigRational::zero);
                    *e -= a * &k;
                }
                v.retain(|_, a| !a.is_zero());
                for (i, a) in c.iter().enumerate() {
                    comb[i] -= a * &k;
                }
            }
        }
        match v.iter().next_back().map(|(p, a)| (p.clone(), a.clone())) {
            None => {
                // Dependiente: un elemento de la base lexicográfica.
                let den = comb.iter().fold(BigInt::one(), |l, c| l.lcm(c.denom()));
                let mut p = MPoly::zero(n);
                for (c, b) in comb.iter().zip(basis.iter().chain(std::iter::once(&m))) {
                    if !c.is_zero() {
                        p.t.insert(b.clone(), c.numer() * (&den / c.denom()));
                    }
                }
                out.push((m, p.primitive().1));
            }
            Some((piv, a)) => {
                for x in v.values_mut() {
                    *x /= &a;
                }
                for c in &mut comb {
                    *c /= &a;
                }
                basis.push(m.clone());
                rows.push((piv, v, comb));
                for i in 0..n {
                    let mut e = m.clone();
                    e[i] += 1;
                    pending.insert(e);
                }
            }
        }
    }
    Some(out.into_iter().map(|p| p.1).collect())
}

/// Base de Gröbner reducida en el orden lexicográfico (la primera variable, la mayor).
pub fn groebner(ps: &[MPoly]) -> Vec<MPoly> {
    let Some(n) = ps.first().map(|p| p.n) else { return vec![] };
    let g = buchberger(ps);
    if g.len() == 1 && g[0].len() == 1 && g[0][0].0.iter().all(|e| *e == 0) {
        return vec![MPoly::one(n)];
    }
    if finite(&g, n) {
        if let Some(l) = fglm(&g, n) {
            return l;
        }
    }
    lex_buchberger(&g.iter().map(|p| from_terms(n, p)).collect::<Vec<_>>())
}

/// Buchberger directamente en el orden lexicográfico, para los que tienen infinitas soluciones.
fn lex_buchberger(ps: &[MPoly]) -> Vec<MPoly> {
    fn reduce_by(f: &MPoly, g: &[MPoly]) -> MPoly {
        let mut f = f.clone();
        let mut done = MPoly::zero(f.n);
        while let Some((m, c)) = f.lead().map(|(m, c)| (m.clone(), c.clone())) {
            check();
            match g.iter().filter_map(|p| p.lead().map(|l| (p, l))).find(|(_, l)| divides(l.0, &m)) {
                Some((p, (lm, lc))) => {
                    let e: Mono = m.iter().zip(lm).map(|(x, y)| x - y).collect();
                    let k = c.gcd(lc);
                    let (ka, kb) = (lc / &k, &c / &k);
                    f = f.scale(&ka).sub(&p.mul_term(&e, &kb));
                    done = done.scale(&ka);
                }
                None => {
                    f.t.remove(&m);
                    done.t.insert(m, c);
                }
            }
        }
        done.primitive().1
    }
    let mut g: Vec<MPoly> = ps.to_vec();
    let mut pairs: Vec<(usize, usize)> = (0..g.len()).flat_map(|j| (0..j).map(move |i| (i, j))).collect();
    while let Some((i, j)) = pairs.pop() {
        let ((ma, ca), (mb, cb)) = (g[i].lead().expect("no es nulo"), g[j].lead().expect("no es nulo"));
        if ma.iter().zip(mb).all(|(x, y)| *x == 0 || *y == 0) {
            continue;
        }
        let l = lcm(ma, mb);
        let k = ca.gcd(cb);
        let ea: Mono = l.iter().zip(ma).map(|(x, y)| x - y).collect();
        let eb: Mono = l.iter().zip(mb).map(|(x, y)| x - y).collect();
        let s = g[i].mul_term(&ea, &(cb / &k)).sub(&g[j].mul_term(&eb, &(ca / &k)));
        let r = reduce_by(&s, &g);
        if !r.is_zero() {
            pairs.extend((0..g.len()).map(|i| (i, g.len())));
            g.push(r);
        }
    }
    // Reducida
    let mut i = 0;
    while i < g.len() {
        let l = g[i].lead().expect("no es nulo").0.clone();
        if g.iter().enumerate().any(|(j, p)| j != i && p.lead().is_some_and(|m| divides(m.0, &l) && (*m.0 != l || j < i))) {
            g.remove(i);
        } else {
            i += 1;
        }
    }
    for i in 0..g.len() {
        let p = std::mem::replace(&mut g[i], MPoly::zero(ps[0].n));
        g[i] = reduce_by(&p, &g);
    }
    g.sort_by(|a, b| a.lead().map(|l| l.0).cmp(&b.lead().map(|l| l.0)));
    g
}

// ---------------------------------------------------------------------------
// Sistemas
// ---------------------------------------------------------------------------

/// Una solución: un valor por incógnita, y si es exacta.
#[derive(Clone, Debug)]
pub struct Solution {
    pub values: Vec<Expr>,
    pub exact: bool,
}

type C = (f64, f64);

fn cmul(a: C, b: C) -> C {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn cdiv(a: C, b: C) -> C {
    let d = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
}

fn cabs(a: C) -> f64 {
    a.0.hypot(a.1)
}

fn ceval(p: &MPoly, v: &[C]) -> C {
    let mut s = (0.0, 0.0);
    for (m, c) in &p.t {
        let mut t = (rat_to_f64(&BigRational::from_integer(c.clone())), 0.0);
        for (e, x) in m.iter().zip(v) {
            for _ in 0..*e {
                t = cmul(t, *x);
            }
        }
        s = (s.0 + t.0, s.1 + t.1);
    }
    s
}

/// Soluciones de un sistema polinómico con coeficientes racionales. `None` si tiene infinitas
/// (o demasiadas); una lista vacía, si no tiene ninguna.
pub fn solve(ps: &[MPoly]) -> Option<Vec<Solution>> {
    let n = ps.first()?.n;
    let g = buchberger(ps);
    if g.iter().any(|p| p.len() == 1 && p[0].0.iter().all(|e| *e == 0)) {
        return Some(vec![]);
    }
    if !finite(&g, n) {
        return None;
    }
    let mut out = Vec::new();
    components(&g, n, 0, ps, &mut out)?;
    // Repetidas (la misma por dos caminos): fuera.
    let mut unique: Vec<Solution> = Vec::new();
    for s in out {
        let v: Vec<Option<C>> = s.values.iter().map(complex_value).collect();
        let same = |t: &Solution| t.values.iter().zip(&v).all(|(a, b)| match (complex_value(a), b) {
            (Some(a), Some(b)) => cabs((a.0 - b.0, a.1 - b.1)) < 1e-9 * (1.0 + cabs(*b)),
            _ => false,
        });
        match unique.iter_mut().find(|t| same(t)) {
            Some(t) => {
                if s.exact && !t.exact {
                    *t = s;
                }
            }
            None => unique.push(s),
        }
    }
    Some(unique)
}

fn complex_value(e: &Expr) -> Option<C> {
    numeric::approx(e).map(|v| (v, 0.0)).or_else(|| crate::complex::eval_complex_f64(e))
}

/// Parte el sistema en trozos: si un polinomio de la base se factoriza, cada factor da un
/// sistema más sencillo.
fn components(g: &[Terms], n: usize, depth: u32, original: &[MPoly], out: &mut Vec<Solution>) -> Option<()> {
    if g.iter().any(|p| p.len() == 1 && p[0].0.iter().all(|e| *e == 0)) {
        return Some(());
    }
    let polys: Vec<MPoly> = g.iter().map(|p| from_terms(n, p)).collect();
    let lex = if depth < 12 { fglm(g, n)? } else { vec![] };
    for p in lex.iter().chain(&polys) {
        let fs = factor_mpoly(p);
        if fs.len() > 1 || fs.first().is_some_and(|f| f.1 > 1) {
            for (f, _) in fs {
                let mut next = polys.clone();
                next.push(f);
                components(&buchberger(&next), n, depth + 1, original, out)?;
            }
            return Some(());
        }
    }
    let lex = if lex.is_empty() { fglm(g, n)? } else { lex };
    triangular(&lex, n, original, out)
}

/// Resuelve de abajo arriba una base lexicográfica que ya no se parte.
fn triangular(g: &[MPoly], n: usize, original: &[MPoly], out: &mut Vec<Solution>) -> Option<()> {
    let last = n - 1;
    let u = g.iter().find(|p| p.used() == [last])?;
    let coeffs: Vec<BigRational> = u.coeffs_in(last).iter().map(|c| BigRational::from_integer(c.as_const().unwrap_or_default())).collect();
    let up = Poly::new(coeffs);
    // Forma de «shape lemma»: las demás incógnitas, despejadas en función de la última.
    let solved: Option<Vec<MPoly>> = (0..last).map(|i| g.iter().find(|p| p.degree(i) == 1 && p.used().iter().all(|j| *j == i || *j == last) && p.coeffs_in(i)[1].is_const()).cloned()).collect();
    let short = up.degree() <= 2 || (up.degree() == 4 && up.c[1].is_zero() && up.c[3].is_zero()) || (1..up.degree()).all(|k| up.c[k].is_zero());
    if let (Some(rest), true) = (&solved, short) {
        let t = Expr::sym("§z");
        let roots = crate::solve::solve_one(&up.to_expr(&t), "§z").ok().filter(|r| !r.approximate && r.values.len() == up.degree());
        if let Some(roots) = roots {
            for r in roots.values {
                let mut values: Vec<Expr> = rest
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let cs = p.coeffs_in(i);
                        let (Some(k), c0) = (cs[1].as_const(), &cs[0]) else { return Expr::und() };
                        let vars: Vec<Expr> = (0..n).map(|j| if j == last { t.clone() } else { Expr::int(0) }).collect();
                        let e = mul(vec![Expr::Num(crate::num::Num::rat(BigInt::from(-1), k)), c0.to_expr(&vars)]);
                        simplify(&crate::poly::expand(&subst(&e, &t, &r)))
                    })
                    .collect();
                values.push(r);
                out.push(Solution { values, exact: true });
            }
            return Some(());
        }
    }
    if let Some(sols) = exact_triangular(g, n, &up) {
        out.extend(sols);
        return Some(());
    }
    // En decimal: raíces de la última ecuación y, hacia arriba, la de menor grado que sirva.
    let cf: Vec<f64> = up.c.iter().map(rat_to_f64).collect();
    let mut partial: Vec<Vec<C>> = numeric::poly_roots(&cf).into_iter().map(|r| { let mut v = vec![(0.0, 0.0); n]; v[last] = r; v }).collect();
    for i in (0..last).rev() {
        let mut cands: Vec<&MPoly> = g.iter().filter(|p| p.uses(i) && p.used().iter().all(|j| *j >= i)).collect();
        cands.sort_by_key(|p| p.degree(i));
        let mut next = Vec::new();
        for v in partial {
            let p = cands.iter().find_map(|p| {
                let cs: Vec<C> = p.coeffs_in(i).iter().map(|c| ceval(c, &v)).collect();
                let size = cs.iter().map(|c| cabs(*c)).fold(0.0, f64::max);
                cs.last().is_some_and(|l| cabs(*l) > 1e-9 * size).then_some(cs)
            })?;
            for r in complex_roots(&p) {
                let mut w = v.clone();
                w[i] = r;
                next.push(w);
            }
        }
        partial = next;
        if partial.len() > 400 {
            return None;
        }
    }
    for v in partial {
        let v = polish(original, v);
        let clean = |x: f64| if (x - x.round()).abs() < 1e-12 * (1.0 + x.abs()) { x.round() } else { x };
        let values = v
            .iter()
            .map(|(re, im)| {
                let (re, im) = (clean(*re), clean(*im));
                if im == 0.0 || im.abs() < 1e-11 * (1.0 + re.abs()) {
                    Expr::float(re)
                } else {
                    add(vec![Expr::float(re), mul(vec![Expr::float(im), Expr::sym("i")])])
                }
            })
            .collect();
        out.push(Solution { values, exact: false });
    }
    Some(())
}

/// ¿Lleva la raíz de un número complejo? (mejor en decimal que con √(−3/8 − 3√3·i/8)).
fn complex_radical(e: &Expr) -> bool {
    match e {
        Expr::Pow(b, k) if !k.is_integer() => !b.free_of_sym("i") || complex_radical(b),
        _ => e.operands().into_iter().any(complex_radical),
    }
}

/// De abajo arriba con raíces exactas, mientras cada paso sea de grado 1 o 2.
fn exact_triangular(g: &[MPoly], n: usize, up: &Poly) -> Option<Vec<Solution>> {
    let last = n - 1;
    if up.degree() > 4 {
        return None;
    }
    let roots = |e: &Expr, degree: usize| {
        crate::solve::solve_one(e, "§z").ok().filter(|r| !r.approximate && r.values.len() == degree && !r.values.iter().any(|v| complex_radical(v) || crate::text::linear(v).len() > 90))
    };
    let t = Expr::sym("§z");
    let mut partial: Vec<Vec<Expr>> = roots(&up.to_expr(&t), up.degree())?.values.into_iter().map(|r| { let mut v = vec![Expr::int(0); n]; v[last] = r; v }).collect();
    for i in (0..last).rev() {
        let mut cands: Vec<&MPoly> = g.iter().filter(|p| p.uses(i) && p.used().iter().all(|j| *j >= i)).collect();
        cands.sort_by_key(|p| p.degree(i));
        let mut next = Vec::new();
        for v in partial {
            let cs = cands.iter().find_map(|p| {
                let cs: Vec<Expr> = p.coeffs_in(i).iter().map(|c| simplify(&crate::poly::expand(&c.to_expr(&v)))).collect();
                cs.last().and_then(complex_value).is_some_and(|l| cabs(l) > 1e-9).then_some(cs)
            })?;
            let d = cs.len() - 1;
            if d > 2 {
                return None;
            }
            let e = add(cs.into_iter().enumerate().map(|(k, c)| mul(vec![c, crate::simplify::pow(t.clone(), Expr::int(k as i64))])).collect());
            let mut rs = roots(&e, d).or_else(|| roots(&e, 1))?.values;
            rs.dedup();
            for r in rs {
                let mut w = v.clone();
                w[i] = r;
                next.push(w);
            }
        }
        partial = next;
    }
    Some(partial.into_iter().map(|values| Solution { values, exact: true }).collect())
}

/// Raíces de un polinomio complejo (Durand–Kerner).
fn complex_roots(c: &[C]) -> Vec<C> {
    let mut c = c.to_vec();
    while c.last().is_some_and(|l| cabs(*l) == 0.0) {
        c.pop();
    }
    let d = c.len().saturating_sub(1);
    if d == 0 {
        return vec![];
    }
    let lead = c[d];
    let c: Vec<C> = c.iter().map(|a| cdiv(*a, lead)).collect();
    if d == 1 {
        return vec![(-c[0].0, -c[0].1)];
    }
    let radius = 1.0 + c[..d].iter().map(|a| cabs(*a)).fold(0.0, f64::max);
    let mut z: Vec<C> = (0..d).map(|k| { let t = 0.4 + 2.0 * std::f64::consts::PI * k as f64 / d as f64; (radius * 0.5 * t.cos(), radius * 0.5 * t.sin()) }).collect();
    for _ in 0..500 {
        let mut change = 0.0f64;
        for i in 0..d {
            let mut v = (1.0, 0.0);
            for a in c[..d].iter().rev() {
                v = cmul(v, z[i]);
                v = (v.0 + a.0, v.1 + a.1);
            }
            let q = (0..d).filter(|j| *j != i).fold((1.0, 0.0), |q, j| cmul(q, (z[i].0 - z[j].0, z[i].1 - z[j].1)));
            if cabs(q) == 0.0 {
                z[i].0 += 1e-6;
                continue;
            }
            let s = cdiv(v, q);
            z[i] = (z[i].0 - s.0, z[i].1 - s.1);
            change = change.max(cabs(s));
        }
        if change < 1e-15 * radius {
            break;
        }
    }
    z
}

/// Unos pasos de Newton con las ecuaciones de partida.
fn polish(ps: &[MPoly], mut v: Vec<C>) -> Vec<C> {
    let n = v.len();
    if ps.len() != n {
        return v;
    }
    let jac: Vec<Vec<MPoly>> = ps.iter().map(|p| (0..n).map(|i| p.derivative(i)).collect()).collect();
    for _ in 0..4 {
        let mut a: Vec<Vec<C>> = jac.iter().zip(ps).map(|(row, p)| { let mut r: Vec<C> = row.iter().map(|q| ceval(q, &v)).collect(); r.push(ceval(p, &v)); r }).collect();
        for k in 0..n {
            let Some(piv) = (k..n).max_by(|x, y| cabs(a[*x][k]).total_cmp(&cabs(a[*y][k]))) else { return v };
            if cabs(a[piv][k]) < 1e-9 {
                return v; // solución múltiple: Newton no ayuda
            }
            a.swap(k, piv);
            for i in 0..n {
                if i != k {
                    let f = cdiv(a[i][k], a[k][k]);
                    let pivot = a[k].clone();
                    for (x, y) in a[i].iter_mut().zip(&pivot).take(n + 1).skip(k) {
                        let s = cmul(f, *y);
                        *x = (x.0 - s.0, x.1 - s.1);
                    }
                }
            }
        }
        for k in 0..n {
            let d = cdiv(a[k][n], a[k][k]);
            v[k] = (v[k].0 - d.0, v[k].1 - d.1);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpoly::tests::mp;

    #[test]
    fn bases_conocidas() {
        let v = ["x", "y"];
        // {x² − y, x³ − x}: forma triangular
        let g = groebner(&[mp("x^2 - y", &v), mp("x^3 - x", &v)]);
        assert!(g.contains(&mp("y^2 - y", &v)), "{g:?}");
        // La cúbica alabeada, con infinitas soluciones
        let w = ["t", "x", "y", "z"];
        let g = groebner(&[mp("x - t", &w), mp("y - t^2", &w), mp("z - t^3", &w)]);
        assert!(g.contains(&mp("y^3 - z^2", &w)), "{g:?}");
        // Incompatible
        assert_eq!(groebner(&[mp("x*y - 1", &v), mp("x", &v)]), vec![MPoly::one(2)]);
    }

    #[test]
    fn sistemas_con_todas_sus_soluciones() {
        let v = ["x", "y", "z"];
        let count = |ps: &[&str]| {
            let ps: Vec<MPoly> = ps.iter().map(|s| mp(s, &v)).collect();
            let s = solve(&ps).expect("número finito de soluciones");
            for t in &s {
                let c: Vec<C> = t.values.iter().map(|e| complex_value(e).expect("un número")).collect();
                for p in &ps {
                    assert!(cabs(ceval(p, &c)) < 1e-8, "{t:?}");
                }
            }
            s.len()
        };
        assert_eq!(count(&["x*y + z - 5", "y*z + x - 5", "x*z + y - 5"]), 5);
        assert_eq!(count(&["x^2 + y^2 + z^2 - 14", "x + y + z - 6", "x*y*z - 6"]), 6);
        // «cyclic-3» y Katsura-3
        assert_eq!(count(&["x + y + z", "x*y + y*z + z*x", "x*y*z - 1"]), 6);
        assert_eq!(count(&["x + 2*y + 2*z - 1", "x^2 + 2*y^2 + 2*z^2 - x", "2*x*y + 2*y*z - y"]), 4);
        assert_eq!(count(&["x^3 + y + z - 1", "x + y^3 + z - 1", "x + y + z^3 - 1"]), 27);
    }
}
