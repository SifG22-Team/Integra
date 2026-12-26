//! Texto de una expresión: en una línea (se puede volver a pegar en una celda) y en LaTeX.

use crate::expr::Expr;
use crate::layout::{self, MBox, Style};
use crate::num::{format_float, Num};

const GREEK: [(&str, &str, &str); 35] = [
    ("alpha", "α", "\\alpha"),
    ("beta", "β", "\\beta"),
    ("gamma", "γ", "\\gamma"),
    ("delta", "δ", "\\delta"),
    ("epsilon", "ε", "\\varepsilon"),
    ("zeta", "ζ", "\\zeta"),
    ("eta", "η", "\\eta"),
    ("theta", "θ", "\\theta"),
    ("iota", "ι", "\\iota"),
    ("kappa", "κ", "\\kappa"),
    ("lambda", "λ", "\\lambda"),
    ("mu", "μ", "\\mu"),
    ("nu", "ν", "\\nu"),
    ("xi", "ξ", "\\xi"),
    ("rho", "ρ", "\\rho"),
    ("sigma", "σ", "\\sigma"),
    ("tau", "τ", "\\tau"),
    ("upsilon", "υ", "\\upsilon"),
    ("phi", "φ", "\\varphi"),
    ("chi", "χ", "\\chi"),
    ("psi", "ψ", "\\psi"),
    ("omega", "ω", "\\omega"),
    ("Gamma", "Γ", "\\Gamma"),
    ("Delta", "Δ", "\\Delta"),
    ("Theta", "Θ", "\\Theta"),
    ("Lambda", "Λ", "\\Lambda"),
    ("Xi", "Ξ", "\\Xi"),
    ("Pi", "Π", "\\Pi"),
    ("Sigma", "Σ", "\\Sigma"),
    ("Phi", "Φ", "\\Phi"),
    ("Psi", "Ψ", "\\Psi"),
    ("Omega", "Ω", "\\Omega"),
    ("gamma_euler", "γ", "\\gamma"),
    ("catalan", "G", "G"),
    ("pi", "π", "\\pi"),
];

/// Nombre que se ve: letras griegas con su símbolo.
pub fn display_name(s: &str) -> String {
    GREEK.iter().find(|(n, _, _)| *n == s).map(|(_, g, _)| g.to_string()).unwrap_or_else(|| s.to_string())
}

// ---------------------------------------------------------------------------
// Texto en una línea
// ---------------------------------------------------------------------------

fn prec(e: &Expr) -> u8 {
    match e {
        Expr::Rel(..) => 1,
        Expr::Add(_) => 2,
        Expr::Mul(_) => 3,
        Expr::Num(n) if n.is_negative() => 3,
        Expr::Num(Num::Rat(r)) if !r.is_integer() => 3,
        Expr::Pow(..) => 5,
        _ => 9,
    }
}

fn wrap(e: &Expr, min: u8) -> String {
    let s = linear(e);
    if prec(e) < min {
        format!("({s})")
    } else {
        s
    }
}

/// Texto en una línea que se puede volver a escribir en una celda.
/// Si entre dos cosas escritas con `print` va un espacio. Maxima lo pone siempre; aquí
/// solo si no lo trae ya el texto de al lado («n = », 3) ni sigue un signo de puntuación
/// (3, «, error»): así `print("x vale", 3)` no sale pegado y lo demás no sale con dos.
pub fn print_gap(prev: &Expr, next: &Expr) -> bool {
    let ends_open = matches!(prev, Expr::Str(s) if s.is_empty() || s.ends_with(|c: char| c.is_whitespace() || "([{«¿¡=".contains(c)));
    let starts_closed = matches!(next, Expr::Str(s) if s.is_empty() || s.starts_with(|c: char| c.is_whitespace() || ",.;:)]}»?!%".contains(c)));
    !ends_open && !starts_closed
}

pub fn linear(e: &Expr) -> String {
    match e {
        Expr::Num(Num::Float(f)) => format_float(*f),
        Expr::Num(n) => n.to_string(),
        Expr::Sym(s) => s.clone(),
        Expr::Str(s) => format!("\"{}\"", s.replace('"', "\\\"")),
        Expr::Bool(b) => (if *b { "true" } else { "false" }).into(),
        Expr::Add(v) => {
            let terms = layout::display_terms(v, false);
            let mut s = String::new();
            for (i, t) in terms.iter().enumerate() {
                let neg = t.is_negative_term();
                let shown = if neg { crate::simplify::neg(t.clone()) } else { t.clone() };
                if i == 0 {
                    if neg {
                        s.push('-');
                    }
                } else {
                    s.push_str(if neg { " - " } else { " + " });
                }
                s.push_str(&wrap(&shown, 3));
            }
            s
        }
        Expr::Mul(f) => {
            let mut numer = Vec::new();
            let mut denom = Vec::new();
            let mut sign = "";
            for x in f {
                match x {
                    Expr::Num(Num::Rat(r)) if !r.is_integer() => {
                        let p = r.numer().clone();
                        if p < 0.into() {
                            sign = "-";
                        }
                        let pa = if p < 0.into() { -p } else { p };
                        if pa != 1.into() {
                            numer.push(pa.to_string());
                        }
                        denom.push(r.denom().to_string());
                    }
                    Expr::Num(n) if n.is_minus_one() && !n.is_float() => sign = "-",
                    Expr::Num(n) if n.is_negative() => {
                        sign = "-";
                        numer.push(linear(&Expr::Num(n.neg())));
                    }
                    Expr::Pow(b, n) if n.is_negative_term() => {
                        let m = crate::simplify::neg((**n).clone());
                        let p = crate::simplify::pow((**b).clone(), m);
                        denom.push(wrap(&p, 5));
                    }
                    other => numer.push(wrap(other, 4)),
                }
            }
            let n = if numer.is_empty() { "1".to_string() } else { numer.join("*") };
            if denom.is_empty() {
                format!("{sign}{n}")
            } else if denom.len() == 1 {
                let n = if numer.len() > 1 { format!("({n})") } else { n };
                format!("{sign}{n}/{}", denom[0])
            } else {
                let n = if numer.len() > 1 { format!("({n})") } else { n };
                format!("{sign}{n}/({})", denom.join("*"))
            }
        }
        Expr::Pow(b, n) => {
            if **n == Expr::frac(1, 2) {
                return format!("sqrt({})", linear(b));
            }
            if n.is_negative_term() {
                return linear(&Expr::Mul(vec![e.clone()]));
            }
            format!("{}^{}", wrap(b, 6), wrap(n, 9))
        }
        Expr::Fun(name, a) => {
            // (los argumentos se escriben una sola vez en cada caso: hacerlo aquí para todos
            // doblaba el trabajo en cada nivel, y un «if» dentro de otro se hacía eterno)
            match name.as_str() {
                "factored" => a.iter().map(|x| wrap(x, 4)).collect::<Vec<_>>().join("*"),
                "factored_frac" if a.len() == 2 => format!("({})/({})", linear(&a[0]), linear(&a[1])),
                "series" => format!("{} + ...", linear(&a[0])),
                "§print" => {
                    let mut s = String::new();
                    for (k, x) in a.iter().enumerate() {
                        if k > 0 && print_gap(&a[k - 1], x) {
                            s.push(' ');
                        }
                        match x {
                            Expr::Str(t) => s.push_str(t),
                            other => s.push_str(&linear(other)),
                        }
                    }
                    s
                }
                ":=" if a.len() == 2 => format!("{} := {}", linear(&a[0]), linear(&a[1])),
                "define" if a.len() == 2 => format!("{} := {}", linear(&a[0]), linear(&a[1])),
                "factorial" if a.len() == 1 => format!("{}!", wrap(&a[0], 9)),
                "if" if a.len() == 3 => format!("if {} then {} else {}", linear(&a[0]), linear(&a[1]), linear(&a[2])),
                "if" if a.len() == 2 => format!("if {} then {}", linear(&a[0]), linear(&a[1])),
                "§evnow" if a.len() == 1 => format!("''({})", linear(&a[0])),
                "assign" if a.len() == 2 => format!("{}: {}", linear(&a[0]), linear(&a[1])),
                "for_in" if a.len() == 3 => format!("for {} in {} do {}", linear(&a[0]), linear(&a[1]), linear(&a[2])),
                "loop" if a.len() == 6 => {
                    let none = |x: &Expr| x.is_sym("§none");
                    let mut s = String::new();
                    if !none(&a[0]) {
                        s += &format!("for {}: {}", linear(&a[0]), linear(&a[1]));
                        match &a[2] {
                            x if none(x) => {}
                            Expr::Fun(n, v) if n == "§next" && v.len() == 1 => s += &format!(" next {}", linear(&v[0])),
                            st => s += &format!(" step {}", linear(st)),
                        }
                        if !none(&a[3]) {
                            s += &format!(" thru {}", linear(&a[3]));
                        }
                    }
                    if !none(&a[4]) {
                        s += &format!("{}while {}", if s.is_empty() { "" } else { " " }, linear(&a[4]));
                    }
                    s += &format!("{}do {}", if s.is_empty() { "" } else { " " }, linear(&a[5]));
                    s
                }
                "§bigfloat" if a.len() == 2 => match &a[0] {
                    Expr::Str(s) => s.clone(),
                    other => linear(other),
                },
                "index" if a.len() >= 2 => format!("{}[{}]", linear(&a[0]), a[1..].iter().map(linear).collect::<Vec<_>>().join(", ")),
                _ => format!("{name}({})", a.iter().map(linear).collect::<Vec<_>>().join(", ")),
            }
        }
        Expr::Rel(r, a, b) => format!("{} {} {}", linear(a), r.ascii(), linear(b)),
        Expr::List(v) => format!("[{}]", v.iter().map(linear).collect::<Vec<_>>().join(", ")),
        Expr::Matrix(rows) => format!("matrix({})", rows.iter().map(|r| format!("[{}]", r.iter().map(linear).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join(", ")),
        Expr::Plot(p) => format!("plot({})", p.curves.iter().map(|c| c.label().to_string()).collect::<Vec<_>>().join(", ")),
    }
}

// ---------------------------------------------------------------------------
// LaTeX
// ---------------------------------------------------------------------------

pub fn latex(e: &Expr) -> String {
    box_latex(&layout::layout(e))
}

fn text_latex(s: &str, st: Style) -> String {
    match st {
        Style::Op => match s {
            "−" => "-".into(),
            "·" => "\\cdot ".into(),
            "→" => "\\to ".into(),
            "…" => "\\ldots".into(),
            "≠" => "\\neq ".into(),
            "≤" => "\\le ".into(),
            "≥" => "\\ge ".into(),
            "¬" => "\\neg ".into(),
            "⁺" => "^{+}".into(),
            "⁻" => "^{-}".into(),
            other => other.into(),
        },
        Style::Const => match s {
            "π" => "\\pi ".into(),
            "∞" => "\\infty ".into(),
            "e" => "e".into(),
            other => other.into(),
        },
        Style::Func => match s {
            "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "sinh" | "cosh" | "tanh" | "ln" | "arcsin" | "arccos" | "arctan" | "exp" | "log" | "max" | "min" | "gcd" => format!("\\{s} "),
            "lím" => "\\lim".into(),
            "d" => "\\mathrm{d}".into(),
            "Γ" => "\\Gamma".into(),
            other => format!("\\operatorname{{{other}}}"),
        },
        Style::Text => format!("\\text{{{s}}}"),
        Style::Var => {
            if let Some((_, _, tex)) = GREEK.iter().find(|(_, g, _)| *g == s) {
                return format!("{tex} ");
            }
            if s.chars().count() > 1 {
                format!("\\mathit{{{s}}}")
            } else {
                s.into()
            }
        }
        Style::Num => s.into(),
    }
}

fn fence_tex(c: char, open: bool) -> &'static str {
    match (c, open) {
        ('(', _) => "(",
        (')', _) => ")",
        ('[', _) => "[",
        (']', _) => "]",
        ('{', _) => "\\{",
        ('}', _) => "\\}",
        ('|', _) => "|",
        ('⌊', _) => "\\lfloor ",
        ('⌋', _) => "\\rfloor ",
        ('⌈', _) => "\\lceil ",
        ('⌉', _) => "\\rceil ",
        _ => ".",
    }
}

pub fn box_latex(b: &MBox) -> String {
    match b {
        MBox::Text(s, st) => text_latex(s, *st),
        MBox::Row(v) => v.iter().map(box_latex).collect(),
        MBox::Frac(n, d) => format!("\\frac{{{}}}{{{}}}", box_latex(n), box_latex(d)),
        MBox::Sup(a, e) => format!("{{{}}}^{{{}}}", box_latex(a), box_latex(e)),
        MBox::Sub(a, s) => format!("{{{}}}_{{{}}}", box_latex(a), box_latex(s)),
        MBox::Sqrt(x, None) => format!("\\sqrt{{{}}}", box_latex(x)),
        MBox::Sqrt(x, Some(k)) => format!("\\sqrt[{}]{{{}}}", box_latex(k), box_latex(x)),
        MBox::Fence(o, x, c) => {
            if let MBox::Grid(rows) = &**x {
                if *o == '{' {
                    let body = rows.iter().map(|r| r.iter().map(box_latex).collect::<Vec<_>>().join(" & ")).collect::<Vec<_>>().join(" \\\\ ");
                    return format!("\\begin{{cases}}{body}\\end{{cases}}");
                }
                let env = if *o == '(' { "pmatrix" } else { "matrix" };
                let body = rows.iter().map(|r| r.iter().map(box_latex).collect::<Vec<_>>().join(" & ")).collect::<Vec<_>>().join(" \\\\ ");
                return format!("\\begin{{{env}}}{body}\\end{{{env}}}");
            }
            format!("\\left{}{}\\right{}", fence_tex(*o, true), box_latex(x), fence_tex(*c, false))
        }
        MBox::Grid(rows) => {
            let body = rows.iter().map(|r| r.iter().map(box_latex).collect::<Vec<_>>().join(" & ")).collect::<Vec<_>>().join(" \\\\ ");
            format!("\\begin{{matrix}}{body}\\end{{matrix}}")
        }
        MBox::BigOp(c, lo, hi) => {
            let cmd = match c {
                '∫' => "\\int",
                'Σ' => "\\sum",
                _ => "\\prod",
            };
            let mut s = cmd.to_string();
            if let Some(l) = lo {
                s.push_str(&format!("_{{{}}}", box_latex(l)));
            }
            if let Some(h) = hi {
                s.push_str(&format!("^{{{}}}", box_latex(h)));
            }
            s
        }
        MBox::Under(a, u) => format!("{}_{{{}}}", box_latex(a), box_latex(u)),
        MBox::Space(w) => {
            if *w >= 0.25 {
                "\\;".into()
            } else if *w >= 0.15 {
                "\\,".into()
            } else {
                String::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;
    use crate::simplify::simplify;

    fn ev(s: &str) -> Expr {
        simplify(&parse_expr(s).unwrap())
    }

    #[test]
    fn texto_que_se_puede_volver_a_leer() {
        for s in ["x^2 + 2*x + 1", "sqrt(2)/2", "sin(x)^2 + cos(x)", "-x/(2*y)", "[1, 2, 3]", "matrix([1, 2], [3, 4])", "x = 2", "3/4", "e^(2*x)", "(x + 1)^3", "1 - x^2", "2.5*x"] {
            let e = ev(s);
            let back = ev(&linear(&e));
            assert_eq!(back, e, "{s} → {}", linear(&e));
        }
        assert_eq!(linear(&ev("x^2 + 2*x + 1")), "x^2 + 2*x + 1");
    }

    #[test]
    fn bucles_con_sus_palabras() {
        for s in ["while x < 3 do x: x + 1", "for i: 1 thru 10 do print(i)", "for i: 1 step 2 thru 9 do s: s + i", "for x in [1, 2] do print(x)", "for i: 2 next 2*i while i < 100 do print(i)", "block([i: 0], while true do i: i + 1)"] {
            let e = parse_expr(s).unwrap();
            let text = linear(&e);
            let shown = crate::layout::flatten(&crate::layout::layout(&e));
            assert!(!text.contains('§') && !shown.contains('§') && !shown.contains("loop"), "{s} → {text} / {shown}");
            assert_eq!(simplify(&parse_expr(&text).unwrap()), simplify(&e), "{s} → {text}");
        }
        assert_eq!(linear(&parse_expr("while x < 3 do x: x + 1").unwrap()), "while x < 3 do x: x + 1");
    }

    #[test]
    fn latex() {
        assert_eq!(super::latex(&ev("x^2/2")), "\\frac{{x}^{2}}{2}");
        assert_eq!(super::latex(&ev("sqrt(x)")), "\\sqrt{x}");
        assert!(super::latex(&Expr::Matrix(vec![vec![Expr::int(1), Expr::int(2)], vec![Expr::int(3), Expr::int(4)]])).contains("pmatrix"));
        assert!(super::latex(&ev("alpha + pi")).contains("\\alpha"));
    }
}
