//! Prueba al azar del motor: miles de celdas generadas con trozos de expresiones (bien y
//! mal formadas). Ninguna puede cerrar el programa (pánico) ni tardar más de la cuenta.
//! Semilla con INTEGRA_AZAR=n; número de celdas con INTEGRA_AZAR_N.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

use integra_core::{layout, text, Session};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[(self.next() as usize) % v.len()]
    }
    fn chance(&mut self, p: u64) -> bool {
        self.next() % 100 < p
    }
}

const ATOMS: [&str; 22] = ["x", "y", "a", "2", "3", "1/2", "0", "-1", "pi", "%e", "%i", "inf", "0.5", "10", "k", "n", "t", "b", "e", "100", "1e3", "minf"];
const UNARY: [&str; 24] = ["sin", "cos", "tan", "log", "exp", "sqrt", "abs", "atan", "asin", "factor", "expand", "ratsimp", "simplify", "float", "bfloat", "trigsimp", "floor", "factorial", "partfrac", "rectform", "num", "denom", "cosh", "erf"];
const BIN: [&str; 7] = ["+", "-", "*", "/", "^", " = ", "."];

fn expr(r: &mut Rng, depth: u32) -> String {
    if depth == 0 || r.chance(30) {
        return r.pick(&ATOMS).to_string();
    }
    match r.next() % 12 {
        0..=3 => format!("{}{}{}", expr(r, depth - 1), r.pick(&BIN), expr(r, depth - 1)),
        4..=5 => format!("{}({})", r.pick(&UNARY), expr(r, depth - 1)),
        6 => format!("diff({}, x{})", expr(r, depth - 1), if r.chance(30) { ", 2" } else { "" }),
        7 => {
            if r.chance(50) {
                format!("integrate({}, x)", expr(r, depth - 1))
            } else {
                format!("integrate({}, x, {}, {})", expr(r, depth - 1), r.pick(&ATOMS), r.pick(&ATOMS))
            }
        }
        8 => format!("limit({}, x, {})", expr(r, depth - 1), r.pick(&["0", "inf", "minf", "1", "-2"])),
        9 => format!("solve({}, x)", expr(r, depth - 1)),
        10 => format!("[{}, {}]", expr(r, depth - 1), expr(r, depth - 1)),
        _ => format!("({})", expr(r, depth - 1)),
    }
}

fn cell(r: &mut Rng) -> String {
    let templates: [fn(&mut Rng) -> String; 16] = [
        |r| expr(r, 3),
        |r| format!("f(x) := {}$ f(2); f(t)", expr(r, 2)),
        |r| format!("taylor({}, x, 0, {})", expr(r, 2), r.next() % 6),
        |r| format!("sum({}, k, 1, {})", expr(r, 2).replace('x', "k"), r.pick(&["10", "n", "inf"])),
        |r| format!("plot({}, x, -3, 3)", expr(r, 2)),
        |r| format!("wxplot2d([{}, [discrete, [[1, 2], [2, 3]]]], [x, -1, 1])$", expr(r, 2)),
        |r| format!("plot3d({}, [x, -2, 2], [y, -2, 2])", expr(r, 2)),
        |r| format!("A: matrix([{}, 1], [2, {}])$ determinant(A); A^-1; eigenvalues(A)", r.pick(&ATOMS), r.pick(&ATOMS)),
        |r| format!("solve([x + y = {}, x - y = {}], [x, y])", r.pick(&ATOMS), r.pick(&ATOMS)),
        |r| format!("block([s: 0], for i: 1 thru {} do s: s + {}, s)", r.next() % 20, expr(r, 1).replace('x', "i")),
        |r| format!("lagrange([[1, {}], [2, {}], [3, {}]])", r.pick(&ATOMS), r.pick(&ATOMS), r.pick(&ATOMS)),
        |r| format!("cspline([[0, {}], [1, {}], [2, {}], [4, 1]])", r.pick(&ATOMS), r.pick(&ATOMS), r.pick(&ATOMS)),
        |r| format!("g(x) := if x < {} then {} else {}$ wxplot2d(g(x), [x, -2, 2])$", r.pick(&ATOMS), expr(r, 1), expr(r, 1)),
        |r| format!("fpprec: {}$ bfloat({})", r.next() % 60, expr(r, 2)),
        // Texto roto: paréntesis de más o de menos, operadores sueltos
        |r| {
            let mut s = expr(r, 3);
            let cut = (r.next() as usize) % (s.len() + 1);
            while !s.is_char_boundary(cut.min(s.len())) {
                s.pop();
            }
            s.truncate(cut.min(s.len()));
            s
        },
        |r| format!("{}{}{}", r.pick(&["(", ")", "[", "]", ",", ";", "$", ":", ":=", "'", "|", "!"]), expr(r, 2), r.pick(&["(", ")", "]", ",", "=", "^", ";;", "$$"])),
    ];
    let k = (r.next() as usize) % templates.len();
    templates[k](r)
}

#[test]
fn celdas_al_azar_no_cierran_ni_cuelgan_el_motor() {
    let seed: u64 = std::env::var("INTEGRA_AZAR").ok().and_then(|s| s.parse().ok()).unwrap_or(12345);
    let n: usize = std::env::var("INTEGRA_AZAR_N").ok().and_then(|s| s.parse().ok()).unwrap_or(1500);
    let mut r = Rng(seed);
    let mut session = Session::new();
    let mut slow = Vec::new();
    let mut panics = Vec::new();
    let (mut ok, mut errors) = (0usize, 0usize);
    for i in 0..n {
        let src = cell(&mut r);
        if i % 200 == 0 {
            session.reset();
        }
        let t = Instant::now();
        let res = catch_unwind(AssertUnwindSafe(|| {
            let out = session.eval_cell(&src);
            if out.error.is_some() {
                errors += 1;
            } else {
                ok += 1;
            }
            // También se pueden presentar todos los resultados.
            for o in &out.outputs {
                let _ = layout::layout(&o.value);
                let _ = text::linear(&o.value);
                let _ = text::latex(&o.value);
            }
        }));
        let dt = t.elapsed();
        if res.is_err() {
            panics.push(src.clone());
            session = Session::new();
        }
        if dt > Duration::from_secs(3) {
            slow.push(format!("{} ms: {src}", dt.as_millis()));
        }
    }
    eprintln!("celdas bien: {ok}, con error: {errors}");
    // La prueba tiene sentido si la mayoría de las celdas se calculan.
    assert!(ok > errors, "demasiadas celdas con error: {ok} bien, {errors} con error");
    assert!(panics.is_empty(), "{} celdas cerraron el motor:\n{}", panics.len(), panics.join("\n"));
    assert!(slow.is_empty(), "{} celdas tardaron más de 3 s:\n{}", slow.len(), slow.join("\n"));
}
