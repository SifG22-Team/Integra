//! Órdenes de nivel avanzado: bases de Gröbner, sumación simbólica, geometría diferencial y
//! relatividad, mecánica analítica, ecuaciones en derivadas parciales, sistemas de EDO,
//! soluciones en serie y transformada de Fourier.
//!
//! Es un submódulo de `eval`: `Session::advanced` atiende las formas especiales de aquí.

use super::{is_math_function, protect_calls, quote_ode_diffs, sym_name, trigsimp, Session, R};
use crate::calculus::{self, diff, linear};
use crate::expr::{Expr, Rel};
use crate::geometria::{self, component, neat, Metric};
use crate::mpoly::MPoly;
use crate::numeric;
use crate::poly::{coeffs, expand, ratsimp};
use crate::plot::{Curve, PlotSpec, Scale, Style};
use crate::simplify::{add, div, exp, func, mul, neg, pow, recip, simplify, sqrt, sub, subst};

/// Órdenes de este módulo (nombre canónico).
pub const NAMES: [&str; 32] = [
    "density_plot", "domain_plot", "implicit3d", "overlay", "style",
    "gosper", "zeilberger", "groebner", "eliminate", "christoffel", "riemann_tensor", "ricci", "ricci_scalar", "einstein", "kretschmann",
    "geodesics", "gauss_curvature", "mean_curvature", "first_form", "second_form", "euler_lagrange", "hamiltonian", "poisson_bracket",
    "heat", "wave", "dalembert", "dirichlet", "ode_series", "fourier_transform", "solve_odes", "critical_points", "conserved",
];

/// Alias en español.
pub fn alias(name: &str) -> &str {
    match name {
        "densidad" | "mapa_calor" | "mapa_de_calor" => "density_plot",
        "plano_complejo" | "colorear_dominio" | "coloreado_complejo" => "domain_plot",
        "implicita3d" | "superficie_implicita" | "superficie_implícita" => "implicit3d",
        "superponer" | "escena" | "escena3d" => "overlay",
        "estilo" => "style",
        "base_groebner" | "base_gröbner" | "gröbner" => "groebner",
        "eliminar" => "eliminate",
        "antidiferencia" => "gosper",
        "telescopado" | "recurrencia_suma" => "zeilberger",
        "tensor_riemann" => "riemann_tensor",
        "tensor_ricci" => "ricci",
        "curvatura_escalar" => "ricci_scalar",
        "tensor_einstein" => "einstein",
        "invariante_kretschmann" => "kretschmann",
        "geodesicas" | "geodésicas" => "geodesics",
        "curvatura_gauss" => "gauss_curvature",
        "curvatura_media" => "mean_curvature",
        "primera_forma" | "metrica" | "métrica" => "first_form",
        "segunda_forma" => "second_form",
        "lagrange_euler" | "ecuaciones_euler_lagrange" => "euler_lagrange",
        "hamiltoniano" => "hamiltonian",
        "corchete_poisson" => "poisson_bracket",
        "constantes_movimiento" => "conserved",
        "calor" | "edp_calor" => "heat",
        "ondas" | "edp_ondas" => "wave",
        "d_alembert" => "dalembert",
        "dirichlet_rectangulo" => "dirichlet",
        "serie_edo" => "ode_series",
        "transformada_fourier" => "fourier_transform",
        "puntos_criticos" | "puntos_críticos" => "critical_points",
        other => other,
    }
}


fn items(e: Expr) -> Vec<Expr> {
    match e {
        Expr::List(v) => v,
        o => vec![o],
    }
}

/// sen(kπn), cos(kπn) con n entero: 0, (−1)ⁿ…
fn integer_n(e: &Expr, n: &Expr) -> Expr {
    let r = match e {
        Expr::Fun(f, a) if (f == "sin" || f == "cos") && a.len() == 1 => {
            let k = simplify(&div(a[0].clone(), mul(vec![Expr::pi(), n.clone()])));
            match k.as_i64() {
                Some(_) if f == "sin" => return Expr::int(0),
                Some(k) if k % 2 == 0 => return Expr::int(1),
                Some(_) => return pow(Expr::int(-1), n.clone()),
                None => e.map(|u| integer_n(u, n)),
            }
        }
        Expr::Pow(b, k) if **b == Expr::int(-1) => {
            // (−1)^(2n) = 1
            return match simplify(&div((**k).clone(), n.clone())).as_i64() {
                Some(k) if k % 2 == 0 => Expr::int(1),
                Some(_) => pow(Expr::int(-1), n.clone()),
                None => e.clone(),
            };
        }
        o => o.map(|u| integer_n(u, n)),
    };
    simplify(&r)
}

/// Nombre de una gráfica: su fórmula o, si es enorme, lo que se escribió («sqrt(vista(x, y))»).
fn plot_label(written: &Expr, value: &Expr) -> String {
    crate::text::linear(if value.size() > 200 && written.size() < value.size() { written } else { value })
}

impl Session {
    /// Los nombres de una lista de variables; la lista puede estar guardada en otra variable.
    fn names(&self, e: &Expr, what: &str) -> Result<Vec<String>, String> {
        let stored = match e {
            Expr::Sym(s) => self.var(s).filter(|v| matches!(v, Expr::List(_))),
            _ => None,
        };
        match stored.unwrap_or(e) {
            Expr::List(v) => v.iter().map(|x| sym_name(x, what)).collect(),
            o => Ok(vec![sym_name(o, what)?]),
        }
    }

    /// Evalúa con esas letras libres (sin el valor que tengan puesto).
    fn ev_free(&mut self, e: &Expr, vars: &[String]) -> R {
        match vars.split_first() {
            None => self.ev(e),
            Some((v, rest)) => {
                let rest = rest.to_vec();
                self.with_unbound(v, |s| s.ev_free(e, &rest))
            }
        }
    }

    /// La métrica (matriz, o lista con la diagonal) y las coordenadas.
    fn metric(&mut self, args: &[Expr], usage: &str) -> Result<Metric, String> {
        if args.len() < 2 {
            return Err(format!("Uso: {usage}."));
        }
        let x = self.names(&args[1], "Cada coordenada")?;
        // a(t) en una métrica es una función, no el producto a·t.
        let raw = protect_calls(&args[0], &|n| !is_math_function(n) && self.function(n).is_none() && self.var(n).is_none() && crate::help::find(n).is_none(), &x);
        let g = match self.ev_free(&raw, &x)? {
            Expr::Matrix(m) => m,
            Expr::List(d) => (0..d.len()).map(|i| (0..d.len()).map(|j| if i == j { d[i].clone() } else { Expr::int(0) }).collect()).collect(),
            _ => return Err("La métrica es una matriz, o una lista con su diagonal: [-1, 1, r^2].".into()),
        };
        Metric::new(g, x.iter().map(|s| Expr::sym(s)).collect())
    }

    /// Los intervalos [x, a, b] (o x, a, b seguidos) y lo que sobra.
    #[allow(clippy::type_complexity)]
    fn ranges(&mut self, args: &[Expr]) -> Result<(Vec<(String, f64, f64)>, Vec<Expr>), String> {
        let (mut out, mut rest, mut i) = (Vec::new(), Vec::new(), 0);
        while i < args.len() {
            let (v, next) = match &args[i] {
                Expr::List(v) if v.len() == 3 => (v.clone(), i + 1),
                Expr::Sym(_) if i + 2 < args.len() => (args[i..i + 3].to_vec(), i + 3),
                o => {
                    rest.push(o.clone());
                    i += 1;
                    continue;
                }
            };
            i = next;
            let n = sym_name(&v[0], "Cada variable")?;
            let (a, b) = (self.number(&v[1])?, self.number(&v[2])?);
            if a == b {
                return Err("Los intervalos tienen que ser de dos números distintos.".into());
            }
            out.push((n, a.min(b), a.max(b)));
        }
        Ok((out, rest))
    }

    /// Una opción de estilo: color, escala, grosor, "liso", "relleno" u "opacidad".
    fn style_option(&mut self, mut st: Style, o: &Expr) -> Result<Style, String> {
        if let Expr::List(v) = o {
            if let [Expr::Sym(k), x] = v.as_slice() {
                if k == "opacidad" || k == "alpha" {
                    st.alpha = Some(self.number(x)?.clamp(0.0, 1.0) as f32);
                    return Ok(st);
                }
            }
        }
        match self.ev(o)? {
            Expr::Str(s) => match s.as_str() {
                "liso" | "lisa" | "sin malla" => st.smooth = true,
                "malla" | "con malla" => st.smooth = false,
                "relleno" | "rellena" => st.fill = true,
                "tubo" => st.tube = true,
                "transparente" => st.alpha = Some(0.45),
                name => {
                    if let Some(k) = Scale::named(name) {
                        (st.scale, st.color) = (Some(k), None);
                    } else if let Some(c) = crate::plot::color_named(name) {
                        (st.color, st.scale) = (Some(c), None);
                    } else {
                        return Err(format!("No conozco el estilo «{name}»: vale un color (\"rojo\", \"#e044d8\"), una escala (\"fuego\", \"mar\", \"viridis\", \"integra\", \"grises\"), \"liso\", \"relleno\", \"tubo\" o \"transparente\"."));
                    }
                }
            },
            v => {
                let w = numeric::approx(&v).filter(|w| (0.1..=30.0).contains(w)).ok_or("El grosor es un número entre 0.1 y 30.")?;
                st.width = Some(w as f32);
            }
        }
        Ok(st)
    }

    /// Lagrangiano L(q, q′, t): lo devuelve con las velocidades como símbolos, y los nombres.
    #[allow(clippy::type_complexity)]
    fn lagrangian(&mut self, args: &[Expr], usage: &str) -> Result<(Expr, Vec<String>, Vec<Expr>, String), String> {
        if args.len() < 3 {
            return Err(format!("Uso: {usage}."));
        }
        // Las coordenadas se pueden escribir q o q(t).
        let t = sym_name(&args[2], "La variable independiente")?;
        let q: Vec<String> = items(args[1].clone())
            .iter()
            .map(|e| match e {
                Expr::Fun(n, a) if a.len() == 1 && a[0].is_sym(&t) => Ok(n.clone()),
                o => sym_name(o, "Cada coordenada"),
            })
            .collect::<Result<_, _>>()?;
        let raw = q.iter().fold(args[0].clone(), |e, s| quote_ode_diffs(&e, s, &t));
        let raw = protect_calls(&raw, &|n| q.iter().any(|s| s == n), std::slice::from_ref(&t));
        let mut free = q.clone();
        free.push(t.clone());
        let l = self.ev_free(&raw, &free)?;
        let v: Vec<Expr> = (0..q.len()).map(|i| Expr::sym(&format!("§v{i}"))).collect();
        fn put(e: &Expr, q: &[String], v: &[Expr], t: &str) -> Result<Expr, String> {
            if let Expr::Fun(n, a) = e {
                let base = |u: &Expr| match u {
                    Expr::Sym(s) => q.iter().position(|n| n == s),
                    Expr::Fun(f, b) if b.len() == 1 && b[0].is_sym(t) => q.iter().position(|n| n == f),
                    _ => None,
                };
                if n == "diff" && a.len() >= 2 && a[1].is_sym(t) {
                    if let Some(i) = base(&a[0]) {
                        return match a.get(2).map_or(Some(1), |k| k.as_i64()) {
                            Some(1) => Ok(v[i].clone()),
                            _ => Err("El lagrangiano solo puede llevar las derivadas primeras de las coordenadas.".into()),
                        };
                    }
                }
                if let Some(i) = base(e) {
                    return Ok(Expr::sym(&q[i]));
                }
            }
            let mut err = None;
            let r = e.map(|u| put(u, q, v, t).unwrap_or_else(|m| {
                err = Some(m);
                u.clone()
            }));
            err.map_or(Ok(r), Err)
        }
        let l = simplify(&put(&l, &q, &v, &t)?);
        Ok((l, q, v, t))
    }

    /// Coeficientes de Σ bₙ·sen(nπx/L) para `f`: si ya es una suma finita de esos senos, la da
    /// como lista (n, bₙ); si no, bₙ en función de n.
    fn sine_series(&mut self, f: &Expr, x: &Expr, l: &Expr, n: &Expr) -> Result<Result<Vec<(i64, Expr)>, Expr>, String> {
        let r = crate::simplify::trigreduce(f);
        let ts = match expand(&r) {
            Expr::Add(v) => v,
            o => vec![o],
        };
        let mode = |t: &Expr| -> Option<(i64, Expr)> {
            let fs = match t {
                Expr::Mul(v) => v.clone(),
                o => vec![o.clone()],
            };
            let (c, s): (Vec<Expr>, Vec<Expr>) = fs.into_iter().partition(|u| u.free_of(x));
            let [Expr::Fun(name, a)] = s.as_slice() else { return None };
            let (w, p) = linear(&a[0], x)?;
            let k = simplify(&div(mul(vec![w, l.clone()]), Expr::pi())).as_i64()?;
            (name == "sin" && p.is_zero()).then(|| (k, mul(c)))
        };
        if f.is_zero() {
            return Ok(Ok(vec![]));
        }
        if let Some(v) = ts.iter().map(mode).collect::<Option<Vec<_>>>() {
            return Ok(Ok(v));
        }
        let w = div(mul(vec![n.clone(), Expr::pi(), x.clone()]), l.clone());
        // Los valores absolutos que deja una primitiva con n en letra no molestan: n > 0.
        let i = calculus::definite(&simplify(&mul(vec![f.clone(), func("sin", vec![w])])), x, &Expr::int(0), l)
            .map_err(|_| "No he podido calcular los coeficientes de la serie de senos.".to_string())?;
        let b = integer_n(&simplify(&mul(vec![div(Expr::int(2), l.clone()), i])), n);
        Ok(Err(crate::poly::factor(&integer_n(&ratsimp(&b), n))))
    }

    /// Junta los modos: suma finita o serie, según `sine_series`. `part(n)` es lo que
    /// multiplica a cada coeficiente.
    fn modes(&mut self, b: Result<Vec<(i64, Expr)>, Expr>, n: &Expr, count: Option<i64>, part: &dyn Fn(&Expr) -> Expr) -> Expr {
        match (b, count) {
            (Ok(v), _) => add(v.into_iter().map(|(k, c)| simplify(&mul(vec![c, part(&Expr::int(k))]))).collect()),
            (Err(c), Some(m)) => add((1..=m).map(|k| simplify(&mul(vec![simplify(&subst(&c, n, &Expr::int(k))), part(&Expr::int(k))]))).collect()),
            (Err(c), None) if c.is_zero() => Expr::int(0),
            (Err(c), None) => Expr::fun("sum", vec![simplify(&mul(vec![c, part(n)])), n.clone(), Expr::int(1), Expr::inf()]),
        }
    }

    /// Órdenes de este módulo; `None` si `name` no es de aquí.
    pub(super) fn advanced(&mut self, name: &str, args: &[Expr]) -> Option<R> {
        NAMES.contains(&name).then(|| self.advanced_inner(name, args))
    }

    fn advanced_inner(&mut self, name: &str, args: &[Expr]) -> R {
        let need = |n: usize, usage: &str| if args.len() < n { Err(format!("Uso: {usage}.")) } else { Ok(()) };
        match name {
            // ---- Gráficas ----
            "density_plot" => {
                let usage = "Uso: densidad(sin(x)*cos(y), [x, -5, 5], [y, -5, 5][, \"fuego\"]).";
                let (r, rest) = self.ranges(args.get(1..).unwrap_or(&[]))?;
                let [(x, x0, x1), (y, y0, y1)] = r.as_slice() else { return Err(usage.into()) };
                let e = self.ev_free(&args[0], &[x.clone(), y.clone()])?;
                only(&e, &[x, y])?;
                let mut st = Style::default();
                for o in rest {
                    st = self.style_option(st, &o)?;
                }
                Ok(Expr::Plot(Box::new(PlotSpec {
                    curves: vec![Curve::Density { label: plot_label(&args[0], &e), expr: e, xvar: x.clone(), yvar: y.clone() }],
                    x0: *x0,
                    x1: *x1,
                    y_range: Some((*y0, *y1)),
                    x_label: x.clone(),
                    y_label: y.clone(),
                    legend: true,
                    styles: vec![st],
                    ..PlotSpec::default()
                })))
            }
            "domain_plot" => {
                let usage = "Uso: plano_complejo((z^2 - 1)/(z^2 + 1), z[, x0, x1, y0, y1]).";
                need(2, "plano_complejo((z^2 - 1)/(z^2 + 1), z[, x0, x1, y0, y1])")?;
                let z = sym_name(&args[1], "La variable compleja")?;
                let e = self.ev_free(&args[0], &[z.clone(), "i".into()])?;
                let lim = args[2..].iter().map(|a| self.number(a)).collect::<Result<Vec<_>, _>>()?;
                let (x0, x1, y0, y1) = match lim.as_slice() {
                    [] => (-3.0, 3.0, -2.0, 2.0),
                    [r] if *r > 0.0 => (-1.5 * r, 1.5 * r, -r, *r),
                    [a, b, c, d] if a < b && c < d => (*a, *b, *c, *d),
                    _ => return Err(usage.into()),
                };
                only(&e, &[&z, &"i".to_string()])?;
                if crate::complejas::Function::compile(&e, &z).is_none() {
                    return Err(format!("No sé calcular «{}» con números complejos.", crate::text::linear(&e)));
                }
                self.note = Some("El color es el argumento de f(z) (rojo, real positivo); los ceros van a negro y los polos a blanco; cada anillo dobla el módulo.".into());
                Ok(Expr::Plot(Box::new(PlotSpec {
                    curves: vec![Curve::Domain { label: plot_label(&args[0], &e), expr: e, var: z }],
                    x0,
                    x1,
                    y_range: Some((y0, y1)),
                    x_label: "Re".into(),
                    y_label: "Im".into(),
                    legend: true,
                    equal: true,
                    ..PlotSpec::default()
                })))
            }
            "implicit3d" => {
                let usage = "Uso: implicita3d(x^2 + y^2 + z^2 = 1, [x, -1.5, 1.5], [y, -1.5, 1.5], [z, -1.5, 1.5]).";
                let (r, rest) = self.ranges(args.get(1..).unwrap_or(&[]))?;
                let [a, b, c] = r.as_slice() else { return Err(usage.into()) };
                let vars = [a.0.clone(), b.0.clone(), c.0.clone()];
                let e = self.ev_free(&args[0], &vars)?;
                let label = plot_label(&args[0], &e);
                let e = simplify(&crate::solve::to_zero(&e));
                only(&e, &[&vars[0], &vars[1], &vars[2]])?;
                let mut st = Style { smooth: true, ..Style::default() };
                for o in rest {
                    st = self.style_option(st, &o)?;
                }
                Ok(Expr::Plot(Box::new(PlotSpec {
                    curves: vec![Curve::Implicit3D { expr: e, vars, min: [a.1, b.1, c.1], max: [a.2, b.2, c.2], label }],
                    x0: -1.0,
                    x1: 1.0,
                    y_range: Some((-1.0, 1.0)),
                    x_label: a.0.clone(),
                    y_label: b.0.clone(),
                    legend: true,
                    styles: vec![st],
                    ..PlotSpec::default()
                })))
            }
            "style" => {
                need(2, "estilo(gráfica, \"naranja\", 3): color, grosor, \"liso\", \"relleno\" o una escala (\"fuego\", \"mar\", \"viridis\", \"integra\")")?;
                let Expr::Plot(mut p) = self.ev(&args[0])? else { return Err("Lo primero de estilo(…) tiene que ser una gráfica: estilo(plot2d(sin(x), [x, 0, 5]), \"rojo\", 3).".into()) };
                for k in 0..p.curves.len() {
                    let mut st = p.style(k);
                    for o in &args[1..] {
                        st = self.style_option(st, o)?;
                    }
                    if p.styles.len() <= k {
                        p.styles.resize(k + 1, Style::default());
                    }
                    p.styles[k] = st;
                }
                Ok(Expr::Plot(p))
            }
            "overlay" => {
                let mut out: Option<PlotSpec> = None;
                let mut opts = Vec::new();
                for a in args {
                    match a {
                        Expr::List(v) if matches!(v.first(), Some(Expr::Sym(_))) => opts.push(v.clone()),
                        _ => {
                            let mut pending = vec![self.ev(a)?];
                            while let Some(p) = pending.pop() {
                                if let Expr::List(v) = p {
                                    pending.extend(v.into_iter().rev());
                                    continue;
                                }
                                let Expr::Plot(p) = p else { return Err("superponer junta gráficas: superponer(plot2d(…), parametric(…), [fondo, \"negro\"]).".into()) };
                                merge(&mut out, *p)?;
                            }
                        }
                    }
                }
                let mut p = out.ok_or("Uso: superponer(plot3d(…), plot3d(…), …), con opciones como [title, \"…\"], [fondo, \"negro\"], [ejes, false] o [legend, false].")?;
                for v in opts {
                    let Some(Expr::Sym(key)) = v.first() else { continue };
                    let val = v.get(1).cloned().unwrap_or(Expr::Bool(true));
                    let off = matches!(&val, Expr::Bool(false));
                    match key.as_str() {
                        "title" | "titulo" | "título" => {
                            if let Expr::Str(s) = self.ev(&val)? {
                                p.title = s;
                            }
                        }
                        "legend" | "leyenda" => p.legend = !off,
                        "ejes" | "axes" => p.bare = off,
                        "misma_escala" | "same_xy" => p.equal = !off,
                        "fondo" | "background" => {
                            let Expr::Str(s) = self.ev(&val)? else { return Err("El fondo es un color: [fondo, \"negro\"].".into()) };
                            p.background = Some(crate::plot::color_named(&s).ok_or_else(|| format!("No conozco el color «{s}»."))?);
                        }
                        "x" | "y" if v.len() == 3 => {
                            let (a, b) = (self.number(&v[1])?, self.number(&v[2])?);
                            if a >= b {
                                return Err("El intervalo tiene que ir de menor a mayor.".into());
                            }
                            if key == "x" {
                                (p.x0, p.x1) = (a, b);
                            } else {
                                p.y_range = Some((a, b));
                            }
                        }
                        o => return Err(format!("superponer no conoce la opción «{o}» (hay: title, legend, ejes, misma_escala, fondo, x, y).")),
                    }
                }
                Ok(Expr::Plot(Box::new(p)))
            }
            // ---- Sumas ----
            "gosper" => {
                need(2, "gosper(t(k), k), p. ej. gosper(k*k!, k)")?;
                let k = sym_name(&args[1], "El índice")?;
                let f = self.ev_free(&args[0], std::slice::from_ref(&k))?;
                match crate::sumas::gosper(&f, &k) {
                    Some(t) => {
                        self.note = Some(format!("T({k}) con T({k} + 1) − T({k}) = t({k}): la suma entre a y b vale T(b + 1) − T(a)."));
                        Ok(t)
                    }
                    None => Err("No hay una antidiferencia hipergeométrica (el algoritmo de Gosper demuestra que no existe, o el término no es hipergeométrico).".into()),
                }
            }
            "zeilberger" => {
                need(3, "zeilberger(F(n, k), k, n[, orden]), p. ej. zeilberger(binomial(n, k)^2, k, n)")?;
                let k = sym_name(&args[1], "El índice de la suma")?;
                let n = sym_name(&args[2], "La variable de la recurrencia")?;
                let f = self.ev_free(&args[0], &[k.clone(), n.clone()])?;
                let max = match args.get(3) {
                    Some(o) => self.ev(o)?.as_i64().filter(|o| (1..=6).contains(o)).ok_or("El orden máximo tiene que estar entre 1 y 6.")? as usize,
                    None => 4,
                };
                for order in 1..=max {
                    self.check_time()?;
                    if let Some(t) = crate::sumas::telescope(&f, &k, Some(&n), order) {
                        let ne = Expr::sym(&n);
                        let s = |j: usize| Expr::fun("S", vec![add(vec![ne.clone(), Expr::int(j as i64)])]);
                        self.note = Some(format!("Recurrencia de S({n}) = Σ F({n}, {k}), sumando en todos los {k} (certificado: {}).", crate::text::linear(&t.cert)));
                        return Ok(Expr::eq(add(t.coefs.iter().enumerate().map(|(j, c)| mul(vec![c.clone(), s(j)])).collect()), Expr::int(0)));
                    }
                }
                Err(format!("No he encontrado una recurrencia de orden {max} o menos."))
            }
            // ---- Álgebra conmutativa ----
            "groebner" | "eliminate" => {
                let usage = if name == "groebner" { "groebner([x^2 + y^2 - 1, x - y], [x, y])" } else { "eliminar([x = t^2, y = t^3], [t])" };
                need(2, usage)?;
                let vs = self.names(&args[1], "Cada variable")?;
                let eqs = items(self.ev_free(&args[0], &vs)?);
                let zs: Vec<Expr> = eqs.iter().map(|e| simplify(&crate::solve::to_zero(e))).collect();
                let mut all = vs.clone();
                for s in Expr::List(zs.clone()).symbols() {
                    if !all.contains(&s) {
                        all.push(s);
                    }
                }
                if name == "eliminate" && all.len() == vs.len() {
                    return Err("eliminar: tiene que quedar alguna variable sin eliminar.".into());
                }
                let ps: Vec<MPoly> = zs
                    .iter()
                    .map(|e| MPoly::fraction(e, &all).map(|f| f.0).ok_or("Las ecuaciones tienen que ser polinomios con coeficientes racionales.".to_string()))
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .filter(|p| !p.is_zero())
                    .collect();
                if ps.is_empty() {
                    return Ok(Expr::List(vec![]));
                }
                let g = crate::groebner::groebner(&ps);
                let syms: Vec<Expr> = all.iter().map(|s| Expr::sym(s)).collect();
                if name == "groebner" {
                    if g.len() == 1 && g[0].is_one() {
                        self.note = Some("La base es [1]: el sistema no tiene ninguna solución, ni compleja.".into());
                    }
                    return Ok(Expr::List(g.iter().rev().map(|p| p.to_expr(&syms)).collect()));
                }
                let keep: Vec<Expr> = g.iter().filter(|p| (0..vs.len()).all(|i| !p.uses(i))).map(|p| crate::poly::factor(&p.to_expr(&syms))).collect();
                if keep.is_empty() {
                    self.note = Some("No queda ninguna relación entre las demás variables.".into());
                }
                Ok(Expr::List(keep.into_iter().map(|p| Expr::eq(p, Expr::int(0))).collect()))
            }
            // ---- Geometría ----
            "christoffel" => {
                let m = self.metric(args, "christoffel(g, [t, r, θ, φ][, r]), con g la matriz de la métrica o su diagonal")?;
                if let Some(k) = args.get(2) {
                    let k = m.x.iter().position(|v| v == k).ok_or("La tercera entrada tiene que ser una de las coordenadas.")?;
                    return Ok(Expr::Matrix(m.gamma[k].clone()));
                }
                let mut out = Vec::new();
                for k in 0..m.n() {
                    for i in 0..m.n() {
                        for j in i..m.n() {
                            if !m.gamma[k][i][j].is_zero() {
                                let head = component("Γ^", &m.x, &[k]);
                                out.push(Expr::eq(component(&format!("{}_", crate::text::linear(&head)), &m.x, &[i, j]), m.gamma[k][i][j].clone()));
                            }
                        }
                    }
                }
                self.note = Some(if out.is_empty() { "Todos los símbolos de Christoffel son nulos: las coordenadas son cartesianas.".into() } else { "Los símbolos que no salen son nulos (y Γ^k_ij = Γ^k_ji).".into() });
                Ok(Expr::List(out))
            }
            "riemann_tensor" => {
                let m = self.metric(args, "tensor_riemann(g, [t, r, θ, φ])")?;
                let v = m.riemann();
                self.note = Some(if v.is_empty() { "El tensor de Riemann es nulo: el espacio es plano.".into() } else { "Componentes R_abcd independientes; las que no salen son nulas o se obtienen por simetría.".into() });
                Ok(Expr::List(v.into_iter().map(|(i, e)| Expr::eq(component("R_", &m.x, &i), e)).collect()))
            }
            "ricci" => {
                let m = self.metric(args, "ricci(g, [t, r, θ, φ])")?;
                let r = m.ricci();
                if r.iter().flatten().all(|e| e.is_zero()) {
                    self.note = Some("Tensor de Ricci nulo: es una solución de las ecuaciones de Einstein en el vacío.".into());
                }
                Ok(Expr::Matrix(r))
            }
            "ricci_scalar" => {
                let m = self.metric(args, "curvatura_escalar(g, [t, r, θ, φ])")?;
                Ok(m.scalar(&m.ricci()))
            }
            "einstein" => Ok(Expr::Matrix(self.metric(args, "einstein(g, [t, r, θ, φ])")?.einstein())),
            "kretschmann" => Ok(self.metric(args, "kretschmann(g, [t, r, θ, φ])")?.kretschmann()),
            "geodesics" => {
                need(2, "geodesicas(g, [t, r, θ, φ][, s])")?;
                let s = match args.get(2) {
                    Some(s) => sym_name(s, "El parámetro")?,
                    None => "s".into(),
                };
                let m = self.metric(args, "geodesicas(g, [t, r, θ, φ][, s])")?;
                if m.x.iter().any(|v| v.is_sym(&s)) {
                    return Err(format!("«{s}» ya es una coordenada: pon otro nombre al parámetro de la curva, geodesicas(g, x, λ)."));
                }
                Ok(Expr::List(m.geodesics(&Expr::sym(&s))))
            }
            "gauss_curvature" | "mean_curvature" | "first_form" | "second_form" => {
                need(2, &format!("{}([x(u, v), y(u, v), z(u, v)], [u, v])", match name { "gauss_curvature" => "curvatura_gauss", "mean_curvature" => "curvatura_media", "first_form" => "primera_forma", _ => "segunda_forma" }))?;
                let u = self.names(&args[1], "Cada parámetro")?;
                let x = match self.ev_free(&args[0], &u)? {
                    Expr::List(v) => v,
                    // La gráfica de f(x, y)
                    f if u.len() == 2 => vec![Expr::sym(&u[0]), Expr::sym(&u[1]), f],
                    _ => return Err("La superficie es una lista con sus componentes, o una función de dos variables.".into()),
                };
                let u: Vec<Expr> = u.iter().map(|s| Expr::sym(s)).collect();
                let bad = "Hace falta una superficie de tres componentes con dos parámetros.";
                match name {
                    "first_form" => Ok(Expr::Matrix(geometria::induced(&x, &u))),
                    "second_form" => Ok(Expr::Matrix(geometria::second_form(&x, &u).ok_or(bad)?)),
                    "gauss_curvature" => Ok(geometria::gauss(&x, &u).ok_or(bad)?),
                    _ => {
                        let h = geometria::mean(&x, &u).ok_or(bad)?;
                        if h.is_zero() {
                            self.note = Some("Curvatura media nula: es una superficie mínima.".into());
                        }
                        Ok(h)
                    }
                }
            }
            // ---- Mecánica y cálculo de variaciones ----
            "euler_lagrange" | "conserved" => {
                let (l, q, v, t) = self.lagrangian(args, if name == "conserved" { "constantes_movimiento(L, [q], t)" } else { "euler_lagrange(m*'diff(x, t)^2/2 - k*x^2/2, x, t)" })?;
                let te = Expr::sym(&t);
                let d = |s: &str, k: i64| Expr::fun("diff", if k == 1 { vec![Expr::sym(s), te.clone()] } else { vec![Expr::sym(s), te.clone(), Expr::int(k)] });
                let nouns = |e: &Expr| q.iter().zip(&v).fold(e.clone(), |e, (s, v)| subst(&e, v, &d(s, 1)));
                if name == "conserved" {
                    let mut out = Vec::new();
                    for (s, v) in q.iter().zip(&v) {
                        if diff(&l, &Expr::sym(s)).is_zero() {
                            out.push(Expr::eq(Expr::sym(&format!("p_{s}")), nouns(&neat(&diff(&l, v)))));
                        }
                    }
                    if l.free_of(&te) {
                        let h = sub(add(v.iter().map(|v| mul(vec![v.clone(), diff(&l, v)])).collect()), l.clone());
                        out.push(Expr::eq(Expr::sym("E"), nouns(&simplify(&expand(&h)))));
                    }
                    if out.is_empty() {
                        self.note = Some("No hay coordenadas cíclicas, y el lagrangiano depende del tiempo.".into());
                    }
                    return Ok(Expr::List(out));
                }
                let mut out = Vec::new();
                for (s, vi) in q.iter().zip(&v) {
                    // d/dt(∂L/∂q̇) − ∂L/∂q
                    let p = diff(&l, vi);
                    let mut e = vec![diff(&p, &te), neg(diff(&l, &Expr::sym(s)))];
                    for (r, vj) in q.iter().zip(&v) {
                        e.push(mul(vec![diff(&p, &Expr::sym(r)), vj.clone()]));
                        e.push(mul(vec![diff(&p, vj), d(r, 2)]));
                    }
                    let e = trigsimp(&simplify(&expand(&add(e))));
                    out.push(Expr::eq(nouns(&crate::poly::factor(&e)), Expr::int(0)));
                }
                Ok(if out.len() == 1 { out.remove(0) } else { Expr::List(out) })
            }
            "hamiltonian" => {
                let (l, q, v, _) = self.lagrangian(args, "hamiltoniano(L, [q], t)")?;
                let p: Vec<Expr> = q.iter().map(|s| Expr::sym(&format!("p_{s}"))).collect();
                let vn: Vec<String> = (0..q.len()).map(|i| format!("§v{i}")).collect();
                let eqs: Vec<Expr> = v.iter().zip(&p).map(|(v, p)| Expr::eq(p.clone(), diff(&l, v))).collect();
                let s = crate::solve::solve_system(&eqs, &vn)?;
                let s = s.first().filter(|s| s.len() == q.len()).ok_or("No he podido despejar las velocidades en función de los momentos.")?;
                let h = sub(add(v.iter().zip(&p).map(|(v, p)| mul(vec![v.clone(), p.clone()])).collect()), l);
                let h = s.iter().fold(h, |e, (n, x)| subst(&e, &Expr::sym(n), x));
                Ok(simplify(&expand(&ratsimp(&h))))
            }
            "poisson_bracket" => {
                need(4, "corchete_poisson(f, g, [q], [p])")?;
                let (q, p) = (self.names(&args[2], "Cada coordenada")?, self.names(&args[3], "Cada momento")?);
                if q.len() != p.len() {
                    return Err("Tiene que haber tantos momentos como coordenadas.".into());
                }
                let all: Vec<String> = q.iter().chain(&p).cloned().collect();
                let (f, g) = (self.ev_free(&args[0], &all)?, self.ev_free(&args[1], &all)?);
                let t = q.iter().zip(&p).flat_map(|(q, p)| {
                    let (q, p) = (Expr::sym(q), Expr::sym(p));
                    [mul(vec![diff(&f, &q), diff(&g, &p)]), neg(mul(vec![diff(&f, &p), diff(&g, &q)]))]
                });
                Ok(neat(&add(t.collect())))
            }
            // ---- Ecuaciones en derivadas parciales ----
            "heat" | "wave" | "dirichlet" => self.pde(name, args),
            "dalembert" => {
                need(4, "dalembert(f(x), g(x), x, c): u_tt = c²·u_xx con u(x, 0) = f, u_t(x, 0) = g")?;
                let x = sym_name(&args[2], "La variable")?;
                let (f, g) = (self.ev_free(&args[0], std::slice::from_ref(&x))?, self.ev_free(&args[1], std::slice::from_ref(&x))?);
                let c = self.ev(&args[3])?;
                let (xe, t) = (Expr::sym(&x), Expr::sym("t"));
                let ct = mul(vec![c.clone(), t]);
                let (a, b) = (sub(xe.clone(), ct.clone()), add(vec![xe.clone(), ct]));
                let mut u = vec![mul(vec![Expr::frac(1, 2), add(vec![subst(&f, &xe, &a), subst(&f, &xe, &b)])])];
                if !g.is_zero() {
                    let i = calculus::integrate(&g, &xe).ok_or("No he encontrado la primitiva de la velocidad inicial.")?;
                    u.push(div(sub(subst(&i, &xe, &b), subst(&i, &xe, &a)), mul(vec![Expr::int(2), c])));
                }
                Ok(Expr::eq(Expr::fun("u", vec![xe, Expr::sym("t")]), simplify(&add(u))))
            }
            // ---- EDO ----
            "ode_series" => {
                need(5, "serie_edo('diff(y, x) = x + y^2, y, x, x0, y0[, n]); con orden 2, y0 = [y(x0), y'(x0)]")?;
                let y = sym_name(&args[1], "La variable dependiente")?;
                let x = sym_name(&args[2], "La variable independiente")?;
                let raw = protect_calls(&quote_ode_diffs(&args[0], &y, &x), &|n| n == y, std::slice::from_ref(&x));
                let eq = self.ev_free(&raw, &[x.clone(), y.clone()])?;
                let x0 = self.ev(&args[3])?;
                let y0 = items(self.ev(&args[4])?);
                let n = match args.get(5) {
                    Some(n) => self.ev(n)?.as_i64().filter(|n| (1..=40).contains(n)).ok_or("El grado tiene que estar entre 1 y 40.")? as usize,
                    None => 8,
                };
                let (rhs, ds) = crate::ode::highest_derivative(&eq, &y, &x)?;
                if y0.len() != ds.len() {
                    return Err(format!("La ecuación es de orden {}: hacen falta {} valores iniciales.", ds.len(), ds.len()));
                }
                let s = crate::edo2::series(&rhs, &Expr::sym(&x), &ds, &x0, &y0, n).ok_or("No he podido desarrollar la solución en ese punto (¿es singular?).")?;
                self.note = Some(format!("Desarrollo hasta el grado {n}."));
                Ok(Expr::eq(Expr::sym(&y), s))
            }
            "solve_odes" => self.ode_system_eqs(args),
            "critical_points" => {
                need(2, "puntos_criticos(f, [x, y])")?;
                let vs = self.names(&args[1], "Cada variable")?;
                let f = self.ev_free(&args[0], &vs)?;
                let v: Vec<Expr> = vs.iter().map(|s| Expr::sym(s)).collect();
                let grad: Vec<Expr> = v.iter().map(|v| diff(&f, v)).collect();
                let sols = crate::solve::solve_system(&grad, &vs)?;
                let mut out = Vec::new();
                for s in sols {
                    let at = |e: &Expr| s.iter().fold(e.clone(), |e, (n, x)| subst(&e, &Expr::sym(n), x));
                    if s.len() < vs.len() || s.iter().any(|(_, x)| numeric::approx(x).is_none() && x.symbols().iter().all(|c| c == "i")) {
                        continue; // complejos o con infinitos puntos
                    }
                    // Signo de los autovalores de la hessiana, por menores principales.
                    let h: Vec<Vec<f64>> = grad.iter().map(|g| v.iter().map(|x| numeric::approx(&at(&diff(g, x))).unwrap_or(f64::NAN)).collect()).collect();
                    let kind = classify(&h);
                    let mut row: Vec<Expr> = vs.iter().map(|n| Expr::eq(Expr::sym(n), at(&Expr::sym(n)))).collect();
                    row.push(simplify(&at(&f)));
                    row.push(Expr::Str(kind.into()));
                    out.push(Expr::List(row));
                }
                if out.is_empty() {
                    self.note = Some("No hay puntos críticos reales aislados.".into());
                }
                Ok(Expr::List(out))
            }
            "fourier_transform" => {
                need(3, "transformada_fourier(f(x), x, k): F(k) = ∫ f(x)·e^(−ikx) dx")?;
                let x = sym_name(&args[1], "La variable")?;
                let k = sym_name(&args[2], "La frecuencia")?;
                let f = self.ev_free(&args[0], &[x.clone(), k.clone()])?;
                let r = transform(&f, &Expr::sym(&x), &Expr::sym(&k), 0).ok_or("No he sabido calcular esa transformada de Fourier.")?;
                self.note = Some(format!("F({k}) = ∫ f({x})·e^(−i·{k}·{x}) d{x} en toda la recta."));
                Ok(if r.contains_fun_named("delta") { expand(&r) } else { simplify(&r) })
            }
            _ => Err(format!("«{name}» no se puede usar así.")),
        }
    }

    /// calor(f, x, L, k[, N]), ondas(f, g, x, L, c[, N]) y dirichlet(f, x, a, b[, N]).
    fn pde(&mut self, name: &str, args: &[Expr]) -> R {
        let (usage, shift) = match name {
            "heat" => ("calor(f(x), x, L, k[, N]): u_t = k·u_xx en [0, L], u = 0 en los extremos y u(x, 0) = f", 0),
            "wave" => ("ondas(f(x), g(x), x, L, c[, N]): u_tt = c²·u_xx en [0, L], extremos fijos, u(x, 0) = f y u_t(x, 0) = g", 1),
            _ => ("dirichlet(f(x), x, a, b[, N]): Δu = 0 en [0, a]×[0, b], con u(x, b) = f y 0 en los otros lados", 0),
        };
        if args.len() < 4 + shift {
            return Err(format!("Uso: {usage}."));
        }
        let x = sym_name(&args[1 + shift], "La variable")?;
        let f = self.ev_free(&args[0], std::slice::from_ref(&x))?;
        let l = self.ev(&args[2 + shift])?;
        let c = self.ev(&args[3 + shift])?;
        let count = match args.get(4 + shift) {
            Some(m) => Some(self.ev(m)?.as_i64().filter(|m| (1..=60).contains(m)).ok_or("El número de términos tiene que estar entre 1 y 60.")?),
            None => None,
        };
        let (xe, t, n) = (Expr::sym(&x), Expr::sym("t"), Expr::sym(if x == "n" { "m" } else { "n" }));
        let w = |k: &Expr| simplify(&div(mul(vec![k.clone(), Expr::pi()]), l.clone()));
        let sx = |k: &Expr| func("sin", vec![mul(vec![w(k), xe.clone()])]);
        let b = self.sine_series(&f, &xe, &l, &n)?;
        let (second, value) = match name {
            "heat" => (t.clone(), self.modes(b, &n, count, &|k| mul(vec![sx(k), exp(neg(mul(vec![c.clone(), pow(w(k), Expr::int(2)), t.clone()])))]))),
            "wave" => {
                let g = self.ev_free(&args[1], std::slice::from_ref(&x))?;
                let d = self.sine_series(&g, &xe, &l, &n)?;
                let wt = |k: &Expr| mul(vec![w(k), c.clone(), t.clone()]);
                let p = self.modes(b, &n, count, &|k| mul(vec![sx(k), func("cos", vec![wt(k)])]));
                let q = self.modes(d, &n, count, &|k| div(mul(vec![sx(k), func("sin", vec![wt(k)])]), mul(vec![w(k), c.clone()])));
                (t.clone(), add(vec![p, q]))
            }
            _ => {
                let y = Expr::sym("y");
                (y.clone(), self.modes(b, &n, count, &|k| div(mul(vec![sx(k), func("sinh", vec![mul(vec![w(k), y.clone()])])]), func("sinh", vec![mul(vec![w(k), c.clone()])]))))
            }
        };
        Ok(Expr::eq(Expr::fun("u", vec![xe, second]), value))
    }

    /// desolve([ecuaciones], [x(t), y(t)][, [x(0) = 1, …]]): sistemas lineales con coeficientes
    /// constantes de primer orden.
    fn ode_system_eqs(&mut self, args: &[Expr]) -> R {
        let usage = "Uso: desolve(['diff(x(t), t) = y(t), 'diff(y(t), t) = -x(t)], [x(t), y(t)][, [1, 0]]).";
        let (Some(Expr::List(eqs)), Some(Expr::List(fs))) = (args.first(), args.get(1)) else { return Err(usage.into()) };
        // Las incógnitas: x(t), o x con la variable en el tercer argumento.
        let mut t: Option<String> = None;
        let mut q = Vec::new();
        for f in fs {
            match f {
                Expr::Fun(n, a) if a.len() == 1 => {
                    t = Some(sym_name(&a[0], "La variable")?);
                    q.push(n.clone());
                }
                o => q.push(sym_name(o, "Cada incógnita")?),
            }
        }
        let mut rest = args[2..].to_vec();
        if t.is_none() {
            if rest.is_empty() {
                return Err(usage.into());
            }
            t = Some(sym_name(&rest.remove(0), "La variable")?);
        }
        let t = t.ok_or(usage)?;
        let te = Expr::sym(&t);
        let m = q.len();
        if eqs.len() != m {
            return Err("Tiene que haber tantas ecuaciones como incógnitas.".into());
        }
        let mut free = q.clone();
        free.push(t.clone());
        let dn: Vec<String> = (0..m).map(|i| format!("§d{i}")).collect();
        let mut zs = Vec::new();
        for e in eqs {
            let raw = q.iter().fold(e.clone(), |e, s| quote_ode_diffs(&e, s, &t));
            let raw = protect_calls(&raw, &|n| q.iter().any(|s| s == n), std::slice::from_ref(&t));
            let v = self.ev_free(&raw, &free)?;
            fn put(e: &Expr, q: &[String], t: &Expr) -> Expr {
                if let Expr::Fun(n, a) = e {
                    let at = |u: &Expr| match u {
                        Expr::Sym(s) => q.iter().position(|n| n == s),
                        Expr::Fun(f, b) if b.len() == 1 && b[0] == *t => q.iter().position(|n| n == f),
                        _ => None,
                    };
                    if n == "diff" && a.len() == 2 && a[1] == *t {
                        if let Some(i) = at(&a[0]) {
                            return Expr::sym(&format!("§d{i}"));
                        }
                    }
                    if let Some(i) = at(e) {
                        return Expr::sym(&q[i]);
                    }
                }
                e.map(|u| put(u, q, t))
            }
            zs.push(simplify(&crate::solve::to_zero(&put(&v, &q, &te))));
        }
        let sols = crate::solve::solve_system(&zs, &dn)?;
        let s = sols.first().filter(|s| s.len() == m).ok_or("No he podido despejar las derivadas.")?;
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for d in &dn {
            let mut e = expand(&s.iter().find(|p| p.0 == *d).ok_or("No he podido despejar las derivadas.")?.1);
            let mut row = Vec::new();
            for v in &q {
                let v = Expr::sym(v);
                let c = coeffs(&e, &v).filter(|c| c.len() <= 2).ok_or("El sistema tiene que ser lineal.")?;
                row.push(c.get(1).cloned().unwrap_or(Expr::int(0)));
                e = c[0].clone();
            }
            if row.iter().any(|c| !c.free_of(&te) || q.iter().any(|v| !c.free_of_sym(v))) {
                return Err("El sistema tiene que ser lineal con coeficientes constantes.".into());
            }
            a.push(row);
            b.push(e);
        }
        let c: Vec<Expr> = match rest.first() {
            Some(v) => items(self.ev(v)?).into_iter().map(|e| match e { Expr::Rel(Rel::Eq, _, r) => *r, o => o }).collect(),
            None => (1..=m).map(|i| Expr::sym(&format!("%k{i}"))).collect(),
        };
        if c.len() != m {
            return Err(format!("Hacen falta {m} valores iniciales."));
        }
        // Con término independiente, las condiciones iniciales se ajustan a la solución particular.
        let given = !rest.is_empty();
        let ks: Vec<String> = (1..=m).map(|i| format!("§k{i}")).collect();
        let k: Vec<Expr> = if given { ks.iter().map(|s| Expr::sym(s)).collect() } else { c.clone() };
        let mut r = crate::edo2::linear_system(&a, &b, &t, &k)?;
        if given {
            let eqs: Vec<Expr> = r.iter().zip(&c).map(|(e, v)| sub(simplify(&subst(e, &te, &Expr::int(0))), v.clone())).collect();
            let s = crate::solve::solve_system(&eqs, &ks)?;
            let s = s.first().ok_or("No he podido ajustar las condiciones iniciales.")?;
            r = r.iter().map(|e| simplify(&expand(&s.iter().fold(e.clone(), |e, (n, v)| subst(&e, &Expr::sym(n), v))))).collect();
        }
        Ok(Expr::List(q.iter().zip(r).map(|(n, e)| Expr::eq(Expr::fun(n, vec![te.clone()]), e)).collect()))
    }
}

/// Error si queda alguna letra sin valor.
fn only(e: &Expr, vars: &[&String]) -> Result<(), String> {
    let extra: Vec<String> = e.symbols().into_iter().filter(|s| !vars.contains(&s)).collect();
    if extra.is_empty() { Ok(()) } else { Err(format!("Para dibujar «{}» falta el valor de {}.", crate::text::linear(e), extra.join(", "))) }
}

/// Añade a `out` las curvas de `p`.
fn merge(out: &mut Option<PlotSpec>, mut p: PlotSpec) -> Result<(), String> {
    p.styles.resize(p.curves.len(), Style::default());
    let (y0, y1) = p.y_range.unwrap_or((p.x0, p.x1));
    let solid = p.curves.iter().any(|c| c.is_3d());
    // z = f(x, y) lleva sus intervalos consigo (cada superficie de la escena tiene los suyos).
    for c in &mut p.curves {
        if let Curve::Surface { expr, xvar, yvar, label } = c {
            *c = Curve::ParametricSurface { x: Expr::sym(xvar), y: Expr::sym(yvar), z: expr.clone(), uvar: xvar.clone(), vvar: yvar.clone(), u0: p.x0, u1: p.x1, v0: y0, v1: y1, label: label.clone() };
        }
    }
    let Some(o) = out else {
        if solid {
            (p.x_label, p.y_label) = ("x".into(), "y".into());
        }
        *out = Some(p);
        return Ok(());
    };
    if solid != o.curves.iter().any(|c| c.is_3d()) {
        return Err("No se pueden juntar gráficas de dos y de tres dimensiones.".into());
    }
    o.x0 = o.x0.min(p.x0);
    o.x1 = o.x1.max(p.x1);
    o.y_range = match (o.y_range, p.y_range) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
        (a, b) => a.or(b),
    };
    o.curves.extend(p.curves);
    o.styles.extend(p.styles);
    o.equal |= p.equal;
    o.legend &= p.legend;
    if o.title.is_empty() {
        o.title = p.title;
    }
    o.background = o.background.or(p.background);
    o.bare |= p.bare;
    Ok(())
}

/// Máximo, mínimo, punto de silla… según la hessiana (diagonalización por eliminación).
fn classify(h: &[Vec<f64>]) -> &'static str {
    let n = h.len();
    let mut a = h.to_vec();
    if a.iter().flatten().any(|v| !v.is_finite()) {
        return "sin clasificar";
    }
    let size = a.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-300);
    // Jacobi: autovalores de una matriz simétrica pequeña.
    for _ in 0..60 {
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-14 * size {
                    continue;
                }
                let th = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
                let (s, c) = th.sin_cos();
                for row in a.iter_mut() {
                    let (x, y) = (row[p], row[q]);
                    row[p] = c * x - s * y;
                    row[q] = s * x + c * y;
                }
                let (rp, rq) = (a[p].clone(), a[q].clone());
                for (k, (x, y)) in rp.iter().zip(&rq).enumerate() {
                    a[p][k] = c * x - s * y;
                    a[q][k] = s * x + c * y;
                }
            }
        }
    }
    let e: Vec<f64> = (0..n).map(|i| a[i][i]).collect();
    let (up, down) = (e.iter().filter(|v| **v > 1e-9 * size).count(), e.iter().filter(|v| **v < -1e-9 * size).count());
    match (up, down) {
        (u, _) if u == n => "mínimo",
        (_, d) if d == n => "máximo",
        (u, d) if u > 0 && d > 0 => "punto de silla",
        _ => "degenerado",
    }
}

/// Transformada de Fourier por tabla: ∫ f(x)·e^(−ikx) dx.
fn transform(f: &Expr, x: &Expr, k: &Expr, depth: u32) -> Option<Expr> {
    if depth > 8 {
        return None;
    }
    let i = Expr::sym("i");
    let again = |g: &Expr| transform(g, x, k, depth + 1);
    let two_pi = mul(vec![Expr::int(2), Expr::pi()]);
    let delta = |a: Expr| func("delta", vec![sub(k.clone(), a)]);
    let positive = |e: &Expr| numeric::approx(e).map_or(!e.is_negative_term(), |v| v > 0.0);
    if f.free_of(x) {
        return Some(mul(vec![f.clone(), two_pi, delta(Expr::int(0))]));
    }
    if let Expr::Add(ts) = f {
        return Some(add(ts.iter().map(again).collect::<Option<Vec<_>>>()?));
    }
    let fs = match f {
        Expr::Mul(v) => v.clone(),
        o => vec![o.clone()],
    };
    let (c, v): (Vec<Expr>, Vec<Expr>) = fs.into_iter().partition(|u| u.free_of(x));
    if !c.is_empty() {
        return Some(mul(vec![mul(c), again(&mul(v))?]));
    }
    // x·g → i·G′
    if let Some(p) = v.iter().position(|u| u == x || matches!(u, Expr::Pow(b, e) if **b == *x && e.as_i64().is_some_and(|e| e > 0))) {
        let rest = simplify(&div(f.clone(), x.clone()));
        let _ = p;
        if !rest.free_of(x) || rest.is_one() {
            return Some(simplify(&mul(vec![i, diff(&simplify(&again(&rest)?), k)])));
        }
    }
    // Senos y cosenos: modulación.
    if let Some(p) = v.iter().position(|u| matches!(u, Expr::Fun(n, a) if (n == "sin" || n == "cos") && linear(&a[0], x).is_some_and(|l| l.1.is_zero()))) {
        let Expr::Fun(n, a) = &v[p] else { return None };
        let w = linear(&a[0], x)?.0;
        let rest = mul(v.iter().enumerate().filter(|(j, _)| *j != p).map(|(_, u)| u.clone()).collect());
        let g = simplify(&again(&rest)?);
        let (lo, hi) = (subst(&g, k, &sub(k.clone(), w.clone())), subst(&g, k, &add(vec![k.clone(), w])));
        return Some(if n == "cos" { mul(vec![Expr::frac(1, 2), add(vec![lo, hi])]) } else { mul(vec![Expr::frac(1, 2), recip(i), sub(lo, hi)]) });
    }
    // unit_step(x)·e^(−ax) → 1/(a + ik)
    if let Some(p) = v.iter().position(|u| matches!(u, Expr::Fun(n, a) if n == "unit_step" && a[0] == *x)) {
        let rest = simplify(&mul(v.iter().enumerate().filter(|(j, _)| *j != p).map(|(_, u)| u.clone()).collect()));
        if let Expr::Pow(b, e) = &rest {
            let (a, q) = linear(e, x)?;
            if b.is_sym("e") && positive(&neg(a.clone())) {
                return Some(div(exp(q), sub(mul(vec![i, k.clone()]), a)));
            }
        }
        return None;
    }
    let [u] = v.as_slice() else { return None };
    match u {
        Expr::Fun(n, a) if n == "delta" => {
            let (s, q) = linear(&a[0], x)?;
            let at = simplify(&neg(div(q, s.clone())));
            Some(div(exp(neg(mul(vec![i, k.clone(), at]))), func("abs", vec![s])))
        }
        Expr::Pow(b, e) if b.is_sym("e") => {
            // Gaussiana
            if let Some(c) = coeffs(&expand(e), x) {
                if c.len() == 3 && positive(&neg(c[2].clone())) {
                    let a = neg(c[2].clone());
                    let s = sub(c[1].clone(), mul(vec![i, k.clone()]));
                    let g = add(vec![c[0].clone(), div(expand(&pow(s, Expr::int(2))), mul(vec![Expr::int(4), a.clone()]))]);
                    return Some(mul(vec![sqrt(div(Expr::pi(), a)), exp(simplify(&expand(&g)))]));
                }
                // e^(iwx)
                if c.len() == 2 {
                    let w = simplify(&div(c[1].clone(), i));
                    if w.free_of_sym("i") {
                        return Some(mul(vec![exp(c[0].clone()), two_pi, delta(w)]));
                    }
                }
                return None;
            }
            // e^(−a|x|)
            let ax = func("abs", vec![x.clone()]);
            let a = neg(simplify(&div((**e).clone(), ax)));
            (a.free_of(x) && positive(&a)).then(|| div(mul(vec![Expr::int(2), a.clone()]), add(vec![pow(a.clone(), Expr::int(2)), pow(k.clone(), Expr::int(2))])))
        }
        // 1/(x² + q)
        Expr::Pow(b, e) if e.as_i64() == Some(-1) => {
            let c = coeffs(b, x)?;
            if c.len() != 3 || !c[1].is_zero() {
                return None;
            }
            let q = simplify(&div(c[0].clone(), c[2].clone()));
            if !positive(&q) {
                return None;
            }
            let r = simplify(&sqrt(q));
            let r = match &r {
                Expr::Fun(n, a) if n == "abs" => a[0].clone(),
                o => o.clone(),
            };
            Some(mul(vec![div(Expr::pi(), mul(vec![r.clone(), c[2].clone()])), exp(neg(mul(vec![r, func("abs", vec![k.clone()])])))]))
        }
        _ => None,
    }
}
