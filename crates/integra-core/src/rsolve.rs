//! Resolución simbólica exacta de ecuaciones en recurrencia lineales con coeficientes constantes:
//!   c_k·a(n+k) + c_{k-1}·a(n+k-1) + … + c_0·a(n) = g(n)
//! Soporta raíces reales simples y múltiples, raíces complejas conjugadas, término
//! independiente polinómico o exponencial y condiciones iniciales arbitrarias.

use crate::calculus::{diff, ratsimp_if_smaller};
use crate::complex::{complex_simp, eval_complex_f64};
use crate::expr::{Expr, Rel};
use crate::numeric;
use crate::poly::{coeffs, expand, ratsimp};
use crate::simplify::{add, cos, div, func, mul, neg, pow, simplify, sin, sqrt, sub, subst};
use crate::solve;

/// Resuelve una recurrencia dada en forma de ecuación `a(n+2) = a(n+1) + a(n)`,
/// especificando el término general `a(n)` y opcionalmente condiciones iniciales `[a(0)=0, a(1)=1]`.
pub fn solve_recurrence_eq(eq: &Expr, term: &Expr, conds: &[Expr]) -> Result<Expr, String> {
    let (fname, n_var) = match term {
        Expr::Fun(f, a) if a.len() == 1 => match &a[0] {
            Expr::Sym(n) => (f.clone(), n.clone()),
            _ => return Err("El segundo argumento tiene que ser el término general, p. ej. a(n).".into()),
        },
        _ => return Err("El segundo argumento tiene que ser el término general, p. ej. a(n).".into()),
    };
    let ne = Expr::sym(&n_var);
    let zero_eq = expand(&solve::to_zero(eq));

    // Recoge todos los desplazamientos enteros k en llamadas `fname(n + k)`.
    let mut shifts: Vec<i64> = Vec::new();
    fn find_shifts(e: &Expr, fname: &str, ne: &Expr, out: &mut Vec<i64>) -> Result<(), String> {
        match e {
            Expr::Fun(f, a) if f == fname && a.len() == 1 => {
                let d = simplify(&sub(a[0].clone(), ne.clone()));
                let k = d.as_i64().ok_or("Los índices de la recurrencia tienen que ser de la forma n + k con k entero.")?;
                if !out.contains(&k) {
                    out.push(k);
                }
                Ok(())
            }
            _ => {
                for o in e.operands() {
                    find_shifts(o, fname, ne, out)?;
                }
                Ok(())
            }
        }
    }
    find_shifts(&zero_eq, &fname, &ne, &mut shifts)?;
    if shifts.len() < 2 {
        return Err("La recurrencia tiene que relacionar al menos dos términos (p. ej. a(n+1) y a(n)).".into());
    }
    let min_s = *shifts.iter().min().unwrap();
    let max_s = *shifts.iter().max().unwrap();
    let order = (max_s - min_s) as usize;
    if order == 0 || order > 6 {
        return Err("Orden de recurrencia no soportado (debe ser entre 1 y 6).".into());
    }

    // Reemplaza cada a(n + min_s + j) por un símbolo temporal §r_j y extrae coeficientes lineales.
    let mut work = zero_eq;
    let syms: Vec<Expr> = (0..=order).map(|j| Expr::sym(&format!("§rs{j}"))).collect();
    for (j, sym) in syms.iter().enumerate() {
        let arg = simplify(&add(vec![ne.clone(), Expr::int(min_s + j as i64)]));
        work = work.replace(&Expr::fun(&fname, vec![arg]), sym);
    }
    work = expand(&work);
    let mut c = vec![Expr::int(0); order + 1];
    let mut rem = work;
    for j in 0..=order {
        let cs = coeffs(&rem, &syms[j]).ok_or("La recurrencia tiene que ser lineal en los términos a(n+k).")?;
        if cs.len() > 2 {
            return Err("La recurrencia tiene que ser lineal en los términos a(n+k).".into());
        }
        if cs.len() == 2 {
            if !cs[1].free_of(&ne) {
                return Err("Solo resuelvo recurrencias lineales con coeficientes constantes.".into());
            }
            c[j] = cs[1].clone();
            rem = cs[0].clone();
        }
    }
    // Ecuación: Σ_{j=0}^order c[j] · a(n + min_s + j) = -rem
    // Si min_s != 0, desplazamos n → n - min_s en el término independiente.
    let rhs_raw = simplify(&neg(rem));
    let rhs = if min_s == 0 {
        rhs_raw
    } else {
        simplify(&subst(&rhs_raw, &ne, &sub(ne.clone(), Expr::int(min_s))))
    };

    // Parsea condiciones iniciales: `a(k) = v` o valores directos [a(0), a(1), …]
    let mut inits: Vec<(i64, Expr)> = Vec::new();
    for (idx, cond) in conds.iter().enumerate() {
        match cond {
            Expr::Rel(Rel::Eq, lhs, rhs_v) => {
                if let Expr::Fun(f, a) = &**lhs {
                    if f == &fname && a.len() == 1 {
                        if let Some(k) = a[0].as_i64() {
                            inits.push((k, (**rhs_v).clone()));
                            continue;
                        }
                    }
                }
                return Err("Las condiciones iniciales deben ser de la forma a(0) = valor.".into());
            }
            val => inits.push((idx as i64, val.clone())),
        }
    }
    solve_recurrence_coeffs(&c, &rhs, &n_var, &inits)
}

/// Resuelve `c[order]·a(n+order) + … + c[0]·a(n) = rhs(n)` con condiciones iniciales `inits = [(k, a_k)]`.
pub fn solve_recurrence_coeffs(c: &[Expr], rhs: &Expr, n_var: &str, inits: &[(i64, Expr)]) -> Result<Expr, String> {
    let order = c.len().saturating_sub(1);
    if order == 0 || c[order].is_zero() {
        return Err("El coeficiente de mayor orden no puede ser cero.".into());
    }
    let ne = Expr::sym(n_var);
    let r = Expr::sym("§rr");
    let char_poly = add(
        c.iter()
            .enumerate()
            .filter(|(_, ck)| !ck.is_zero())
            .map(|(j, ck)| mul(vec![ck.clone(), pow(r.clone(), Expr::int(j as i64))]))
            .collect(),
    );

    // Raíces características exactas (reales y complejas)
    let roots = find_char_roots(&char_poly, "§rr")?;
    let mut basis: Vec<Expr> = Vec::new();
    let mut seen_conj: Vec<(f64, f64)> = Vec::new();
    for (root, mult) in &roots {
        if root.free_of_sym("i") {
            let rn = if root.is_one() { Expr::int(1) } else { pow(root.clone(), ne.clone()) };
            for m in 0..*mult {
                let nm = if m == 0 { Expr::int(1) } else { pow(ne.clone(), Expr::int(m as i64)) };
                basis.push(simplify(&mul(vec![nm, rn.clone()])));
            }
        } else if let Some((re, im)) = eval_complex_f64(root) {
            if im < -1e-10 || seen_conj.iter().any(|(a, b)| (a - re).abs() < 1e-7 && (b - im.abs()).abs() < 1e-7) {
                continue;
            }
            seen_conj.push((re, im.abs()));
            let (re_e, im_e) = crate::complex::split_re_im(root);
            let mag = ratsimp_if_smaller(&simplify(&sqrt(add(vec![pow(re_e.clone(), Expr::int(2)), pow(im_e.clone(), Expr::int(2))]))));
            let theta = simplify(&func("atan2", vec![im_e, re_e]));
            let rn = if mag.is_one() { Expr::int(1) } else { pow(mag, ne.clone()) };
            let ntheta = mul(vec![ne.clone(), theta]);
            for m in 0..*mult {
                let nm = if m == 0 { Expr::int(1) } else { pow(ne.clone(), Expr::int(m as i64)) };
                basis.push(simplify(&mul(vec![nm.clone(), rn.clone(), cos(ntheta.clone())])));
                basis.push(simplify(&mul(vec![nm, rn.clone(), sin(ntheta.clone())])));
            }
        }
    }
    if basis.len() != order {
        return Err("No he podido construir la base completa de soluciones características.".into());
    }

    // Solución homogénea: Σ %k_i · basis[i]
    let k_names: Vec<String> = (1..=order).map(|i| format!("%k{i}")).collect();
    let hom = add(
        basis
            .iter()
            .zip(&k_names)
            .map(|(b, kn)| mul(vec![Expr::sym(kn), b.clone()]))
            .collect(),
    );

    // Solución particular si rhs != 0 (polinomio en n o exponencial A·β^n)
    let part = if rhs.is_zero() {
        Expr::int(0)
    } else {
        find_particular(c, rhs, &ne, &roots)?
    };

    let general = simplify(&add(vec![hom, part]));
    if inits.is_empty() {
        return Ok(ratsimp_if_smaller(&general));
    }
    if inits.len() < order {
        return Err(format!("Esta recurrencia de orden {order} necesita {order} condiciones iniciales."));
    }
    let eqs: Vec<Expr> = inits
        .iter()
        .take(order)
        .map(|(k, val)| sub(simplify(&subst(&general, &ne, &Expr::int(*k))), val.clone()))
        .collect();
    let sols = solve::solve_system(&eqs, &k_names)?;
    let first = sols.first().ok_or("No he podido determinar las constantes a partir de las condiciones iniciales.")?;
    let mut out = general;
    for (kn, kv) in first {
        out = subst(&out, &Expr::sym(kn), kv);
    }
    Ok(ratsimp_if_smaller(&simplify(&out)))
}

fn find_char_roots(char_poly: &Expr, var: &str) -> Result<Vec<(Expr, usize)>, String> {
    let ve = Expr::sym(var);
    let p_exp = expand(char_poly);
    let cs = coeffs(&p_exp, &ve).ok_or("Polinomio característico inválido.")?;
    let deg = cs.len().saturating_sub(1);
    // Para cuadráticas usa directamente la fórmula exacta con complejos si Δ < 0
    if deg == 1 {
        return Ok(vec![(simplify(&neg(div(cs[0].clone(), cs[1].clone()))), 1)]);
    }
    if deg == 2 {
        let (c0, b, a) = (cs[0].clone(), cs[1].clone(), cs[2].clone());
        let disc = simplify(&sub(pow(b.clone(), Expr::int(2)), mul(vec![Expr::int(4), a.clone(), c0])));
        let two_a = mul(vec![Expr::int(2), a]);
        if disc.is_zero() {
            return Ok(vec![(simplify(&div(neg(b), two_a)), 2)]);
        }
        if numeric::approx(&disc).is_some_and(|v| v < 0.0) {
            let sd = mul(vec![sqrt(neg(disc)), Expr::sym("i")]);
            return Ok(vec![
                (complex_simp(&div(add(vec![neg(b.clone()), sd.clone()]), two_a.clone())), 1),
                (complex_simp(&div(sub(neg(b), sd), two_a)), 1),
            ]);
        }
        let sd = sqrt(disc);
        return Ok(vec![
            (simplify(&div(add(vec![neg(b.clone()), sd.clone()]), two_a.clone())), 1),
            (simplify(&div(sub(neg(b), sd), two_a)), 1),
        ]);
    }
    // Grado >= 3: factoriza y resuelve cada factor
    let sols = solve::solve_one(&p_exp, var)?;
    let mut out = Vec::new();
    for root in sols.values {
        let mut mult = 1usize;
        let mut dp = diff(&p_exp, &ve);
        while mult < deg {
            let v = complex_simp(&subst(&dp, &ve, &root));
            if v.is_zero() || eval_complex_f64(&v).is_some_and(|(a, b)| a.hypot(b) < 1e-8) {
                mult += 1;
                dp = diff(&dp, &ve);
            } else {
                break;
            }
        }
        out.push((root, mult));
    }
    Ok(out)
}

fn root_mult(roots: &[(Expr, usize)], target: &Expr) -> usize {
    for (r, m) in roots {
        if *r == *target || ratsimp(&sub(r.clone(), target.clone())).is_zero() {
            return *m;
        }
    }
    0
}

/// Solución particular para `rhs(n)` polinómico en `n` o exponencial `A · β^n`.
fn find_particular(c: &[Expr], rhs: &Expr, ne: &Expr, roots: &[(Expr, usize)]) -> Result<Expr, String> {
    // 1) Polinomio en n de grado d
    if let Some(rc) = coeffs(&expand(rhs), ne) {
        let d = rc.len().saturating_sub(1);
        let s = root_mult(roots, &Expr::int(1));
        let p_vars: Vec<String> = (0..=d).map(|i| format!("§p{i}")).collect();
        let ansatz = add(
            (0..=d)
                .map(|i| mul(vec![Expr::sym(&p_vars[i]), pow(ne.clone(), Expr::int((i + s) as i64))]))
                .collect(),
        );
        let lhs = add(
            c.iter()
                .enumerate()
                .map(|(j, ck)| {
                    let shifted = subst(&ansatz, ne, &add(vec![ne.clone(), Expr::int(j as i64)]));
                    mul(vec![ck.clone(), shifted])
                })
                .collect(),
        );
        let diff_poly = expand(&sub(lhs, rhs.clone()));
        let dcs = coeffs(&diff_poly, ne).ok_or("No he podido plantear la solución particular polinómica.")?;
        let sols = solve::solve_system(&dcs, &p_vars)?;
        let first = sols.first().ok_or("No he encontrado solución particular polinómica.")?;
        let mut out = ansatz;
        for (pn, pv) in first {
            out = subst(&out, &Expr::sym(pn), pv);
        }
        return Ok(ratsimp_if_smaller(&simplify(&out)));
    }
    // 2) Exponencial A · β^n (con A y β libres de n)
    let (coef, base) = extract_exp_term(rhs, ne).ok_or("Solo encuentro solución particular para términos independientes polinómicos o exponenciales A·b^n.")?;
    let s = root_mult(roots, &base);
    let p_sym = Expr::sym("§pe");
    let ansatz = mul(vec![p_sym.clone(), pow(ne.clone(), Expr::int(s as i64)), pow(base.clone(), ne.clone())]);
    let lhs = add(
        c.iter()
            .enumerate()
            .map(|(j, ck)| {
                let shifted = subst(&ansatz, ne, &add(vec![ne.clone(), Expr::int(j as i64)]));
                mul(vec![ck.clone(), shifted])
            })
            .collect(),
    );
    // Divide por β^n y evalúa en n = 0 para despejar §pe
    let ratio = ratsimp(&div(lhs, pow(base.clone(), ne.clone())));
    let eq = sub(simplify(&subst(&ratio, ne, &Expr::int(0))), coef);
    let sol = solve::solve_one(&eq, "§pe")?;
    let val = sol.values.first().ok_or("No he encontrado solución particular exponencial.")?;
    Ok(ratsimp_if_smaller(&simplify(&subst(&ansatz, &p_sym, val))))
}

fn extract_exp_term(e: &Expr, ne: &Expr) -> Option<(Expr, Expr)> {
    match e {
        Expr::Pow(b, x) if b.free_of(ne) && **x == *ne => Some((Expr::int(1), (**b).clone())),
        Expr::Mul(fs) => {
            let mut base = None;
            let mut rest = Vec::new();
            for f in fs {
                if base.is_none() {
                    if let Expr::Pow(b, x) = f {
                        if b.free_of(ne) && **x == *ne {
                            base = Some((**b).clone());
                            continue;
                        }
                    }
                }
                if !f.free_of(ne) {
                    return None;
                }
                rest.push(f.clone());
            }
            Some((mul(rest), base?))
        }
        _ => None,
    }
}
