//! Matrices: operaciones, determinante, inversa, rango, forma escalonada y autovalores.

// Los índices de fila y columna se leen mejor así en el álgebra lineal.
#![allow(clippy::needless_range_loop)]

use crate::expr::Expr;
use crate::numeric;
use crate::poly::{expand, ratsimp};
use crate::simplify::{add, cos, div, exp, mul, neg, pow, simplify, sin, sqrt, sub};

pub type M = Vec<Vec<Expr>>;

pub fn dims(m: &M) -> (usize, usize) {
    (m.len(), m.first().map_or(0, |r| r.len()))
}

pub fn is_square(m: &M) -> bool {
    let (r, c) = dims(m);
    r == c && r > 0
}

pub fn identity(n: usize) -> M {
    (0..n).map(|i| (0..n).map(|j| Expr::int((i == j) as i64)).collect()).collect()
}

pub fn zeros(r: usize, c: usize) -> M {
    vec![vec![Expr::int(0); c]; r]
}

pub fn transpose(m: &M) -> M {
    let (r, c) = dims(m);
    (0..c).map(|j| (0..r).map(|i| m[i][j].clone()).collect()).collect()
}

pub fn add_m(a: &M, b: &M) -> Result<M, String> {
    if dims(a) != dims(b) {
        return Err(format!("no se pueden sumar matrices de {}×{} y {}×{}", dims(a).0, dims(a).1, dims(b).0, dims(b).1));
    }
    Ok(a.iter().zip(b).map(|(ra, rb)| ra.iter().zip(rb).map(|(x, y)| add(vec![x.clone(), y.clone()])).collect()).collect())
}

pub fn scale(a: &M, k: &Expr) -> M {
    a.iter().map(|r| r.iter().map(|x| mul(vec![k.clone(), x.clone()])).collect()).collect()
}

pub fn matmul(a: &M, b: &M) -> Result<M, String> {
    let (ar, ac) = dims(a);
    let (br, bc) = dims(b);
    if ac != br {
        return Err(format!("no se pueden multiplicar: la primera tiene {ac} columnas y la segunda {br} filas"));
    }
    Ok((0..ar)
        .map(|i| (0..bc).map(|j| simplify(&expand(&add((0..ac).map(|k| mul(vec![a[i][k].clone(), b[k][j].clone()])).collect())))).collect())
        .collect())
}

pub fn power(a: &M, n: i64) -> Result<M, String> {
    if !is_square(a) {
        return Err("solo se pueden elevar matrices cuadradas".into());
    }
    if n < 0 {
        let inv = inverse(a)?;
        return power(&inv, -n);
    }
    let mut result = identity(a.len());
    let mut base = a.clone();
    let mut k = n;
    while k > 0 {
        if k & 1 == 1 {
            result = matmul(&result, &base)?;
        }
        base = matmul(&base, &base)?;
        k >>= 1;
    }
    Ok(result)
}

fn tidy(e: &Expr) -> Expr {
    let r = ratsimp(e);
    if r.size() <= e.size() {
        r
    } else {
        simplify(e)
    }
}

/// Determinante (desarrollo por la primera fila hasta 3×3; eliminación con fracciones
/// simplificadas para las grandes).
pub fn determinant(m: &M) -> Result<Expr, String> {
    if !is_square(m) {
        return Err("el determinante solo existe para matrices cuadradas".into());
    }
    let n = m.len();
    if n == 1 {
        return Ok(m[0][0].clone());
    }
    if n <= 3 {
        let mut terms = Vec::new();
        for j in 0..n {
            let minor: M = m[1..].iter().map(|r| r.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, x)| x.clone()).collect()).collect();
            let sign = if j % 2 == 0 { Expr::int(1) } else { Expr::int(-1) };
            terms.push(mul(vec![sign, m[0][j].clone(), determinant(&minor)?]));
        }
        return Ok(tidy(&expand(&add(terms))));
    }
    let mut a = m.clone();
    let mut det = Expr::int(1);
    for c in 0..n {
        let Some(p) = (c..n).find(|&i| !tidy(&a[i][c]).is_zero()) else { return Ok(Expr::int(0)) };
        if p != c {
            a.swap(p, c);
            det = neg(det);
        }
        let piv = a[c][c].clone();
        det = mul(vec![det, piv.clone()]);
        for i in (c + 1)..n {
            let f = div(a[i][c].clone(), piv.clone());
            for j in c..n {
                a[i][j] = tidy(&sub(a[i][j].clone(), mul(vec![f.clone(), a[c][j].clone()])));
            }
        }
    }
    Ok(tidy(&det))
}

/// Forma escalonada reducida (Gauss-Jordan) y las columnas pivote.
pub fn rref(m: &M) -> (M, Vec<usize>) {
    let (rows, cols) = dims(m);
    let mut a = m.clone();
    let mut r = 0;
    let mut pivots = Vec::new();
    for c in 0..cols {
        if r == rows {
            break;
        }
        let Some(p) = (r..rows).find(|&i| !tidy(&a[i][c]).is_zero()) else { continue };
        a.swap(p, r);
        let piv = a[r][c].clone();
        for j in 0..cols {
            a[r][j] = tidy(&div(a[r][j].clone(), piv.clone()));
        }
        for i in 0..rows {
            if i != r {
                let f = a[i][c].clone();
                if f.is_zero() {
                    continue;
                }
                for j in 0..cols {
                    a[i][j] = tidy(&sub(a[i][j].clone(), mul(vec![f.clone(), a[r][j].clone()])));
                }
            }
        }
        pivots.push(c);
        r += 1;
    }
    (a, pivots)
}

pub fn rank(m: &M) -> usize {
    rref(m).1.len()
}

pub fn inverse(m: &M) -> Result<M, String> {
    if !is_square(m) {
        return Err("solo las matrices cuadradas tienen inversa".into());
    }
    let n = m.len();
    let aug: M = m.iter().enumerate().map(|(i, r)| r.iter().cloned().chain((0..n).map(|j| Expr::int((i == j) as i64))).collect()).collect();
    let (red, piv) = rref(&aug);
    if piv.len() < n || piv[n - 1] >= n {
        return Err("la matriz no tiene inversa (su determinante es 0)".into());
    }
    Ok(red.into_iter().map(|r| r[n..].to_vec()).collect())
}

/// Una base del núcleo (columnas).
pub fn kernel(m: &M) -> Vec<Vec<Expr>> {
    let (r, piv) = rref(m);
    let c = dims(m).1;
    (0..c)
        .filter(|j| !piv.contains(j))
        .map(|j| {
            let mut v = vec![Expr::int(0); c];
            v[j] = Expr::int(1);
            for (i, p) in piv.iter().enumerate() {
                v[*p] = neg(r[i][j].clone());
            }
            v
        })
        .collect()
}

/// Forma de Jordan: P y J con A = P·J·P⁻¹. `vals` son los autovalores, repetidos según su
/// multiplicidad.
pub fn jordan(a: &M, vals: &[Expr]) -> Result<(M, M), String> {
    let n = dims(a).0;
    if vals.len() != n {
        return Err("No he podido calcular todos los autovalores exactos.".into());
    }
    let times = |m: &M, v: &[Expr]| -> Vec<Expr> { m.iter().map(|r| tidy(&add(r.iter().zip(v).map(|(x, y)| mul(vec![x.clone(), y.clone()])).collect()))).collect() };
    let independent = |vs: &[Vec<Expr>]| rank(&vs.to_vec()) == vs.len();
    let mut done: Vec<Expr> = Vec::new();
    // Cadenas (λ, [v₁ = autovector, v₂, …])
    let mut chains: Vec<(Expr, Vec<Vec<Expr>>)> = Vec::new();
    for l in vals {
        if done.contains(l) {
            continue;
        }
        done.push(l.clone());
        let mult = vals.iter().filter(|v| *v == l).count();
        let b: M = (0..n).map(|i| (0..n).map(|j| if i == j { tidy(&sub(a[i][j].clone(), l.clone())) } else { a[i][j].clone() }).collect()).collect();
        // Núcleos de B, B², … hasta que llenan la multiplicidad.
        let mut kers = vec![kernel(&b)];
        let mut p = b.clone();
        while kers.last().is_some_and(|k| k.len() < mult) {
            p = matmul(&p, &b)?.iter().map(|r| r.iter().map(tidy).collect()).collect();
            let k = kernel(&p);
            if k.len() == kers[kers.len() - 1].len() {
                return Err("No he podido completar las cadenas de Jordan.".into());
            }
            kers.push(k);
        }
        let mut mine: Vec<Vec<Vec<Expr>>> = Vec::new();
        for level in (0..kers.len()).rev() {
            // Lo que ya está cubierto en este nivel: el núcleo anterior y las cadenas empezadas.
            let mut base: Vec<Vec<Expr>> = if level == 0 { vec![] } else { kers[level - 1].clone() };
            for c in &mine {
                if let Some(v) = c.get(level) {
                    base.push(v.clone());
                }
            }
            for v in &kers[level] {
                let mut with = base.clone();
                with.push(v.clone());
                if !independent(&with) {
                    continue;
                }
                base = with;
                let mut chain = vec![v.clone()];
                for _ in 0..level {
                    chain.push(times(&b, &chain[chain.len() - 1]));
                }
                chain.reverse();
                mine.push(chain);
            }
        }
        chains.extend(mine.into_iter().map(|c| (l.clone(), c)));
    }
    let cols: Vec<Vec<Expr>> = chains.iter().flat_map(|(_, c)| c.clone()).collect();
    if cols.len() != n {
        return Err("No he podido completar las cadenas de Jordan.".into());
    }
    let mut j = zeros(n, n);
    let mut at = 0;
    for (l, c) in &chains {
        for k in 0..c.len() {
            j[at + k][at + k] = l.clone();
            if k > 0 {
                j[at + k - 1][at + k] = Expr::int(1);
            }
        }
        at += c.len();
    }
    Ok((transpose(&cols), j))
}

pub fn trace(m: &M) -> Result<Expr, String> {
    if !is_square(m) {
        return Err("la traza solo existe para matrices cuadradas".into());
    }
    Ok(add((0..m.len()).map(|i| m[i][i].clone()).collect()))
}

/// Polinomio característico det(A − λ·I) en la variable dada.
pub fn charpoly(m: &M, var: &str) -> Result<Expr, String> {
    if !is_square(m) {
        return Err("el polinomio característico solo existe para matrices cuadradas".into());
    }
    let l = Expr::sym(var);
    let a: M = m.iter().enumerate().map(|(i, r)| r.iter().enumerate().map(|(j, x)| if i == j { sub(x.clone(), l.clone()) } else { x.clone() }).collect()).collect();
    Ok(expand(&determinant(&a)?))
}

/// Factorización LU con pivoteo parcial: devuelve (L, U, P) tales que P·A = L·U.
pub fn lu(m: &M) -> Result<(M, M, M), String> {
    if !is_square(m) {
        return Err("lu solo se aplica a matrices cuadradas".into());
    }
    let n = m.len();
    let mut u = m.clone();
    let mut l = identity(n);
    let mut p = identity(n);
    for c in 0..n {
        // Elige pivote: el de mayor valor absoluto si es numérico, o el primero no nulo.
        let mut piv_row = None;
        let mut best_abs = -1.0f64;
        for i in c..n {
            let v = tidy(&u[i][c]);
            if v.is_zero() {
                continue;
            }
            if let Some(a) = numeric::approx(&v).map(f64::abs) {
                if a > best_abs {
                    best_abs = a;
                    piv_row = Some(i);
                }
            } else if piv_row.is_none() {
                piv_row = Some(i);
            }
        }
        let Some(pr) = piv_row else { continue };
        if pr != c {
            u.swap(pr, c);
            p.swap(pr, c);
            for k in 0..c {
                let tmp = l[pr][k].clone();
                l[pr][k] = l[c][k].clone();
                l[c][k] = tmp;
            }
        }
        let piv = u[c][c].clone();
        for i in (c + 1)..n {
            let f = tidy(&div(u[i][c].clone(), piv.clone()));
            l[i][c] = f.clone();
            u[i][c] = Expr::int(0);
            for j in (c + 1)..n {
                u[i][j] = tidy(&sub(u[i][j].clone(), mul(vec![f.clone(), u[c][j].clone()])));
            }
        }
    }
    Ok((l, u, p))
}

/// Factorización QR por Gram-Schmidt modificado: devuelve (Q, R) con A = Q·R y Q ortogonal.
pub fn qr(m: &M) -> Result<(M, M), String> {
    let (rows, cols) = dims(m);
    if rows == 0 || cols == 0 {
        return Err("qr necesita una matriz no vacía".into());
    }
    let mut q_cols: Vec<Vec<Expr>> = (0..cols).map(|j| (0..rows).map(|i| m[i][j].clone()).collect()).collect();
    let mut r = zeros(cols, cols);
    for j in 0..cols {
        for i in 0..j {
            let dot_ij = tidy(&add((0..rows).map(|k| mul(vec![q_cols[i][k].clone(), q_cols[j][k].clone()])).collect()));
            r[i][j] = dot_ij.clone();
            for k in 0..rows {
                q_cols[j][k] = tidy(&sub(q_cols[j][k].clone(), mul(vec![dot_ij.clone(), q_cols[i][k].clone()])));
            }
        }
        let norm2 = tidy(&add((0..rows).map(|k| pow(q_cols[j][k].clone(), Expr::int(2))).collect()));
        let nrm = simplify(&sqrt(norm2));
        if nrm.is_zero() {
            return Err("qr: las columnas de la matriz son linealmente dependientes".into());
        }
        r[j][j] = nrm.clone();
        for k in 0..rows {
            q_cols[j][k] = tidy(&div(q_cols[j][k].clone(), nrm.clone()));
        }
    }
    let q: M = (0..rows).map(|i| (0..cols).map(|j| q_cols[j][i].clone()).collect()).collect();
    Ok((q, r))
}

/// La única variable libre de la matriz, si hay exactamente una.
fn single_symbol(m: &M) -> Option<Expr> {
    fn walk(e: &Expr, out: &mut Vec<String>) {
        match e {
            Expr::Sym(s) if !matches!(s.as_str(), "pi" | "e" | "i" | "inf" | "minf" | "und" | "gamma_euler") => {
                if !out.contains(s) {
                    out.push(s.clone());
                }
            }
            _ => e.operands().into_iter().for_each(|o| walk(o, out)),
        }
    }
    let mut names = Vec::new();
    m.iter().flatten().for_each(|e| walk(e, &mut names));
    (names.len() == 1).then(|| Expr::sym(&names[0]))
}

/// f(B) por interpolación de Hermite en el espectro: f(B) = p(B), con p el polinomio de grado
/// menor que n que cumple p^(j)(λ) = f^(j)(λ) para cada autovalor λ y cada j menor que su
/// multiplicidad. Vale también si B no es diagonalizable. `fj(λ, j)` es la derivada j-ésima de f.
fn matrix_function(b: &M, fj: &dyn Fn(&Expr, usize) -> Expr) -> Result<M, String> {
    let n = b.len();
    let lam = Expr::sym("§lam");
    let p_char = charpoly(b, "§lam")?;
    let sols = crate::solve::solve_one(&p_char, "§lam").map_err(|e| format!("No he podido hallar los autovalores: {e}"))?;
    if sols.approximate {
        return Err("Los autovalores no salen exactos.".into());
    }
    let is_zero = |e: &Expr| crate::complex::eval_complex_f64(e).is_some_and(|(re, im)| re.hypot(im) < 1e-9);
    let mut spectrum: Vec<(Expr, usize)> = Vec::new();
    for root in sols.values {
        let mut mult = 1usize;
        let mut dp = crate::calculus::diff(&p_char, &lam);
        while mult < n && is_zero(&crate::simplify::subst(&dp, &lam, &root)) {
            mult += 1;
            dp = crate::calculus::diff(&dp, &lam);
        }
        spectrum.push((root, mult));
    }
    if spectrum.iter().map(|(_, m)| m).sum::<usize>() != n {
        return Err("No he podido hallar todos los autovalores con su multiplicidad.".into());
    }
    // Vandermonde confluente: fila (λ, j) → d^j/dλ^j de λ^k, k = 0..n−1.
    let (mut v, mut rhs) = (Vec::new(), Vec::new());
    for (l, mult) in &spectrum {
        for j in 0..*mult {
            let row: Vec<Expr> = (0..n)
                .map(|k| {
                    if k < j {
                        return Expr::int(0);
                    }
                    let falling: i64 = ((k - j + 1)..=k).map(|q| q as i64).product();
                    if k == j { Expr::int(falling) } else { mul(vec![Expr::int(falling), pow(l.clone(), Expr::int((k - j) as i64))]) }
                })
                .collect();
            v.push(row);
            rhs.push(fj(l, j));
        }
    }
    let v_inv = inverse(&v)?;
    let coef: Vec<Expr> = (0..n).map(|k| add((0..n).map(|r| mul(vec![v_inv[k][r].clone(), rhs[r].clone()])).collect())).collect();
    // p(B) por Horner
    let id = identity(n);
    let mut out = scale(&id, &coef[n - 1]);
    for k in (0..n - 1).rev() {
        out = add_m(&matmul(&out, b)?, &scale(&id, &coef[k]))?;
    }
    Ok(out.into_iter().map(|r| r.into_iter().map(|e| tidy(&crate::complex::complex_simp(&expand(&e)))).collect()).collect())
}

/// Exponencial matricial e^A: exacta para 1×1, 2×2 (Cayley-Hamilton) y matrices diagonales;
/// escalado y elevado al cuadrado (Taylor de grado 18) para matrices numéricas n×n.
pub fn expm(m: &M) -> Result<M, String> {
    if !is_square(m) {
        return Err("expm solo existe para matrices cuadradas".into());
    }
    let n = m.len();
    if n == 1 {
        return Ok(vec![vec![simplify(&exp(m[0][0].clone()))]]);
    }
    // Caso diagonal: exacto para cualquier tamaño.
    let is_diag = (0..n).all(|i| (0..n).all(|j| i == j || m[i][j].is_zero()));
    if is_diag {
        let mut out = zeros(n, n);
        for i in 0..n {
            out[i][i] = simplify(&exp(m[i][i].clone()));
        }
        return Ok(out);
    }
    // Caso 2×2 exacto (también simbólico, como expm(A*t) para sistemas de EDOs).
    if n == 2 {
        let (a, b, c, d) = (&m[0][0], &m[0][1], &m[1][0], &m[1][1]);
        let mu = tidy(&div(add(vec![a.clone(), d.clone()]), Expr::int(2)));
        let half_diff = tidy(&div(sub(a.clone(), d.clone()), Expr::int(2)));
        let bmat = vec![vec![half_diff.clone(), b.clone()], vec![c.clone(), neg(half_diff.clone())]];
        let delta = tidy(&add(vec![pow(half_diff, Expr::int(2)), mul(vec![b.clone(), c.clone()])]));
        let em = if mu.is_zero() { Expr::int(1) } else { simplify(&exp(mu)) };
        let dv = numeric::approx(&delta);
        if delta.is_zero() || dv.is_some_and(|v| v.abs() < 1e-14) {
            // e^A = e^μ (I + B)
            let id = identity(2);
            let sum = add_m(&id, &bmat)?;
            return Ok(scale(&sum, &em).into_iter().map(|r| r.into_iter().map(|e| tidy(&e)).collect()).collect());
        }
        // Comprueba si δ es manifiestamente negativo (como −t² en rotaciones).
        let is_neg_sym = |e: &Expr| -> bool {
            match e {
                Expr::Mul(fs) => {
                    matches!(fs.first(), Some(Expr::Num(n)) if n.is_negative())
                        && fs[1..].iter().all(|f| matches!(f, Expr::Pow(b, k) if b.free_of_sym("i") && k.as_i64().is_some_and(|p| p > 0 && p % 2 == 0)))
                }
                _ => false,
            }
        };
        let strip_abs = |e: &Expr| -> Expr {
            fn go(x: &Expr) -> Expr {
                match x {
                    Expr::Fun(n, a) if n == "abs" && a.len() == 1 => a[0].clone(),
                    other => other.map(go),
                }
            }
            go(e)
        };
        let (c0, c1) = if dv.is_some_and(|v| v < 0.0) || is_neg_sym(&delta) {
            let w = strip_abs(&simplify(&sqrt(neg(delta))));
            (cos(w.clone()), div(sin(w.clone()), w))
        } else {
            let r = strip_abs(&simplify(&sqrt(delta)));
            let ep = exp(r.clone());
            let em_r = exp(neg(r.clone()));
            let ch = div(add(vec![ep.clone(), em_r.clone()]), Expr::int(2));
            let sh = div(sub(ep, em_r), mul(vec![Expr::int(2), r]));
            (ch, sh)
        };
        let mut out = zeros(2, 2);
        let id = identity(2);
        for i in 0..2 {
            for j in 0..2 {
                let entry = mul(vec![em.clone(), add(vec![mul(vec![c0.clone(), id[i][j].clone()]), mul(vec![c1.clone(), bmat[i][j].clone()])])]);
                out[i][j] = tidy(&simplify(&expand(&entry)));
            }
        }
        return Ok(out);
    }
    // Simbólica n×n de la forma τ·B con B numérica (expm(A*t) en los sistemas de EDO), aunque B
    // no sea diagonalizable: interpolación de Hermite en el espectro, comprobada en τ = 0,7.
    if let Some(tau) = single_symbol(m) {
        let b: M = m.iter().map(|r| r.iter().map(|e| tidy(&div(e.clone(), tau.clone()))).collect()).collect();
        if b.iter().flatten().all(|e| numeric::approx(e).is_some()) {
            let f = |l: &Expr, j: usize| mul(vec![pow(tau.clone(), Expr::int(j as i64)), exp(mul(vec![l.clone(), tau.clone()]))]);
            if let Ok(out) = matrix_function(&b, &f) {
                let sample: M = b.iter().map(|r| r.iter().map(|e| Expr::float(numeric::approx(e).unwrap_or(f64::NAN) * 0.7)).collect()).collect();
                let Expr::Sym(tn) = &tau else { unreachable!() };
                let agrees = expm(&sample).is_ok_and(|num| {
                    (0..n).all(|i| (0..n).all(|j| numeric::eval_at(&out[i][j], tn, 0.7).zip(numeric::approx(&num[i][j])).is_some_and(|(p, q)| (p - q).abs() < 1e-8 * (1.0 + q.abs()))))
                });
                if agrees {
                    return Ok(out);
                }
            }
        }
    }
    // Caso general n×n numérico: escalado y elevado al cuadrado con serie de Taylor (18 términos).
    let mut a_num = vec![vec![0.0f64; n]; n];
    let mut inf_norm = 0.0f64;
    for i in 0..n {
        let mut row_sum = 0.0;
        for j in 0..n {
            let Some(v) = numeric::approx(&m[i][j]).filter(|v| v.is_finite()) else {
                return Err("expm para matrices simbólicas mayores de 2×2 requiere valores numéricos o matriz diagonal".into());
            };
            a_num[i][j] = v;
            row_sum += v.abs();
        }
        inf_norm = inf_norm.max(row_sum);
    }
    let s = if inf_norm > 0.5 { (inf_norm * 2.0).log2().ceil().max(0.0) as u32 } else { 0 };
    let scale_f = 2.0f64.powi(-(s as i32));
    for row in &mut a_num {
        for v in row {
            *v *= scale_f;
        }
    }
    let mul_f = |x: &[Vec<f64>], y: &[Vec<f64>]| -> Vec<Vec<f64>> {
        let mut r = vec![vec![0.0; n]; n];
        for i in 0..n {
            for k in 0..n {
                let aik = x[i][k];
                if aik == 0.0 {
                    continue;
                }
                for j in 0..n {
                    r[i][j] += aik * y[k][j];
                }
            }
        }
        r
    };
    let mut res = vec![vec![0.0; n]; n];
    let mut term = vec![vec![0.0; n]; n];
    for i in 0..n {
        res[i][i] = 1.0;
        term[i][i] = 1.0;
    }
    for k in 1..=18 {
        term = mul_f(&term, &a_num);
        let inv_k = 1.0 / k as f64;
        let mut max_t = 0.0f64;
        for i in 0..n {
            for j in 0..n {
                term[i][j] *= inv_k;
                res[i][j] += term[i][j];
                max_t = max_t.max(term[i][j].abs());
            }
        }
        if max_t < 1e-16 {
            break;
        }
    }
    for _ in 0..s {
        res = mul_f(&res, &res);
    }
    // Ceros de redondeo, relativos al tamaño de la matriz: con un umbral fijo de 1e-14,
    // expm(−40·A) salía entera a cero (sus elementos son del orden de e^(−40) ≈ 4·10^(−18)).
    let big = res.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    Ok(res
        .into_iter()
        .map(|row| row.into_iter().map(|v| if v.abs() <= 1e-14 * big { Expr::int(0) } else { Expr::float(v) }).collect())
        .collect())
}

/// Factorización de Cholesky A = L·Lᵀ (exacta si los datos lo son) para matrices simétricas definidas positivas.
pub fn cholesky(m: &M) -> Result<M, String> {
    if !is_square(m) {
        return Err("cholesky necesita una matriz cuadrada.".into());
    }
    let n = m.len();
    for i in 0..n {
        for j in (i + 1)..n {
            if !tidy(&sub(m[i][j].clone(), m[j][i].clone())).is_zero() {
                return Err("cholesky necesita una matriz simétrica.".into());
            }
        }
    }
    let mut l = zeros(n, n);
    for i in 0..n {
        for j in 0..=i {
            let sum = add((0..j).map(|k| mul(vec![l[i][k].clone(), l[j][k].clone()])).collect());
            let rem = tidy(&sub(m[i][j].clone(), sum));
            if i == j {
                if let Some(v) = numeric::approx(&rem) {
                    if v <= 1e-13 {
                        return Err("cholesky: la matriz no es definida positiva.".into());
                    }
                }
                l[i][j] = simplify(&sqrt(rem));
            } else {
                if l[j][j].is_zero() {
                    return Err("cholesky: la matriz no es definida positiva.".into());
                }
                l[i][j] = tidy(&div(rem, l[j][j].clone()));
            }
        }
    }
    Ok(l)
}

/// Ortogonalización (u ortonormalización si `normalize`) de Gram-Schmidt exacta.
pub fn gram_schmidt(vecs: &[Vec<Expr>], normalize: bool) -> Result<Vec<Vec<Expr>>, String> {
    if vecs.is_empty() {
        return Err("gram_schmidt necesita al menos un vector.".into());
    }
    let dim = vecs[0].len();
    if dim == 0 || vecs.iter().any(|v| v.len() != dim) {
        return Err("Todos los vectores tienen que tener la misma dimensión.".into());
    }
    let dot = |a: &[Expr], b: &[Expr]| tidy(&add(a.iter().zip(b).map(|(x, y)| mul(vec![x.clone(), y.clone()])).collect()));
    let mut basis: Vec<Vec<Expr>> = Vec::new();
    for v in vecs {
        let mut u = v.clone();
        for b in &basis {
            let num = dot(&u, b);
            let den = dot(b, b);
            if !den.is_zero() {
                let coeff = tidy(&div(num, den));
                for k in 0..dim {
                    u[k] = tidy(&sub(u[k].clone(), mul(vec![coeff.clone(), b[k].clone()])));
                }
            }
        }
        let n2 = dot(&u, &u);
        if n2.is_zero() || numeric::approx(&n2).is_some_and(|x| x.abs() < 1e-14) {
            continue; // vector dependiente: se omite
        }
        if normalize {
            let nrm = simplify(&sqrt(n2));
            for k in 0..dim {
                u[k] = tidy(&div(u[k].clone(), nrm.clone()));
            }
        }
        basis.push(u);
    }
    Ok(basis)
}

/// Autovalores y autovectores de una matriz simétrica real por rotaciones de Jacobi.
fn jacobi_sym(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.0; n]; n];
    for i in 0..n {
        v[i][i] = 1.0;
    }
    for _ in 0..(100 * n * n + 50) {
        let (mut p, mut q, mut max_off) = (0, 1.min(n - 1), 0.0f64);
        for i in 0..n {
            for j in (i + 1)..n {
                if a[i][j].abs() > max_off {
                    max_off = a[i][j].abs();
                    p = i;
                    q = j;
                }
            }
        }
        if max_off < 1e-14 || n < 2 {
            break;
        }
        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        let tau = (aqq - app) / (2.0 * apq);
        let t = if tau >= 0.0 { 1.0 / (tau + (1.0 + tau * tau).sqrt()) } else { -1.0 / (-tau + (1.0 + tau * tau).sqrt()) };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;
        for i in 0..n {
            if i != p && i != q {
                let aip = a[i][p];
                let aiq = a[i][q];
                a[i][p] = c * aip - s * aiq;
                a[p][i] = a[i][p];
                a[i][q] = s * aip + c * aiq;
                a[q][i] = a[i][q];
            }
        }
        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for i in 0..n {
            let vip = v[i][p];
            let viq = v[i][q];
            v[i][p] = c * vip - s * viq;
            v[i][q] = s * vip + c * viq;
        }
    }
    let vals: Vec<f64> = (0..n).map(|i| a[i][i]).collect();
    (vals, v)
}

fn mat_to_f64(m: &M) -> Result<Vec<Vec<f64>>, String> {
    let mut out = Vec::with_capacity(m.len());
    for row in m {
        let mut r = Vec::with_capacity(row.len());
        for e in row {
            let v = numeric::approx(e).filter(|x| x.is_finite()).ok_or("Esta descomposición necesita una matriz numérica.")?;
            r.push(v);
        }
        out.push(r);
    }
    Ok(out)
}

fn f64_to_mat(a: &[Vec<f64>]) -> M {
    let big = a.iter().flatten().fold(0.0f64, |acc, v| acc.max(v.abs())).max(1.0);
    a.iter()
        .map(|row| {
            row.iter()
                .map(|&v| {
                    if v.abs() <= 1e-13 * big {
                        Expr::int(0)
                    } else if (v - v.round()).abs() <= 1e-11 {
                        Expr::int(v.round() as i64)
                    } else {
                        Expr::float(v)
                    }
                })
                .collect()
        })
        .collect()
}

/// Descomposición en valores singulares numérica A = U · Σ · Vᵀ (devuelve `(U, S, V)`).
pub fn svd(m: &M) -> Result<(M, M, M), String> {
    let a = mat_to_f64(m)?;
    let (rows, cols) = (a.len(), a[0].len());
    // Forma Aᵀ·A (cols × cols), simétrica semidefinida positiva
    let mut ata = vec![vec![0.0; cols]; cols];
    for i in 0..cols {
        for j in i..cols {
            let s: f64 = (0..rows).map(|k| a[k][i] * a[k][j]).sum();
            ata[i][j] = s;
            ata[j][i] = s;
        }
    }
    let (evals, v_raw) = jacobi_sym(ata);
    let mut order: Vec<usize> = (0..cols).collect();
    order.sort_by(|&i, &j| evals[j].total_cmp(&evals[i]));
    let sigmas: Vec<f64> = order.iter().map(|&i| evals[i].max(0.0).sqrt()).collect();
    let mut v = vec![vec![0.0; cols]; cols];
    for (new_j, &old_j) in order.iter().enumerate() {
        for i in 0..cols {
            v[i][new_j] = v_raw[i][old_j];
        }
    }
    // Construye U (rows × rows): u_j = A·v_j / σ_j para σ_j > 0 y completa base ortonormal si falta.
    let k = rows.min(cols);
    let mut u_cols: Vec<Vec<f64>> = Vec::with_capacity(rows);
    for j in 0..k {
        if sigmas[j] > 1e-12 {
            let mut uj = vec![0.0; rows];
            for i in 0..rows {
                uj[i] = (0..cols).map(|c| a[i][c] * v[c][j]).sum::<f64>() / sigmas[j];
            }
            u_cols.push(uj);
        }
    }
    // Completa columnas faltantes de U por Gram-Schmidt con vectores canónicos
    let mut e_idx = 0usize;
    while u_cols.len() < rows && e_idx < rows {
        let mut cand = vec![0.0; rows];
        cand[e_idx] = 1.0;
        e_idx += 1;
        for prev in &u_cols {
            let d: f64 = cand.iter().zip(prev).map(|(x, y)| x * y).sum();
            for i in 0..rows {
                cand[i] -= d * prev[i];
            }
        }
        let nrm: f64 = cand.iter().map(|x| x * x).sum::<f64>().sqrt();
        if nrm > 1e-10 {
            for x in &mut cand {
                *x /= nrm;
            }
            u_cols.push(cand);
        }
    }
    let mut u = vec![vec![0.0; rows]; rows];
    for (j, col) in u_cols.iter().enumerate() {
        for i in 0..rows {
            u[i][j] = col[i];
        }
    }
    let mut s_mat = vec![vec![0.0; cols]; rows];
    for j in 0..k {
        s_mat[j][j] = sigmas[j];
    }
    Ok((f64_to_mat(&u), f64_to_mat(&s_mat), f64_to_mat(&v)))
}

/// Pseudoinversa de Moore-Penrose A⁺: exacta (AᵀA)⁻¹Aᵀ si es simbólica de rango completo, o vía SVD.
pub fn pinv(m: &M) -> Result<M, String> {
    let (rows, cols) = dims(m);
    if rows == 0 || cols == 0 {
        return Err("La matriz está vacía.".into());
    }
    // Intento numérico vía SVD (maneja matrices singulares y rectangulares de cualquier rango).
    if let Ok((u, s, v)) = svd(m) {
        let uf = mat_to_f64(&u)?;
        let sf = mat_to_f64(&s)?;
        let vf = mat_to_f64(&v)?;
        let k = rows.min(cols);
        let max_s = (0..k).map(|i| sf[i][i]).fold(0.0f64, f64::max);
        let tol = 1e-12 * max_s.max(1.0);
        // A⁺ = V · Σ⁺ · Uᵀ (cols × rows)
        let mut out = vec![vec![0.0; rows]; cols];
        for r in 0..k {
            if sf[r][r] > tol {
                let inv_s = 1.0 / sf[r][r];
                for i in 0..cols {
                    for j in 0..rows {
                        out[i][j] += vf[i][r] * inv_s * uf[j][r];
                    }
                }
            }
        }
        return Ok(f64_to_mat(&out));
    }
    // Respaldo simbólico exacto: (Aᵀ A)⁻¹ Aᵀ si rows ≥ cols, o Aᵀ (A Aᵀ)⁻¹ si rows < cols.
    let at = transpose(m);
    if rows >= cols {
        let ata = matmul(&at, m)?;
        let inv = inverse(&ata)?;
        matmul(&inv, &at)
    } else {
        let aat = matmul(m, &at)?;
        let inv = inverse(&aat)?;
        matmul(&at, &inv)
    }
}

/// Número de condición en norma 2: κ₂(A) = σ_max / σ_min.
pub fn cond_number(m: &M) -> Result<f64, String> {
    let (_, s, _) = svd(m)?;
    let (rows, cols) = dims(&s);
    let k = rows.min(cols);
    let sigmas: Vec<f64> = (0..k).map(|i| numeric::approx(&s[i][i]).unwrap_or(0.0)).collect();
    let max_s = sigmas.iter().copied().fold(0.0f64, f64::max);
    let min_s = sigmas.iter().copied().fold(f64::INFINITY, f64::min);
    if min_s <= 1e-14 * max_s.max(1.0) {
        return Ok(f64::INFINITY);
    }
    Ok(max_s / min_s)
}

/// Resultante exacta de dos polinomios p(x) y q(x) vía determinante de la matriz de Sylvester.
pub fn resultant(p: &Expr, q: &Expr, x: &str) -> Result<Expr, String> {
    let xe = Expr::sym(x);
    let cp = crate::poly::coeffs(&crate::poly::expand(p), &xe).ok_or("resultant necesita polinomios.")?;
    let cq = crate::poly::coeffs(&crate::poly::expand(q), &xe).ok_or("resultant necesita polinomios.")?;
    let m = cp.len() - 1;
    let n = cq.len() - 1;
    if m == 0 && n == 0 {
        return Ok(Expr::int(1));
    }
    if m == 0 {
        return Ok(pow(cp[0].clone(), Expr::int(n as i64)));
    }
    if n == 0 {
        return Ok(pow(cq[0].clone(), Expr::int(m as i64)));
    }
    let size = m + n;
    let mut s = zeros(size, size);
    // Primeras n filas: coeficientes de p (de mayor a menor grado)
    for row in 0..n {
        for j in 0..=m {
            s[row][row + j] = cp[m - j].clone();
        }
    }
    // Últimas m filas: coeficientes de q (de mayor a menor grado)
    for row in 0..m {
        for j in 0..=n {
            s[n + row][row + j] = cq[n - j].clone();
        }
    }
    determinant(&s)
}

/// Discriminante exacto de un polinomio p(x): (−1)^(n(n−1)/2) / a_n · Res(p, p').
pub fn discriminant(p: &Expr, x: &str) -> Result<Expr, String> {
    let xe = Expr::sym(x);
    let cp = crate::poly::coeffs(&crate::poly::expand(p), &xe).ok_or("discriminante necesita un polinomio.")?;
    let n = cp.len() - 1;
    if n < 1 {
        return Ok(Expr::int(0));
    }
    if n == 1 {
        return Ok(Expr::int(1));
    }
    let dp = crate::calculus::diff(p, &xe);
    let res = resultant(p, &dp, x)?;
    let sign = if (n * (n - 1) / 2) % 2 == 0 { Expr::int(1) } else { Expr::int(-1) };
    Ok(tidy(&div(mul(vec![sign, res]), cp[n].clone())))
}

/// Producto tensorial de Kronecker A ⊗ B.
pub fn kron(a: &M, b: &M) -> M {
    let (ra, ca) = dims(a);
    let (rb, cb) = dims(b);
    let mut out = zeros(ra * rb, ca * cb);
    for i in 0..ra {
        for j in 0..ca {
            for k in 0..rb {
                for l in 0..cb {
                    out[i * rb + k][j * cb + l] = tidy(&mul(vec![a[i][j].clone(), b[k][l].clone()]));
                }
            }
        }
    }
    out
}

/// Mínimos cuadrados: resuelve argmin ‖A·x − b‖₂ (ecuaciones normales exactas o pseudoinversa SVD).
pub fn least_squares(a: &M, b: &[Expr]) -> Result<Vec<Expr>, String> {
    let (rows, cols) = dims(a);
    if rows == 0 || cols == 0 || b.len() != rows {
        return Err("minimos_cuadrados(A, b): el número de filas de A debe coincidir con la longitud de b.".into());
    }
    let b_col: M = b.iter().map(|v| vec![v.clone()]).collect();
    // Intenta ecuaciones normales exactas (Aᵀ·A)⁻¹·Aᵀ·b cuando A tiene rango completo de columnas
    let at = transpose(a);
    if let Ok(ata) = matmul(&at, a) {
        if let Ok(inv) = inverse(&ata) {
            let atb = matmul(&at, &b_col)?;
            let x = matmul(&inv, &atb)?;
            return Ok(x.into_iter().map(|r| tidy(&r[0])).collect());
        }
    }
    // Respaldo con pseudoinversa de Moore-Penrose A⁺ · b (rango deficiente o subdeterminado)
    let p = pinv(a)?;
    let x = matmul(&p, &b_col)?;
    Ok(x.into_iter().map(|r| tidy(&r[0])).collect())
}

/// Polinomio mínimo exacto m_A(x) de una matriz cuadrada A (el polinomio mónico de menor grado con m_A(A) = 0).
pub fn minpoly(m: &M, x: &str) -> Result<Expr, String> {
    if !is_square(m) {
        return Err("polinomio_minimo necesita una matriz cuadrada.".into());
    }
    let n = m.len();
    let n2 = n * n;
    let flatten = |mat: &M| -> Vec<Expr> {
        let mut v = Vec::with_capacity(n2);
        for row in mat {
            v.extend(row.iter().cloned());
        }
        v
    };
    let mut pows: Vec<Vec<Expr>> = Vec::with_capacity(n + 1);
    let mut cur = identity(n);
    pows.push(flatten(&cur));
    for d in 1..=n {
        cur = matmul(&cur, m)?;
        let flat = flatten(&cur);
        // Comprueba si A^d es combinación lineal de I, A, …, A^(d-1) resolviendo Σ_{k=0}^{d-1} c_k A^k = A^d
        let mut aug = zeros(n2, d + 1);
        for r in 0..n2 {
            for col in 0..d {
                aug[r][col] = pows[col][r].clone();
            }
            aug[r][d] = flat[r].clone();
        }
        let (rr, pivots) = rref(&aug);
        // Compatible si ninguna fila no nula tiene su pivote en la última columna `d`
        let consistent = !pivots.contains(&d);
        if consistent && pivots.len() == d {
            // m_A(x) = x^d - Σ_{k=0}^{d-1} c_k x^k
            let xe = Expr::sym(x);
            let mut terms = vec![pow(xe.clone(), Expr::int(d as i64))];
            for k in 0..d {
                let ck = tidy(&rr[k][d]);
                if !ck.is_zero() {
                    let xk = if k == 0 { Expr::int(1) } else { pow(xe.clone(), Expr::int(k as i64)) };
                    terms.push(neg(mul(vec![ck, xk])));
                }
            }
            return Ok(tidy(&add(terms)));
        }
        pows.push(flat);
    }
    charpoly(m, x)
}

/// Potencia simbólica cerrada A^n = P · D^n · P⁻¹ para matrices diagonalizables.
pub fn mat_pow_sym(m: &M, n_expr: &Expr) -> Result<M, String> {
    if !is_square(m) {
        return Err("potencia_simbolica necesita una matriz cuadrada.".into());
    }
    let sz = m.len();
    let p_char = charpoly(m, "lambda")?;
    let s = crate::solve::solve_one(&p_char, "lambda").map_err(|e| format!("No he podido hallar los autovalores: {e}"))?;
    let mut cols: Vec<Vec<Expr>> = Vec::new();
    let mut d_vals: Vec<Expr> = Vec::new();
    for l in s.values {
        let shifted: M = m
            .iter()
            .enumerate()
            .map(|(i, r)| r.iter().enumerate().map(|(j, x)| if i == j { sub(x.clone(), l.clone()) } else { x.clone() }).collect())
            .collect();
        let (rr, pivots) = rref(&shifted);
        let free: Vec<usize> = (0..sz).filter(|c| !pivots.contains(c)).collect();
        for f in free {
            let mut v = vec![Expr::int(0); sz];
            v[f] = Expr::int(1);
            for (r, &p) in pivots.iter().enumerate() {
                v[p] = tidy(&neg(rr[r][f].clone()));
            }
            cols.push(v);
            d_vals.push(l.clone());
        }
    }
    if cols.len() != sz {
        // No diagonalizable: A^n = p(A) con p interpolando λ^n y sus derivadas en el espectro.
        let f = |l: &Expr, j: usize| {
            let falling = mul((0..j).map(|q| sub(n_expr.clone(), Expr::int(q as i64))).collect());
            mul(vec![falling, pow(l.clone(), sub(n_expr.clone(), Expr::int(j as i64)))])
        };
        let out = matrix_function(m, &f).map_err(|_| "La matriz no es diagonalizable y no he podido dar una fórmula cerrada para A^n.".to_string())?;
        // Comprobación con n = 6 frente al producto de verdad.
        if let Expr::Sym(nn) = n_expr {
            let mut power = identity(sz);
            for _ in 0..6 {
                power = matmul(&power, m)?;
            }
            let ok = (0..sz).all(|i| (0..sz).all(|j| numeric::eval_at(&out[i][j], nn, 6.0).zip(numeric::approx(&power[i][j])).is_some_and(|(p, q)| (p - q).abs() < 1e-8 * (1.0 + q.abs()))));
            if !ok {
                return Err("La matriz no es diagonalizable y no he podido dar una fórmula cerrada para A^n.".into());
            }
        }
        return Ok(out);
    }
    let p_mat: M = (0..sz).map(|i| (0..sz).map(|j| cols[j][i].clone()).collect()).collect();
    let p_inv = inverse(&p_mat)?;
    let mut dn = zeros(sz, sz);
    for (i, val) in d_vals.into_iter().enumerate() {
        dn[i][i] = simplify(&pow(val, n_expr.clone()));
    }
    let pdn = matmul(&p_mat, &dn)?;
    let res = matmul(&pdn, &p_inv)?;
    Ok(res.into_iter().map(|r| r.into_iter().map(|e| tidy(&e)).collect()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(rows: &[&[i64]]) -> M {
        rows.iter().map(|r| r.iter().map(|x| Expr::int(*x)).collect()).collect()
    }

    #[test]
    fn operaciones() {
        let a = m(&[&[1, 2], &[3, 4]]);
        assert_eq!(determinant(&a).unwrap(), Expr::int(-2));
        let inv = inverse(&a).unwrap();
        assert_eq!(matmul(&a, &inv).unwrap(), identity(2));
        assert_eq!(power(&a, 2).unwrap(), m(&[&[7, 10], &[15, 22]]));
        let b = m(&[&[2, 0, 1, 3], &[1, 1, 0, 2], &[0, 3, 1, 1], &[1, 0, 2, 1]]);
        assert_eq!(determinant(&b).unwrap(), Expr::int(-1));
        assert_eq!(rank(&m(&[&[1, 2], &[2, 4]])), 1);
        assert!(inverse(&m(&[&[1, 2], &[2, 4]])).is_err());
        assert_eq!(trace(&a).unwrap(), Expr::int(5));
    }
}
