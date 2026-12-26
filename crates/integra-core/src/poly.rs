//! Polinomios en una variable con coeficientes racionales, y lo que se apoya en ellos:
//! desarrollar (`expand`), reducir a común denominador (`together`, `ratsimp`),
//! factorizar (`factor`) y descomponer en fracciones simples (`partfrac`).

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::expr::Expr;
use crate::mpoly::MPoly;
use crate::num::{factor_integer, Num};
use crate::reloj::{check, tick};
use crate::simplify::{add, div, func, mul, neg, num_den, pow, simplify};

#[derive(Clone, Debug, PartialEq)]
pub struct Poly {
    /// `c[k]` es el coeficiente de x^k; sin ceros al final.
    pub c: Vec<BigRational>,
}

fn rat(n: i64) -> BigRational {
    BigRational::from_integer(BigInt::from(n))
}

impl Poly {
    pub fn new(mut c: Vec<BigRational>) -> Poly {
        while c.last().is_some_and(|x| x.is_zero()) {
            c.pop();
        }
        Poly { c }
    }

    pub fn zero() -> Poly {
        Poly { c: vec![] }
    }

    pub fn constant(k: BigRational) -> Poly {
        Poly::new(vec![k])
    }

    pub fn x() -> Poly {
        Poly::new(vec![rat(0), rat(1)])
    }

    pub fn is_zero(&self) -> bool {
        self.c.is_empty()
    }

    /// Grado (el del polinomio nulo es 0, como el de las constantes).
    pub fn degree(&self) -> usize {
        self.c.len().saturating_sub(1)
    }

    pub fn lead(&self) -> BigRational {
        self.c.last().cloned().unwrap_or_else(BigRational::zero)
    }

    pub fn add(&self, o: &Poly) -> Poly {
        let n = self.c.len().max(o.c.len());
        Poly::new((0..n).map(|k| self.c.get(k).cloned().unwrap_or_default() + o.c.get(k).cloned().unwrap_or_default()).collect())
    }

    pub fn sub(&self, o: &Poly) -> Poly {
        self.add(&o.scale(&rat(-1)))
    }

    pub fn scale(&self, k: &BigRational) -> Poly {
        Poly::new(self.c.iter().map(|x| x * k).collect())
    }

    pub fn mul(&self, o: &Poly) -> Poly {
        if self.is_zero() || o.is_zero() {
            return Poly::zero();
        }
        let mut c = vec![BigRational::zero(); self.c.len() + o.c.len() - 1];
        for (i, a) in self.c.iter().enumerate() {
            if a.is_zero() {
                continue;
            }
            tick();
            for (j, b) in o.c.iter().enumerate() {
                c[i + j] += a * b;
            }
        }
        Poly::new(c)
    }

    pub fn shift(&self, k: usize) -> Poly {
        let mut c = vec![BigRational::zero(); k];
        c.extend(self.c.iter().cloned());
        Poly::new(c)
    }

    /// División con resto. El divisor no puede ser nulo.
    pub fn divmod(&self, d: &Poly) -> (Poly, Poly) {
        if d.is_zero() {
            return (Poly::zero(), self.clone());
        }
        let mut r = self.clone();
        let dd = d.degree();
        let dl = d.lead();
        let mut q = vec![BigRational::zero(); self.c.len().saturating_sub(dd).max(1)];
        while !r.is_zero() && r.degree() >= dd {
            check();
            let k = r.degree() - dd;
            let f = r.lead() / &dl;
            q[k] = f.clone();
            r = r.sub(&d.shift(k).scale(&f));
        }
        (Poly::new(q), r)
    }

    pub fn monic(&self) -> Poly {
        if self.is_zero() {
            return self.clone();
        }
        let l = self.lead();
        self.scale(&(BigRational::one() / l))
    }

    pub fn gcd(&self, o: &Poly) -> Poly {
        let (mut a, mut b) = (self.clone(), o.clone());
        while !b.is_zero() {
            let (_, r) = a.divmod(&b);
            a = b;
            b = r;
        }
        a.monic()
    }

    pub fn derivative(&self) -> Poly {
        Poly::new(self.c.iter().enumerate().skip(1).map(|(k, a)| a * rat(k as i64)).collect())
    }

    pub fn eval(&self, x: &BigRational) -> BigRational {
        let mut v = BigRational::zero();
        for a in self.c.iter().rev() {
            v = v * x + a;
        }
        v
    }

    /// Lo escribe como polinomio con coeficientes enteros primitivo y primer coeficiente
    /// positivo: devuelve (factor, polinomio) con `self = factor · polinomio`.
    pub fn primitive(&self) -> (BigRational, Poly) {
        if self.is_zero() {
            return (BigRational::zero(), self.clone());
        }
        let l = self.c.iter().fold(BigInt::one(), |acc, a| acc.lcm(a.denom()));
        let ints: Vec<BigInt> = self.c.iter().map(|a| (a * BigRational::from_integer(l.clone())).to_integer()).collect();
        let mut g = ints.iter().fold(BigInt::zero(), |acc, a| acc.gcd(a));
        if g.is_zero() {
            g = BigInt::one();
        }
        if ints.last().is_some_and(|a| a.is_negative()) {
            g = -g;
        }
        let p = Poly::new(ints.iter().map(|a| BigRational::from_integer(a / &g)).collect());
        (BigRational::new(g, l), p)
    }

    /// Descomposición libre de cuadrados (Yun): lista de (factor, multiplicidad).
    pub fn square_free(&self) -> Vec<(Poly, u32)> {
        let mut out = Vec::new();
        if self.degree() == 0 {
            return out;
        }
        let a = self.monic();
        let b = a.derivative();
        let mut c = a.gcd(&b);
        let mut w = a.divmod(&c).0;
        let mut i = 1;
        while c.degree() > 0 {
            let y = w.gcd(&c);
            let z = w.divmod(&y).0;
            if z.degree() > 0 {
                out.push((z, i));
            }
            i += 1;
            w = y.clone();
            c = c.divmod(&y).0;
        }
        if w.degree() > 0 {
            out.push((w, i));
        }
        out
    }

    /// Raíces racionales (sin repetir).
    pub fn rational_roots(&self) -> Vec<BigRational> {
        let (_, p) = self.primitive();
        let mut roots = Vec::new();
        if p.degree() == 0 {
            return roots;
        }
        let mut p = p;
        // Raíz 0
        while p.c.first().is_some_and(|a| a.is_zero()) {
            if !roots.contains(&BigRational::zero()) {
                roots.push(BigRational::zero());
            }
            p = Poly::new(p.c[1..].to_vec());
        }
        if p.degree() == 0 {
            return roots;
        }
        let a0 = p.c[0].to_integer().abs();
        let an = p.lead().to_integer().abs();
        let (Some(dp), Some(dq)) = (divisors(&a0), divisors(&an)) else { return roots };
        if dp.len() * dq.len() > 40_000 {
            return roots;
        }
        for q in &dq {
            for pp in &dp {
                for s in [1, -1] {
                    let r = BigRational::new(pp * BigInt::from(s), q.clone());
                    if !roots.contains(&r) && p.eval(&r).is_zero() {
                        roots.push(r);
                    }
                }
            }
        }
        roots
    }

    pub fn from_expr(e: &Expr, x: &str) -> Option<Poly> {
        let cs = coeffs(e, &Expr::sym(x))?;
        let mut out = Vec::with_capacity(cs.len());
        for c in cs {
            match c {
                Expr::Num(Num::Rat(r)) => out.push(r),
                _ => return None,
            }
        }
        Some(Poly::new(out))
    }

    pub fn to_expr(&self, x: &Expr) -> Expr {
        add(self
            .c
            .iter()
            .enumerate()
            .filter(|(_, a)| !a.is_zero())
            .map(|(k, a)| mul(vec![Expr::Num(Num::Rat(a.clone())), pow(x.clone(), Expr::int(k as i64))]))
            .collect())
    }
}

/// Divisores positivos de un entero (hasta un límite razonable).
fn divisors(n: &BigInt) -> Option<Vec<BigInt>> {
    if n.is_zero() {
        return Some(vec![BigInt::one()]);
    }
    if n.bits() > 120 {
        return None;
    }
    let f = factor_integer(n);
    let mut out = vec![BigInt::one()];
    for (p, e) in f {
        let mut next = Vec::new();
        for d in &out {
            let mut m = d.clone();
            for _ in 0..=e {
                next.push(m.clone());
                m *= &p;
            }
        }
        out = next;
        if out.len() > 5000 {
            return None;
        }
    }
    out.sort();
    Some(out)
}

/// Coeficientes de `e` como polinomio en `x` (de menor a mayor grado), si lo es. Los
/// coeficientes pueden llevar otras variables.
pub fn coeffs(e: &Expr, x: &Expr) -> Option<Vec<Expr>> {
    let e = expand(e);
    let terms: Vec<Expr> = match &e {
        Expr::Add(t) => t.clone(),
        other => vec![other.clone()],
    };
    let mut out: Vec<Vec<Expr>> = Vec::new();
    for t in terms {
        let factors: Vec<Expr> = match &t {
            Expr::Mul(f) => f.clone(),
            other => vec![other.clone()],
        };
        let mut k: usize = 0;
        let mut coef = Vec::new();
        for f in factors {
            if &f == x {
                k += 1;
            } else if let Expr::Pow(b, n) = &f {
                if **b == *x {
                    let n = n.as_i64().filter(|n| (0..=10_000).contains(n))?;
                    k += n as usize;
                } else if f.free_of(x) {
                    coef.push(f);
                } else {
                    return None;
                }
            } else if f.free_of(x) {
                coef.push(f);
            } else {
                return None;
            }
        }
        if out.len() <= k {
            out.resize(k + 1, Vec::new());
        }
        out[k].push(mul(coef));
    }
    let mut res: Vec<Expr> = out.into_iter().map(add).collect();
    while res.len() > 1 && res.last().is_some_and(|c| c.is_zero()) {
        res.pop();
    }
    if res.is_empty() {
        res.push(Expr::int(0));
    }
    Some(res)
}

pub fn is_polynomial(e: &Expr, x: &Expr) -> bool {
    coeffs(e, x).is_some()
}

// ---------------------------------------------------------------------------
// Desarrollar
// ---------------------------------------------------------------------------

/// Desarrolla productos y potencias enteras de sumas, en todos los niveles.
pub fn expand(e: &Expr) -> Expr {
    match e {
        Expr::Add(t) => add(t.iter().map(expand).collect()),
        Expr::Mul(f) => {
            let parts: Vec<Expr> = f.iter().map(expand).collect();
            parts.into_iter().fold(Expr::int(1), |acc, p| expand_product(&acc, &p))
        }
        Expr::Pow(b, n) => {
            let b = expand(b);
            match n.as_i64() {
                Some(k) if (2..=60).contains(&k) && matches!(b, Expr::Add(_)) => {
                    let mut r = b.clone();
                    for _ in 1..k {
                        r = expand_product(&r, &b);
                    }
                    r
                }
                Some(k) if (-60..=-2).contains(&k) && matches!(b, Expr::Add(_)) => {
                    let mut r = b.clone();
                    for _ in 1..(-k) {
                        r = expand_product(&r, &b);
                    }
                    pow(r, Expr::int(-1))
                }
                _ => pow(b, expand(n)),
            }
        }
        Expr::Fun(f, a) => func(f, a.iter().map(expand).collect()),
        other => other.map(expand),
    }
}

fn expand_product(r: &Expr, s: &Expr) -> Expr {
    if let Expr::Add(t) = r {
        return add(t.iter().map(|ti| expand_product(ti, s)).collect());
    }
    if let Expr::Add(t) = s {
        return add(t.iter().map(|ti| expand_product(r, ti)).collect());
    }
    mul(vec![r.clone(), s.clone()])
}

// ---------------------------------------------------------------------------
// Común denominador y simplificación de fracciones
// ---------------------------------------------------------------------------

/// Factores de un producto como pares (base, exponente).
fn powers_of(e: &Expr) -> Vec<(Expr, Expr)> {
    let fs = match e {
        Expr::Mul(f) => f.clone(),
        other => vec![other.clone()],
    };
    fs.into_iter()
        .map(|f| match f {
            Expr::Pow(b, n) => (*b, *n),
            other => (other, Expr::int(1)),
        })
        .collect()
}

/// Reduce una suma de fracciones a una sola fracción (sin simplificarla).
pub fn together(e: &Expr) -> Expr {
    match e {
        Expr::Add(t) => {
            let parts: Vec<(Expr, Expr)> = t.iter().map(|x| num_den(&together(x))).collect();
            // Denominador común: cada base con su mayor exponente; los números, su mcm.
            let mut num_lcm = BigInt::one();
            let mut bases: Vec<(Expr, Expr)> = Vec::new();
            for (_, d) in &parts {
                for (b, n) in powers_of(d) {
                    if let Some(k) = b.as_num().and_then(|k| k.as_integer()).filter(|_| n.is_one()) {
                        num_lcm = num_lcm.lcm(&k);
                        continue;
                    }
                    match bases.iter_mut().find(|(c, _)| *c == b) {
                        Some((_, m)) => {
                            if let (Some(a), Some(bn)) = (m.as_num(), n.as_num()) {
                                if bn.cmp_num(a) == std::cmp::Ordering::Greater {
                                    *m = n.clone();
                                }
                            }
                        }
                        None => bases.push((b, n)),
                    }
                }
            }
            let mut dfactors = vec![Expr::Num(Num::big(num_lcm))];
            dfactors.extend(bases.into_iter().map(|(b, n)| pow(b, n)));
            let den = mul(dfactors);
            let num = add(parts.into_iter().map(|(n, d)| expand(&mul(vec![n, div(den.clone(), d)]))).collect());
            div(num, den)
        }
        Expr::Mul(f) => mul(f.iter().map(together).collect()),
        Expr::Pow(b, n) => pow(together(b), (**n).clone()),
        Expr::Fun(f, a) => func(f, a.iter().map(together).collect()),
        other => other.map(together),
    }
}

/// Sustituye las partes que no son polinómicas (funciones, raíces…) por variables nuevas
/// para tratar la expresión como polinomio. Devuelve la expresión y las sustituciones.
fn kernelize(e: &Expr, subs: &mut Vec<(Expr, String)>) -> Expr {
    let fresh = |k: &Expr, subs: &mut Vec<(Expr, String)>| -> Expr {
        if let Some((_, n)) = subs.iter().find(|(x, _)| x == k) {
            return Expr::sym(n);
        }
        let n = format!("§{}", subs.len());
        subs.push((k.clone(), n.clone()));
        Expr::sym(&n)
    };
    match e {
        Expr::Add(t) => add(t.iter().map(|x| kernelize(x, subs)).collect()),
        Expr::Mul(f) => mul(f.iter().map(|x| kernelize(x, subs)).collect()),
        Expr::Pow(b, n) if n.is_integer() => pow(kernelize(b, subs), (**n).clone()),
        Expr::Pow(b, n) => {
            // x^(3/2) = (x^(1/2))^3
            if let Some(r) = n.as_num().and_then(|r| r.as_rational()).cloned() {
                if !r.numer().is_one() && !(-r.numer()).is_one() {
                    let unit = Expr::Num(Num::rat(BigInt::one(), r.denom().clone()));
                    let k = fresh(&pow((**b).clone(), unit), subs);
                    return pow(k, Expr::Num(Num::big(r.numer().clone())));
                }
            }
            fresh(e, subs)
        }
        Expr::Fun(..) => fresh(e, subs),
        Expr::Sym(s) if s == "pi" || s == "e" => fresh(e, subs),
        other => other.clone(),
    }
}

fn unkernelize(e: &Expr, subs: &[(Expr, String)]) -> Expr {
    let mut r = e.clone();
    for (k, n) in subs.iter().rev() {
        r = r.replace(&Expr::sym(n), k);
    }
    simplify(&r)
}

/// Simplifica una expresión racional: común denominador y factores comunes fuera.
pub fn ratsimp(e: &Expr) -> Expr {
    match e {
        Expr::Num(_) | Expr::Sym(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Plot(_) => return e.clone(),
        Expr::List(_) | Expr::Matrix(_) | Expr::Rel(..) => return e.map(ratsimp),
        _ => {}
    }
    let mut subs = Vec::new();
    let k = kernelize(e, &mut subs);
    // Simplifica también dentro de las funciones (evita llamadas redundantes en átomos).
    let subs: Vec<(Expr, String)> = subs
        .into_iter()
        .map(|(x, n)| {
            let x2 = match x {
                Expr::Sym(_) | Expr::Num(_) => x,
                other => other.map(ratsimp),
            };
            (x2, n)
        })
        .collect();
    let t = together(&k);
    let (n, d) = num_den(&t);
    let (n, d) = (expand(&n), expand(&d));
    let r = cancel(&n, &d);
    unkernelize(&r, &subs)
}

/// Cancela factores de un denominador monómico `d` con cada término de `n` sin factorizar en varias variables.
fn cancel_monomial_den(n: &Expr, d: &Expr) -> Option<Expr> {
    if matches!(d, Expr::Add(_)) {
        return None;
    }
    let d_factors = powers_of(d);
    // Extrae solo bases simbólicas con exponente entero positivo.
    let mut den_pows: Vec<(String, i64)> = Vec::new();
    for (b, e) in &d_factors {
        if let (Expr::Sym(s), Some(k)) = (b, e.as_i64()) {
            if k > 0 {
                den_pows.push((s.clone(), k));
            }
        }
    }
    if den_pows.is_empty() {
        return Some(div(n.clone(), d.clone()));
    }
    let terms: &[Expr] = match n {
        Expr::Add(v) => v.as_slice(),
        other => std::slice::from_ref(other),
    };
    let mut common = Vec::new();
    for (sym, dk) in &den_pows {
        let mut min_k = *dk;
        for t in terms {
            let mut tk = 0i64;
            for (b, e) in powers_of(t) {
                if b.is_sym(sym) {
                    if let Some(k) = e.as_i64() {
                        tk += k;
                    }
                }
            }
            min_k = min_k.min(tk);
            if min_k <= 0 {
                break;
            }
        }
        if min_k > 0 {
            common.push(pow(Expr::sym(sym), Expr::int(min_k)));
        }
    }
    if common.is_empty() {
        return Some(div(n.clone(), d.clone()));
    }
    let g = mul(common);
    let n2 = expand(&div(n.clone(), g.clone()));
    let d2 = div(d.clone(), g);
    Some(div(n2, d2))
}

/// Quita de n/d el divisor numérico común: (6·M·u² − 2·u)/2 = 3·M·u² − u.
fn reduce_content(n: &Expr, d: &Expr) -> (Expr, Expr) {
    let same = || (n.clone(), d.clone());
    let lead = |e: &Expr| -> Option<BigInt> {
        match e {
            Expr::Num(k) => k.as_integer(),
            Expr::Mul(v) => match v.first() {
                Some(Expr::Num(k)) => k.as_integer(),
                _ => Some(BigInt::one()),
            },
            _ => Some(BigInt::one()),
        }
    };
    let content = |e: &Expr| -> Option<BigInt> {
        match e {
            Expr::Add(v) => v.iter().map(lead).try_fold(BigInt::zero(), |g, c| Some(num_integer::Integer::gcd(&g, &c?))),
            o => lead(o),
        }
    };
    let (Some(a), Some(b)) = (content(n), content(d)) else { return same() };
    let g = num_integer::Integer::gcd(&a, &b);
    if g.is_zero() || g.is_one() {
        return same();
    }
    let k = Expr::Num(Num::Rat(BigRational::new(BigInt::one(), g)));
    (expand(&mul(vec![k.clone(), n.clone()])), expand(&mul(vec![k, d.clone()])))
}

/// n/d con los factores comunes fuera (exacto en una variable; por factores en varias).
fn cancel(n: &Expr, d: &Expr) -> Expr {
    if d.is_one() {
        return n.clone();
    }
    if n.is_zero() {
        return Expr::int(0);
    }
    let mut vars = n.symbols();
    for v in d.symbols() {
        if !vars.contains(&v) {
            vars.push(v);
        }
    }
    if vars.len() <= 1 {
        let x = vars.first().cloned().unwrap_or_else(|| "x".into());
        if let (Some(pn), Some(pd)) = (Poly::from_expr(n, &x), Poly::from_expr(d, &x)) {
            if pd.is_zero() {
                return Expr::und();
            }
            let g = pn.gcd(&pd);
            let (qn, _) = pn.divmod(&g);
            let (qd, _) = pd.divmod(&g);
            // Denominador con coeficientes enteros y primer coeficiente positivo.
            let (cd, pd2) = qd.primitive();
            let qn = qn.scale(&(BigRational::one() / cd));
            let xe = Expr::sym(&x);
            return div(qn.to_expr(&xe), pd2.to_expr(&xe));
        }
    }
    let (n, d) = &reduce_content(n, d);
    if d.is_one() {
        return n.clone();
    }
    // Denominador monómico en varias variables: evita factorización multivariante costosa.
    if let Some(fast) = cancel_monomial_den(n, d) {
        return fast;
    }
    // Varias variables: máximo común divisor de verdad.
    vars.sort();
    let frac = |e: &Expr| MPoly::from_expr(e, &vars);
    if let (Some((cn, pn)), Some((cd, pd))) = (frac(n), frac(d)) {
        let ve: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
        let (a, b) = crate::mpoly::reduce(pn, pd);
        let k = cn / cd;
        let a = a.scale(k.numer());
        let b = b.scale(k.denom());
        let (en, ed) = (a.to_expr(&ve), b.to_expr(&ve));
        return if ed.is_one() { en } else { div(en, ed) };
    }
    // Con coeficientes que no son racionales: se factorizan los dos y se tachan los iguales.
    let r = div(factor_polynomial(n), factor_polynomial(d));
    let (rn, rd) = num_den(&r);
    let (en, ed) = (expand(&rn), expand(&rd));
    if ed.is_one() {
        return en;
    }
    div(en, ed)
}

// ---------------------------------------------------------------------------
// Factorizar
// ---------------------------------------------------------------------------

/// Factoriza: enteros en primos, fracciones y polinomios sobre los racionales.
pub fn factor(e: &Expr) -> Expr {
    match e {
        Expr::Num(Num::Rat(r)) => {
            if r.is_integer() {
                return factor_int_expr(r.numer());
            }
            let n = factor_int_expr(r.numer());
            let d = factor_int_expr(r.denom());
            return Expr::fun("factored_frac", vec![n, d]);
        }
        Expr::List(_) | Expr::Matrix(_) | Expr::Rel(..) => return e.map(factor),
        _ => {}
    }
    let mut subs = Vec::new();
    let k = kernelize(e, &mut subs);
    let t = together(&k);
    let (n, d) = num_den(&t);
    let r = div(factor_polynomial(&expand(&n)), factor_polynomial(&expand(&d)));
    prefer_positive(&unkernelize(&r, &subs))
}

/// −(a − b)·c pasa a (b − a)·c: mejor sin el signo menos delante.
fn prefer_positive(e: &Expr) -> Expr {
    let Expr::Mul(f) = e else { return e.clone() };
    let Some(Expr::Num(c)) = f.first() else { return e.clone() };
    if !c.is_negative() {
        return e.clone();
    }
    let odd_sum = |x: &Expr| match x {
        Expr::Add(_) => true,
        Expr::Pow(b, k) => matches!(**b, Expr::Add(_)) && k.as_i64().is_some_and(|k| k % 2 != 0),
        _ => false,
    };
    let Some(k) = f.iter().position(odd_sum) else { return e.clone() };
    let mut g = f.clone();
    g[0] = Expr::Num(c.neg());
    let flip = |x: &Expr| match x {
        Expr::Add(v) => add(v.iter().map(|t| neg(t.clone())).collect()),
        other => neg(other.clone()),
    };
    g[k] = match &f[k] {
        Expr::Pow(b, n) => pow(flip(b), (**n).clone()),
        other => flip(other),
    };
    mul(g)
}

fn factor_int_expr(n: &BigInt) -> Expr {
    if n.abs() < BigInt::from(2) {
        return Expr::Num(Num::big(n.clone()));
    }
    let f = factor_integer(n);
    if f.len() == 1 && f[0].1 == 1 {
        return Expr::Num(Num::big(n.clone()));
    }
    let mut parts: Vec<Expr> = Vec::new();
    if n.is_negative() {
        parts.push(Expr::int(-1));
    }
    for (p, e) in f {
        let b = Expr::Num(Num::big(p));
        parts.push(if e == 1 { b } else { Expr::Pow(Box::new(b), Box::new(Expr::int(e as i64))) });
    }
    Expr::fun("factored", parts)
}

/// Quita las formas «factored» (enteros factorizados) para volver a operar con ellos, y el
/// «+ ...» de un desarrollo de Taylor: guardado en una variable se usa como su polinomio (para
/// dibujarlo junto a la función, sustituir o derivar, como en la práctica de Taylor).
pub fn unfactor(e: &Expr) -> Expr {
    match e {
        Expr::Fun(f, a) if f == "factored" => mul(a.iter().map(|x| simplify(&unfactor(x))).collect()),
        Expr::Fun(f, a) if f == "series" && !a.is_empty() => unfactor(&a[0]),
        Expr::Fun(f, a) if f == "factored_frac" && a.len() == 2 => div(unfactor(&a[0]), unfactor(&a[1])),
        Expr::Fun(f, a) if f == "§bigfloat" && a.len() == 2 => a[1].clone(),
        Expr::Num(_) | Expr::Sym(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Plot(_) => e.clone(),
        other => {
            let m = other.map(unfactor);
            if m == *other {
                m
            } else {
                simplify(&m)
            }
        }
    }
}

/// Factoriza un polinomio ya desarrollado (en una o varias variables).
pub fn factor_polynomial(p: &Expr) -> Expr {
    let vars = p.symbols();
    match vars.len() {
        0 => p.clone(),
        1 => {
            let x = Expr::sym(&vars[0]);
            match Poly::from_expr(p, &vars[0]) {
                Some(poly) => factor_univariate(&poly, &x),
                None => p.clone(),
            }
        }
        _ => factor_multivariate(p, &vars),
    }
}

/// Factorización de un polinomio en una variable sobre Q.
pub fn factor_univariate(p: &Poly, x: &Expr) -> Expr {
    if p.degree() == 0 {
        return Expr::Num(Num::Rat(p.lead()));
    }
    let (content, prim) = p.primitive();
    let mut parts = vec![Expr::Num(Num::Rat(content))];
    for (f, m) in irreducible_factors(&prim) {
        parts.push(pow(f.to_expr(x), Expr::int(m as i64)));
    }
    mul(parts)
}

/// Factores irreducibles (primitivos, con coeficientes enteros) y su multiplicidad. El
/// producto es el polinomio primitivo de partida.
pub fn irreducible_factors(p: &Poly) -> Vec<(Poly, u32)> {
    let mut out: Vec<(Poly, u32)> = Vec::new();
    for (sf, m) in p.square_free() {
        let mut rest = sf.primitive().1;
        for r in rest.rational_roots() {
            // (q x − p)
            let lin = Poly::new(vec![BigRational::from_integer(-r.numer().clone()), BigRational::from_integer(r.denom().clone())]);
            let (q, rem) = rest.divmod(&lin);
            if rem.is_zero() {
                rest = q;
                out.push((lin.primitive().1, m));
            }
        }
        let rest = rest.primitive().1;
        if rest.degree() == 0 {
            continue;
        }
        for f in crate::factores::factor_square_free(&rest) {
            out.push((f, m));
        }
    }
    out.sort_by(|a, b| a.0.degree().cmp(&b.0.degree()).then(a.0.c.len().cmp(&b.0.c.len())));
    out
}

/// Varias variables: factorización completa sobre los racionales (ver `factores`).
fn factor_multivariate(p: &Expr, vars: &[String]) -> Expr {
    let mut vars = vars.to_vec();
    vars.sort();
    let Some((content, q)) = MPoly::from_expr(p, &vars) else { return p.clone() };
    let ve: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
    let fs = crate::factores::factor_mpoly(&q);
    // El signo que se pierde al dejar cada factor con el término principal positivo.
    let sign = fs.iter().fold(true, |s, (f, k)| s ^ (f.lead().is_some_and(|l| l.1.is_negative()) && k % 2 == 1));
    let mut parts = vec![Expr::Num(Num::Rat(if sign { content } else { -content }))];
    parts.extend(fs.iter().map(|(f, k)| pow(f.to_expr(&ve), Expr::int(*k as i64))));
    mul(parts)
}

/// n / g si la división de polinomios es exacta (en una variable de g con coeficiente
/// principal numérico; los demás coeficientes pueden llevar otras letras).
pub fn div_exact(n: &Expr, g: &Expr) -> Option<Expr> {
    for v in g.symbols() {
        let x = Expr::sym(&v);
        let Some(gc) = coeffs(g, &x) else { continue };
        let dg = gc.len() - 1;
        if dg == 0 || !gc[dg].is_num() {
            continue;
        }
        let lead = gc[dg].clone();
        let mut rem = expand(n);
        let mut q = Vec::new();
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > 200 {
                return None;
            }
            if rem.is_zero() {
                return Some(add(q));
            }
            let rc = coeffs(&rem, &x)?;
            let dr = rc.len() - 1;
            if dr < dg {
                return None;
            }
            let t = mul(vec![div(rc[dr].clone(), lead.clone()), pow(x.clone(), Expr::int((dr - dg) as i64))]);
            rem = expand(&add(vec![rem, neg(mul(vec![t.clone(), g.clone()]))]));
            q.push(t);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Fracciones simples
// ---------------------------------------------------------------------------

/// Un término de la descomposición: numerador / factor^potencia.
#[derive(Clone, Debug)]
pub struct PartTerm {
    pub numer: Poly,
    pub factor: Poly,
    pub power: u32,
}

/// Descompone n/d (polinomios en una variable): parte entera y fracciones simples.
pub fn partial_fractions(n: &Poly, d: &Poly) -> Option<(Poly, Vec<PartTerm>)> {
    if d.is_zero() {
        return None;
    }
    let (q, r) = n.divmod(d);
    if r.is_zero() {
        return Some((q, vec![]));
    }
    let (dc, dprim) = d.primitive();
    // r/d = (r/dc) / dprim
    let r = r.scale(&(BigRational::one() / dc));
    let factors = irreducible_factors(&dprim);
    // Incógnitas: para cada factor f^m y cada j ≤ m, un numerador de grado < deg f.
    let mut columns: Vec<Poly> = Vec::new();
    let mut slots: Vec<(usize, u32, usize)> = Vec::new(); // (factor, j, grado del término)
    for (fi, (f, m)) in factors.iter().enumerate() {
        for j in 1..=*m {
            // dprim / f^j
            let mut fj = Poly::constant(rat(1));
            for _ in 0..j {
                fj = fj.mul(f);
            }
            let (cof, rem) = dprim.divmod(&fj);
            if !rem.is_zero() {
                return None;
            }
            for t in 0..f.degree() {
                columns.push(cof.shift(t));
                slots.push((fi, j, t));
            }
        }
    }
    let n_unknowns = columns.len();
    let n_eq = dprim.degree().max(r.degree() + 1);
    // Sistema: Σ u_k · columna_k = r, coeficiente a coeficiente.
    let mut m: Vec<Vec<BigRational>> = (0..n_eq)
        .map(|i| {
            let mut row: Vec<BigRational> = columns.iter().map(|c| c.c.get(i).cloned().unwrap_or_default()).collect();
            row.push(r.c.get(i).cloned().unwrap_or_default());
            row
        })
        .collect();
    let sol = solve_rational_system(&mut m, n_unknowns)?;
    let mut terms: Vec<PartTerm> = Vec::new();
    for (fi, (f, m)) in factors.iter().enumerate() {
        for j in 1..=*m {
            let mut numer = vec![BigRational::zero(); f.degree()];
            for (k, (sf, sj, t)) in slots.iter().enumerate() {
                if *sf == fi && *sj == j {
                    numer[*t] = sol[k].clone();
                }
            }
            let numer = Poly::new(numer);
            if !numer.is_zero() {
                terms.push(PartTerm { numer, factor: f.clone(), power: j });
            }
        }
    }
    Some((q, terms))
}

/// Resuelve un sistema lineal compatible determinado con racionales (Gauss-Jordan).
/// La última columna de `m` es el término independiente.
pub fn solve_rational_system(m: &mut [Vec<BigRational>], n: usize) -> Option<Vec<BigRational>> {
    let rows = m.len();
    let mut r = 0;
    let mut pivots = Vec::new();
    for c in 0..n {
        let Some(p) = (r..rows).find(|&i| !m[i][c].is_zero()) else { continue };
        m.swap(r, p);
        let inv = BigRational::one() / m[r][c].clone();
        for v in m[r].iter_mut() {
            *v = &*v * &inv;
        }
        for i in 0..rows {
            if i != r && !m[i][c].is_zero() {
                let f = m[i][c].clone();
                let pivot_row = m[r].clone();
                for (a, b) in m[i].iter_mut().zip(pivot_row.iter()) {
                    *a = &*a - &f * b;
                }
            }
        }
        pivots.push(c);
        r += 1;
        if r == rows {
            break;
        }
    }
    if pivots.len() < n {
        return None;
    }
    Some((0..n).map(|k| m[k][n].clone()).collect())
}

/// `partfrac(expr, x)`: fracciones simples de una expresión racional en `x`.
pub fn partfrac(e: &Expr, x: &str) -> Option<Expr> {
    let xe = Expr::sym(x);
    let t = together(e);
    let (n, d) = num_den(&t);
    let pn = Poly::from_expr(&expand(&n), x)?;
    let pd = Poly::from_expr(&expand(&d), x)?;
    let (q, terms) = partial_fractions(&pn, &pd)?;
    let mut out = vec![q.to_expr(&xe)];
    for t in terms {
        out.push(div(t.numer.to_expr(&xe), pow(t.factor.to_expr(&xe), Expr::int(t.power as i64))));
    }
    Some(add(out))
}

/// Máximo común divisor de dos polinomios en una variable (como expresiones).
pub fn poly_gcd(a: &Expr, b: &Expr) -> Option<Expr> {
    let mut vars = a.symbols();
    for v in b.symbols() {
        if !vars.contains(&v) {
            vars.push(v);
        }
    }
    if vars.len() > 1 {
        return None;
    }
    let x = vars.first().cloned().unwrap_or_else(|| "x".into());
    let pa = Poly::from_expr(a, &x)?;
    let pb = Poly::from_expr(b, &x)?;
    let g = pa.gcd(&pb);
    Some(g.primitive().1.to_expr(&Expr::sym(&x)))
}

/// Cociente y resto de la división de polinomios en `x`.
pub fn poly_divide(a: &Expr, b: &Expr, x: &str) -> Option<(Expr, Expr)> {
    let pa = Poly::from_expr(a, x)?;
    let pb = Poly::from_expr(b, x)?;
    if pb.is_zero() {
        return None;
    }
    let (q, r) = pa.divmod(&pb);
    let xe = Expr::sym(x);
    Some((q.to_expr(&xe), r.to_expr(&xe)))
}

pub fn neg_poly(p: &Poly) -> Poly {
    p.scale(&rat(-1))
}

/// Comprueba en pruebas que dos expresiones son iguales al desarrollarlas.
pub fn same(a: &Expr, b: &Expr) -> bool {
    let d = expand(&ratsimp(&add(vec![a.clone(), neg(b.clone())])));
    d.is_zero()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;

    fn ev(s: &str) -> Expr {
        simplify(&parse_expr(s).unwrap())
    }

    #[test]
    fn desarrollar() {
        assert_eq!(expand(&ev("(x+1)^2")), ev("x^2 + 2x + 1"));
        assert_eq!(expand(&ev("(x+y)(x-y)")), ev("x^2 - y^2"));
        assert_eq!(expand(&ev("(a+b)^3")), ev("a^3 + 3a^2 b + 3 a b^2 + b^3"));
    }

    #[test]
    fn factorizar() {
        assert_eq!(factor(&ev("x^2 - 1")), ev("(x-1)(x+1)"));
        assert_eq!(factor(&ev("x^3 - 6x^2 + 11x - 6")), ev("(x-1)(x-2)(x-3)"));
        assert_eq!(factor(&ev("2x^2 + 4x + 2")), ev("2(x+1)^2"));
        assert_eq!(factor(&ev("x^4 + 4")), ev("(x^2 - 2x + 2)(x^2 + 2x + 2)"));
        assert_eq!(factor(&ev("x^2 - y^2")), ev("(x - y)(x + y)"));
        assert_eq!(factor(&ev("6x^2 y + 3 x y^2")), ev("3 x y*(2x + y)"));
        assert_eq!(factor(&ev("x^2 + 1")), ev("x^2 + 1"));
        let f = factor(&ev("360"));
        assert!(matches!(f, Expr::Fun(ref n, ref a) if n == "factored" && a.len() == 3));
        assert_eq!(unfactor(&f), Expr::int(360));
    }

    #[test]
    fn simplificar_fracciones() {
        assert_eq!(ratsimp(&ev("(x^2 - 1)/(x - 1)")), ev("x + 1"));
        assert_eq!(ratsimp(&ev("1/x + 1/y")), ev("(x + y)/(x y)"));
        assert_eq!(ratsimp(&ev("(x^2 - y^2)/(x - y)")), ev("x + y"));
        assert_eq!(ratsimp(&ev("1/(x-1) - 1/(x+1)")), ev("2/(x^2 - 1)"));
    }

    #[test]
    fn fracciones_simples() {
        let r = partfrac(&ev("1/(x^2 - 1)"), "x").unwrap();
        assert!(same(&r, &ev("1/(2(x-1)) - 1/(2(x+1))")));
        let r = partfrac(&ev("(x^3 + 1)/(x^2 + x)"), "x").unwrap();
        assert!(same(&r, &ev("(x^3+1)/(x^2+x)")));
        let r = partfrac(&ev("1/(x*(x^2+1))"), "x").unwrap();
        assert!(same(&r, &ev("1/x - x/(x^2+1)")));
    }

    #[test]
    fn coeficientes_con_parametros() {
        let c = coeffs(&ev("a x^2 + b x + c"), &Expr::sym("x")).unwrap();
        assert_eq!(c, vec![Expr::sym("c"), Expr::sym("b"), Expr::sym("a")]);
        assert!(coeffs(&ev("sin(x) + x"), &Expr::sym("x")).is_none());
    }
}
