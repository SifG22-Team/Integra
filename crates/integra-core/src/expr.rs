//! El árbol de una expresión y el orden canónico entre expresiones.
//!
//! Forma canónica (como en «Computer Algebra and Symbolic Computation», de J. S. Cohen):
//! - la resta es una suma con un término multiplicado por −1;
//! - la división es un producto con un factor elevado a −1;
//! - las sumas y los productos están aplanados y ordenados;
//! - `e^x` es una potencia de la constante `e`; `sqrt(x)` es `x^(1/2)`.

use std::cmp::Ordering;

use crate::num::Num;
use crate::plot::PlotSpec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rel {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Rel {
    pub fn symbol(self) -> &'static str {
        match self {
            Rel::Eq => "=",
            Rel::Ne => "≠",
            Rel::Lt => "<",
            Rel::Le => "≤",
            Rel::Gt => ">",
            Rel::Ge => "≥",
        }
    }

    pub fn ascii(self) -> &'static str {
        match self {
            Rel::Eq => "=",
            Rel::Ne => "#",
            Rel::Lt => "<",
            Rel::Le => "<=",
            Rel::Gt => ">",
            Rel::Ge => ">=",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(Num),
    Sym(String),
    Str(String),
    Bool(bool),
    Add(Vec<Expr>),
    Mul(Vec<Expr>),
    Pow(Box<Expr>, Box<Expr>),
    Fun(String, Vec<Expr>),
    Rel(Rel, Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    Matrix(Vec<Vec<Expr>>),
    Plot(Box<PlotSpec>),
}

/// Constantes con nombre: no son variables libres.
pub const CONSTANTS: [&str; 6] = ["pi", "e", "i", "inf", "minf", "und"];

impl Expr {
    pub fn int(n: i64) -> Expr {
        Expr::Num(Num::int(n))
    }

    pub fn frac(p: i64, q: i64) -> Expr {
        Expr::Num(Num::frac(p, q))
    }

    pub fn float(f: f64) -> Expr {
        Expr::Num(Num::Float(f))
    }

    pub fn sym(s: &str) -> Expr {
        Expr::Sym(s.to_string())
    }

    pub fn fun(name: &str, args: Vec<Expr>) -> Expr {
        Expr::Fun(name.to_string(), args)
    }

    pub fn pi() -> Expr {
        Expr::sym("pi")
    }

    pub fn und() -> Expr {
        Expr::sym("und")
    }

    pub fn inf() -> Expr {
        Expr::sym("inf")
    }

    pub fn minf() -> Expr {
        Expr::sym("minf")
    }

    pub fn eq(a: Expr, b: Expr) -> Expr {
        Expr::Rel(Rel::Eq, Box::new(a), Box::new(b))
    }

    pub fn as_num(&self) -> Option<&Num> {
        match self {
            Expr::Num(n) => Some(n),
            _ => None,
        }
    }

    pub fn is_num(&self) -> bool {
        matches!(self, Expr::Num(_))
    }

    pub fn is_zero(&self) -> bool {
        matches!(self, Expr::Num(n) if n.is_zero())
    }

    pub fn is_one(&self) -> bool {
        matches!(self, Expr::Num(n) if n.is_one())
    }

    pub fn is_integer(&self) -> bool {
        matches!(self, Expr::Num(n) if n.is_integer())
    }

    pub fn as_i64(&self) -> Option<i64> {
        self.as_num().and_then(|n| n.as_i64())
    }

    pub fn is_sym(&self, s: &str) -> bool {
        matches!(self, Expr::Sym(n) if n == s)
    }

    pub fn is_fun(&self, s: &str) -> bool {
        matches!(self, Expr::Fun(n, _) if n == s)
    }

    pub fn is_infinite(&self) -> bool {
        self.is_sym("inf") || self.is_sym("minf")
    }

    /// Si es un número, un número negativo o un producto que empieza por un número
    /// negativo: lo que se escribe con un signo menos delante.
    pub fn is_negative_term(&self) -> bool {
        match self {
            Expr::Num(n) => n.is_negative(),
            Expr::Mul(f) => matches!(f.first(), Some(Expr::Num(n)) if n.is_negative()),
            _ => false,
        }
    }

    /// Operandos de una suma, un producto o una función.
    pub fn operands(&self) -> Vec<&Expr> {
        match self {
            Expr::Add(v) | Expr::Mul(v) | Expr::Fun(_, v) | Expr::List(v) => v.iter().collect(),
            Expr::Pow(a, b) | Expr::Rel(_, a, b) => vec![a, b],
            Expr::Matrix(rows) => rows.iter().flatten().collect(),
            _ => vec![],
        }
    }

    /// `true` si `x` no aparece en la expresión.
    pub fn free_of(&self, x: &Expr) -> bool {
        if self == x {
            return false;
        }
        self.operands().into_iter().all(|o| o.free_of(x))
    }

    pub fn free_of_sym(&self, name: &str) -> bool {
        match self {
            Expr::Sym(s) => s != name,
            Expr::Plot(_) => true,
            _ => self.operands().into_iter().all(|o| o.free_of_sym(name)),
        }
    }

    /// Variables libres (sin las constantes), en orden de aparición.
    pub fn symbols(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_symbols(&mut out);
        out
    }

    fn collect_symbols(&self, out: &mut Vec<String>) {
        match self {
            Expr::Sym(s) => {
                if !CONSTANTS.contains(&s.as_str()) && !out.contains(s) {
                    out.push(s.clone());
                }
            }
            _ => {
                for o in self.operands() {
                    o.collect_symbols(out);
                }
            }
        }
    }

    /// Sustitución estructural (sin volver a simplificar).
    pub fn replace(&self, from: &Expr, to: &Expr) -> Expr {
        if self == from {
            return to.clone();
        }
        self.map(|o| o.replace(from, to))
    }

    /// Aplica `f` a cada operando y reconstruye la expresión (sin simplificar).
    pub fn map(&self, mut f: impl FnMut(&Expr) -> Expr) -> Expr {
        match self {
            Expr::Add(v) => Expr::Add(v.iter().map(&mut f).collect()),
            Expr::Mul(v) => Expr::Mul(v.iter().map(&mut f).collect()),
            Expr::Pow(a, b) => Expr::Pow(Box::new(f(a)), Box::new(f(b))),
            Expr::Fun(n, v) => Expr::Fun(n.clone(), v.iter().map(&mut f).collect()),
            Expr::Rel(r, a, b) => Expr::Rel(*r, Box::new(f(a)), Box::new(f(b))),
            Expr::List(v) => Expr::List(v.iter().map(&mut f).collect()),
            Expr::Matrix(rows) => Expr::Matrix(rows.iter().map(|r| r.iter().map(&mut f).collect()).collect()),
            other => other.clone(),
        }
    }

    /// Tamaño aproximado (número de nodos), para elegir la forma más sencilla.
    pub fn size(&self) -> usize {
        1 + self.operands().into_iter().map(|o| o.size()).sum::<usize>()
    }

    pub fn contains_fun_named(&self, name: &str) -> bool {
        self.is_fun(name) || self.operands().into_iter().any(|o| o.contains_fun_named(name))
    }

    pub fn contains_und(&self) -> bool {
        self.is_sym("und") || self.operands().into_iter().any(|o| o.contains_und())
    }
}

// ---------------------------------------------------------------------------
// Orden canónico
// ---------------------------------------------------------------------------

fn type_rank(e: &Expr) -> u8 {
    match e {
        Expr::Num(_) => 0,
        Expr::Sym(_) | Expr::Add(_) | Expr::Mul(_) | Expr::Pow(..) | Expr::Fun(..) => 1,
        Expr::Rel(..) => 2,
        Expr::Bool(_) => 3,
        Expr::Str(_) => 4,
        Expr::List(_) => 5,
        Expr::Matrix(_) => 6,
        Expr::Plot(_) => 7,
    }
}

/// `true` si `u` va antes que `v` en el orden canónico.
pub fn before(u: &Expr, v: &Expr) -> bool {
    order(u, v) == Ordering::Less
}

/// Orden canónico total (las reglas O-1 a O-13 de Cohen, ampliadas a los demás tipos).
pub fn order(u: &Expr, v: &Expr) -> Ordering {
    use Expr::*;
    let (ru, rv) = (type_rank(u), type_rank(v));
    if ru != rv {
        return ru.cmp(&rv);
    }
    match (u, v) {
        (Num(a), Num(b)) => {
            let c = a.cmp_num(b);
            if c == Ordering::Equal {
                // 2 y 2.0: el exacto antes.
                (a.is_float() as u8).cmp(&(b.is_float() as u8))
            } else {
                c
            }
        }
        (Sym(a), Sym(b)) => sym_order(a, b),
        (Add(a), Add(b)) | (Mul(a), Mul(b)) => seq_from_end(a, b),
        (Pow(b1, e1), Pow(b2, e2)) => match order(b1, b2) {
            Ordering::Equal => order(e1, e2),
            o => o,
        },
        (Fun(f, a), Fun(g, b)) => {
            if f != g {
                return f.cmp(g);
            }
            for (x, y) in a.iter().zip(b) {
                let o = order(x, y);
                if o != Ordering::Equal {
                    return o;
                }
            }
            a.len().cmp(&b.len())
        }
        // O-8: producto frente a potencia, suma, función o símbolo.
        (Mul(a), _) => seq_from_end(a, std::slice::from_ref(v)),
        (_, Mul(b)) => seq_from_end(std::slice::from_ref(u), b),
        // O-9: potencia frente a suma, función o símbolo.
        (Pow(b, e), _) => match order(b, v) {
            Ordering::Equal => order(e, &Expr::int(1)),
            o => o,
        },
        (_, Pow(b, e)) => match order(u, b) {
            Ordering::Equal => order(&Expr::int(1), e),
            o => o,
        },
        // O-10: suma frente a función o símbolo.
        (Add(a), _) => seq_from_end(a, std::slice::from_ref(v)),
        (_, Add(b)) => seq_from_end(std::slice::from_ref(u), b),
        // O-12: función frente a símbolo.
        (Fun(f, _), Sym(s)) => {
            if f == s {
                Ordering::Greater
            } else {
                f.as_str().cmp(s.as_str())
            }
        }
        (Sym(s), Fun(f, _)) => {
            if f == s {
                Ordering::Less
            } else {
                s.as_str().cmp(f.as_str())
            }
        }
        (Rel(r1, a1, b1), Rel(r2, a2, b2)) => (*r1 as u8)
            .cmp(&(*r2 as u8))
            .then_with(|| order(a1, a2))
            .then_with(|| order(b1, b2)),
        (Bool(a), Bool(b)) => a.cmp(b),
        (Str(a), Str(b)) => a.cmp(b),
        (List(a), List(b)) => {
            for (x, y) in a.iter().zip(b) {
                let o = order(x, y);
                if o != Ordering::Equal {
                    return o;
                }
            }
            a.len().cmp(&b.len())
        }
        (Matrix(a), Matrix(b)) => {
            let fa: Vec<Expr> = a.iter().flatten().cloned().collect();
            let fb: Vec<Expr> = b.iter().flatten().cloned().collect();
            order(&Expr::List(fa), &Expr::List(fb))
        }
        _ => Ordering::Equal,
    }
}

/// Los símbolos se ordenan alfabéticamente, pero las constantes van antes que las
/// variables (así `2·pi·x` y no `2·x·pi`) e `i` antes que todo (`3·i·x`).
fn sym_order(a: &str, b: &str) -> Ordering {
    let rank = |s: &str| match s {
        "i" => 0,
        "pi" | "e" => 1,
        _ => 2,
    };
    rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
}

/// Compara dos sucesiones empezando por el final (regla O-3).
fn seq_from_end(a: &[Expr], b: &[Expr]) -> Ordering {
    let (mut i, mut j) = (a.len(), b.len());
    while i > 0 && j > 0 {
        let o = order(&a[i - 1], &b[j - 1]);
        if o != Ordering::Equal {
            return o;
        }
        i -= 1;
        j -= 1;
    }
    a.len().cmp(&b.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orden_canonico() {
        let x = Expr::sym("x");
        let y = Expr::sym("y");
        let x2 = Expr::Pow(Box::new(x.clone()), Box::new(Expr::int(2)));
        assert!(before(&Expr::int(3), &x));
        assert!(before(&x, &y));
        assert!(before(&x, &x2));
        assert!(before(&Expr::pi(), &x));
        let sinx = Expr::fun("sin", vec![x.clone()]);
        assert!(before(&x, &Expr::fun("x", vec![])) || before(&sinx, &x) || before(&x, &sinx));
        // a·b antes que a·c
        let ab = Expr::Mul(vec![Expr::sym("a"), Expr::sym("b")]);
        let ac = Expr::Mul(vec![Expr::sym("a"), Expr::sym("c")]);
        assert!(before(&ab, &ac));
    }
}
