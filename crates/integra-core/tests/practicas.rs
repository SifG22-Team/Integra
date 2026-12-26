//! Las prácticas de Análisis Matemático (y un cuaderno de primeros pasos) como prueba de
//! compatibilidad con Maxima. Los cuadernos están en `tests/cuadernos`: no van dentro del
//! programa, solo sirven para las pruebas (también las de la interfaz los leen de aquí).

use integra_core::eval::{Output, Session};
use integra_core::expr::Expr;
use integra_core::notebook::{CellKind, Notebook};
use integra_core::plot::{Curve, PlotSpec};
use integra_core::{numeric, text};

const CUADERNOS: [&str; 5] = ["primeros_pasos", "practica1", "practica2", "practica3", "practica4"];

fn cuaderno(name: &str) -> Notebook {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cuadernos").join(format!("{name}.integra"));
    let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    Notebook::from_file_bytes(&p.to_string_lossy(), &bytes).unwrap()
}

fn run(name: &str) -> Vec<Vec<Output>> {
    let nb = cuaderno(name);
    let mut s = Session::new();
    let mut out = Vec::new();
    for c in nb.cells.iter().filter(|c| c.kind == CellKind::Math) {
        let r = s.eval_cell(&c.input);
        assert!(r.error.is_none(), "{name}: {}: {:?}", c.input, r.error);
        out.push(r.outputs);
    }
    assert!(!out.is_empty(), "{name} no tiene cálculos");
    out
}

#[test]
fn todos_los_cuadernos_se_calculan_sin_errores() {
    for name in CUADERNOS {
        run(name);
    }
}

#[test]
fn practica_1() {
    let out = run("practica1");
    let text = |o: &Output| text::linear(&o.value);
    // bfloat con fpprec: 100 da 100 cifras de π
    let pi100 = out.iter().flatten().find(|o| text(o).starts_with("3.1415926535897932384626433832795028841971693993751058209749445923078164062862089986280348253421170")).map(text);
    assert!(pi100.is_some_and(|t| t.ends_with("b0")));
    // bfloat(sqrt(2)) con 16 cifras, como Maxima
    assert!(out.iter().flatten().any(|o| text(o) == "1.414213562373095b0"));
    // factor da (x + y)^4 y ratsimp a + b
    let all: Vec<String> = out.iter().flatten().map(text).collect();
    assert!(all.iter().any(|t| t == "(x + y)^4"), "{all:?}");
    assert!(all.iter().any(|t| t == "a + b"));
    assert!(all.iter().any(|t| t == "[y = (x^2 - 1)/2]" || t == "[y = x^2/2 - 1/2]"), "{all:?}");
    // Todas las gráficas se ven (aunque acaben en «$»): 7, una de ellas en 3D
    let plots: Vec<&PlotSpec> = out.iter().flatten().filter_map(|o| match &o.value {
        Expr::Plot(p) => Some(&**p),
        _ => None,
    }).collect();
    assert_eq!(plots.len(), 7);
    assert!(plots.iter().any(|p| matches!(p.curves[0], Curve::Surface { .. })));
    // La paramétrica sin intervalo de x toma el de la curva (t de −5 a 5 → x de −5 a 5)
    assert!(plots[2].x0 < -4.0 && plots[2].x1 > 4.0);
    // La función a trozos se dibuja: f(−0,5) = −0,25 y f(0,5) = 1,25
    let Some(Curve::Function { expr, var, .. }) = plots.last().map(|p| &p.curves[0]) else { panic!("sin función") };
    assert_eq!(numeric::eval_at(expr, var, -0.5), Some(-0.25));
    assert_eq!(numeric::eval_at(expr, var, 0.5), Some(1.25));
}

#[test]
fn resultados_de_las_practicas() {
    let num = |e: &Expr| numeric::approx(e).unwrap();
    // Práctica 2: bisección en [0, 2] con 10 iteraciones (11 líneas de print) y Newton.
    let out = run("practica2");
    let bis = &out[4];
    assert_eq!(bis.iter().filter(|o| o.label == 0).count(), 11);
    let newton = out.last().unwrap();
    assert!((num(&newton[0].value) - 1.556_773_264_394_211).abs() < 1e-9);
    // Práctica 4: el trapecio sale (b − a)(f(a) + f(b))/2 y Simpson compuesta acierta.
    let out = run("practica4");
    let tr = &out[0];
    let shown = text::linear(&tr.last().unwrap().value);
    assert!(shown.contains("b - a") || shown.contains("a - b"), "{shown}");
    let simpson = out.last().unwrap();
    let err = num(&simpson.last().unwrap().value);
    assert!((err - 2.110_328e-5).abs() < 1e-9, "{err}");
}

/// La práctica 3 del curso 2022-2023, ejercicio por ejercicio (valores comprobados aparte con
/// fracciones exactas en Python).
#[test]
fn practica_3_censo_runge_y_pato() {
    let out = run("practica3");
    let num = |e: &Expr| numeric::approx(e).unwrap();
    let last = |k: usize| out[k].last().unwrap().value.clone();
    // 1) Censo: 182,902784 miles en 1991 y −279 en 2025 (fuera de los datos no sirve).
    assert!((num(&last(2)) - 182.902784).abs() < 1e-6);
    assert!((num(&last(3)) + 279.0).abs() < 1e-6);
    // 2) Runge con 6 y 12 partes: cuatro curvas con los nombres de la leyenda.
    for k in [7, 9] {
        let Expr::Plot(p) = last(k) else { panic!("sin gráfica") };
        let names: Vec<&str> = p.curves.iter().map(|c| c.label()).collect();
        assert_eq!(names, ["f", "polinomio", "spline", "puntos"]);
    }
    // 3) El pato: 21 puntos; P(x) := ''(lagrange(pato)) y S(x) := ''(cspline(pato)).
    assert_eq!(last(10), Expr::int(21));
    let Expr::List(v) = last(13) else { panic!("sin lista") };
    assert!((num(&v[0]) - 4.086_171_967_623_9).abs() < 1e-6, "P(1.1)");
    assert!((num(&v[1]) - 1.405_943_577_388_4).abs() < 1e-6, "S(1.1)");
    for k in [11, 12] {
        let Expr::Plot(p) = last(k) else { panic!("sin gráfica") };
        assert_eq!(p.curves.len(), 2);
    }
}
