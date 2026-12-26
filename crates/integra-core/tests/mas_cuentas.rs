//! Cuentas de nivel avanzado que quedaban sin calcular en la sonda del 12-12-2026 (589 cuentas)
//! y que ahora salen: integrales definidas clásicas (`definidas.rs`), sumas de polinomio por
//! geométrica, límites con potencias de exponente variable y con Stirling desplazado, ecuaciones
//! diferenciales (Riccati, argumento lineal, reducción de orden, orden 3 no homogénea), Laplace,
//! raíces complejas y matrices no diagonalizables.

use integra_core::{eval::Session, expr::Expr, numeric, text};

fn eval(code: &str) -> Expr {
    let mut s = Session::new();
    let r = s.eval_cell(code);
    assert!(r.error.is_none(), "Error en «{code}»: {:?}", r.error);
    r.outputs.last().unwrap_or_else(|| panic!("Sin resultado en «{code}»")).value.clone()
}

fn lin(code: &str) -> String {
    text::linear(&eval(code))
}

fn num(code: &str) -> f64 {
    let v = eval(code);
    numeric::approx(&v).unwrap_or_else(|| panic!("No numérico en «{code}»: {}", text::linear(&v)))
}

/// El resultado es exacto (ni decimales ni la cuenta pendiente) y vale lo esperado.
fn exacta(code: &str, expected: &str) {
    let shown = lin(code);
    let head = code.split('(').next().unwrap();
    assert!(!shown.starts_with(&format!("{head}(")) && !shown.contains('.'), "«{code}» no sale exacta: {shown}");
    let (g, e) = (num(code), num(expected));
    assert!((g - e).abs() < 1e-9 * (1.0 + e.abs()), "«{code}»: esperaba {expected} ≈ {e}, sale {shown} ≈ {g}");
}

/// Dos expresiones en x valen lo mismo en varios puntos.
fn igual_en_x(code: &str, expected: &str) {
    for t in ["1/5", "-3/10", "1/2"] {
        let d = num(&format!("subst(x = {t}, ({code}) - ({expected}))"));
        assert!(d.abs() < 1e-10, "«{code}» no coincide con {expected} en x = {t} (diferencia {d}): {}", lin(code));
    }
}

#[test]
fn integrales_definidas_clasicas() {
    exacta("integrate(log(x)^4, x, 0, 1)", "24");
    exacta("integrate(x^2*log(x)^3 + sqrt(x)*log(x), x, 0, 1)", "-14/27");
    exacta("integrate(e^(-x^2)*cos(2*x), x, minf, inf)", "sqrt(pi)/e");
    exacta("integrate(e^(-3*x^2)*cos(4*x), x, 0, inf)", "sqrt(pi/3)*e^(-4/3)/2");
    exacta("integrate(e^(-x)*sin(x)/x, x, 0, inf)", "pi/4");
    exacta("integrate(log(x)/(x^2 + 4), x, 0, inf)", "pi*log(2)/4");
    exacta("integrate(log(x)/(1 + x^2)^2, x, 0, inf)", "-pi/4");
    exacta("integrate(log(x)^2/(1 + x^2), x, 0, inf)", "pi^3/8");
    exacta("integrate(log(1 + x^2)/(1 + x^2), x, 0, inf)", "pi*log(2)");
    exacta("integrate(sqrt(tan(x)), x, 0, pi/2)", "pi/sqrt(2)");
    exacta("integrate(x/sinh(x), x, 0, inf)", "pi^2/4");
    exacta("integrate(x^3/sinh(2*x), x, 0, inf)", "pi^4/128");
    exacta("integrate(x^(1/3)/(1 + x)^2, x, 0, inf)", "2*pi/(3*sqrt(3))");
    exacta("integrate(sqrt(x)/(x + 4)^3, x, 0, inf)", "pi/64");
    // Racional par de grado alto: antes no acababa.
    exacta("integrate(1/(x^8 + 1), x, minf, inf)", "pi/(4*sin(pi/8))");
    exacta("integrate(x^6/(x^8 + 1), x, minf, inf)", "pi/(4*sin(pi/8))");
}

#[test]
fn polinomios_trigonometricos_entre_potencias() {
    exacta("integrate((1 - cos(x))/x^2, x, 0, inf)", "pi/2");
    exacta("integrate(sin(x)^3/x^3, x, 0, inf)", "3*pi/8");
    exacta("integrate(sin(x)^4/x^4, x, 0, inf)", "pi/3");
    exacta("integrate(sin(x)^3/x^3, x, minf, inf)", "3*pi/4");
    exacta("integrate(sin(x)^2*sin(2*x)/x^3, x, 0, inf)", "pi/2");
    // Las de siempre siguen igual.
    exacta("integrate(sin(x)/x, x, 0, inf)", "pi/2");
    exacta("integrate(sin(x)^2/x^2, x, 0, inf)", "pi/2");
    // No se anula bastante en 0: diverge y no puede salir un número exacto.
    assert!(lin("integrate(cos(x)/x^2, x, 0, inf)").starts_with("integrate(") || lin("integrate(cos(x)/x^2, x, 0, inf)") == "inf");
}

#[test]
fn periodo_entero_por_residuos() {
    exacta("integrate(cos(2*t)/(5 - 4*cos(t)), t, 0, 2*pi)", "pi/6");
    exacta("integrate(cos(3*t)/(5 - 4*cos(t)), t, -pi, pi)", "pi/12");
    exacta("integrate(sin(x)^2/(5 + 4*cos(x)), x, 0, 2*pi)", "pi/4");
    exacta("integrate(1/(sin(x)^4 + cos(x)^4), x, 0, 2*pi)", "2*sqrt(2)*pi");
    exacta("integrate(1/(2 + sin(x)^2*cos(x)^2), x, 0, 2*pi)", "2*sqrt(2)*pi/3");
    // Residuo en un polo simple con raíces: antes no acababa nunca.
    assert_eq!(lin("residuo(1/(i*z*((z + 1/z)/8 + 3/4)), z, 2*sqrt(2) - 3)"), "-sqrt(2)*i");
    assert_eq!(lin("residuo(z/(z^4 + 1), z, (1 + i)/sqrt(2))"), "-i/4");
    // Singularidad esencial: Σ 1/(n!·(n + 1)!) = I₁(2).
    assert_eq!(lin("residuo(e^(z + 1/z), z, 0)"), "bessel_i(1, 2)");
    // Entera en 1/z: el coeficiente de 1/z (antes daba 0).
    assert_eq!(lin("residuo(e^(sin(1/z)), z, 0)"), "1");
    // Las que no se saben o no tienen residuo (polos que se acumulan): error, no un número
    // equivocado.
    for src in ["residuo(tan(1/z), z, 0)", "residuo(e^(1/z)/(1 - z), z, 0)"] {
        assert!(Session::new().eval_cell(src).error.is_some(), "{src}");
    }
}

#[test]
fn sumas() {
    assert_eq!(lin("sum(k*2^k, k, 1, n)"), "2^(n + 1)*(n - 1) + 2");
    assert_eq!(lin("sum(k*2^k, k, 1, 10)"), "18434");
    for n in [1, 4, 7] {
        let closed = num(&format!("subst(n = {n}, sum(k^2*3^k, k, 0, n))"));
        let direct = num(&format!("sum(k^2*3^k, k, 0, {n})"));
        assert!((closed - direct).abs() < 1e-9 * direct.abs(), "Σ k²·3ᵏ hasta {n}: {closed} y {direct}");
    }
    assert_eq!(lin("sum(x^n/n, n, 1, inf)"), "-log(1 - x)");
    igual_en_x("sum(n*x^n, n, 1, inf)", "x/(1 - x)^2");
    igual_en_x("sum(n^2*x^n, n, 0, inf)", "x*(1 + x)/(1 - x)^3");
    exacta("sum(1/(n^2 + 1), n, 1, inf)", "(pi*cosh(pi)/sinh(pi) - 1)/2");
    exacta("sum(1/(n^2 + 4), n, 0, inf)", "(2*pi*cosh(2*pi)/sinh(2*pi) - 1)/8 + 1/4");
    // Las numéricas de antes no cambian.
    assert_eq!(lin("sum(n^2/2^n, n, 1, inf)"), "6");
}

#[test]
fn limites() {
    assert_eq!(lin("limit((1 + 1/n)^(n^2)*e^(-n), n, inf)"), "1/sqrt(e)");
    assert_eq!(lin("limit(x^x, x, 0)"), "1");
    assert_eq!(lin("limit((x^2/2)^(x^e), x, 0)"), "1");
    assert_eq!(lin("limit(x^pi*log(x^2), x, 0)"), "0");
    assert_eq!(lin("limit(sqrt(n)*binomial(2*n, n)/4^n, n, inf)"), "1/sqrt(pi)");
    assert_eq!(lin("limit(gamma(n + 1/2)/(gamma(n)*sqrt(n)), n, inf)"), "1");
    assert_eq!(lin("limit((n + 1)!/(n!*n), n, inf)"), "1");
    assert_eq!(lin("limit(harmonic(n) - log(n), n, inf)"), "gamma_euler");
    assert_eq!(lin("limit(n*(harmonic(n) - log(n) - %gamma), n, inf)"), "1/2");
    assert_eq!(lin("limit(cos(x)^(1/x^2), x, 0)"), "1/sqrt(e)");
    // z·e^(1/z) no tiene límite en 0 (∞ por la derecha, 0 por la izquierda).
    assert!(lin("limit(z*e^(1/z), z, 0)").starts_with("limit("));
    assert_eq!(lin("limit(1/x, x, 0)"), "und");
    assert_eq!(lin("harmonic(6)"), "49/20");
}

#[test]
fn primitivas_y_series() {
    assert_eq!(lin("integrate(log(x)/x^2, x)"), "(-log(x) - 1)/x");
    let d = num("subst(x = 7/3, diff(integrate(sqrt(x)*log(x)^2, x), x) - sqrt(x)*log(x)^2)");
    assert!(d.abs() < 1e-10, "∫ √x·ln²x: {d}");
    assert_eq!(lin("taylor(lambertw(x), x, 0, 5)"), "(125*x^5)/24 - (8*x^4)/3 + (3*x^3)/2 - x^2 + x + ...");
    assert_eq!(lin("solve(z^3 = 8*i, z)"), "[z = sqrt(3) + i, z = -sqrt(3) + i, z = -2*i]");
    assert_eq!(lin("solve(z^3 = 8, z)"), "[z = 2, z = -1 - sqrt(3)*i, z = -1 + sqrt(3)*i]");
}

#[test]
fn ecuaciones_diferenciales() {
    assert_eq!(lin("ode2('diff(y, x) = (x + y)^2, y, x)"), "y = -x + tan(%c + x)");
    assert_eq!(lin("ode2('diff(y, x) = cos(x + y), y, x)"), "y = -x + 2*atan(%c + x)");
    assert_eq!(lin("ode2('diff(y, x) + y^2 = 2/x^2, y, x)"), "y = x^2/(x^3/3 + %c) - 1/x");
    assert_eq!(lin("ode2(x*'diff(y, x) + y = y^2*log(x), y, x)"), "y = 1/(%c*x + log(x) + 1)");
    assert_eq!(lin("ode2('diff(y, x, 3) - 3*'diff(y, x, 2) + 3*'diff(y, x) - y = e^x, y, x)"), "y = e^x*%k3*x^2 + (e^x*x^3)/6 + e^x*%k2*x + e^x*%k1");
    assert_eq!(lin("ode2('diff(y, x, 3) - 6*'diff(y, x, 2) + 11*'diff(y, x) - 6*y = x, y, x)"), "y = e^x*%k1 + e^(2*x)*%k2 + e^(3*x)*%k3 - x/6 - 11/36");
    assert_eq!(lin("ode2(x^2*'diff(y, x, 2) + x*'diff(y, x) + (x^2 - 1/4)*y = 0, y, x)"), "y = (%k2*cos(x))/sqrt(x) + (%k1*sin(x))/sqrt(x)");
    assert_eq!(lin("ode2(x*'diff(y, x, 2) - (x + 1)*'diff(y, x) + y = 0, y, x)"), "y = %k2*(x + 1) + e^x*%k1");
    // Legendre de orden 1: x y la segunda solución por reducción de orden. Se comprueba
    // sustituyendo en la ecuación.
    let sol = lin("ode2((1 - x^2)*'diff(y, x, 2) - 2*x*'diff(y, x) + 2*y = 0, y, x)");
    let rhs = sol.strip_prefix("y = ").unwrap_or_else(|| panic!("Legendre: {sol}"));
    let res = num(&format!("subst([x = 3, %k1 = 2, %k2 = 5], (1 - x^2)*diff({rhs}, x, 2) - 2*x*diff({rhs}, x) + 2*({rhs}))"));
    assert!(res.abs() < 1e-9, "Legendre: residuo {res} con {sol}");
    // Las de siempre siguen igual.
    assert_eq!(lin("ode2('diff(y, x, 2) + y = x, y, x)"), "y = %k1*cos(x) + %k2*sin(x) + x");
}

#[test]
fn laplace_y_matrices() {
    assert_eq!(lin("laplace(sin(t)/t, t, s)"), "pi/2 - atan(s)");
    assert_eq!(lin("laplace(sinh(a*t)*sin(a*t), t, s)"), "(2*a^2*s)/(4*a^4 + s^4)");
    assert_eq!(lin("ilt(1/sqrt(s), s, t)"), "1/(sqrt(pi)*sqrt(t))");
    assert!(lin("laplace(cos(t)/t, t, s)").starts_with("laplace("));
    assert_eq!(lin("expm(matrix([0, -1, 0], [1, 0, 0], [0, 0, 0])*t)"), "matrix([cos(t), -sin(t), 0], [sin(t), cos(t), 0], [0, 0, 1])");
    assert_eq!(lin("expm(matrix([2, 1, 0], [0, 2, 1], [0, 0, 2])*t)"), "matrix([e^(2*t), e^(2*t)*t, (e^(2*t)*t^2)/2], [0, e^(2*t), e^(2*t)*t], [0, 0, e^(2*t)])");
    assert_eq!(lin("sistema_edo(matrix([2, 1, 0], [0, 2, 1], [0, 0, 2]), t, [1, 1, 1])"), "[(e^(2*t)*t^2)/2 + e^(2*t)*t + e^(2*t), e^(2*t)*t + e^(2*t), e^(2*t)]");
    assert_eq!(lin("mat_pow_sym(matrix([2, 1], [0, 2]), n)"), "matrix([2^n, 2^(n - 1)*n], [0, 2^n])");
    assert_eq!(lin("mat_pow_sym(matrix([1, 1, 0], [0, 1, 1], [0, 0, 1]), n)"), "matrix([1, n, n^2/2 - n/2], [0, 1, n], [0, 0, 1])");
    assert_eq!(lin("mat_pow_sym(matrix([2, 1], [1, 2]), n)"), "matrix([3^n/2 + 1/2, 3^n/2 - 1/2], [3^n/2 - 1/2, 3^n/2 + 1/2])");
}
