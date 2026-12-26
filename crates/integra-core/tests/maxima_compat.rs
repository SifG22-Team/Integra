//! Pruebas de compatibilidad con sesiones y scripts de Maxima (tarea 4):
//! - `numer: true` / `numer: false` como opción global (más `ratprint`, `display2d`, `keepfloat`)
//! - Arrays asociativos sin declarar (`a[i]: valor`, `a[i, j]: valor`, `listarray`, `arrayinfo`)
//! - `printf(true/false, formato, args...)`
//! - `assume`, `facts`, `forget`, `is` con suposiciones (`abs`, `sqrt(x^2)`, `signum`, `if`)

use integra_core::{eval::Session, expr::Expr, numeric, text};

fn run(s: &mut Session, code: &str) -> Expr {
    let r = s.eval_cell(code);
    assert!(r.error.is_none(), "Error en «{code}»: {:?}", r.error);
    r.outputs.last().unwrap_or_else(|| panic!("Sin resultado en «{code}»")).value.clone()
}

fn lin(s: &mut Session, code: &str) -> String {
    text::linear(&run(s, code))
}

#[test]
fn numer_global_y_opciones_de_maxima() {
    let mut s = Session::new();
    // Opciones típicas al principio de un cuaderno de Maxima.
    assert!(s.eval_cell("ratprint: false$ display2d: false$ keepfloat: true$").error.is_none());
    assert_eq!(lin(&mut s, "1/3"), "1/3");

    // Activar numer: true
    assert_eq!(lin(&mut s, "numer: true"), "true");
    let v = numeric::approx(&run(&mut s, "1/3")).unwrap();
    assert!((v - 1.0 / 3.0).abs() < 1e-12);
    assert!(lin(&mut s, "1/3").contains('.'));
    // Enteros siguen siendo enteros exactos (como en Maxima).
    assert_eq!(lin(&mut s, "2 + 3"), "5");
    assert!((numeric::approx(&run(&mut s, "sin(1)")).unwrap() - 1f64.sin()).abs() < 1e-12);
    assert!(lin(&mut s, "pi").starts_with("3.1415926535"));
    assert!(lin(&mut s, "solve(x^2 = 2, x)").contains("1.414213562"));

    // Override temporal con ev(..., numer = false)
    assert_eq!(lin(&mut s, "ev(1/3, numer = false)"), "1/3");

    // Desactivar numer: false vuelve a exacto
    assert_eq!(lin(&mut s, "numer: false"), "false");
    assert_eq!(lin(&mut s, "1/3"), "1/3");
    assert_eq!(lin(&mut s, "sin(1)"), "sin(1)");
    // ev(..., numer) sigue funcionando incluso con numer: false en la sesión.
    assert!(lin(&mut s, "ev(1/3, numer)").starts_with("0.333333"));
}

#[test]
fn arrays_sin_declarar() {
    let mut s = Session::new();
    assert!(s.eval_cell("for k: 1 thru 5 do sq[k]: k^2$").error.is_none());
    assert_eq!(lin(&mut s, "sq[3]"), "9");
    assert_eq!(lin(&mut s, "sq[1] + sq[5]"), "26");
    // Dentro de makelist y sum
    assert_eq!(lin(&mut s, "makelist(sq[k], k, 1, 5)"), "[1, 4, 9, 16, 25]");
    assert_eq!(lin(&mut s, "sum(sq[k], k, 1, 5)"), "55");
    // listarray y arrayinfo
    assert_eq!(lin(&mut s, "listarray(sq)"), "[1, 4, 9, 16, 25]");
    assert_eq!(lin(&mut s, "arrayinfo(sq)"), "[hashed, 1, [1], [2], [3], [4], [5]]");
    // Arrays 2D y claves simbólicas
    assert!(s.eval_cell("m[1, 2]: 7$ m[2, 1]: -3$").error.is_none());
    assert_eq!(lin(&mut s, "m[1, 2] + m[2, 1]"), "4");
    // Sobreescribir una clave existente
    assert!(s.eval_cell("sq[3]: 99$").error.is_none());
    assert_eq!(lin(&mut s, "sq[3]"), "99");
    // kill(sq) lo borra
    assert!(s.eval_cell("kill(sq)$").error.is_none());
    assert_eq!(lin(&mut s, "sq[3]"), "sq[3]");
}

#[test]
fn printf_formato_maxima() {
    let mut s = Session::new();
    assert_eq!(run(&mut s, r#"printf(false, "x = ~a, y = ~,3f", 2, 1/3)"#), Expr::Str("x = 2, y = 0.333".into()));
    assert_eq!(run(&mut s, r#"printf(false, "~5d | ~,2f ~~", 42, 3.14159)"#), Expr::Str("   42 | 3.14 ~".into()));
    assert_eq!(run(&mut s, r#"printf(false, "hola ~a", "mundo")"#), Expr::Str("hola mundo".into()));
    assert_eq!(run(&mut s, r#"printf(false, "en comillas: ~s", "hola")"#), Expr::Str("en comillas: \"hola\"".into()));
    let exp_str = match run(&mut s, r#"printf(false, "~,2e", 1234.5)"#) {
        Expr::Str(v) => v,
        other => panic!("esperaba Str: {other:?}"),
    };
    assert_eq!(exp_str, "1.23e3");

    // printf(true, ...) imprime líneas sin número (label 0) y devuelve false
    let r = s.eval_cell(r#"printf(true, "Iter ~d: x = ~,4f~%Fin~%", 1, pi)"#);
    assert!(r.error.is_none(), "{:?}", r.error);
    assert_eq!(r.outputs.len(), 3);
    assert_eq!(r.outputs[0].label, 0);
    assert_eq!(r.outputs[0].value, Expr::Str("Iter 1: x = 3.1416".into()));
    assert_eq!(r.outputs[1].label, 0);
    assert_eq!(r.outputs[1].value, Expr::Str("Fin".into()));
    assert_eq!(r.outputs[2].value, Expr::Bool(false));
}

#[test]
fn assume_facts_forget_e_is() {
    let mut s = Session::new();
    assert_eq!(lin(&mut s, "assume(x > 0, y < 0)"), "[x > 0, y < 0]");
    assert_eq!(lin(&mut s, "facts(x)"), "[x > 0]");
    assert_eq!(lin(&mut s, "abs(x)"), "x");
    assert_eq!(lin(&mut s, "sqrt(x^2)"), "x");
    assert_eq!(lin(&mut s, "abs(y)"), "-y");
    assert_eq!(lin(&mut s, "signum(x)"), "1");
    assert_eq!(lin(&mut s, "signum(y)"), "-1");
    assert_eq!(lin(&mut s, "diff(abs(x), x)"), "1");
    assert_eq!(lin(&mut s, "is(x > 0)"), "true");
    assert_eq!(lin(&mut s, "is(x < 0)"), "false");
    assert_eq!(lin(&mut s, "is(x + 1 > 0)"), "true");
    assert_eq!(lin(&mut s, "is(x * y < 0)"), "true");
    assert_eq!(lin(&mut s, "is(equal((x + 1)^2, x^2 + 2*x + 1))"), "true");
    assert_eq!(lin(&mut s, "if x > 0 then x^2 else -x^2"), "x^2");

    // forget devuelve lo olvidado y abs vuelve a ser simbólico
    assert_eq!(lin(&mut s, "forget(x > 0)"), "[x > 0]");
    assert_eq!(lin(&mut s, "abs(x)"), "abs(x)");
    assert_eq!(lin(&mut s, "is(x > 0)"), "unknown");
    assert_eq!(lin(&mut s, "forget(all)"), "[y < 0]");
    assert_eq!(lin(&mut s, "facts()"), "[]");
}

#[test]
fn arreglos_de_la_0_3_0() {
    let mut s = Session::new();
    // Hiperbólicas en trigsimp
    assert_eq!(lin(&mut s, "trigsimp(1 + sinh(x)^2)"), "cosh(x)^2");
    assert_eq!(lin(&mut s, "trigsimp(cosh(x)^2 - sinh(x)^2)"), "1");
    assert_eq!(lin(&mut s, "trigsimp(cosh(x)^2 - 1)"), "sinh(x)^2");
    assert_eq!(lin(&mut s, "trigsimp(1 - tanh(x)^2)"), "1/cosh(x)^2");
    // allroots limpio en ±i
    assert_eq!(lin(&mut s, "allroots(x^2 + 1)"), "[x = -i, x = i]");
    // Llamada directa a una lambda
    assert_eq!(lin(&mut s, "lambda([x], x^2)(3)"), "9");
    assert_eq!(lin(&mut s, "lambda([a, b], a + 2*b)(3, 5)"), "13");
    // Primitiva de atan(x)/x^2 por partes (la derivada recupera el integrando)
    let prim = lin(&mut s, "integrate(atan(x)/x^2, x)");
    assert!(!prim.contains("integrate("), "no salió primitiva: {prim}");
    let d = numeric::approx(&run(&mut s, "subst(x = 2, diff(integrate(atan(x)/x^2, x), x) - atan(x)/x^2)")).unwrap();
    assert!(d.abs() < 1e-10, "derivada de ∫ atan(x)/x^2: residuo {d}");
    // sqrt(x^2*y^2) con assume
    assert_eq!(lin(&mut s, "assume(a > 0, b > 0)$ sqrt(a^2*b^2)"), "a*b");
}
