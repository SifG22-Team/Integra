//! Polinomios ortogonales (Legendre, Chebyshev, Hermite, Laguerre) y
//! números especiales exactos (Bernoulli, armónicos, Catalan, Stirling, particiones).

use crate::expr::Expr;
use crate::num::Num;
use crate::poly::expand;
use crate::simplify::{add, mul, neg, sub};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

/// Polinomio de Legendre P_n(x): (k+1) P_{k+1} = (2k+1) x P_k − k P_{k−1}.
pub fn legendre_p(n: usize, x: &Expr) -> Result<Expr, String> {
    if n > 40 {
        return Err("legendre_p: grado máximo 40.".into());
    }
    if n == 0 {
        return Ok(Expr::int(1));
    }
    if n == 1 {
        return Ok(x.clone());
    }
    let mut p0 = Expr::int(1);
    let mut p1 = x.clone();
    for k in 1..n {
        let kf = k as i64;
        let next = expand(&sub(
            mul(vec![Expr::frac(2 * kf + 1, kf + 1), x.clone(), p1.clone()]),
            mul(vec![Expr::frac(kf, kf + 1), p0]),
        ));
        p0 = p1;
        p1 = next;
    }
    Ok(p1)
}

/// Polinomio de Chebyshev de primera especie T_n(x): T_{k+1} = 2x T_k − T_{k−1}.
pub fn chebyshev_t(n: usize, x: &Expr) -> Result<Expr, String> {
    if n > 50 {
        return Err("chebyshev_t: grado máximo 50.".into());
    }
    if n == 0 {
        return Ok(Expr::int(1));
    }
    if n == 1 {
        return Ok(x.clone());
    }
    let mut t0 = Expr::int(1);
    let mut t1 = x.clone();
    for _ in 1..n {
        let next = expand(&sub(mul(vec![Expr::int(2), x.clone(), t1.clone()]), t0));
        t0 = t1;
        t1 = next;
    }
    Ok(t1)
}

/// Polinomio de Chebyshev de segunda especie U_n(x): U_{k+1} = 2x U_k − U_{k−1}, U_1 = 2x.
pub fn chebyshev_u(n: usize, x: &Expr) -> Result<Expr, String> {
    if n > 50 {
        return Err("chebyshev_u: grado máximo 50.".into());
    }
    if n == 0 {
        return Ok(Expr::int(1));
    }
    let two_x = mul(vec![Expr::int(2), x.clone()]);
    if n == 1 {
        return Ok(two_x);
    }
    let mut u0 = Expr::int(1);
    let mut u1 = two_x;
    for _ in 1..n {
        let next = expand(&sub(mul(vec![Expr::int(2), x.clone(), u1.clone()]), u0));
        u0 = u1;
        u1 = next;
    }
    Ok(u1)
}

/// Polinomio de Hermite (físicos) H_n(x): H_{k+1} = 2x H_k − 2k H_{k−1}.
pub fn hermite_h(n: usize, x: &Expr) -> Result<Expr, String> {
    if n > 40 {
        return Err("hermite_h: grado máximo 40.".into());
    }
    if n == 0 {
        return Ok(Expr::int(1));
    }
    let two_x = mul(vec![Expr::int(2), x.clone()]);
    if n == 1 {
        return Ok(two_x);
    }
    let mut h0 = Expr::int(1);
    let mut h1 = two_x;
    for k in 1..n {
        let next = expand(&sub(
            mul(vec![Expr::int(2), x.clone(), h1.clone()]),
            mul(vec![Expr::int(2 * k as i64), h0]),
        ));
        h0 = h1;
        h1 = next;
    }
    Ok(h1)
}

/// Polinomio de Laguerre L_n(x): (k+1) L_{k+1} = (2k + 1 − x) L_k − k L_{k−1}.
pub fn laguerre_l(n: usize, x: &Expr) -> Result<Expr, String> {
    if n > 40 {
        return Err("laguerre_l: grado máximo 40.".into());
    }
    if n == 0 {
        return Ok(Expr::int(1));
    }
    let l1_init = sub(Expr::int(1), x.clone());
    if n == 1 {
        return Ok(l1_init);
    }
    let mut l0 = Expr::int(1);
    let mut l1 = l1_init;
    for k in 1..n {
        let kf = k as i64;
        let coeff = sub(Expr::int(2 * kf + 1), x.clone());
        let next = expand(&add(vec![
            mul(vec![Expr::frac(1, kf + 1), coeff, l1.clone()]),
            neg(mul(vec![Expr::frac(kf, kf + 1), l0])),
        ]));
        l0 = l1;
        l1 = next;
    }
    Ok(l1)
}

/// n-ésimo número de Bernoulli B_n exacto (convención estándar B_1 = −1/2, B_2 = 1/6, B_12 = −691/2730).
pub fn bernoulli(n: usize) -> Result<Expr, String> {
    if n > 100 {
        return Err("bernoulli: n máximo 100.".into());
    }
    if n == 0 {
        return Ok(Expr::int(1));
    }
    if n == 1 {
        return Ok(Expr::frac(-1, 2));
    }
    if n % 2 == 1 {
        return Ok(Expr::int(0));
    }
    // Algoritmo de Akiyama-Tanigawa en BigRational (calcula B_n^+ y para n par coincide con B_n)
    let mut a: Vec<BigRational> = Vec::with_capacity(n + 1);
    for m in 0..=n {
        a.push(BigRational::new(BigInt::one(), BigInt::from(m + 1)));
        for j in (1..=m).rev() {
            let diff = &a[j - 1] - &a[j];
            a[j - 1] = BigRational::from_integer(BigInt::from(j)) * diff;
        }
    }
    Ok(Expr::Num(Num::Rat(a[0].clone())))
}

/// Número armónico generalizado H_n^(r) = Σ_{k=1}^n 1/k^r exacto.
pub fn harmonic(n: usize, r: u32) -> Result<Expr, String> {
    if n > 5_000 {
        return Err("harmonic: n máximo 5000.".into());
    }
    if r > 20 {
        return Err("harmonic: orden máximo 20.".into());
    }
    let mut acc = BigRational::zero();
    for k in 1..=n {
        let den = BigInt::from(k).pow(r);
        acc += BigRational::new(BigInt::one(), den);
    }
    Ok(Expr::Num(Num::Rat(acc)))
}

/// n-ésimo número de Catalan C_n = C(2n, n)/(n+1) exacto.
pub fn catalan_num(n: usize) -> Result<Expr, String> {
    if n > 1000 {
        return Err("catalan: n máximo 1000.".into());
    }
    let mut c = BigInt::one();
    for k in 0..n {
        c = (&c * BigInt::from(2 * (2 * k + 1))) / BigInt::from(k + 2);
    }
    Ok(Expr::Num(Num::big(c)))
}

/// Número de Stirling de segunda especie S(n, k) exacto: formas de particionar n elementos en k bloques no vacíos.
pub fn stirling2(n: usize, k: usize) -> Result<Expr, String> {
    if n > 500 {
        return Err("stirling2: n máximo 500.".into());
    }
    if k > n {
        return Ok(Expr::int(0));
    }
    if n == 0 && k == 0 {
        return Ok(Expr::int(1));
    }
    if k == 0 {
        return Ok(Expr::int(0));
    }
    let mut row = vec![BigInt::zero(); k + 1];
    row[0] = BigInt::one();
    for i in 1..=n {
        let lim = i.min(k);
        for j in (1..=lim).rev() {
            row[j] = BigInt::from(j) * &row[j] + &row[j - 1];
        }
        row[0] = BigInt::zero();
    }
    Ok(Expr::Num(Num::big(row[k].clone())))
}

/// Número de particiones enteras p(n) exacto por el teorema pentagonal de Euler.
pub fn partitions(n: usize) -> Result<Expr, String> {
    if n > 5_000 {
        return Err("partitions: n máximo 5000.".into());
    }
    let mut p = vec![BigInt::zero(); n + 1];
    p[0] = BigInt::one();
    for i in 1..=n {
        let mut acc = BigInt::zero();
        let mut k = 1i64;
        loop {
            let g1 = (k * (3 * k - 1) / 2) as usize;
            if g1 > i {
                break;
            }
            let sign = if k % 2 == 1 { 1 } else { -1 };
            if sign > 0 {
                acc += &p[i - g1];
            } else {
                acc -= &p[i - g1];
            }
            let g2 = (k * (3 * k + 1) / 2) as usize;
            if g2 <= i {
                if sign > 0 {
                    acc += &p[i - g2];
                } else {
                    acc -= &p[i - g2];
                }
            }
            k += 1;
        }
        p[i] = acc;
    }
    Ok(Expr::Num(Num::big(p[n].clone())))
}
