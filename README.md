<div align="center">

<img src="docs/img/logo.png" width="112" alt="Logotipo de Integra">

# Integra

**El cuaderno de cálculo para estudiar, para ingeniería y para matemáticas.**
Escribes la cuenta, pulsas Mayús + Intro y el resultado sale como en un libro.

[![Última versión](https://img.shields.io/github/v/release/SifG22-Team/Integra?label=versi%C3%B3n&color=3b6fe0)](https://github.com/SifG22-Team/Integra/releases/latest)
[![Descargas](https://img.shields.io/github/downloads/SifG22-Team/Integra/total?label=descargas&color=3b6fe0)](https://github.com/SifG22-Team/Integra/releases)
![Windows 10 y 11](https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4)
![x64 y ARM64](https://img.shields.io/badge/x64%20%C2%B7%20ARM64-instalador%20o%20portable-555)
[![Código abierto, GPL-3.0](https://img.shields.io/badge/c%C3%B3digo%20abierto-GPL--3.0-2ea44f)](LICENSE)

[**Descargar**](#descargar) · [Novedades de la 0.4](#novedades-de-la-040) · [Qué hace](#qué-hace) · [Ingeniería y matemáticas](#para-ingeniería-y-para-matemáticas) · [Cifras](#en-cifras) · [Código](#código-abierto)

<img src="docs/img/cuaderno.png" width="900" alt="Un cuaderno de Integra con derivadas, integrales, un límite y una serie">

</div>

## Qué es

Integra es un programa para Windows que hace cálculo simbólico: derivadas, integrales, límites,
series, Taylor, ecuaciones, matrices y gráficas, con resultados exactos y, cuando hacen falta,
en decimales. Nació para las prácticas de Análisis de primero de carrera y hoy llega a
**problemas de máster y doctorado**: relatividad, mecánica analítica, geometría de superficies o
sumación simbólica. Todo está en
español, incluidos los errores, que dicen qué falta y dónde. El motor de cálculo es propio y
está escrito desde cero en Rust, así que **no hace falta nada más**: se instala en un momento
(sin permisos de administrador) o se usa tal cual, como un solo archivo.

```text
diff(x^3 sin(x), x)                         →  x³ cos(x) + 3x² sin(x)
integrate(x^2 e^x, x)                       →  x² eˣ − 2x eˣ + 2eˣ
integrate(x^4 (1 - x)^4/(1 + x^2), x, 0, 1) →  22/7 − π
limit((1 + 1/n)^n, n, inf)                  →  e
sum(1/k^4, k, 1, inf)                       →  π⁴/90
solve(x^3 - 6x^2 + 11x - 6 = 0)             →  [x = 1, x = 2, x = 3]
eigenvalues(matrix([2,-1,0], [-1,2,-1], [0,-1,2]))  →  [2 − √2, 2, 2 + √2]
```

### Cuentas que dan miedo (y salen)

Todas comprobadas con números y en milisegundos:

```text
limit(n (e - (1 + 1/n)^n), n, inf)           →  e/2
taylor((1 + x)^(1/x), x, 0, 2)               →  e − e·x/2 + 11e·x²/24 + …
integrate(e^(-x^2), x, -inf, inf)            →  √π
integrate(1/(x^4 + 1), x, 0, inf)            →  √2·π/4
integrate(x^2 sin(x)^2, x, 0, pi)            →  π³/6 − π/4
integrate(x e^x sin(x), x)                   →  (x eˣ sin x + eˣ cos x − x eˣ cos x)/2
sum(1/k^6, k, 1, inf)                        →  π⁶/945
diff(x^x^x, x)                               →  x^(xˣ)·(xˣ ln x (ln x + 1) + x^(x−1))
solve(x^4 - 10x^2 + 1 = 0)                   →  x = ±√(5 − 2√6), x = ±√(5 + 2√6)
ode2('diff(y,x,2) + y = tan(x), y, x)        →  y = k₁ cos x + k₂ sin x + cos x (ln|sin x − 1| − ln|sin x + 1|)/2
ilt(1/(s^2 + 1)^2, s, t)                     →  (sin t − t cos t)/2
expm(matrix([0, 1], [-1, 0]) t)              →  [[cos t, sin t], [−sin t, cos t]]
```

### Y de nivel de máster y doctorado

```text
ricci(g, [t, r, theta, phi])   (Schwarzschild)     →  0: cumple las ecuaciones de Einstein en el vacío
kretschmann(g, [t, r, theta, phi])                 →  48M²/r⁶
curvatura_media([u*cos(v), u*sin(v), v/2], [u, v]) →  0: el helicoide es una superficie mínima
zeilberger(binomial(n, k)^2, k, n)                 →  la recurrencia que cumple la suma, demostrada
eliminar([x = t^2, y = t^3], [t])                  →  la curva sin el parámetro
residuo(e^(z + 1/z), z, 0)                         →  I₁(2)
zeta(-1)                                           →  −1/12
```

## Novedades de la 0.4.0

> **0.4.2** (27-12-2026): arreglos. **Algunas integrales definidas podían dar un resultado falso sin
> avisar**: con senos, cosenos, valores absolutos, `signum` o `if` en un intervalo de varias vueltas
> (`integrate(abs(sin(x)), x, 0, 10*pi)` daba 4 y es 20), y cuando la función se va a infinito dentro
> del intervalo (`integrate(tan(x), x, 0, pi)` daba 0 y diverge). También algunos valores aproximados.
> Si usaste algo así en la 0.4.1 o antes, repite la cuenta. Además, ya no se cierra el programa con una función que se llama a sí misma
> sin fin en el modo gráficas ni al guardar una gráfica cortada por el borde de la ventana, y los
> colores con transparencia no salen más oscuros en los SVG.
>
> **0.4.1** (26-12-2026): arreglos. **Las tablas y las sumas con condiciones podían dar un
> resultado falso sin avisar**: `sum(if mod(k, 2) = 0 then k else -k, k, 1, 4)` daba −10 y es 2.
> Pasaba en `makelist`, `sum` y `product` cuando el cuerpo llevaba `if` con una igualdad, `gcd`,
> `length`, `coeff`, elementos de una lista y parecidos. Ahora se calcula cada término, y si la
> suma no tiene fórmula, se queda sin hacer. Si usaste algo así en la 0.4.0 o antes, repite la cuenta.
> También `rest(lista, n)` quita ya los `n` primeros (antes, siempre uno). Además: recorrer
> listas de miles de datos es mucho más rápido, `cabs` no pierde cifras con polinomios de grado
> alto, `at(taylor(…), x = 1)` da el valor, funciones nuevas `cons` y `endcons`, los puntos
> pequeños de las gráficas se ven bien y el panel de variables enseña las funciones como las
> escribiste.

<p align="center"><img src="docs/img/galeria-0.4.png" width="100%" alt="Imagen de un agujero negro con su disco, un nudo en 3D, el giroide, rayos de luz sobre el espacio curvado, una función compleja en colores, la superficie de Clebsch y dos ondas que se cruzan, todo dibujado con Integra"></p>

Todo lo de la imagen sale de dos cuadernos: [la imagen de un agujero negro](ejemplos/16_agujero_negro.integra),
calculada a partir de las ecuaciones de Einstein, y una [galería](ejemplos/17_galeria_visual.integra).

### La revista

<p align="center"><a href="https://github.com/SifG22-Team/Integra/releases/download/v0.4.0/Integra-0.4.0-revista.pdf"><img src="docs/img/revista-0.4.png" width="100%" alt="Cinco páginas de la revista: la portada con el agujero negro, la función zeta en colores, orbitales del átomo de hidrógeno, el giroide y las figuras de Chladni"></a></p>

**[Todo esto cabe en un cuaderno](https://github.com/SifG22-Team/Integra/releases/download/v0.4.0/Integra-0.4.0-revista.pdf)** (PDF, 48 páginas, 34 MB):
relatividad, fractales, átomos, nudos, caos y sumas imposibles, con la celda de Integra que hace
cada imagen. Los [17 cuadernos](https://github.com/SifG22-Team/Integra/releases/download/v0.4.0/Integra-0.4.0-revista-cuadernos.zip) van aparte, para abrirlos y
cambiarlos.

### Todo lo nuevo

- **Integra es de código abierto**, con licencia GPL-3.0. Todo el motor y todo el programa están
  en este repositorio: se pueden leer, compilar, cambiar y compartir.
- **Relatividad y geometría**: símbolos de Christoffel, tensores de Riemann, Ricci y Einstein,
  invariante de Kretschmann, geodésicas, formas fundamentales y curvaturas de una superficie.
- **Mecánica analítica**: ecuaciones de Euler-Lagrange, cantidades conservadas, hamiltoniano y
  corchetes de Poisson.
- **Ecuaciones**: sistemas de ecuaciones diferenciales (`desolve`), soluciones en serie, Airy,
  Hermite, Riccati y Clairaut; calor, ondas y Laplace en un rectángulo (`calor`, `ondas`, `dirichlet`).
- **Álgebra y sumas**: bases de Gröbner, eliminación de variables, forma de Jordan, y los
  algoritmos de Gosper y Zeilberger.
- **Más integrales, límites y transformadas**: funciones elípticas de Jacobi, Bessel, polilogaritmos,
  transformada de Fourier, residuos en singularidades esenciales y ζ en los enteros negativos.
- **Gráficas nuevas**: funciones complejas en colores (`plano_complejo`), superficies implícitas en
  3D (`implicita3d`), mapas de calor (`densidad`), varias figuras juntas (`superponer`) y estilos
  (`estilo`): colores, grosores, degradados, transparencias y tubos.
- **PDF mejores**: el 3D sale liso y con luz, sin costuras, y los mapas de color como imagen.
- **Más rápido con fórmulas enormes**: las partes repetidas de una función se calculan una sola
  vez al dibujarla, y `assume(…)` ya no frena las cuentas. El cuaderno del agujero negro pasó de
  unos 15 segundos a 1 durante el desarrollo, con la misma imagen.
- **Arreglos**: `x(t)` ya no se lee como un producto, límites con exponenciales que dominan,
  residuos que daban 0 sin serlo, y las gráficas guardadas con `$` ya no se enseñan solas.

## Novedades de la 0.3.1

- **Diseño nuevo, más limpio**: página blanca, barra de herramientas plana en una sola fila,
  celdas sin recuadro (la activa se marca con una raya de color) y paleta sin cajas. El color
  queda para lo importante: «Calcular» y la celda en la que estás. En claro y en oscuro.
- **Iconos nuevos**: todos redibujados con trazo fino y esquinas redondeadas.
- **Modo gráficas renovado**: cada función en su tarjeta, ejemplos para empezar con un clic,
  deslizadores a todo lo ancho, **el punto de la curva bajo el ratón con sus coordenadas**,
  ejes con flecha y botones sobre el lienzo para acercar, alejar y encuadrar.

## Novedades de la 0.3.0

- **Modo gráficas completo**: polinomio de Taylor dibujado (`taylor(f, a, n)` con deslizadores),
  **arrastrar puntos directamente en el lienzo** (literales, ligados a parámetros y punto de
  tangencia/Taylor), rótulos con el nombre junto a cada función definida, ajuste de deslizadores
  con la rueda del ratón, clic sobre puntos notables para copiar/fijar/llevar al cuaderno y
  **exportación a SVG vectorial** (en el modo gráficas y en cualquier gráfica 2D o 3D del cuaderno).
- **Motor ampliado a nivel universitario y experto**: integrales definidas fiables (primitivas de
  radicales cuadráticos sin saltos y contraste numérico automático), integrales clásicas por
  residuos en el círculo unidad y tablas (`xᵖ·lnⁿx`, `sen³x/x³`, `x/senh x`, `√tan x`,
  `1/(x⁸ + 1)`…), análisis complejo (`residuo`, `polos`, `serie_laurent`, Jordan), cálculo
  multivariable (`integral_doble`, `integral_triple`, multiplicadores de Lagrange, planos
  tangentes, integrales de línea y superficie), optimización (`linprog`/Simplex exacto y
  `minimizar`/Nelder-Mead), recurrencias (`rsolve`), polinomios ortogonales, `digamma`,
  distribuciones de probabilidad, más EDO (Riccati, orden 3–4, Bessel/Legendre), Laplace y
  `expm`/`mat_pow_sym` para matrices no diagonalizables.
- **Más compatibilidad con cuadernos de Maxima y arreglos**: `numer: true` global, `ratprint`,
  `display2d`, arrays sin declarar (`a[i]: valor`, `listarray`, `arrayinfo`), `printf`,
  `assume`/`facts`/`forget` (en `abs`, `sqrt(x²)`, `signum`, `is` e `if`), llamada directa a
  lambdas (`lambda([x], x^2)(3)`), hiperbólicas en `trigsimp`, `allroots` limpio (`±i`),
  `integrate(atan(x)/x^2, x)` y `limit((x^2/2)^(x^e), x, 0) = 1`.

### En versiones anteriores (0.2.0 y 0.2.1)

> **0.2.1** (10-12-2026): arreglos. `find_root` ya no da un número que no es raíz con
> funciones muy curvadas; las funciones recursivas dentro de `makelist`, `sum` y `product` se
> calculan del todo; las series de Taylor guardadas en una variable se pueden dibujar; y en los
> textos, `sqrt(5)` sale con su signo de raíz.

- **Instalador**: `Integra-instalador-x64.exe` lo instala para tu usuario (sin administrador),
  con acceso en el menú Inicio y en el escritorio, abre los `.integra` con doble clic y se
  quita desde *Configuración → Aplicaciones*. La versión portable sigue estando.
- **Ecuaciones diferenciales** (`ode2`, `ic1`, `ic2`, sistemas con `rk`) y **transformadas de
  Laplace** (`laplace`, `ilt`), con escalones e impulsos.
- **Paso a paso** (`pasos(...)`) para derivadas, integrales y límites.
- **3D de verdad**: superficies paramétricas (botella de Klein, conchas), curvas y trayectorias
  en 3D (el atractor de Lorenz), **campos de direcciones** (`plotdf`) y **curvas de nivel**
  (`contour_plot`), con colores según la altura.
- **Funciones especiales** (`erf`, `Si`, `Ci`, `Ei`, `li`, Fresnel, `zeta`), `expm`, `lu`,
  `qr`, `nullspace`, cálculo vectorial, ajuste por mínimos cuadrados y estadística.
- **Límites y series con series de potencias**: `(1 + 1/n)ⁿ` y compañía salen exactos y al
  momento (antes, segundos o nada).
- Más primitivas (polinomio por exponencial por seno, potencias de seno y coseno con
  denominador, ángulos dobles) y gráficas mucho más rápidas.
- Arreglos: raíces impares de números negativos en gráficas y métodos numéricos, límites de
  `floor` y `signum` en el paso a paso, Laplace con escalones antes de t = 0, `Ei` con todas
  sus cifras, curvas de nivel de funciones grandes y más.

## Descargar

| Tu equipo | Instalador (recomendado) | Portable (sin instalar) |
|---|---|---|
| La mayoría de los PC (Intel o AMD) | [**Integra-instalador-x64.exe**](https://github.com/SifG22-Team/Integra/releases/latest/download/Integra-instalador-x64.exe) | [Integra-x64.exe](https://github.com/SifG22-Team/Integra/releases/latest/download/Integra-x64.exe) |
| Equipos con procesador ARM (Snapdragon…) | [**Integra-instalador-arm64.exe**](https://github.com/SifG22-Team/Integra/releases/latest/download/Integra-instalador-arm64.exe) | [Integra-arm64.exe](https://github.com/SifG22-Team/Integra/releases/latest/download/Integra-arm64.exe) |

1. Descarga el de tu equipo (los enlaces bajan siempre la [última versión](https://github.com/SifG22-Team/Integra/releases/latest)).
   Si no sabes cuál es: *Configuración → Sistema → Información → Tipo de sistema*.
2. **Instalador**: ábrelo y pulsa *Instalar*. Se instala solo para tu usuario, sin pedir
   permisos de administrador, con acceso en el menú Inicio (y en el escritorio, si quieres);
   los `.integra` se abren con doble clic y se desinstala desde *Configuración → Aplicaciones*.
   **Portable**: ábrelo y ya está; desde *Ayuda → Instalar en este equipo…* se puede instalar
   después. En los dos casos no hace falta nada más (ni Maxima, ni Python, ni las bibliotecas
   de Visual C++).
3. El programa aún no está firmado: la primera vez Windows puede avisar. Pulsa
   *Más información → Ejecutar de todas formas*.

Funciona en Windows 10 y 11.

**Se actualiza sola.** Al abrirse, Integra mira si hay una versión nueva, la baja, la comprueba
y avisa con una franja discreta; se instala cuando tú lo aceptas y puedes seguir trabajando.
Solo consulta github.com y no envía ningún dato. Se quita en *Preferencias*, y se puede
buscar a mano en *Ayuda → Buscar actualizaciones*.

<p align="center"><img src="docs/img/aviso-de-actualizacion.png" width="760" alt="El aviso de versión nueva, encima del cuaderno"></p>

## Qué hace

<table>
<tr>
<td width="50%" valign="top">

### Cálculo como en la pizarra

- Derivadas, primitivas (partes, cambio de variable, fracciones simples y bicuadráticas,
  trigonométricas, raíces, funciones especiales `erf`, `erfc`, `erfi`, `Si`, `Ci`, `Ei`, `li`,
  Fresnel…), integrales definidas e impropias, y **resolución paso a paso** (`pasos(...)`).
- Límites con L'Hôpital, laterales y «no existe» cuando toca; series, Taylor, **Fourier**
  (`fourier`) y **transformadas de Laplace** (`laplace`, `ilt`).
- Ecuaciones, sistemas y **ecuaciones diferenciales** (`ode2`, `ic1`, `ic2` y Runge-Kutta `rk`).
  Matrices, determinantes, inversas, autovalores, `expm`, `lu`, `qr`, `nullspace`, jacobianos,
  hessianos y **cálculo vectorial** (`grad`, `div`, `curl`, `laplacian`, `cross`, `norm`).
- Métodos numéricos y datos: bisección, Newton, Lagrange, splines, trapecio, Simpson, **ajuste por
  mínimos cuadrados** (`polyfit`) y estadística (`mean`, `median`, `variance`, `std`). Decimales
  con las cifras que quieras.

</td>
<td width="50%" valign="top">

### Pensado para no pelearse con él

- Se escribe como se dice: `2x`, `sen(x)`, `integrar`, sin punto y coma.
- Vista previa de la fórmula mientras escribes y autocompletado que explica cada función.
- Errores en español: «falta cerrar con «)»», «¿Querías decir integrate?».
- Asistentes que piden los datos y enseñan la fórmula antes de calcular; referencia con
  297 funciones y su ejemplo (F1).
- Tema claro u oscuro, buscar y reemplazar, deshacer y guardado automático.

</td>
</tr>
</table>

### Gráficas que se tocan

Las gráficas van dentro del cuaderno: se arrastran, se acercan con la rueda y enseñan el valor
de cada función al pasar el ratón. Incluye **campos de direcciones** (`plotdf`, con trayectorias),
**curvas de nivel** (`contour_plot`), y en **3D** superficies `z = f(x, y)`, superficies
paramétricas, curvas 3D y trayectorias (que se giran y se acercan).

<p align="center"><img src="docs/img/galeria-3d.png" width="100%" alt="Atractor de Lorenz, botella de Klein, concha de nautilus, superficie con montañas, sus curvas de nivel y el retrato de fases de un péndulo, dibujados con Integra"></p>

Cada dibujo es una sola línea (debajo de cada uno). El atractor de Lorenz son 8000 pasos de
Runge-Kutta en 3D; la botella de Klein y la concha, superficies paramétricas; el péndulo, su
campo de direcciones con ocho trayectorias. Todos se giran, se acercan y se mueven con el ratón.

<p align="center"><img src="docs/img/galeria-color.png" width="100%" alt="Serie de Fourier, ondas, superficies 3D y una curva mariposa dibujadas con Integra"></p>

El **modo gráficas** es una calculadora gráfica dentro del programa: una cosa por línea
(`x^2 - 1`, `x^2 + y^2 = 4`, `y < x^2`), deslizadores para los parámetros (con ajuste por rueda),
puntos que se arrastran directamente en el lienzo, y las construcciones de Análisis dibujadas con
su valor: recta tangente, **polinomio de Taylor**, área, rectángulos, trapecios y Simpson. Las
raíces, los máximos, los mínimos y los cortes se marcan solos y se copian con un clic.

<p align="center">
<img src="docs/img/modo-graficas.png" width="49%" alt="Tangente y regla del trapecio en el modo gráficas">
<img src="docs/img/modo-graficas-oscuro.png" width="49%" alt="Modo gráficas en oscuro con puntos notables">
</p>

### Del cuaderno a la entrega

- Exporta a **PDF** (A4 o A3, con índice), a **LaTeX** y las gráficas a **PNG** o **SVG vectorial**.
- **Abre y guarda los cuadernos de Maxima** (`.wxmx`, `.wxm`) y los `.mac`, entendiendo su
  forma de escribir (`f(x):=…`, `block`, `for … do`, `%pi`…).
- Guarda solo y recupera el cuaderno si el ordenador se apaga.

## Para ingeniería y para matemáticas

Dos cuadernos de muestra, que Integra calcula enteros en menos de un segundo.

**Ingeniería**: un oscilador amortiguado
con su envolvente y el instante en que la amplitud baja al 5 %; la serie de Fourier de una
onda cuadrada, con sus coeficientes y el fenómeno de Gibbs a la vista; las corrientes de malla
de un circuito por Kirchhoff; los modos de vibración de tres masas (autovalores exactos); la
temperatura en una placa con dos focos; la ecuación de Kepler y la longitud de un cable.

<p align="center"><img src="docs/img/galeria-ingenieria.png" width="100%" alt="Cuaderno de ingeniería: oscilador, Fourier, circuitos y campo de temperatura"></p>

**Matemáticas**: la integral que
demuestra que 22/7 > π, ζ(4) = π⁴/90, la suma de los cubos, raíces exactas de una ecuación de
cuarto grado, 60 cifras de π, una curva mariposa, un corazón dado por una ecuación implícita
y superficies con su hessiano.

<p align="center"><img src="docs/img/galeria-matematicas.png" width="100%" alt="Cuaderno de matemáticas: curva mariposa, corazón implícito y superficies"></p>

## En cifras

Integra se mide con un banco de **119 problemas de Análisis de primer curso** en siete temas,
los mismos que se dan a **SymPy 1.14**, la biblioteca de cálculo simbólico de Python. Cada
respuesta se comprueba con números, sin fiarse de ninguno de los dos programas.

| | Integra 0.1.1 | SymPy 1.14 |
|---|---|---|
| Problemas resueltos bien | **119 de 119** | **119 de 119** |
| Respuestas incorrectas | **0** | **0** |
| Tiempo por problema (mediana) | **menos de 0,5 ms** | unos 100 ms |
| Los 119 seguidos | **menos de 1 s** | unos 20 s |

<p align="center"><img src="docs/img/grafica-tiempos.png" width="70%" alt="Tiempo por problema por tema, en escala logarítmica"></p>

Para leerlo bien:

- **La 0.4.2 sigue en 119 de 119**, sin ninguna respuesta incorrecta (se repite la prueba en
  cada versión).
- **El 100 % no salió a la primera.** En la primera pasada (versión 0.1.0) Integra resolvió 113
  de 119, sin ninguna respuesta incorrecta: seis las devolvía sin hacer. La 0.1.1 añade al
  motor lo que faltaba y se repitió la prueba sin tocar el corrector.
- Los problemas los eligió el equipo de Integra y son del nivel para el que está hecho el
  programa: no es una comparación general de cálculo simbólico. SymPy hace muchas cosas
  (funciones hipergeométricas, por ejemplo) que Integra no hace.
- Los tiempos cambian de una pasada a otra (la mediana de Integra ha ido de 0,11 a 0,48 ms y
  la de SymPy de 97 a 131 ms); por eso la tabla da lo que se cumple en todas.

Los 119 problemas, resueltos uno a uno y explicados, están en
**[Los-119-problemas-de-Integra.pdf](https://github.com/SifG22-Team/Integra/releases/latest/download/Los-119-problemas-de-Integra.pdf)**
(un PDF hecho con el propio Integra).

Cada versión pasa además **213 tests automáticos** (entre ellos, pruebas de propiedades que
comprueban con números, en expresiones al azar, que simplificar no cambia el valor y que cada
primitiva se deriva en su función) y **202 comprobaciones de interfaz** que escriben y pulsan
como una persona.

## Lo que todavía no hace

- Ecuaciones en derivadas parciales generales: solo calor, ondas y Laplace en los casos clásicos.
- Funciones hipergeométricas generales y muchas integrales que salen con ellas.
- Es solo para Windows: no hay versión para Mac, Linux, móvil ni web.

## Código abierto

El motor (`crates/integra-core`) y el programa (`crates/integra-app`) están escritos en Rust.
Para compilarlo hace falta [Rust](https://rustup.rs) y, en Windows, las herramientas de C++ de
Visual Studio:

```sh
git clone https://github.com/SifG22-Team/Integra
cd Integra
cargo run --release
```

Si encuentras una cuenta mal hecha o quieres añadir algo, mira [CONTRIBUTING.md](CONTRIBUTING.md).

## Autoría

Integra es un programa de **[SifG22](https://www.sifg.net)**.

## Licencia

© 2026 SifG22. Integra es software libre, con licencia [GPL-3.0](LICENSE): se puede usar, estudiar,
cambiar y compartir; quien reparta una versión cambiada tiene que publicar también su código con la
misma licencia. Se ofrece sin ninguna garantía.

El nombre «Integra» y los logotipos de Integra y de SifG22 no entran en la licencia: una versión
cambiada tiene que llevar otro nombre y otro logotipo.
