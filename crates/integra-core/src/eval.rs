//! La sesión: variables, funciones definidas, resultados anteriores y todas las órdenes.

use std::time::{Duration, Instant};

#[path = "avanzado.rs"]
pub mod avanzado;

use crate::calculus::{self, ratsimp_if_smaller, Dir};
use crate::expr::{Expr, Rel};
use crate::matrix;
use crate::num::Num;
use crate::numeric;
use crate::parse::{self, ParseError};
use crate::plot::{self, Curve, PlotSpec};
use crate::poly::{self, expand, factor, ratsimp, together, unfactor};
use crate::simplify::{self, add, canonical_name, div, func, mul, neg, num_den, pow, simplify, sub};
use crate::solve;
use crate::text;

/// Un resultado que se muestra.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    /// Número del resultado (%o1, %o2…).
    pub label: usize,
    pub value: Expr,
    /// Aclaración para quien lo lee («soluciones aproximadas», «no hay primitiva»…).
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CellError {
    pub msg: String,
    /// Posición (en caracteres) del error dentro de la celda, si es de escritura.
    pub pos: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellResult {
    pub outputs: Vec<Output>,
    pub error: Option<CellError>,
}

/// Tiempo máximo de una orden antes de rendirse (se puede parar antes con «Parar»).
pub const TIME_LIMIT: Duration = Duration::from_secs(60);

/// Entradas (clave -> valor) de un array asociativo sin declarar (`a[i]: valor`).
pub type ArrayEntries = Vec<(Vec<Expr>, Expr)>;

#[derive(Default)]
pub struct Session {
    /// Variables con valor, en el orden en que se definieron.
    pub vars: Vec<(String, Expr)>,
    /// Funciones definidas: nombre → (parámetros, cuerpo).
    pub funcs: Vec<(String, Vec<String>, Expr)>,
    /// Arrays asociativos sin declarar (`a[i]: valor`, `a[i, j]: valor`).
    pub arrays: Vec<(String, ArrayEntries)>,
    /// Suposiciones activas de `assume(x > 0, ...)`.
    pub assumptions: Vec<Expr>,
    pub history: Vec<Expr>,
    deadline: Option<Instant>,
    depth: u32,
    note: Option<String>,
    /// Líneas de `print` pendientes de mostrar.
    printed: Vec<Expr>,
    /// Valor de `return(…)` mientras sube hasta su bloque.
    ret: Option<Expr>,
    /// «if» sin decidir anidados (para no recurrir sin fin con funciones recursivas).
    undecided: u32,
    /// Si alguien lo pone a `true` (botón «Parar»), el cálculo se detiene en cuanto pueda.
    pub cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Tiempo máximo de cada orden (si no se dice, `TIME_LIMIT`).
    pub time_limit: Option<Duration>,
}

/// Órdenes que no salen en la ayuda por su nombre: no son funciones sin definir.
const UNLISTED: &[&str] = &[
    ":=", "algsys", "allroots", "apply", "assign", "assign_index", "batchload", "concat", "disp", "display", "equal", "ev", "evenp", "for_in", "index", "inpart", "lambda", "lmax", "lmin", "load", "loop",
    "lopow", "matpow", "notequal", "oddp", "part", "print", "quad_qag", "quad_qags", "quotient", "realroots", "remainder", "rest", "return", "romberg", "sconcat", "set", "sublist",
];

/// Señales internas de control (no son errores para quien usa el programa).
const BREAK: &str = "§break";
const RETURN: &str = "§return";

type R = Result<Expr, String>;

/// Nombre canónico de una orden (alias en español y de Maxima).
pub fn command_alias(name: &str) -> &str {
    match name {
        "derivar" | "derivada" | "derivative" | "D" => "diff",
        "integrar" | "integral" | "primitiva" => "integrate",
        "limite" | "límite" | "lim" => "limit",
        "resolver" | "solucionar" | "solucion" => "solve",
        "factorizar" | "factorise" | "factorize" => "factor",
        "desarrollar" | "expandir" => "expand",
        "simplificar" | "fullsimplify" | "fullratsimp" => "simplify",
        "combinar" | "comun_denominador" => "together",
        "fracciones_simples" | "apart" => "partfrac",
        "sustituir" => "subst",
        "decimal" | "numerico" | "numer" | "N" => "float",
        "wxplot3d" | "grafica3d" | "superficie" => "plot3d",
        "curva3d" | "parametrica3d" | "paramétrica3d" => "parametric3d",
        "puntos3d" => "points3d",
        "suma" => "sum",
        "producto" => "product",
        "serie" | "series" => "taylor",
        "matriz" | "Matrix" => "matrix",
        "determinante" | "det" => "determinant",
        "inversa" | "inv" | "inverse" => "invert",
        "traspuesta" | "transpuesta" => "transpose",
        "rango" => "rank",
        "identidad" | "identity" => "ident",
        "traza" | "mat_trace" => "trace",
        "autovalores" | "valores_propios" | "eigenvals" => "eigenvalues",
        "autovectores" | "vectores_propios" | "eigenvects" => "eigenvectors",
        "escalonada" | "rref" => "echelon",
        "dibujar" | "grafica" | "gráfica" | "plot2d" | "wxplot2d" | "graficar" => "plot",
        "parametrica" | "paramétrica" => "parametric",
        "implicita" | "implícita" | "implicit_plot" | "wximplicit_plot" => "implicit",
        "puntos" | "discrete" => "points",
        "raiz_numerica" | "nsolve" | "fsolve" => "find_root",
        "es_primo" | "isprime" => "primep",
        "forma_jordan" | "jordan_form" => "jordan",
        "siguiente_primo" => "next_prime",
        "mcd" => "gcd",
        "mcm" => "lcm",
        "numerador" => "num",
        "denominador" => "denom",
        "longitud" | "len" => "length",
        "ordenar" => "sort",
        "tabla" | "lista" => "makelist",
        "borrar" | "olvidar" => "kill",
        "divisores" => "divisors",
        "cociente" => "quotient",
        "resto" => "remainder",
        "dividir" => "divide",
        "parte_real" => "realpart",
        "parte_imaginaria" => "imagpart",
        "conjugado" => "conjugate",
        "modulo" | "módulo" | "cabs" => "cabs",
        "argumento" => "carg",
        "forma_binomica" => "rectform",
        "polinomio_caracteristico" | "charpoly" => "charpoly",
        "latex" => "tex",
        "texto" => "string",
        "fila" => "row",
        "columna" => "col",
        "ceros" => "zeromatrix",
        "aleatorio" => "random",
        "edo" | "dsolve" | "desolve" | "resolver_edo" => "ode2",
        "runge_kutta" | "rk4" => "rk",
        "invlaplace" | "laplace_inversa" | "inverse_laplace_transform" => "ilt",
        "laplace_transform" => "laplace",
        "mat_exp" | "exp_matriz" => "expm",
        "nucleo" | "núcleo" | "kernel" => "nullspace",
        "serie_fourier" | "fourier_series" => "fourier",
        "gradiente" | "gradient" => "grad",
        "divergencia" | "divergence" => "div",
        "rotacional" | "rot" => "curl",
        "laplaciano" => "laplacian",
        "producto_vectorial" => "cross",
        "producto_escalar" => "dot",
        "norma" => "norm",
        "media" | "promedio" => "mean",
        "mediana" => "median",
        "varianza" => "variance",
        "desviacion" | "desviación" | "stdev" => "std",
        "regresion" | "regresión" | "ajuste" => "polyfit",
        "campo_direcciones" | "campo_vectorial" | "quiver" => "plotdf",
        "curvas_nivel" | "contorno" => "contour_plot",
        "steps" | "explicar" => "pasos",
        // Curso de Análisis (Temas 1–9)
        "periodico" | "periódico" | "fraccion_periodica" | "fracción_periódica" => "repeating_decimal",
        "sucesion_recurrente" | "sucesión_recurrente" | "recurrencia" => "recurrence",
        "convergencia" | "caracter_serie" | "carácter_serie" | "criterio_serie" => "series_test",
        "dominio" => "domain",
        "asintotas" | "asíntotas" => "asymptotes",
        "continuidad" | "discontinuidades" => "continuity",
        "inversa_func" | "funcion_inversa" | "función_inversa" => "inverse_fn",
        "recta_tangente" | "tangente" => "tangent_line",
        "recta_normal" | "normal" => "normal_line",
        "derivabilidad" => "differentiability",
        "extremos" => "extrema",
        "inflexion" | "inflexión" | "puntos_inflexion" => "inflection",
        "monotonia" | "monotonía" => "monotonicity",
        "concavidad" => "concavity",
        "estudio" | "estudio_funcion" => "study",
        "valor_medio" | "rolle" | "teorema_valor_medio" => "mvt",
        "derivada_implicita" | "derivada_implícita" => "impdiff",
        "suma_riemann" => "riemann",
        "área" => "area",
        "longitud_arco" => "arc_length",
        "volumen_revolucion" | "volumen_revolución" => "volume_rev",
        "biseccion" | "bisección" => "bisection",
        "secante" => "secant",
        "punto_fijo" => "fixed_point",
        "newton_convergencia" => "newton_check",
        "interpolacion_newton" | "interpolación_newton" => "newton_interp",
        "diferencias_divididas" => "divided_differences",
        "spline_sujeto" => "cspline_clamped",
        "error_interpolacion" | "error_interpolación" => "interp_error",
        "rectangulo_izq" | "rectángulo_izq" | "rectangulo" => "rect_left",
        "rectangulo_der" | "rectángulo_der" => "rect_right",
        "punto_medio" => "midpoint",
        "trapecio" | "trapecios" => "trapezoid",
        "cuadratura_gauss" => "gauss_quad",
        "error_cuadratura" => "quad_error",
        // Ampliaciones avanzadas (multivariable, álgebra lineal, teoría de números, señal, probabilidad)
        "integral_doble" => "integrate2",
        "integral_triple" => "integrate3",
        "multiplicadores_lagrange" => "lagrange_opt",
        "plano_tangente" => "tangent_plane",
        "derivada_direccional" => "directional_diff",
        "integral_linea" | "integral_línea" => "line_integral",
        "potencial" => "potential",
        "pseudoinversa" => "pinv",
        "diagonalizar" => "diagonalize",
        "numero_condicion" | "número_condición" => "cond",
        "resultante" => "resultant",
        "discriminante" => "discriminant",
        "sistema_edo" => "ode_system",
        "resolver_cubica" | "resolver_cúbica" => "cardano",
        "euler_phi" | "phi_euler" => "totient",
        "euclides_extendido" => "egcd",
        "inverso_modular" => "invmod",
        "potencia_mod" => "power_mod",
        "teorema_chino" => "crt",
        "fibonacci" => "fib",
        "fraccion_continua" | "fracción_continua" => "cf",
        "convergente" => "cf_value",
        "convolucion" | "convolución" => "convolve",
        "covarianza" => "cov",
        "correlacion" | "correlación" => "corr",
        // Fase 3: análisis complejo, polinomios ortogonales, optimización exacta, recurrencias, superficies y probabilidad
        "residuo" => "residue",
        "polos" => "poles",
        "serie_laurent" => "laurent",
        "legendre" => "legendre_p",
        "chebyshev" => "chebyshev_t",
        "hermite" => "hermite_h",
        "laguerre" => "laguerre_l",
        "armonico" | "armónico" => "harmonic",
        "particiones" => "partitions",
        "psi" => "digamma",
        "programacion_lineal" | "programación_lineal" | "simplex" => "linprog",
        "minimizar" => "minimize",
        "jacobiana" => "jacobian",
        "hessiana" => "hessian",
        "integral_superficie" => "surface_integral",
        "resolver_recurrencia" => "rsolve",
        "kronecker" => "kron",
        "minimos_cuadrados" | "mínimos_cuadrados" => "least_squares",
        "polinomio_minimo" | "polinomio_mínimo" => "minpoly",
        "potencia_simbolica" | "potencia_simbólica" => "mat_pow_sym",
        other => avanzado::alias(other),
    }
}

/// Funciones matemáticas que simplifica `simplify::func`.
pub const MATH_FUNCTIONS: [&str; 76] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "exp", "log", "log10", "log2", "sqrt", "cbrt", "abs", "sign", "signum", "floor", "ceil", "round", "truncate", "factorial", "gamma", "binomial", "mod", "max", "min", "gcd", "lcm", "erf", "erfc", "erfi", "fact", "sen", "ln", "zeta", "Si", "Ci", "Ei", "li", "fresnel_s", "fresnel_c", "delta", "unit_step", "bessel_j", "beta", "lambertw", "elliptic_k", "elliptic_e", "dilog", "normal_pdf", "normal_cdf", "normal_inv", "digamma",
    "polygamma", "polylog", "bessel_i", "bessel_y", "bessel_k", "airy_ai", "airy_bi", "airy_dai", "airy_dbi", "jacobi_sn", "jacobi_cn", "jacobi_dn", "elliptic_f", "elliptic_ei",
];

/// Primera función de `e` que ni es de las matemáticas ni tiene forma propia: una `f(x)`
/// que el usuario no ha definido (lo que se evalúa ya lleva sustituidas las definidas).
fn unknown_function(e: &Expr) -> Option<String> {
    match e {
        Expr::Fun(name, args) => {
            let known = is_math_function(name) || name.starts_with('§') || matches!(name.as_str(), "if" | "charfun2" | "diff" | "integrate" | "sum" | "product" | "limit" | "factored" | "and" | "or" | "not" | "index");
            if !known && !args.is_empty() {
                return Some(name.clone());
            }
            args.iter().find_map(unknown_function)
        }
        Expr::Add(v) | Expr::Mul(v) | Expr::List(v) => v.iter().find_map(unknown_function),
        Expr::Pow(a, b) | Expr::Rel(_, a, b) => unknown_function(a).or_else(|| unknown_function(b)),
        _ => None,
    }
}

/// Número al azar en [0, 1). La semilla sale del reloj la primera vez y después cada
/// número sale del anterior (splitmix64): antes se miraba el reloj en cada llamada y dos
/// llamadas seguidas daban el mismo número.
fn next_random() -> f64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static STATE: AtomicU64 = AtomicU64::new(0);
    let mut s = STATE.load(Ordering::Relaxed);
    if s == 0 {
        s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
    }
    s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    STATE.store(s, Ordering::Relaxed);
    let mut z = s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

fn is_math_function(name: &str) -> bool {
    MATH_FUNCTIONS.contains(&name)
}

/// Variable principal de una expresión: `x` si está; si no, la única que haya.
pub fn main_var(e: &Expr) -> Option<String> {
    let s = e.symbols();
    if s.iter().any(|v| v == "x") {
        return Some("x".into());
    }
    if s.len() == 1 {
        return Some(s[0].clone());
    }
    for v in ["t", "y", "z", "n", "k"] {
        if s.iter().any(|w| w == v) {
            return Some(v.into());
        }
    }
    None
}

fn sym_name(e: &Expr, what: &str) -> Result<String, String> {
    match e {
        Expr::Sym(s) => Ok(s.clone()),
        _ => Err(format!("{what} tiene que ser un nombre de variable, como x")),
    }
}

/// x(t) con x una incógnita que depende de t: se protege para que no se lea como el producto x·t.
fn protect_calls(e: &Expr, unknown: &dyn Fn(&str) -> bool, vars: &[String]) -> Expr {
    match e {
        Expr::Fun(n, a) if a.len() == 1 && matches!(&a[0], Expr::Sym(s) if vars.contains(s)) && unknown(n) => Expr::fun("quote", vec![e.clone()]),
        Expr::Fun(n, a) if n == "quote" && a.len() == 1 && matches!(&a[0], Expr::Fun(..)) => {
            let Expr::Fun(f, b) = &a[0] else { return e.clone() };
            Expr::fun("quote", vec![Expr::Fun(f.clone(), b.iter().map(|u| protect_calls(u, unknown, vars)).collect())])
        }
        o => o.map(|u| protect_calls(u, unknown, vars)),
    }
}

/// Convierte `diff(y, x, ...)` sin comilla dentro de `ode2` en `'diff(y, x, ...)`.
fn quote_ode_diffs(e: &Expr, y: &str, x: &str) -> Expr {
    match e {
        Expr::Fun(name, args) if command_alias(canonical_name(name)) == "diff" && args.len() >= 2 => {
            let is_y = match &args[0] {
                Expr::Sym(s) => s == y,
                Expr::Fun(f, a) => f == y && a.len() == 1 && a[0].is_sym(x),
                _ => false,
            };
            if is_y && args[1].is_sym(x) {
                return Expr::fun("quote", vec![Expr::fun("diff", args.clone())]);
            }
            Expr::Fun(name.clone(), args.iter().map(|a| quote_ode_diffs(a, y, x)).collect())
        }
        Expr::Fun(name, args) if name == "quote" => e.clone(),
        other => other.map(|u| quote_ode_diffs(u, y, x)),
    }
}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    /// Olvida todo (variables, funciones y resultados).
    pub fn reset(&mut self) {
        let (cancel, limit) = (self.cancel.take(), self.time_limit);
        *self = Session::default();
        self.cancel = cancel;
        self.time_limit = limit;
    }

    pub fn var(&self, name: &str) -> Option<&Expr> {
        self.vars.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    pub fn set_var(&mut self, name: &str, v: Expr) {
        match self.vars.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = v,
            None => self.vars.push((name.to_string(), v)),
        }
    }

    /// ¿Está activa la opción global `numer: true`?
    pub fn numer_on(&self) -> bool {
        matches!(self.var("numer"), Some(Expr::Bool(true)))
    }

    fn set_array(&mut self, name: &str, key: Vec<Expr>, val: Expr) {
        if let Some((_, entries)) = self.arrays.iter_mut().find(|(n, _)| n == name) {
            if let Some(slot) = entries.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = val;
            } else {
                entries.push((key, val));
            }
        } else {
            self.arrays.push((name.to_string(), vec![(key, val)]));
        }
    }

    fn get_array(&self, name: &str, key: &[Expr]) -> Option<&Expr> {
        self.arrays.iter().find(|(n, _)| n == name)?.1.iter().find(|(k, _)| k.as_slice() == key).map(|(_, v)| v)
    }

    fn function(&self, name: &str) -> Option<(Vec<String>, Expr)> {
        self.funcs.iter().find(|(n, _, _)| n == name).map(|(_, p, b)| (p.clone(), b.clone()))
    }

    /// Evalúa una celda entera.
    pub fn eval_cell(&mut self, src: &str) -> CellResult {
        let stmts = match parse::parse(src) {
            Ok(s) => s,
            Err(ParseError { msg, pos }) => return CellResult { outputs: vec![], error: Some(CellError { msg, pos: Some(pos) }) },
        };
        let mut res = CellResult::default();
        for st in stmts {
            self.deadline = Some(Instant::now() + self.time_limit.unwrap_or(TIME_LIMIT));
            self.depth = 0;
            self.note = None;
            let expr = self.friendly_definition(&st.expr);
            let result = match self.timed(|s| s.ev(&expr)) {
                Err(e) if e == BREAK => Ok(Expr::sym("done")),
                Err(e) if e == RETURN => Ok(self.ret.take().unwrap_or(Expr::sym("done"))),
                other => other,
            };
            for line in std::mem::take(&mut self.printed) {
                res.outputs.push(Output { label: 0, value: line, note: None });
            }
            match result {
                Ok(v) => {
                    let v = if !self.assumptions.is_empty() { self.apply_assumptions(v) } else { v };
                    let skip_numer = matches!(&expr, Expr::Fun(n, a) if (n == "assign" && a.first().is_some_and(|s| matches!(s, Expr::Sym(m) if is_option_var(m)))) || matches!(n.as_str(), ":=" | "define" | "assume" | "forget" | "facts" | "kill" | "ev"));
                    let v = if self.numer_on() && !skip_numer { apply_numer(&v) } else { v };
                    let v = tidy_sign(v);
                    self.history.push(v.clone());
                    let mut note = self.note.take();
                    // Un aviso de una integral que al final no queda en el resultado (al
                    // derivarla sale el integrando) ya no viene a cuento.
                    if note.as_ref().is_some_and(|n| n.starts_with("Queda sin calcular") || n.starts_with("No he encontrado una primitiva")) && !contains_fun(&v, &["integrate"]) {
                        note = None;
                    }
                    if note.is_none() && v.contains_und() && !matches!(v, Expr::Str(_)) {
                        note = Some("El resultado no está definido (por ejemplo, una división entre 0).".into());
                    }
                    // Las gráficas se ven aunque la orden acabe en «$» (como wxplot2d).
                    // Guardada en una variable con «$» (g: plot2d(…)$), no: es para usarla luego.
                    let stored = matches!(&expr, Expr::Fun(n, _) if n == "assign");
                    if st.show || (matches!(v, Expr::Plot(_)) && !stored) {
                        res.outputs.push(Output { label: self.history.len(), value: v, note });
                    }
                }
                Err(msg) => {
                    res.error = Some(CellError { msg, pos: None });
                    break;
                }
            }
        }
        res
    }

    /// Calcula una expresión con un tiempo máximo (el modo gráficas, que recalcula al mover un
    /// deslizador y no puede quedarse esperando).
    pub fn eval_limited(&mut self, e: &Expr, limit: Duration) -> R {
        self.deadline = Some(Instant::now() + limit);
        self.depth = 0;
        self.note = None;
        let r = self.timed(|s| s.ev(e));
        self.printed.clear();
        self.ret = None;
        match r {
            Err(e) if e == BREAK || e == RETURN => Err("return y break solo valen dentro de un bloque".into()),
            other => other,
        }
    }

    /// `f(x) = x^2` escrito solo en una orden se entiende como definición.
    fn friendly_definition(&mut self, e: &Expr) -> Expr {
        if let Expr::Rel(Rel::Eq, a, b) = e {
            if let Expr::Fun(name, args) = &**a {
                let known = is_math_function(name) || crate::help::find(name).is_some();
                if !known && !args.is_empty() && args.iter().all(|x| matches!(x, Expr::Sym(_))) {
                    self.note = Some(format!("Lo he tomado como la definición de {name}. Para una ecuación con {name} usa «:=» para definirla antes."));
                    return Expr::fun(":=", vec![(**a).clone(), (**b).clone()]);
                }
            }
        }
        e.clone()
    }

    /// Calcula `f` con el reloj de esta orden: si se acaba el tiempo o se pulsa «Parar», la
    /// cuenta se corta esté donde esté (ver `reloj`).
    fn timed(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let (deadline, cancel) = (self.deadline, self.cancel.clone());
        match crate::reloj::guard(deadline, cancel, || f(self)) {
            Ok(r) => r,
            Err(stop) => {
                self.ret = None;
                self.undecided = 0;
                Err(stop.message().into())
            }
        }
    }

    fn check_time(&self) -> Result<(), String> {
        if self.cancel.as_ref().is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
            return Err("Cálculo parado.".into());
        }
        if self.deadline.is_some_and(|d| Instant::now() > d) {
            return Err("El cálculo tarda demasiado y lo he parado.".into());
        }
        Ok(())
    }

    pub fn ev(&mut self, e: &Expr) -> R {
        self.check_time()?;
        match e {
            Expr::Num(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Plot(_) => Ok(e.clone()),
            Expr::Sym(s) => self.lookup(s),
            Expr::Add(v) => {
                let items = self.ev_all(v)?;
                add_values(items)
            }
            Expr::Mul(v) => {
                let items = self.ev_all(v)?;
                mul_values(items)
            }
            Expr::Pow(b, n) => {
                let b = self.ev(b)?;
                let n = self.ev(n)?;
                let r = pow_values(b, n)?;
                Ok(if !self.assumptions.is_empty() { self.apply_assumptions(r) } else { r })
            }
            Expr::Rel(r, a, b) => Ok(Expr::Rel(*r, Box::new(self.ev(a)?), Box::new(self.ev(b)?))),
            Expr::List(v) => Ok(Expr::List(self.ev_all(v)?)),
            Expr::Matrix(rows) => {
                let mut out = Vec::new();
                for r in rows {
                    out.push(self.ev_all(r)?);
                }
                Ok(Expr::Matrix(out))
            }
            Expr::Fun(name, args) => {
                let r = self.call(name, args)?;
                Ok(if !self.assumptions.is_empty() && matches!(r, Expr::Fun(ref f, _) if matches!(f.as_str(), "abs" | "sign" | "signum")) {
                    self.apply_assumptions(r)
                } else {
                    r
                })
            }
        }
    }

    /// Pone el valor de las variables que lo tienen, sin evaluar funciones.
    fn bind_free(&self, e: &Expr) -> Expr {
        match e {
            Expr::Sym(s) => self.var(s).cloned().unwrap_or_else(|| e.clone()),
            other => other.map(|x| self.bind_free(x)),
        }
    }

    fn ev_all(&mut self, v: &[Expr]) -> Result<Vec<Expr>, String> {
        v.iter().map(|x| self.ev(x)).collect()
    }

    fn lookup(&mut self, s: &str) -> R {
        if s == "break" && self.var(s).is_none() {
            return Err(BREAK.into());
        }
        if s == "%" {
            return self.history.last().map(unfactor).ok_or_else(|| "Todavía no hay ningún resultado para «%».".into());
        }
        if let Some(n) = s.strip_prefix("%o").and_then(|n| n.parse::<usize>().ok()) {
            return self.history.get(n.wrapping_sub(1)).map(unfactor).ok_or_else(|| format!("No existe el resultado %o{n}."));
        }
        if let Some(v) = self.var(s) {
            return Ok(unfactor(v));
        }
        Ok(Expr::Sym(s.to_string()))
    }

    /// Evalúa `body` con `var` sin valor (para sumas, tablas y gráficas).
    fn with_unbound<T>(&mut self, var: &str, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = self.vars.iter().position(|(n, _)| n == var).map(|i| self.vars.remove(i));
        let r = f(self);
        if let Some((n, v)) = saved {
            self.vars.push((n, v));
        }
        r
    }

    /// Llama a una función definida: los parámetros toman los valores mientras dura la
    /// llamada (enlace dinámico, como en Maxima) y después vuelven a lo que eran.
    fn apply_user(&mut self, params: &[String], body: &Expr, args: Vec<Expr>, name: &str) -> R {
        if params.len() != args.len() {
            return Err(format!("{name} necesita {} argumento(s) y le has dado {}.", params.len(), args.len()));
        }
        self.depth += 1;
        if self.depth > 400 {
            self.depth -= 1;
            return Err(format!("Demasiadas llamadas anidadas a {name} (¿una definición que se llama a sí misma sin parar?)."));
        }
        let binds: Vec<(String, Expr)> = params.iter().cloned().zip(args).collect();
        let r = self.with_bindings(binds, |s| s.ev(body));
        self.depth -= 1;
        match r {
            Err(e) if e == RETURN => Ok(self.ret.take().unwrap_or(Expr::sym("done"))),
            other => other,
        }
    }

    /// Da valores a unas variables mientras se evalúa `f` y después deja las de antes.
    fn with_bindings<T>(&mut self, binds: Vec<(String, Expr)>, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved: Vec<(String, Option<Expr>)> = binds.iter().map(|(n, _)| (n.clone(), self.var(n).cloned())).collect();
        for (n, v) in binds {
            self.set_var(&n, v);
        }
        // Si la cuenta se corta por tiempo, las variables también vuelven a su valor.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)));
        for (n, old) in saved.into_iter().rev() {
            match old {
                Some(v) => self.set_var(&n, v),
                None => self.vars.retain(|(m, _)| *m != n),
            }
        }
        r.unwrap_or_else(|p| std::panic::resume_unwind(p))
    }

    /// block([a: 1, b], expr1, expr2, …): variables locales y vale la última expresión.
    fn block(&mut self, args: &[Expr]) -> R {
        let (locals, body) = match args.first() {
            Some(Expr::List(l)) => (l.clone(), &args[1..]),
            _ => (vec![], args),
        };
        let mut binds = Vec::new();
        for l in &locals {
            match l {
                Expr::Sym(s) => binds.push((s.clone(), Expr::Sym(s.clone()))),
                Expr::Fun(f, a) if f == "assign" && a.len() == 2 => {
                    let n = sym_name(&a[0], "Una variable local")?;
                    let v = self.ev(&a[1])?;
                    binds.push((n, v));
                }
                _ => return Err("Las variables locales de block van así: block([a: 1, b], …).".into()),
            }
        }
        let r = self.with_bindings(binds, |s| {
            let mut last = Expr::sym("done");
            for e in body {
                last = s.ev(e)?;
            }
            Ok(last)
        });
        match r {
            Err(e) if e == RETURN => Ok(self.ret.take().unwrap_or(Expr::sym("done"))),
            other => other,
        }
    }

    /// loop(var, desde, paso, hasta, condición, cuerpo): el «for» y el «while» de Maxima.
    fn run_loop(&mut self, a: &[Expr]) -> R {
        let none = |e: &Expr| e.is_sym("§none");
        let var = if none(&a[0]) { None } else { Some(sym_name(&a[0], "La variable del for")?) };
        let start = if none(&a[1]) { Expr::int(0) } else { self.ev(&a[1])? };
        let step = if none(&a[2]) { None } else { Some(a[2].clone()) };
        let thru = if none(&a[3]) { None } else { Some(self.ev(&a[3])?) };
        let cond = if none(&a[4]) { None } else { Some(a[4].clone()) };
        if thru.is_none() && cond.is_none() && var.is_some() {
            return Err("El «for» necesita «thru» o «while» para saber cuándo parar.".into());
        }
        let binds = var.iter().map(|v| (v.clone(), start.clone())).collect();
        self.with_bindings(binds, |s| {
            let mut i = start.clone();
            let mut count = 0u64;
            loop {
                s.check_time()?;
                count += 1;
                if count > 10_000_000 {
                    return Err("El bucle da demasiadas vueltas.".into());
                }
                if let Some(v) = &var {
                    s.set_var(v, i.clone());
                }
                if let Some(t) = &thru {
                    let up = match &step {
                        Some(st) if !st.is_fun("§next") => {
                            let v = numeric::approx(&s.ev(st)?);
                            if v == Some(0.0) {
                                return Err("El paso del «for» no puede ser 0: no acabaría nunca.".into());
                            }
                            v.is_none_or(|v| v >= 0.0)
                        }
                        _ => true,
                    };
                    let past = match (numeric::approx(&i), numeric::approx(t)) {
                        (Some(x), Some(y)) => if up { x > y + 1e-12 * y.abs().max(1.0) } else { x < y - 1e-12 * y.abs().max(1.0) },
                        _ => return Err("Los límites del «for» tienen que ser números.".into()),
                    };
                    if past {
                        break;
                    }
                }
                if let Some(c) = &cond {
                    let v = s.ev(c)?;
                    match truth(&v) {
                        Some(true) => {}
                        Some(false) => break,
                        None => return Err("No puedo decidir la condición del bucle (¿tiene variables sin valor?).".into()),
                    }
                }
                match s.ev(&a[5]) {
                    Err(e) if e == BREAK => break,
                    Err(e) if e == RETURN => return Ok(s.ret.take().unwrap_or(Expr::sym("done"))),
                    Err(e) => return Err(e),
                    Ok(_) => {}
                }
                // Siguiente valor
                if let Some(v) = &var {
                    let cur = s.lookup(v)?;
                    i = match &step {
                        Some(Expr::Fun(f, n)) if f == "§next" => s.ev(&n[0])?,
                        Some(st) => add(vec![cur, s.ev(st)?]),
                        None => add(vec![cur, Expr::int(1)]),
                    };
                }
            }
            Ok(Expr::sym("done"))
        })
    }

    fn call(&mut self, raw_name: &str, args: &[Expr]) -> R {
        let mut name = command_alias(canonical_name(raw_name));
        // Una función del usuario manda sobre un alias: raiz(b, j) := … no es sqrt.
        if name != raw_name && self.funcs.iter().any(|(n, _, _)| n == raw_name) {
            name = raw_name;
        }
        // Formas especiales: los argumentos no se evalúan antes.
        match name {
            "assign" => {
                let v = self.ev(&args[1])?;
                let n = sym_name(&args[0], "Lo que va antes de «:»")?;
                if ["pi", "inf", "minf", "und"].contains(&n.as_str()) {
                    return Err(format!("«{}» es una constante y no se puede cambiar.", text::display_name(&n)));
                }
                let v = if self.numer_on() && !is_option_var(&n) { apply_numer(&v) } else { v };
                self.set_var(&n, v.clone());
                return Ok(v);
            }
            // l[2]: 9 y A[1, 2]: 0: cambia un elemento de una lista/matriz, o crea un array asociativo sin declarar.
            "assign_index" if args.len() == 3 => {
                let n = sym_name(&args[0], "Lo que va antes de «[»")?;
                if ["pi", "inf", "minf", "und"].contains(&n.as_str()) {
                    return Err(format!("«{}» es una constante y no se puede cambiar.", text::display_name(&n)));
                }
                let Expr::List(raw) = &args[1] else { return Err("Falta el índice entre corchetes.".into()) };
                let idx = self.ev_all(raw)?;
                let v = self.ev(&args[2])?;
                let v = if self.numer_on() { apply_numer(&v) } else { v };
                let at = |i: &Expr, len: usize| -> Result<usize, String> {
                    let k = i.as_i64().ok_or("El índice tiene que ser un número entero.")?;
                    if k < 1 || k as usize > len {
                        return Err(format!("El índice {k} se sale (hay {len} elementos; se empieza a contar en 1)."));
                    }
                    Ok(k as usize - 1)
                };
                // Se cambia donde está, sin copiar la lista entera.
                let Some((_, current)) = self.vars.iter_mut().find(|(m, _)| *m == n) else {
                    self.set_array(&n, idx, v.clone());
                    return Ok(v);
                };
                match (current, idx.as_slice()) {
                    (Expr::List(l), [i]) => {
                        let k = at(i, l.len())?;
                        l[k] = v.clone();
                    }
                    (Expr::Matrix(m), [i, j]) => {
                        let r = at(i, m.len())?;
                        let c = at(j, m[r].len())?;
                        m[r][c] = v.clone();
                    }
                    (Expr::Matrix(m), [i]) => {
                        let r = at(i, m.len())?;
                        match &v {
                            Expr::List(row) if row.len() == m[r].len() => m[r] = row.clone(),
                            _ => return Err(format!("La fila nueva tiene que ser una lista de {} elementos.", m[r].len())),
                        }
                    }
                    _ => return Err("Solo se puede cambiar un elemento de una lista (l[i]: valor) o de una matriz (A[i, j]: valor).".into()),
                }
                return Ok(v);
            }
            ":=" | "define" => {
                let Expr::Fun(fname, params) = &args[0] else { return Err("Para definir una función escribe f(x) := …".into()) };
                let params: Vec<String> = params.iter().map(|p| sym_name(p, "Cada parámetro")).collect::<Result<_, _>>()?;
                // define(f(x), expr) evalúa el cuerpo; f(x) := expr no (como en Maxima).
                // f(x) := ''(…) calcula lo marcado al definir (P(x) := ''(lagrange(puntos))).
                let body = if name == "define" { self.ev(&args[1])? } else { self.eval_now(&args[1])? };
                self.funcs.retain(|(n, _, _)| n != fname);
                self.funcs.push((fname.clone(), params, body.clone()));
                return Ok(Expr::fun("define", vec![args[0].clone(), body]));
            }
            "§value" if args.len() == 1 => return Ok(args[0].clone()),
            "§evnow" if args.len() == 1 => return self.ev(&args[0]),
            "progn" => {
                let mut last = Expr::sym("done");
                for e in args {
                    last = self.ev(e)?;
                }
                return Ok(last);
            }
            "block" => return self.block(args),
            "loop" if args.len() == 6 => return self.run_loop(args),
            "for_in" if args.len() == 3 => {
                let v = sym_name(&args[0], "La variable del for")?;
                let Expr::List(items) = self.ev(&args[1])? else { return Err("«for x in …» necesita una lista.".into()) };
                return self.with_bindings(vec![(v.clone(), Expr::sym("done"))], |s| {
                    for it in items {
                        s.set_var(&v, it);
                        match s.ev(&args[2]) {
                            Err(e) if e == BREAK => break,
                            Err(e) if e == RETURN => return Ok(s.ret.take().unwrap_or(Expr::sym("done"))),
                            Err(e) => return Err(e),
                            Ok(_) => {}
                        }
                    }
                    Ok(Expr::sym("done"))
                });
            }
            "return" => {
                self.ret = Some(match args.first() {
                    Some(e) => self.ev(e)?,
                    None => Expr::sym("done"),
                });
                return Err(RETURN.into());
            }
            "lambda" => return Ok(Expr::Fun("lambda".into(), args.to_vec())),
            "§apply" if args.len() == 2 => {
                let target = self.ev(&args[0])?;
                let vals = match &args[1] {
                    Expr::List(v) => self.ev_all(v)?,
                    other => vec![self.ev(other)?],
                };
                return match target {
                    Expr::Fun(f, la) if f == "lambda" && la.len() >= 2 => self.apply_lambda(&la, vals),
                    Expr::Sym(f) => {
                        let wrapped: Vec<Expr> = vals.into_iter().map(|v| Expr::fun("§value", vec![v])).collect();
                        self.call(&f, &wrapped)
                    }
                    _ => Err("Solo se puede llamar directamente a una función o a una lambda.".into()),
                };
            }
            "load" | "batchload" => {
                self.note = Some("No hace falta cargar paquetes: Integra ya trae lagrange, cspline, etc.".into());
                return Ok(Expr::sym("done"));
            }
            "print" | "disp" | "display" => {
                let items = self.ev_all(args)?;
                let last = items.last().cloned().unwrap_or(Expr::sym("done"));
                if name == "display" {
                    for (raw, v) in args.iter().zip(&items) {
                        self.printed.push(Expr::eq(raw.clone(), v.clone()));
                    }
                } else if name == "disp" {
                    self.printed.extend(items);
                } else {
                    self.printed.push(Expr::fun("§print", items));
                }
                return Ok(last);
            }
            "printf" => {
                if args.len() < 2 {
                    return Err("Uso: printf(true, \"formato\", valores…) o printf(false, \"formato\", valores…).".into());
                }
                let vals = self.ev_all(args)?;
                let dest = match &vals[0] {
                    Expr::Bool(b) => *b,
                    _ => return Err("El primer argumento de printf tiene que ser true (imprimir) o false (devolver texto).".into()),
                };
                let Expr::Str(fmt) = &vals[1] else {
                    return Err("El segundo argumento de printf tiene que ser un texto de formato entre comillas.".into());
                };
                let out = format_printf(fmt, &vals[2..])?;
                if dest {
                    let trimmed = out.strip_suffix('\n').unwrap_or(&out);
                    for line in trimmed.split('\n') {
                        self.printed.push(Expr::Str(line.to_string()));
                    }
                    return Ok(Expr::Bool(false));
                }
                return Ok(Expr::Str(out));
            }
            "assume" => {
                let mut added = Vec::new();
                for a in args {
                    let c = self.ev(a)?;
                    if !matches!(c, Expr::Rel(..)) {
                        return Err("assume necesita una desigualdad, por ejemplo assume(x > 0).".into());
                    }
                    if !self.assumptions.contains(&c) {
                        self.assumptions.push(c.clone());
                        added.push(c);
                    }
                }
                return Ok(Expr::List(added));
            }
            "forget" => {
                if args.is_empty() || (args.len() == 1 && args[0].is_sym("all")) {
                    let old = std::mem::take(&mut self.assumptions);
                    return Ok(Expr::List(old));
                }
                let mut removed = Vec::new();
                for a in args {
                    let c = self.ev(a)?;
                    if let Some(pos) = self.assumptions.iter().position(|x| *x == c) {
                        removed.push(self.assumptions.remove(pos));
                    }
                }
                return Ok(Expr::List(removed));
            }
            "facts" => {
                if args.is_empty() {
                    return Ok(Expr::List(self.assumptions.clone()));
                }
                let mut out = Vec::new();
                for a in args {
                    if let Expr::Sym(s) = a {
                        for c in &self.assumptions {
                            if !c.free_of_sym(s) && !out.contains(c) {
                                out.push(c.clone());
                            }
                        }
                    }
                }
                return Ok(Expr::List(out));
            }
            "ev" => {
                if args.is_empty() {
                    return Err("Uso: ev(expr, opciones…), por ejemplo ev(sin(1), numer) o ev(x^2, x = 3).".into());
                }
                // Las opciones (numer, float, numer = false, x = 2) no sustituyen las variables de opción.
                let mut eval_args = Vec::with_capacity(args.len());
                eval_args.push(self.ev(&args[0])?);
                for opt in &args[1..] {
                    match opt {
                        Expr::Sym(s) if s == "numer" || s == "float" => eval_args.push(opt.clone()),
                        Expr::Rel(Rel::Eq, l, r) if matches!(&**l, Expr::Sym(s) if s == "numer" || s == "float") => {
                            eval_args.push(Expr::Rel(Rel::Eq, l.clone(), Box::new(self.ev(r)?)));
                        }
                        Expr::Fun(f, a) if f == "assign" && a.len() == 2 && matches!(&a[0], Expr::Sym(s) if s == "numer" || s == "float") => {
                            eval_args.push(Expr::Rel(Rel::Eq, Box::new(a[0].clone()), Box::new(self.ev(&a[1])?)));
                        }
                        other => eval_args.push(self.ev(other)?),
                    }
                }
                return self.substitute("ev", eval_args);
            }
            "quote" => {
                return match &args[0] {
                    Expr::Fun(f, a) => {
                        let a = self.ev_all(a)?;
                        Ok(Expr::Fun(command_alias(canonical_name(f)).to_string(), a))
                    }
                    other => Ok(other.clone()),
                };
            }
            "if" => {
                let c = self.ev(&args[0])?;
                return match self.truth_with_assumptions(&c) {
                    Some(true) => self.ev(&args[1]),
                    Some(false) => match args.get(2) {
                        Some(b) => self.ev(b),
                        None => Ok(Expr::Bool(false)),
                    },
                    // Sin decidir (x sin valor): queda como función a trozos, que se
                    // puede dibujar, sustituir o calcular en decimal después.
                    None => {
                        self.undecided += 1;
                        let branch = |s: &mut Self, e: &Expr| -> R {
                            if s.undecided > 6 {
                                return Ok(s.bind_free(e));
                            }
                            s.ev(e).or_else(|_| Ok(s.bind_free(e)))
                        };
                        let a = branch(self, &args[1]);
                        let b = match args.get(2) {
                            Some(b) => branch(self, b),
                            None => Ok(Expr::Bool(false)),
                        };
                        self.undecided -= 1;
                        Ok(Expr::fun("if", vec![c, a?, b?]))
                    }
                };
            }
            "sum" | "product" if args.len() == 4 => return self.sum_product(name, args),
            "sum" if args.len() == 1 => {
                let l = self.ev(&args[0])?;
                return match l {
                    Expr::List(v) => Ok(add(v)),
                    other => Ok(other),
                };
            }
            "makelist" => return self.makelist(args),
            "plot" => return self.plot(args),
            "plot3d" => return self.plot3d(args),
            "parametric3d" => return self.parametric3d(args),
            "points3d" => return self.points3d(args),
            "plotdf" => return self.plotdf(args),
            "contour_plot" => return self.contour_plot(args),
            "parametric" => return self.parametric(args),
            "implicit" => return self.implicit(args),
            _ if avanzado::NAMES.contains(&name) => {
                if let Some(r) = self.advanced(name, args) {
                    return r;
                }
            }
            "ode2" => return self.ode2(args),
            "ic1" => return self.ic1(args),
            "ic2" => return self.ic2(args),
            "rk" => return self.rk(args),
            "laplace" => return self.laplace_cmd(args, false),
            "ilt" => return self.laplace_cmd(args, true),
            "fourier" => return self.fourier_cmd(args),
            "pasos" => return self.pasos_cmd(args),
            "kill" => {
                for a in args {
                    match a {
                        Expr::Sym(s) if s == "all" || s == "todo" => {
                            let hist = std::mem::take(&mut self.history);
                            self.reset();
                            self.history = hist;
                        }
                        Expr::Sym(s) => {
                            self.vars.retain(|(n, _)| n != s);
                            self.funcs.retain(|(n, _, _)| n != s);
                            self.arrays.retain(|(n, _)| n != s);
                        }
                        _ => {}
                    }
                }
                return Ok(Expr::sym("done"));
            }
            "diff" | "integrate" | "limit" | "taylor" | "series_test" | "domain" | "asymptotes" | "continuity" | "inverse_fn"
            | "tangent_line" | "normal_line" | "differentiability" | "extrema" | "inflection" | "monotonicity" | "concavity"
            | "study" | "mvt" | "riemann" | "arc_length" | "volume_rev" | "bisection" | "secant" | "fixed_point"
            | "newton_check" | "interp_error" | "rect_left" | "rect_right" | "midpoint" | "trapezoid" | "simpson"
            | "gauss_quad" | "quad_error" | "recurrence" | "cardano" | "discriminant" | "ode_system"
            | "tangent_plane" | "directional_diff" | "potential"
            | "residue" | "poles" | "laurent" | "jacobian" | "hessian" | "minimize" | "minpoly" | "mat_pow_sym" => {
                // La variable (o lista de variables) en argumento 1 no se evalúa; el cuerpo (argumento 0)
                // se evalúa con esas variables libres.
                let mut bound_vars: Vec<String> = Vec::new();
                if let Some(varg) = args.get(1) {
                    match varg {
                        Expr::Sym(s) => bound_vars.push(s.clone()),
                        Expr::List(vs) => {
                            for v in vs {
                                if let Expr::Sym(s) = v {
                                    bound_vars.push(s.clone());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                let mut a = Vec::new();
                for (i, x) in args.iter().enumerate() {
                    if i == 1 && !bound_vars.is_empty() {
                        a.push(x.clone());
                    } else if i == 0 && !bound_vars.is_empty() {
                        let saved: Vec<(String, Option<Expr>)> = bound_vars.iter().map(|n| (n.clone(), self.var(n).cloned())).collect();
                        for n in &bound_vars {
                            self.vars.retain(|(m, _)| m != n);
                        }
                        let r = self.ev(x);
                        for (n, old) in saved.into_iter().rev() {
                            if let Some(v) = old {
                                self.set_var(&n, v);
                            }
                        }
                        a.push(r?);
                    } else {
                        a.push(self.ev(x)?);
                    }
                }
                return self.builtin(name, a);
            }
            "integrate2" | "integrate3" | "lagrange_opt" | "line_integral" | "surface_integral" | "resultant" | "rsolve" => {
                return self.multivar_cmd(name, args);
            }
            "area" | "impdiff" => {
                // area(f, x, a, b) o area(f, g, x, a, b); impdiff(F, y, x)
                let var_idx = if name == "impdiff" {
                    None
                } else if args.len() >= 5 && matches!(args[2], Expr::Sym(_)) {
                    Some(2usize)
                } else if args.len() >= 2 && matches!(args[1], Expr::Sym(_)) {
                    Some(1usize)
                } else {
                    None
                };
                let mut a = Vec::new();
                if name == "impdiff" {
                    let yv = args.get(1).and_then(|e| match e { Expr::Sym(s) => Some(s.clone()), _ => None });
                    let xv = args.get(2).and_then(|e| match e { Expr::Sym(s) => Some(s.clone()), _ => None });
                    for (i, x) in args.iter().enumerate() {
                        if (i == 1 || i == 2) && matches!(x, Expr::Sym(_)) {
                            a.push(x.clone());
                        } else if i == 0 {
                            let v = match (&yv, &xv) {
                                (Some(y), Some(xv)) => self.with_unbound(y, |s| s.with_unbound(xv, |s| s.ev(x)))?,
                                _ => self.ev(x)?,
                            };
                            a.push(v);
                        } else {
                            a.push(self.ev(x)?);
                        }
                    }
                } else {
                    let bound = var_idx.and_then(|idx| match &args[idx] { Expr::Sym(s) => Some(s.clone()), _ => None });
                    for (i, x) in args.iter().enumerate() {
                        if Some(i) == var_idx {
                            a.push(x.clone());
                        } else if i < var_idx.unwrap_or(0) {
                            if let Some(ref v) = bound {
                                a.push(self.with_unbound(v, |s| s.ev(x))?);
                            } else {
                                a.push(self.ev(x)?);
                            }
                        } else {
                            a.push(self.ev(x)?);
                        }
                    }
                }
                return self.builtin(name, a);
            }
            _ => {}
        }
        if let Some(r) = self.peek_list(name, args) {
            return r;
        }
        let a = self.ev_all(args)?;
        if let Some((params, body)) = self.function(name) {
            return self.apply_user(&params, &body, a, name);
        }
        // Un parámetro que vale el nombre de una función (Trapecio(f, a, b)) o una lambda.
        if self.function(name).is_none() {
            match self.var(name).cloned() {
                Some(Expr::Sym(other)) if other != name && (self.function(&other).is_some() || is_math_function(&other) || crate::help::find(&other).is_some()) => {
                    let quoted: Vec<Expr> = a.into_iter().map(|x| Expr::fun("§value", vec![x])).collect();
                    return self.call(&other, &quoted);
                }
                Some(Expr::Fun(l, la)) if l == "lambda" && la.len() >= 2 => return self.apply_lambda(&la, a),
                _ => {}
            }
        }
        self.builtin(name, a)
    }

    /// datos[k], length(datos), first(datos) y last(datos) con `datos` una variable: se mira la
    /// lista donde está, sin copiarla entera (un bucle por 5000 datos tardaba 12 segundos).
    fn peek_list(&mut self, name: &str, args: &[Expr]) -> Option<R> {
        let Some(Expr::Sym(s)) = args.first() else { return None };
        let wanted = match name {
            "index" => args.len() >= 2,
            "length" | "first" | "last" => args.len() == 1,
            _ => false,
        };
        if !wanted || !matches!(self.var(s), Some(Expr::List(_) | Expr::Matrix(_))) || self.function(name).is_some() {
            return None;
        }
        let idx = match self.ev_all(&args[1..]) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        // (los corchetes pueden llevar dentro algo que cambie la variable: se mira otra vez)
        let v = self.var(s)?;
        Some(match (name, v) {
            ("index", v) => index(v, &idx).map(|x| unfactor(&x)),
            ("length", Expr::List(l)) => Ok(Expr::int(l.len() as i64)),
            ("length", Expr::Matrix(m)) => Ok(Expr::int(m.len() as i64)),
            ("first", Expr::List(l)) if !l.is_empty() => Ok(unfactor(&l[0])),
            ("last", Expr::List(l)) if !l.is_empty() => Ok(unfactor(&l[l.len() - 1])),
            _ => return None,
        })
    }

    fn apply_lambda(&mut self, la: &[Expr], args: Vec<Expr>) -> R {
        let Expr::List(ps) = &la[0] else { return Err("lambda([x], expr): los parámetros van entre corchetes.".into()) };
        let params: Vec<String> = ps.iter().map(|p| sym_name(p, "Cada parámetro")).collect::<Result<_, _>>()?;
        if params.len() != args.len() {
            return Err(format!("La función necesita {} argumento(s).", params.len()));
        }
        let binds = params.into_iter().zip(args).collect();
        let body = la[1..].to_vec();
        self.with_bindings(binds, |s| {
            let mut last = Expr::sym("done");
            for e in &body {
                last = s.ev(e)?;
            }
            Ok(last)
        })
    }

    fn builtin(&mut self, name: &str, a: Vec<Expr>) -> R {
        let n = a.len();
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Expr::int(0));
        let var_or_main = |i: usize, e: &Expr| -> Result<String, String> {
            match a.get(i) {
                Some(Expr::Sym(s)) => Ok(s.clone()),
                Some(_) => Err("La variable tiene que ser un nombre, como x.".into()),
                None => main_var(e).ok_or_else(|| "Indica la variable, por ejemplo diff(expr, x).".into()),
            }
        };
        match name {
            // part(e, i, j…): el elemento i de una lista (o de una matriz, una ecuación o una
            // expresión), y dentro de él el j…
            "part" | "inpart" => {
                if n < 2 {
                    return Err("Uso: part(lista, i), por ejemplo part([a, b, c], 2).".into());
                }
                let mut e = arg(0);
                for idx in &a[1..] {
                    let k = idx.as_i64().filter(|k| *k >= 1).ok_or("El índice de part tiene que ser un entero positivo.")?;
                    let items: Vec<Expr> = match &e {
                        Expr::List(v) => v.clone(),
                        Expr::Matrix(m) => m.iter().map(|r| Expr::List(r.clone())).collect(),
                        Expr::Rel(_, l, r) => vec![(**l).clone(), (**r).clone()],
                        other => other.operands().into_iter().cloned().collect(),
                    };
                    let len = items.len();
                    e = items.into_iter().nth(k as usize - 1).ok_or_else(|| format!("part: no hay elemento {k} (hay {len})."))?;
                }
                Ok(e)
            }
            // jacobian([f, g], [x, y]): la matriz de las derivadas primeras.
            "jacobian" => {
                let (Expr::List(fs), Expr::List(vs)) = (arg(0), arg(1)) else {
                    return Err("Uso: jacobian([f, g], [x, y]).".into());
                };
                let vars: Vec<Expr> = vs.iter().map(|v| sym_name(v, "Cada variable").map(|s| Expr::sym(&s))).collect::<Result<_, _>>()?;
                Ok(Expr::Matrix(fs.iter().map(|f| vars.iter().map(|v| ratsimp_if_smaller(&calculus::diff(f, v))).collect()).collect()))
            }
            // hessian(f, [x, y]): la matriz de las derivadas segundas.
            "hessian" => {
                let f = arg(0);
                let Expr::List(vs) = arg(1) else {
                    return Err("Uso: hessian(f, [x, y]).".into());
                };
                let vars: Vec<Expr> = vs.iter().map(|v| sym_name(v, "Cada variable").map(|s| Expr::sym(&s))).collect::<Result<_, _>>()?;
                let first: Vec<Expr> = vars.iter().map(|v| calculus::diff(&f, v)).collect();
                Ok(Expr::Matrix(first.iter().map(|d| vars.iter().map(|v| ratsimp_if_smaller(&calculus::diff(d, v))).collect()).collect()))
            }
            // Cálculo vectorial: grad, div, curl, laplacian, cross, dot, norm
            "grad" => {
                let f = arg(0);
                let vars: Vec<Expr> = match a.get(1) {
                    Some(Expr::List(vs)) => vs.iter().map(|v| sym_name(v, "Cada variable").map(|s| Expr::sym(&s))).collect::<Result<_, _>>()?,
                    None => {
                        let syms = f.symbols();
                        if syms.is_empty() {
                            return Err("Uso: grad(f, [x, y, z]).".into());
                        }
                        syms.into_iter().map(|s| Expr::sym(&s)).collect()
                    }
                    _ => return Err("Uso: grad(f, [x, y, z]).".into()),
                };
                Ok(Expr::List(vars.iter().map(|v| ratsimp_if_smaller(&calculus::diff(&f, v))).collect()))
            }
            "div" => {
                let (Expr::List(fs), Expr::List(vs)) = (arg(0), arg(1)) else {
                    return Err("Uso: div([F1, F2, F3], [x, y, z]).".into());
                };
                if fs.len() != vs.len() || fs.is_empty() {
                    return Err("div: el campo y la lista de variables tienen que tener la misma longitud.".into());
                }
                let vars: Vec<Expr> = vs.iter().map(|v| sym_name(v, "Cada variable").map(|s| Expr::sym(&s))).collect::<Result<_, _>>()?;
                let sum_d = add(fs.iter().zip(&vars).map(|(f, v)| calculus::diff(f, v)).collect());
                Ok(ratsimp_if_smaller(&sum_d))
            }
            "curl" => {
                let (Expr::List(fs), Expr::List(vs)) = (arg(0), arg(1)) else {
                    return Err("Uso: curl([F1, F2, F3], [x, y, z]).".into());
                };
                let vars: Vec<Expr> = vs.iter().map(|v| sym_name(v, "Cada variable").map(|s| Expr::sym(&s))).collect::<Result<_, _>>()?;
                if fs.len() == 3 && vars.len() == 3 {
                    let c0 = ratsimp_if_smaller(&sub(calculus::diff(&fs[2], &vars[1]), calculus::diff(&fs[1], &vars[2])));
                    let c1 = ratsimp_if_smaller(&sub(calculus::diff(&fs[0], &vars[2]), calculus::diff(&fs[2], &vars[0])));
                    let c2 = ratsimp_if_smaller(&sub(calculus::diff(&fs[1], &vars[0]), calculus::diff(&fs[0], &vars[1])));
                    return Ok(Expr::List(vec![c0, c1, c2]));
                }
                if fs.len() == 2 && vars.len() == 2 {
                    return Ok(ratsimp_if_smaller(&sub(calculus::diff(&fs[1], &vars[0]), calculus::diff(&fs[0], &vars[1]))));
                }
                Err("curl requiere un campo de 3 componentes en [x, y, z] (o de 2 en [x, y]).".into())
            }
            "laplacian" => {
                let f = arg(0);
                let vars: Vec<Expr> = match a.get(1) {
                    Some(Expr::List(vs)) => vs.iter().map(|v| sym_name(v, "Cada variable").map(|s| Expr::sym(&s))).collect::<Result<_, _>>()?,
                    None => {
                        let syms = f.symbols();
                        if syms.is_empty() {
                            return Err("Uso: laplacian(f, [x, y, z]).".into());
                        }
                        syms.into_iter().map(|s| Expr::sym(&s)).collect()
                    }
                    _ => return Err("Uso: laplacian(f, [x, y, z]).".into()),
                };
                let s = add(vars.iter().map(|v| calculus::diff_n(&f, v, 2)).collect());
                Ok(ratsimp_if_smaller(&s))
            }
            "cross" => {
                let (Expr::List(u), Expr::List(v)) = (arg(0), arg(1)) else {
                    return Err("Uso: cross([a1, a2, a3], [b1, b2, b3]).".into());
                };
                if u.len() != 3 || v.len() != 3 {
                    return Err("El producto vectorial (cross) necesita dos vectores de 3 componentes.".into());
                }
                Ok(Expr::List(vec![
                    sub(mul(vec![u[1].clone(), v[2].clone()]), mul(vec![u[2].clone(), v[1].clone()])),
                    sub(mul(vec![u[2].clone(), v[0].clone()]), mul(vec![u[0].clone(), v[2].clone()])),
                    sub(mul(vec![u[0].clone(), v[1].clone()]), mul(vec![u[1].clone(), v[0].clone()])),
                ]))
            }
            "norm" => {
                let Expr::List(u) = arg(0) else {
                    return Err("Uso: norm([a1, a2, ...]).".into());
                };
                Ok(crate::simplify::sqrt(add(u.into_iter().map(|x| pow(x, Expr::int(2))).collect())))
            }
            // Estadística y ajuste por mínimos cuadrados
            "mean" => {
                let Expr::List(xs) = arg(0) else {
                    return Err("Uso: mean([x1, x2, ...]).".into());
                };
                if xs.is_empty() {
                    return Err("mean: la lista está vacía.".into());
                }
                let k = xs.len() as i64;
                Ok(div(add(xs), Expr::int(k)))
            }
            "median" => {
                let Expr::List(xs) = arg(0) else {
                    return Err("Uso: median([x1, x2, ...]).".into());
                };
                if xs.is_empty() {
                    return Err("median: la lista está vacía.".into());
                }
                let mut pairs: Vec<(f64, Expr)> = xs
                    .into_iter()
                    .map(|e| numeric::approx(&e).map(|v| (v, e)).ok_or("median: todos los elementos tienen que ser números.".to_string()))
                    .collect::<Result<_, _>>()?;
                pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
                let m = pairs.len();
                if m % 2 == 1 {
                    Ok(pairs[m / 2].1.clone())
                } else {
                    Ok(div(add(vec![pairs[m / 2 - 1].1.clone(), pairs[m / 2].1.clone()]), Expr::int(2)))
                }
            }
            "variance" | "std" => {
                let Expr::List(xs) = arg(0) else {
                    return Err(format!("Uso: {name}([x1, x2, ...])."));
                };
                if xs.is_empty() {
                    return Err(format!("{name}: la lista está vacía."));
                }
                let k = xs.len() as i64;
                let mu = div(add(xs.clone()), Expr::int(k));
                let var = div(add(xs.into_iter().map(|x| pow(sub(x, mu.clone()), Expr::int(2))).collect()), Expr::int(k));
                Ok(if name == "std" { crate::simplify::sqrt(var) } else { var })
            }
            "polyfit" => {
                // polyfit([[x1, y1], ...], grado, x) o polyfit([x1, ...], [y1, ...], grado, x)
                if n < 2 {
                    return Err("Uso: polyfit([[x1, y1], [x2, y2], ...], grado, x).".into());
                }
                let (pts, deg_idx, var_idx) = match (&a[0], &a[1]) {
                    (Expr::List(xs), Expr::List(ys)) if xs.first().is_some_and(|e| !matches!(e, Expr::List(_))) => {
                        if xs.len() != ys.len() || xs.is_empty() {
                            return Err("polyfit: las listas de x e y tienen que tener la misma longitud.".into());
                        }
                        let mut pts = Vec::with_capacity(xs.len());
                        for (x, y) in xs.iter().zip(ys) {
                            let vx = numeric::approx(x).ok_or("polyfit: las coordenadas tienen que ser números.")?;
                            let vy = numeric::approx(y).ok_or("polyfit: las coordenadas tienen que ser números.")?;
                            pts.push((vx, vy));
                        }
                        (pts, 2usize, 3usize)
                    }
                    (Expr::List(rows), _) => {
                        let mut pts = Vec::with_capacity(rows.len());
                        for r in rows {
                            let Expr::List(v) = r else { return Err("polyfit: cada punto tiene que ser [x, y].".into()) };
                            if v.len() < 2 {
                                return Err("polyfit: cada punto tiene que ser [x, y].".into());
                            }
                            let vx = numeric::approx(&v[0]).ok_or("polyfit: las coordenadas tienen que ser números.")?;
                            let vy = numeric::approx(&v[1]).ok_or("polyfit: las coordenadas tienen que ser números.")?;
                            pts.push((vx, vy));
                        }
                        (pts, 1usize, 2usize)
                    }
                    _ => return Err("Uso: polyfit([[x1, y1], ...], grado, x).".into()),
                };
                let deg = a.get(deg_idx).and_then(|e| e.as_i64()).filter(|d| (0..=12).contains(d)).ok_or("polyfit: el grado tiene que ser un entero entre 0 y 12.")? as usize;
                let var = match a.get(var_idx) {
                    Some(e) => sym_name(e, "La variable")?,
                    None => "x".into(),
                };
                if pts.len() <= deg {
                    return Err(format!("polyfit: hacen falta al menos {} puntos para ajustar un polinomio de grado {deg}.", deg + 1));
                }
                let m = deg + 1;
                // Ecuaciones normales (V^T V) c = V^T y con eliminación gaussiana con pivoteo parcial
                let mut mat = vec![vec![0.0f64; m + 1]; m];
                for &(x, y) in &pts {
                    let mut xp = vec![1.0f64; 2 * deg + 1];
                    for k in 1..xp.len() {
                        xp[k] = xp[k - 1] * x;
                    }
                    for i in 0..m {
                        for j in 0..m {
                            mat[i][j] += xp[i + j];
                        }
                        mat[i][m] += y * xp[i];
                    }
                }
                for col in 0..m {
                    let mut piv = col;
                    for r in (col + 1)..m {
                        if mat[r][col].abs() > mat[piv][col].abs() {
                            piv = r;
                        }
                    }
                    if mat[piv][col].abs() < 1e-14 {
                        return Err("polyfit: los puntos no determinan un único polinomio (¿valores de x repetidos?).".into());
                    }
                    mat.swap(col, piv);
                    let diag = mat[col][col];
                    for v in &mut mat[col][col..=m] {
                        *v /= diag;
                    }
                    let piv_row = mat[col].clone();
                    for (r, row) in mat.iter_mut().enumerate() {
                        if r != col {
                            let f = row[col];
                            for (dst, &src) in row[col..=m].iter_mut().zip(&piv_row[col..=m]) {
                                *dst -= f * src;
                            }
                        }
                    }
                }
                let xe = Expr::sym(&var);
                let terms: Vec<Expr> = (0..m)
                    .filter_map(|i| {
                        let c = mat[i][m];
                        if c.abs() < 1e-13 {
                            return None;
                        }
                        let c = if (c - c.round()).abs() < 1e-10 { Expr::int(c.round() as i64) } else { Expr::float(c) };
                        Some(if i == 0 { c } else { mul(vec![c, pow(xe.clone(), Expr::int(i as i64))]) })
                    })
                    .collect();
                Ok(if terms.is_empty() { Expr::int(0) } else { add(terms) })
            }
            // newton(f, x, x0, eps) (de load(newton1)): método de Newton desde x0.
            "newton" => {
                if n < 3 {
                    return Err("Uso: newton(f, x, x0, eps), por ejemplo newton(x^2 - 2, x, 1, 1e-10).".into());
                }
                let f = solve::to_zero(&arg(0));
                let x = sym_name(&a[1], "La variable")?;
                let mut x0 = numeric::approx(&arg(2)).ok_or("El punto de partida tiene que ser un número.")?;
                let eps = if n >= 4 { numeric::approx(&arg(3)).ok_or("La tolerancia tiene que ser un número.")?.abs() } else { 1e-12 };
                let df = calculus::diff(&f, &Expr::sym(&x));
                for _ in 0..200 {
                    self.check_time()?;
                    let fx = numeric::eval_at(&f, &x, x0).ok_or("La función no se puede calcular en ese punto.")?;
                    let dfx = numeric::eval_at(&df, &x, x0).ok_or("La derivada no se puede calcular en ese punto.")?;
                    if dfx == 0.0 || !dfx.is_finite() {
                        return Err(format!("La derivada se anula en x = {x0}: Newton no puede seguir (prueba otro punto de partida)."));
                    }
                    let step = fx / dfx;
                    x0 -= step;
                    if !x0.is_finite() {
                        return Err("Newton se va al infinito desde ese punto de partida.".into());
                    }
                    if step.abs() <= eps.max(1e-15 * x0.abs()) {
                        return Ok(Expr::float(x0));
                    }
                }
                Err("Newton no converge desde ese punto en 200 pasos.".into())
            }
            "diff" => {
                let f = arg(0);
                if n <= 3 {
                    let x = var_or_main(1, &f)?;
                    let k = match a.get(2) {
                        Some(k) => k.as_i64().filter(|k| (0..=50).contains(k)).ok_or("El orden de la derivada tiene que ser un entero entre 0 y 50.")?,
                        None => 1,
                    };
                    let d = calculus::diff_n(&f, &Expr::sym(&x), k as usize);
                    return Ok(ratsimp_if_smaller(&d));
                }
                // diff(f, x, 1, y, 2)
                let mut r = f;
                for pair in a[1..].chunks(2) {
                    let x = sym_name(&pair[0], "La variable")?;
                    let k = pair.get(1).and_then(|k| k.as_i64()).unwrap_or(1).clamp(0, 50);
                    r = calculus::diff_n(&r, &Expr::sym(&x), k as usize);
                }
                Ok(ratsimp_if_smaller(&r))
            }
            "integrate" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                let xe = Expr::sym(&x);
                if n >= 4 {
                    let (lo, hi) = (arg(2), arg(3));
                    return match calculus::definite(&f, &xe, &lo, &hi) {
                        Ok(v) if v.contains_und() => {
                            self.note = Some("La integral es divergente.".into());
                            Ok(Expr::fun("integrate", vec![f, xe, lo, hi]))
                        }
                        Ok(v) => {
                            if v.is_infinite() {
                                self.note = Some("La integral es divergente.".into());
                            }
                            Ok(v)
                        }
                        Err(()) => {
                            let unknown = unknown_function(&f);
                            let noun = Expr::fun("integrate", vec![f, xe, lo, hi]);
                            self.note = Some(match numeric::approx(&noun) {
                                _ if unknown.is_some() => format!("Queda sin calcular: la función «{}» no está definida.", unknown.unwrap_or_default()),
                                Some(v) if v.is_finite() => format!("No he encontrado una primitiva (o la integral es impropia). Valor aproximado: {}", crate::num::format_float(v)),
                                _ => "No he encontrado una primitiva ni he podido aproximarla: puede que la integral sea divergente (o que oscile demasiado para calcularla en decimal).".into(),
                            });
                            Ok(noun)
                        }
                    };
                }
                match calculus::integrate(&f, &xe) {
                    Some(r) => Ok(ratsimp_if_smaller(&r)),
                    None => {
                        self.note = Some(match unknown_function(&f) {
                            Some(name) => format!("Queda sin calcular: la función «{name}» no está definida."),
                            None => "No he encontrado una primitiva con funciones elementales.".into(),
                        });
                        Ok(Expr::fun("integrate", vec![f, xe]))
                    }
                }
            }
            "limit" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                let at = a.get(2).cloned().ok_or("Falta el punto: limit(expr, x, punto).")?;
                let dir = match a.get(3) {
                    Some(Expr::Sym(s)) if matches!(s.as_str(), "plus" | "derecha" | "mas") => Dir::Plus,
                    Some(Expr::Sym(s)) if matches!(s.as_str(), "minus" | "izquierda" | "menos") => Dir::Minus,
                    Some(Expr::Str(s)) if s == "+" || s == "derecha" => Dir::Plus,
                    Some(Expr::Str(s)) if s == "-" || s == "izquierda" => Dir::Minus,
                    Some(_) => return Err("El lado del límite es plus (por la derecha) o minus (por la izquierda).".into()),
                    None => Dir::Both,
                };
                match calculus::limit(&f, &x, &at, dir) {
                    Some(v) => {
                        self.note = None;
                        if v.contains_und() {
                            self.note = Some("El límite no existe: los límites laterales son distintos o la función oscila.".into());
                        } else if matches!(v, Expr::Num(Num::Float(_))) && !has_float(&f) {
                            self.note = Some("Límite estimado numéricamente.".into());
                        }
                        Ok(v)
                    }
                    None => {
                        self.note = Some("No he podido calcular el límite.".into());
                        Ok(Expr::fun("limit", a))
                    }
                }
            }
            "taylor" => {
                let f = arg(0);
                // Taylor multivariable: taylor(f, [x, y], [a, b], n)
                if let Some(Expr::List(vs)) = a.get(1) {
                    let vars: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                    let pts = match a.get(2) {
                        Some(Expr::List(ps)) => ps.clone(),
                        None => vec![Expr::int(0); vars.len()],
                        _ => return Err("En Taylor multivariable el punto va entre corchetes: [a, b].".into()),
                    };
                    let k = a.get(3).and_then(|k| k.as_i64()).unwrap_or(3).clamp(0, 8) as usize;
                    return crate::analysis::taylor_multivar(&f, &vars, &pts, k);
                }
                let x = var_or_main(1, &f)?;
                let at = a.get(2).cloned().unwrap_or(Expr::int(0));
                let k = a.get(3).and_then(|k| k.as_i64()).unwrap_or(5);
                if !(0..=30).contains(&k) {
                    return Err("El grado del polinomio de Taylor tiene que estar entre 0 y 30.".into());
                }
                match calculus::taylor(&f, &x, &at, k as usize) {
                    Some(p) => Ok(Expr::fun("series", vec![p, Expr::sym(&x), at, Expr::int(k)])),
                    None => {
                        // En un polo, la serie de Laurent.
                        let s = crate::complex::laurent(&f, &x, &at, k.min(12) as i32).map_err(|_| "No he podido calcular la serie de Taylor en ese punto.".to_string())?;
                        self.note = Some("En ese punto hay un polo: es la serie de Laurent.".into());
                        Ok(s)
                    }
                }
            }
            "solve" | "linsolve" | "algsys" => self.solve(a),
            "find_root" => {
                if n < 3 {
                    return Err("Uso: find_root(f, x, a, b), con f(a) y f(b) de distinto signo.".into());
                }
                let f = solve::to_zero(&arg(0));
                let (x, lo, hi) = if n >= 4 { (sym_name(&a[1], "La variable")?, arg(2), arg(3)) } else { (main_var(&f).ok_or("Indica la variable.")?, arg(1), arg(2)) };
                let (lo, hi) = (numeric::approx(&lo).ok_or("El intervalo tiene que ser numérico.")?, numeric::approx(&hi).ok_or("El intervalo tiene que ser numérico.")?);
                let g = |t: f64| numeric::eval_at(&f, &x, t).unwrap_or(f64::NAN);
                numeric::find_root(&g, lo, hi).map(Expr::float).ok_or_else(|| "La función no cambia de signo en ese intervalo.".into())
            }
            "expand" => Ok(expand(&arg(0))),
            "factor" => Ok(factor(&arg(0))),
            "ratsimp" | "rat" => Ok(ratsimp(&arg(0))),
            "together" => Ok(ratsimp_if_smaller(&together(&arg(0)))),
            "simplify" => Ok(simplest(&arg(0))),
            "trigsimp" => Ok(trigsimp(&arg(0))),
            "trigexpand" => Ok(expand(&trigexpand(&arg(0)))),
            "partfrac" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                poly::partfrac(&f, &x).ok_or_else(|| "Solo sé descomponer cocientes de polinomios en una variable.".into())
            }
            "subst" | "at" | "ev" => self.substitute(name, a),
            "float" => Ok(numeric::to_float(&arg(0))),
            "bfloat" => {
                // Cifras: las de fpprec (16 si no se ha puesto) o las del segundo argumento.
                let digits = match a.get(1) {
                    Some(d) => d.as_i64(),
                    None => self.var("fpprec").and_then(|v| v.as_i64()),
                }
                .unwrap_or(16)
                .clamp(1, 100_000) as u32;
                Ok(bfloat_value(&arg(0), digits))
            }
            "lhs" | "rhs" => match arg(0) {
                Expr::Rel(_, l, r) => Ok(if name == "lhs" { *l } else { *r }),
                other => Ok(if name == "lhs" { other } else { Expr::int(0) }),
            },
            "num" | "denom" => {
                let (nn, d) = num_den(&together(&arg(0)));
                Ok(if name == "num" { nn } else { d })
            }
            "length" => match arg(0) {
                Expr::List(v) => Ok(Expr::int(v.len() as i64)),
                Expr::Matrix(m) => Ok(Expr::int(m.len() as i64)),
                Expr::Str(s) => Ok(Expr::int(s.chars().count() as i64)),
                other => Ok(Expr::int(other.operands().len() as i64)),
            },
            "first" | "last" | "rest" | "reverse" => {
                let Expr::List(v) = arg(0) else { return Err(format!("{name} necesita una lista.")) };
                match name {
                    "first" => v.first().cloned().ok_or_else(|| "La lista está vacía.".into()),
                    "last" => v.last().cloned().ok_or_else(|| "La lista está vacía.".into()),
                    "rest" => {
                        // rest(l, 2) quita los dos primeros; rest(l, -2), los dos últimos.
                        let n = match a.get(1) {
                            Some(n) => n.as_i64().ok_or("rest(lista, n): n tiene que ser un número entero.")?,
                            None => 1,
                        };
                        let (len, cut) = (v.len(), n.unsigned_abs() as usize);
                        if cut > len {
                            return Err(format!("rest(lista, {n}): la lista solo tiene {len} elementos."));
                        }
                        Ok(Expr::List(if n < 0 { v[..len - cut].to_vec() } else { v[cut..].to_vec() }))
                    }
                    _ => Ok(Expr::List(v.into_iter().rev().collect())),
                }
            }
            "cons" | "endcons" => {
                if a.len() != 2 {
                    return Err(format!("Uso: {name}(elemento, lista)."));
                }
                let Expr::List(mut v) = arg(1) else { return Err(format!("{name}(elemento, lista): el segundo tiene que ser una lista.")) };
                if name == "cons" {
                    v.insert(0, arg(0));
                } else {
                    v.push(arg(0));
                }
                Ok(Expr::List(v))
            }
            "append" => {
                let mut out = Vec::new();
                for x in a {
                    match x {
                        Expr::List(v) => out.extend(v),
                        other => out.push(other),
                    }
                }
                Ok(Expr::List(out))
            }
            "sort" => {
                let Expr::List(mut v) = arg(0) else { return Err("sort necesita una lista.".into()) };
                v.sort_by(|p, q| match (numeric::approx(p), numeric::approx(q)) {
                    (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
                    _ => crate::expr::order(p, q),
                });
                Ok(Expr::List(v))
            }
            "index" => {
                if let Expr::Sym(s) = &arg(0) {
                    if let Some(v) = self.get_array(s, &a[1..]) {
                        return Ok(v.clone());
                    }
                }
                index(&arg(0), &a[1..])
            }
            "listarray" => {
                let name = sym_name(&arg(0), "El nombre del array")?;
                if let Some((_, entries)) = self.arrays.iter().find(|(n, _)| *n == name) {
                    let mut pairs: Vec<(&Vec<Expr>, &Expr)> = entries.iter().map(|(k, v)| (k, v)).collect();
                    pairs.sort_by(|(ka, _), (kb, _)| compare_keys(ka, kb));
                    Ok(Expr::List(pairs.into_iter().map(|(_, v)| v.clone()).collect()))
                } else if let Some(Expr::List(v)) = self.var(&name) {
                    Ok(Expr::List(v.clone()))
                } else {
                    Err(format!("No existe ningún array llamado «{name}»."))
                }
            }
            "arrayinfo" => {
                let name = sym_name(&arg(0), "El nombre del array")?;
                let Some((_, entries)) = self.arrays.iter().find(|(n, _)| *n == name) else {
                    return Err(format!("No existe ningún array llamado «{name}»."));
                };
                let dim = entries.first().map(|(k, _)| k.len() as i64).unwrap_or(1);
                let mut keys: Vec<Vec<Expr>> = entries.iter().map(|(k, _)| k.clone()).collect();
                keys.sort_by(|a, b| compare_keys(a, b));
                let mut out = vec![Expr::sym("hashed"), Expr::int(dim)];
                out.extend(keys.into_iter().map(Expr::List));
                Ok(Expr::List(out))
            }
            "concat" | "sconcat" => Ok(Expr::Str(
                a.iter()
                    .map(|x| match x {
                        Expr::Str(s) => s.clone(),
                        other => text::linear(other),
                    })
                    .collect(),
            )),
            "assign_index" => Err("Para cambiar un elemento escribe lista[i]: valor con una variable.".into()),
            "evenp" | "oddp" => Ok(Expr::Bool(match arg(0).as_num().filter(|n| n.is_integer() && !n.is_float()).and_then(|n| n.as_integer()) {
                Some(k) => (k % num_bigint::BigInt::from(2) == num_bigint::BigInt::from(0)) == (name == "evenp"),
                None => false,
            })),
            "lmax" | "lmin" => {
                let Expr::List(v) = arg(0) else { return Err(format!("{name}(lista) necesita una lista.")) };
                if v.is_empty() {
                    return Err("La lista está vacía.".into());
                }
                Ok(func(if name == "lmax" { "max" } else { "min" }, v))
            }
            "sublist" => {
                let Expr::List(v) = arg(0) else { return Err("sublist(lista, condición) necesita una lista.".into()) };
                let pred = arg(1);
                let mut out = Vec::new();
                for x in v {
                    let r = match &pred {
                        Expr::Sym(f) => self.call(f, &[Expr::fun("§value", vec![x.clone()])])?,
                        Expr::Fun(l, la) if l == "lambda" && la.len() >= 2 => self.apply_lambda(la, vec![x.clone()])?,
                        _ => return Err("sublist(lista, condición): la condición tiene que ser una función (como evenp) o una lambda.".into()),
                    };
                    if truth(&r) == Some(true) {
                        out.push(x);
                    }
                }
                Ok(Expr::List(out))
            }
            // coeff(p, x, n): el coeficiente de xⁿ (de x si no se dice n); hipow y lopow: el
            // grado mayor y el menor.
            "coeff" | "hipow" | "lopow" => {
                let x = sym_name(&arg(1), "La variable")?;
                let cs = poly::coeffs(&expand(&arg(0)), &Expr::sym(&x)).ok_or_else(|| format!("{name} solo funciona con polinomios en {x}."))?;
                match name {
                    "coeff" => {
                        let k = if n >= 3 { arg(2).as_i64().filter(|k| *k >= 0).ok_or("El grado tiene que ser un entero mayor o igual que 0.")? } else { 1 };
                        Ok(cs.get(k as usize).cloned().unwrap_or(Expr::int(0)))
                    }
                    "hipow" => Ok(Expr::int(cs.iter().rposition(|c| !c.is_zero()).unwrap_or(0) as i64)),
                    _ => Ok(Expr::int(cs.iter().position(|c| !c.is_zero()).unwrap_or(0) as i64)),
                }
            }
            "matpow" => {
                let (m, k) = (arg(0), arg(1));
                let Expr::Matrix(_) = &m else { return Ok(pow(m, k)) };
                let k = k.as_i64().ok_or("La potencia de una matriz (^^) tiene que ser un número entero.")?;
                let base = if k < 0 { Expr::Matrix(matrix::inverse(&as_matrix(&m)?)?) } else { m.clone() };
                let size = as_matrix(&m)?.len();
                let mut r = Expr::Matrix((0..size).map(|i| (0..size).map(|j| Expr::int(i64::from(i == j))).collect()).collect());
                for _ in 0..k.unsigned_abs().min(1000) {
                    self.check_time()?;
                    r = mul_pair(r, base.clone(), true)?;
                }
                Ok(r)
            }
            // polarform(z) = |z|·e^(i·arg z)
            "polarform" => {
                let z = arg(0);
                let r = self.call("abs", &[Expr::fun("§value", vec![z.clone()])])?;
                let th = self.builtin("carg", vec![z])?;
                Ok(mul(vec![r, Expr::Pow(Box::new(Expr::sym("e")), Box::new(mul(vec![Expr::sym("i"), th])))]))
            }
            // radcan: los logaritmos de números, en primos (log 8 = 3 log 2), y fracciones juntas.
            "radcan" => Ok(rationalize(&ratsimp(&simplify(&log_primes(&arg(0)))))),
            // logcontract: c·log(a) + d·log(b) = log(a^c·b^d) (c y d números racionales)
            "logcontract" => Ok(logcontract(&arg(0))),
            "trigreduce" => Ok(crate::simplify::trigreduce(&arg(0))),
            "map" => {
                let Expr::List(v) = arg(1) else { return Err("map(f, lista) necesita una lista.".into()) };
                let mut out = Vec::new();
                match arg(0) {
                    Expr::Sym(fname) => {
                        for x in v {
                            out.push(self.call(&fname, &[Expr::fun("§value", vec![x])])?);
                        }
                    }
                    Expr::Fun(l, la) if l == "lambda" && la.len() >= 2 => {
                        for x in v {
                            out.push(self.apply_lambda(&la, vec![x])?);
                        }
                    }
                    _ => return Err("map(f, lista): f tiene que ser el nombre de una función o una lambda.".into()),
                }
                Ok(Expr::List(out))
            }
            "apply" => {
                let Expr::List(v) = arg(1) else { return Err("apply(f, lista) necesita una lista.".into()) };
                match arg(0) {
                    // apply("+", [1, 2, 3]), apply("max", […])
                    Expr::Str(op) if op == "+" => Ok(add(v)),
                    Expr::Str(op) if op == "*" => Ok(mul(v)),
                    Expr::Str(op) => self.call(&op, &v.into_iter().map(|x| Expr::fun("§value", vec![x])).collect::<Vec<_>>()),
                    Expr::Sym(fname) => self.call(&fname, &v.into_iter().map(|x| Expr::fun("§value", vec![x])).collect::<Vec<_>>()),
                    Expr::Fun(l, la) if l == "lambda" => self.apply_lambda(&la, v),
                    _ => Err("apply(f, lista): f tiene que ser una función.".into()),
                }
            }
            "lagrange" => {
                let pts = data_points(&arg(0))?;
                let x = match a.get(1) {
                    Some(Expr::Sym(s)) => s.clone(),
                    _ => "x".into(),
                };
                crate::interp::lagrange(&pts, &x)
            }
            "cspline" => {
                let pts = data_points(&arg(0))?;
                let x = match a.get(1) {
                    Some(Expr::Sym(s)) => s.clone(),
                    _ => "x".into(),
                };
                crate::interp::cspline(&pts, &x)
            }
            "linearinterpol" => {
                let pts = data_points(&arg(0))?;
                let x = match a.get(1) {
                    Some(Expr::Sym(s)) => s.clone(),
                    _ => "x".into(),
                };
                crate::interp::linear(&pts, &x)
            }
            "newton_interp" => {
                let pts = data_points(&arg(0))?;
                let x = match a.get(1) {
                    Some(Expr::Sym(s)) => s.clone(),
                    _ => "x".into(),
                };
                crate::interp::newton_interp(&pts, &x)
            }
            "divided_differences" => {
                let pts = data_points(&arg(0))?;
                let table = crate::interp::divided_differences(&pts)?;
                Ok(Expr::List(table.into_iter().map(Expr::List).collect()))
            }
            "cspline_clamped" => {
                if n < 3 {
                    return Err("Uso: cspline_clamped(puntos, dy0, dyn[, x]).".into());
                }
                let pts = data_points(&arg(0))?;
                let (dy0, dyn_) = (arg(1), arg(2));
                let x = match a.get(3) {
                    Some(Expr::Sym(s)) => s.clone(),
                    _ => "x".into(),
                };
                crate::interp::cspline_clamped(&pts, dy0, dyn_, &x)
            }
            "vandermonde" => {
                let Expr::List(xs) = arg(0) else {
                    return Err("Uso: vandermonde([x0, x1, ..., xn]).".into());
                };
                if xs.is_empty() {
                    return Err("vandermonde necesita al menos un nodo.".into());
                }
                Ok(Expr::Matrix(crate::interp::vandermonde(&xs)))
            }
            "repeating_decimal" => {
                // repeating_decimal(entero, anteperiodo, periodo) o repeating_decimal("0", "", "08")
                if n < 2 {
                    return Err("Uso: periodico(entero, anteperiodo, periodo), p. ej. periodico(0, \"\", \"08\").".into());
                }
                let int_p = arg(0).as_i64().ok_or("La parte entera tiene que ser un número entero.")?;
                let to_digits = |e: &Expr| match e {
                    Expr::Str(s) => s.clone(),
                    Expr::Num(num) if num.is_integer() => num.as_integer().map(|b| b.to_string()).unwrap_or_default(),
                    other => text::linear(other),
                };
                let (non_rep, rep) = if n == 2 { (String::new(), to_digits(&arg(1))) } else { (to_digits(&arg(1)), to_digits(&arg(2))) };
                crate::analysis::repeating_decimal(int_p, &non_rep, &rep)
            }
            "recurrence" => {
                if n < 3 {
                    return Err("Uso: recurrence(g(x), x, x0[, n]), p. ej. recurrence((x + 2/x)/2, x, 1, 10).".into());
                }
                let g = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let x0 = arg(2);
                let steps = a.get(3).and_then(|e| e.as_i64()).unwrap_or(10).clamp(2, 200) as usize;
                let rep = crate::analysis::recurrence(&g, &x, &x0, steps)?;
                if !rep.note.is_empty() {
                    self.note = Some(rep.note);
                }
                Ok(Expr::List(rep.terms))
            }
            "series_test" => {
                if n < 1 {
                    return Err("Uso: convergencia(a_n, n[, n0]), p. ej. convergencia(1/n^2, n).".into());
                }
                let term = arg(0);
                let var = var_or_main(1, &term)?;
                let k0 = a.get(2).and_then(|e| e.as_i64()).unwrap_or(1);
                let v = crate::analysis::series_test(&term, &var, k0);
                let mut note = v.criterion.clone();
                if let Some(ref s) = v.exact_sum {
                    note.push_str(&format!(" Suma exacta: {}.", text::linear(s)));
                } else if let Some(ns) = v.numeric_sum {
                    note.push_str(&format!(" Suma aproximada ≈ {}.", crate::num::format_float(ns)));
                }
                self.note = Some(note);
                Ok(Expr::Str(v.classification))
            }
            "domain" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                let conds = crate::analysis::domain(&f, &x)?;
                if conds.len() == 1 && conds[0].is_sym("all") {
                    self.note = Some(format!("Dominio: todo ℝ ({x} ∈ ℝ)."));
                    return Ok(Expr::sym("all"));
                }
                Ok(Expr::List(conds))
            }
            "asymptotes" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                let asy = crate::analysis::asymptotes(&f, &x);
                let mut items = Vec::new();
                let mut parts = Vec::new();
                if !asy.vertical.is_empty() {
                    let s: Vec<String> = asy.vertical.iter().map(text::linear).collect();
                    parts.push(format!("Verticales: {}", s.join(", ")));
                    items.extend(asy.vertical);
                }
                if !asy.horizontal.is_empty() {
                    let s: Vec<String> = asy.horizontal.iter().map(|(d, e)| format!("{} ({d})", text::linear(e))).collect();
                    parts.push(format!("Horizontales: {}", s.join(", ")));
                    for (_, e) in asy.horizontal {
                        if !items.contains(&e) {
                            items.push(e);
                        }
                    }
                }
                if !asy.oblique.is_empty() {
                    let s: Vec<String> = asy.oblique.iter().map(|(d, e)| format!("{} ({d})", text::linear(e))).collect();
                    parts.push(format!("Oblicuas: {}", s.join(", ")));
                    for (_, e) in asy.oblique {
                        if !items.contains(&e) {
                            items.push(e);
                        }
                    }
                }
                self.note = Some(if parts.is_empty() { "No tiene asíntotas.".into() } else { parts.join(" · ") });
                Ok(Expr::List(items))
            }
            "continuity" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                if let Some(x0) = a.get(2) {
                    let rep = crate::analysis::continuity_at(&f, &x, x0);
                    self.note = Some(rep.detail);
                    return Ok(Expr::Str(rep.kind));
                }
                let discs = crate::analysis::discontinuities(&f, &x);
                if discs.is_empty() {
                    self.note = Some("No se han encontrado discontinuidades.".into());
                    return Ok(Expr::List(vec![]));
                }
                let summary: Vec<String> = discs.iter().map(|d| format!("{x} = {}: {} ({})", text::linear(&d.point), d.kind, d.detail)).collect();
                self.note = Some(summary.join(" | "));
                Ok(Expr::List(discs.into_iter().map(|d| Expr::List(vec![Expr::eq(Expr::sym(&x), d.point), Expr::Str(d.kind)])).collect()))
            }
            "inverse_fn" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                crate::analysis::inverse_fn(&f, &x)
            }
            "tangent_line" => {
                if n < 3 {
                    return Err("Uso: recta_tangente(f, x, x0), p. ej. recta_tangente(x^2, x, 1).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                crate::analysis::tangent_line(&f, &x, &arg(2))
            }
            "normal_line" => {
                if n < 3 {
                    return Err("Uso: recta_normal(f, x, x0), p. ej. recta_normal(x^2, x, 1).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                crate::analysis::normal_line(&f, &x, &arg(2))
            }
            "differentiability" => {
                if n < 3 {
                    return Err("Uso: derivabilidad(f, x, x0), p. ej. derivabilidad(abs(x), x, 0).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let rep = crate::analysis::differentiability_at(&f, &x, &arg(2));
                self.note = Some(rep.note);
                Ok(Expr::Bool(rep.differentiable))
            }
            "extrema" => {
                let f = arg(0);
                // Multivariable: extrema(f, [x, y]) con clasificación por Hessiana
                if let Some(Expr::List(vs)) = a.get(1) {
                    let vars: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                    let pts = crate::analysis::extrema_multivar(&f, &vars)?;
                    if pts.is_empty() {
                        self.note = Some("No se han encontrado puntos críticos reales.".into());
                    }
                    return Ok(Expr::List(
                        pts.into_iter()
                            .map(|(coords, val, kind)| Expr::List(vec![Expr::Str(kind), Expr::List(coords), val]))
                            .collect(),
                    ));
                }
                let x = var_or_main(1, &f)?;
                let interval = if n >= 4 { Some((&a[2], &a[3])) } else { None };
                let rep = crate::analysis::extrema(&f, &x, interval)?;
                let mut notes = Vec::new();
                if let Some((ref xm, ref ym)) = rep.global_min {
                    notes.push(format!("Mínimo absoluto en ({}, {})", text::linear(xm), text::linear(ym)));
                }
                if let Some((ref xm, ref ym)) = rep.global_max {
                    notes.push(format!("Máximo absoluto en ({}, {})", text::linear(xm), text::linear(ym)));
                }
                if !notes.is_empty() {
                    self.note = Some(notes.join(" · "));
                } else if rep.locals.is_empty() {
                    self.note = Some("No se han encontrado extremos locales.".into());
                }
                let mut rows: Vec<Expr> = rep
                    .locals
                    .into_iter()
                    .map(|p| Expr::List(vec![Expr::Str(p.kind), Expr::List(vec![p.x, p.y])]))
                    .collect();
                if let Some((xm, ym)) = rep.global_min {
                    rows.push(Expr::List(vec![Expr::Str("mínimo absoluto".into()), Expr::List(vec![xm, ym])]));
                }
                if let Some((xm, ym)) = rep.global_max {
                    rows.push(Expr::List(vec![Expr::Str("máximo absoluto".into()), Expr::List(vec![xm, ym])]));
                }
                Ok(Expr::List(rows))
            }
            "inflection" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                let pts = crate::analysis::inflection_points(&f, &x)?;
                if pts.is_empty() {
                    self.note = Some("No se han encontrado puntos de inflexión.".into());
                }
                Ok(Expr::List(pts.into_iter().map(|(px, py)| Expr::List(vec![px, py])).collect()))
            }
            "monotonicity" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                let df = calculus::diff(&f, &Expr::sym(&x));
                let inc = solve::solve_ineq(&Expr::Rel(Rel::Gt, Box::new(df.clone()), Box::new(Expr::int(0))), &x)?;
                let dec = solve::solve_ineq(&Expr::Rel(Rel::Lt, Box::new(df), Box::new(Expr::int(0))), &x)?;
                let fmt_ineq = |s: solve::IneqSolution| if s.all { Expr::sym("all") } else { Expr::List(s.intervals) };
                Ok(Expr::List(vec![
                    Expr::List(vec![Expr::Str("creciente".into()), fmt_ineq(inc)]),
                    Expr::List(vec![Expr::Str("decreciente".into()), fmt_ineq(dec)]),
                ]))
            }
            "concavity" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                let d2f = calculus::diff_n(&f, &Expr::sym(&x), 2);
                let conv = solve::solve_ineq(&Expr::Rel(Rel::Gt, Box::new(d2f.clone()), Box::new(Expr::int(0))), &x)?;
                let conc = solve::solve_ineq(&Expr::Rel(Rel::Lt, Box::new(d2f), Box::new(Expr::int(0))), &x)?;
                let fmt_ineq = |s: solve::IneqSolution| if s.all { Expr::sym("all") } else { Expr::List(s.intervals) };
                Ok(Expr::List(vec![
                    Expr::List(vec![Expr::Str("convexa (∪)".into()), fmt_ineq(conv)]),
                    Expr::List(vec![Expr::Str("cóncava (∩)".into()), fmt_ineq(conc)]),
                ]))
            }
            "study" => {
                let f = arg(0);
                let x = var_or_main(1, &f)?;
                let dom = crate::analysis::domain(&f, &x)?;
                let asy = crate::analysis::asymptotes(&f, &x);
                let ext = crate::analysis::extrema(&f, &x, None)?;
                let infs = crate::analysis::inflection_points(&f, &x)?;
                let dom_s = if dom.len() == 1 && dom[0].is_sym("all") {
                    "ℝ".into()
                } else {
                    dom.iter().map(text::linear).collect::<Vec<_>>().join(", ")
                };
                self.printed.push(Expr::Str(format!("Dominio: {dom_s}")));
                let mut asy_s = Vec::new();
                for v in &asy.vertical {
                    asy_s.push(format!("AV {}", text::linear(v)));
                }
                for (d, h) in &asy.horizontal {
                    asy_s.push(format!("AH {} ({d})", text::linear(h)));
                }
                for (d, o) in &asy.oblique {
                    asy_s.push(format!("AO {} ({d})", text::linear(o)));
                }
                self.printed.push(Expr::Str(format!("Asíntotas: {}", if asy_s.is_empty() { "ninguna".into() } else { asy_s.join(", ") })));
                let ext_s: Vec<String> = ext.locals.iter().map(|p| format!("{} en ({}, {})", p.kind, text::linear(&p.x), text::linear(&p.y))).collect();
                self.printed.push(Expr::Str(format!("Extremos: {}", if ext_s.is_empty() { "ninguno".into() } else { ext_s.join(", ") })));
                let inf_s: Vec<String> = infs.iter().map(|(px, py)| format!("({}, {})", text::linear(px), text::linear(py))).collect();
                self.printed.push(Expr::Str(format!("Puntos de inflexión: {}", if inf_s.is_empty() { "ninguno".into() } else { inf_s.join(", ") })));
                Ok(Expr::sym("done"))
            }
            "mvt" => {
                if n < 4 {
                    return Err("Uso: valor_medio(f, x, a, b), p. ej. valor_medio(x^3 - x, x, 0, 2).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let cs = crate::analysis::mean_value_theorem(&f, &x, &arg(2), &arg(3))?;
                Ok(Expr::List(cs.into_iter().map(|c| Expr::eq(Expr::sym("c"), c)).collect()))
            }
            "impdiff" => {
                if n < 3 {
                    return Err("Uso: derivada_implicita(ecuación, y, x), p. ej. derivada_implicita(x^2 + y^2 = 1, y, x).".into());
                }
                let y = sym_name(&a[1], "La variable dependiente")?;
                let x = sym_name(&a[2], "La variable independiente")?;
                crate::analysis::implicit_diff(&arg(0), &y, &x)
            }
            "riemann" => {
                if n < 5 {
                    return Err("Uso: suma_riemann(f, x, a, b, n[, \"izq\"|\"der\"|\"medio\"]).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let kind = match a.get(5) {
                    Some(Expr::Str(s)) => s.as_str(),
                    Some(Expr::Sym(s)) => s.as_str(),
                    _ => "right",
                };
                crate::analysis::riemann_sum(&f, &x, &arg(2), &arg(3), &arg(4), kind)
            }
            "area" => {
                if n < 4 {
                    return Err("Uso: area(f, x, a, b) o area(f, g, x, a, b).".into());
                }
                if n >= 5 && matches!(a[2], Expr::Sym(_)) {
                    let x = sym_name(&a[2], "La variable")?;
                    crate::analysis::area_between(&arg(0), Some(&arg(1)), &x, &arg(3), &arg(4))
                } else {
                    let x = sym_name(&a[1], "La variable")?;
                    crate::analysis::area_between(&arg(0), None, &x, &arg(2), &arg(3))
                }
            }
            "arc_length" => {
                if n < 4 {
                    return Err("Uso: longitud_arco(f, x, a, b) o longitud_arco([x(t), y(t)], t, a, b).".into());
                }
                let t = sym_name(&a[1], "La variable")?;
                crate::analysis::arc_length(&arg(0), &t, &arg(2), &arg(3))
            }
            "volume_rev" => {
                if n < 4 {
                    return Err("Uso: volumen_revolucion(f, x, a, b).".into());
                }
                let x = sym_name(&a[1], "La variable")?;
                crate::analysis::volume_rev(&arg(0), &x, &arg(2), &arg(3))
            }
            "bisection" => {
                if n < 4 {
                    return Err("Uso: biseccion(f, x, a, b[, tol_o_n]), p. ej. biseccion(x^2 - 2, x, 1, 2, 1e-10).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let lo = numeric::approx(&arg(2)).ok_or("El extremo a tiene que ser un número.")?;
                let hi = numeric::approx(&arg(3)).ok_or("El extremo b tiene que ser un número.")?;
                let (tol, fixed_n) = match a.get(4).and_then(numeric::approx) {
                    Some(v) if v >= 1.0 => (1e-15, Some(v.round() as usize)),
                    Some(v) if v > 0.0 => (v, None),
                    _ => (1e-10, None),
                };
                let r = crate::analysis::bisection(&f, &x, lo, hi, tol, fixed_n)?;
                self.note = Some(format!(
                    "Bisección: {} iteraciones (mínimo teórico para tol: {}), cota de error ≤ {:.3e}.",
                    r.iterations, r.min_iterations, r.error_bound
                ));
                Ok(Expr::float(r.root))
            }
            "secant" => {
                if n < 4 {
                    return Err("Uso: secante(f, x, x0, x1[, tol]).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let x0 = numeric::approx(&arg(2)).ok_or("x0 tiene que ser un número.")?;
                let x1 = numeric::approx(&arg(3)).ok_or("x1 tiene que ser un número.")?;
                let tol = a.get(4).and_then(numeric::approx).unwrap_or(1e-12);
                let (root, iters) = crate::analysis::secant(&f, &x, x0, x1, tol)?;
                self.note = Some(format!("Método de la secante: convergencia en {iters} iteraciones."));
                Ok(Expr::float(root))
            }
            "fixed_point" => {
                if n < 3 {
                    return Err("Uso: punto_fijo(g, x, x0[, tol]).".into());
                }
                let g = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let x0 = numeric::approx(&arg(2)).ok_or("x0 tiene que ser un número.")?;
                let tol = a.get(3).and_then(numeric::approx).unwrap_or(1e-12);
                let (root, iters) = crate::analysis::fixed_point(&g, &x, x0, tol)?;
                self.note = Some(format!("Iteración de punto fijo: convergencia en {iters} iteraciones."));
                Ok(Expr::float(root))
            }
            "newton_check" => {
                if n < 5 {
                    return Err("Uso: newton_convergencia(f, x, a, b, x0).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let lo = numeric::approx(&arg(2)).ok_or("a tiene que ser un número.")?;
                let hi = numeric::approx(&arg(3)).ok_or("b tiene que ser un número.")?;
                let x0 = numeric::approx(&arg(4)).ok_or("x0 tiene que ser un número.")?;
                Ok(Expr::Str(crate::analysis::newton_convergence_check(&f, &x, lo, hi, x0)?))
            }
            "interp_error" => {
                if n < 4 {
                    return Err("Uso: error_interpolacion(f, x, [x0, x1, ...], punto).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let Expr::List(ns) = arg(2) else {
                    return Err("Los nodos tienen que ir en una lista [x0, x1, ...].".into());
                };
                let nodes: Vec<f64> = ns
                    .iter()
                    .map(|e| numeric::approx(e).ok_or_else(|| "Cada nodo tiene que ser un número.".to_string()))
                    .collect::<Result<_, _>>()?;
                let eval_x = numeric::approx(&arg(3)).ok_or("El punto de evaluación tiene que ser un número.")?;
                let (bound, max_d) = crate::analysis::interp_error_bound(&f, &x, &nodes, eval_x)?;
                self.note = Some(format!("Cota teórica |E_n(x)| ≤ {bound:.6e} (con max |f^({})| ≈ {}).", nodes.len(), crate::num::format_float(max_d)));
                Ok(Expr::float(bound))
            }
            "rect_left" | "rect_right" | "midpoint" | "trapezoid" | "simpson" => {
                if n < 4 {
                    return Err(format!("Uso: {name}(f, x, a, b[, n])."));
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let sub_n = a.get(4).and_then(|e| e.as_i64()).unwrap_or(1).max(1) as usize;
                let rule = crate::analysis::QuadRule::from_name(name).unwrap();
                crate::analysis::quad_rule(&f, &x, &arg(2), &arg(3), sub_n, rule)
            }
            "gauss_quad" => {
                if n < 4 {
                    return Err("Uso: gauss_quad(f, x, a, b[, n]).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let lo = numeric::approx(&arg(2)).ok_or("a tiene que ser un número.")?;
                let hi = numeric::approx(&arg(3)).ok_or("b tiene que ser un número.")?;
                let pts = a.get(4).and_then(|e| e.as_i64()).unwrap_or(5).clamp(1, 64) as usize;
                Ok(Expr::float(crate::analysis::gauss_legendre(&f, &x, lo, hi, pts)?))
            }
            "quad_error" => {
                if n < 6 {
                    return Err("Uso: error_cuadratura(f, x, a, b, \"simpson\"|\"trapecio\"|\"punto_medio\"|\"rectangulo\", n_o_tol).".into());
                }
                let f = arg(0);
                let x = sym_name(&a[1], "La variable")?;
                let lo = numeric::approx(&arg(2)).ok_or("a tiene que ser un número.")?;
                let hi = numeric::approx(&arg(3)).ok_or("b tiene que ser un número.")?;
                let mname = match &a[4] {
                    Expr::Str(s) => s.as_str(),
                    Expr::Sym(s) => s.as_str(),
                    _ => return Err("El método tiene que ser \"simpson\", \"trapecio\", \"punto_medio\" o \"rectangulo\".".into()),
                };
                let rule = crate::analysis::QuadRule::from_name(mname)
                    .ok_or("Método no reconocido (usa \"simpson\", \"trapecio\", \"punto_medio\" o \"rectangulo\").")?;
                let param = numeric::approx(&arg(5)).ok_or("Indica un número de subintervalos n o una tolerancia ε.")?;
                let rep = crate::analysis::quad_error_analysis(&f, &x, lo, hi, rule, param)?;
                self.note = Some(format!(
                    "{} (n = {}): valor ≈ {}, cota de error ≤ {:.3e} (max |derivada| ≈ {}).",
                    rep.rule.label(),
                    rep.n,
                    crate::num::format_float(rep.approx_value),
                    rep.error_bound,
                    crate::num::format_float(rep.max_deriv)
                ));
                Ok(Expr::List(vec![
                    Expr::eq(Expr::sym("n"), Expr::int(rep.n as i64)),
                    Expr::eq(Expr::sym("valor"), Expr::float(rep.approx_value)),
                    Expr::eq(Expr::sym("cota_error"), Expr::float(rep.error_bound)),
                ]))
            }
            "allroots" | "realroots" => {
                let f = solve::to_zero(&arg(0));
                let x = main_var(&f).ok_or("allroots necesita un polinomio en una variable.")?;
                let cs = poly::coeffs(&f, &Expr::sym(&x)).ok_or("allroots necesita un polinomio.")?;
                let cf: Vec<f64> = cs.iter().map(|c| numeric::approx(c).ok_or("Los coeficientes tienen que ser números.")).collect::<Result<_, _>>()?;
                let roots = numeric::poly_roots(&cf);
                let xe = Expr::sym(&x);
                Ok(Expr::List(
                    roots
                        .into_iter()
                        .filter(|r| name == "allroots" || r.1 == 0.0)
                        .map(|(re, im)| {
                            let val = if im.abs() < 1e-14 {
                                Expr::float(re)
                            } else {
                                let imag = if (im - 1.0).abs() < 1e-14 {
                                    Expr::sym("i")
                                } else if (im + 1.0).abs() < 1e-14 {
                                    neg(Expr::sym("i"))
                                } else {
                                    mul(vec![Expr::float(im), Expr::sym("i")])
                                };
                                if re.abs() < 1e-14 {
                                    imag
                                } else {
                                    add(vec![Expr::float(re), imag])
                                }
                            };
                            Expr::eq(xe.clone(), val)
                        })
                        .collect(),
                ))
            }
            "romberg" | "quad_qags" | "quad_qag" | "nintegrate" => {
                if a.len() < 4 {
                    return Err(format!("Uso: {name}(f, x, a, b)."));
                }
                let x = sym_name(&a[1], "La variable")?;
                let (lo, hi) = (numeric::approx(&arg(2)).ok_or("Los límites tienen que ser números.")?, numeric::approx(&arg(3)).ok_or("Los límites tienen que ser números.")?);
                let f = arg(0);
                let g = |t: f64| numeric::eval_at(&f, &x, t).unwrap_or(f64::NAN);
                let v = numeric::integrate_expr(&f, &x, &g, lo, hi).filter(|v| v.is_finite()).ok_or("No he podido calcular la integral (¿no converge?).")?;
                if name.starts_with("quad") {
                    // Como Maxima: [valor, error estimado, evaluaciones, código]
                    return Ok(Expr::List(vec![Expr::float(v), Expr::float(1e-12 * v.abs().max(1.0)), Expr::int(21), Expr::int(0)]));
                }
                Ok(Expr::float(v))
            }
            "matrix" => {
                if a.is_empty() {
                    return Err("Escribe las filas: matrix([1, 2], [3, 4]).".into());
                }
                // Matrix([[1, 2], [3, 4]]) (alias de SymPy): una sola lista con las filas dentro.
                let mut a = a;
                if let [Expr::List(rs)] = a.as_slice() {
                    if !rs.is_empty() && rs.iter().all(|r| matches!(r, Expr::List(_))) {
                        a = rs.clone();
                    }
                }
                let mut rows = Vec::new();
                for r in a {
                    match r {
                        Expr::List(v) => rows.push(v),
                        _ => return Err("Cada fila de la matriz va entre corchetes: matrix([1, 2], [3, 4]).".into()),
                    }
                }
                let w = rows[0].len();
                if rows.iter().any(|r| r.len() != w) || w == 0 {
                    return Err("Todas las filas de la matriz tienen que tener el mismo número de elementos.".into());
                }
                Ok(Expr::Matrix(rows))
            }
            "determinant" => matrix::determinant(&as_matrix(&arg(0))?),
            "invert" => Ok(Expr::Matrix(matrix::inverse(&as_matrix(&arg(0))?)?.into_iter().map(|r| r.iter().map(|x| if x.symbols().is_empty() { x.clone() } else { ratsimp(x) }).collect()).collect())),
            "transpose" => match arg(0) {
                Expr::List(v) => Ok(Expr::Matrix(v.into_iter().map(|x| vec![x]).collect())),
                other => Ok(Expr::Matrix(matrix::transpose(&as_matrix(&other)?))),
            },
            "rank" => Ok(Expr::int(matrix::rank(&as_matrix(&arg(0))?) as i64)),
            "trace" => matrix::trace(&as_matrix(&arg(0))?),
            "echelon" => Ok(Expr::Matrix(matrix::rref(&as_matrix(&arg(0))?).0)),
            "ident" => {
                let k = arg(0).as_i64().filter(|k| (1..=50).contains(k)).ok_or("ident(n): n entre 1 y 50.")?;
                Ok(Expr::Matrix(matrix::identity(k as usize)))
            }
            "zeromatrix" => {
                let r = arg(0).as_i64().filter(|k| (1..=50).contains(k)).ok_or("zeromatrix(filas, columnas), entre 1 y 50.")?;
                let c = a.get(1).and_then(|k| k.as_i64()).unwrap_or(r).clamp(1, 50);
                Ok(Expr::Matrix(matrix::zeros(r as usize, c as usize)))
            }
            "row" | "col" => {
                let m = as_matrix(&arg(0))?;
                let k = arg(1).as_i64().ok_or("El número de fila o columna tiene que ser un entero.")?;
                let (rr, cc) = matrix::dims(&m);
                let lim = if name == "row" { rr } else { cc };
                if k < 1 || k as usize > lim {
                    return Err(format!("La matriz no tiene esa {} ({k}).", if name == "row" { "fila" } else { "columna" }));
                }
                let k = k as usize - 1;
                Ok(if name == "row" { Expr::List(m[k].clone()) } else { Expr::List(m.iter().map(|r| r[k].clone()).collect()) })
            }
            "charpoly" => {
                let m = as_matrix(&arg(0))?;
                let v = match a.get(1) {
                    Some(Expr::Sym(s)) => s.clone(),
                    _ => "lambda".into(),
                };
                matrix::charpoly(&m, &v)
            }
            "jordan" => {
                let m = as_matrix(&arg(0))?;
                if !matrix::is_square(&m) {
                    return Err("La forma de Jordan es de una matriz cuadrada.".into());
                }
                let Expr::List(vals) = self.builtin("eigenvalues", vec![Expr::Matrix(m.clone())])? else { return Err("No he podido calcular los autovalores.".into()) };
                let (p, j) = matrix::jordan(&m, &vals)?;
                self.note = Some("[P, J] con A = P·J·P⁻¹.".into());
                Ok(Expr::List(vec![Expr::Matrix(p), Expr::Matrix(j)]))
            }
            "eigenvalues" => {
                let m = as_matrix(&arg(0))?;
                let p = matrix::charpoly(&m, "lambda")?;
                let s = solve::solve_one(&p, "lambda").map_err(|e| format!("No he podido sacar los autovalores: {e}"))?;
                if s.approximate {
                    self.note = Some("Autovalores aproximados.".into());
                }
                Ok(Expr::List(eigen_with_multiplicity(&p, s.values)))
            }
            "eigenvectors" => {
                let m = as_matrix(&arg(0))?;
                let p = matrix::charpoly(&m, "lambda")?;
                let s = solve::solve_one(&p, "lambda").map_err(|e| format!("No he podido sacar los autovalores: {e}"))?;
                let mut out = Vec::new();
                for l in s.values {
                    let shifted: matrix::M = m.iter().enumerate().map(|(i, r)| r.iter().enumerate().map(|(j, x)| if i == j { sub(x.clone(), l.clone()) } else { x.clone() }).collect()).collect();
                    let basis = nullspace(&shifted);
                    out.push(Expr::List(vec![l, Expr::List(basis.into_iter().map(Expr::List).collect())]));
                }
                Ok(Expr::List(out))
            }
            "lu" => {
                let m = as_matrix(&arg(0))?;
                let (l, u, p) = matrix::lu(&m)?;
                Ok(Expr::List(vec![Expr::Matrix(l), Expr::Matrix(u), Expr::Matrix(p)]))
            }
            "qr" => {
                let m = as_matrix(&arg(0))?;
                let (q, r) = matrix::qr(&m)?;
                Ok(Expr::List(vec![Expr::Matrix(q), Expr::Matrix(r)]))
            }
            "expm" => {
                let m = as_matrix(&arg(0))?;
                Ok(Expr::Matrix(matrix::expm(&m)?))
            }
            "nullspace" => {
                let m = as_matrix(&arg(0))?;
                let basis = nullspace(&m);
                Ok(Expr::List(basis.into_iter().map(Expr::List).collect()))
            }
            "cholesky" => Ok(Expr::Matrix(matrix::cholesky(&as_matrix(&arg(0))?)?)),
            "gram_schmidt" => {
                let Expr::List(vs) = arg(0) else {
                    return Err("Uso: gram_schmidt([[1, 1, 0], [1, 0, 1]][, true]).".into());
                };
                let vecs: Vec<Vec<Expr>> = vs
                    .into_iter()
                    .map(|e| match e {
                        Expr::List(r) => Ok(r),
                        _ => Err("Cada vector tiene que ser una lista, p. ej. [1, 0, 1].".into()),
                    })
                    .collect::<Result<_, String>>()?;
                let norm = !a.get(1).is_some_and(|e| matches!(e, Expr::Bool(false)) || e.is_sym("false"));
                let out = matrix::gram_schmidt(&vecs, norm)?;
                Ok(Expr::List(out.into_iter().map(Expr::List).collect()))
            }
            "svd" => {
                let (u, s, v) = matrix::svd(&as_matrix(&arg(0))?)?;
                Ok(Expr::List(vec![Expr::Matrix(u), Expr::Matrix(s), Expr::Matrix(v)]))
            }
            "pinv" => Ok(Expr::Matrix(matrix::pinv(&as_matrix(&arg(0))?)?)),
            "cond" => Ok(Expr::float(matrix::cond_number(&as_matrix(&arg(0))?)?)),
            "diagonalize" => {
                let m = as_matrix(&arg(0))?;
                if !matrix::is_square(&m) {
                    return Err("diagonalize necesita una matriz cuadrada.".into());
                }
                let sz = m.len();
                let p_char = matrix::charpoly(&m, "lambda")?;
                let s = solve::solve_one(&p_char, "lambda").map_err(|e| format!("No he podido sacar los autovalores: {e}"))?;
                let mut cols: Vec<Vec<Expr>> = Vec::new();
                let mut d_vals: Vec<Expr> = Vec::new();
                for l in s.values {
                    let shifted: matrix::M = m.iter().enumerate().map(|(i, r)| r.iter().enumerate().map(|(j, x)| if i == j { sub(x.clone(), l.clone()) } else { x.clone() }).collect()).collect();
                    for v in nullspace(&shifted) {
                        cols.push(v);
                        d_vals.push(l.clone());
                    }
                }
                if cols.len() != sz {
                    return Err("La matriz no es diagonalizable (faltan autovectores linealmente independientes).".into());
                }
                let p_mat: matrix::M = (0..sz).map(|i| (0..sz).map(|j| cols[j][i].clone()).collect()).collect();
                let mut d_mat = matrix::zeros(sz, sz);
                for (i, val) in d_vals.into_iter().enumerate() {
                    d_mat[i][i] = val;
                }
                Ok(Expr::List(vec![Expr::Matrix(p_mat), Expr::Matrix(d_mat)]))
            }
            "discriminant" => {
                let p = arg(0);
                let x = var_or_main(1, &p)?;
                matrix::discriminant(&p, &x)
            }
            "cardano" => {
                let eq = arg(0);
                let x = var_or_main(1, &eq)?;
                let roots = solve::solve_cubic_exact(&eq, &x)?;
                Ok(Expr::List(roots.into_iter().map(|r| Expr::eq(Expr::sym(&x), r)).collect()))
            }
            "ode_system" => {
                if n < 2 {
                    return Err("Uso: sistema_edo(A, t[, y0]), p. ej. sistema_edo(matrix([0, 1], [-1, 0]), t, [1, 0]).".into());
                }
                let m = as_matrix(&arg(0))?;
                let t = sym_name(&a[1], "La variable")?;
                let y0 = match a.get(2) {
                    Some(Expr::List(v)) => Some(v.as_slice()),
                    Some(_) => return Err("La condición inicial y0 tiene que ser una lista, p. ej. [1, 0].".into()),
                    None => None,
                };
                Ok(Expr::List(crate::ode::solve_ode_system(&m, &t, y0)?))
            }
            "tangent_plane" => {
                if n < 3 {
                    return Err("Uso: plano_tangente(f, [x, y], [x0, y0]).".into());
                }
                let f = arg(0);
                let (Expr::List(vs), Expr::List(ps)) = (arg(1), arg(2)) else {
                    return Err("Uso: plano_tangente(f, [x, y], [x0, y0]).".into());
                };
                if vs.len() != 2 || ps.len() != 2 {
                    return Err("plano_tangente necesita 2 variables [x, y] y un punto [x0, y0].".into());
                }
                let x = sym_name(&vs[0], "La primera variable")?;
                let y = sym_name(&vs[1], "La segunda variable")?;
                crate::analysis::tangent_plane(&f, &x, &y, &ps[0], &ps[1])
            }
            "directional_diff" => {
                if n < 4 {
                    return Err("Uso: derivada_direccional(f, [x, y], [x0, y0], [u, v]).".into());
                }
                let (Expr::List(vs), Expr::List(ps), Expr::List(ds)) = (arg(1), arg(2), arg(3)) else {
                    return Err("Uso: derivada_direccional(f, [x, y], [x0, y0], [u, v]).".into());
                };
                let vars: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                crate::analysis::directional_diff(&arg(0), &vars, &ps, &ds)
            }
            "potential" => {
                if n < 2 {
                    return Err("Uso: potencial([P, Q], [x, y]) o potencial([P, Q, R], [x, y, z]).".into());
                }
                let (Expr::List(fs), Expr::List(vs)) = (arg(0), arg(1)) else {
                    return Err("Uso: potencial([P, Q], [x, y]).".into());
                };
                let vars: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                crate::analysis::scalar_potential(&fs, &vars)
            }
            "residue" => {
                if n < 3 {
                    return Err("Uso: residuo(f, z, z0), p. ej. residuo(1/(z^2 + 1), z, i).".into());
                }
                let z = sym_name(&a[1], "La variable")?;
                crate::complex::residue(&arg(0), &z, &arg(2))
            }
            "poles" => {
                let f = arg(0);
                let z = var_or_main(1, &f)?;
                let ps = crate::complex::poles(&f, &z)?;
                Ok(Expr::List(
                    ps.into_iter()
                        .map(|(p, ord)| Expr::List(vec![p, Expr::int(ord as i64)]))
                        .collect(),
                ))
            }
            "laurent" => {
                if n < 4 {
                    return Err("Uso: laurent(f, z, z0, orden), p. ej. laurent(1/sin(z), z, 0, 3).".into());
                }
                let z = sym_name(&a[1], "La variable")?;
                let ord = arg(3).as_i64().ok_or("El orden de Laurent tiene que ser un entero.")? as i32;
                crate::complex::laurent(&arg(0), &z, &arg(2), ord)
            }
            "legendre_p" | "chebyshev_t" | "chebyshev_u" | "hermite_h" | "laguerre_l" => {
                if n < 2 {
                    return Err(format!("Uso: {name}(n, x)."));
                }
                let deg = arg(0).as_i64().filter(|&k| k >= 0).ok_or("El grado n tiene que ser un entero no negativo.")? as usize;
                let x = arg(1);
                match name {
                    "legendre_p" => crate::special::legendre_p(deg, &x),
                    "chebyshev_t" => crate::special::chebyshev_t(deg, &x),
                    "chebyshev_u" => crate::special::chebyshev_u(deg, &x),
                    "hermite_h" => crate::special::hermite_h(deg, &x),
                    "laguerre_l" => crate::special::laguerre_l(deg, &x),
                    _ => unreachable!(),
                }
            }
            "bernoulli" => {
                let k = arg(0).as_i64().filter(|&k| k >= 0).ok_or("bernoulli(n) necesita un entero ≥ 0.")? as usize;
                crate::special::bernoulli(k)
            }
            "harmonic" => {
                if a.len() == 1 && arg(0).as_num().is_none() {
                    // Con n simbólico se queda como Hₙ (sirve en límites: Hₙ − ln n → γ).
                    return Ok(Expr::fun("harmonic", vec![arg(0)]));
                }
                let k = arg(0).as_i64().filter(|&k| k >= 0).ok_or("harmonic(n) necesita un entero ≥ 0.")? as usize;
                let r = a.get(1).and_then(|e| e.as_i64()).filter(|&r| r >= 1).unwrap_or(1) as u32;
                crate::special::harmonic(k, r)
            }
            "catalan" => {
                let k = arg(0).as_i64().filter(|&k| k >= 0).ok_or("catalan(n) necesita un entero ≥ 0.")? as usize;
                crate::special::catalan_num(k)
            }
            "stirling2" => {
                if n < 2 {
                    return Err("Uso: stirling2(n, k).".into());
                }
                let nn = arg(0).as_i64().filter(|&k| k >= 0).ok_or("stirling2 necesita enteros ≥ 0.")? as usize;
                let kk = arg(1).as_i64().filter(|&k| k >= 0).ok_or("stirling2 necesita enteros ≥ 0.")? as usize;
                crate::special::stirling2(nn, kk)
            }
            "partitions" => {
                let k = arg(0).as_i64().filter(|&k| k >= 0).ok_or("partitions(n) necesita un entero ≥ 0.")? as usize;
                crate::special::partitions(k)
            }
            "linprog" => {
                if n < 3 {
                    return Err("Uso: linprog(c, A, b) — maximiza c·x sujeto a A·x ≤ b, x ≥ 0.".into());
                }
                let Expr::List(c) = arg(0) else {
                    return Err("El vector objetivo c tiene que ser una lista, p. ej. [3, 2].".into());
                };
                let amat = as_matrix(&arg(1))?;
                let Expr::List(b) = arg(2) else {
                    return Err("El vector de cotas b tiene que ser una lista, p. ej. [4, 6].".into());
                };
                let (opt, xsol) = crate::optimize::simplex_max(&c, &amat, &b)?;
                self.note = Some(format!("Óptimo exacto = {} en {}", text::linear(&opt), text::linear(&Expr::List(xsol.clone()))));
                Ok(Expr::List(vec![opt, Expr::List(xsol)]))
            }
            "minimize" => {
                let f = arg(0);
                if n == 2 {
                    // Sin punto inicial: el menor de los puntos críticos, exacto si se puede.
                    let vs = match arg(1) {
                        Expr::List(v) => v,
                        v => vec![v],
                    };
                    let names: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                    let grad: Vec<Expr> = vs.iter().map(|v| calculus::diff(&f, v)).collect();
                    let sols = solve::solve_system(&grad, &names).unwrap_or_default();
                    let at = |s: &[(String, Expr)], e: &Expr| s.iter().fold(e.clone(), |e, (n, x)| simplify::subst(&e, &Expr::sym(n), x));
                    let best = sols
                        .iter()
                        .filter(|s| s.len() == names.len() && s.iter().all(|(_, x)| numeric::approx(x).is_some()))
                        .filter_map(|s| numeric::approx(&at(s, &f)).map(|v| (v, s)))
                        .min_by(|p, q| p.0.total_cmp(&q.0));
                    let (v, s) = best.ok_or("No he encontrado puntos críticos: da un punto inicial, minimizar(f, [x, y], [x0, y0]).")?;
                    // ¿Es de verdad un mínimo? Se mira alrededor, también lejos.
                    let p: Vec<f64> = names.iter().filter_map(|n| s.iter().find(|q| q.0 == *n).and_then(|q| numeric::approx(&q.1))).collect();
                    let lower = (0..720).any(|k| {
                        let r = [1e-3, 0.1, 1.0, 10.0, 1e3][k % 5];
                        let t = k as f64 * 2.399_963;
                        let env = |n: &str| names.iter().position(|m| m == n).map(|i| p[i] + r * (t * (1.0 + 0.61 * i as f64) + i as f64 * std::f64::consts::FRAC_PI_2).cos());
                        numeric::eval_with(&f, &env).is_some_and(|w| w < v - 1e-9 * (1.0 + v.abs()))
                    });
                    if lower {
                        return Err("El menor de los puntos críticos no es un mínimo global: da un punto inicial, minimizar(f, [x, y], [x0, y0]).".into());
                    }
                    let pt: Vec<Expr> = names.iter().map(|n| Expr::eq(Expr::sym(n), at(s, &Expr::sym(n)))).collect();
                    return Ok(Expr::List(vec![simplify(&at(s, &f)), Expr::List(pt)]));
                }
                if n < 3 {
                    return Err("Uso: minimizar(f, [x, y], [x0, y0][, tol]) o minimizar(f, x, x0).".into());
                }
                let (vars, x0_exprs, scalar_mode) = match (arg(1), arg(2)) {
                    (Expr::List(vs), Expr::List(xs)) => {
                        let names: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                        (names, xs, false)
                    }
                    (Expr::Sym(v), x0) => (vec![v], vec![x0], true),
                    _ => return Err("Uso: minimizar(f, [x, y], [x0, y0]) o minimizar(f, x, x0).".into()),
                };
                let x0: Vec<f64> = x0_exprs
                    .iter()
                    .map(|e| numeric::approx(e).ok_or("El punto inicial tiene que ser numérico.".to_string()))
                    .collect::<Result<_, _>>()?;
                let tol = a.get(3).and_then(numeric::approx).filter(|&t| t > 0.0).unwrap_or(1e-12);
                let (pt, val, iters) = crate::optimize::nelder_mead(&f, &vars, &x0, tol)?;
                self.note = Some(format!("Nelder-Mead convergió en {iters} iteraciones."));
                let pt_expr = if scalar_mode {
                    Expr::float(pt[0])
                } else {
                    Expr::List(pt.into_iter().map(Expr::float).collect())
                };
                Ok(Expr::List(vec![Expr::float(val), pt_expr]))
            }
            "kron" => {
                if n < 2 {
                    return Err("Uso: kron(A, B).".into());
                }
                Ok(Expr::Matrix(matrix::kron(&as_matrix(&arg(0))?, &as_matrix(&arg(1))?)))
            }
            "least_squares" => {
                if n < 2 {
                    return Err("Uso: minimos_cuadrados(A, b).".into());
                }
                let amat = as_matrix(&arg(0))?;
                let Expr::List(b) = arg(1) else {
                    return Err("El vector b tiene que ser una lista, p. ej. [1, 2, 3].".into());
                };
                Ok(Expr::List(matrix::least_squares(&amat, &b)?))
            }
            "minpoly" => {
                let amat = as_matrix(&arg(0))?;
                let x = match a.get(1) {
                    Some(Expr::Sym(s)) => s.clone(),
                    _ => "x".into(),
                };
                matrix::minpoly(&amat, &x)
            }
            "mat_pow_sym" => {
                if n < 2 {
                    return Err("Uso: potencia_simbolica(A, n).".into());
                }
                Ok(Expr::Matrix(matrix::mat_pow_sym(&as_matrix(&arg(0))?, &arg(1))?))
            }
            "binomial_pmf" => {
                if n < 3 {
                    return Err("Uso: binomial_pmf(k, n, p).".into());
                }
                // Si k, n son enteros y p es racional exacto con n ≤ 100, devuelve fracción exacta
                if let (Some(k), Some(nn), Some(Num::Rat(_))) = (arg(0).as_i64(), arg(1).as_i64(), arg(2).as_num()) {
                    if k >= 0 && nn >= 0 && k <= nn && nn <= 100 {
                        let p = arg(2);
                        let comb = func("binomial", vec![Expr::int(nn), Expr::int(k)]);
                        return Ok(simplify(&mul(vec![
                            comb,
                            pow(p.clone(), Expr::int(k)),
                            pow(sub(Expr::int(1), p), Expr::int(nn - k)),
                        ])));
                    }
                }
                let kv = numeric::approx(&arg(0)).ok_or("binomial_pmf necesita argumentos numéricos.")?;
                let nv = numeric::approx(&arg(1)).ok_or("binomial_pmf necesita argumentos numéricos.")?;
                let pv = numeric::approx(&arg(2)).ok_or("binomial_pmf necesita argumentos numéricos.")?;
                Ok(Expr::float(numeric::binomial_pmf(kv, nv, pv)))
            }
            "binomial_cdf" => {
                if n < 3 {
                    return Err("Uso: binomial_cdf(k, n, p).".into());
                }
                let kv = numeric::approx(&arg(0)).ok_or("binomial_cdf necesita argumentos numéricos.")?;
                let nv = numeric::approx(&arg(1)).ok_or("binomial_cdf necesita argumentos numéricos.")?;
                let pv = numeric::approx(&arg(2)).ok_or("binomial_cdf necesita argumentos numéricos.")?;
                Ok(Expr::float(numeric::binomial_cdf(kv, nv, pv)))
            }
            "poisson_pmf" | "poisson_cdf" => {
                if n < 2 {
                    return Err(format!("Uso: {name}(k, lambda)."));
                }
                let kv = numeric::approx(&arg(0)).ok_or("Los argumentos tienen que ser numéricos.")?;
                let lv = numeric::approx(&arg(1)).ok_or("Los argumentos tienen que ser numéricos.")?;
                let v = if name == "poisson_pmf" { numeric::poisson_pmf(kv, lv) } else { numeric::poisson_cdf(kv, lv) };
                Ok(Expr::float(v))
            }
            "chi2_cdf" | "student_t_cdf" => {
                if n < 2 {
                    return Err(format!("Uso: {name}(x, df)."));
                }
                let xv = numeric::approx(&arg(0)).ok_or("Los argumentos tienen que ser numéricos.")?;
                let df = numeric::approx(&arg(1)).ok_or("Los grados de libertad tienen que ser numéricos.")?;
                let v = if name == "chi2_cdf" { numeric::chi2_cdf(xv, df) } else { numeric::student_t_cdf(xv, df) };
                Ok(Expr::float(v))
            }
            "totient" => {
                let k = arg(0).as_num().and_then(|n| n.as_integer()).filter(|n| n > &num_bigint::BigInt::from(0)).ok_or("totient necesita un entero positivo.")?;
                Ok(Expr::Num(Num::big(crate::num::totient(&k))))
            }
            "egcd" => {
                if n < 2 {
                    return Err("Uso: egcd(a, b).".into());
                }
                let a0 = arg(0).as_num().and_then(|n| n.as_integer()).ok_or("egcd necesita enteros.")?;
                let b0 = arg(1).as_num().and_then(|n| n.as_integer()).ok_or("egcd necesita enteros.")?;
                let (g, x, y) = crate::num::egcd(&a0, &b0);
                Ok(Expr::List(vec![Expr::Num(Num::big(g)), Expr::Num(Num::big(x)), Expr::Num(Num::big(y))]))
            }
            "invmod" => {
                if n < 2 {
                    return Err("Uso: invmod(a, m).".into());
                }
                let a0 = arg(0).as_num().and_then(|n| n.as_integer()).ok_or("invmod necesita enteros.")?;
                let m0 = arg(1).as_num().and_then(|n| n.as_integer()).ok_or("invmod necesita enteros.")?;
                crate::num::invmod(&a0, &m0)
                    .map(|v| Expr::Num(Num::big(v)))
                    .ok_or_else(|| "No existe inverso modular (mcd(a, m) ≠ 1).".into())
            }
            "power_mod" => {
                if n < 3 {
                    return Err("Uso: power_mod(base, exp, mod).".into());
                }
                let b0 = arg(0).as_num().and_then(|n| n.as_integer()).ok_or("power_mod necesita enteros.")?;
                let e0 = arg(1).as_num().and_then(|n| n.as_integer()).ok_or("power_mod necesita enteros.")?;
                let m0 = arg(2).as_num().and_then(|n| n.as_integer()).ok_or("power_mod necesita enteros.")?;
                crate::num::power_mod(&b0, &e0, &m0)
                    .map(|v| Expr::Num(Num::big(v)))
                    .ok_or_else(|| "No se puede calcular power_mod con esos valores.".into())
            }
            "crt" => {
                if n < 2 {
                    return Err("Uso: crt([r1, r2, ...], [m1, m2, ...]).".into());
                }
                let (Expr::List(rs), Expr::List(ms)) = (arg(0), arg(1)) else {
                    return Err("Uso: crt([r1, r2, ...], [m1, m2, ...]).".into());
                };
                let rems: Vec<num_bigint::BigInt> = rs.iter().map(|e| e.as_num().and_then(|n| n.as_integer()).ok_or("Los restos tienen que ser enteros.".to_string())).collect::<Result<_, _>>()?;
                let mods: Vec<num_bigint::BigInt> = ms.iter().map(|e| e.as_num().and_then(|n| n.as_integer()).ok_or("Los módulos tienen que ser enteros positivos.".to_string())).collect::<Result<_, _>>()?;
                let (x, m) = crate::num::crt(&rems, &mods).ok_or("El sistema de congruencias no tiene solución.")?;
                self.note = Some(format!("Solución única módulo {m}."));
                Ok(Expr::List(vec![Expr::Num(Num::big(x)), Expr::Num(Num::big(m))]))
            }
            "fib" => {
                let k = arg(0).as_i64().filter(|&k| (0..=50_000).contains(&k)).ok_or("fib(n) necesita un entero entre 0 y 50 000.")? as u64;
                Ok(Expr::Num(Num::big(crate::num::fibonacci(k))))
            }
            "cf" => {
                let x = arg(0);
                let max_t = a.get(1).and_then(|e| e.as_i64()).unwrap_or(12).clamp(1, 100) as usize;
                if let Some(Num::Rat(r)) = x.as_num() {
                    let terms = crate::num::continued_fraction_rat(r, max_t);
                    return Ok(Expr::List(terms.into_iter().map(|t| Expr::Num(Num::big(t))).collect()));
                }
                let v = numeric::approx(&x).ok_or("cf necesita un número.")?;
                let terms = crate::num::continued_fraction_f64(v, max_t);
                Ok(Expr::List(terms.into_iter().map(Expr::int).collect()))
            }
            "cf_value" => {
                let Expr::List(ts) = arg(0) else {
                    return Err("Uso: cf_value([a0, a1, ...]).".into());
                };
                let ints: Vec<num_bigint::BigInt> = ts.iter().map(|e| e.as_num().and_then(|n| n.as_integer()).ok_or("Los términos tienen que ser enteros.".to_string())).collect::<Result<_, _>>()?;
                let r = crate::num::cf_value(&ints).ok_or("Fracción continua no válida.")?;
                Ok(Expr::Num(Num::Rat(r)))
            }
            "fft" | "ifft" => {
                let Expr::List(xs) = arg(0) else {
                    return Err(format!("Uso: {name}([x0, x1, ...])."));
                };
                if xs.is_empty() || xs.len() > 8192 {
                    return Err(format!("{name}: la lista debe tener entre 1 y 8192 elementos."));
                }
                let mut re = Vec::with_capacity(xs.len());
                let mut im = Vec::with_capacity(xs.len());
                for x in &xs {
                    let (r, i) = re_im(x);
                    re.push(numeric::approx(&r).ok_or("fft necesita valores numéricos.")?);
                    im.push(numeric::approx(&i).ok_or("fft necesita valores numéricos.")?);
                }
                let (ore, oim) = numeric::fft(&re, &im, name == "ifft");
                let clean = |v: f64| if v.abs() < 1e-12 { 0.0 } else { v };
                Ok(Expr::List(
                    ore.into_iter()
                        .zip(oim)
                        .map(|(r, i)| {
                            let (r, i) = (clean(r), clean(i));
                            if i == 0.0 {
                                if (r - r.round()).abs() < 1e-11 { Expr::int(r.round() as i64) } else { Expr::float(r) }
                            } else {
                                let re_e = if r == 0.0 { Expr::int(0) } else if (r - r.round()).abs() < 1e-11 { Expr::int(r.round() as i64) } else { Expr::float(r) };
                                let im_e = if (i - i.round()).abs() < 1e-11 { Expr::int(i.round() as i64) } else { Expr::float(i) };
                                add(vec![re_e, mul(vec![im_e, Expr::sym("i")])])
                            }
                        })
                        .collect(),
                ))
            }
            "convolve" => {
                let (Expr::List(u), Expr::List(v)) = (arg(0), arg(1)) else {
                    return Err("Uso: convolve([a0, a1, ...], [b0, b1, ...]).".into());
                };
                if u.is_empty() || v.is_empty() {
                    return Ok(Expr::List(vec![]));
                }
                let mut out = vec![Expr::int(0); u.len() + v.len() - 1];
                for (i, a_i) in u.iter().enumerate() {
                    for (j, b_j) in v.iter().enumerate() {
                        out[i + j] = add(vec![out[i + j].clone(), mul(vec![a_i.clone(), b_j.clone()])]);
                    }
                }
                Ok(Expr::List(out.into_iter().map(|e| ratsimp_if_smaller(&e)).collect()))
            }
            "cov" | "corr" => {
                let (Expr::List(xs), Expr::List(ys)) = (arg(0), arg(1)) else {
                    return Err(format!("Uso: {name}([x1, ...], [y1, ...])."));
                };
                if xs.len() != ys.len() || xs.is_empty() {
                    return Err(format!("{name}: ambas listas deben tener la misma longitud y no estar vacías."));
                }
                let k = Expr::int(xs.len() as i64);
                let mx = div(add(xs.clone()), k.clone());
                let my = div(add(ys.clone()), k.clone());
                let cov_v = div(
                    add(xs.iter().zip(&ys).map(|(x, y)| mul(vec![sub(x.clone(), mx.clone()), sub(y.clone(), my.clone())])).collect()),
                    k.clone(),
                );
                if name == "cov" {
                    return Ok(ratsimp_if_smaller(&cov_v));
                }
                let vx = div(add(xs.into_iter().map(|x| pow(sub(x, mx.clone()), Expr::int(2))).collect()), k.clone());
                let vy = div(add(ys.into_iter().map(|y| pow(sub(y, my.clone()), Expr::int(2))).collect()), k);
                Ok(ratsimp_if_smaller(&div(cov_v, simplify::sqrt(mul(vec![vx, vy])))))
            }
            "dot" => {
                let (x, y) = (arg(0), arg(1));
                match (&x, &y) {
                    (Expr::List(p), Expr::List(q)) if p.len() == q.len() => Ok(expand(&add(p.iter().zip(q).map(|(u, v)| mul(vec![u.clone(), v.clone()])).collect()))),
                    _ => mul_pair(x, y, true),
                }
            }
            "gcd" | "lcm" if a.iter().any(|x| !x.is_num()) => {
                if name == "gcd" {
                    poly::poly_gcd(&arg(0), &arg(1)).ok_or_else(|| "Solo sé el mcd de polinomios en una variable.".into())
                } else {
                    let g = poly::poly_gcd(&arg(0), &arg(1)).ok_or("Solo sé el mcm de polinomios en una variable.")?;
                    Ok(factor(&ratsimp(&div(mul(vec![arg(0), arg(1)]), g))))
                }
            }
            "divide" | "quotient" | "remainder" => {
                let (p, q) = (arg(0), arg(1));
                let x = match a.get(2) {
                    Some(Expr::Sym(s)) => s.clone(),
                    _ => main_var(&add(vec![p.clone(), q.clone()])).unwrap_or_else(|| "x".into()),
                };
                let (qq, rr) = poly::poly_divide(&p, &q, &x).ok_or("Solo sé dividir polinomios en una variable (y no entre 0).")?;
                Ok(match name {
                    "quotient" => qq,
                    "remainder" => rr,
                    _ => Expr::List(vec![qq, rr]),
                })
            }
            "primep" => {
                let k = arg(0).as_num().and_then(|k| k.as_integer()).ok_or("primep necesita un número entero.")?;
                Ok(Expr::Bool(crate::num::is_probable_prime(&k)))
            }
            "next_prime" => {
                let mut k = arg(0).as_num().and_then(|k| k.as_integer()).ok_or("next_prime necesita un número entero.")? + 1;
                while !crate::num::is_probable_prime(&k) {
                    k += 1;
                }
                Ok(Expr::Num(Num::big(k)))
            }
            "divisors" => {
                let k = arg(0).as_num().and_then(|k| k.as_integer()).ok_or("divisors necesita un número entero.")?;
                let f = crate::num::factor_integer(&k);
                let mut ds = vec![num_bigint::BigInt::from(1)];
                for (p, e) in f {
                    let mut next = Vec::new();
                    for d in &ds {
                        let mut m = d.clone();
                        for _ in 0..=e {
                            next.push(m.clone());
                            m *= &p;
                        }
                    }
                    ds = next;
                    if ds.len() > 100_000 {
                        return Err("Tiene demasiados divisores para listarlos.".into());
                    }
                }
                ds.sort();
                Ok(Expr::List(ds.into_iter().map(|d| Expr::Num(Num::big(d))).collect()))
            }
            "ifactors" => {
                let k = arg(0).as_num().and_then(|k| k.as_integer()).ok_or("ifactors necesita un número entero.")?;
                Ok(Expr::List(crate::num::factor_integer(&k).into_iter().map(|(p, e)| Expr::List(vec![Expr::Num(Num::big(p)), Expr::int(e as i64)])).collect()))
            }
            "is" => Ok(match self.truth_with_assumptions(&arg(0)) {
                Some(b) => Expr::Bool(b),
                None => Expr::sym("unknown"),
            }),
            "and" | "or" => match (self.truth_with_assumptions(&arg(0)), self.truth_with_assumptions(&arg(1))) {
                (Some(p), Some(q)) => Ok(Expr::Bool(if name == "and" { p && q } else { p || q })),
                _ => Ok(Expr::fun(name, a)),
            },
            "not" => match self.truth_with_assumptions(&arg(0)) {
                Some(p) => Ok(Expr::Bool(!p)),
                None => Ok(Expr::fun("not", a)),
            },
            "equal" => Ok(Expr::Rel(Rel::Eq, Box::new(arg(0)), Box::new(arg(1)))),
            "notequal" => Ok(Expr::Rel(Rel::Ne, Box::new(arg(0)), Box::new(arg(1)))),
            "rectform" => Ok(rectform(&arg(0))),
            "realpart" | "imagpart" => {
                let (re, im) = re_im(&arg(0));
                Ok(if name == "realpart" { re } else { im })
            }
            "conjugate" => Ok(simplify(&arg(0).replace(&Expr::sym("i"), &neg(Expr::sym("i"))))),
            // |z| con la i es el módulo (abs(3 + 4i) = 5); sin ella, lo simplifica `func`.
            "cabs" | "abs" if name == "cabs" || (a.len() == 1 && !a[0].free_of_sym("i")) => {
                Ok(modulus(&arg(0)))
            }
            "carg" => {
                let (re, im) = re_im(&arg(0));
                Ok(func("atan2", vec![im, re]))
            }
            "points" => points(&a),
            "random" => {
                let r = next_random();
                match arg(0).as_num() {
                    Some(k) if k.is_integer() && k.is_positive() => Ok(Expr::int((r * k.to_f64()).floor() as i64)),
                    Some(k) => Ok(Expr::float(r * k.to_f64())),
                    None => Err("random(n): n tiene que ser un número.".into()),
                }
            }
            "string" => Ok(Expr::Str(text::linear(&arg(0)))),
            "tex" => Ok(Expr::Str(text::latex(&arg(0)))),
            "values" => Ok(Expr::List(self.vars.iter().map(|(n, _)| Expr::sym(n)).collect())),
            "functions" => Ok(Expr::List(self.funcs.iter().map(|(n, p, _)| Expr::fun(n, p.iter().map(|s| Expr::sym(s)).collect())).collect())),
            "set" => {
                let mut v = a;
                v.sort_by(crate::expr::order);
                v.dedup();
                Ok(Expr::List(v))
            }
            _ => {
                if is_math_function(name) {
                    // sin() o sin(1, 2): antes se quedaban tal cual, sin decir nada.
                    let wanted = match name {
                        "atan2" | "binomial" | "mod" | "bessel_j" | "bessel_i" | "bessel_y" | "bessel_k" | "polygamma" | "polylog" | "beta" | "jacobi_sn" | "jacobi_cn" | "jacobi_dn" | "elliptic_f" | "elliptic_ei" => Some(2),
                        "max" | "min" | "gcd" | "lcm" | "log" | "round" => None,
                        _ => Some(1),
                    };
                    if a.is_empty() || wanted.is_some_and(|n| n != a.len()) {
                        return Err(match wanted {
                            Some(2) => format!("«{name}» lleva dos argumentos: {name}(a, b)."),
                            Some(_) => format!("«{name}» lleva un argumento: {name}(x)."),
                            None => format!("A «{name}» le falta el argumento."),
                        });
                    }
                    return Ok(func(name, a));
                }
                // x(x+1) o a(b+c) con a con valor: multiplicación.
                let single_letter = name.chars().count() == 1 && name.chars().all(|c| c.is_alphabetic()) && !matches!(name, "f" | "g" | "h" | "F" | "G" | "H");
                if a.len() == 1 && (self.var(name).is_some() || single_letter) {
                    let v = self.lookup(name)?;
                    return mul_values(vec![v, a[0].clone()]);
                }
                if let Some(s) = crate::help::suggest(name) {
                    return Err(format!("No conozco la función «{name}». ¿Querías decir «{s}»?"));
                }
                Ok(func(name, a))
            }
        }
    }

    fn multivar_cmd(&mut self, name: &str, args: &[Expr]) -> R {
        match name {
            "integrate2" => {
                if args.len() != 7 {
                    return Err("Uso: integrate2(f, x, x0, x1, y, y0, y1).".into());
                }
                let x = sym_name(&args[1], "La primera variable")?;
                let y = sym_name(&args[4], "La segunda variable")?;
                let x0 = self.ev(&args[2])?;
                let x1 = self.ev(&args[3])?;
                let y0 = self.with_unbound(&x, |s| s.ev(&args[5]))?;
                let y1 = self.with_unbound(&x, |s| s.ev(&args[6]))?;
                let f = self.with_unbound(&x, |s| s.with_unbound(&y, |s| s.ev(&args[0])))?;
                crate::analysis::integrate_multiple(&f, &[(x, x0, x1), (y, y0, y1)])
            }
            "integrate3" => {
                if args.len() != 10 {
                    return Err("Uso: integrate3(f, x, x0, x1, y, y0, y1, z, z0, z1).".into());
                }
                let x = sym_name(&args[1], "La primera variable")?;
                let y = sym_name(&args[4], "La segunda variable")?;
                let z = sym_name(&args[7], "La tercera variable")?;
                let x0 = self.ev(&args[2])?;
                let x1 = self.ev(&args[3])?;
                let y0 = self.with_unbound(&x, |s| s.ev(&args[5]))?;
                let y1 = self.with_unbound(&x, |s| s.ev(&args[6]))?;
                let z0 = self.with_unbound(&x, |s| s.with_unbound(&y, |s| s.ev(&args[8])))?;
                let z1 = self.with_unbound(&x, |s| s.with_unbound(&y, |s| s.ev(&args[9])))?;
                let f = self.with_unbound(&x, |s| s.with_unbound(&y, |s| s.with_unbound(&z, |s| s.ev(&args[0]))))?;
                crate::analysis::integrate_multiple(&f, &[(x, x0, x1), (y, y0, y1), (z, z0, z1)])
            }
            "lagrange_opt" => {
                if args.len() != 3 {
                    return Err("Uso: multiplicadores_lagrange(f, restricción, [x, y]).".into());
                }
                let Expr::List(vs) = &args[2] else {
                    return Err("El tercer argumento tiene que ser la lista de variables, p. ej. [x, y].".into());
                };
                let vars: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                let saved: Vec<(String, Option<Expr>)> = vars.iter().map(|n| (n.clone(), self.var(n).cloned())).collect();
                for n in &vars {
                    self.vars.retain(|(m, _)| m != n);
                }
                let rf = self.ev(&args[0]);
                let rg = self.ev(&args[1]);
                for (n, old) in saved.into_iter().rev() {
                    if let Some(v) = old {
                        self.set_var(&n, v);
                    }
                }
                let pts = crate::analysis::lagrange_multipliers(&rf?, &rg?, &vars)?;
                if pts.is_empty() {
                    self.note = Some("No se han encontrado extremos condicionados reales.".into());
                }
                Ok(Expr::List(
                    pts.into_iter()
                        .map(|(coords, val, kind)| Expr::List(vec![Expr::Str(kind), Expr::List(coords), val]))
                        .collect(),
                ))
            }
            "line_integral" => {
                if args.len() != 6 {
                    return Err("Uso: integral_linea(f_o_F, [x, y], [x(t), y(t)], t, a, b).".into());
                }
                let Expr::List(vs) = &args[1] else {
                    return Err("El segundo argumento tiene que ser la lista de variables, p. ej. [x, y].".into());
                };
                let vars: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                let t = sym_name(&args[3], "El parámetro")?;
                let a = self.ev(&args[4])?;
                let b = self.ev(&args[5])?;
                let curve_expr = self.with_unbound(&t, |s| s.ev(&args[2]))?;
                let Expr::List(curve) = curve_expr else {
                    return Err("La curva tiene que ser una lista de componentes, p. ej. [cos(t), sin(t)].".into());
                };
                let saved: Vec<(String, Option<Expr>)> = vars.iter().map(|n| (n.clone(), self.var(n).cloned())).collect();
                for n in &vars {
                    self.vars.retain(|(m, _)| m != n);
                }
                let rf = self.ev(&args[0]);
                for (n, old) in saved.into_iter().rev() {
                    if let Some(v) = old {
                        self.set_var(&n, v);
                    }
                }
                crate::analysis::line_integral(&rf?, &vars, &curve, &t, &a, &b)
            }
            "resultant" => {
                if args.len() < 2 {
                    return Err("Uso: resultante(p, q, x).".into());
                }
                let x = match args.get(2) {
                    Some(v) => sym_name(v, "La variable")?,
                    None => {
                        let p0 = self.ev(&args[0])?;
                        main_var(&p0).ok_or("Indica la variable: resultante(p, q, x).")?
                    }
                };
                let p = self.with_unbound(&x, |s| s.ev(&args[0]))?;
                let q = self.with_unbound(&x, |s| s.ev(&args[1]))?;
                matrix::resultant(&p, &q, &x)
            }
            "surface_integral" => {
                if args.len() != 9 {
                    return Err("Uso: integral_superficie(f_o_F, [x, y, z], [rx, ry, rz], u, u0, u1, v, v0, v1).".into());
                }
                let Expr::List(vs) = &args[1] else {
                    return Err("El segundo argumento tiene que ser [x, y, z].".into());
                };
                let vars: Vec<String> = vs.iter().map(|v| sym_name(v, "Cada variable")).collect::<Result<_, _>>()?;
                let u = sym_name(&args[3], "El primer parámetro")?;
                let v = sym_name(&args[6], "El segundo parámetro")?;
                let u0 = self.ev(&args[4])?;
                let u1 = self.ev(&args[5])?;
                let v0 = self.with_unbound(&u, |s| s.ev(&args[7]))?;
                let v1 = self.with_unbound(&u, |s| s.ev(&args[8]))?;
                let surf_expr = self.with_unbound(&u, |s| s.with_unbound(&v, |s| s.ev(&args[2])))?;
                let Expr::List(surf) = surf_expr else {
                    return Err("La superficie tiene que ser una lista de 3 componentes [x(u,v), y(u,v), z(u,v)].".into());
                };
                let saved: Vec<(String, Option<Expr>)> = vars.iter().map(|n| (n.clone(), self.var(n).cloned())).collect();
                for n in &vars {
                    self.vars.retain(|(m, _)| m != n);
                }
                let rf = self.ev(&args[0]);
                for (n, old) in saved.into_iter().rev() {
                    if let Some(val) = old {
                        self.set_var(&n, val);
                    }
                }
                crate::analysis::surface_integral(&rf?, &vars, &surf, &u, &u0, &u1, &v, &v0, &v1)
            }
            "rsolve" => {
                if args.len() < 2 {
                    return Err("Uso: rsolve(a(n+2) = a(n+1) + a(n), a(n)[, [a(0)=0, a(1)=1]]) o rsolve([1, -1, -1], n[, [0, 1]]).".into());
                }
                // Forma 1: rsolve([c_k, ..., c_0], n[, [a0, a1, ...]])
                if matches!(args[0], Expr::List(_)) {
                    let Expr::List(mut cs) = self.ev(&args[0])? else {
                        return Err("La lista de coeficientes tiene que ser una lista.".into());
                    };
                    cs.reverse(); // usuario escribe de mayor a menor orden: [c_k, ..., c_0]
                    let n_var = sym_name(&args[1], "El índice")?;
                    let inits: Vec<(i64, Expr)> = match args.get(2) {
                        Some(c_arg) => match self.ev(c_arg)? {
                            Expr::List(vs) => vs.into_iter().enumerate().map(|(i, v)| (i as i64, v)).collect(),
                            _ => return Err("Las condiciones iniciales tienen que ser una lista, p. ej. [0, 1].".into()),
                        },
                        None => vec![],
                    };
                    return crate::rsolve::solve_recurrence_coeffs(&cs, &Expr::int(0), &n_var, &inits);
                }
                // Forma 2: rsolve(ecuación, a(n)[, [a(0)=0, a(1)=1]]) — usa el AST sin evaluar `a(...)` como multiplicación
                let conds: Vec<Expr> = match args.get(2) {
                    Some(Expr::List(vs)) => vs.clone(),
                    Some(one) => vec![one.clone()],
                    None => vec![],
                };
                crate::rsolve::solve_recurrence_eq(&args[0], &args[1], &conds)
            }
            _ => unreachable!(),
        }
    }

    fn sum_product(&mut self, name: &str, args: &[Expr]) -> R {
        let user_k = sym_name(&args[1], "El índice")?;
        let lo = self.ev(&args[2])?;
        let hi = self.ev(&args[3])?;
        let (raw, k) = index_placeholder(&self.inline_index(&args[0], &user_k), &user_k);
        let short = match (lo.as_i64(), hi.as_i64()) {
            (Some(a), Some(b)) if b - a <= 100_000 => Some((a, b)),
            _ => None,
        };
        // Con el índice en letra se busca una fórmula cerrada, si la letra no engaña (un
        // «if k = 1» ya habría contestado que no). Si engaña, término a término.
        let sound = !self.used_inside_functions(&raw, &user_k) && self.letter_sound(&raw, std::slice::from_ref(&k), short.map_or(i64::MAX, |(a, b)| b - a + 1), &mut Vec::new());
        let once = if sound || short.is_none() { self.with_unbound(&k, |s| s.ev(&raw)) } else { Err(String::new()) };
        if once.as_ref().err().is_some_and(|e| is_control(e)) {
            return once;
        }
        // Con el índice en letra no siempre sale: sum(L[k], k, 1, 3) da error, y una función
        // recursiva se queda a medias (el «if» no se decide y quedan llamadas sin hacer). Con
        // límites enteros se calcula entonces término a término.
        let unfinished = !sound || once.as_ref().map_or(true, |b| self.calls_user_function(b));
        if unfinished {
            if let Some((a, b)) = short {
                let terms = self.per_index(&raw, &k, &(a..=b).map(Expr::int).collect::<Vec<_>>())?;
                return Ok(if name == "sum" { add(terms) } else { mul(terms) });
            }
        }
        // Si no: el error, o la suma sin hacer escrita con la función (no a medio desarrollar).
        let body = match once {
            Ok(_) if unfinished => raw.clone(),
            Ok(b) => b,
            Err(e) => return Err(e),
        };
        if !sound {
            // Sin límites de verdad no se puede ir término a término: mejor sin hacer que mal.
            let what = if name == "sum" { "esta suma" } else { "este producto" };
            self.note = Some(format!("No he encontrado una forma cerrada para {what}."));
            // (el cuerpo tal como se escribió: el calculado con la letra es justo el que engaña)
            let body = raw.replace(&Expr::sym(&k), &Expr::sym(&user_k));
            return Ok(Expr::fun(name, vec![body, Expr::sym(&user_k), lo, hi]));
        }
        if name == "sum" {
            return Ok(match calculus::sum(&body, &k, &lo, &hi) {
                Some(v) => v,
                None => {
                    let body = body.replace(&Expr::sym(&k), &Expr::sym(&user_k));
                    let noun = Expr::fun("sum", vec![body, Expr::sym(&user_k), lo, hi]);
                    self.note = Some("No he encontrado una forma cerrada para esta suma.".into());
                    noun
                }
            });
        }
        let (Some(a), Some(b)) = (lo.as_i64(), hi.as_i64()) else {
            if let Some(v) = crate::sumas::product(&body, &k, &lo, &hi) {
                return Ok(v);
            }
            let body = body.replace(&Expr::sym(&k), &Expr::sym(&user_k));
            return Ok(Expr::fun("product", vec![body, Expr::sym(&user_k), lo, hi]));
        };
        if b - a > 10_000 {
            return Err("El producto tiene demasiados factores.".into());
        }
        let ke = Expr::sym(&k);
        Ok(mul((a..=b).map(|i| simplify::subst(&body, &ke, &Expr::int(i))).collect()))
    }

    /// Cambia cada ''(…) de `e` por su valor (lo demás se queda sin evaluar).
    fn eval_now(&mut self, e: &Expr) -> R {
        let all = |s: &mut Self, v: &[Expr]| v.iter().map(|x| s.eval_now(x)).collect::<Result<Vec<_>, _>>();
        Ok(match e {
            Expr::Fun(n, a) if n == "§evnow" && a.len() == 1 => self.ev(&a[0])?,
            Expr::Fun(n, a) => Expr::Fun(n.clone(), all(self, a)?),
            Expr::Add(v) => Expr::Add(all(self, v)?),
            Expr::Mul(v) => Expr::Mul(all(self, v)?),
            Expr::List(v) => Expr::List(all(self, v)?),
            Expr::Pow(b, x) => Expr::Pow(Box::new(self.eval_now(b)?), Box::new(self.eval_now(x)?)),
            Expr::Rel(r, a, b) => Expr::Rel(*r, Box::new(self.eval_now(a)?), Box::new(self.eval_now(b)?)),
            other => other.clone(),
        })
    }

    /// El cuerpo de una suma o tabla para cada valor del índice, uno a uno, como hace Maxima.
    /// (Hasta la 0.4.0 se calculaba una vez con el índice en letra y se sustituía después:
    /// más corto, pero `if mod(k, 2) = 0`, `length(k)`, `rhs(k)`, `gcd(k, 6)`… ya habían
    /// contestado para la letra, y salían valores falsos sin avisar.)
    fn per_index(&mut self, raw: &Expr, k: &str, values: &[Expr]) -> Result<Vec<Expr>, String> {
        let user_k = k.trim_start_matches('§').to_string();
        let mut names = vec![k.to_string()];
        if self.used_inside_functions(raw, &user_k) {
            names.push(user_k);
        }
        let binds = names.iter().map(|n| (n.clone(), Expr::sym(n))).collect();
        let ke = Expr::sym(k);
        self.with_bindings(binds, |s| {
            let mut out = Vec::with_capacity(values.len());
            for v in values {
                for n in &names {
                    s.set_var(n, v.clone());
                }
                // diff(f, v) con v en [x, y]: la letra va en el sitio de la variable, que no se evalúa.
                let r = if matches!(v, Expr::Sym(_)) { s.ev(&raw.replace(&ke, v))? } else { s.ev(raw)? };
                // Lo que no se evalúa ('f(k), el cuerpo de una lambda) también lleva el índice.
                out.push(if r.free_of_sym(k) { r } else { simplify::subst(&r, &ke, v) });
            }
            Ok(out)
        })
    }

    /// ¿Alguna función de las que se llaman en `raw` usa `k` sin que sea suya? f(n) := 1/k^n
    /// dentro de sum(f(2), k, 1, 3) ve el valor del índice (enlace dinámico).
    fn used_inside_functions(&self, raw: &Expr, k: &str) -> bool {
        if is_constant_name(k) || !self.funcs.iter().any(|(_, p, b)| !p.iter().any(|x| x == k) && uses_outer(b, k)) {
            return false;
        }
        let mut seen: Vec<&str> = Vec::new();
        let mut todo = vec![raw];
        while let Some(e) = todo.pop() {
            // (los nombres sueltos también: map(f, lista))
            if let Expr::Fun(n, _) | Expr::Sym(n) = e {
                if let Some((m, p, b)) = self.funcs.iter().find(|(m, _, _)| m == n) {
                    if !seen.contains(&m.as_str()) {
                        if !p.iter().any(|x| x == k) && uses_outer(b, k) {
                            return true;
                        }
                        seen.push(m);
                        todo.push(b);
                    }
                }
            }
            todo.extend(e.operands());
        }
        false
    }

    /// p: k^2$ makelist(p, k, 1, 3): el índice también está dentro de lo que vale `p`.
    fn inline_index(&self, body: &Expr, k: &str) -> Expr {
        if is_constant_name(k) || contains_fun(body, &["assign", "assign_index", "quote"]) {
            return body.clone();
        }
        body.symbols().into_iter().filter(|s| s != k).fold(body.clone(), |out, s| match self.var(&s) {
            Some(v) if !v.free_of_sym(k) => out.replace(&Expr::sym(&s), &unfactor(v)),
            _ => out,
        })
    }

    /// ¿Vale calcular `e` con las letras `ks` sin valor y poner el número después? Sí con las
    /// cuentas y las funciones que se quedan en letra; no con lo que contesta ya para la letra
    /// (una igualdad en un «if», `gcd`, `coeff`, `length`…). Con pocos `terms`, además, nada de
    /// derivadas ni integrales: ∫ x·cos(kx) dx en letra no sirve para k = 0. Y si no son
    /// infinitos (`i64::MAX`), tampoco `float` ni las partes de un complejo, que con el número
    /// salen más sencillas.
    fn letter_sound(&self, e: &Expr, ks: &[String], terms: i64, seen: &mut Vec<String>) -> bool {
        let touched = |x: &Expr| ks.iter().any(|k| !x.free_of_sym(k));
        match e {
            Expr::Num(_) | Expr::Sym(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Plot(_) => true,
            Expr::Add(v) | Expr::Mul(v) | Expr::List(v) => v.iter().all(|x| self.letter_sound(x, ks, terms, seen)),
            Expr::Matrix(m) => m.iter().flatten().all(|x| self.letter_sound(x, ks, terms, seen)),
            Expr::Pow(a, b) => self.letter_sound(a, ks, terms, seen) && self.letter_sound(b, ks, terms, seen),
            Expr::Rel(_, a, b) => self.letter_sound(a, ks, terms, seen) && self.letter_sound(b, ks, terms, seen),
            Expr::Fun(name, args) => {
                if let Some((params, body)) = self.function(name) {
                    if !args.iter().all(|x| self.letter_sound(x, ks, terms, seen)) {
                        return false;
                    }
                    if seen.contains(name) {
                        return !args.iter().any(touched);
                    }
                    let inner: Vec<String> = params.iter().zip(args).filter(|(_, x)| touched(x)).map(|(p, _)| p.clone()).collect();
                    seen.push(name.clone());
                    let ok = self.letter_sound(&body, &inner, terms, seen);
                    seen.pop();
                    return ok;
                }
                let n = command_alias(canonical_name(name));
                if n == "random" {
                    return false;
                }
                if n == "block" || n == "progn" {
                    // Las variables de dentro que reciben algo con el índice cuentan como índice.
                    let mut ks = ks.to_vec();
                    let steps = args.iter().flat_map(|a| match a {
                        Expr::List(l) if n == "block" => l.clone(),
                        other => vec![other.clone()],
                    });
                    for st in steps {
                        let (target, value) = match &st {
                            Expr::Fun(f, a) if f == "assign" && a.len() == 2 => (a[0].clone(), a[1].clone()),
                            _ => (Expr::int(0), st.clone()),
                        };
                        if !self.letter_sound(&value, &ks, terms, seen) {
                            return false;
                        }
                        if let Expr::Sym(s) = target {
                            if ks.iter().any(|k| !value.free_of_sym(k)) {
                                ks.push(s);
                            }
                        }
                    }
                    return true;
                }
                if !args.iter().all(|x| self.letter_sound(x, ks, terms, seen)) {
                    return false;
                }
                if !args.iter().any(touched) {
                    return true;
                }
                let only_first = |from: usize| !args.iter().skip(from).any(touched);
                match n {
                    "gcd" | "lcm" => false,
                    "if" => !decides_equality(&args[0], ks),
                    "and" | "or" | "not" | "dot" | "quote" => true,
                    "diff" | "taylor" => terms > 200 && only_first(1),
                    "integrate" | "limit" | "sum" | "product" => terms > 200 && !args.get(1).is_some_and(touched),
                    "expand" | "ratsimp" | "simplify" | "factor" | "together" | "radcan" | "trigsimp" | "trigexpand" | "trigreduce" | "exp" | "sqrt" | "matrix" | "transpose" => true,
                    "float" | "bfloat" | "rectform" | "polarform" | "realpart" | "imagpart" | "conjugate" | "cabs" | "carg" => terms == i64::MAX,
                    // a[k] y g(k) sin definir se quedan como están.
                    "index" => matches!(&args[0], Expr::Sym(s) if self.var(s).is_none() && !self.arrays.iter().any(|(n, _)| n == s)),
                    _ => is_math_function(n) || (!n.starts_with('§') && !UNLISTED.contains(&n) && crate::help::find(n).is_none() && !avanzado::NAMES.contains(&n) && self.var(name).is_none()),
                }
            }
        }
    }

    /// ¿Quedan llamadas sin hacer a funciones definidas en la sesión? Pasa con una función
    /// recursiva y el argumento en letra: el «if» no se decide y la recursión se corta.
    fn calls_user_function(&self, e: &Expr) -> bool {
        let names: Vec<&str> = self.funcs.iter().map(|(n, _, _)| n.as_str()).collect();
        (!names.is_empty() && contains_fun(e, &names)) || (!self.arrays.is_empty() && contains_fun(e, &["index"]))
    }

    fn makelist(&mut self, args: &[Expr]) -> R {
        // makelist(expr, k, lista, j, otra lista): para cada k, todos los j.
        if args.len() == 5 && matches!(args[3], Expr::Sym(_)) && matches!(args[1], Expr::Sym(_)) {
            if let Expr::List(_) = self.ev(&args[2])? {
                let inner = Expr::fun("makelist", vec![args[0].clone(), args[3].clone(), args[4].clone()]);
                return self.makelist(&[inner, args[1].clone(), args[2].clone()]);
            }
        }
        match args.len() {
            // makelist(expr, k, a, b[, paso])
            4 | 5 => {
                let k = sym_name(&args[1], "El índice")?;
                let lo = self.ev(&args[2])?;
                let hi = self.ev(&args[3])?;
                let step = match args.get(4) {
                    Some(s) => self.ev(s)?,
                    None => Expr::int(1),
                };
                let (Some(a), Some(b), Some(st)) = (numeric::approx(&lo), numeric::approx(&hi), numeric::approx(&step)) else {
                    return Err("Los límites de makelist tienen que ser números.".into());
                };
                if st <= 0.0 || (b - a) / st > 100_000.0 {
                    return Err("La lista tendría demasiados elementos (o el paso no es positivo).".into());
                }
                let (raw, k) = index_placeholder(&self.inline_index(&args[0], &k), &k);
                let mut values = Vec::new();
                let mut i = 0;
                loop {
                    let v = simplify(&add(vec![lo.clone(), mul(vec![Expr::int(i), step.clone()])]));
                    if numeric::approx(&v).is_none_or(|x| x > b + 1e-12) {
                        break;
                    }
                    values.push(v);
                    i += 1;
                }
                Ok(Expr::List(self.per_index(&raw, &k, &values)?))
            }
            // makelist(expr, k, lista)
            3 => {
                let k = sym_name(&args[1], "El índice")?;
                let Expr::List(vals) = self.ev(&args[2])? else { return Err("makelist(expr, k, lista): el tercero tiene que ser una lista.".into()) };
                let (raw, k) = index_placeholder(&self.inline_index(&args[0], &k), &k);
                Ok(Expr::List(self.per_index(&raw, &k, &vals)?))
            }
            _ => Err("Uso: makelist(expr, k, desde, hasta) o makelist(expr, k, lista).".into()),
        }
    }

    fn substitute(&mut self, name: &str, a: Vec<Expr>) -> R {
        let collect_eqs = |e: &Expr| -> Vec<(Expr, Expr)> {
            match e {
                Expr::Rel(Rel::Eq, l, r) => vec![((**l).clone(), (**r).clone())],
                Expr::List(v) => v
                    .iter()
                    .filter_map(|q| match q {
                        Expr::Rel(Rel::Eq, l, r) => Some(((**l).clone(), (**r).clone())),
                        _ => None,
                    })
                    .collect(),
                _ => vec![],
            }
        };
        let (target, pairs) = match (name, a.len()) {
            ("subst", 3) => (a[2].clone(), vec![(a[1].clone(), a[0].clone())]),
            ("subst", 2) => (a[1].clone(), collect_eqs(&a[0])),
            ("at", 2) => (a[0].clone(), collect_eqs(&a[1])),
            ("ev", _) if !a.is_empty() => {
                let mut pairs = Vec::new();
                let mut to_float: Option<bool> = None;
                for x in &a[1..] {
                    if x.is_sym("numer") || x.is_sym("float") {
                        to_float = Some(true);
                        continue;
                    }
                    if let Expr::Rel(Rel::Eq, l, r) = x {
                        if l.is_sym("numer") || l.is_sym("float") {
                            if let Expr::Bool(b) = &**r {
                                to_float = Some(*b);
                                continue;
                            }
                        }
                    }
                    pairs.extend(collect_eqs(x));
                }
                let mut r = open_series(&a[0], &pairs);
                for (from, to) in pairs {
                    r = r.replace(&from, &to);
                }
                let r = self.ev(&r)?;
                // «1,5 + 2» se lee como «1» con una opción que no dice nada: casi seguro que
                // era un decimal con coma.
                if matches!(a[0], Expr::Num(_)) && a[1..].iter().any(|x| !matches!(x, Expr::Rel(..) | Expr::List(_) | Expr::Sym(_))) {
                    self.note = Some("Lo que va detrás de la coma no es una ecuación (x = 2) ni «numer», y no se usa. Si era un decimal, se escribe con punto: 1.5".into());
                }
                return Ok(match to_float {
                    Some(true) => numeric::to_float(&r),
                    Some(false) => r,
                    None if self.numer_on() => apply_numer(&r),
                    None => r,
                });
            }
            _ => return Err("Uso: subst(x = valor, expr), subst(nuevo, viejo, expr) o at(expr, x = valor).".into()),
        };
        if pairs.is_empty() {
            return Err("Indica qué sustituir con una ecuación, por ejemplo x = 2.".into());
        }
        // Sustitución simultánea.
        let mut r = open_series(&target, &pairs);
        for (i, (from, _)) in pairs.iter().enumerate() {
            r = r.replace(from, &Expr::sym(&format!("§s{i}")));
        }
        for (i, (_, to)) in pairs.iter().enumerate() {
            r = r.replace(&Expr::sym(&format!("§s{i}")), to);
        }
        // Las órdenes sin evaluar (integrate…) se evalúan con el valor nuevo.
        self.ev(&r)
    }

    fn solve(&mut self, a: Vec<Expr>) -> R {
        let eqs = a.first().cloned().ok_or("Uso: solve(ecuación, x) o solve([ecuaciones], [incógnitas]).")?;
        let list = match &eqs {
            Expr::List(v) => v.clone(),
            other => vec![other.clone()],
        };
        let vars: Vec<String> = match a.get(1) {
            Some(Expr::Sym(s)) => vec![s.clone()],
            Some(Expr::List(v)) => v.iter().map(|x| sym_name(x, "Cada incógnita")).collect::<Result<_, _>>()?,
            Some(_) => return Err("Las incógnitas tienen que ser nombres de variable.".into()),
            None => {
                let all = Expr::List(list.clone()).symbols();
                if list.len() == 1 {
                    match main_var(&list[0]) {
                        Some(v) => vec![v],
                        None if all.is_empty() => return Err("La ecuación no tiene incógnitas.".into()),
                        None => return Err(format!("Indica la incógnita: solve(ecuación, {}).", all[0])),
                    }
                } else {
                    all
                }
            }
        };
        let has_trig = list.iter().any(|e| contains_fun(e, &["sin", "cos", "tan"]));
        if list.len() == 1 && vars.len() == 1 {
            if matches!(list[0], Expr::Rel(Rel::Lt | Rel::Le | Rel::Gt | Rel::Ge, _, _)) {
                let ineq = solve::solve_ineq(&list[0], &vars[0])?;
                if ineq.all {
                    self.note = Some(format!("Cualquier valor real de {} cumple la inecuación.", vars[0]));
                    return Ok(Expr::sym("all"));
                }
                if ineq.intervals.is_empty() {
                    self.note = Some("Ningún número real cumple la inecuación.".into());
                }
                return Ok(Expr::List(ineq.intervals));
            }
            let s = solve::solve_one(&list[0], &vars[0])?;
            if s.all {
                self.note = Some(format!("Cualquier valor de {} es solución.", vars[0]));
                return Ok(Expr::sym("all"));
            }
            if s.approximate {
                self.note = Some("Soluciones aproximadas (no hay una fórmula exacta sencilla).".into());
            } else if has_trig && !s.values.is_empty() {
                self.note = Some("Soluciones principales: se repiten cada 2π (cada π en la tangente).".into());
            } else if s.values.is_empty() {
                self.note = Some("No tiene solución.".into());
            }
            return Ok(solve::as_equations(&vars[0], &s));
        }
        let sols = solve::solve_system(&list, &vars)?;
        if sols.is_empty() {
            self.note = Some("El sistema no tiene solución.".into());
        }
        let as_list = |s: &Vec<(String, Expr)>| Expr::List(s.iter().map(|(n, v)| Expr::eq(Expr::sym(n), v.clone())).collect());
        if sols.len() == 1 {
            if sols[0].len() < vars.len() {
                self.note = Some("El sistema tiene infinitas soluciones: las incógnitas que no salen quedan libres.".into());
            }
            return Ok(as_list(&sols[0]));
        }
        Ok(Expr::List(sols.iter().map(as_list).collect()))
    }

    // -----------------------------------------------------------------------
    // Gráficas
    // -----------------------------------------------------------------------

    /// plot(f, x, a, b) · plot([f, g], x, a, b) · plot(f) y la forma de Maxima:
    /// wxplot2d([f, [discrete, puntos]], [x, a, b], [y, c, d], [style, lines, [points, 2]],
    /// [legend, false]).
    fn plot(&mut self, args: &[Expr]) -> R {
        if args.is_empty() {
            return Err("Uso: plot(sin(x), x, -5, 5).".into());
        }
        let mut var: Option<String> = None;
        let mut x_range: Option<(f64, f64)> = None;
        let mut y_range = None;
        let mut title = String::new();
        let mut legend = true;
        let mut names: Vec<String> = Vec::new();
        let mut styles: Vec<Expr> = Vec::new();
        let (mut x_label, mut y_label) = (None, None);
        let mut rest: Vec<&Expr> = args[1..].iter().collect();
        if let (Some(Expr::Sym(v)), Some(a), Some(b)) = (rest.first().copied(), rest.get(1).copied(), rest.get(2).copied()) {
            var = Some(v.clone());
            x_range = Some((self.number(a)?, self.number(b)?));
            rest.drain(0..3);
        }
        for opt in rest {
            match opt {
                Expr::List(v) if !v.is_empty() => {
                    let Expr::Sym(n) = &v[0] else { continue };
                    match n.as_str() {
                        "style" => styles = v[1..].to_vec(),
                        // [legend, false] o [legend, "f", "polinomio", …] (un nombre por curva)
                        "legend" if v.len() > 1 && v[1..].iter().all(|x| matches!(x, Expr::Str(_))) => names = v[1..].iter().map(plain).collect(),
                        "legend" => legend = !matches!(v.get(1), Some(Expr::Bool(false))) && !v.get(1).is_some_and(|x| x.is_sym("false")),
                        "xlabel" => x_label = v.get(1).map(plain),
                        "ylabel" => y_label = v.get(1).map(plain),
                        "title" => title = v.get(1).map(plain).unwrap_or_default(),
                        "y" if v.len() == 3 => {
                            let (a, b) = (self.number(&v[1])?, self.number(&v[2])?);
                            y_range = Some((a.min(b), a.max(b)));
                        }
                        _ if v.len() == 3 && x_range.is_none() => {
                            var = Some(n.clone());
                            x_range = Some((self.number(&v[1])?, self.number(&v[2])?));
                        }
                        _ => {} // opciones de gnuplot que no hacen falta
                    }
                }
                Expr::Str(s) => title = s.clone(),
                _ => {}
            }
        }
        // ¿El primer argumento es una sola curva [discrete, …] o una lista de curvas?
        let raw_items: Vec<Expr> = match &args[0] {
            Expr::List(v) if v.first().is_some_and(|x| is_tag(x, "discrete") || is_tag(x, "parametric")) => vec![args[0].clone()],
            Expr::List(v) => v.clone(),
            other => vec![other.clone()],
        };
        let guess_var = var.clone().or_else(|| {
            let fns: Vec<Expr> = raw_items.iter().filter(|e| !matches!(e, Expr::List(_))).cloned().collect();
            main_var(&Expr::List(fns))
        }).unwrap_or_else(|| "x".into());
        let mut curves = Vec::new();
        let mut skipped = Vec::new();
        for it in raw_items {
            // unfactor: plot(taylor(…)) dibuja el polinomio (sin el «+ ...»).
            let e = unfactor(&self.with_unbound(&guess_var, |s| s.ev(&it))?);
            match e {
                Expr::Plot(p) => curves.extend(p.curves),
                Expr::List(v) if v.first().is_some_and(|x| x.is_sym("discrete")) => {
                    let pts = discrete_points(&v[1..])?;
                    curves.push(Curve::Points { pts, joined: true, markers: false, label: "datos".into() });
                }
                Expr::List(v) if v.first().is_some_and(|x| x.is_sym("parametric")) && v.len() == 4 => {
                    let Expr::List(r) = &v[3] else { return Err("[parametric, x(t), y(t), [t, a, b]]".into()) };
                    let t = sym_name(&r[0], "El parámetro")?;
                    let (t0, t1) = (self.number(&r[1])?, self.number(&r[2])?);
                    let label = format!("({}, {})", text::linear(&v[1]), text::linear(&v[2]));
                    curves.push(Curve::Parametric { x: v[1].clone(), y: v[2].clone(), var: t, t0, t1, label });
                }
                Expr::Rel(Rel::Eq, l, r) => {
                    // Ecuación: si es y = f(x), la función; si no, implícita en x, y.
                    if l.is_sym("y") && r.free_of_sym("y") {
                        curves.push(Curve::Function { label: text::linear(&r), expr: *r, var: guess_var.clone() });
                    } else {
                        let f = sub(*l, *r);
                        curves.push(Curve::Implicit { label: text::linear(&f), expr: f, xvar: guess_var.clone(), yvar: "y".into() });
                    }
                }
                Expr::List(pts) if pts.iter().all(|p| matches!(p, Expr::List(q) if q.len() == 2)) => {
                    let pts = discrete_points(&[Expr::List(pts)])?;
                    curves.push(Curve::Points { pts, joined: false, markers: true, label: "puntos".into() });
                }
                other => {
                    let others: Vec<String> = other.symbols().into_iter().filter(|s| *s != guess_var).collect();
                    if !others.is_empty() {
                        return Err(format!("Para dibujar, «{}» no puede tener otras variables sin valor ({}).", text::linear(&other), others.join(", ")));
                    }
                    let probe = x_range.map(|(a, b)| 0.5 * (a + b)).unwrap_or(0.5);
                    let works = (0..9).any(|k| numeric::eval_at(&other, &guess_var, probe + 0.37 * k as f64).is_some());
                    if !works {
                        skipped.push(text::linear(&other));
                        continue;
                    }
                    // Si lo calculado es muy largo (lagrange de 13 puntos), la leyenda dice lo
                    // escrito: «lagrange(p12)».
                    let shown = text::linear(&other);
                    let written = text::linear(&it);
                    let label = if shown.chars().count() > 40 && written.chars().count() < shown.chars().count() { written } else { shown };
                    curves.push(Curve::Function { label, expr: other, var: guess_var.clone() });
                }
            }
        }
        for (c, name) in curves.iter_mut().zip(names) {
            c.set_label(name);
        }
        if !skipped.is_empty() {
            self.note = Some(format!("No he podido dibujar {} (no da valores numéricos; ¿falta definir alguna función?).", skipped.join(", ")));
        }
        // Estilos por orden: lines, points, [points, tamaño…], linespoints
        for (c, st) in curves.iter_mut().zip(styles.iter()) {
            let kind = match st {
                Expr::Sym(s) => s.clone(),
                Expr::List(v) => v.first().map(plain).unwrap_or_default(),
                _ => continue,
            };
            if let Curve::Points { joined, markers, .. } = c {
                *joined = kind == "lines" || kind == "linespoints";
                *markers = kind == "points" || kind == "linespoints" || kind == "dots";
            }
        }
        // Sin intervalo: el de los puntos, o de −10 a 10.
        let (mut x0, mut x1) = match x_range {
            Some(r) => r,
            None => {
                let xs: Vec<f64> = curves
                    .iter()
                    .flat_map(|c| match c {
                        Curve::Points { pts, .. } => pts.iter().map(|p| p.0).collect::<Vec<_>>(),
                        Curve::Parametric { x, y, var, t0, t1, .. } => plot::sample_parametric(x, y, var, *t0, *t1, 300).into_iter().flatten().map(|p| p.0).collect(),
                        _ => vec![],
                    })
                    .collect();
                if xs.is_empty() {
                    (-10.0, 10.0)
                } else {
                    let (lo, hi) = xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| (a.min(x), b.max(x)));
                    let pad = if hi > lo { 0.05 * (hi - lo) } else { 1.0 };
                    (lo - pad, hi + pad)
                }
            }
        };
        if !(x0.is_finite() && x1.is_finite()) || x0 == x1 {
            return Err("El intervalo de la gráfica tiene que ser de dos números distintos.".into());
        }
        if x0 > x1 {
            std::mem::swap(&mut x0, &mut x1);
        }
        Ok(Expr::Plot(Box::new(PlotSpec {
            curves,
            x0,
            x1,
            y_range,
            title,
            x_label: x_label.unwrap_or(guess_var),
            y_label: y_label.unwrap_or_else(|| "y".into()),
            legend,
            ..PlotSpec::default()
        })))
    }

    /// fourier(f, x, L, n) o fourier(f, x, n) (con L = pi): serie de Fourier truncada en [−L, L].
    fn fourier_cmd(&mut self, args: &[Expr]) -> R {
        if args.len() < 3 {
            return Err("Uso: fourier(f(x), x, L, n) o fourier(f(x), x, n) en [−π, π].".into());
        }
        let x = sym_name(&args[1], "La variable")?;
        let (half_p, n_terms) = if args.len() >= 4 {
            let l = self.ev(&args[2])?;
            let n = self.ev(&args[3])?.as_i64().filter(|k| (1..=30).contains(k)).ok_or("fourier: el número de armónicos tiene que estar entre 1 y 30.")?;
            (l, n)
        } else {
            let n = self.ev(&args[2])?.as_i64().filter(|k| (1..=30).contains(k)).ok_or("fourier: el número de armónicos tiene que estar entre 1 y 30.")?;
            (Expr::pi(), n)
        };
        let f = self.with_unbound(&x, |s| s.ev(&args[0]))?;
        let xe = Expr::sym(&x);
        let neg_l = neg(half_p.clone());
        let l_num = numeric::approx(&half_p);
        let eval_coeff = |integrand: &Expr| -> Result<Expr, String> {
            self.check_time()?;
            if let Ok(v) = calculus::definite(integrand, &xe, &neg_l, &half_p) {
                if !v.contains_und() && !v.is_infinite() {
                    return Ok(ratsimp_if_smaller(&div(v, half_p.clone())));
                }
            }
            if let Some(lv) = l_num {
                let fast = numeric::FastExpr::compile(integrand, &[x.as_str()]);
                let val = numeric::integrate_expr(
                    integrand,
                    &x,
                    &|t| match &fast {
                        Some(c) => c.eval(&[t]),
                        None => numeric::eval_at(integrand, &x, t).unwrap_or(f64::NAN),
                    },
                    -lv,
                    lv,
                );
                if let Some(v) = val.filter(|v| v.is_finite()) {
                    let c = v / lv;
                    return Ok(if c.abs() < 1e-11 { Expr::int(0) } else { Expr::float(c) });
                }
            }
            Err("No he podido calcular uno de los coeficientes de Fourier.".into())
        };
        let mut terms = Vec::new();
        let a0 = eval_coeff(&f)?;
        if !a0.is_zero() {
            terms.push(div(a0, Expr::int(2)));
        }
        for k in 1..=n_terms {
            let arg_k = ratsimp(&div(mul(vec![Expr::int(k), Expr::pi(), xe.clone()]), half_p.clone()));
            let ck = crate::simplify::cos(arg_k.clone());
            let sk = crate::simplify::sin(arg_k);
            let ak = eval_coeff(&mul(vec![f.clone(), ck.clone()]))?;
            if !ak.is_zero() {
                terms.push(mul(vec![ak, ck]));
            }
            let bk = eval_coeff(&mul(vec![f.clone(), sk.clone()]))?;
            if !bk.is_zero() {
                terms.push(mul(vec![bk, sk]));
            }
        }
        Ok(if terms.is_empty() { Expr::int(0) } else { add(terms) })
    }

    /// pasos(orden): muestra explicación paso a paso de diff, integrate, limit, solve, ode2, laplace o ilt.
    fn pasos_cmd(&mut self, args: &[Expr]) -> R {
        if args.is_empty() {
            return Err("Uso: pasos(integrate(1/(x^4 + 1), x)), pasos(diff(x^3*sin(x), x)), pasos(ode2(...)), pasos(solve(...)), pasos(limit(...)) o pasos(laplace(...)).".into());
        }
        let Expr::Fun(raw_name, inner) = &args[0] else {
            let v = self.ev(&args[0])?;
            self.printed.push(Expr::Str(format!("Evaluación directa: {}", text::linear(&v))));
            return Ok(v);
        };
        let cmd = command_alias(canonical_name(raw_name));
        match cmd {
            "diff" => {
                if inner.is_empty() {
                    return Err("Uso: pasos(diff(expr, x)).".into());
                }
                let x = match inner.get(1) {
                    Some(e) => sym_name(e, "La variable")?,
                    None => {
                        let tmp = self.ev(&inner[0])?;
                        main_var(&tmp).ok_or("Indica la variable: pasos(diff(expr, x)).")?
                    }
                };
                let f = self.with_unbound(&x, |s| s.ev(&inner[0]))?;
                let (lines, res) = crate::steps::explain_diff(&f, &Expr::sym(&x));
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                Ok(res)
            }
            "integrate" => {
                if inner.is_empty() {
                    return Err("Uso: pasos(integrate(expr, x)) o pasos(integrate(expr, x, a, b)).".into());
                }
                let x = match inner.get(1) {
                    Some(e) => sym_name(e, "La variable")?,
                    None => {
                        let tmp = self.ev(&inner[0])?;
                        main_var(&tmp).ok_or("Indica la variable: pasos(integrate(expr, x)).")?
                    }
                };
                let f = self.with_unbound(&x, |s| s.ev(&inner[0]))?;
                let bounds = if inner.len() >= 4 { Some((self.ev(&inner[2])?, self.ev(&inner[3])?)) } else { None };
                let b_ref = bounds.as_ref().map(|(a, b)| (a, b));
                let (lines, res) = crate::steps::explain_integrate(&f, &Expr::sym(&x), b_ref);
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                res
            }
            "limit" => {
                if inner.len() < 3 {
                    return Err("Uso: pasos(limit(expr, x, punto)).".into());
                }
                let x = sym_name(&inner[1], "La variable")?;
                let f = self.with_unbound(&x, |s| s.ev(&inner[0]))?;
                let at = self.ev(&inner[2])?;
                let dir = match inner.get(3) {
                    Some(Expr::Sym(s)) if matches!(s.as_str(), "plus" | "derecha" | "mas") => Dir::Plus,
                    Some(Expr::Sym(s)) if matches!(s.as_str(), "minus" | "izquierda" | "menos") => Dir::Minus,
                    _ => Dir::Both,
                };
                let (lines, res) = crate::steps::explain_limit(&f, &x, &at, dir);
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                res.ok_or_else(|| "No he podido calcular el límite.".into())
            }
            "solve" => {
                if inner.is_empty() {
                    return Err("Uso: pasos(solve(ecuación, x)).".into());
                }
                let x = match inner.get(1) {
                    Some(e) => sym_name(e, "La incógnita")?,
                    None => {
                        let tmp = self.ev(&inner[0])?;
                        main_var(&tmp).ok_or("Indica la incógnita: pasos(solve(eq, x)).")?
                    }
                };
                let eq = self.with_unbound(&x, |s| s.ev(&inner[0]))?;
                if matches!(eq, Expr::Rel(Rel::Lt | Rel::Le | Rel::Gt | Rel::Ge, _, _)) {
                    let (lines, res) = crate::steps::explain_ineq(&eq, &x);
                    for l in lines {
                        self.printed.push(Expr::Str(l));
                    }
                    return res;
                }
                let (lines, res) = crate::steps::explain_solve(&eq, &x);
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                Ok(crate::steps::format_solve_result(&x, res?))
            }
            "bisection" => {
                if inner.len() < 4 {
                    return Err("Uso: pasos(biseccion(f, x, a, b[, tol])).".into());
                }
                let x = sym_name(&inner[1], "La variable")?;
                let f = self.with_unbound(&x, |s| s.ev(&inner[0]))?;
                let lo = self.number(&inner[2])?;
                let hi = self.number(&inner[3])?;
                let (tol, fixed_n) = match inner.get(4).and_then(|e| self.number(e).ok()) {
                    Some(v) if v >= 1.0 => (1e-15, Some(v.round() as usize)),
                    Some(v) if v > 0.0 => (v, None),
                    _ => (1e-10, None),
                };
                let (lines, res) = crate::steps::explain_bisection(&f, &x, lo, hi, tol, fixed_n);
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                res
            }
            "newton" => {
                if inner.len() < 3 {
                    return Err("Uso: pasos(newton(f, x, x0[, eps])).".into());
                }
                let x = sym_name(&inner[1], "La variable")?;
                let f = self.with_unbound(&x, |s| s.ev(&inner[0]))?;
                let x0 = self.number(&inner[2])?;
                let eps = inner.get(3).and_then(|e| self.number(e).ok()).unwrap_or(1e-10);
                let (lines, res) = crate::steps::explain_newton(&f, &x, x0, eps);
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                res
            }
            "series_test" => {
                if inner.is_empty() {
                    return Err("Uso: pasos(convergencia(a_n, n[, k0])).".into());
                }
                let v = match inner.get(1) {
                    Some(e) => sym_name(e, "La variable")?,
                    None => "n".into(),
                };
                let term = self.with_unbound(&v, |s| s.ev(&inner[0]))?;
                let k0 = inner.get(2).and_then(|e| self.ev(e).ok()).and_then(|e| e.as_i64()).unwrap_or(1);
                let (lines, res) = crate::steps::explain_series_test(&term, &v, k0);
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                Ok(res)
            }
            "rect_left" | "rect_right" | "midpoint" | "trapezoid" | "simpson" => {
                if inner.len() < 4 {
                    return Err(format!("Uso: pasos({cmd}(f, x, a, b[, n]))."));
                }
                let x = sym_name(&inner[1], "La variable")?;
                let f = self.with_unbound(&x, |s| s.ev(&inner[0]))?;
                let a = self.ev(&inner[2])?;
                let b = self.ev(&inner[3])?;
                let n = inner.get(4).and_then(|e| self.ev(e).ok()).and_then(|e| e.as_i64()).unwrap_or(1).max(1) as usize;
                let rule = crate::analysis::QuadRule::from_name(cmd).unwrap();
                let (lines, res) = crate::steps::explain_quad(&f, &x, &a, &b, n, rule);
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                res
            }
            "ode2" => {
                if inner.len() < 3 {
                    return Err("Uso: pasos(ode2(ecuación, y, x)).".into());
                }
                let y = sym_name(&inner[1], "La variable dependiente")?;
                let x = sym_name(&inner[2], "La variable independiente")?;
                let raw_eq = quote_ode_diffs(&inner[0], &y, &x);
                let eq = self.with_unbound(&x, |s| s.with_unbound(&y, |s| s.ev(&raw_eq)))?;
                let (lines, res) = crate::steps::explain_ode2(&eq, &y, &x);
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                res
            }
            "laplace" | "ilt" => {
                if inner.len() < 3 {
                    return Err(format!("Uso: pasos({cmd}(expr, v1, v2))."));
                }
                let v1 = sym_name(&inner[1], "La variable de origen")?;
                let v2 = sym_name(&inner[2], "La variable destino")?;
                let f = self.with_unbound(&v1, |s| s.with_unbound(&v2, |s| s.ev(&inner[0])))?;
                let (lines, res) = crate::steps::explain_laplace(&f, &v1, &v2, cmd == "ilt");
                for l in lines {
                    self.printed.push(Expr::Str(l));
                }
                res.ok_or_else(|| "No he podido calcular la transformada de Laplace.".into())
            }
            _ => {
                let v = self.ev(&args[0])?;
                self.printed.push(Expr::Str(format!("Resultado directo de {cmd}: {}", text::linear(&v))));
                Ok(v)
            }
        }
    }

    /// laplace(f(t), t, s) o ilt(F(s), s, t)
    fn laplace_cmd(&mut self, args: &[Expr], inverse: bool) -> R {
        if args.len() < 3 {
            return Err(if inverse {
                "Uso: ilt(F(s), s, t), por ejemplo ilt(1/(s^2 + 4), s, t).".into()
            } else {
                "Uso: laplace(f(t), t, s), por ejemplo laplace(sin(3*t), t, s).".into()
            });
        }
        let v1 = sym_name(&args[1], "La variable de origen")?;
        let v2 = sym_name(&args[2], "La variable destino")?;
        let expr = self.with_unbound(&v1, |s| s.with_unbound(&v2, |s| s.ev(&args[0])))?;
        let res = if inverse { crate::laplace::ilt(&expr, &v1, &v2) } else { crate::laplace::laplace(&expr, &v1, &v2) };
        match res {
            Some(r) => Ok(r),
            None => {
                let fname = if inverse { "ilt" } else { "laplace" };
                self.note = Some(format!("No he podido calcular esta transformada de Laplace{}.", if inverse { " inversa" } else { "" }));
                Ok(Expr::fun(fname, vec![expr, Expr::sym(&v1), Expr::sym(&v2)]))
            }
        }
    }

    /// ode2(ecuación, y, x): resuelve una ecuación diferencial ordinaria de orden 1 o 2.
    fn ode2(&mut self, args: &[Expr]) -> R {
        // desolve([ecuaciones], [x(t), y(t)]): un sistema.
        if matches!(args.first(), Some(Expr::List(_))) && args.len() >= 2 {
            return self.advanced("solve_odes", args).unwrap_or_else(|| Err("desolve no se puede usar así.".into()));
        }
        // La incógnita se puede escribir y o y(x) (y entonces la variable sobra).
        let split = match args.get(1) {
            Some(Expr::Fun(f, a)) if a.len() == 1 => Some((Expr::sym(f), a[0].clone())),
            _ => None,
        };
        if args.len() < 3 && split.is_none() {
            return Err("Uso: ode2('diff(y, x) + 2*y = 0, y, x).".into());
        }
        let (ye, xe) = split.unwrap_or_else(|| (args[1].clone(), args[2].clone()));
        let y = sym_name(&ye, "La variable dependiente")?;
        let x = sym_name(&xe, "La variable independiente")?;
        // Protege diff(y, x) aunque el usuario no ponga la comilla 'diff(y, x).
        let raw_eq = protect_calls(&quote_ode_diffs(&args[0], &y, &x), &|n| n == y, std::slice::from_ref(&x));
        let eq = self.with_unbound(&x, |s| s.with_unbound(&y, |s| s.ev(&raw_eq)))?;
        crate::ode::solve_ode2(&eq, &y, &x)
    }

    /// ic1(solución, x = x0, y = y0): condición inicial para una EDO de primer orden.
    fn ic1(&mut self, args: &[Expr]) -> R {
        if args.len() < 3 {
            return Err("Uso: ic1(solucion, x = 0, y = 1).".into());
        }
        let sol = self.ev(&args[0])?;
        let x_eq = self.eval_eq_rhs(&args[1])?;
        let y_eq = self.eval_eq_rhs(&args[2])?;
        crate::ode::apply_ic1(&sol, &x_eq, &y_eq)
    }

    /// ic2(solución, x = x0, y = y0, 'diff(y, x) = yp0): condiciones iniciales para orden 2.
    fn ic2(&mut self, args: &[Expr]) -> R {
        if args.len() < 4 {
            return Err("Uso: ic2(solucion, x = 0, y = 1, 'diff(y, x) = 0).".into());
        }
        let sol = self.ev(&args[0])?;
        let x_eq = self.eval_eq_rhs(&args[1])?;
        let y_eq = self.eval_eq_rhs(&args[2])?;
        let dy_eq = self.eval_eq_rhs(&args[3])?;
        crate::ode::apply_ic2(&sol, &x_eq, &y_eq, &dy_eq)
    }

    /// Evalúa solo el lado derecho de `lhs = rhs` (deja simbólico el lado izquierdo).
    fn eval_eq_rhs(&mut self, e: &Expr) -> R {
        match e {
            Expr::Rel(Rel::Eq, l, r) => Ok(Expr::eq((**l).clone(), self.ev(r)?)),
            other => self.ev(other),
        }
    }

    /// rk(f, y, y0, [t, t0, t1, dt]) o rk([f1, f2], [y1, y2], [y1_0, y2_0], [t, t0, t1, dt]).
    fn rk(&mut self, args: &[Expr]) -> R {
        if args.len() < 4 {
            return Err("Uso: rk(f(x, y), y, y0, [x, x0, x1, paso]).".into());
        }
        let vars: Vec<String> = match &args[1] {
            Expr::List(v) => v.iter().map(|e| sym_name(e, "Cada variable")).collect::<Result<_, _>>()?,
            other => vec![sym_name(other, "La variable dependiente")?],
        };
        let Expr::List(dom) = &args[3] else {
            return Err("El dominio de rk tiene que ser una lista: [x, x0, x1, paso].".into());
        };
        if dom.len() < 4 {
            return Err("El dominio de rk necesita 4 elementos: [x, inicio, fin, paso].".into());
        }
        let t_var = sym_name(&dom[0], "La variable independiente")?;
        let t0 = self.number(&dom[1])?;
        let t1 = self.number(&dom[2])?;
        let dt = self.number(&dom[3])?;

        let init_v = self.ev(&args[2])?;
        let y0: Vec<f64> = match init_v {
            Expr::List(v) => v.iter().map(|e| numeric::approx(e).ok_or("Los valores iniciales de rk tienen que ser números.".to_string())).collect::<Result<_, _>>()?,
            other => vec![numeric::approx(&other).ok_or("El valor inicial de rk tiene que ser un número.")?],
        };

        let mut unbound = vars.clone();
        unbound.push(t_var.clone());
        let saved: Vec<(String, Option<Expr>)> = unbound.iter().map(|n| (n.clone(), self.var(n).cloned())).collect();
        for n in &unbound {
            self.vars.retain(|(m, _)| m != n);
        }
        let rhs_eval = self.ev(&args[0]);
        for (n, old) in saved.into_iter().rev() {
            if let Some(v) = old {
                self.set_var(&n, v);
            }
        }
        let rhs_v = rhs_eval?;
        let rhs: Vec<Expr> = match rhs_v {
            Expr::List(v) => v,
            other => vec![other],
        };

        let rows = crate::ode::runge_kutta(&rhs, &vars, &y0, &t_var, t0, t1, dt)?;
        Ok(Expr::List(rows.into_iter().map(|r| Expr::List(r.into_iter().map(Expr::float).collect())).collect()))
    }

    /// plotdf(f(x, y), [x, a, b], [y, c, d], [x0, y0]) o plotdf([P(x, y), Q(x, y)], [x, a, b], [y, c, d])
    fn plotdf(&mut self, args: &[Expr]) -> R {
        let usage = || "Uso: plotdf(x - y, [x, -4, 4], [y, -4, 4]) o plotdf([-y, x], [x, -3, 3], [y, -3, 3], [1, 0]).".to_string();
        if args.is_empty() {
            return Err(usage());
        }
        let mut ranges: Vec<(String, f64, f64)> = Vec::new();
        let mut seeds: Vec<(f64, f64)> = Vec::new();
        let mut i = 1;
        while i < args.len() {
            match &args[i] {
                Expr::List(v) if v.len() == 3 && matches!(v[0], Expr::Sym(_)) => {
                    if let Expr::Sym(n) = &v[0] {
                        let (a, b) = (self.number(&v[1])?, self.number(&v[2])?);
                        ranges.push((n.clone(), a.min(b), a.max(b)));
                    }
                    i += 1;
                }
                Expr::List(v) if v.len() == 2 => {
                    if let (Ok(x0), Ok(y0)) = (self.number(&v[0]), self.number(&v[1])) {
                        seeds.push((x0, y0));
                    } else {
                        // Lista de semillas [[x0, y0], [x1, y1], ...]
                        for item in v {
                            if let Expr::List(p) = item {
                                if p.len() == 2 {
                                    if let (Ok(x0), Ok(y0)) = (self.number(&p[0]), self.number(&p[1])) {
                                        seeds.push((x0, y0));
                                    }
                                }
                            }
                        }
                    }
                    i += 1;
                }
                Expr::List(v) => {
                    for item in v {
                        if let Expr::List(p) = item {
                            if p.len() == 2 {
                                if let (Ok(x0), Ok(y0)) = (self.number(&p[0]), self.number(&p[1])) {
                                    seeds.push((x0, y0));
                                }
                            }
                        }
                    }
                    i += 1;
                }
                Expr::Sym(n) if i + 2 < args.len() => {
                    let (a, b) = (self.number(&args[i + 1])?, self.number(&args[i + 2])?);
                    ranges.push((n.clone(), a.min(b), a.max(b)));
                    i += 3;
                }
                _ => i += 1,
            }
        }
        let (xv, x0, x1) = ranges.first().cloned().unwrap_or_else(|| ("x".into(), -5.0, 5.0));
        let (yv, y0, y1) = ranges.get(1).cloned().unwrap_or_else(|| ("y".into(), -5.0, 5.0));
        if x0 == x1 || y0 == y1 {
            return Err("Los intervalos del campo de direcciones tienen que ser de dos números distintos.".into());
        }
        let e = self.with_unbound(&xv, |s| s.with_unbound(&yv, |s| s.ev(&args[0])))?;
        let (fx, fy, label) = match e {
            Expr::List(v) if v.len() == 2 => {
                let lbl = format!("({}, {})", text::linear(&v[0]), text::linear(&v[1]));
                (v[0].clone(), v[1].clone(), lbl)
            }
            other => {
                let lbl = format!("{yv}' = {}", text::linear(&other));
                (Expr::int(1), other, lbl)
            }
        };
        let mut curves = vec![Curve::VectorField { fx: fx.clone(), fy: fy.clone(), xvar: xv.clone(), yvar: yv.clone(), label }];
        for (sx, sy) in seeds {
            let pts = plot::trace_field_trajectory(&fx, &fy, &xv, &yv, sx, sy, x0, x1, y0, y1);
            if pts.len() > 1 {
                curves.push(Curve::Points { pts, joined: true, markers: false, label: format!("({sx}, {sy})") });
            }
        }
        Ok(Expr::Plot(Box::new(PlotSpec {
            curves,
            x0,
            x1,
            y_range: Some((y0, y1)),
            title: String::new(),
            x_label: xv,
            y_label: yv,
            legend: true,
            ..PlotSpec::default()
        })))
    }

    /// contour_plot(f(x, y), [x, a, b], [y, c, d], niveles)
    fn contour_plot(&mut self, args: &[Expr]) -> R {
        let usage = || "Uso: contour_plot(x^2 + y^2, [x, -3, 3], [y, -3, 3]).".to_string();
        if args.is_empty() {
            return Err(usage());
        }
        let mut ranges: Vec<(String, f64, f64)> = Vec::new();
        let mut levels: usize = 10;
        let mut i = 1;
        while i < args.len() {
            match &args[i] {
                Expr::List(v) if v.len() == 3 => {
                    if let Expr::Sym(n) = &v[0] {
                        let (a, b) = (self.number(&v[1])?, self.number(&v[2])?);
                        ranges.push((n.clone(), a.min(b), a.max(b)));
                    }
                    i += 1;
                }
                Expr::Sym(n) if i + 2 < args.len() => {
                    let (a, b) = (self.number(&args[i + 1])?, self.number(&args[i + 2])?);
                    ranges.push((n.clone(), a.min(b), a.max(b)));
                    i += 3;
                }
                other => {
                    if let Ok(v) = self.ev(other) {
                        if let Some(k) = v.as_i64().filter(|k| (2..=30).contains(k)) {
                            levels = k as usize;
                        }
                    }
                    i += 1;
                }
            }
        }
        let (xv, x0, x1) = ranges.first().cloned().unwrap_or_else(|| ("x".into(), -5.0, 5.0));
        let (yv, y0, y1) = ranges.get(1).cloned().unwrap_or_else(|| ("y".into(), -5.0, 5.0));
        if x0 == x1 || y0 == y1 {
            return Err("Los intervalos de las curvas de nivel tienen que ser de dos números distintos.".into());
        }
        let e = self.with_unbound(&xv, |s| s.with_unbound(&yv, |s| s.ev(&args[0])))?;
        let label = text::linear(&e);
        Ok(Expr::Plot(Box::new(PlotSpec {
            curves: vec![Curve::Contour { expr: e, xvar: xv.clone(), yvar: yv.clone(), levels, label }],
            x0,
            x1,
            y_range: Some((y0, y1)),
            title: String::new(),
            x_label: xv,
            y_label: yv,
            legend: true,
            ..PlotSpec::default()
        })))
    }

    /// plot3d(f, [x, a, b], [y, c, d]) · plot3d([x, y, z], [u, a, b], [v, c, d]) · plot3d([x, y, z], [t, a, b])
    fn plot3d(&mut self, args: &[Expr]) -> R {
        let usage = || "Uso: plot3d(sin(x)*cos(y), [x, -5, 5], [y, -5, 5]) o plot3d([cos(t), sin(t), t/4], [t, 0, 6*pi]) o plot3d([sin(u)*cos(v), sin(u)*sin(v), cos(u)], [u, 0, pi], [v, 0, 2*pi]).".to_string();
        let mut ranges: Vec<(String, f64, f64)> = Vec::new();
        let mut i = 1;
        while i < args.len() {
            match &args[i] {
                Expr::List(v) if v.len() == 3 => {
                    if let Expr::Sym(n) = &v[0] {
                        let (a, b) = (self.number(&v[1])?, self.number(&v[2])?);
                        ranges.push((n.clone(), a.min(b), a.max(b)));
                    }
                    i += 1;
                }
                Expr::Sym(n) if i + 2 < args.len() => {
                    let (a, b) = (self.number(&args[i + 1])?, self.number(&args[i + 2])?);
                    ranges.push((n.clone(), a.min(b), a.max(b)));
                    i += 3;
                }
                _ => i += 1,
            }
        }
        let raw = args.first().ok_or_else(usage)?;

        // Curva paramétrica 3D: plot3d([x(t), y(t), z(t)], [t, t0, t1])
        if ranges.len() == 1 {
            let (tv, t0, t1) = ranges[0].clone();
            if t0 == t1 {
                return Err("El intervalo del parámetro tiene que ser de dos números distintos.".into());
            }
            let e = self.with_unbound(&tv, |s| s.ev(raw))?;
            let Expr::List(coords) = e else {
                return Err(usage());
            };
            if coords.len() != 3 {
                return Err("Una curva en 3D necesita tres coordenadas: [x(t), y(t), z(t)].".into());
            }
            for c in &coords {
                let others: Vec<String> = c.symbols().into_iter().filter(|s| *s != tv).collect();
                if !others.is_empty() {
                    return Err(format!("Para dibujar la curva 3D, «{}» no puede tener otras variables sin valor ({}).", text::linear(c), others.join(", ")));
                }
            }
            let label = format!("({}, {}, {})", text::linear(&coords[0]), text::linear(&coords[1]), text::linear(&coords[2]));
            return Ok(Expr::Plot(Box::new(PlotSpec {
                curves: vec![Curve::Parametric3D {
                    x: coords[0].clone(),
                    y: coords[1].clone(),
                    z: coords[2].clone(),
                    var: tv,
                    t0,
                    t1,
                    label,
                }],
                x0: -1.0,
                x1: 1.0,
                y_range: Some((-1.0, 1.0)),
                title: String::new(),
                x_label: "x".into(),
                y_label: "y".into(),
                legend: true,
                ..PlotSpec::default()
            })));
        }

        if ranges.len() < 2 {
            return Err(usage());
        }
        let (xv, x0, x1) = ranges[0].clone();
        let (yv, y0, y1) = ranges[1].clone();
        if x0 == x1 || y0 == y1 {
            return Err("Los intervalos de la superficie tienen que ser de dos números distintos.".into());
        }
        let e = self.with_unbound(&xv, |s| s.with_unbound(&yv, |s| s.ev(raw)))?;

        // Superficie paramétrica 3D: plot3d([x(u, v), y(u, v), z(u, v)], [u, u0, u1], [v, v0, v1])
        if let Expr::List(coords) = &e {
            if coords.len() == 3 {
                for c in coords {
                    let others: Vec<String> = c.symbols().into_iter().filter(|s| *s != xv && *s != yv).collect();
                    if !others.is_empty() {
                        return Err(format!("Para dibujar la superficie paramétrica, «{}» no puede tener otras variables sin valor ({}).", text::linear(c), others.join(", ")));
                    }
                }
                let label = format!("({}, {}, {})", text::linear(&coords[0]), text::linear(&coords[1]), text::linear(&coords[2]));
                return Ok(Expr::Plot(Box::new(PlotSpec {
                    curves: vec![Curve::ParametricSurface {
                        x: coords[0].clone(),
                        y: coords[1].clone(),
                        z: coords[2].clone(),
                        uvar: xv,
                        vvar: yv,
                        u0: x0,
                        u1: x1,
                        v0: y0,
                        v1: y1,
                        label,
                    }],
                    x0: -1.0,
                    x1: 1.0,
                    y_range: Some((-1.0, 1.0)),
                    title: String::new(),
                    x_label: "x".into(),
                    y_label: "y".into(),
                    legend: true,
                    ..PlotSpec::default()
                })));
            }
        }

        let e = match e {
            Expr::List(v) if v.len() == 1 => v[0].clone(),
            other => other,
        };
        let others: Vec<String> = e.symbols().into_iter().filter(|s| *s != xv && *s != yv).collect();
        if !others.is_empty() {
            return Err(format!("Para dibujar la superficie, «{}» no puede tener otras variables sin valor ({}).", text::linear(&e), others.join(", ")));
        }
        Ok(Expr::Plot(Box::new(PlotSpec {
            curves: vec![Curve::Surface { label: text::linear(&e), expr: e, xvar: xv.clone(), yvar: yv.clone() }],
            x0,
            x1,
            y_range: Some((y0, y1)),
            title: String::new(),
            x_label: xv,
            y_label: yv,
            legend: true,
            ..PlotSpec::default()
        })))
    }

    /// parametric3d(x(t), y(t), z(t), t, t0, t1)
    fn parametric3d(&mut self, args: &[Expr]) -> R {
        if args.len() < 6 {
            return Err("Uso: parametric3d(cos(t), sin(t), t/4, t, 0, 6*pi).".into());
        }
        let t = sym_name(&args[3], "El parámetro")?;
        let (t0, t1) = (self.number(&args[4])?, self.number(&args[5])?);
        if t0 == t1 {
            return Err("El intervalo del parámetro tiene que ser de dos números distintos.".into());
        }
        let xe = self.with_unbound(&t, |s| s.ev(&args[0]))?;
        let ye = self.with_unbound(&t, |s| s.ev(&args[1]))?;
        let ze = self.with_unbound(&t, |s| s.ev(&args[2]))?;
        let label = format!("({}, {}, {})", text::linear(&xe), text::linear(&ye), text::linear(&ze));
        Ok(Expr::Plot(Box::new(PlotSpec {
            curves: vec![Curve::Parametric3D { x: xe, y: ye, z: ze, var: t, t0, t1, label }],
            x0: -1.0,
            x1: 1.0,
            y_range: Some((-1.0, 1.0)),
            title: String::new(),
            x_label: "x".into(),
            y_label: "y".into(),
            legend: true,
            ..PlotSpec::default()
        })))
    }

    /// points3d([[x1, y1, z1], ...]): trayectoria o nube de puntos en 3D (también [[t, x, y, z], ...] de rk).
    fn points3d(&mut self, args: &[Expr]) -> R {
        if args.is_empty() {
            return Err("Uso: points3d([[x1, y1, z1], [x2, y2, z2], ...]).".into());
        }
        let list = self.ev(&args[0])?;
        let Expr::List(rows) = list else {
            return Err("points3d necesita una lista de puntos [[x, y, z], ...].".into());
        };
        let mut pts = Vec::with_capacity(rows.len());
        for row in rows {
            let Expr::List(v) = row else {
                return Err("Cada punto de points3d tiene que ser una lista [x, y, z].".into());
            };
            let (a, b, c) = match v.len() {
                3 => (&v[0], &v[1], &v[2]),
                // Salida de rk([fx, fy, fz], [x, y, z], ...): [t, x, y, z]
                4 => (&v[1], &v[2], &v[3]),
                _ => return Err("Cada punto de points3d tiene que tener 3 coordenadas [x, y, z] (o 4 [t, x, y, z] de rk).".into()),
            };
            let (Some(x), Some(y), Some(z)) = (numeric::approx(a), numeric::approx(b), numeric::approx(c)) else {
                continue;
            };
            if x.is_finite() && y.is_finite() && z.is_finite() {
                pts.push((x, y, z));
            }
        }
        if pts.is_empty() {
            return Err("No hay puntos numéricos que dibujar en 3D.".into());
        }
        Ok(Expr::Plot(Box::new(PlotSpec {
            curves: vec![Curve::Points3D { pts, joined: true, label: "trayectoria 3D".into() }],
            x0: -1.0,
            x1: 1.0,
            y_range: Some((-1.0, 1.0)),
            title: String::new(),
            x_label: "x".into(),
            y_label: "y".into(),
            legend: true,
            ..PlotSpec::default()
        })))
    }

    fn number(&mut self, e: &Expr) -> Result<f64, String> {
        let v = self.ev(e)?;
        numeric::approx(&v).filter(|x| x.is_finite()).ok_or_else(|| format!("«{}» tiene que ser un número.", text::linear(&v)))
    }

    /// parametric(x(t), y(t), t, t0, t1)
    fn parametric(&mut self, args: &[Expr]) -> R {
        if args.len() < 5 {
            return Err("Uso: parametric(cos(t), sin(t), t, 0, 2*pi).".into());
        }
        let t = sym_name(&args[2], "El parámetro")?;
        let (t0, t1) = (self.number(&args[3])?, self.number(&args[4])?);
        let xe = self.with_unbound(&t, |s| s.ev(&args[0]))?;
        let ye = self.with_unbound(&t, |s| s.ev(&args[1]))?;
        let segs = plot::sample_parametric(&xe, &ye, &t, t0, t1, 400);
        let xs: Vec<f64> = segs.iter().flatten().map(|p| p.0).collect();
        let (lo, hi) = xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| (a.min(x), b.max(x)));
        let (lo, hi) = if lo.is_finite() && hi > lo { (lo - 0.05 * (hi - lo), hi + 0.05 * (hi - lo)) } else { (-1.0, 1.0) };
        let label = format!("({}, {})", text::linear(&xe), text::linear(&ye));
        Ok(Expr::Plot(Box::new(PlotSpec {
            curves: vec![Curve::Parametric { x: xe, y: ye, var: t, t0, t1, label }],
            x0: lo,
            x1: hi,
            y_range: None,
            title: String::new(),
            x_label: "x".into(),
            y_label: "y".into(),
            legend: true,
            ..PlotSpec::default()
        })))
    }

    /// implicit(x^2 + y^2 = 1, x, -2, 2, y, -2, 2)
    fn implicit(&mut self, args: &[Expr]) -> R {
        if args.len() < 7 {
            return Err("Uso: implicit(x^2 + y^2 = 1, x, -2, 2, y, -2, 2).".into());
        }
        let xv = sym_name(&args[1], "La primera variable")?;
        let yv = sym_name(&args[4], "La segunda variable")?;
        let (x0, x1) = (self.number(&args[2])?, self.number(&args[3])?);
        let (y0, y1) = (self.number(&args[5])?, self.number(&args[6])?);
        let e = self.with_unbound(&xv, |s| s.with_unbound(&yv, |s| s.ev(&args[0])))?;
        let f = solve::to_zero(&e);
        Ok(Expr::Plot(Box::new(PlotSpec {
            curves: vec![Curve::Implicit { label: text::linear(&e), expr: f, xvar: xv.clone(), yvar: yv.clone() }],
            x0,
            x1,
            y_range: Some((y0.min(y1), y0.max(y1))),
            title: String::new(),
            x_label: xv,
            y_label: yv,
            legend: true,
            ..PlotSpec::default()
        })))
    }
}

/// Errores que no son fallos sino control (break, return) o que hay que respetar (parar).
/// Letras que son números fijos: como índice van con nombre interno y no se buscan en otro sitio.
fn is_constant_name(k: &str) -> bool {
    matches!(k, "i" | "e" | "pi" | "inf" | "minf" | "und" | "phi" | "gamma_euler" | "catalan")
}

/// Al dar valor a la variable de un desarrollo de Taylor, queda el polinomio: at(taylor(sin(x),
/// x, 0, 3), x = 1) es 5/6. (Si se da valor a otra letra, sigue siendo un desarrollo.)
fn open_series(e: &Expr, pairs: &[(Expr, Expr)]) -> Expr {
    match e {
        Expr::Fun(f, a) if f == "series" && a.len() >= 2 && pairs.iter().any(|(from, _)| *from == a[1]) => a[0].clone(),
        _ => e.map(|x| open_series(x, pairs)),
    }
}

/// ¿Usa `e` una `k` de fuera? La de sum(1/k, k, 1, n), la de un bucle o una local, no lo son.
fn uses_outer(e: &Expr, k: &str) -> bool {
    match e {
        Expr::Sym(s) => s == k,
        Expr::Fun(n, a) => {
            let own = |i: usize| a.get(i).is_some_and(|x| x.is_sym(k));
            let any = |xs: &[Expr]| xs.iter().any(|x| uses_outer(x, k));
            match command_alias(canonical_name(n)) {
                "sum" | "product" | "makelist" | "integrate" | "limit" | "romberg" | "quad_qags" | "find_root" | "plot" if own(1) => any(&a[2..]),
                "loop" if a.len() == 6 && own(0) => any(&a[1..2]),
                "for_in" if a.len() == 3 && own(0) => uses_outer(&a[1], k),
                "lambda" | "block" if matches!(a.first(), Some(Expr::List(l)) if l.iter().any(|x| x.is_sym(k) || matches!(x, Expr::Fun(f, v) if f == "assign" && v.first().is_some_and(|s| s.is_sym(k))))) => false,
                _ => any(a),
            }
        }
        _ => e.operands().into_iter().any(|x| uses_outer(x, k)),
    }
}

/// ¿Lleva mod, floor… de algo con letras? Su valor sale de los números, no de cómo se escribe.
fn steps_on_letters(e: &Expr) -> bool {
    matches!(e, Expr::Fun(n, a) if matches!(n.as_str(), "mod" | "floor" | "ceil" | "round" | "truncate") && a.iter().any(|x| numeric::approx(x).is_none() && !x.symbols().is_empty()))
        || e.operands().into_iter().any(steps_on_letters)
}

/// ¿Decide la condición una igualdad (k = 1, mod(k, 2) # 0) con alguna de esas letras dentro?
/// Con la letra sin valor «k = 1» es falso, y con k valiendo 1, no.
fn decides_equality(c: &Expr, ks: &[String]) -> bool {
    match c {
        Expr::Rel(Rel::Eq | Rel::Ne, ..) => ks.iter().any(|k| !c.free_of_sym(k)),
        _ => c.operands().into_iter().any(|x| decides_equality(x, ks)),
    }
}

fn is_control(e: &str) -> bool {
    e.starts_with('§') || e.starts_with("Cálculo parado") || e.starts_with("El cálculo tarda demasiado")
}

/// El cuerpo de una suma o tabla con el índice cambiado por un nombre interno (para que
/// `i` no sea la unidad imaginaria ni una variable con valor la tape).
fn index_placeholder(body: &Expr, k: &str) -> (Expr, String) {
    // k(k + 1) con k el índice es un producto (si no, quedaba como una función «k» que
    // no cambiaba de nombre con el índice: Σ 1/(k(k+1)) daba ∞/k).
    fn calls(e: &Expr, k: &str) -> Expr {
        match e.map(|u| calls(u, k)) {
            Expr::Fun(n, a) if n == k && a.len() == 1 => Expr::Mul(vec![Expr::sym(k), a[0].clone()]),
            other => other,
        }
    }
    let inner = format!("§{k}");
    (calls(body, k).replace(&Expr::sym(k), &Expr::sym(&inner)), inner)
}

/// Desarrolla y recoge, salvo que crezca mucho: un polinomio de grado 64 desarrollado es
/// enorme y, con decimales, sus términos se anulan entre sí y se pierden todas las cifras.
fn tidy_part(e: Expr) -> Expr {
    let plain = simplify(&e);
    let size = plain.size();
    if size > 600 {
        return plain;
    }
    let full = ratsimp_if_smaller(&simplify(&expand(&e)));
    if full.size() > 150 && full.size() > 2 * size {
        plain
    } else {
        full
    }
}

/// |z|: el de un producto, un cociente o una potencia sale de los de sus partes (sin
/// desarrollarlos) y |e^w| = e^(Re w); lo demás, √(re² + im²).
fn modulus(e: &Expr) -> Expr {
    if e.free_of_sym("i") {
        let (re, im) = re_im(e);
        if !im.is_zero() {
            return simplify::sqrt(add(vec![pow(re, Expr::int(2)), pow(im, Expr::int(2))]));
        }
        return simplify::sqrt(pow(re, Expr::int(2)));
    }
    match e {
        Expr::Mul(v) => mul(v.iter().map(modulus).collect()),
        Expr::Pow(b, w) if b.is_sym("e") => match parts(w) {
            Some((re, _)) => simplify(&simplify::exp(re)),
            None => by_parts(e),
        },
        Expr::Pow(b, n) if n.as_i64().is_some() => pow(modulus(b), (**n).clone()),
        _ => by_parts(e),
    }
}

fn by_parts(e: &Expr) -> Expr {
    let (re, im) = re_im(e);
    let r = simplify::sqrt(add(vec![pow(re, Expr::int(2)), pow(im, Expr::int(2))]));
    if r.size() > 600 {
        r
    } else {
        ratsimp_if_smaller(&r)
    }
}

/// Parte real e imaginaria, con las letras reales: (1 + i)¹⁰, iⁱ, ln(−1), sen(1 + i)…
fn parts(e: &Expr) -> Option<(Expr, Expr)> {
    let zero = || Expr::int(0);
    if e.free_of_sym("i") {
        // √−2, ln(−3)… no son reales.
        let odd = |u: &Expr| numeric::approx(u).is_some_and(|v| v < 0.0);
        let needs = matches!(e, Expr::Fun(n, a) if n == "log" && odd(&a[0])) || matches!(e, Expr::Pow(b, k) if odd(b) && k.as_i64().is_none());
        if !needs {
            return Some((e.clone(), zero()));
        }
    }
    let tidy = tidy_part;
    let polar = |a: &Expr, b: &Expr| -> Option<(Expr, Expr)> {
        // ln|z| y arg z
        let m = simplify(&expand(&add(vec![pow(a.clone(), Expr::int(2)), pow(b.clone(), Expr::int(2))])));
        let (x, y) = (numeric::approx(a)?, numeric::approx(b)?);
        let base = || func("atan", vec![ratsimp(&div(b.clone(), a.clone()))]);
        let arg = if x == 0.0 {
            mul(vec![Expr::frac(if y > 0.0 { 1 } else { -1 }, 2), Expr::pi()])
        } else if x > 0.0 {
            base()
        } else {
            add(vec![base(), mul(vec![Expr::int(if y < 0.0 { -1 } else { 1 }), Expr::pi()])])
        };
        Some((mul(vec![Expr::frac(1, 2), func("log", vec![m])]), simplify(&arg)))
    };
    let expo = |a: &Expr, b: &Expr| {
        let m = simplify(&simplify::exp(a.clone()));
        (tidy(mul(vec![m.clone(), func("cos", vec![b.clone()])])), tidy(mul(vec![m, func("sin", vec![b.clone()])])))
    };
    let times = |p: &(Expr, Expr), q: &(Expr, Expr)| {
        (
            tidy(sub(mul(vec![p.0.clone(), q.0.clone()]), mul(vec![p.1.clone(), q.1.clone()]))),
            tidy(add(vec![mul(vec![p.0.clone(), q.1.clone()]), mul(vec![p.1.clone(), q.0.clone()])])),
        )
    };
    match e {
        Expr::Sym(s) if s == "i" => Some((zero(), Expr::int(1))),
        Expr::Add(v) => {
            let ps = v.iter().map(parts).collect::<Option<Vec<_>>>()?;
            Some((tidy(add(ps.iter().map(|p| p.0.clone()).collect())), tidy(add(ps.into_iter().map(|p| p.1).collect()))))
        }
        Expr::Mul(v) => v.iter().try_fold((Expr::int(1), zero()), |acc, u| Some(times(&acc, &parts(u)?))),
        Expr::Pow(b, k) if b.is_sym("e") => {
            let (a, c) = parts(k)?;
            Some(expo(&a, &c))
        }
        Expr::Pow(b, k) => {
            let z = parts(b)?;
            if let Some(n) = k.as_i64().filter(|n| n.abs() <= 200) {
                let mut r = (Expr::int(1), zero());
                for _ in 0..n.abs() {
                    r = times(&r, &z);
                }
                if n < 0 {
                    let m = tidy(add(vec![pow(r.0.clone(), Expr::int(2)), pow(r.1.clone(), Expr::int(2))]));
                    r = (tidy(div(r.0, m.clone())), tidy(neg(div(r.1, m))));
                }
                return Some(r);
            }
            // z^w = e^(w·ln z)
            let l = polar(&z.0, &z.1)?;
            let w = parts(k)?;
            let q = times(&w, &l);
            Some(expo(&q.0, &q.1))
        }
        Expr::Fun(n, a) if a.len() == 1 => {
            let (x, y) = parts(&a[0])?;
            let f = |n: &str, u: &Expr| func(n, vec![u.clone()]);
            match n.as_str() {
                "log" => polar(&x, &y),
                "sin" => Some((mul(vec![f("sin", &x), f("cosh", &y)]), mul(vec![f("cos", &x), f("sinh", &y)]))),
                "cos" => Some((mul(vec![f("cos", &x), f("cosh", &y)]), neg(mul(vec![f("sin", &x), f("sinh", &y)])))),
                "sinh" => Some((mul(vec![f("sinh", &x), f("cos", &y)]), mul(vec![f("cosh", &x), f("sin", &y)]))),
                "cosh" => Some((mul(vec![f("cosh", &x), f("cos", &y)]), mul(vec![f("sinh", &x), f("sin", &y)]))),
                "abs" if numeric::approx(&x).is_some() || !x.is_num() => Some((simplify(&simplify::sqrt(tidy(add(vec![pow(x, Expr::int(2)), pow(y, Expr::int(2))])))), zero())),
                _ => None,
            }
        }
        _ => None,
    }
}

/// −(a + b) como resultado se escribe −a − b (x = 1 − y, no x = −(y − 1)); dentro de una
/// expresión mayor se deja como está.
fn tidy_sign(e: Expr) -> Expr {
    match e {
        Expr::Mul(ref f) if f.len() == 2 && f[0] == Expr::int(-1) && matches!(f[1], Expr::Add(_)) => {
            let Expr::Add(terms) = &f[1] else { return e };
            add(terms.iter().map(|t| neg(t.clone())).collect())
        }
        Expr::Rel(r, a, b) => Expr::Rel(r, Box::new(tidy_sign(*a)), Box::new(tidy_sign(*b))),
        Expr::List(v) => Expr::List(v.into_iter().map(tidy_sign).collect()),
        other => other,
    }
}

/// `discrete`, `parametric`… escrito tal cual o con comilla ('parametric).
fn is_tag(e: &Expr, name: &str) -> bool {
    e.is_sym(name) || matches!(e, Expr::Fun(f, a) if f == "quote" && a.len() == 1 && a[0].is_sym(name))
}

/// Texto de una opción (cadena o nombre).
fn plain(e: &Expr) -> String {
    match e {
        Expr::Str(s) | Expr::Sym(s) => s.clone(),
        other => text::linear(other),
    }
}

/// Puntos de [discrete, [[x, y], …]] o [discrete, [x…], [y…]].
fn discrete_points(v: &[Expr]) -> Result<Vec<(f64, f64)>, String> {
    let num = |e: &Expr| numeric::approx(e).ok_or_else(|| format!("«{}» no es un número.", text::linear(e)));
    let mut pts = Vec::new();
    match v {
        [Expr::List(p)] => {
            for q in p {
                match q {
                    Expr::List(xy) if xy.len() == 2 => pts.push((num(&xy[0])?, num(&xy[1])?)),
                    _ => return Err("Cada punto es [x, y].".into()),
                }
            }
        }
        [Expr::List(xs), Expr::List(ys)] if xs.len() == ys.len() => {
            for (x, y) in xs.iter().zip(ys) {
                pts.push((num(x)?, num(y)?));
            }
        }
        _ => return Err("Los puntos van así: [discrete, [[x1, y1], [x2, y2], …]].".into()),
    }
    Ok(pts)
}

/// Puntos de datos para interpolar: [[x, y], …] o [y1, y2, …] (x = 1, 2, …).
fn data_points(e: &Expr) -> Result<Vec<(Expr, Expr)>, String> {
    let Expr::List(v) = e else { return Err("Los datos van en una lista: [[x1, y1], [x2, y2], …].".into()) };
    let mut out = Vec::new();
    for (i, p) in v.iter().enumerate() {
        match p {
            Expr::List(xy) if xy.len() == 2 => out.push((xy[0].clone(), xy[1].clone())),
            Expr::List(_) => return Err("Cada punto es [x, y].".into()),
            y => out.push((Expr::int(i as i64 + 1), y.clone())),
        }
    }
    if out.len() < 2 {
        return Err("Hacen falta al menos dos puntos.".into());
    }
    Ok(out)
}

/// bfloat de una expresión (y de cada elemento de una lista o matriz).
fn bfloat_value(e: &Expr, digits: u32) -> Expr {
    match e {
        Expr::List(_) | Expr::Matrix(_) | Expr::Rel(..) => e.map(|x| bfloat_value(x, digits)),
        _ => match crate::bigfloat::bfloat(e, digits) {
            Some(text) => {
                let approx = numeric::approx(e).map(Expr::float).unwrap_or_else(|| numeric::to_float(e));
                Expr::fun("§bigfloat", vec![Expr::Str(text), approx])
            }
            None => numeric::to_float(e),
        },
    }
}

fn has_float(e: &Expr) -> bool {
    matches!(e, Expr::Num(Num::Float(_))) || e.operands().into_iter().any(has_float)
}

fn contains_fun(e: &Expr, names: &[&str]) -> bool {
    matches!(e, Expr::Fun(n, _) if names.contains(&n.as_str())) || e.operands().into_iter().any(|o| contains_fun(o, names))
}

/// Verdad de una condición: booleanos y comparaciones numéricas.
pub fn truth(e: &Expr) -> Option<bool> {
    match e {
        Expr::Bool(b) => Some(*b),
        Expr::Rel(r, a, b) => {
            if *r == Rel::Eq || *r == Rel::Ne {
                // Igualdad: exacta (con decimales, con un margen de redondeo).
                let d = ratsimp(&sub((**a).clone(), (**b).clone()));
                let eq = if d.is_zero() {
                    true
                } else if has_float(&d) {
                    numeric::approx(&d).is_some_and(|v| v.abs() < 1e-12 * (1.0 + numeric::approx(a).unwrap_or(0.0).abs()))
                } else {
                    false
                };
                return Some(if *r == Rel::Eq { eq } else { !eq });
            }
            let (x, y) = (numeric::approx(a)?, numeric::approx(b)?);
            Some(match r {
                Rel::Lt => x < y,
                Rel::Le => x <= y,
                Rel::Gt => x > y,
                _ => x >= y,
            })
        }
        Expr::Fun(n, a) if n == "and" && a.len() == 2 => Some(truth(&a[0])? && truth(&a[1])?),
        Expr::Fun(n, a) if n == "or" && a.len() == 2 => Some(truth(&a[0])? || truth(&a[1])?),
        Expr::Fun(n, a) if n == "not" && a.len() == 1 => Some(!truth(&a[0])?),
        _ => None,
    }
}

/// Variables de opción globales de Maxima (no se convierten a decimal al asignarlas).
fn is_option_var(name: &str) -> bool {
    matches!(name, "numer" | "fpprec" | "fpprintprec" | "ratprint" | "display2d" | "keepfloat")
}

/// Evaluación numérica estilo `numer: true` de Maxima: pasa fracciones no enteras, constantes
/// (`pi`, `e`, `%gamma`) y funciones con argumento constante a decimales, pero conserva los
/// enteros exactos (`2`, `x^2`, `[1, 2]`).
fn apply_numer(e: &Expr) -> Expr {
    match e {
        Expr::Plot(_) | Expr::Str(_) | Expr::Bool(_) => e.clone(),
        Expr::Fun(f, _) if f == "define" || f == "§bigfloat" || f == "§print" => e.clone(),
        Expr::Sym(s) if s == "pi" => Expr::float(std::f64::consts::PI),
        Expr::Sym(s) if s == "e" => Expr::float(std::f64::consts::E),
        Expr::Sym(s) if s == "gamma_euler" || s == "%gamma" || s == "euler_gamma" => Expr::float(std::f64::consts::EULER_GAMMA),
        Expr::Sym(s) if s == "catalan" => Expr::float(crate::especiales::CATALAN),
        Expr::Sym(_) => e.clone(),
        Expr::Num(n) => {
            if n.is_integer() && !n.is_float() {
                e.clone()
            } else {
                Expr::float(n.to_f64())
            }
        }
        Expr::Pow(b, x) => {
            let b = apply_numer(b);
            let x = if x.is_integer() { (**x).clone() } else { apply_numer(x) };
            let r = pow(b, x);
            if r.symbols().is_empty() && r.free_of_sym("i") && !r.as_num().is_some_and(|n| n.is_integer() && !n.is_float()) {
                if let Some(v) = numeric::approx(&r).filter(|v| v.is_finite()) {
                    return Expr::float(v);
                }
            }
            r
        }
        Expr::Add(v) => add(v.iter().map(apply_numer).collect()),
        Expr::Mul(v) => mul(v.iter().map(apply_numer).collect()),
        Expr::Fun(f, a) if f == "integrate" && a.len() == 4 => match numeric::approx(e) {
            Some(v) if v.is_finite() => Expr::float(v),
            _ => e.clone(),
        },
        Expr::Fun(f, a) => {
            let args: Vec<Expr> = a.iter().map(apply_numer).collect();
            let r = func(f, args);
            if is_math_function(f) && r.symbols().is_empty() && r.free_of_sym("i") && !r.as_num().is_some_and(|n| n.is_integer() && !n.is_float()) {
                if let Some(v) = numeric::approx(&r).filter(|v| v.is_finite()) {
                    return Expr::float(v);
                }
            }
            r
        }
        Expr::Rel(r, a, b) => Expr::Rel(*r, Box::new(apply_numer(a)), Box::new(apply_numer(b))),
        Expr::List(v) => Expr::List(v.iter().map(apply_numer).collect()),
        Expr::Matrix(rows) => Expr::Matrix(rows.iter().map(|row| row.iter().map(apply_numer).collect()).collect()),
    }
}

/// Ordena claves de arrays asociativos (por número si lo son, o por orden canónico).
fn compare_keys(a: &[Expr], b: &[Expr]) -> std::cmp::Ordering {
    for (x, y) in a.iter().zip(b) {
        let ord = match (numeric::approx(x), numeric::approx(y)) {
            (Some(vx), Some(vy)) => vx.total_cmp(&vy),
            _ => crate::expr::order(x, y),
        };
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

/// Formatea un texto al estilo `printf` de Maxima / Common Lisp (`~a`, `~s`, `~d`, `~f`, `~e`,
/// `~g`, `~%`, `~t`, `~~`, con ancho y decimales opcionales como `~8,3f` o `~,4f`).
fn format_printf(fmt: &str, args: &[Expr]) -> Result<String, String> {
    let mut out = String::new();
    let chars: Vec<char> = fmt.chars().collect();
    let mut i = 0usize;
    let mut ai = 0usize;
    let take_arg = |ai: &mut usize| -> Result<&Expr, String> {
        let Some(v) = args.get(*ai) else {
            return Err("Faltan argumentos en printf para el formato indicado.".into());
        };
        *ai += 1;
        Ok(v)
    };
    while i < chars.len() {
        if chars[i] != '~' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= chars.len() {
            return Err("Formato de printf incompleto al final de «~».".into());
        }
        // Lee parámetros numéricos opcionales separados por coma: [ancho][,decimales]
        let mut params: Vec<Option<usize>> = Vec::new();
        let mut reading_params = false;
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ',') {
            reading_params = true;
            if chars[i] == ',' {
                if params.is_empty() {
                    params.push(None);
                }
                i += 1;
                if i < chars.len() && chars[i].is_ascii_digit() {
                    let start = i;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    let n: usize = chars[start..i].iter().collect::<String>().parse().unwrap_or(0);
                    params.push(Some(n));
                } else {
                    params.push(None);
                }
            } else {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let n: usize = chars[start..i].iter().collect::<String>().parse().unwrap_or(0);
                params.push(Some(n));
            }
        }
        let _ = reading_params;
        if i >= chars.len() {
            return Err("Formato de printf incompleto después de «~».".into());
        }
        let dir = chars[i].to_ascii_lowercase();
        i += 1;
        let width = params.first().copied().flatten();
        let prec = params.get(1).copied().flatten();
        let pad = |s: String, w: Option<usize>| -> String {
            match w {
                Some(w) if s.chars().count() < w => format!("{}{s}", " ".repeat(w - s.chars().count())),
                _ => s,
            }
        };
        match dir {
            '%' => {
                let n = width.unwrap_or(1).min(50);
                for _ in 0..n {
                    out.push('\n');
                }
            }
            '~' => {
                let n = width.unwrap_or(1).min(50);
                for _ in 0..n {
                    out.push('~');
                }
            }
            't' => {
                if let Some(col) = width {
                    let cur = out.rsplit('\n').next().map(|l| l.chars().count()).unwrap_or(0);
                    if cur < col {
                        out.push_str(&" ".repeat(col - cur));
                    } else {
                        out.push(' ');
                    }
                } else {
                    out.push('\t');
                }
            }
            'a' | 'm' => {
                let v = take_arg(&mut ai)?;
                let s = match v {
                    Expr::Str(s) => s.clone(),
                    other => text::linear(other),
                };
                out.push_str(&pad(s, width));
            }
            's' => {
                let v = take_arg(&mut ai)?;
                let s = match v {
                    Expr::Str(s) => format!("\"{s}\""),
                    other => text::linear(other),
                };
                out.push_str(&pad(s, width));
            }
            'd' => {
                let v = take_arg(&mut ai)?;
                let k = v
                    .as_i64()
                    .or_else(|| numeric::approx(v).filter(|x| x.is_finite()).map(|x| x.round() as i64))
                    .ok_or_else(|| format!("~d espera un número, pero recibió «{}».", text::linear(v)))?;
                out.push_str(&pad(k.to_string(), width));
            }
            'f' => {
                let v = take_arg(&mut ai)?;
                let x = numeric::approx(v).filter(|x| x.is_finite()).ok_or_else(|| format!("~f espera un número, pero recibió «{}».", text::linear(v)))?;
                let s = match prec {
                    Some(p) => format!("{x:.*}", p.min(16)),
                    None => crate::num::format_float(x),
                };
                out.push_str(&pad(s, width));
            }
            'e' => {
                let v = take_arg(&mut ai)?;
                let x = numeric::approx(v).filter(|x| x.is_finite()).ok_or_else(|| format!("~e espera un número, pero recibió «{}».", text::linear(v)))?;
                let s = match prec {
                    Some(p) => format!("{x:.*e}", p.min(16)),
                    None => format!("{x:e}"),
                };
                out.push_str(&pad(s, width));
            }
            'g' => {
                let v = take_arg(&mut ai)?;
                let s = match numeric::approx(v).filter(|x| x.is_finite()) {
                    Some(x) => match prec {
                        Some(p) => format!("{x:.*}", p.min(16)),
                        None => crate::num::format_float(x),
                    },
                    None => text::linear(v),
                };
                out.push_str(&pad(s, width));
            }
            other => return Err(format!("Directiva «~{other}» no reconocida en printf (usa ~a, ~d, ~f, ~e, ~%, ~t o ~~).")),
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sign {
    Pos,
    NonNeg,
    Neg,
    NonPos,
}

impl Session {
    /// Signo deducible de `e` con las suposiciones activas de `assume(...)`.
    fn known_sign(&self, e: &Expr) -> Option<Sign> {
        if let Some(v) = numeric::approx(e).filter(|v| v.is_finite()) {
            if v > 0.0 {
                return Some(Sign::Pos);
            }
            if v < 0.0 {
                return Some(Sign::Neg);
            }
            return Some(Sign::NonNeg);
        }
        // Comprueba directamente contra las relaciones asumidas (incluyendo `u - c > 0` y `c < u`).
        for cond in &self.assumptions {
            let Expr::Rel(r, l, ri) = cond else { continue };
            // Una suposición sobre letras que no están aquí no dice nada (y restar cuesta).
            if cond.symbols().iter().any(|s| e.free_of_sym(s)) {
                continue;
            }
            let diff_c = ratsimp(&sub((**l).clone(), (**ri).clone()));
            let diff_e = ratsimp(e);
            if diff_e == diff_c {
                return match r {
                    Rel::Gt => Some(Sign::Pos),
                    Rel::Ge => Some(Sign::NonNeg),
                    Rel::Lt => Some(Sign::Neg),
                    Rel::Le => Some(Sign::NonPos),
                    _ => None,
                };
            }
            if diff_e == ratsimp(&neg(diff_c.clone())) {
                return match r {
                    Rel::Gt => Some(Sign::Neg),
                    Rel::Ge => Some(Sign::NonPos),
                    Rel::Lt => Some(Sign::Pos),
                    Rel::Le => Some(Sign::NonNeg),
                    _ => None,
                };
            }
            // Si asumimos `e > c` (con c >= 0), entonces `e` es positivo (y simétrico para < c con c <= 0).
            let delta = ratsimp(&sub(diff_e.clone(), diff_c.clone()));
            if let Some(dv) = numeric::approx(&delta).filter(|v| v.is_finite()) {
                match r {
                    Rel::Gt if dv >= 0.0 => return Some(Sign::Pos),
                    Rel::Ge if dv > 0.0 => return Some(Sign::Pos),
                    Rel::Ge if dv == 0.0 => return Some(Sign::NonNeg),
                    Rel::Lt if dv <= 0.0 => return Some(Sign::Neg),
                    Rel::Le if dv < 0.0 => return Some(Sign::Neg),
                    Rel::Le if dv == 0.0 => return Some(Sign::NonPos),
                    _ => {}
                }
            }
            let sum_d = ratsimp(&add(vec![diff_e, diff_c]));
            if let Some(sv) = numeric::approx(&sum_d).filter(|v| v.is_finite()) {
                match r {
                    Rel::Lt if sv >= 0.0 => return Some(Sign::Pos),
                    Rel::Le if sv > 0.0 => return Some(Sign::Pos),
                    Rel::Le if sv == 0.0 => return Some(Sign::NonNeg),
                    Rel::Gt if sv <= 0.0 => return Some(Sign::Neg),
                    Rel::Ge if sv < 0.0 => return Some(Sign::Neg),
                    Rel::Ge if sv == 0.0 => return Some(Sign::NonPos),
                    _ => {}
                }
            }
        }
        match e {
            Expr::Add(ts) => {
                let signs: Vec<Sign> = ts.iter().map(|t| self.known_sign(t)).collect::<Option<_>>()?;
                if signs.iter().all(|s| matches!(s, Sign::Pos | Sign::NonNeg)) {
                    return Some(if signs.contains(&Sign::Pos) { Sign::Pos } else { Sign::NonNeg });
                }
                if signs.iter().all(|s| matches!(s, Sign::Neg | Sign::NonPos)) {
                    return Some(if signs.contains(&Sign::Neg) { Sign::Neg } else { Sign::NonPos });
                }
                None
            }
            Expr::Mul(fs) => {
                let mut sign = Sign::Pos;
                for f in fs {
                    let s = self.known_sign(f)?;
                    sign = match (sign, s) {
                        (Sign::Pos, x) | (x, Sign::Pos) => x,
                        (Sign::Neg, Sign::Neg) => Sign::Pos,
                        (Sign::Neg, Sign::NonNeg) | (Sign::NonNeg, Sign::Neg) => Sign::NonPos,
                        (Sign::Neg, Sign::NonPos) | (Sign::NonPos, Sign::Neg) => Sign::NonNeg,
                        (Sign::NonNeg, Sign::NonNeg) | (Sign::NonPos, Sign::NonPos) => Sign::NonNeg,
                        (Sign::NonNeg, Sign::NonPos) | (Sign::NonPos, Sign::NonNeg) => Sign::NonPos,
                    };
                }
                Some(sign)
            }
            Expr::Pow(b, k) => {
                if let Some(ki) = k.as_i64() {
                    if ki % 2 == 0 {
                        return Some(match self.known_sign(b) {
                            Some(Sign::Pos | Sign::Neg) => Sign::Pos,
                            _ => Sign::NonNeg,
                        });
                    }
                    return self.known_sign(b);
                }
                if matches!(self.known_sign(b), Some(Sign::Pos)) {
                    return Some(Sign::Pos);
                }
                None
            }
            Expr::Fun(n, a) if n == "exp" && a.len() == 1 => Some(Sign::Pos),
            Expr::Fun(n, a) if n == "abs" && a.len() == 1 => Some(match self.known_sign(&a[0]) {
                Some(Sign::Pos | Sign::Neg) => Sign::Pos,
                _ => Sign::NonNeg,
            }),
            _ => None,
        }
    }

    /// Simplifica `abs`, `signum`, `sign` y raíces de productos con cuadrados usando `assume(...)`.
    fn apply_assumptions(&self, e: Expr) -> Expr {
        let mapped = e.map(|u| self.apply_assumptions(u.clone()));
        match &mapped {
            Expr::Fun(n, a) if n == "abs" && a.len() == 1 => match self.known_sign(&a[0]) {
                Some(Sign::Pos | Sign::NonNeg) => a[0].clone(),
                Some(Sign::Neg | Sign::NonPos) => neg(a[0].clone()),
                None => mapped,
            },
            Expr::Fun(n, a) if (n == "signum" || n == "sign") && a.len() == 1 => match self.known_sign(&a[0]) {
                Some(Sign::Pos) => Expr::int(1),
                Some(Sign::Neg) => Expr::int(-1),
                _ => mapped,
            },
            Expr::Pow(b, p) if matches!(p.as_num().and_then(|n| n.as_rational()), Some(r) if *r == num_rational::BigRational::new(1.into(), 2.into())) => {
                if let Expr::Mul(fs) = &**b {
                    let mut out = Vec::new();
                    let mut rest = Vec::new();
                    for f in fs {
                        if let Expr::Pow(u, k) = f {
                            if let Some(ki) = k.as_i64().filter(|&k| k >= 2 && k % 2 == 0) {
                                let base = self.apply_assumptions(func("abs", vec![(**u).clone()]));
                                out.push(pow(base, Expr::int(ki / 2)));
                                continue;
                            }
                        }
                        rest.push(f.clone());
                    }
                    if !out.is_empty() {
                        if !rest.is_empty() {
                            out.push(pow(mul(rest), (**p).clone()));
                        }
                        return mul(out);
                    }
                }
                mapped
            }
            _ => mapped,
        }
    }

    /// Evalúa una condición consultando `truth` y, si queda indeterminada, las suposiciones de `assume`.
    fn truth_with_assumptions(&self, e: &Expr) -> Option<bool> {
        match e {
            Expr::Fun(n, a) if n == "and" && a.len() == 2 => Some(self.truth_with_assumptions(&a[0])? && self.truth_with_assumptions(&a[1])?),
            Expr::Fun(n, a) if n == "or" && a.len() == 2 => Some(self.truth_with_assumptions(&a[0])? || self.truth_with_assumptions(&a[1])?),
            Expr::Fun(n, a) if n == "not" && a.len() == 1 => Some(!self.truth_with_assumptions(&a[0])?),
            Expr::Rel(r, a, b) => {
                // «mod(floor(x), 2) = 0» con x en letra no es falso: depende de x (una onda
                // cuadrada dibujada así salía plana).
                if matches!(r, Rel::Eq | Rel::Ne) && [a, b].iter().any(|u| steps_on_letters(u)) && !ratsimp(&sub((**a).clone(), (**b).clone())).is_zero() {
                    return None;
                }
                if let Some(res) = truth(e) {
                    // Para Eq/Ne con letras sin valor, `truth` devuelve false para x = 0 si no son idénticos;
                    // si hay suposiciones, `x > 0` implica `x != 0`, pero si no sabemos nada de x, no forzamos.
                    if !matches!(r, Rel::Eq | Rel::Ne) || (a.symbols().is_empty() && b.symbols().is_empty()) || res == (*r == Rel::Eq) {
                        return Some(res);
                    }
                    if let Some(s) = self.known_sign(&sub((**a).clone(), (**b).clone())) {
                        return match (r, s) {
                            (Rel::Eq, Sign::Pos | Sign::Neg) => Some(false),
                            (Rel::Ne, Sign::Pos | Sign::Neg) => Some(true),
                            _ => None,
                        };
                    }
                    return Some(res);
                }
                let s = self.known_sign(&sub((**a).clone(), (**b).clone()))?;
                match (r, s) {
                    (Rel::Gt, Sign::Pos) | (Rel::Ge, Sign::Pos | Sign::NonNeg) | (Rel::Lt, Sign::Neg) | (Rel::Le, Sign::Neg | Sign::NonPos) => Some(true),
                    (Rel::Gt, Sign::Neg | Sign::NonPos) | (Rel::Ge, Sign::Neg) | (Rel::Lt, Sign::Pos | Sign::NonNeg) | (Rel::Le, Sign::Pos) => Some(false),
                    _ => None,
                }
            }
            _ => truth(e),
        }
    }
}

/// log de un número racional, en primos: log(8) = 3·log(2), log(3/4) = log(3) − 2·log(2).
fn log_primes(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) if n == "log" && a.len() == 1 => {
            if let Some(rat) = a[0].as_num().filter(|r| !r.is_float() && r.is_positive()).and_then(|r| r.as_rational().cloned()) {
                let mut parts = Vec::new();
                for (sign, k) in [(1i64, rat.numer().clone()), (-1, rat.denom().clone())] {
                    for (p, m) in crate::num::factor_integer(&k) {
                        parts.push(mul(vec![Expr::int(sign * m as i64), Expr::fun("log", vec![Expr::Num(Num::big(p))])]));
                    }
                }
                if !parts.is_empty() {
                    return add(parts);
                }
            }
            e.clone()
        }
        _ => e.map(log_primes),
    }
}

/// c·log(a) + d·log(b) + … = log(a^c·b^d·…) con c, d racionales.
pub fn logcontract(e: &Expr) -> Expr {
    let Expr::Add(terms) = e else { return e.map(logcontract) };
    let mut inside = Vec::new();
    let mut rest = Vec::new();
    for t in terms {
        let (c, u) = match t {
            Expr::Fun(n, a) if n == "log" && a.len() == 1 => (Expr::int(1), a[0].clone()),
            Expr::Mul(f) => {
                let logs: Vec<&Expr> = f.iter().filter(|x| matches!(x, Expr::Fun(n, a) if n == "log" && a.len() == 1)).collect();
                let others: Vec<Expr> = f.iter().filter(|x| !matches!(x, Expr::Fun(n, a) if n == "log" && a.len() == 1)).cloned().collect();
                match (logs.as_slice(), others.as_slice()) {
                    ([Expr::Fun(_, a)], [c]) if c.as_num().is_some_and(|n| !n.is_float()) => (c.clone(), a[0].clone()),
                    _ => {
                        rest.push(t.clone());
                        continue;
                    }
                }
            }
            _ => {
                rest.push(t.clone());
                continue;
            }
        };
        inside.push(pow(u, c));
    }
    if inside.len() < 2 {
        return e.clone();
    }
    rest.push(Expr::fun("log", vec![ratsimp(&mul(inside))]));
    simplify(&add(rest))
}

fn as_matrix(e: &Expr) -> Result<matrix::M, String> {
    match e {
        Expr::Matrix(m) => Ok(m.clone()),
        _ => Err("Esto necesita una matriz: escribe matrix([1, 2], [3, 4]).".into()),
    }
}

fn index(e: &Expr, idx: &[Expr]) -> R {
    let get = |n: &Expr, len: usize| -> Result<usize, String> {
        let k = n.as_i64().ok_or("El índice tiene que ser un número entero.")?;
        if k < 1 || k as usize > len {
            return Err(format!("El índice {k} se sale (hay {len} elementos; se empieza a contar en 1)."));
        }
        Ok(k as usize - 1)
    };
    match (e, idx) {
        (Expr::List(v), [i]) => Ok(v[get(i, v.len())?].clone()),
        (Expr::Matrix(m), [i]) => Ok(Expr::List(m[get(i, m.len())?].clone())),
        (Expr::Matrix(m), [i, j]) => {
            let r = &m[get(i, m.len())?];
            Ok(r[get(j, r.len())?].clone())
        }
        (Expr::Sym(s), _) => Ok(Expr::Fun("index".into(), std::iter::once(Expr::sym(s)).chain(idx.iter().cloned()).collect())),
        _ => Err("Solo se pueden usar corchetes con listas y matrices.".into()),
    }
}

fn points(a: &[Expr]) -> R {
    let mut pts = Vec::new();
    match a {
        [Expr::List(v)] => {
            for p in v {
                let Expr::List(q) = p else { return Err("points([[x1, y1], [x2, y2], …]).".into()) };
                if q.len() != 2 {
                    return Err("Cada punto es [x, y].".into());
                }
                pts.push((numeric::approx(&q[0]).ok_or("Las coordenadas tienen que ser números.")?, numeric::approx(&q[1]).ok_or("Las coordenadas tienen que ser números.")?));
            }
        }
        [Expr::List(xs), Expr::List(ys)] if xs.len() == ys.len() => {
            for (x, y) in xs.iter().zip(ys) {
                pts.push((numeric::approx(x).ok_or("Las coordenadas tienen que ser números.")?, numeric::approx(y).ok_or("Las coordenadas tienen que ser números.")?));
            }
        }
        _ => return Err("Uso: points([[1, 2], [3, 4]]) o points([x1, x2…], [y1, y2…]).".into()),
    }
    if pts.is_empty() {
        return Err("No hay puntos que dibujar.".into());
    }
    let (lo, hi) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let pad = if hi > lo { 0.08 * (hi - lo) } else { 1.0 };
    Ok(Expr::Plot(Box::new(PlotSpec {
        curves: vec![Curve::Points { pts, joined: false, markers: true, label: "puntos".into() }],
        x0: lo - pad,
        x1: hi + pad,
        y_range: None,
        title: String::new(),
        x_label: "x".into(),
        y_label: "y".into(),
        legend: true,
        ..PlotSpec::default()
    })))
}

// ---------------------------------------------------------------------------
// Operaciones con listas, matrices y ecuaciones
// ---------------------------------------------------------------------------

fn compound(e: &Expr) -> bool {
    matches!(e, Expr::List(_) | Expr::Matrix(_) | Expr::Rel(..))
}

pub fn add_values(items: Vec<Expr>) -> R {
    if !items.iter().any(compound) {
        return Ok(add(items));
    }
    let mut it = items.into_iter();
    let mut acc = it.next().unwrap_or(Expr::int(0));
    for x in it {
        acc = add_pair(acc, x)?;
    }
    Ok(acc)
}

fn add_pair(a: Expr, b: Expr) -> R {
    match (a, b) {
        (Expr::Matrix(p), Expr::Matrix(q)) => Ok(Expr::Matrix(matrix::add_m(&p, &q)?)),
        (Expr::Matrix(p), s) | (s, Expr::Matrix(p)) => Ok(Expr::Matrix(p.into_iter().map(|r| r.into_iter().map(|x| add(vec![x, s.clone()])).collect()).collect())),
        (Expr::List(p), Expr::List(q)) => {
            if p.len() != q.len() {
                return Err(format!("No se pueden sumar listas de {} y {} elementos.", p.len(), q.len()));
            }
            Ok(Expr::List(p.into_iter().zip(q).map(|(x, y)| add_pair(x, y)).collect::<Result<_, _>>()?))
        }
        (Expr::List(p), s) | (s, Expr::List(p)) => Ok(Expr::List(p.into_iter().map(|x| add_pair(x, s.clone())).collect::<Result<_, _>>()?)),
        (Expr::Rel(r, l1, r1), Expr::Rel(_, l2, r2)) => Ok(Expr::Rel(r, Box::new(add(vec![*l1, *l2])), Box::new(add(vec![*r1, *r2])))),
        (Expr::Rel(r, l, rr), s) | (s, Expr::Rel(r, l, rr)) => Ok(Expr::Rel(r, Box::new(add(vec![*l, s.clone()])), Box::new(add(vec![*rr, s])))),
        (x, y) => Ok(add(vec![x, y])),
    }
}

pub fn mul_values(items: Vec<Expr>) -> R {
    if !items.iter().any(compound) {
        return Ok(mul(items));
    }
    let mut it = items.into_iter();
    let mut acc = it.next().unwrap_or(Expr::int(1));
    for x in it {
        acc = mul_pair(acc, x, false)?;
    }
    Ok(acc)
}

/// Producto de dos valores; `dot` es el producto «.» de Maxima (matricial también con
/// listas).
fn mul_pair(a: Expr, b: Expr, dot: bool) -> R {
    match (a, b) {
        (Expr::Matrix(p), Expr::Matrix(q)) => Ok(Expr::Matrix(matrix::matmul(&p, &q)?)),
        (Expr::Matrix(p), Expr::List(v)) if dot || p.first().is_some_and(|r| r.len() == v.len()) => {
            let col: matrix::M = v.into_iter().map(|x| vec![x]).collect();
            let r = matrix::matmul(&p, &col)?;
            Ok(Expr::List(r.into_iter().map(|mut row| row.remove(0)).collect()))
        }
        (Expr::Matrix(p), s) | (s, Expr::Matrix(p)) => Ok(Expr::Matrix(matrix::scale(&p, &s))),
        (Expr::List(p), Expr::List(q)) => {
            if p.len() != q.len() {
                return Err(format!("No se pueden multiplicar listas de {} y {} elementos.", p.len(), q.len()));
            }
            Ok(Expr::List(p.into_iter().zip(q).map(|(x, y)| mul_pair(x, y, false)).collect::<Result<_, _>>()?))
        }
        (Expr::List(p), s) => Ok(Expr::List(p.into_iter().map(|x| mul_pair(x, s.clone(), false)).collect::<Result<_, _>>()?)),
        (s, Expr::List(p)) => Ok(Expr::List(p.into_iter().map(|x| mul_pair(s.clone(), x, false)).collect::<Result<_, _>>()?)),
        (Expr::Rel(r, l, rr), s) | (s, Expr::Rel(r, l, rr)) => Ok(Expr::Rel(r, Box::new(mul(vec![*l, s.clone()])), Box::new(mul(vec![*rr, s])))),
        (x, y) => Ok(mul(vec![x, y])),
    }
}

pub fn pow_values(b: Expr, n: Expr) -> R {
    match b {
        Expr::Matrix(m) => {
            let k = n.as_i64().ok_or("Una matriz solo se puede elevar a un número entero.")?;
            Ok(Expr::Matrix(matrix::power(&m, k)?))
        }
        Expr::List(v) => Ok(Expr::List(v.into_iter().map(|x| pow_values(x, n.clone())).collect::<Result<_, _>>()?)),
        Expr::Rel(r, l, rr) => Ok(Expr::Rel(r, Box::new(pow(*l, n.clone())), Box::new(pow(*rr, n)))),
        other => Ok(pow(other, n)),
    }
}

/// Autovalores repetidos según su multiplicidad en el polinomio característico.
fn eigen_with_multiplicity(p: &Expr, vals: Vec<Expr>) -> Vec<Expr> {
    let l = Expr::sym("lambda");
    let mut out = Vec::new();
    for v in vals {
        let mut q = p.clone();
        let mut m = 0;
        while m < 20 {
            let at = simplify::subst(&q, &l, &v);
            if !at.is_zero() && !numeric::approx(&at).is_some_and(|x| x.abs() < 1e-9) {
                break;
            }
            m += 1;
            q = calculus::diff(&q, &l);
        }
        for _ in 0..m.max(1) {
            out.push(v.clone());
        }
    }
    out
}

/// Base del núcleo de una matriz (vectores columna como listas).
fn nullspace(m: &matrix::M) -> Vec<Vec<Expr>> {
    matrix::kernel(m)
}

/// Elige la forma más corta entre la expresión, `ratsimp` y `trigsimp`.
pub fn simplest(e: &Expr) -> Expr {
    let cands = [e.clone(), ratsimp(e), trigsimp(e), factor(e)];
    cands.into_iter().min_by_key(|c| c.size()).unwrap_or_else(|| e.clone())
}

/// sin² + cos² = 1, cosh² − sinh² = 1 y parecidas: prueba a cambiar cada cuadrado y se queda
/// con la forma más corta.
pub fn trigsimp(e: &Expr) -> Expr {
    let e_hyp = expand_tanh(e);
    let mut cands = vec![
        ratsimp(e),
        ratsimp(&swap_squares(e, "sin", "cos")),
        ratsimp(&swap_squares(e, "cos", "sin")),
    ];
    if contains_fun(e, &["sinh", "cosh", "tanh"]) {
        cands.push(ratsimp(&e_hyp));
        cands.push(ratsimp(&swap_hyp_squares(&e_hyp, "sinh", "cosh")));
        cands.push(ratsimp(&swap_hyp_squares(&e_hyp, "cosh", "sinh")));
    }
    // Con ángulos múltiplos unos de otros, en función del más pequeño: (1 − cos 2x)/sen 2x = tan x.
    let wide = trigexpand(e);
    if wide != *e && wide.size() < 400 {
        for g in [&wide, &swap_squares(&wide, "sin", "cos"), &swap_squares(&wide, "cos", "sin")] {
            cands.push(ratsimp(g));
        }
    }
    cands.into_iter().min_by_key(|x| x.size()).unwrap_or_else(|| e.clone())
}

/// Quita del denominador las raíces cuadradas de números: 1/(√2 + √3) = √3 − √2.
pub fn rationalize(e: &Expr) -> Expr {
    let (mut n, mut d) = num_den(&together(e));
    for _ in 0..4 {
        fn root(e: &Expr) -> Option<Expr> {
            match e {
                Expr::Pow(b, k) if b.is_num() && **k == Expr::frac(1, 2) => Some((**b).clone()),
                Expr::Add(v) | Expr::Mul(v) => v.iter().find_map(root),
                _ => None,
            }
        }
        let Some(r) = root(&d) else { break };
        let s = simplify::sqrt(r);
        let conj = simplify(&d.replace(&s, &neg(s.clone())));
        if conj == d {
            break;
        }
        n = expand(&mul(vec![n, conj.clone()]));
        d = expand(&mul(vec![d, conj]));
    }
    let r = ratsimp(&div(n, d));
    if r.size() <= e.size() + 10 { r } else { e.clone() }
}

fn expand_tanh(e: &Expr) -> Expr {
    match e {
        Expr::Fun(f, a) if f == "tanh" && a.len() == 1 => {
            let u = expand_tanh(&a[0]);
            div(func("sinh", vec![u.clone()]), func("cosh", vec![u]))
        }
        Expr::Num(_) | Expr::Sym(_) => e.clone(),
        _ => simplify(&e.map(expand_tanh)),
    }
}

fn swap_hyp_squares(e: &Expr, from: &str, to: &str) -> Expr {
    match e {
        Expr::Pow(b, n) => {
            if let (Expr::Fun(f, a), Some(k)) = (&**b, n.as_i64()) {
                if f == from && k >= 2 && k % 2 == 0 {
                    let other = pow(func(to, a.clone()), Expr::int(2));
                    let repl = if from == "sinh" { sub(other, Expr::int(1)) } else { add(vec![other, Expr::int(1)]) };
                    return pow(repl, Expr::int(k / 2));
                }
            }
            simplify(&e.map(|x| swap_hyp_squares(x, from, to)))
        }
        Expr::Num(_) | Expr::Sym(_) => e.clone(),
        _ => simplify(&e.map(|x| swap_hyp_squares(x, from, to))),
    }
}

fn swap_squares(e: &Expr, from: &str, to: &str) -> Expr {
    match e {
        Expr::Pow(b, n) => {
            if let (Expr::Fun(f, a), Some(k)) = (&**b, n.as_i64()) {
                if f == from && k >= 2 && k % 2 == 0 {
                    let other = pow(func(to, a.clone()), Expr::int(2));
                    return pow(sub(Expr::int(1), other), Expr::int(k / 2));
                }
            }
            simplify(&e.map(|x| swap_squares(x, from, to)))
        }
        Expr::Num(_) | Expr::Sym(_) => e.clone(),
        _ => simplify(&e.map(|x| swap_squares(x, from, to))),
    }
}

/// sin(a + b), cos(2x)… desarrollados.
pub fn trigexpand(e: &Expr) -> Expr {
    let e = e.map(trigexpand);
    if let Expr::Fun(f, a) = &e {
        if (f == "sin" || f == "cos") && a.len() == 1 {
            let u = &a[0];
            let split = match u {
                Expr::Add(t) if t.len() >= 2 => Some((t[0].clone(), add(t[1..].to_vec()))),
                Expr::Mul(fs) => match fs.first().and_then(|c| c.as_i64()) {
                    Some(k) if (2..=12).contains(&k) => {
                        let rest = mul(fs[1..].to_vec());
                        Some((mul(vec![Expr::int(k - 1), rest.clone()]), rest))
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some((p, q)) = split {
                let (sp, cp) = (trigexpand(&simplify::sin(p.clone())), trigexpand(&simplify::cos(p)));
                let (sq, cq) = (trigexpand(&simplify::sin(q.clone())), trigexpand(&simplify::cos(q)));
                return expand(&if f == "sin" {
                    add(vec![mul(vec![sp, cq]), mul(vec![cp, sq])])
                } else {
                    sub(mul(vec![cp, cq]), mul(vec![sp, sq]))
                });
            }
        }
    }
    e
}

/// Parte real e imaginaria (expresiones con la i).
pub fn re_im(e: &Expr) -> (Expr, Expr) {
    // Lo muy largo, tal como sale: juntarlo para separarlo otra vez lo desarrollaría.
    if let Some((re, im)) = parts(e).filter(|(re, im)| re.size() + im.size() > 300) {
        return (re, im);
    }
    let r = rectform(e);
    let i = Expr::sym("i");
    match poly::coeffs(&r, &i) {
        Some(c) if c.len() <= 2 => (c[0].clone(), c.get(1).cloned().unwrap_or(Expr::int(0))),
        _ => (r, Expr::int(0)),
    }
}

/// Forma binómica a + b·i (multiplica por el conjugado del denominador).
pub fn rectform(e: &Expr) -> Expr {
    let i = Expr::sym("i");
    if let Some((re, im)) = parts(e) {
        return add(vec![re, mul(vec![im, i])]);
    }
    let (n, d) = num_den(&together(e));
    if d.free_of(&i) {
        return expand(e);
    }
    let conj = simplify(&d.replace(&i, &neg(i.clone())));
    let num = expand(&mul(vec![n, conj.clone()]));
    let den = expand(&mul(vec![d, conj]));
    expand(&div(num, den))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Session, src: &str) -> Expr {
        let r = s.eval_cell(src);
        if let Some(e) = r.error {
            panic!("{src}: {}", e.msg);
        }
        r.outputs.last().map(|o| o.value.clone()).unwrap_or(Expr::int(0))
    }

    fn same(a: &Expr, b: &str) -> bool {
        let b = simplify(&parse::parse_expr(b).unwrap());
        poly::same(a, &b)
    }

    /// Los fallos de la sonda de la octava tanda (antes del lanzamiento).
    #[test]
    fn fallos_de_la_octava_tanda() {
        let lin = |src: &str| text::linear(&run(&mut Session::new(), src));
        let fails = |src: &str| Session::new().eval_cell(src).error.is_some();
        // pi (2k − 1) se leía como la función pi(2k − 1).
        assert_eq!(lin("pi (3)"), "3*pi");
        assert_eq!(lin("4/(pi (2*3 - 1))"), "4/(5*pi)");
        assert_eq!(lin("%e (2)"), "2*e");
        // sign de una expresión sin variables se quedaba sin calcular.
        assert_eq!(lin("signum(sin(2))"), "1");
        assert_eq!(lin("sign(3 - pi)"), "-1");
        assert_eq!(lin("sign(x)"), "sign(x)");
        // makelist con una suma o un límite que solo salen con el índice hecho número.
        assert_eq!(lin("makelist(sum(1/k^2, k, 1, m), m, 1, 3)"), "[1, 5/4, 49/36]");
        assert!(Session::new().eval_cell("makelist(sum(1/k^2, k, 1, m), m, 1, 3)").outputs.iter().all(|o| o.note.is_none()));
        assert_eq!(lin("makelist(limit(x^m/(x + 1)^m, x, inf), m, 1, 2)"), "[1, 1]");
        // Lo que el banco de problemas dejaba sin resolver.
        assert_eq!(lin("integrate(1/(x*sqrt(x^2 - 1)), x)"), "atan(sqrt(x^2 - 1))");
        assert_eq!(lin("integrate(x^3/sqrt(x^2 + 1), x)"), "(x^2 + 1)^(3/2)/3 - sqrt(x^2 + 1)");
        assert_eq!(lin("integrate(cos(log(x)), x)"), "((cos(log(x)) + sin(log(x)))*x)/2");
        assert_eq!(lin("integrate(1/(sin(x)*cos(x)), x)"), "log(abs(tan(x)))");
        assert_eq!(lin("integrate(1/cos(x)^4, x)"), "tan(x)^3/3 + tan(x)");
        assert_eq!(lin("integrate(sin(x)/x, x, 0, 1)"), "Si(1)");
        assert_eq!(lin("integrate(sin(2*x)/x, x)"), "Si(2*x)");
        assert_eq!(lin("diff(Si(x), x)"), "sin(x)/x");
        assert_eq!(lin("Si(0)"), "0");
        assert_eq!(lin("limit(Si(x), x, inf)"), "pi/2");
        assert!((crate::numeric::sine_integral(1.0) - 0.946_083_070_367_183).abs() < 1e-14);
        assert!((crate::numeric::sine_integral(20.0) - 1.548_241_701_043_44).abs() < 1e-12);
        assert_eq!(lin("sum(1/k^3, k, 1, inf)"), "zeta(3)");
        assert_eq!(lin("sum(1/k^5, k, 2, inf)"), "zeta(5) - 1");
        assert_eq!(lin("zeta(2)"), "pi^2/6");
        assert!((crate::numeric::zeta(3.0) - 1.202_056_903_159_594).abs() < 1e-13);
        assert_eq!(lin("sum(k^2/k!, k, 0, inf)"), "2*e");
        assert_eq!(lin("sum(k^3*2^k/k!, k, 0, inf)"), "22*e^2");
        assert_eq!(lin("sum((k^2 + 1)/k!, k, 2, inf)"), "3*e - 3");
        // Infinitos: ∞ − ∞ daba 0, ∞/∞ daba 1 y 0·∞ daba 0.
        for src in ["inf - inf", "inf + minf", "inf/inf", "0*inf", "inf^0", "1^inf"] {
            assert_eq!(lin(src), "und", "{src}");
        }
        for (src, r) in [("inf + inf", "inf"), ("inf - 5", "inf"), ("-3*inf", "minf"), ("1/inf", "0"), ("minf^3", "minf"), ("e^minf", "0"), ("(1/2)^inf", "0"), ("2^inf", "inf"), ("log(inf)", "inf")] {
            assert_eq!(lin(src), r, "{src}");
        }
        // Funciones y números mal escritos.
        assert_eq!(lin("ceiling(2.1)"), "3");
        assert!(fails("1.5.2") && fails("sin()") && fails("sin(1, 2)") && fails("mod(7)"));
        assert_eq!(lin("log(8, 2)"), "3");
        assert!(Session::new().eval_cell("1,5 + 2").outputs[0].note.as_ref().is_some_and(|n| n.contains("punto")));
        // El límite de la tangente en π/2 daba −∞ (cada lado va a un infinito) y la parte
        // entera en 1 daba 1.
        assert_eq!(lin("limit(tan(x), x, pi/2)"), "und");
        assert_eq!(lin("limit(tan(x), x, pi/2, minus)"), "inf");
        assert_eq!(lin("limit(floor(x), x, 1)"), "und");
        // print pegaba los argumentos; con el espacio ya puesto en el texto no se dobla.
        let printed = |src: &str| text::linear(&Session::new().eval_cell(src).outputs[0].value);
        assert_eq!(printed("print(\"x vale\", 3)"), "x vale 3");
        assert_eq!(printed("print(\"n= \", 2, \", error \", 0.5)"), "n= 2, error 0.5");
        // Sumas: k(k+1) con el índice daba ∞/k, y un millón de términos salía en factores primos.
        assert_eq!(lin("sum(1/(k(k+1)), k, 1, inf)"), "1");
        assert_eq!(lin("sum(k(k+1), k, 1, 3)"), "20");
        assert_eq!(lin("sum(i, i, 1, 1000000)"), "500000500000");
        assert_eq!(lin("sum(1/sqrt(k), k, 1, inf)"), "inf");
        // random dentro de makelist daba el mismo número en todos.
        let Expr::List(v) = run(&mut Session::new(), "makelist(random(1000000), i, 1, 20)") else { panic!() };
        let mut distinct = v.clone();
        distinct.sort_by(crate::expr::order);
        distinct.dedup();
        assert!(distinct.len() >= 15, "{v:?}");
        // Cambiar un elemento de una lista o de una matriz.
        assert_eq!(lin("l: [1, 2, 3]\nl[2]: 9\nl"), "[1, 9, 3]");
        assert_eq!(lin("A: matrix([1, 2], [3, 4])\nA[1, 2]: 0\nA"), "matrix([1, 0], [3, 4])");
        assert_eq!(lin("l: makelist(0, i, 1, 3)\nfor i: 1 thru 3 do l[i]: i^2\nl"), "[1, 4, 9]");
        assert!(fails("q: 5\nq[1]: 3") && fails("l: [1, 2]\nl[3]: 1") && fails("for i: 1 step 0 thru 3 do print(i)"));
        // Teorema fundamental del cálculo y regla de Leibniz, sin el aviso de la integral.
        let r = Session::new().eval_cell("diff(integrate(f(t), t, 0, x), x)");
        assert_eq!(text::linear(&r.outputs[0].value), "f(x)");
        assert!(r.outputs[0].note.is_none());
        assert_eq!(lin("diff(integrate(sin(t^2), t, 0, x^2), x)"), "2*sin(x^4)*x");
        // Primitivas que no salían.
        let mut s = Session::new();
        for (f, primitive) in [
            ("tan(x)^2", "tan(x) - x"),
            ("log(x)^2", "x*log(x)^2 - 2*x*log(x) + 2*x"),
            ("1/(e^x + 1)", "x - log(e^x + 1)"),
            ("x*cos(x)^2", "x^2/4 + x*sin(2*x)/4 + cos(2*x)/8"),
            ("sin(x)*sin(2*x)", "sin(x)/2 - sin(3*x)/6"),
        ] {
            let r = run(&mut s, &format!("integrate({f}, x)"));
            let want = simplify(&parse::parse_expr(primitive).unwrap());
            for x0 in [0.3, 0.7, 1.1] {
                let (a, b) = (numeric::eval_at(&r, "x", x0).unwrap(), numeric::eval_at(&want, "x", x0).unwrap());
                let (a1, b1) = (numeric::eval_at(&r, "x", x0 + 0.2).unwrap(), numeric::eval_at(&want, "x", x0 + 0.2).unwrap());
                // Iguales salvo una constante.
                assert!(((a1 - a) - (b1 - b)).abs() < 1e-9, "integrate({f}) = {}", text::linear(&r));
            }
        }
        // El signo menos delante de una suma se reparte en el resultado; la inversa con
        // letras sale simplificada; concat une textos.
        assert_eq!(lin("solve([x + y = 1, 2x + 2y = 2], [x, y])"), "[x = 1 - y]");
        assert_eq!(lin("invert(matrix([a, b], [c, d]))[2, 2]"), "a/(a*d - b*c)");
        assert_eq!(lin("concat(\"a\", 1)"), "\"a1\"");
    }

    #[test]
    fn ordenes_de_maxima_que_faltaban() {
        let mut s = Session::new();
        let m = |rows: &[&[&str]]| Expr::Matrix(rows.iter().map(|r| r.iter().map(|e| simplify(&parse::parse_expr(e).unwrap())).collect()).collect());
        assert_eq!(run(&mut s, "jacobian([x*y, x + y^2], [x, y])"), m(&[&["y", "x"], &["1", "2*y"]]));
        assert_eq!(run(&mut s, "hessian(x^2*y, [x, y])"), m(&[&["2*y", "2*x"], &["2*x", "0"]]));
        let r = run(&mut s, "newton(x^2 - 2, x, 1, 1e-12)");
        assert!(numeric::approx(&r).is_some_and(|v| (v - 2f64.sqrt()).abs() < 1e-12), "{r:?}");
        assert!(s.eval_cell("newton(x^2 + 1, x, 0)").error.is_some());
        assert_eq!(run(&mut s, "part([a, b, c], 2)"), Expr::sym("b"));
        assert_eq!(run(&mut s, "part(x = 5, 2)"), Expr::int(5));
        assert_eq!(run(&mut s, "part(matrix([1, 2], [3, 4]), 2, 1)"), Expr::int(3));
        assert!(same(&run(&mut s, "rat(x/2 + x/3)"), "5x/6"));
        assert_eq!(run(&mut s, "linsolve([x + y = 3, x - y = 1], [x, y])"), run(&mut s, "solve([x + y = 3, x - y = 1], [x, y])"));
        // Más órdenes de Maxima
        assert_eq!(run(&mut s, "matrix([1, 2], [3, 4])^^2"), m(&[&["7", "10"], &["15", "22"]]));
        assert_eq!(run(&mut s, "matrix([1, 2], [3, 4])^^-1"), m(&[&["-2", "1"], &["3/2", "-1/2"]]));
        assert_eq!(crate::maxima::cell_to_maxima("A^^2"), "A^^2;");
        assert_eq!(run(&mut s, "apply(\"+\", [1, 2, 3])"), Expr::int(6));
        assert_eq!(run(&mut s, "lmax([3, 7, 2])"), Expr::int(7));
        assert_eq!(run(&mut s, "sublist([1, 2, 3, 4], evenp)"), Expr::List(vec![Expr::int(2), Expr::int(4)]));
        assert_eq!(run(&mut s, "coeff(3x^2 + 2x + 1, x, 2)"), Expr::int(3));
        assert_eq!(run(&mut s, "hipow(x^5 + x, x)"), Expr::int(5));
        assert_eq!(run(&mut s, "radcan(log(8)/log(2))"), Expr::int(3));
        assert!(same(&run(&mut s, "logcontract(2*log(x) - log(y))"), "log(x^2/y)"));
        assert!(same(&run(&mut s, "trigreduce(sin(x)^2*cos(x)^2)"), "1/8 - cos(4x)/8"));
        assert!(same(&run(&mut s, "polarform(1 + %i)"), "sqrt(2)*e^(i*pi/4)"));
        assert_eq!(run(&mut s, "exp(%i*%pi)"), Expr::int(-1));
        assert_eq!(run(&mut s, "exp(%i*%pi/2)"), Expr::sym("i"));
        // Raíces de una cuadrática, desarrolladas
        assert!(same(&run(&mut s, "part(solve(x^2 + 2x + 5 = 0, x), 1, 2)"), "-1 - 2*i"));
        assert!(same(&run(&mut s, "part(solve(x^2 + 2x - 1 = 0, x), 2, 2)"), "sqrt(2) - 1"));
    }

    #[test]
    fn indices_comillas_y_decimales() {
        let mut s = Session::new();
        run(&mut s, "L: [[1, 2], [3, 4]]$");
        // El índice de makelist y sum vale para tomar elementos de una lista.
        assert_eq!(run(&mut s, "makelist(L[k][1], k, 1, 2)"), Expr::List(vec![Expr::int(1), Expr::int(3)]));
        assert_eq!(run(&mut s, "makelist(first(L[k]), k, [1, 2])"), Expr::List(vec![Expr::int(1), Expr::int(3)]));
        assert_eq!(run(&mut s, "sum(L[k][2], k, 1, 2)"), Expr::int(6));
        // ''(…) se calcula al definir: P(x) := ''(lagrange(puntos)) en las prácticas.
        run(&mut s, "a: 5$ h(x) := ''a * x$ a: 7$");
        assert_eq!(run(&mut s, "h(2)"), Expr::int(10));
        run(&mut s, "g(x) := ''(expand((x + 1)^2))$");
        assert!(same(&run(&mut s, "g(t)"), "t^2 + 2*t + 1"));
        assert_eq!(run(&mut s, "''(1 + 1)"), Expr::int(2));
        // Decimales: el más corto que vuelve a dar el número.
        assert_eq!(crate::num::format_float(9.2), "9.2");
        assert_eq!(crate::num::format_float(0.1 + 0.2), "0.3");
        assert_eq!(crate::num::format_float(1.0 / 3.0), "0.3333333333333333");
        assert_eq!(crate::num::format_float(2.5e-13), "2.5e-13");
        assert_eq!(crate::num::format_float(1e20), "1.0e20");
        assert_eq!(crate::num::format_float(-279.0), "-279.0");
    }

    #[test]
    fn modulo_y_argumento_de_complejos() {
        let mut s = Session::new();
        assert_eq!(run(&mut s, "abs(3 + 4*%i)"), Expr::int(5));
        assert_eq!(run(&mut s, "abs(%i)"), Expr::int(1));
        assert_eq!(run(&mut s, "abs(2*%i)"), Expr::int(2));
        // |(1 + i)²| = 2, no (1 + i)² (|z|² = z² solo vale con z real)
        assert_eq!(run(&mut s, "abs((1 + %i)^2)"), Expr::int(2));
        assert_eq!(run(&mut s, "abs(%i)^2"), Expr::int(1));
        assert!(same(&run(&mut s, "abs(1 + %i)"), "sqrt(2)"));
        assert!(same(&run(&mut s, "abs(x)^2"), "x^2"));
        assert!(same(&run(&mut s, "carg(%i)"), "pi/2"));
        assert!(same(&run(&mut s, "carg(-1)"), "pi"));
        assert!(same(&run(&mut s, "carg(-1 - %i)"), "-3*pi/4"));
        assert!(same(&run(&mut s, "atan2(-1, 0)"), "-pi/2"));
        // Con i como variable, abs es el de siempre.
        assert_eq!(run(&mut s, "i: 3$ abs(i - 5)"), Expr::int(2));
    }

    #[test]
    fn integrales_de_raices_de_cuadraticas() {
        let mut s = Session::new();
        assert!(same(&run(&mut s, "integrate(sqrt(1 - x^2), x)"), "(x*sqrt(1 - x^2) + asin(x))/2"));
        assert!(same(&run(&mut s, "integrate(sqrt(4 - x^2), x)"), "x*sqrt(4 - x^2)/2 + 2*asin(x/2)"));
        assert!(same(&run(&mut s, "integrate(sqrt(x^2 + 1), x)"), "(x*sqrt(x^2 + 1) + log(abs(x + sqrt(x^2 + 1))))/2"));
        assert!(same(&run(&mut s, "integrate(sqrt(x^2 - 1), x)"), "x*sqrt(x^2 - 1)/2 - log(abs(x + sqrt(x^2 - 1)))/2"));
        assert!(same(&run(&mut s, "integrate(sqrt(1 - x^2), x, 0, 1)"), "pi/4"));
        assert!(same(&run(&mut s, "integrate(sqrt(9 - x^2), x, 0, 3)"), "9*pi/4"));
        // La derivada de la primitiva vuelve a dar la función (comprobado con números).
        for (f, x0) in [("sqrt(x^2 + 2*x + 5)", 0.7), ("sqrt(4 - 9*x^2)", 0.3), ("sqrt(x^2 - 1)", 2.5)] {
            let d = run(&mut s, &format!("diff(integrate({f}, x), x) - {f}"));
            let v = numeric::eval_at(&d, "x", x0).unwrap();
            assert!(v.abs() < 1e-12, "{f}: {v}");
        }
    }

    #[test]
    fn variables_funciones_y_resultados() {
        let mut s = Session::new();
        run(&mut s, "a: 3$");
        assert_eq!(run(&mut s, "a^2 + 1"), Expr::int(10));
        run(&mut s, "f(x) := x^2 + a");
        assert_eq!(run(&mut s, "f(2)"), Expr::int(7));
        assert!(same(&run(&mut s, "f(t)"), "t^2 + 3"));
        assert_eq!(run(&mut s, "% + 1"), run(&mut s, "t^2 + 4"));
        // Recursiva con if
        run(&mut s, "fib(n) := if n < 2 then n else fib(n-1) + fib(n-2)");
        assert_eq!(run(&mut s, "fib(15)"), Expr::int(610));
        // f(x) = … solo es una definición
        run(&mut s, "g(x) = 2x");
        assert_eq!(run(&mut s, "g(5)"), Expr::int(10));
        // %o1
        let r = s.eval_cell("1 + 1;\n%o1 * 10");
        assert!(r.error.is_none());
    }

    #[test]
    fn ordenes_principales_y_alias() {
        let mut s = Session::new();
        assert!(same(&run(&mut s, "derivar(x^2 sen(x), x)"), "2x sin(x) + x^2 cos(x)"));
        assert_eq!(run(&mut s, "integrate(x^2, x, 0, 3)"), Expr::int(9));
        assert_eq!(run(&mut s, "limit(sin(x)/x, x, 0)"), Expr::int(1));
        assert_eq!(run(&mut s, "resolver(x^2 - 5x + 6 = 0, x)"), simplify(&parse::parse_expr("[x = 2, x = 3]").unwrap()));
        assert_eq!(run(&mut s, "factor(x^2 - 1)"), simplify(&parse::parse_expr("(x-1)(x+1)").unwrap()));
        assert_eq!(run(&mut s, "float(pi)"), Expr::float(std::f64::consts::PI));
        assert_eq!(run(&mut s, "subst(x = 2, x^3)"), Expr::int(8));
        assert_eq!(run(&mut s, "subst(2, x, x^3)"), Expr::int(8));
        assert_eq!(run(&mut s, "sum(k^2, k, 1, 10)"), Expr::int(385));
        assert_eq!(run(&mut s, "makelist(k^2, k, 1, 4)"), Expr::List(vec![Expr::int(1), Expr::int(4), Expr::int(9), Expr::int(16)]));
        assert_eq!(run(&mut s, "simplify(sin(x)^2 + cos(x)^2)"), Expr::int(1));
        assert_eq!(run(&mut s, "100!").as_num().map(|n| n.to_string().len()), Some(158));
        assert_eq!(run(&mut s, "rectform((1 + 2i)/(3 - i))"), simplify(&parse::parse_expr("1/10 + 7 i/10").unwrap()));
        assert_eq!(run(&mut s, "solve([x + y = 3, x - y = 1], [x, y])"), simplify(&parse::parse_expr("[x = 2, y = 1]").unwrap()));
    }

    #[test]
    fn matrices() {
        let mut s = Session::new();
        run(&mut s, "A: matrix([1, 2], [3, 4])$");
        assert_eq!(run(&mut s, "determinant(A)"), Expr::int(-2));
        assert_eq!(run(&mut s, "A . A"), run(&mut s, "matrix([7, 10], [15, 22])"));
        assert_eq!(run(&mut s, "A * A"), run(&mut s, "matrix([7, 10], [15, 22])"));
        assert_eq!(run(&mut s, "A^-1 . A"), run(&mut s, "ident(2)"));
        assert_eq!(run(&mut s, "A[2, 1]"), Expr::int(3));
        let ev = run(&mut s, "eigenvalues(matrix([2, 0], [0, 3]))");
        assert_eq!(ev, Expr::List(vec![Expr::int(2), Expr::int(3)]));
    }

    #[test]
    fn errores_claros() {
        let mut s = Session::new();
        let r = s.eval_cell("integrat(x^2, x)");
        assert!(r.error.unwrap().msg.contains("integrate"));
        let r = s.eval_cell("(1 + 2");
        assert!(r.error.unwrap().pos.is_some());
        let r = s.eval_cell("matrix([1, 2], [3])");
        assert!(r.error.is_some());
        let r = s.eval_cell("pi: 3");
        assert!(r.error.is_some());
        let r = s.eval_cell("1/0");
        assert!(r.outputs[0].note.is_some());
    }

    #[test]
    fn i_y_e_sirven_de_variables_e_indices() {
        let mut s = Session::new();
        assert_eq!(run(&mut s, "sum(i^2, i, 1, 10)"), Expr::int(385));
        assert_eq!(run(&mut s, "makelist(i^2, i, 1, 3)"), Expr::List(vec![Expr::int(1), Expr::int(4), Expr::int(9)]));
        assert_eq!(run(&mut s, "product(e, e, 1, 4)"), Expr::int(24));
        assert_eq!(run(&mut s, "block([i: 0], for k: 1 thru 5 do i: i + k, i)"), Expr::int(15));
        // Fuera del bloque, i vuelve a ser la unidad imaginaria
        assert_eq!(run(&mut s, "i^2"), Expr::int(-1));
        // Con valor fuera, la suma no se entera
        run(&mut s, "k: 7$");
        assert_eq!(run(&mut s, "sum(k, k, 1, 4)"), Expr::int(10));
        let r = s.eval_cell("pi: 3");
        assert!(r.error.is_some());
    }

    #[test]
    fn se_puede_parar_un_calculo() {
        let mut s = Session::new();
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        s.cancel = Some(flag.clone());
        let f2 = flag.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            f2.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let start = std::time::Instant::now();
        let r = s.eval_cell("block([i: 0], while true do i: i + 1)");
        t.join().unwrap();
        assert!(r.error.as_ref().is_some_and(|e| e.msg.contains("parado")), "{r:?}");
        assert!(start.elapsed().as_secs_f64() < 5.0);
    }

    #[test]
    fn graficas() {
        let mut s = Session::new();
        let p = run(&mut s, "plot([sin(x), cos(x)], x, -pi, pi)");
        let Expr::Plot(p) = p else { panic!("no es una gráfica") };
        assert_eq!(p.curves.len(), 2);
        assert!((p.x0 + std::f64::consts::PI).abs() < 1e-12);
        let p = run(&mut s, "wxplot2d(x^2, [x, -2, 2])");
        assert!(matches!(p, Expr::Plot(_)));
        let p = run(&mut s, "parametric(cos(t), sin(t), t, 0, 2 pi)");
        assert!(matches!(p, Expr::Plot(_)));
        let r = s.eval_cell("plot(a x, x, 0, 1)");
        assert!(r.error.is_some());
    }

    #[test]
    fn nuevas_funciones_avanzadas() {
        let mut s = Session::new();
        // Cálculo vectorial
        assert_eq!(run(&mut s, "grad(x^2*y + z^3, [x, y, z])"), run(&mut s, "[2*x*y, x^2, 3*z^2]"));
        assert_eq!(run(&mut s, "div([x^2, y*z, z^2], [x, y, z])"), run(&mut s, "2*x + 3*z"));
        assert_eq!(run(&mut s, "curl([-y, x, z], [x, y, z])"), run(&mut s, "[0, 0, 2]"));
        assert_eq!(run(&mut s, "laplacian(x^3 + y^2*z, [x, y, z])"), run(&mut s, "6*x + 2*z"));
        assert_eq!(run(&mut s, "cross([1, 0, 0], [0, 1, 0])"), run(&mut s, "[0, 0, 1]"));
        assert_eq!(run(&mut s, "norm([3, 4])"), Expr::int(5));
        // Estadística y polyfit
        assert_eq!(run(&mut s, "mean([2, 4, 6, 8])"), Expr::int(5));
        assert_eq!(run(&mut s, "median([1, 10, 2, 3])"), Expr::frac(5, 2));
        assert_eq!(run(&mut s, "variance([2, 4, 6, 8])"), Expr::int(5));
        assert_eq!(run(&mut s, "polyfit([[0, 1], [1, 2], [2, 5], [3, 10]], 2, x)"), run(&mut s, "x^2 + 1"));
        // Campos de direcciones y curvas de nivel
        let df = run(&mut s, "plotdf([-y, x], [x, -3, 3], [y, -3, 3], [1, 0])");
        let Expr::Plot(p) = df else { panic!("plotdf no devolvió Plot") };
        assert_eq!(p.curves.len(), 2); // campo + trayectoria desde (1, 0)
        let cp = run(&mut s, "contour_plot(x^2 - y^2, [x, -3, 3], [y, -3, 3], 8)");
        assert!(matches!(cp, Expr::Plot(_)));
        // Resolución paso a paso: devuelve pasos en outputs + resultado final
        let r = s.eval_cell("pasos(integrate(1/(x^4 + 1), x, 0, inf))");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(r.outputs.len() >= 4, "esperaba pasos explicativos");
        assert_eq!(r.outputs.last().unwrap().value, run(&mut s, "sqrt(2)*pi/4"));
        let r = s.eval_cell("pasos(ode2('diff(y, x) + 2*y = e^(-x), y, x))");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(r.outputs.len() >= 4);
        let r = s.eval_cell("pasos(solve(x^2 - 5*x + 6 = 0, x))");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(r.outputs.len() >= 4);
        // EDO con parámetro simbólico w: oscilador armónico
        let osc = run(&mut s, "ode2('diff(y, x, 2) + w^2*y = 0, y, x)");
        let txt = text::linear(&osc);
        assert!(txt.contains("cos(w*x)") && txt.contains("sin(w*x)"), "esperaba cos(w*x)/sin(w*x): {txt}");
        // Laplace con delta y unit_step
        assert_eq!(run(&mut s, "laplace(delta(t - 3), t, s)"), run(&mut s, "e^(-3*s)"));
        assert_eq!(run(&mut s, "laplace(unit_step(t - 2), t, s)"), run(&mut s, "e^(-2*s)/s"));
        // Alias compatibles con SymPy
        assert_eq!(run(&mut s, "apart(1/(x^2 - 1), x)"), run(&mut s, "partfrac(1/(x^2 - 1), x)"));
        assert_eq!(run(&mut s, "laplace_transform(sin(2*t), t, s)"), run(&mut s, "2/(s^2 + 4)"));
        assert_eq!(run(&mut s, "inverse_laplace_transform(2/(s^2 + 4), s, t)"), run(&mut s, "sin(2*t)"));
        // Correcciones de la caza de bugs
        assert_eq!(run(&mut s, "solve(log(x) + log(x - 1) = log(6), x)"), run(&mut s, "[x = 3]"));
        assert_eq!(run(&mut s, "integrate(x^2*e^(-x^2), x, -inf, inf)"), run(&mut s, "sqrt(pi)/2"));
        assert_eq!(run(&mut s, "integrate(x/(x^4 + 1), x)"), run(&mut s, "atan(x^2)/2"));
        let p42 = run(&mut s, "integrate(1/(x^4 + 1)^2, x)");
        let dp42 = calculus::diff(&p42, &Expr::sym("x"));
        assert!((numeric::eval_at(&dp42, "x", 0.7).unwrap() - 1.0 / (0.7_f64.powi(4) + 1.0).powi(2)).abs() < 1e-10);
        let ode_sec = run(&mut s, "ode2('diff(y, x, 2) + y = sec(x), y, x)");
        let Expr::Rel(Rel::Eq, _, rhs_sec) = &ode_sec else { panic!("ode sec: {ode_sec:?}") };
        let res_sec = add(vec![calculus::diff_n(rhs_sec, &Expr::sym("x"), 2), (**rhs_sec).clone()]);
        assert!((numeric::eval_at(&crate::simplify::subst(&crate::simplify::subst(&res_sec, &Expr::sym("%k1"), &Expr::int(0)), &Expr::sym("%k2"), &Expr::int(0)), "x", 0.5).unwrap() - 1.0 / 0.5_f64.cos()).abs() < 1e-10);
        // Serie de Fourier
        let f_sq = run(&mut s, "fourier(x^2, x, pi, 3)");
        assert_eq!(f_sq, run(&mut s, "pi^2/3 - 4*cos(x) + cos(2*x) - 4*cos(3*x)/9"));
        // Álgebra lineal avanzada: expm, lu, qr, nullspace
        assert_eq!(run(&mut s, "expm(matrix([0, -t], [t, 0]))"), run(&mut s, "matrix([cos(t), -sin(t)], [sin(t), cos(t)])"));
        assert_eq!(run(&mut s, "expm(matrix([1, 1], [0, 1])*t)"), run(&mut s, "matrix([e^t, t*e^t], [0, e^t])"));
        assert_eq!(run(&mut s, "a: matrix([2, 1], [4, 3])$ lu_r: lu(a)$ lu_r[1] . lu_r[2] - lu_r[3] . a"), run(&mut s, "matrix([0, 0], [0, 0])"));
        assert_eq!(run(&mut s, "q: matrix([1, 1], [0, 1])$ qr_r: qr(q)$ simplify(qr_r[1] . qr_r[2] - q)"), run(&mut s, "matrix([0, 0], [0, 0])"));
        assert_eq!(run(&mut s, "nullspace(matrix([1, 2], [2, 4]))"), run(&mut s, "[[-2, 1]]"));
    }

    /// Fallos encontrados al revisar la novena tanda (10-12-2026).
    #[test]
    fn fallos_de_los_ejemplos() {
        let mut s = Session::new();
        let num = |e: &Expr| numeric::approx(e).unwrap_or(f64::NAN);
        // find_root con una función convexa devolvía el punto medio del intervalo (5196.49).
        let r = num(&run(&mut s, "find_root(x^2 = 50*x*log(x)/log(2), x, 10, 10000)"));
        assert!((r - 438.884_949_325).abs() < 1e-6, "{r}");
        // Una función recursiva en makelist, sum y product: con el índice en letra la recursión
        // se cortaba y quedaban llamadas sin hacer (cr(0) + cr(1) + 65 en vez de 67).
        run(&mut s, "cr(n) := if n < 2 then 1 else cr(n - 1) + cr(n - 2) + 1");
        assert_eq!(run(&mut s, "makelist(cr(k), k, 6, 10)"), run(&mut s, "[25, 41, 67, 109, 177]"));
        assert_eq!(run(&mut s, "makelist(cr(k), k, [8, 12])"), run(&mut s, "[67, 465]"));
        assert_eq!(run(&mut s, "sum(cr(k), k, 0, 12)"), Expr::int(1205));
        assert_eq!(run(&mut s, "product(cr(k), k, 7, 9)"), Expr::int(41 * 67 * 109));
        run(&mut s, "fibr(n) := if n < 2 then n else fibr(n - 1) + fibr(n - 2)");
        assert_eq!(run(&mut s, "makelist(fibr(k), k, 10, 12)"), run(&mut s, "[55, 89, 144]"));
        // Con el límite en letra queda la suma sin hacer, escrita con la función.
        assert_eq!(text::linear(&run(&mut s, "sum(cr(k), k, 0, n)")), "sum(cr(k), k, 0, n)");
        // Lo de siempre, igual: una función a trozos no recursiva y una sin «if».
        run(&mut s, "g(x) := if x > 0 then x else -x");
        assert_eq!(run(&mut s, "makelist(g(k), k, -2, 2)"), run(&mut s, "[2, 1, 0, 1, 2]"));
        run(&mut s, "h(x) := x^2 + 1");
        assert_eq!(run(&mut s, "subst(n = 5, sum(h(k), k, 1, n))"), Expr::int(60));
        // Un desarrollo de Taylor guardado en una variable no se podía dibujar ni sustituir
        // («No he podido dibujar x^2/4 + 2 + ...»).
        run(&mut s, "p: taylor(2*cosh(x/2), x, 0, 2)");
        assert_eq!(run(&mut s, "subst(x = 2, p)"), Expr::int(3));
        let Expr::Plot(g) = run(&mut s, "plot([2*cosh(x/2), p], x, -4, 4)") else { panic!("plot") };
        assert_eq!(g.curves.len(), 2);
        assert!(matches!(run(&mut s, "plot(taylor(sin(x), x, 0, 3), x, -2, 2)"), Expr::Plot(_)));
        // Y se sigue viendo como serie al calcularla.
        assert_eq!(text::linear(&run(&mut s, "taylor(exp(x), x, 0, 2)")), "x^2/2 + x + 1 + ...");
    }

    #[test]
    fn revision_de_la_novena_tanda() {
        let mut s = Session::new();
        let num = |e: &Expr| numeric::approx(e).unwrap_or(f64::NAN);
        // x^(−1/3) con x < 0 es negativo (antes salía positivo en gráficas, rk y cuadraturas).
        let q = run(&mut s, "quad_qags(x^(-1/3), x, -8, -1)");
        let Expr::List(q) = q else { panic!("quad_qags: {q:?}") };
        assert!((num(&q[0]) + 4.5).abs() < 1e-9, "∫ x^(-1/3) de −8 a −1 = −4.5: {q:?}");
        let fast = numeric::FastExpr::compile(&simplify(&parse::parse_expr("x^(-5/3)").unwrap()), &["x"]).unwrap();
        assert!((fast.eval(&[-8.0]) + 1.0 / 32.0).abs() < 1e-15);
        // ratsimp_if_smaller vuelve a simplificar potencias de sumas.
        assert_eq!(run(&mut s, "diff((x + 1)^3 - x^3, x)"), run(&mut s, "6*x + 3"));
        // pasos(limit(…)) da lo mismo que limit.
        assert!(run(&mut s, "pasos(limit(floor(x), x, 1))").contains_und());
        assert!((num(&run(&mut s, "pasos(limit(signum(x), x, 0, plus))")) - 1.0).abs() < 1e-9);
        // ilt con dos polos simbólicos distintos.
        let i = run(&mut s, "subst(b = -2/5, subst(a = 13/10, ilt(1/((s - a)*(s - b)), s, t)))");
        let want = |t: f64| ((1.3 * t).exp() - (-0.4 * t).exp()) / 1.7;
        assert!((numeric::eval_at(&i, "t", 0.8).unwrap() - want(0.8)).abs() < 1e-12, "{i:?}");
        // Escalón e impulso antes de t = 0.
        assert_eq!(run(&mut s, "laplace(unit_step(t + 1), t, s)"), run(&mut s, "1/s"));
        assert_eq!(run(&mut s, "laplace(delta(t + 2), t, s)"), Expr::int(0));
        assert_eq!(run(&mut s, "laplace(t*unit_step(t + 1), t, s)"), run(&mut s, "1/s^2"));
        // Matrix([[…], […]]) como en SymPy.
        assert_eq!(run(&mut s, "Matrix([[1, 2], [3, 4]])"), run(&mut s, "matrix([1, 2], [3, 4])"));
        // Separables con e^(x ± y) (el simplificador junta e^x·e^y en una sola potencia).
        assert_eq!(run(&mut s, "ode2('diff(y, x) = e^(x + y), y, x)"), run(&mut s, "-e^(-y) = %c + e^x"));
        let r = run(&mut s, "rhs(ode2('diff(y, x) = e^(x - y), y, x))");
        let res = run(&mut s, &format!("float(subst(x = 0.3, subst(%c = 2, diff({0}, x) - e^(x - ({0})))))", text::linear(&r)));
        assert!(num(&res).abs() < 1e-12, "y' = e^(x − y): {r:?}");
        // expm numérica con elementos muy pequeños.
        let m = run(&mut s, "expm(-40*matrix([1, 1, 0], [0, 1, 1], [0, 0, 1]))");
        let Expr::Matrix(m) = m else { panic!("expm: {m:?}") };
        assert!((num(&m[0][0]) / (-40.0_f64).exp() - 1.0).abs() < 1e-10, "{m:?}");
        // Ei con x negativo, con todas sus cifras; y los valores en las singularidades.
        let ei = num(&run(&mut s, "float(Ei(-9.5))"));
        assert!((ei / -7.184_774_692_384_83e-6 - 1.0).abs() < 1e-13, "Ei(−9.5) = {ei}");
        assert_eq!(run(&mut s, "[li(1), Ci(0), Ei(0)]"), run(&mut s, "[minf, minf, minf]"));
    }

    #[test]
    fn primitivas_y_edo_de_la_0_2_0() {
        let mut s = Session::new();
        let num = |e: &Expr| numeric::approx(e).unwrap_or(f64::NAN);
        // Cada primitiva se comprueba derivándola en dos puntos.
        for f in ["x*e^x*sin(x)", "x^2*e^x*cos(x)", "x*e^(2*x)*cos(3*x)", "x*sin(x)*e^(-x)", "sin(x)^2/cos(x)", "cos(x)^2/sin(x)", "sec(x)^3", "tan(x)*sin(x)^2", "sec(x)*sin(2*x)", "cos(2*x)/cos(x)"] {
            let it = run(&mut s, &format!("integrate({f}, x)"));
            assert!(!text::linear(&it).contains("integrate"), "∫ {f} no sale: {it:?}");
            for x0 in ["0.4", "2.2"] {
                let r = run(&mut s, &format!("float(subst(x = {x0}, diff({}, x) - ({f})))", text::linear(&it)));
                assert!(num(&r).abs() < 1e-12, "∫ {f}: {it:?}");
            }
        }
        // Las EDO que pedían esas primitivas (variación de las constantes, factor integrante).
        for (eq, rhs) in [("'diff(y, x, 2) + y = x*e^x", "x*e^x"), ("'diff(y, x, 2) + y = tan(x)", "tan(x)")] {
            let r = run(&mut s, &format!("rhs(ode2({eq}, y, x))"));
            let y = text::linear(&r);
            let res = run(&mut s, &format!("float(subst(x = 0.7, subst([%k1 = 2, %k2 = -1], diff({y}, x, 2) + {y} - ({rhs}))))"));
            assert!(num(&res).abs() < 1e-10, "{eq}: {r:?}");
        }
        let r = run(&mut s, "rhs(ode2('diff(y, x) + y*tan(x) = sin(2*x), y, x))");
        let y = text::linear(&r);
        let res = run(&mut s, &format!("float(subst(x = 0.7, subst(%c = 3, diff({y}, x) + ({y})*tan(x) - sin(2*x))))"));
        assert!(num(&res).abs() < 1e-10, "{r:?}");
        // Al pasar a Maxima, las integrales especiales llevan su nombre de allí.
        assert!(crate::maxima::to_maxima(&run(&mut s, "Si(x) + Ei(x)")).contains("expintegral_si"));
    }
}
