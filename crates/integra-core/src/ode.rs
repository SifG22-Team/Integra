//! Ecuaciones diferenciales ordinarias: solución simbólica (`ode2`, `ic1`, `ic2`)
//! y método numérico de Runge-Kutta de orden 4 (`rk`).

use crate::calculus::{diff, integrate, ratsimp_if_smaller};
use crate::eval::trigsimp;
use crate::expr::{Expr, Rel};
use crate::numeric;
use crate::poly::{coeffs, expand, factor, ratsimp, together};
use crate::simplify::{add, cos, div, exp, func, ln, mul, neg, num_den, pow, recip, simplify, sin, sqrt, sub, subst};
use crate::solve;

const DY: &str = "§dy";
const D2Y: &str = "§d2y";
const D3Y: &str = "§d3y";
const D4Y: &str = "§d4y";

/// Sustituye `diff(y, x)` / `diff(y, x, 1)` por `§dy`, orden 2 por `§d2y`, 3 por `§d3y`, 4 por `§d4y`.
/// También acepta `y(x)` como sinónimo de `y`.
fn normalize_ode(e: &Expr, y: &str, x: &str) -> Result<Expr, String> {
    match e {
        Expr::Fun(name, args) if name == "diff" && args.len() >= 2 => {
            let is_y = match &args[0] {
                Expr::Sym(s) => s == y,
                Expr::Fun(f, a) => f == y && a.len() == 1 && a[0].is_sym(x),
                _ => false,
            };
            if is_y && args[1].is_sym(x) {
                let order = match args.get(2) {
                    None => 1,
                    Some(k) => k.as_i64().ok_or("El orden de la derivada tiene que ser un entero.")?,
                };
                return match order {
                    0 => Ok(Expr::sym(y)),
                    1 => Ok(Expr::sym(DY)),
                    2 => Ok(Expr::sym(D2Y)),
                    3 => Ok(Expr::sym(D3Y)),
                    4 => Ok(Expr::sym(D4Y)),
                    _ => Err("ode2 resuelve ecuaciones diferenciales hasta orden 4.".into()),
                };
            }
            Ok(e.clone())
        }
        Expr::Fun(f, a) if f == y && a.len() == 1 && a[0].is_sym(x) => Ok(Expr::sym(y)),
        Expr::Add(v) => Ok(add(v.iter().map(|t| normalize_ode(t, y, x)).collect::<Result<Vec<_>, _>>()?)),
        Expr::Mul(v) => Ok(mul(v.iter().map(|t| normalize_ode(t, y, x)).collect::<Result<Vec<_>, _>>()?)),
        Expr::Pow(b, n) => Ok(pow(normalize_ode(b, y, x)?, normalize_ode(n, y, x)?)),
        Expr::Rel(r, a, b) => Ok(Expr::Rel(*r, Box::new(normalize_ode(a, y, x)?), Box::new(normalize_ode(b, y, x)?))),
        Expr::Fun(f, a) => Ok(func(f, a.iter().map(|t| normalize_ode(t, y, x)).collect::<Result<Vec<_>, _>>()?)),
        other => Ok(other.clone()),
    }
}

/// La derivada de mayor orden despejada, y los símbolos de y, y′… de los que depende.
pub fn highest_derivative(eq: &Expr, y: &str, x: &str) -> Result<(Expr, Vec<Expr>), String> {
    let f = solve::to_zero(&normalize_ode(eq, y, x)?);
    let names = [DY, D2Y, D3Y, D4Y];
    let k = names.iter().rposition(|n| !f.free_of_sym(n)).ok_or("La ecuación no contiene ninguna derivada.")?;
    let s = solve::solve_one(&f, names[k])?;
    let [r] = s.values.as_slice() else { return Err("No he podido despejar la derivada de mayor orden.".into()) };
    let ds = std::iter::once(Expr::sym(y)).chain(names[..k].iter().map(|n| Expr::sym(n))).collect();
    Ok((r.clone(), ds))
}

/// Resuelve una EDO de primer, segundo, tercer o cuarto orden (`ode2(eq, y, x)`).
pub fn solve_ode2(eq: &Expr, y: &str, x: &str) -> Result<Expr, String> {
    let norm = normalize_ode(eq, y, x)?;
    let f = solve::to_zero(&norm);
    let dy = Expr::sym(DY);
    let d2y = Expr::sym(D2Y);
    let d3y = Expr::sym(D3Y);
    let d4y = Expr::sym(D4Y);
    let ye = Expr::sym(y);
    let xe = Expr::sym(x);

    if !f.free_of(&d4y) || !f.free_of(&d3y) {
        solve_higher_order(&f, &ye, &xe, &[dy, d2y, d3y, d4y])
    } else if !f.free_of(&d2y) {
        solve_second_order(&f, &ye, &xe, &dy, &d2y)
    } else if !f.free_of(&dy) {
        solve_first_order(&f, &ye, &xe, &dy, "%c")
    } else {
        Err("La ecuación no contiene ninguna derivada respecto de la variable independiente.".into())
    }
}

// ---------------------------------------------------------------------------
// Primer orden: F(x, y, y') = 0
// ---------------------------------------------------------------------------

fn solve_first_order(f: &Expr, y: &Expr, x: &Expr, dy: &Expr, c_name: &str) -> Result<Expr, String> {
    let c = Expr::sym(c_name);
    // Extrae y' de forma lineal si es posible: N(x, y)·y' + M(x, y) = 0
    if let Some(cs) = coeffs(f, dy) {
        if cs.len() == 2 && !cs[1].is_zero() {
            let (m, n) = (cs[0].clone(), cs[1].clone());
            let rhs = ratsimp(&neg(div(m.clone(), n.clone())));
            if let Some(sol) = try_first_order_rhs(&rhs, y, x, &c) {
                return Ok(sol);
            }
            // Exacta: M(x, y) + N(x, y)·y' = 0 con ∂M/∂y = ∂N/∂x
            if let Some(sol) = try_exact(&m, &n, y, x, &c) {
                return Ok(sol);
            }
            if let Some(sol) = crate::edo2::riccati(&rhs, y, x, &c) {
                return Ok(sol);
            }
            return Err("No he podido resolver esta ecuación diferencial de primer orden.".into());
        }
    }
    // Clairaut: y = x·y' + h(y') → las rectas y = C·x + h(C), y su envolvente.
    if let Some(cs) = coeffs(f, y).filter(|c| c.len() == 2 && c[1].is_num()) {
        let r = ratsimp(&neg(div(cs[0].clone(), cs[1].clone())));
        let h = simplify(&expand(&sub(r.clone(), mul(vec![x.clone(), dy.clone()]))));
        if h.free_of(x) && h.free_of(y) && !h.free_of(dy) {
            let mut out = vec![Expr::eq(y.clone(), subst(&r, dy, &c))];
            // Envolvente: x + h'(p) = 0
            if let Ok(s) = solve::solve_one(&add(vec![x.clone(), diff(&h, dy)]), DY) {
                if !s.approximate {
                    out.extend(s.values.iter().map(|p| Expr::eq(y.clone(), ratsimp(&subst(&r, dy, p)))));
                }
            }
            return Ok(if out.len() == 1 { out.remove(0) } else { Expr::List(out) });
        }
    }
    // No lineal en y': se despeja, y cada rama da una familia de soluciones.
    let sols = solve::solve_one(f, DY)?;
    if !sols.values.is_empty() && sols.values.len() <= 4 {
        if let Some(mut v) = sols.values.iter().map(|r| if r.is_zero() { Some(Expr::eq(y.clone(), c.clone())) } else { try_first_order_rhs(r, y, x, &c) }).collect::<Option<Vec<_>>>() {
            v.dedup();
            return Ok(if v.len() == 1 { v.remove(0) } else { Expr::List(v) });
        }
    }
    Err("No he podido resolver esta ecuación diferencial de primer orden.".into())
}

fn try_first_order_rhs(rhs: &Expr, y: &Expr, x: &Expr, c: &Expr) -> Option<Expr> {
    // 1. Integración directa: y' = f(x)
    if rhs.free_of(y) {
        let int_r = integrate(rhs, x)?;
        return Some(Expr::eq(y.clone(), ratsimp_if_smaller(&add(vec![int_r, c.clone()]))));
    }
    // 2. Lineal de primer orden: y' + P(x)·y = Q(x)  <=>  rhs = Q(x) − P(x)·y
    if let Some(cs) = coeffs(rhs, y) {
        if cs.len() == 2 && !cs[1].is_zero() {
            let q = cs[0].clone();
            let p = neg(cs[1].clone());
            if let Some(sol) = solve_linear_1st(&p, &q, y, x, c) {
                return Some(sol);
            }
        }
    }
    // 3. Bernoulli: y' + P(x)·y = Q(x)·y^n  <=>  rhs = −P(x)·y + Q(x)·y^n
    if let Some(sol) = try_bernoulli(rhs, y, x, c) {
        return Some(sol);
    }
    // 4. Separable: y' = g(x)·h(y)
    if let Some((gx, hy)) = separate_vars(rhs, x, y) {
        if let Some(sol) = solve_separable(&gx, &hy, y, x, c) {
            return Some(sol);
        }
    }
    // 5. Homogénea: y' = F(y/x)
    if let Some(sol) = try_homogeneous(rhs, y, x, c) {
        return Some(sol);
    }
    // 6. y' = F(a·x + y): con u = a·x + y queda u' = a + F(u), separable.
    if let Some(sol) = try_linear_argument(rhs, y, x, c) {
        return Some(sol);
    }
    // 7. Riccati y' = q0 + q1·y + q2·y² con una solución particular k/x, k o k·x.
    if let Some(sol) = try_riccati(rhs, y, x, c) {
        return Some(sol);
    }
    None
}

/// y' = F(a·x + y) (como (x + y)² o cos(x + y)): si ∂F/∂x entre ∂F/∂y es una constante a, con
/// u = a·x + y la ecuación es u' = a + F(u), de variables separadas.
fn try_linear_argument(rhs: &Expr, y: &Expr, x: &Expr, c: &Expr) -> Option<Expr> {
    let (fx, fy) = (diff(rhs, x), diff(rhs, y));
    if simplify(&fx).is_zero() || simplify(&fy).is_zero() {
        return None;
    }
    let a = trigsimp(&ratsimp(&div(fx, fy)));
    if !a.free_of(x) || !a.free_of(y) {
        return None;
    }
    let u = Expr::sym("§u");
    let ax = mul(vec![a.clone(), x.clone()]);
    let mut fu = simplify(&subst(rhs, y, &sub(u.clone(), ax.clone())));
    if !fu.free_of(x) {
        fu = ratsimp(&fu);
    }
    if !fu.free_of(x) {
        return None;
    }
    let sol = solve_separable(&Expr::int(1), &add(vec![a, fu]), &u, x, c)?;
    let back = add(vec![ax.clone(), y.clone()]);
    match &sol {
        Expr::Rel(Rel::Eq, lhs, g) if **lhs == u && g.free_of(&u) => Some(Expr::eq(y.clone(), ratsimp_if_smaller(&sub((**g).clone(), ax)))),
        _ => Some(subst(&sol, &u, &back)),
    }
}

/// Riccati: y' = q0(x) + q1(x)·y + q2(x)·y². Si yp = k/x, k o k·x es solución para algún k,
/// con y = yp + 1/v queda la lineal v' + (q1 + 2·q2·yp)·v = −q2.
fn try_riccati(rhs: &Expr, y: &Expr, x: &Expr, c: &Expr) -> Option<Expr> {
    let cs = coeffs(&expand(rhs), y)?;
    if cs.len() != 3 || cs[0].is_zero() || cs.iter().any(|q| !q.free_of(y)) {
        return None;
    }
    let (q0, q1, q2) = (cs[0].clone(), cs[1].clone(), cs[2].clone());
    let k = Expr::sym("§k");
    for shape in [div(k.clone(), x.clone()), k.clone(), mul(vec![k.clone(), x.clone()])] {
        let value = add(vec![q0.clone(), mul(vec![q1.clone(), shape.clone()]), mul(vec![q2.clone(), pow(shape.clone(), Expr::int(2))])]);
        let (n, _) = num_den(&together(&ratsimp(&sub(diff(&shape, x), value))));
        let Some(xc) = coeffs(&expand(&n), x) else { continue };
        let Some(first) = xc.iter().find(|q| !q.free_of(&k)) else { continue };
        let Ok(sols) = solve::solve_one(first, "§k") else { continue };
        for kv in sols.values {
            if !kv.free_of_sym("i") || !xc.iter().all(|q| simplify(&subst(q, &k, &kv)).is_zero()) {
                continue;
            }
            let yp = simplify(&subst(&shape, &k, &kv));
            let v = Expr::sym("§v");
            let pv = ratsimp(&add(vec![q1.clone(), mul(vec![Expr::int(2), q2.clone(), yp.clone()])]));
            if let Some(Expr::Rel(Rel::Eq, _, g)) = solve_linear_1st(&pv, &neg(q2.clone()), &v, x, c) {
                return Some(Expr::eq(y.clone(), ratsimp_if_smaller(&add(vec![yp, recip((*g).clone())]))));
            }
        }
    }
    None
}

/// Quita `abs` de `log(abs(u))` en el factor integrante: ±μ sirve igual porque %c absorbe el signo.
fn strip_log_abs(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) if n == "log" && a.len() == 1 => match &a[0] {
            Expr::Fun(m, b) if m == "abs" && b.len() == 1 => ln(b[0].clone()),
            _ => e.clone(),
        },
        other => other.map(strip_log_abs),
    }
}

/// Resuelve y' + P(x)·y = Q(x) mediante factor integrante μ = exp(∫ P dx).
fn solve_linear_1st(p: &Expr, q: &Expr, y: &Expr, x: &Expr, c: &Expr) -> Option<Expr> {
    let int_p = strip_log_abs(&integrate(p, x)?);
    let mu = simplify(&exp(int_p.clone()));
    let inv_mu = simplify(&exp(neg(int_p)));
    let rhs_int = if q.is_zero() {
        c.clone()
    } else {
        let prod = simplify(&mul(vec![mu, q.clone()]));
        let int_mq = integrate(&prod, x)?;
        add(vec![int_mq, c.clone()])
    };
    let sol = simplify(&mul(vec![inv_mu, rhs_int]));
    Some(Expr::eq(y.clone(), ratsimp_if_smaller(&sol)))
}

/// Intenta escribir `e = g(x) · h(y)`.
fn separate_vars(e: &Expr, x: &Expr, y: &Expr) -> Option<(Expr, Expr)> {
    let split = |expr: &Expr| -> Option<(Expr, Expr)> {
        let factors: Vec<Expr> = match expr {
            Expr::Mul(v) => v.clone(),
            other => vec![other.clone()],
        };
        let mut gx = Vec::new();
        let mut hy = Vec::new();
        for fac in factors {
            if fac.free_of(y) {
                gx.push(fac);
            } else if fac.free_of(x) {
                hy.push(fac);
            } else if let Expr::Pow(b, ex) = &fac {
                // e^(x + y) = e^x · e^y (el simplificador junta las dos exponenciales).
                let Expr::Add(ts) = &**ex else { return None };
                if !b.free_of(x) || !b.free_of(y) {
                    return None;
                }
                let (tx, ty): (Vec<Expr>, Vec<Expr>) = ts.iter().cloned().partition(|t| t.free_of(y));
                if !ty.iter().all(|t| t.free_of(x)) {
                    return None;
                }
                gx.push(pow((**b).clone(), add(tx)));
                hy.push(pow((**b).clone(), add(ty)));
            } else {
                return None;
            }
        }
        Some((mul(gx), mul(hy)))
    };
    if let Some(p) = split(e) {
        return Some(p);
    }
    let t = together(e);
    let (n, d) = num_den(&t);
    let (fn_, fd) = (factor(&n), factor(&d));
    let combined = simplify(&div(fn_, fd));
    split(&combined)
}

fn solve_separable(gx: &Expr, hy: &Expr, y: &Expr, x: &Expr, c: &Expr) -> Option<Expr> {
    let inv_h = simplify(&recip(hy.clone()));
    let left = integrate(&inv_h, y)?;
    let right = add(vec![integrate(gx, x)?, c.clone()]);
    let eq = Expr::eq(left, right);
    Some(try_explicit(&eq, y))
}

/// Bernoulli: rhs = a(x)·y + b(x)·y^n (n ≠ 0, 1).
fn try_bernoulli(rhs: &Expr, y: &Expr, x: &Expr, c: &Expr) -> Option<Expr> {
    let terms: Vec<Expr> = match expand(rhs) {
        Expr::Add(v) => v,
        other => vec![other],
    };
    let mut a_terms = Vec::new();
    let mut b_terms: Vec<(Expr, Expr)> = Vec::new(); // (coef, exp)
    for t in terms {
        let factors: Vec<Expr> = match &t {
            Expr::Mul(v) => v.clone(),
            other => vec![other.clone()],
        };
        let mut coef = Vec::new();
        let mut exp_y: Option<Expr> = None;
        for fac in factors {
            if &fac == y {
                if exp_y.is_some() {
                    return None;
                }
                exp_y = Some(Expr::int(1));
            } else if let Expr::Pow(b, n) = &fac {
                if **b == *y && n.free_of(x) && n.free_of(y) {
                    if exp_y.is_some() {
                        return None;
                    }
                    exp_y = Some((**n).clone());
                } else if fac.free_of(y) {
                    coef.push(fac);
                } else {
                    return None;
                }
            } else if fac.free_of(y) {
                coef.push(fac);
            } else {
                return None;
            }
        }
        match exp_y {
            Some(e) if e.is_one() => a_terms.push(mul(coef)),
            Some(e) if !e.is_zero() => b_terms.push((mul(coef), e)),
            _ => return None,
        }
    }
    if b_terms.is_empty() {
        return None;
    }
    let n = b_terms[0].1.clone();
    if b_terms.iter().any(|(_, e)| *e != n) {
        return None;
    }
    let p = neg(add(a_terms));
    let q = add(b_terms.into_iter().map(|(co, _)| co).collect());
    // v = y^(1 − n)  =>  v' + (1 − n)·P·v = (1 − n)·Q
    let one_m_n = sub(Expr::int(1), n);
    let v = Expr::sym("§v");
    let sol_v = solve_linear_1st(&mul(vec![one_m_n.clone(), p]), &mul(vec![one_m_n.clone(), q]), &v, x, c)?;
    let Expr::Rel(Rel::Eq, _, rhs_v) = sol_v else { return None };
    let eq = Expr::eq(pow(y.clone(), one_m_n), *rhs_v);
    Some(try_explicit(&eq, y))
}

/// Homogénea: y' = F(y/x). Con y = u·x, u' = (F(u) − u) / x.
fn try_homogeneous(rhs: &Expr, y: &Expr, x: &Expr, c: &Expr) -> Option<Expr> {
    let u = Expr::sym("§u");
    let g = ratsimp(&subst(rhs, y, &mul(vec![u.clone(), x.clone()])));
    if !g.free_of(x) {
        return None;
    }
    let denom = ratsimp(&sub(g, u.clone()));
    if denom.is_zero() {
        return Some(Expr::eq(y.clone(), mul(vec![c.clone(), x.clone()])));
    }
    let int_u = integrate(&recip(denom), &u)?;
    let lhs = subst(&int_u, &u, &div(y.clone(), x.clone()));
    let eq = Expr::eq(lhs, add(vec![ln(func("abs", vec![x.clone()])), c.clone()]));
    Some(try_explicit(&eq, y))
}

/// Exacta (o reducible a exacta mediante factor integrante μ(x) o μ(y)): M(x, y) + N(x, y)·y' = 0.
fn try_exact(m: &Expr, n: &Expr, y: &Expr, x: &Expr, c: &Expr) -> Option<Expr> {
    let dm_dy = diff(m, y);
    let dn_dx = diff(n, x);
    let diff_mn = ratsimp(&sub(dm_dy, dn_dx));
    let (m_eff, n_eff) = if diff_mn.is_zero() {
        (m.clone(), n.clone())
    } else {
        // Factor integrante μ(x): (My − Nx)/N depende solo de x
        let rx = ratsimp(&div(diff_mn.clone(), n.clone()));
        if rx.free_of(y) {
            let int_rx = strip_log_abs(&integrate(&rx, x)?);
            let mu = simplify(&exp(int_rx));
            (simplify(&mul(vec![mu.clone(), m.clone()])), simplify(&mul(vec![mu, n.clone()])))
        } else {
            // Factor integrante μ(y): (Nx − My)/M depende solo de y
            let ry = ratsimp(&div(neg(diff_mn), m.clone()));
            if ry.free_of(x) {
                let int_ry = strip_log_abs(&integrate(&ry, y)?);
                let mu = simplify(&exp(int_ry));
                (simplify(&mul(vec![mu.clone(), m.clone()])), simplify(&mul(vec![mu, n.clone()])))
            } else {
                return None;
            }
        }
    };
    let psi0 = integrate(&m_eff, x)?;
    let hy_prime = ratsimp(&sub(n_eff, diff(&psi0, y)));
    if !hy_prime.free_of(x) {
        return None;
    }
    let hy = integrate(&hy_prime, y)?;
    let psi = ratsimp_if_smaller(&add(vec![psi0, hy]));
    let eq = Expr::eq(psi, c.clone());
    Some(try_explicit(&eq, y))
}

/// EDO autónoma no lineal de segundo orden F(y, y', y'') = 0 (falta x):
/// p(y) = y', y'' = p·dp/dy → EDO de primer orden en p(y), luego ∫ dy/p(y) = x + %k2.
fn try_autonomous_2nd(f: &Expr, y: &Expr, x: &Expr, dy: &Expr, d2y: &Expr, k1: &Expr, k2: &Expr) -> Option<Expr> {
    let p = Expr::sym("§p");
    let dp = Expr::sym(DY);
    // Sustituye y' → p, y'' → p·dp/dy
    let f_p = simplify(&subst(&subst(f, dy, &p), d2y, &mul(vec![p.clone(), dp.clone()])));
    let sol_p = solve_first_order(&f_p, &p, y, &dp, "%k1").ok()?;
    let Expr::Rel(Rel::Eq, lhs, rhs) = sol_p else { return None };
    if *lhs != p {
        return None;
    }
    let _ = k1;
    let inv_p = simplify(&recip(*rhs));
    let int_y = strip_log_abs(&integrate(&inv_p, y)?);
    let eq = Expr::eq(int_y, add(vec![x.clone(), k2.clone()]));
    Some(try_explicit(&eq, y))
}

/// Resuelve un sistema lineal de EDOs de primer orden: y'(t) = A·y(t), opcionalmente con y(0) = y0.
pub fn solve_ode_system(a: &crate::matrix::M, t: &str, y0: Option<&[Expr]>) -> Result<Vec<Expr>, String> {
    let n = a.len();
    if n == 0 || a.iter().any(|r| r.len() != n) {
        return Err("sistema_edo necesita una matriz cuadrada A.".into());
    }
    let te = Expr::sym(t);
    let at = crate::matrix::scale(a, &te);
    let exp_at = crate::matrix::expm(&at)?;
    let c: Vec<Expr> = match y0 {
        Some(v) => {
            if v.len() != n {
                return Err(format!("El vector inicial tiene que tener {n} componentes."));
            }
            v.to_vec()
        }
        None => (1..=n).map(|i| Expr::sym(&format!("%k{i}"))).collect(),
    };
    let col: crate::matrix::M = c.into_iter().map(|v| vec![v]).collect();
    let res = crate::matrix::matmul(&exp_at, &col)?;
    Ok(res.into_iter().map(|mut r| ratsimp_if_smaller(&r.remove(0))).collect())
}

/// EDO lineal homogénea de orden superior (orden 3 o 4) con coeficientes constantes:
/// a_n y^(n) + … + a_1 y' + a_0 y = 0.
fn solve_higher_order(f: &Expr, y: &Expr, x: &Expr, ds: &[Expr]) -> Result<Expr, String> {
    let order = if !f.free_of(&ds[3]) { 4 } else { 3 };
    let mut rem = f.clone();
    let mut cs = vec![Expr::int(0); order + 1];
    for k in (1..=order).rev() {
        let dk = &ds[k - 1];
        if rem.free_of(dk) {
            continue;
        }
        let lin = coeffs(&rem, dk).ok_or("La ecuación de orden superior tiene que ser lineal en las derivadas.")?;
        if lin.len() != 2 {
            return Err("La ecuación de orden superior tiene que ser lineal en las derivadas.".into());
        }
        cs[k] = lin[1].clone();
        rem = lin[0].clone();
    }
    let lin_y = coeffs(&rem, y).ok_or("La ecuación de orden superior tiene que ser lineal en y.")?;
    if lin_y.len() > 2 {
        return Err("La ecuación de orden superior tiene que ser lineal en y.".into());
    }
    let inhom = lin_y.first().cloned().unwrap_or(Expr::int(0));
    cs[0] = lin_y.get(1).cloned().unwrap_or(Expr::int(0));
    if cs.iter().any(|c| !c.free_of(x) || !c.free_of(y)) || ds.iter().any(|d| !inhom.free_of(d)) {
        return Err("Para orden 3 y 4 solo resuelvo EDOs lineales de coeficientes constantes.".into());
    }
    let r = Expr::sym("§r");
    let char_poly = add(
        cs.iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(k, c)| mul(vec![c.clone(), pow(r.clone(), Expr::int(k as i64))]))
            .collect(),
    );
    let sols = solve::solve_one(&char_poly, "§r").map_err(|_| "No he podido hallar las raíces características.")?;
    // Calcula multiplicidad de cada raíz derivando el polinomio característico.
    let mut basis: Vec<Expr> = Vec::new();
    let mut real_roots: Vec<Expr> = Vec::new();
    let mut seen_conj: Vec<(f64, f64)> = Vec::new();
    for root in sols.values {
        // Cuenta multiplicidad
        let mut mult = 1usize;
        let mut dp = diff(&char_poly, &r);
        while mult < order {
            let val = simplify(&subst(&dp, &r, &root));
            if val.is_zero() || numeric::approx(&val).is_some_and(|v| v.abs() < 1e-8) {
                mult += 1;
                dp = diff(&dp, &r);
            } else {
                break;
            }
        }
        if root.free_of_sym("i") {
            let erx = if root.is_zero() { Expr::int(1) } else { exp(mul(vec![root.clone(), x.clone()])) };
            for m in 0..mult {
                let xm = if m == 0 { Expr::int(1) } else { pow(x.clone(), Expr::int(m as i64)) };
                basis.push(mul(vec![xm, erx.clone()]));
                real_roots.push(root.clone());
            }
        } else {
            let re = simplify(&div(add(vec![root.clone(), root.replace(&Expr::sym("i"), &neg(Expr::sym("i")))]), Expr::int(2)));
            let im = simplify(&div(sub(root.clone(), root.replace(&Expr::sym("i"), &neg(Expr::sym("i")))), mul(vec![Expr::int(2), Expr::sym("i")])));
            if let (Some(rv), Some(iv)) = (numeric::approx(&re), numeric::approx(&im)) {
                if iv < 0.0 || seen_conj.iter().any(|(a, b)| (a - rv).abs() < 1e-7 && (b - iv.abs()).abs() < 1e-7) {
                    continue;
                }
                seen_conj.push((rv, iv.abs()));
            }
            let e_ax = if re.is_zero() { Expr::int(1) } else { exp(mul(vec![re, x.clone()])) };
            let bx = mul(vec![im, x.clone()]);
            for m in 0..mult {
                let xm = if m == 0 { Expr::int(1) } else { pow(x.clone(), Expr::int(m as i64)) };
                basis.push(mul(vec![xm.clone(), e_ax.clone(), cos(bx.clone())]));
                basis.push(mul(vec![xm, e_ax.clone(), sin(bx.clone())]));
            }
        }
    }
    if basis.len() != order {
        return Err("No he podido construir la base completa de soluciones.".into());
    }
    let mut terms: Vec<Expr> = basis
        .into_iter()
        .enumerate()
        .map(|(i, b)| mul(vec![Expr::sym(&format!("%k{}", i + 1)), b]))
        .collect();
    if !inhom.is_zero() {
        // (D − r1)···(D − rn) y = g: se resuelve una lineal de primer orden por cada raíz,
        // u ← e^(r x)·∫ e^(−r x)·u dx. Solo con todas las raíces reales.
        if real_roots.len() != order {
            return Err("Para orden 3 y 4 con término independiente necesito que todas las raíces características sean reales.".into());
        }
        let mut u = ratsimp(&neg(div(inhom, cs[order].clone())));
        for root in &real_roots {
            let rx = mul(vec![root.clone(), x.clone()]);
            let inner = integrate(&simplify(&mul(vec![exp(neg(rx.clone())), u])), x).ok_or("No he encontrado la solución particular para el término independiente.")?;
            u = simplify(&mul(vec![exp(rx), inner]));
        }
        terms.push(ratsimp_if_smaller(&expand(&u)));
    }
    Ok(Expr::eq(y.clone(), add(terms)))
}

/// Intenta despejar `y` de una ecuación implícita; si sale una solución limpia, la devuelve.
fn try_explicit(eq: &Expr, y: &Expr) -> Expr {
    let Expr::Sym(yn) = y else { return eq.clone() };
    if let Ok(sols) = solve::solve_one(eq, yn) {
        if sols.values.len() == 1 && !sols.approximate {
            return Expr::eq(y.clone(), ratsimp_if_smaller(&sols.values[0]));
        }
    }
    eq.clone()
}

// ---------------------------------------------------------------------------
// Segundo orden: a(x)·y'' + b(x)·y' + c(x)·y = g(x)
// ---------------------------------------------------------------------------

fn solve_second_order(f: &Expr, y: &Expr, x: &Expr, dy: &Expr, d2y: &Expr) -> Result<Expr, String> {
    let k1 = Expr::sym("%k1");
    let k2 = Expr::sym("%k2");

    // Caso 1: falta y (F(x, y', y'') = 0) → reducción de orden v = y'
    if f.free_of(y) {
        let v = Expr::sym("§v");
        let f_v = subst(&subst(f, dy, &v), d2y, dy);
        if let Ok(Expr::Rel(Rel::Eq, lhs, rhs)) = solve_first_order(&f_v, &v, x, dy, "%k1") {
            if *lhs == v {
                if let Some(y_sol) = integrate(&rhs, x) {
                    return Ok(Expr::eq(y.clone(), ratsimp_if_smaller(&add(vec![y_sol, k2]))));
                }
            }
        }
    }

    // Extrae forma lineal: a·y'' + b·y' + c·y − g = 0
    let Some((a, b, c, g)) = extract_linear_2nd(f, y, dy, d2y) else {
        // Autónoma de segundo orden: F(y, y', y'') = 0 (falta x) → p(y) = y', y'' = p·dp/dy
        if f.free_of(x) {
            if let Some(sol) = try_autonomous_2nd(f, y, x, dy, d2y, &k1, &k2) {
                return Ok(sol);
            }
        }
        return Err("No he podido resolver esta ecuación diferencial de segundo orden.".into());
    };

    // Caso 2: y'' = g(x)/a(x) (b = 0, c = 0)
    if b.is_zero() && c.is_zero() {
        let rhs = ratsimp(&div(g, a));
        let i1 = integrate(&rhs, x).ok_or("No he encontrado la primera integral.")?;
        let i2 = integrate(&i1, x).ok_or("No he encontrado la segunda integral.")?;
        return Ok(Expr::eq(y.clone(), ratsimp_if_smaller(&add(vec![i2, mul(vec![k1, x.clone()]), k2]))));
    }

    // Normaliza por a(x): y'' + p(x)·y' + q(x)·y = r(x)
    let p = ratsimp(&div(b.clone(), a.clone()));
    let q = ratsimp(&div(c.clone(), a.clone()));
    let r = ratsimp(&div(g.clone(), a.clone()));

    // Caso 3: coeficientes constantes (p y q libres de x)
    if p.free_of(x) && q.free_of(x) {
        let (y1, y2) = fundamental_const_coeff(&p, &q, x)?;
        return finish_linear_2nd(&y1, &y2, &r, y, x, &k1, &k2);
    }

    // Caso 4: Cauchy-Euler (x·p y x²·q son constantes)
    let xp = ratsimp(&mul(vec![x.clone(), p.clone()]));
    let x2q = ratsimp(&mul(vec![pow(x.clone(), Expr::int(2)), q.clone()]));
    if xp.free_of(x) && x2q.free_of(x) {
        // x² y'' + xp·x y' + x2q·y = x² r(x) → ecuación indicial r² + (xp − 1)·r + x2q = 0
        let (y1, y2) = fundamental_euler(&xp, &x2q, x)?;
        return finish_linear_2nd(&y1, &y2, &r, y, x, &k1, &k2);
    }

    // Caso 5: coeficientes variables. Se prueban soluciones sencillas (potencias, exponenciales,
    // sen x/√x…); con una sola, la otra sale por reducción de orden.
    if let Some((y1, y2)) = fundamental_by_guess(&p, &q, x).or_else(|| crate::edo2::fundamental(&p, &q, x)) {
        return finish_linear_2nd(&y1, &y2, &r, y, x, &k1, &k2);
    }

    Err("No he podido resolver esta ecuación diferencial de segundo orden (prueba con rk para una solución numérica).".into())
}

/// Dos soluciones independientes de y'' + p·y' + q·y = 0 probando candidatas. Con una sola,
/// y2 = y1·∫ e^(−∫p dx)/y1² dx (reducción de orden).
fn fundamental_by_guess(p: &Expr, q: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let Expr::Sym(xn) = x else { return None };
    let xp = |k: i64| pow(x.clone(), Expr::int(k));
    let ex = |k: i64| exp(mul(vec![Expr::int(k), x.clone()]));
    let root = sqrt(x.clone());
    let candidates = vec![
        x.clone(), xp(2), xp(3), xp(-1), xp(-2),
        ex(1), ex(-1), ex(2), ex(-2),
        add(vec![x.clone(), Expr::int(1)]), sub(x.clone(), Expr::int(1)),
        mul(vec![x.clone(), ex(1)]), mul(vec![x.clone(), ex(-1)]),
        div(sin(x.clone()), root.clone()), div(cos(x.clone()), root),
        div(sin(x.clone()), x.clone()), div(cos(x.clone()), x.clone()),
    ];
    let points = [0.37, 1.3, 2.9];
    let solves = |c: &Expr| {
        let d1 = diff(c, x);
        let res = add(vec![diff(&d1, x), mul(vec![p.clone(), d1]), mul(vec![q.clone(), c.clone()])]);
        points.iter().all(|t| numeric::eval_at(&res, xn, *t).is_some_and(|v| v.abs() < 1e-9))
    };
    let found: Vec<Expr> = candidates.into_iter().filter(|c| solves(c)).collect();
    let y1 = found.first()?.clone();
    for y2 in found.iter().skip(1) {
        let w = sub(mul(vec![y1.clone(), diff(y2, x)]), mul(vec![diff(&y1, x), y2.clone()]));
        if numeric::eval_at(&w, xn, 1.3).is_some_and(|v| v.abs() > 1e-9) {
            return Some((y1, y2.clone()));
        }
    }
    let int_p = strip_log_abs(&integrate(p, x)?);
    let integrand = ratsimp(&div(simplify(&exp(neg(int_p))), pow(y1.clone(), Expr::int(2))));
    let y2 = ratsimp_if_smaller(&expand(&simplify(&mul(vec![y1.clone(), strip_log_abs(&integrate(&integrand, x)?)]))));
    Some((y1, y2))
}

/// Extrae (a, b, c, g) de `a·y'' + b·y' + c·y − g = 0`.
fn extract_linear_2nd(f: &Expr, y: &Expr, dy: &Expr, d2y: &Expr) -> Option<(Expr, Expr, Expr, Expr)> {
    let c2 = coeffs(f, d2y)?;
    if c2.len() != 2 || c2[1].is_zero() || !c2[1].free_of(y) || !c2[1].free_of(dy) {
        return None;
    }
    let a = c2[1].clone();
    let rest1 = c2[0].clone();
    let c1 = coeffs(&rest1, dy)?;
    if c1.len() > 2 {
        return None;
    }
    let b = c1.get(1).cloned().unwrap_or(Expr::int(0));
    if !b.free_of(y) {
        return None;
    }
    let rest0 = c1[0].clone();
    let c0 = coeffs(&rest0, y)?;
    if c0.len() > 2 {
        return None;
    }
    let c = c0.get(1).cloned().unwrap_or(Expr::int(0));
    let g = neg(c0[0].clone());
    Some((a, b, c, g))
}

/// ¿Es `e` manifiestamente negativo para valores reales de sus parámetros? (p. ej. −4·w², −a²−b²).
fn is_manifestly_negative(e: &Expr) -> bool {
    if numeric::approx(e).is_some_and(|v| v < 0.0) {
        return true;
    }
    let is_even_pow = |f: &Expr| match f {
        Expr::Pow(b, n) => b.free_of_sym("i") && n.as_i64().is_some_and(|k| k > 0 && k % 2 == 0),
        _ => false,
    };
    match e {
        Expr::Mul(fs) => {
            matches!(fs.first(), Some(Expr::Num(n)) if n.is_negative()) && fs[1..].iter().all(is_even_pow)
        }
        Expr::Add(ts) => !ts.is_empty() && ts.iter().all(is_manifestly_negative),
        _ => false,
    }
}

/// Dos soluciones fundamentales de y'' + p·y' + q·y = 0 (p, q constantes).
fn fundamental_const_coeff(p: &Expr, q: &Expr, x: &Expr) -> Result<(Expr, Expr), String> {
    let disc = simplify(&sub(pow(p.clone(), Expr::int(2)), mul(vec![Expr::int(4), q.clone()])));
    let dv = numeric::approx(&disc);
    if disc.is_zero() || dv.is_some_and(|v| v.abs() < 1e-14) {
        let r = simplify(&neg(div(p.clone(), Expr::int(2))));
        let erx = simplify(&exp(mul(vec![r, x.clone()])));
        return Ok((erx.clone(), mul(vec![x.clone(), erx])));
    }
    if dv.is_some_and(|v| v < 0.0) || is_manifestly_negative(&disc) {
        let alpha = simplify(&neg(div(p.clone(), Expr::int(2))));
        // √(4w²) → 2w (suponiendo parámetro real positivo, la constante absorbe el signo de sen).
        let beta = simplify(&div(strip_abs(&simplify(&sqrt(neg(disc)))), Expr::int(2)));
        let eat = if alpha.is_zero() { Expr::int(1) } else { exp(mul(vec![alpha, x.clone()])) };
        let bx = mul(vec![beta, x.clone()]);
        return Ok((simplify(&mul(vec![eat.clone(), cos(bx.clone())])), simplify(&mul(vec![eat, sin(bx)]))));
    }
    // Δ > 0 (o simbólico): dos raíces reales
    let s = sqrt(disc);
    let r1 = simplify(&div(add(vec![neg(p.clone()), s.clone()]), Expr::int(2)));
    let r2 = simplify(&div(sub(neg(p.clone()), s), Expr::int(2)));
    Ok((simplify(&exp(mul(vec![r1, x.clone()]))), simplify(&exp(mul(vec![r2, x.clone()])))))
}

fn strip_abs(e: &Expr) -> Expr {
    match e {
        Expr::Fun(n, a) if n == "abs" && a.len() == 1 => a[0].clone(),
        other => other.map(strip_abs),
    }
}

/// Dos soluciones fundamentales de x² y'' + b·x y' + c·y = 0.
fn fundamental_euler(b: &Expr, c: &Expr, x: &Expr) -> Result<(Expr, Expr), String> {
    let p = simplify(&sub(b.clone(), Expr::int(1)));
    let disc = simplify(&sub(pow(p.clone(), Expr::int(2)), mul(vec![Expr::int(4), c.clone()])));
    let dv = numeric::approx(&disc);
    if disc.is_zero() || dv.is_some_and(|v| v.abs() < 1e-14) {
        let r = simplify(&neg(div(p, Expr::int(2))));
        let xr = pow(x.clone(), r);
        return Ok((xr.clone(), mul(vec![xr, ln(x.clone())])));
    }
    if dv.is_some_and(|v| v < 0.0) || is_manifestly_negative(&disc) {
        let alpha = simplify(&neg(div(p, Expr::int(2))));
        let beta = simplify(&div(strip_abs(&simplify(&sqrt(neg(disc)))), Expr::int(2)));
        let xa = if alpha.is_zero() { Expr::int(1) } else { pow(x.clone(), alpha) };
        let blx = mul(vec![beta, ln(x.clone())]);
        return Ok((simplify(&mul(vec![xa.clone(), cos(blx.clone())])), simplify(&mul(vec![xa, sin(blx)]))));
    }
    let s = sqrt(disc);
    let r1 = simplify(&div(add(vec![neg(p.clone()), s.clone()]), Expr::int(2)));
    let r2 = simplify(&div(sub(neg(p), s), Expr::int(2)));
    Ok((pow(x.clone(), r1), pow(x.clone(), r2)))
}

/// Combina la homogénea %k1·y1 + %k2·y2 con una particular por variación de parámetros.
fn finish_linear_2nd(y1: &Expr, y2: &Expr, r: &Expr, y: &Expr, x: &Expr, k1: &Expr, k2: &Expr) -> Result<Expr, String> {
    let yh = add(vec![mul(vec![k1.clone(), y1.clone()]), mul(vec![k2.clone(), y2.clone()])]);
    if r.is_zero() {
        return Ok(Expr::eq(y.clone(), yh));
    }
    // Wronskiano W = y1·y2' − y1'·y2
    let w = trigsimp(&ratsimp(&sub(mul(vec![y1.clone(), diff(y2, x)]), mul(vec![diff(y1, x), y2.clone()]))));
    if w.is_zero() {
        return Err("No he podido calcular la solución particular (Wronskiano nulo).".into());
    }
    let f1 = ratsimp(&neg(div(mul(vec![y2.clone(), r.clone()]), w.clone())));
    let f2 = ratsimp(&div(mul(vec![y1.clone(), r.clone()]), w));
    let u1 = integrate(&f1, x).ok_or("No he encontrado la solución particular para el término independiente.")?;
    let u2 = integrate(&f2, x).ok_or("No he encontrado la solución particular para el término independiente.")?;
    let yp = trigsimp(&ratsimp_if_smaller(&add(vec![mul(vec![u1, y1.clone()]), mul(vec![u2, y2.clone()])])));
    Ok(Expr::eq(y.clone(), add(vec![yh, yp])))
}

// ---------------------------------------------------------------------------
// Condiciones iniciales: ic1 y ic2
// ---------------------------------------------------------------------------

/// `ic1(sol, x = x0, y = y0)`: fija `%c` con una condición inicial.
pub fn apply_ic1(sol: &Expr, x_eq: &Expr, y_eq: &Expr) -> Result<Expr, String> {
    let (x, x0) = parse_eq_var(x_eq, "La condición sobre x")?;
    let (y, y0) = parse_eq_var(y_eq, "La condición sobre y")?;
    let eq_c = subst(&subst(sol, &Expr::sym(&x), &x0), &Expr::sym(&y), &y0);
    let sols = solve::solve_one(&eq_c, "%c")?;
    let c_val = sols.values.first().ok_or("No he podido despejar %c de la condición inicial.")?;
    Ok(ratsimp_if_smaller(&subst(sol, &Expr::sym("%c"), c_val)))
}

/// `ic2(sol, x = x0, y = y0, 'diff(y, x) = yp0)`: fija `%k1` y `%k2`.
pub fn apply_ic2(sol: &Expr, x_eq: &Expr, y_eq: &Expr, dy_eq: &Expr) -> Result<Expr, String> {
    let (x, x0) = parse_eq_var(x_eq, "La condición sobre x")?;
    let (y, y0) = parse_eq_var(y_eq, "La condición sobre y")?;
    let yp0 = match dy_eq {
        Expr::Rel(Rel::Eq, _, r) => (**r).clone(),
        _ => return Err("La tercera condición tiene que ser 'diff(y, x) = valor.".into()),
    };
    let xe = Expr::sym(&x);
    let ye = Expr::sym(&y);
    let eq1 = subst(&subst(sol, &xe, &x0), &ye, &y0);
    let dsol = match sol {
        Expr::Rel(Rel::Eq, lhs, rhs) if **lhs == ye => Expr::eq(yp0, diff(rhs, &xe)),
        Expr::Rel(Rel::Eq, lhs, rhs) => {
            // Diferenciación implícita
            let f = sub((**lhs).clone(), (**rhs).clone());
            let df = add(vec![diff(&f, &xe), mul(vec![diff(&f, &ye), yp0])]);
            Expr::eq(df, Expr::int(0))
        }
        _ => return Err("El primer argumento de ic2 tiene que ser la solución de ode2.".into()),
    };
    let eq2 = subst(&subst(&dsol, &xe, &x0), &ye, &y0);
    let sys = solve::solve_system(&[eq1, eq2], &["%k1".into(), "%k2".into()])?;
    let Some(first) = sys.first() else {
        return Err("No he podido despejar %k1 y %k2 de las condiciones iniciales.".into());
    };
    let mut out = sol.clone();
    for (name, val) in first {
        out = subst(&out, &Expr::sym(name), val);
    }
    Ok(ratsimp_if_smaller(&out))
}

fn parse_eq_var(e: &Expr, what: &str) -> Result<(String, Expr), String> {
    match e {
        Expr::Rel(Rel::Eq, l, r) => match &**l {
            Expr::Sym(s) => Ok((s.clone(), (**r).clone())),
            _ => Err(format!("{what} tiene que ser de la forma variable = valor.")),
        },
        _ => Err(format!("{what} tiene que ser de la forma variable = valor.")),
    }
}

// ---------------------------------------------------------------------------
// Runge-Kutta de orden 4 (`rk`)
// ---------------------------------------------------------------------------

/// Integración numérica por Runge-Kutta clásico de orden 4 (RK4).
/// Devuelve `[[t0, y1_0, ...], [t1, y1_1, ...], ...]`.
pub fn runge_kutta(rhs: &[Expr], vars: &[String], y0: &[f64], t_var: &str, t0: f64, t1: f64, dt: f64) -> Result<Vec<Vec<f64>>, String> {
    if rhs.len() != vars.len() || vars.len() != y0.len() || vars.is_empty() {
        return Err("rk: el número de ecuaciones, variables y valores iniciales tiene que coincidir.".into());
    }
    if !dt.is_finite() || dt == 0.0 {
        return Err("rk: el paso tiene que ser un número distinto de 0.".into());
    }
    if (t1 - t0) * dt < 0.0 {
        return Err("rk: el signo del paso no va desde el inicio hacia el final del intervalo.".into());
    }
    let steps = (((t1 - t0) / dt).abs() + 1e-9).floor() as usize;
    if steps > 100_000 {
        return Err("rk: demasiados pasos (máximo 100 000); usa un paso más grande.".into());
    }
    let n = vars.len();
    let mut var_names: Vec<&str> = Vec::with_capacity(n + 1);
    var_names.push(t_var);
    for v in vars {
        var_names.push(v.as_str());
    }
    let compiled: Vec<Option<numeric::FastExpr>> = rhs.iter().map(|f| numeric::FastExpr::compile(f, &var_names)).collect();
    let mut vals = vec![0.0; n + 1];
    let mut eval_f = |t: f64, y: &[f64]| -> Result<Vec<f64>, String> {
        vals[0] = t;
        vals[1..].copy_from_slice(y);
        let mut out = Vec::with_capacity(n);
        for (idx, f) in rhs.iter().enumerate() {
            let v = match &compiled[idx] {
                Some(c) => Some(c.eval(&vals)),
                None => numeric::eval_with(f, &|s| {
                    if s == t_var {
                        return Some(t);
                    }
                    vars.iter().position(|vn| vn == s).map(|i| y[i])
                }),
            }
            .filter(|v| v.is_finite())
            .ok_or("rk: la función no se puede calcular en algún punto (¿división entre 0 o desbordamiento?).")?;
            out.push(v);
        }
        Ok(out)
    };

    let mut rows = Vec::with_capacity(steps + 1);
    let mut t = t0;
    let mut y = y0.to_vec();
    let mut row0 = Vec::with_capacity(n + 1);
    row0.push(t);
    row0.extend_from_slice(&y);
    rows.push(row0);

    let mut tmp = vec![0.0; n];
    for step in 0..steps {
        let k1 = eval_f(t, &y)?;
        for i in 0..n {
            tmp[i] = y[i] + 0.5 * dt * k1[i];
        }
        let k2 = eval_f(t + 0.5 * dt, &tmp)?;
        for i in 0..n {
            tmp[i] = y[i] + 0.5 * dt * k2[i];
        }
        let k3 = eval_f(t + 0.5 * dt, &tmp)?;
        for i in 0..n {
            tmp[i] = y[i] + dt * k3[i];
        }
        let k4 = eval_f(t + dt, &tmp)?;
        for i in 0..n {
            y[i] += (dt / 6.0) * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
            if !y[i].is_finite() {
                return Err("rk: la solución se va al infinito.".into());
            }
        }
        t = t0 + (step + 1) as f64 * dt;
        let mut row = Vec::with_capacity(n + 1);
        row.push(t);
        row.extend_from_slice(&y);
        rows.push(row);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::Session;

    fn run(s: &str) -> Expr {
        let mut ses = Session::new();
        let out = ses.eval_cell(s);
        assert!(out.error.is_none(), "error en «{s}»: {:?}", out.error);
        out.outputs.last().unwrap().value.clone()
    }

    #[test]
    fn edo_primer_orden() {
        // Separable: y' = y → y = %c·e^x (o log|y| = x + %c → y = e^(x + %c))
        let sol = run("ode2('diff(y, x) = y, y, x)");
        let Expr::Rel(Rel::Eq, lhs, rhs) = &sol else { panic!("esperaba ecuación: {sol:?}") };
        assert_eq!(**lhs, Expr::sym("y"));
        // Comprueba que cumple y' − y = 0
        let check = ratsimp(&sub(diff(rhs, &Expr::sym("x")), (**rhs).clone()));
        assert!(check.is_zero(), "no cumple y' = y: {sol:?}");

        // Lineal: y' + 2y = e^(-x) con y(0) = 2 → y = e^(-x) + e^(-2x)
        let sol = run("s: ode2('diff(y, x) + 2*y = e^(-x), y, x)$ ic1(s, x = 0, y = 2)");
        let Expr::Rel(Rel::Eq, _, rhs) = &sol else { panic!("esperaba ecuación: {sol:?}") };
        let v = numeric::eval_at(rhs, "x", 1.0).unwrap();
        let want = (-1.0_f64).exp() + (-2.0_f64).exp();
        assert!((v - want).abs() < 1e-10, "got {v}, want {want}");

        // Bernoulli: y' + y = y^2
        let sol = run("ode2('diff(y, x) + y = y^2, y, x)");
        let Expr::Rel(Rel::Eq, _, rhs) = &sol else { panic!("esperaba ecuación: {sol:?}") };
        let res = ratsimp(&sub(add(vec![diff(rhs, &Expr::sym("x")), (**rhs).clone()]), pow((**rhs).clone(), Expr::int(2))));
        assert!(res.is_zero(), "Bernoulli falló: {sol:?}");
    }

    #[test]
    fn edo_segundo_orden_y_ci() {
        // Oscilador armónico: y'' + y = 0, y(0) = 1, y'(0) = 0 → y = cos(x)
        let sol = run("s: ode2('diff(y, x, 2) + y = 0, y, x)$ ic2(s, x = 0, y = 1, 'diff(y, x) = 0)");
        let Expr::Rel(Rel::Eq, _, rhs) = &sol else { panic!("esperaba ecuación: {sol:?}") };
        for x in [0.0, 0.5, 1.3, 2.7] {
            let v = numeric::eval_at(rhs, "x", x).unwrap();
            assert!((v - x.cos()).abs() < 1e-10, "got {v}, want {}", x.cos());
        }

        // No homogénea resonante: y'' + y = sin(x)
        let sol = run("ode2('diff(y, x, 2) + y = sin(x), y, x)");
        let Expr::Rel(Rel::Eq, _, rhs) = &sol else { panic!("esperaba ecuación: {sol:?}") };
        let d2 = diff(&diff(rhs, &Expr::sym("x")), &Expr::sym("x"));
        let res = trigsimp(&ratsimp(&sub(add(vec![d2, (**rhs).clone()]), sin(Expr::sym("x")))));
        assert!(res.is_zero(), "y'' + y = sin(x) falló: {sol:?} -> res = {res:?}");

        // Raíz doble: y'' − 2y' + y = 0, y(0) = 1, y'(0) = 2 → (1 + x)e^x
        let sol = run("s: ode2('diff(y, x, 2) - 2*'diff(y, x) + y = 0, y, x)$ ic2(s, x = 0, y = 1, 'diff(y, x) = 2)");
        let Expr::Rel(Rel::Eq, _, rhs) = &sol else { panic!("esperaba ecuación: {sol:?}") };
        let v = numeric::eval_at(rhs, "x", 1.5).unwrap();
        let want = 2.5 * 1.5_f64.exp();
        assert!((v - want).abs() < 1e-10, "got {v}, want {want}");
    }

    #[test]
    fn runge_kutta_escalar_y_sistema() {
        // y' = y, y(0) = 1 en [0, 1] con paso 0.1 → y(1) ≈ e
        let out = run("last(rk(y, y, 1, [x, 0, 1, 0.1]))");
        let Expr::List(row) = out else { panic!("esperaba lista") };
        let y1 = numeric::approx(&row[1]).unwrap();
        assert!((y1 - std::f64::consts::E).abs() < 1e-5, "got {y1}");

        // Oscilador como sistema: x' = v, v' = −x, x(0) = 1, v(0) = 0 en [0, pi/2]
        let out = run("last(rk([v, -x], [x, v], [1, 0], [t, 0, pi/2, pi/200]))");
        let Expr::List(row) = out else { panic!("esperaba lista") };
        let x_end = numeric::approx(&row[1]).unwrap();
        let v_end = numeric::approx(&row[2]).unwrap();
        assert!(x_end.abs() < 1e-6 && (v_end + 1.0).abs() < 1e-6, "got ({x_end}, {v_end})");
    }
}
