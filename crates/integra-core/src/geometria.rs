//! Geometría riemanniana y relatividad general: símbolos de Christoffel, tensores de Riemann,
//! Ricci y Einstein, invariantes, geodésicas, y superficies en el espacio.
// (las fórmulas de los tensores se leen mejor con sus índices, como en los libros)
#![allow(clippy::needless_range_loop)]

use crate::calculus::diff;
use crate::expr::Expr;
use crate::matrix::{self, M};
use crate::poly::{expand, ratsimp};
use crate::reloj::check;
use crate::eval::trigsimp;
use crate::simplify::{add, div, mul, neg, pow, simplify, sqrt, sub};

/// Una métrica con sus coordenadas, su inversa y sus símbolos de Christoffel Γᵏᵢⱼ.
pub struct Metric {
    pub x: Vec<Expr>,
    pub g: M,
    pub inv: M,
    /// gamma[k][i][j] = Γᵏᵢⱼ
    pub gamma: Vec<M>,
}

/// Forma corta de una componente: racional, con sen² + cos² = 1, y factorizada.
pub fn neat(e: &Expr) -> Expr {
    if e.is_zero() || e.is_num() {
        return e.clone();
    }
    let r = ratsimp(&trigsimp(&ratsimp(e)));
    if r.is_zero() {
        return r;
    }
    let f = crate::poly::factor(&r);
    if crate::text::linear(&f).len() <= crate::text::linear(&r).len() { f } else { r }
}

impl Metric {
    pub fn new(g: M, x: Vec<Expr>) -> Result<Metric, String> {
        let n = x.len();
        if n == 0 || g.len() != n || g.iter().any(|r| r.len() != n) {
            return Err(format!("La métrica tiene que ser una matriz {n}×{n}, una fila por coordenada."));
        }
        for i in 0..n {
            for j in 0..i {
                if !simplify(&expand(&sub(g[i][j].clone(), g[j][i].clone()))).is_zero() {
                    return Err("La métrica tiene que ser una matriz simétrica.".into());
                }
            }
        }
        let diagonal = (0..n).all(|i| (0..n).all(|j| i == j || g[i][j].is_zero()));
        let inv: M = if diagonal {
            if g.iter().enumerate().any(|(i, r)| r[i].is_zero()) {
                return Err("La métrica es degenerada (determinante 0).".into());
            }
            (0..n).map(|i| (0..n).map(|j| if i == j { div(Expr::int(1), g[i][i].clone()) } else { Expr::int(0) }).collect()).collect()
        } else {
            matrix::inverse(&g)?.iter().map(|r| r.iter().map(neat).collect()).collect()
        };
        // Γᵏᵢⱼ = ½·gᵏˡ·(∂ᵢgⱼₗ + ∂ⱼgᵢₗ − ∂ₗgᵢⱼ)
        let dg: Vec<M> = x.iter().map(|v| g.iter().map(|r| r.iter().map(|e| diff(e, v)).collect()).collect()).collect();
        let mut gamma = vec![matrix::zeros(n, n); n];
        for k in 0..n {
            for i in 0..n {
                for j in 0..=i {
                    check();
                    let t: Vec<Expr> = (0..n)
                        .filter(|l| !inv[k][*l].is_zero())
                        .map(|l| mul(vec![Expr::frac(1, 2), inv[k][l].clone(), add(vec![dg[i][j][l].clone(), dg[j][i][l].clone(), neg(dg[l][i][j].clone())])]))
                        .collect();
                    let v = neat(&add(t));
                    gamma[k][i][j] = v.clone();
                    gamma[k][j][i] = v;
                }
            }
        }
        Ok(Metric { x, g, inv, gamma })
    }

    pub fn n(&self) -> usize {
        self.x.len()
    }

    /// Rᵃ_bcd = ∂_cΓᵃ_bd − ∂_dΓᵃ_bc + Γᵃ_ceΓᵉ_bd − Γᵃ_deΓᵉ_bc, sin simplificar.
    fn riemann_raw(&self, a: usize, b: usize, c: usize, d: usize) -> Expr {
        if c == d {
            return Expr::int(0);
        }
        check();
        let g = &self.gamma;
        let mut t = vec![diff(&g[a][b][d], &self.x[c]), neg(diff(&g[a][b][c], &self.x[d]))];
        for e in 0..self.n() {
            t.push(mul(vec![g[a][c][e].clone(), g[e][b][d].clone()]));
            t.push(neg(mul(vec![g[a][d][e].clone(), g[e][b][c].clone()])));
        }
        add(t)
    }

    /// Las componentes R_abcd no nulas con a < b, c < d y (a, b) ≤ (c, d).
    pub fn riemann(&self) -> Vec<([usize; 4], Expr)> {
        let n = self.n();
        let mut out = Vec::new();
        let pairs: Vec<(usize, usize)> = (0..n).flat_map(|b| (0..b).map(move |a| (a, b))).collect();
        for (i, (a, b)) in pairs.iter().enumerate() {
            for (c, d) in pairs.iter().skip(i) {
                let t: Vec<Expr> = (0..n).filter(|e| !self.g[*a][*e].is_zero()).map(|e| mul(vec![self.g[*a][e].clone(), self.riemann_raw(e, *b, *c, *d)])).collect();
                let v = neat(&add(t));
                if !v.is_zero() {
                    out.push(([*a, *b, *c, *d], v));
                }
            }
        }
        out
    }

    /// R_bd = Rᵃ_bad
    pub fn ricci(&self) -> M {
        let n = self.n();
        let mut r = matrix::zeros(n, n);
        for b in 0..n {
            for d in 0..=b {
                let v = neat(&add((0..n).map(|a| self.riemann_raw(a, b, a, d)).collect()));
                r[b][d] = v.clone();
                r[d][b] = v;
            }
        }
        r
    }

    pub fn scalar(&self, ricci: &M) -> Expr {
        let n = self.n();
        neat(&add((0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| mul(vec![self.inv[i][j].clone(), ricci[i][j].clone()])).collect()))
    }

    /// G = Ric − ½·R·g
    pub fn einstein(&self) -> M {
        let ric = self.ricci();
        let r = self.scalar(&ric);
        ric.iter().zip(&self.g).map(|(p, q)| p.iter().zip(q).map(|(a, b)| neat(&sub(a.clone(), mul(vec![Expr::frac(1, 2), r.clone(), b.clone()])))).collect()).collect()
    }

    /// K = R_abcd·Rᵃᵇᶜᵈ
    pub fn kretschmann(&self) -> Expr {
        let n = self.n();
        // Rᵃᵇ_cd = gᵇᵉ·Rᵃ_ecd, y K = Rᵃᵇ_cd·Rᶜᵈ_ab
        let mut m = vec![Expr::int(0); n * n * n * n];
        let at = |a: usize, b: usize, c: usize, d: usize| ((a * n + b) * n + c) * n + d;
        for a in 0..n {
            for c in 0..n {
                for d in 0..c {
                    let row: Vec<Expr> = (0..n).map(|e| neat(&self.riemann_raw(a, e, c, d))).collect();
                    for b in 0..n {
                        let v = neat(&add((0..n).map(|e| mul(vec![self.inv[b][e].clone(), row[e].clone()])).collect()));
                        m[at(a, b, d, c)] = neg(v.clone());
                        m[at(a, b, c, d)] = v;
                    }
                }
            }
        }
        let mut t = Vec::new();
        for a in 0..n {
            for b in 0..n {
                for c in 0..n {
                    for d in 0..n {
                        let (p, q) = (&m[at(a, b, c, d)], &m[at(c, d, a, b)]);
                        if !p.is_zero() && !q.is_zero() {
                            t.push(mul(vec![p.clone(), q.clone()]));
                        }
                    }
                }
            }
        }
        neat(&add(t))
    }

    /// d²xᵏ/ds² = −Γᵏᵢⱼ·(dxⁱ/ds)(dxʲ/ds)
    pub fn geodesics(&self, s: &Expr) -> Vec<Expr> {
        let n = self.n();
        let d = |i: usize| Expr::fun("diff", vec![self.x[i].clone(), s.clone()]);
        (0..n)
            .map(|k| {
                let mut t = Vec::new();
                for i in 0..n {
                    for j in 0..=i {
                        if !self.gamma[k][i][j].is_zero() {
                            t.push(mul(vec![Expr::int(if i == j { -1 } else { -2 }), self.gamma[k][i][j].clone(), d(i), d(j)]));
                        }
                    }
                }
                Expr::eq(Expr::fun("diff", vec![self.x[k].clone(), s.clone(), Expr::int(2)]), add(t))
            })
            .collect()
    }
}

/// Nombre de una componente: `R_tθtθ`, `Γ^r_tt`.
pub fn component(head: &str, x: &[Expr], idx: &[usize]) -> Expr {
    let s: String = idx.iter().map(|i| crate::text::display_name(&crate::text::linear(&x[*i]))).collect();
    Expr::sym(&format!("{head}{s}"))
}

/// Métrica inducida por una parametrización X(u): gᵢⱼ = ∂ᵢX·∂ⱼX.
pub fn induced(x: &[Expr], u: &[Expr]) -> M {
    let d: Vec<Vec<Expr>> = u.iter().map(|v| x.iter().map(|c| diff(c, v)).collect()).collect();
    d.iter().map(|p| d.iter().map(|q| neat(&add(p.iter().zip(q).map(|(a, b)| mul(vec![a.clone(), b.clone()])).collect()))).collect()).collect()
}

/// Segunda forma fundamental de X(u, v) en ℝ³ (sin dividir entre la norma) y |X_u × X_v|².
fn second_raw(x: &[Expr], u: &[Expr]) -> Option<([Expr; 3], Expr)> {
    if x.len() != 3 || u.len() != 2 {
        return None;
    }
    let d = |v: &Expr| -> Vec<Expr> { x.iter().map(|c| diff(c, v)).collect() };
    let (a, b) = (d(&u[0]), d(&u[1]));
    let n: Vec<Expr> = (0..3).map(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        neat(&sub(mul(vec![a[j].clone(), b[k].clone()]), mul(vec![a[k].clone(), b[j].clone()])))
    }).collect();
    let dot = |p: &[Expr]| neat(&add(p.iter().zip(&n).map(|(a, b)| mul(vec![a.clone(), b.clone()])).collect()));
    let dd = |p: &[Expr], v: &Expr| -> Vec<Expr> { p.iter().map(|c| diff(c, v)).collect() };
    let form = [dot(&dd(&a, &u[0])), dot(&dd(&a, &u[1])), dot(&dd(&b, &u[1]))];
    Some((form, neat(&add(n.iter().map(|c| pow(c.clone(), Expr::int(2))).collect()))))
}

/// Segunda forma fundamental [[e, f], [f, g]].
pub fn second_form(x: &[Expr], u: &[Expr]) -> Option<M> {
    let ([e, f, g], n2) = second_raw(x, u)?;
    let r = root(&n2);
    let q = |v: Expr| neat(&simplify(&div(v, r.clone())));
    Some(vec![vec![q(e), q(f.clone())], vec![q(f), q(g)]])
}

/// √ de un cuadrado perfecto, sin valores absolutos (la orientación es arbitraria).
fn root(e: &Expr) -> Expr {
    fn plain(e: &Expr) -> Expr {
        match e {
            Expr::Fun(n, a) if n == "abs" => a[0].clone(),
            o => o.map(plain),
        }
    }
    // √ factor a factor: a⁴·sen²u → a²·sen u
    let half = |u: &Expr| match u {
        Expr::Pow(b, k) if k.as_i64().is_some_and(|k| k % 2 == 0) => pow((**b).clone(), mul(vec![Expr::frac(1, 2), (**k).clone()])),
        u => sqrt(u.clone()),
    };
    let f = if e.is_num() { e.clone() } else { crate::poly::factor(e) };
    plain(&simplify(&match &f {
        Expr::Mul(v) => mul(v.iter().map(half).collect()),
        u => half(u),
    }))
}

/// Curvatura de Gauss: (eg − f²)/|X_u × X_v|⁴.
pub fn gauss(x: &[Expr], u: &[Expr]) -> Option<Expr> {
    let ([e, f, g], n2) = second_raw(x, u)?;
    Some(neat(&div(sub(mul(vec![e, g]), pow(f, Expr::int(2))), pow(n2, Expr::int(2)))))
}

/// Curvatura media: (eG − 2fF + gE)/(2·(EG − F²)).
pub fn mean(x: &[Expr], u: &[Expr]) -> Option<Expr> {
    let ([e, f, g], n2) = second_raw(x, u)?;
    let i = induced(x, u);
    let num = neat(&add(vec![mul(vec![e, i[1][1].clone()]), mul(vec![Expr::int(-2), f, i[0][1].clone()]), mul(vec![g, i[0][0].clone()])]));
    let r = root(&n2);
    Some(neat(&simplify(&div(num, mul(vec![Expr::int(2), n2, r])))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(s: &str) -> Expr {
        simplify(&crate::parse::parse_expr(s).expect(s))
    }

    fn metric(d: &[&str], x: &[&str]) -> Metric {
        let n = d.len();
        let g = (0..n).map(|i| (0..n).map(|j| if i == j { e(d[i]) } else { Expr::int(0) }).collect()).collect();
        Metric::new(g, x.iter().map(|s| Expr::sym(s)).collect()).expect("métrica")
    }

    #[test]
    fn esfera_y_agujero_negro() {
        let s = metric(&["a^2", "a^2*sin(t)^2"], &["t", "p"]);
        assert_eq!(s.scalar(&s.ricci()), e("2/a^2"));
        // Schwarzschild: vacío, con la singularidad solo en r = 0.
        let b = metric(&["-(1 - 2*M/r)", "1/(1 - 2*M/r)", "r^2", "r^2*sin(h)^2"], &["t", "r", "h", "p"]);
        assert!(b.ricci().iter().flatten().all(|v| v.is_zero()));
        assert_eq!(b.kretschmann(), e("48*M^2/r^6"));
        assert_eq!(b.gamma[1][0][0], neat(&e("M*(r - 2*M)/r^3")));
    }

    #[test]
    fn superficies() {
        let u = [Expr::sym("u"), Expr::sym("v")];
        let t: Vec<Expr> = ["(R + r*cos(v))*cos(u)", "(R + r*cos(v))*sin(u)", "r*sin(v)"].iter().map(|s| e(s)).collect();
        let k = gauss(&t, &u).expect("3 componentes");
        assert!(crate::poly::same(&k, &e("cos(v)/(r*(R + r*cos(v)))")), "{}", crate::text::linear(&k));
        // El catenoide es mínimo.
        let c: Vec<Expr> = ["cosh(v)*cos(u)", "cosh(v)*sin(u)", "v"].iter().map(|s| e(s)).collect();
        let h = mean(&c, &u).expect("3 componentes");
        let v = crate::numeric::eval_with(&h, &|s| Some(if s == "u" { 0.4 } else { 0.9 })).expect("un número");
        assert!(v.abs() < 1e-12, "{}", crate::text::linear(&h));
    }
}
