//! Decimales con tantas cifras como se quiera (`bfloat` y `fpprec` de Maxima).
//!
//! Se calcula en coma fija con enteros grandes: un valor v se guarda como v·10^P, con P las
//! cifras pedidas más unas de guarda. π por la fórmula de Machin, e^x por su serie con
//! reducción del argumento, ln x por Newton sobre e^x, seno y coseno por sus series, y
//! arcotangente reduciendo el argumento antes de la serie.

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::expr::Expr;
use crate::num::Num;

struct Ctx {
    /// Escala: 10^p
    s: BigInt,
    p: u32,
}

impl Ctx {
    fn new(p: u32) -> Ctx {
        Ctx { s: num_traits::pow(BigInt::from(10), p as usize), p }
    }

    fn one(&self) -> BigInt {
        self.s.clone()
    }

    fn mul(&self, a: &BigInt, b: &BigInt) -> BigInt {
        (a * b) / &self.s
    }

    fn div(&self, a: &BigInt, b: &BigInt) -> Option<BigInt> {
        if b.is_zero() {
            return None;
        }
        Some((a * &self.s) / b)
    }

    fn scaled_rat(&self, r: &num_rational::BigRational) -> BigInt {
        (r.numer() * &self.s) / r.denom()
    }

    fn scaled_f64(&self, f: f64) -> Option<BigInt> {
        let r = num_rational::BigRational::from_float(f)?;
        Some(self.scaled_rat(&r))
    }

    fn to_f64(&self, v: &BigInt) -> f64 {
        crate::num::rat_to_f64(&num_rational::BigRational::new(v.clone(), self.s.clone()))
    }

    fn sqrt(&self, a: &BigInt) -> Option<BigInt> {
        if a.is_negative() {
            return None;
        }
        Some((a * &self.s).sqrt())
    }

    /// arctan(1/n) por su serie (n entero grande: converge deprisa).
    fn atan_inv(&self, n: i64) -> BigInt {
        let n2 = BigInt::from(n * n);
        let mut power = &self.s / n; // 1/n
        let mut sum = power.clone();
        let mut k: i64 = 1;
        loop {
            power = -power / &n2;
            let term = &power / (2 * k + 1);
            if term.is_zero() {
                break;
            }
            sum += term;
            k += 1;
        }
        sum
    }

    fn pi(&self) -> BigInt {
        // π = 16·atan(1/5) − 4·atan(1/239)
        self.atan_inv(5) * 16 - self.atan_inv(239) * 4
    }

    fn exp(&self, x: &BigInt) -> Option<BigInt> {
        if self.to_f64(x) > 1e6 {
            return None;
        }
        // Reduce: x / 2^k pequeño, serie y se eleva al cuadrado k veces.
        let mut k = 0u32;
        let mut r = x.clone();
        let half = &self.s / 2;
        while r.abs() > half {
            r /= 2;
            k += 1;
        }
        let mut term = self.one();
        let mut sum = self.one();
        let mut i = 1i64;
        loop {
            term = self.mul(&term, &r) / i;
            if term.is_zero() {
                break;
            }
            sum += &term;
            i += 1;
        }
        for _ in 0..k {
            sum = self.mul(&sum, &sum);
        }
        Some(sum)
    }

    fn ln(&self, a: &BigInt) -> Option<BigInt> {
        if !a.is_positive() {
            return None;
        }
        // Newton: y ← y + 2(a − e^y)/(a + e^y), desde el valor en f64.
        let mut y = self.scaled_f64(self.to_f64(a).ln())?;
        for _ in 0..(self.p / 8 + 6) {
            let ey = self.exp(&y)?;
            let num = (a - &ey) * 2;
            let den = a + &ey;
            let step = self.div(&num, &den)?;
            if step.abs() < BigInt::from(2) {
                y += step;
                break;
            }
            y += step;
        }
        Some(y)
    }

    /// Seno y coseno a la vez, reduciendo a [−π, π].
    fn sin_cos(&self, x: &BigInt) -> (BigInt, BigInt) {
        let pi = self.pi();
        let two_pi = &pi * 2;
        let mut r = x.mod_floor(&two_pi);
        if r > pi {
            r -= &two_pi;
        }
        let r2 = self.mul(&r, &r);
        // sin
        let mut term = r.clone();
        let mut s = r.clone();
        let mut k = 1i64;
        loop {
            term = -self.mul(&term, &r2) / ((2 * k) * (2 * k + 1));
            if term.is_zero() {
                break;
            }
            s += &term;
            k += 1;
        }
        // cos
        let mut term = self.one();
        let mut c = self.one();
        let mut k = 1i64;
        loop {
            term = -self.mul(&term, &r2) / ((2 * k - 1) * (2 * k));
            if term.is_zero() {
                break;
            }
            c += &term;
            k += 1;
        }
        (s, c)
    }

    fn atan(&self, x: &BigInt) -> Option<BigInt> {
        let one = self.one();
        if x.abs() > one {
            let inv = self.div(&one, x)?;
            let half_pi: BigInt = self.pi() / 2;
            let a = self.atan(&inv)?;
            return Some(if x.is_positive() { half_pi - a } else { -half_pi - a });
        }
        // atan(x) = 2·atan(x / (1 + √(1 + x²))), dos veces: |x| < 0,25
        let mut r = x.clone();
        let mut factor = 1i64;
        for _ in 0..2 {
            let d = &one + self.sqrt(&(&one + self.mul(&r, &r)))?;
            r = self.div(&r, &d)?;
            factor *= 2;
        }
        let r2 = self.mul(&r, &r);
        let mut power = r.clone();
        let mut sum = r.clone();
        let mut k = 1i64;
        loop {
            power = -self.mul(&power, &r2);
            let term = &power / (2 * k + 1);
            if term.is_zero() {
                break;
            }
            sum += term;
            k += 1;
        }
        Some(sum * factor)
    }

    fn pow(&self, b: &BigInt, e: &Expr) -> Option<BigInt> {
        if let Some(n) = e.as_num().and_then(|n| n.as_integer()).and_then(|n| n.to_i64()) {
            let mut result = self.one();
            let mut base = b.clone();
            let mut k = n.unsigned_abs();
            while k > 0 {
                if k & 1 == 1 {
                    result = self.mul(&result, &base);
                }
                base = self.mul(&base, &base);
                k >>= 1;
            }
            return if n < 0 { self.div(&self.one(), &result) } else { Some(result) };
        }
        if *e == Expr::frac(1, 2) {
            return self.sqrt(b);
        }
        let ev = self.eval(e)?;
        let l = self.ln(b)?;
        self.exp(&self.mul(&ev, &l))
    }

    fn eval(&self, e: &Expr) -> Option<BigInt> {
        Some(match e {
            Expr::Num(Num::Rat(r)) => self.scaled_rat(r),
            Expr::Num(Num::Float(f)) => self.scaled_f64(*f)?,
            Expr::Sym(s) => match s.as_str() {
                "pi" => self.pi(),
                "e" => self.exp(&self.one())?,
                _ => return None,
            },
            Expr::Add(v) => {
                let mut s = BigInt::zero();
                for t in v {
                    s += self.eval(t)?;
                }
                s
            }
            Expr::Mul(v) => {
                let mut p = self.one();
                for t in v {
                    p = self.mul(&p, &self.eval(t)?);
                }
                p
            }
            Expr::Pow(b, n) => {
                if b.is_sym("e") {
                    return self.exp(&self.eval(n)?);
                }
                self.pow(&self.eval(b)?, n)?
            }
            Expr::Fun(f, a) if a.len() == 1 => {
                let x = self.eval(&a[0])?;
                match f.as_str() {
                    "sqrt" => self.sqrt(&x)?,
                    "exp" => self.exp(&x)?,
                    "log" => self.ln(&x)?,
                    "sin" => self.sin_cos(&x).0,
                    "cos" => self.sin_cos(&x).1,
                    "tan" => {
                        let (s, c) = self.sin_cos(&x);
                        self.div(&s, &c)?
                    }
                    "atan" => self.atan(&x)?,
                    "asin" => {
                        let c = self.sqrt(&(self.one() - self.mul(&x, &x)))?;
                        if c.is_zero() {
                            if x.is_positive() {
                                self.pi() / 2
                            } else {
                                -self.pi() / 2
                            }
                        } else {
                            self.atan(&self.div(&x, &c)?)?
                        }
                    }
                    "acos" => {
                        let c = self.sqrt(&(self.one() - self.mul(&x, &x)))?;
                        let asin = if c.is_zero() { if x.is_positive() { self.pi() / 2 } else { -self.pi() / 2 } } else { self.atan(&self.div(&x, &c)?)? };
                        self.pi() / 2 - asin
                    }
                    "sinh" | "cosh" | "tanh" => {
                        let ep = self.exp(&x)?;
                        let em = self.div(&self.one(), &ep)?;
                        match f.as_str() {
                            "sinh" => (&ep - &em) / 2,
                            "cosh" => (&ep + &em) / 2,
                            _ => self.div(&(&ep - &em), &(&ep + &em))?,
                        }
                    }
                    "abs" => x.abs(),
                    "factorial" => {
                        let n = (&x / &self.s).to_u32()?;
                        if (&x % &self.s).is_zero() && n <= 5000 {
                            let mut p = BigInt::one();
                            for i in 2..=n {
                                p *= i;
                            }
                            &p * &self.s
                        } else {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
            _ => return None,
        })
    }
}

/// Valor de la expresión con `digits` cifras significativas, como texto (estilo Maxima,
/// con «b» para la potencia de 10 si hace falta: 1.234b-20).
pub fn bfloat(e: &Expr, digits: u32) -> Option<String> {
    let digits = digits.clamp(1, 100_000);
    let ctx = Ctx::new(digits + 20);
    let v = ctx.eval(e)?;
    Some(format(&v, ctx.p, digits))
}

/// Escribe v·10^−p con `digits` cifras significativas.
fn format(v: &BigInt, p: u32, digits: u32) -> String {
    if v.is_zero() {
        return "0.0b0".into();
    }
    let neg = v.is_negative();
    let s = v.abs().to_string();
    // Posición de la coma: el número es s · 10^−p
    let exp10 = s.len() as i64 - p as i64 - 1; // exponente del primer dígito
    let mut ds: Vec<u8> = s.bytes().map(|b| b - b'0').collect();
    // Redondeo a `digits` cifras
    if ds.len() > digits as usize {
        let round_up = ds[digits as usize] >= 5;
        ds.truncate(digits as usize);
        if round_up {
            let mut i = ds.len();
            loop {
                if i == 0 {
                    ds.insert(0, 1);
                    break;
                }
                i -= 1;
                if ds[i] == 9 {
                    ds[i] = 0;
                } else {
                    ds[i] += 1;
                    break;
                }
            }
        }
    }
    let carry = ds.len() > digits as usize;
    if carry {
        ds.truncate(digits as usize);
    }
    let exp10 = exp10 + carry as i64;
    while ds.len() > 1 && ds.last() == Some(&0) {
        ds.pop();
    }
    let digits_str: String = ds.iter().map(|d| (b'0' + d) as char).collect();
    let sign = if neg { "-" } else { "" };
    if (-5..=20).contains(&exp10) {
        let mut out = String::new();
        if exp10 < 0 {
            out.push_str("0.");
            out.push_str(&"0".repeat((-exp10 - 1) as usize));
            out.push_str(&digits_str);
        } else {
            let int_len = exp10 as usize + 1;
            if digits_str.len() <= int_len {
                out.push_str(&digits_str);
                out.push_str(&"0".repeat(int_len - digits_str.len()));
                out.push_str(".0");
            } else {
                out.push_str(&digits_str[..int_len]);
                out.push('.');
                out.push_str(&digits_str[int_len..]);
            }
        }
        format!("{sign}{out}b0")
    } else {
        let mantissa = if digits_str.len() > 1 { format!("{}.{}", &digits_str[..1], &digits_str[1..]) } else { format!("{digits_str}.0") };
        format!("{sign}{mantissa}b{exp10}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;
    use crate::simplify::simplify;

    fn bf(s: &str, d: u32) -> String {
        bfloat(&simplify(&parse_expr(s).unwrap()), d).unwrap()
    }

    #[test]
    fn muchas_cifras() {
        assert_eq!(bf("pi", 50), "3.1415926535897932384626433832795028841971693993751b0");
        assert_eq!(bf("sqrt(2)", 30), "1.41421356237309504880168872421b0");
        assert_eq!(bf("e", 40), "2.718281828459045235360287471352662497757b0");
        assert_eq!(bf("log(2)", 30), "0.693147180559945309417232121458b0");
        assert_eq!(bf("sin(1)", 25), "0.8414709848078965066525023b0");
        assert_eq!(bf("cos(1)", 25), "0.5403023058681397174009366b0");
        assert_eq!(bf("atan(1)*4", 30), "3.14159265358979323846264338328b0");
        assert_eq!(bf("1/3", 10), "0.3333333333b0");
        assert_eq!(bf("2^100", 5), "1.2677b30");
        assert_eq!(bf("1/7000000", 4), "1.429b-7");
        // 100 cifras de π (la práctica 1)
        let p = bf("pi", 100);
        assert!(p.starts_with("3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706"), "{p}");
    }
}
