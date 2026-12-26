//! Polinomios en varias variables con coeficientes enteros, guardados solo con sus términos
//! no nulos. Es la base de lo que no cabe en una variable: máximo común divisor de verdad,
//! factorización (`factores`), bases de Gröbner (`groebner`) y el integrador (`primitivas`).
//!
//! Los términos van en un `BTreeMap` de exponentes a coeficiente: el orden de los vectores es
//! el lexicográfico, así que el último es el término principal.

use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::expr::Expr;
use crate::num::Num;
use crate::reloj::tick;
use crate::simplify::{add, mul, pow};

pub type Mono = Vec<u32>;

#[derive(Clone, Debug, PartialEq)]
pub struct MPoly {
    /// Número de variables.
    pub n: usize,
    pub t: BTreeMap<Mono, BigInt>,
}

impl MPoly {
    pub fn zero(n: usize) -> MPoly {
        MPoly { n, t: BTreeMap::new() }
    }

    pub fn constant(n: usize, c: BigInt) -> MPoly {
        let mut p = MPoly::zero(n);
        if !c.is_zero() {
            p.t.insert(vec![0; n], c);
        }
        p
    }

    pub fn one(n: usize) -> MPoly {
        MPoly::constant(n, BigInt::one())
    }

    pub fn var(n: usize, i: usize) -> MPoly {
        let mut m = vec![0; n];
        m[i] = 1;
        MPoly::term(n, m, BigInt::one())
    }

    pub fn term(n: usize, m: Mono, c: BigInt) -> MPoly {
        let mut p = MPoly::zero(n);
        if !c.is_zero() {
            p.t.insert(m, c);
        }
        p
    }

    pub fn is_zero(&self) -> bool {
        self.t.is_empty()
    }

    /// El número, si no tiene variables.
    pub fn as_const(&self) -> Option<BigInt> {
        match self.t.len() {
            0 => Some(BigInt::zero()),
            1 => self.t.iter().next().filter(|(m, _)| m.iter().all(|e| *e == 0)).map(|(_, c)| c.clone()),
            _ => None,
        }
    }

    pub fn is_const(&self) -> bool {
        self.t.is_empty() || (self.t.len() == 1 && self.t.keys().all(|m| m.iter().all(|e| *e == 0)))
    }

    pub fn is_one(&self) -> bool {
        self.as_const().is_some_and(|c| c.is_one())
    }

    fn put(&mut self, m: Mono, c: BigInt) {
        use std::collections::btree_map::Entry;
        match self.t.entry(m) {
            Entry::Vacant(v) => {
                if !c.is_zero() {
                    v.insert(c);
                }
            }
            Entry::Occupied(mut o) => {
                *o.get_mut() += c;
                if o.get().is_zero() {
                    o.remove();
                }
            }
        }
    }

    pub fn add(&self, o: &MPoly) -> MPoly {
        let (mut r, small) = if self.t.len() >= o.t.len() { (self.clone(), o) } else { (o.clone(), self) };
        for (m, c) in &small.t {
            r.put(m.clone(), c.clone());
        }
        r
    }

    pub fn neg(&self) -> MPoly {
        MPoly { n: self.n, t: self.t.iter().map(|(m, c)| (m.clone(), -c)).collect() }
    }

    pub fn sub(&self, o: &MPoly) -> MPoly {
        let mut r = self.clone();
        for (m, c) in &o.t {
            r.put(m.clone(), -c);
        }
        r
    }

    pub fn scale(&self, k: &BigInt) -> MPoly {
        if k.is_zero() {
            return MPoly::zero(self.n);
        }
        MPoly { n: self.n, t: self.t.iter().map(|(m, c)| (m.clone(), c * k)).collect() }
    }

    pub fn mul(&self, o: &MPoly) -> MPoly {
        let mut r = MPoly::zero(self.n);
        for (a, ca) in &self.t {
            tick();
            for (b, cb) in &o.t {
                r.put(a.iter().zip(b).map(|(x, y)| x + y).collect(), ca * cb);
            }
        }
        r
    }

    pub fn mul_term(&self, m: &[u32], c: &BigInt) -> MPoly {
        MPoly { n: self.n, t: self.t.iter().map(|(a, k)| (a.iter().zip(m).map(|(x, y)| x + y).collect(), k * c)).collect() }
    }

    pub fn pow(&self, k: u32) -> MPoly {
        let mut r = MPoly::one(self.n);
        for _ in 0..k {
            r = r.mul(self);
        }
        r
    }

    pub fn degree(&self, i: usize) -> u32 {
        self.t.keys().map(|m| m[i]).max().unwrap_or(0)
    }

    pub fn total_degree(&self) -> u32 {
        self.t.keys().map(|m| m.iter().sum()).max().unwrap_or(0)
    }

    pub fn uses(&self, i: usize) -> bool {
        self.t.keys().any(|m| m[i] > 0)
    }

    /// Variables que aparecen.
    pub fn used(&self) -> Vec<usize> {
        (0..self.n).filter(|i| self.uses(*i)).collect()
    }

    /// Término principal en el orden lexicográfico.
    pub fn lead(&self) -> Option<(&Mono, &BigInt)> {
        self.t.iter().next_back()
    }

    pub fn max_norm(&self) -> BigInt {
        self.t.values().map(|c| c.abs()).max().unwrap_or_default()
    }

    /// Máximo común divisor de los coeficientes (positivo).
    pub fn content(&self) -> BigInt {
        let mut g = BigInt::zero();
        for c in self.t.values() {
            g = g.gcd(c);
            if g.is_one() {
                break;
            }
        }
        g
    }

    pub fn div_int(&self, k: &BigInt) -> MPoly {
        MPoly { n: self.n, t: self.t.iter().map(|(m, c)| (m.clone(), c / k)).collect() }
    }

    /// Contenido (con el signo del término principal) y parte primitiva.
    pub fn primitive(&self) -> (BigInt, MPoly) {
        let Some((_, l)) = self.lead() else { return (BigInt::zero(), self.clone()) };
        let mut g = self.content();
        if l.is_negative() {
            g = -g;
        }
        let p = if g.is_one() { self.clone() } else { self.div_int(&g) };
        (g, p)
    }

    pub fn derivative(&self, i: usize) -> MPoly {
        let mut r = MPoly::zero(self.n);
        for (m, c) in &self.t {
            if m[i] > 0 {
                let mut d = m.clone();
                d[i] -= 1;
                r.put(d, c * BigInt::from(m[i]));
            }
        }
        r
    }

    /// Coeficientes como polinomio en la variable `i` (de menor a mayor grado).
    pub fn coeffs_in(&self, i: usize) -> Vec<MPoly> {
        let mut out = vec![MPoly::zero(self.n); self.degree(i) as usize + 1];
        for (m, c) in &self.t {
            let mut d = m.clone();
            let k = std::mem::take(&mut d[i]) as usize;
            out[k].t.insert(d, c.clone());
        }
        out
    }

    pub fn from_coeffs(n: usize, i: usize, cs: &[MPoly]) -> MPoly {
        let mut r = MPoly::zero(n);
        for (k, c) in cs.iter().enumerate() {
            for (m, a) in &c.t {
                let mut d = m.clone();
                d[i] += k as u32;
                r.put(d, a.clone());
            }
        }
        r
    }

    /// Sustituye la variable `i` por un entero.
    pub fn eval_int(&self, i: usize, v: &BigInt) -> MPoly {
        let mut powers = vec![BigInt::one()];
        for _ in 0..self.degree(i) {
            powers.push(powers.last().expect("no está vacío") * v);
        }
        let mut r = MPoly::zero(self.n);
        for (m, c) in &self.t {
            let mut d = m.clone();
            let k = std::mem::take(&mut d[i]) as usize;
            r.put(d, c * &powers[k]);
        }
        r
    }

    /// Sustituye la variable `i` por otro polinomio.
    pub fn compose(&self, i: usize, q: &MPoly) -> MPoly {
        let mut r = MPoly::zero(self.n);
        for c in self.coeffs_in(i).iter().rev() {
            r = r.mul(q).add(c);
        }
        r
    }

    /// Cociente si la división es exacta (también en los coeficientes).
    pub fn div_exact(&self, d: &MPoly) -> Option<MPoly> {
        let (dm, dc) = d.lead()?;
        let (dm, dc) = (dm.clone(), dc.clone());
        if let Some(k) = d.as_const() {
            return self.t.values().all(|c| (c % &k).is_zero()).then(|| self.div_int(&k));
        }
        if self.is_zero() {
            return Some(self.clone());
        }
        if (0..self.n).any(|i| self.degree(i) < d.degree(i)) {
            return None;
        }
        let mut r = self.clone();
        let mut q = MPoly::zero(self.n);
        while let Some((m, c)) = r.lead() {
            tick();
            if m.iter().zip(&dm).any(|(a, b)| a < b) {
                return None;
            }
            let (k, rest) = c.div_rem(&dc);
            if !rest.is_zero() {
                return None;
            }
            let e: Mono = m.iter().zip(&dm).map(|(a, b)| a - b).collect();
            for (a, ca) in &d.t {
                r.put(a.iter().zip(&e).map(|(x, y)| x + y).collect(), -(ca * &k));
            }
            q.t.insert(e, k);
        }
        Some(q)
    }

    /// Máximo común divisor (con el coeficiente principal positivo).
    pub fn gcd(&self, o: &MPoly) -> MPoly {
        if self.is_zero() {
            return if o.lead().is_some_and(|l| l.1.is_negative()) { o.neg() } else { o.clone() };
        }
        if o.is_zero() {
            return o.gcd(self);
        }
        let (ca, a) = self.primitive();
        let (cb, b) = o.primitive();
        let c = ca.gcd(&cb);
        if a.is_const() || b.is_const() {
            return MPoly::constant(self.n, c);
        }
        if a == b {
            return a.scale(&c);
        }
        // Monomio común: fuera, para que los grados sean pequeños.
        let low = |p: &MPoly| -> Mono { (0..p.n).map(|i| p.t.keys().map(|m| m[i]).min().unwrap_or(0)).collect() };
        let (la, lb) = (low(&a), low(&b));
        let shift = |p: &MPoly, l: &Mono| MPoly { n: p.n, t: p.t.iter().map(|(m, k)| (m.iter().zip(l).map(|(x, y)| x - y).collect(), k.clone())).collect() };
        let (a, b) = (shift(&a, &la), shift(&b, &lb));
        let common: Mono = la.iter().zip(&lb).map(|(x, y)| *x.min(y)).collect();
        // Una variable que solo está en uno no puede estar en el máximo común divisor.
        let (a, b) = (strip_foreign(&a, &b), strip_foreign(&b, &a));
        let g = if a.is_const() || b.is_const() {
            MPoly::one(self.n)
        } else {
            let (a, b) = (a.primitive().1, b.primitive().1);
            heuristic_gcd(&a, &b).unwrap_or_else(|| euclid_gcd(&a, &b))
        };
        g.primitive().1.mul_term(&common, &c)
    }

    pub fn lcm(&self, o: &MPoly) -> MPoly {
        if self.is_zero() || o.is_zero() {
            return MPoly::zero(self.n);
        }
        let g = self.gcd(o);
        self.div_exact(&g).unwrap_or_else(|| self.clone()).mul(o)
    }

    /// Factores sin cuadrados y su multiplicidad (algoritmo de Yun en la variable `x`; el
    /// polinomio no puede tener factores sin `x`).
    pub fn square_free(&self, x: usize) -> Vec<(MPoly, u32)> {
        let mut out = Vec::new();
        let d = self.derivative(x);
        let g = self.gcd(&d);
        let (Some(mut b), Some(c)) = (self.div_exact(&g), d.div_exact(&g)) else { return vec![(self.clone(), 1)] };
        let mut dd = c.sub(&b.derivative(x));
        let mut k = 1;
        while !b.is_const() {
            let a = b.gcd(&dd);
            let (Some(nb), Some(nc)) = (b.div_exact(&a), dd.div_exact(&a)) else { return vec![(self.clone(), 1)] };
            if !a.is_const() {
                out.push((a, k));
            }
            dd = nc.sub(&nb.derivative(x));
            b = nb;
            k += 1;
        }
        out
    }

    pub fn to_expr(&self, vars: &[Expr]) -> Expr {
        add(self
            .t
            .iter()
            .map(|(m, c)| {
                let mut f = vec![Expr::Num(Num::big(c.clone()))];
                f.extend(m.iter().zip(vars).filter(|(e, _)| **e > 0).map(|(e, v)| pow(v.clone(), Expr::int(*e as i64))));
                mul(f)
            })
            .collect())
    }

    /// `e` como cociente de polinomios en `vars` (símbolos), si lo es, ya reducido.
    pub fn fraction(e: &Expr, vars: &[String]) -> Option<(MPoly, MPoly)> {
        let n = vars.len();
        Some(match e {
            Expr::Num(Num::Rat(r)) => (MPoly::constant(n, r.numer().clone()), MPoly::constant(n, r.denom().clone())),
            Expr::Sym(s) => (MPoly::var(n, vars.iter().position(|v| v == s)?), MPoly::one(n)),
            Expr::Add(v) => {
                let mut acc = (MPoly::zero(n), MPoly::one(n));
                for u in v {
                    let (a, b) = MPoly::fraction(u, vars)?;
                    acc = if acc.1 == b {
                        (acc.0.add(&a), b)
                    } else {
                        let g = acc.1.gcd(&b);
                        let (p, q) = (b.div_exact(&g)?, acc.1.div_exact(&g)?);
                        (acc.0.mul(&p).add(&a.mul(&q)), acc.1.mul(&p))
                    };
                }
                reduce(acc.0, acc.1)
            }
            Expr::Mul(v) => {
                let mut acc = (MPoly::one(n), MPoly::one(n));
                for u in v {
                    let (a, b) = MPoly::fraction(u, vars)?;
                    acc = (acc.0.mul(&a), acc.1.mul(&b));
                }
                reduce(acc.0, acc.1)
            }
            Expr::Pow(b, k) => {
                let k = k.as_i64().filter(|k| k.abs() <= 400)?;
                let (a, b) = MPoly::fraction(b, vars)?;
                let p = (a.pow(k.unsigned_abs() as u32), b.pow(k.unsigned_abs() as u32));
                if k < 0 {
                    if p.0.is_zero() {
                        return None;
                    }
                    if p.0.lead().is_some_and(|l| l.1.is_negative()) {
                        (p.1.neg(), p.0.neg())
                    } else {
                        (p.1, p.0)
                    }
                } else {
                    p
                }
            }
            _ => return None,
        })
    }

    /// `e` como polinomio en `vars`: un racional por un polinomio primitivo.
    pub fn from_expr(e: &Expr, vars: &[String]) -> Option<(BigRational, MPoly)> {
        let (a, b) = MPoly::fraction(e, vars)?;
        let d = b.as_const()?;
        let (c, p) = a.primitive();
        Some((BigRational::new(c, d), p))
    }
}

/// n/d sin factores comunes y con el denominador positivo.
pub fn reduce(n: MPoly, d: MPoly) -> (MPoly, MPoly) {
    let nv = n.n;
    if n.is_zero() {
        return (n, MPoly::one(nv));
    }
    if d.is_one() {
        return (n, d);
    }
    let g = n.gcd(&d);
    let (mut a, mut b) = if g.is_one() { (n, d) } else { (n.div_exact(&g).unwrap_or(n), d.div_exact(&g).unwrap_or(d)) };
    if b.lead().is_some_and(|l| l.1.is_negative()) {
        a = a.neg();
        b = b.neg();
    }
    (a, b)
}

/// Quita de `a` las variables que no están en `b`: el máximo común divisor de los dos divide a
/// cada coeficiente respecto de ellas.
fn strip_foreign(a: &MPoly, b: &MPoly) -> MPoly {
    let mut p = a.clone();
    for i in 0..a.n {
        if p.uses(i) && !b.uses(i) {
            let mut g = MPoly::zero(a.n);
            for c in p.coeffs_in(i) {
                g = g.gcd(&c);
                if g.is_const() && !g.is_zero() {
                    return MPoly::one(a.n);
                }
            }
            p = g;
        }
    }
    p
}

/// Máximo común divisor heurístico (Char, Geddes y Gonnet): se cambia una variable por un
/// entero grande, se calcula ahí y se deshace el cambio. Si sale algo que divide a los dos, es
/// el bueno.
fn heuristic_gcd(a: &MPoly, b: &MPoly) -> Option<MPoly> {
    let Some(x) = (0..a.n).find(|i| a.uses(*i) || b.uses(*i)) else {
        return Some(MPoly::constant(a.n, a.as_const()?.gcd(&b.as_const()?)));
    };
    let (na, nb) = (a.max_norm(), b.max_norm());
    let mut xi: BigInt = na.min(nb) * 2 + 29;
    let deg = a.degree(x).max(b.degree(x)) as u64;
    for _ in 0..6 {
        if xi.bits() * deg > 60_000 {
            return None;
        }
        let (ea, eb) = (a.eval_int(x, &xi), b.eval_int(x, &xi));
        if !ea.is_zero() && !eb.is_zero() {
            let (ca, cb) = (ea.content(), eb.content());
            let c = ca.gcd(&cb);
            let h = heuristic_gcd(&ea.div_int(&ca), &eb.div_int(&cb))?.scale(&c);
            let g = undo_eval(&h, x, &xi).primitive().1;
            if a.div_exact(&g).is_some() && b.div_exact(&g).is_some() {
                return Some(g);
            }
        }
        let r: BigInt = xi.sqrt().sqrt();
        xi = xi * 73_794 * r / 27_011;
    }
    None
}

/// Escribe `h` en base `xi` (cifras entre −xi/2 y xi/2): los coeficientes en la variable `x`.
fn undo_eval(h: &MPoly, x: usize, xi: &BigInt) -> MPoly {
    let half = xi / 2;
    let mut r = MPoly::zero(h.n);
    let mut h = h.clone();
    let mut k = 0;
    while !h.is_zero() {
        let mut digit = MPoly::zero(h.n);
        for (m, c) in &h.t {
            let mut d = c.mod_floor(xi);
            if d > half {
                d -= xi;
            }
            if !d.is_zero() {
                digit.t.insert(m.clone(), d);
            }
        }
        h = h.sub(&digit).div_int(xi);
        for (m, c) in digit.t {
            let mut d = m;
            d[x] = k;
            r.t.insert(d, c);
        }
        k += 1;
    }
    r
}

/// Contenido respecto de una variable: el máximo común divisor de sus coeficientes.
pub fn content_in(p: &MPoly, x: usize) -> MPoly {
    let mut g = MPoly::zero(p.n);
    let mut cs = p.coeffs_in(x);
    cs.sort_by_key(|c| c.t.len());
    for c in cs.iter().filter(|c| !c.is_zero()) {
        g = g.gcd(c);
        if g.is_const() {
            break;
        }
    }
    g
}

/// Euclides con restos primitivos: siempre acaba, pero es más lento.
fn euclid_gcd(a: &MPoly, b: &MPoly) -> MPoly {
    let Some(x) = (0..a.n).find(|i| a.uses(*i) && b.uses(*i)) else { return MPoly::one(a.n) };
    let (ca, cb) = (content_in(a, x), content_in(b, x));
    let c = ca.gcd(&cb);
    let (mut p, mut q) = (a.div_exact(&ca).unwrap_or_else(|| a.clone()), b.div_exact(&cb).unwrap_or_else(|| b.clone()));
    if p.degree(x) < q.degree(x) {
        std::mem::swap(&mut p, &mut q);
    }
    while !q.is_zero() && q.degree(x) > 0 {
        let r = pseudo_rem(&p, &q, x);
        p = q;
        q = if r.is_zero() {
            r
        } else {
            let k = content_in(&r, x);
            r.div_exact(&k).unwrap_or(r)
        };
    }
    if q.is_zero() {
        p.mul(&c)
    } else {
        c
    }
}

pub fn pseudo_rem(a: &MPoly, b: &MPoly, x: usize) -> MPoly {
    let db = b.degree(x);
    let lb = b.coeffs_in(x).pop().expect("siempre hay un coeficiente");
    let mut r = a.clone();
    while !r.is_zero() && r.degree(x) >= db {
        let lr = r.coeffs_in(x).pop().expect("siempre hay un coeficiente");
        let mut m = vec![0; a.n];
        m[x] = r.degree(x) - db;
        r = r.mul(&lb).sub(&b.mul(&lr).mul_term(&m, &BigInt::one()));
    }
    r
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn mp(s: &str, vars: &[&str]) -> MPoly {
        let v: Vec<String> = vars.iter().map(|s| s.to_string()).collect();
        let e = crate::simplify::simplify(&crate::parse::parse_expr(s).expect(s));
        MPoly::from_expr(&e, &v).expect(s).1
    }

    #[test]
    fn maximo_comun_divisor_en_varias_variables() {
        let v = ["x", "y", "z"];
        let casos = [
            ("(x + y + z)*(x - 2*y)", "(x + y + z)*(y*z - 3)", "x + y + z"),
            ("(x^2 + y*z)^2*(x - 1)", "(x^2 + y*z)*(x - 1)^3", "(x^2 + y*z)*(x - 1)"),
            ("x^2*y - y^3", "x^2 - 2*x*y + y^2", "x - y"),
            ("x + 1", "y + 1", "1"),
            ("6*x*y", "4*x^2", "x"),
        ];
        for (a, b, g) in casos {
            let (pa, pb, pg) = (mp(a, &v), mp(b, &v), mp(g, &v));
            assert_eq!(pa.gcd(&pb).primitive().1, pg, "{a} y {b}");
            assert_eq!(euclid_gcd(&pa, &pb).primitive().1, pg, "Euclides: {a} y {b}");
        }
    }

    #[test]
    fn division_exacta_y_sin_cuadrados() {
        let v = ["x", "y"];
        let p = mp("(x + y)^3*(x^2 - y)", &v);
        assert_eq!(p.div_exact(&mp("x + y", &v)), Some(mp("(x + y)^2*(x^2 - y)", &v)));
        assert_eq!(p.div_exact(&mp("x - y", &v)), None);
        let sf = p.square_free(0);
        assert_eq!(sf.len(), 2);
        assert!(sf.contains(&(mp("x + y", &v), 3)) && sf.contains(&(mp("x^2 - y", &v), 1)));
    }
}
