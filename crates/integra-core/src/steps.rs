//! Resolución paso a paso (`pasos(...)`): explica en español qué regla o método
//! se aplica en derivadas, integrales, límites, ecuaciones, EDOs y Laplace.

use crate::calculus::{self, diff, integrate, ratsimp_if_smaller, Dir};
use crate::expr::{Expr, Rel};
use crate::laplace;
use crate::ode;
use crate::poly::{coeffs, expand, factor, partial_fractions, ratsimp, together, Poly};
use crate::simplify::{div, exp, mul, neg, num_den, pow, simplify, sub, subst};
use crate::solve;
use crate::text;

fn fmt(e: &Expr) -> String {
    text::linear(e)
}

/// Explicación paso a paso de una derivada `diff(f, x)`.
pub fn explain_diff(f: &Expr, x: &Expr) -> (Vec<String>, Expr) {
    let mut steps = Vec::new();
    let xn = fmt(x);
    steps.push(format!("Derivamos respecto de {xn}: f({xn}) = {}", fmt(f)));
    match f {
        _ if f.free_of(x) => steps.push("Es una constante respecto de la variable → su derivada es 0.".into()),
        _ if f == x => steps.push(format!("Derivada de la variable {xn} respecto de sí misma → 1.")),
        Expr::Add(ts) => {
            steps.push(format!("Regla de la suma ({} términos): derivamos cada sumando por separado.", ts.len()));
            for (i, t) in ts.iter().enumerate() {
                steps.push(format!("  • Término {}: d/d{xn}({}) = {}", i + 1, fmt(t), fmt(&diff(t, x))));
            }
        }
        Expr::Mul(fs) => {
            let (n, d) = num_den(f);
            if !d.is_one() && !d.free_of(x) {
                steps.push(format!("Regla del cociente con u = {} y v = {}:", fmt(&n), fmt(&d)));
                steps.push(format!("  • u' = {},  v' = {}", fmt(&diff(&n, x)), fmt(&diff(&d, x))));
                steps.push("  • (u/v)' = (u'·v − u·v') / v²".into());
            } else {
                let (cs, vs): (Vec<Expr>, Vec<Expr>) = fs.iter().cloned().partition(|u| u.free_of(x));
                if !cs.is_empty() && vs.len() == 1 {
                    steps.push(format!("Constante fuera: {} · d/d{xn}({})", fmt(&mul(cs)), fmt(&vs[0])));
                } else {
                    steps.push("Regla del producto: (u·v)' = u'·v + u·v'.".into());
                    for (i, fac) in vs.iter().enumerate() {
                        steps.push(format!("  • Factor {}: d/d{xn}({}) = {}", i + 1, fmt(fac), fmt(&diff(fac, x))));
                    }
                }
            }
        }
        Expr::Pow(b, n) => {
            if n.free_of(x) {
                steps.push(format!("Regla de la potencia y de la cadena: d/d{xn}(u^n) = n·u^(n−1)·u' con u = {}, n = {}.", fmt(b), fmt(n)));
                if **b != *x {
                    steps.push(format!("  • u' = {}", fmt(&diff(b, x))));
                }
            } else if b.free_of(x) {
                steps.push(format!("Derivada exponencial: d/d{xn}(a^u) = a^u·ln(a)·u' con a = {}, u = {}.", fmt(b), fmt(n)));
            } else {
                steps.push(format!("Derivación logarítmica para f(x)^g(x) = ({})^({}).", fmt(b), fmt(n)));
            }
        }
        Expr::Fun(name, a) if a.len() == 1 => {
            if a[0] == *x {
                steps.push(format!("Derivada inmediata de {name}({xn})."));
            } else {
                steps.push(format!("Regla de la cadena: {name}(u) con u = {}, u' = {}.", fmt(&a[0]), fmt(&diff(&a[0], x))));
            }
        }
        _ => {}
    }
    let res = ratsimp_if_smaller(&diff(f, x));
    steps.push(format!("Resultado simplificado: {}", fmt(&res)));
    (steps, res)
}

/// Explicación paso a paso de una integral indefinida o definida.
pub fn explain_integrate(f: &Expr, x: &Expr, bounds: Option<(&Expr, &Expr)>) -> (Vec<String>, Result<Expr, String>) {
    let mut steps = Vec::new();
    let xn = fmt(x);
    match bounds {
        None => steps.push(format!("Buscamos una primitiva ∫ ({}) d{xn}.", fmt(f))),
        Some((a, b)) => steps.push(format!("Calculamos la integral definida ∫ de {} a {} de ({}) d{xn}.", fmt(a), fmt(b), fmt(f))),
    }
    if let Expr::Add(ts) = f {
        steps.push(format!("Aplicamos linealidad sobre {} sumandos.", ts.len()));
    } else if let Expr::Sym(xname) = x {
        let t = together(f);
        let (n, d) = num_den(&t);
        if !d.is_one() {
            if let (Some(pn), Some(pd)) = (Poly::from_expr(&expand(&n), xname), Poly::from_expr(&expand(&d), xname)) {
                if let Some((q, parts)) = partial_fractions(&pn, &pd) {
                    steps.push("Es una función racional: descomponemos en fracciones simples.".into());
                    if !q.is_zero() {
                        steps.push(format!("  • Cociente polinómico: {}", fmt(&q.to_expr(x))));
                    }
                    for p in &parts {
                        if p.factor.degree() == 4 {
                            steps.push(format!("  • Factor bicuadrático irreducible sobre ℚ: {} (se factoriza en dos cuadráticos reales con raíces).", fmt(&p.factor.to_expr(x))));
                        } else {
                            steps.push(format!("  • Fracción simple: ({}) / ({})^{}", fmt(&p.numer.to_expr(x)), fmt(&p.factor.to_expr(x)), p.power));
                        }
                    }
                }
            }
        }
    }
    if let Some(prim) = integrate(f, x) {
        let prim = ratsimp_if_smaller(&prim);
        let pf = fmt(&prim);
        if pf.contains("erf(") || pf.contains("erfi(") || pf.contains("Si(") || pf.contains("Ci(") || pf.contains("Ei(") || pf.contains("li(") || pf.contains("fresnel_") {
            steps.push("La integral no tiene primitiva elemental; se expresa con funciones especiales.".into());
        }
        steps.push(format!("Primitiva: F({xn}) = {pf}"));
        if let Some((a, b)) = bounds {
            match calculus::definite(f, x, a, b) {
                Ok(val) => {
                    let fb = if b.is_infinite() {
                        calculus::limit(&prim, &xn, b, Dir::Both)
                    } else {
                        let v = subst(&prim, x, b);
                        if v.contains_und() { calculus::limit(&prim, &xn, b, Dir::Minus) } else { Some(v) }
                    };
                    let fa = if a.is_infinite() {
                        calculus::limit(&prim, &xn, a, Dir::Both)
                    } else {
                        let v = subst(&prim, x, a);
                        if v.contains_und() { calculus::limit(&prim, &xn, a, Dir::Plus) } else { Some(v) }
                    };
                    steps.push(format!("Regla de Barrow: F({}) − F({}).", fmt(b), fmt(a)));
                    if let (Some(vb), Some(va)) = (fb, fa) {
                        steps.push(format!("  • En {}: {}", fmt(b), fmt(&vb)));
                        steps.push(format!("  • En {}: {}", fmt(a), fmt(&va)));
                    }
                    steps.push(format!("Resultado: {}", fmt(&val)));
                    return (steps, Ok(val));
                }
                Err(()) => {
                    steps.push("No se puede aplicar Barrow directamente (posible singularidad o integral impropia).".into());
                    return (steps, Err("No he podido evaluar la integral definida.".into()));
                }
            }
        }
        return (steps, Ok(prim));
    }
    if let Some((a, b)) = bounds {
        if let Ok(val) = calculus::definite(f, x, a, b) {
            steps.push("Integral impropia conocida (sin primitiva elemental).".into());
            steps.push(format!("Resultado: {}", fmt(&val)));
            return (steps, Ok(val));
        }
    }
    steps.push("No he encontrado una primitiva simbólica para esta expresión.".into());
    (steps, Err("No he encontrado una primitiva.".into()))
}

/// Explicación paso a paso de un límite `limit(f, x, a, dir)`.
pub fn explain_limit(f: &Expr, x: &str, a: &Expr, dir: Dir) -> (Vec<String>, Option<Expr>) {
    let mut steps = Vec::new();
    let xe = Expr::sym(x);
    steps.push(format!("Calculamos el límite cuando {x} → {} de {}.", fmt(a), fmt(f)));
    // El valor es siempre el de `limit` (sustituir sin más falla en los saltos: floor(x) en 1,
    // signum(x) en 0 por la derecha); la sustitución directa solo se cuenta si coincide.
    let res = calculus::limit(f, x, a, dir);
    if !a.is_infinite() {
        let direct = subst(f, &xe, a);
        if !direct.contains_und() && !direct.is_infinite() && res.as_ref() == Some(&direct) {
            steps.push(format!("Sustitución directa en {x} = {}: {}.", fmt(a), fmt(&direct)));
            return (steps, res);
        }
        let (n, d) = num_den(&together(f));
        if !d.is_one() {
            let vn = subst(&n, &xe, a);
            let vd = subst(&d, &xe, a);
            if vn.is_zero() && vd.is_zero() {
                steps.push("Al sustituir aparece la indeterminación 0/0.".into());
                let dn = diff(&n, &xe);
                let dd = diff(&d, &xe);
                steps.push(format!("Regla de L'Hôpital: derivamos numerador ({}) y denominador ({}).", fmt(&dn), fmt(&dd)));
            }
        }
    } else {
        steps.push(format!("Analizamos el comportamiento asintótico cuando {x} → {}.", fmt(a)));
    }
    if let Some(ref r) = res {
        steps.push(format!("Valor del límite: {}", fmt(r)));
    }
    (steps, res)
}

/// Explicación paso a paso de una ecuación o inecuación `solve(eq, x)`.
pub fn explain_solve(eq: &Expr, x: &str) -> (Vec<String>, Result<solve::Solutions, String>) {
    let mut steps = Vec::new();
    let f = solve::to_zero(eq);
    let xe = Expr::sym(x);
    steps.push(format!("Reescribimos la ecuación igualada a cero: {} = 0.", fmt(&f)));
    if let Some(cs) = coeffs(&f, &xe) {
        match cs.len() {
            2 => {
                steps.push(format!("Ecuación lineal a·{x} + b = 0 con a = {}, b = {}.", fmt(&cs[1]), fmt(&cs[0])));
                steps.push(format!("Despejamos {x} = −b / a."));
            }
            3 => {
                let (c, b, a) = (&cs[0], &cs[1], &cs[2]);
                let disc = simplify(&sub(pow(b.clone(), Expr::int(2)), mul(vec![Expr::int(4), a.clone(), c.clone()])));
                steps.push(format!("Ecuación de segundo grado a·{x}² + b·{x} + c = 0 con a = {}, b = {}, c = {}.", fmt(a), fmt(b), fmt(c)));
                steps.push(format!("Discriminante Δ = b² − 4ac = {}.", fmt(&disc)));
                steps.push("Aplicamos la fórmula cuadrática x = (−b ± √Δ) / (2a).".into());
            }
            k if k > 3 => {
                let fac = factor(&f);
                if fac != f {
                    steps.push(format!("Factorizamos el polinomio de grado {}: {} = 0.", k - 1, fmt(&fac)));
                }
            }
            _ => {}
        }
    }
    let res = solve::solve_one(eq, x);
    if let Ok(ref s) = res {
        let sol_txt: Vec<String> = s.values.iter().map(|v| format!("{x} = {}", fmt(v))).collect();
        steps.push(format!("Soluciones: [{}]", sol_txt.join(", ")));
    }
    (steps, res)
}

/// Explicación paso a paso de una EDO `ode2(eq, y, x)`.
pub fn explain_ode2(eq: &Expr, y: &str, x: &str) -> (Vec<String>, Result<Expr, String>) {
    let mut steps = Vec::new();
    steps.push(format!("Ecuación diferencial en {y}({x}): {}", fmt(eq)));
    let has_2nd = format!("{eq:?}").contains("\"diff\"") && eq_has_order_2(eq);
    if has_2nd {
        steps.push("Es una EDO de segundo orden.".into());
        steps.push("Buscamos la solución homogénea (ecuación característica / Euler) y, si hay término independiente, la particular por variación de parámetros.".into());
    } else {
        steps.push("Es una EDO de primer orden.".into());
        let f = solve::to_zero(eq);
        // Comprobación rápida de si es lineal para mostrar el factor integrante
        let xe = Expr::sym(x);
        let ye = Expr::sym(y);
        let dy = Expr::fun("diff", vec![ye.clone(), xe.clone()]);
        let f_sub = f.replace(&dy, &Expr::sym("§dy"));
        if let Some(c1) = coeffs(&f_sub, &Expr::sym("§dy")) {
            if c1.len() == 2 && !c1[1].is_zero() {
                let rhs = ratsimp(&neg(div(c1[0].clone(), c1[1].clone())));
                if rhs.free_of(&ye) {
                    steps.push(format!("Integración directa: {y}' = {}.", fmt(&rhs)));
                } else if let Some(cy) = coeffs(&rhs, &ye) {
                    if cy.len() == 2 && !cy[1].is_zero() {
                        let p = neg(cy[1].clone());
                        let q = cy[0].clone();
                        steps.push(format!("EDO lineal {y}' + P({x})·{y} = Q({x}) con P = {}, Q = {}.", fmt(&p), fmt(&q)));
                        if let Some(ip) = integrate(&p, &xe) {
                            let mu = simplify(&exp(ip));
                            steps.push(format!("Factor integrante: μ({x}) = exp(∫ P d{x}) = {}.", fmt(&mu)));
                        }
                    }
                } else {
                    steps.push("Intentamos separación de variables, Bernoulli, homogénea o exacta.".into());
                }
            }
        }
    }
    let res = ode::solve_ode2(eq, y, x);
    if let Ok(ref sol) = res {
        steps.push(format!("Solución general: {}", fmt(sol)));
    }
    (steps, res)
}

fn eq_has_order_2(e: &Expr) -> bool {
    match e {
        Expr::Fun(n, a) if n == "diff" && a.len() >= 3 && a[2].as_i64() == Some(2) => true,
        _ => e.operands().into_iter().any(eq_has_order_2),
    }
}

/// Explicación paso a paso de `laplace(f, t, s)` o `ilt(F, s, t)`.
pub fn explain_laplace(f: &Expr, v1: &str, v2: &str, inverse: bool) -> (Vec<String>, Option<Expr>) {
    let mut steps = Vec::new();
    if !inverse {
        steps.push(format!("Transformada de Laplace L{{{}}}({v2}):", fmt(f)));
        if matches!(f, Expr::Add(_)) {
            steps.push("Aplicamos linealidad término a término.".into());
        }
        let res = laplace::laplace(f, v1, v2);
        if let Some(ref r) = res {
            steps.push(format!("Resultado: {}", fmt(r)));
        }
        (steps, res)
    } else {
        steps.push(format!("Transformada inversa de Laplace L⁻¹{{{}}}({v2}):", fmt(f)));
        let tf = together(f);
        let (n, d) = num_den(&tf);
        if let (Some(pn), Some(pd)) = (Poly::from_expr(&expand(&n), v1), Poly::from_expr(&expand(&d), v1)) {
            if let Some((_, parts)) = partial_fractions(&pn, &pd) {
                if parts.len() > 1 {
                    steps.push("Descomponemos en fracciones simples:".into());
                    let s = Expr::sym(v1);
                    for p in &parts {
                        steps.push(format!("  • ({}) / ({})^{}", fmt(&p.numer.to_expr(&s)), fmt(&p.factor.to_expr(&s)), p.power));
                    }
                }
            }
        }
        let res = laplace::ilt(f, v1, v2);
        if let Some(ref r) = res {
            steps.push(format!("Resultado: {}", fmt(r)));
        }
        (steps, res)
    }
}

/// Construye un resultado formateado para `solve`: lista `[x = s1, x = s2, ...]`.
pub fn format_solve_result(x: &str, sols: solve::Solutions) -> Expr {
    if sols.all {
        return Expr::Str(format!("Cualquier valor de {x} cumple la ecuación."));
    }
    Expr::List(sols.values.into_iter().map(|v| Expr::Rel(Rel::Eq, Box::new(Expr::sym(x)), Box::new(v))).collect())
}

/// Explicación paso a paso de una inecuación `solve(rel, x)`.
pub fn explain_ineq(rel: &Expr, x: &str) -> (Vec<String>, Result<Expr, String>) {
    let mut steps = vec![format!("Resolvemos la inecuación {} en {x}:", fmt(rel))];
    steps.push("Buscamos raíces, polos y cambios de signo en cada intervalo de la recta real.".into());
    match solve::solve_ineq(rel, x) {
        Ok(sol) => {
            if sol.all {
                steps.push(format!("La inecuación se cumple para todo {x} ∈ ℝ."));
                (steps, Ok(Expr::sym("all")))
            } else if sol.intervals.is_empty() {
                steps.push("No existe ningún valor real que cumpla la inecuación.".into());
                (steps, Ok(Expr::List(vec![])))
            } else {
                let res = Expr::List(sol.intervals);
                steps.push(format!("Conjunto solución: {}", fmt(&res)));
                (steps, Ok(res))
            }
        }
        Err(e) => (steps, Err(e)),
    }
}

/// Explicación paso a paso del método de bisección (Tema 7.2).
pub fn explain_bisection(f: &Expr, x: &str, a: f64, b: f64, tol: f64, fixed_n: Option<usize>) -> (Vec<String>, Result<Expr, String>) {
    let mut steps = vec![format!("Método de bisección para {} = 0 en [{a}, {b}] (tolerancia {tol:e}):", fmt(&solve::to_zero(f)))];
    match crate::analysis::bisection(f, x, a, b, tol, fixed_n) {
        Ok(r) => {
            steps.push(format!(
                "Cota de error |x_n − s| ≤ (b − a)/2^(n+1): hacen falta al menos {} iteraciones para error < {tol:e}.",
                r.min_iterations
            ));
            for (k, ak, bk, xk, fxk) in r.trace.iter().take(12) {
                steps.push(format!("  • n = {k}: [{ak:.6}, {bk:.6}], x_{k} = {xk:.10}, f(x_{k}) = {fxk:.3e}"));
            }
            if r.iterations > 12 {
                steps.push(format!("  … ({} iteraciones en total)", r.iterations));
            }
            steps.push(format!("Raíz aproximada: {x} ≈ {:.12} (cota de error ≤ {:.3e}).", r.root, r.error_bound));
            (steps, Ok(Expr::float(r.root)))
        }
        Err(e) => (steps, Err(e)),
    }
}

/// Explicación paso a paso de Newton-Raphson (Tema 7.3).
pub fn explain_newton(f: &Expr, x: &str, mut x0: f64, eps: f64) -> (Vec<String>, Result<Expr, String>) {
    let fz = solve::to_zero(f);
    let df = ratsimp_if_smaller(&diff(&fz, &Expr::sym(x)));
    let mut steps = vec![
        format!("Método de Newton-Raphson para f({x}) = {} = 0 desde x₀ = {x0}:", fmt(&fz)),
        format!("Derivada: f'({x}) = {}", fmt(&df)),
        "Fórmula iterativa: x_{n+1} = x_n − f(x_n) / f'(x_n)".to_string(),
    ];
    for k in 0..50 {
        let Some(fx) = crate::numeric::eval_at(&fz, x, x0) else {
            return (steps, Err("No se puede evaluar f(x_n).".into()));
        };
        let Some(dfx) = crate::numeric::eval_at(&df, x, x0) else {
            return (steps, Err("No se puede evaluar f'(x_n).".into()));
        };
        if dfx == 0.0 || !dfx.is_finite() {
            return (steps, Err(format!("f'({x0}) = 0: Newton no puede continuar.")));
        }
        let step = fx / dfx;
        let next = x0 - step;
        if k < 12 {
            steps.push(format!("  • n = {k}: x_{k} = {x0:.12} → x_{} = {next:.12} (|Δx| = {:.3e})", k + 1, step.abs()));
        }
        x0 = next;
        if step.abs() <= eps.max(1e-15 * x0.abs()) {
            steps.push(format!("Convergencia en {} iteraciones: {x} ≈ {x0:.12}.", k + 1));
            return (steps, Ok(Expr::float(x0)));
        }
    }
    (steps, Err("Newton no converge en 50 iteraciones.".into()))
}

/// Explicación paso a paso de convergencia de series (Tema 3).
pub fn explain_series_test(term: &Expr, var: &str, k0: i64) -> (Vec<String>, Expr) {
    let v = crate::analysis::series_test(term, var, k0);
    let mut steps = vec![
        format!("Estudio de convergencia de Σ_{{{var}={k0}}}^∞ ({}):", fmt(term)),
        format!("Criterio aplicado: {}", v.criterion),
        format!("Conclusión: {}", v.classification),
    ];
    if let Some(ref s) = v.exact_sum {
        steps.push(format!("Suma exacta: {}", fmt(s)));
    } else if let Some(ns) = v.numeric_sum {
        steps.push(format!("Suma aproximada: ≈ {ns:.10}"));
    }
    (steps, Expr::Str(v.classification))
}

/// Explicación paso a paso de cuadratura numérica (Tema 9).
pub fn explain_quad(f: &Expr, x: &str, a: &Expr, b: &Expr, n: usize, rule: crate::analysis::QuadRule) -> (Vec<String>, Result<Expr, String>) {
    let mut steps = vec![format!(
        "Fórmula de {} {} para ∫ de {} a {} de ({}) d{x} (n = {n}):",
        rule.label(),
        if n == 1 { "simple" } else { "compuesta" },
        fmt(a),
        fmt(b),
        fmt(f)
    )];
    let res = crate::analysis::quad_rule(f, x, a, b, n, rule);
    if let Ok(ref v) = res {
        steps.push(format!("Aproximación: {}", fmt(v)));
    }
    (steps, res)
}
