//! Análisis complejo simbólico: series de Laurent, polos, residuos exactos y
//! evaluación de integrales reales impropias por el teorema de los residuos y el lema de Jordan.

use crate::calculus::{self, diff, ratsimp_if_smaller};
use crate::expr::Expr;
use crate::numeric;
use crate::poly::{coeffs, expand, ratsimp, together};
use crate::simplify::{add, cos, div, exp, func, ln, mul, neg, num_den, pow, recip, simplify, sin, sqrt, sub, subst};
use crate::solve;

/// Serie de Laurent truncada: `val` es el exponente mínimo (puede ser negativo) y
/// `c[k]` es el coeficiente de `w^(val + k)`.
#[derive(Clone, Debug)]
struct Laurent {
    val: i32,
    c: Vec<Expr>,
}

impl Laurent {
    fn trim(&mut self) {
        while self.c.len() > 1 && self.c.first().is_some_and(is_c_zero) {
            self.c.remove(0);
            self.val += 1;
        }
        if self.c.iter().all(is_c_zero) {
            self.val = 0;
            self.c = vec![Expr::int(0)];
        }
    }

    fn zero() -> Self {
        Laurent { val: 0, c: vec![Expr::int(0)] }
    }

    fn constant(e: Expr, n: usize) -> Self {
        let mut c = vec![Expr::int(0); n.max(1)];
        c[0] = complex_simp(&e);
        let mut s = Laurent { val: 0, c };
        s.trim();
        s
    }

    fn var(n: usize) -> Self {
        let mut c = vec![Expr::int(0); n.max(1)];
        c[0] = Expr::int(1);
        Laurent { val: 1, c }
    }

    fn coeff_at(&self, k: i32) -> Expr {
        if k < self.val {
            return Expr::int(0);
        }
        let idx = (k - self.val) as usize;
        self.c.get(idx).cloned().unwrap_or_else(|| Expr::int(0))
    }

    fn is_zero(&self) -> bool {
        self.c.iter().all(is_c_zero)
    }

    fn add_s(&self, other: &Self, len: usize) -> Self {
        if self.is_zero() {
            return other.clone();
        }
        if other.is_zero() {
            return self.clone();
        }
        let v = self.val.min(other.val);
        let max_k = (self.val + self.c.len() as i32)
            .min(other.val + other.c.len() as i32)
            .max(v + 1);
        let m = ((max_k - v) as usize).min(len);
        let mut c = Vec::with_capacity(m);
        for i in 0..m {
            let k = v + i as i32;
            c.push(complex_simp(&add(vec![self.coeff_at(k), other.coeff_at(k)])));
        }
        let mut s = Laurent { val: v, c };
        s.trim();
        s
    }

    fn mul_s(&self, other: &Self, len: usize) -> Self {
        if self.is_zero() || other.is_zero() {
            return Laurent::zero();
        }
        let m = self.c.len().min(other.c.len()).min(len);
        let mut c = vec![Expr::int(0); m];
        for (i, slot) in c.iter_mut().enumerate() {
            let mut acc = Vec::new();
            for j in 0..=i {
                if !is_c_zero(&self.c[j]) && !is_c_zero(&other.c[i - j]) {
                    acc.push(mul(vec![self.c[j].clone(), other.c[i - j].clone()]));
                }
            }
            *slot = if acc.is_empty() { Expr::int(0) } else { complex_simp(&add(acc)) };
        }
        let mut s = Laurent { val: self.val + other.val, c };
        s.trim();
        s
    }

    fn inv_s(&self, len: usize) -> Option<Self> {
        let mut a = self.clone();
        a.trim();
        if a.is_zero() {
            return None;
        }
        let m = a.c.len().min(len);
        let a0 = a.c[0].clone();
        let inv_a0 = complex_simp(&recip(a0));
        let mut b = vec![Expr::int(0); m];
        b[0] = inv_a0.clone();
        for k in 1..m {
            let mut acc = Vec::new();
            for j in 1..=k {
                if j < a.c.len() && !is_c_zero(&a.c[j]) && !is_c_zero(&b[k - j]) {
                    acc.push(mul(vec![a.c[j].clone(), b[k - j].clone()]));
                }
            }
            if !acc.is_empty() {
                b[k] = complex_simp(&neg(mul(vec![inv_a0.clone(), add(acc)])));
            }
        }
        let mut s = Laurent { val: -a.val, c: b };
        s.trim();
        Some(s)
    }

    fn pow_int(&self, n: i64, len: usize) -> Option<Self> {
        if n == 0 {
            return Some(Laurent::constant(Expr::int(1), len));
        }
        if n < 0 {
            let inv = self.inv_s(len)?;
            return inv.pow_int(-n, len);
        }
        let mut base = self.clone();
        let mut exp_n = n as u64;
        let mut acc = Laurent::constant(Expr::int(1), len);
        while exp_n > 0 {
            if exp_n & 1 == 1 {
                acc = acc.mul_s(&base, len);
            }
            exp_n >>= 1;
            if exp_n > 0 {
                base = base.mul_s(&base, len);
            }
        }
        Some(acc)
    }
}

/// Simplifica una expresión posiblemente compleja aplicando i² = −1 y forma binómica limpia.
pub fn complex_simp(e: &Expr) -> Expr {
    let e = simplify(e);
    if e.free_of_sym("i") {
        return ratsimp_if_smaller(&e);
    }
    let (re, im) = split_re_im(&e);
    let re = ratsimp_if_smaller(&simplify(&re));
    let im = ratsimp_if_smaller(&simplify(&im));
    if im.is_zero() {
        re
    } else if re.is_zero() {
        simplify(&mul(vec![im, Expr::sym("i")]))
    } else {
        simplify(&add(vec![re, mul(vec![im, Expr::sym("i")])]))
    }
}

fn is_c_zero(e: &Expr) -> bool {
    if e.is_zero() {
        return true;
    }
    let s = complex_simp(e);
    s.is_zero()
}

/// Descompone una expresión algebraica/exponencial en parte real e imaginaria `(Re, Im)`.
pub fn split_re_im(e: &Expr) -> (Expr, Expr) {
    let z = Expr::sym("i");
    if e.free_of(&z) {
        return (e.clone(), Expr::int(0));
    }
    match e {
        Expr::Sym(s) if s == "i" => (Expr::int(0), Expr::int(1)),
        Expr::Add(ts) => {
            let (mut rs, mut is) = (Vec::new(), Vec::new());
            for t in ts {
                let (r, i) = split_re_im(t);
                rs.push(r);
                is.push(i);
            }
            (add(rs), add(is))
        }
        Expr::Mul(fs) => {
            let (mut r, mut i) = (Expr::int(1), Expr::int(0));
            for f in fs {
                let (fr, fi) = split_re_im(f);
                let nr = sub(mul(vec![r.clone(), fr.clone()]), mul(vec![i.clone(), fi.clone()]));
                let ni = add(vec![mul(vec![r, fi]), mul(vec![i, fr])]);
                r = nr;
                i = ni;
            }
            (r, i)
        }
        Expr::Pow(b, n) if **b == Expr::sym("e") => {
            let (a, bi) = split_re_im(n);
            let ea = if a.is_zero() { Expr::int(1) } else { exp(a) };
            (mul(vec![ea.clone(), cos(bi.clone())]), mul(vec![ea, sin(bi)]))
        }
        Expr::Pow(b, n) => {
            if let Some(k) = n.as_i64() {
                if k == 0 {
                    return (Expr::int(1), Expr::int(0));
                }
                if k == -1 {
                    let (a, bi) = split_re_im(b);
                    let den = add(vec![pow(a.clone(), Expr::int(2)), pow(bi.clone(), Expr::int(2))]);
                    return (div(a, den.clone()), div(neg(bi), den));
                }
                if k > 0 && k <= 16 {
                    let (br, bi) = split_re_im(b);
                    let (mut r, mut i) = (Expr::int(1), Expr::int(0));
                    for _ in 0..k {
                        let nr = sub(mul(vec![r.clone(), br.clone()]), mul(vec![i.clone(), bi.clone()]));
                        let ni = add(vec![mul(vec![r, bi.clone()]), mul(vec![i, br.clone()])]);
                        r = nr;
                        i = ni;
                    }
                    return (r, i);
                }
                if (-16..0).contains(&k) {
                    let (pr, pi) = split_re_im(&pow((**b).clone(), Expr::int(-k)));
                    let den = add(vec![pow(pr.clone(), Expr::int(2)), pow(pi.clone(), Expr::int(2))]);
                    return (div(pr, den.clone()), div(neg(pi), den));
                }
            }
            (e.clone(), Expr::int(0))
        }
        Expr::Fun(f, a) if a.len() == 1 => {
            let (u, v) = split_re_im(&a[0]);
            if v.is_zero() {
                return (func(f, vec![u]), Expr::int(0));
            }
            match f.as_str() {
                "exp" => {
                    let eu = if u.is_zero() { Expr::int(1) } else { exp(u) };
                    (mul(vec![eu.clone(), cos(v.clone())]), mul(vec![eu, sin(v)]))
                }
                "sin" => (
                    mul(vec![sin(u.clone()), func("cosh", vec![v.clone()])]),
                    mul(vec![cos(u), func("sinh", vec![v])]),
                ),
                "cos" => (
                    mul(vec![cos(u.clone()), func("cosh", vec![v.clone()])]),
                    neg(mul(vec![sin(u), func("sinh", vec![v])])),
                ),
                "sinh" => (
                    mul(vec![func("sinh", vec![u.clone()]), cos(v.clone())]),
                    mul(vec![func("cosh", vec![u]), sin(v)]),
                ),
                "cosh" => (
                    mul(vec![func("cosh", vec![u.clone()]), cos(v.clone())]),
                    mul(vec![func("sinh", vec![u]), sin(v)]),
                ),
                _ => (e.clone(), Expr::int(0)),
            }
        }
        _ => (e.clone(), Expr::int(0)),
    }
}

/// Evalúa numéricamente `(Re, Im)` de una expresión compleja sin variables libres.
pub fn eval_complex_f64(e: &Expr) -> Option<(f64, f64)> {
    let (r, i) = split_re_im(e);
    Some((numeric::approx(&r)?, numeric::approx(&i)?))
}

/// Expansión de Laurent de `f(w)` alrededor de `w = 0` con `terms` términos relativos.
fn laurent_at_zero(f: &Expr, w: &Expr, terms: usize) -> Option<Laurent> {
    if f.free_of(w) {
        return Some(Laurent::constant(f.clone(), terms));
    }
    if f == w {
        return Some(Laurent::var(terms));
    }
    match f {
        Expr::Add(ts) => {
            let mut acc = Laurent::zero();
            for t in ts {
                let st = laurent_at_zero(t, w, terms)?;
                acc = acc.add_s(&st, terms);
            }
            Some(acc)
        }
        Expr::Mul(fs) => {
            let mut acc = Laurent::constant(Expr::int(1), terms);
            for u in fs {
                let su = laurent_at_zero(u, w, terms)?;
                acc = acc.mul_s(&su, terms);
            }
            Some(acc)
        }
        Expr::Pow(b, n) if **b == Expr::sym("e") => laurent_exp(n, w, terms),
        Expr::Pow(b, n) => {
            if let Some(k) = n.as_i64() {
                if k.abs() <= 20 {
                    let sb = laurent_at_zero(b, w, terms)?;
                    return sb.pow_int(k, terms);
                }
            }
            None
        }
        Expr::Fun(name, args) if args.len() == 1 => match name.as_str() {
            "exp" => laurent_exp(&args[0], w, terms),
            "sin" => laurent_trig(&args[0], w, terms, true),
            "cos" => laurent_trig(&args[0], w, terms, false),
            "tan" => {
                let s = laurent_trig(&args[0], w, terms, true)?;
                let c = laurent_trig(&args[0], w, terms, false)?;
                Some(s.mul_s(&c.inv_s(terms)?, terms))
            }
            "cot" => {
                let s = laurent_trig(&args[0], w, terms, true)?;
                let c = laurent_trig(&args[0], w, terms, false)?;
                Some(c.mul_s(&s.inv_s(terms)?, terms))
            }
            "sec" => laurent_trig(&args[0], w, terms, false)?.inv_s(terms),
            "csc" => laurent_trig(&args[0], w, terms, true)?.inv_s(terms),
            "sinh" => {
                let ep = laurent_exp(&args[0], w, terms)?;
                let em = laurent_exp(&neg(args[0].clone()), w, terms)?;
                let neg_em = em.mul_s(&Laurent::constant(Expr::int(-1), terms), terms);
                Some(ep.add_s(&neg_em, terms).mul_s(&Laurent::constant(Expr::frac(1, 2), terms), terms))
            }
            "cosh" => {
                let ep = laurent_exp(&args[0], w, terms)?;
                let em = laurent_exp(&neg(args[0].clone()), w, terms)?;
                Some(ep.add_s(&em, terms).mul_s(&Laurent::constant(Expr::frac(1, 2), terms), terms))
            }
            "tanh" => {
                let ep = laurent_exp(&args[0], w, terms)?;
                let em = laurent_exp(&neg(args[0].clone()), w, terms)?;
                let neg_em = em.mul_s(&Laurent::constant(Expr::int(-1), terms), terms);
                let num = ep.add_s(&neg_em, terms);
                let den = ep.add_s(&em, terms);
                Some(num.mul_s(&den.inv_s(terms)?, terms))
            }
            "log" => laurent_log(&args[0], w, terms),
            _ => None,
        },
        _ => None,
    }
}

fn laurent_exp(arg: &Expr, w: &Expr, terms: usize) -> Option<Laurent> {
    let sa = laurent_at_zero(arg, w, terms)?;
    if sa.val >= 0 {
        let a0 = sa.coeff_at(0);
        let rest = sa.add_s(&Laurent::constant(neg(a0.clone()), terms), terms);
        let mut sum = Laurent::constant(Expr::int(1), terms);
        let mut term = Laurent::constant(Expr::int(1), terms);
        let mut fact = 1i64;
        for k in 1..terms {
            fact = fact.saturating_mul(k as i64);
            term = term.mul_s(&rest, terms);
            let scaled = term.mul_s(&Laurent::constant(Expr::frac(1, fact), terms), terms);
            sum = sum.add_s(&scaled, terms);
        }
        let pref = if a0.is_zero() { Expr::int(1) } else { complex_simp(&exp(a0)) };
        return Some(sum.mul_s(&Laurent::constant(pref, terms), terms));
    }
    None
}

fn laurent_trig(arg: &Expr, w: &Expr, terms: usize, is_sin: bool) -> Option<Laurent> {
    let sa = laurent_at_zero(arg, w, terms)?;
    if sa.val < 0 {
        return None;
    }
    let a0 = sa.coeff_at(0);
    let rest = sa.add_s(&Laurent::constant(neg(a0.clone()), terms), terms);
    // sin(a0 + u) = sin(a0)cos(u) + cos(a0)sin(u); cos(a0 + u) = cos(a0)cos(u) - sin(a0)sin(u)
    let mut s_u = Laurent::zero();
    let mut c_u = Laurent::constant(Expr::int(1), terms);
    let mut u_pow = Laurent::constant(Expr::int(1), terms);
    let mut fact = 1i64;
    for k in 1..terms {
        fact = fact.saturating_mul(k as i64);
        u_pow = u_pow.mul_s(&rest, terms);
        let sign = if (k / 2) % 2 == 1 { -1 } else { 1 };
        let scaled = u_pow.mul_s(&Laurent::constant(Expr::frac(sign, fact), terms), terms);
        if k % 2 == 1 {
            s_u = s_u.add_s(&scaled, terms);
        } else {
            c_u = c_u.add_s(&scaled, terms);
        }
    }
    let sin0 = complex_simp(&sin(a0.clone()));
    let cos0 = complex_simp(&cos(a0));
    if is_sin {
        let p1 = c_u.mul_s(&Laurent::constant(sin0, terms), terms);
        let p2 = s_u.mul_s(&Laurent::constant(cos0, terms), terms);
        Some(p1.add_s(&p2, terms))
    } else {
        let p1 = c_u.mul_s(&Laurent::constant(cos0, terms), terms);
        let p2 = s_u.mul_s(&Laurent::constant(neg(sin0), terms), terms);
        Some(p1.add_s(&p2, terms))
    }
}

fn laurent_log(arg: &Expr, w: &Expr, terms: usize) -> Option<Laurent> {
    let sa = laurent_at_zero(arg, w, terms)?;
    if sa.val != 0 {
        return None;
    }
    let a0 = sa.coeff_at(0);
    if is_c_zero(&a0) {
        return None;
    }
    // log(a0 + u) = log(a0) + log(1 + u/a0)
    let u = sa
        .add_s(&Laurent::constant(neg(a0.clone()), terms), terms)
        .mul_s(&Laurent::constant(complex_simp(&recip(a0.clone())), terms), terms);
    let mut sum = Laurent::constant(complex_simp(&ln(a0)), terms);
    let mut u_pow = Laurent::constant(Expr::int(1), terms);
    for k in 1..terms {
        u_pow = u_pow.mul_s(&u, terms);
        let sign = if k % 2 == 1 { 1 } else { -1 };
        let scaled = u_pow.mul_s(&Laurent::constant(Expr::frac(sign, k as i64), terms), terms);
        sum = sum.add_s(&scaled, terms);
    }
    Some(sum)
}

/// Detecta singularidades esenciales simples `w^p · exp(c / w^q)`, `w^p · sin(c / w^q)`, `w^p · cos(c / w^q)`
/// y devuelve directamente el coeficiente de `w^(-1)` (residuo en `w = 0`).
/// ¿Hay alguna función trascendente cuyo argumento se va a infinito en w = 0?
fn essential(e: &Expr, w: &Expr) -> bool {
    let blows = |u: &Expr| !u.free_of(w) && simplify(&subst(&num_den(&together(u)).1, w, &Expr::int(0))).is_zero();
    match e {
        Expr::Pow(b, k) => !k.free_of(w) && blows(k) || essential(b, w) || essential(k, w),
        Expr::Fun(_, a) => a.iter().any(|u| blows(u) || essential(u, w)),
        Expr::Add(v) | Expr::Mul(v) => v.iter().any(|u| essential(u, w)),
        _ => false,
    }
}

/// ¿Está hecha solo con sumas, productos, potencias naturales, e^, sen, cos, senh y cosh?
fn entire(e: &Expr, w: &Expr) -> bool {
    e.free_of(w)
        || e == w
        || match e {
            Expr::Add(v) | Expr::Mul(v) => v.iter().all(|u| entire(u, w)),
            Expr::Pow(b, k) if b.free_of(w) => entire(k, w),
            Expr::Pow(b, k) => k.as_i64().is_some_and(|k| k > 0) && entire(b, w),
            Expr::Fun(n, a) => matches!(n.as_str(), "sin" | "cos" | "sinh" | "cosh") && a.iter().all(|u| entire(u, w)),
            _ => false,
        }
}

fn essential_residue_at_zero(f: &Expr, w: &Expr) -> Option<Expr> {
    let (p_exp, inner_fn, inner_arg) = match f {
        Expr::Pow(b, n) if **b == Expr::sym("e") => (0i64, "exp", (**n).clone()),
        Expr::Fun(name, a) if a.len() == 1 && matches!(name.as_str(), "exp" | "sin" | "cos") => (0i64, name.as_str(), a[0].clone()),
        Expr::Mul(fs) => {
            let mut p = 0i64;
            let mut special: Option<(&str, Expr)> = None;
            let mut consts = Vec::new();
            for u in fs {
                if u.free_of(w) {
                    consts.push(u.clone());
                } else if u == w {
                    p += 1;
                } else if let Expr::Pow(b, n) = u {
                    if **b == *w {
                        p += n.as_i64()?;
                    } else if **b == Expr::sym("e") && special.is_none() {
                        special = Some(("exp", (**n).clone()));
                    } else {
                        return None;
                    }
                } else if let Expr::Fun(name, a) = u {
                    if a.len() == 1 && matches!(name.as_str(), "exp" | "sin" | "cos") && special.is_none() {
                        special = Some((name.as_str(), a[0].clone()));
                    } else {
                        return None;
                    }
                } else {
                    return None;
                }
            }
            let (fn_name, arg) = special?;
            let sub_res = essential_residue_core(p, fn_name, &arg, w)?;
            return Some(complex_simp(&mul(vec![mul(consts), sub_res])));
        }
        _ => return None,
    };
    essential_residue_core(p_exp, inner_fn, &inner_arg, w)
}

fn essential_residue_core(p: i64, fn_name: &str, arg: &Expr, w: &Expr) -> Option<Expr> {
    // e^(a·w + b/w)·w^p: Σ a^m·b^n/(m!·n!) con n − m = p + 1, una función de Bessel.
    let (num, den) = num_den(&together(arg));
    if den == *w && fn_name == "exp" {
        if let Some(c) = coeffs(&expand(&num), w).filter(|c| c.len() == 3) {
            let q = p + 1;
            let (a, b, c0) = (c[2].clone(), c[0].clone(), c[1].clone());
            let root = simplify(&crate::simplify::sqrt(mul(vec![a.clone(), b.clone()])));
            let i = func("bessel_i", vec![Expr::int(q.abs()), mul(vec![Expr::int(2), root])]);
            let scale = pow(div(b, a), Expr::frac(q, 2));
            return Some(simplify(&mul(vec![crate::simplify::exp(c0), scale, i])));
        }
    }
    // arg = c / w^q con q >= 1 y c libre de w
    if !num.free_of(w) {
        return None;
    }
    let q = if den == *w {
        1i64
    } else if let Expr::Pow(b, n) = &den {
        if **b == *w { n.as_i64().filter(|&k| k >= 1)? } else { return None }
    } else {
        return None;
    };
    // Buscamos k >= 0 tal que p - q*k = -1  =>  q*k = p + 1
    let need = p + 1;
    if need < 0 || need % q != 0 {
        return Some(Expr::int(0));
    }
    let k = (need / q) as u64;
    if k > 20 {
        return None;
    }
    let fact = (1..=k).fold(1i64, |acc, v| acc.saturating_mul(v as i64));
    match fn_name {
        "exp" => Some(complex_simp(&div(pow(num, Expr::int(k as i64)), Expr::int(fact)))),
        "sin" => {
            if k.is_multiple_of(2) {
                return Some(Expr::int(0));
            }
            let sign = if ((k - 1) / 2) % 2 == 1 { -1 } else { 1 };
            Some(complex_simp(&mul(vec![Expr::frac(sign, fact), pow(num, Expr::int(k as i64))])))
        }
        "cos" => {
            if k % 2 == 1 {
                return Some(Expr::int(0));
            }
            let sign = if (k / 2) % 2 == 1 { -1 } else { 1 };
            Some(complex_simp(&mul(vec![Expr::frac(sign, fact), pow(num, Expr::int(k as i64))])))
        }
        _ => None,
    }
}

/// Serie de Laurent simbólica de `f(z)` centrada en `z0` hasta orden `order` (incluye potencias negativas).
pub fn laurent(f: &Expr, z: &str, z0: &Expr, order: i32) -> Result<Expr, String> {
    if !(-4..=12).contains(&order) {
        return Err("El orden de la serie de Laurent debe estar entre -4 y 12.".into());
    }
    let ze = Expr::sym(z);
    let w = Expr::sym("§lw");
    let shifted = simplify(&subst(f, &ze, &add(vec![z0.clone(), w.clone()])));
    let terms = (order.max(0) as usize) + 8;
    let s = laurent_at_zero(&shifted, &w, terms)
        .ok_or("No he podido calcular la serie de Laurent de esta función en ese punto.")?;
    let shift = sub(ze, z0.clone());
    let mut out = Vec::new();
    let hi = order.min(s.val + s.c.len() as i32 - 1);
    for k in s.val..=hi {
        let ck = s.coeff_at(k);
        if is_c_zero(&ck) {
            continue;
        }
        let term = if k == 0 {
            ck
        } else {
            mul(vec![ck, pow(shift.clone(), Expr::int(k as i64))])
        };
        out.push(term);
    }
    Ok(simplify(&add(out)))
}

/// Límite simbólico de `g(z)` en `z = z0` (funciona también para `z0` complejo con `i`).
fn complex_limit(g: &Expr, z: &Expr, z0: &Expr) -> Option<Expr> {
    let mut cur = ratsimp(g);
    for _ in 0..8 {
        let v = complex_simp(&subst(&cur, z, z0));
        if !v.contains_und() && !v.is_infinite() {
            return Some(v);
        }
        // 0/0: L'Hôpital simbólico
        let (n, d) = num_den(&together(&cur));
        let nv = complex_simp(&subst(&n, z, z0));
        let dv = complex_simp(&subst(&d, z, z0));
        if is_c_zero(&nv) && is_c_zero(&dv) {
            let dn = diff(&n, z);
            let dd = diff(&d, z);
            if dd.is_zero() {
                return None;
            }
            cur = ratsimp(&div(dn, dd));
            continue;
        }
        if !is_c_zero(&nv) && is_c_zero(&dv) {
            return None; // polo
        }
        return None;
    }
    None
}

/// Residuo complejo exacto Res(f, z0).
pub fn residue(f: &Expr, z: &str, z0: &Expr) -> Result<Expr, String> {
    let ze = Expr::sym(z);
    // 0) Polo simple de una función racional: Res = N(z0)/D'(z0). Que D se anule y D' no se
    //    decide con el valor numérico: con polos como 2√2 − 3 la serie de Laurent no acababa.
    {
        let (n, d) = num_den(&together(f));
        if coeffs(&expand(&n), &ze).is_some() && coeffs(&expand(&d), &ze).is_some_and(|c| c.len() >= 2) {
            let dd = diff(&d, &ze);
            let at = |e: &Expr| eval_complex_f64(&subst(e, &ze, z0)).map(|(re, im)| re.hypot(im));
            if let (Some(dv), Some(ddv)) = (at(&d), at(&dd)) {
                if ddv > 1e-7 && dv < 1e-9 * (1.0 + ddv) {
                    return Ok(complex_simp(&div(subst(&n, &ze, z0), subst(&dd, &ze, z0))));
                }
            }
        }
    }
    let w = Expr::sym("§rw");
    let shifted = simplify(&subst(f, &ze, &add(vec![z0.clone(), w.clone()])));

    // 1) Singularidad esencial conocida (exp(c/w^q), sin(c/w^q), cos(c/w^q))
    if let Some(res) = essential_residue_at_zero(&shifted, &w) {
        return Ok(res);
    }
    // También suma de términos con singularidades esenciales
    if let Expr::Add(ts) = &shifted {
        let mut all_ok = true;
        let mut parts = Vec::new();
        for t in ts {
            if let Some(r) = essential_residue_at_zero(t, &w) {
                parts.push(r);
            } else if let Some(s) = laurent_at_zero(t, &w, 10) {
                parts.push(s.coeff_at(-1));
            } else {
                all_ok = false;
                break;
            }
        }
        if all_ok {
            return Ok(complex_simp(&add(parts)));
        }
    }

    // 2) Serie de Laurent directa (rápida y exacta para polos y cocientes trigonométricos/exponenciales)
    if let Some(s) = laurent_at_zero(&shifted, &w, 12) {
        return Ok(complex_simp(&s.coeff_at(-1)));
    }

    // Singularidad esencial: si f es una función entera de 1/(z − z0), el residuo es el
    // coeficiente de u = 1/(z − z0). Las fórmulas de abajo son solo para polos: con
    // e^(sen(1/z)) daban 0.
    if essential(&shifted, &w) {
        let g = simplify(&subst(&shifted, &w, &pow(w.clone(), Expr::int(-1))));
        if entire(&g, &w) {
            let v = simplify(&subst(&diff(&g, &w), &w, &Expr::int(0)));
            return Ok(complex_simp(&v));
        }
        return Err("Hay una singularidad esencial en ese punto y no he podido calcular el residuo.".into());
    }
    // 3) Fórmula de polos de orden m: Res = 1/(m-1)! · lim_{z→z0} d^(m-1)/dz^(m-1) [(z - z0)^m · f(z)]
    let shift = sub(ze.clone(), z0.clone());
    for m in 1..=6usize {
        let g = ratsimp(&mul(vec![pow(shift.clone(), Expr::int(m as i64)), f.clone()]));
        if let Some(lim_g) = complex_limit(&g, &ze, z0) {
            if is_c_zero(&lim_g) {
                if m == 1 {
                    return Ok(Expr::int(0));
                }
                continue;
            }
            let mut d = g;
            let mut fact = 1i64;
            for k in 1..m {
                d = ratsimp(&diff(&d, &ze));
                fact *= k as i64;
            }
            let val = complex_limit(&d, &ze, z0).ok_or("No he podido evaluar el límite del residuo.")?;
            return Ok(complex_simp(&div(val, Expr::int(fact))));
        }
    }
    // 4) Respaldo con límite real si z0 es real
    if z0.free_of_sym("i") {
        for m in 1..=4usize {
            let g = ratsimp(&mul(vec![pow(shift.clone(), Expr::int(m as i64)), f.clone()]));
            if let Some(lv) = calculus::limit_core(&g, z, z0, calculus::Dir::Both) {
                if !lv.contains_und() && !lv.is_infinite() {
                    let mut d = g;
                    let mut fact = 1i64;
                    for k in 1..m {
                        d = ratsimp(&diff(&d, &ze));
                        fact *= k as i64;
                    }
                    if let Some(val) = calculus::limit_core(&d, z, z0, calculus::Dir::Both) {
                        if !val.contains_und() && !val.is_infinite() {
                            return Ok(complex_simp(&div(val, Expr::int(fact))));
                        }
                    }
                }
            }
        }
    }
    Err("No he podido calcular el residuo en ese punto.".into())
}

/// Raíces complejas exactas de un polinomio `q(z)` (combina `solve_one`, raíces de binomios `a·z^n + b = 0`
/// y factorización en cuadráticas reales).
pub(crate) fn complex_poly_roots(q: &Expr, z: &str) -> Option<Vec<(Expr, usize)>> {
    let ze = Expr::sym(z);
    let q_exp = expand(q);
    let cs = coeffs(&q_exp, &ze)?;
    let deg = cs.len().saturating_sub(1);
    if deg == 0 {
        return Some(vec![]);
    }
    // Factoriza el polinomio en factores más pequeños
    let fac = crate::poly::factor(&q_exp);
    let factors: Vec<(Expr, usize)> = match fac {
        Expr::Mul(fs) => fs
            .into_iter()
            .filter_map(|u| match u {
                Expr::Pow(b, k) if !b.free_of(&ze) => Some((*b, k.as_i64().unwrap_or(1).max(1) as usize)),
                other if !other.free_of(&ze) => Some((other, 1)),
                _ => None,
            })
            .collect(),
        Expr::Pow(b, k) if !b.free_of(&ze) => vec![(*b, k.as_i64().unwrap_or(1).max(1) as usize)],
        other => vec![(other, 1)],
    };

    let mut roots: Vec<(Expr, usize)> = Vec::new();
    let push_root = |roots: &mut Vec<(Expr, usize)>, r: Expr, m: usize| {
        let rc = complex_simp(&r);
        if let Some(pos) = roots.iter().position(|(prev, _)| {
            *prev == rc
                || match (eval_complex_f64(prev), eval_complex_f64(&rc)) {
                    (Some((a, b)), Some((c, d))) => (a - c).abs() < 1e-9 && (b - d).abs() < 1e-9,
                    _ => false,
                }
        }) {
            roots[pos].1 += m;
        } else {
            roots.push((rc, m));
        }
    };

    for (f, mult) in factors {
        let f_exp = expand(&f);
        let fcs = coeffs(&f_exp, &ze)?;
        let d = fcs.len().saturating_sub(1);
        if d == 1 {
            let r = simplify(&neg(div(fcs[0].clone(), fcs[1].clone())));
            push_root(&mut roots, r, mult);
            continue;
        }
        if d == 2 {
            // a·z² + b·z + c = 0 (con soporte complejo exacto)
            let (c, b, a) = (fcs[0].clone(), fcs[1].clone(), fcs[2].clone());
            let disc = simplify(&sub(pow(b.clone(), Expr::int(2)), mul(vec![Expr::int(4), a.clone(), c])));
            let two_a = mul(vec![Expr::int(2), a]);
            if disc.is_zero() {
                push_root(&mut roots, simplify(&div(neg(b), two_a)), 2 * mult);
            } else if numeric::approx(&disc).is_some_and(|v| v < 0.0) {
                let sd = mul(vec![sqrt(neg(disc)), Expr::sym("i")]);
                push_root(&mut roots, complex_simp(&div(add(vec![neg(b.clone()), sd.clone()]), two_a.clone())), mult);
                push_root(&mut roots, complex_simp(&div(sub(neg(b), sd), two_a)), mult);
            } else {
                let sd = sqrt(disc);
                push_root(&mut roots, simplify(&div(add(vec![neg(b.clone()), sd.clone()]), two_a.clone())), mult);
                push_root(&mut roots, simplify(&div(sub(neg(b), sd), two_a)), mult);
            }
            continue;
        }
        // Binomio exacto: a·z^d + c = 0  (p. ej. z⁴ + 1, z⁶ + 1, z⁴ + 16)
        if (3..=8).contains(&d) && fcs[1..d].iter().all(|c| c.is_zero()) {
            let ratio = simplify(&neg(div(fcs[0].clone(), fcs[d].clone())));
            if let Some(rv) = numeric::approx(&ratio) {
                if rv != 0.0 {
                    let abs_r = if rv > 0.0 { ratio.clone() } else { neg(ratio.clone()) };
                    let mag = simplify(&pow(abs_r, Expr::frac(1, d as i64)));
                    for k in 0..d {
                        let theta = if rv > 0.0 {
                            mul(vec![Expr::frac(2 * k as i64, d as i64), Expr::pi()])
                        } else {
                            mul(vec![Expr::frac(2 * k as i64 + 1, d as i64), Expr::pi()])
                        };
                        let root = complex_simp(&mul(vec![
                            mag.clone(),
                            add(vec![cos(theta.clone()), mul(vec![sin(theta), Expr::sym("i")])]),
                        ]));
                        push_root(&mut roots, root, mult);
                    }
                    continue;
                }
            }
        }
        // Bicuadrática: a·z⁴ + b·z² + c = 0
        if d == 4 && fcs[1].is_zero() && fcs[3].is_zero() {
            let (c, b, a) = (fcs[0].clone(), fcs[2].clone(), fcs[4].clone());
            let disc = simplify(&sub(pow(b.clone(), Expr::int(2)), mul(vec![Expr::int(4), a.clone(), c])));
            let two_a = mul(vec![Expr::int(2), a]);
            let u_roots = if numeric::approx(&disc).is_some_and(|v| v < 0.0) {
                let sd = mul(vec![sqrt(neg(disc)), Expr::sym("i")]);
                vec![
                    complex_simp(&div(add(vec![neg(b.clone()), sd.clone()]), two_a.clone())),
                    complex_simp(&div(sub(neg(b), sd), two_a)),
                ]
            } else {
                let sd = sqrt(disc);
                vec![
                    simplify(&div(add(vec![neg(b.clone()), sd.clone()]), two_a.clone())),
                    simplify(&div(sub(neg(b), sd), two_a)),
                ]
            };
            let mut ok_biq = true;
            for u in u_roots {
                if let Some((ur, ui)) = eval_complex_f64(&u) {
                    if ui.abs() < 1e-12 {
                        if ur > 0.0 {
                            let s = sqrt(u);
                            push_root(&mut roots, s.clone(), mult);
                            push_root(&mut roots, neg(s), mult);
                        } else if ur < 0.0 {
                            let s = mul(vec![sqrt(neg(u)), Expr::sym("i")]);
                            push_root(&mut roots, s.clone(), mult);
                            push_root(&mut roots, neg(s), mult);
                        } else {
                            push_root(&mut roots, Expr::int(0), 2 * mult);
                        }
                    } else {
                        ok_biq = false;
                        break;
                    }
                } else {
                    ok_biq = false;
                    break;
                }
            }
            if ok_biq {
                continue;
            }
        }
        // Respaldo con solve_one
        if let Ok(s) = solve::solve_one(&f_exp, z) {
            if !s.approximate && !s.values.is_empty() {
                for v in s.values {
                    push_root(&mut roots, v, mult);
                }
                continue;
            }
        }
        return None;
    }
    Some(roots)
}

/// Polos y sus multiplicidades de una función racional (o cociente meromorfo) en `z`.
pub fn poles(f: &Expr, z: &str) -> Result<Vec<(Expr, usize)>, String> {
    let ze = Expr::sym(z);
    let (n, d) = num_den(&together(f));
    if d.free_of(&ze) {
        return Ok(vec![]);
    }
    let raw = complex_poly_roots(&d, z).ok_or("No he podido hallar los polos exactos de esta función.")?;
    let mut out = Vec::new();
    for (r, dm) in raw {
        // Descuenta ceros comunes del numerador (singularidades evitables)
        let mut nm = 0usize;
        let mut cur_n = n.clone();
        while nm < dm && is_c_zero(&subst(&cur_n, &ze, &r)) {
            nm += 1;
            cur_n = diff(&cur_n, &ze);
        }
        if dm > nm {
            out.push((r, dm - nm));
        }
    }
    Ok(out)
}

/// Evalúa integrales impropias reales exactas mediante el teorema de los residuos y el lema de Jordan:
/// 1) `∫_{-∞}^∞ P(x)/Q(x) dx` (o `∫_0^∞` si es par) con `deg Q ≥ deg P + 2` y sin polos reales.
/// 2) `∫_{-∞}^∞ P(x)/Q(x) · cos(ω x) dx` y `sin(ω x)` (lema de Jordan, `deg Q ≥ deg P + 1`).
pub fn residue_definite(f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
    let Expr::Sym(xn) = x else { return None };
    let full_line = a.is_sym("minf") && b.is_sym("inf");
    let half_line = a.is_zero() && b.is_sym("inf");
    if !full_line && !half_line {
        return None;
    }
    // Si es [0, inf), solo aplicamos si el integrando es par: f(-x) = f(x)
    if half_line {
        let f_neg = simplify(&subst(f, x, &neg(x.clone())));
        let diff_even = ratsimp(&sub(f.clone(), f_neg));
        if !diff_even.is_zero() {
            return None;
        }
    }
    let scale = if half_line { Expr::frac(1, 2) } else { Expr::int(1) };

    // Caso A: función puramente racional P(x)/Q(x)
    if let Some(val) = residue_rational(f, x, xn) {
        return Some(ratsimp_if_smaller(&simplify(&mul(vec![scale, val]))));
    }

    // Caso B: lema de Jordan — R(x)·cos(ω·x) o R(x)·sin(ω·x)
    if let Some((rat_part, omega, is_cos)) = extract_trig_rational(f, x) {
        if let Some(val) = residue_jordan(&rat_part, &omega, is_cos, x, xn) {
            return Some(ratsimp_if_smaller(&simplify(&mul(vec![scale, val]))));
        }
    }
    None
}

fn residue_rational(f: &Expr, x: &Expr, xn: &str) -> Option<Expr> {
    let (p, q) = num_den(&together(f));
    let pc = coeffs(&expand(&p), x)?;
    let qc = coeffs(&expand(&q), x)?;
    let dp = pc.len().saturating_sub(1);
    let dq = qc.len().saturating_sub(1);
    if dq < dp + 2 || dq == 0 {
        return None;
    }
    let all_roots = complex_poly_roots(&q, xn)?;
    let mut uhp = Vec::new();
    for (r, _) in all_roots {
        let (_, im) = eval_complex_f64(&r)?;
        if im.abs() < 1e-10 {
            return None; // polo en el eje real: diverge
        }
        if im > 0.0 {
            uhp.push(r);
        }
    }
    if uhp.is_empty() {
        return None;
    }
    let mut sum_res = Vec::new();
    for r in uhp {
        sum_res.push(residue(f, xn, &r).ok()?);
    }
    let raw = mul(vec![Expr::int(2), Expr::pi(), Expr::sym("i"), add(sum_res)]);
    let (re, im) = split_re_im(&complex_simp(&raw));
    let im_s = simplify(&im);
    if !im_s.is_zero() && numeric::approx(&im_s).is_none_or(|v| v.abs() > 1e-9) {
        return None;
    }
    Some(ratsimp_if_smaller(&simplify(&re)))
}

fn extract_trig_rational(f: &Expr, x: &Expr) -> Option<(Expr, Expr, bool)> {
    let fs: Vec<Expr> = match f {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let mut trig: Option<(Expr, bool)> = None;
    let mut rest = Vec::new();
    for u in fs {
        if trig.is_none() {
            if let Expr::Fun(name, a) = &u {
                if a.len() == 1 && (name == "cos" || name == "sin") {
                    if let Some((w, b)) = crate::calculus::linear(&a[0], x) {
                        if b.is_zero() && !w.is_zero() && w.free_of(x) {
                            trig = Some((w, name == "cos"));
                            continue;
                        }
                    }
                }
            }
        }
        rest.push(u);
    }
    let (omega, is_cos) = trig?;
    let rat = mul(rest);
    let (p, q) = num_den(&together(&rat));
    let pc = coeffs(&expand(&p), x)?;
    let qc = coeffs(&expand(&q), x)?;
    if qc.len() <= pc.len() {
        return None; // necesita deg(Q) >= deg(P) + 1 para el lema de Jordan
    }
    Some((rat, omega, is_cos))
}

fn residue_jordan(rat: &Expr, omega: &Expr, is_cos: bool, x: &Expr, xn: &str) -> Option<Expr> {
    let wv = numeric::approx(omega)?;
    if wv == 0.0 {
        return None;
    }
    let (w_pos, sign) = if wv > 0.0 {
        (omega.clone(), Expr::int(1))
    } else {
        (neg(omega.clone()), if is_cos { Expr::int(1) } else { Expr::int(-1) })
    };
    let (_, q) = num_den(&together(rat));
    let all_roots = complex_poly_roots(&q, xn)?;
    let mut uhp = Vec::new();
    for (r, _) in all_roots {
        let (_, im) = eval_complex_f64(&r)?;
        if im.abs() < 1e-10 {
            return None; // polo real
        }
        if im > 0.0 {
            uhp.push(r);
        }
    }
    if uhp.is_empty() {
        return None;
    }
    let g = mul(vec![rat.clone(), exp(mul(vec![Expr::sym("i"), w_pos, x.clone()]))]);
    let mut sum_res = Vec::new();
    for r in uhp {
        sum_res.push(residue(&g, xn, &r).ok()?);
    }
    let total = complex_simp(&mul(vec![Expr::int(2), Expr::pi(), Expr::sym("i"), add(sum_res)]));
    let (re, im) = split_re_im(&total);
    let picked = if is_cos { re } else { im };
    Some(ratsimp_if_smaller(&simplify(&mul(vec![sign, picked]))))
}
