//! Factorización completa de polinomios con coeficientes enteros.
//!
//! En una variable: Cantor–Zassenhaus módulo un primo, elevación de Hensel y recombinación de
//! los factores. En varias: se sustituyen todas menos una por enteros, se factoriza y se
//! levantan los factores por grados en las demás. Si aquí un polinomio no se parte, es
//! irreducible sobre los racionales.

use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::mpoly::{content_in, MPoly, Mono};
use crate::poly::Poly;
use crate::reloj::{check, tick};

// ---------------------------------------------------------------------------
// Polinomios módulo un primo pequeño (de menor a mayor grado, sin ceros al final)
// ---------------------------------------------------------------------------

type Fp = Vec<u64>;

fn trim(a: &mut Fp) {
    while a.last() == Some(&0) {
        a.pop();
    }
}

fn pow_mod(mut b: u64, mut e: u64, p: u64) -> u64 {
    let mut r = 1;
    while e > 0 {
        if e & 1 == 1 {
            r = r * b % p;
        }
        b = b * b % p;
        e >>= 1;
    }
    r
}

fn inv(a: u64, p: u64) -> u64 {
    pow_mod(a, p - 2, p)
}

fn fsub(a: &Fp, b: &Fp, p: u64) -> Fp {
    let mut r: Fp = (0..a.len().max(b.len())).map(|i| (a.get(i).unwrap_or(&0) + p - b.get(i).unwrap_or(&0)) % p).collect();
    trim(&mut r);
    r
}

fn fmul(a: &Fp, b: &Fp, p: u64) -> Fp {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    tick();
    let mut r = vec![0u64; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            r[i + j] = (r[i + j] + x * y) % p;
        }
    }
    trim(&mut r);
    r
}

fn fdivmod(a: &Fp, b: &Fp, p: u64) -> (Fp, Fp) {
    let mut r = a.clone();
    if r.len() < b.len() {
        return (vec![], r);
    }
    let li = inv(*b.last().expect("divisor no nulo"), p);
    let mut q = vec![0u64; r.len() - b.len() + 1];
    while r.len() >= b.len() {
        let k = r.len() - b.len();
        let c = r[r.len() - 1] * li % p;
        q[k] = c;
        for (i, y) in b.iter().enumerate() {
            r[i + k] = (r[i + k] + p - c * y % p) % p;
        }
        trim(&mut r);
        if r.is_empty() {
            break;
        }
    }
    trim(&mut q);
    (q, r)
}

fn frem(a: &Fp, b: &Fp, p: u64) -> Fp {
    fdivmod(a, b, p).1
}

fn fmonic(a: &Fp, p: u64) -> Fp {
    let Some(l) = a.last() else { return vec![] };
    let li = inv(*l, p);
    a.iter().map(|x| x * li % p).collect()
}

fn fgcd(a: &Fp, b: &Fp, p: u64) -> Fp {
    let (mut a, mut b) = (a.clone(), b.clone());
    while !b.is_empty() {
        let r = frem(&a, &b, p);
        a = b;
        b = r;
    }
    fmonic(&a, p)
}

/// s·a + t·b = 1 (a y b primos entre sí).
fn fbezout(a: &Fp, b: &Fp, p: u64) -> (Fp, Fp) {
    let (mut r0, mut r1) = (a.clone(), b.clone());
    let (mut s0, mut s1): (Fp, Fp) = (vec![1], vec![]);
    let (mut t0, mut t1): (Fp, Fp) = (vec![], vec![1]);
    while !r1.is_empty() {
        let (q, r) = fdivmod(&r0, &r1, p);
        (r0, r1) = (r1, r);
        let s = fsub(&s0, &fmul(&q, &s1, p), p);
        (s0, s1) = (s1, s);
        let t = fsub(&t0, &fmul(&q, &t1, p), p);
        (t0, t1) = (t1, t);
    }
    let k = inv(r0[0], p);
    let scale = |v: Fp| v.into_iter().map(|x| x * k % p).collect();
    (scale(s0), scale(t0))
}

fn fpow_mod(b: &Fp, e: &BigInt, m: &Fp, p: u64) -> Fp {
    let mut r: Fp = vec![1];
    for i in (0..e.bits()).rev() {
        r = frem(&fmul(&r, &r, p), m, p);
        if e.bit(i) {
            r = frem(&fmul(&r, b, p), m, p);
        }
    }
    r
}

/// Producto de los factores de cada grado: (producto, grado de cada factor).
fn distinct_degree(f: &Fp, p: u64) -> Vec<(Fp, usize)> {
    let mut f = f.clone();
    let mut out = Vec::new();
    let x: Fp = vec![0, 1];
    let mut h = x.clone();
    let mut d = 1;
    let pe = BigInt::from(p);
    while f.len() > 2 * d {
        h = fpow_mod(&h, &pe, &f, p);
        let g = fgcd(&fsub(&h, &x, p), &f, p);
        if g.len() > 1 {
            f = fdivmod(&f, &g, p).0;
            h = frem(&h, &f, p);
            out.push((g, d));
        }
        d += 1;
    }
    if f.len() > 1 {
        let k = f.len() - 1;
        out.push((f, k));
    }
    out
}

/// Separa un producto de factores del mismo grado `d` (Cantor–Zassenhaus).
fn equal_degree(f: &Fp, d: usize, p: u64, seed: &mut u64) -> Vec<Fp> {
    let n = f.len() - 1;
    if n == d {
        return vec![fmonic(f, p)];
    }
    let e = (BigInt::from(p).pow(d as u32) - 1) / 2;
    loop {
        check();
        let mut r: Fp = (0..n)
            .map(|_| {
                *seed ^= *seed << 13;
                *seed ^= *seed >> 7;
                *seed ^= *seed << 17;
                *seed % p
            })
            .collect();
        trim(&mut r);
        if r.len() < 2 {
            continue;
        }
        let g = fgcd(&r, f, p);
        let g = if g.len() > 1 { g } else { fgcd(&fsub(&fpow_mod(&r, &e, f, p), &vec![1], p), f, p) };
        if g.len() > 1 && g.len() < f.len() {
            let q = fdivmod(f, &g, p).0;
            let mut out = equal_degree(&g, d, p, seed);
            out.extend(equal_degree(&q, d, p, seed));
            return out;
        }
    }
}

// ---------------------------------------------------------------------------
// Polinomios enteros (de menor a mayor grado), módulo pᵏ
// ---------------------------------------------------------------------------

type Zp = Vec<BigInt>;

fn ztrim(mut a: Zp) -> Zp {
    while a.last().is_some_and(|c| c.is_zero()) {
        a.pop();
    }
    a
}

fn zmod(a: &Zp, m: &BigInt) -> Zp {
    ztrim(a.iter().map(|c| c.mod_floor(m)).collect())
}

fn zadd(a: &Zp, b: &Zp, sign: i32) -> Zp {
    let z = BigInt::zero();
    ztrim((0..a.len().max(b.len())).map(|i| if sign > 0 { a.get(i).unwrap_or(&z) + b.get(i).unwrap_or(&z) } else { a.get(i).unwrap_or(&z) - b.get(i).unwrap_or(&z) }).collect())
}

fn zmul(a: &Zp, b: &Zp) -> Zp {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let mut r = vec![BigInt::zero(); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        if x.is_zero() {
            continue;
        }
        tick();
        for (j, y) in b.iter().enumerate() {
            r[i + j] += x * y;
        }
    }
    ztrim(r)
}

/// División entre un polinomio mónico, módulo m.
fn zdivmod_monic(a: &Zp, b: &Zp, m: &BigInt) -> (Zp, Zp) {
    let mut r = zmod(a, m);
    if r.len() < b.len() {
        return (vec![], r);
    }
    let mut q = vec![BigInt::zero(); r.len() - b.len() + 1];
    for k in (0..q.len()).rev() {
        tick();
        let c = r.get(k + b.len() - 1).cloned().unwrap_or_default();
        if c.is_zero() {
            continue;
        }
        for (i, y) in b.iter().enumerate() {
            r[i + k] = (&r[i + k] - &c * y).mod_floor(m);
        }
        q[k] = c;
    }
    (ztrim(q), ztrim(r))
}

fn lift_fp(a: &Fp) -> Zp {
    a.iter().map(|c| BigInt::from(*c)).collect()
}

/// Levanta f ≡ lc·Π fᵢ (mod p) a módulo `target` (una potencia de p); los fᵢ, mónicos.
fn hensel(f: &Zp, fs: &[Fp], p: u64, target: &BigInt) -> Vec<Zp> {
    let lc = f.last().expect("no es nulo").clone();
    if fs.len() == 1 {
        // f/lc, mónico módulo target.
        let li = crate::num::invmod(&lc, target).expect("el primo no divide al coeficiente principal");
        return vec![zmod(&f.iter().map(|c| c * &li).collect(), target)];
    }
    let (left, right) = fs.split_at(fs.len() / 2);
    let prod = |v: &[Fp]| v.iter().fold(vec![1u64], |a, b| fmul(&a, b, p));
    let lcp = lc.mod_floor(&BigInt::from(p)).to_u64().expect("cabe");
    let g0: Fp = prod(left).iter().map(|c| c * lcp % p).collect();
    let h0 = prod(right);
    let (s0, t0) = fbezout(&g0, &h0, p);
    let (mut g, mut h, mut s, mut t) = (lift_fp(&g0), lift_fp(&h0), lift_fp(&s0), lift_fp(&t0));
    let mut m = BigInt::from(p);
    while m < *target {
        let m2 = &m * &m;
        let e = zmod(&zadd(f, &zmul(&g, &h), -1), &m2);
        let (q, r) = zdivmod_monic(&zmul(&s, &e), &h, &m2);
        g = zmod(&zadd(&g, &zadd(&zmul(&t, &e), &zmul(&q, &g), 1), 1), &m2);
        h = zmod(&zadd(&h, &r, 1), &m2);
        let b = zmod(&zadd(&zadd(&zmul(&s, &g), &zmul(&t, &h), 1), &vec![BigInt::one()], -1), &m2);
        let (c, d) = zdivmod_monic(&zmul(&s, &b), &h, &m2);
        s = zmod(&zadd(&s, &d, -1), &m2);
        t = zmod(&zadd(&t, &zadd(&zmul(&t, &b), &zmul(&c, &g), 1), -1), &m2);
        m = m2;
    }
    let mut out = hensel(&zmod(&g, target), left, p, target);
    out.extend(hensel(&zmod(&h, target), right, p, target));
    out
}

fn zcontent(a: &Zp) -> BigInt {
    a.iter().fold(BigInt::zero(), |g, c| g.gcd(c))
}

fn zprimitive(a: &Zp) -> Zp {
    let mut g = zcontent(a);
    if a.last().is_some_and(|c| c.is_negative()) {
        g = -g;
    }
    a.iter().map(|c| c / &g).collect()
}

/// Cociente si la división es exacta en los enteros.
fn zdiv_exact(a: &Zp, b: &Zp) -> Option<Zp> {
    if a.len() < b.len() {
        return None;
    }
    let mut r = a.clone();
    let lb = b.last()?;
    let mut q = vec![BigInt::zero(); a.len() - b.len() + 1];
    for k in (0..q.len()).rev() {
        tick();
        let (c, rest) = r[k + b.len() - 1].div_rem(lb);
        if !rest.is_zero() {
            return None;
        }
        if c.is_zero() {
            continue;
        }
        for (i, y) in b.iter().enumerate() {
            r[i + k] -= &c * y;
        }
        q[k] = c;
    }
    r.iter().all(|c| c.is_zero()).then_some(q)
}

const PRIMES: [u64; 40] = [
    13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109, 113, 127, 131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 1009, 10_007, 1_000_003,
];

/// Factores irreducibles de un polinomio entero primitivo y sin cuadrados.
fn factor_zz(f: &Zp) -> Vec<Zp> {
    let n = f.len() - 1;
    if n <= 1 {
        return vec![f.clone()];
    }
    let lc = f[n].clone();
    // El primo que deja menos factores, y los grados que son posibles con todos.
    #[allow(clippy::type_complexity)]
    let mut best: Option<(u64, Vec<(Fp, usize)>, usize)> = None;
    let mut degrees: Option<Vec<bool>> = None;
    let mut tried = 0;
    for p in PRIMES {
        let bp = BigInt::from(p);
        if (&lc % &bp).is_zero() {
            continue;
        }
        let fp: Fp = f.iter().map(|c| c.mod_floor(&bp).to_u64().expect("cabe")).collect();
        let mut der: Fp = fp.iter().enumerate().skip(1).map(|(k, c)| c * (k as u64 % p) % p).collect();
        trim(&mut der);
        if der.is_empty() || fgcd(&fp, &der, p).len() != 1 {
            continue;
        }
        let dd = distinct_degree(&fmonic(&fp, p), p);
        let count: usize = dd.iter().map(|(g, d)| (g.len() - 1) / d).sum();
        if count == 1 {
            return vec![f.clone()];
        }
        let mut sums = vec![false; n + 1];
        sums[0] = true;
        for (g, d) in &dd {
            for _ in 0..(g.len() - 1) / d {
                for k in (*d..=n).rev() {
                    sums[k] |= sums[k - d];
                }
            }
        }
        let all: Vec<bool> = match &degrees {
            Some(old) => old.iter().zip(&sums).map(|(a, b)| *a && *b).collect(),
            None => sums,
        };
        if !all[1..n].iter().any(|b| *b) {
            return vec![f.clone()];
        }
        degrees = Some(all);
        if best.as_ref().is_none_or(|b| count < b.2) {
            best = Some((p, dd, count));
        }
        tried += 1;
        if tried == 6 {
            break;
        }
    }
    let (Some((p, dd, _)), Some(degrees)) = (best, degrees) else { return vec![f.clone()] };
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut fs: Vec<Fp> = dd.iter().flat_map(|(g, d)| equal_degree(g, *d, p, &mut seed)).collect();
    fs.sort_by_key(|g| g.len());
    // Cota de Mignotte para los coeficientes de un factor, por el coeficiente principal.
    let norm: BigInt = f.iter().map(|c| c * c).sum::<BigInt>();
    let bound = (norm.sqrt() + BigInt::one()) * BigInt::from(2).pow(n as u32 + 1) * lc.abs();
    let mut target = BigInt::from(p);
    while target <= bound {
        target = &target * &target;
    }
    let lifted = hensel(f, &fs, p, &target);
    recombine(f, lifted, &target, &degrees)
}

/// Junta los factores módulo pᵏ hasta dar con los de verdad.
fn recombine(f: &Zp, mut fs: Vec<Zp>, m: &BigInt, degrees: &[bool]) -> Vec<Zp> {
    let mut f = f.clone();
    let mut out = Vec::new();
    let half = m / 2;
    let sym = |c: &BigInt| {
        let c = c.mod_floor(m);
        if c > half {
            c - m
        } else {
            c
        }
    };
    let mut size = 1;
    'grow: while 2 * size <= fs.len() {
        let mut idx: Vec<usize> = (0..size).collect();
        loop {
            check();
            let deg: usize = idx.iter().map(|i| fs[*i].len() - 1).sum();
            if degrees.get(deg).copied().unwrap_or(false) {
                let lc = f.last().expect("no es nulo").clone();
                // Primero el término independiente, que es barato: tiene que dividir a lc·f(0).
                let c0 = sym(&idx.iter().fold(lc.clone(), |a, i| (a * &fs[*i][0]).mod_floor(m)));
                let ok = if f[0].is_zero() { true } else { !c0.is_zero() && (&lc * &f[0] % &c0).is_zero() };
                if ok {
                    let prod = idx.iter().fold(vec![lc.clone()], |a, i| zmod(&zmul(&a, &fs[*i]), m));
                    let cand = zprimitive(&ztrim(prod.iter().map(sym).collect()));
                    if let Some(q) = zdiv_exact(&f, &cand) {
                        out.push(cand);
                        f = q;
                        for i in idx.iter().rev() {
                            fs.remove(*i);
                        }
                        continue 'grow;
                    }
                }
            }
            // Siguiente combinación
            let r = fs.len();
            let Some(k) = (0..size).rev().find(|k| idx[*k] < r - size + k) else { break };
            idx[k] += 1;
            for j in k + 1..size {
                idx[j] = idx[j - 1] + 1;
            }
        }
        size += 1;
    }
    if f.len() > 1 {
        out.push(f);
    }
    out
}

/// Factores irreducibles de un polinomio primitivo sin cuadrados en una variable.
pub fn factor_square_free(p: &Poly) -> Vec<Poly> {
    let f: Zp = p.c.iter().map(|c| c.to_integer()).collect();
    factor_zz(&f).into_iter().map(|g| Poly::new(g.into_iter().map(BigRational::from_integer).collect())).collect()
}

// ---------------------------------------------------------------------------
// Varias variables
// ---------------------------------------------------------------------------

/// Factores irreducibles (primitivos) con su multiplicidad. El producto es `p` salvo el
/// número de delante.
pub fn factor_mpoly(p: &MPoly) -> Vec<(MPoly, u32)> {
    let mut out = Vec::new();
    split(&p.primitive().1, 1, &mut out);
    out.sort_by_key(|a| (a.0.total_degree(), a.0.t.len()));
    out
}

fn split(p: &MPoly, times: u32, out: &mut Vec<(MPoly, u32)>) {
    if p.is_const() {
        return;
    }
    let push = |f: MPoly, k: u32, out: &mut Vec<(MPoly, u32)>| match out.iter_mut().find(|(g, _)| *g == f) {
        Some(slot) => slot.1 += k,
        None => out.push((f, k)),
    };
    // Monomio común
    let mut p = p.clone();
    for i in 0..p.n {
        let low = p.t.keys().map(|m| m[i]).min().unwrap_or(0);
        if low > 0 {
            push(MPoly::var(p.n, i), low * times, out);
            p = MPoly { n: p.n, t: p.t.iter().map(|(m, c)| { let mut d = m.clone(); d[i] -= low; (d, c.clone()) }).collect() };
        }
    }
    let used = p.used();
    let Some(&x) = used.iter().min_by_key(|i| p.degree(**i)) else { return };
    // Lo que no lleva x va aparte.
    let c = content_in(&p, x);
    if !c.is_const() {
        split(&c.primitive().1, times, out);
        p = p.div_exact(&c).unwrap_or(p).primitive().1;
    }
    for (sf, k) in p.square_free(x) {
        for f in square_free_factors(&sf.primitive().1) {
            push(f.primitive().1, k * times, out);
        }
    }
}

fn to_univariate(p: &MPoly, x: usize) -> Option<Zp> {
    let mut v = vec![BigInt::zero(); p.degree(x) as usize + 1];
    for (m, c) in &p.t {
        if m.iter().enumerate().any(|(i, e)| i != x && *e > 0) {
            return None;
        }
        v[m[x] as usize] = c.clone();
    }
    Some(v)
}

/// Coeficientes en x (sobre Q) de cada monomio en las demás variables.
type Graded = BTreeMap<Mono, Poly>;

fn grade(m: &Mono) -> u32 {
    m.iter().sum()
}

fn graded_mul(a: &Graded, b: &Graded, max: u32) -> Graded {
    let mut r = Graded::new();
    for (ma, pa) in a {
        for (mb, pb) in b {
            if grade(ma) + grade(mb) > max {
                continue;
            }
            tick();
            let m: Mono = ma.iter().zip(mb).map(|(x, y)| x + y).collect();
            let q = pa.mul(pb);
            let e = r.entry(m).or_insert_with(Poly::zero);
            *e = e.add(&q);
        }
    }
    r.retain(|_, p| !p.is_zero());
    r
}

/// Inverso de `a` módulo `m`, en una variable sobre Q.
fn inverse_mod(a: &Poly, m: &Poly) -> Option<Poly> {
    let (mut r0, mut r1) = (m.clone(), a.divmod(m).1);
    let (mut s0, mut s1) = (Poly::zero(), Poly::constant(BigRational::one()));
    while !r1.is_zero() {
        let (q, r) = r0.divmod(&r1);
        (r0, r1) = (r1, r);
        let s = s0.sub(&q.mul(&s1));
        (s0, s1) = (s1, s);
    }
    (r0.degree() == 0 && !r0.is_zero()).then(|| s0.scale(&(BigRational::one() / r0.lead())).divmod(m).1)
}

fn square_free_factors(p: &MPoly) -> Vec<MPoly> {
    let whole = || vec![p.clone()];
    let used = p.used();
    if used.is_empty() {
        return vec![];
    }
    if used.len() == 1 {
        let x = used[0];
        let Some(u) = to_univariate(p, x) else { return whole() };
        return factor_zz(&u)
            .into_iter()
            .map(|f| MPoly { n: p.n, t: f.into_iter().enumerate().filter(|(_, c)| !c.is_zero()).map(|(k, c)| { let mut m = vec![0; p.n]; m[x] = k as u32; (m, c) }).collect() })
            .collect();
    }
    if let Some(&i) = used.iter().find(|i| p.degree(**i) == 1) {
        // De grado 1 en una variable: solo se separa lo que no la lleva.
        let c = content_in(p, i);
        let Some(q) = p.div_exact(&c).filter(|_| !c.is_const()) else { return whole() };
        let mut out = square_free_factors(&c.primitive().1);
        out.push(q.primitive().1);
        return out;
    }
    // Variable principal con coeficiente principal numérico; si no hay, un cambio y → y + c·x.
    let constant_lead = |q: &MPoly, x: usize| q.coeffs_in(x).last().is_some_and(|c| c.is_const());
    let mut order = used.clone();
    order.sort_by_key(|i| p.degree(*i));
    let mut shear: Vec<(usize, i64)> = Vec::new();
    let (x, q) = match order.iter().find(|i| constant_lead(p, **i)) {
        Some(&x) => (x, p.clone()),
        None => {
            let x = order[0];
            let mut found = None;
            for c in 1..=8i64 {
                let mut q = p.clone();
                let mut s = Vec::new();
                for (j, &y) in order[1..].iter().enumerate() {
                    let k = if j % 2 == 0 { c } else { -c - j as i64 };
                    q = q.compose(y, &MPoly::var(p.n, y).add(&MPoly::var(p.n, x).scale(&BigInt::from(k))));
                    s.push((y, k));
                }
                if constant_lead(&q, x) {
                    found = Some((q, s));
                    break;
                }
            }
            let Some((q, s)) = found else { return whole() };
            shear = s;
            (x, q)
        }
    };
    let others: Vec<usize> = q.used().into_iter().filter(|i| *i != x).collect();
    // Un punto en el que siga sin cuadrados; de los buenos, el que deje menos factores.
    let mut best: Option<(Vec<i64>, Vec<Zp>)> = None;
    let mut good = 0;
    for trial in 0..60i64 {
        check();
        let point: Vec<i64> = others.iter().enumerate().map(|(j, _)| if trial == 0 { 0 } else { ((trial * (2 * j as i64 + 1) * 7 + j as i64 * 3) % (2 * trial + 3)) - trial - 1 }).collect();
        let mut u = q.clone();
        for (i, v) in others.iter().zip(&point) {
            u = u.eval_int(*i, &BigInt::from(*v));
        }
        let Some(u) = to_univariate(&u, x) else { continue };
        if u.len() as u32 != q.degree(x) + 1 {
            continue;
        }
        let up = Poly::new(u.iter().map(|c| BigRational::from_integer(c.clone())).collect());
        if up.gcd(&up.derivative()).degree() > 0 {
            continue;
        }
        let fs = factor_zz(&zprimitive(&u));
        if fs.len() == 1 {
            return whole();
        }
        if best.as_ref().is_none_or(|b| fs.len() < b.1.len()) {
            best = Some((point, fs));
        }
        good += 1;
        if good == 4 {
            break;
        }
    }
    let Some((point, ufs)) = best else { return whole() };
    // Se lleva el punto al origen y se hace mónico en x.
    let mut moved = q.clone();
    for (i, v) in others.iter().zip(&point) {
        if *v != 0 {
            moved = moved.compose(*i, &MPoly::var(p.n, *i).add(&MPoly::constant(p.n, BigInt::from(*v))));
        }
    }
    let lead = moved.coeffs_in(x).pop().and_then(|c| c.as_const()).unwrap_or_else(BigInt::one);
    let mut goal = Graded::new();
    for (m, c) in &moved.t {
        let mut y = m.clone();
        let k = std::mem::take(&mut y[x]) as usize;
        let e = goal.entry(y).or_insert_with(Poly::zero);
        *e = e.add(&Poly::constant(BigRational::new(c.clone(), lead.clone())).shift(k));
    }
    let top = goal.keys().map(grade).max().unwrap_or(0);
    let base: Vec<Poly> = ufs.iter().map(|f| Poly::new(f.iter().map(|c| BigRational::from_integer(c.clone())).collect()).monic()).collect();
    let mut cof = Vec::new();
    for i in 0..base.len() {
        let rest = base.iter().enumerate().filter(|(j, _)| *j != i).fold(Poly::constant(BigRational::one()), |a, (_, f)| a.mul(f));
        let Some(s) = inverse_mod(&rest, &base[i]) else { return whole() };
        cof.push(s);
    }
    let origin: Mono = vec![0; p.n];
    let mut lifted: Vec<Graded> = base.iter().map(|f| Graded::from([(origin.clone(), f.clone())])).collect();
    for k in 1..=top {
        let mut prod = lifted[0].clone();
        for f in &lifted[1..] {
            prod = graded_mul(&prod, f, k);
        }
        let mut keys: Vec<Mono> = goal.keys().chain(prod.keys()).filter(|m| grade(m) == k).cloned().collect();
        keys.sort();
        keys.dedup();
        for m in keys {
            let e = goal.get(&m).cloned().unwrap_or_else(Poly::zero).sub(prod.get(&m).unwrap_or(&Poly::zero()));
            if e.is_zero() {
                continue;
            }
            for (i, f) in lifted.iter_mut().enumerate() {
                let d = e.mul(&cof[i]).divmod(&base[i]).1;
                if !d.is_zero() {
                    f.insert(m.clone(), d);
                }
            }
        }
    }
    // Deshace los cambios de un candidato y lo deja primitivo.
    let restore = |g: &Graded| -> MPoly {
        let den = g.values().flat_map(|p| p.c.iter()).fold(BigInt::one(), |l, c| l.lcm(c.denom()));
        let mut r = MPoly::zero(p.n);
        for (m, u) in g {
            for (k, c) in u.c.iter().enumerate().filter(|(_, c)| !c.is_zero()) {
                let mut d = m.clone();
                d[x] = k as u32;
                r.t.insert(d, c.numer() * (&den / c.denom()));
            }
        }
        for (i, v) in others.iter().zip(&point) {
            if *v != 0 {
                r = r.compose(*i, &MPoly::var(p.n, *i).sub(&MPoly::constant(p.n, BigInt::from(*v))));
            }
        }
        for (y, k) in &shear {
            r = r.compose(*y, &MPoly::var(p.n, *y).sub(&MPoly::var(p.n, x).scale(&BigInt::from(*k))));
        }
        r.primitive().1
    };
    let mut rest = p.clone();
    let mut out = Vec::new();
    let mut size = 1;
    'grow: while 2 * size <= lifted.len() {
        let mut idx: Vec<usize> = (0..size).collect();
        loop {
            check();
            let mut prod = lifted[idx[0]].clone();
            for i in &idx[1..] {
                prod = graded_mul(&prod, &lifted[*i], top);
            }
            let cand = restore(&prod);
            if !cand.is_const() {
                if let Some(q) = rest.div_exact(&cand) {
                    out.push(cand);
                    rest = q;
                    for i in idx.iter().rev() {
                        lifted.remove(*i);
                    }
                    continue 'grow;
                }
            }
            let r = lifted.len();
            let Some(k) = (0..size).rev().find(|k| idx[*k] < r - size + k) else { break };
            idx[k] += 1;
            for j in k + 1..size {
                idx[j] = idx[j - 1] + 1;
            }
        }
        size += 1;
    }
    if !rest.is_const() {
        out.push(rest);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpoly::tests::mp;

    fn count(s: &str, vars: &[&str]) -> usize {
        let p = mp(s, vars);
        let fs = factor_mpoly(&p);
        let prod = fs.iter().fold(MPoly::one(p.n), |a, (f, k)| a.mul(&f.pow(*k)));
        assert_eq!(prod.primitive().1, p.primitive().1, "{s}");
        fs.iter().map(|f| f.1 as usize).sum()
    }

    #[test]
    fn una_variable() {
        for (s, n) in [
            ("x^30 - 1", 8),
            ("(x^3 + x + 1)*(x^3 - x - 1)*(x^4 + x + 7)", 3),
            ("(x^5 - x + 3)*(x^5 + 2*x^2 + 1)", 2),
            // Swinnerton-Dyer: irreducible, pero se parte módulo cualquier primo.
            ("x^4 - 10*x^2 + 1", 1),
            ("x^8 - 40*x^6 + 352*x^4 - 960*x^2 + 576", 1),
            ("(2*x + 3)^2*(5*x^2 - 7)*(3*x^3 + x + 11)", 4),
            ("x^16 + x^8 + 1", 4),
        ] {
            assert_eq!(count(s, &["x"]), n, "{s}");
        }
    }

    #[test]
    fn varias_variables() {
        let v = ["a", "b", "c", "x", "y", "z"];
        for (s, n) in [
            ("(x^2 + y*x + 1)*(x - y^2 + 3)", 2),
            ("a^3 + b^3 + c^3 - 3*a*b*c", 2),
            ("(x*y + z)*(x - z^2)", 2),
            ("(x^2 + y^2 + z^2 - 1)*(x*y*z + 2)*(x + y)^2", 4),
            ("(a*x^2 + b*y)*(b*x^2 - a*y)", 2),
            ("x^4 + 4*y^4", 2),
            ("x^2 + y^2", 1),
            ("(x^3*y + z^2 - 2)*(x*z^3 - y^2 + 5)", 2),
            ("(a + b + c)^3 - a^3 - b^3 - c^3", 3),
        ] {
            assert_eq!(count(s, &v), n, "{s}");
        }
    }
}
