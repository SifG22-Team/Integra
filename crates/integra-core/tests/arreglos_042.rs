//! Integrales definidas que daban un valor falso sin avisar: las de muchas vueltas y las que divergen
//! por un polo de dentro del intervalo.

use integra_core::eval::Session;
use integra_core::text;

fn cell(src: &str) -> (String, Option<String>) {
    let r = Session::new().eval_cell(src);
    if let Some(e) = r.error {
        panic!("{src}: {}", e.msg);
    }
    r.outputs.last().map(|o| (text::linear(&o.value), o.note.clone())).unwrap_or_default()
}

/// Solo se buscaban los ceros y los saltos de una vuelta: ∫₀^10π |sen x| dx daba 4.
#[test]
fn integrales_de_muchas_vueltas() {
    for (q, r) in [
        ("integrate(abs(sin(x)), x, 0, 10*pi)", "20"),
        ("integrate(abs(sin(x)), x, -7*pi, 7*pi)", "28"),
        ("integrate(abs(sin(x)), x, 10*pi, 0)", "-20"),
        ("integrate(abs(cos(x)), x, 0, 20*pi)", "40"),
        ("integrate(abs(cos(3*x)), x, 0, 2*pi)", "4"),
        ("integrate(abs(sin(x)*cos(x)), x, 0, 2*pi)", "2"),
        ("integrate(abs(x*sin(x)), x, 0, 4*pi)", "16*pi"),
        ("integrate(sin(x)*abs(sin(x)), x, 0, 9*pi)", "pi/2"),
        ("integrate(signum(sin(x)), x, 0, 5*pi)", "pi"),
        ("integrate(signum(sin(x)), x, 0, 10)", "4*pi - 10"),
        ("integrate(if sin(x) > 0 then 1 else 0, x, 0, 10*pi)", "5*pi"),
        ("integrate(1/(2 + cos(x)), x, 0, 2*pi)", "(2*sqrt(3)*pi)/3"),
        ("integrate(1/(2 + cos(x)), x, 0, 100*pi)", "(100*sqrt(3)*pi)/3"),
        ("integrate(sin(x)^2, x, 0, 100*pi)", "50*pi"),
    ] {
        assert_eq!(cell(q).0, r, "{q}");
    }
}

/// √(1 ± cos t) es √2·|cos(t/2)|: la primitiva con raíces salta donde se anula.
#[test]
fn raices_que_se_anulan_dentro() {
    for (q, r) in [
        ("integrate(sqrt(1 + cos(x)), x, 0, 2*pi)", "4*sqrt(2)"),
        ("integrate(sqrt(1 + sin(x)), x, 0, 2*pi)", "4*sqrt(2)"),
        ("integrate(sqrt(1 + cos(2*x)), x, 0, pi)", "2*sqrt(2)"),
        ("integrate(sqrt(1 - cos(x)), x, 0, 20*pi)", "40*sqrt(2)"),
        ("integrate(sqrt((1 - cos(t))^2 + sin(t)^2), t, 0, 2*pi)", "8"),
    ] {
        assert_eq!(cell(q).0, r, "{q}");
    }
    // Daba −0,168.
    let v: f64 = cell("float(integrate(sqrt(1 + cos(1 - 2*x)), x, 0, 3))").0.parse().unwrap();
    assert!((v - 2.660070).abs() < 1e-5, "{v}");
}

/// Las que no salen exactas dan el decimal bueno (∫₀^20π max(sen x, 0) dx daba 0).
#[test]
fn y_en_decimal_tambien() {
    for (q, v) in [
        ("integrate(max(sin(x), 0), x, 0, 20*pi)", 20.0),
        ("integrate(sqrt(1 + cos(x)), x, 0, 40*pi)", 80.0 * 2f64.sqrt()),
        ("integrate(1/(3 + sin(x))^2, x, 0, 60*pi)", 60.0 * std::f64::consts::PI * 3.0 / 8f64.powf(1.5)),
    ] {
        let (exact, note) = cell(q);
        let got = match &note {
            Some(n) if n.contains("Valor aproximado: ") => n.rsplit(' ').next().unwrap().parse::<f64>().unwrap(),
            _ => cell(&format!("float({exact})")).0.parse().unwrap(),
        };
        assert!((got - v).abs() < 1e-6 * v, "{q}: {got}, y es {v}");
    }
    // Aquí el aproximado salía 48,57.
    let note = cell("integrate(max(sin(x) - 1/2, sin(3*x)*sin(3*x)), x, 0, 30*pi)").1.unwrap();
    assert!(note.contains("Valor aproximado: 50.2255"), "{note}");
    // Y las órdenes que solo dan el decimal.
    for (q, v) in [("romberg(abs(sin(x)), x, 0, 100*pi)", 200.0), ("quad_qags(max(sin(x), 0), x, 0, 20*pi)[1]", 20.0), ("romberg(sin(x)^2, x, 40*pi, 0)", -20.0 * std::f64::consts::PI)] {
        let got: f64 = cell(q).0.parse().unwrap();
        assert!((got - v).abs() < 1e-6 * v.abs(), "{q}: {got}, y es {v}");
    }
}

/// Un polo dentro del intervalo se salta la regla de Barrow: ∫₀^π tan x dx daba 0 y ∫₋₁¹ 1/sen²x, un
/// número negativo.
#[test]
fn integrales_que_divergen_por_dentro() {
    for (q, r) in [
        ("integrate(1/(x - 1)^2, x, 0, 2)", "inf"),
        ("integrate(1/sin(x)^2, x, -1, 1)", "inf"),
        ("integrate(1/(1 - cos(x)), x, -1, 1)", "inf"),
        ("integrate(sec(x)^2, x, 0, pi)", "inf"),
        ("integrate(tan(x), x, 0, pi)", "integrate(tan(x), x, 0, pi)"),
        ("integrate(1/x, x, -1, 1)", "integrate(1/x, x, -1, 1)"),
        ("integrate(1/(e^x - 1), x, -1, 1)", "integrate(1/(e^x - 1), x, -1, 1)"),
    ] {
        assert_eq!(cell(q), (r.into(), Some("La integral es divergente.".into())), "{q}");
    }
    // Y las que convergen, como siempre.
    for (q, r) in [
        ("integrate(1/sqrt(abs(x)), x, -1, 1)", "4"),
        ("integrate(log(abs(x)), x, -1, 1)", "-2"),
        ("integrate((1 - cos(x))/x^2, x, minf, inf)", "pi"),
        ("integrate(sin(x)/x, x, 0, inf)", "pi/2"),
        ("integrate(abs(x)*e^(-x^2), x, minf, inf)", "1"),
        ("integrate(abs(x - 1), x, 0, 3)", "5/2"),
        ("integrate(e^(-abs(x)), x, minf, inf)", "2"),
        ("integrate(abs(x - 1)*e^(-x), x, 0, inf)", "2/e"),
        ("integrate(abs(x - 1/2)/x^3, x, 1/4, inf)", "2"),
        ("integrate(abs(x - 2000)/x^3, x, 1, inf)", "1998001/2000"),
    ] {
        assert_eq!(cell(q).0, r, "{q}");
    }
}
