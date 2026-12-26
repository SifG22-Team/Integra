//! Primitivas difíciles, para cuando los métodos de `calculus` no dan nada.
//!
//! - [`parallel`]: método de Risch–Norman («Risch en paralelo», como lo presenta M. Bronstein):
//!   el integrando se escribe como cociente de polinomios en x y en sus piezas (e^u, ln u,
//!   sen u, √u, atan u…), se propone una primitiva con coeficientes desconocidos
//!   N/D + Σ cⱼ·Sⱼ (Sⱼ: logaritmos, arcotangentes, Ei, li, Si, Ci, erf) y se resuelve el
//!   sistema lineal que sale de derivarla. El resultado se comprueba exactamente.
//! - [`binomial_denominator`]: P(x)/D(x) si D divide a xᴺ − c: raíces de la unidad.
//! - Cambios de variable que racionalizan: √((ax + b)/(cx + d)), xᵐ(a + bxⁿ)ᵖ (Chebyshev),
//!   raíces de la tangente y funciones inversas.

use std::collections::BTreeMap;
use std::time::Duration;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::calculus::{diff, integ, ratsimp_if_smaller};
use crate::expr::Expr;
use crate::factores::factor_mpoly;
use crate::mpoly::{reduce, MPoly, Mono};
use crate::num::Num;
use crate::numeric;
use crate::poly::{coeffs, expand, ratsimp, together, Poly};
use crate::reloj::{tick, within};
use crate::simplify::{add, div, func, ln, mul, neg, num_den, pow, recip, simplify, sqrt, sub, subst};

/// Lo que se intenta cuando lo demás no ha dado nada, con el tiempo limitado y el resultado
/// contrastado con números.
pub fn last_resort(f: &Expr, x: &Expr) -> Option<Expr> {
    let ways: [fn(&Expr, &Expr) -> Option<Expr>; 6] = [parallel, power_root, moebius_root, chebyshev_binomial, tangent_root, inverse_function];
    for way in ways {
        let r = within(Duration::from_millis(2500), || way(f, x)).flatten();
        if let Some(r) = r {
            let r = simplify(&r);
            if differentiates_to(&r, f, x) {
                return Some(r);
            }
        }
    }
    None
}

/// ¿Es `f` la derivada de `big`? Se mira con números en varios puntos.
pub fn differentiates_to(big: &Expr, f: &Expr, x: &Expr) -> bool {
    let Expr::Sym(xn) = x else { return false };
    let d = diff(big, x);
    let others: Vec<String> = f.symbols().into_iter().filter(|s| s != xn).collect();
    let at = |e: &Expr, t: f64| numeric::eval_with(e, &|s| if s == xn { Some(t) } else { others.iter().position(|o| o == s).map(|k| 1.37 + 0.61 * k as f64) });
    let mut good = 0;
    for t in [0.137, 0.41, 0.73, 1.21, 1.77, 2.6, 4.3, 7.9, -0.29, -0.83, -1.9, -3.7] {
        let (Some(a), Some(b)) = (at(&d, t), at(f, t)) else { continue };
        if !a.is_finite() || !b.is_finite() {
            continue;
        }
        if (a - b).abs() > 1e-7 * (1.0 + a.abs().max(b.abs())) {
            return false;
        }
        good += 1;
    }
    good >= 2
}

// ---------------------------------------------------------------------------
// Risch–Norman
// ---------------------------------------------------------------------------

type Frac = (MPoly, MPoly);

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    X,
    Exp,
    Log,
    Sin,
    Cos,
    Root(u32),
    Other,
}

/// Las piezas de las que está hecho el integrando, cada una con su derivada.
struct Field {
    kinds: Vec<Kind>,
    exprs: Vec<Expr>,
    /// Argumento de cada pieza (u en e^u, ln u…).
    args: Vec<Expr>,
    deriv: Vec<Frac>,
    /// tᵏ = polinomio, para las raíces y el coseno.
    rels: Vec<(usize, u32, MPoly)>,
    x: Expr,
}

/// Número de variables reservadas en los polinomios (piezas que caben).
const MAX_KERNELS: usize = 7;

impl Field {
    fn new(x: &Expr) -> Field {
        let n = MAX_KERNELS;
        Field { kinds: vec![Kind::X], exprs: vec![x.clone()], args: vec![x.clone()], deriv: vec![(MPoly::one(n), MPoly::one(n))], rels: vec![], x: x.clone() }
    }

    fn push(&mut self, kind: Kind, expr: Expr, arg: Expr, d: Frac) -> Option<usize> {
        if self.kinds.len() == MAX_KERNELS {
            return None;
        }
        self.kinds.push(kind);
        self.exprs.push(expr);
        self.args.push(arg);
        self.deriv.push(d);
        Some(self.kinds.len() - 1)
    }

    /// Derivada total de un cociente de polinomios en las piezas.
    fn derive(&self, f: &Frac) -> Frac {
        let (dn, q1) = self.derive_poly(&f.0);
        let (dd, q2) = self.derive_poly(&f.1);
        // (n'·d − n·d')/d²
        let num = dn.mul(&f.1).mul(&q2).sub(&dd.mul(&f.0).mul(&q1));
        let r = reduce(self.normal(&num), f.1.mul(&f.1).mul(&q1).mul(&q2));
        (self.normal(&r.0), r.1)
    }

    fn derive_poly(&self, p: &MPoly) -> Frac {
        let used = p.used();
        let mut q = MPoly::one(p.n);
        for i in &used {
            q = q.lcm(&self.deriv[*i].1);
        }
        let mut r = MPoly::zero(p.n);
        for i in used {
            let k = q.div_exact(&self.deriv[i].1).expect("es múltiplo");
            r = r.add(&p.derivative(i).mul(&self.deriv[i].0).mul(&k));
        }
        (self.normal(&r), q)
    }

    /// Reduce con las relaciones (cos² = 1 − sen², (√u)² = u).
    fn normal(&self, p: &MPoly) -> MPoly {
        let mut p = p.clone();
        for (i, k, r) in self.rels.iter().rev() {
            if p.degree(*i) < *k {
                continue;
            }
            let cs = p.coeffs_in(*i);
            let mut powers = vec![MPoly::one(p.n)];
            for _ in 0..cs.len() as u32 / k {
                powers.push(powers.last().expect("no está vacío").mul(r));
            }
            let mut out = MPoly::zero(p.n);
            for (e, c) in cs.iter().enumerate() {
                let e = e as u32;
                let mut m = vec![0; p.n];
                m[*i] = e % k;
                out = out.add(&c.mul(&powers[(e / k) as usize]).mul_term(&m, &BigInt::one()));
            }
            p = out;
        }
        p
    }

    /// En un denominador solo se reducen las raíces: con cos² = 1 − sen² se perderían sus
    /// factores ((x·sen x + cos x)² dejaría de ser un cuadrado).
    fn normal_den(&self, p: &MPoly) -> MPoly {
        if self.rels.iter().any(|(i, k, _)| matches!(self.kinds[*i], Kind::Root(_)) && p.degree(*i) >= *k) {
            self.normal(p)
        } else {
            p.clone()
        }
    }

    fn mul_frac(&self, a: &Frac, b: &Frac) -> Frac {
        reduce(self.normal(&a.0.mul(&b.0)), self.normal_den(&a.1.mul(&b.1)))
    }

    fn add_frac(&self, a: &Frac, b: &Frac) -> Frac {
        reduce(self.normal(&a.0.mul(&b.1).add(&b.0.mul(&a.1))), self.normal_den(&a.1.mul(&b.1)))
    }

    fn pow_frac(&self, a: &Frac, k: i64) -> Option<Frac> {
        if k.abs() > 40 || (k < 0 && a.0.is_zero()) {
            return None;
        }
        let base = if k < 0 { (a.1.clone(), a.0.clone()) } else { a.clone() };
        let mut r = (MPoly::one(MAX_KERNELS), MPoly::one(MAX_KERNELS));
        for _ in 0..k.abs() {
            r = self.mul_frac(&r, &base);
        }
        Some(r)
    }

    fn to_expr(&self, p: &MPoly) -> Expr {
        let mut v = self.exprs.clone();
        v.resize(MAX_KERNELS, Expr::int(0));
        p.to_expr(&v)
    }

    /// Escribe `e` con las piezas (creando las que hagan falta).
    fn read(&mut self, e: &Expr) -> Option<Frac> {
        let n = MAX_KERNELS;
        tick();
        match e {
            Expr::Num(Num::Rat(r)) => Some((MPoly::constant(n, r.numer().clone()), MPoly::constant(n, r.denom().clone()))),
            _ if *e == self.x => Some((MPoly::var(n, 0), MPoly::one(n))),
            Expr::Add(v) => {
                let mut acc = (MPoly::zero(n), MPoly::one(n));
                for u in v {
                    let f = self.read(u)?;
                    acc = self.add_frac(&acc, &f);
                }
                Some(acc)
            }
            Expr::Mul(v) => {
                let mut acc = (MPoly::one(n), MPoly::one(n));
                for u in v {
                    let f = self.read(u)?;
                    acc = self.mul_frac(&acc, &f);
                }
                Some(acc)
            }
            Expr::Pow(b, k) if b.is_sym("e") => {
                let (i, m) = self.exponential(k)?;
                self.pow_frac(&(MPoly::var(n, i), MPoly::one(n)), m)
            }
            Expr::Pow(b, k) => {
                let r = k.as_num()?.as_rational()?.clone();
                let base = self.read(b)?;
                if r.is_integer() {
                    return self.pow_frac(&base, r.to_integer().to_i64()?);
                }
                if base.0.is_const() && base.1.is_const() {
                    return None;
                }
                let q = r.denom().to_u32().filter(|q| *q <= 6)?;
                let i = self.root(&base, q)?;
                let p = r.numer().to_i64()?;
                // (n/d)^(1/q) = (n·d^(q−1))^(1/q)/d
                let t = (MPoly::var(n, i), base.1.clone());
                self.pow_frac(&t, p)
            }
            Expr::Fun(name, a) if a.len() == 1 => {
                let u = &a[0];
                match name.as_str() {
                    "log" => {
                        let i = self.function(Kind::Log, "log", u, |s, f| {
                            let d = s.derive(f);
                            Some(s.mul_frac(&d, &(f.1.clone(), f.0.clone())))
                        })?;
                        Some((MPoly::var(n, i), MPoly::one(n)))
                    }
                    "atan" => {
                        let i = self.function(Kind::Other, "atan", u, |s, f| {
                            let d = s.derive(f);
                            let one = (MPoly::one(n), MPoly::one(n));
                            let q = s.add_frac(&one, &s.mul_frac(f, f));
                            Some(s.mul_frac(&d, &(q.1, q.0)))
                        })?;
                        Some((MPoly::var(n, i), MPoly::one(n)))
                    }
                    "asin" | "acos" => {
                        let sign = if name == "asin" { 1 } else { -1 };
                        // Su derivada lleva √(1 − u²), que entra como otra pieza.
                        let w = self.read(&simplify(&recip(sqrt(sub(Expr::int(1), pow(u.clone(), Expr::int(2)))))))?;
                        let i = self.function(Kind::Other, name, u, |s, f| {
                            let d = s.derive(f);
                            Some(s.mul_frac(&s.mul_frac(&d, &w), &(MPoly::constant(n, BigInt::from(sign)), MPoly::one(n))))
                        })?;
                        Some((MPoly::var(n, i), MPoly::one(n)))
                    }
                    "sin" | "cos" => {
                        let (s, k) = self.angle(u)?;
                        Some((self.multiple_angle(s, k, name == "sin"), MPoly::one(n)))
                    }
                    "tan" => {
                        let (s, k) = self.angle(u)?;
                        Some(reduce(self.multiple_angle(s, k, true), self.multiple_angle(s, k, false)))
                    }
                    "sinh" | "cosh" | "tanh" => {
                        let (i, m) = self.exponential(u)?;
                        let t = (MPoly::var(n, i), MPoly::one(n));
                        let (p, q) = (self.pow_frac(&t, m)?, self.pow_frac(&t, -m)?);
                        let minus = (q.0.neg(), q.1.clone());
                        let half = (MPoly::one(n), MPoly::constant(n, BigInt::from(2)));
                        let (sh, ch) = (self.add_frac(&p, &minus), self.add_frac(&p, &q));
                        Some(match name.as_str() {
                            "sinh" => self.mul_frac(&sh, &half),
                            "cosh" => self.mul_frac(&ch, &half),
                            _ => self.mul_frac(&sh, &(ch.1, ch.0)),
                        })
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn function(&mut self, kind: Kind, name: &str, u: &Expr, d: impl Fn(&Field, &Frac) -> Option<Frac>) -> Option<usize> {
        let e = func(name, vec![u.clone()]);
        if let Some(i) = self.exprs.iter().position(|k| *k == e) {
            return Some(i);
        }
        let f = self.read(u)?;
        let d = d(self, &f)?;
        self.push(kind, e, u.clone(), d)
    }

    /// e^k como potencia entera de una pieza: (pieza, exponente).
    fn exponential(&mut self, k: &Expr) -> Option<(usize, i64)> {
        let known: Vec<usize> = (0..self.kinds.len()).filter(|i| self.kinds[*i] == Kind::Exp).collect();
        for i in known {
            if let Some(m) = ratsimp(&div(k.clone(), self.args[i].clone())).as_i64() {
                return Some((i, m));
            }
        }
        let f = self.read(k)?;
        let d = self.derive(&f);
        let t = (MPoly::var(MAX_KERNELS, self.kinds.len().min(MAX_KERNELS - 1)), MPoly::one(MAX_KERNELS));
        let dt = self.mul_frac(&d, &t);
        Some((self.push(Kind::Exp, pow(Expr::sym("e"), k.clone()), k.clone(), dt)?, 1))
    }

    /// El ángulo `u` como múltiplo entero de uno ya visto: (pieza del seno, múltiplo).
    fn angle(&mut self, u: &Expr) -> Option<(usize, i64)> {
        let n = MAX_KERNELS;
        let known: Vec<usize> = (0..self.kinds.len()).filter(|i| self.kinds[*i] == Kind::Sin).collect();
        for i in known {
            if let Some(m) = ratsimp(&div(u.clone(), self.args[i].clone())).as_i64().filter(|m| m.abs() <= 8) {
                return Some((i, m));
            }
        }
        let f = self.read(u)?;
        let d = self.derive(&f);
        let s = self.kinds.len();
        if s + 2 > n {
            return None;
        }
        let c = s + 1;
        let ds = self.mul_frac(&d, &(MPoly::var(n, c), MPoly::one(n)));
        let dc = self.mul_frac(&d, &(MPoly::var(n, s).neg(), MPoly::one(n)));
        self.push(Kind::Sin, func("sin", vec![u.clone()]), u.clone(), ds)?;
        self.push(Kind::Cos, func("cos", vec![u.clone()]), u.clone(), dc)?;
        self.rels.push((c, 2, MPoly::one(n).sub(&MPoly::var(n, s).pow(2))));
        Some((s, 1))
    }

    /// sen(k·w) o cos(k·w) con sen w y cos w.
    fn multiple_angle(&self, s: usize, k: i64, sine: bool) -> MPoly {
        let n = MAX_KERNELS;
        let (vs, vc) = (MPoly::var(n, s), MPoly::var(n, s + 1));
        let (mut a, mut b) = (MPoly::zero(n), MPoly::one(n)); // sen 0, cos 0
        for _ in 0..k.abs() {
            let na = self.normal(&a.mul(&vc).add(&b.mul(&vs)));
            b = self.normal(&b.mul(&vc).sub(&a.mul(&vs)));
            a = na;
        }
        if !sine {
            b
        } else if k < 0 {
            a.neg()
        } else {
            a
        }
    }

    /// La raíz q-ésima de n·d^(q−1) (el radicando sin denominador).
    fn root(&mut self, base: &Frac, q: u32) -> Option<usize> {
        let n = MAX_KERNELS;
        let radicand = self.normal(&base.0.mul(&base.1.pow(q - 1)));
        let e = pow(self.to_expr(&radicand), Expr::frac(1, q as i64));
        for (i, k, r) in &self.rels {
            if self.kinds[*i] == Kind::Root(q) && *k == q && *r == radicand {
                return Some(*i);
            }
        }
        // t' = t·b'/(q·b)
        let d = self.derive(&(radicand.clone(), MPoly::one(n)));
        let i = self.kinds.len();
        if i == n {
            return None;
        }
        let dt = (d.0.mul(&MPoly::var(n, i)), d.1.mul(&radicand).scale(&BigInt::from(q)));
        let dt = reduce(dt.0, dt.1);
        self.push(Kind::Root(q), e, self.to_expr(&radicand), dt)?;
        self.rels.push((i, q, radicand));
        Some(i)
    }
}

/// Una función que puede aparecer en la primitiva y su derivada en las piezas.
struct Candidate {
    expr: Expr,
    d: Frac,
}

pub fn parallel(f: &Expr, x: &Expr) -> Option<Expr> {
    if f.symbols().iter().any(|s| !x.is_sym(s)) || has_constant(f) {
        return None;
    }
    let mut field = Field::new(x);
    let g = field.read(f)?;
    if field.kinds.len() == 1 {
        return None;
    }
    for attempt in 0..3 {
        if let Some(r) = within(Duration::from_millis(900), || try_parallel(&mut field, &g, attempt)).flatten() {
            return Some(r);
        }
    }
    None
}

fn has_constant(e: &Expr) -> bool {
    match e {
        Expr::Sym(s) => matches!(s.as_str(), "pi" | "i" | "inf" | "minf" | "und" | "gamma_euler"),
        Expr::Pow(b, n) if b.is_sym("e") => has_constant(n) || n.symbols().is_empty(),
        Expr::Num(n) => n.is_float(),
        _ => e.operands().into_iter().any(has_constant),
    }
}

fn try_parallel(field: &mut Field, g: &Frac, attempt: u32) -> Option<Expr> {
    let n = MAX_KERNELS;
    let (mut a, mut b) = g.clone();
    if attempt == 1 {
        // Denominador sin raíces cuadradas ni cosenos: se multiplica por el conjugado.
        for (i, k, _) in field.rels.iter().rev() {
            if *k == 2 && b.uses(*i) {
                let cs = b.coeffs_in(*i);
                let conj = cs[0].sub(&cs[1].mul(&MPoly::var(n, *i)));
                a = field.normal(&a.mul(&conj));
                b = field.normal(&b.mul(&conj));
            }
        }
        (a, b) = reduce(a, b);
    }
    // 1/tᵏ con t = u^(1/q): se pasa al numerador, y al denominador va u.
    for (i, q, _) in field.rels.clone().iter().filter(|r| matches!(field.kinds[r.0], Kind::Root(_))) {
        let low = b.t.keys().map(|m| m[*i]).min().unwrap_or(0);
        if low > 0 {
            let up = (q - low % q) % q;
            let mut m = vec![0; n];
            m[*i] = up;
            a = field.normal(&a.mul_term(&m, &BigInt::one()));
            b = field.normal(&b.mul_term(&m, &BigInt::one()));
        }
    }
    (a, b) = reduce(a, b);
    let bf = factor_mpoly(&b);
    // Denominador de la parte sin logaritmos.
    let mut d = MPoly::one(n);
    for (p, k) in &bf {
        let (dp, _) = field.derive_poly(p);
        let special = field.normal(&dp).div_exact(p).is_some();
        d = d.mul(&p.pow(if special { *k } else { k - 1 }));
    }
    if attempt == 2 {
        for (i, _, r) in &field.rels {
            if matches!(field.kinds[*i], Kind::Root(_)) && d.gcd(r).is_const() {
                d = d.mul(r);
            }
        }
    }
    let cands = candidates(field, &bf);
    let monos = monomials(field, &a, &b, &d);
    if monos.is_empty() && cands.is_empty() {
        return None;
    }
    // Todo por un denominador común W.
    let mut derivs: Vec<MPoly> = Vec::with_capacity(monos.len());
    let (dd, dq) = field.derive_poly(&d);
    let d2 = d.mul(&d);
    let mut qs = dq.clone();
    for i in 0..field.kinds.len() {
        qs = qs.lcm(&field.deriv[i].1);
    }
    for m in &monos {
        let p = MPoly::term(n, m.clone(), BigInt::one());
        let mut dp = MPoly::zero(n);
        for i in p.used() {
            let k = qs.div_exact(&field.deriv[i].1)?;
            dp = dp.add(&p.derivative(i).mul(&field.deriv[i].0).mul(&k));
        }
        let k = qs.div_exact(&dq)?;
        derivs.push(field.normal(&dp.mul(&d).sub(&dd.mul(&p).mul(&k))));
    }
    let base = d2.mul(&qs);
    let mut w = base.lcm(&b);
    for c in &cands {
        w = w.lcm(&c.d.1);
    }
    let kb = w.div_exact(&base)?;
    let mut cols: Vec<MPoly> = derivs.iter().map(|p| field.normal(&p.mul(&kb))).collect();
    for c in &cands {
        cols.push(field.normal(&c.d.0.mul(&w.div_exact(&c.d.1)?)));
    }
    let rhs = field.normal(&a.mul(&w.div_exact(&b)?));
    let sol = solve_columns(&cols, &rhs)?;
    // Comprobación exacta: Σ cⱼ·colⱼ = lado derecho.
    let den = sol.iter().fold(BigInt::one(), |l, c| l.lcm(c.denom()));
    let mut total = MPoly::zero(n);
    for (c, p) in sol.iter().zip(&cols) {
        if !c.is_zero() {
            total = total.add(&p.scale(&(c.numer() * (&den / c.denom()))));
        }
    }
    if total != rhs.scale(&den) {
        return None;
    }
    let num = |c: &BigRational| Expr::Num(Num::Rat(c.clone()));
    let mut numer = MPoly::zero(n);
    for (c, m) in sol.iter().zip(&monos) {
        if !c.is_zero() {
            numer = numer.add(&MPoly::term(n, m.clone(), c.numer() * (&den / c.denom())));
        }
    }
    let (rn, rd) = reduce(numer, d);
    let mut parts = vec![mul(vec![Expr::Num(Num::Rat(BigRational::new(BigInt::one(), den))), field.to_expr(&rn), recip(field.to_expr(&rd))])];
    for (c, s) in sol[monos.len()..].iter().zip(&cands) {
        if !c.is_zero() {
            parts.push(mul(vec![num(c), s.expr.clone()]));
        }
    }
    let r = add(parts);
    let r = if rd.is_const() { expand(&r) } else { r };
    Some(drop_constant(&r, &field.x))
}

/// Quita el sumando constante (una primitiva no lo necesita).
fn drop_constant(e: &Expr, x: &Expr) -> Expr {
    match e {
        Expr::Add(v) => add(v.iter().filter(|t| !t.free_of(x)).cloned().collect()),
        other => other.clone(),
    }
}

/// ln|p|, sin las barras si p es positivo en todos los puntos que se prueban.
fn log_of(e: Expr, x: &Expr) -> Expr {
    let Expr::Sym(xn) = x else { return ln(e) };
    let vals: Vec<f64> = [-7.3, -3.1, -1.7, -0.6, -0.2, 0.3, 0.8, 1.6, 2.9, 5.2, 11.0].iter().filter_map(|t| numeric::eval_at(&e, xn, *t)).filter(|v| v.is_finite()).collect();
    if !vals.is_empty() && vals.iter().all(|v| *v > 0.0) {
        ln(e)
    } else {
        ln(func("abs", vec![e]))
    }
}

/// Raíz cuadrada exacta de un polinomio, si es un cuadrado.
fn square_root(p: &MPoly) -> Option<MPoly> {
    let (c, q) = p.primitive();
    if c.is_negative() {
        return None;
    }
    let r = crate::num::exact_root(&c, 2)?;
    let mut out = MPoly::constant(p.n, r);
    for (f, k) in factor_mpoly(&q) {
        if k % 2 != 0 {
            return None;
        }
        out = out.mul(&f.pow(k / 2));
    }
    Some(out)
}

fn candidates(field: &Field, bf: &[(MPoly, u32)]) -> Vec<Candidate> {
    let n = MAX_KERNELS;
    let mut logs: Vec<MPoly> = bf.iter().map(|(p, _)| p.clone()).collect();
    // Los denominadores de las derivadas de las piezas (1 + x² con atan x, x con ln x).
    for (_, q) in &field.deriv {
        logs.extend(factor_mpoly(q).into_iter().map(|(p, _)| p));
    }
    for (i, k) in field.kinds.iter().enumerate() {
        let v = MPoly::var(n, i);
        match k {
            Kind::Sin | Kind::Cos => {
                logs.push(v.clone());
                logs.push(MPoly::one(n).add(&v));
                logs.push(MPoly::one(n).sub(&v));
            }
            Kind::Root(2) => {
                // ∫ dx/√(a·v² + b·v + c) = ln(2√a·√Q + 2a·v + b)/√a
                let r = &field.rels.iter().find(|r| r.0 == i).expect("tiene relación").2;
                for j in r.used() {
                    let cs = r.coeffs_in(j);
                    if cs.len() == 3 {
                        if let Some(sa) = square_root(&cs[2]) {
                            logs.push(MPoly::var(n, j).mul(&cs[2]).scale(&BigInt::from(2)).add(&cs[1]).add(&sa.mul(&v).scale(&BigInt::from(2))));
                        }
                        // Lo mismo con 1/v: ∫ dv/(v·√Q) = −ln((2√c·√Q + b·v + 2c)/v)/√c
                        if let Some(sc) = square_root(&cs[0]).filter(|s| !s.is_zero()) {
                            logs.push(MPoly::var(n, j).mul(&cs[1]).add(&cs[0].scale(&BigInt::from(2))).add(&sc.mul(&v).scale(&BigInt::from(2))));
                        }
                    }
                }
                // √u ± 1
                logs.push(v.add(&MPoly::one(n)));
                logs.push(v.sub(&MPoly::one(n)));
            }
            _ => {}
        }
    }
    let mut out: Vec<Candidate> = Vec::new();
    let mut seen: Vec<MPoly> = Vec::new();
    for p in logs {
        let p = p.primitive().1;
        if p.is_const() || seen.contains(&p) {
            continue;
        }
        seen.push(p.clone());
        let (dp, q) = field.derive_poly(&p);
        let d = reduce(field.normal(&dp), field.normal(&q.mul(&p)));
        if d.0.is_zero() || out.iter().any(|c| c.d == d) {
            continue;
        }
        out.push(Candidate { expr: log_of(field.to_expr(&p), &field.x), d });
    }
    // Arcotangentes: b = α·v² + β·v + γ con 4αγ − β² cuadrado perfecto.
    for (p, _) in bf {
        for v in p.used() {
            let cs = p.coeffs_in(v);
            if cs.len() != 3 {
                continue;
            }
            let disc = field.normal(&cs[2].mul(&cs[0]).scale(&BigInt::from(4)).sub(&cs[1].mul(&cs[1])));
            let Some(w) = square_root(&disc).filter(|w| !w.is_zero()) else { continue };
            let u = cs[2].mul(&MPoly::var(n, v)).scale(&BigInt::from(2)).add(&cs[1]);
            let (un, wd) = reduce(u, w);
            let (du, q1) = field.derive_poly(&un);
            let (dw, q2) = field.derive_poly(&wd);
            let num = field.normal(&du.mul(&wd).mul(&q2).sub(&dw.mul(&un).mul(&q1)));
            let den = field.normal(&un.mul(&un).add(&wd.mul(&wd)));
            let d = reduce(num, field.normal(&den.mul(&q1).mul(&q2)));
            if !d.0.is_zero() && !out.iter().any(|c| c.d == d) {
                out.push(Candidate { expr: func("atan", vec![div(field.to_expr(&un), field.to_expr(&wd))]), d });
            }
        }
    }
    special_candidates(field, bf, &mut out);
    out
}

/// Ei, li, Si, Ci y erf, cuando están las piezas de su derivada.
fn special_candidates(field: &Field, bf: &[(MPoly, u32)], out: &mut Vec<Candidate>) {
    let n = MAX_KERNELS;
    let x = &field.x;
    let one = MPoly::one(n);
    let half_pi_root = |a: Expr| div(sqrt(Expr::pi()), mul(vec![Expr::int(2), sqrt(a)]));
    for (i, k) in field.kinds.iter().enumerate() {
        let t = MPoly::var(n, i);
        match k {
            Kind::Exp => {
                let Some(cs) = coeffs(&field.args[i], x) else { continue };
                for m in 1..=2u32 {
                    let me = Expr::int(m as i64);
                    // Ei(a(x − r))·e^(ar + b): su derivada es e^(ax + b)/(x − r)
                    if cs.len() == 2 {
                        for (p, _) in bf.iter().filter(|(p, _)| p.used() == [0] && p.degree(0) == 1) {
                            let pc = p.coeffs_in(0);
                            let (Some(p0), Some(p1)) = (pc[0].as_const(), pc[1].as_const()) else { continue };
                            let r = Expr::Num(Num::Rat(BigRational::new(-p0, p1.clone())));
                            let arg = expand(&mul(vec![me.clone(), cs[1].clone(), sub(x.clone(), r.clone())]));
                            let front = pow(Expr::sym("e"), simplify(&mul(vec![me.clone(), add(vec![mul(vec![cs[1].clone(), r]), cs[0].clone()])])));
                            out.push(Candidate { expr: mul(vec![front, func("Ei", vec![arg])]), d: (t.pow(m).scale(&p1), p.clone()) });
                        }
                    }
                    // ∫ e^(ax² + c) = √π/(2√|a|)·erf(√|a|·x)·e^c
                    if cs.len() == 3 && cs[1].is_zero() {
                        let a = mul(vec![me.clone(), cs[2].clone()]);
                        let negative = numeric::approx(&a).is_some_and(|v| v < 0.0);
                        let abs = if negative { neg(a) } else { a };
                        let name = if negative { "erf" } else { "erfi" };
                        let front = pow(Expr::sym("e"), mul(vec![me, cs[0].clone()]));
                        let e = mul(vec![front, half_pi_root(abs.clone()), func(name, vec![mul(vec![sqrt(abs), x.clone()])])]);
                        out.push(Candidate { expr: e, d: (t.pow(m), one.clone()) });
                    }
                }
            }
            Kind::Log => {
                // li(uᵏ): derivada u^(k−1)·u'/ln u
                let mut f2 = Field { kinds: field.kinds.clone(), exprs: field.exprs.clone(), args: field.args.clone(), deriv: field.deriv.clone(), rels: field.rels.clone(), x: x.clone() };
                let Some(u) = f2.read(&field.args[i]) else { continue };
                if f2.kinds.len() != field.kinds.len() {
                    continue;
                }
                let du = field.derive(&u);
                for m in 1..=3i64 {
                    let Some(um) = field.pow_frac(&u, m - 1) else { continue };
                    let d = field.mul_frac(&um, &du);
                    let expr = func("li", vec![pow(field.args[i].clone(), Expr::int(m))]);
                    out.push(Candidate { expr, d: field.mul_frac(&d, &(one.clone(), t.clone())) });
                }
            }
            Kind::Sin => {
                let Some((a, b)) = linear(&field.args[i], x) else { continue };
                if b.is_zero() && bf.iter().any(|(p, _)| *p == MPoly::var(n, 0)) {
                    for m in 1..=3i64 {
                        for sine in [true, false] {
                            let p = field.multiple_angle(i, m, sine);
                            let arg = mul(vec![Expr::int(m), a.clone(), x.clone()]);
                            out.push(Candidate { expr: func(if sine { "Si" } else { "Ci" }, vec![arg]), d: (p, MPoly::var(n, 0)) });
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn linear(e: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let c = coeffs(e, x)?;
    (c.len() == 2).then(|| (c[1].clone(), c[0].clone()))
}

/// Monomios del numerador de la primitiva.
fn monomials(field: &Field, a: &MPoly, b: &MPoly, d: &MPoly) -> Vec<Mono> {
    let n = MAX_KERNELS;
    let k = field.kinds.len();
    let growth = (0..k).map(|i| field.deriv[i].0.total_degree().saturating_sub(field.deriv[i].1.total_degree())).max().unwrap_or(0);
    let excess = a.total_degree() as i64 - b.total_degree() as i64;
    let total = ((excess.max(0) + d.total_degree() as i64 + 1 + i64::from(growth > 0)).max(1) as u32).min(12);
    // Grado máximo de cada pieza y, en las exponenciales, los exponentes que pueden salir.
    let mut limit = vec![0u32; n];
    let mut allowed: Vec<Option<Vec<u32>>> = vec![None; n];
    for i in 0..k {
        let top = a.degree(i) + d.degree(i);
        limit[i] = match field.kinds[i] {
            Kind::Root(q) => q - 1,
            Kind::Cos => 1,
            Kind::X => top + 1 + d.degree(i),
            Kind::Exp => {
                let low = b.t.keys().map(|m| m[i]).min().unwrap_or(0);
                if b.degree(i) == low {
                    // tᵉ/tˡ sale de tᵉ/tˡ: la derivada no cambia el exponente.
                    let dl = d.degree(i);
                    let mut v: Vec<u32> = a.t.keys().filter(|m| m[i] + dl >= low).map(|m| m[i] + dl - low).collect();
                    v.push(dl);
                    v.sort_unstable();
                    v.dedup();
                    allowed[i] = Some(v);
                }
                top.max(b.degree(i)) + 1
            }
            _ => top + 1,
        };
    }
    let mut out: Vec<Mono> = Vec::new();
    let mut m = vec![0u32; n];
    fn rec(i: usize, k: usize, left: u32, m: &mut Mono, limit: &[u32], allowed: &[Option<Vec<u32>>], out: &mut Vec<Mono>) {
        if out.len() > 700 {
            return;
        }
        if i == k {
            out.push(m.clone());
            return;
        }
        for e in 0..=limit[i].min(left) {
            if allowed[i].as_ref().is_some_and(|v| !v.contains(&e)) {
                continue;
            }
            m[i] = e;
            rec(i + 1, k, left - e, m, limit, allowed, out);
        }
        m[i] = 0;
    }
    rec(0, k, total + if d.is_const() { 1 } else { 0 }, &mut m, &limit, &allowed, &mut out);
    if out.len() > 700 {
        return vec![];
    }
    out
}

// ---------------------------------------------------------------------------
// Sistema lineal exacto, módulo un primo de 61 bits y con reconstrucción racional
// ---------------------------------------------------------------------------

const P: u64 = (1 << 61) - 1;

fn mulp(a: u64, b: u64) -> u64 {
    let t = a as u128 * b as u128;
    let r = (t & P as u128) as u64 + (t >> 61) as u64;
    if r >= P {
        r - P
    } else {
        r
    }
}

fn invp(a: u64) -> u64 {
    let (mut r, mut b, mut e) = (1u64, a, P - 2);
    while e > 0 {
        if e & 1 == 1 {
            r = mulp(r, b);
        }
        b = mulp(b, b);
        e >>= 1;
    }
    r
}

/// n/d ≡ a (mod P) con n y d pequeños.
fn reconstruct(a: u64) -> Option<BigRational> {
    let (mut r0, mut r1) = (P as i128, a as i128);
    let (mut t0, mut t1) = (0i128, 1i128);
    let bound = 1i128 << 30;
    while r1 > bound {
        let q = r0 / r1;
        (r0, r1) = (r1, r0 - q * r1);
        (t0, t1) = (t1, t0 - q * t1);
    }
    (t1 != 0 && t1.abs() < bound).then(|| BigRational::new(BigInt::from(r1), BigInt::from(t1)))
}

/// Coeficientes cⱼ con Σ cⱼ·colⱼ = rhs, si los hay (las incógnitas libres valen 0).
fn solve_columns(cols: &[MPoly], rhs: &MPoly) -> Option<Vec<BigRational>> {
    let bp = BigInt::from(P);
    let red = |c: &BigInt| c.mod_floor(&bp).to_u64().expect("cabe en 61 bits");
    let last = cols.len();
    let mut rows: BTreeMap<&Mono, Vec<(usize, u64)>> = BTreeMap::new();
    for (j, p) in cols.iter().chain(std::iter::once(rhs)).enumerate() {
        for (m, c) in &p.t {
            let v = red(c);
            if v != 0 {
                rows.entry(m).or_default().push((j, v));
            }
        }
    }
    let mut pivots: BTreeMap<usize, Vec<(usize, u64)>> = BTreeMap::new();
    let mut rows: Vec<Vec<(usize, u64)>> = rows.into_values().collect();
    rows.sort_by_key(|r| r.len());
    for mut row in rows {
        loop {
            tick();
            let Some(&(j, v)) = row.first() else { break };
            if j == last {
                return None; // 0 = algo
            }
            match pivots.get(&j) {
                Some(p) => {
                    let k = P - v;
                    let mut out = Vec::with_capacity(row.len() + p.len());
                    let (mut a, mut b) = (1, 1);
                    while a < row.len() || b < p.len() {
                        let (ja, jb) = (row.get(a).map_or(usize::MAX, |e| e.0), p.get(b).map_or(usize::MAX, |e| e.0));
                        if ja < jb {
                            out.push(row[a]);
                            a += 1;
                        } else if jb < ja {
                            out.push((jb, mulp(k, p[b].1)));
                            b += 1;
                        } else {
                            let s = row[a].1 + mulp(k, p[b].1);
                            let s = if s >= P { s - P } else { s };
                            if s != 0 {
                                out.push((ja, s));
                            }
                            a += 1;
                            b += 1;
                        }
                    }
                    row = out;
                }
                None => {
                    let iv = invp(v);
                    for e in &mut row {
                        e.1 = mulp(e.1, iv);
                    }
                    pivots.insert(j, row);
                    break;
                }
            }
        }
    }
    let mut sol = vec![0u64; last];
    for (j, row) in pivots.iter().rev() {
        let mut v = 0u64;
        for (k, c) in &row[1..] {
            let t = if *k == last { *c } else { mulp(P - c, sol[*k]) };
            v = (v + t) % P;
        }
        sol[*j] = v;
    }
    sol.into_iter().map(reconstruct).collect()
}

// ---------------------------------------------------------------------------
// Raíces de la unidad
// ---------------------------------------------------------------------------

/// ∫ P/D cuando D divide a xᴺ − c (1/(x⁵ + 1), x²/(x⁷ − 2)…): los polos son raíces N-ésimas y
/// la primitiva sale con logaritmos y arcotangentes en cos(kπ/N) y sen(kπ/N).
pub fn binomial_denominator(p: &Poly, d: &Poly, x: &Expr) -> Option<Expr> {
    let deg = d.degree();
    if !(3..=24).contains(&deg) || p.degree() >= deg {
        return None;
    }
    // El menor N con xᴺ ≡ c (mod D)
    let mut r = Poly::constant(BigRational::one()).shift(deg - 1);
    let (big_n, c) = (deg..=30).find_map(|k| {
        r = r.shift(1).divmod(d).1;
        (r.degree() == 0 && !r.is_zero()).then(|| (k, r.c[0].clone()))
    })?;
    let mut binom = vec![BigRational::zero(); big_n + 1];
    binom[0] = -c.clone();
    binom[big_n] = BigRational::one();
    let p = p.mul(&Poly::new(binom).divmod(d).0);
    let num = |q: BigRational| Expr::Num(Num::Rat(q));
    let radius = pow(num(c.abs()), Expr::frac(1, big_n as i64));
    let positive = c.is_positive();
    let nc = BigRational::from_integer(BigInt::from(big_n)) * &c;
    let mut parts = Vec::new();
    for k in 0..big_n {
        // Ángulo de la raíz, en múltiplos de π/N, entre 0 y π.
        let step = if positive { 2 * k } else { 2 * k + 1 };
        if step > big_n {
            break;
        }
        let angle = mul(vec![Expr::frac(step as i64, big_n as i64), Expr::pi()]);
        let residue = |name: &str| {
            add(p
                .c
                .iter()
                .enumerate()
                .filter(|(_, a)| !a.is_zero())
                .map(|(m, a)| {
                    let k = m as i64 + 1;
                    mul(vec![num(a / &nc), pow(radius.clone(), Expr::int(k)), func(name, vec![simplify(&mul(vec![Expr::int(k), angle.clone()]))])])
                })
                .collect())
        };
        let (re, im) = (simplify(&residue("cos")), simplify(&residue("sin")));
        // Las raíces que no son de D tienen residuo 0.
        let gone = |e: &Expr| numeric::approx(e).is_some_and(|v| v.abs() < 1e-13);
        if step == 0 || step == big_n {
            if !gone(&re) {
                let root = if step == 0 { radius.clone() } else { neg(radius.clone()) };
                parts.push(mul(vec![re, ln(func("abs", vec![sub(x.clone(), root)]))]));
            }
            continue;
        }
        let (u, v) = (simplify(&mul(vec![radius.clone(), func("cos", vec![angle.clone()])])), simplify(&mul(vec![radius.clone(), func("sin", vec![angle])])));
        if !gone(&re) {
            let quad = add(vec![pow(x.clone(), Expr::int(2)), mul(vec![Expr::int(-2), u.clone(), x.clone()]), pow(radius.clone(), Expr::int(2))]);
            parts.push(mul(vec![re, ln(quad)]));
        }
        if !gone(&im) {
            parts.push(mul(vec![Expr::int(-2), im, func("atan", vec![div(sub(x.clone(), u), v)])]));
        }
    }
    Some(add(parts))
}

// ---------------------------------------------------------------------------
// Cambios de variable que racionalizan
// ---------------------------------------------------------------------------

fn roots_in(e: &Expr, x: &Expr, out: &mut Vec<(Expr, BigRational)>) {
    if let Expr::Pow(b, n) = e {
        if let Some(r) = n.as_num().and_then(|n| n.as_rational()).filter(|r| !r.is_integer()) {
            if !b.free_of(x) && !out.iter().any(|(c, k)| *c == **b && k == r) {
                out.push(((**b).clone(), r.clone()));
            }
        }
    }
    for o in e.operands() {
        roots_in(o, x, out);
    }
}

/// Solo hay raíces de x, quizá unas dentro de otras (√(x + √x)): x = uⁿ.
fn power_root(f: &Expr, x: &Expr) -> Option<Expr> {
    let mut roots = Vec::new();
    roots_in(f, x, &mut roots);
    let q = roots.iter().filter(|r| r.0 == *x).fold(BigInt::one(), |l, r| l.lcm(r.1.denom())).to_i64().filter(|q| (2..=6).contains(q))?;
    let u = Expr::sym("§q");
    let mut g = f.clone();
    for (_, r) in roots.iter().filter(|r| r.0 == *x) {
        let k = (BigRational::from_integer(BigInt::from(q)) * r).to_integer().to_i64()?;
        g = g.replace(&pow(x.clone(), Expr::Num(Num::Rat(r.clone()))), &pow(u.clone(), Expr::int(k)));
    }
    let g = simplify(&mul(vec![subst(&g, x, &pow(u.clone(), Expr::int(q))), Expr::int(q), pow(u.clone(), Expr::int(q - 1))]));
    let r = integ(&g, &u, 1)?;
    Some(subst(&r, &u, &pow(x.clone(), Expr::frac(1, q))))
}

/// Raíces de un cociente (a·x + b)/(c·x + d): t = ((ax + b)/(cx + d))^(1/n).
fn moebius_root(f: &Expr, x: &Expr) -> Option<Expr> {
    let mut roots = Vec::new();
    roots_in(f, x, &mut roots);
    // √(ax + b)·√(cx + d)^(−1), o la raíz del cociente
    let bases: Vec<Expr> = roots.iter().map(|r| r.0.clone()).fold(Vec::new(), |mut v, b| {
        if !v.contains(&b) {
            v.push(b);
        }
        v
    });
    let q = roots.iter().fold(BigInt::one(), |l, r| l.lcm(r.1.denom())).to_i64().filter(|q| *q <= 6)?;
    let ratio = match bases.as_slice() {
        [b] => b.clone(),
        [b1, b2] => {
            linear(b1, x)?;
            linear(b2, x)?;
            div(b1.clone(), b2.clone())
        }
        _ => return None,
    };
    let (n, d) = num_den(&together(&ratio));
    let line = |e: &Expr| coeffs(e, x).filter(|c| c.len() <= 2).map(|c| (c.get(1).cloned().unwrap_or(Expr::int(0)), c[0].clone()));
    let ((a, b), (c, dd)) = (line(&n)?, line(&d)?);
    if c.is_zero() {
        return None;
    }
    // x = (d·tⁿ − b)/(a − c·tⁿ)
    let t = Expr::sym("§r");
    let tn = pow(t.clone(), Expr::int(q));
    let sx = div(sub(mul(vec![dd.clone(), tn.clone()]), b.clone()), sub(a, mul(vec![c, tn.clone()])));
    let dx = ratsimp(&diff(&sx, &t));
    let mut g = f.clone();
    for (base, r) in &roots {
        let e = Expr::Num(Num::Rat(r.clone()));
        let k = BigRational::from_integer(BigInt::from(q)) * r;
        let k = Expr::int(k.to_integer().to_i64()?);
        let value = if bases.len() == 1 {
            pow(t.clone(), k)
        } else if *base == bases[1] {
            // (cx + d)^r se deja; con el de arriba se junta en t^k·(cx + d)^r
            continue;
        } else {
            mul(vec![pow(t.clone(), k), pow(bases[1].clone(), e.clone())])
        };
        g = g.replace(&pow(base.clone(), e), &value);
    }
    let g = simplify(&mul(vec![simplify(&subst(&g, x, &sx)), dx]));
    let g = ratsimp(&g);
    let r = integ(&g, &t, 1)?;
    Some(subst(&r, &t, &pow(ratio, Expr::frac(1, q))))
}

/// ∫ xᵐ·(a + b·xⁿ)ᵖ (integral binomia): elemental si p, (m + 1)/n o (m + 1)/n + p es entero.
fn chebyshev_binomial(f: &Expr, x: &Expr) -> Option<Expr> {
    let fs = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let rational = |e: &Expr| e.as_num().and_then(|n| n.as_rational()).cloned();
    let mut m = BigRational::zero();
    let mut inner = None;
    for u in &fs {
        match u {
            _ if u == x => m += BigRational::one(),
            Expr::Pow(b, k) if **b == *x => m += rational(k)?,
            Expr::Pow(b, k) if inner.is_none() => inner = Some(((**b).clone(), rational(k)?)),
            _ => return None,
        }
    }
    let (base, p) = inner?;
    let Expr::Add(t) = &base else { return None };
    let [t0, t1] = t.as_slice() else { return None };
    let (a, other) = if t0.free_of(x) { (t0.clone(), t1) } else if t1.free_of(x) { (t1.clone(), t0) } else { return None };
    let power_of = |e: &Expr| -> Option<BigRational> {
        match e {
            _ if e == x => Some(BigRational::one()),
            Expr::Pow(b, k) if **b == *x => rational(k),
            _ => None,
        }
    };
    let (b, n) = match other {
        Expr::Mul(v) => {
            let (c, y): (Vec<Expr>, Vec<Expr>) = v.iter().cloned().partition(|u| u.free_of(x));
            (mul(c), power_of(&mul(y))?)
        }
        o => (Expr::int(1), power_of(o)?),
    };
    if n.is_zero() || p.is_integer() {
        return None;
    }
    let s = p.denom().to_i64()?;
    let k = (&m + BigRational::one()) / &n;
    let u = Expr::sym("§b");
    let us = pow(u.clone(), Expr::int(s));
    let num = |q: BigRational| Expr::Num(Num::Rat(q));
    let one = BigRational::one();
    let sp = (&p * BigRational::from_integer(BigInt::from(s))).to_integer().to_i64()?;
    if k.is_integer() {
        // uˢ = a + b·xⁿ: xⁿ = (uˢ − a)/b; xᵐ dx = (1/n)·(xⁿ)^(k − 1) d(xⁿ)
        let y = div(sub(us.clone(), a), b.clone());
        let g = mul(vec![num(&one / &n), pow(y, num(&k - &one)), pow(u.clone(), Expr::int(sp)), div(mul(vec![Expr::int(s), pow(u.clone(), Expr::int(s - 1))]), b)]);
        let r = integ(&ratsimp(&simplify(&g)), &u, 1)?;
        return Some(subst(&r, &u, &pow(base.clone(), Expr::frac(1, s))));
    }
    let kp = &k + &p;
    if kp.is_integer() {
        // uˢ = (a + b·xⁿ)/xⁿ: xⁿ = a/(uˢ − b)
        let q = sub(us, b);
        let y = div(a.clone(), q.clone());
        let dy = neg(div(mul(vec![a, Expr::int(s), pow(u.clone(), Expr::int(s - 1))]), pow(q, Expr::int(2))));
        // xᵐ(a + bxⁿ)ᵖ dx = (1/n)·y^(k − 1 + p)·u^(sp) dy
        let g = mul(vec![num(&one / &n), pow(y, num(kp - one)), pow(u.clone(), Expr::int(sp)), dy]);
        let r = integ(&ratsimp(&simplify(&g)), &u, 1)?;
        let back = mul(vec![pow(base.clone(), Expr::frac(1, s)), pow(x.clone(), num(-n / BigRational::from_integer(BigInt::from(s))))]);
        return Some(subst(&r, &u, &back));
    }
    None
}

/// Raíces de la tangente: t = tan(x)^(1/n), dx = n·t^(n−1)/(1 + t^(2n)) dt.
fn tangent_root(f: &Expr, x: &Expr) -> Option<Expr> {
    let mut roots = Vec::new();
    roots_in(f, x, &mut roots);
    let base = roots.first()?.0.clone();
    let Expr::Fun(name, args) = &base else { return None };
    if name != "tan" && name != "cot" || roots.iter().any(|r| r.0 != base) {
        return None;
    }
    let (a, _) = linear(&args[0], x)?;
    let q = roots.iter().fold(BigInt::one(), |l, r| l.lcm(r.1.denom())).to_i64().filter(|q| *q <= 4)?;
    let t = Expr::sym("§t");
    let mut g = f.clone();
    for (_, r) in &roots {
        let k = (BigRational::from_integer(BigInt::from(q)) * r).to_integer().to_i64()?;
        g = g.replace(&pow(base.clone(), Expr::Num(Num::Rat(r.clone()))), &pow(t.clone(), Expr::int(k)));
    }
    g = g.replace(&base, &pow(t.clone(), Expr::int(q)));
    let sign = if name == "tan" { 1 } else { -1 };
    let dx = div(mul(vec![Expr::int(sign * q), pow(t.clone(), Expr::int(q - 1))]), mul(vec![a, add(vec![Expr::int(1), pow(t.clone(), Expr::int(2 * q))])]));
    let g = simplify(&mul(vec![g, dx]));
    if !g.free_of(x) {
        return None;
    }
    let r = integ(&ratsimp(&g), &t, 1)?;
    Some(subst(&r, &t, &pow(base, Expr::frac(1, q))))
}

/// La función inversa como variable: con u = asen x, x = sen u, √(1 − x²) = cos u.
fn inverse_function(f: &Expr, x: &Expr) -> Option<Expr> {
    fn find(e: &Expr, x: &Expr) -> Option<Expr> {
        match e {
            Expr::Fun(n, a) if a.len() == 1 && !a[0].free_of(x) && matches!(n.as_str(), "asin" | "acos" | "atan" | "log" | "asinh") => Some(e.clone()),
            _ => e.operands().into_iter().find_map(|o| find(o, x)),
        }
    }
    let k = find(f, x)?;
    let Expr::Fun(name, args) = &k else { return None };
    let (a, b) = linear(&args[0], x)?;
    let u = Expr::sym("§v");
    let (direct, root) = match name.as_str() {
        "asin" => (func("sin", vec![u.clone()]), Some(func("cos", vec![u.clone()]))),
        "acos" => (func("cos", vec![u.clone()]), Some(func("sin", vec![u.clone()]))),
        "atan" => (func("tan", vec![u.clone()]), None),
        "asinh" => (func("sinh", vec![u.clone()]), None),
        _ => (pow(Expr::sym("e"), u.clone()), None),
    };
    let sx = div(sub(direct.clone(), b), a);
    let mut g = f.replace(&k, &u);
    if let Some(r) = root {
        for e in [Expr::frac(1, 2), Expr::frac(-1, 2)] {
            let from = pow(simplify(&sub(Expr::int(1), pow(args[0].clone(), Expr::int(2)))), e.clone());
            g = g.replace(&from, &if e == Expr::frac(1, 2) { r.clone() } else { recip(r.clone()) });
        }
    }
    let g = simplify(&mul(vec![subst(&g, x, &sx), diff(&sx, &u)]));
    let r = integ(&g, &u, 3)?;
    Some(ratsimp_if_smaller(&subst(&r, &u, &k)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;

    #[test]
    fn risch_norman() {
        let x = Expr::sym("x");
        for s in [
            "x*e^x/(1 + x)^2",
            "e^x*(1 + x*log(x))/x",
            "(log(x) - 1)/log(x)^2",
            "2*x*e^(x^2)*log(x) + e^(x^2)/x",
            "x^2/(x*sin(x) + cos(x))^2",
            "asin(x)^2",
            "x*atan(x)^2",
            "log(x)/(1 + x)^2",
            "sin(x)/x^2",
            "sqrt(1 + sin(x))",
        ] {
            let f = simplify(&parse_expr(s).unwrap());
            let r = parallel(&f, &x).unwrap_or_else(|| panic!("no sale {s}"));
            assert!(differentiates_to(&simplify(&r), &f, &x), "{s} → {}", crate::text::linear(&r));
        }
        // Sin primitiva elemental: no se inventa ninguna.
        for s in ["e^(x^2)/log(x)", "sin(x)/log(x)", "x^x"] {
            assert_eq!(parallel(&simplify(&parse_expr(s).unwrap()), &x), None, "{s}");
        }
    }
}
