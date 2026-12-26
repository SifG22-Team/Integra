//! Referencia de órdenes y funciones: autocompletado, ayuda (F1) y sugerencias cuando
//! se escribe mal un nombre.

pub struct HelpEntry {
    pub name: &'static str,
    /// Alias en español (también se pueden escribir).
    pub alias: &'static str,
    pub category: &'static str,
    pub signature: &'static str,
    pub summary: &'static str,
    pub example: &'static str,
}

const fn h(name: &'static str, alias: &'static str, category: &'static str, signature: &'static str, summary: &'static str, example: &'static str) -> HelpEntry {
    HelpEntry { name, alias, category, signature, summary, example }
}

pub const CATEGORIES: [&str; 10] = ["Cálculo", "Álgebra", "Ecuaciones", "Matrices", "Geometría y física", "Gráficas", "Números", "Funciones", "Listas", "Sesión"];

pub const ENTRIES: &[HelpEntry] = &[
    // Cálculo
    h("diff", "derivar", "Cálculo", "diff(expr, x, n)", "Derivada de orden n (1 si no se pone) respecto de x.", "diff(x^3 sin(x), x)"),
    h("integrate", "integrar", "Cálculo", "integrate(expr, x, a, b)", "Primitiva, o integral definida entre a y b (también con inf).", "integrate(x e^x, x)"),
    h("limit", "limite", "Cálculo", "limit(expr, x, punto, lado)", "Límite en un punto o en inf; lado: plus (derecha) o minus (izquierda).", "limit(sin(x)/x, x, 0)"),
    h("taylor", "serie", "Cálculo", "taylor(expr, x, a, n)", "Polinomio de Taylor de grado n en torno a a.", "taylor(e^x, x, 0, 5)"),
    h("sum", "suma", "Cálculo", "sum(expr, k, desde, hasta)", "Sumatorio; también con hasta = inf y con límites simbólicos.", "sum(k^2, k, 1, n)"),
    h("product", "producto", "Cálculo", "product(expr, k, desde, hasta)", "Productorio con límites numéricos.", "product(k, k, 1, 6)"),
    h("laplace", "", "Cálculo", "laplace(f(t), t, s)", "Transformada de Laplace de f(t) en la variable s.", "laplace(e^(-2*t)*sin(3*t), t, s)"),
    h("ilt", "invlaplace", "Cálculo", "ilt(F(s), s, t)", "Transformada inversa de Laplace de F(s) en la variable t.", "ilt(3/((s + 2)^2 + 9), s, t)"),
    h("fourier", "serie_fourier", "Cálculo", "fourier(f(x), x, L, n)", "Serie de Fourier en [−L, L] con n armónicos (si se omite L, usa π).", "fourier(x^2, x, pi, 4)"),
    h("grad", "gradiente", "Cálculo", "grad(f, [x, y, z])", "Gradiente de un campo escalar.", "grad(x^2*y + z^3, [x, y, z])"),
    h("div", "divergencia", "Cálculo", "div([F1, F2, F3], [x, y, z])", "Divergencia de un campo vectorial.", "div([x^2, y*z, z^2], [x, y, z])"),
    h("curl", "rotacional", "Cálculo", "curl([F1, F2, F3], [x, y, z])", "Rotacional de un campo vectorial 3D (o 2D escalar).", "curl([-y, x, z], [x, y, z])"),
    h("laplacian", "laplaciano", "Cálculo", "laplacian(f, [x, y, z])", "Laplaciano Δf = ∂²f/∂x² + ∂²f/∂y² + ∂²f/∂z².", "laplacian(x^3 + y^2*z, [x, y, z])"),
    h("pasos", "steps", "Cálculo", "pasos(orden)", "Resuelve paso a paso derivadas, integrales, límites, ecuaciones, inecuaciones, EDOs, Laplace, bisección, Newton, series y cuadratura.", "pasos(integrate(1/(x^4 + 1), x))"),
    h("series_test", "convergencia", "Cálculo", "convergencia(a_n, n, k0)", "Estudia la convergencia de una serie (condición necesaria, D'Alembert, Cauchy, comparación, Leibniz, Raabe, integral).", "convergencia(1/n^2, n)"),
    h("recurrence", "sucesion_recurrente", "Cálculo", "sucesion_recurrente(g(x), x, x0, n)", "Genera una sucesión recurrente x_{k+1} = g(x_k), estudia monotonía y busca su límite.", "sucesion_recurrente((x + 2/x)/2, x, 1, 6)"),
    h("domain", "dominio", "Cálculo", "dominio(f, x)", "Calcula el dominio real de una función.", "dominio(sqrt(x - 1)/(x - 3), x)"),
    h("asymptotes", "asintotas", "Cálculo", "asintotas(f, x)", "Halla todas las asíntotas verticales, horizontales y oblicuas de f(x).", "asintotas(x^3/(x^2 - 1), x)"),
    h("continuity", "continuidad", "Cálculo", "continuidad(f, x, x0)", "Clasifica la continuidad o discontinuidad en x0 (o busca todas las discontinuidades si se omite x0).", "continuidad((x - 1)/(x^2 + x - 2), x, 1)"),
    h("inverse_fn", "inversa_func", "Cálculo", "inversa_func(f, x)", "Calcula la función inversa f⁻¹(x).", "inversa_func((2*x + 1)/(x - 3), x)"),
    h("tangent_line", "recta_tangente", "Cálculo", "recta_tangente(f, x, x0)", "Ecuación de la recta tangente a y = f(x) en x0.", "recta_tangente(x^3 - 2*x, x, 1)"),
    h("normal_line", "recta_normal", "Cálculo", "recta_normal(f, x, x0)", "Ecuación de la recta normal a y = f(x) en x0.", "recta_normal(x^2, x, 1)"),
    h("differentiability", "derivabilidad", "Cálculo", "derivabilidad(f, x, x0)", "Estudia la derivabilidad en x0 mediante derivadas laterales.", "derivabilidad(abs(x), x, 0)"),
    h("extrema", "extremos", "Cálculo", "extremos(f, x, a, b)", "Halla extremos locales y, si se da [a, b], los extremos absolutos (Weierstrass).", "extremos(x^3 - 3*x, x, -2, 2)"),
    h("inflection", "inflexion", "Cálculo", "inflexion(f, x)", "Halla los puntos de inflexión donde cambia la concavidad.", "inflexion(x^3 - 3*x^2, x)"),
    h("monotonicity", "monotonia", "Cálculo", "monotonia(f, x)", "Intervalos de crecimiento y decrecimiento de f(x).", "monotonia(x^3 - 3*x, x)"),
    h("concavity", "concavidad", "Cálculo", "concavidad(f, x)", "Intervalos de convexidad y concavidad de f(x).", "concavidad(x^3 - 3*x^2, x)"),
    h("study", "estudio", "Cálculo", "estudio(f, x)", "Estudio completo de f(x): dominio, asíntotas, extremos y puntos de inflexión.", "estudio(x^3/(x^2 - 1), x)"),
    h("mvt", "valor_medio", "Cálculo", "valor_medio(f, x, a, b)", "Puntos c ∈ (a, b) del Teorema del Valor Medio (o de Rolle).", "valor_medio(x^3 - x, x, 0, 2)"),
    h("impdiff", "derivada_implicita", "Cálculo", "derivada_implicita(F(x, y) = 0, y, x)", "Derivada implícita dy/dx.", "derivada_implicita(x^2 + y^2 = 1, y, x)"),
    h("riemann", "suma_riemann", "Cálculo", "suma_riemann(f, x, a, b, n, tipo)", "Suma de Riemann izquierda, derecha o punto medio (simbólica o numérica).", "suma_riemann(x^2, x, 0, 1, n, \"der\")"),
    h("area", "área", "Cálculo", "area(f, g, x, a, b)", "Área encerrada entre f(x) y g(x) (o el eje OX) en [a, b].", "area(x^2, x, x, 0, 2)"),
    h("arc_length", "longitud_arco", "Cálculo", "longitud_arco(f, x, a, b)", "Longitud de arco de y = f(x) o curva paramétrica [x(t), y(t)].", "longitud_arco([cos(t), sin(t)], t, 0, pi)"),
    h("volume_rev", "volumen_revolucion", "Cálculo", "volumen_revolucion(f, x, a, b)", "Volumen de revolución alrededor del eje OX: π∫ f(x)² dx.", "volumen_revolucion(sqrt(x), x, 0, 4)"),
    h("rect_left", "rectangulo_izq", "Cálculo", "rectangulo_izq(f, x, a, b, n)", "Regla del rectángulo izquierda (simple si n = 1, compuesta si n > 1).", "rectangulo_izq(1/(1 + x), x, 0, 1, 4)"),
    h("rect_right", "rectangulo_der", "Cálculo", "rectangulo_der(f, x, a, b, n)", "Regla del rectángulo derecha (simple o compuesta).", "rectangulo_der(1/(1 + x), x, 0, 1, 4)"),
    h("midpoint", "punto_medio", "Cálculo", "punto_medio(f, x, a, b, n)", "Regla del punto medio (simple o compuesta).", "punto_medio(1/(1 + x), x, 0, 1, 4)"),
    h("trapezoid", "trapecio", "Cálculo", "trapecio(f, x, a, b, n)", "Regla del trapecio (simple o compuesta).", "trapecio(1/(1 + x), x, 0, 1, 4)"),
    h("simpson", "", "Cálculo", "simpson(f, x, a, b, n)", "Regla de Simpson (simple si n = 1, compuesta en n subintervalos si n > 1).", "simpson(1/(1 + x), x, 0, 1, 4)"),
    h("gauss_quad", "cuadratura_gauss", "Cálculo", "gauss_quad(f, x, a, b, n)", "Cuadratura de Gauss-Legendre de n puntos en [a, b].", "gauss_quad(e^(-x^2), x, 0, 1, 5)"),
    h("quad_error", "error_cuadratura", "Cálculo", "error_cuadratura(f, x, a, b, metodo, n_o_tol)", "Cota de error de integración numérica o n mínimo para lograr tolerancia ε.", "error_cuadratura(1/(1 + x), x, 0, 1, \"simpson\", 1e-6)"),
    h("nintegrate", "", "Cálculo", "nintegrate(f, x, a, b)", "Integración numérica adaptativa de alta precisión (también con inf/minf).", "nintegrate(cos(2*sin(t))/pi, t, 0, pi)"),
    // Álgebra
    h("expand", "desarrollar", "Álgebra", "expand(expr)", "Desarrolla productos y potencias.", "expand((x + 1)^3)"),
    h("factor", "factorizar", "Álgebra", "factor(expr)", "Factoriza polinomios (sobre los racionales) y números enteros.", "factor(x^4 - 1)"),
    h("simplify", "simplificar", "Álgebra", "simplify(expr)", "Busca la forma más sencilla (fracciones, trigonometría…).", "simplify(sin(x)^2 + cos(x)^2)"),
    h("ratsimp", "", "Álgebra", "ratsimp(expr)", "Simplifica fracciones: común denominador y factores comunes fuera.", "ratsimp((x^2 - 1)/(x - 1))"),
    h("rat", "", "Álgebra", "rat(expr)", "Forma racional (como ratsimp).", "rat(x/2 + x/3)"),
    h("radcan", "", "Álgebra", "radcan(expr)", "Simplifica logaritmos de números (log 8 = 3 log 2) y fracciones.", "radcan(log(8)/log(2))"),
    h("logcontract", "", "Álgebra", "logcontract(expr)", "Junta los logaritmos: a·log(x) + b·log(y) = log(x^a·y^b).", "logcontract(2 log(x) - log(y))"),
    h("trigreduce", "", "Álgebra", "trigreduce(expr)", "Quita productos y potencias de senos y cosenos (sen² x = (1 − cos 2x)/2).", "trigreduce(cos(x)^2)"),
    h("coeff", "", "Álgebra", "coeff(p, x, n)", "Coeficiente de xⁿ en el polinomio p (de x si no se dice n).", "coeff(3x^2 + 2x + 1, x, 2)"),
    h("hipow", "", "Álgebra", "hipow(p, x)", "Grado del polinomio p en x (lopow: el menor).", "hipow(x^5 + x, x)"),
    h("polarform", "", "Números", "polarform(z)", "Forma polar r·e^(iθ) de un número complejo.", "polarform(1 + %i)"),
    h("together", "combinar", "Álgebra", "together(expr)", "Reduce una suma de fracciones a una sola.", "together(1/x + 1/y)"),
    h("partfrac", "fracciones_simples", "Álgebra", "partfrac(expr, x)", "Descompone en fracciones simples.", "partfrac(1/(x^2 - 1), x)"),
    h("subst", "sustituir", "Álgebra", "subst(x = valor, expr)", "Sustituye (también subst(nuevo, viejo, expr) como en Maxima).", "subst(x = 2, x^2 + 1)"),
    h("at", "", "Álgebra", "at(expr, x = valor)", "Valor de la expresión en un punto.", "at(diff(x^3, x), x = 2)"),
    h("trigsimp", "", "Álgebra", "trigsimp(expr)", "Simplifica usando sin² + cos² = 1.", "trigsimp(1 - sin(x)^2)"),
    h("trigexpand", "", "Álgebra", "trigexpand(expr)", "Desarrolla sin(a + b), cos(2x)…", "trigexpand(sin(2x))"),
    h("num", "numerador", "Álgebra", "num(expr)", "Numerador de una fracción.", "num((x + 1)/(x - 1))"),
    h("denom", "denominador", "Álgebra", "denom(expr)", "Denominador de una fracción.", "denom((x + 1)/(x - 1))"),
    h("gcd", "mcd", "Álgebra", "gcd(a, b)", "Máximo común divisor de números o de polinomios.", "gcd(x^2 - 1, x^2 + 2x + 1)"),
    h("lcm", "mcm", "Álgebra", "lcm(a, b)", "Mínimo común múltiplo de números o de polinomios.", "lcm(12, 18)"),
    h("divide", "dividir", "Álgebra", "divide(p, q, x)", "Cociente y resto de la división de polinomios.", "divide(x^3 + 1, x - 1, x)"),
    h("rectform", "forma_binomica", "Álgebra", "rectform(z)", "Número complejo en forma a + b·i.", "rectform((1 + 2i)/(3 - i))"),
    h("realpart", "parte_real", "Álgebra", "realpart(z)", "Parte real.", "realpart(3 + 4i)"),
    h("imagpart", "parte_imaginaria", "Álgebra", "imagpart(z)", "Parte imaginaria.", "imagpart(3 + 4i)"),
    h("cabs", "modulo", "Álgebra", "cabs(z)", "Módulo de un número complejo.", "cabs(3 + 4i)"),
    h("carg", "argumento", "Álgebra", "carg(z)", "Argumento de un número complejo.", "carg(1 + i)"),
    h("conjugate", "conjugado", "Álgebra", "conjugate(z)", "Conjugado de un número complejo.", "conjugate(2 - 3i)"),
    // Ecuaciones
    h("solve", "resolver", "Ecuaciones", "solve(ecuación, x)", "Resuelve ecuaciones, inecuaciones (<, <=, >, >=) y sistemas (lineales y no lineales).", "solve(x^2 - 5x + 6 = 0, x)"),
    h("bisection", "biseccion", "Ecuaciones", "biseccion(f, x, a, b, tol_o_n)", "Método de bisección en [a, b] con cota de error y número mínimo de iteraciones.", "biseccion(x^2 - 2, x, 1, 2, 1e-10)"),
    h("secant", "secante", "Ecuaciones", "secante(f, x, x0, x1, tol)", "Método de la secante para f(x) = 0.", "secante(cos(x) - x, x, 0, 1, 1e-10)"),
    h("fixed_point", "punto_fijo", "Ecuaciones", "punto_fijo(g, x, x0, tol)", "Iteración de punto fijo x_{n+1} = g(x_n).", "punto_fijo(cos(x), x, 0.5, 1e-10)"),
    h("newton_check", "newton_convergencia", "Ecuaciones", "newton_convergencia(f, x, a, b, x0)", "Comprueba las hipótesis de convergencia global de Newton-Raphson.", "newton_convergencia(x^2 - 2, x, 1, 2, 2)"),
    h("ode2", "edo", "Ecuaciones", "ode2(ecuación, y, x)", "Resuelve ecuaciones diferenciales ordinarias de orden 1 o 2 (separables, lineales, Bernoulli, homogéneas, exactas, coeficientes constantes, Cauchy-Euler).", "ode2('diff(y, x, 2) + y = 0, y, x)"),
    h("ic1", "", "Ecuaciones", "ic1(solución, x = x0, y = y0)", "Aplica una condición inicial a la solución de ode2 de primer orden.", "ic1(ode2('diff(y, x) = y, y, x), x = 0, y = 2)"),
    h("ic2", "", "Ecuaciones", "ic2(solución, x = x0, y = y0, 'diff(y, x) = yp0)", "Aplica condiciones iniciales a la solución de ode2 de segundo orden.", "ic2(ode2('diff(y, x, 2) + y = 0, y, x), x = 0, y = 1, 'diff(y, x) = 0)"),
    h("rk", "runge_kutta", "Ecuaciones", "rk(f, y, y0, [t, t0, t1, paso])", "Resuelve numéricamente una EDO o sistema de EDOs por Runge-Kutta de orden 4.", "rk(y, y, 1, [x, 0, 1, 0.1])"),
    h("find_root", "raiz_numerica", "Ecuaciones", "find_root(f, x, a, b)", "Raíz aproximada en [a, b] (f tiene que cambiar de signo).", "find_root(cos(x) = x, x, 0, 1)"),
    h("linsolve", "", "Ecuaciones", "linsolve([ecuaciones], [variables])", "Sistema de ecuaciones lineales (igual que solve).", "linsolve([x + y = 3, x - y = 1], [x, y])"),
    h("newton", "", "Ecuaciones", "newton(f, x, x0, eps)", "Raíz por el método de Newton desde x0, con tolerancia eps (como load(newton1) de Maxima).", "newton(x^2 - 2, x, 1, 1e-10)"),
    h("lhs", "", "Ecuaciones", "lhs(ecuación)", "Lado izquierdo de una ecuación.", "lhs(x + 1 = 3)"),
    h("rhs", "", "Ecuaciones", "rhs(ecuación)", "Lado derecho de una ecuación.", "rhs(x + 1 = 3)"),
    // Matrices
    h("matrix", "matriz", "Matrices", "matrix([a, b], [c, d])", "Matriz por filas. A . B o A * B multiplican; A^-1 es la inversa.", "matrix([1, 2], [3, 4])"),
    h("determinant", "determinante", "Matrices", "determinant(A)", "Determinante.", "determinant(matrix([1, 2], [3, 4]))"),
    h("jacobian", "jacobiana", "Matrices", "jacobian([f, g], [x, y])", "Matriz jacobiana: las derivadas primeras de cada función respecto de cada variable.", "jacobian([x*y, x + y^2], [x, y])"),
    h("hessian", "hessiana", "Matrices", "hessian(f, [x, y])", "Matriz hessiana: las derivadas segundas de f.", "hessian(x^3*y + y^2, [x, y])"),
    h("invert", "inversa", "Matrices", "invert(A)", "Matriz inversa.", "invert(matrix([1, 2], [3, 4]))"),
    h("transpose", "traspuesta", "Matrices", "transpose(A)", "Matriz traspuesta.", "transpose(matrix([1, 2], [3, 4]))"),
    h("rank", "rango", "Matrices", "rank(A)", "Rango.", "rank(matrix([1, 2], [2, 4]))"),
    h("echelon", "escalonada", "Matrices", "echelon(A)", "Forma escalonada reducida (Gauss-Jordan).", "echelon(matrix([1, 2, 3], [4, 5, 6]))"),
    h("jordan", "forma_jordan", "Matrices", "jordan(A)", "Forma de Jordan: devuelve [P, J] con A = P·J·P⁻¹.", "jordan(matrix([3, 1, 0], [-1, 1, 0], [0, 0, 2]))"),
    h("eigenvalues", "autovalores", "Matrices", "eigenvalues(A)", "Autovalores (repetidos según su multiplicidad).", "eigenvalues(matrix([2, 1], [1, 2]))"),
    h("eigenvectors", "autovectores", "Matrices", "eigenvectors(A)", "Cada autovalor con una base de sus autovectores.", "eigenvectors(matrix([2, 1], [1, 2]))"),
    h("charpoly", "polinomio_caracteristico", "Matrices", "charpoly(A, x)", "Polinomio característico det(A − x·I).", "charpoly(matrix([2, 1], [1, 2]), x)"),
    h("ident", "identidad", "Matrices", "ident(n)", "Matriz identidad n×n.", "ident(3)"),
    h("zeromatrix", "ceros", "Matrices", "zeromatrix(m, n)", "Matriz de ceros.", "zeromatrix(2, 3)"),
    h("trace", "traza", "Matrices", "trace(A)", "Traza.", "trace(matrix([1, 2], [3, 4]))"),
    h("row", "fila", "Matrices", "row(A, i)", "Fila i.", "row(matrix([1, 2], [3, 4]), 2)"),
    h("col", "columna", "Matrices", "col(A, j)", "Columna j.", "col(matrix([1, 2], [3, 4]), 1)"),
    h("cross", "producto_vectorial", "Matrices", "cross(u, v)", "Producto vectorial de dos vectores en ℝ³.", "cross([1, 0, 0], [0, 1, 0])"),
    h("norm", "norma", "Matrices", "norm(v)", "Norma euclídea de un vector.", "norm([3, 4])"),
    h("expm", "mat_exp", "Matrices", "expm(A)", "Exponencial matricial e^A (exacta en 2×2 y diagonales; numérica en n×n).", "expm(matrix([0, -t], [t, 0]))"),
    h("lu", "", "Matrices", "lu(A)", "Factorización LU con pivoteo: devuelve [L, U, P] tales que P·A = L·U.", "lu(matrix([2, 1], [4, 3]))"),
    h("qr", "", "Matrices", "qr(A)", "Factorización QR por Gram-Schmidt: devuelve [Q, R] con A = Q·R.", "qr(matrix([1, 1], [0, 1]))"),
    h("nullspace", "nucleo", "Matrices", "nullspace(A)", "Base del núcleo (espacio nulo) de la matriz A.", "nullspace(matrix([1, 2], [2, 4]))"),
    // Gráficas
    h("plot", "dibujar", "Gráficas", "plot(expr, x, a, b)", "Gráfica de una o varias funciones ([f, g]); se acerca con la rueda.", "plot([sin(x), cos(x)], x, -pi, pi)"),
    h("parametric", "parametrica", "Gráficas", "parametric(x(t), y(t), t, a, b)", "Curva paramétrica.", "parametric(cos(3t), sin(2t), t, 0, 2 pi)"),
    h("implicit", "implicita", "Gráficas", "implicit(ecuación, x, a, b, y, c, d)", "Curva dada por una ecuación en x e y.", "implicit(x^2 + y^2 = 4, x, -3, 3, y, -3, 3)"),
    h("points", "puntos", "Gráficas", "points([[x1, y1], [x2, y2]])", "Puntos sueltos.", "points([[1, 1], [2, 4], [3, 9]])"),
    h("plot3d", "superficie", "Gráficas", "plot3d(f, [x, a, b], [y, c, d])", "Gráficas 3D: superficies z = f(x, y), superficies paramétricas [x, y, z] en (u, v) y curvas 3D [x, y, z] en t.", "plot3d([sin(u)*cos(v), sin(u)*sin(v), cos(u)], [u, 0, pi], [v, 0, 2*pi])"),
    h("parametric3d", "curva3d", "Gráficas", "parametric3d(x(t), y(t), z(t), t, a, b)", "Curva paramétrica en 3D; se gira arrastrando y se acerca con Ctrl + rueda.", "parametric3d(cos(t), sin(t), t/4, t, 0, 6*pi)"),
    h("points3d", "puntos3d", "Gráficas", "points3d([[x1, y1, z1], ...])", "Trayectoria o puntos en 3D (también acepta la salida [[t, x, y, z], ...] de rk).", "points3d([[0, 0, 0], [1, 1, 1], [2, 0, 2]])"),
    h("plotdf", "campo_direcciones", "Gráficas", "plotdf(f(x, y), [x, a, b], [y, c, d], [x0, y0])", "Campo de direcciones de y' = f(x, y) o campo vectorial [P, Q], con trayectorias opcionales.", "plotdf([-y, x], [x, -3, 3], [y, -3, 3], [1, 0])"),
    h("contour_plot", "curvas_nivel", "Gráficas", "contour_plot(f(x, y), [x, a, b], [y, c, d])", "Curvas de nivel f(x, y) = c en colores.", "contour_plot(x^2 - y^2, [x, -3, 3], [y, -3, 3])"),
    // Números
    h("float", "decimal", "Números", "float(expr)", "Valor decimal.", "float(sqrt(2))"),
    h("bfloat", "", "Números", "bfloat(expr)", "Decimal con muchas cifras: tantas como diga fpprec (16 si no); también bfloat(expr, cifras).", "bfloat(%pi, 50)"),
    h("fpprec", "", "Números", "fpprec: 100", "Cifras de bfloat (variable, como en Maxima).", "fpprec: 30$ bfloat(sqrt(2))"),
    h("primep", "es_primo", "Números", "primep(n)", "¿Es primo?", "primep(97)"),
    h("next_prime", "siguiente_primo", "Números", "next_prime(n)", "Siguiente número primo.", "next_prime(100)"),
    h("divisors", "divisores", "Números", "divisors(n)", "Divisores de un entero.", "divisors(60)"),
    h("ifactors", "", "Números", "ifactors(n)", "Factores primos con su exponente, como lista.", "ifactors(360)"),
    h("binomial", "", "Números", "binomial(n, k)", "Número combinatorio.", "binomial(10, 3)"),
    h("mod", "", "Números", "mod(a, b)", "Resto de la división entera.", "mod(17, 5)"),
    h("random", "aleatorio", "Números", "random(n)", "Entero al azar de 0 a n − 1 (o decimal si n es decimal).", "random(6)"),
    h("mean", "media", "Listas", "mean(lista)", "Media aritmética.", "mean([2, 4, 6, 8])"),
    h("median", "mediana", "Listas", "median(lista)", "Mediana.", "median([1, 3, 2, 10])"),
    h("variance", "varianza", "Listas", "variance(lista)", "Varianza poblacional.", "variance([2, 4, 6, 8])"),
    h("std", "desviacion", "Listas", "std(lista)", "Desviación típica.", "std([2, 4, 6, 8])"),
    h("polyfit", "regresion", "Listas", "polyfit([[x1, y1], ...], grado, x)", "Ajuste polinómico por mínimos cuadrados.", "polyfit([[0, 1], [1, 2], [2, 5], [3, 10]], 2, x)"),
    h("lagrange", "", "Álgebra", "lagrange([[x1, y1], ...], x)", "Polinomio de interpolación de Lagrange.", "lagrange([[0, 1], [1, 2], [2, 5]], x)"),
    h("newton_interp", "interpolacion_newton", "Álgebra", "interpolacion_newton([[x1, y1], ...], x)", "Polinomio de interpolación de Newton (diferencias divididas).", "interpolacion_newton([[0, 1], [1, 2], [2, 5]], x)"),
    h("divided_differences", "diferencias_divididas", "Álgebra", "diferencias_divididas([[x1, y1], ...])", "Tabla de diferencias divididas de Newton.", "diferencias_divididas([[0, 1], [1, 2], [2, 5]])"),
    h("cspline", "", "Álgebra", "cspline([[x1, y1], ...], x)", "Spline cúbico natural de clase C².", "cspline([[0, 0], [1, -2], [4, 8]], x)"),
    h("cspline_clamped", "spline_sujeto", "Álgebra", "spline_sujeto(puntos, dy0, dyn, x)", "Spline cúbico sujeto con derivadas fijadas en los extremos.", "spline_sujeto([[0, 0], [1, 1], [2, 0]], 1, -1, x)"),
    h("linearinterpol", "", "Álgebra", "linearinterpol([[x1, y1], ...], x)", "Interpolación lineal a trozos (poligonal).", "linearinterpol([[0, 0], [1, 2], [3, 1]], x)"),
    h("vandermonde", "", "Matrices", "vandermonde([x0, x1, ...])", "Matriz de Vandermonde de los nodos dados.", "vandermonde([1, 2, 3])"),
    h("interp_error", "error_interpolacion", "Álgebra", "error_interpolacion(f, x, nodos, punto)", "Cota teórica del error de interpolación polinómica.", "error_interpolacion(sin(x), x, [0, 1, 2], 0.5)"),
    h("repeating_decimal", "periodico", "Números", "periodico(entero, anteperiodo, periodo)", "Convierte un decimal periódico a fracción irreducible.", "periodico(0, \"\", \"08\")"),
    // Cálculo multivariable
    h("integrate2", "integral_doble", "Cálculo", "integral_doble(f, x, x0, x1, y, y0, y1)", "Integral doble iterada (simbólica o numérica).", "integral_doble(x*y, x, 0, 1, y, 0, x)"),
    h("integrate3", "integral_triple", "Cálculo", "integral_triple(f, x, x0, x1, y, y0, y1, z, z0, z1)", "Integral triple iterada (simbólica o numérica).", "integral_triple(x*y*z, x, 0, 1, y, 0, 1, z, 0, 1)"),
    h("lagrange_opt", "multiplicadores_lagrange", "Cálculo", "multiplicadores_lagrange(f, g = 0, [x, y])", "Optimización condicionada por multiplicadores de Lagrange.", "multiplicadores_lagrange(x*y, x^2 + y^2 = 2, [x, y])"),
    h("tangent_plane", "plano_tangente", "Cálculo", "plano_tangente(f, [x, y], [x0, y0])", "Plano tangente a la superficie z = f(x, y).", "plano_tangente(x^2 + y^2, [x, y], [1, 2])"),
    h("directional_diff", "derivada_direccional", "Cálculo", "derivada_direccional(f, [x, y], [x0, y0], [u, v])", "Derivada direccional normalizada en la dirección del vector.", "derivada_direccional(x^2*y, [x, y], [1, 2], [3, 4])"),
    h("line_integral", "integral_linea", "Cálculo", "integral_linea(F, [x, y], [x(t), y(t)], t, a, b)", "Integral de línea escalar o de trabajo vectorial.", "integral_linea([-y, x], [x, y], [cos(t), sin(t)], t, 0, 2*pi)"),
    h("potential", "potencial", "Cálculo", "potencial([P, Q], [x, y])", "Potencial escalar φ de un campo vectorial conservativo (∇φ = F).", "potencial([2*x*y + 1, x^2 + 3*y^2], [x, y])"),
    h("surface_integral", "integral_superficie", "Cálculo", "integral_superficie(f_o_F, [x, y, z], r(u,v), u, u0, u1, v, v0, v1)", "Integral de superficie escalar o de flujo vectorial.", "integral_superficie(1, [x, y, z], [sin(u)*cos(v), sin(u)*sin(v), cos(u)], u, 0, pi, v, 0, 2*pi)"),
    // Análisis complejo
    h("residue", "residuo", "Cálculo", "residuo(f, z, z0)", "Residuo complejo exacto Res(f, z0) en polos y singularidades esenciales.", "residuo(1/(z^2 + 1), z, i)"),
    h("poles", "polos", "Cálculo", "polos(f, z)", "Polos y sus multiplicidades [[z0, orden], …].", "polos(1/((z - 1)^2*(z + 2)), z)"),
    h("laurent", "serie_laurent", "Cálculo", "laurent(f, z, z0, orden)", "Serie de Laurent centrada en z0 (incluyendo potencias negativas).", "laurent(1/sin(z), z, 0, 3)"),
    // Optimización y recurrencias
    h("linprog", "programacion_lineal", "Ecuaciones", "linprog(c, A, b)", "Programación lineal exacta (Simplex en dos fases): maximiza c·x sujeto a A·x ≤ b, x ≥ 0.", "linprog([3, 2], matrix([1, 1], [2, 1]), [4, 6])"),
    h("minimize", "minimizar", "Cálculo", "minimizar(f, [x, y], [x0, y0])", "Minimización numérica multivariable sin derivadas (Nelder-Mead).", "minimizar((x - 1)^2 + (y - 2)^2, [x, y], [0, 0])"),
    h("rsolve", "resolver_recurrencia", "Ecuaciones", "rsolve(a(n+2) = a(n+1) + a(n), a(n), [a(0)=0, a(1)=1])", "Resuelve exactamente ecuaciones en recurrencia lineales con coeficientes constantes.", "rsolve(a(n+2) - a(n+1) - a(n) = 0, a(n), [a(0)=0, a(1)=1])"),
    // Polinomios ortogonales y números especiales
    h("legendre_p", "legendre", "Álgebra", "legendre_p(n, x)", "Polinomio de Legendre P_n(x).", "legendre_p(4, x)"),
    h("chebyshev_t", "chebyshev", "Álgebra", "chebyshev_t(n, x)", "Polinomio de Chebyshev de primera especie T_n(x).", "chebyshev_t(4, x)"),
    h("chebyshev_u", "", "Álgebra", "chebyshev_u(n, x)", "Polinomio de Chebyshev de segunda especie U_n(x).", "chebyshev_u(3, x)"),
    h("hermite_h", "hermite", "Álgebra", "hermite_h(n, x)", "Polinomio de Hermite H_n(x).", "hermite_h(4, x)"),
    h("laguerre_l", "laguerre", "Álgebra", "laguerre_l(n, x)", "Polinomio de Laguerre L_n(x).", "laguerre_l(3, x)"),
    h("bernoulli", "", "Números", "bernoulli(n)", "n-ésimo número de Bernoulli exacto B_n.", "bernoulli(12)"),
    h("harmonic", "armonico", "Números", "harmonic(n[, r])", "Número armónico exacto H_n = Σ 1/k^r.", "harmonic(6)"),
    h("catalan", "", "Números", "catalan(n)", "n-ésimo número de Catalan C_n.", "catalan(10)"),
    h("stirling2", "", "Números", "stirling2(n, k)", "Número de Stirling de segunda especie S(n, k).", "stirling2(5, 3)"),
    h("partitions", "particiones", "Números", "partitions(n)", "Número de particiones enteras p(n) (teorema pentagonal de Euler).", "partitions(50)"),
    // Álgebra lineal avanzada
    h("kron", "kronecker", "Matrices", "kron(A, B)", "Producto tensorial de Kronecker A ⊗ B.", "kron(ident(2), matrix([1, 2], [3, 4]))"),
    h("least_squares", "minimos_cuadrados", "Matrices", "minimos_cuadrados(A, b)", "Solución por mínimos cuadrados de A·x ≈ b.", "minimos_cuadrados(matrix([1, 0], [1, 1], [1, 2]), [1, 2, 4])"),
    h("minpoly", "polinomio_minimo", "Matrices", "polinomio_minimo(A, x)", "Polinomio mínimo exacto de una matriz cuadrada.", "polinomio_minimo(matrix([2, 0, 0], [0, 2, 0], [0, 0, 3]), x)"),
    h("mat_pow_sym", "potencia_simbolica", "Matrices", "potencia_simbolica(A, n)", "Fórmula simbólica cerrada de la potencia A^n.", "potencia_simbolica(matrix([2, 1], [1, 2]), n)"),
    // Probabilidad y funciones especiales extra
    h("digamma", "psi", "Funciones", "digamma(x)", "Función digamma ψ(x) = Γ'(x)/Γ(x).", "digamma(3)"),
    h("binomial_pmf", "", "Funciones", "binomial_pmf(k, n, p)", "Probabilidad binomial exacta o numérica P(X = k).", "binomial_pmf(2, 4, 1/2)"),
    h("binomial_cdf", "", "Funciones", "binomial_cdf(k, n, p)", "Distribución acumulada binomial P(X ≤ k).", "binomial_cdf(5, 10, 0.5)"),
    h("poisson_pmf", "", "Funciones", "poisson_pmf(k, lambda)", "Probabilidad de Poisson P(X = k).", "poisson_pmf(3, 2.5)"),
    h("poisson_cdf", "", "Funciones", "poisson_cdf(k, lambda)", "Distribución acumulada de Poisson P(X ≤ k).", "poisson_cdf(3, 2.5)"),
    h("chi2_cdf", "", "Funciones", "chi2_cdf(x, df)", "Distribución acumulada chi-cuadrado χ² con df grados de libertad.", "chi2_cdf(3.841459, 1)"),
    h("student_t_cdf", "", "Funciones", "student_t_cdf(t, df)", "Distribución acumulada t de Student con df grados de libertad.", "student_t_cdf(0, 10)"),
    // Álgebra lineal y polinómica avanzada
    h("cholesky", "", "Matrices", "cholesky(A)", "Factorización de Cholesky A = L·Lᵀ (para matrices simétricas definidas positivas).", "cholesky(matrix([4, 2], [2, 5]))"),
    h("gram_schmidt", "ortonormalizar", "Matrices", "gram_schmidt([v1, v2, …])", "Ortonormalización de Gram-Schmidt de una lista de vectores.", "gram_schmidt([[1, 1], [1, 0]])"),
    h("svd", "", "Matrices", "svd(A)", "Descomposición en valores singulares [U, Σ, V] tal que A = U·Σ·Vᵀ.", "svd(matrix([3, 0], [0, 4]))"),
    h("pinv", "pseudoinversa", "Matrices", "pinv(A)", "Pseudoinversa de Moore-Penrose A⁺.", "pinv(matrix([1, 0], [0, 2], [0, 0]))"),
    h("diagonalize", "diagonalizar", "Matrices", "diagonalizar(A)", "Diagonalización [P, D] tal que A = P·D·P⁻¹.", "diagonalizar(matrix([2, 1], [1, 2]))"),
    h("cond", "numero_condicion", "Matrices", "cond(A)", "Número de condición en norma 2: κ₂(A) = σ_max / σ_min.", "cond(matrix([1, 0], [0, 10]))"),
    h("resultant", "resultante", "Álgebra", "resultante(p, q, x)", "Resultante exacta de dos polinomios (determinante de Sylvester).", "resultante(x^2 - 1, x - 1, x)"),
    h("discriminant", "discriminante", "Álgebra", "discriminante(p, x)", "Discriminante exacto de un polinomio.", "discriminante(a*x^2 + b*x + c, x)"),
    h("cardano", "", "Ecuaciones", "cardano(ecuación_cúbica, x)", "Raíces exactas de una cúbica por las fórmulas de Cardano y Viète.", "cardano(x^3 - 3*x + 1 = 0, x)"),
    h("ode_system", "sistema_edo", "Cálculo", "sistema_edo(A, t, y0)", "Resuelve el sistema lineal y' = A·y mediante la exponencial de matriz e^(tA).", "sistema_edo(matrix([0, 1], [-1, 0]), t, [1, 0])"),
    // Teoría de números, señales y estadística
    h("totient", "euler_phi", "Números", "totient(n)", "Función φ de Euler (enteros ≤ n coprimos con n).", "totient(36)"),
    h("egcd", "bezout", "Números", "egcd(a, b)", "Algoritmo de Euclides extendido: [mcd, x, y] con a·x + b·y = mcd.", "egcd(240, 46)"),
    h("invmod", "inverso_mod", "Números", "invmod(a, m)", "Inverso modular a⁻¹ mod m.", "invmod(3, 11)"),
    h("power_mod", "potencia_mod", "Números", "power_mod(a, e, m)", "Exponenciación modular rápida a^e mod m.", "power_mod(2, 1000, 1000000007)"),
    h("crt", "teorema_chino", "Números", "crt([r1, r2, …], [m1, m2, …])", "Teorema chino del resto: [x, M] con x ≡ r_i (mod m_i).", "crt([2, 3, 2], [3, 5, 7])"),
    h("fib", "fibonacci", "Números", "fib(n)", "n-ésimo número de Fibonacci exacto.", "fib(50)"),
    h("cf", "fraccion_continua", "Números", "cf(x)", "Desarrollo en fracción continua de un racional o real.", "cf(355/113)"),
    h("cf_value", "valor_fc", "Números", "cf_value([a0, a1, …])", "Fracción exacta a partir de su fracción continua.", "cf_value([3, 7, 16])"),
    h("fft", "", "Listas", "fft(lista)", "Transformada rápida de Fourier discreta (Cooley-Tukey / DFT).", "fft([1, 2, 3, 4])"),
    h("ifft", "", "Listas", "ifft(lista)", "Transformada inversa de Fourier discreta.", "ifft(fft([1, 2, 3, 4]))"),
    h("convolve", "convolucion", "Listas", "convolve(a, b)", "Convolución discreta exacta de dos listas.", "convolve([1, 2], [3, 4])"),
    h("cov", "covarianza", "Listas", "cov(xs, ys)", "Covarianza poblacional de dos listas.", "cov([1, 2, 3], [2, 4, 6])"),
    h("corr", "correlacion", "Listas", "corr(xs, ys)", "Coeficiente de correlación de Pearson.", "corr([1, 2, 3], [2, 4, 6])"),
    // Funciones
    h("sqrt", "raiz", "Funciones", "sqrt(x)", "Raíz cuadrada (también √x).", "sqrt(8)"),
    h("exp", "", "Funciones", "exp(x)", "Exponencial e^x.", "exp(1)"),
    h("log", "ln", "Funciones", "log(x)", "Logaritmo neperiano; log(x, b) en base b.", "log(8, 2)"),
    h("sin", "sen", "Funciones", "sin(x)", "Seno.", "sin(pi/6)"),
    h("cos", "", "Funciones", "cos(x)", "Coseno.", "cos(pi/3)"),
    h("tan", "tg", "Funciones", "tan(x)", "Tangente.", "tan(pi/4)"),
    h("asin", "arcsen", "Funciones", "asin(x)", "Arcoseno.", "asin(1/2)"),
    h("acos", "arccos", "Funciones", "acos(x)", "Arcocoseno.", "acos(0)"),
    h("atan", "arctg", "Funciones", "atan(x)", "Arcotangente.", "atan(1)"),
    h("sinh", "senh", "Funciones", "sinh(x)", "Seno hiperbólico.", "sinh(0)"),
    h("cosh", "", "Funciones", "cosh(x)", "Coseno hiperbólico.", "cosh(0)"),
    h("tanh", "", "Funciones", "tanh(x)", "Tangente hiperbólica.", "tanh(0)"),
    h("abs", "", "Funciones", "abs(x)", "Valor absoluto (también |x|).", "abs(-3)"),
    h("floor", "", "Funciones", "floor(x)", "Parte entera por abajo.", "floor(2.7)"),
    h("ceil", "", "Funciones", "ceil(x)", "Parte entera por arriba.", "ceil(2.1)"),
    h("round", "", "Funciones", "round(x)", "Redondeo.", "round(2.5)"),
    h("factorial", "", "Funciones", "factorial(n)", "Factorial (también n!).", "10!"),
    h("gamma", "", "Funciones", "gamma(x)", "Función gamma.", "gamma(1/2)"),
    h("erf", "", "Funciones", "erf(x)", "Función de error.", "float(erf(1))"),
    h("erfc", "", "Funciones", "erfc(x)", "Función de error complementaria: 1 − erf(x).", "float(erfc(1))"),
    h("erfi", "", "Funciones", "erfi(x)", "Función de error imaginaria: primitiva de (2/√π)·e^(x²).", "float(erfi(1))"),
    h("Si", "", "Funciones", "Si(x)", "Integral del seno: la primitiva de sen(x)/x.", "float(Si(1))"),
    h("Ci", "", "Funciones", "Ci(x)", "Integral del coseno: la primitiva de cos(x)/x.", "float(Ci(1))"),
    h("Ei", "", "Funciones", "Ei(x)", "Integral exponencial: la primitiva de e^x/x.", "float(Ei(1))"),
    h("li", "", "Funciones", "li(x)", "Integral logarítmica: la primitiva de 1/ln(x).", "float(li(2))"),
    h("fresnel_s", "", "Funciones", "fresnel_s(x)", "Integral de Fresnel S(x) = ∫₀ˣ sen(π t²/2) dt.", "float(fresnel_s(1))"),
    h("fresnel_c", "", "Funciones", "fresnel_c(x)", "Integral de Fresnel C(x) = ∫₀ˣ cos(π t²/2) dt.", "float(fresnel_c(1))"),
    h("zeta", "", "Funciones", "zeta(s)", "Función zeta de Riemann: la suma de 1/k^s.", "zeta(2)"),
    h("bessel_j", "", "Funciones", "bessel_j(n, x)", "Función de Bessel de primera especie J_n(x).", "float(bessel_j(0, 2))"),
    h("beta", "", "Funciones", "beta(a, b)", "Función Beta de Euler B(a, b) = Γ(a)Γ(b)/Γ(a + b).", "beta(2, 3)"),
    h("lambertw", "", "Funciones", "lambertw(x)", "Función W de Lambert (rama principal W₀: W(x)·e^W(x) = x).", "float(lambertw(1))"),
    h("elliptic_k", "", "Funciones", "elliptic_k(k)", "Integral elíptica completa de primera especie K(k).", "float(elliptic_k(0.5))"),
    h("elliptic_e", "", "Funciones", "elliptic_e(k)", "Integral elíptica completa de segunda especie E(k).", "float(elliptic_e(0.5))"),
    h("dilog", "", "Funciones", "dilog(x)", "Dilogaritmo Li₂(x) = −∫₀ˣ ln(1 − t)/t dt.", "dilog(1)"),
    h("normal_pdf", "", "Funciones", "normal_pdf(x)", "Densidad de la distribución normal estándar N(0, 1).", "normal_pdf(0)"),
    h("normal_cdf", "", "Funciones", "normal_cdf(x)", "Función de distribución acumulada Φ(x) de N(0, 1).", "normal_cdf(0)"),
    h("normal_inv", "", "Funciones", "normal_inv(p)", "Cuantil Φ⁻¹(p) de la normal estándar N(0, 1).", "float(normal_inv(0.975))"),
    h("max", "", "Funciones", "max(a, b, …)", "Máximo.", "max(3, 7, 2)"),
    h("min", "", "Funciones", "min(a, b, …)", "Mínimo.", "min(3, 7, 2)"),
    // Listas
    h("makelist", "tabla", "Listas", "makelist(expr, k, desde, hasta)", "Lista de valores.", "makelist(k^2, k, 1, 10)"),
    h("length", "longitud", "Listas", "length(lista)", "Número de elementos.", "length([a, b, c])"),
    h("first", "", "Listas", "first(lista)", "Primer elemento.", "first([a, b, c])"),
    h("last", "", "Listas", "last(lista)", "Último elemento.", "last([a, b, c])"),
    h("append", "", "Listas", "append(l1, l2)", "Une listas.", "append([1, 2], [3])"),
    h("cons", "", "Listas", "cons(elemento, lista)", "Añade un elemento al principio.", "cons(1, [2, 3])"),
    h("endcons", "", "Listas", "endcons(elemento, lista)", "Añade un elemento al final.", "endcons(4, [2, 3])"),
    h("sort", "ordenar", "Listas", "sort(lista)", "Ordena.", "sort([3, 1, 2])"),
    h("reverse", "", "Listas", "reverse(lista)", "Da la vuelta.", "reverse([1, 2, 3])"),
    h("map", "", "Listas", "map(f, lista)", "Aplica una función a cada elemento.", "map(sqrt, [1, 4, 9])"),
    // Sesión
    h("kill", "borrar", "Sesión", "kill(x) o kill(all)", "Olvida una variable o función, o todo.", "kill(all)"),
    h("values", "", "Sesión", "values()", "Variables con valor.", "values()"),
    h("functions", "", "Sesión", "functions()", "Funciones definidas.", "functions()"),
    h("tex", "latex", "Sesión", "tex(expr)", "Código LaTeX de una expresión.", "tex(x^2/2)"),
    h("string", "texto", "Sesión", "string(expr)", "La expresión como texto en una línea.", "string(sqrt(x))"),
    h("define", "", "Sesión", "define(f(x), expr)", "Define una función evaluando antes la expresión.", "define(f(x), diff(x^3, x))"),
    h("is", "", "Sesión", "is(condición)", "¿Es cierta la condición? Tiene en cuenta assume.", "is(2^10 > 1000)"),
    h("printf", "", "Sesión", "printf(true/false, fmt, ...)", "Formatea texto estilo Maxima (~a, ~d, ~,4f, ~e, ~%). Con true imprime; con false devuelve texto.", "printf(false, \"pi ≈ ~,4f\", pi)"),
    h("assume", "", "Sesión", "assume(x > 0, ...)", "Añade suposiciones para simplificar abs, sqrt(x^2), signum e is.", "assume(x > 0)"),
    h("facts", "", "Sesión", "facts([x])", "Muestra las suposiciones activas de assume.", "facts()"),
    h("forget", "", "Sesión", "forget(x > 0 | all)", "Elimina una o todas las suposiciones de assume.", "forget(all)"),
    h("listarray", "", "Listas", "listarray(a)", "Devuelve en lista los valores guardados en un array a[i].", "a[1]: 10$ a[2]: 20$ listarray(a)"),
    h("arrayinfo", "", "Listas", "arrayinfo(a)", "Información y claves de un array asociativo a[i].", "a[1]: 10$ arrayinfo(a)"),
    // Nivel avanzado
    h("density_plot", "densidad", "Gráficas", "densidad(f(x, y), [x, a, b], [y, c, d], escala)", "Mapa de calor de f(x, y). Escalas: \"viridis\", \"fuego\", \"mar\", \"integra\", \"grises\".", "densidad(sin(x)*cos(y), [x, -5, 5], [y, -3, 3], \"fuego\")"),
    h("domain_plot", "plano_complejo", "Gráficas", "plano_complejo(f(z), z, x0, x1, y0, y1)", "Función compleja en colores: el tono es el argumento; los ceros van a negro y los polos a blanco.", "plano_complejo((z^2 - 1)/(z^2 + 1), z, -2, 2, -2, 2)"),
    h("implicit3d", "implicita3d", "Gráficas", "implicita3d(ecuación, [x, a, b], [y, c, d], [z, e, f])", "Superficie dada por una ecuación en x, y, z.", "implicita3d(x^2 + y^2 - z^2 = 1, [x, -2, 2], [y, -2, 2], [z, -2, 2])"),
    h("overlay", "superponer", "Gráficas", "superponer(gráfica, gráfica, …, opciones)", "Varias gráficas en una. Opciones: [title, \"…\"], [fondo, \"negro\"], [ejes, false], [leyenda, false], [misma_escala], [x, a, b], [y, c, d].", "superponer(plot(sin(x), x, 0, 6), points([[1, 0], [2, 1]]))"),
    h("style", "estilo", "Gráficas", "estilo(gráfica, color, grosor, …)", "Color (\"naranja\", \"#e044d8\"), grosor, escala (\"fuego\", \"mar\"…), \"liso\", \"relleno\", \"transparente\" o \"tubo\" (curvas 3D).", "estilo(plot(sin(x), x, 0, 6), \"naranja\", 3)"),
    h("critical_points", "puntos_criticos", "Cálculo", "puntos_criticos(f, [x, y])", "Puntos críticos de una función de varias variables, clasificados con la matriz hessiana.", "puntos_criticos(x^4 + y^4 - 4*x*y, [x, y])"),
    h("fourier_transform", "transformada_fourier", "Cálculo", "transformada_fourier(f(x), x, k)", "Transformada de Fourier F(k) = ∫ f(x)·e^(−ikx) dx en toda la recta.", "transformada_fourier(e^(-x^2), x, k)"),
    h("gosper", "antidiferencia", "Cálculo", "gosper(t(k), k)", "Suma indefinida: T(k) con T(k + 1) − T(k) = t(k), si existe en forma cerrada (algoritmo de Gosper).", "gosper(k*factorial(k), k)"),
    h("zeilberger", "recurrencia_suma", "Cálculo", "zeilberger(F(n, k), k, n, orden)", "Recurrencia en n que cumple la suma de F(n, k) en k, demostrada (algoritmo de Zeilberger).", "zeilberger(binomial(n, k)^2, k, n)"),
    h("groebner", "base_groebner", "Álgebra", "groebner([p1, p2, …], [x, y, …])", "Base de Gröbner reducida de un sistema de polinomios.", "groebner([x^2 + y^2 - 1, x - y], [x, y])"),
    h("eliminate", "eliminar", "Álgebra", "eliminar([ecuaciones], [variables])", "Quita variables de un sistema polinómico; sirve para pasar de paramétricas a implícita.", "eliminar([x = t^2, y = t^3], [t])"),
    h("desolve", "", "Ecuaciones", "desolve([ecuaciones], [x(t), y(t)], [x0, y0])", "Sistema lineal de ecuaciones diferenciales, con valores iniciales si se ponen.", "desolve(['diff(x(t), t) = y(t), 'diff(y(t), t) = -x(t)], [x(t), y(t)], [1, 0])"),
    h("ode_series", "serie_edo", "Ecuaciones", "serie_edo(ecuación, y, x, x0, y0, n)", "Solución de una EDO como serie de potencias; con orden 2, y0 = [y(x0), y'(x0)].", "serie_edo('diff(y, x) = x^2 + y^2, y, x, 0, 1, 6)"),
    h("heat", "calor", "Ecuaciones", "calor(f(x), x, L, k)", "Ecuación del calor u_t = k·u_xx en [0, L] con los extremos a 0 y u(x, 0) = f(x).", "calor(x*(1 - x), x, 1, 1)"),
    h("wave", "ondas", "Ecuaciones", "ondas(f(x), g(x), x, L, c)", "Cuerda vibrante u_tt = c²·u_xx con los extremos fijos, u(x, 0) = f y u_t(x, 0) = g.", "ondas(x*(pi - x), 0, x, pi, 1)"),
    h("dalembert", "", "Ecuaciones", "dalembert(f(x), g(x), x, c)", "Ondas en la recta infinita: fórmula de D'Alembert.", "dalembert(e^(-x^2), 0, x, c)"),
    h("dirichlet", "", "Ecuaciones", "dirichlet(f(x), x, a, b)", "Ecuación de Laplace en el rectángulo [0, a]×[0, b], con u(x, b) = f y 0 en los otros lados.", "dirichlet(sin(x), x, pi, 1)"),
    h("first_form", "primera_forma", "Geometría y física", "primera_forma([X, Y, Z], [u, v])", "Primera forma fundamental (la métrica) de una superficie.", "primera_forma([sin(u)*cos(v), sin(u)*sin(v), cos(u)], [u, v])"),
    h("second_form", "segunda_forma", "Geometría y física", "segunda_forma([X, Y, Z], [u, v])", "Segunda forma fundamental de una superficie.", "segunda_forma([u*cos(v), u*sin(v), v], [u, v])"),
    h("gauss_curvature", "curvatura_gauss", "Geometría y física", "curvatura_gauss([X, Y, Z], [u, v])", "Curvatura de Gauss; también de una gráfica z = f(x, y).", "curvatura_gauss(x^2 - y^2, [x, y])"),
    h("mean_curvature", "curvatura_media", "Geometría y física", "curvatura_media([X, Y, Z], [u, v])", "Curvatura media; si es 0, la superficie es mínima.", "curvatura_media([cosh(v)*cos(u), cosh(v)*sin(u), v], [u, v])"),
    h("christoffel", "", "Geometría y física", "christoffel(g, [x1, x2, …])", "Símbolos de Christoffel de una métrica (matriz, o su diagonal como lista).", "christoffel([1, r^2], [r, theta])"),
    h("geodesics", "geodesicas", "Geometría y física", "geodesicas(g, [x1, x2, …], s)", "Ecuaciones de las geodésicas de una métrica.", "geodesicas([1/y^2, 1/y^2], [x, y])"),
    h("riemann_tensor", "tensor_riemann", "Geometría y física", "tensor_riemann(g, [x1, x2, …])", "Componentes no nulas del tensor de curvatura de Riemann.", "tensor_riemann([a^2, a^2*sin(theta)^2], [theta, phi])"),
    h("ricci", "tensor_ricci", "Geometría y física", "ricci(g, [x1, x2, …])", "Tensor de Ricci; si es nulo, la métrica cumple las ecuaciones de Einstein en el vacío.", "ricci([-(1 - 2*M/r), 1/(1 - 2*M/r), r^2, r^2*sin(theta)^2], [t, r, theta, phi])"),
    h("ricci_scalar", "curvatura_escalar", "Geometría y física", "curvatura_escalar(g, [x1, x2, …])", "Curvatura escalar de una métrica.", "curvatura_escalar([1/y^2, 1/y^2], [x, y])"),
    h("einstein", "tensor_einstein", "Geometría y física", "einstein(g, [t, x1, x2, x3])", "Tensor de Einstein G = Ric − (R/2)·g.", "einstein([-1, a(t)^2, a(t)^2, a(t)^2], [t, x, y, z])"),
    h("kretschmann", "invariante_kretschmann", "Geometría y física", "kretschmann(g, [t, x1, x2, x3])", "Invariante de Kretschmann: distingue una singularidad de verdad de una de las coordenadas.", "kretschmann([-(1 - 2*M/r), 1/(1 - 2*M/r), r^2, r^2*sin(theta)^2], [t, r, theta, phi])"),
    h("euler_lagrange", "", "Geometría y física", "euler_lagrange(L, [q1, q2], t)", "Ecuaciones de Euler-Lagrange; las velocidades se escriben 'diff(q, t).", "euler_lagrange(m*'diff(x, t)^2/2 - k*x^2/2, x, t)"),
    h("conserved", "constantes_movimiento", "Geometría y física", "constantes_movimiento(L, [q1, q2], t)", "Cantidades conservadas: los momentos de las coordenadas cíclicas y la energía.", "constantes_movimiento(m*('diff(r, t)^2 + r^2*'diff(phi, t)^2)/2 + k/r, [r, phi], t)"),
    h("hamiltonian", "hamiltoniano", "Geometría y física", "hamiltoniano(L, [q1, q2], t)", "Hamiltoniano y ecuaciones de Hamilton a partir del lagrangiano.", "hamiltoniano(m*'diff(x, t)^2/2 - k*x^2/2, x, t)"),
    h("poisson_bracket", "corchete_poisson", "Geometría y física", "corchete_poisson(f, g, [q], [p])", "Corchete de Poisson {f, g}; si es 0 con el hamiltoniano, f se conserva.", "corchete_poisson(x*py - y*px, px^2 + py^2 + x^2 + y^2, [x, y], [px, py])"),
    h("jacobi_sn", "", "Funciones", "jacobi_sn(u, k)", "Seno elíptico de Jacobi de módulo k (también jacobi_cn y jacobi_dn).", "float(jacobi_sn(1, 0.5))"),
    h("jacobi_cn", "", "Funciones", "jacobi_cn(u, k)", "Coseno elíptico de Jacobi de módulo k.", "float(jacobi_cn(1, 0.5))"),
    h("jacobi_dn", "", "Funciones", "jacobi_dn(u, k)", "Función dn de Jacobi de módulo k.", "float(jacobi_dn(1, 0.5))"),
    h("elliptic_f", "", "Funciones", "elliptic_f(φ, k)", "Integral elíptica incompleta de primera especie F(φ, k).", "float(elliptic_f(1, 0.5))"),
    h("elliptic_ei", "", "Funciones", "elliptic_ei(φ, k)", "Integral elíptica incompleta de segunda especie E(φ, k).", "float(elliptic_ei(1, 0.5))"),
];

pub fn find(name: &str) -> Option<&'static HelpEntry> {
    ENTRIES.iter().find(|e| e.name == name || (!e.alias.is_empty() && e.alias == name))
}

/// Nombres para el autocompletado que empiezan por `prefix` (sin distinguir mayúsculas).
pub fn complete(prefix: &str) -> Vec<&'static HelpEntry> {
    let p = prefix.to_lowercase();
    if p.is_empty() {
        return vec![];
    }
    let mut out: Vec<&HelpEntry> = ENTRIES.iter().filter(|e| e.name.starts_with(&p) || (!e.alias.is_empty() && e.alias.starts_with(&p))).collect();
    out.sort_by_key(|e| (!e.name.starts_with(&p), e.name.len()));
    out
}

fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = (a[i - 1] != b[j - 1]) as usize;
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Nombre conocido parecido a uno mal escrito («integrat» → «integrate»).
pub fn suggest(name: &str) -> Option<&'static str> {
    if name.chars().count() < 4 || find(name).is_some() {
        return None;
    }
    let mut best: Option<(usize, &'static str)> = None;
    for e in ENTRIES {
        for n in [e.name, e.alias] {
            if n.is_empty() {
                continue;
            }
            let d = distance(name, n);
            let limit = if n.chars().count() >= 7 { 2 } else { 1 };
            if d <= limit && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, n));
            }
        }
    }
    best.map(|(_, n)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_avanzado_esta_en_la_ayuda() {
        for e in ENTRIES {
            assert!(CATEGORIES.contains(&e.category), "{}: categoría «{}»", e.name, e.category);
        }
        // (solve_odes es la forma interna de desolve)
        for n in crate::eval::avanzado::NAMES.iter().filter(|n| **n != "solve_odes") {
            let e = find(n).unwrap_or_else(|| panic!("falta {n} en la ayuda"));
            assert!(e.alias.is_empty() || crate::eval::avanzado::alias(e.alias) == *n, "{n}: el alias «{}» no lleva a la orden", e.alias);
        }
    }

    #[test]
    fn autocompletado_y_sugerencias() {
        assert_eq!(complete("integ")[0].name, "integrate");
        assert!(complete("deri").iter().any(|e| e.name == "diff"));
        assert_eq!(suggest("integrat"), Some("integrate"));
        assert_eq!(suggest("factr"), Some("factor"));
        assert_eq!(suggest("foo"), None);
        assert_eq!(suggest("f"), None);
        // Todos los ejemplos se leen y se evalúan sin error.
        let mut s = crate::eval::Session::new();
        for e in ENTRIES {
            let r = s.eval_cell(e.example);
            assert!(r.error.is_none(), "{}: {:?}", e.example, r.error);
        }
    }
}
