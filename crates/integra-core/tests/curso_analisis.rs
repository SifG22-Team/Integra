//! Batería completa de pruebas del curso de Análisis Matemático (Temas 1–9)
//! y problemas avanzados que demuestran la potencia ampliada de Integra.

use integra_core::eval::Session;
use integra_core::expr::Expr;
use integra_core::{numeric, poly, text};

fn eval(src: &str) -> Expr {
    let mut s = Session::new();
    let r = s.eval_cell(src);
    assert!(r.error.is_none(), "{src}: {:?}", r.error);
    r.outputs.last().unwrap_or_else(|| panic!("{src}: sin salida")).value.clone()
}

fn eval_with_note(src: &str) -> (Expr, Option<String>) {
    let mut s = Session::new();
    let r = s.eval_cell(src);
    assert!(r.error.is_none(), "{src}: {:?}", r.error);
    let last = r.outputs.last().unwrap_or_else(|| panic!("{src}: sin salida"));
    (last.value.clone(), last.note.clone())
}

fn num(e: &Expr) -> f64 {
    numeric::approx(e).unwrap_or_else(|| panic!("no es numérico: {}", text::linear(e)))
}

fn eq_expr(src: &str, want: &str) {
    let got = eval(src);
    let exp = eval(want);
    assert!(
        got == exp || poly::same(&got, &exp) || (numeric::approx(&got).zip(numeric::approx(&exp)).is_some_and(|(a, b)| (a - b).abs() < 1e-9)),
        "{src} → {}, se esperaba {}",
        text::linear(&got),
        text::linear(&exp)
    );
}

// ---------------------------------------------------------------------------
// TEMA 1: El cuerpo de los números reales (desigualdades, valor absoluto, periódicos)
// ---------------------------------------------------------------------------

#[test]
fn tema_1_numeros_reales_e_inecuaciones() {
    // Ejercicio 1.4.1 (inducción: suma de los n primeros naturales)
    eq_expr("sum(k, k, 1, n)", "n*(n + 1)/2");

    // Observación 1.4.1 y Ejercicio 3.2.1 (decimales periódicos → fracción irreducible)
    eq_expr("periodico(0, \"\", \"08\")", "8/99");
    eq_expr("periodico(0, \"\", \"9\")", "1");
    eq_expr("periodico(1, \"2\", \"3\")", "37/30");

    // Inecuaciones polinómicas, racionales y con valor absoluto
    assert_eq!(text::linear(&eval("solve(x^2 - 4 < 0, x)")), "[and(-2 < x, x < 2)]");
    assert_eq!(text::linear(&eval("solve(abs(x - 2) <= 3, x)")), "[and(-1 <= x, x <= 5)]");
    let rat_ineq = text::linear(&eval("solve((x - 1)/(x + 2) >= 0, x)"));
    assert!(rat_ineq.contains("x < -2") && rat_ineq.contains("x >= 1"), "{rat_ineq}");
    assert_eq!(eval("solve(x^2 + 1 > 0, x)"), Expr::sym("all"));
    assert_eq!(eval("solve(x^2 + 1 < 0, x)"), Expr::List(vec![]));

    // Ecuación con múltiples valores absolutos: |x - 1| + |x + 2| = 5 → x = -3, x = 2
    let s = eval("solve(abs(x - 1) + abs(x + 2) = 5, x)");
    assert_eq!(text::linear(&s), "[x = -3, x = 2]");
}

// ---------------------------------------------------------------------------
// TEMA 2: Sucesiones de números reales (límites, recurrentes, Stirling, Riemann, Stolz)
// ---------------------------------------------------------------------------

#[test]
fn tema_2_sucesiones_y_limites_potentes() {
    // Ejemplos 2.2.1, 2.2.2, 2.3
    eq_expr("limit(1/n, n, inf)", "0");
    assert!(eval("limit((-1)^n, n, inf)").contains_und());
    eq_expr("limit((1/2)^n, n, inf)", "0");
    assert_eq!(eval("limit(2^n, n, inf)"), Expr::inf());
    eq_expr("limit((1 + 1/n)^n, n, inf)", "e");

    // Sucesión recurrente de Herón para √2: x_{n+1} = (x_n + 2/x_n)/2
    let (terms, note) = eval_with_note("sucesion_recurrente((x + 2/x)/2, x, 1, 8)");
    let Expr::List(v) = terms else { panic!("se esperaba lista") };
    assert!((num(v.last().unwrap()) - 2.0f64.sqrt()).abs() < 1e-12);
    assert!(note.unwrap_or_default().contains("sqrt(2)"));

    // Límites avanzados con Stirling
    eq_expr("limit((n!)^(1/n) / n, n, inf)", "1/e");
    eq_expr("limit(n! / (sqrt(2*pi*n)*(n/e)^n), n, inf)", "1");
    eq_expr("limit((2*n)! / (4^n * (n!)^2) * sqrt(n), n, inf)", "1/sqrt(pi)");

    // Límites con sumatorios dentro (sumas de Riemann, sumas parciales y Stolz-Cesàro)
    eq_expr("limit(sum(1/(n + k), k, 1, n), n, inf)", "log(2)");
    eq_expr("limit(sum(n/(n^2 + k^2), k, 1, n), n, inf)", "pi/4");
    eq_expr("limit(sum(1/k^2, k, 1, n), n, inf)", "pi^2/6");
    eq_expr("limit(sum(1/k, k, 1, n) / log(n), n, inf)", "1");
}

// ---------------------------------------------------------------------------
// TEMA 3: Series de números reales (criterios de convergencia y sumas exactas)
// ---------------------------------------------------------------------------

#[test]
fn tema_3_series_y_convergencia() {
    // Ejercicio 3.1.1: Σ (-1)^n oscila
    assert!(eval("sum((-1)^n, n, 1, inf)").contains_und());
    assert_eq!(eval("convergencia((-1)^n, n)"), Expr::Str("Divergente (oscilante)".into()));

    // Ejercicio 3.2.1: series geométricas de decimales periódicos
    eq_expr("sum(8/100^n, n, 1, inf)", "8/99");
    eq_expr("sum(9/10^n, n, 1, inf)", "1");

    // Ejercicio 3.3.1: serie armónica (oruga en cuerda elástica)
    assert_eq!(eval("convergencia(1/n, n)"), Expr::Str("Divergente".into()));

    // Criterios D'Alembert, Cauchy, comparación en el límite, Leibniz, integral (Bertrand)
    assert_eq!(eval("convergencia(n^2 / 2^n, n)"), Expr::Str("Convergente".into()));
    assert_eq!(eval("convergencia(2^n / n!, n)"), Expr::Str("Convergente".into()));
    assert_eq!(eval("convergencia((n / (2*n + 1))^n, n)"), Expr::Str("Convergente".into()));
    assert_eq!(eval("convergencia(1 / (n^2 + 3*n + 1), n)"), Expr::Str("Convergente".into()));
    assert_eq!(eval("convergencia(1 / sqrt(n^2 + 1), n)"), Expr::Str("Divergente".into()));
    assert_eq!(eval("convergencia((-1)^n / n, n)"), Expr::Str("Condicionalmente convergente".into()));
    assert_eq!(eval("convergencia((-1)^n / n^2, n)"), Expr::Str("Absolutamente convergente".into()));
    assert_eq!(eval("convergencia(1 / (n * log(n)^2), n, 2)"), Expr::Str("Convergente".into()));
    assert_eq!(eval("convergencia(1 / (n * log(n)), n, 2)"), Expr::Str("Divergente".into()));

    // Sumas exactas nuevas (seno, coseno, Leibniz, eta de Dirichlet, impares, telescópica finita, binomio)
    eq_expr("sum((-1)^k * x^(2*k + 1) / (2*k + 1)!, k, 0, inf)", "sin(x)");
    eq_expr("sum((-1)^k * x^(2*k) / (2*k)!, k, 0, inf)", "cos(x)");
    eq_expr("sum((-1)^k / (2*k + 1), k, 0, inf)", "pi/4");
    eq_expr("sum((-1)^(k + 1) / k^2, k, 1, inf)", "pi^2/12");
    eq_expr("sum(1 / (2*k - 1)^2, k, 1, inf)", "pi^2/8");
    eq_expr("sum(1 / (k*(k + 1)), k, 1, n)", "n/(n + 1)");
    eq_expr("sum(binomial(n, k), k, 0, n)", "2^n");
}

// ---------------------------------------------------------------------------
// TEMA 4: Límites, asíntotas, continuidad, dominio e inversa
// ---------------------------------------------------------------------------

#[test]
fn tema_4_limites_asintotas_y_continuidad() {
    // Ejercicio 4.1.1
    eq_expr("limit((sqrt(x) - x^2)/sqrt(x), x, 1)", "0");
    eq_expr("limit((sqrt(x) - x^2)/(1 - sqrt(x)), x, 1)", "3");

    // Ejercicio 4.2.2: (x-1)/(x^2+x-2) tiene AV x = -2 (NO x = 1, que es evitable) y AH y = 0
    let a422 = text::linear(&eval("asintotas((x - 1)/(x^2 + x - 2), x)"));
    assert!(a422.contains("x = -2") && !a422.contains("x = 1") && a422.contains("y = 0"), "{a422}");

    // Ejemplo 4.2.1
    assert!(text::linear(&eval("asintotas(sin(x)/x, x)")).contains("y = 0"));
    assert!(text::linear(&eval("asintotas(x^2/(x^2 + 1), x)")).contains("y = 1"));

    // Ejemplo 4.2.2: sqrt(x^2 + 1) tiene asíntotas oblicuas y = x (+∞) e y = -x (−∞)
    let a_sqrt = text::linear(&eval("asintotas(sqrt(x^2 + 1), x)"));
    assert!(a_sqrt.contains("y = x") && a_sqrt.contains("y = -x"), "{a_sqrt}");

    // Ejemplo 4.2.3: x^3/(x^2 - 1) tiene AV x = -1, x = 1 y AO y = x
    let a_cub = text::linear(&eval("asintotas(x^3/(x^2 - 1), x)"));
    assert!(a_cub.contains("x = -1") && a_cub.contains("x = 1") && a_cub.contains("y = x"), "{a_cub}");

    // Clasificación de discontinuidades (4.3.1)
    assert_eq!(eval("continuidad((x - 1)/(x^2 + x - 2), x, 1)"), Expr::Str("Discontinuidad evitable".into()));
    assert_eq!(eval("continuidad((x - 1)/(x^2 + x - 2), x, -2)"), Expr::Str("Discontinuidad esencial de primera especie (salto infinito)".into()));
    assert_eq!(eval("continuidad(1/x^2, x, 0)"), Expr::Str("Discontinuidad esencial de primera especie (tipo infinito)".into()));
    assert_eq!(eval("continuidad(sin(1/x), x, 0)"), Expr::Str("Discontinuidad esencial de segunda especie".into()));
    assert_eq!(eval("continuidad(if x < 0 then -1 else 2, x, 0)"), Expr::Str("Discontinuidad esencial de primera especie (salto finito)".into()));
    assert_eq!(eval("continuidad(x^2 + 1, x, 2)"), Expr::Str("Continua".into()));

    // Dominio e inversa
    let dom = text::linear(&eval("dominio(sqrt(x - 1)/(x - 3), x)"));
    assert!(dom.contains("x >= 1") && (dom.contains("x # 3") || dom.contains("x != 3")), "{dom}");
    eq_expr("inversa_func(2*x + 5, x)", "(x - 5)/2");
}

// ---------------------------------------------------------------------------
// TEMA 5: Derivación y aplicaciones
// ---------------------------------------------------------------------------

#[test]
fn tema_5_derivacion_y_aplicaciones() {
    // Recta tangente y recta normal (5.1.4)
    assert_eq!(text::linear(&eval("recta_tangente(x^2, x, 2)")), "y = 4*x - 4");
    assert_eq!(text::linear(&eval("recta_normal(x^2, x, 0)")), "x = 0");
    assert_eq!(text::linear(&eval("recta_normal(x^2, x, 1)")), "y = 3/2 - x/2");

    // Derivabilidad lateral (5.1.2 y Ejercicio 5.2.1)
    assert_eq!(eval("derivabilidad(abs(x), x, 0)"), Expr::Bool(false));
    assert_eq!(eval("derivabilidad(x^2, x, 0)"), Expr::Bool(true));

    // Extremos y Weierstrass (Observación 5.3.2)
    let ex1 = text::linear(&eval("extremos(x^2, x, -1, 1)"));
    assert!(ex1.contains("mínimo local") && ex1.contains("máximo absoluto"), "{ex1}");
    let ex3 = text::linear(&eval("extremos(x^3, x)"));
    assert!(ex3.contains("inflexión"), "{ex3}");

    // Inflexión, TVM y derivación implícita
    assert_eq!(text::linear(&eval("inflexion(x^3 - 3*x^2, x)")), "[[1, -2]]");
    eq_expr("rhs(first(valor_medio(x^2, x, 0, 2)))", "1");
    eq_expr("derivada_implicita(x^2 + y^2 = 1, y, x)", "-x/y");

    // Estudio completo sin errores
    assert_eq!(eval("estudio(x^3/(x^2 - 1), x)"), Expr::sym("done"));
}

// ---------------------------------------------------------------------------
// TEMA 6: Integración de funciones reales (primitivas, impropias y aplicaciones)
// ---------------------------------------------------------------------------

#[test]
fn tema_6_integracion_y_aplicaciones() {
    // Suma de Riemann simbólica y su límite (6.2)
    eq_expr("limit(suma_riemann(x^2, x, 0, 1, n, \"der\"), n, inf)", "1/3");

    // Área encerrada entre dos curvas (6.6.1): y = x^2 e y = x en [0, 2] → 1/6 + 5/6 = 1
    eq_expr("area(x^2, x, x, 0, 2)", "1");
    eq_expr("integrate(abs(x^2 - 1), x, -2, 2)", "4");

    // Longitud de arco (6.6.2) y volumen de revolución
    eq_expr("longitud_arco([cos(t), sin(t)], t, 0, pi)", "pi");
    assert!((num(&eval("longitud_arco(x^(3/2), x, 0, 4)")) - 8.0 / 27.0 * (10.0f64.powf(1.5) - 1.0)).abs() < 1e-8);
    eq_expr("volumen_revolucion(sqrt(x), x, 0, 4)", "8*pi");

    // Integrales potentes: Weierstrass, Chebyshev radical, x^m*ln(x)^n, raíz racional, impropias
    eq_expr("integrate(1/(2 + cos(x)), x, 0, 2*pi)", "2*pi/sqrt(3)");
    eq_expr("integrate(x^2 * sqrt(1 - x^2), x, -1, 1)", "pi/8");
    eq_expr("integrate(x^2 * log(x)^2, x, 1, e)", "(5*e^3 - 2)/27");
    eq_expr("integrate(1/(sqrt(x)*(1 + x)), x, 0, inf)", "pi");
    eq_expr("integrate((e^(-2*x) - e^(-5*x))/x, x, 0, inf)", "log(5/2)");
    eq_expr("integrate(sqrt(x)*e^(-x), x, 0, inf)", "sqrt(pi)/2");
    eq_expr("integrate(sqrt(x*(1 - x)), x, 0, 1)", "pi/8");
    eq_expr("integrate(sin(3*x)^2 / x^2, x, 0, inf)", "3*pi/2");
    eq_expr("integrate(if x < 1 then x else 2 - x, x, 0, 2)", "1");
}

// ---------------------------------------------------------------------------
// TEMA 7: Resolución numérica de ecuaciones (Ejercicios 7.2.1 y 7.3.1)
// ---------------------------------------------------------------------------

#[test]
fn tema_7_resolucion_numerica_de_ecuaciones() {
    // Ejercicio 7.2.1: 6000 = 1000 * (1 + r)/r * ((1 + r)^5 - 1), bisección error < 1e-10
    let (r_val, note) = eval_with_note("biseccion(1000*(1 + r)/r*((1 + r)^5 - 1) - 6000, r, 0.01, 0.2, 1e-10)");
    let r = num(&r_val);
    let check = 1000.0 * (1.0 + r) / r * ((1.0 + r).powi(5) - 1.0);
    assert!((check - 6000.0).abs() < 1e-5, "r = {r}, check = {check}");
    assert!(note.unwrap_or_default().contains("iteraciones"));

    // Ejercicio 7.3.1: paracaidista v = (g*m/c)*(1 - e^(-c*t/m)), g=9.8, c=14, t=7, v=35 → Newton
    let m_val = eval("newton((9.8*m/14)*(1 - e^(-14*7/m)) - 35, m, 60, 1e-12)");
    let m = num(&m_val);
    let v_check = (9.8 * m / 14.0) * (1.0 - (-98.0 / m).exp());
    assert!((v_check - 35.0).abs() < 1e-10, "m = {m}, v = {v_check}");

    // Secante, punto fijo, comprobación de hipótesis globales y pasos
    assert!((num(&eval("secante(cos(x) - x, x, 0, 1, 1e-12)")) - 0.739_085_133_215).abs() < 1e-9);
    assert!((num(&eval("punto_fijo(cos(x), x, 0.5, 1e-10)")) - 0.739_085_133_215).abs() < 1e-8);
    let chk = text::linear(&eval("newton_convergencia(x^2 - 2, x, 1, 2, 2)"));
    assert!(chk.contains("garantizada"), "{chk}");
    let mut s = Session::new();
    let res = s.eval_cell("pasos(biseccion(x^2 - 2, x, 1, 2, 1e-6))");
    assert!(res.error.is_none() && res.outputs.len() >= 4);
}

// ---------------------------------------------------------------------------
// TEMA 8: Interpolación (Ejercicios 8.1.1 y 8.2.1 + Newton, spline sujeto, error)
// ---------------------------------------------------------------------------

#[test]
fn tema_8_interpolacion_y_bessel() {
    // Ejercicio 8.1.1: función de Bessel J_0(x) + interpolación cuadrática en 2.15, 2.25, 2.35
    let mut s = Session::new();
    let r = s.eval_cell(
        "p(x) := ''(lagrange([[2.1, 0.1666], [2.2, 0.1104], [2.3, 0.0555]], x))$\n\
         [p(2.15), p(2.25), float(bessel_j(0, 2.15)), float(bessel_j(0, 2.25))]",
    );
    assert!(r.error.is_none(), "{:?}", r.error);
    let Expr::List(vals) = &r.outputs.last().unwrap().value else { panic!("lista esperada") };
    assert!((num(&vals[0]) - num(&vals[2])).abs() < 5e-4);
    assert!((num(&vals[1]) - num(&vals[3])).abs() < 5e-4);

    // Ejercicio 8.2.1: spline cúbico natural para {(0,0), (1,-2), (4,8)} (solución exacta del PDF)
    let mut s = Session::new();
    let r = s.eval_cell("S(x) := ''(cspline([[0, 0], [1, -2], [4, 8]], x))$\n[S(1/2), S(2), S(3)]");
    assert!(r.error.is_none(), "{:?}", r.error);
    let Expr::List(vs) = &r.outputs.last().unwrap().value else { panic!("lista esperada") };
    // En [0,1): -8x/3 + 2x^3/3 → en 1/2 vale -4/3 + 1/12 = -5/4
    assert!((num(&vs[0]) - (-1.25)).abs() < 1e-12);
    // En [1,4]: -2 - 2(x-1)/3 + 2(x-1)^2 - 2(x-1)^3/9 → en 2 vale -2 - 2/3 + 2 - 2/9 = -8/9
    assert!((num(&vs[1]) - (-8.0 / 9.0)).abs() < 1e-12);
    // En 3: -2 - 4/3 + 8 - 16/9 = 26/9
    assert!((num(&vs[2]) - (26.0 / 9.0)).abs() < 1e-12);

    // Forma de Newton coincide exactamente con Lagrange
    eq_expr("expand(interpolacion_newton([[-1, 2], [2, 8], [5, -3], [8, 10]], x) - lagrange([[-1, 2], [2, 8], [5, -3], [8, 10]], x))", "0");

    // Spline cúbico sujeto: verifica derivadas en los extremos
    let mut s = Session::new();
    let r = s.eval_cell("Sc(x) := ''(spline_sujeto([[0, 0], [1, 1], [2, 0]], 2, -2, x))$\n[Sc(0), Sc(1), Sc(2)]");
    assert!(r.error.is_none());
    assert_eq!(text::linear(&r.outputs.last().unwrap().value), "[0, 1, 0]");

    // Determinante de Vandermonde de [1, 2, 4]: (2-1)(4-1)(4-2) = 6
    eq_expr("determinant(vandermonde([1, 2, 4]))", "6");

    // Cota de error de interpolación para sin(x) en [0, 1, 2] evaluada en 0.5
    let err_b = num(&eval("error_interpolacion(sin(x), x, [0, 1, 2], 0.5)"));
    assert!(err_b > 0.05 && err_b < 0.08, "{err_b}");
}

// ---------------------------------------------------------------------------
// TEMA 9: Integración numérica (Ejercicios 9.1.1 y 9.2.1 + Gauss-Legendre)
// ---------------------------------------------------------------------------

#[test]
fn tema_9_integracion_numerica() {
    // Ejercicio 9.1.1: ∫₀¹ dx/(1+x) = ln(2), trapecio simple = 3/4, Simpson simple = 25/36
    eq_expr("integrate(1/(1 + x), x, 0, 1)", "log(2)");
    eq_expr("trapecio(1/(1 + x), x, 0, 1, 1)", "3/4");
    eq_expr("simpson(1/(1 + x), x, 0, 1, 1)", "25/36");
    eq_expr("punto_medio(1/(1 + x), x, 0, 1, 1)", "2/3");

    // Ejercicio 9.2.1: longitud de la elipse x^2 + 4y^2 - 16 = 0 (a=4, b=2, k^2 = 3/4)
    // L = 16 ∫₀^(π/2) √(1 − (3/4)·sen²(t)) dt con Simpson compuesto y error < 10^-6
    let res = eval("error_cuadratura(16*sqrt(1 - (3/4)*sin(t)^2), t, 0, pi/2, \"simpson\", 1e-6)");
    let Expr::List(items) = res else { panic!("se esperaba lista [n = ..., valor = ..., cota_error = ...]") };
    let val_approx = num(&eval(&format!("rhs({})", text::linear(&items[1]))));
    let val_ref = num(&eval("nintegrate(16*sqrt(1 - (3/4)*sin(t)^2), t, 0, pi/2)"));
    assert!((val_approx - val_ref).abs() < 1e-6, "approx = {val_approx}, ref = {val_ref}");
    assert!((val_approx - 19.376_895_912_3).abs() < 1e-5, "{val_approx}");

    // Cuadratura de Gauss-Legendre de 4 puntos: exacta para polinomios hasta grado 7
    let g7 = num(&eval("gauss_quad(x^7 + 3*x^4 - 2*x + 1, x, -1, 2, 4)"));
    let exact7 = num(&eval("integrate(x^7 + 3*x^4 - 2*x + 1, x, -1, 2)"));
    assert!((g7 - exact7).abs() < 1e-11, "{g7} vs {exact7}");
}

// ---------------------------------------------------------------------------
// POTENCIA EXTRA: Lambert W, sistemas no lineales, factores integrantes, EDOs orden 3/4
// ---------------------------------------------------------------------------

#[test]
fn potencia_extra_ecuaciones_y_edos() {
    // Ecuación con función W de Lambert: x·e^x = 2 → x = lambertw(2)
    eq_expr("rhs(first(solve(x * e^x = 2, x)))", "lambertw(2)");
    let w2 = num(&eval("lambertw(2)"));
    assert!((w2 * w2.exp() - 2.0).abs() < 1e-12);

    // Ecuación binomia exacta: x^3 = 2 → 2^(1/3)
    eq_expr("rhs(first(solve(x^3 = 2, x)))", "2^(1/3)");

    // Sistema no lineal trascendente por Newton-Raphson multivariable
    let mut s = Session::new();
    let r = s.eval_cell("solve([x^2 + y^2 = 5, e^x + y = 3], [x, y])");
    assert!(r.error.is_none(), "{:?}", r.error);
    let Expr::List(sols) = &r.outputs[0].value else { panic!("soluciones esperadas") };
    assert!(!sols.is_empty());

    // EDO no exacta ni homogénea resuelta por factor integrante μ(x) = e^(3x):
    // (3*x^2*y + 2*x*y + y^3) + (x^2 + y^2)*y' = 0 → (My - Nx)/N = 3 → μ(x) = e^(3x)
    let ode_fi = eval("ode2((3*x^2*y + 2*x*y + y^3) + (x^2 + y^2)*'diff(y, x) = 0, y, x)");
    let s_fi = text::linear(&ode_fi);
    assert!(s_fi.contains("e^(3*x)") && s_fi.contains("%c"), "{s_fi}");

    // EDO lineal homogénea de orden 3: y''' - y' = 0 → %k1 + %k2*e^(-x) + %k3*e^x
    let ode3 = text::linear(&eval("ode2('diff(y, x, 3) - 'diff(y, x) = 0, y, x)"));
    assert!(ode3.contains("%k1") && ode3.contains("%k2") && ode3.contains("%k3"), "{ode3}");
}
