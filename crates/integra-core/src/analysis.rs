//! Herramientas completas de Análisis Matemático (Temas 1–9 del curso y ampliaciones):
//! - Tema 1: decimales periódicos a fracción exacta.
//! - Tema 2: sucesiones recurrentes (términos, monotonía y punto fijo).
//! - Tema 3: criterios de convergencia de series (condición necesaria, geométrica, p-serie,
//!   D'Alembert, Cauchy, comparación en el límite, Leibniz, Raabe, criterio integral).
//! - Tema 4: dominio, asíntotas (verticales, horizontales, oblicuas), continuidad y
//!   clasificación de discontinuidades, función inversa.
//! - Tema 5: recta tangente y normal, derivabilidad lateral, extremos locales y globales
//!   (Weierstrass), puntos de inflexión, monotonía, concavidad, estudio completo, teorema
//!   del valor medio / Rolle, derivación implícita.
//! - Tema 6: sumas de Riemann, área entre curvas, longitud de arco, volumen de revolución.
//! - Tema 7: método de bisección (con cota e iteraciones), secante, punto fijo y
//!   comprobación de hipótesis de convergencia global de Newton-Raphson.
//! - Tema 8: cota teórica del error de interpolación.
//! - Tema 9: cuadratura simple y compuesta (rectángulo izq./der., punto medio, trapecio,
//!   Simpson), cuadratura de Gauss-Legendre, cota de error y número mínimo de subintervalos.

use num_bigint::BigInt;
use num_rational::BigRational;

use crate::calculus::{self, diff, diff_n, limit, ratsimp_if_smaller, Dir};
use crate::expr::{Expr, Rel};
use crate::num::Num;
use crate::numeric;
use crate::poly::{expand, same, together};
use crate::simplify::{add, div, func, mul, neg, num_den, pow, simplify, sqrt, sub, subst};
use crate::solve;
use crate::text;

// ---------------------------------------------------------------------------
// Tema 1 y 3: Decimales periódicos → fracción exacta
// ---------------------------------------------------------------------------

/// Convierte el número decimal periódico `ent.anteperiodo(periodo)` a fracción irreducible.
/// Ejemplo: `0.(08)` → `8/99`; `0.(9)` → `1`; `1.2(3)` → `37/30`.
pub fn repeating_decimal(int_part: i64, non_rep: &str, rep: &str) -> Result<Expr, String> {
    let nr = non_rep.trim();
    let rp = rep.trim();
    if !nr.chars().all(|c| c.is_ascii_digit()) || !rp.chars().all(|c| c.is_ascii_digit()) {
        return Err("El anteperiodo y el periodo solo pueden contener cifras (0–9).".into());
    }
    if rp.is_empty() {
        return Err("El periodo no puede estar vacío.".into());
    }
    let sign = if int_part < 0 { -1i64 } else { 1i64 };
    let abs_int = BigInt::from(int_part.unsigned_abs());
    let ten = BigInt::from(10);
    let m = nr.len() as u32;
    let p = rp.len() as u32;
    let pow10_m = ten.pow(m);
    let pow10_p = ten.pow(p);
    let nr_val: BigInt = if nr.is_empty() { BigInt::from(0) } else { nr.parse().unwrap_or_default() };
    let rp_val: BigInt = rp.parse().unwrap_or_default();
    // |x| = abs_int + nr / 10^m + rp / (10^m · (10^p − 1))
    let denom = &pow10_m * (&pow10_p - BigInt::from(1));
    let numer = abs_int * &denom + nr_val * (&pow10_p - BigInt::from(1)) + rp_val;
    let r = BigRational::new(BigInt::from(sign) * numer, denom);
    Ok(Expr::Num(Num::Rat(r)))
}

// ---------------------------------------------------------------------------
// Tema 2: Sucesiones recurrentes x_{n+1} = g(x_n)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct RecurrenceReport {
    pub terms: Vec<Expr>,
    pub limit_est: Option<Expr>,
    pub note: String,
}

/// Calcula los primeros `steps` términos de la sucesión recurrente x_{k+1} = g(x_k)
/// con valor inicial `x0`, analiza monotonía/acotación y busca su límite (punto fijo).
pub fn recurrence(g: &Expr, var: &str, x0: &Expr, steps: usize) -> Result<RecurrenceReport, String> {
    let steps = steps.clamp(2, 200);
    let ve = Expr::sym(var);
    let mut terms = Vec::with_capacity(steps + 1);
    let mut cur = x0.clone();
    terms.push(cur.clone());
    let mut nums = Vec::with_capacity(steps + 1);
    if let Some(v) = numeric::approx(&cur) {
        nums.push(v);
    }
    let mut exact_mode = true;
    for _ in 0..steps {
        let next = if exact_mode {
            let e = simplify(&subst(g, &ve, &cur));
            if e.size() > 80 {
                exact_mode = false;
                numeric::to_float(&e)
            } else {
                e
            }
        } else {
            let Some(v) = numeric::approx(&cur) else { break };
            match numeric::eval_at(g, var, v) {
                Some(nv) if nv.is_finite() => Expr::float(nv),
                _ => break,
            }
        };
        if let Some(v) = numeric::approx(&next) {
            if !v.is_finite() {
                break;
            }
            nums.push(v);
        }
        cur = next.clone();
        terms.push(next);
    }
    // Análisis numérico de monotonía y convergencia
    let mut note = String::new();
    let mut limit_est = None;
    if nums.len() >= 4 {
        let inc = nums.windows(2).all(|w| w[1] >= w[0] - 1e-12);
        let dec = nums.windows(2).all(|w| w[1] <= w[0] + 1e-12);
        let mono = if inc {
            "monótona creciente"
        } else if dec {
            "monótona decreciente"
        } else {
            "no monótona"
        };
        let last = *nums.last().unwrap_or(&0.0);
        let prev = nums[nums.len() - 2];
        // Busca puntos fijos exactos g(L) = L
        let fixed_eq = sub(g.clone(), ve.clone());
        if (last - prev).abs() < 1e-4 * (1.0 + last.abs()) {
            let mut exact_lim = None;
            if let Ok(sols) = solve::solve_one(&fixed_eq, var) {
                for s in sols.values {
                    if let Some(sv) = numeric::approx(&s) {
                        if (sv - last).abs() < 1e-2 * (1.0 + last.abs()) {
                            exact_lim = Some(s);
                            break;
                        }
                    }
                }
            }
            limit_est = exact_lim.or_else(|| Some(Expr::float(last)));
            let ltxt = limit_est.as_ref().map(text::linear).unwrap_or_default();
            note = format!("Sucesión {mono}; parece converger al punto fijo L = {ltxt}.");
        } else if last.abs() > 1e6 && last.abs() > prev.abs() {
            note = format!("Sucesión {mono}; parece diverger.");
        } else {
            note = format!("Sucesión {mono} (con {} términos calculados).", terms.len());
        }
    }
    Ok(RecurrenceReport { terms, limit_est, note })
}

// ---------------------------------------------------------------------------
// Tema 3: Criterios de convergencia de series
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SeriesVerdict {
    pub convergent: Option<bool>,
    pub classification: String,
    pub criterion: String,
    pub exact_sum: Option<Expr>,
    pub numeric_sum: Option<f64>,
}

/// Analiza la convergencia de Σ_{n=k0}^∞ a_n aplicando los criterios del Tema 3 y adicionales.
pub fn series_test(term: &Expr, var: &str, k0: i64) -> SeriesVerdict {
    let ne = Expr::sym(var);
    let inf = Expr::inf();

    // 1. Condición necesaria: lim_{n→∞} a_n = 0
    if let Some(lim_a) = limit(term, var, &inf, Dir::Both) {
        if lim_a.contains_und() {
            return SeriesVerdict {
                convergent: Some(false),
                classification: "Divergente (oscilante)".into(),
                criterion: "Condición necesaria: el término general no tiende a 0 (oscila).".into(),
                exact_sum: None,
                numeric_sum: None,
            };
        }
        if lim_a.is_infinite() || (!lim_a.is_zero() && numeric::approx(&lim_a).is_none_or(|v| v.abs() > 1e-12)) {
            return SeriesVerdict {
                convergent: Some(false),
                classification: "Divergente".into(),
                criterion: format!("Condición necesaria: lim a_{var} = {} ≠ 0.", text::linear(&lim_a)),
                exact_sum: None,
                numeric_sum: None,
            };
        }
    }

    // Comprueba signos de los términos para detectar términos positivos o serie alternada.
    let sample_n: Vec<i64> = (k0.max(2)..k0.max(2) + 16).collect();
    let sample_vals: Vec<f64> = sample_n
        .iter()
        .filter_map(|&j| numeric::eval_at(term, var, j as f64))
        .filter(|v| v.is_finite())
        .collect();
    let is_alternating = sample_vals.len() >= 8 && sample_vals.windows(2).all(|w| w[0] * w[1] < 0.0);

    // 2. Suma exacta directa
    let exact_sum = calculus::sum(term, var, &Expr::int(k0), &inf);
    if let Some(ref s) = exact_sum {
        if s.is_infinite() {
            return SeriesVerdict {
                convergent: Some(false),
                classification: "Divergente".into(),
                criterion: "Suma directa divergente (serie armónica, p-serie con p ≤ 1 o geométrica |r| ≥ 1).".into(),
                exact_sum: None,
                numeric_sum: None,
            };
        }
        if s.contains_und() {
            return SeriesVerdict {
                convergent: Some(false),
                classification: "Divergente (oscilante)".into(),
                criterion: "Serie geométrica oscilante con r ≤ −1.".into(),
                exact_sum: None,
                numeric_sum: None,
            };
        }
        let classification = if is_alternating {
            let abs_term = strip_alternating_sign(term, &ne);
            match test_positive_series(&abs_term, var, &ne, k0).convergent {
                Some(true) => "Absolutamente convergente",
                Some(false) => "Condicionalmente convergente",
                None => "Convergente",
            }
        } else {
            "Convergente"
        };
        return SeriesVerdict {
            convergent: Some(true),
            classification: classification.into(),
            criterion: format!("Suma exacta calculable: S = {}.", text::linear(s)),
            exact_sum: Some(s.clone()),
            numeric_sum: numeric::approx(s),
        };
    }

    let abs_term = if is_alternating { strip_alternating_sign(term, &ne) } else { term.clone() };
    let abs_pos = test_positive_series(&abs_term, var, &ne, k0);

    if is_alternating {
        if abs_pos.convergent == Some(true) {
            return SeriesVerdict {
                convergent: Some(true),
                classification: "Absolutamente convergente".into(),
                criterion: format!("La serie de valores absolutos converge ({}).", abs_pos.criterion),
                exact_sum: None,
                numeric_sum: estimate_series_sum(term, var, k0, true),
            };
        }
        // Criterio de Leibniz: |a_n| decreciente y lim |a_n| = 0
        let decreasing = sample_vals.windows(2).all(|w| w[1].abs() <= w[0].abs() + 1e-14);
        let lim_zero = limit(&abs_term, var, &inf, Dir::Both).is_some_and(|v| v.is_zero() || numeric::approx(&v).is_some_and(|x| x.abs() < 1e-12));
        if decreasing && lim_zero {
            let cls = if abs_pos.convergent == Some(false) {
                "Condicionalmente convergente"
            } else {
                "Convergente"
            };
            return SeriesVerdict {
                convergent: Some(true),
                classification: cls.into(),
                criterion: "Criterio de Leibniz: serie alternada con |a_n| decreciente y lim |a_n| = 0.".into(),
                exact_sum: None,
                numeric_sum: estimate_series_sum(term, var, k0, true),
            };
        }
    }

    let mut verdict = abs_pos;
    if verdict.convergent == Some(true) && verdict.numeric_sum.is_none() {
        verdict.numeric_sum = estimate_series_sum(term, var, k0, false);
    }
    verdict
}

fn strip_alternating_sign(term: &Expr, ne: &Expr) -> Expr {
    let fs: Vec<Expr> = match term {
        Expr::Mul(v) => v.clone(),
        other => vec![other.clone()],
    };
    let mut kept = Vec::new();
    let mut stripped = false;
    for u in fs {
        match &u {
            Expr::Pow(b, e) if b.as_i64() == Some(-1) && !e.free_of(ne) => {
                stripped = true;
            }
            Expr::Num(n) if n.is_negative() => {
                kept.push(Expr::Num(n.neg()));
                stripped = true;
            }
            _ => kept.push(u),
        }
    }
    if stripped {
        simplify(&mul(kept))
    } else {
        func("abs", vec![term.clone()])
    }
}

fn test_positive_series(term: &Expr, var: &str, ne: &Expr, k0: i64) -> SeriesVerdict {
    let inf = Expr::inf();
    let n1 = add(vec![ne.clone(), Expr::int(1)]);

    // Suma directa sobre el término positivo (p. ej. 1/n → inf, 1/n² → π²/6).
    if let Some(s) = calculus::sum(term, var, &Expr::int(k0), &inf) {
        if s.is_infinite() {
            return SeriesVerdict {
                convergent: Some(false),
                classification: "Divergente".into(),
                criterion: "Serie de términos positivos divergente (p-serie con p ≤ 1 o geométrica |r| ≥ 1).".into(),
                exact_sum: None,
                numeric_sum: None,
            };
        }
        if !s.contains_und() {
            return SeriesVerdict {
                convergent: Some(true),
                classification: "Convergente".into(),
                criterion: format!("Suma exacta de valores absolutos: {}.", text::linear(&s)),
                exact_sum: Some(s),
                numeric_sum: None,
            };
        }
    }

    // 3. Criterio del cociente (D'Alembert): L = lim |a_{n+1} / a_n|
    let next = subst(term, ne, &n1);
    let ratio = simplify(&func("abs", vec![div(next, term.clone())]));
    if let Some(lim_r) = limit(&ratio, var, &inf, Dir::Both) {
        if lim_r.is_sym("inf") {
            return SeriesVerdict {
                convergent: Some(false),
                classification: "Divergente".into(),
                criterion: "Criterio del cociente (D'Alembert): lim |a_{n+1}/a_n| = +∞ > 1.".into(),
                exact_sum: None,
                numeric_sum: None,
            };
        }
        if let Some(rv) = numeric::approx(&lim_r) {
            if rv < 1.0 - 1e-12 {
                return SeriesVerdict {
                    convergent: Some(true),
                    classification: "Convergente".into(),
                    criterion: format!("Criterio del cociente (D'Alembert): L = {} < 1.", text::linear(&lim_r)),
                    exact_sum: None,
                    numeric_sum: None,
                };
            }
            if rv > 1.0 + 1e-12 {
                return SeriesVerdict {
                    convergent: Some(false),
                    classification: "Divergente".into(),
                    criterion: format!("Criterio del cociente (D'Alembert): L = {} > 1.", text::linear(&lim_r)),
                    exact_sum: None,
                    numeric_sum: None,
                };
            }
        }
    }

    // 4. Criterio de la raíz (Cauchy): L = lim |a_n|^(1/n)
    let root_expr = simplify(&pow(func("abs", vec![term.clone()]), div(Expr::int(1), ne.clone())));
    if let Some(lim_c) = limit(&root_expr, var, &inf, Dir::Both) {
        if lim_c.is_sym("inf") {
            return SeriesVerdict {
                convergent: Some(false),
                classification: "Divergente".into(),
                criterion: "Criterio de la raíz (Cauchy): lim |a_n|^(1/n) = +∞ > 1.".into(),
                exact_sum: None,
                numeric_sum: None,
            };
        }
        if let Some(cv) = numeric::approx(&lim_c) {
            if cv < 1.0 - 1e-12 {
                return SeriesVerdict {
                    convergent: Some(true),
                    classification: "Convergente".into(),
                    criterion: format!("Criterio de la raíz (Cauchy): L = {} < 1.", text::linear(&lim_c)),
                    exact_sum: None,
                    numeric_sum: None,
                };
            }
            if cv > 1.0 + 1e-12 {
                return SeriesVerdict {
                    convergent: Some(false),
                    classification: "Divergente".into(),
                    criterion: format!("Criterio de la raíz (Cauchy): L = {} > 1.", text::linear(&lim_c)),
                    exact_sum: None,
                    numeric_sum: None,
                };
            }
        }
    }

    // 5. Criterio de comparación en el límite con la p-serie 1/n^p
    if let (Some(v1), Some(v2)) = (numeric::eval_at(term, var, 1000.0), numeric::eval_at(term, var, 10000.0)) {
        if v1.abs() > 0.0 && v2.abs() > 0.0 && v1.is_finite() && v2.is_finite() {
            let p_est = -(v2.abs() / v1.abs()).ln() / 10.0f64.ln();
            // Redondea p a fracción sencilla (entero o semientero o tercio) si está muy cerca.
            let p_expr = snap_simple_rat(p_est);
            if let Some(pv) = numeric::approx(&p_expr) {
                let cmp = simplify(&mul(vec![func("abs", vec![term.clone()]), pow(ne.clone(), p_expr.clone())]));
                if let Some(lim_cmp) = limit(&cmp, var, &inf, Dir::Both) {
                    if let Some(lv) = numeric::approx(&lim_cmp) {
                        if lv > 1e-12 && lv.is_finite() {
                            let conv = pv > 1.0 + 1e-12;
                            return SeriesVerdict {
                                convergent: Some(conv),
                                classification: if conv { "Convergente".into() } else { "Divergente".into() },
                                criterion: format!(
                                    "Comparación en el límite con 1/{var}^({}): lim a_{var}·{var}^({}) = {} ∈ (0, ∞); p {} 1.",
                                    text::linear(&p_expr),
                                    text::linear(&p_expr),
                                    text::linear(&lim_cmp),
                                    if conv { ">" } else { "≤" }
                                ),
                                exact_sum: None,
                                numeric_sum: None,
                            };
                        }
                    }
                }
            }
        }
    }

    // 6. Criterio de Raabe: R = lim n·(1 − |a_{n+1}/a_n|)
    let raabe = simplify(&mul(vec![ne.clone(), sub(Expr::int(1), ratio)]));
    if let Some(lim_raabe) = limit(&raabe, var, &inf, Dir::Both) {
        if let Some(rv) = numeric::approx(&lim_raabe) {
            if rv > 1.0 + 1e-12 {
                return SeriesVerdict {
                    convergent: Some(true),
                    classification: "Convergente".into(),
                    criterion: format!("Criterio de Raabe: R = {} > 1.", text::linear(&lim_raabe)),
                    exact_sum: None,
                    numeric_sum: None,
                };
            }
            if rv < 1.0 - 1e-12 {
                return SeriesVerdict {
                    convergent: Some(false),
                    classification: "Divergente".into(),
                    criterion: format!("Criterio de Raabe: R = {} < 1.", text::linear(&lim_raabe)),
                    exact_sum: None,
                    numeric_sum: None,
                };
            }
        }
    }

    // 7. Criterio integral (p. ej. series de Bertrand 1/(n·ln(n)^p)): ∫_{k_start}^∞ f(x) dx
    let start = k0.max(2);
    if let Ok(iv) = calculus::definite(term, ne, &Expr::int(start), &inf) {
        if iv.is_infinite() {
            return SeriesVerdict {
                convergent: Some(false),
                classification: "Divergente".into(),
                criterion: format!("Criterio integral: ∫_{start}^∞ f({var}) d{var} diverge."),
                exact_sum: None,
                numeric_sum: None,
            };
        }
        if !iv.contains_und() {
            return SeriesVerdict {
                convergent: Some(true),
                classification: "Convergente".into(),
                criterion: format!("Criterio integral: ∫_{start}^∞ f({var}) d{var} = {} converge.", text::linear(&iv)),
                exact_sum: None,
                numeric_sum: None,
            };
        }
    }

    SeriesVerdict {
        convergent: None,
        classification: "Indeterminado".into(),
        criterion: "Los criterios automáticos no han podido decidir la convergencia.".into(),
        exact_sum: None,
        numeric_sum: None,
    }
}

fn snap_simple_rat(v: f64) -> Expr {
    for q in [1i64, 2, 3, 4, 6] {
        let p = (v * q as f64).round() as i64;
        if ((p as f64 / q as f64) - v).abs() < 0.04 {
            return Expr::frac(p, q);
        }
    }
    Expr::float((v * 100.0).round() / 100.0)
}

fn estimate_series_sum(term: &Expr, var: &str, k0: i64, alternating: bool) -> Option<f64> {
    let mut sum = 0.0;
    let max_n = if alternating { 2000 } else { 5000 };
    let mut last = 0.0;
    for j in k0..(k0 + max_n) {
        let v = numeric::eval_at(term, var, j as f64)?;
        if !v.is_finite() {
            return None;
        }
        sum += v;
        last = v;
        if j > k0 + 20 && v.abs() < 1e-13 * sum.abs().max(1.0) {
            return Some(sum);
        }
    }
    if alternating {
        // Promedio de Euler para el último término alternado
        Some(sum - 0.5 * last)
    } else if last.abs() < 1e-5 {
        Some(sum)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Tema 4: Dominio, Asíntotas, Continuidad y Función Inversa
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Asymptotes {
    /// Asíntotas verticales x = x₀
    pub vertical: Vec<Expr>,
    /// Asíntotas horizontales (dirección, y = L)
    pub horizontal: Vec<(String, Expr)>,
    /// Asíntotas oblicuas (dirección, y = m·x + n)
    pub oblique: Vec<(String, Expr)>,
}

/// Encuentra todas las asíntotas verticales, horizontales y oblicuas de `f(x)` (Tema 4.2).
pub fn asymptotes(f: &Expr, x: &str) -> Asymptotes {
    let xe = Expr::sym(x);
    let ye = Expr::sym("y");

    // 1. Candidatos a asíntotas verticales: polos del denominador, ceros de argumentos de log, polos de tan/cot/sec/csc.
    let mut cand: Vec<(f64, Expr)> = Vec::new();
    let mut push_zeros = |e: &Expr| {
        if !e.free_of(&xe) {
            if let Ok(sols) = solve::solve_one(e, x) {
                for s in sols.values {
                    if let Some(v) = numeric::approx(&s) {
                        if v.is_finite() {
                            cand.push((v, s));
                        }
                    }
                }
            }
        }
    };
    let (_, den) = num_den(&together(f));
    push_zeros(&den);
    fn collect_singular_args(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Fun(n, a) if n == "log" && a.len() == 1 && !a[0].free_of(x) => {
                out.push(a[0].clone());
                collect_singular_args(&a[0], x, out);
            }
            Expr::Pow(b, k) if k.as_num().is_some_and(|n| n.is_negative()) && !b.free_of(x) => {
                out.push((**b).clone());
                collect_singular_args(b, x, out);
            }
            _ => {
                for o in e.operands() {
                    collect_singular_args(o, x, out);
                }
            }
        }
    }
    let mut sargs = Vec::new();
    collect_singular_args(f, &xe, &mut sargs);
    for a in &sargs {
        push_zeros(a);
    }
    cand.sort_by(|a, b| a.0.total_cmp(&b.0));
    cand.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-8);

    let mut vertical = Vec::new();
    for (_, x0) in cand {
        let lp = limit(f, x, &x0, Dir::Plus);
        let lm = limit(f, x, &x0, Dir::Minus);
        let is_va = lp.as_ref().is_some_and(|v| v.is_infinite()) || lm.as_ref().is_some_and(|v| v.is_infinite());
        if is_va {
            vertical.push(Expr::eq(xe.clone(), x0));
        }
    }

    // 2. Horizontales y oblicuas en +∞ y −∞
    let mut horizontal = Vec::new();
    let mut oblique = Vec::new();
    for (dir_label, inf_sym) in [("+∞", Expr::inf()), ("−∞", Expr::minf())] {
        let l = limit(f, x, &inf_sym, Dir::Both);
        if let Some(ref lv) = l {
            if !lv.is_infinite() && !lv.contains_und() {
                horizontal.push((dir_label.into(), Expr::eq(ye.clone(), lv.clone())));
                continue;
            }
        }
        // Oblicua: m = lim f(x)/x ≠ 0 finito, n = lim (f(x) − m·x) finito
        let m_opt = limit(&div(f.clone(), xe.clone()), x, &inf_sym, Dir::Both);
        if let Some(m) = m_opt {
            if !m.is_infinite() && !m.contains_und() && !m.is_zero() && numeric::approx(&m).is_none_or(|v| v.abs() > 1e-12) {
                let n_opt = limit(&sub(f.clone(), mul(vec![m.clone(), xe.clone()])), x, &inf_sym, Dir::Both);
                if let Some(n) = n_opt {
                    if !n.is_infinite() && !n.contains_und() {
                        let line = simplify(&add(vec![mul(vec![m, xe.clone()]), n]));
                        oblique.push((dir_label.into(), Expr::eq(ye.clone(), line)));
                    }
                }
            }
        }
    }
    Asymptotes { vertical, horizontal, oblique }
}

#[derive(Clone, Debug)]
pub struct ContinuityReport {
    pub point: Expr,
    pub value: Option<Expr>,
    pub left: Option<Expr>,
    pub right: Option<Expr>,
    pub kind: String,
    pub detail: String,
}

/// Estudia la continuidad de `f(x)` en `x0` y clasifica la discontinuidad según el Tema 4.3.1.
pub fn continuity_at(f: &Expr, x: &str, x0: &Expr) -> ContinuityReport {
    let xe = Expr::sym(x);
    let raw_val = simplify(&subst(f, &xe, x0));
    let val_ok = !raw_val.contains_und()
        && !raw_val.is_infinite()
        && numeric::approx(&raw_val).is_none_or(|v| v.is_finite());
    let value = val_ok.then_some(raw_val);
    let left = limit(f, x, x0, Dir::Minus);
    let right = limit(f, x, x0, Dir::Plus);

    let is_fin = |o: &Option<Expr>| o.as_ref().is_some_and(|v| !v.is_infinite() && !v.contains_und());
    let is_inf = |o: &Option<Expr>| o.as_ref().is_some_and(|v| v.is_infinite());
    let is_none_or_und = |o: &Option<Expr>| o.as_ref().is_none_or(|v| v.contains_und());
    let eq_expr = |a: &Expr, b: &Expr| a == b || same(a, b) || numeric::approx(a).zip(numeric::approx(b)).is_some_and(|(u, v)| (u - v).abs() < 1e-9);

    let (kind, detail) = if is_none_or_und(&left) || is_none_or_und(&right) {
        (
            "Discontinuidad esencial de segunda especie".into(),
            "Al menos uno de los límites laterales no existe (oscila o queda fuera del dominio).".into(),
        )
    } else if is_fin(&left) && is_fin(&right) {
        let (l, r) = (left.as_ref().unwrap(), right.as_ref().unwrap());
        if eq_expr(l, r) {
            if let Some(ref v) = value {
                if eq_expr(v, l) {
                    ("Continua".into(), format!("lim⁻ = lim⁺ = f({}) = {}.", text::linear(x0), text::linear(v)))
                } else {
                    (
                        "Discontinuidad evitable".into(),
                        format!("Existe límite {} pero f({}) = {} (redefinir f({}) = {}).", text::linear(l), text::linear(x0), text::linear(v), text::linear(x0), text::linear(l)),
                    )
                }
            } else {
                (
                    "Discontinuidad evitable".into(),
                    format!("Existe límite {} pero la función no está definida en {} (redefinir f({}) = {}).", text::linear(l), text::linear(x0), text::linear(x0), text::linear(l)),
                )
            }
        } else {
            let jump = simplify(&func("abs", vec![sub(r.clone(), l.clone())]));
            (
                "Discontinuidad esencial de primera especie (salto finito)".into(),
                format!("lim⁻ = {}, lim⁺ = {} (salto = {}).", text::linear(l), text::linear(r), text::linear(&jump)),
            )
        }
    } else if is_inf(&left) && is_inf(&right) && left == right {
        (
            "Discontinuidad esencial de primera especie (tipo infinito)".into(),
            format!("Ambos límites laterales tienden a {}.", text::linear(left.as_ref().unwrap())),
        )
    } else {
        (
            "Discontinuidad esencial de primera especie (salto infinito)".into(),
            format!(
                "lim⁻ = {}, lim⁺ = {}.",
                left.as_ref().map(text::linear).unwrap_or_else(|| "no existe".into()),
                right.as_ref().map(text::linear).unwrap_or_else(|| "no existe".into())
            ),
        )
    };

    ContinuityReport { point: x0.clone(), value, left, right, kind, detail }
}

/// Busca puntos candidatos a discontinuidad de `f(x)` y clasifica cada uno.
pub fn discontinuities(f: &Expr, x: &str) -> Vec<ContinuityReport> {
    let xe = Expr::sym(x);
    let mut pts: Vec<(f64, Expr)> = Vec::new();
    let mut push_zeros = |e: &Expr| {
        if !e.free_of(&xe) {
            if let Ok(sols) = solve::solve_one(e, x) {
                for s in sols.values {
                    if let Some(v) = numeric::approx(&s) {
                        if v.is_finite() {
                            pts.push((v, s));
                        }
                    }
                }
            }
        }
    };
    let (_, den) = num_den(&together(f));
    push_zeros(&den);
    fn collect_breaks(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Fun(n, a) if n == "if" && a.len() >= 2 => {
                if let Expr::Rel(_, l, r) = &a[0] {
                    out.push(sub((**l).clone(), (**r).clone()));
                }
                for u in &a[1..] {
                    collect_breaks(u, x, out);
                }
            }
            Expr::Fun(n, a) if n == "log" && a.len() == 1 && !a[0].free_of(x) => {
                out.push(a[0].clone());
                collect_breaks(&a[0], x, out);
            }
            Expr::Pow(b, k) if k.as_num().is_some_and(|n| n.is_negative()) && !b.free_of(x) => {
                out.push((**b).clone());
                collect_breaks(b, x, out);
            }
            _ => {
                for o in e.operands() {
                    collect_breaks(o, x, out);
                }
            }
        }
    }
    let mut extras = Vec::new();
    collect_breaks(f, &xe, &mut extras);
    for e in &extras {
        push_zeros(e);
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    pts.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-8);
    pts.into_iter()
        .map(|(_, p)| continuity_at(f, x, &p))
        .filter(|r| r.kind != "Continua")
        .collect()
}

/// Calcula el dominio real de `f(x)` como lista de condiciones / restricciones (Tema 4.1).
pub fn domain(f: &Expr, x: &str) -> Result<Vec<Expr>, String> {
    let xe = Expr::sym(x);
    let mut conds: Vec<Expr> = Vec::new();
    // 1. Denominador ≠ 0
    let (_, den) = num_den(&together(f));
    if !den.free_of(&xe) {
        if let Ok(sols) = solve::solve_one(&den, x) {
            for s in sols.values {
                if numeric::approx(&s).is_some() {
                    conds.push(Expr::Rel(Rel::Ne, Box::new(xe.clone()), Box::new(s)));
                }
            }
        }
    }
    // 2. Restricciones de log, raíces pares, asin/acos, acosh, atanh
    fn collect_dom(e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Fun(n, a) if a.len() == 1 && !a[0].free_of(x) => {
                match n.as_str() {
                    "log" => out.push(Expr::Rel(Rel::Gt, Box::new(a[0].clone()), Box::new(Expr::int(0)))),
                    "asin" | "acos" => {
                        out.push(Expr::Rel(Rel::Ge, Box::new(sub(Expr::int(1), pow(a[0].clone(), Expr::int(2)))), Box::new(Expr::int(0))));
                    }
                    "acosh" => out.push(Expr::Rel(Rel::Ge, Box::new(a[0].clone()), Box::new(Expr::int(1)))),
                    "atanh" => {
                        out.push(Expr::Rel(Rel::Gt, Box::new(sub(Expr::int(1), pow(a[0].clone(), Expr::int(2)))), Box::new(Expr::int(0))));
                    }
                    _ => {}
                }
                collect_dom(&a[0], x, out);
            }
            Expr::Pow(b, k) if !b.free_of(x) => {
                if let Some(Num::Rat(r)) = k.as_num() {
                    if r.denom() % 2u32 == BigInt::from(0) {
                        let op = if k.as_num().is_some_and(|n| n.is_negative()) { Rel::Gt } else { Rel::Ge };
                        out.push(Expr::Rel(op, Box::new((**b).clone()), Box::new(Expr::int(0))));
                    } else if k.as_num().is_some_and(|n| n.is_negative()) {
                        out.push(Expr::Rel(Rel::Ne, Box::new((**b).clone()), Box::new(Expr::int(0))));
                    }
                }
                collect_dom(b, x, out);
                collect_dom(k, x, out);
            }
            _ => {
                for o in e.operands() {
                    collect_dom(o, x, out);
                }
            }
        }
    }
    let mut raw = Vec::new();
    collect_dom(f, &xe, &mut raw);
    let mut out = conds;
    for r in raw {
        match &r {
            Expr::Rel(Rel::Ne, lhs, _) => {
                if let Ok(sols) = solve::solve_one(lhs, x) {
                    for s in sols.values {
                        if numeric::approx(&s).is_some() {
                            let c = Expr::Rel(Rel::Ne, Box::new(xe.clone()), Box::new(s));
                            if !out.contains(&c) {
                                out.push(c);
                            }
                        }
                    }
                }
            }
            Expr::Rel(..) => {
                if let Ok(ineq) = solve::solve_ineq(&r, x) {
                    if !ineq.all {
                        for iv in ineq.intervals {
                            if !out.contains(&iv) {
                                out.push(iv);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if out.is_empty() {
        out.push(Expr::sym("all"));
    }
    Ok(out)
}

/// Función inversa f⁻¹(x) resolviendo y = f(x) para x (Tema 4.1.3).
pub fn inverse_fn(f: &Expr, x: &str) -> Result<Expr, String> {
    let y_tmp = Expr::sym("§y_inv");
    let eq = Expr::eq(y_tmp.clone(), f.clone());
    let sols = solve::solve_one(&eq, x)?;
    if sols.values.is_empty() {
        return Err("No he podido despejar la función inversa.".into());
    }
    let xe = Expr::sym(x);
    let mapped: Vec<Expr> = sols.values.into_iter().map(|s| ratsimp_if_smaller(&subst(&s, &y_tmp, &xe))).collect();
    if mapped.len() == 1 {
        Ok(mapped.into_iter().next().unwrap())
    } else {
        Ok(Expr::List(mapped))
    }
}

// ---------------------------------------------------------------------------
// Tema 5: Tangente, Normal, Derivabilidad, Extremos, Inflexión, TVM, Implícita
// ---------------------------------------------------------------------------

/// Ecuación de la recta tangente a y = f(x) en x = x₀ (Tema 5.1.4).
pub fn tangent_line(f: &Expr, x: &str, x0: &Expr) -> Result<Expr, String> {
    let xe = Expr::sym(x);
    let y0 = simplify(&subst(f, &xe, x0));
    if y0.contains_und() || y0.is_infinite() {
        return Err("La función no está definida en ese punto.".into());
    }
    let df = diff(f, &xe);
    let m = simplify(&subst(&df, &xe, x0));
    if m.contains_und() || m.is_infinite() {
        return Err("La función no es derivable en ese punto.".into());
    }
    let rhs = ratsimp_if_smaller(&expand(&add(vec![y0, mul(vec![m, sub(xe, x0.clone())])])));
    Ok(Expr::eq(Expr::sym("y"), rhs))
}

/// Ecuación de la recta normal a y = f(x) en x = x₀ (Tema 5.1.4).
pub fn normal_line(f: &Expr, x: &str, x0: &Expr) -> Result<Expr, String> {
    let xe = Expr::sym(x);
    let y0 = simplify(&subst(f, &xe, x0));
    if y0.contains_und() || y0.is_infinite() {
        return Err("La función no está definida en ese punto.".into());
    }
    let df = diff(f, &xe);
    let m = simplify(&subst(&df, &xe, x0));
    if m.contains_und() || m.is_infinite() {
        return Err("La función no es derivable en ese punto.".into());
    }
    if m.is_zero() {
        return Ok(Expr::eq(xe, x0.clone()));
    }
    let rhs = ratsimp_if_smaller(&expand(&sub(y0, div(sub(xe, x0.clone()), m))));
    Ok(Expr::eq(Expr::sym("y"), rhs))
}

#[derive(Clone, Debug)]
pub struct DiffReport {
    pub differentiable: bool,
    pub left: Option<Expr>,
    pub right: Option<Expr>,
    pub note: String,
}

/// Estudia la derivabilidad en `x0` mediante derivadas laterales f'(x₀⁻) y f'(x₀⁺) (Tema 5.1.2).
pub fn differentiability_at(f: &Expr, x: &str, x0: &Expr) -> DiffReport {
    let cont = continuity_at(f, x, x0);
    if cont.kind != "Continua" {
        return DiffReport {
            differentiable: false,
            left: None,
            right: None,
            note: format!("No derivable en {}: no es continua ({}).", text::linear(x0), cont.kind),
        };
    }
    let xe = Expr::sym(x);
    let h = Expr::sym("§h");
    let fx0 = cont.value.unwrap_or_else(|| subst(f, &xe, x0));
    let quot = div(sub(subst(f, &xe, &add(vec![x0.clone(), h.clone()])), fx0), h);
    let dl = limit(&quot, "§h", &Expr::int(0), Dir::Minus);
    let dr = limit(&quot, "§h", &Expr::int(0), Dir::Plus);
    let is_fin = |o: &Option<Expr>| o.as_ref().is_some_and(|v| !v.is_infinite() && !v.contains_und());
    if is_fin(&dl) && is_fin(&dr) {
        let (l, r) = (dl.as_ref().unwrap(), dr.as_ref().unwrap());
        if l == r || same(l, r) || numeric::approx(l).zip(numeric::approx(r)).is_some_and(|(u, v)| (u - v).abs() < 1e-9) {
            return DiffReport {
                differentiable: true,
                left: dl.clone(),
                right: dr,
                note: format!("Derivable en {}: f'({}⁻) = f'({}⁺) = {}.", text::linear(x0), text::linear(x0), text::linear(x0), text::linear(l)),
            };
        }
        return DiffReport {
            differentiable: false,
            left: dl.clone(),
            right: dr.clone(),
            note: format!(
                "No derivable en {} (punto anguloso): f'({}⁻) = {} ≠ f'({}⁺) = {}.",
                text::linear(x0),
                text::linear(x0),
                text::linear(l),
                text::linear(x0),
                text::linear(r)
            ),
        };
    }
    DiffReport {
        differentiable: false,
        left: dl,
        right: dr,
        note: format!("No derivable en {}: alguna derivada lateral no es finita.", text::linear(x0)),
    }
}

#[derive(Clone, Debug)]
pub struct ExtremumPoint {
    pub x: Expr,
    pub y: Expr,
    pub kind: String,
}

#[derive(Clone, Debug)]
pub struct ExtremaReport {
    pub locals: Vec<ExtremumPoint>,
    pub global_min: Option<(Expr, Expr)>,
    pub global_max: Option<(Expr, Expr)>,
}

/// Encuentra y clasifica extremos locales (y globales en `[a, b]` por Weierstrass) (Temas 4.3.2 y 5.3.2).
pub fn extrema(f: &Expr, x: &str, interval: Option<(&Expr, &Expr)>) -> Result<ExtremaReport, String> {
    let xe = Expr::sym(x);
    let df = ratsimp_if_smaller(&diff(f, &xe));
    let d2f = ratsimp_if_smaller(&diff(&df, &xe));
    let mut crit: Vec<(f64, Expr)> = Vec::new();
    if let Ok(sols) = solve::solve_one(&df, x) {
        for s in sols.values {
            if let Some(v) = numeric::approx(&s) {
                if v.is_finite() {
                    crit.push((v, s));
                }
            }
        }
    }
    // También puntos donde f' se anula o no está definida (p. ej. |x| o x^(2/3) en 0).
    let (_, df_den) = num_den(&together(&df));
    if !df_den.free_of(&xe) {
        if let Ok(sols) = solve::solve_one(&df_den, x) {
            for s in sols.values {
                if let Some(v) = numeric::approx(&s) {
                    if v.is_finite() && numeric::eval_at(f, x, v).is_some_and(|fv| fv.is_finite()) {
                        crit.push((v, s));
                    }
                }
            }
        }
    }
    crit.sort_by(|a, b| a.0.total_cmp(&b.0));
    crit.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-8);

    if let Some((a, b)) = interval {
        if let (Some(va), Some(vb)) = (numeric::approx(a), numeric::approx(b)) {
            let (lo, hi) = (va.min(vb), va.max(vb));
            crit.retain(|(v, _)| *v > lo + 1e-9 && *v < hi - 1e-9);
        }
    }

    let mut locals = Vec::new();
    for (xv, x_expr) in &crit {
        let y_expr = ratsimp_if_smaller(&subst(f, &xe, x_expr));
        if y_expr.contains_und() || y_expr.is_infinite() {
            continue;
        }
        // Criterio de derivadas de orden superior (f'', f''', f^(4)…) y respaldo por cambio de signo de f'.
        let mut kind = String::new();
        let d2v = numeric::eval_at(&d2f, x, *xv).filter(|v| v.is_finite());
        if let Some(v2) = d2v {
            if v2 > 1e-10 {
                kind = "mínimo local".into();
            } else if v2 < -1e-10 {
                kind = "máximo local".into();
            } else {
                // Derivadas de orden superior k = 3..6
                let mut cur = d2f.clone();
                for k in 3..=6 {
                    cur = diff(&cur, &xe);
                    if let Some(vk) = numeric::eval_at(&cur, x, *xv).filter(|v| v.is_finite() && v.abs() > 1e-10) {
                        kind = if k % 2 == 1 {
                            "punto de inflexión horizontal".into()
                        } else if vk > 0.0 {
                            "mínimo local".into()
                        } else {
                            "máximo local".into()
                        };
                        break;
                    }
                }
            }
        }
        if kind.is_empty() {
            let eps = 1e-5 * (1.0 + xv.abs());
            if let (Some(dl), Some(dr)) = (numeric::eval_at(&df, x, xv - eps), numeric::eval_at(&df, x, xv + eps)) {
                kind = if dl < 0.0 && dr > 0.0 {
                    "mínimo local".into()
                } else if dl > 0.0 && dr < 0.0 {
                    "máximo local".into()
                } else {
                    "punto crítico (no extremo)".into()
                };
            } else {
                kind = "punto crítico".into();
            }
        }
        locals.push(ExtremumPoint { x: x_expr.clone(), y: y_expr, kind });
    }

    // Extremos absolutos en [a, b] (Teorema de Weierstrass)
    let (mut global_min, mut global_max) = (None, None);
    if let Some((a, b)) = interval {
        let mut cands: Vec<(f64, Expr, Expr)> = Vec::new();
        for pt in [a.clone(), b.clone()] {
            let y = ratsimp_if_smaller(&subst(f, &xe, &pt));
            if let Some(yv) = numeric::approx(&y) {
                if yv.is_finite() {
                    cands.push((yv, pt, y));
                }
            }
        }
        for loc in &locals {
            if let Some(yv) = numeric::approx(&loc.y) {
                if yv.is_finite() {
                    cands.push((yv, loc.x.clone(), loc.y.clone()));
                }
            }
        }
        if let Some((_, xmin, ymin)) = cands.iter().min_by(|p, q| p.0.total_cmp(&q.0)) {
            global_min = Some((xmin.clone(), ymin.clone()));
        }
        if let Some((_, xmax, ymax)) = cands.iter().max_by(|p, q| p.0.total_cmp(&q.0)) {
            global_max = Some((xmax.clone(), ymax.clone()));
        }
    }

    Ok(ExtremaReport { locals, global_min, global_max })
}

/// Puntos de inflexión de `f(x)` (donde f'' cambia de signo, Tema 5.3.3).
pub fn inflection_points(f: &Expr, x: &str) -> Result<Vec<(Expr, Expr)>, String> {
    let xe = Expr::sym(x);
    let d2f = ratsimp_if_smaller(&diff_n(f, &xe, 2));
    let Ok(sols) = solve::solve_one(&d2f, x) else {
        return Ok(vec![]);
    };
    let mut out = Vec::new();
    for s in sols.values {
        let Some(xv) = numeric::approx(&s) else { continue };
        if !xv.is_finite() {
            continue;
        }
        let eps = 1e-5 * (1.0 + xv.abs());
        let (Some(vl), Some(vr)) = (numeric::eval_at(&d2f, x, xv - eps), numeric::eval_at(&d2f, x, xv + eps)) else {
            continue;
        };
        if vl * vr < 0.0 {
            let y = ratsimp_if_smaller(&subst(f, &xe, &s));
            out.push((s, y));
        }
    }
    Ok(out)
}

/// Teorema del Valor Medio (y Rolle si f(a) = f(b)): busca c ∈ (a, b) con f'(c) = (f(b) − f(a))/(b − a).
pub fn mean_value_theorem(f: &Expr, x: &str, a: &Expr, b: &Expr) -> Result<Vec<Expr>, String> {
    let xe = Expr::sym(x);
    let (Some(va), Some(vb)) = (numeric::approx(a), numeric::approx(b)) else {
        return Err("Los extremos del intervalo tienen que ser números.".into());
    };
    if (vb - va).abs() < 1e-12 {
        return Err("Los extremos del intervalo tienen que ser distintos.".into());
    }
    let fa = subst(f, &xe, a);
    let fb = subst(f, &xe, b);
    let slope = ratsimp_if_smaller(&div(sub(fb, fa), sub(b.clone(), a.clone())));
    let df = diff(f, &xe);
    let eq = Expr::eq(df, slope);
    let sols = solve::solve_one(&eq, x)?;
    let (lo, hi) = (va.min(vb), va.max(vb));
    let tol = 1e-9 * (1.0 + lo.abs().max(hi.abs()));
    Ok(sols
        .values
        .into_iter()
        .filter(|c| numeric::approx(c).is_some_and(|v| v > lo + tol && v < hi - tol))
        .collect())
}

/// Derivación implícita: dada F(x, y) = 0, calcula dy/dx = −(∂F/∂x)/(∂F/∂y).
pub fn implicit_diff(eq: &Expr, y: &str, x: &str) -> Result<Expr, String> {
    let f = solve::to_zero(eq);
    let fx = diff(&f, &Expr::sym(x));
    let fy = diff(&f, &Expr::sym(y));
    if fy.is_zero() {
        return Err(format!("La ecuación no depende de {y} (∂F/∂{y} = 0)."));
    }
    Ok(ratsimp_if_smaller(&neg(div(fx, fy))))
}

// ---------------------------------------------------------------------------
// Tema 6: Sumas de Riemann, Área entre curvas, Longitud de arco, Volumen
// ---------------------------------------------------------------------------

/// Suma de Riemann de `f` en `[a, b]` con `n` subintervalos (izq, der, medio), simbólica o numérica.
pub fn riemann_sum(f: &Expr, x: &str, a: &Expr, b: &Expr, n: &Expr, kind: &str) -> Result<Expr, String> {
    let xe = Expr::sym(x);
    let h = div(sub(b.clone(), a.clone()), n.clone());
    let k = Expr::sym("§rk");
    let (ck, lo, hi) = match kind {
        "left" | "izq" | "izquierda" => (add(vec![a.clone(), mul(vec![k.clone(), h.clone()])]), Expr::int(0), sub(n.clone(), Expr::int(1))),
        "mid" | "medio" | "punto_medio" => (
            add(vec![a.clone(), mul(vec![add(vec![k.clone(), Expr::frac(1, 2)]), h.clone()])]),
            Expr::int(0),
            sub(n.clone(), Expr::int(1)),
        ),
        _ => (add(vec![a.clone(), mul(vec![k.clone(), h.clone()])]), Expr::int(1), n.clone()),
    };
    let term = mul(vec![h, subst(f, &xe, &ck)]);
    calculus::sum(&term, "§rk", &lo, &hi).ok_or_else(|| "No he podido evaluar esta suma de Riemann de forma cerrada.".into())
}

/// Área encerrada entre `f(x)` y `g(x)` (o el eje OX si g es `None`) en `[a, b]` (Tema 6.6.1).
pub fn area_between(f: &Expr, g: Option<&Expr>, x: &str, a: &Expr, b: &Expr) -> Result<Expr, String> {
    let diff_fg = match g {
        Some(gv) => sub(f.clone(), gv.clone()),
        None => f.clone(),
    };
    let integrand = func("abs", vec![diff_fg]);
    let xe = Expr::sym(x);
    if let Ok(exact) = calculus::definite(&integrand, &xe, a, b) {
        if !exact.contains_und() {
            return Ok(exact);
        }
    }
    let (Some(va), Some(vb)) = (numeric::approx(a), numeric::approx(b)) else {
        return Err("No he podido calcular el área simbólica ni numéricamente.".into());
    };
    let g_fn = |t: f64| numeric::eval_at(&integrand, x, t).unwrap_or(f64::NAN);
    numeric::integrate_expr(&integrand, x, &g_fn, va, vb)
        .filter(|v| v.is_finite())
        .map(Expr::float)
        .ok_or_else(|| "No he podido calcular el área.".into())
}

/// Longitud de arco de curva y = f(x) o paramétrica [x(t), y(t)(, z(t))] en [a, b] (Tema 6.6.2).
pub fn arc_length(spec: &Expr, t: &str, a: &Expr, b: &Expr) -> Result<Expr, String> {
    let te = Expr::sym(t);
    let integrand = match spec {
        Expr::List(comps) if comps.len() == 2 || comps.len() == 3 => {
            let sqs: Vec<Expr> = comps.iter().map(|c| pow(diff(c, &te), Expr::int(2))).collect();
            sqrt(ratsimp_if_smaller(&add(sqs)))
        }
        _ => {
            let df = diff(spec, &te);
            sqrt(ratsimp_if_smaller(&add(vec![Expr::int(1), pow(df, Expr::int(2))])))
        }
    };
    if let Ok(exact) = calculus::definite(&integrand, &te, a, b) {
        if !exact.contains_und() {
            return Ok(exact);
        }
    }
    let (Some(va), Some(vb)) = (numeric::approx(a), numeric::approx(b)) else {
        return Err("No he podido calcular la longitud de arco.".into());
    };
    let g_fn = |u: f64| numeric::eval_at(&integrand, t, u).unwrap_or(f64::NAN);
    numeric::integrate_expr(&integrand, t, &g_fn, va, vb)
        .filter(|v| v.is_finite())
        .map(Expr::float)
        .ok_or_else(|| "No he podido calcular la longitud de arco.".into())
}

/// Volumen de revolución alrededor del eje OX: π · ∫_a^b f(x)² dx.
pub fn volume_rev(f: &Expr, x: &str, a: &Expr, b: &Expr) -> Result<Expr, String> {
    let integrand = mul(vec![Expr::pi(), pow(f.clone(), Expr::int(2))]);
    let xe = Expr::sym(x);
    if let Ok(exact) = calculus::definite(&integrand, &xe, a, b) {
        if !exact.contains_und() {
            return Ok(exact);
        }
    }
    let (Some(va), Some(vb)) = (numeric::approx(a), numeric::approx(b)) else {
        return Err("No he podido calcular el volumen.".into());
    };
    let g_fn = |u: f64| numeric::eval_at(&integrand, x, u).unwrap_or(f64::NAN);
    numeric::integrate_expr(&integrand, x, &g_fn, va, vb)
        .filter(|v| v.is_finite())
        .map(Expr::float)
        .ok_or_else(|| "No he podido calcular el volumen.".into())
}

// ---------------------------------------------------------------------------
// Tema 7: Bisección, Secante, Punto fijo y Convergencia global de Newton
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct BisectionResult {
    pub root: f64,
    pub iterations: usize,
    pub min_iterations: usize,
    pub error_bound: f64,
    pub trace: Vec<(usize, f64, f64, f64, f64)>, // (n, a_n, b_n, x_n, f(x_n))
}

/// Método de bisección del Tema 7.2: comprueba Bolzano, calcula el número mínimo de
/// iteraciones necesarias para garantizar error < tol y devuelve raíz, cota y traza.
pub fn bisection(f: &Expr, x: &str, mut a: f64, mut b: f64, tol: f64, fixed_n: Option<usize>) -> Result<BisectionResult, String> {
    let fz = solve::to_zero(f);
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    let fa0 = numeric::eval_at(&fz, x, a).filter(|v| v.is_finite()).ok_or("No se puede evaluar la función en el extremo izquierdo.")?;
    let fb0 = numeric::eval_at(&fz, x, b).filter(|v| v.is_finite()).ok_or("No se puede evaluar la función en el extremo derecho.")?;
    if fa0 == 0.0 {
        return Ok(BisectionResult { root: a, iterations: 0, min_iterations: 0, error_bound: 0.0, trace: vec![(0, a, b, a, 0.0)] });
    }
    if fb0 == 0.0 {
        return Ok(BisectionResult { root: b, iterations: 0, min_iterations: 0, error_bound: 0.0, trace: vec![(0, a, b, b, 0.0)] });
    }
    if fa0 * fb0 > 0.0 {
        return Err(format!("No se cumple el teorema de Bolzano: f({a}) = {fa0} y f({b}) = {fb0} tienen el mismo signo."));
    }
    let width0 = b - a;
    let tol = tol.abs().max(1e-15);
    // |x_n − s| ≤ (b − a) / 2^(n + 1) < tol  =>  n + 1 > log₂((b − a)/tol)
    let min_iter = if width0 <= tol { 1 } else { ((width0 / tol).log2().ceil().max(1.0)) as usize };
    let max_iter = fixed_n.unwrap_or(min_iter).min(200);
    let mut fa = fa0;
    let mut trace = Vec::new();
    let mut xn = 0.5 * (a + b);
    let mut iters = 0usize;
    for k in 0..max_iter {
        xn = 0.5 * (a + b);
        let fx = numeric::eval_at(&fz, x, xn).filter(|v| v.is_finite()).ok_or("La función no se puede evaluar en un punto interior.")?;
        iters = k + 1;
        if trace.len() < 40 {
            trace.push((k, a, b, xn, fx));
        }
        if fx == 0.0 {
            return Ok(BisectionResult { root: xn, iterations: iters, min_iterations: min_iter, error_bound: 0.0, trace });
        }
        if fa * fx < 0.0 {
            b = xn;
        } else {
            a = xn;
            fa = fx;
        }
        if fixed_n.is_none() && 0.5 * (b - a) < tol {
            break;
        }
    }
    let error_bound = width0 / 2.0f64.powi(iters as i32);
    Ok(BisectionResult { root: xn, iterations: iters, min_iterations: min_iter, error_bound, trace })
}

/// Método de la secante para f(x) = 0 a partir de x₀ y x₁.
pub fn secant(f: &Expr, x: &str, mut x0: f64, mut x1: f64, tol: f64) -> Result<(f64, usize), String> {
    let fz = solve::to_zero(f);
    let tol = tol.abs().max(1e-15);
    let mut f0 = numeric::eval_at(&fz, x, x0).filter(|v| v.is_finite()).ok_or("No se puede evaluar f(x₀).")?;
    let mut f1 = numeric::eval_at(&fz, x, x1).filter(|v| v.is_finite()).ok_or("No se puede evaluar f(x₁).")?;
    for k in 1..=200 {
        let den = f1 - f0;
        if den.abs() < 1e-16 {
            return Err("El método de la secante se detiene porque f(x₁) ≈ f(x₀).".into());
        }
        let x2 = x1 - f1 * (x1 - x0) / den;
        if !x2.is_finite() {
            return Err("El método de la secante diverge.".into());
        }
        if (x2 - x1).abs() <= tol.max(1e-15 * x2.abs()) {
            return Ok((x2, k));
        }
        x0 = x1;
        f0 = f1;
        x1 = x2;
        f1 = numeric::eval_at(&fz, x, x1).filter(|v| v.is_finite()).ok_or("No se puede evaluar la función en una iteración.")?;
    }
    Err("El método de la secante no converge en 200 pasos.".into())
}

/// Iteración de punto fijo x_{n+1} = g(x_n) desde x₀.
pub fn fixed_point(g: &Expr, x: &str, mut x0: f64, tol: f64) -> Result<(f64, usize), String> {
    let tol = tol.abs().max(1e-15);
    for k in 1..=500 {
        let x1 = numeric::eval_at(g, x, x0).filter(|v| v.is_finite()).ok_or("No se puede evaluar g(x).")?;
        if (x1 - x0).abs() <= tol.max(1e-15 * x1.abs()) {
            return Ok((x1, k));
        }
        x0 = x1;
    }
    Err("La iteración de punto fijo no converge en 500 pasos (¿|g'(x)| ≥ 1?).".into())
}

/// Comprueba las hipótesis del Teorema 7.3.1 (convergencia global de Newton-Raphson) en [a, b] desde x₀.
pub fn newton_convergence_check(f: &Expr, x: &str, mut a: f64, mut b: f64, x0: f64) -> Result<String, String> {
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    let fz = solve::to_zero(f);
    let xe = Expr::sym(x);
    let df = diff(&fz, &xe);
    let d2f = diff(&df, &xe);
    let fa = numeric::eval_at(&fz, x, a).ok_or("No se puede evaluar f(a).")?;
    let fb = numeric::eval_at(&fz, x, b).ok_or("No se puede evaluar f(b).")?;
    let cond1 = fa * fb < 0.0;
    let mut d1_signs = (false, false);
    let mut d2_signs = (false, false);
    let samples = 200;
    for i in 0..=samples {
        let t = a + (b - a) * (i as f64) / (samples as f64);
        if let Some(v1) = numeric::eval_at(&df, x, t) {
            if v1 > 1e-12 { d1_signs.0 = true; }
            if v1 < -1e-12 { d1_signs.1 = true; }
        }
        if let Some(v2) = numeric::eval_at(&d2f, x, t) {
            if v2 > 1e-12 { d2_signs.0 = true; }
            if v2 < -1e-12 { d2_signs.1 = true; }
        }
    }
    let cond2 = !(d1_signs.0 && d1_signs.1);
    let cond3 = !(d2_signs.0 && d2_signs.1);
    let fx0 = numeric::eval_at(&fz, x, x0).ok_or("No se puede evaluar f(x₀).")?;
    let d2x0 = numeric::eval_at(&d2f, x, x0).ok_or("No se puede evaluar f''(x₀).")?;
    let cond4 = x0 >= a && x0 <= b && fx0 * d2x0 > 0.0;
    let ok = cond1 && cond2 && cond3 && cond4;
    Ok(format!(
        "Teorema de convergencia global de Newton-Raphson en [{a}, {b}] con x₀ = {x0}:\n\
         • (i) Bolzano f(a)·f(b) < 0: {}\n\
         • (ii) f'(x) ≠ 0 en [a, b]: {}\n\
         • (iii) f''(x) no cambia de signo en [a, b]: {}\n\
         • (iv) Regla de Fourier f(x₀)·f''(x₀) > 0: {}\n\
         → {}",
        if cond1 { "Sí" } else { "No" },
        if cond2 { "Sí" } else { "No" },
        if cond3 { "Sí" } else { "No" },
        if cond4 { "Sí" } else { "No" },
        if ok {
            "Convergencia global garantizada a la única raíz en (a, b)."
        } else {
            "No se garantizan todas las hipótesis globales (aunque puede converger localmente)."
        }
    ))
}

// ---------------------------------------------------------------------------
// Tema 8: Cota teórica del error de interpolación
// ---------------------------------------------------------------------------

/// Calcula la cota teórica |E_n(x)| ≤ M / (n+1)! · Π |x − x_i| (Tema 8.1.3).
pub fn interp_error_bound(f: &Expr, x: &str, nodes: &[f64], eval_x: f64) -> Result<(f64, f64), String> {
    if nodes.is_empty() || nodes.len() > 14 {
        return Err("Se necesitan entre 1 y 14 nodos para acotar el error de interpolación.".into());
    }
    let deg_plus_1 = nodes.len();
    let dn = diff_n(f, &Expr::sym(x), deg_plus_1);
    let lo = nodes.iter().copied().fold(eval_x, f64::min);
    let hi = nodes.iter().copied().fold(eval_x, f64::max);
    let max_d = max_abs_on(&dn, x, lo, hi).ok_or("No he podido acotar la derivada en el intervalo.")?;
    let mut fact = 1.0f64;
    for k in 2..=deg_plus_1 {
        fact *= k as f64;
    }
    let prod: f64 = nodes.iter().map(|&xi| (eval_x - xi).abs()).product();
    Ok((max_d / fact * prod, max_d))
}

// ---------------------------------------------------------------------------
// Tema 9: Fórmulas de integración numérica (simple, compuesta, Gauss) y error
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum QuadRule {
    RectLeft,
    RectRight,
    Midpoint,
    Trapezoid,
    Simpson,
}

impl QuadRule {
    pub fn from_name(s: &str) -> Option<QuadRule> {
        match s {
            "rect_left" | "rectangulo_izq" | "rectangulo" | "left" | "izq" => Some(QuadRule::RectLeft),
            "rect_right" | "rectangulo_der" | "right" | "der" => Some(QuadRule::RectRight),
            "midpoint" | "punto_medio" | "mid" => Some(QuadRule::Midpoint),
            "trapezoid" | "trapecio" | "trapecios" => Some(QuadRule::Trapezoid),
            "simpson" => Some(QuadRule::Simpson),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            QuadRule::RectLeft => "Rectángulo izquierda",
            QuadRule::RectRight => "Rectángulo derecha",
            QuadRule::Midpoint => "Punto medio",
            QuadRule::Trapezoid => "Trapecio",
            QuadRule::Simpson => "Simpson",
        }
    }
}

/// Aplica la regla de cuadratura simple (`n = 1`) o compuesta (`n > 1`) del Tema 9.
/// Para `n` pequeño y datos exactos, devuelve expresión exacta; si no, decimal en `f64`.
pub fn quad_rule(f: &Expr, x: &str, a: &Expr, b: &Expr, n: usize, rule: QuadRule) -> Result<Expr, String> {
    if n == 0 || n > 2_000_000 {
        return Err("El número de subintervalos n tiene que estar entre 1 y 2 000 000.".into());
    }
    let xe = Expr::sym(x);
    let exact_ok = n <= 12 && !has_float(f) && !has_float(a) && !has_float(b);
    if exact_ok {
        let n_expr = Expr::int(n as i64);
        let h = div(sub(b.clone(), a.clone()), n_expr);
        let at = |t: Expr| simplify(&subst(f, &xe, &t));
        let xj = |j: usize| add(vec![a.clone(), mul(vec![Expr::int(j as i64), h.clone()])]);
        let res = match rule {
            QuadRule::RectLeft => mul(vec![h.clone(), add((0..n).map(|j| at(xj(j))).collect())]),
            QuadRule::RectRight => mul(vec![h.clone(), add((1..=n).map(|j| at(xj(j))).collect())]),
            QuadRule::Midpoint => mul(vec![
                h.clone(),
                add((0..n).map(|j| at(add(vec![xj(j), mul(vec![Expr::frac(1, 2), h.clone()])]))).collect()),
            ]),
            QuadRule::Trapezoid => {
                let mut sum_t = vec![at(a.clone()), at(b.clone())];
                for j in 1..n {
                    sum_t.push(mul(vec![Expr::int(2), at(xj(j))]));
                }
                mul(vec![div(h, Expr::int(2)), add(sum_t)])
            }
            QuadRule::Simpson => {
                let mut sum_s = vec![at(a.clone()), at(b.clone())];
                for j in 1..n {
                    sum_s.push(mul(vec![Expr::int(2), at(xj(j))]));
                }
                for j in 0..n {
                    let mid = add(vec![xj(j), mul(vec![Expr::frac(1, 2), h.clone()])]);
                    sum_s.push(mul(vec![Expr::int(4), at(mid)]));
                }
                mul(vec![div(h, Expr::int(6)), add(sum_s)])
            }
        };
        if !res.contains_und() {
            return Ok(ratsimp_if_smaller(&res));
        }
    }
    let va = numeric::approx(a).ok_or("El extremo inferior tiene que ser un número.")?;
    let vb = numeric::approx(b).ok_or("El extremo superior tiene que ser un número.")?;
    let fast = numeric::FastExpr::compile(f, &[x]);
    let eval = |t: f64| -> Result<f64, String> {
        let v = match &fast {
            Some(fe) => fe.eval(&[t]),
            None => numeric::eval_at(f, x, t).unwrap_or(f64::NAN),
        };
        if v.is_finite() { Ok(v) } else { Err(format!("La función no se puede evaluar en {x} = {t}.")) }
    };
    let h = (vb - va) / n as f64;
    let total = match rule {
        QuadRule::RectLeft => {
            let mut s = 0.0;
            for j in 0..n {
                s += eval(va + j as f64 * h)?;
            }
            h * s
        }
        QuadRule::RectRight => {
            let mut s = 0.0;
            for j in 1..=n {
                s += eval(va + j as f64 * h)?;
            }
            h * s
        }
        QuadRule::Midpoint => {
            let mut s = 0.0;
            for j in 0..n {
                s += eval(va + (j as f64 + 0.5) * h)?;
            }
            h * s
        }
        QuadRule::Trapezoid => {
            let mut s = 0.5 * (eval(va)? + eval(vb)?);
            for j in 1..n {
                s += eval(va + j as f64 * h)?;
            }
            h * s
        }
        QuadRule::Simpson => {
            let mut s = eval(va)? + eval(vb)?;
            for j in 1..n {
                s += 2.0 * eval(va + j as f64 * h)?;
            }
            for j in 0..n {
                s += 4.0 * eval(va + (j as f64 + 0.5) * h)?;
            }
            h / 6.0 * s
        }
    };
    Ok(Expr::float(total))
}

/// Cuadratura de Gauss-Legendre de `n` puntos en `[a, b]` (exacta para polinomios de grado ≤ 2n−1).
pub fn gauss_legendre(f: &Expr, x: &str, a: f64, b: f64, n: usize) -> Result<f64, String> {
    if !(1..=64).contains(&n) {
        return Err("gauss_quad: el número de nodos n tiene que estar entre 1 y 64.".into());
    }
    let pi = std::f64::consts::PI;
    let mid = 0.5 * (a + b);
    let half = 0.5 * (b - a);
    let mut total = 0.0;
    let m = n.div_ceil(2);
    for i in 0..m {
        // Semilla inicial de Tricomi para la raíz i-ésima de P_n(z)
        let mut z = (pi * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
        let mut pp = 1.0;
        for _ in 0..30 {
            let (mut p1, mut p2) = (1.0, 0.0);
            for j in 1..=n {
                let p3 = p2;
                p2 = p1;
                p1 = ((2.0 * j as f64 - 1.0) * z * p2 - (j as f64 - 1.0) * p3) / j as f64;
            }
            pp = n as f64 * (z * p1 - p2) / (z * z - 1.0);
            let dz = p1 / pp;
            z -= dz;
            if dz.abs() < 1e-15 {
                break;
            }
        }
        let w = 2.0 / ((1.0 - z * z) * pp * pp);
        let x_left = mid - half * z;
        let x_right = mid + half * z;
        let fl = numeric::eval_at(f, x, x_left).filter(|v| v.is_finite()).ok_or("No se puede evaluar f en un nodo de Gauss.")?;
        if i == m - 1 && n % 2 == 1 {
            total += w * fl;
        } else {
            let fr = numeric::eval_at(f, x, x_right).filter(|v| v.is_finite()).ok_or("No se puede evaluar f en un nodo de Gauss.")?;
            total += w * (fl + fr);
        }
    }
    Ok(half * total)
}

#[derive(Clone, Debug)]
pub struct QuadErrorReport {
    pub rule: QuadRule,
    pub n: usize,
    pub max_deriv: f64,
    pub error_bound: f64,
    pub approx_value: f64,
}

/// Cota teórica de error de las fórmulas compuestas del Tema 9:
/// - Si `n_or_tol >= 1.0`: interpreta como `n` subintervalos y calcula la cota de error.
/// - Si `0 < n_or_tol < 1.0`: interpreta como tolerancia `ε`, halla el mínimo `n` que garantiza
///   `|e(f)| < ε` y calcula la aproximación compuesta con ese `n`.
pub fn quad_error_analysis(f: &Expr, x: &str, a: f64, b: f64, rule: QuadRule, n_or_tol: f64) -> Result<QuadErrorReport, String> {
    let (order, denom, power): (usize, f64, i32) = match rule {
        QuadRule::RectLeft | QuadRule::RectRight => (1, 2.0, 1),
        QuadRule::Midpoint => (2, 24.0, 2),
        QuadRule::Trapezoid => (2, 12.0, 2),
        QuadRule::Simpson => (4, 2880.0, 4),
    };
    let len = (b - a).abs();
    let deriv = diff_n(f, &Expr::sym(x), order);
    let max_d = max_abs_on(&deriv, x, a.min(b), a.max(b)).ok_or("No he podido acotar la derivada de la función en el intervalo.")?;
    // |e(f)| ≤ len * h^power / denom * max_d = len^(power+1) * max_d / (denom * n^power)
    let coeff = len.powi(power + 1) * max_d / denom;
    let n = if n_or_tol >= 1.0 {
        n_or_tol.round().max(1.0) as usize
    } else if n_or_tol > 0.0 {
        if coeff <= 0.0 {
            1
        } else {
            ((coeff / n_or_tol).powf(1.0 / power as f64).ceil().max(1.0)) as usize
        }
    } else {
        return Err("Indica un número de subintervalos n ≥ 1 o una tolerancia ε ∈ (0, 1).".into());
    };
    let error_bound = coeff / (n as f64).powi(power);
    let val_expr = quad_rule(f, x, &Expr::float(a), &Expr::float(b), n, rule)?;
    let approx_value = numeric::approx(&val_expr).unwrap_or(f64::NAN);
    Ok(QuadErrorReport { rule, n, max_deriv: max_d, error_bound, approx_value })
}

/// Estima `max_{t ∈ [lo, hi]} |e(t)|` muestreando densamente el intervalo (incluyendo extremos).
fn max_abs_on(e: &Expr, x: &str, lo: f64, hi: f64) -> Option<f64> {
    let fast = numeric::FastExpr::compile(e, &[x]);
    let samples = 2000usize;
    let mut best = 0.0f64;
    let mut any = false;
    for i in 0..=samples {
        let t = lo + (hi - lo) * (i as f64) / (samples as f64);
        let v = match &fast {
            Some(fe) => fe.eval(&[t]),
            None => numeric::eval_at(e, x, t).unwrap_or(f64::NAN),
        };
        if v.is_finite() {
            best = best.max(v.abs());
            any = true;
        }
    }
    any.then_some(best)
}

fn has_float(e: &Expr) -> bool {
    matches!(e, Expr::Num(Num::Float(_))) || e.operands().into_iter().any(has_float)
}

// ---------------------------------------------------------------------------
// Cálculo en varias variables: integrales múltiples, extremos Hessiano,
// multiplicadores de Lagrange, Taylor multivariable, plano tangente,
// derivada direccional, integral de línea y potencial escalar.
// ---------------------------------------------------------------------------

/// Integral iterada doble o triple (simbólica con respaldo numérico).
/// `dims`: lista de `(var, a, b)` de exterior a interior (p. ej. `[(x, 0, 1), (y, 0, x)]`).
pub fn integrate_multiple(f: &Expr, dims: &[(String, Expr, Expr)]) -> Result<Expr, String> {
    if dims.is_empty() {
        return Ok(f.clone());
    }
    // Intento simbólico desde dentro hacia fuera.
    let mut cur = f.clone();
    let mut sym_ok = true;
    for (v, a, b) in dims.iter().rev() {
        match calculus::definite(&cur, &Expr::sym(v), a, b) {
            Ok(val) if !val.contains_und() => cur = val,
            _ => {
                sym_ok = false;
                break;
            }
        }
    }
    if sym_ok {
        return Ok(cur);
    }
    // Respaldo numérico por cuadratura iterada (2D o 3D).
    if dims.len() == 2 {
        let (x, xa, xb) = &dims[0];
        let (y, ya, yb) = &dims[1];
        let x0 = numeric::approx(xa).ok_or("No he podido evaluar los límites exteriores numéricamente.")?;
        let x1 = numeric::approx(xb).ok_or("No he podido evaluar los límites exteriores numéricamente.")?;
        let inner = |xv: f64| -> f64 {
            let y0 = match numeric::eval_at(ya, x, xv) {
                Some(v) if v.is_finite() => v,
                _ => return f64::NAN,
            };
            let y1 = match numeric::eval_at(yb, x, xv) {
                Some(v) if v.is_finite() => v,
                _ => return f64::NAN,
            };
            let g = |yv: f64| {
                numeric::eval_with(f, &|s| if s == x { Some(xv) } else if s == y { Some(yv) } else { None })
                    .unwrap_or(f64::NAN)
            };
            numeric::integrate_numeric(&g, y0, y1).unwrap_or(f64::NAN)
        };
        return numeric::integrate_numeric(&inner, x0, x1)
            .filter(|v| v.is_finite())
            .map(Expr::float)
            .ok_or_else(|| "No he podido calcular esta integral doble.".into());
    }
    if dims.len() == 3 {
        let (x, xa, xb) = &dims[0];
        let (y, ya, yb) = &dims[1];
        let (z, za, zb) = &dims[2];
        let x0 = numeric::approx(xa).ok_or("Los límites exteriores tienen que ser numéricos.")?;
        let x1 = numeric::approx(xb).ok_or("Los límites exteriores tienen que ser numéricos.")?;
        // Cuadratura de Gauss-Legendre 8×8×8 para triple integral numérica rápida y precisa
        let gl8 = |lo: f64, hi: f64, g: &dyn Fn(f64) -> f64| -> f64 {
            const NODES: [f64; 4] = [0.183_434_642_495_649_8, 0.525_532_409_916_329, 0.796_666_477_413_626_7, 0.960_289_856_497_536_3];
            const W: [f64; 4] = [0.362_683_783_378_362, 0.313_706_645_877_887_3, 0.222_381_034_453_374_5, 0.101_228_536_290_376_3];
            let mid = 0.5 * (lo + hi);
            let half = 0.5 * (hi - lo);
            let mut s = 0.0;
            for i in 0..4 {
                s += W[i] * (g(mid - half * NODES[i]) + g(mid + half * NODES[i]));
            }
            half * s
        };
        let v = gl8(x0, x1, &|xv| {
            let y0 = numeric::eval_at(ya, x, xv).unwrap_or(f64::NAN);
            let y1 = numeric::eval_at(yb, x, xv).unwrap_or(f64::NAN);
            gl8(y0, y1, &|yv| {
                let z0 = numeric::eval_with(za, &|s| if s == x { Some(xv) } else if s == y { Some(yv) } else { None }).unwrap_or(f64::NAN);
                let z1 = numeric::eval_with(zb, &|s| if s == x { Some(xv) } else if s == y { Some(yv) } else { None }).unwrap_or(f64::NAN);
                gl8(z0, z1, &|zv| {
                    numeric::eval_with(f, &|s| if s == x { Some(xv) } else if s == y { Some(yv) } else if s == z { Some(zv) } else { None })
                        .unwrap_or(f64::NAN)
                })
            })
        });
        if v.is_finite() {
            return Ok(Expr::float(v));
        }
    }
    Err("No he podido calcular la integral múltiple.".into())
}

/// Puntos críticos y clasificación por matriz Hessiana de f(x₁, …, xₙ).
pub fn extrema_multivar(f: &Expr, vars: &[String]) -> Result<Vec<(Vec<Expr>, Expr, String)>, String> {
    if vars.len() < 2 {
        return Err("Se necesitan al menos 2 variables.".into());
    }
    let ves: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
    let grad: Vec<Expr> = ves.iter().map(|v| ratsimp_if_smaller(&diff(f, v))).collect();
    let sols = solve::solve_system(&grad, vars)?;
    let hess: Vec<Vec<Expr>> = grad
        .iter()
        .map(|g| ves.iter().map(|v| ratsimp_if_smaller(&diff(g, v))).collect())
        .collect();
    let mut out = Vec::new();
    for sol in sols {
        let mut pt_exprs = Vec::with_capacity(vars.len());
        let mut pt_nums = Vec::with_capacity(vars.len());
        let mut all_num = true;
        for v in vars {
            let Some((_, val)) = sol.iter().find(|(n, _)| n == v) else {
                all_num = false;
                break;
            };
            if let Some(fv) = numeric::approx(val) {
                if !fv.is_finite() {
                    all_num = false;
                    break;
                }
                pt_nums.push(fv);
                pt_exprs.push(val.clone());
            } else {
                all_num = false;
                break;
            }
        }
        if !all_num {
            continue;
        }
        let mut val_f = f.clone();
        for (v, val) in vars.iter().zip(&pt_exprs) {
            val_f = subst(&val_f, &Expr::sym(v), val);
        }
        val_f = ratsimp_if_smaller(&val_f);
        // Evalúa Hessiana numérica en el punto crítico
        let hm: Option<Vec<Vec<f64>>> = hess
            .iter()
            .map(|row| {
                row.iter()
                    .map(|e| numeric::eval_with(e, &|s| vars.iter().position(|v| v == s).map(|i| pt_nums[i])).filter(|x| x.is_finite()))
                    .collect()
            })
            .collect();
        let kind = match hm {
            Some(h) => classify_hessian(&h),
            None => "punto crítico".into(),
        };
        out.push((pt_exprs, val_f, kind));
    }
    Ok(out)
}

fn classify_hessian(h: &[Vec<f64>]) -> String {
    let n = h.len();
    if n == 2 {
        let det = h[0][0] * h[1][1] - h[0][1] * h[1][0];
        if det > 1e-9 {
            return if h[0][0] > 0.0 { "mínimo local".into() } else { "máximo local".into() };
        }
        if det < -1e-9 {
            return "punto de silla".into();
        }
        return "indeterminado (det H = 0)".into();
    }
    // Criterio de Sylvester (menores principales líderes de H)
    let mut minors = Vec::with_capacity(n);
    for k in 1..=n {
        minors.push(det_f64(h, k));
    }
    if minors.iter().all(|&m| m > 1e-9) {
        return "mínimo local".into();
    }
    if minors.iter().enumerate().all(|(i, &m)| if i % 2 == 0 { m < -1e-9 } else { m > 1e-9 }) {
        return "máximo local".into();
    }
    if minors.last().is_some_and(|&d| d.abs() < 1e-9) {
        return "indeterminado (det H = 0)".into();
    }
    "punto de silla".into()
}

fn det_f64(m: &[Vec<f64>], k: usize) -> f64 {
    let mut a: Vec<Vec<f64>> = (0..k).map(|i| m[i][..k].to_vec()).collect();
    let mut det = 1.0;
    for col in 0..k {
        let mut piv = col;
        for r in (col + 1)..k {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        if a[piv][col].abs() < 1e-14 {
            return 0.0;
        }
        if piv != col {
            a.swap(col, piv);
            det = -det;
        }
        let d = a[col][col];
        det *= d;
        let (head, tail) = a.split_at_mut(col + 1);
        let piv_row = &head[col];
        for row in tail.iter_mut().take(k - col - 1) {
            let fac = row[col] / d;
            for (cell, &p) in row[col + 1..k].iter_mut().zip(&piv_row[col + 1..k]) {
                *cell -= fac * p;
            }
        }
    }
    det
}

/// Optimización con restricción por multiplicadores de Lagrange:
/// optimiza `f` sujeto a `g = 0` en las variables `vars`.
pub fn lagrange_multipliers(f: &Expr, constraint: &Expr, vars: &[String]) -> Result<Vec<(Vec<Expr>, Expr, String)>, String> {
    if vars.len() < 2 {
        return Err("Los multiplicadores de Lagrange necesitan al menos 2 variables.".into());
    }
    let g = solve::to_zero(constraint);
    let lam = "§lambda".to_string();
    let l_expr = sub(f.clone(), mul(vec![Expr::sym(&lam), g.clone()]));
    let mut all_vars = vars.to_vec();
    all_vars.push(lam.clone());
    let mut eqs: Vec<Expr> = vars.iter().map(|v| ratsimp_if_smaller(&diff(&l_expr, &Expr::sym(v)))).collect();
    eqs.push(g);
    let sols = solve::solve_system(&eqs, &all_vars)?;
    let mut pts: Vec<(Vec<Expr>, Expr, f64)> = Vec::new();
    for sol in sols {
        let mut coords = Vec::with_capacity(vars.len());
        let mut ok = true;
        for v in vars {
            match sol.iter().find(|(n, _)| n == v) {
                Some((_, val)) if val.free_of_sym("i") => coords.push(val.clone()),
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        let mut vf = f.clone();
        for (v, c) in vars.iter().zip(&coords) {
            vf = subst(&vf, &Expr::sym(v), c);
        }
        vf = ratsimp_if_smaller(&vf);
        if let Some(fv) = numeric::approx(&vf) {
            if fv.is_finite() {
                pts.push((coords, vf, fv));
            }
        }
    }
    if pts.is_empty() {
        return Ok(vec![]);
    }
    let min_v = pts.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    let max_v = pts.iter().map(|p| p.2).fold(f64::NEG_INFINITY, f64::max);
    Ok(pts
        .into_iter()
        .map(|(coords, vf, fv)| {
            let label = if (max_v - min_v).abs() < 1e-9 {
                "extremo condicionado"
            } else if (fv - max_v).abs() < 1e-9 {
                "máximo condicionado"
            } else if (fv - min_v).abs() < 1e-9 {
                "mínimo condicionado"
            } else {
                "punto estacionario"
            };
            (coords, vf, label.into())
        })
        .collect())
}

/// Polinomio de Taylor multivariable de orden total ≤ `order` en torno a `point`.
pub fn taylor_multivar(f: &Expr, vars: &[String], point: &[Expr], order: usize) -> Result<Expr, String> {
    if vars.len() != point.len() || vars.is_empty() {
        return Err("La lista de variables y el punto tienen que tener la misma longitud.".into());
    }
    if order > 8 {
        return Err("En varias variables el orden de Taylor llega hasta 8.".into());
    }
    struct TaylorCtx<'a> {
        counts: Vec<usize>,
        vars: &'a [String],
        point: &'a [Expr],
        terms: Vec<Expr>,
    }
    fn rec(idx: usize, rem: usize, cur_f: &Expr, fact: u64, ctx: &mut TaylorCtx<'_>) {
        if idx == ctx.vars.len() {
            let mut val = cur_f.clone();
            for (v, p) in ctx.vars.iter().zip(ctx.point) {
                val = subst(&val, &Expr::sym(v), p);
            }
            val = simplify(&val);
            if !val.is_zero() && !val.contains_und() {
                let mut prod = vec![div(val, Expr::int(fact as i64))];
                for (i, &c) in ctx.counts.iter().enumerate() {
                    if c > 0 {
                        let shift = sub(Expr::sym(&ctx.vars[i]), ctx.point[i].clone());
                        prod.push(pow(shift, Expr::int(c as i64)));
                    }
                }
                ctx.terms.push(mul(prod));
            }
            return;
        }
        let mut d = cur_f.clone();
        let mut f_k = 1u64;
        for k in 0..=rem {
            if k > 0 {
                d = diff(&d, &Expr::sym(&ctx.vars[idx]));
                f_k *= k as u64;
                if d.is_zero() {
                    break;
                }
            }
            ctx.counts[idx] = k;
            rec(idx + 1, rem - k, &d, fact * f_k, ctx);
        }
        ctx.counts[idx] = 0;
    }
    let mut ctx = TaylorCtx { counts: vec![0usize; vars.len()], vars, point, terms: Vec::new() };
    rec(0, order, f, 1, &mut ctx);
    Ok(simplify(&add(ctx.terms)))
}

/// Plano tangente a la superficie z = f(x, y) en (x₀, y₀).
pub fn tangent_plane(f: &Expr, x: &str, y: &str, x0: &Expr, y0: &Expr) -> Result<Expr, String> {
    let (xe, ye) = (Expr::sym(x), Expr::sym(y));
    let eval_pt = |e: &Expr| simplify(&subst(&subst(e, &xe, x0), &ye, y0));
    let z0 = eval_pt(f);
    let fx = eval_pt(&diff(f, &xe));
    let fy = eval_pt(&diff(f, &ye));
    if z0.contains_und() || fx.contains_und() || fy.contains_und() {
        return Err("La función no es diferenciable en ese punto.".into());
    }
    let rhs = ratsimp_if_smaller(&expand(&add(vec![
        z0,
        mul(vec![fx, sub(xe, x0.clone())]),
        mul(vec![fy, sub(ye, y0.clone())]),
    ])));
    Ok(Expr::eq(Expr::sym("z"), rhs))
}

/// Derivada direccional D_u f(p) = ∇f(p) · (v / ‖v‖).
pub fn directional_diff(f: &Expr, vars: &[String], pt: &[Expr], dir: &[Expr]) -> Result<Expr, String> {
    if vars.len() != pt.len() || vars.len() != dir.len() || vars.is_empty() {
        return Err("Las variables, el punto y el vector dirección deben tener la misma dimensión.".into());
    }
    let norm = sqrt(add(dir.iter().map(|d| pow(d.clone(), Expr::int(2))).collect()));
    if norm.is_zero() {
        return Err("El vector dirección no puede ser nulo.".into());
    }
    let mut acc = Vec::new();
    for (v, d) in vars.iter().zip(dir) {
        let mut g = diff(f, &Expr::sym(v));
        for (vi, pi) in vars.iter().zip(pt) {
            g = subst(&g, &Expr::sym(vi), pi);
        }
        acc.push(mul(vec![g, div(d.clone(), norm.clone())]));
    }
    Ok(ratsimp_if_smaller(&simplify(&add(acc))))
}

/// Integral de línea escalar ∫_C f ds o vectorial ∫_C F · dr a lo largo de r(t), t ∈ [a, b].
pub fn line_integral(f_or_field: &Expr, vars: &[String], curve: &[Expr], t: &str, a: &Expr, b: &Expr) -> Result<Expr, String> {
    if vars.len() != curve.len() || vars.is_empty() {
        return Err("La curva parametrizada tiene que tener la misma dimensión que las variables.".into());
    }
    let te = Expr::sym(t);
    let dr: Vec<Expr> = curve.iter().map(|c| diff(c, &te)).collect();
    let sub_curve = |e: &Expr| -> Expr {
        let mut r = e.clone();
        // Sustitución simultánea por si t coincide con alguna variable
        for (i, v) in vars.iter().enumerate() {
            r = r.replace(&Expr::sym(v), &Expr::sym(&format!("§lc{i}")));
        }
        for (i, c) in curve.iter().enumerate() {
            r = r.replace(&Expr::sym(&format!("§lc{i}")), c);
        }
        simplify(&r)
    };
    let integrand = match f_or_field {
        Expr::List(comps) => {
            if comps.len() != vars.len() {
                return Err("El campo vectorial y la curva deben tener la misma dimensión.".into());
            }
            ratsimp_if_smaller(&add(comps.iter().zip(&dr).map(|(fc, d)| mul(vec![sub_curve(fc), d.clone()])).collect()))
        }
        scalar => {
            let ds = sqrt(ratsimp_if_smaller(&add(dr.iter().map(|d| pow(d.clone(), Expr::int(2))).collect())));
            ratsimp_if_smaller(&mul(vec![sub_curve(scalar), ds]))
        }
    };
    if let Ok(val) = calculus::definite(&integrand, &te, a, b) {
        if !val.contains_und() {
            return Ok(val);
        }
    }
    let (Some(va), Some(vb)) = (numeric::approx(a), numeric::approx(b)) else {
        return Err("No he podido calcular la integral de línea.".into());
    };
    let g = |u: f64| numeric::eval_at(&integrand, t, u).unwrap_or(f64::NAN);
    numeric::integrate_expr(&integrand, t, &g, va, vb)
        .filter(|v| v.is_finite())
        .map(Expr::float)
        .ok_or_else(|| "No he podido calcular la integral de línea.".into())
}

/// Potencial escalar φ de un campo vectorial conservativo F (∇φ = F).
pub fn scalar_potential(field: &[Expr], vars: &[String]) -> Result<Expr, String> {
    let n = field.len();
    if n != vars.len() || n < 2 {
        return Err("Uso: potencial([P, Q], [x, y]) o potencial([P, Q, R], [x, y, z]).".into());
    }
    let ves: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
    // Comprueba condición de campo conservativo: ∂F_i/∂x_j = ∂F_j/∂x_i
    for i in 0..n {
        for j in (i + 1)..n {
            let d = ratsimp_if_smaller(&sub(diff(&field[i], &ves[j]), diff(&field[j], &ves[i])));
            if !d.is_zero() {
                return Err(format!(
                    "El campo no es conservativo: ∂F{}/∂{} − ∂F{}/∂{} = {} ≠ 0.",
                    i + 1,
                    vars[j],
                    j + 1,
                    vars[i],
                    text::linear(&d)
                ));
            }
        }
    }
    // Integración secuencial: φ₀ = ∫ F₀ dx₀, luego para cada k, φ_k = φ_{k-1} + ∫ (F_k − ∂φ_{k-1}/∂x_k) dx_k
    let mut phi = calculus::integrate(&field[0], &ves[0]).ok_or("No he podido integrar la primera componente del campo.")?;
    for k in 1..n {
        let rem = ratsimp_if_smaller(&sub(field[k].clone(), diff(&phi, &ves[k])));
        if !rem.is_zero() {
            let inc = calculus::integrate(&rem, &ves[k]).ok_or("No he podido integrar una componente del potencial.")?;
            phi = add(vec![phi, inc]);
        }
    }
    Ok(ratsimp_if_smaller(&phi))
}

/// Matriz Jacobiana simbólica J_ij = ∂F_i / ∂x_j.
pub fn jacobian(funcs: &[Expr], vars: &[String]) -> Result<crate::matrix::M, String> {
    if funcs.is_empty() || vars.is_empty() {
        return Err("Uso: jacobiana([f1, f2, ...], [x, y, ...]).".into());
    }
    let ves: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
    Ok(funcs
        .iter()
        .map(|f| ves.iter().map(|v| ratsimp_if_smaller(&diff(f, v))).collect())
        .collect())
}

/// Matriz Hessiana simbólica H_ij = ∂²f / (∂x_i ∂x_j).
pub fn hessian(f: &Expr, vars: &[String]) -> Result<crate::matrix::M, String> {
    if vars.is_empty() {
        return Err("Uso: hessiana(f, [x, y, ...]).".into());
    }
    let ves: Vec<Expr> = vars.iter().map(|v| Expr::sym(v)).collect();
    let grad: Vec<Expr> = ves.iter().map(|v| ratsimp_if_smaller(&diff(f, v))).collect();
    Ok(grad
        .iter()
        .map(|g| ves.iter().map(|v| ratsimp_if_smaller(&diff(g, v))).collect())
        .collect())
}

/// Integral de superficie escalar ∬_S f dS o flujo vectorial ∬_S F · dS
/// sobre una superficie parametrizada r(u, v) = [x(u, v), y(u, v), z(u, v)].
#[allow(clippy::too_many_arguments)]
pub fn surface_integral(
    f_or_field: &Expr,
    vars: &[String],
    surf: &[Expr],
    u: &str,
    u0: &Expr,
    u1: &Expr,
    v: &str,
    v0: &Expr,
    v1: &Expr,
) -> Result<Expr, String> {
    if vars.len() != 3 || surf.len() != 3 {
        return Err("La integral de superficie necesita 3 variables [x, y, z] y una superficie [x(u,v), y(u,v), z(u,v)].".into());
    }
    let ue = Expr::sym(u);
    let ve = Expr::sym(v);
    let ru: Vec<Expr> = surf.iter().map(|c| diff(c, &ue)).collect();
    let rv: Vec<Expr> = surf.iter().map(|c| diff(c, &ve)).collect();
    // Vector normal N = r_u × r_v
    let normal = vec![
        crate::eval::trigsimp(&ratsimp_if_smaller(&sub(mul(vec![ru[1].clone(), rv[2].clone()]), mul(vec![ru[2].clone(), rv[1].clone()])))),
        crate::eval::trigsimp(&ratsimp_if_smaller(&sub(mul(vec![ru[2].clone(), rv[0].clone()]), mul(vec![ru[0].clone(), rv[2].clone()])))),
        crate::eval::trigsimp(&ratsimp_if_smaller(&sub(mul(vec![ru[0].clone(), rv[1].clone()]), mul(vec![ru[1].clone(), rv[0].clone()])))),
    ];
    let sub_surf = |e: &Expr| -> Expr {
        let mut r = e.clone();
        for (i, vn) in vars.iter().enumerate() {
            r = r.replace(&Expr::sym(vn), &Expr::sym(&format!("§sf{i}")));
        }
        for (i, c) in surf.iter().enumerate() {
            r = r.replace(&Expr::sym(&format!("§sf{i}")), c);
        }
        crate::eval::trigsimp(&simplify(&r))
    };
    let integrand = match f_or_field {
        Expr::List(comps) => {
            if comps.len() != 3 {
                return Err("El campo vectorial debe tener 3 componentes [P, Q, R].".into());
            }
            crate::eval::trigsimp(&ratsimp_if_smaller(&add(
                comps.iter().zip(&normal).map(|(fc, nc)| mul(vec![sub_surf(fc), nc.clone()])).collect(),
            )))
        }
        scalar => {
            let norm2 = crate::eval::trigsimp(&ratsimp_if_smaller(&add(
                normal.iter().map(|c| pow(c.clone(), Expr::int(2))).collect(),
            )));
            let ds = simplify(&sqrt(norm2));
            crate::eval::trigsimp(&ratsimp_if_smaller(&mul(vec![sub_surf(scalar), ds])))
        }
    };
    integrate_multiple(&integrand, &[(u.to_string(), u0.clone(), u1.clone()), (v.to_string(), v0.clone(), v1.clone())])
}
