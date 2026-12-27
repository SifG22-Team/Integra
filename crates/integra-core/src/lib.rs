//! Motor de Integra: álgebra simbólica, cálculo y gráficas, sin interfaz.
//!
//! - `num`: números exactos (racionales de tamaño ilimitado) y decimales.
//! - `expr`: el árbol de una expresión, el orden canónico y utilidades.
//! - `simplify`: simplificación automática (sumas, productos, potencias, funciones).
//! - `parse`: lee lo que se escribe (sintaxis propia, compatible con la de Maxima).
//! - `eval`: la sesión (variables, funciones, resultados) y las órdenes.
//! - `poly`, `calculus`, `solve`, `matrix`, `numeric`: álgebra y cálculo.
//! - `mpoly`, `factores`, `groebner`: polinomios en varias variables, factorización completa y
//!   sistemas de ecuaciones polinómicas.
//! - `primitivas`, `definidas`, `definidas2`: primitivas e integrales definidas difíciles.
//! - `sumas`: sumas y productos en forma cerrada (Gosper y Zeilberger).
//! - `ode`, `edo2`: ecuaciones diferenciales; `edo2`, las de segundo orden con coeficientes
//!   variables.
//! - `special`, `especiales`: funciones especiales.
//! - `avanzado`: las órdenes de nivel de máster (es parte de `eval`), con la geometría y la
//!   relatividad de `geometria`.
//! - `complejas`: funciones complejas y su coloreado de dominio.
//! - `reloj`: corta las cuentas que tardan demasiado.
//! - `interp`: interpolación (Lagrange, splines), como el paquete `interpol` de Maxima.
//! - `plot`: gráficas (muestreo de curvas).
//! - `layout` y `text`: fórmula en dos dimensiones, texto lineal y LaTeX.
//! - `notebook`: el cuaderno (celdas); `maxima`: abrir y guardar `.wxmx`, `.wxm` y `.mac`.
//! - `markup`: el texto con formato de las celdas de texto (negrita, cursiva, listas, $fórmulas$).
//! - `help`: la referencia de funciones (autocompletado y ayuda).
//! - `explore`: el modo gráficas (lo que se escribe, los parámetros y los puntos notables).

pub mod analysis;
pub mod bigfloat;
pub mod calculus;
pub mod complejas;
pub mod complex;
pub mod definidas;
mod definidas2;
pub mod edo2;
pub mod especiales;
pub mod eval;
pub mod explore;
pub mod expr;
pub mod factores;
pub mod geometria;
pub mod groebner;
pub mod help;
pub mod interp;
pub mod laplace;
pub mod layout;
pub mod matrix;
pub mod markup;
pub mod maxima;
pub mod mpoly;
pub mod notebook;
pub mod num;
pub mod numeric;
pub mod ode;
pub mod optimize;
pub mod parse;
pub mod plot;
pub(crate) mod polos;
pub mod poly;
pub mod primitivas;
pub mod reloj;
pub mod rsolve;
pub mod series;
pub mod simplify;
pub mod solve;
pub mod special;
pub mod steps;
pub mod sumas;
pub mod text;

pub use eval::{Output, Session};
pub use expr::Expr;
pub use num::Num;
