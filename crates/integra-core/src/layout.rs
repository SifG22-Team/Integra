//! Fórmula en dos dimensiones: convierte una expresión en una caja (`MBox`) con
//! fracciones apiladas, exponentes, raíces, matrices, integrales… La interfaz mide y
//! dibuja las cajas; el LaTeX también sale de aquí.
//!
//! Decisiones de presentación (las de un libro de texto):
//! - los polinomios, de mayor a menor grado (`x² + 2x + 1`), pero `1 − x²` y no `−x² + 1`;
//! - las potencias de seno y coseno, `sin²(x)`;
//! - `ln` para el logaritmo neperiano, `arcsin`, `arccos`, `arctan`;
//! - las raíces con su signo y las fracciones apiladas (en los exponentes, en línea).

use std::sync::atomic::{AtomicBool, Ordering};

use crate::expr::{Expr, Rel};
use crate::num::{format_float, Num};
use crate::text::display_name;

/// Escribir `sen`, `tg`, `arcsen`… en vez de `sin`, `tan`, `arcsin`.
pub static SPANISH_TRIG: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Variable (cursiva)
    Var,
    /// Número
    Num,
    /// Operador o signo
    Op,
    /// Nombre de función (redonda)
    Func,
    /// Constante (π, e, i): redonda
    Const,
    /// Texto normal (cadenas, palabras)
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MBox {
    Text(String, Style),
    Row(Vec<MBox>),
    Frac(Box<MBox>, Box<MBox>),
    Sup(Box<MBox>, Box<MBox>),
    Sub(Box<MBox>, Box<MBox>),
    Sqrt(Box<MBox>, Option<Box<MBox>>),
    /// Delimitadores que se estiran: ( ) [ ] { } | ⌊ ⌋ ⌈ ⌉
    Fence(char, Box<MBox>, char),
    /// Tabla (matrices, números combinatorios); cada fila, sus celdas.
    Grid(Vec<Vec<MBox>>),
    /// ∫, Σ o Π con límites opcionales.
    BigOp(char, Option<Box<MBox>>, Option<Box<MBox>>),
    /// Algo con texto debajo (lím con x → 0).
    Under(Box<MBox>, Box<MBox>),
    /// Espacio en «em».
    Space(f32),
}

fn t(s: &str, st: Style) -> MBox {
    MBox::Text(s.to_string(), st)
}

fn op(s: &str) -> MBox {
    t(s, Style::Op)
}

fn row(v: Vec<MBox>) -> MBox {
    if v.len() == 1 {
        return v.into_iter().next().unwrap_or(MBox::Row(vec![]));
    }
    MBox::Row(v)
}

fn paren(b: MBox) -> MBox {
    MBox::Fence('(', Box::new(b), ')')
}

/// Precedencia para decidir paréntesis.
fn prec(e: &Expr) -> u8 {
    match e {
        Expr::Rel(..) => 1,
        Expr::Add(_) => 2,
        Expr::Mul(_) => 3,
        Expr::Num(n) if n.is_negative() => 3,
        Expr::Num(Num::Rat(r)) if !r.is_integer() => 3,
        Expr::Num(Num::Float(f)) if format_float(*f).contains('e') => 3,
        Expr::Pow(_, n) if n.is_negative_term() => 3,
        Expr::Pow(_, n) if matches!(&**n, Expr::Num(Num::Rat(r)) if r.numer() == &1.into() && r.denom() <= &9.into()) => 8,
        Expr::Pow(..) => 5,
        Expr::Fun(n, _) if n == "factored" || n == "factored_frac" || n == "series" => 2,
        // dy/dx es una fracción: en un producto va sin paréntesis; elevada, con ellos.
        Expr::Fun(n, a) if n == "diff" && leibniz(a) => 4,
        Expr::Fun(n, _) if n == "integrate" || n == "sum" || n == "product" || n == "diff" || n == "limit" => 2,
        _ => 9,
    }
}

/// ¿Se escribe con la función arriba, dy/dx o d²x(t)/dt²? (Con una expresión, d/dx (…).)
fn leibniz(a: &[Expr]) -> bool {
    a.len() >= 2 && matches!(a[1], Expr::Sym(_)) && match &a[0] {
        Expr::Sym(_) => true,
        Expr::Fun(_, v) => v.len() == 1 && matches!(v[0], Expr::Sym(_)),
        _ => false,
    }
}

#[derive(Clone, Copy, Default)]
struct Ctx {
    /// Dentro de un exponente: fracciones en línea.
    exponent: bool,
}

/// Caja de una expresión.
pub fn layout(e: &Expr) -> MBox {
    lay(e, Ctx::default())
}

fn lay(e: &Expr, cx: Ctx) -> MBox {
    match e {
        Expr::Num(n) => number(n, cx),
        Expr::Sym(s) => symbol(s),
        Expr::Str(s) => t(s, Style::Text),
        Expr::Bool(b) => t(if *b { "verdadero" } else { "falso" }, Style::Text),
        Expr::Add(v) => piecewise(v, cx).unwrap_or_else(|| sum(v, cx, false)),
        Expr::Mul(_) => product(e, cx),
        Expr::Pow(b, n) => power(e, b, n, cx),
        Expr::Fun(name, a) => function(name, a, cx),
        Expr::Rel(r, a, b) => row(vec![lay(a, cx), MBox::Space(0.28), op(r.symbol()), MBox::Space(0.28), lay(b, cx)]),
        Expr::List(v) => {
            let mut items = Vec::new();
            for (i, x) in v.iter().enumerate() {
                if i > 0 {
                    items.push(op(","));
                    items.push(MBox::Space(0.3));
                }
                items.push(lay(x, cx));
            }
            MBox::Fence('[', Box::new(MBox::Row(items)), ']')
        }
        Expr::Matrix(rows) => MBox::Fence('(', Box::new(MBox::Grid(rows.iter().map(|r| r.iter().map(|x| lay(x, cx)).collect()).collect())), ')'),
        Expr::Plot(_) => t("[gráfica]", Style::Text),
    }
}

fn number(n: &Num, cx: Ctx) -> MBox {
    match n {
        Num::Rat(r) if r.is_integer() => t(&r.numer().to_string(), Style::Num),
        Num::Rat(r) => {
            let neg = r.numer() < &0.into();
            let p = t(&r.numer().abs_string(), Style::Num);
            let q = t(&r.denom().to_string(), Style::Num);
            let f = if cx.exponent { row(vec![p, op("/"), q]) } else { MBox::Frac(Box::new(p), Box::new(q)) };
            if neg {
                row(vec![op("−"), f])
            } else {
                f
            }
        }
        Num::Float(x) => {
            let s = format_float(*x);
            match s.split_once('e') {
                Some((m, e)) => {
                    let (m, sign) = match m.strip_prefix('-') {
                        Some(rest) => (rest.to_string(), true),
                        None => (m.to_string(), false),
                    };
                    let mut v = Vec::new();
                    if sign {
                        v.push(op("−"));
                    }
                    v.push(t(&m, Style::Num));
                    v.push(op("·"));
                    v.push(MBox::Sup(Box::new(t("10", Style::Num)), Box::new(t(&e.replace('-', "−"), Style::Num))));
                    row(v)
                }
                None => match s.strip_prefix('-') {
                    Some(rest) => row(vec![op("−"), t(rest, Style::Num)]),
                    None => t(&s, Style::Num),
                },
            }
        }
    }
}

trait AbsString {
    fn abs_string(&self) -> String;
}

impl AbsString for num_bigint::BigInt {
    fn abs_string(&self) -> String {
        let s = self.to_string();
        s.trim_start_matches('-').to_string()
    }
}

fn symbol(s: &str) -> MBox {
    match s {
        "pi" => t("π", Style::Const),
        "e" => t("e", Style::Const),
        "i" => t("i", Style::Const),
        "inf" => t("∞", Style::Const),
        "minf" => row(vec![op("−"), t("∞", Style::Const)]),
        "und" => t("indefinido", Style::Text),
        "all" => t("todas", Style::Text),
        "done" => t("hecho", Style::Text),
        "unknown" => t("desconocido", Style::Text),
        _ => {
            // x_1 → x con subíndice 1; a12 → a con subíndice 12
            if let Some((base, sub)) = s.split_once('_') {
                if !base.is_empty() && !sub.is_empty() && !s.starts_with('%') {
                    return MBox::Sub(Box::new(symbol(base)), Box::new(symbol(sub)));
                }
            }
            let letters: String = s.chars().take_while(|c| !c.is_ascii_digit()).collect();
            let digits: String = s.chars().skip(letters.chars().count()).collect();
            if !letters.is_empty() && !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && !s.starts_with('%') {
                return MBox::Sub(Box::new(symbol(&letters)), Box::new(t(&digits, Style::Num)));
            }
            let name = display_name(s);
            t(&name, Style::Var)
        }
    }
}

/// Grado aproximado de un término (para ordenar los sumandos al mostrarlos).
fn degree(e: &Expr) -> f64 {
    match e {
        Expr::Num(_) => 0.0,
        Expr::Sym(s) => {
            if crate::expr::CONSTANTS.contains(&s.as_str()) {
                0.0
            } else {
                1.0
            }
        }
        Expr::Pow(b, n) => match n.as_num() {
            Some(k) => degree(b) * k.to_f64(),
            None => 0.5,
        },
        Expr::Mul(f) => f.iter().map(degree).sum(),
        Expr::Add(v) => v.iter().map(degree).fold(0.0, f64::max),
        Expr::Fun(_, a) if a.iter().any(|x| !x.symbols().is_empty()) => 0.5,
        _ => 0.0,
    }
}

/// Sumandos en el orden en que se muestran.
pub fn display_terms(v: &[Expr], ascending: bool) -> Vec<Expr> {
    let mut terms: Vec<Expr> = v.to_vec();
    let key = |e: &Expr| (degree(e), matches!(e, Expr::Num(_)));
    terms.sort_by(|a, b| {
        let (da, na) = key(a);
        let (db, nb) = key(b);
        let o = if ascending { da.partial_cmp(&db) } else { db.partial_cmp(&da) };
        o.unwrap_or(std::cmp::Ordering::Equal).then(na.cmp(&nb))
    });
    // Números complejos: 3 + 2i, con la parte real delante.
    if terms.iter().all(|x| degree(x) == 0.0) && terms.iter().any(|x| !x.free_of_sym("i")) {
        let (nums, rest): (Vec<Expr>, Vec<Expr>) = terms.into_iter().partition(|x| x.is_num());
        return nums.into_iter().chain(rest).collect();
    }
    if !ascending {
        // «1 − x²» mejor que «−x² + 1»: si lo único positivo son constantes, delante.
        let first_neg = terms.first().is_some_and(|x| x.is_negative_term());
        let positives: Vec<&Expr> = terms.iter().filter(|x| !x.is_negative_term()).collect();
        let first_deg = terms.first().map(degree).unwrap_or(0.0);
        if first_neg && !positives.is_empty() && (positives.iter().all(|x| degree(x) == 0.0) || positives.iter().any(|x| degree(x) == first_deg)) {
            let (pos, neg): (Vec<Expr>, Vec<Expr>) = terms.into_iter().partition(|x| !x.is_negative_term());
            terms = pos.into_iter().chain(neg).collect();
        }
    }
    terms
}

fn sum(v: &[Expr], cx: Ctx, ascending: bool) -> MBox {
    let terms = display_terms(v, ascending);
    let mut out = Vec::new();
    for (i, term) in terms.iter().enumerate() {
        let negative = term.is_negative_term();
        let shown = if negative { negate_display(term) } else { term.clone() };
        let b = lay(&shown, cx);
        let b = if prec(&shown) <= 2 { paren(b) } else { b };
        if i == 0 {
            if negative {
                out.push(op("−"));
            }
        } else {
            out.push(MBox::Space(0.22));
            out.push(op(if negative { "−" } else { "+" }));
            out.push(MBox::Space(0.22));
        }
        out.push(b);
    }
    row(out)
}

/// −(término negativo), sin pasar por la simplificación.
fn negate_display(e: &Expr) -> Expr {
    match e {
        Expr::Num(n) => Expr::Num(n.neg()),
        Expr::Mul(f) => {
            let mut f = f.clone();
            if let Some(Expr::Num(n)) = f.first() {
                let m = n.neg();
                if m.is_one() && !m.is_float() {
                    f.remove(0);
                } else {
                    f[0] = Expr::Num(m);
                }
            }
            if f.len() == 1 {
                f.remove(0)
            } else {
                Expr::Mul(f)
            }
        }
        other => other.clone(),
    }
}

/// Σ pᵢ·charfun2(x, aᵢ, bᵢ) como función a trozos con una llave.
fn piecewise(v: &[Expr], cx: Ctx) -> Option<MBox> {
    let mut rows: Vec<(f64, MBox)> = Vec::new();
    for t in v {
        let Expr::Mul(f) = t else { return None };
        let k = f.iter().position(|x| x.is_fun("charfun2"))?;
        if f.iter().filter(|x| x.is_fun("charfun2")).count() != 1 {
            return None;
        }
        let Expr::Fun(_, a) = &f[k] else { return None };
        let mut rest = f.clone();
        rest.remove(k);
        let body = if rest.len() == 1 { rest.remove(0) } else { Expr::Mul(rest) };
        let (xv, lo, hi) = (&a[0], &a[1], &a[2]);
        let mut cond = vec![t_text("si ")];
        if !lo.is_sym("minf") {
            cond.push(lay(lo, cx));
            cond.push(op(" ≤ "));
        }
        cond.push(lay(xv, cx));
        if !hi.is_sym("inf") {
            cond.push(op(" < "));
            cond.push(lay(hi, cx));
        }
        let key = crate::numeric::approx(lo).unwrap_or(f64::NEG_INFINITY);
        rows.push((key, MBox::Row(vec![lay(&body, cx), MBox::Space(1.0), MBox::Row(cond)])));
    }
    if rows.len() < 2 {
        return None;
    }
    rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    Some(MBox::Fence('{', Box::new(MBox::Grid(rows.into_iter().map(|(_, r)| vec![r]).collect())), ' '))
}

fn t_text(s: &str) -> MBox {
    t(s, Style::Text)
}

fn product(e: &Expr, cx: Ctx) -> MBox {
    let Expr::Mul(f) = e else { return lay(e, cx) };
    let mut numer: Vec<Expr> = Vec::new();
    let mut denom: Vec<Expr> = Vec::new();
    let mut negative = false;
    for x in f {
        match x {
            Expr::Num(Num::Rat(r)) => {
                let p = r.numer().clone();
                if p < 0.into() {
                    negative = !negative;
                }
                let pa = if p < 0.into() { -p } else { p };
                if pa != 1.into() {
                    numer.push(Expr::Num(Num::big(pa)));
                }
                if r.denom() != &1.into() {
                    denom.push(Expr::Num(Num::big(r.denom().clone())));
                }
            }
            Expr::Num(Num::Float(v)) if *v < 0.0 => {
                negative = !negative;
                if *v != -1.0 {
                    numer.push(Expr::float(-v));
                }
            }
            Expr::Pow(b, n) if n.is_negative_term() => {
                let m = match &**n {
                    Expr::Num(k) => Expr::Num(k.neg()),
                    other => negate_display(other),
                };
                if m.is_one() {
                    denom.push((**b).clone());
                } else {
                    denom.push(Expr::Pow(b.clone(), Box::new(m)));
                }
            }
            other => numer.push(other.clone()),
        }
    }
    // Orden de libro: números, letras y sus potencias, después funciones y sumas
    // (x³·cos x y no cos x·x³; x·eˣ y no eˣ·x).
    let rank = |e: &Expr| -> u8 {
        match e {
            Expr::Num(_) => 0,
            Expr::Sym(s) if s == "i" => 2,
            Expr::Sym(s) if s == "pi" => 1,
            Expr::Sym(_) => 1,
            Expr::Pow(b, n) => match (&**b, n.is_num()) {
                (Expr::Sym(s), true) if s != "e" => 1,
                (Expr::Num(_), true) => 0,
                _ => 3,
            },
            Expr::Fun(..) => 3,
            Expr::Add(_) => 4,
            _ => 5,
        }
    };
    numer.sort_by_key(|e| rank(e));
    denom.sort_by_key(|e| rank(e));
    let num_box = factors_row(&numer, cx);
    let body = if denom.is_empty() {
        num_box
    } else {
        let den_box = factors_row(&denom, cx);
        if cx.exponent {
            let d = if denom.len() > 1 || prec(&denom[0]) <= 3 { paren(den_box) } else { den_box };
            let n = if numer.len() > 1 || numer.first().is_some_and(|x| prec(x) <= 3) { paren(num_box) } else { num_box };
            row(vec![n, op("/"), d])
        } else {
            MBox::Frac(Box::new(num_box), Box::new(den_box))
        }
    };
    if negative {
        row(vec![op("−"), body])
    } else {
        body
    }
}

/// Factores yuxtapuestos («2x sin(x)»), con «·» entre dos números.
fn factors_row(f: &[Expr], cx: Ctx) -> MBox {
    if f.is_empty() {
        return t("1", Style::Num);
    }
    let mut out = Vec::new();
    for (i, x) in f.iter().enumerate() {
        let b = lay(x, cx);
        let b = if prec(x) <= 3 && f.len() > 1 { paren(b) } else { b };
        if i > 0 {
            let prev = &f[i - 1];
            let both_numeric = starts_with_digit(x) && (prev.is_num() || matches!(prev, Expr::Pow(..)));
            if both_numeric {
                out.push(op("·"));
            } else if needs_space(prev, x) {
                out.push(MBox::Space(0.17));
            } else {
                out.push(MBox::Space(0.06));
            }
        }
        out.push(b);
    }
    row(out)
}

fn starts_with_digit(e: &Expr) -> bool {
    match e {
        Expr::Num(_) => true,
        Expr::Pow(b, n) if !matches!(&**n, Expr::Num(Num::Rat(r)) if r.numer() == &1.into()) => starts_with_digit(b),
        _ => false,
    }
}

fn needs_space(a: &Expr, b: &Expr) -> bool {
    matches!(a, Expr::Fun(..)) || matches!(b, Expr::Fun(..)) || matches!(a, Expr::Sym(s) if s.chars().count() > 1) || matches!(b, Expr::Sym(s) if s.chars().count() > 1)
}

fn trig_name(name: &str) -> Option<&'static str> {
    let es = SPANISH_TRIG.load(Ordering::Relaxed);
    Some(match name {
        "sin" => {
            if es {
                "sen"
            } else {
                "sin"
            }
        }
        "cos" => "cos",
        "tan" => {
            if es {
                "tg"
            } else {
                "tan"
            }
        }
        "cot" => "cot",
        "sec" => "sec",
        "csc" => "csc",
        "sinh" => {
            if es {
                "senh"
            } else {
                "sinh"
            }
        }
        "cosh" => "cosh",
        "tanh" => "tanh",
        _ => return None,
    })
}

fn func_name(name: &str) -> String {
    if let Some(n) = trig_name(name) {
        return n.to_string();
    }
    let es = SPANISH_TRIG.load(Ordering::Relaxed);
    match name {
        "log" => "ln".into(),
        "asin" => (if es { "arcsen" } else { "arcsin" }).into(),
        "acos" => "arccos".into(),
        "atan" => (if es { "arctg" } else { "arctan" }).into(),
        "asinh" => "arsinh".into(),
        "acosh" => "arcosh".into(),
        "atanh" => "artanh".into(),
        "gamma" => "Γ".into(),
        other => display_name(other),
    }
}

fn power(e: &Expr, b: &Expr, n: &Expr, cx: Ctx) -> MBox {
    if n.is_negative_term() {
        return product(&Expr::Mul(vec![e.clone()]), cx);
    }
    if let Expr::Num(Num::Rat(r)) = n {
        if r.numer() == &1.into() {
            if r.denom() == &2.into() {
                return MBox::Sqrt(Box::new(lay(b, Ctx::default())), None);
            }
            if r.denom() <= &9.into() {
                return MBox::Sqrt(Box::new(lay(b, Ctx::default())), Some(Box::new(t(&r.denom().to_string(), Style::Num))));
            }
        }
    }
    let exp_box = lay(n, Ctx { exponent: true });
    // sin²(x)
    if let Expr::Fun(f, a) = b {
        if trig_name(f).is_some() && a.len() == 1 && n.as_i64().is_some_and(|k| k > 0) {
            return row(vec![MBox::Sup(Box::new(t(&func_name(f), Style::Func)), Box::new(exp_box)), paren(lay(&a[0], cx))]);
        }
    }
    let base_box = lay(b, cx);
    let base_box = if prec(b) <= 5 { paren(base_box) } else { base_box };
    MBox::Sup(Box::new(base_box), Box::new(exp_box))
}

fn args_row(a: &[Expr], cx: Ctx) -> MBox {
    let mut items = Vec::new();
    for (i, x) in a.iter().enumerate() {
        if i > 0 {
            items.push(op(","));
            items.push(MBox::Space(0.25));
        }
        items.push(lay(x, cx));
    }
    MBox::Row(items)
}

fn function(name: &str, a: &[Expr], cx: Ctx) -> MBox {
    match (name, a.len()) {
        ("abs", 1) => MBox::Fence('|', Box::new(lay(&a[0], cx)), '|'),
        // Las fórmulas de los textos y las definiciones no se simplifican: √x y (a, b) como se
        // escriben, no «sqrt(x)» ni «progn(a, b)».
        ("sqrt", 1) => MBox::Sqrt(Box::new(lay(&a[0], Ctx::default())), None),
        ("progn", n) if n > 0 => {
            let mut items = Vec::new();
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    items.push(op(","));
                    items.push(MBox::Space(0.3));
                }
                items.push(lay(x, cx));
            }
            MBox::Fence('(', Box::new(MBox::Row(items)), ')')
        }
        ("floor", 1) => MBox::Fence('⌊', Box::new(lay(&a[0], cx)), '⌋'),
        ("ceil", 1) => MBox::Fence('⌈', Box::new(lay(&a[0], cx)), '⌉'),
        ("factorial", 1) => {
            let b = lay(&a[0], cx);
            let b = if prec(&a[0]) < 9 || a[0].is_num() && a[0].is_negative_term() { paren(b) } else { b };
            row(vec![b, op("!")])
        }
        ("binomial", 2) => MBox::Fence('(', Box::new(MBox::Grid(vec![vec![lay(&a[0], cx)], vec![lay(&a[1], cx)]])), ')'),
        ("integrate", 2) | ("integrate", 4) => {
            let (lo, hi) = if a.len() == 4 { (Some(Box::new(lay(&a[2], cx))), Some(Box::new(lay(&a[3], cx)))) } else { (None, None) };
            let body = lay(&a[0], cx);
            let body = if prec(&a[0]) <= 2 { paren(body) } else { body };
            row(vec![MBox::BigOp('∫', lo, hi), MBox::Space(0.1), body, MBox::Space(0.17), t("d", Style::Func), lay(&a[1], cx)])
        }
        ("sum", 4) | ("product", 4) => {
            let sym = if name == "sum" { 'Σ' } else { 'Π' };
            let lo = row(vec![lay(&a[1], cx), op("="), lay(&a[2], cx)]);
            let body = lay(&a[0], cx);
            let body = if prec(&a[0]) <= 2 { paren(body) } else { body };
            row(vec![MBox::BigOp(sym, Some(Box::new(lo)), Some(Box::new(lay(&a[3], cx)))), MBox::Space(0.1), body])
        }
        ("diff", 2 | 3) => {
            let k = a.get(2).map_or(Some(1), |k| k.as_i64()).unwrap_or(1);
            let (d_top, d_bot) = if k == 1 {
                (t("d", Style::Func), row(vec![t("d", Style::Func), lay(&a[1], cx)]))
            } else {
                let kb = || t(&k.to_string(), Style::Num);
                (MBox::Sup(Box::new(t("d", Style::Func)), Box::new(kb())), row(vec![t("d", Style::Func), MBox::Sup(Box::new(lay(&a[1], cx)), Box::new(kb()))]))
            };
            let body = lay(&a[0], cx);
            if leibniz(a) {
                return MBox::Frac(Box::new(row(vec![d_top, body])), Box::new(d_bot));
            }
            let body = if prec(&a[0]) <= 3 { paren(body) } else { body };
            row(vec![MBox::Frac(Box::new(d_top), Box::new(d_bot)), MBox::Space(0.1), body])
        }
        ("limit", 3) | ("limit", 4) => {
            let side = match a.get(3) {
                Some(Expr::Sym(s)) if s == "plus" => "⁺",
                Some(Expr::Sym(s)) if s == "minus" => "⁻",
                _ => "",
            };
            let under = row(vec![lay(&a[1], cx), op("→"), lay(&a[2], cx), t(side, Style::Op)]);
            let body = lay(&a[0], cx);
            let body = if prec(&a[0]) <= 2 { paren(body) } else { body };
            row(vec![MBox::Under(Box::new(t("lím", Style::Func)), Box::new(under)), MBox::Space(0.2), body])
        }
        ("factored", _) => {
            let mut v = Vec::new();
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    v.push(op("·"));
                }
                v.push(lay(x, cx));
            }
            row(v)
        }
        ("factored_frac", 2) => MBox::Frac(Box::new(lay(&a[0], cx)), Box::new(lay(&a[1], cx))),
        ("series", _) => {
            let p = &a[0];
            let terms = match p {
                Expr::Add(v) => v.clone(),
                other => vec![other.clone()],
            };
            let s = sum(&terms, cx, true);
            row(vec![s, MBox::Space(0.22), op("+"), MBox::Space(0.22), op("…")])
        }
        ("§print", _) => {
            let mut v = Vec::new();
            for (k, x) in a.iter().enumerate() {
                if k > 0 && crate::text::print_gap(&a[k - 1], x) {
                    v.push(t(" ", Style::Text));
                }
                v.push(match x {
                    Expr::Str(s) => t(s, Style::Text),
                    other => lay(other, cx),
                });
            }
            row(v)
        }
        ("assign", 2) => row(vec![lay(&a[0], cx), op(":"), MBox::Space(0.28), lay(&a[1], cx)]),
        (":=", 2) => row(vec![lay(&a[0], cx), MBox::Space(0.28), op(":="), MBox::Space(0.28), lay(&a[1], cx)]),
        ("lambda", _) if a.len() >= 2 => row(vec![t("λ", Style::Func), lay(&a[0], cx), MBox::Space(0.2), op("→"), MBox::Space(0.2), lay(&a[1], cx)]),
        ("define", 2) => row(vec![lay(&a[0], cx), MBox::Space(0.28), op(":="), MBox::Space(0.28), lay(&a[1], cx)]),
        // Funciones con índice, como en los libros: J₂(x), Li₃(x), Pₙ(x)…
        ("bessel_j" | "bessel_y" | "bessel_i" | "bessel_k" | "polylog" | "expintegral_e", 2) => {
            let letter = match name {
                "bessel_j" => "J",
                "bessel_y" => "Y",
                "bessel_i" => "I",
                "bessel_k" => "K",
                "polylog" => "Li",
                _ => "E",
            };
            row(vec![MBox::Sub(Box::new(t(letter, Style::Func)), Box::new(lay(&a[0], Ctx { exponent: true }))), paren(lay(&a[1], cx))])
        }
        ("jacobi_sn" | "jacobi_cn" | "jacobi_dn", 2) => row(vec![t(&name[7..], Style::Func), paren(args_row(a, cx))]),
        ("elliptic_k", 1) | ("elliptic_e", 1) | ("elliptic_f" | "elliptic_ei", 2) => {
            let letter = match name {
                "elliptic_k" => "K",
                "elliptic_f" => "F",
                _ => "E",
            };
            row(vec![t(letter, Style::Func), paren(args_row(a, cx))])
        }
        ("index", _) if a.len() >= 2 => MBox::Sub(Box::new(lay(&a[0], cx)), Box::new(args_row(&a[1..], cx))),
        ("and", 2) | ("or", 2) => {
            let word = if name == "and" { " y " } else { " o " };
            row(vec![lay(&a[0], cx), t(word, Style::Text), lay(&a[1], cx)])
        }
        ("not", 1) => row(vec![op("¬"), lay(&a[0], cx)]),
        ("if", 2) | ("if", 3) => {
            // if c1 then a elseif c2 then b else d: una llave con un trozo por línea.
            let mut rows = Vec::new();
            let mut cur: &[Expr] = a;
            loop {
                rows.push(vec![MBox::Row(vec![lay(&cur[1], cx), MBox::Space(1.0), t_text("si "), lay(&cur[0], cx)])]);
                match cur.get(2) {
                    Some(Expr::Fun(n, rest)) if n == "if" && rest.len() >= 2 => cur = rest,
                    Some(Expr::Bool(false)) | None => break,
                    Some(other) => {
                        rows.push(vec![MBox::Row(vec![lay(other, cx), MBox::Space(1.0), t_text("en otro caso")])]);
                        break;
                    }
                }
            }
            MBox::Fence('{', Box::new(MBox::Grid(rows)), ' ')
        }
        ("§evnow", 1) => row(vec![op("''"), paren(lay(&a[0], cx))]),
        // Bucles: con sus palabras, como se escriben (antes se veía la forma interna,
        // «loop(§none, §none, …)», en la vista previa).
        ("for_in", 3) => row(vec![t_text("for "), lay(&a[0], cx), t_text(" in "), lay(&a[1], cx), t_text(" do "), lay(&a[2], cx)]),
        ("loop", 6) => {
            let none = |x: &Expr| x.is_sym("§none");
            let mut v = Vec::new();
            if !none(&a[0]) {
                v.extend([t_text("for "), lay(&a[0], cx), op(":"), MBox::Space(0.28), lay(&a[1], cx)]);
                match &a[2] {
                    x if none(x) => {}
                    Expr::Fun(n, s) if n == "§next" && s.len() == 1 => v.extend([t_text(" next "), lay(&s[0], cx)]),
                    st => v.extend([t_text(" step "), lay(st, cx)]),
                }
                if !none(&a[3]) {
                    v.extend([t_text(" thru "), lay(&a[3], cx)]);
                }
            }
            if !none(&a[4]) {
                v.extend([t_text(if v.is_empty() { "while " } else { " while " }), lay(&a[4], cx)]);
            }
            v.extend([t_text(if v.is_empty() { "do " } else { " do " }), lay(&a[5], cx)]);
            row(v)
        }
        ("§bigfloat", 2) => {
            let digits = match &a[0] {
                Expr::Str(s) => s.clone(),
                other => crate::text::linear(other),
            };
            // Muchas cifras: en líneas de 60.
            let chars: Vec<char> = digits.chars().collect();
            if chars.len() <= 70 {
                t(&digits, Style::Num)
            } else {
                MBox::Grid(chars.chunks(60).map(|c| vec![t(&c.iter().collect::<String>(), Style::Num)]).collect())
            }
        }
        _ => {
            let fname = func_name(name);
            row(vec![t(&fname, Style::Func), paren(args_row(a, cx))])
        }
    }
}

/// Para las pruebas y el modo texto: la caja aplanada a una línea (aproximada).
pub fn flatten(b: &MBox) -> String {
    match b {
        MBox::Text(s, _) => s.clone(),
        MBox::Row(v) => v.iter().map(flatten).collect(),
        MBox::Frac(n, d) => format!("({})/({})", flatten(n), flatten(d)),
        MBox::Sup(a, e) => format!("{}^{}", flatten(a), flatten(e)),
        MBox::Sub(a, s) => format!("{}_{}", flatten(a), flatten(s)),
        MBox::Sqrt(x, None) => format!("√({})", flatten(x)),
        MBox::Sqrt(x, Some(k)) => format!("root{}({})", flatten(k), flatten(x)),
        MBox::Fence(o, x, c) => format!("{o}{}{c}", flatten(x)),
        MBox::Grid(rows) => rows.iter().map(|r| r.iter().map(flatten).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("; "),
        MBox::BigOp(c, lo, hi) => format!("{c}[{}..{}]", lo.as_ref().map(|x| flatten(x)).unwrap_or_default(), hi.as_ref().map(|x| flatten(x)).unwrap_or_default()),
        MBox::Under(a, u) => format!("{}_{{{}}}", flatten(a), flatten(u)),
        MBox::Space(w) => {
            if *w >= 0.2 {
                " ".into()
            } else {
                String::new()
            }
        }
    }
}

/// Relación usada en `Rel` (para quien necesite el texto).
pub fn rel_symbol(r: Rel) -> &'static str {
    r.symbol()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;
    use crate::simplify::simplify;

    fn show(s: &str) -> String {
        flatten(&layout(&simplify(&parse_expr(s).unwrap())))
    }

    #[test]
    fn raiz_y_parentesis_sin_simplificar() {
        let raw = |s: &str| flatten(&layout(&parse_expr(s).unwrap()));
        assert!(raw("1/sqrt(1 - b^2)").contains("√("), "{}", raw("1/sqrt(1 - b^2)"));
        assert!(!raw("(phi^n - psi^n)/sqrt(5)").contains("sqrt"), "{}", raw("(phi^n - psi^n)/sqrt(5)"));
        assert_eq!(raw("(2.1, 1.5)"), "(2.1, 1.5)");
    }

    #[test]
    fn como_en_un_libro() {
        assert_eq!(show("1 + 2x + x^2"), "x^2 + 2x + 1");
        assert_eq!(show("1 - x^2"), "1 − x^2");
        assert_eq!(show("x - 1"), "x − 1");
        assert_eq!(show("sin(x)^2"), "sin^2(x)");
        assert_eq!(show("sqrt(2)/2"), "(√(2))/(2)");
        assert_eq!(show("x^(3/2)"), "x^3/2");
        assert_eq!(show("-x/2"), "−(x)/(2)");
        assert_eq!(show("log(x)"), "ln(x)");
        assert_eq!(show("2 pi"), "2π");
        assert_eq!(show("abs(x)"), "|x|");
        assert_eq!(show("x_1 + a2"), "a_2 + x_1");
        assert_eq!(show("alpha + 1"), "α + 1");
        assert_eq!(show("1/(x+1)"), "(1)/(x + 1)");
        assert_eq!(show("3 + 2i"), "3 + 2i");
        assert_eq!(show("2 * 3^(1/3)"), "2root3(3)");
        assert_eq!(show("2 * 3^2"), "18");
    }
}
