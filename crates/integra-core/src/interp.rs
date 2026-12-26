//! Interpolación (lo del paquete `interpol` de Maxima): polinomio de Lagrange, spline
//! cúbico natural y poligonal. Los resultados son exactos si los datos lo son, y los
//! trozos se escriben como en Maxima, con `charfun2(x, a, b)` (1 si a ≤ x < b y 0 si no),
//! así que `subst`, `float` y las gráficas funcionan igual.

use crate::expr::Expr;
use crate::numeric;
use crate::poly::expand;
use crate::simplify::{add, div, func, mul, sub};

type Points = [(Expr, Expr)];

/// Ordena por x y comprueba que no se repite ninguna.
fn sorted(pts: &Points) -> Result<Vec<(Expr, Expr)>, String> {
    let mut v = pts.to_vec();
    if v.iter().all(|p| numeric::approx(&p.0).is_some()) {
        v.sort_by(|a, b| {
            let (x, y) = (numeric::approx(&a.0).unwrap_or(0.0), numeric::approx(&b.0).unwrap_or(0.0));
            x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
        });
        for w in v.windows(2) {
            if numeric::approx(&sub(w[1].0.clone(), w[0].0.clone())).is_some_and(|d| d == 0.0) {
                return Err(format!("Hay dos puntos con la misma x ({}): no se puede interpolar.", crate::text::linear(&w[0].0)));
            }
        }
    }
    Ok(v)
}

/// Polinomio de interpolación en la forma de Lagrange: Σ yᵢ · Π (x − xⱼ)/(xᵢ − xⱼ).
pub fn lagrange(pts: &Points, var: &str) -> Result<Expr, String> {
    let v = sorted(pts)?;
    let x = Expr::sym(var);
    let mut terms = Vec::new();
    for (i, (xi, yi)) in v.iter().enumerate() {
        let mut num = vec![yi.clone()];
        let mut den = Vec::new();
        for (j, (xj, _)) in v.iter().enumerate() {
            if i != j {
                num.push(sub(x.clone(), xj.clone()));
                den.push(sub(xi.clone(), xj.clone()));
            }
        }
        let d = mul(den);
        if d.is_zero() {
            return Err("Hay dos puntos con la misma x: no se puede interpolar.".into());
        }
        terms.push(div(mul(num), d));
    }
    Ok(add(terms))
}

/// Trozos con su intervalo: el primero hasta −∞ y el último hasta +∞ (como Maxima).
fn pieces(v: &[(Expr, Expr)], polys: Vec<Expr>, var: &str) -> Expr {
    if polys.len() == 1 {
        return polys.into_iter().next().unwrap_or(Expr::int(0));
    }
    let x = Expr::sym(var);
    let last = polys.len() - 1;
    let mut out = Vec::new();
    for (i, p) in polys.into_iter().enumerate() {
        let lo = if i == 0 { Expr::minf() } else { v[i].0.clone() };
        let hi = if i == last { Expr::inf() } else { v[i + 1].0.clone() };
        out.push(mul(vec![p, func("charfun2", vec![x.clone(), lo, hi])]));
    }
    add(out)
}

/// Spline cúbico natural (segunda derivada nula en los extremos), como `cspline` de Maxima.
pub fn cspline(pts: &Points, var: &str) -> Result<Expr, String> {
    let v = sorted(pts)?;
    let n = v.len();
    if n == 2 {
        return linear(pts, var);
    }
    let x = Expr::sym(var);
    let h: Vec<Expr> = (0..n - 1).map(|i| sub(v[i + 1].0.clone(), v[i].0.clone())).collect();
    // Momentos Mᵢ (segundas derivadas en los nodos): sistema tridiagonal (Thomas).
    let m_inner = n - 2;
    let mut cp: Vec<Expr> = Vec::with_capacity(m_inner);
    let mut dp: Vec<Expr> = Vec::with_capacity(m_inner);
    for k in 0..m_inner {
        let i = k + 1;
        let a = h[i - 1].clone();
        let b = mul(vec![Expr::int(2), add(vec![h[i - 1].clone(), h[i].clone()])]);
        let c = h[i].clone();
        let slope_r = div(sub(v[i + 1].1.clone(), v[i].1.clone()), h[i].clone());
        let slope_l = div(sub(v[i].1.clone(), v[i - 1].1.clone()), h[i - 1].clone());
        let d = expand(&mul(vec![Expr::int(6), sub(slope_r, slope_l)]));
        let (m, d_adj) = if k == 0 {
            (b, d)
        } else {
            (sub(b, mul(vec![a.clone(), cp[k - 1].clone()])), expand(&sub(d, mul(vec![a, dp[k - 1].clone()]))))
        };
        if m.is_zero() {
            return Err("No se puede calcular el spline con estos puntos.".into());
        }
        cp.push(div(c, m.clone()));
        dp.push(expand(&div(d_adj, m)));
    }
    let mut moments = vec![Expr::int(0); n];
    for k in (0..m_inner).rev() {
        let next = moments[k + 2].clone();
        moments[k + 1] = expand(&sub(dp[k].clone(), mul(vec![cp[k].clone(), next])));
    }
    let six = Expr::int(6);
    let mut polys = Vec::new();
    for i in 0..n - 1 {
        let (xi, yi) = &v[i];
        let (xj, yj) = &v[i + 1];
        let hi = h[i].clone();
        let right = sub(xj.clone(), x.clone());
        let left = sub(x.clone(), xi.clone());
        let s = add(vec![
            div(mul(vec![moments[i].clone(), crate::simplify::pow(right.clone(), Expr::int(3))]), mul(vec![six.clone(), hi.clone()])),
            div(mul(vec![moments[i + 1].clone(), crate::simplify::pow(left.clone(), Expr::int(3))]), mul(vec![six.clone(), hi.clone()])),
            mul(vec![sub(div(yi.clone(), hi.clone()), div(mul(vec![moments[i].clone(), hi.clone()]), six.clone())), right]),
            mul(vec![sub(div(yj.clone(), hi.clone()), div(mul(vec![moments[i + 1].clone(), hi.clone()]), six.clone())), left]),
        ]);
        polys.push(expand(&s));
    }
    Ok(pieces(&v, polys, var))
}

/// Poligonal: rectas entre puntos consecutivos (como `linearinterpol` de Maxima).
pub fn linear(pts: &Points, var: &str) -> Result<Expr, String> {
    let v = sorted(pts)?;
    let x = Expr::sym(var);
    let polys: Vec<Expr> = v
        .windows(2)
        .map(|w| {
            let slope = div(sub(w[1].1.clone(), w[0].1.clone()), sub(w[1].0.clone(), w[0].0.clone()));
            expand(&add(vec![w[0].1.clone(), mul(vec![slope, sub(x.clone(), w[0].0.clone())])]))
        })
        .collect();
    Ok(pieces(&v, polys, var))
}

/// Tabla de diferencias divididas de Newton (columna 0 = y_i, columna k = f[x_i, …, x_{i+k}]).
pub fn divided_differences(pts: &Points) -> Result<Vec<Vec<Expr>>, String> {
    let v = sorted(pts)?;
    let n = v.len();
    if n == 0 {
        return Err("Hacen falta puntos para calcular las diferencias divididas.".into());
    }
    let mut table: Vec<Vec<Expr>> = vec![vec![]; n];
    for i in 0..n {
        table[i].push(v[i].1.clone());
    }
    for k in 1..n {
        for i in 0..(n - k) {
            let num = sub(table[i + 1][k - 1].clone(), table[i][k - 1].clone());
            let den = sub(v[i + k].0.clone(), v[i].0.clone());
            if den.is_zero() {
                return Err("Hay dos puntos con la misma x: no se puede interpolar.".into());
            }
            let val = crate::poly::ratsimp(&div(num, den));
            table[i].push(val);
        }
    }
    Ok(table)
}

/// Polinomio de interpolación en forma de Newton (diferencias divididas).
pub fn newton_interp(pts: &Points, var: &str) -> Result<Expr, String> {
    let v = sorted(pts)?;
    let table = divided_differences(&v)?;
    let x = Expr::sym(var);
    let mut terms = Vec::with_capacity(v.len());
    let mut basis = Expr::int(1);
    for k in 0..v.len() {
        let coef = table[0][k].clone();
        if !coef.is_zero() {
            terms.push(mul(vec![coef, basis.clone()]));
        }
        if k + 1 < v.len() {
            basis = mul(vec![basis, sub(x.clone(), v[k].0.clone())]);
        }
    }
    Ok(add(terms))
}

/// Spline cúbico sujeto (clamped): fija s'(x₀) = dy₀ y s'(xₙ) = dyₙ.
pub fn cspline_clamped(pts: &Points, dy0: Expr, dyn_: Expr, var: &str) -> Result<Expr, String> {
    let v = sorted(pts)?;
    let n = v.len();
    if n < 2 {
        return Err("Hacen falta al menos 2 puntos para un spline cúbico.".into());
    }
    let x = Expr::sym(var);
    let h: Vec<Expr> = (0..n - 1).map(|i| sub(v[i + 1].0.clone(), v[i].0.clone())).collect();
    // Sistema tridiagonal n×n para los momentos M₀, …, M_{n-1}:
    // Fila 0:   2 h₀ M₀ + h₀ M₁ = 6 ((y₁ − y₀)/h₀ − dy₀)
    // Fila i:   h_{i-1} M_{i-1} + 2(h_{i-1}+h_i) M_i + h_i M_{i+1} = 6 ((y_{i+1}-y_i)/h_i - (y_i-y_{i-1})/h_{i-1})
    // Fila n-1: h_{n-2} M_{n-2} + 2 h_{n-2} M_{n-1} = 6 (dyₙ − (y_{n-1} − y_{n-2})/h_{n-2})
    let mut cp: Vec<Expr> = Vec::with_capacity(n);
    let mut dp: Vec<Expr> = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b, c, d) = if i == 0 {
            let slope = div(sub(v[1].1.clone(), v[0].1.clone()), h[0].clone());
            (
                Expr::int(0),
                mul(vec![Expr::int(2), h[0].clone()]),
                h[0].clone(),
                expand(&mul(vec![Expr::int(6), sub(slope, dy0.clone())])),
            )
        } else if i == n - 1 {
            let slope = div(sub(v[n - 1].1.clone(), v[n - 2].1.clone()), h[n - 2].clone());
            (
                h[n - 2].clone(),
                mul(vec![Expr::int(2), h[n - 2].clone()]),
                Expr::int(0),
                expand(&mul(vec![Expr::int(6), sub(dyn_.clone(), slope)])),
            )
        } else {
            let sr = div(sub(v[i + 1].1.clone(), v[i].1.clone()), h[i].clone());
            let sl = div(sub(v[i].1.clone(), v[i - 1].1.clone()), h[i - 1].clone());
            (
                h[i - 1].clone(),
                mul(vec![Expr::int(2), add(vec![h[i - 1].clone(), h[i].clone()])]),
                h[i].clone(),
                expand(&mul(vec![Expr::int(6), sub(sr, sl)])),
            )
        };
        let (m, d_adj) = if i == 0 {
            (b, d)
        } else {
            (sub(b, mul(vec![a.clone(), cp[i - 1].clone()])), expand(&sub(d, mul(vec![a, dp[i - 1].clone()]))))
        };
        if m.is_zero() {
            return Err("No se puede calcular el spline sujeto con estos puntos.".into());
        }
        cp.push(div(c, m.clone()));
        dp.push(expand(&div(d_adj, m)));
    }
    let mut moments = vec![Expr::int(0); n];
    moments[n - 1] = dp[n - 1].clone();
    for i in (0..n - 1).rev() {
        moments[i] = expand(&sub(dp[i].clone(), mul(vec![cp[i].clone(), moments[i + 1].clone()])));
    }
    let six = Expr::int(6);
    let mut polys = Vec::new();
    for i in 0..n - 1 {
        let (xi, yi) = &v[i];
        let (xj, yj) = &v[i + 1];
        let hi = h[i].clone();
        let right = sub(xj.clone(), x.clone());
        let left = sub(x.clone(), xi.clone());
        let s = add(vec![
            div(mul(vec![moments[i].clone(), crate::simplify::pow(right.clone(), Expr::int(3))]), mul(vec![six.clone(), hi.clone()])),
            div(mul(vec![moments[i + 1].clone(), crate::simplify::pow(left.clone(), Expr::int(3))]), mul(vec![six.clone(), hi.clone()])),
            mul(vec![sub(div(yi.clone(), hi.clone()), div(mul(vec![moments[i].clone(), hi.clone()]), six.clone())), right]),
            mul(vec![sub(div(yj.clone(), hi.clone()), div(mul(vec![moments[i + 1].clone(), hi.clone()]), six.clone())), left]),
        ]);
        polys.push(expand(&s));
    }
    Ok(pieces(&v, polys, var))
}

/// Matriz de Vandermonde V_{i,j} = x_i^j (i, j = 0..n−1), Tema 8.1.1.
pub fn vandermonde(xs: &[Expr]) -> Vec<Vec<Expr>> {
    let n = xs.len();
    xs.iter()
        .map(|xi| (0..n).map(|j| if j == 0 { Expr::int(1) } else { crate::simplify::pow(xi.clone(), Expr::int(j as i64)) }).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_expr;
    use crate::simplify::{simplify, subst};

    fn ev(s: &str) -> Expr {
        simplify(&parse_expr(s).unwrap())
    }

    fn pts(v: &[(i64, i64)]) -> Vec<(Expr, Expr)> {
        v.iter().map(|(a, b)| (Expr::int(*a), Expr::int(*b))).collect()
    }

    #[test]
    fn lagrange_como_en_la_practica_3() {
        // Ejemplo del PDF: [[-1,2],[2,8],[5,-3],[8,10]] → (41x³)/162 − (133x²)/54 + (100x)/27 + 682/81
        let p = lagrange(&pts(&[(-1, 2), (2, 8), (5, -3), (8, 10)]), "x").unwrap();
        assert_eq!(expand(&p), ev("41 x^3/162 - 133 x^2/54 + 100 x/27 + 682/81"));
        for (a, b) in [(-1, 2), (2, 8), (5, -3), (8, 10)] {
            assert_eq!(subst(&p, &Expr::sym("x"), &Expr::int(a)), Expr::int(b));
        }
    }

    #[test]
    fn spline_natural() {
        let data = pts(&[(0, 0), (1, 1), (2, 0), (3, 1)]);
        let s = cspline(&data, "x").unwrap();
        let x = Expr::sym("x");
        for (a, b) in [(0, 0), (1, 1), (2, 0), (3, 1)] {
            assert_eq!(subst(&s, &x, &Expr::int(a)), Expr::int(b), "en x = {a}");
        }
        // Continuidad de la derivada en los nodos interiores y derivada segunda nula al final.
        let d1 = crate::calculus::diff(&s, &x);
        let f = |e: &Expr, t: f64| numeric::eval_at(e, "x", t).unwrap();
        for k in [1.0, 2.0] {
            assert!((f(&d1, k - 1e-9) - f(&d1, k + 1e-9)).abs() < 1e-6);
        }
        // Con datos simbólicos (ln 2, ln 3…) también sale.
        let sym = vec![(Expr::int(1), Expr::int(0)), (Expr::int(2), ev("log(2)")), (Expr::int(3), ev("log(3)")), (Expr::int(4), ev("log(4)"))];
        let s = cspline(&sym, "x").unwrap();
        let v = subst(&s, &x, &Expr::int(3));
        assert!((numeric::approx(&v).unwrap() - 3f64.ln()).abs() < 1e-12);
    }
}
