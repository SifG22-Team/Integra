//! Series de potencias (de Laurent) truncadas en t = 0, con coeficientes exactos.
//!
//! Sirven para los límites y los desarrollos de Taylor en los que derivar no acaba nunca:
//! `(1 + 1/n)ⁿ`, `(1 + t)^(1/t)`… Se calcula con las series directamente (sumar,
//! multiplicar, dividir, potencias y exp, log, sen, cos, atan… de una serie) en vez de con
//! derivadas sucesivas, cuyo tamaño crece sin parar.
//!
//! Una serie es t^val · (c₀ + c₁ t + c₂ t² + …) + O(t^(val + n)), con n coeficientes
//! conocidos. Todo lo que no se sabe desarrollar (abs, funciones sin regla, log t…) da
//! `None` y quien llama sigue por otro camino.

use num_traits::ToPrimitive;

use crate::expr::Expr;
use crate::num::Num;
use crate::numeric;
use crate::simplify::{add, cos, div, exp, func, ln, mul, neg, pow, simplify, sin, subst};

#[derive(Clone, Debug)]
struct Series {
    val: i64,
    coef: Vec<Expr>,
}

/// ¿Es cero este coeficiente? (Simplificado o, si es un número, con los decimales.)
fn is_zero_coef(c: &Expr) -> bool {
    c.is_zero() || numeric::approx(c).is_some_and(|v| v.abs() < 1e-13)
}

impl Series {
    fn prec(&self) -> i64 {
        self.val + self.coef.len() as i64
    }

    /// Coeficiente de t^p (0 si p < val; `None` si no se conoce).
    fn at(&self, p: i64) -> Option<&Expr> {
        if p < self.val {
            return None;
        }
        self.coef.get((p - self.val) as usize)
    }

    fn get(&self, p: i64) -> Expr {
        self.at(p).cloned().unwrap_or_else(|| Expr::int(0))
    }

    /// Quita los ceros del principio (la precisión no cambia).
    fn normalize(mut self) -> Series {
        let k = self.coef.iter().take_while(|c| is_zero_coef(c)).count();
        self.coef.drain(..k);
        self.val += k as i64;
        self
    }

    fn constant(c: Expr, prec: i64) -> Series {
        let n = prec.max(1) as usize;
        let mut coef = vec![Expr::int(0); n];
        coef[0] = c;
        Series { val: 0, coef }
    }

    fn var(prec: i64) -> Series {
        let n = (prec - 1).max(1) as usize;
        let mut coef = vec![Expr::int(0); n];
        coef[0] = Expr::int(1);
        Series { val: 1, coef }
    }

    fn add(&self, o: &Series) -> Series {
        let val = self.val.min(o.val);
        let prec = self.prec().min(o.prec());
        let coef = (val..prec).map(|p| simplify(&add(vec![self.get(p), o.get(p)]))).collect();
        Series { val, coef }
    }

    fn scale(&self, c: &Expr) -> Series {
        Series { val: self.val, coef: self.coef.iter().map(|a| simplify(&mul(vec![c.clone(), a.clone()]))).collect() }
    }

    fn mul(&self, o: &Series) -> Series {
        let (a, b) = (self.clone().normalize(), o.clone().normalize());
        let val = a.val + b.val;
        let n = a.coef.len().min(b.coef.len());
        let coef = (0..n).map(|k| simplify(&add((0..=k).map(|i| mul(vec![a.coef[i].clone(), b.coef[k - i].clone()])).collect()))).collect();
        Series { val, coef }
    }

    /// 1/s (el primer coeficiente no puede ser cero).
    fn inv(&self) -> Option<Series> {
        let a = self.clone().normalize();
        let c0 = a.coef.first()?.clone();
        let n = a.coef.len();
        let r0 = simplify(&div(Expr::int(1), c0.clone()));
        let mut b: Vec<Expr> = vec![r0.clone()];
        for k in 1..n {
            let s = add((1..=k).map(|i| mul(vec![a.coef[i].clone(), b[k - i].clone()])).collect());
            b.push(simplify(&neg(mul(vec![r0.clone(), s]))));
        }
        Some(Series { val: -a.val, coef: b })
    }

    fn powi(&self, k: i64) -> Option<Series> {
        if k < 0 {
            return self.inv()?.powi(-k);
        }
        let mut out: Option<Series> = None;
        let mut base = self.clone();
        let mut k = k;
        if k == 0 {
            return Some(Series::constant(Expr::int(1), self.prec().max(1)));
        }
        while k > 0 {
            if k & 1 == 1 {
                out = Some(match out {
                    None => base.clone(),
                    Some(o) => o.mul(&base),
                });
            }
            k >>= 1;
            if k > 0 {
                base = base.mul(&base);
            }
        }
        out
    }

    /// s^r con r racional: s = c₀ t^v (1 + w); v·r tiene que ser entero.
    fn pow_rat(&self, p: i64, q: i64) -> Option<Series> {
        let a = self.clone().normalize();
        let c0 = a.coef.first()?.clone();
        if (a.val * p) % q != 0 {
            return None;
        }
        // Raíz par de un número negativo: no es real.
        if q % 2 == 0 && numeric::approx(&c0).is_some_and(|v| v < 0.0) {
            return None;
        }
        let r = Expr::frac(p, q);
        let u: Vec<Expr> = a.coef.iter().map(|c| simplify(&div(c.clone(), c0.clone()))).collect();
        // g = u^r: n g_n = Σ_{k=1..n} (k·r − (n − k)) u_k g_{n−k}  (u₀ = 1).
        let mut g = vec![Expr::int(1)];
        for n in 1..u.len() {
            let s = add((1..=n).map(|k| mul(vec![sub_num(mul(vec![Expr::int(k as i64), r.clone()]), (n - k) as i64), u[k].clone(), g[n - k].clone()])).collect());
            g.push(simplify(&div(s, Expr::int(n as i64))));
        }
        let lead = simplify(&pow(c0, r));
        Some(Series { val: a.val * p / q, coef: g }.scale(&lead))
    }

    /// Parte sin término constante y el término constante (para exp, sen, cos…). La serie
    /// tiene que empezar en t⁰ o más arriba.
    fn split_constant(&self) -> Option<(Expr, Vec<Expr>)> {
        let a = self.clone().normalize();
        if a.val < 0 {
            return None;
        }
        let prec = a.prec();
        let w: Vec<Expr> = (0..prec).map(|p| if p == 0 { Expr::int(0) } else { a.get(p) }).collect();
        Some((a.get(0), w))
    }

    fn exp(&self) -> Option<Series> {
        let (c0, w) = self.split_constant()?;
        // g = e^w: n g_n = Σ k w_k g_{n−k}.
        let mut g = vec![Expr::int(1)];
        for n in 1..w.len() {
            let s = add((1..=n).map(|k| mul(vec![Expr::int(k as i64), w[k].clone(), g[n - k].clone()])).collect());
            g.push(simplify(&div(s, Expr::int(n as i64))));
        }
        Some(Series { val: 0, coef: g }.scale(&simplify(&exp(c0))))
    }

    fn log(&self) -> Option<Series> {
        let a = self.clone().normalize();
        // log t no tiene serie de potencias.
        if a.val != 0 {
            return None;
        }
        let c0 = a.coef.first()?.clone();
        let n = a.coef.len();
        // g = log a: a_n·n = Σ_{k=1..n} k g_k a_{n−k}.
        let mut g = vec![simplify(&ln(c0.clone()))];
        for m in 1..n {
            let s = add((1..m).map(|k| mul(vec![Expr::int(k as i64), g[k].clone(), a.coef[m - k].clone()])).collect());
            let gm = div(sub_expr(mul(vec![Expr::int(m as i64), a.coef[m].clone()]), s), mul(vec![Expr::int(m as i64), c0.clone()]));
            g.push(simplify(&gm));
        }
        Some(Series { val: 0, coef: g })
    }

    /// sen y cos a la vez.
    fn sin_cos(&self) -> Option<(Series, Series)> {
        let (c0, w) = self.split_constant()?;
        let n = w.len();
        let mut s = vec![Expr::int(0)];
        let mut c = vec![Expr::int(1)];
        for m in 1..n {
            let sm = add((1..=m).map(|k| mul(vec![Expr::int(k as i64), w[k].clone(), c[m - k].clone()])).collect());
            let cm = add((1..=m).map(|k| mul(vec![Expr::int(k as i64), w[k].clone(), s[m - k].clone()])).collect());
            s.push(simplify(&div(sm, Expr::int(m as i64))));
            c.push(simplify(&neg(div(cm, Expr::int(m as i64)))));
        }
        let (sw, cw) = (Series { val: 0, coef: s }, Series { val: 0, coef: c });
        let (s0, k0) = (simplify(&sin(c0.clone())), simplify(&cos(c0)));
        // sen(c₀ + w) = sen c₀ cos w + cos c₀ sen w; cos(c₀ + w) = cos c₀ cos w − sen c₀ sen w.
        let sin_s = cw.scale(&s0).add(&sw.scale(&k0));
        let cos_s = cw.scale(&k0).add(&sw.scale(&simplify(&neg(s0))));
        Some((sin_s, cos_s))
    }

    /// Primitiva sin término constante (para atan, asin…).
    fn integrate(&self, c0: Expr) -> Option<Series> {
        let a = self.clone();
        if a.val < 0 {
            return None;
        }
        let prec = a.prec() + 1;
        let coef = (0..prec).map(|p| if p == 0 { c0.clone() } else { simplify(&div(a.get(p - 1), Expr::int(p))) }).collect();
        Some(Series { val: 0, coef })
    }

    fn derivative(&self) -> Series {
        let a = self.clone();
        let val = a.val - 1;
        let coef = a.coef.iter().enumerate().map(|(i, c)| simplify(&mul(vec![Expr::int(a.val + i as i64), c.clone()]))).collect();
        Series { val, coef }.normalize()
    }
}

fn sub_num(a: Expr, k: i64) -> Expr {
    add(vec![a, Expr::int(-k)])
}

fn sub_expr(a: Expr, b: Expr) -> Expr {
    add(vec![a, neg(b)])
}

/// La serie de `e` en t = 0, con `prec` como precisión absoluta.
fn series(e: &Expr, t: &Expr, prec: i64, depth: u32) -> Option<Series> {
    if depth > 40 {
        return None;
    }
    if e.free_of(t) {
        if e.contains_und() || e.is_sym("inf") || e.is_sym("minf") {
            return None;
        }
        return Some(Series::constant(e.clone(), prec));
    }
    if e == t {
        return Some(Series::var(prec));
    }
    match e {
        Expr::Add(ts) => {
            let mut acc: Option<Series> = None;
            for u in ts {
                let s = series(u, t, prec, depth + 1)?;
                acc = Some(match acc {
                    None => s,
                    Some(a) => a.add(&s),
                });
            }
            acc
        }
        Expr::Mul(fs) => {
            // Los factores con valuación negativa (1/t) quitan precisión a los demás: se piden
            // con más términos.
            let parts: Vec<Series> = fs.iter().map(|f| series(f, t, prec, depth + 1)).collect::<Option<_>>()?;
            let lost: i64 = parts.iter().map(|s| s.clone().normalize().val.min(0)).sum();
            let parts = if lost < 0 { fs.iter().map(|f| series(f, t, prec - lost, depth + 1)).collect::<Option<Vec<_>>>()? } else { parts };
            let mut acc = parts[0].clone();
            for s in &parts[1..] {
                acc = acc.mul(s);
            }
            Some(acc)
        }
        Expr::Pow(b, n) => {
            if n.free_of(t) {
                if let Some(Num::Rat(r)) = n.as_num() {
                    let (p, q) = (r.numer().to_i64()?, r.denom().to_i64()?);
                    if q == 1 {
                        // Las potencias negativas dividen: hace falta más precisión en la base.
                        let s = series(b, t, prec, depth + 1)?;
                        let v = s.clone().normalize().val;
                        let s = if p < 0 && v > 0 { series(b, t, prec + 2 * v * (-p), depth + 1)? } else { s };
                        return s.powi(p);
                    }
                    let s = series(b, t, prec, depth + 1)?;
                    return s.pow_rat(p, q);
                }
                if b.free_of(t) {
                    return None;
                }
            }
            // b^n = e^(n·log b) (también e^(…) cuando b = e).
            if b.is_sym("e") {
                return series(n, t, prec, depth + 1)?.exp();
            }
            if b.free_of(t) {
                return series(n, t, prec, depth + 1)?.scale(&simplify(&ln((**b).clone()))).exp();
            }
            let lb = series(b, t, prec + 2, depth + 1)?.log()?;
            let sn = series(n, t, prec + 2, depth + 1)?;
            sn.mul(&lb).exp()
        }
        Expr::Fun(name, a) if a.len() == 1 => {
            let s = series(&a[0], t, prec, depth + 1)?;
            match name.as_str() {
                "log" => s.log(),
                "sin" => Some(s.sin_cos()?.0),
                "cos" => Some(s.sin_cos()?.1),
                "tan" => {
                    let (sn, cs) = s.sin_cos()?;
                    Some(sn.mul(&cs.inv()?))
                }
                "sinh" | "cosh" | "tanh" => {
                    let ep = s.exp()?;
                    let em = s.scale(&Expr::int(-1)).exp()?;
                    let half = Expr::frac(1, 2);
                    let sh = ep.add(&em.scale(&Expr::int(-1))).scale(&half);
                    let ch = ep.add(&em).scale(&half);
                    match name.as_str() {
                        "sinh" => Some(sh),
                        "cosh" => Some(ch),
                        _ => Some(sh.mul(&ch.inv()?)),
                    }
                }
                "atan" => {
                    // atan(s)' = s' / (1 + s²).
                    let (c0, _) = s.split_constant()?;
                    let one = Series::constant(Expr::int(1), s.prec());
                    let d = s.derivative().mul(&one.add(&s.mul(&s)).inv()?);
                    d.integrate(simplify(&func("atan", vec![c0])))
                }
                "asin" => {
                    let (c0, _) = s.split_constant()?;
                    let one = Series::constant(Expr::int(1), s.prec());
                    let d = s.derivative().mul(&one.add(&s.mul(&s).scale(&Expr::int(-1))).pow_rat(-1, 2)?);
                    d.integrate(simplify(&func("asin", vec![c0])))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// ¿Hay una potencia con la variable en la base y en el exponente, como (1 + 1/n)ⁿ?
pub fn has_variable_power(e: &Expr, x: &Expr) -> bool {
    matches!(e, Expr::Pow(b, n) if !b.free_of(x) && !n.free_of(x) && !b.is_sym("e")) || e.operands().into_iter().any(|o| has_variable_power(o, x))
}

/// Límite de `f` cuando `x` tiende a `a` (`side`: +1 por la derecha, −1 por la izquierda,
/// 0 por los dos lados) con series. `None` si no se sabe desarrollar.
pub fn limit(f: &Expr, x: &str, a: &Expr, side: i32) -> Option<Expr> {
    let xe = Expr::sym(x);
    let t = Expr::sym("§t");
    // x = 1/t en +∞, x = −1/t en −∞ (con t → 0⁺), x = a + t si no.
    let (g, sides): (Expr, Vec<i32>) = if a.is_sym("inf") {
        (subst(f, &xe, &div(Expr::int(1), t.clone())), vec![1])
    } else if a.is_sym("minf") {
        (subst(f, &xe, &neg(div(Expr::int(1), t.clone()))), vec![1])
    } else {
        let s = match side {
            1 => vec![1],
            -1 => vec![-1],
            _ => vec![1, -1],
        };
        (subst(f, &xe, &add(vec![a.clone(), t.clone()])), s)
    };
    for prec in [6, 10, 16] {
        let Some(s) = series(&g, &t, prec, 0) else { continue };
        let s = s.normalize();
        if s.coef.is_empty() {
            continue;
        }
        if s.val > 0 {
            return Some(Expr::int(0));
        }
        if s.val == 0 {
            return Some(simplify(&s.coef[0]));
        }
        // Va a infinito: con el signo del primer coeficiente (y de t^val en cada lado).
        let c = numeric::approx(&s.coef[0])?;
        let signs: Vec<f64> = sides.iter().map(|&sd| c.signum() * if s.val % 2 != 0 && sd < 0 { -1.0 } else { 1.0 }).collect();
        if signs.iter().any(|v| *v != signs[0]) {
            return Some(Expr::und());
        }
        return Some(if signs[0] > 0.0 { Expr::inf() } else { Expr::minf() });
    }
    None
}

/// Desarrollo de Taylor de orden `n` en `a` con series (para cuando derivar no sirve).
pub fn taylor(f: &Expr, x: &str, a: &Expr, n: usize) -> Option<Expr> {
    let xe = Expr::sym(x);
    let t = Expr::sym("§t");
    let g = subst(f, &xe, &add(vec![a.clone(), t.clone()]));
    let s = series(&g, &t, n as i64 + 1, 0)?.normalize();
    if s.val < 0 || s.prec() <= n as i64 {
        return None;
    }
    let shift = if a.is_zero() { xe.clone() } else { add(vec![xe.clone(), neg(a.clone())]) };
    let terms = (0..=n as i64).map(|k| mul(vec![s.get(k), pow(shift.clone(), Expr::int(k))])).collect();
    Some(add(terms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;

    fn ev(s: &str) -> Expr {
        simplify(&parse_expr(s).unwrap())
    }

    #[test]
    fn limites_con_series() {
        assert_eq!(limit(&ev("n*(e - (1 + 1/n)^n)"), "n", &Expr::inf(), 0), Some(ev("e/2")));
        assert_eq!(limit(&ev("n^2*((1 + 1/n)^n - e + e/(2*n))"), "n", &Expr::inf(), 0), Some(ev("11*e/24")));
        assert_eq!(limit(&ev("(1 + 3/n)^n"), "n", &Expr::inf(), 0), Some(ev("e^3")));
        assert_eq!(limit(&ev("(tan(x) - sin(x))/x^3"), "x", &Expr::int(0), 0), Some(ev("1/2")));
        assert_eq!(limit(&ev("1/x"), "x", &Expr::int(0), 0), Some(Expr::und()));
        assert_eq!(limit(&ev("1/x^2"), "x", &Expr::int(0), 0), Some(Expr::inf()));
        assert_eq!(limit(&ev("(1 + x)^(1/x)"), "x", &Expr::int(0), 1), Some(ev("e")));
        // log x no tiene serie en 0: se deja para los otros métodos.
        assert_eq!(limit(&ev("x*log(x)"), "x", &Expr::int(0), 1), None);
    }

    #[test]
    fn taylor_con_series() {
        let s = taylor(&ev("(1 + x)^(1/x)"), "x", &Expr::int(0), 2).unwrap();
        assert_eq!(s, ev("e - e*x/2 + 11*e*x^2/24"));
        let s = taylor(&ev("atan(x)"), "x", &Expr::int(0), 5).unwrap();
        assert_eq!(s, ev("x - x^3/3 + x^5/5"));
    }
}
