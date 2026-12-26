//! Batería de pruebas de nivel profesional (Fase 3):
//! Análisis complejo y teorema de los residuos, polinomios ortogonales, números especiales,
//! programación lineal exacta (Simplex), Nelder-Mead, cálculo vectorial de superficies,
//! recurrencias simbólicas (Binet/Hanói), álgebra lineal de élite y distribuciones de probabilidad.

use integra_core::{eval::Session, expr::Expr, numeric, text};

fn eval(code: &str) -> Expr {
    let mut s = Session::new();
    let r = s.eval_cell(code);
    assert!(r.error.is_none(), "Error en «{code}»: {:?}", r.error);
    r.outputs
        .last()
        .unwrap_or_else(|| panic!("Sin resultado en «{code}»"))
        .value
        .clone()
}

fn eval_num(code: &str) -> f64 {
    let v = eval(code);
    numeric::approx(&v).unwrap_or_else(|| panic!("No numérico en «{code}»: {}", text::linear(&v)))
}

fn assert_close(code: &str, expected: f64, tol: f64) {
    let got = eval_num(code);
    assert!(
        (got - expected).abs() < tol,
        "«{code}»: esperaba {expected}, obtuve {got} (diff = {})",
        (got - expected).abs()
    );
}

#[test]
fn analisis_complejo_residuos_y_jordan() {
    // Residuos en polos simples, múltiples y singularidades esenciales
    assert_eq!(eval("residuo(1/(z - 1), z, 1)"), Expr::int(1));
    assert_eq!(eval("residuo(e^z / z^4, z, 0)"), eval("1/6"));
    assert_eq!(eval("residuo(1/sin(z), z, 0)"), Expr::int(1));
    assert_eq!(eval("residuo(1/sin(z), z, pi)"), Expr::int(-1));
    assert_eq!(eval("residuo(e^(1/z), z, 0)"), Expr::int(1));
    assert_eq!(eval("residuo(z^2 * sin(1/z), z, 0)"), eval("-1/6"));
    assert_eq!(eval("residuo(1/(z^2 + 1), z, i)"), eval("-i/2"));
    assert_eq!(eval("residuo(1/(z^2 + 1)^3, z, i)"), eval("-3*i/16"));

    // Polos y multiplicidades
    let ps = eval("polos(1/((z - 1)^2*(z + 2)), z)");
    let s_ps = text::linear(&ps);
    assert!(s_ps.contains("[1, 2]") && s_ps.contains("[-2, 1]"), "Polos inesperados: {s_ps}");

    // Serie de Laurent con potencias negativas: 1/sin(z) = 1/z + z/6 + 7*z^3/360
    let lau = eval("laurent(1/sin(z), z, 0, 3)");
    assert_eq!(
        eval(&format!("ratsimp(({}) - (1/z + z/6 + 7*z^3/360))", text::linear(&lau))),
        Expr::int(0)
    );

    // Integrales impropias exactas por teorema de los residuos
    let r1 = eval("integrate(1/(x^4 + 1), x, minf, inf)");
    assert!(text::linear(&r1).contains("pi"), "Esperaba forma exacta con pi, obtuve {}", text::linear(&r1));
    assert_close("integrate(1/(x^4 + 1), x, minf, inf)", std::f64::consts::PI / 2.0_f64.sqrt(), 1e-11);

    let r2 = eval("integrate(1/(x^6 + 1), x, minf, inf)");
    assert_eq!(eval(&format!("ratsimp(({}) - 2*pi/3)", text::linear(&r2))), Expr::int(0));

    let r3 = eval("integrate(1/(x^2 + 1)^3, x, minf, inf)");
    assert_eq!(eval(&format!("ratsimp(({}) - 3*pi/8)", text::linear(&r3))), Expr::int(0));

    // Lema de Jordan: integrales de Fourier exactas
    let j1 = eval("integrate(cos(x)/(x^2 + 1), x, minf, inf)");
    assert!(text::linear(&j1).contains("pi"), "Esperaba pi/e, obtuve {}", text::linear(&j1));
    assert_close("integrate(cos(x)/(x^2 + 1), x, minf, inf)", std::f64::consts::PI / std::f64::consts::E, 1e-11);

    assert_close(
        "integrate(cos(2*x)/(x^2 + 9), x, 0, inf)",
        std::f64::consts::PI / (6.0 * (-6.0_f64).exp().recip()),
        1e-11,
    );
    assert_close(
        "integrate(x*sin(x)/(x^2 + 4), x, minf, inf)",
        std::f64::consts::PI / std::f64::consts::E.powi(2),
        1e-11,
    );
}

#[test]
fn polinomios_ortogonales_numeros_y_digamma() {
    // Legendre y ortogonalidad exacta
    assert_eq!(eval("ratsimp(legendre_p(4, x) - (35*x^4 - 30*x^2 + 3)/8)"), Expr::int(0));
    assert_eq!(eval("integrate(legendre_p(2, x)*legendre_p(3, x), x, -1, 1)"), Expr::int(0));
    assert_eq!(eval("integrate(legendre_p(3, x)^2, x, -1, 1)"), eval("2/7"));

    // Chebyshev, Hermite, Laguerre
    assert_eq!(eval("ratsimp(chebyshev_t(4, x) - (8*x^4 - 8*x^2 + 1))"), Expr::int(0));
    assert_eq!(eval("ratsimp(chebyshev_u(3, x) - (8*x^3 - 4*x))"), Expr::int(0));
    assert_eq!(eval("ratsimp(hermite_h(4, x) - (16*x^4 - 48*x^2 + 12))"), Expr::int(0));
    assert_eq!(eval("ratsimp(laguerre_l(3, x) - (-x^3 + 9*x^2 - 18*x + 6)/6)"), Expr::int(0));

    // Números especiales exactos
    assert_eq!(eval("bernoulli(12)"), eval("-691/2730"));
    assert_eq!(eval("harmonic(4)"), eval("25/12"));
    assert_eq!(eval("harmonic(3, 2)"), eval("49/36"));
    assert_eq!(eval("catalan(10)"), Expr::int(16796));
    assert_eq!(eval("stirling2(5, 3)"), Expr::int(25));
    assert_eq!(eval("partitions(100)"), Expr::int(190_569_292));

    // Digamma y constante de Euler-Mascheroni %gamma
    assert_eq!(eval("digamma(1)"), eval("-%gamma"));
    assert_eq!(eval("digamma(3)"), eval("3/2 - %gamma"));
    assert_close("digamma(1)", -std::f64::consts::EULER_GAMMA, 1e-12);
    assert_close("digamma(0.5)", -1.963_510_026_021_423_5, 1e-12);
    assert_eq!(eval("diff(gamma(x), x)"), eval("gamma(x)*digamma(x)"));
}

#[test]
fn optimizacion_exacta_nelder_mead_y_superficies() {
    // Programación lineal exacta (Simplex): max 3x + 2y s.a. x+y <= 4, 2x+y <= 6, x,y >= 0 → opt 10 en [2, 2]
    assert_eq!(eval("linprog([3, 2], matrix([1, 1], [2, 1]), [4, 6])"), eval("[10, [2, 2]]"));

    // Simplex en dos fases (con restricción >= escrita con b < 0: x + 2y >= 4, x + y <= 5, max 2x + 3y → 15 en [0, 5])
    assert_eq!(eval("linprog([2, 3], matrix([1, 1], [-1, -2]), [5, -4])"), eval("[15, [0, 5]]"));

    // Minimización no lineal de la función banana de Rosenbrock con Nelder-Mead
    let ros = eval("minimizar((1 - x)^2 + 100*(y - x^2)^2, [x, y], [0, 0])");
    let Expr::List(parts) = ros else { panic!("Esperaba [val, [x, y]]") };
    let val = numeric::approx(&parts[0]).unwrap();
    let Expr::List(pt) = &parts[1] else { panic!("Esperaba punto") };
    let px = numeric::approx(&pt[0]).unwrap();
    let py = numeric::approx(&pt[1]).unwrap();
    assert!(val < 1e-9 && (px - 1.0).abs() < 1e-4 && (py - 1.0).abs() < 1e-4, "Rosenbrock: val={val}, pt=({px}, {py})");

    // Jacobiana (coordenadas polares: det J = r) y Hessiana
    assert_eq!(eval("trigsimp(determinant(jacobiana([r*cos(t), r*sin(t)], [r, t])))"), Expr::sym("r"));
    let h = eval("hessiana(x^3 + y^3 - 3*x*y, [x, y])");
    assert_eq!(h, eval("matrix([6*x, -3], [-3, 6*y])"));

    // Integral de superficie escalar: área de la esfera unidad = 4π
    let area = eval("integral_superficie(1, [x, y, z], [sin(u)*cos(v), sin(u)*sin(v), cos(u)], u, 0, pi, v, 0, 2*pi)");
    assert_close(&text::linear(&area), 4.0 * std::f64::consts::PI, 1e-10);

    // Flujo vectorial (Teorema de Gauss): ∬_S (x, y, z)·dS sobre la esfera unidad = 4π
    let flux = eval("integral_superficie([x, y, z], [x, y, z], [sin(u)*cos(v), sin(u)*sin(v), cos(u)], u, 0, pi, v, 0, 2*pi)");
    assert_close(&text::linear(&flux), 4.0 * std::f64::consts::PI, 1e-10);
}

#[test]
fn recurrencias_y_algebra_lineal_elite() {
    // Fórmula de Binet exacta para Fibonacci: a(n+2) = a(n+1) + a(n), a(0)=0, a(1)=1
    let fib_f = eval("rsolve(a(n+2) = a(n+1) + a(n), a(n), [a(0)=0, a(1)=1])");
    assert_close(&format!("subst(n = 10, {})", text::linear(&fib_f)), 55.0, 1e-9);
    assert_close(&format!("subst(n = 15, {})", text::linear(&fib_f)), 610.0, 1e-8);

    // Torres de Hanói: a(n+1) = 2*a(n) + 1, a(0) = 0 → 2^n − 1
    let hanoi = eval("rsolve(a(n+1) = 2*a(n) + 1, a(n), [a(0)=0])");
    assert_eq!(eval(&format!("ratsimp(({}) - (2^n - 1))", text::linear(&hanoi))), Expr::int(0));

    // Raíz característica doble: a(n+2) - 4*a(n+1) + 4*a(n) = 0, a(0)=1, a(1)=4 → (1 + n)*2^n
    let dbl = eval("rsolve(a(n+2) - 4*a(n+1) + 4*a(n) = 0, a(n), [a(0)=1, a(1)=4])");
    assert_close(&format!("subst(n = 5, {})", text::linear(&dbl)), 6.0 * 32.0, 1e-10);

    // Raíces complejas conjugadas: a(n+2) + a(n) = 0, a(0)=1, a(1)=0 → cos(n*pi/2)
    let osc = eval("rsolve(a(n+2) + a(n) = 0, a(n), [a(0)=1, a(1)=0])");
    assert_close(&format!("subst(n = 4, {})", text::linear(&osc)), 1.0, 1e-10);
    assert_close(&format!("subst(n = 2, {})", text::linear(&osc)), -1.0, 1e-10);

    // Polinomio mínimo exacto: diag(2, 2, 3) tiene mínimo x² − 5x + 6 (grado 2 < 3)
    assert_eq!(
        eval("ratsimp(polinomio_minimo(matrix([2, 0, 0], [0, 2, 0], [0, 0, 3]), x) - (x^2 - 5*x + 6))"),
        Expr::int(0)
    );

    // Mínimos cuadrados exactos
    assert_eq!(eval("minimos_cuadrados(matrix([1, 0], [1, 1], [1, 2]), [1, 2, 4])"), eval("[5/6, 3/2]"));

    // Producto de Kronecker
    assert_eq!(
        eval("kron(ident(2), matrix([1, 2], [3, 4]))"),
        eval("matrix([1, 2, 0, 0], [3, 4, 0, 0], [0, 0, 1, 2], [0, 0, 3, 4])")
    );

    // Potencia simbólica cerrada A^n verificada en n = 4
    let mpow = eval("A: matrix([2, 1], [1, 2])$ P: potencia_simbolica(A, n)$ subst(n = 4, P) - A^^4");
    assert_eq!(mpow, eval("matrix([0, 0], [0, 0])"));
}

#[test]
fn distribuciones_de_probabilidad() {
    // Binomial exacta y acumulada
    assert_eq!(eval("binomial_pmf(2, 4, 1/2)"), eval("3/8"));
    assert_close("binomial_cdf(5, 10, 0.5)", 638.0 / 1024.0, 1e-12);

    // Poisson
    let e2 = (-2.0_f64).exp();
    assert_close("poisson_pmf(3, 2)", 8.0 * e2 / 6.0, 1e-12);
    assert_close("poisson_cdf(2, 2)", 5.0 * e2, 1e-12);

    // Chi-cuadrado (valor crítico clásico χ²_{0.95, 1} ≈ 3.841459)
    assert_close("chi2_cdf(3.841458820694124, 1)", 0.95, 1e-10);

    // t de Student (valor crítico clásico t_{0.975, 10} ≈ 2.228139)
    assert_close("student_t_cdf(0, 10)", 0.5, 1e-12);
    assert_close("student_t_cdf(2.2281388519649385, 10)", 0.975, 1e-10);
}
