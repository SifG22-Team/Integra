//! Optimización exacta y numérica:
//! - Programación lineal exacta por método Simplex en dos fases (aritmética racional BigRational + regla de Bland).
//! - Minimización multivariable no lineal sin derivadas por Nelder-Mead (con reinicio de refinamiento).

use crate::expr::Expr;
use crate::num::Num;
use crate::numeric;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

/// Convierte un `Expr` numérico a `BigRational` exacto (si es racional o entero; o aproximación racional si es decimal).
fn expr_to_rat(e: &Expr) -> Result<BigRational, String> {
    match e.as_num() {
        Some(Num::Rat(r)) => Ok(r.clone()),
        Some(Num::Float(x)) if x.is_finite() => {
            // Aproximación racional limpia con denominador 10^9
            let scale = 1_000_000_000i64;
            let num = (x * scale as f64).round() as i64;
            Ok(BigRational::new(BigInt::from(num), BigInt::from(scale)))
        }
        _ => Err("linprog necesita coeficientes numéricos.".into()),
    }
}

/// Maximiza `cᵀ · x` sujeto a `A · x ≤ b`, `x ≥ 0` mediante Simplex en dos fases exacto (`BigRational`).
/// Devuelve `(valor_optimo, [x₁, …, xₙ])`.
pub fn simplex_max(c_in: &[Expr], a_in: &[Vec<Expr>], b_in: &[Expr]) -> Result<(Expr, Vec<Expr>), String> {
    let n = c_in.len();
    let m = a_in.len();
    if n == 0 || m == 0 || b_in.len() != m || a_in.iter().any(|r| r.len() != n) {
        return Err("linprog(c, A, b): dimensiones incompatibles.".into());
    }
    let c: Vec<BigRational> = c_in.iter().map(expr_to_rat).collect::<Result<_, _>>()?;
    let mut a: Vec<Vec<BigRational>> = a_in
        .iter()
        .map(|row| row.iter().map(expr_to_rat).collect::<Result<Vec<_>, _>>())
        .collect::<Result<_, _>>()?;
    let mut b: Vec<BigRational> = b_in.iter().map(expr_to_rat).collect::<Result<_, _>>()?;

    // Cada fila i: si b[i] >= 0 → A[i]·x + s_i = b[i] (base: s_i).
    // Si b[i] < 0 → -A[i]·x - s_i + a_i = -b[i] (base: artificial a_i).
    let mut need_art: Vec<bool> = vec![false; m];
    let mut art_cols: Vec<Option<usize>> = vec![None; m];
    let mut num_art = 0usize;
    for i in 0..m {
        if b[i].is_negative() {
            need_art[i] = true;
            art_cols[i] = Some(n + m + num_art);
            num_art += 1;
            b[i] = -b[i].clone();
            for v in &mut a[i] {
                *v = -v.clone();
            }
        }
    }

    let total_vars = n + m + num_art;
    let rhs = total_vars;
    // Tableau: m filas de restricciones + 1 fila objetivo (al final).
    let mut tab = vec![vec![BigRational::zero(); total_vars + 1]; m + 1];
    let mut basis = vec![0usize; m];
    for i in 0..m {
        for j in 0..n {
            tab[i][j] = a[i][j].clone();
        }
        if need_art[i] {
            tab[i][n + i] = -BigRational::one(); // variable de exceso −s_i
            let ac = art_cols[i].unwrap();
            tab[i][ac] = BigRational::one(); // variable artificial a_i
            basis[i] = ac;
        } else {
            tab[i][n + i] = BigRational::one(); // variable de holgura +s_i
            basis[i] = n + i;
        }
        tab[i][rhs] = b[i].clone();
    }

    let pivot = |tab: &mut [Vec<BigRational>], basis: &mut [usize], r: usize, col: usize| {
        let piv = tab[r][col].clone();
        for cell in &mut tab[r] {
            *cell = &*cell / &piv;
        }
        let piv_row = tab[r].clone();
        for (i, row) in tab.iter_mut().enumerate() {
            if i != r && !row[col].is_zero() {
                let fac = row[col].clone();
                for (cell, p) in row.iter_mut().zip(&piv_row) {
                    let sub = &fac * p;
                    *cell = &*cell - &sub;
                }
            }
        }
        basis[r] = col;
    };

    // Ejecuta Simplex minimizando la fila objetivo `tab[m]` (coste reducido < 0 entra por regla de Bland).
    let run_simplex = |tab: &mut [Vec<BigRational>], basis: &mut [usize], active_cols: usize| -> Result<(), String> {
        let rhs_col = tab[0].len() - 1;
        for _ in 0..10_000 {
            // Regla de Bland: primera columna con coeficiente negativo en fila objetivo
            let Some(enter) = (0..active_cols).find(|&j| tab[m][j].is_negative()) else {
                return Ok(()); // óptimo alcanzado
            };
            // Test del cociente mínimo (desempate de Bland: menor índice de variable básica)
            let mut leave: Option<(usize, BigRational)> = None;
            for i in 0..m {
                if tab[i][enter].is_positive() {
                    let ratio = &tab[i][rhs_col] / &tab[i][enter];
                    let better = match &leave {
                        None => true,
                        Some((prev_i, prev_r)) => ratio < *prev_r || (ratio == *prev_r && basis[i] < basis[*prev_i]),
                    };
                    if better {
                        leave = Some((i, ratio));
                    }
                }
            }
            let Some((r, _)) = leave else {
                return Err("El problema de programación lineal no está acotado.".into());
            };
            pivot(tab, basis, r, enter);
        }
        Err("Simplex superó el máximo de iteraciones.".into())
    };

    // Fase I (si hubo variables artificiales): minimizar Σ a_i (equiv. maximizar −Σ a_i → fila obj +1 en artificiales, restar filas básicas).
    if num_art > 0 {
        for cell in &mut tab[m][(n + m)..total_vars] {
            *cell = BigRational::one();
        }
        for i in 0..m {
            if basis[i] >= n + m {
                let (head, tail) = tab.split_at_mut(m);
                for (obj, val) in tail[0][..=rhs].iter_mut().zip(&head[i][..=rhs]) {
                    *obj = &*obj - val;
                }
            }
        }
        run_simplex(&mut tab, &mut basis, total_vars)?;
        // Valor de −Σ a_i está en tab[m][rhs]; si Σ a_i > 0 → infactible
        if !tab[m][rhs].is_zero() {
            return Err("El problema de programación lineal es infactible (no existe solución que cumpla las restricciones).".into());
        }
        // Saca cualquier variable artificial degenerada que siga en la base
        for i in 0..m {
            if basis[i] >= n + m {
                if let Some(col) = (0..(n + m)).find(|&j| !tab[i][j].is_zero()) {
                    pivot(&mut tab, &mut basis, i, col);
                }
            }
        }
    }

    // Fase II: maximizar cᵀ x  <=>  minimizar −cᵀ x.
    for cell in &mut tab[m][..=rhs] {
        *cell = BigRational::zero();
    }
    for (cell, cj) in tab[m][..n].iter_mut().zip(&c) {
        *cell = -cj.clone();
    }
    // Elimina variables básicas de la fila objetivo
    for (i, &bcol) in basis.iter().enumerate().take(m) {
        if bcol < n + m && !tab[m][bcol].is_zero() {
            let fac = tab[m][bcol].clone();
            let (head, tail) = tab.split_at_mut(m);
            for (obj, val) in tail[0][..=rhs].iter_mut().zip(&head[i][..=rhs]) {
                let v = &fac * val;
                *obj = &*obj - &v;
            }
        }
    }
    run_simplex(&mut tab, &mut basis, n + m)?;

    let mut x_sol = vec![BigRational::zero(); n];
    for i in 0..m {
        if basis[i] < n {
            x_sol[basis[i]] = tab[i][rhs].clone();
        }
    }
    // Valor óptimo = cᵀ · x_sol
    let mut opt = BigRational::zero();
    for j in 0..n {
        opt += &c[j] * &x_sol[j];
    }
    Ok((
        Expr::Num(Num::Rat(opt)),
        x_sol.into_iter().map(|v| Expr::Num(Num::Rat(v))).collect(),
    ))
}

/// Minimización multivariable no lineal sin derivadas por Nelder-Mead (con reinicio de refinamiento).
pub fn nelder_mead(f: &Expr, vars: &[String], x0: &[f64], tol: f64) -> Result<(Vec<f64>, f64, usize), String> {
    let n = vars.len();
    if n == 0 || x0.len() != n {
        return Err("minimizar: la dimensión del punto inicial debe coincidir con las variables.".into());
    }
    let var_refs: Vec<&str> = vars.iter().map(|s| s.as_str()).collect();
    let compiled = numeric::FastExpr::compile(f, &var_refs);
    let eval = |pt: &[f64]| -> f64 {
        let v = match &compiled {
            Some(c) => c.eval(pt),
            None => numeric::eval_with(f, &|s| vars.iter().position(|vn| vn == s).map(|i| pt[i])).unwrap_or(f64::INFINITY),
        };
        if v.is_finite() { v } else { 1e300 }
    };

    let mut cur = x0.to_vec();
    let mut total_iters = 0usize;
    // Dos pasadas: exploración inicial + reinicio desde el mejor punto para precisión alta
    for pass in 0..2 {
        let step_scale = if pass == 0 { 0.25 } else { 0.02 };
        let mut simplex: Vec<(Vec<f64>, f64)> = Vec::with_capacity(n + 1);
        simplex.push((cur.clone(), eval(&cur)));
        for i in 0..n {
            let mut p = cur.clone();
            let h = if p[i].abs() > 1e-4 { p[i] * step_scale } else { step_scale };
            p[i] += h;
            let fv = eval(&p);
            simplex.push((p, fv));
        }

        let max_iter = 2000 * n;
        for iter in 0..max_iter {
            total_iters = total_iters.saturating_add(1);
            simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
            let f_best = simplex[0].1;
            let f_worst = simplex[n].1;
            let diam = (1..=n)
                .map(|i| (0..n).map(|j| (simplex[i].0[j] - simplex[0].0[j]).powi(2)).sum::<f64>().sqrt())
                .fold(0.0f64, f64::max);
            if (f_worst - f_best).abs() <= tol && diam <= tol.sqrt() && iter > 10 {
                break;
            }
            // Centroide de los n mejores vértices
            let mut cent = vec![0.0; n];
            for v in &simplex[..n] {
                for (c_j, &v_j) in cent.iter_mut().zip(&v.0) {
                    *c_j += v_j;
                }
            }
            for c in &mut cent {
                *c /= n as f64;
            }
            // Reflexión
            let xr: Vec<f64> = (0..n).map(|j| cent[j] + (cent[j] - simplex[n].0[j])).collect();
            let fr = eval(&xr);
            if fr < simplex[0].1 {
                // Expansión
                let xe: Vec<f64> = (0..n).map(|j| cent[j] + 2.0 * (xr[j] - cent[j])).collect();
                let fe = eval(&xe);
                if fe < fr {
                    simplex[n] = (xe, fe);
                } else {
                    simplex[n] = (xr, fr);
                }
            } else if fr < simplex[n - 1].1 {
                simplex[n] = (xr, fr);
            } else {
                // Contracción
                let xc: Vec<f64> = if fr < simplex[n].1 {
                    (0..n).map(|j| cent[j] + 0.5 * (xr[j] - cent[j])).collect()
                } else {
                    (0..n).map(|j| cent[j] + 0.5 * (simplex[n].0[j] - cent[j])).collect()
                };
                let fc = eval(&xc);
                if fc < fr.min(simplex[n].1) {
                    simplex[n] = (xc, fc);
                } else {
                    // Encogimiento hacia el mejor vértice
                    let best = simplex[0].0.clone();
                    for vertex in &mut simplex[1..=n] {
                        for (coord, &b_j) in vertex.0.iter_mut().zip(&best) {
                            *coord = b_j + 0.5 * (*coord - b_j);
                        }
                        vertex.1 = eval(&vertex.0);
                    }
                }
            }
        }
        simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
        cur = simplex[0].0.clone();
    }
    let best_val = eval(&cur);
    if !best_val.is_finite() || best_val >= 1e299 {
        return Err("No he podido evaluar la función en torno al punto inicial.".into());
    }
    Ok((cur, best_val, total_iters))
}
