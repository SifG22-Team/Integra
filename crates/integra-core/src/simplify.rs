//! Simplificación automática: cada expresión que se construye con estas funciones queda
//! en forma canónica (sumas y productos aplanados, ordenados y con los términos
//! semejantes agrupados; potencias y funciones con sus valores conocidos).
//!
//! Las funciones `add`, `mul`, `pow` y `func` suponen que sus operandos ya están
//! simplificados; `simplify` rehace una expresión entera desde abajo.

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::expr::{order, Expr};
use crate::num::{extract_power, Num};
use crate::reloj::tick;

pub fn num(n: Num) -> Expr {
    Expr::Num(n)
}

pub fn neg(e: Expr) -> Expr {
    mul(vec![Expr::int(-1), e])
}

pub fn sub(a: Expr, b: Expr) -> Expr {
    add(vec![a, neg(b)])
}

pub fn div(a: Expr, b: Expr) -> Expr {
    mul(vec![a, pow(b, Expr::int(-1))])
}

pub fn recip(a: Expr) -> Expr {
    pow(a, Expr::int(-1))
}

pub fn sqrt(a: Expr) -> Expr {
    pow(a, Expr::frac(1, 2))
}

pub fn exp(a: Expr) -> Expr {
    pow(Expr::sym("e"), a)
}

pub fn ln(a: Expr) -> Expr {
    func("log", vec![a])
}

pub fn sin(a: Expr) -> Expr {
    func("sin", vec![a])
}

pub fn cos(a: Expr) -> Expr {
    func("cos", vec![a])
}

/// Separa el coeficiente numérico: `3·x·y` → (3, x·y); `x` → (1, x); `5` → (5, 1).
pub fn split_coeff(e: &Expr) -> (Num, Expr) {
    match e {
        Expr::Num(n) => (n.clone(), Expr::int(1)),
        Expr::Mul(f) => match f.first() {
            Some(Expr::Num(n)) => {
                let rest: Vec<Expr> = f[1..].to_vec();
                let rest = if rest.len() == 1 { rest.into_iter().next().unwrap_or(Expr::int(1)) } else { Expr::Mul(rest) };
                (n.clone(), rest)
            }
            _ => (Num::one(), e.clone()),
        },
        _ => (Num::one(), e.clone()),
    }
}

/// Coeficiente por término sin coeficiente (ya simplificado), sin volver a simplificar.
fn with_coeff(c: Num, term: Expr) -> Expr {
    if c.is_one() {
        return term;
    }
    if term.is_one() {
        return Expr::Num(c);
    }
    match term {
        Expr::Mul(mut f) => {
            f.insert(0, Expr::Num(c));
            Expr::Mul(f)
        }
        t => Expr::Mul(vec![Expr::Num(c), t]),
    }
}

// ---------------------------------------------------------------------------
// Sumas
// ---------------------------------------------------------------------------

pub fn add(terms: Vec<Expr>) -> Expr {
    tick();
    let plain = add_plain(terms);
    // c·(a + b) dentro de una suma se reparte si así se anula o se junta algo
    // (x² − (x² − 1) = 1, (x + 1) − (x − 1) = 2), pero no si solo alarga la suma
    // ((x − π)³/6 − (x − π) y 2(x + 1) + 3 se quedan así).
    let Expr::Add(v) = &plain else { return plain };
    let scaled_sum = |t: &Expr| matches!(t, Expr::Mul(f) if f.len() == 2 && matches!(f[0], Expr::Num(_)) && matches!(f[1], Expr::Add(_)));
    if !v.iter().any(scaled_sum) {
        return plain;
    }
    let spread = add_plain(distribute_numbers(v.clone()));
    let terms = |e: &Expr| match e {
        Expr::Add(w) => w.len(),
        _ => 1,
    };
    if terms(&spread) < v.len() {
        spread
    } else {
        plain
    }
}

fn add_plain(terms: Vec<Expr>) -> Expr {
    let mut flat = Vec::with_capacity(terms.len());
    for t in terms {
        match t {
            Expr::Add(v) => flat.extend(v),
            other => flat.push(other),
        }
    }
    if flat.iter().any(|t| t.is_sym("und")) {
        return Expr::und();
    }
    let mut constant = Num::zero();
    let mut groups: Vec<(Expr, Num)> = Vec::new();
    for t in flat {
        match t {
            Expr::Num(n) => constant = constant.add(&n),
            other => {
                let (c, rest) = split_coeff(&other);
                if let Some(g) = groups.iter_mut().find(|g| g.0 == rest) {
                    g.1 = g.1.add(&c);
                } else {
                    groups.push((rest, c));
                }
            }
        }
    }
    // ∞ − ∞ no es 0: es una indeterminación (también ∞ + (−∞)).
    let mut up = false;
    let mut down = false;
    for (t, c) in groups.iter().filter(|(t, _)| t.is_infinite()) {
        if c.is_zero() {
            return Expr::und();
        }
        if t.is_sym("inf") != c.is_negative() {
            up = true;
        } else {
            down = true;
        }
    }
    if up && down {
        return Expr::und();
    }
    // ∞ + ∞ = ∞ y ∞ − 5 = ∞ (con letras se deja como está: x + ∞).
    if (up || down) && groups.iter().all(|(t, _)| t.is_infinite()) {
        return if up { Expr::inf() } else { Expr::minf() };
    }
    let mut out: Vec<Expr> = groups
        .into_iter()
        .filter(|(_, c)| !c.is_zero())
        .map(|(t, c)| with_coeff(c, t))
        .collect();
    out.sort_by(order);
    let keep_constant = !constant.is_zero() || (out.is_empty() && constant.is_float());
    if keep_constant {
        out.insert(0, Expr::Num(constant));
    }
    match out.len() {
        0 => Expr::int(0),
        1 => out.pop().unwrap_or(Expr::int(0)),
        _ => Expr::Add(out),
    }
}

// ---------------------------------------------------------------------------
// Productos
// ---------------------------------------------------------------------------

pub fn mul(factors: Vec<Expr>) -> Expr {
    mul_depth(factors, 0)
}

fn mul_depth(factors: Vec<Expr>, depth: u32) -> Expr {
    tick();
    let mut flat = Vec::with_capacity(factors.len());
    for f in factors {
        match f {
            Expr::Mul(v) => flat.extend(v),
            other => flat.push(other),
        }
    }
    if flat.iter().any(|t| t.is_sym("und")) {
        return Expr::und();
    }
    // Números por infinitos: 2·∞ = ∞, −∞ = −∞, ∞·∞ = ∞ y 0·∞ no está definido.
    if flat.iter().any(|t| t.is_infinite()) && flat.iter().all(|t| t.is_infinite() || matches!(t, Expr::Num(_))) {
        let mut negative = false;
        for t in &flat {
            match t {
                Expr::Num(n) if n.is_zero() => return Expr::und(),
                Expr::Num(n) => negative ^= n.is_negative(),
                other => negative ^= other.is_sym("minf"),
            }
        }
        return if negative { Expr::minf() } else { Expr::inf() };
    }
    let mut coeff = Num::one();
    let mut groups: Vec<(Expr, Vec<Expr>)> = Vec::new();
    for f in flat {
        let (base, e) = match f {
            Expr::Num(n) => {
                coeff = coeff.mul(&n);
                continue;
            }
            Expr::Pow(b, e) => (*b, *e),
            other => (other, Expr::int(1)),
        };
        if let Some(g) = groups.iter_mut().find(|g| g.0 == base) {
            g.1.push(e);
        } else {
            groups.push((base, vec![e]));
        }
    }
    if coeff.is_zero() && !groups.iter().any(|(b, _)| b.is_infinite()) {
        return Expr::Num(coeff);
    }
    let cancelled = if groups.iter().filter(|(b, _)| b.is_fun("factorial")).count() >= 2 { cancel_factorials(&mut groups) } else { Vec::new() };
    let mut out = Vec::new();
    let mut redo = cancelled;
    for (base, exps) in groups {
        let p = if exps.len() == 1 && !matches!(base, Expr::Num(_)) {
            // Un solo factor: ya venía simplificado.
            let e = exps.into_iter().next().unwrap_or(Expr::int(1));
            if e.is_one() {
                base
            } else {
                Expr::Pow(Box::new(base), Box::new(e))
            }
        } else {
            // x^1 · x^(−(n + 1)) = x^(−n): el signo se reparte para que los términos se anulen.
            pow(base, add(distribute_numbers(exps)))
        };
        match p {
            Expr::Num(n) => coeff = coeff.mul(&n),
            Expr::Mul(v) => redo.extend(v),
            other => out.push(other),
        }
    }
    if !redo.is_empty() && depth < 8 {
        out.extend(redo);
        out.push(Expr::Num(coeff));
        return mul_depth(out, depth + 1);
    }
    out.extend(redo);
    if coeff.is_zero() {
        return Expr::Num(coeff);
    }
    out.sort_by(order);
    if !coeff.is_one() || out.is_empty() {
        out.insert(0, Expr::Num(coeff));
    }
    match out.len() {
        1 => out.pop().unwrap_or(Expr::int(1)),
        _ => Expr::Mul(out),
    }
}

/// c·(a + b) → c·a, c·b (c número): para sumar exponentes o restar argumentos sin que quede
/// «1 − (n + 1)».
fn distribute_numbers(terms: Vec<Expr>) -> Vec<Expr> {
    let mut out = Vec::with_capacity(terms.len());
    for t in terms {
        match t {
            Expr::Mul(ref v) if v.len() == 2 && matches!(v[0], Expr::Num(_)) && matches!(v[1], Expr::Add(_)) => {
                let Expr::Add(parts) = &v[1] else { unreachable!() };
                out.extend(parts.iter().map(|p| mul(vec![v[0].clone(), p.clone()])));
            }
            other => out.push(other),
        }
    }
    out
}

/// (n + k)!/n! = (n + 1)(n + 2)…(n + k) y n!/(n + k)! = 1/((n + 1)…(n + k)), con k entero
/// pequeño (lo que sale en el criterio del cociente). Quita los dos factoriales de `groups` y
/// devuelve los factores que los sustituyen.
fn cancel_factorials(groups: &mut Vec<(Expr, Vec<Expr>)>) -> Vec<Expr> {
    let int_exp = |exps: &[Expr]| -> Option<i64> {
        let mut s: i64 = 0;
        for e in exps {
            s = s.checked_add(e.as_num()?.as_integer()?.to_i64()?)?;
        }
        Some(s)
    };
    let arg = |e: &Expr| -> Option<Expr> {
        match e {
            Expr::Fun(n, a) if n == "factorial" && a.len() == 1 => Some(a[0].clone()),
            _ => None,
        }
    };
    let mut extra = Vec::new();
    for _ in 0..8 {
        let mut found = None;
        'outer: for i in 0..groups.len() {
            let (Some(a), Some(p)) = (arg(&groups[i].0), int_exp(&groups[i].1)) else { continue };
            if p <= 0 {
                continue;
            }
            for (j, other) in groups.iter().enumerate() {
                if i == j {
                    continue;
                }
                let (Some(b), Some(q)) = (arg(&other.0), int_exp(&other.1)) else { continue };
                if q != -p {
                    continue;
                }
                let Some(k) = add(distribute_numbers(vec![a.clone(), neg(b.clone())])).as_num().and_then(|k| k.as_integer()).and_then(|k| k.to_i64()) else { continue };
                if k != 0 && k.abs() <= 30 {
                    found = Some((i, j, k, a.clone(), b, p));
                    break 'outer;
                }
            }
        }
        let Some((i, j, k, a, b, p)) = found else { break };
        // a = b + k: a!/b! = (b + 1)…(b + k); si k < 0, b!/a! al revés.
        let (low, steps, sign) = if k > 0 { (b, k, p) } else { (a, -k, -p) };
        for t in 1..=steps {
            extra.push(pow(add(vec![low.clone(), Expr::int(t)]), Expr::int(sign)));
        }
        groups.remove(i.max(j));
        groups.remove(i.min(j));
    }
    extra
}

// ---------------------------------------------------------------------------
// Potencias
// ---------------------------------------------------------------------------

/// ¿Sale el nombre `n` (también una constante como i o pi) en `e`?
fn has_sym(e: &Expr, n: &str) -> bool {
    matches!(e, Expr::Sym(s) if s == n) || e.operands().into_iter().any(|o| has_sym(o, n))
}

/// Productos y potencias de senos y cosenos a sumas (sen² x = (1 − cos 2x)/2,
/// sen a·cos b = (sen(a+b) + sen(a−b))/2…), como trigreduce de Maxima.
pub fn trigreduce(e: &Expr) -> Expr {
    let mut cur = crate::poly::expand(e);
    for _ in 0..60 {
        let terms: Vec<Expr> = match &cur {
            Expr::Add(t) => t.clone(),
            other => vec![other.clone()],
        };
        let mut changed = false;
        let mut out = Vec::new();
        for t in terms {
            match reduce_trig_term(&t) {
                Some(r) => {
                    out.push(r);
                    changed = true;
                }
                None => out.push(t),
            }
        }
        cur = crate::poly::expand(&add(out));
        if !changed {
            break;
        }
    }
    cur
}

/// Un término con dos o más senos o cosenos (contando las potencias): el producto de los
/// dos primeros pasa a ser una suma.
fn reduce_trig_term(t: &Expr) -> Option<Expr> {
    let factors: Vec<Expr> = match t {
        Expr::Mul(f) => f.clone(),
        other => vec![other.clone()],
    };
    let mut trig: Vec<(String, Expr)> = Vec::new();
    let mut rest = Vec::new();
    for f in factors {
        match &f {
            Expr::Fun(n, a) if (n == "sin" || n == "cos") && a.len() == 1 => trig.push((n.clone(), a[0].clone())),
            Expr::Pow(b, k) => match (&**b, k.as_i64()) {
                (Expr::Fun(n, a), Some(k)) if (n == "sin" || n == "cos") && a.len() == 1 && (2..=12).contains(&k) => {
                    for _ in 0..k {
                        trig.push((n.clone(), a[0].clone()));
                    }
                }
                _ => rest.push(f.clone()),
            },
            _ => rest.push(f.clone()),
        }
    }
    if trig.len() < 2 {
        return None;
    }
    let (n1, a1) = trig.remove(0);
    let (n2, a2) = trig.remove(0);
    let (s, d) = (add(vec![a1.clone(), a2.clone()]), sub(a1, a2));
    let half = Expr::frac(1, 2);
    let prod = match (n1.as_str(), n2.as_str()) {
        ("sin", "sin") => mul(vec![half, sub(cos(d), cos(s))]),
        ("cos", "cos") => mul(vec![half, add(vec![cos(d), cos(s)])]),
        ("sin", _) => mul(vec![half, add(vec![sin(s), sin(d)])]),
        _ => mul(vec![half, sub(sin(s), sin(d))]),
    };
    rest.push(prod);
    for (n, a) in trig {
        rest.push(func(&n, vec![a]));
    }
    Some(mul(rest))
}

pub fn pow(b: Expr, e: Expr) -> Expr {
    tick();
    if b.is_sym("und") || e.is_sym("und") {
        return Expr::und();
    }
    // Infinitos: ∞² = ∞, 1/∞ = 0, ∞⁰ no está definido; e^(−∞) = 0, 2^∞ = ∞, 1^∞ no está definido.
    if b.is_infinite() {
        if let Expr::Num(n) = &e {
            if n.is_zero() {
                return Expr::und();
            }
            if n.is_negative() {
                return Expr::int(0);
            }
            if b.is_sym("inf") {
                return Expr::inf();
            }
            if let Some(k) = n.as_integer().filter(|_| n.is_integer() && !n.is_float()) {
                return if k.is_even() { Expr::inf() } else { Expr::minf() };
            }
        }
    }
    if e.is_infinite() {
        let base = if b.is_sym("e") || b.is_sym("pi") { Some(2.7) } else { b.as_num().map(|n| n.to_f64()) };
        if let Some(v) = base.filter(|v| *v > 0.0) {
            if b.is_one() {
                return Expr::und();
            }
            if v != 1.0 {
                return if (v > 1.0) == e.is_sym("inf") { Expr::inf() } else { Expr::int(0) };
            }
        }
    }
    // e^(iπk) con k entero o semientero: ±1 o ±i (como Maxima: e^(iπ) = −1).
    if b.is_sym("e") && e.symbols().is_empty() && has_sym(&e, "i") && has_sym(&e, "pi") {
        let k = mul(vec![e.clone(), pow(mul(vec![Expr::sym("i"), Expr::pi()]), Expr::int(-1))]);
        if let Some(k2) = k.as_num().map(|n| n.mul(&crate::num::Num::int(2))).filter(|n| n.is_integer() && !n.is_float()).and_then(|n| n.as_integer()) {
            let r = ((k2 % num_bigint::BigInt::from(4)) + num_bigint::BigInt::from(4)) % num_bigint::BigInt::from(4);
            return match r.to_string().as_str() {
                "0" => Expr::int(1),
                "1" => Expr::sym("i"),
                "2" => Expr::int(-1),
                _ => neg(Expr::sym("i")),
            };
        }
    }
    if let Expr::Num(en) = &e {
        if en.is_zero() && !en.is_float() {
            return Expr::int(1);
        }
        if en.is_one() && !en.is_float() {
            return b;
        }
    }
    if let Expr::Num(bn) = &b {
        if bn.is_zero() {
            return match &e {
                Expr::Num(en) if en.is_positive() => b,
                Expr::Num(_) => Expr::und(),
                _ if e.symbols().is_empty() && e.free_of_sym("i") => match crate::numeric::approx(&e) {
                    Some(v) if v > 0.0 => b,
                    Some(v) if v < 0.0 => Expr::und(),
                    _ => Expr::Pow(Box::new(b), Box::new(e)),
                },
                _ => Expr::Pow(Box::new(b), Box::new(e)),
            };
        }
        if bn.is_one() && !bn.is_float() {
            return b;
        }
        if let Expr::Num(en) = &e {
            return numeric_power(bn, en);
        }
    }
    if let Some(n) = e.as_num().and_then(|n| n.as_integer()) {
        return integer_power(b, n);
    }
    if let Expr::Num(en) = &e {
        if let Some(r) = rational_power_of(&b, en) {
            return r;
        }
    }
    if b.is_sym("e") {
        if let Expr::Fun(f, a) = &e {
            if f == "log" && a.len() == 1 {
                return a[0].clone();
            }
        }
        // e^(n·log x) = x^n
        if let Expr::Mul(f) = &e {
            let logs: Vec<&Expr> = f.iter().filter(|x| x.is_fun("log")).collect();
            if logs.len() == 1 && f.len() == 2 && f[0].is_num() {
                if let Expr::Fun(_, a) = logs[0] {
                    return pow(a[0].clone(), f[0].clone());
                }
            }
        }
    }
    if let Expr::Pow(r, s) = &b {
        // (e^x)^y = e^(x·y)
        if r.is_sym("e") {
            return pow((**r).clone(), mul(vec![(**s).clone(), e]));
        }
    }
    Expr::Pow(Box::new(b), Box::new(e))
}

fn integer_power(b: Expr, n: BigInt) -> Expr {
    match b {
        Expr::Pow(r, s) => pow(*r, mul(vec![*s, Expr::Num(Num::big(n))])),
        Expr::Mul(f) => mul(f.into_iter().map(|x| pow(x, Expr::Num(Num::big(n.clone())))).collect()),
        Expr::Sym(ref s) if s == "i" => {
            let k = n.mod_floor(&BigInt::from(4)).to_i32().unwrap_or(0);
            match k {
                0 => Expr::int(1),
                1 => b,
                2 => Expr::int(-1),
                _ => Expr::Mul(vec![Expr::int(-1), b]),
            }
        }
        // |x|² = x² solo si x es real (con la i no: |i|² = 1 pero i² = −1).
        Expr::Fun(ref f, ref a) if f == "abs" && n.is_even() && a[0].free_of_sym("i") => pow(a[0].clone(), Expr::Num(Num::big(n))),
        other => Expr::Pow(Box::new(other), Box::new(Expr::Num(Num::big(n)))),
    }
}

/// Potencia de exponente racional no entero de algo que no es un número.
fn rational_power_of(b: &Expr, e: &Num) -> Option<Expr> {
    let er = e.as_rational()?;
    match b {
        Expr::Pow(r, s) => {
            let sn = s.as_num()?;
            if let Some(si) = sn.as_integer() {
                let p = sn.mul(e);
                if si.is_odd() {
                    return Some(pow((**r).clone(), Expr::Num(p)));
                }
                // exponente par: (x²)^(1/2) = |x|
                if let Some(pi) = p.as_integer() {
                    if pi.is_even() {
                        return Some(pow((**r).clone(), Expr::Num(p)));
                    }
                    return Some(pow(func("abs", vec![(**r).clone()]), Expr::Num(p)));
                }
                return None;
            }
            // (x^(1/2))^(1/3) = x^(1/6)
            Some(pow((**r).clone(), Expr::Num(sn.mul(e))))
        }
        Expr::Mul(f) => {
            // Saca el coeficiente numérico positivo: √(4x) = 2√x.
            let c = f.first()?.as_num()?;
            if !c.is_positive() || c.is_float() {
                return None;
            }
            let rest = Expr::Mul(f[1..].to_vec());
            let rest = if f.len() == 2 { f[1].clone() } else { rest };
            let _ = er;
            Some(mul(vec![pow(Expr::Num(c.clone()), Expr::Num(e.clone())), Expr::Pow(Box::new(rest), Box::new(Expr::Num(e.clone())))]))
        }
        Expr::Add(ts) if ts.len() == 2 && *er == num_rational::BigRational::new(BigInt::from(1), BigInt::from(2)) => {
            denest_sqrt(&ts[0], &ts[1])
        }
        _ => None,
    }
}

/// Desanida radicales cuadráticos: √(a ± √b) = √((a + c)/2) ± √((a − c)/2)
/// cuando a > 0 racional y c = √(a² − b) es racional positivo (p. ej. √(5 + 2√6) = √3 + √2).
fn denest_sqrt(t0: &Expr, t1: &Expr) -> Option<Expr> {
    let parse_rat_rad = |e: &Expr| -> Option<(num_rational::BigRational, num_rational::BigRational)> {
        // Devuelve (coeficiente racional con signo, radicando racional positivo) para s·√q
        match e {
            Expr::Pow(base, exp_e) => {
                let r = exp_e.as_num()?.as_rational()?;
                if *r != num_rational::BigRational::new(BigInt::from(1), BigInt::from(2)) {
                    return None;
                }
                let q = base.as_num()?.as_rational()?;
                q.is_positive().then(|| (num_rational::BigRational::one(), q.clone()))
            }
            Expr::Mul(fs) if fs.len() == 2 => {
                let s = fs[0].as_num()?.as_rational()?;
                let Expr::Pow(base, exp_e) = &fs[1] else { return None };
                let r = exp_e.as_num()?.as_rational()?;
                if *r != num_rational::BigRational::new(BigInt::from(1), BigInt::from(2)) {
                    return None;
                }
                let q = base.as_num()?.as_rational()?;
                q.is_positive().then(|| (s.clone(), q.clone()))
            }
            _ => None,
        }
    };
    let (a, s, q) = if let (Some(an), Some((sn, qn))) = (t0.as_num().and_then(|n| n.as_rational()), parse_rat_rad(t1)) {
        (an.clone(), sn, qn)
    } else if let (Some(an), Some((sn, qn))) = (t1.as_num().and_then(|n| n.as_rational()), parse_rat_rad(t0)) {
        (an.clone(), sn, qn)
    } else {
        return None;
    };
    if !a.is_positive() {
        return None;
    }
    let b_rad = &s * &s * &q;
    let disc = &a * &a - b_rad;
    if !disc.is_positive() {
        return None;
    }
    // Comprueba que disc es cuadrado perfecto racional: numer y denom son cuadrados perfectos.
    let (cn, dn) = extract_power(disc.numer(), 2);
    let (cd, dd) = extract_power(disc.denom(), 2);
    if !dn.is_one() || !dd.is_one() {
        return None;
    }
    let c = num_rational::BigRational::new(cn, cd);
    let two = num_rational::BigRational::from_integer(BigInt::from(2));
    let u = (&a + &c) / &two;
    let v = (&a - &c) / &two;
    let su = sqrt(Expr::Num(Num::Rat(u)));
    let sv = sqrt(Expr::Num(Num::Rat(v)));
    Some(if s.is_positive() { add(vec![su, sv]) } else { sub(su, sv) })
}

/// Potencia de dos números: exacta si se puede (raíces perfectas, √8 = 2√2), en decimal
/// si alguno es decimal.
pub fn numeric_power(b: &Num, e: &Num) -> Expr {
    if b.is_float() || e.is_float() {
        let (x, y) = (b.to_f64(), e.to_f64());
        if x >= 0.0 || y.fract() == 0.0 {
            return Expr::float(x.powf(y));
        }
        if (2.0 * y).fract() == 0.0 {
            // (−a)^(k/2): con la i
            let m = (-x).powf(y);
            let k = ((2.0 * y) as i64).rem_euclid(4);
            return match k {
                1 => mul(vec![Expr::float(m), Expr::sym("i")]),
                3 => mul(vec![Expr::float(-m), Expr::sym("i")]),
                _ => Expr::float(if k == 2 { -m } else { m }),
            };
        }
        return Expr::Pow(Box::new(Expr::Num(b.clone())), Box::new(Expr::Num(e.clone())));
    }
    let keep = || Expr::Pow(Box::new(Expr::Num(b.clone())), Box::new(Expr::Num(e.clone())));
    if let Some(n) = e.as_integer() {
        return match b.powi(&n) {
            Some(r) => Expr::Num(r),
            None if b.is_zero() => Expr::und(),
            None => keep(),
        };
    }
    let (Some(p), Some(q)) = (e.numer(), e.denom()) else { return keep() };
    let Some(qn) = q.to_u32() else { return keep() };
    if qn > 1000 {
        return keep();
    }
    if b.is_negative() {
        let a = b.neg();
        if q.is_odd() {
            let r = numeric_power(&a, e);
            return if p.is_odd() { neg(r) } else { r };
        }
        if qn == 2 {
            return mul(vec![numeric_power(&a, e), pow(Expr::sym("i"), Expr::Num(Num::big(p)))]);
        }
        return keep();
    }
    // b > 0, e = p/q: b^(p/q) = b^k · b^(r/q), con 0 ≤ r < q
    let k = p.div_floor(&q);
    let r = &p - &k * &q;
    let Some(bk) = b.powi(&k) else { return keep() };
    let (Some(nb), Some(db)) = (b.numer(), b.denom()) else { return keep() };
    let (cn, dn) = extract_power(&nb, qn);
    let (cd, dd) = extract_power(&db, qn);
    if k.is_zero() && cn.is_one() && cd.is_one() && db.is_one() {
        return keep();
    }
    let rq = Num::rat(r.clone(), q.clone());
    let ri = r.to_u32().unwrap_or(0) as usize;
    let mut parts = vec![
        Expr::Num(bk),
        Expr::Num(Num::rat(num_traits::pow(cn, ri), num_traits::pow(cd, ri))),
    ];
    if !dn.is_one() {
        parts.push(Expr::Pow(Box::new(Expr::Num(Num::big(dn))), Box::new(Expr::Num(rq.clone()))));
    }
    if !dd.is_one() {
        parts.push(Expr::Pow(Box::new(Expr::Num(Num::big(dd))), Box::new(Expr::Num(rq.neg()))));
    }
    mul(parts)
}

// ---------------------------------------------------------------------------
// Funciones
// ---------------------------------------------------------------------------

/// Múltiplo racional de π: `pi` → 1, `k·pi` → k.
pub fn pi_multiple(e: &Expr) -> Option<num_rational::BigRational> {
    if e.is_sym("pi") {
        return Some(num_rational::BigRational::one());
    }
    if e.is_zero() && !e.as_num().is_some_and(|n| n.is_float()) {
        return Some(num_rational::BigRational::zero());
    }
    if let Expr::Mul(f) = e {
        if f.len() == 2 && f[1].is_sym("pi") {
            return f[0].as_num()?.as_rational().cloned();
        }
    }
    None
}

/// W(c·ln b) = ln n si nⁿ = bᶜ: W(ln 27) = ln 3; y W(u·eᵘ) = u.
fn exact_lambertw(a: &Expr) -> Option<Expr> {
    let v = crate::numeric::approx(a)?;
    let w = crate::numeric::lambertw(v);
    let n = w.exp().round();
    if v <= 0.0 || !(2.0..=200.0).contains(&n) || (w - n.ln()).abs() > 1e-12 {
        return None;
    }
    let (c, l) = split_coeff(a);
    let Expr::Fun(name, b) = &l else { return None };
    let b = b.first().filter(|_| name == "log" && b.len() == 1)?.as_num()?.as_integer()?;
    let c = c.as_integer().and_then(|c| c.to_u32()).filter(|c| *c <= 2000)?;
    let n = n as u32;
    (BigInt::from(n).pow(n) == b.pow(c)).then(|| func("log", vec![Expr::int(n as i64)]))
}

/// Seno exacto de k·π para k múltiplo de 1/5, 1/6, 1/8, 1/10 o 1/12.
fn sin_of_pi_multiple(k: &num_rational::BigRational) -> Option<Expr> {
    let two = num_rational::BigRational::from_integer(BigInt::from(2));
    let one = num_rational::BigRational::one();
    let mut k = k.clone();
    // a [0, 2)
    k = &k - (&k / &two).floor() * &two;
    if k >= one {
        return sin_of_pi_multiple(&(&k - &one)).map(neg);
    }
    let d = k.denom().to_u32()?;
    let n = k.numer().to_u32()?;
    let half = || Expr::frac(1, 2);
    let r2 = || mul(vec![Expr::frac(1, 2), sqrt(Expr::int(2))]);
    let r3 = || mul(vec![Expr::frac(1, 2), sqrt(Expr::int(3))]);
    Some(match (n, d) {
        (0, 1) => Expr::int(0),
        (1, 6) | (5, 6) => half(),
        (1, 4) | (3, 4) => r2(),
        (1, 3) | (2, 3) => r3(),
        (1, 2) => Expr::int(1),
        // Pentágono, octógono y dodecágono: (√5 ∓ 1)/4, √(10 ∓ 2√5)/4, √(2 ∓ √2)/2, (√6 ∓ √2)/4.
        (1, 10) | (9, 10) => add(vec![mul(vec![Expr::frac(1, 4), sqrt(Expr::int(5))]), Expr::frac(-1, 4)]),
        (3, 10) | (7, 10) => add(vec![mul(vec![Expr::frac(1, 4), sqrt(Expr::int(5))]), Expr::frac(1, 4)]),
        (1, 5) | (4, 5) => mul(vec![Expr::frac(1, 4), sqrt(add(vec![Expr::int(10), mul(vec![Expr::int(-2), sqrt(Expr::int(5))])]))]),
        (2, 5) | (3, 5) => mul(vec![Expr::frac(1, 4), sqrt(add(vec![Expr::int(10), mul(vec![Expr::int(2), sqrt(Expr::int(5))])]))]),
        (1, 8) | (7, 8) => mul(vec![Expr::frac(1, 2), sqrt(sub(Expr::int(2), sqrt(Expr::int(2))))]),
        (3, 8) | (5, 8) => mul(vec![Expr::frac(1, 2), sqrt(add(vec![Expr::int(2), sqrt(Expr::int(2))]))]),
        (1, 12) | (11, 12) => mul(vec![Expr::frac(1, 4), sqrt(Expr::int(2)), sub(sqrt(Expr::int(3)), Expr::int(1))]),
        (5, 12) | (7, 12) => mul(vec![Expr::frac(1, 4), sqrt(Expr::int(2)), add(vec![sqrt(Expr::int(3)), Expr::int(1)])]),
        _ => return None,
    })
}

/// sen, cos o tan de k·π sin valor exacto sencillo, con el ángulo llevado a (0, π/2):
/// cos(8π/7) = −cos(π/7).
fn first_quadrant(name: &str, k: &num_rational::BigRational) -> Option<Expr> {
    let one = num_rational::BigRational::one();
    let two = num_rational::BigRational::from_integer(BigInt::from(2));
    let half = num_rational::BigRational::new(BigInt::from(1), BigInt::from(2));
    if k.is_positive() && *k < half {
        return None;
    }
    let mut k = k - (k / &two).floor() * &two;
    let mut minus = false;
    if k >= one {
        k -= &one;
        minus = name != "tan";
    }
    if k > half {
        k = &one - &k;
        minus ^= name != "sin";
    }
    let r = Expr::Fun(name.to_string(), vec![mul(vec![Expr::Num(Num::Rat(k)), Expr::pi()])]);
    Some(if minus { neg(r) } else { r })
}

fn is_float_num(e: &Expr) -> bool {
    matches!(e, Expr::Num(n) if n.is_float())
}

fn all_numbers_some_float(args: &[Expr]) -> bool {
    args.iter().all(|a| a.is_num()) && args.iter().any(is_float_num)
}

/// Nombre canónico de una función (alias en español y de Maxima).
pub fn canonical_name(name: &str) -> &str {
    match name {
        "sen" => "sin",
        "tg" => "tan",
        "cotg" | "ctg" => "cot",
        "cosec" => "csc",
        "arcsin" | "arcsen" | "asen" => "asin",
        "arccos" => "acos",
        "arctan" | "arctg" | "atg" => "atan",
        "senh" => "sinh",
        "tgh" => "tanh",
        "ln" => "log",
        "raiz" => "sqrt",
        "ceiling" | "techo" => "ceil",
        "expintegral_si" | "senint" => "Si",
        "expintegral_ci" | "cosint" => "Ci",
        "expintegral_ei" => "Ei",
        "expintegral_li" | "logint" => "li",
        "fresnelS" => "fresnel_s",
        "fresnelC" => "fresnel_c",
        "heaviside" | "escalon" => "unit_step",
        "besselj" => "bessel_j",
        "bessely" => "bessel_y",
        "besseli" => "bessel_i",
        "besselk" => "bessel_k",
        "entier" | "suelo" => "floor",
        "abs" | "valor_absoluto" => "abs",
        "fact" | "factorial" => "factorial",
        _ => name,
    }
}

pub fn func(name: &str, args: Vec<Expr>) -> Expr {
    tick();
    let name = canonical_name(name);
    if args.iter().any(|a| a.is_sym("und")) && !matches!(name, "integrate" | "diff" | "limit" | "sum" | "product") {
        return Expr::und();
    }
    let keep = |args: Vec<Expr>| Expr::Fun(name.to_string(), args);
    let one = args.len() == 1;
    let a = args.first().cloned().unwrap_or(Expr::int(0));
    let fl = a.as_num().filter(|n| n.is_float()).map(|n| n.to_f64());
    match name {
        "exp" if one => exp(a),
        "sqrt" if one => sqrt(a),
        "cbrt" if one => pow(a, Expr::frac(1, 3)),
        "log" if one => {
            if a.is_one() {
                return Expr::int(0);
            }
            if a.is_sym("e") {
                return Expr::int(1);
            }
            if a.is_sym("inf") {
                return Expr::inf();
            }
            if a.is_zero() {
                return Expr::und();
            }
            if let Expr::Pow(b, e) = &a {
                if b.is_sym("e") {
                    return (**e).clone();
                }
            }
            if let Some(x) = fl {
                if x > 0.0 {
                    return Expr::float(x.ln());
                }
                return add(vec![Expr::float((-x).ln()), mul(vec![Expr::float(std::f64::consts::PI), Expr::sym("i")])]);
            }
            keep(args)
        }
        "log" if args.len() == 2 => {
            // log(x, b): logaritmo en base b.
            let (x, b) = (&args[0], &args[1]);
            if let Some(k) = exact_log(x, b) {
                return k;
            }
            div(func("log", vec![x.clone()]), func("log", vec![b.clone()]))
        }
        "log10" if one => func("log", vec![a, Expr::int(10)]),
        "log2" if one => func("log", vec![a, Expr::int(2)]),
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" if one => trig(name, a),
        "asin" | "acos" | "atan" if one => inverse_trig(name, a),
        "atan2" if args.len() == 2 => {
            if let (Some(y), Some(x)) = (args[0].as_num(), args[1].as_num()) {
                if args.iter().any(is_float_num) {
                    return Expr::float(y.to_f64().atan2(x.to_f64()));
                }
                // Ángulo exacto según el cuadrante.
                let pi = Expr::sym("pi");
                let half_pi = || div(pi.clone(), Expr::int(2));
                if x.is_positive() {
                    return func("atan", vec![div(args[0].clone(), args[1].clone())]);
                }
                if x.is_zero() {
                    if y.is_positive() {
                        return half_pi();
                    }
                    if y.is_negative() {
                        return neg(half_pi());
                    }
                    return keep(args);
                }
                let base = func("atan", vec![div(args[0].clone(), args[1].clone())]);
                return if y.is_negative() { add(vec![base, neg(pi)]) } else { add(vec![base, pi]) };
            }
            keep(args)
        }
        "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" if one => {
            if let Some(x) = fl {
                let v = match name {
                    "sinh" => x.sinh(),
                    "cosh" => x.cosh(),
                    "tanh" => x.tanh(),
                    "asinh" => x.asinh(),
                    "acosh" => x.acosh(),
                    _ => x.atanh(),
                };
                return Expr::float(v);
            }
            if a.is_zero() {
                return if name == "cosh" { Expr::int(1) } else { Expr::int(0) };
            }
            if a.is_negative_term() && name != "cosh" && name != "acosh" {
                return neg(func(name, vec![neg(a)]));
            }
            if a.is_negative_term() && name == "cosh" {
                return func(name, vec![neg(a)]);
            }
            keep(args)
        }
        "abs" if one => {
            if let Expr::Num(n) = &a {
                return Expr::Num(n.abs());
            }
            if a.is_sym("pi") || a.is_sym("e") || a.is_sym("inf") {
                return a;
            }
            if a.is_sym("minf") {
                return Expr::inf();
            }
            if a.is_fun("abs") {
                return a;
            }
            // |eˣ| = eˣ (con exponente real).
            if matches!(&a, Expr::Pow(b, x) if b.is_sym("e") && !has_sym(x, "i")) {
                return a;
            }
            if a.is_sym("i") {
                return Expr::int(1);
            }
            if a.is_negative_term() {
                return func("abs", vec![neg(a)]);
            }
            if let Expr::Pow(b, e) = &a {
                if e.as_num().and_then(|n| n.as_integer()).is_some_and(|n| n.is_even()) && b.free_of_sym("i") {
                    return a.clone();
                }
                if b.is_sym("e") {
                    return a.clone();
                }
            }
            if let Expr::Mul(f) = &a {
                if let Some(Expr::Num(c)) = f.first() {
                    let rest = f[1..].to_vec();
                    let rest = if rest.len() == 1 { rest[0].clone() } else { Expr::Mul(rest) };
                    return mul(vec![Expr::Num(c.abs()), func("abs", vec![rest])]);
                }
            }
            keep(args)
        }
        "sign" | "signum" if one => match &a {
            Expr::Num(n) if n.is_zero() => Expr::int(0),
            Expr::Num(n) => Expr::int(if n.is_negative() { -1 } else { 1 }),
            // Sin variables (sign(sin(2)), sign(pi − 3)): basta el valor decimal si no es casi 0.
            _ => match crate::numeric::approx(&a) {
                Some(v) if v.abs() > 1e-9 => Expr::int(if v < 0.0 { -1 } else { 1 }),
                _ => Expr::Fun("sign".into(), args),
            },
        },
        "floor" | "ceil" | "round" | "truncate" if one => {
            if let Expr::Num(n) = &a {
                return match n {
                    Num::Rat(r) => Expr::Num(Num::big(match name {
                        "floor" => r.floor().to_integer(),
                        "ceil" => r.ceil().to_integer(),
                        "round" => r.round().to_integer(),
                        _ => r.trunc().to_integer(),
                    })),
                    Num::Float(f) => {
                        let v = match name {
                            "floor" => f.floor(),
                            "ceil" => f.ceil(),
                            "round" => f.round(),
                            _ => f.trunc(),
                        };
                        match BigInt::from_f64_checked(v) {
                            Some(b) => Expr::Num(Num::big(b)),
                            None => Expr::float(v),
                        }
                    }
                };
            }
            keep(args)
        }
        "factorial" if one => {
            if let Some(n) = a.as_num().and_then(|n| n.as_integer()) {
                if n.is_negative() {
                    return Expr::und();
                }
                if let Some(k) = n.to_u32().filter(|k| *k <= 20_000) {
                    let mut p = BigInt::one();
                    for i in 2..=k {
                        p *= i;
                    }
                    return Expr::Num(Num::big(p));
                }
            }
            if let Some(x) = fl {
                return Expr::float(crate::numeric::gamma(x + 1.0));
            }
            keep(args)
        }
        "gamma" if one => {
            if let Some(n) = a.as_num().and_then(|n| n.as_integer()) {
                if n.is_positive() {
                    return func("factorial", vec![Expr::Num(Num::big(n - 1))]);
                }
                return Expr::und();
            }
            if let Some(Num::Rat(r)) = a.as_num() {
                if *r.denom() == BigInt::from(2) {
                    if let Some(m) = r.numer().to_i64() {
                        if (-21..=41).contains(&m) {
                            // Γ(1/2) = √π; Γ(x+1) = x·Γ(x)
                            let mut c = num_rational::BigRational::one();
                            if m > 1 {
                                let mut k = 1i64;
                                while k < m {
                                    c *= num_rational::BigRational::new(BigInt::from(k), BigInt::from(2));
                                    k += 2;
                                }
                            } else if m < 1 {
                                let mut k = m;
                                while k < 1 {
                                    c /= num_rational::BigRational::new(BigInt::from(k), BigInt::from(2));
                                    k += 2;
                                }
                            }
                            return mul(vec![Expr::Num(Num::Rat(c)), sqrt(Expr::pi())]);
                        }
                    }
                }
            }
            if let Some(x) = fl {
                return Expr::float(crate::numeric::gamma(x));
            }
            keep(args)
        }
        "binomial" if args.len() == 2 => {
            if args[1].is_zero() || args[1] == args[0] && !args[0].is_num() {
                return Expr::int(1);
            }
            if args[1].is_one() {
                return args[0].clone();
            }
            if all_numbers_some_float(&args) {
                let v: Vec<f64> = args.iter().map(|x| x.as_num().map(|n| n.to_f64()).unwrap_or(0.0)).collect();
                return Expr::float(crate::especiales::apply(name, &v).unwrap_or(f64::NAN));
            }
            if let (Some(n), Some(k)) = (args[0].as_num().and_then(|n| n.as_integer()), args[1].as_num().and_then(|n| n.as_integer())) {
                if k.is_negative() || (!n.is_negative() && k > n) {
                    return Expr::int(0);
                }
                if let Some(k) = k.to_u32().filter(|k| *k <= 100_000) {
                    let mut r = num_rational::BigRational::one();
                    for i in 0..k {
                        r *= num_rational::BigRational::new(&n - BigInt::from(i), BigInt::from(i + 1));
                    }
                    return Expr::Num(Num::Rat(r));
                }
            }
            keep(args)
        }
        "mod" if args.len() == 2 => {
            if let (Some(x), Some(m)) = (args[0].as_num(), args[1].as_num()) {
                if m.is_zero() {
                    return args[0].clone();
                }
                if let (Some(xr), Some(mr)) = (x.as_rational(), m.as_rational()) {
                    let q = (xr / mr).floor();
                    return Expr::Num(Num::Rat(xr - q * mr));
                }
                let (xf, mf) = (x.to_f64(), m.to_f64());
                return Expr::float(xf - (xf / mf).floor() * mf);
            }
            keep(args)
        }
        "max" | "min" if !args.is_empty() => {
            let mut flat: Vec<Expr> = Vec::new();
            for x in args {
                match x {
                    Expr::List(v) => flat.extend(v),
                    Expr::Fun(ref f, ref v) if f == name => flat.extend(v.iter().cloned()),
                    other => flat.push(other),
                }
            }
            let (nums, rest): (Vec<Expr>, Vec<Expr>) = flat.into_iter().partition(|x| x.is_num() || x.is_sym("pi") || x.is_sym("e"));
            let best = nums.into_iter().reduce(|p, q| {
                let (a, b) = (crate::numeric::approx(&p).unwrap_or(0.0), crate::numeric::approx(&q).unwrap_or(0.0));
                if (name == "max") == (b > a) {
                    q
                } else {
                    p
                }
            });
            let mut out = rest;
            out.sort_by(order);
            out.dedup();
            if let Some(b) = best {
                out.insert(0, b);
            }
            if out.len() == 1 {
                return out.remove(0);
            }
            Expr::Fun(name.into(), out)
        }
        "gcd" | "lcm" if args.len() >= 2 && args.iter().all(|x| x.is_integer()) => {
            let mut it = args.iter().filter_map(|x| x.as_num().and_then(|n| n.as_integer()));
            let first = it.next().unwrap_or_default();
            let r = it.fold(first, |acc, n| if name == "gcd" { acc.gcd(&n) } else { acc.lcm(&n) });
            Expr::Num(Num::big(r.abs()))
        }
        "charfun2" if args.len() == 3 => {
            // 1 si a ≤ x < b; 0 si no (los trozos de cspline y linearinterpol).
            match (crate::numeric::approx(&args[0]), crate::numeric::approx(&args[1]), crate::numeric::approx(&args[2])) {
                (Some(x), Some(a), Some(b)) => Expr::int((a <= x && x < b) as i64),
                _ => keep(args),
            }
        }
        "if" if args.len() >= 2 => match crate::numeric::eval_cond(&args[0], &|_| None) {
            Some(true) => args[1].clone(),
            Some(false) => args.get(2).cloned().unwrap_or(Expr::Bool(false)),
            None => keep(args),
        },
        // ζ(2), ζ(4)… tienen forma cerrada; las impares (ζ(3)) se quedan con su nombre.
        "zeta" if one => match (a.as_i64(), fl) {
            (Some(0), _) => Expr::frac(-1, 2),
            (Some(1), _) => Expr::inf(),
            (Some(2), _) => div(pow(Expr::pi(), Expr::int(2)), Expr::int(6)),
            (Some(4), _) => div(pow(Expr::pi(), Expr::int(4)), Expr::int(90)),
            (Some(6), _) => div(pow(Expr::pi(), Expr::int(6)), Expr::int(945)),
            (Some(8), _) => div(pow(Expr::pi(), Expr::int(8)), Expr::int(9450)),
            // ζ(2k) con números de Bernoulli; ζ(−n) = −B(n+1)/(n+1).
            (Some(k), _) if k > 8 && k <= 40 && k % 2 == 0 => match crate::special::bernoulli(k as usize) {
                Ok(b) => {
                    let b = if b.is_negative_term() { neg(b) } else { b };
                    mul(vec![div(mul(vec![b, pow(Expr::int(2), Expr::int(k - 1))]), func("factorial", vec![Expr::int(k)])), pow(Expr::pi(), Expr::int(k))])
                }
                Err(_) => keep(args),
            },
            (Some(k), _) if (-40..0).contains(&k) => match crate::special::bernoulli((1 - k) as usize) {
                Ok(b) => neg(div(b, Expr::int(1 - k))),
                Err(_) => keep(args),
            },
            (_, Some(x)) if x != 1.0 => Expr::float(crate::numeric::zeta(x)),
            _ => keep(args),
        },
        // Integral del seno: Si(x) = ∫₀ˣ sen(t)/t dt, impar, con Si(∞) = π/2.
        "Si" if one => match fl {
            Some(x) => Expr::float(crate::numeric::sine_integral(x)),
            None if a.is_zero() => Expr::int(0),
            None if a.is_sym("inf") => div(Expr::pi(), Expr::int(2)),
            None if a.is_sym("minf") => neg(div(Expr::pi(), Expr::int(2))),
            None if a.is_negative_term() => neg(func("Si", vec![neg(a)])),
            None => keep(args),
        },
        // Integral del coseno: Ci(x), con Ci(∞) = 0 y Ci(0) = −∞.
        "Ci" if one => match fl {
            Some(x) => Expr::float(crate::numeric::cosine_integral(x)),
            None if a.is_sym("inf") => Expr::int(0),
            None if a.is_zero() => Expr::minf(),
            None => keep(args),
        },
        // Integral exponencial: Ei(x), con Ei(−∞) = 0, Ei(∞) = ∞.
        "Ei" if one => match fl {
            Some(x) => Expr::float(crate::numeric::exp_integral(x)),
            None if a.is_sym("minf") => Expr::int(0),
            None if a.is_sym("inf") => Expr::inf(),
            None if a.is_zero() => Expr::minf(),
            None => keep(args),
        },
        // Integral logarítmica: li(x), con li(0) = 0, li(∞) = ∞.
        "li" if one => match fl {
            Some(x) => Expr::float(crate::numeric::log_integral(x)),
            None if a.is_zero() => Expr::int(0),
            None if a.is_one() => Expr::minf(),
            None if a.is_sym("inf") => Expr::inf(),
            None => keep(args),
        },
        "erf" if one => match fl {
            Some(x) => Expr::float(crate::numeric::erf(x)),
            None if a.is_zero() => Expr::int(0),
            None if a.is_sym("inf") => Expr::int(1),
            None if a.is_sym("minf") => Expr::int(-1),
            // erf es impar
            None if a.is_negative_term() => neg(func("erf", vec![neg(a)])),
            None => keep(args),
        },
        "erfc" if one => match fl {
            Some(x) => Expr::float(crate::numeric::erfc(x)),
            None if a.is_zero() => Expr::int(1),
            None if a.is_sym("inf") => Expr::int(0),
            None if a.is_sym("minf") => Expr::int(2),
            None => keep(args),
        },
        "erfi" if one => match fl {
            Some(x) => Expr::float(crate::numeric::erfi(x)),
            None if a.is_zero() => Expr::int(0),
            None if a.is_sym("inf") => Expr::inf(),
            None if a.is_sym("minf") => Expr::minf(),
            None if a.is_negative_term() => neg(func("erfi", vec![neg(a)])),
            None => keep(args),
        },
        "fresnel_s" | "fresnel_c" if one => match fl {
            Some(x) => Expr::float(if name == "fresnel_s" { crate::numeric::fresnel_s(x) } else { crate::numeric::fresnel_c(x) }),
            None if a.is_zero() => Expr::int(0),
            None if a.is_sym("inf") => Expr::frac(1, 2),
            None if a.is_sym("minf") => Expr::frac(-1, 2),
            None if a.is_negative_term() => neg(func(name, vec![neg(a)])),
            None => keep(args),
        },
        "lambertw" if one => match fl {
            Some(x) => Expr::float(crate::numeric::lambertw(x)),
            None if a.is_zero() => Expr::int(0),
            None if a.is_sym("e") => Expr::int(1),
            None if a == neg(pow(Expr::sym("e"), Expr::int(-1))) => Expr::int(-1),
            None if a.is_sym("inf") => Expr::inf(),
            None => exact_lambertw(&a).unwrap_or_else(|| keep(args)),
        },
        "beta" if args.len() == 2 => {
            if all_numbers_some_float(&args) {
                let (x, y) = (args[0].as_num().map(|n| n.to_f64()).unwrap_or(0.0), args[1].as_num().map(|n| n.to_f64()).unwrap_or(0.0));
                return Expr::float(crate::numeric::beta_fn(x, y));
            }
            // Exacto para enteros positivos y semienteros: B(a, b) = Γ(a)Γ(b)/Γ(a+b)
            let is_exact_gamma = |e: &Expr| match e.as_num() {
                Some(Num::Rat(r)) => r.is_positive() && (*r.denom() == BigInt::from(1) || *r.denom() == BigInt::from(2)) && r.numer().to_i64().is_some_and(|m| m <= 40),
                _ => false,
            };
            // a + b entero: B(a, b) = Π(j − a)/(n − 1)! · π/sen(πa)
            if let (Some(Num::Rat(a)), Some(Num::Rat(b))) = (args[0].as_num(), args[1].as_num()) {
                let s = a + b;
                if a.is_positive() && b.is_positive() && !a.is_integer() && s.is_integer() {
                    if let Some(n) = s.to_integer().to_i64().filter(|n| *n <= 40) {
                        let mut fs = vec![Expr::pi(), pow(func("sin", vec![mul(vec![Expr::pi(), args[0].clone()])]), Expr::int(-1))];
                        for j in 1..n {
                            fs.push(div(sub(Expr::int(j), args[0].clone()), Expr::int(j)));
                        }
                        return mul(fs);
                    }
                }
            }
            if is_exact_gamma(&args[0]) && is_exact_gamma(&args[1]) {
                let ga = func("gamma", vec![args[0].clone()]);
                let gb = func("gamma", vec![args[1].clone()]);
                let gab = func("gamma", vec![add(vec![args[0].clone(), args[1].clone()])]);
                return div(mul(vec![ga, gb]), gab);
            }
            keep(args)
        }
        "bessel_j" if args.len() == 2 => {
            if all_numbers_some_float(&args) {
                let (nu, x) = (args[0].as_num().map(|n| n.to_f64()).unwrap_or(0.0), args[1].as_num().map(|n| n.to_f64()).unwrap_or(0.0));
                return Expr::float(crate::numeric::bessel_j(nu, x));
            }
            if args[1].is_zero() {
                if args[0].is_zero() {
                    return Expr::int(1);
                }
                if args[0].as_num().is_some_and(|n| n.is_positive()) {
                    return Expr::int(0);
                }
            }
            if args[1].is_sym("inf") || args[1].is_sym("minf") {
                return Expr::int(0);
            }
            keep(args)
        }
        "elliptic_k" if one => match fl {
            Some(x) => Expr::float(crate::numeric::elliptic_k(x)),
            None if a.is_zero() => div(Expr::pi(), Expr::int(2)),
            None if a.is_one() || a == Expr::int(-1) => Expr::inf(),
            None => keep(args),
        },
        "elliptic_e" if one => match fl {
            Some(x) => Expr::float(crate::numeric::elliptic_e(x)),
            None if a.is_zero() => div(Expr::pi(), Expr::int(2)),
            None if a.is_one() || a == Expr::int(-1) => Expr::int(1),
            None => keep(args),
        },
        "dilog" if one => match fl {
            Some(x) => Expr::float(crate::numeric::dilog(x)),
            None if a.is_zero() => Expr::int(0),
            None if a.is_one() => div(pow(Expr::pi(), Expr::int(2)), Expr::int(6)),
            None if a == Expr::int(-1) => neg(div(pow(Expr::pi(), Expr::int(2)), Expr::int(12))),
            None if a == Expr::frac(1, 2) => sub(div(pow(Expr::pi(), Expr::int(2)), Expr::int(12)), mul(vec![Expr::frac(1, 2), pow(ln(Expr::int(2)), Expr::int(2))])),
            None => keep(args),
        },
        "normal_pdf" if one => match fl {
            Some(x) => Expr::float(crate::numeric::normal_pdf(x)),
            None if a.is_zero() => recip(sqrt(mul(vec![Expr::int(2), Expr::pi()]))),
            None => keep(args),
        },
        "normal_cdf" if one => match fl {
            Some(x) => Expr::float(crate::numeric::normal_cdf(x)),
            None if a.is_zero() => Expr::frac(1, 2),
            None if a.is_sym("inf") => Expr::int(1),
            None if a.is_sym("minf") => Expr::int(0),
            None => keep(args),
        },
        "normal_inv" if one => match fl {
            Some(x) => Expr::float(crate::numeric::normal_inv(x)),
            None if a == Expr::frac(1, 2) => Expr::int(0),
            None => keep(args),
        },
        "digamma" if one => match fl {
            Some(x) => Expr::float(crate::numeric::digamma(x)),
            None if a.is_one() => neg(Expr::sym("gamma_euler")),
            None if a == Expr::frac(1, 2) => sub(neg(Expr::sym("gamma_euler")), mul(vec![Expr::int(2), ln(Expr::int(2))])),
            None => {
                if let Some(n) = a.as_i64().filter(|&n| (2..=200).contains(&n)) {
                    if let Ok(h) = crate::special::harmonic((n - 1) as usize, 1) {
                        return sub(h, Expr::sym("gamma_euler"));
                    }
                }
                crate::especiales::exact(name, &args).unwrap_or_else(|| keep(args))
            }
        },
        _ => {
            if all_numbers_some_float(&args) {
                if let Some(v) = crate::numeric::apply_float(name, &args.iter().map(|x| x.as_num().map(|n| n.to_f64()).unwrap_or(0.0)).collect::<Vec<_>>()) {
                    return Expr::float(v);
                }
            }
            crate::especiales::exact(name, &args).unwrap_or_else(|| keep(args))
        }
    }
}

trait FromF64Checked {
    fn from_f64_checked(v: f64) -> Option<BigInt>;
}

impl FromF64Checked for BigInt {
    fn from_f64_checked(v: f64) -> Option<BigInt> {
        if v.is_finite() && v.abs() < 1e300 {
            num_traits::FromPrimitive::from_f64(v)
        } else {
            None
        }
    }
}

/// log_b(x) exacto cuando x es una potencia racional de b (log(8, 2) = 3).
fn exact_log(x: &Expr, b: &Expr) -> Option<Expr> {
    if x == b {
        return Some(Expr::int(1));
    }
    if x.is_one() {
        return Some(Expr::int(0));
    }
    let (xn, bn) = (x.as_num()?, b.as_num()?);
    if xn.is_float() || bn.is_float() {
        let v = xn.to_f64().ln() / bn.to_f64().ln();
        return Some(Expr::float(v));
    }
    if !xn.is_positive() || !bn.is_positive() || bn.is_one() {
        return None;
    }
    // Prueba exponentes k = p/q con q pequeño: x^q = b^p.
    let est = xn.to_f64().ln() / bn.to_f64().ln();
    for q in 1..=6i64 {
        let p = (est * q as f64).round() as i64;
        if ((p as f64) / (q as f64) - est).abs() > 1e-9 {
            continue;
        }
        let lhs = xn.powi(&BigInt::from(q))?;
        let rhs = bn.powi(&BigInt::from(p))?;
        if lhs == rhs {
            return Some(Expr::frac(p, q));
        }
    }
    None
}

fn trig(name: &str, a: Expr) -> Expr {
    if let Some(x) = a.as_num().filter(|n| n.is_float()).map(|n| n.to_f64()) {
        let v = match name {
            "sin" => x.sin(),
            "cos" => x.cos(),
            "tan" => x.tan(),
            "cot" => 1.0 / x.tan(),
            "sec" => 1.0 / x.cos(),
            _ => 1.0 / x.sin(),
        };
        return Expr::float(v);
    }
    // Inversas
    if let Expr::Fun(g, b) = &a {
        let inv = match name {
            "sin" => "asin",
            "cos" => "acos",
            "tan" => "atan",
            _ => "",
        };
        if g == inv && b.len() == 1 {
            return b[0].clone();
        }
        // sen(acos u) = √(1 − u²), cos(atan u) = 1/√(1 + u²)…
        if b.len() == 1 && matches!(name, "sin" | "cos" | "tan") && matches!(g.as_str(), "asin" | "acos" | "atan") {
            let u = b[0].clone();
            let square = pow(u.clone(), Expr::int(2));
            let other = if g == "atan" { sqrt(add(vec![Expr::int(1), square])) } else { sqrt(simplify(&sub(Expr::int(1), square))) };
            return match (name, g.as_str()) {
                ("sin", "acos") | ("cos", "asin") => other,
                ("tan", "asin") | ("sin", "atan") => div(u, other),
                ("tan", _) => div(other, u),
                _ => recip(other),
            };
        }
    }
    // Valores exactos en múltiplos de π
    if let Some(k) = pi_multiple(&a) {
        let half = num_rational::BigRational::new(BigInt::from(1), BigInt::from(2));
        let s = sin_of_pi_multiple(&k);
        let c = sin_of_pi_multiple(&(&k + &half));
        if let (Some(s), Some(c)) = (s, c) {
            return match name {
                "sin" => s,
                "cos" => c,
                "tan" => {
                    if c.is_zero() {
                        Expr::und()
                    } else {
                        simplify(&div(s, c))
                    }
                }
                "cot" => {
                    if s.is_zero() {
                        Expr::und()
                    } else {
                        simplify(&div(c, s))
                    }
                }
                "sec" => {
                    if c.is_zero() {
                        Expr::und()
                    } else {
                        recip(c)
                    }
                }
                _ => {
                    if s.is_zero() {
                        Expr::und()
                    } else {
                        recip(s)
                    }
                }
            };
        }
        if matches!(name, "sin" | "cos" | "tan") {
            if let Some(r) = first_quadrant(name, &k) {
                return r;
            }
        }
    }
    // Paridad
    if a.is_negative_term() {
        let p = neg(a);
        return match name {
            "cos" | "sec" => func(name, vec![p]),
            _ => neg(func(name, vec![p])),
        };
    }
    Expr::Fun(name.to_string(), vec![a])
}

fn inverse_trig(name: &str, a: Expr) -> Expr {
    if let Some(x) = a.as_num().filter(|n| n.is_float()).map(|n| n.to_f64()) {
        let v = match name {
            "asin" => x.asin(),
            "acos" => x.acos(),
            _ => x.atan(),
        };
        if v.is_finite() {
            return Expr::float(v);
        }
    }
    if a.is_sym("inf") && name == "atan" {
        return mul(vec![Expr::frac(1, 2), Expr::pi()]);
    }
    if a.is_sym("minf") && name == "atan" {
        return mul(vec![Expr::frac(-1, 2), Expr::pi()]);
    }
    let pi_times = |p: i64, q: i64| mul(vec![Expr::frac(p, q), Expr::pi()]);
    let half = Expr::frac(1, 2);
    let r2 = mul(vec![Expr::frac(1, 2), sqrt(Expr::int(2))]);
    let r3 = mul(vec![Expr::frac(1, 2), sqrt(Expr::int(3))]);
    let r3_3 = mul(vec![Expr::frac(1, 3), sqrt(Expr::int(3))]);
    let s3 = sqrt(Expr::int(3));
    match name {
        "asin" => {
            if a.is_zero() {
                return Expr::int(0);
            }
            if a.is_one() {
                return pi_times(1, 2);
            }
            if a == half {
                return pi_times(1, 6);
            }
            if a == r2 {
                return pi_times(1, 4);
            }
            if a == r3 {
                return pi_times(1, 3);
            }
            if a.is_negative_term() {
                return neg(func("asin", vec![neg(a)]));
            }
        }
        "acos" => {
            if a.is_zero() {
                return pi_times(1, 2);
            }
            if a.is_one() {
                return Expr::int(0);
            }
            if a == half {
                return pi_times(1, 3);
            }
            if a == r2 {
                return pi_times(1, 4);
            }
            if a == r3 {
                return pi_times(1, 6);
            }
            if a.is_negative_term() {
                return sub(Expr::pi(), func("acos", vec![neg(a)]));
            }
        }
        _ => {
            if a.is_zero() {
                return Expr::int(0);
            }
            if a.is_one() {
                return pi_times(1, 4);
            }
            if a == s3 {
                return pi_times(1, 3);
            }
            if a == r3_3 {
                return pi_times(1, 6);
            }
            if a.is_negative_term() {
                return neg(func("atan", vec![neg(a)]));
            }
        }
    }
    Expr::Fun(name.to_string(), vec![a])
}

// ---------------------------------------------------------------------------
// Simplificación completa
// ---------------------------------------------------------------------------

/// Vuelve a simplificar una expresión entera, desde las hojas.
pub fn simplify(e: &Expr) -> Expr {
    match e {
        Expr::Add(v) => add(v.iter().map(simplify).collect()),
        Expr::Mul(v) => mul(v.iter().map(simplify).collect()),
        Expr::Pow(a, b) => pow(simplify(a), simplify(b)),
        Expr::Fun(n, v) => func(n, v.iter().map(simplify).collect()),
        other => other.map(simplify),
    }
}

/// Sustituye y simplifica.
pub fn subst(e: &Expr, from: &Expr, to: &Expr) -> Expr {
    simplify(&e.replace(from, to))
}

/// Numerador y denominador (factores con exponente negativo), sin desarrollar.
pub fn num_den(e: &Expr) -> (Expr, Expr) {
    let factors: Vec<Expr> = match e {
        Expr::Mul(f) => f.clone(),
        other => vec![other.clone()],
    };
    let mut n = Vec::new();
    let mut d = Vec::new();
    for f in factors {
        match &f {
            Expr::Pow(b, x) if x.is_negative_term() => d.push(pow((**b).clone(), neg((**x).clone()))),
            Expr::Num(Num::Rat(r)) if !r.is_integer() => {
                n.push(Expr::Num(Num::big(r.numer().clone())));
                d.push(Expr::Num(Num::big(r.denom().clone())));
            }
            _ => n.push(f),
        }
    }
    (mul(n), mul(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn x() -> Expr {
        Expr::sym("x")
    }

    fn ev(s: &str) -> Expr {
        simplify(&crate::parse::parse_expr(s).unwrap())
    }

    #[test]
    fn restar_un_parentesis_anula_lo_que_se_repite() {
        assert_eq!(ev("x^2 - (x^2 - 1)"), Expr::int(1));
        assert_eq!(ev("(x + 1) - (x - 1)"), Expr::int(2));
        assert_eq!(ev("a - (a + b)"), ev("-b"));
        assert_eq!(ev("1 - (n + 1)"), ev("-n"));
        // Si no se anula nada, el paréntesis se queda (como en una serie de Taylor).
        assert!(matches!(ev("(x - pi)^3/6 - (x - pi)"), Expr::Add(ref v) if v.len() == 2));
        assert!(matches!(ev("2*(x + 1) + 3"), Expr::Add(ref v) if v.len() == 2));
        // Exponentes que se juntan: x · x^(−(n + 1)) = x^(−n)
        assert_eq!(ev("x * x^(-(n + 1))"), ev("x^(-n)"));
    }

    #[test]
    fn factoriales_que_se_cancelan() {
        assert_eq!(ev("(n + 1)!/n!"), ev("n + 1"));
        assert_eq!(ev("n!/(n + 1)!"), ev("1/(n + 1)"));
        assert_eq!(ev("(n + 2)!/n!"), ev("(n + 1)*(n + 2)"));
        assert_eq!(ev("2^(n + 1)/(n + 1)! * n!/2^n"), ev("2/(n + 1)"));
        assert_eq!(ev("5!/3!"), Expr::int(20));
    }

    #[test]
    fn terminos_semejantes() {
        // x + 2x + 3 - 3 = 3x
        let e = add(vec![x(), mul(vec![Expr::int(2), x()]), Expr::int(3), Expr::int(-3)]);
        assert_eq!(e, mul(vec![Expr::int(3), x()]));
        assert_eq!(sub(x(), x()), Expr::int(0));
    }

    #[test]
    fn potencias() {
        // x·x² = x³
        assert_eq!(mul(vec![x(), pow(x(), Expr::int(2))]), pow(x(), Expr::int(3)));
        // √8 = 2√2
        assert_eq!(sqrt(Expr::int(8)), mul(vec![Expr::int(2), Expr::Pow(Box::new(Expr::int(2)), Box::new(Expr::frac(1, 2)))]));
        // √2·√2 = 2
        assert_eq!(mul(vec![sqrt(Expr::int(2)), sqrt(Expr::int(2))]), Expr::int(2));
        // 8^(1/3) = 2; (-8)^(1/3) = -2
        assert_eq!(pow(Expr::int(8), Expr::frac(1, 3)), Expr::int(2));
        assert_eq!(pow(Expr::int(-8), Expr::frac(1, 3)), Expr::int(-2));
        // √(-4) = 2i; i² = -1
        assert_eq!(sqrt(Expr::int(-4)), mul(vec![Expr::int(2), Expr::sym("i")]));
        assert_eq!(pow(Expr::sym("i"), Expr::int(2)), Expr::int(-1));
        // √(x²) = |x|
        assert_eq!(sqrt(pow(x(), Expr::int(2))), func("abs", vec![x()]));
        // e^(log x) = x
        assert_eq!(exp(ln(x())), x());
        // 2^10
        assert_eq!(pow(Expr::int(2), Expr::int(10)), Expr::int(1024));
    }

    #[test]
    fn trigonometria_exacta() {
        let pi = Expr::pi();
        assert_eq!(sin(pi.clone()), Expr::int(0));
        assert_eq!(cos(pi.clone()), Expr::int(-1));
        assert_eq!(sin(mul(vec![Expr::frac(1, 6), pi.clone()])), Expr::frac(1, 2));
        assert_eq!(cos(mul(vec![Expr::frac(2, 3), pi.clone()])), Expr::frac(-1, 2));
        assert_eq!(func("tan", vec![mul(vec![Expr::frac(1, 4), pi.clone()])]), Expr::int(1));
        assert_eq!(func("atan", vec![Expr::int(1)]), mul(vec![Expr::frac(1, 4), pi]));
        assert_eq!(sin(neg(x())), neg(sin(x())));
        assert_eq!(cos(neg(x())), cos(x()));
    }

    #[test]
    fn funciones_con_numeros() {
        assert_eq!(func("factorial", vec![Expr::int(5)]), Expr::int(120));
        assert_eq!(func("binomial", vec![Expr::int(5), Expr::int(2)]), Expr::int(10));
        assert_eq!(func("log", vec![Expr::int(8), Expr::int(2)]), Expr::int(3));
        assert_eq!(func("abs", vec![Expr::int(-3)]), Expr::int(3));
        assert_eq!(func("mod", vec![Expr::int(17), Expr::int(5)]), Expr::int(2));
        assert_eq!(func("max", vec![Expr::int(2), Expr::int(7), Expr::int(3)]), Expr::int(7));
        assert_eq!(func("gcd", vec![Expr::int(12), Expr::int(18)]), Expr::int(6));
    }
}
