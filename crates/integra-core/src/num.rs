//! Números: racionales exactos de tamaño ilimitado y decimales (`f64`).
//!
//! Una operación entre un racional y un decimal da un decimal, como en Maxima.

use std::cmp::Ordering;
use std::fmt;

use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

#[derive(Clone, Debug)]
pub enum Num {
    Rat(BigRational),
    Float(f64),
}

impl PartialEq for Num {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Num::Rat(a), Num::Rat(b)) => a == b,
            (Num::Float(a), Num::Float(b)) => a.to_bits() == b.to_bits() || a == b,
            _ => false,
        }
    }
}

impl Eq for Num {}

/// Máximo de cifras que se permite a un resultado exacto (unas 200 000): más allá, la
/// potencia se deja sin calcular para no colgar el programa.
pub const MAX_DIGITS: f64 = 200_000.0;

impl Num {
    pub fn int(n: i64) -> Num {
        Num::Rat(BigRational::from_integer(BigInt::from(n)))
    }

    pub fn big(n: BigInt) -> Num {
        Num::Rat(BigRational::from_integer(n))
    }

    pub fn frac(p: i64, q: i64) -> Num {
        Num::Rat(BigRational::new(BigInt::from(p), BigInt::from(q)))
    }

    pub fn rat(p: BigInt, q: BigInt) -> Num {
        Num::Rat(BigRational::new(p, q))
    }

    pub fn float(f: f64) -> Num {
        Num::Float(f)
    }

    pub fn zero() -> Num {
        Num::int(0)
    }

    pub fn one() -> Num {
        Num::int(1)
    }

    pub fn is_zero(&self) -> bool {
        match self {
            Num::Rat(r) => r.is_zero(),
            Num::Float(f) => *f == 0.0,
        }
    }

    pub fn is_one(&self) -> bool {
        match self {
            Num::Rat(r) => r.is_one(),
            Num::Float(f) => *f == 1.0,
        }
    }

    pub fn is_minus_one(&self) -> bool {
        match self {
            Num::Rat(r) => *r == -BigRational::one(),
            Num::Float(f) => *f == -1.0,
        }
    }

    pub fn is_negative(&self) -> bool {
        match self {
            Num::Rat(r) => r.is_negative(),
            Num::Float(f) => *f < 0.0,
        }
    }

    pub fn is_positive(&self) -> bool {
        match self {
            Num::Rat(r) => r.is_positive(),
            Num::Float(f) => *f > 0.0,
        }
    }

    pub fn is_float(&self) -> bool {
        matches!(self, Num::Float(_))
    }

    /// Entero exacto (los decimales nunca lo son).
    pub fn is_integer(&self) -> bool {
        matches!(self, Num::Rat(r) if r.is_integer())
    }

    pub fn as_integer(&self) -> Option<BigInt> {
        match self {
            Num::Rat(r) if r.is_integer() => Some(r.to_integer()),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        self.as_integer().and_then(|n| n.to_i64())
    }

    pub fn as_rational(&self) -> Option<&BigRational> {
        match self {
            Num::Rat(r) => Some(r),
            Num::Float(_) => None,
        }
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            Num::Rat(r) => rat_to_f64(r),
            Num::Float(f) => *f,
        }
    }

    pub fn neg(&self) -> Num {
        match self {
            Num::Rat(r) => Num::Rat(-r),
            Num::Float(f) => Num::Float(-f),
        }
    }

    pub fn abs(&self) -> Num {
        if self.is_negative() {
            self.neg()
        } else {
            self.clone()
        }
    }

    pub fn add(&self, o: &Num) -> Num {
        match (self, o) {
            (Num::Rat(a), Num::Rat(b)) => Num::Rat(a + b),
            _ => Num::Float(self.to_f64() + o.to_f64()),
        }
    }

    pub fn sub(&self, o: &Num) -> Num {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &Num) -> Num {
        match (self, o) {
            (Num::Rat(a), Num::Rat(b)) => Num::Rat(a * b),
            _ => Num::Float(self.to_f64() * o.to_f64()),
        }
    }

    /// División; `None` si se divide entre cero exacto.
    pub fn div(&self, o: &Num) -> Option<Num> {
        match (self, o) {
            (_, Num::Rat(b)) if b.is_zero() => None,
            (Num::Rat(a), Num::Rat(b)) => Some(Num::Rat(a / b)),
            _ => Some(Num::Float(self.to_f64() / o.to_f64())),
        }
    }

    pub fn recip(&self) -> Option<Num> {
        Num::one().div(self)
    }

    /// Potencia entera exacta. `None` si la base es 0 y el exponente negativo, o si el
    /// resultado tendría demasiadas cifras.
    pub fn powi(&self, n: &BigInt) -> Option<Num> {
        match self {
            Num::Float(f) => Some(Num::Float(f.powf(n.to_f64()?))),
            Num::Rat(r) => {
                if r.is_zero() {
                    return if n.is_negative() {
                        None
                    } else if n.is_zero() {
                        Some(Num::one())
                    } else {
                        Some(Num::zero())
                    };
                }
                if r.abs().is_one() {
                    let odd = n.is_odd();
                    return Some(if r.is_negative() && odd { Num::int(-1) } else { Num::one() });
                }
                let e = n.abs().to_u32()?;
                let digits = e as f64 * (rat_to_f64(&r.abs()).log10().abs().max(1.0));
                if digits > MAX_DIGITS {
                    return None;
                }
                let p = num_traits::pow(r.clone(), e as usize);
                Some(Num::Rat(if n.is_negative() { p.recip() } else { p }))
            }
        }
    }

    pub fn numer(&self) -> Option<BigInt> {
        self.as_rational().map(|r| r.numer().clone())
    }

    pub fn denom(&self) -> Option<BigInt> {
        self.as_rational().map(|r| r.denom().clone())
    }

    pub fn cmp_num(&self, o: &Num) -> Ordering {
        match (self, o) {
            (Num::Rat(a), Num::Rat(b)) => a.cmp(b),
            _ => self.to_f64().partial_cmp(&o.to_f64()).unwrap_or(Ordering::Equal),
        }
    }
}

/// Convierte un racional en `f64` sin desbordar en los pasos intermedios.
pub fn rat_to_f64(r: &BigRational) -> f64 {
    if let (Some(n), Some(d)) = (r.numer().to_f64(), r.denom().to_f64()) {
        if n.is_finite() && d.is_finite() && d != 0.0 {
            return n / d;
        }
    }
    // Números enormes: se escala por potencias de 2.
    let nb = r.numer().bits() as i64;
    let db = r.denom().bits() as i64;
    let shift = nb - db - 60;
    let scaled = if shift > 0 {
        r.numer() / (r.denom() << (shift as usize))
    } else {
        (r.numer() << ((-shift) as usize)) / r.denom()
    };
    scaled.to_f64().unwrap_or(0.0) * 2f64.powi(shift as i32)
}

impl fmt::Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Num::Rat(r) if r.is_integer() => write!(f, "{}", r.numer()),
            Num::Rat(r) => write!(f, "{}/{}", r.numer(), r.denom()),
            Num::Float(x) => write!(f, "{}", format_float(*x)),
        }
    }
}

/// Decimal con hasta 16 cifras significativas (como Maxima), sin ceros de más; notación científica
/// para los muy grandes o muy pequeños.
pub fn format_float(x: f64) -> String {
    if x.is_nan() {
        return "indefinido".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "∞".into() } else { "-∞".into() };
    }
    if x == 0.0 {
        return "0.0".into();
    }
    let a = x.abs();
    // Con 16 cifras o menos, el decimal más corto que vuelve a dar el mismo número (9.2 y no
    // 9.199999999999999, que es lo que guarda el ordenador). Si hacen falta 17, se redondea a
    // 16 (0.1 + 0.2 = 0.3).
    let fixed = (1e-5..1e15).contains(&a);
    let short = if fixed { format!("{x}") } else { format!("{x:e}") };
    let mantissa = short.split('e').next().unwrap_or("");
    let digits = mantissa.chars().filter(|c| c.is_ascii_digit()).skip_while(|c| *c == '0').count();
    if digits <= 16 {
        return match short.split_once('e') {
            Some((m, e)) => format!("{}e{e}", if m.contains('.') { m.to_string() } else { format!("{m}.0") }),
            None if short.contains('.') => short,
            None => format!("{short}.0"),
        };
    }
    if !fixed {
        let s = format!("{:.15e}", x);
        // 1.23400000000000e5 -> 1.234e5
        if let Some((m, e)) = s.split_once('e') {
            let m = m.trim_end_matches('0').trim_end_matches('.');
            let m = if m.contains('.') { m.to_string() } else { format!("{m}.0") };
            return format!("{m}e{e}");
        }
        return s;
    }
    let digits = 16 - (a.log10().floor() as i32 + 1);
    let digits = digits.clamp(0, 17) as usize;
    let s = format!("{:.*}", digits, x);
    let s = if s.contains('.') { s.trim_end_matches('0').to_string() } else { s };
    if s.ends_with('.') {
        format!("{s}0")
    } else {
        s
    }
}

/// Raíz n-ésima entera exacta, si la hay.
pub fn exact_root(a: &BigInt, n: u32) -> Option<BigInt> {
    if a.is_negative() {
        if n % 2 == 1 {
            return exact_root(&-a, n).map(|r| -r);
        }
        return None;
    }
    let r = a.nth_root(n);
    if num_traits::pow(r.clone(), n as usize) == *a {
        Some(r)
    } else {
        None
    }
}

/// Saca de un entero positivo las potencias n-ésimas: a = c^n · d, con d lo más pequeño
/// posible (por divisiones de prueba hasta un límite, para no tardar con números enormes).
pub fn extract_power(a: &BigInt, n: u32) -> (BigInt, BigInt) {
    if let Some(r) = exact_root(a, n) {
        return (r, BigInt::one());
    }
    let mut c = BigInt::one();
    let mut d = a.clone();
    let mut p: u64 = 2;
    let limit: u64 = 100_000;
    while p <= limit {
        let pb = BigInt::from(p);
        let pn = num_traits::pow(pb.clone(), n as usize);
        if pn > d {
            break;
        }
        while (&d % &pn).is_zero() {
            d /= &pn;
            c *= &pb;
        }
        p += if p == 2 { 1 } else { 2 };
    }
    if let Some(r) = exact_root(&d, n) {
        c *= r;
        d = BigInt::one();
    }
    (c, d)
}

/// Factorización en primos: lista de (primo, exponente). Pruebas de división hasta un
/// millón y, para lo que quede, el método rho de Pollard.
pub fn factor_integer(n: &BigInt) -> Vec<(BigInt, u32)> {
    let mut out: Vec<(BigInt, u32)> = Vec::new();
    let mut m = n.abs();
    if m < BigInt::from(2) {
        return out;
    }
    let push = |p: BigInt, out: &mut Vec<(BigInt, u32)>| {
        if let Some(e) = out.iter_mut().find(|(q, _)| *q == p) {
            e.1 += 1;
        } else {
            out.push((p, 1));
        }
    };
    let mut p: u64 = 2;
    while p <= 1_000_000 {
        let pb = BigInt::from(p);
        if &pb * &pb > m {
            break;
        }
        while (&m % &pb).is_zero() {
            m /= &pb;
            push(pb.clone(), &mut out);
        }
        p += if p == 2 { 1 } else { 2 };
    }
    let mut stack = vec![m];
    while let Some(m) = stack.pop() {
        if m.is_one() {
            continue;
        }
        if is_probable_prime(&m) {
            push(m, &mut out);
            continue;
        }
        match pollard_rho(&m) {
            Some(d) => {
                stack.push(&m / &d);
                stack.push(d);
            }
            None => push(m, &mut out), // no se ha podido partir: se deja entero
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Prueba de Miller-Rabin con bases fijas (determinista hasta 3,3·10²⁴).
pub fn is_probable_prime(n: &BigInt) -> bool {
    let two = BigInt::from(2);
    if *n < two {
        return false;
    }
    for p in [2u32, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41] {
        let pb = BigInt::from(p);
        if *n == pb {
            return true;
        }
        if (n % &pb).is_zero() {
            return false;
        }
    }
    let one = BigInt::one();
    let nm1 = n - &one;
    let mut d = nm1.clone();
    let mut s = 0;
    while d.is_even() {
        d >>= 1;
        s += 1;
    }
    'next: for a in [2u32, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41] {
        let mut x = BigInt::from(a).modpow(&d, n);
        if x == one || x == nm1 {
            continue;
        }
        for _ in 1..s {
            x = x.modpow(&two, n);
            if x == nm1 {
                continue 'next;
            }
        }
        return false;
    }
    true
}

fn pollard_rho(n: &BigInt) -> Option<BigInt> {
    if n.is_even() {
        return Some(BigInt::from(2));
    }
    for c in 1u32..20 {
        let c = BigInt::from(c);
        let f = |x: &BigInt| (x * x + &c) % n;
        let mut x = BigInt::from(2);
        let mut y = x.clone();
        let mut d = BigInt::one();
        let mut steps = 0;
        while d.is_one() && steps < 200_000 {
            x = f(&x);
            y = f(&f(&y));
            d = (&x - &y).abs().gcd(n);
            steps += 1;
        }
        if !d.is_one() && d != *n {
            return Some(d);
        }
    }
    None
}

pub fn sign_of(n: &BigInt) -> i32 {
    match n.sign() {
        Sign::Minus => -1,
        Sign::NoSign => 0,
        Sign::Plus => 1,
    }
}

/// Función φ de Euler: cantidad de enteros en [1, n] coprimos con n.
pub fn totient(n: &BigInt) -> BigInt {
    if n <= &BigInt::zero() {
        return BigInt::zero();
    }
    if n.is_one() {
        return BigInt::one();
    }
    let mut res = n.clone();
    for (p, _) in factor_integer(n) {
        res = (res / &p) * (&p - BigInt::one());
    }
    res
}

/// Algoritmo extendido de Euclides: devuelve `(g, x, y)` con `a·x + b·y = g ≥ 0`.
pub fn egcd(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    let (mut old_r, mut r) = (a.clone(), b.clone());
    let (mut old_s, mut s) = (BigInt::one(), BigInt::zero());
    let (mut old_t, mut t) = (BigInt::zero(), BigInt::one());
    while !r.is_zero() {
        let q = &old_r / &r;
        let nr = &old_r - &q * &r;
        old_r = r;
        r = nr;
        let ns = &old_s - &q * &s;
        old_s = s;
        s = ns;
        let nt = &old_t - &q * &t;
        old_t = t;
        t = nt;
    }
    if old_r.is_negative() {
        (-old_r, -old_s, -old_t)
    } else {
        (old_r, old_s, old_t)
    }
}

/// Inverso modular a⁻¹ mod m (si mcd(a, m) = 1 y m > 0).
pub fn invmod(a: &BigInt, m: &BigInt) -> Option<BigInt> {
    if m <= &BigInt::zero() {
        return None;
    }
    let (g, x, _) = egcd(a, m);
    if !g.is_one() {
        return None;
    }
    Some(((x % m) + m) % m)
}

/// Exponenciación modular a^e mod m (admite exponentes enormes y negativos si existe inverso).
pub fn power_mod(base: &BigInt, exp: &BigInt, m: &BigInt) -> Option<BigInt> {
    if m <= &BigInt::zero() {
        return None;
    }
    if m.is_one() {
        return Some(BigInt::zero());
    }
    if exp.is_negative() {
        let inv = invmod(base, m)?;
        return Some(inv.modpow(&(-exp), m));
    }
    let b = ((base % m) + m) % m;
    Some(b.modpow(exp, m))
}

/// Teorema Chino del Resto: resuelve x ≡ r_i (mod m_i), devuelve `(x, M)`.
pub fn crt(rems: &[BigInt], mods: &[BigInt]) -> Option<(BigInt, BigInt)> {
    if rems.is_empty() || rems.len() != mods.len() || mods.iter().any(|m| m <= &BigInt::zero()) {
        return None;
    }
    let mut x = ((&rems[0] % &mods[0]) + &mods[0]) % &mods[0];
    let mut m = mods[0].clone();
    for (r, mi) in rems.iter().zip(mods.iter()).skip(1) {
        let (g, s, _) = egcd(&m, mi);
        let diff = r - &x;
        if !(&diff % &g).is_zero() {
            return None;
        }
        let m_div_g = &m / &g;
        let mi_div_g = mi / &g;
        let k = ((&diff / &g) * s) % &mi_div_g;
        let lcm = &m_div_g * mi;
        x = ((&x + &m * k) % &lcm + &lcm) % &lcm;
        m = lcm;
    }
    Some((x, m))
}

/// Número de Fibonacci exacto F(n) por duplicación rápida O(log n).
pub fn fibonacci(n: u64) -> BigInt {
    fn fast(n: u64) -> (BigInt, BigInt) {
        if n == 0 {
            return (BigInt::zero(), BigInt::one());
        }
        let (a, b) = fast(n >> 1);
        let two_b_minus_a = (&b << 1) - &a;
        let c = &a * two_b_minus_a;
        let d = &a * &a + &b * &b;
        if n & 1 == 0 {
            (c, d)
        } else {
            let sum = &c + &d;
            (d, sum)
        }
    }
    fast(n).0
}

/// Fracción continua `[a₀, a₁, …]` de un racional exacto o decimal.
pub fn continued_fraction_rat(r: &BigRational, max_terms: usize) -> Vec<BigInt> {
    let mut cur = r.clone();
    let mut out = Vec::new();
    for _ in 0..max_terms {
        let fl = cur.floor().to_integer();
        out.push(fl.clone());
        let frac = cur - BigRational::from_integer(fl);
        if frac.is_zero() {
            break;
        }
        cur = frac.recip();
    }
    out
}

pub fn continued_fraction_f64(mut x: f64, max_terms: usize) -> Vec<i64> {
    let mut out = Vec::new();
    for _ in 0..max_terms {
        if !x.is_finite() {
            break;
        }
        let fl = x.floor();
        if fl.abs() > 1e15 {
            break;
        }
        out.push(fl as i64);
        let frac = x - fl;
        if frac.abs() < 1e-11 {
            break;
        }
        x = 1.0 / frac;
    }
    out
}

/// Evalúa la convergente exacta de una fracción continua `[a₀, a₁, …]`.
pub fn cf_value(terms: &[BigInt]) -> Option<BigRational> {
    if terms.is_empty() {
        return None;
    }
    let mut r = BigRational::from_integer(terms.last()?.clone());
    for a in terms.iter().rev().skip(1) {
        if r.is_zero() {
            return None;
        }
        r = BigRational::from_integer(a.clone()) + r.recip();
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimales_legibles() {
        assert_eq!(format_float(0.1 + 0.2), "0.3");
        assert_eq!(format_float(2.0), "2.0");
        assert_eq!(format_float(1.234567890123456), "1.234567890123456");
        assert_eq!(format_float(2f64.sqrt()), "1.414213562373095");
        assert_eq!(format_float(1e20), "1.0e20");
        assert_eq!(format_float(-0.5), "-0.5");
    }

    #[test]
    fn raices_y_factores() {
        assert_eq!(extract_power(&BigInt::from(72), 2), (BigInt::from(6), BigInt::from(2)));
        assert_eq!(extract_power(&BigInt::from(64), 3), (BigInt::from(4), BigInt::from(1)));
        let f = factor_integer(&BigInt::from(360));
        assert_eq!(f, vec![(BigInt::from(2), 3), (BigInt::from(3), 2), (BigInt::from(5), 1)]);
        // 2^61 - 1 es primo; (10^9+7)(10^9+9) se parte con rho.
        assert!(is_probable_prime(&BigInt::from(2305843009213693951u64)));
        let f = factor_integer(&(BigInt::from(1_000_000_007u64) * BigInt::from(1_000_000_009u64)));
        assert_eq!(f.len(), 2);
    }

    #[test]
    fn racionales_enormes_a_decimal() {
        let big = num_traits::pow(BigInt::from(10), 400);
        let r = BigRational::new(big.clone() * 3, big);
        assert!((rat_to_f64(&r) - 3.0).abs() < 1e-12);
    }
}
