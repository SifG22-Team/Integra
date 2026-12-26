//! Batería de pruebas de potencia avanzada: cálculo multivariable, álgebra lineal
//! y polinómica, funciones especiales, integrales célebres, desanidamiento de
//! radicales, Cardano/Viète, sistemas de EDOs, teoría de números, FFT y estadística.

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
fn radicales_anidados_y_cardano() {
    // Desanidamiento automático de radicales: √(5 + 2√6) = √3 + √2
    let r1 = eval("sqrt(5 + 2*sqrt(6))");
    let s1 = text::linear(&r1);
    assert!(s1.contains("sqrt(2)") && s1.contains("sqrt(3)"), "Esperaba sqrt(2)+sqrt(3), obtuve {s1}");
    assert_close("sqrt(5 + 2*sqrt(6))", 2.0_f64.sqrt() + 3.0_f64.sqrt(), 1e-12);

    // √(7 - 4√3) = 2 - √3
    let r2 = eval("sqrt(7 - 4*sqrt(3))");
    assert_close("sqrt(7 - 4*sqrt(3))", 2.0 - 3.0_f64.sqrt(), 1e-12);
    assert!(!text::linear(&r2).contains("sqrt(7"), "Debería desanidar √(7-4√3), obtuve {}", text::linear(&r2));

    // Ecuación bicuadrática cuyas soluciones producen radicales anidados: x⁴ − 10x² + 1 = 0 → ±(√3 ± √2)
    let r3 = eval("solve(x^4 - 10*x^2 + 1 = 0, x)");
    let s3 = text::linear(&r3);
    assert!(s3.contains("sqrt(2)") && s3.contains("sqrt(3)"), "Esperaba soluciones desanidadas, obtuve {s3}");

    // Fórmula de Cardano (caso real único: x³ − 2x − 5 = 0)
    let c1 = eval("cardano(x^3 - 2*x - 5 = 0, x)");
    let Expr::List(sols1) = c1 else { panic!("Esperaba lista de soluciones") };
    assert!(!sols1.is_empty());
    let root1 = match &sols1[0] {
        Expr::Rel(_, _, rhs) => numeric::approx(rhs).expect("raíz real"),
        _ => panic!("Esperaba ecuación x = ..."),
    };
    assert!((root1.powi(3) - 2.0 * root1 - 5.0).abs() < 1e-10);

    // Casus irreducibilis de Viète (3 raíces reales exactas con cos): x³ − 3x + 1 = 0
    let c2 = eval("cardano(x^3 - 3*x + 1 = 0, x)");
    let Expr::List(sols2) = c2 else { panic!("Esperaba 3 soluciones") };
    assert_eq!(sols2.len(), 3, "Esperaba 3 raíces reales exactas, obtuve {}", text::linear(&Expr::List(sols2)));
    for eq in &sols2 {
        let Expr::Rel(_, _, rhs) = eq else { panic!("Esperaba x = ...") };
        let v = numeric::approx(rhs).expect("raíz numérica");
        assert!((v.powi(3) - 3.0 * v + 1.0).abs() < 1e-10, "Raíz inválida: {v}");
    }
}

#[test]
fn funciones_especiales_e_integrales_celebres() {
    // Integrales elípticas completas K(k) y E(k)
    assert_close("elliptic_k(0)", std::f64::consts::FRAC_PI_2, 1e-12);
    assert_close("elliptic_e(0)", std::f64::consts::FRAC_PI_2, 1e-12);
    assert_close("elliptic_e(1)", 1.0, 1e-12);
    assert_close("elliptic_k(0.5)", 1.685_750_354_812_596, 1e-11);
    assert_close("elliptic_e(0.5)", 1.467_462_209_339_427, 1e-11);

    // Dilogaritmo Li₂(x)
    assert_eq!(eval("dilog(0)"), Expr::int(0));
    assert_close("dilog(1)", std::f64::consts::PI.powi(2) / 6.0, 1e-12);
    assert_close("dilog(-1)", -std::f64::consts::PI.powi(2) / 12.0, 1e-12);
    assert_close("dilog(1/2)", std::f64::consts::PI.powi(2) / 12.0 - 0.5 * 2.0_f64.ln().powi(2), 1e-12);
    assert_close("dilog(0.25)", 0.267_652_639_082_732_6, 1e-10);
    // Derivada del dilogaritmo: d/dx Li₂(x) = -ln(1 - x)/x
    assert_close("subst(x = 0.5, diff(dilog(x), x))", -(0.5_f64.ln()) / 0.5, 1e-12);

    // Ley de Stefan-Boltzmann (Bose-Einstein p=3): ∫₀^∞ x³/(e^x - 1) dx = π⁴/15
    let sb = eval("integrate(x^3/(e^x - 1), x, 0, inf)");
    assert!(text::linear(&sb).contains("pi"), "Esperaba forma exacta con pi, obtuve {}", text::linear(&sb));
    assert_close("integrate(x^3/(e^x - 1), x, 0, inf)", std::f64::consts::PI.powi(4) / 15.0, 1e-10);

    // Bose-Einstein p=1: ∫₀^∞ x/(e^x - 1) dx = π²/6
    assert_close("integrate(x/(e^x - 1), x, 0, inf)", std::f64::consts::PI.powi(2) / 6.0, 1e-10);

    // Fermi-Dirac p=1: ∫₀^∞ x/(e^x + 1) dx = π²/12
    assert_close("integrate(x/(e^x + 1), x, 0, inf)", std::f64::consts::PI.powi(2) / 12.0, 1e-10);

    // Integral log-seno de Euler: ∫₀^(π/2) ln(sin(x)) dx = -π/2 · ln(2)
    let eu = eval("integrate(log(sin(x)), x, 0, pi/2)");
    assert!(text::linear(&eu).contains("pi") && text::linear(&eu).contains("log(2)"), "Esperaba -pi*log(2)/2, obtuve {}", text::linear(&eu));
    assert_close("integrate(log(sin(x)), x, 0, pi/2)", -std::f64::consts::FRAC_PI_2 * 2.0_f64.ln(), 1e-12);

    // Integral de Serret: ∫₀^1 ln(1 + x)/(1 + x²) dx = π/8 · ln(2)
    let ser = eval("integrate(log(1 + x)/(1 + x^2), x, 0, 1)");
    assert!(text::linear(&ser).contains("pi") && text::linear(&ser).contains("log(2)"), "Esperaba pi*log(2)/8, obtuve {}", text::linear(&ser));
    assert_close("integrate(log(1 + x)/(1 + x^2), x, 0, 1)", std::f64::consts::PI * 2.0_f64.ln() / 8.0, 1e-12);

    // Integral de Basilea: ∫₀^1 ln(x)/(1 - x) dx = -π²/6
    assert_close("integrate(log(x)/(1 - x), x, 0, 1)", -std::f64::consts::PI.powi(2) / 6.0, 1e-12);

    // Integral de Wallis: ∫₀^(π/2) sin(x)^6 cos(x)^4 dx = 3π/512
    let wal = eval("integrate(sin(x)^6*cos(x)^4, x, 0, pi/2)");
    assert_eq!(text::linear(&wal), "(3*pi)/512");
}

#[test]
fn calculo_multivariable() {
    // Integral doble simbólica sobre región triangular: ∫₀¹ ∫₀ˣ x·y dy dx = 1/8
    assert_eq!(eval("integral_doble(x*y, x, 0, 1, y, 0, x)"), eval("1/8"));

    // Integral gaussiana 2D exacta: ∫∫ e^(-x² - y²) = π
    assert_close("integral_doble(e^(-x^2 - y^2), x, minf, inf, y, minf, inf)", std::f64::consts::PI, 1e-10);

    // Integral triple exacta: ∫₀¹ ∫₀¹ ∫₀¹ x·y·z dz dy dx = 1/8
    assert_eq!(eval("integral_triple(x*y*z, x, 0, 1, y, 0, 1, z, 0, 1)"), eval("1/8"));

    // Extremos en 2 variables con Hessiana: f(x, y) = x³ + y³ − 3xy → silla en (0,0), mín local en (1,1)
    let ext = eval("extrema(x^3 + y^3 - 3*x*y, [x, y])");
    let s_ext = text::linear(&ext);
    assert!(s_ext.contains("punto de silla"), "Esperaba punto de silla en (0,0), obtuve {s_ext}");
    assert!(s_ext.contains("mínimo local"), "Esperaba mínimo local en (1,1), obtuve {s_ext}");

    // Multiplicadores de Lagrange: f(x, y) = x·y sujeto a x² + y² = 2 → máx = 1, mín = -1
    let lag = eval("multiplicadores_lagrange(x*y, x^2 + y^2 = 2, [x, y])");
    let s_lag = text::linear(&lag);
    assert!(s_lag.contains("máximo condicionado") && s_lag.contains("mínimo condicionado"), "Lagrange: {s_lag}");

    // Taylor multivariable orden 2 de e^(x+y) en (0, 0)
    let tay = eval("taylor(e^(x + y), [x, y], [0, 0], 2)");
    assert_eq!(eval(&format!("ratsimp(({}) - (1 + x + y + x^2/2 + x*y + y^2/2))", text::linear(&tay))), Expr::int(0));

    // Plano tangente a z = x² + y² en (1, 2): z = 2x + 4y - 5
    let tp = eval("plano_tangente(x^2 + y^2, [x, y], [1, 2])");
    let Expr::Rel(_, lhs, rhs) = tp else { panic!("Esperaba ecuación z = ...") };
    assert_eq!(*lhs, Expr::sym("z"));
    assert_eq!(eval(&format!("ratsimp(({}) - (2*x + 4*y - 5))", text::linear(&rhs))), Expr::int(0));

    // Derivada direccional de x²y en (1, 2) dirección [3, 4]: ∇f(1,2) = (4, 1), u = (3/5, 4/5) → 16/5
    assert_eq!(eval("derivada_direccional(x^2*y, [x, y], [1, 2], [3, 4])"), eval("16/5"));

    // Integral de línea vectorial (trabajo) de F = (-y, x) en la circunferencia unidad = 2π
    let li = eval("integral_linea([-y, x], [x, y], [cos(t), sin(t)], t, 0, 2*pi)");
    assert_close(&text::linear(&li), 2.0 * std::f64::consts::PI, 1e-10);

    // Potencial escalar de campo conservativo F = (2xy + 1, x² + 3y²) → φ = x²y + x + y³
    let pot = eval("potencial([2*x*y + 1, x^2 + 3*y^2], [x, y])");
    assert_eq!(eval(&format!("ratsimp(({}) - (x^2*y + x + y^3))", text::linear(&pot))), Expr::int(0));
}

#[test]
fn algebra_lineal_polinomios_y_edos() {
    // Cholesky: L * L^T = A
    let diff_chol = eval("A: matrix([4, 2], [2, 5])$ L: cholesky(A)$ L . transpose(L) - A");
    assert_eq!(diff_chol, eval("matrix([0, 0], [0, 0])"));

    // Gram-Schmidt: vectores ortonormales
    let gs = eval("gram_schmidt([[1, 1], [1, 0]])");
    let Expr::List(vs) = gs else { panic!("Esperaba lista de vectores") };
    assert_eq!(vs.len(), 2);
    // Comprobar norma 1 y ortogonalidad
    assert_close("L: gram_schmidt([[1, 1], [1, 0]])$ L[1][1]^2 + L[1][2]^2", 1.0, 1e-12);
    assert_close("L: gram_schmidt([[1, 1], [1, 0]])$ L[1][1]*L[2][1] + L[1][2]*L[2][2]", 0.0, 1e-12);

    // SVD: U · S · V^T ≈ A
    assert_close(
        "A: matrix([1, 2], [3, 4], [5, 6])$ R: svd(A)$ D: R[1] . R[2] . transpose(R[3]) - A$ D[1][1]^2 + D[2][2]^2 + D[3][1]^2",
        0.0,
        1e-10,
    );

    // Pseudoinversa de Moore-Penrose: A · A⁺ · A ≈ A
    assert_close(
        "A: matrix([1, 0], [0, 2], [0, 0])$ P: pinv(A)$ D: A . P . A - A$ D[1][1]^2 + D[2][2]^2",
        0.0,
        1e-10,
    );

    // Diagonalización: P · D · P⁻¹ = A
    assert_close(
        "A: matrix([2, 1], [1, 2])$ R: diagonalizar(A)$ M: R[1] . R[2] . invert(R[1]) - A$ M[1][1]^2 + M[1][2]^2 + M[2][1]^2 + M[2][2]^2",
        0.0,
        1e-10,
    );

    // Número de condición de diag(1, 10) = 10
    assert_close("cond(matrix([1, 0], [0, 10]))", 10.0, 1e-10);

    // Resultante y discriminante simbólicos exactos
    assert_eq!(eval("resultante(x^2 - 1, x - 1, x)"), Expr::int(0));
    assert_eq!(eval("ratsimp(discriminante(a*x^2 + b*x + c, x) - (b^2 - 4*a*c))"), Expr::int(0));
    // Discriminante de cúbica reducida x³ + p*x + q: -4p³ - 27q²
    assert_eq!(eval("ratsimp(discriminante(x^3 + p*x + q, x) - (-4*p^3 - 27*q^2))"), Expr::int(0));

    // Sistema lineal de EDOs: y' = [[0, 1], [-1, 0]] y, y(0) = [1, 0] → [cos(t), -sin(t)]
    let sys = eval("sistema_edo(matrix([0, 1], [-1, 0]), t, [1, 0])");
    let Expr::List(sol) = sys else { panic!("Esperaba lista solución") };
    assert_eq!(sol.len(), 2);
    assert_close(&format!("subst(t = 1, {})", text::linear(&sol[0])), 1.0_f64.cos(), 1e-10);
    assert_close(&format!("subst(t = 1, {})", text::linear(&sol[1])), -1.0_f64.sin(), 1e-10);

    // EDO autónoma de 2.º orden no lineal: y·y'' − (y')² = 0 → y = C₂·e^(C₁·x)
    let ode_auto = eval("ode2(y*'diff(y, x, 2) - 'diff(y, x)^2 = 0, y, x)");
    let s_ode = text::linear(&ode_auto);
    assert!(s_ode.contains("e^") || s_ode.contains("exp"), "Esperaba solución exponencial, obtuve {s_ode}");
}

#[test]
fn teoria_numeros_fft_y_probabilidad() {
    // Teoría de números
    assert_eq!(eval("totient(36)"), Expr::int(12));
    assert_eq!(eval("totient(97)"), Expr::int(96));
    assert_eq!(eval("egcd(240, 46)"), eval("[2, -9, 47]"));
    assert_eq!(eval("invmod(3, 11)"), Expr::int(4));
    assert_eq!(eval("power_mod(2, 10, 1000)"), Expr::int(24));
    assert_eq!(eval("power_mod(2, 1000000000000, 1000000007)"), Expr::int(959_366_170));
    assert_eq!(eval("crt([2, 3, 2], [3, 5, 7])"), eval("[23, 105]"));
    assert_eq!(eval("fib(10)"), Expr::int(55));
    assert_eq!(text::linear(&eval("fib(100)")), "354224848179261915075");
    assert_eq!(eval("cf(355/113)"), eval("[3, 7, 16]"));
    assert_eq!(eval("cf_value([3, 7, 16])"), eval("355/113"));

    // FFT / IFFT y convolución
    let rec = eval("ifft(fft([1, 2, 3, 4]))");
    let Expr::List(vals) = rec else { panic!("Esperaba lista") };
    assert_eq!(vals.len(), 4);
    for (i, v) in vals.iter().enumerate() {
        let re = eval_num(&format!("realpart({})", text::linear(v)));
        let im = eval_num(&format!("imagpart({})", text::linear(v)));
        assert!((re - (i + 1) as f64).abs() < 1e-10 && im.abs() < 1e-10, "FFT roundtrip falló en {i}: {}", text::linear(v));
    }
    assert_eq!(eval("convolve([1, 2], [3, 4])"), eval("[3, 10, 8]"));

    // Distribución normal y estadística bivariante
    assert_eq!(eval("normal_cdf(0)"), eval("1/2"));
    assert_close("normal_pdf(0)", 1.0 / (2.0 * std::f64::consts::PI).sqrt(), 1e-12);
    assert_close("normal_inv(normal_cdf(1.96))", 1.96, 1e-10);
    assert_close("normal_inv(0.975)", 1.959_963_984_540_054, 1e-10);
    assert_eq!(eval("cov([1, 2, 3], [2, 4, 6])"), eval("4/3"));
    assert_eq!(eval("corr([1, 2, 3], [2, 4, 6])"), Expr::int(1));
}
