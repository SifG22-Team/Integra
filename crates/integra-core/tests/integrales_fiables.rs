//! Integrales definidas que no pueden dar un valor exacto equivocado (12-12-2026).
//!
//! El fallo: la primitiva de (1 − x²)^(3/2) salía con atan(√(1 − x²)/x), que salta en x = 0, y
//! la regla de Barrow daba ∫₋₁¹ (1 − x²)^(3/2) dx = 0 (vale 3π/8). Con ella caían las integrales
//! dobles y triples en cartesianas sobre el disco, la bola, el cono y el paraboloide.
//!
//! Dos arreglos: las primitivas de P(x)·Q(x)^(m/2) salen por reducción (arcoseno o logaritmo,
//! sin saltos), y toda integral definida exacta se contrasta con una cuadratura corta; si no
//! cuadra, se recalcula partiendo por los saltos de la primitiva o se deja sin calcular.

use integra_core::{eval::Session, expr::Expr, numeric, text};

fn eval(code: &str) -> Expr {
    let mut s = Session::new();
    let r = s.eval_cell(code);
    assert!(r.error.is_none(), "Error en «{code}»: {:?}", r.error);
    r.outputs.last().unwrap_or_else(|| panic!("Sin resultado en «{code}»")).value.clone()
}

fn num(code: &str) -> f64 {
    let v = eval(code);
    numeric::approx(&v).unwrap_or_else(|| panic!("No numérico en «{code}»: {}", text::linear(&v)))
}

/// El resultado es exacto (sin decimales ni integral pendiente) y vale lo esperado.
fn exacta(code: &str, expected: &str) {
    let got = eval(code);
    let shown = text::linear(&got);
    assert!(!shown.contains("integrate") && !shown.contains('.'), "«{code}» no sale exacta: {shown}");
    let (g, e) = (numeric::approx(&got).unwrap(), num(expected));
    assert!((g - e).abs() < 1e-10 * (1.0 + e.abs()), "«{code}»: esperaba {expected}, sale {shown}");
}

#[test]
fn raices_de_un_trinomio_que_cruzan_el_cero() {
    exacta("integrate((1 - x^2)^(3/2), x, -1, 1)", "3*pi/8");
    exacta("integrate((1 - x^2)*sqrt(1 - x^2), x, -1, 1)", "3*pi/8");
    exacta("integrate((4 - x^2)^(3/2), x, -2, 2)", "6*pi");
    exacta("integrate((1 - x^2)^(5/2), x, -1, 1)", "5*pi/16");
    exacta("integrate(x^2*(1 - x^2)^(3/2), x, -1, 1)", "pi/16");
    exacta("integrate((1 - x^2)^(3/2), x, -1/2, 1/2)", "9*sqrt(3)/32 + pi/8");
    exacta("integrate((2*x - x^2)^(3/2), x, 0, 2)", "3*pi/8");
    exacta("integrate(x^2/(1 - x^2)^(3/2), x, -1/2, 1/2)", "2*sqrt(3)/3 - pi/3");
    exacta("integrate(x^4/(1 - x^2)^(3/2), x, -1/2, 1/2)", "11*sqrt(3)/12 - pi/2");
    exacta("integrate((1 + x^2)^(3/2), x, -1, 1)", "(7*sqrt(2) + 3*asinh(1))/4");
    // Los medios intervalos ya salían bien: que sigan igual.
    exacta("integrate((1 - x^2)^(3/2), x, 0, 1)", "3*pi/16");
    exacta("integrate((1 - x^2)^(3/2), x, -1, 0)", "3*pi/16");
}

#[test]
fn primitivas_sin_saltos() {
    // Con arcoseno o logaritmo, nunca con atan(√Q/x).
    for f in ["(1 - x^2)^(3/2)", "(1 - x^2)^(5/2)", "x^2*(1 - x^2)^(3/2)", "x^2/(1 - x^2)^(3/2)", "(1 + x^2)^(3/2)", "(x^2 - 1)^(3/2)", "(2*x - x^2)^(3/2)", "1/(x^2 + 2*x + 5)^(5/2)", "(x^3 + 1)/(x^2 + 1)^(3/2)"] {
        let shown = text::linear(&eval(&format!("integrate({f}, x)")));
        assert!(!shown.contains("atan") && !shown.contains("integrate"), "∫ {f} = {shown}");
        // La derivada de la primitiva es el integrando (en puntos del dominio de todas).
        for t in ["11/10", "3/2", "19/10"] {
            let t = if f.contains("1 - x^2") { ["-7/10", "1/5", "9/10"][["11/10", "3/2", "19/10"].iter().position(|u| *u == t).unwrap()] } else { t };
            let d = num(&format!("subst(x = {t}, diff(integrate({f}, x), x) - ({f}))"));
            assert!(d.abs() < 1e-9, "∫ {f}: la derivada no da el integrando en x = {t} (diferencia {d})");
        }
    }
    assert_eq!(text::linear(&eval("integrate(1/(1 - x^2)^(3/2), x)")), "x/sqrt(1 - x^2)");
    assert_eq!(text::linear(&eval("integrate((1 - x^2)^(3/2), x)")), "sqrt(1 - x^2)*(-x^3/4 + (5*x)/8) + (3*asin(x))/8");
}

#[test]
fn integrales_multiples_en_cartesianas() {
    exacta("integral_doble(y^2, x, -1, 1, y, -sqrt(1 - x^2), sqrt(1 - x^2))", "pi/4");
    exacta("integral_doble(x^2 + y^2, x, -1, 1, y, -sqrt(1 - x^2), sqrt(1 - x^2))", "pi/2");
    exacta("integral_doble(3*(x^2 + y^2), x, -1, 1, y, -sqrt(1 - x^2), sqrt(1 - x^2))", "3*pi/2");
    // Cono, paraboloide y bola.
    exacta("integral_triple(z, x, -1, 1, y, -sqrt(1 - x^2), sqrt(1 - x^2), z, sqrt(x^2 + y^2), 1)", "pi/4");
    exacta("integral_triple(1, x, -1, 1, y, -sqrt(1 - x^2), sqrt(1 - x^2), z, x^2 + y^2, 1)", "pi/2");
    exacta("integral_triple(z^2, x, -1, 1, y, -sqrt(1 - x^2), sqrt(1 - x^2), z, -sqrt(1 - x^2 - y^2), sqrt(1 - x^2 - y^2))", "4*pi/15");
    exacta("integral_triple(x^2 + y^2 + z^2, x, -1, 1, y, -sqrt(1 - x^2), sqrt(1 - x^2), z, -sqrt(1 - x^2 - y^2), sqrt(1 - x^2 - y^2))", "4*pi/5");
}

/// La red de seguridad: estas primitivas sí llevan un arcotangente que salta en x = 0 (salen
/// del cambio t = √Q/x) y el valor exacto solo es bueno si se parte el intervalo por el salto.
#[test]
fn primitiva_con_salto_dentro_del_intervalo() {
    let f = "1/((1 + x^2)*sqrt(1 - x^2))";
    assert!(text::linear(&eval(&format!("integrate({f}, x)"))).contains("atan"), "el caso ya no ejercita la red de seguridad");
    for (f, a, b) in [(f, "-1/2", "1/2"), (f, "-1/3", "3/4"), ("sqrt(1 - x^2)/(1 + x^2)", "-1", "1"), ("1/((x^2 + 1)*sqrt(4 - x^2))", "-1", "1"), ("x^2*sqrt(1 - x^2)/(1 + x^2)", "-1/2", "1/2")] {
        let exact = eval(&format!("integrate({f}, x, {a}, {b})"));
        let shown = text::linear(&exact);
        let quad = num(&format!("romberg({f}, x, {a}, {b})"));
        match numeric::approx(&exact) {
            // Si no supo calcularla, la deja pendiente; lo que no puede es dar otro número.
            None => assert!(shown.contains("integrate"), "∫ {f} en [{a}, {b}] = {shown}"),
            Some(v) => assert!((v - quad).abs() < 1e-7 * (1.0 + quad.abs()), "∫ {f} en [{a}, {b}] = {shown} ≈ {v}, pero vale {quad}"),
        }
    }
    exacta(&format!("integrate({f}, x, -1/2, 1/2)"), "sqrt(2)*pi/2 - sqrt(2)*atan(sqrt(6)/2)");
    // Con singularidad integrable en los extremos ±1: antes daba 0 porque la cuadratura sin cambio no convergía.
    exacta(&format!("integrate({f}, x, -1, 1)"), "pi/sqrt(2)");
}

/// Barrido: en una lista variada, el valor exacto coincide con la cuadratura.
#[test]
fn el_valor_exacto_coincide_con_la_cuadratura() {
    let casos = [
        ("x^2", "0", "1"),
        ("sin(x)", "0", "pi"),
        ("1/(2 + cos(x))", "0", "2*pi"),
        ("1/(5 - 3*cos(x))", "0", "3*pi"),
        ("1/(1 + sin(x)^2)", "0", "2*pi"),
        ("1/(1 + 3*cos(x)^2)", "0", "pi"),
        ("1/(1 + x^2)^2", "-1", "1"),
        ("abs(x^2 - 1)", "-2", "3"),
        ("sqrt(4 - x^2)", "-2", "1"),
        ("x*sqrt(1 - x^2)", "-1", "1"),
        ("sqrt(x^2 + 2*x + 5)", "-3", "2"),
        ("(x + 1)*(3 - 2*x - x^2)^(3/2)", "-3", "1"),
        ("1/(x^2 + 4*x + 13)^(3/2)", "-5", "4"),
        ("x^3/(x^2 + 1)^(5/2)", "-1", "2"),
        ("log(x)", "0", "1"),
        ("1/sqrt(x)", "0", "1"),
        ("e^(-x)*sin(x)", "0", "inf"),
        ("1/(1 + x^2)", "minf", "inf"),
        ("x*e^(-x^2)", "-1", "2"),
        ("atan(x)", "-1", "3"),
    ];
    for (f, a, b) in casos {
        let exact = eval(&format!("integrate({f}, x, {a}, {b})"));
        let Some(v) = numeric::approx(&exact) else { panic!("∫ {f} en [{a}, {b}] queda sin calcular: {}", text::linear(&exact)) };
        let quad = num(&format!("romberg({f}, x, {a}, {b})"));
        assert!((v - quad).abs() < 1e-6 * (1.0 + quad.abs()), "∫ {f} en [{a}, {b}] = {} ≈ {v}, pero vale {quad}", text::linear(&exact));
    }
}
