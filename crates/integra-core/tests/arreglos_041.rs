//! Los fallos que salieron al hacer la revista de la 0.4.0 y los de la misma familia.

use integra_core::eval::Session;
use integra_core::text;
use std::time::{Duration, Instant};

fn lin(src: &str) -> String {
    let r = Session::new().eval_cell(src);
    if let Some(e) = r.error {
        panic!("{src}: {}", e.msg);
    }
    r.outputs.last().map(|o| text::linear(&o.value)).unwrap_or_default()
}

fn fails(src: &str) -> bool {
    Session::new().eval_cell(src).error.is_some()
}

/// `makelist` calculaba el cuerpo una vez, con la letra sin valor, y sustituía después.
#[test]
fn makelist_valor_a_valor() {
    let cases = [
        ("makelist(d[1] + d[2], d, [[1, 2], [3, 4]])", "[3, 7]"),
        ("makelist(sin(d[2]), d, [[1, 2], [3, 0]])", "[sin(2), 0]"),
        ("f(p) := p[1]^2 + p[2]$ makelist(f(d), d, [[1, 2], [3, 4]])", "[3, 13]"),
        ("makelist(M[1, 2], M, [matrix([1, 2], [3, 4]), matrix([5, 6], [7, 8])])", "[2, 6]"),
        ("makelist(length(d), d, [[1, 2], [3]])", "[2, 1]"),
        ("makelist(append(d, [0]), d, [[1, 2], [3]])", "[[1, 2, 0], [3, 0]]"),
        ("makelist(string(k), k, 1, 3)", "[\"1\", \"2\", \"3\"]"),
        ("makelist(concat(\"a\", k), k, 1, 2)", "[\"a1\", \"a2\"]"),
        ("makelist(evenp(k), k, 1, 3)", "[false, true, false]"),
        ("makelist(is(k > 2), k, 1, 4)", "[false, false, true, true]"),
        ("makelist(if mod(k, 2) = 0 then k else -k, k, 1, 4)", "[-1, 2, -3, 4]"),
        ("makelist(gcd(k, 6), k, 1, 6)", "[1, 2, 3, 2, 1, 6]"),
        ("makelist(rhs(s), s, solve(x^2 - 3*x + 2 = 0, x))", "[1, 2]"),
        ("makelist(coeff(p, x, 1), p, [x^2 + 3*x, x^3 + 1])", "[3, 0]"),
        ("makelist(hipow(p, x), p, [x^2, x^3 + 1])", "[2, 3]"),
        ("makelist(diff(x^2*y, v), v, [x, y])", "[2*x*y, x^2]"),
        ("makelist(integrate(x*cos(k*x), x, 0, pi), k, 0, 1)", "[pi^2/2, -2]"),
        ("p: k^2$ makelist(p, k, 1, 3)", "[1, 4, 9]"),
        ("f(n) := if evenp(n) then n/2 else 3*n + 1$ makelist(f(k), k, 1, 4)", "[4, 1, 10, 2]"),
        // y lo que ya iba bien
        ("makelist(k^2, k, 1, 3)", "[1, 4, 9]"),
        ("makelist(x^k, k, 0, 3)", "[1, x, x^2, x^3]"),
        ("makelist('f(k), k, 1, 2)", "[f(1), f(2)]"),
        ("makelist(lambda([x], x^k), k, 2, 3)", "[lambda([x], x^2), lambda([x], x^3)]"),
        ("makelist(1/(k - 2), k, 1, 3)", "[-1, und, 1]"),
        ("k: 5$ makelist(k^2, k, 1, 3)$ k", "5"),
        ("i: 7$ makelist(i^2, i, 1, 3)", "[1, 4, 9]"),
    ];
    let wrong: Vec<String> = cases.iter().map(|(s, w)| (s, w, lin(s))).filter(|(_, w, g)| *w != g).map(|(s, w, g)| format!("{s}\n   es {w}\n   da {g}")).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(fails("makelist(d[3], d, [[1, 2], [3, 0]])"), "el elemento 3 no existe");
    // El orden del polinomio de Taylor también depende del índice.
    assert_eq!(lin("makelist(float(at(taylor(sin(x), x, 0, n), x = 1)), n, [1, 3])"), "[1.0, 0.8333333333333334]");
}

#[test]
fn sumas_que_dependen_de_cada_termino() {
    let cases = [
        ("sum(if mod(k, 2) = 0 then k else -k, k, 1, 4)", "2"),
        ("sum(if k = 1 then 5 else k, k, 1, 3)", "10"),
        ("product(if evenp(k) then k else 1, k, 1, 4)", "8"),
        ("sum(gcd(k, 6), k, 1, 6)", "15"),
        ("sum(rectform((1 + 2*i)^k), k, 1, 5)", "21 - 58*i"),
        ("sum(float(1/k), k, 1, 5)", "2.283333333333333"),
        ("p: 1/k^2$ sum(p, k, 1, 3)", "49/36"),
        ("p: 1/k^2$ sum(p, k, 1, inf)", "pi^2/6"),
        ("f(n) := 1/k^n$ sum(f(2), k, 1, 3)", "49/36"),
        ("sum(integrate(x*cos(k*x), x, 0, pi), k, 0, 1)", "pi^2/2 - 2"),
        // Con el límite en letra o infinito: sin hacer, antes que mal.
        ("sum(gcd(k, 6), k, 1, n)", "sum(gcd(k, 6), k, 1, n)"),
        ("sum(if k = 1 then 5 else 1/2^k, k, 1, inf)", "sum(if k = 1 then 5 else 1/2^k, k, 1, inf)"),
        // Las fórmulas cerradas de siempre
        ("sum(k^2, k, 1, n)", &lin("sum(j^2, j, 1, n)")),
        ("sum(k^2, k, 1, 10^7)", "333333383333335000000"),
        ("sum(1/2^k, k, 1, inf)", "1"),
        ("h(m) := sum(1/k^2, k, 1, m)$ sum(binomial(n, k)^2, k, 0, n)", "binomial(2*n, n)"),
        ("h(m) := block([k], k: m, k)$ factor(sum(sum(sum(1, k, 1, j), j, 1, i), i, 1, n))", "(n*(n + 1)*(n + 2))/6"),
        ("h(m) := sum(1/k^2, k, 1, m)$ sum(h(k), k, 1, 2)", "9/4"),
        ("f(x) := x^2$ sum(f(k), k, 1, 10)", "385"),
    ];
    let wrong: Vec<String> = cases.iter().map(|(s, w)| (s, w, lin(s))).filter(|(_, w, g)| *w != g).map(|(s, w, g)| format!("{s}\n   es {w}\n   da {g}")).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Las sumas dobles con fórmula siguen saliendo.
    assert_eq!(lin("factor(sum(sum(i*j, j, 1, i), i, 1, n) - n*(n + 1)*(n + 2)*(3*n + 1)/24)"), "0");
}

/// Una lista grande dentro de un bucle se copiaba entera en cada vuelta (12 segundos).
#[test]
fn listas_grandes_en_bucles() {
    let t = Instant::now();
    assert_eq!(lin("d: makelist(k^2, k, 1, 5000)$ s: 0$ for k thru length(d) do s: s + d[k]$ s"), "41679167500");
    assert_eq!(lin("d: makelist(k^2, k, 1, 5000)$ sum(d[k], k, 1, 5000)"), "41679167500");
    assert_eq!(lin("d: makelist(k^2, k, 1, 5000)$ m: makelist(d[k] - 1, k, 1, 5000)$ last(m)"), "24999999");
    assert_eq!(lin("d: makelist(k^2, k, 1, 5000)$ for k thru 5000 do d[k]: -k$ first(d) + last(d)"), "-5001");
    assert!(t.elapsed() < Duration::from_secs(if cfg!(debug_assertions) { 20 } else { 3 }), "{:?}", t.elapsed());
    // Cambiar un elemento no toca a quien tenía la lista de antes.
    assert_eq!(lin("a: [1, 2, 3]$ b: a$ a[2]: 9$ [a, b]"), "[[1, 9, 3], [1, 2, 3]]");
    assert_eq!(lin("A: matrix([1, 2], [3, 4])$ A[1, 2]: 7$ A[2]: [0, 0]$ [A[1, 2], A[1], length(A)]"), "[7, [1, 7], 2]");
    assert!(fails("a: [1, 2]$ a[3]"));
    assert!(fails("a: [1, 2]$ a[3]: 1"));
    // Una función propia con ese nombre manda sobre la del programa.
    assert_eq!(lin("length(v) := 99$ a: [1, 2]$ length(a)"), "99");
}

/// Dar valor a la variable de un desarrollo de Taylor daba error.
#[test]
fn valor_de_un_taylor() {
    assert_eq!(lin("at(taylor(sin(x), x, 0, 3), x = 1)"), "5/6");
    assert_eq!(lin("subst(x = 1, taylor(e^x, x, 0, 3) + 1)"), "11/3");
    assert_eq!(lin("ev(taylor(e^x, x, 0, 2), x = 2)"), "5");
    assert_eq!(lin("subst(a = 2, taylor(e^(a*x), x, 0, 1))"), "2*x + 1 + ...");
}

#[test]
fn rest_con_cuantos() {
    assert_eq!(lin("rest([1, 2, 3, 4])"), "[2, 3, 4]");
    assert_eq!(lin("rest([1, 2, 3, 4], 2)"), "[3, 4]");
    assert_eq!(lin("rest([1, 2, 3, 4], -1)"), "[1, 2, 3]");
    assert!(fails("rest([1, 2], 3)"));
    assert!(fails("rest([])"));
}

#[test]
fn cons_y_endcons() {
    assert_eq!(lin("cons(1, [2, 3])"), "[1, 2, 3]");
    assert_eq!(lin("endcons(x, [])"), "[x]");
    assert_eq!(lin("cons([0, 1], [[2, 3]])"), "[[0, 1], [2, 3]]");
    assert!(fails("cons(1, 2)"));
    assert!(fails("cons(1)"));
}

/// |p(z)| con p de grado alto: desarrollado, los términos se anulan y no queda ni una cifra.
#[test]
fn modulo_sin_perder_cifras() {
    // z² + c nueve veces: el valor se compara con el de hacer la cuenta con números.
    let src = "w: z$ for j thru 9 do w: w^2 + z$ m: cabs(subst(z = x + i*y, w))$ float(at(m, [x = -0.5, y = 0.5]))";
    let (mut a, mut b) = (-0.5_f64, 0.5_f64);
    for _ in 0..9 {
        (a, b) = (a * a - b * b - 0.5, 2.0 * a * b + 0.5);
    }
    let want = a.hypot(b);
    let got: f64 = lin(src).parse().unwrap();
    assert!((got - want).abs() < 1e-9, "da {got} y es {want}");
    // Productos y potencias, sin desarrollar.
    assert_eq!(lin("cabs((x + i*y)^4)"), "(x^2 + y^2)^2");
    assert_eq!(lin("cabs(e^(i*t))"), "1");
    assert_eq!(lin("cabs(3 + 4*i)"), "5");
    assert_eq!(lin("cabs((1 + i)^10)"), "32");
    assert_eq!(lin("cabs(x + i*y)"), "sqrt(x^2 + y^2)");
    assert_eq!(lin("cabs(-3)"), "3");
}

/// Una onda cuadrada escrita con mod: la condición depende de x, no es falsa para siempre.
#[test]
fn condiciones_con_mod() {
    assert_eq!(lin("f(x) := if mod(floor(x), 2) = 0 then 1 else -1$ [f(0.5), f(1.5)]"), "[1, -1]");
    assert_eq!(lin("f(x) := if mod(floor(x), 2) = 0 then 1 else -1$ g: f(t)$ [subst(t = 1/2, g), subst(t = 3/2, g)]"), "[1, -1]");
}

/// En el panel de variables, lo que se escribió y no el nombre de Maxima.
#[test]
fn texto_de_las_funciones() {
    use integra_core::{maxima, parse};
    let shown = |s: &str| maxima::as_written(&parse::parse_expr(s).unwrap());
    assert_eq!(shown("superponer(plot(sin(k*x), x, 0, pi), [ejes, false])"), "superponer(plot(sin(k*x), x, 0, pi), [ejes, false])");
    assert_eq!(shown("dibujar(x^2, x, 0, 1)"), "dibujar(x^2, x, 0, 1)");
    // Al guardar para Maxima, los suyos.
    assert_eq!(maxima::to_maxima(&parse::parse_expr("plot(sin(x), x, 0, pi)").unwrap()), "wxplot2d(sin(x), [x, 0, %pi])");
}

/// Cada tabla, suma y producto, contra la misma cuenta con el número escrito en el sitio de k.
#[test]
fn lo_mismo_que_termino_a_termino() {
    let pre = "l: [3, 1, 4, 1, 5]$ M: matrix([1, 2], [3, 4], [5, 6], [7, 8], [9, 1])$ f(n) := n^2 + 1$ g(n) := if evenp(n) then n/2 else 3*n + 1$ fib(n) := if n < 2 then n else fib(n - 1) + fib(n - 2)$ ";
    let bodies = [
        "x*k", "x^k", "(-1)^k/k", "sqrt(k)", "sin(k*x)", "cos(k*pi)", "k!", "binomial(5, k)", "mod(k, 3)", "gcd(k, 6)", "lcm(k, 4)", "floor(k/2)", "max(k, 3)", "min(k, x)", "abs(k - 3)", "signum(k - 2)", "l[k]",
        "x*l[k]^2", "M[k, 1]", "length(makelist(j, j, 1, k))", "f(k)", "g(k)", "fib(k)", "coeff((1 + x)^4, x, k)", "hipow(x^k + 1, x)", "diff(x^3, x, k)", "diff(sin(k*x), x)", "integrate(x^k, x, 0, 1)",
        "integrate(cos((k - 1)*x), x, 0, pi)", "limit(sin(k*x)/x, x, 0)", "sum(j^k, j, 1, 3)", "sum(j, j, 1, k)", "determinant(matrix([k, 1], [1, k]))", "subst(x = k, x^2 + x)", "at(x^2, x = k)", "expand((x + k)^2)",
        "factor(x^2 - k^2)", "float(1/k)", "quotient(17, k)", "remainder(17, k)", "rhs(x = k)", "first([k, 1])", "if k = 2 then 7 else k", "if k < 3 then 1 else x", "if mod(k, 2) = 0 then k else -k",
        "if primep(k) then k else 0", "if k # 3 and k > 1 then k else 0", "block([s: 0], for j thru k do s: s + j, s)", "apply(max, [k, 4])", "rectform((1 + 2*i)^k)", "cabs(k + i)", "next_prime(k)", "denom(k/6)",
    ];
    let put = |b: &str, v: usize| {
        let c: Vec<char> = b.chars().collect();
        let word = |i: Option<usize>| i.and_then(|i| c.get(i)).is_some_and(|x| x.is_alphanumeric() || *x == '_');
        c.iter().enumerate().map(|(i, x)| if *x == 'k' && !word(i.checked_sub(1)) && !word(Some(i + 1)) { format!("({v})") } else { x.to_string() }).collect::<String>()
    };
    let mut wrong = Vec::new();
    for b in bodies {
        let by_hand: Vec<String> = (1..=5).map(|v| format!("({})", put(b, v))).collect();
        for (cell, want) in [
            (format!("makelist({b}, k, 1, 5)"), format!("[{}]", by_hand.join(", "))),
            (format!("sum({b}, k, 1, 5)"), by_hand.join(" + ")),
            (format!("product({b}, k, 1, 5)"), by_hand.join("*")),
        ] {
            let (got, want) = (lin(&format!("{pre}{cell}")), lin(&format!("{pre}{want}")));
            if got != want {
                wrong.push(format!("{cell}\n   da {got}\n   es {want}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
