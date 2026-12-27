//! Modo gráficas (una calculadora gráfica): cada línea que se escribe se dibuja y los nombres
//! sueltos (`a`, `b`, `k`…) son parámetros que se mueven con un deslizador.
//!
//! Lo que se entiende, escrito como en las celdas de cálculo:
//! - una expresión con `x` (o sin variables: una recta horizontal): `x^2 - 1`, `a*sin(b*x)`, `3`;
//! - `y = …` (o `… = y`); `f(x) := …` y `f(x) = …` definen `f` y la dibujan;
//! - cualquier otra ecuación con `x` e `y` es una curva implícita: `x^2 + y^2 = 4`, `x = 3`;
//! - un punto `(1, 2)` o `[1, 2]`; una lista de puntos `[[1, 2], [3, 4]]`;
//! - una curva paramétrica `[cos(t), sin(t)]`, con su intervalo si se quiere: `[t, t^2, -2, 2]`;
//! - `a = 3` (o `a: 3`) da a `a` su valor de partida (el del deslizador).
//!
//! También busca los puntos notables de una función en lo que se ve: raíces, máximos y
//! mínimos, el corte con el eje y, y los cortes entre dos funciones.

use std::f64::consts::PI;
use std::time::Duration;

use crate::eval::Session;
use crate::expr::{Expr, Rel};
use crate::{numeric, parse};

/// Lo que se dibuja de una línea.
#[derive(Clone, Debug)]
pub enum Figure {
    /// y = f(x)
    Function(Expr),
    /// F(x, y) = 0
    Implicit(Expr),
    /// (x(t), y(t)) con t de t0 a t1
    Parametric { x: Expr, y: Expr, t0: f64, t1: f64 },
    Points(Vec<(f64, f64)>),
    /// Recta tangente a f en x = a (pasa por (a, y) con pendiente `slope`).
    Tangent { f: Expr, a: f64, y: f64, slope: f64 },
    /// Polinomio de Taylor de f de grado n centrado en x = a.
    Taylor { f: Expr, poly: Expr, a: f64, y: f64, n: usize },
    /// La integral de f entre a y b, sombreada entre la curva y el eje.
    Area { f: Expr, a: f64, b: f64 },
    /// Una regla de integración numérica con n trozos, dibujada.
    Quadrature { f: Expr, a: f64, b: f64, n: usize, rule: Rule },
    /// Donde F(x, y) < 0 (`less`) o > 0 (con o sin el borde: `strict`), sombreado.
    Region { f: Expr, less: bool, strict: bool },
    /// No dibuja nada: define una función de varias variables o el valor de un parámetro.
    Definition,
}

/// Reglas de integración numérica (como en la práctica 4: cada trozo de ancho h).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// Rectángulos con la altura del punto medio.
    Midpoint,
    Trapezoid,
    /// Simpson: en cada trozo, la parábola por los extremos y el punto medio.
    Simpson,
}

impl Rule {
    pub fn name(self) -> &'static str {
        match self {
            Rule::Midpoint => "Rectángulos (punto medio)",
            Rule::Trapezoid => "Trapecios",
            Rule::Simpson => "Simpson",
        }
    }
}

/// Valor de la regla con n trozos (None si f no se puede calcular en algún punto).
pub fn quadrature(f: &Expr, a: f64, b: f64, n: usize, rule: Rule) -> Option<f64> {
    let fx = |x: f64| numeric::eval_at(f, "x", x).filter(|v| v.is_finite());
    let h = (b - a) / n as f64;
    let mut total = 0.0;
    for i in 0..n {
        let x0 = a + i as f64 * h;
        let x1 = x0 + h;
        total += match rule {
            Rule::Midpoint => h * fx(x0 + h / 2.0)?,
            Rule::Trapezoid => h / 2.0 * (fx(x0)? + fx(x1)?),
            Rule::Simpson => h / 6.0 * (fx(x0)? + 4.0 * fx(x0 + h / 2.0)? + fx(x1)?),
        };
    }
    Some(total)
}

/// Número corto para las notas (hasta 6 cifras significativas).
fn short(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return if v.is_finite() { "0".into() } else { v.to_string() };
    }
    let digits = (6 - 1 - v.abs().log10().floor() as i32).clamp(0, 12) as usize;
    let s = format!("{v:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" {
        "0".into()
    } else {
        s.replace('-', "−")
    }
}

/// Las construcciones que entiende el modo gráficas: (nombres, nombre canónico).
fn construction(name: &str) -> Option<&'static str> {
    match name {
        "tangente" | "tangent" | "recta_tangente" => Some("tangente"),
        "taylor" => Some("taylor"),
        "area" | "área" => Some("area"),
        "rectangulos" | "rectángulos" | "riemann" | "punto_medio" => Some("rectangulos"),
        "trapecios" | "trapecio" => Some("trapecios"),
        "simpson" => Some("simpson"),
        _ => None,
    }
}

/// Cómo se arrastra el punto de una línea directamente en el lienzo.
#[derive(Clone, Debug, PartialEq)]
pub enum DragTarget {
    /// Punto escrito con números `(2, 3)`: al arrastrar se actualiza el texto de la línea.
    Literal,
    /// Uno o los dos ejes corresponden a parámetros con deslizador (`(a, b)`, `(a, f(a))`, `tangente(f, a)`).
    Params { x: Option<String>, y: Option<String> },
}

#[derive(Clone, Debug)]
pub struct Item {
    pub figure: Figure,
    /// Qué es, si no basta con lo escrito («define f», «valor de partida de a»).
    pub note: Option<String>,
    /// Nombre de la función que define la línea (`f(x) := …`).
    pub name: Option<String>,
    /// Si el punto de esta línea se puede arrastrar en el lienzo, qué cambia al moverlo.
    pub drag: Option<DragTarget>,
}

#[derive(Debug, Default)]
pub struct Board {
    pub items: Vec<Result<Item, String>>,
    /// Nombres sueltos que necesitan un valor (un deslizador), por orden de aparición.
    pub params: Vec<String>,
    /// Valores de partida escritos (`a = 3`): nombre, valor y línea.
    pub initial: Vec<(String, f64, usize)>,
}

/// Tiempo máximo para entender una línea (se recalcula al mover un deslizador).
const LIMIT: Duration = Duration::from_millis(300);

/// Lo que dice una línea, antes de calcular nada.
enum Plan {
    Define(String, Vec<String>, Expr),
    Param(String, Expr),
    Function(Expr),
    Implicit(Expr),
    /// Dos expresiones (un punto o una curva paramétrica) y quizá el intervalo de t.
    Pair(Expr, Expr, Option<(Expr, Expr)>),
    PointList(Vec<Expr>),
    /// tangente(f, a), area(f, a, b), trapecios(f, a, b, n)…
    Construction(&'static str, Vec<Expr>),
    /// F(x, y) menor (o mayor) que 0
    Inequality(Expr, bool, bool),
}

fn has(e: &Expr, v: &str) -> bool {
    e.symbols().iter().any(|s| s == v)
}

fn axis_name(name: &str) -> Option<String> {
    ["x", "y", "t"].contains(&name).then(|| format!("«{name}» es una variable de las gráficas: usa otro nombre"))
}

fn plan(text: &str) -> Result<Plan, String> {
    let stmts = parse::parse(text).map_err(|e| e.msg)?;
    let e = match stmts.as_slice() {
        [] => return Err("Línea vacía".into()),
        [one] => one.expr.clone(),
        _ => return Err("Escribe una sola cosa en cada línea".into()),
    };
    let pair = |items: &[Expr]| -> Result<Plan, String> {
        match items {
            [a, b] => Ok(Plan::Pair(a.clone(), b.clone(), None)),
            [a, b, t0, t1] => Ok(Plan::Pair(a.clone(), b.clone(), Some((t0.clone(), t1.clone())))),
            _ => Err("Un punto lleva dos números: (x, y)".into()),
        }
    };
    match &e {
        Expr::Fun(n, a) if n == ":=" && a.len() == 2 => match &a[0] {
            Expr::Fun(f, params) => {
                let params: Vec<String> = params.iter().filter_map(|p| if let Expr::Sym(s) = p { Some(s.clone()) } else { None }).collect();
                Ok(Plan::Define(f.clone(), params, a[1].clone()))
            }
            _ => Err("Para definir una función escribe, por ejemplo, f(x) := x^2".into()),
        },
        Expr::Fun(n, a) if n == "assign" && a.len() == 2 => match &a[0] {
            Expr::Sym(s) => match axis_name(s) {
                Some(err) => Err(err),
                None => Ok(Plan::Param(s.clone(), a[1].clone())),
            },
            _ => Err("Para dar un valor escribe, por ejemplo, a = 3".into()),
        },
        Expr::Rel(Rel::Eq, l, r) => {
            let (l, r) = (&**l, &**r);
            if matches!(l, Expr::Sym(s) if s == "y") && !has(r, "y") {
                return Ok(Plan::Function(r.clone()));
            }
            if matches!(r, Expr::Sym(s) if s == "y") && !has(l, "y") {
                return Ok(Plan::Function(l.clone()));
            }
            if let Expr::Sym(s) = l {
                if s != "x" && !has(r, s) && !has(r, "x") && !has(r, "y") {
                    return match axis_name(s) {
                        Some(err) => Err(err),
                        None => Ok(Plan::Param(s.clone(), r.clone())),
                    };
                }
            }
            if let Expr::Fun(f, params) = l {
                let known = crate::eval::MATH_FUNCTIONS.contains(&f.as_str()) || crate::help::find(f).is_some();
                if !known && !params.is_empty() && params.iter().all(|p| matches!(p, Expr::Sym(_))) {
                    let names = params.iter().filter_map(|p| if let Expr::Sym(s) = p { Some(s.clone()) } else { None }).collect();
                    return Ok(Plan::Define(f.clone(), names, r.clone()));
                }
            }
            let f = Expr::Add(vec![l.clone(), Expr::Mul(vec![Expr::int(-1), r.clone()])]);
            if has(&f, "x") || has(&f, "y") {
                Ok(Plan::Implicit(f))
            } else {
                Err("Esa igualdad no tiene ni x ni y: no hay nada que dibujar".into())
            }
        }
        Expr::Rel(op, l, r) if *op != Rel::Ne => {
            let f = Expr::Add(vec![(**l).clone(), Expr::Mul(vec![Expr::int(-1), (**r).clone()])]);
            if !(has(&f, "x") || has(&f, "y")) {
                return Err("Esa desigualdad no tiene ni x ni y: no hay nada que dibujar".into());
            }
            Ok(Plan::Inequality(f, matches!(op, Rel::Lt | Rel::Le), matches!(op, Rel::Lt | Rel::Gt)))
        }
        Expr::Rel(..) => Err("«≠» no se puede dibujar".into()),
        Expr::Fun(n, args) if construction(n).is_some() => {
            let kind = construction(n).unwrap_or("area");
            let need = match kind {
                "tangente" => 2..=2,
                "area" => 3..=3,
                "taylor" => 3..=4,
                _ => 3..=4,
            };
            if !need.contains(&args.len()) {
                return Err(match kind {
                    "tangente" => "Uso: tangente(f, a), por ejemplo tangente(x^2, 1)".into(),
                    "taylor" => "Uso: taylor(f, a, n), por ejemplo taylor(sin(x), 0, 5)".into(),
                    "area" => "Uso: area(f, a, b), por ejemplo area(x^2, 0, 1)".into(),
                    _ => format!("Uso: {kind}(f, a, b, n), por ejemplo {kind}(x^2, 0, 1, 4)"),
                });
            }
            Ok(Plan::Construction(kind, args.clone()))
        }
        Expr::List(items) if !items.is_empty() && items.iter().all(|i| matches!(i, Expr::List(p) if p.len() == 2)) => Ok(Plan::PointList(items.clone())),
        Expr::List(items) => pair(items),
        Expr::Fun(n, items) if n == "progn" => pair(items),
        other => {
            if has(other, "y") {
                Err("Para una curva con y escribe una ecuación, por ejemplo x^2 + y^2 = 4".into())
            } else {
                Ok(Plan::Function(other.clone()))
            }
        }
    }
}

/// f(x) de una construcción: una expresión en x o el nombre de una función ya definida.
/// Un nombre de función solo (`sin`, o `g` si está definida) vale por su gráfica: g(x).
fn function_name(s: &Session, e: &Expr) -> Expr {
    match e {
        Expr::Sym(n) if is_function_name(s, n) => Expr::fun(n, vec![Expr::sym("x")]),
        other => other.clone(),
    }
}

fn is_function_name(s: &Session, n: &str) -> bool {
    s.funcs.iter().any(|(m, _, _)| m == n) || crate::eval::MATH_FUNCTIONS.contains(&n) || crate::eval::MATH_FUNCTIONS.contains(&crate::simplify::canonical_name(n))
}

fn construction_function(s: &mut Session, free: &mut Vec<String>, e: &Expr) -> Result<Expr, String> {
    // Un nombre suelto que no es una función conocida: no hay nada que construir con él.
    if let Expr::Sym(n) = e {
        if !is_function_name(s, n) && n != "x" {
            return Err(format!("No conozco la función «{n}»: defínela antes en otra línea, por ejemplo {n}(x) := x^2"));
        }
    }
    let e = function_name(s, e);
    let v = s.eval_limited(&e, LIMIT)?;
    if has(&v, "y") {
        return Err("La función no puede usar y".into());
    }
    collect_free(free, &v, &["x"]);
    Ok(v)
}

/// Un número de una construcción (None si le falta el valor de un parámetro).
fn construction_number(s: &mut Session, free: &mut Vec<String>, e: &Expr) -> Result<Option<f64>, String> {
    let v = s.eval_limited(e, LIMIT)?;
    collect_free(free, &v, &[]);
    Ok(number(&v))
}

/// Si `e` es el nombre de un parámetro arrastrable (no x, y, t ni una constante), lo devuelve.
fn drag_param(e: &Expr) -> Option<String> {
    match e {
        Expr::Sym(s) if s_is_free(s) && !["x", "y", "t"].contains(&s.as_str()) => Some(s.clone()),
        _ => None,
    }
}

/// tangente(f, a), taylor(f, a, n), area(f, a, b) y las reglas de integración: lo que se dibuja y su nota.
fn construct(s: &mut Session, free: &mut Vec<String>, kind: &'static str, args: &[Expr]) -> Result<Item, String> {
    let f = construction_function(s, free, &args[0])?;
    if kind == "taylor" {
        let (a_arg, n_arg) = if args.len() == 4 {
            if args[1] != Expr::sym("x") {
                return Err("Uso: taylor(f, a, n), por ejemplo taylor(sin(x), 0, 5)".into());
            }
            (&args[2], &args[3])
        } else {
            (&args[1], &args[2])
        };
        let drag = drag_param(a_arg).map(|p| DragTarget::Params { x: Some(p), y: None });
        let a_val = s.eval_limited(a_arg, LIMIT)?;
        collect_free(free, &a_val, &[]);
        let n_val = s.eval_limited(n_arg, LIMIT)?;
        collect_free(free, &n_val, &[]);
        let (Some(a), Some(nf)) = (number(&a_val), number(&n_val)) else {
            return Ok(Item { figure: Figure::Points(vec![]), note: None, name: None, drag: None });
        };
        if !(0.0..=15.0).contains(&nf) {
            return Err("El grado de Taylor tiene que estar entre 0 y 15".into());
        }
        let deg = nf.round() as usize;
        let y = numeric::eval_at(&f, "x", a).filter(|v| v.is_finite()).ok_or("La función no está definida en ese punto")?;
        let raw = s.eval_limited(&Expr::fun("taylor", vec![f.clone(), Expr::sym("x"), a_val, Expr::int(deg as i64)]), LIMIT)?;
        let poly = match raw {
            Expr::Fun(ref name, ref a) if name == "series" && !a.is_empty() => a[0].clone(),
            other => other,
        };
        if poly.contains_und() || matches!(&poly, Expr::Fun(name, _) if name == "taylor") || numeric::eval_at(&poly, "x", a).is_none_or(|v| !v.is_finite()) {
            return Err("No he podido calcular el polinomio de Taylor en ese punto".into());
        }
        let mut poly_txt = crate::text::linear(&poly);
        if poly_txt.chars().count() > 80 {
            poly_txt = format!("{}…", poly_txt.chars().take(77).collect::<String>());
        }
        let note = format!("Taylor de grado {deg} en x = {}: {poly_txt}", short(a));
        return Ok(Item { figure: Figure::Taylor { f, poly, a, y, n: deg }, note: Some(note), name: None, drag });
    }
    let mut nums = Vec::new();
    for e in &args[1..] {
        nums.push(construction_number(s, free, e)?);
    }
    // Falta el valor de algún parámetro: no se dibuja hasta que lo tenga.
    if nums.iter().any(|v| v.is_none()) {
        return Ok(Item { figure: Figure::Points(vec![]), note: None, name: None, drag: None });
    }
    let nums: Vec<f64> = nums.into_iter().flatten().collect();
    let at = |x: f64| numeric::eval_at(&f, "x", x).filter(|v| v.is_finite());
    match kind {
        "tangente" => {
            let drag = drag_param(&args[1]).map(|p| DragTarget::Params { x: Some(p), y: None });
            let a = nums[0];
            let y = at(a).ok_or("La función no está definida en ese punto")?;
            let df = crate::calculus::diff(&f, &Expr::sym("x"));
            let slope = numeric::eval_at(&df, "x", a).filter(|v| v.is_finite()).ok_or("La función no es derivable en ese punto")?;
            let n = y - slope * a;
            let line = match (short(slope).as_str(), short(n).as_str()) {
                ("0", n) => format!("y = {n}"),
                (m, "0") => format!("y = {m}·x"),
                (m, n) if n.starts_with('−') => format!("y = {m}·x − {}", &n['−'.len_utf8()..]),
                (m, n) => format!("y = {m}·x + {n}"),
            };
            Ok(Item { figure: Figure::Tangent { f, a, y, slope }, note: Some(format!("Tangente en x = {}: {line}", short(a))), name: None, drag })
        }
        "area" => {
            let (a, b) = (nums[0], nums[1]);
            // Exacta si se puede (en poco tiempo); si no, en decimal.
            let exact = s.eval_limited(&Expr::fun("integrate", vec![f.clone(), Expr::sym("x"), Expr::float(a), Expr::float(b)]), LIMIT).ok().filter(|v| !matches!(v, Expr::Fun(n, _) if n == "integrate"));
            let value = exact.as_ref().and_then(number).or_else(|| numeric::integrate_expr(&f, "x", &|x| at(x).unwrap_or(f64::NAN), a, b));
            let note = match value {
                Some(v) => format!("Integral de {} a {}: {}", short(a), short(b), short(v)),
                None => "No he podido calcular la integral (¿diverge?)".into(),
            };
            Ok(Item { figure: Figure::Area { f, a, b }, note: Some(note), name: None, drag: None })
        }
        _ => {
            let rule = match kind {
                "rectangulos" => Rule::Midpoint,
                "trapecios" => Rule::Trapezoid,
                _ => Rule::Simpson,
            };
            let (a, b) = (nums[0], nums[1]);
            let n = nums.get(2).copied().unwrap_or(1.0);
            if n < 1.0 || n.fract() != 0.0 || n > 500.0 {
                return Err("El número de trozos tiene que ser un entero entre 1 y 500".into());
            }
            let n = n as usize;
            let approx = quadrature(&f, a, b, n, rule).ok_or("La función no se puede calcular en algún punto del intervalo")?;
            let exact = numeric::integrate_expr(&f, "x", &|x| at(x).unwrap_or(f64::NAN), a, b);
            let note = match exact {
                Some(e) => format!("{} con n = {n}: {} · integral: {} · error: {}", rule.name(), short(approx), short(e), short((approx - e).abs())),
                None => format!("{} con n = {n}: {}", rule.name(), short(approx)),
            };
            Ok(Item { figure: Figure::Quadrature { f, a, b, n, rule }, note: Some(note), name: None, drag: None })
        }
    }
}

/// El número que vale una expresión sin variables (si lo vale).
fn number(e: &Expr) -> Option<f64> {
    numeric::approx(e).filter(|v| v.is_finite())
}

/// Entiende las líneas `texts`, con los parámetros que ya tienen valor en `values`.
pub fn build(texts: &[String], values: &[(String, f64)]) -> Board {
    let mut s = Session::new();
    for (n, v) in values {
        s.set_var(n, Expr::float(*v));
    }
    let given = |n: &str| values.iter().any(|(m, _)| m == n);
    let plans: Vec<Result<Plan, String>> = texts.iter().map(|t| plan(t)).collect();
    let mut board = Board::default();
    // Primero las definiciones y los valores de partida (así una línea puede usar una
    // función definida más abajo).
    for (k, p) in plans.iter().enumerate() {
        match p {
            Ok(Plan::Define(f, params, body)) => {
                let head = Expr::fun(f, params.iter().map(|p| Expr::sym(p)).collect());
                let _ = s.eval_limited(&Expr::fun(":=", vec![head, body.clone()]), LIMIT);
            }
            Ok(Plan::Param(name, rhs)) => {
                if let Some(v) = s.eval_limited(rhs, LIMIT).ok().as_ref().and_then(number) {
                    board.initial.push((name.clone(), v, k));
                    if !given(name) {
                        s.set_var(name, Expr::float(v));
                    }
                } else if let Ok(v) = s.eval_limited(rhs, LIMIT) {
                    s.set_var(name, v);
                }
            }
            _ => {}
        }
    }
    let mut free: Vec<String> = Vec::new();
    for p in plans {
        let item = match p {
            Err(e) => Err(e),
            Ok(Plan::Define(f, params, _)) => {
                if params.len() == 1 {
                    let x = Expr::sym("x");
                    match s.eval_limited(&Expr::fun(&f, vec![x]), LIMIT) {
                        Ok(v) if !has(&v, "y") => {
                            collect_free(&mut free, &v, &["x"]);
                            Ok(Item { figure: Figure::Function(v), note: None, name: Some(f), drag: None })
                        }
                        Ok(_) => Err("La función no puede usar y".into()),
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(Item { figure: Figure::Definition, note: Some(format!("define {f}")), name: Some(f), drag: None })
                }
            }
            Ok(Plan::Param(name, _)) => Ok(Item { figure: Figure::Definition, note: Some(format!("valor de partida de {name}")), name: None, drag: None }),
            Ok(Plan::Function(e)) => s.eval_limited(&function_name(&s, &e), LIMIT).and_then(|v| {
                if matches!(v, Expr::List(_) | Expr::Matrix(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Plot(_) | Expr::Rel(..)) {
                    return Err("Eso no es una función que se pueda dibujar".into());
                }
                if v.contains_und() {
                    return Err("Eso no está definido (por ejemplo, una división entre 0)".into());
                }
                collect_free(&mut free, &v, &["x"]);
                Ok(Item { figure: Figure::Function(v), note: None, name: None, drag: None })
            }),
            Ok(Plan::Implicit(e)) => s.eval_limited(&e, LIMIT).map(|v| {
                collect_free(&mut free, &v, &["x", "y"]);
                Item { figure: Figure::Implicit(v), note: None, name: None, drag: None }
            }),
            Ok(Plan::Pair(a_raw, b_raw, range)) => (|| {
                let px = drag_param(&a_raw);
                let py = drag_param(&b_raw);
                let literal = range.is_none() && a_raw.symbols().iter().all(|u| !s_is_free(u)) && b_raw.symbols().iter().all(|u| !s_is_free(u));
                let a = s.eval_limited(&a_raw, LIMIT)?;
                let b = s.eval_limited(&b_raw, LIMIT)?;
                if has(&a, "t") || has(&b, "t") {
                    let (t0, t1) = match range {
                        Some((t0, t1)) => {
                            let bad = || "El intervalo de t tiene que ser de números".to_string();
                            let t0 = s.eval_limited(&t0, LIMIT).ok().as_ref().and_then(number).ok_or_else(bad)?;
                            let t1 = s.eval_limited(&t1, LIMIT).ok().as_ref().and_then(number).ok_or_else(bad)?;
                            (t0, t1)
                        }
                        None => (0.0, 2.0 * PI),
                    };
                    collect_free(&mut free, &a, &["t"]);
                    collect_free(&mut free, &b, &["t"]);
                    return Ok(Item { figure: Figure::Parametric { x: a, y: b, t0, t1 }, note: None, name: None, drag: None });
                }
                collect_free(&mut free, &a, &[]);
                collect_free(&mut free, &b, &[]);
                let drag = if px.is_some() || py.is_some() {
                    Some(DragTarget::Params { x: px, y: py })
                } else if literal {
                    Some(DragTarget::Literal)
                } else {
                    None
                };
                match (number(&a), number(&b)) {
                    (Some(x), Some(y)) => Ok(Item { figure: Figure::Points(vec![(x, y)]), note: None, name: None, drag }),
                    _ if !a.symbols().is_empty() || !b.symbols().is_empty() => Ok(Item { figure: Figure::Points(vec![]), note: None, name: None, drag }),
                    _ => Err("Las coordenadas del punto tienen que ser números".to_string()),
                }
            })(),
            Ok(Plan::Construction(kind, args)) => construct(&mut s, &mut free, kind, &args),
            Ok(Plan::Inequality(f, less, strict)) => s.eval_limited(&f, LIMIT).map(|v| {
                collect_free(&mut free, &v, &["x", "y"]);
                Item { figure: Figure::Region { f: v, less, strict }, note: None, name: None, drag: None }
            }),
            Ok(Plan::PointList(items)) => (|| {
                let mut pts = Vec::new();
                for p in items {
                    let v = s.eval_limited(&p, LIMIT)?;
                    if let Expr::List(xy) = &v {
                        if let [x, y] = xy.as_slice() {
                            collect_free(&mut free, x, &[]);
                            collect_free(&mut free, y, &[]);
                            if let (Some(x), Some(y)) = (number(x), number(y)) {
                                pts.push((x, y));
                            }
                        }
                    }
                }
                Ok(Item { figure: Figure::Points(pts), note: None, name: None, drag: None })
            })(),
        };
        board.items.push(item);
    }
    // En el orden en que se escribieron (no en el de las expresiones ya calculadas).
    free.sort_by_key(|n| first_mention(texts, n).unwrap_or(usize::MAX));
    board.params = free;
    board
}

/// Dónde sale `name` por primera vez como palabra suelta (línea y posición).
fn first_mention(texts: &[String], name: &str) -> Option<usize> {
    let n: Vec<char> = name.chars().collect();
    if n.is_empty() {
        return None;
    }
    texts.iter().enumerate().find_map(|(k, t)| {
        let chars: Vec<char> = t.chars().collect();
        (0..chars.len().saturating_sub(n.len() - 1))
            .find(|&i| chars[i..].starts_with(&n) && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) && chars.get(i + n.len()).is_none_or(|c| !(c.is_alphanumeric() || *c == '_')))
            .map(|i| k * 100_000 + i)
    })
}

/// ¿Sale `name` como palabra suelta en alguna línea? (si no, su deslizador sobra)
pub fn mentioned(texts: &[String], name: &str) -> bool {
    first_mention(texts, name).is_some()
}

/// Apunta los nombres sueltos de `e` (menos los ejes) que todavía no tienen valor.
fn collect_free(free: &mut Vec<String>, e: &Expr, axes: &[&str]) {
    for v in e.symbols() {
        if !axes.contains(&v.as_str()) && !free.contains(&v) && s_is_free(&v) {
            free.push(v);
        }
    }
}

/// ¿Es un nombre que puede ser un parámetro? (no una constante ni una función conocida)
fn s_is_free(v: &str) -> bool {
    !crate::expr::CONSTANTS.contains(&v) && !v.starts_with('%') && !v.starts_with('§')
}

// ---------------------------------------------------------------------------
// Puntos notables
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Root,
    Max,
    Min,
    /// Corte con el eje y.
    YAxis,
    /// Corte entre dos funciones.
    Cross,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Root => "Raíz",
            Kind::Max => "Máximo",
            Kind::Min => "Mínimo",
            Kind::YAxis => "Corte con el eje y",
            Kind::Cross => "Corte",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Notable {
    pub x: f64,
    pub y: f64,
    pub kind: Kind,
}

/// Cuántos puntos se miran en el intervalo (y como mucho cuántos se dan de cada clase).
const GRID: usize = 800;
const MAX_POINTS: usize = 40;

fn grid(h: &dyn Fn(f64) -> Option<f64>, x0: f64, x1: f64) -> Vec<(f64, Option<f64>)> {
    (0..=GRID).map(|i| x0 + (x1 - x0) * i as f64 / GRID as f64).map(|x| (x, h(x).filter(|v| v.is_finite()))).collect()
}

/// Lo que se mueven los valores (para no tomar un polo por una raíz o un máximo).
fn scale(g: &[(f64, Option<f64>)]) -> f64 {
    let ys: Vec<f64> = g.iter().filter_map(|p| p.1).collect();
    if ys.is_empty() {
        return 1.0;
    }
    crate::plot::robust_span(&ys).max(1e-12)
}

/// Raíces de h en [x0, x1]: cambios de signo afinados por bisección (no los saltos de un polo).
fn roots(h: &dyn Fn(f64) -> Option<f64>, x0: f64, x1: f64) -> Vec<f64> {
    let g = grid(h, x0, x1);
    let sc = scale(&g);
    let mut out: Vec<f64> = Vec::new();
    for w in g.windows(2) {
        let ((a, fa), (b, fb)) = (w[0], w[1]);
        let (Some(fa), Some(fb)) = (fa, fb) else { continue };
        let r = if fa == 0.0 {
            Some(a)
        } else if fa * fb < 0.0 {
            let (mut lo, mut hi, mut flo) = (a, b, fa);
            for _ in 0..80 {
                let mid = (lo + hi) / 2.0;
                let Some(fm) = h(mid) else { break };
                if fm == 0.0 {
                    lo = mid;
                    hi = mid;
                    break;
                }
                if (fm < 0.0) == (flo < 0.0) {
                    lo = mid;
                    flo = fm;
                } else {
                    hi = mid;
                }
            }
            let r = (lo + hi) / 2.0;
            // En un polo el valor no se acerca a 0.
            h(r).filter(|v| v.abs() <= 1e-6 * (1.0 + sc)).map(|_| r)
        } else {
            None
        };
        if let Some(r) = r {
            if out.last().is_none_or(|l| (r - l).abs() > (x1 - x0) * 1e-6) {
                out.push(r);
            }
        }
        if out.len() >= MAX_POINTS {
            break;
        }
    }
    out
}

/// Afina un extremo de f entre a y b (sección áurea); `max` busca el máximo.
fn refine(f: &dyn Fn(f64) -> Option<f64>, mut a: f64, mut b: f64, max: bool) -> Option<f64> {
    let sign = if max { -1.0 } else { 1.0 };
    let g = |x: f64| f(x).map(|v| v * sign);
    let r = (5f64.sqrt() - 1.0) / 2.0;
    let (mut c, mut d) = (b - r * (b - a), a + r * (b - a));
    let (mut fc, mut fd) = (g(c)?, g(d)?);
    for _ in 0..80 {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - r * (b - a);
            fc = g(c)?;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + r * (b - a);
            fd = g(d)?;
        }
    }
    Some((a + b) / 2.0)
}

/// Raíces, máximos y mínimos y corte con el eje y de f(x) entre x0 y x1.
pub fn notable(f: &Expr, x0: f64, x1: f64) -> Vec<Notable> {
    let h = |x: f64| numeric::eval_at(f, "x", x);
    let mut out: Vec<Notable> = roots(&h, x0, x1).into_iter().map(|x| Notable { x, y: 0.0, kind: Kind::Root }).collect();
    let g = grid(&h, x0, x1);
    let sc = scale(&g);
    let mut extrema = 0;
    for i in 1..g.len() - 1 {
        let (Some(a), Some(v), Some(b)) = (g[i - 1].1, g[i].1, g[i + 1].1) else { continue };
        let kind = if v > a && v >= b {
            Kind::Max
        } else if v < a && v <= b {
            Kind::Min
        } else {
            continue;
        };
        // Junto a un polo los valores saltan mucho de un punto al siguiente.
        if (v - a).abs().max((v - b).abs()) > 0.05 * sc {
            continue;
        }
        let Some(x) = refine(&h, g[i - 1].0, g[i + 1].0, kind == Kind::Max) else { continue };
        let Some(y) = h(x).filter(|y| y.is_finite()) else { continue };
        out.push(Notable { x, y, kind });
        extrema += 1;
        if extrema >= MAX_POINTS {
            break;
        }
    }
    if x0 < 0.0 && 0.0 < x1 {
        if let Some(y) = h(0.0).filter(|y| y.is_finite()) {
            out.push(Notable { x: 0.0, y, kind: Kind::YAxis });
        }
    }
    out
}

/// Cortes entre las funciones f y g entre x0 y x1.
pub fn crossings(f: &Expr, g: &Expr, x0: f64, x1: f64) -> Vec<Notable> {
    let h = |x: f64| Some(numeric::eval_at(f, "x", x)? - numeric::eval_at(g, "x", x)?);
    roots(&h, x0, x1).into_iter().filter_map(|x| numeric::eval_at(f, "x", x).map(|y| Notable { x, y, kind: Kind::Cross })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn at(e: &Figure, x: f64) -> f64 {
        match e {
            Figure::Function(f) => numeric::eval_at(f, "x", x).unwrap(),
            _ => panic!("no es una función: {e:?}"),
        }
    }

    #[test]
    fn lo_que_se_escribe_se_entiende() {
        let b = build(&lines(&["x^2 - 1", "y = 2x + 1", "f(x) := x^3", "f(x) + 1", "x^2 + y^2 = 4", "x = 3", "(1, 2)", "[[0, 0], [1, 1]]", "[cos(t), sin(t)]", "g(x) = sin(x)", "5"]), &[]);
        assert!(b.params.is_empty(), "{:?}", b.params);
        let fig = |k: usize| &b.items[k].as_ref().unwrap().figure;
        assert_eq!(at(fig(0), 3.0), 8.0);
        assert_eq!(at(fig(1), 2.0), 5.0);
        assert_eq!(at(fig(2), 2.0), 8.0);
        assert_eq!(b.items[2].as_ref().unwrap().name.as_deref(), Some("f"));
        assert_eq!(at(fig(3), 2.0), 9.0);
        assert!(matches!(fig(4), Figure::Implicit(_)));
        assert!(matches!(fig(5), Figure::Implicit(_)));
        assert!(matches!(fig(6), Figure::Points(p) if p == &vec![(1.0, 2.0)]));
        assert!(matches!(fig(7), Figure::Points(p) if p.len() == 2));
        assert!(matches!(fig(8), Figure::Parametric { t1, .. } if (*t1 - 2.0 * PI).abs() < 1e-12));
        assert!((at(fig(9), 1.0) - 1f64.sin()).abs() < 1e-12);
        assert_eq!(at(fig(10), 7.0), 5.0);
    }

    #[test]
    fn parametros_con_deslizador() {
        let b = build(&lines(&["a*sin(b*x)", "y = m x + n"]), &[]);
        assert_eq!(b.params, vec!["a", "b", "m", "n"]);
        let values: Vec<(String, f64)> = vec![("a".into(), 2.0), ("b".into(), 1.0), ("m".into(), 3.0), ("n".into(), -1.0)];
        let b = build(&lines(&["a*sin(b*x)", "y = m x + n"]), &values);
        assert!(b.params.is_empty());
        assert!((at(&b.items[0].as_ref().unwrap().figure, PI / 2.0) - 2.0).abs() < 1e-12);
        assert_eq!(at(&b.items[1].as_ref().unwrap().figure, 1.0), 2.0);
        // «a = 3» da el valor de partida; con el deslizador ya puesto, manda el deslizador.
        let b = build(&lines(&["a = 3", "a x"]), &[]);
        assert!(b.params.is_empty());
        assert_eq!(b.initial, vec![("a".to_string(), 3.0, 0)]);
        assert_eq!(at(&b.items[1].as_ref().unwrap().figure, 2.0), 6.0);
        let b = build(&lines(&["a = 3", "a x"]), &[("a".into(), 0.5)]);
        assert_eq!(at(&b.items[1].as_ref().unwrap().figure, 2.0), 1.0);
    }

    #[test]
    fn construcciones_de_analisis() {
        let b = build(&lines(&["f(x) := x^2", "tangente(f, 1)", "area(x^2, 0, 1)", "trapecios(x^2, 0, 1, 4)", "simpson(x^3, 0, 2)", "rectangulos(x^2, 0, 1, 2)", "y < x^2", "x^2 + y^2 >= 4", "tangente(x^2, a)"]), &[]);
        assert_eq!(b.params, vec!["a"]);
        let it = |k: usize| b.items[k].as_ref().unwrap_or_else(|e| panic!("línea {k}: {e}"));
        assert!(matches!(it(1).figure, Figure::Tangent { a, y, slope, .. } if a == 1.0 && y == 1.0 && slope == 2.0));
        assert_eq!(it(1).note.as_deref(), Some("Tangente en x = 1: y = 2·x − 1"));
        assert!(matches!(it(2).figure, Figure::Area { a, b, .. } if a == 0.0 && b == 1.0));
        assert_eq!(it(2).note.as_deref(), Some("Integral de 0 a 1: 0.333333"));
        // Trapecios con 4 trozos para x² en [0, 1]: 0.34375; Simpson es exacto en cúbicas (4).
        assert!(it(3).note.as_deref().unwrap().starts_with("Trapecios con n = 4: 0.34375 · integral: 0.333333"));
        let Figure::Quadrature { f, a, b: bb, n, rule } = &it(4).figure else { panic!() };
        assert_eq!((*n, *rule), (1, Rule::Simpson));
        assert!((quadrature(f, *a, *bb, *n, *rule).unwrap() - 4.0).abs() < 1e-12);
        assert!(it(5).note.as_deref().unwrap().starts_with("Rectángulos (punto medio) con n = 2: 0.3125"));
        assert!(matches!(it(6).figure, Figure::Region { less: true, strict: true, .. }));
        assert!(matches!(it(7).figure, Figure::Region { less: false, strict: false, .. }));
        // Con el parámetro ya puesto, la tangente se calcula.
        let b = build(&lines(&["tangente(x^2, a)"]), &[("a".into(), 3.0)]);
        assert!(matches!(b.items[0].as_ref().unwrap().figure, Figure::Tangent { y, slope, .. } if y == 9.0 && slope == 6.0));
        // Un nombre de función solo se dibuja (no es un deslizador).
        let b = build(&lines(&["g(x) := x^2", "g", "sin", "tangente(g, 2)", "tangente(cos, 0)"]), &[]);
        assert!(b.params.is_empty(), "{:?}", b.params);
        assert_eq!(at(&b.items[1].as_ref().unwrap().figure, 3.0), 9.0);
        assert!((at(&b.items[2].as_ref().unwrap().figure, 1.0) - 1f64.sin()).abs() < 1e-12);
        assert!(matches!(b.items[4].as_ref().unwrap().figure, Figure::Tangent { y, slope, .. } if y == 1.0 && slope == 0.0));
        // Taylor dibujado: con f nombrada, expresión directa, formato de 4 args y con parámetros.
        let b = build(&lines(&["taylor(sin(x), 0, 5)", "taylor(exp(x), x, 0, 3)", "taylor(cos(x), a, n)"]), &[]);
        assert_eq!(b.params, vec!["a", "n"]);
        let Figure::Taylor { poly, a, y, n, .. } = &b.items[0].as_ref().unwrap().figure else { panic!() };
        assert_eq!((*a, *y, *n), (0.0, 0.0, 5));
        assert!((numeric::eval_at(poly, "x", 1.0).unwrap() - (1.0 - 1.0 / 6.0 + 1.0 / 120.0)).abs() < 1e-12);
        assert!(b.items[0].as_ref().unwrap().note.as_deref().unwrap().starts_with("Taylor de grado 5 en x = 0:"));
        assert!(matches!(b.items[1].as_ref().unwrap().figure, Figure::Taylor { n: 3, .. }));
        let b = build(&lines(&["taylor(cos(x), a, n)"]), &[("a".into(), 0.0), ("n".into(), 4.0)]);
        assert!(matches!(b.items[0].as_ref().unwrap().figure, Figure::Taylor { n: 4, .. }));
        // Puntos arrastrables: literal, con parámetros y punto de tangencia/Taylor.
        let b = build(&lines(&["(2, 3)", "(a, b)", "(a, a^2)", "tangente(x^2, a)", "taylor(sin(x), a, 3)"]), &[("a".into(), 1.0), ("b".into(), 2.0)]);
        assert_eq!(b.items[0].as_ref().unwrap().drag, Some(DragTarget::Literal));
        assert_eq!(b.items[1].as_ref().unwrap().drag, Some(DragTarget::Params { x: Some("a".into()), y: Some("b".into()) }));
        assert_eq!(b.items[2].as_ref().unwrap().drag, Some(DragTarget::Params { x: Some("a".into()), y: None }));
        assert_eq!(b.items[3].as_ref().unwrap().drag, Some(DragTarget::Params { x: Some("a".into()), y: None }));
        assert_eq!(b.items[4].as_ref().unwrap().drag, Some(DragTarget::Params { x: Some("a".into()), y: None }));
        // Errores
        let b = build(&lines(&["tangente(x^2)", "trapecios(x^2, 0, 1, 0)", "tangente(1/x, 0)", "x != 2", "tangente(f, 1)", "1/0", "taylor(sin(x), 0)", "taylor(sin(x), 0, 20)", "taylor(1/x, 0, 3)"]), &[]);
        assert!(b.items[4].as_ref().is_err_and(|e| e.contains("No conozco la función «f»")));
        assert!(b.items.iter().all(|i| i.is_err()), "{:?}", b.items);
    }

    /// Líneas al azar (con letras, números, operadores y las construcciones): nunca falla, y
    /// lo que se dibuja se puede muestrear y buscar sus puntos notables sin fallar.
    #[test]
    fn lineas_al_azar() {
        let pieces = ["x", "y", "a", "t", "2", "0", "^", "+", "-", "*", "/", "(", ")", "[", "]", ",", "=", "<", "sin", "log", "1/x", "tangente(", "taylor(", "area(", "trapecios(", "f(x):=", "%pi", " "];
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..1500 {
            let lines: Vec<String> = (0..1 + next() % 3).map(|_| (0..1 + next() % 8).map(|_| pieces[(next() % pieces.len() as u64) as usize]).collect()).collect();
            let b = build(&lines, &[("a".into(), 0.7)]);
            for it in b.items.iter().flatten() {
                if let Figure::Function(f) = &it.figure {
                    let _ = crate::plot::sample_function(f, "x", -3.0, 3.0, 200);
                    let _ = notable(f, -3.0, 3.0);
                }
                if let Figure::Quadrature { f, a, b, n, rule } = &it.figure {
                    let _ = quadrature(f, *a, *b, *n, *rule);
                }
            }
        }
    }

    #[test]
    fn errores_claros() {
        let b = build(&lines(&["x^2 +", "x + y", "1 = 2", "x: 3", "(1, 2, 3)", "sin(x); cos(x)"]), &[]);
        for (k, it) in b.items.iter().enumerate() {
            assert!(it.is_err(), "la línea {k} tenía que dar error: {:?}", it);
        }
    }

    #[test]
    fn puntos_notables() {
        let f = parse::parse_expr("x^2 - 1").unwrap();
        let f = crate::simplify::simplify(&f);
        let n = notable(&f, -3.0, 3.0);
        let roots: Vec<f64> = n.iter().filter(|p| p.kind == Kind::Root).map(|p| p.x).collect();
        assert_eq!(roots.len(), 2);
        assert!((roots[0] + 1.0).abs() < 1e-9 && (roots[1] - 1.0).abs() < 1e-9, "{roots:?}");
        let min: Vec<&Notable> = n.iter().filter(|p| p.kind == Kind::Min).collect();
        assert_eq!(min.len(), 1);
        assert!(min[0].x.abs() < 1e-6 && (min[0].y + 1.0).abs() < 1e-9);
        assert!(n.iter().any(|p| p.kind == Kind::YAxis && (p.y + 1.0).abs() < 1e-12));
        // 1/x: ni raíz ni extremo en el polo.
        let g = crate::simplify::simplify(&parse::parse_expr("1/x").unwrap());
        let n = notable(&g, -2.0, 2.0);
        assert!(n.iter().all(|p| p.kind == Kind::YAxis), "{n:?}");
        // sen x en [0, 7]: raíces 0 (borde), π, 2π; máximo en π/2 y mínimo en 3π/2.
        let s = crate::simplify::simplify(&parse::parse_expr("sin(x)").unwrap());
        let n = notable(&s, 0.5, 7.0);
        let r: Vec<f64> = n.iter().filter(|p| p.kind == Kind::Root).map(|p| p.x).collect();
        assert!(r.len() == 2 && (r[0] - PI).abs() < 1e-9 && (r[1] - 2.0 * PI).abs() < 1e-9, "{r:?}");
        assert!(n.iter().any(|p| p.kind == Kind::Max && (p.x - PI / 2.0).abs() < 1e-6));
        assert!(n.iter().any(|p| p.kind == Kind::Min && (p.x - 1.5 * PI).abs() < 1e-6));
        // Cortes entre x² y x + 2: en −1 y en 2.
        let a = crate::simplify::simplify(&parse::parse_expr("x^2").unwrap());
        let b = crate::simplify::simplify(&parse::parse_expr("x + 2").unwrap());
        let c = crossings(&a, &b, -5.0, 5.0);
        assert_eq!(c.len(), 2);
        assert!((c[0].x + 1.0).abs() < 1e-9 && (c[1].x - 2.0).abs() < 1e-9 && (c[1].y - 4.0).abs() < 1e-9);
    }
}
