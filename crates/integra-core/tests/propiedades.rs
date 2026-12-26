//! Propiedades que tienen que cumplirse siempre, comprobadas con números en expresiones al
//! azar: que una transformación no cambie el valor, que la derivada de la primitiva sea la
//! función y que las soluciones de una ecuación la cumplan.

use integra_core::calculus;
use integra_core::expr::Expr;
use integra_core::numeric::eval_at;
use integra_core::parse::parse_expr;
use integra_core::poly::{expand, factor, ratsimp, together, unfactor};
use integra_core::simplify::simplify;
use integra_core::{eval, solve, text};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[(self.next() as usize) % v.len()]
    }
}

fn expr(r: &mut Rng, depth: u32) -> String {
    let atoms = ["x", "x", "2", "3", "1/2", "-1", "5", "x^2", "pi"];
    if depth == 0 || r.next().is_multiple_of(3) {
        return r.pick(&atoms).to_string();
    }
    match r.next() % 9 {
        0 | 1 => format!("({} + {})", expr(r, depth - 1), expr(r, depth - 1)),
        2 => format!("({} - {})", expr(r, depth - 1), expr(r, depth - 1)),
        3 | 4 => format!("{}*{}", expr(r, depth - 1), expr(r, depth - 1)),
        5 => format!("({})/({} + 3)", expr(r, depth - 1), r.pick(&["x^2", "x^4", "2"])),
        6 => format!("({})^{}", expr(r, depth - 1), r.pick(&["2", "3", "-1"])),
        7 => format!("{}({})", r.pick(&["sin", "cos", "exp", "atan", "sqrt", "log"]), expr(r, depth - 1)),
        _ => format!("{}*x", expr(r, depth - 1)),
    }
}

fn close(a: f64, b: f64) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return true; // fuera del dominio: no se compara
    }
    (a - b).abs() <= 1e-6 * (1.0 + a.abs().max(b.abs()))
}

fn same_values(a: &Expr, b: &Expr) -> Option<f64> {
    for p in [0.37, 1.21, 2.05, 0.83, 1.7] {
        let (u, v) = (eval_at(a, "x", p), eval_at(b, "x", p));
        if let (Some(u), Some(v)) = (u, v) {
            if !close(u, v) {
                return Some(p);
            }
        }
    }
    None
}

#[test]
fn transformaciones_que_no_cambian_el_valor() {
    let mut r = Rng(2026 + semilla());
    let mut fails = Vec::new();
    for _ in 0..1500 {
        let src = expr(&mut r, 3);
        let Ok(e) = parse_expr(&src) else { continue };
        let e = simplify(&e);
        for (name, t) in [("expand", expand(&e)), ("factor", unfactor(&factor(&e))), ("ratsimp", ratsimp(&e)), ("together", together(&e)), ("simplify", eval::simplest(&e))] {
            if let Some(p) = same_values(&e, &t) {
                fails.push(format!("{name}({src}) = {} (distinto en x = {p})", text::linear(&t)));
            }
        }
    }
    assert!(fails.is_empty(), "{} fallos:\n{}", fails.len(), fails.join("\n"));
}

#[test]
fn la_derivada_de_la_primitiva_es_la_funcion() {
    let mut r = Rng(7 + semilla());
    let mut fails = Vec::new();
    let mut found = 0;
    let x = Expr::sym("x");
    for _ in 0..800 {
        let src = expr(&mut r, 2);
        let Ok(e) = parse_expr(&src) else { continue };
        let f = simplify(&e);
        let Some(big_f) = calculus::integrate(&f, &x) else { continue };
        found += 1;
        let back = calculus::diff(&big_f, &x);
        if let Some(p) = same_values(&f, &back) {
            fails.push(format!("∫ {src} dx = {} (su derivada no coincide en x = {p})", text::linear(&big_f)));
        }
    }
    assert!(found > 200, "pocas primitivas encontradas: {found}");
    assert!(fails.is_empty(), "{} fallos:\n{}", fails.len(), fails.join("\n"));
}

#[test]
fn las_soluciones_cumplen_la_ecuacion() {
    let mut r = Rng(99 + semilla());
    let mut fails = Vec::new();
    for _ in 0..600 {
        let src = format!("{} = {}", expr(&mut r, 2), expr(&mut r, 1));
        let Ok(e) = parse_expr(&src) else { continue };
        let e = simplify(&e);
        if std::env::var("DEPURAR").is_ok() { eprintln!("ECUACION {src}"); }
        let Ok(s) = solve::solve_one(&e, "x") else { continue };
        let f = solve::to_zero(&e);
        for v in &s.values {
            let Some(xv) = integra_core::numeric::approx(v) else { continue };
            if let Some(res) = eval_at(&f, "x", xv) {
                let scale = 1.0 + xv.abs();
                if res.is_finite() && res.abs() > 1e-6 * scale * if s.approximate { 100.0 } else { 1.0 } {
                    fails.push(format!("{src}: x = {} da {res}", text::linear(v)));
                }
            }
        }
    }
    assert!(fails.is_empty(), "{} fallos:\n{}", fails.len(), fails.join("\n"));
}

/// Semilla extra (INTEGRA_SEMILLA=n) para probar con otras expresiones.
fn semilla() -> u64 {
    std::env::var("INTEGRA_SEMILLA").ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}
