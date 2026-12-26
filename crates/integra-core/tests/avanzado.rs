//! Resultados conocidos de nivel de máster y doctorado: relatividad, mecánica analítica,
//! geometría de superficies, sumación simbólica, bases de Gröbner, EDP y funciones especiales.

use integra_core::eval::Session;
use integra_core::expr::Expr;
use integra_core::text::linear;

/// Último resultado de la celda, en una línea.
fn run(src: &str) -> String {
    let r = Session::new().eval_cell(src);
    assert!(r.error.is_none(), "{src}: {:?}", r.error);
    r.outputs.last().map(|o| linear(&o.value)).unwrap_or_else(|| panic!("{src}: sin resultado"))
}

/// Las dos cuentas dan lo mismo (se restan y se simplifican).
fn same(a: &str, b: &str) {
    assert_eq!(run(&format!("ratsimp(({a}) - ({b}))")), "0", "{a} ≠ {b}");
}

/// Valor decimal.
fn close(src: &str, want: f64) {
    let got: f64 = run(&format!("float({src})")).parse().unwrap_or(f64::NAN);
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{src}: {got} ≠ {want}");
}

const SCHWARZSCHILD: &str = "[-(1 - 2*M/r), 1/(1 - 2*M/r), r^2, r^2*sin(theta)^2], [t, r, theta, phi]";

#[test]
fn relatividad() {
    assert_eq!(run(&format!("ricci({SCHWARZSCHILD})")), run("zeromatrix(4, 4)"));
    same(&format!("kretschmann({SCHWARZSCHILD})"), "48*M^2/r^6");
    // La esfera de radio a y el semiplano de Poincaré tienen curvatura constante.
    same("curvatura_escalar([a^2, a^2*sin(theta)^2], [theta, phi])", "2/a^2");
    same("curvatura_escalar([1/y^2, 1/y^2], [x, y])", "-2");
    // Las coordenadas pueden estar guardadas en una variable.
    assert_eq!(run("g: [1, r^2]$ q: [r, theta]$ curvatura_escalar(g, q)"), "0");
}

#[test]
fn superficies() {
    // Catenoide y helicoide: mínimas.
    assert_eq!(run("curvatura_media([cosh(v)*cos(u), cosh(v)*sin(u), v], [u, v])"), "0");
    assert_eq!(run("curvatura_media([u*cos(v), u*sin(v), v/2], [u, v])"), "0");
    same("curvatura_gauss([u*cos(v), u*sin(v), v/2], [u, v])", "-4/(4*u^2 + 1)^2");
}

#[test]
fn mecanica() {
    // El momento angular se conserva en un potencial central.
    assert_eq!(run("corchete_poisson(x*py - y*px, px^2/2 + py^2/2 + (x^2 + y^2)/2, [x, y], [px, py])"), "0");
    assert_eq!(run("corchete_poisson(q, p, [q], [p])"), "1");
}

#[test]
fn eliminacion_y_sumas() {
    // Cúspide: x = t², y = t³ → y² = x³ (salvo el signo).
    let e = run("eliminar([x = t^2, y = t^3], [t])");
    assert!(e.contains("x^3") && e.contains("y^2") && !e.contains('t'), "{e}");
    // T(k + 1) − T(k) = k·k!
    assert_eq!(run("T: gosper(k*factorial(k), k)$ subst(k = 6, T) - subst(k = 5, T) - 600"), "0");
    // 1/k no tiene suma hipergeométrica: se dice, no se inventa.
    assert!(Session::new().eval_cell("gosper(1/k, k)").error.is_some());
}

#[test]
fn zeta_exacta_y_decimal() {
    for (src, want) in [("zeta(-1)", "-1/12"), ("zeta(-2)", "0"), ("zeta(-3)", "1/120"), ("zeta(-7)", "1/240"), ("zeta(0)", "-1/2")] {
        assert_eq!(run(src), want, "{src}");
    }
    same("zeta(10)", "pi^10/93555");
    same("zeta(12)", "691*pi^12/638512875");
    close("zeta(0.5)", -1.460_354_508_809_586_8);
    close("zeta(-1.5)", -0.025_485_201_889_833_035);
    close("zeta(-3.0)", 1.0 / 120.0);
}

#[test]
fn elipticas_de_jacobi() {
    close("jacobi_sn(0.7, 0)", 0.7f64.sin());
    close("jacobi_cn(0.7, 1)", 1.0 / 0.7f64.cosh());
    close("jacobi_sn(1.3, 0.6)^2 + jacobi_cn(1.3, 0.6)^2", 1.0);
    // F(am u) = u
    close("elliptic_f(asin(jacobi_sn(0.8, 0.6)), 0.6)", 0.8);
}

#[test]
fn graficas_nuevas() {
    for src in [
        "densidad(sin(x)*cos(y), [x, -5, 5], [y, -3, 3], \"fuego\")",
        "plano_complejo(zeta(z), z, -5, 5, -5, 5)",
        "implicita3d(x^2 + y^2 + z^2 = 1, [x, -1.5, 1.5], [y, -1.5, 1.5], [z, -1.5, 1.5])",
        "superponer(makelist(estilo(parametric3d(cos(t), sin(t), k*t, t, 0, 6), \"integra\", \"tubo\"), k, 1, 3), [ejes, false])",
    ] {
        let r = Session::new().eval_cell(src);
        assert!(r.error.is_none(), "{src}: {:?}", r.error);
        assert_eq!(r.outputs.len(), 1, "{src}");
    }
    // Una gráfica guardada con «$» no se enseña; sin él, sí.
    assert!(Session::new().eval_cell("g: plot(sin(x), x, 0, 1)$").outputs.is_empty());
    assert_eq!(Session::new().eval_cell("g: plot(sin(x), x, 0, 1)").outputs.len(), 1);
    assert_eq!(Session::new().eval_cell("plot(sin(x), x, 0, 1)$").outputs.len(), 1);
}

/// Escribir un «if» dentro de otro costaba el doble por cada nivel, y una suposición sobre una
/// letra que no sale en la fórmula la frenaba cien veces.
#[test]
fn formulas_grandes_sin_atascos() {
    let mut s = Session::new();
    s.eval_cell("assume(m > 0)$\nf(x) := if x > 1 then sqrt(x^2 + 1)*atan(x) else abs(x)$");
    let mut call = "x".to_string();
    for _ in 0..5 {
        call = format!("f({call})");
    }
    let start = std::time::Instant::now();
    let r = s.eval_cell(&format!("densidad({call}, [x, -1, 1], [y, -1, 1])"));
    assert!(r.error.is_none(), "{:?}", r.error.map(|e| e.msg));
    let Expr::Plot(p) = &r.outputs[0].value else { panic!("no es una gráfica") };
    assert_eq!(p.curves[0].label(), call);
    // Un «if» de 40 niveles (con el fallo, 2^40 pasos).
    let deep = (0..40).fold(Expr::sym("x"), |e, k| Expr::fun("if", vec![Expr::Rel(integra_core::expr::Rel::Gt, Box::new(Expr::sym("x")), Box::new(Expr::int(k))), Expr::int(k), e]));
    assert!(linear(&deep).starts_with("if x > 39 then 39 else if x > 38"));
    assert!(start.elapsed().as_secs() < 30, "ha tardado {:?}", start.elapsed());
    // Y las suposiciones siguen valiendo donde tocan.
    let r = s.eval_cell("abs(m)\nsqrt(m^2*x^2)\nis(m + 1 > 0)");
    let got: Vec<String> = r.outputs.iter().map(|o| linear(&o.value)).collect();
    assert_eq!(got, ["m", "abs(x)*m", "true"]);
}
