# Integra: manual y detalles técnicos

Para descargar el programa y verlo en un minuto, mira el [README](../README.md).

Cuaderno de cálculo simbólico escrito en Rust puro (interfaz con [egui](https://github.com/emilk/egui)),
pensado para hacer con comodidad las prácticas de Análisis Matemático:
álgebra, derivadas, integrales, límites, series, ecuaciones, matrices, interpolación y gráficas.
El motor de cálculo es propio (no necesita Maxima instalado) y **abre y guarda los cuadernos
de Maxima** (`.wxmx`, `.wxm`) y los `.mac`, entendiendo su forma de escribir
(`f(x):=…`, `block`, `for … thru … do`, `print`, `wxplot2d([discrete, …])`, `lagrange`,
`cspline`, `%pi`, `%e`…).

## Ejecutar

```
cargo run --release
```

El ejecutable queda en `target\release\integra.exe` (con su icono y su nombre, «Integra»,
incrustados). **Es un solo archivo y no hay nada que instalar**: se puede copiar a otro equipo
con Windows 10 u 11 y funciona tal cual (la biblioteca de C va dentro: no hace falta el «Visual
C++ Redistributable»; las rutas de compilación no quedan escritas en él; ver
`.cargo/config.toml`). Se compila para el procesador del equipo en el que se hace: en un
Windows ARM64 sale un `integra.exe` para ARM64, que no sirve en un PC x64; para ese hay que
compilar con `--target x86_64-pc-windows-msvc`. Se puede abrir un archivo pasándolo como argumento:
`integra.exe practica.wxmx`. Sin ventana: `integra.exe --convertir entrada salida` convierte
entre `.integra`, `.wxmx` y `.wxm` según las extensiones.

## Uso en un minuto

1. Escribe un cálculo en una celda: `integrate(x e^x, x)` y pulsa **Mayús + Intro** (calcula y
   pasa a la celda siguiente) o **Ctrl + Intro** (calcula y se queda).
2. Mientras escribes ves **la fórmula debajo** (vista previa), los colores de la sintaxis y el
   paréntesis que hace pareja. Al escribir dos letras de una función aparece **la lista de
   funciones con lo que hace cada una** (Tab o Intro elige; Ctrl + Espacio la abre a mano), y con
   el cursor dentro de una función se ve su forma de uso: `integrate(expr, x, a, b) — Primitiva…`.
3. Los **errores se explican en español** y señalan el sitio: «falta cerrar con «)»», «No
   conozco la función «integrat». ¿Querías decir «integrate»?».
4. Las **gráficas salen dentro del cuaderno y se pueden mover**: arrastrar, Ctrl + rueda para
   acercar, doble clic para volver; al pasar el ratón se ven las coordenadas y el valor de cada
   función. Las **superficies 3D** (`wxplot3d`) se giran arrastrando. Botón derecho sobre una
   gráfica: **guardarla como imagen PNG o como SVG vectorial**. Una gráfica se ve aunque la orden acabe en `$`
   (`wxplot2d(…)$`).
5. La **paleta** de la izquierda escribe símbolos y plantillas donde está el cursor (∫, d/dx,
   lím, Σ, √, matrices, letras griegas…), en una cuadrícula de botones iguales por grupos que
   se pliegan. Los **asistentes** (menús Cálculo, Álgebra, Ecuaciones, Matrices y Gráficas, y
   la barra de arriba) piden los datos y enseñan la fórmula antes de calcular. Todas las
   opciones de los menús llevan su icono y su atajo.
6. A la derecha, el **índice** (títulos y secciones; pulsa para ir, su triángulo pliega o
   despliega, y la sección en la que estás va resaltada) y las **variables y funciones**
   definidas (pulsa para escribirlas; lo que no cabe se lee al pasar el ratón).
7. **F1**: referencia de todas las funciones, buscable, con un ejemplo que se prueba con un
   clic. **Ayuda → Atajos de teclado** los enseña todos, y un cuaderno vacío recuerda los
   cinco más útiles debajo de la celda.
8. Los cálculos van **en segundo plano**: la ventana nunca se queda congelada; mientras uno
   tarda se ve «Calculando…», lo que pidas después espera en cola, y **■ Parar** (en la celda o
   abajo) lo detiene.
9. **Buscar y reemplazar** (Ctrl+F / Ctrl+H, o la lupa de la barra) en todas las celdas: una
   franja encima del cuaderno resalta todas las apariciones y, en amarillo, la actual; Intro o
   F3 pasan a la siguiente (Mayús, a la anterior), «Aa» distingue mayúsculas y tildes (si no,
   «funcion» encuentra «Función»), «Reemplazar» y «Todo» se deshacen con Ctrl+Z, y Esc la
   cierra dejando seleccionada la aparición en su celda.
10. **Plegar secciones**: el triángulo a la izquierda de un título, sección o
    subsección (o **Alt+←**) oculta lo que tiene debajo hasta el siguiente título de su nivel, y
    debajo queda el aviso «n celdas plegadas» (dice también si alguna dio error); el aviso, el
    triángulo o **Alt+→** lo despliegan. Alt+← en una celda cualquiera pliega la sección en la
    que está, y otra vez, la de fuera. **Ver → Plegar todas las secciones** deja a la vista el
    guion de la práctica (los títulos y las secciones) y **Desplegar todo** lo abre. Una sección
    plegada se mueve (Alt+↑/↓, por encima o por debajo de la de su nivel), se duplica y se borra
    entera (Ctrl+Z la recupera); ↑ / ↓ saltan lo plegado; ir a algo que está plegado (buscar,
    el índice) lo despliega; «Calcular todo» calcula también lo plegado. Lo plegado se guarda en
    el `.integra` y en los `.wxmx` y `.wxm` (con la marca de plegado de ese formato: un cuaderno
    que venía plegado se abre plegado, y al revés).
11. **Texto con formato** en las celdas de texto, como un Markdown sencillo: `**negrita**`,
    `*cursiva*` (o `_cursiva_`), `` `código` ``, fórmulas entre `$…$` escritas como en una celda
    de cálculo (`$x^2 + 1$`, `$integrate(f(x), x, a, b)$`), listas con «- » o «1. » (con dos
    espacios delante, una lista dentro de otra) y `$$…$$` solo en una línea para una fórmula
    centrada. Cuando no estás escribiendo en la celda se ve con su formato (las fórmulas en 2D);
    al pulsarla se ve tal cual, coloreada, y **Ctrl+B** / **Ctrl+I** ponen o quitan la negrita
    y la cursiva de lo seleccionado. Sale igual en el PDF y con `\textbf`, `\emph`, listas y
    fórmulas en LaTeX. Un `*` o un `_` entre letras o números (`2*3*4`, `x_1`) y un `$` con un
    espacio detrás (`5$`) se quedan como están; `\*` y `\$` escriben el signo.
12. **Modo gráficas**, una calculadora gráfica (selector «Cuaderno | Gráficas» arriba a la
    derecha, **Ctrl+G** o Ver → Modo gráficas). A la izquierda se escribe una cosa por línea,
    como en las celdas: `x^2 - 1`, `y = 2x + b`, `f(x) := x^3 - x` (o `f(x) = …`), `f(x) + 1`,
    `x^2 + y^2 = 4`, `x = 3`, un punto `(1, 2)`, puntos `[[0, 0], [1, 1]]`, una curva
    paramétrica `[cos(t), sin(t)]` (con su intervalo: `[t, t^2, -2, 2]`), una región
    `y < x^2` o `x^2 + y^2 <= 4` (sombreada), y construcciones de Análisis: `tangente(f, a)`
    (la recta tangente en x = a, con su ecuación y su pendiente), `taylor(f, a, n)` (o
    `taylor(f, x, a, n)`: dibuja la función y su polinomio de Taylor de grado `n` centrado en
    `a`, con su fórmula), `area(f, a, b)` (sombreada, con el valor de la integral) y las reglas
    de integración numérica de la práctica 4 dibujadas, `rectangulos(f, a, b, n)` (punto medio),
    `trapecios(f, a, b, n)` y `simpson(f, a, b, n)`, con el valor aproximado, la integral y el
    error. «Qué se puede escribir» tiene ejemplos que se añaden con un clic, y la línea para
    escribir va arriba, siempre a la vista. Cada línea tiene su color (pulsarlo la oculta) y, si
    algo no se entiende, el error debajo; las funciones definidas con nombre (`f(x) := …`) llevan
    su rótulo junto a la curva. Los **nombres sueltos** (`a`, `b`, `m`…) son **parámetros con
    deslizador** (con su intervalo, ajuste con la rueda del ratón —Mayús para paso fino— y ▶
    para moverlo solo); `a = 3` da el valor de partida. El lienzo se mueve arrastrando y se
    acerca con la rueda (o con los botones de abajo a la derecha: acercar, alejar y encuadrar);
    doble clic vuelve a la vista de partida. Al pasar el ratón cerca de una función se marca el
    punto de la curva con sus coordenadas. Con «Puntos notables» se marcan
    las raíces, los máximos y mínimos, el corte con el eje y y los cortes entre funciones; al
    pasar el ratón por uno dice qué es y sus coordenadas, **un clic las copia**, y con el botón
    derecho se puede copiar, fijar como punto en la gráfica o llevar al cuaderno. «Encuadrar»
    ajusta la vista, «1:1» pone la misma escala en los dos ejes, «Al cuaderno» deja la gráfica en
    una celda nueva (con `plot2d`, los parámetros con su valor) y, al revés, el botón derecho
    sobre una gráfica del cuaderno tiene «Abrir en el modo gráficas». Los **puntos** (`(2, 3)`,
    `(a, b)`, `(a, f(a))`) y el punto de contacto de `tangente(f, a)` o `taylor(f, a, n)` (cuando
    `a` es un parámetro) se pueden **arrastrar directamente en el lienzo** para mover sus
    coordenadas o sus deslizadores. Con el botón derecho en el lienzo se guarda como **PNG** o
    como **SVG vectorial**. Lo escrito, los parámetros y la vista se guardan en el `.integra`.

13. **Potencias como x²**: lo que tecleas como `x^2` se ve en la celda con el exponente arriba
    (también `x^n`, `x^-1`, `x^(n+1)`), sin cambiar lo escrito; al poner el cursor en la potencia
    vuelve a verse el `^` para corregirla. También en las líneas del modo gráficas, en el panel
    de variables y en las leyendas (`x^3 + 4*x` → x³ + 4·x). Se quita en Preferencias →
    «Potencias como x² (en lugar de x^2)» y todo se ve como se teclea.
14. La **barra de estado** dice cuántas celdas y resultados hay, cuántas celdas tienen error
    (púlsalo para ir a la siguiente) y si hay cambios sin guardar (púlsalo para guardar). En el
    **modo gráficas** la barra de herramientas cambia a sus botones: Encuadrar, 1:1, Inicio,
    Puntos notables, Al cuaderno e Imagen.

Atajos: Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Mayús+S, Ctrl+, (Preferencias), **Ctrl+R** calcula todo desde el principio,
Ctrl+F / Ctrl+H buscar y reemplazar, Ctrl+Inicio / Ctrl+Fin primera y última celda,
Alt+Intro celda nueva, Alt+↑/↓ mueve la celda, Alt+← / Alt+→ pliega y despliega, Ctrl+1…5 cambia el tipo (cálculo, texto,
título, sección, subsección), Ctrl + / Ctrl − tamaño de todo. **Ctrl+Z / Ctrl+Y** deshacen y
rehacen las operaciones con celdas (borrar, mover, duplicar, añadir, cambiar el tipo, reemplazar; mientras
escribes, Ctrl+Z deshace lo escrito), y ↑ / ↓ pasan de una celda a la de arriba o la de abajo.

**Archivo → Recientes** tiene los 8 últimos cuadernos abiertos o guardados, y la ventana se
abre como se cerró (maximizada, o con su tamaño y su sitio; en `%APPDATA%\Integra\ventana.json`).

Cada celda tiene su barrita (calcular, subir, bajar, duplicar, borrar) sobre el borde de arriba,
y cada resultado un botón de copiar al pasar el ratón. Con **un clic en un resultado** queda
elegido (con fondo de color): **Ctrl+C** lo copia como texto, **Ctrl+Mayús+C** como LaTeX, y
Esc o escribir en cualquier celda lo sueltan (con el botón derecho, también para Maxima). El tema se elige en Ver → Tema o con el
botón del sol/luna: **claro, oscuro o como Windows** (también la barra de título), y se recuerda.
El primer botón de la barra pliega la paleta.

**Preferencias** (Archivo o Ver → Preferencias…, **Ctrl+,** o el engranaje de la barra): tema,
tamaño de las fórmulas y del texto que escribes, notación española (sen, tg, arcsen), vista
previa mientras se escribe, potencias como x² o como x^2, paleta e índice; guardar solos los `.integra` y cada cuántos segundos,
y la carpeta de las copias de recuperación («Cambiar…», «Abrir la carpeta», «La de siempre»);
el tiempo máximo de un cálculo antes de pararse solo (60 s si no se cambia). «Valores de
fábrica» lo deja todo como al instalar. En pantallas pequeñas los apartados se desplazan y los
botones de abajo quedan a la vista.

### Escribir más cómodo que en Maxima

Integra acepta la sintaxis de Maxima tal cual y además:

- multiplicación implícita: `2x`, `3(x+1)`, `(x+1)(x-1)`, `x y`;
- `pi`, `e`, `i`, `inf` (y `π`, `∞`, `√`, `²`, `³`, `·`, `≤`, `≠`, `|x|`);
- un salto de línea separa órdenes (no hace falta `;`), salvo dentro de paréntesis o si la
  línea siguiente empieza por un operador; una celda que acaba en `;` o `$` se lee como Maxima;
- nombres en español: `derivar`, `integrar`, `limite`, `resolver`, `factorizar`,
  `desarrollar`, `simplificar`, `sustituir`, `decimal`, `matriz`, `determinante`, `inversa`,
  `dibujar`, `sen`, `tg`, `arcsen`, `ln`…;
- `f(x) = x^2` escrito solo en una celda se toma como definición (con un aviso).

Al guardar como `.wxmx` o `.wxm` se traduce a Maxima (`2x` → `2*x`, `pi` → `%pi`, `sen` →
`sin`, `plot(f, x, a, b)` → `wxplot2d(f, [x, a, b])`…). Las celdas que vinieron de un cuaderno de
Maxima y no se han tocado se guardan tal cual.

### Archivos

- **`.integra`**: el formato propio (JSON legible con las celdas). Al abrirlo se calcula
  entero (no se guardan los resultados, así nunca están desfasados).
- **`.wxmx`** y **`.wxm`** (cuadernos de Maxima, en zip y en texto) y **`.mac`** (Maxima): se abren
  igual y se calculan al abrirlos. Las celdas de imagen de un `.wxmx` quedan como una nota de
  texto.
- **Archivo → Asociar los archivos .integra con Integra** (o `integra.exe --registrar`): el
  doble clic en un `.integra` lo abre con Integra y el Explorador le pone su icono de cuaderno;
  además «Abrir con» ofrece Integra para los `.wxmx` y `.wxm` (sin quitárselos al programa
  que ya los abra).
  Solo afecta al usuario actual (claves de `HKCU\Software\Classes`).
- **Exportar a PDF** (Archivo, **Ctrl+P**): todo el cuaderno, con la cabecera «SifG22 |
  Integra», el título y «Hoja n de m»; los textos, cada cálculo en su recuadro y los
  resultados como dibujo vectorial (fórmulas y gráficas 2D y 3D tal como se ven, también con
  el zoom o el giro que tengan). Antes de elegir el archivo, una ventanita: papel A4 o A3,
  hoja vertical o apaisada, con o sin lo que se escribe en las celdas de cálculo (sin ello,
  solo textos y resultados, como para entregar), índice al principio con los títulos y
  secciones y la hoja de cada uno, y «Abrir el PDF al terminar»; se recuerda para la próxima
  vez. Sin ventana: `integra.exe cuaderno.integra --pdf salida.pdf`.
- **Autoguardado**: mientras haya cambios sin guardar, cada 20 s (se cambia en Preferencias) se escribe una copia de
  recuperación (`%APPDATA%\Integra\recuperacion`); si Integra o el ordenador se cierran de
  golpe, al volver a abrirlo aparece «Integra se cerró sin guardar… [Recuperarlo]». Si el
  cuaderno ya tiene nombre `.integra`, además se guarda solo en su archivo (Archivo → Guardar
  automáticamente, activado de serie).
- **Exportar a LaTeX** (Archivo): títulos como secciones, el texto, cada cálculo y su resultado.
- Botón derecho sobre un resultado: copiar como texto, como LaTeX o en sintaxis de Maxima, o
  usarlo en una celda nueva (`%o5`).

## Qué sabe hacer

| Tema | Órdenes |
|---|---|
| Cálculo | `diff`, `integrate` (primitivas: tabla, cambio de variable, por partes, racionales con fracciones simples, potencias de seno y coseno, √(ax² + bx + c) y su inversa, sec, csc, sec² y csc², gaussiana con `erf`, cambios u = ax + b para polinomio por raíz y u = x² cuando f(x)/x solo depende de x²; definidas e impropias, también con un polo en un extremo o dentro, avisando si divergen; la de Dirichlet ∫₀^∞ sen(ax)/x; si no hay primitiva, valor aproximado si converge), `limit` (L'Hôpital, ∞ − ∞, 0·∞, 1^∞ también como aⁿ/bⁿ, laterales, la exponencial que manda en sumas como (2ⁿ + 3ⁿ)^(1/n), criterio del cociente para sucesiones con factoriales como n!/nⁿ, acotada por algo que tiende a 0 como x·sen(1/x), y «no existe» si oscila como sen(1/x) o (−1)ⁿ), `taylor`, `sum` (finitas, polinómicas con fórmula, geométricas; series telescópicas por fracciones simples, ζ(2), ζ(4)…, P(k)·rᵏ, rᵏ/k como Σ (−1)ᵏ/k = −ln 2 y rᵏ/k! como Σ xᵏ/k! = eˣ; las de término como 1/k divergen), `product`, `jacobian`, `hessian`, `newton` (de `load(newton1)`) |
| Álgebra | `expand`, `factor` (polinomios sobre los racionales, varias variables, enteros en primos), `simplify`, `ratsimp`, `together`, `partfrac`, `subst`, `at`, `ev`, `trigsimp` (trigonométricas e hiperbólicas), `trigexpand`, `trigreduce` (sen² x = (1 − cos 2x)/2), `radcan`, `logcontract`, `rat`, `coeff`, `hipow`, `lopow`, `gcd`, `lcm`, `divide`, complejos (`rectform`, `polarform`, `realpart`, `imagpart`, `abs`/`cabs`, `carg`, `conjugate`; e^(iπ) = −1); `(n + 1)!/n!` se simplifica a `n + 1` |
| Ecuaciones | `solve` (polinómicas con fórmula y raíces racionales, bicuadradas, con parámetros, exponenciales, logarítmicas, trigonométricas, con raíces, fracciones; sistemas lineales y no lineales por sustitución; si no hay forma exacta, raíces aproximadas), `find_root`, `allroots`, `realroots` |
| Matrices | `matrix`, `.` y `*` (producto), `A^^n` (potencia, también `A^^-1`), `A^-1`, `determinant`, `invert`, `transpose`, `rank`, `echelon`, `eigenvalues`, `eigenvectors`, `charpoly`, `ident`, `zeromatrix`, `trace`, `row`, `col`, `jacobian`, `hessian` |
| Interpolación | `lagrange`, `cspline` (spline cúbico natural, exacto con datos simbólicos), `linearinterpol` (como el paquete `interpol` de Maxima; `load(interpol)` no hace falta pero no molesta) |
| Integración numérica | `romberg`, `quad_qags`, `float(integrate(…))` |
| Gráficas | `plot`/`wxplot2d`/`plot2d` (varias funciones, `[discrete, puntos]`, `['parametric, x(t), y(t), [t, a, b]]`, `[style, lines, [points…]]`, `[y, a, b]`, `[legend, false]`), `parametric`, `implicit`, `points`, `plot3d`/`wxplot3d` (superficies que se giran con el ratón) |
| Programación | `f(x) := …`, `l[i]: valor`, `A[i, j]: valor` y arrays asociativos sin declarar (`a[i]: valor`, `listarray`, `arrayinfo`), `concat`, `printf`, `assume`/`facts`/`forget`/`is`, `numer: true` global (`ratprint`, `display2d`, `keepfloat`), `block([locales], …)`, `for i: a thru b step s do …`, `for i: 0 while … do …`, `for x in lista do …`, `while … do …`, `if … then … elseif … else …` (si la condición depende de una variable sin valor, queda como función a trozos, que se dibuja y se ve con una llave), `print`, `return`, `break`, `lambda` (también llamada directa `lambda([x], x^2)(3)`), `map`, `apply`, `makelist`, `append`, `cons` y `endcons` (añadir al principio o al final), listas e índices `l[i]`, `A[i, j]` |
| Números | enteros y fracciones exactos de cualquier tamaño (`100!`), decimales con 16 cifras como Maxima, `float`, **`bfloat` y `fpprec`** (decimales con tantas cifras como se quiera: `fpprec: 100$ bfloat(%pi)` da 100 cifras exactas de π), `primep`, `next_prime`, `divisors`, `ifactors`, `binomial`, `mod`, `random` |

### Nivel de máster y doctorado (desde la 0.4.0)

Cada orden está en la ayuda (F1), con un ejemplo que se calcula. Se pueden escribir en español o
con su nombre en inglés.

| Tema | Órdenes |
|---|---|
| Geometría y relatividad | `christoffel`, `tensor_riemann`, `ricci`, `curvatura_escalar`, `einstein`, `kretschmann`, `geodesicas`: la métrica va como matriz o como lista con su diagonal, y después las coordenadas. `primera_forma`, `segunda_forma`, `curvatura_gauss`, `curvatura_media` para superficies |
| Mecánica analítica | `euler_lagrange`, `constantes_movimiento`, `hamiltoniano`, `corchete_poisson`; las velocidades se escriben `'diff(q, t)` |
| Ecuaciones diferenciales | `desolve` (sistemas lineales), `serie_edo` (solución en serie), `ode2` con Airy, Bessel, Hermite, Legendre, Riccati y Clairaut |
| Derivadas parciales | `calor`, `ondas`, `dalembert`, `dirichlet` (series de Fourier con los coeficientes exactos) |
| Álgebra y sumas | `groebner`, `eliminar`, `jordan`, `gosper` (suma indefinida), `zeilberger` (recurrencia de una suma, demostrada), `puntos_criticos` |
| Transformadas y funciones | `transformada_fourier`, `residuo` también en singularidades esenciales, `jacobi_sn`/`cn`/`dn`, `elliptic_f`/`elliptic_ei`, `bessel_j`…, `polylog`, `zeta` |

Si una orden no puede dar un resultado seguro, lo dice: `gosper(1/k, k)` responde que no hay suma
en forma cerrada, y no una aproximación.

### Gráficas con estilo (desde la 0.4.0)

- `densidad(f, [x, a, b], [y, c, d], "fuego")`: mapa de calor. Escalas: `viridis`, `fuego`,
  `mar`, `integra`, `grises`.
- `plano_complejo(f(z), z, x0, x1, y0, y1)`: función compleja en colores; el tono es el argumento,
  los ceros van a negro, los polos a blanco, y cada anillo dobla el módulo.
- `implicita3d(x^2 + y^2 - z^2 = 1, [x, -2, 2], [y, -2, 2], [z, -2, 2])`: superficie implícita.
- `estilo(gráfica, …)`: color (`"naranja"`, `"#e044d8"`), grosor, una escala, `"liso"`,
  `"relleno"`, `"transparente"`, `[opacidad, 0.4]` o `"tubo"` para las curvas en 3D.
- `superponer(g1, g2, …)`: varias gráficas (o listas de gráficas) en la misma figura, con las
  opciones `[title, "…"]`, `[fondo, "negro"]`, `[ejes, false]`, `[leyenda, false]`,
  `[misma_escala]`, `[x, a, b]` e `[y, c, d]`.

Una gráfica guardada con `$` (`g: plot(sin(x), x, 0, 6)$`) no se enseña: queda para usarla después.
En `ejemplos/` hay dos cuadernos hechos con todo esto: la imagen de un agujero negro sacada de las
ecuaciones de Einstein y una galería de funciones complejas y superficies.

Las funciones que se pasan como argumento funcionan como en Maxima
(`Trapecio(f, a, b) := (b-a)*(f(a)+f(b))/2`), y los parámetros se enlazan mientras dura la
llamada (enlace dinámico, como Maxima).

Presentación de libro: polinomios de mayor a menor grado pero `1 − x²`, `x³·cos x` antes que
`cos x·x³`, `sin²(x)`, `ln`, `arctan`, raíces con su signo, fracciones apiladas, funciones a
trozos (`cspline`) con llave, y las expresiones largas se parten en varias líneas. Opción
**Ver → Notación española** para `sen`, `tg`, `arcsen`.

## Prácticas de prueba

El programa no trae cuadernos de ejemplo. Las prácticas de Análisis Matemático 1 (introducción
a Maxima: operaciones, números exactos y aproximados, `bfloat`, cálculo simbólico, gráficas en
2D, paramétricas y 3D, variables y funciones a trozos), 2 (bisección y Newton-Raphson), 3
(Lagrange, splines, el censo y el fenómeno de Runge) y 4 (fórmulas del trapecio y de Simpson
deducidas con `lagrange`, simples y compuestas), escritas como en Maxima, están solo como
prueba de compatibilidad en `crates/integra-core/tests/cuadernos` (`tests/practicas.rs` y el
guion `practicas`). El menú **Numérico** tiene `float`, `bfloat` y las cifras de `fpprec`.

## Estructura

- `crates/integra-core` (sin interfaz, `cargo test -p integra-core`): `num` (racionales de
  tamaño ilimitado), `expr` (árbol y orden canónico), `simplify` (simplificación automática),
  `parse` (lectura, sintaxis de Maxima y cómoda), `eval` (sesión y órdenes), `bigfloat`
  (decimales de precisión arbitraria), `poly` (polinomios, desarrollar, factorizar, fracciones),
  `calculus` (derivadas, primitivas, límites, Taylor, sumas), `definidas` (integrales definidas
  clásicas y residuos en periodo entero), `series` (series de potencias y Laurent), `ode`
  (ecuaciones diferenciales y RK4), `laplace` (transformada de Laplace e inversa), `steps`
  (resolución paso a paso), `analysis` (análisis multivariable, inecuaciones, teoría de números),
  `complex` (residuos, polos, Laurent y forma de Jordan), `optimize` (Simplex y Nelder-Mead),
  `rsolve` (recurrencias lineales), `special` (funciones especiales, distribuciones y polinomios
  ortogonales), `solve`, `matrix`, `interp` (Lagrange y splines), `numeric` (decimales,
  cuadratura, raíces), `plot` (muestreo de curvas), `layout` y `text` (fórmula en 2D, texto,
  LaTeX), `notebook` y `maxima` (formatos `.integra`, `.wxmx`, `.wxm`, `.mac`), `markup` (texto
  con formato), `explore` (modo gráficas: lo que se escribe, los parámetros y los puntos
  notables), `help` (referencia). Desde la 0.4.0: `avanzado` (las órdenes de nivel de máster),
  `geometria` (métricas y curvatura), `groebner`, `mpoly` y `factores` (polinomios en varias
  variables), `sumas` (Gosper, Zeilberger), `edo2` (EDO de segundo orden y sistemas),
  `primitivas` y `definidas2` (más integrales), `especiales` y `complejas` (funciones
  especiales, reales y complejas) y `reloj` (tiempo máximo de cada cuenta).
- `crates/integra-app`: `app` (estado, celdas, cálculo en otro hilo, autoguardado, menús,
  paneles, atajos), `pretty` (potencias como x² al escribir, en paneles y leyendas), `report` y `pdf` (exportar a PDF; el escritor de PDF es el de Voltio,
  ampliado con Times para las fórmulas), `mathview` (dibujo de
  fórmulas), `plotview` (gráficas interactivas), `raster` (escenas 3D punto a punto para los PDF), `explorer` (el modo gráficas), `svg` (exportación
  vectorial de gráficas 2D, 3D y del modo gráficas a SVG), `richtext`
  (texto con formato), `highlight` (colores al escribir), `assist`
  (asistentes, ayuda, «Acerca de»), `theme`, `icon` (iconos de la aplicación y de los
  cuadernos, dibujados en código), `selftest` (autoprueba). `build.rs` incrusta los iconos y la
  información de versión en el ejecutable.

### Autoprueba de la interfaz

`integra.exe --oculto --selftest <guion> --shot captura.png` escribe y pulsa como una persona,
guarda la captura y un informe `captura.txt` con `[OK]`/`[FALLO]` y un `RESULTADO` final.
Guiones: `basico`, `autocompletar`, `paleta`, `asistente`, `maxima` (abre un `.wxmx`, lo
calcula y lo guarda como `.wxm` y `.integra`), `practicas` (los cuadernos de prueba), `errores`, `grafica3d` (superficie
que se gira y se guarda como PNG, y una función a trozos), `parar` (un bucle sin fin que se
para), `pdf` (exporta la práctica 1), `autoguardado` (copia de recuperación, recuperar y
guardado solo), `oscuro` (tema y barra de título), `deshacer` (Ctrl+Z / Ctrl+Y con celdas),
`interfaz` (botones de la celda, variables mientras se calcula, autocompletado, flechas,
paleta, leyenda, símbolos), `buscar` (Ctrl+F, Ctrl+H, reemplazar, deshacer y Esc), `recientes` (Archivo → Recientes,
Ctrl+Inicio y Ctrl+Fin), `plegar` (el triángulo, el aviso, ↑ ↓, Alt+← y Alt+→, mover, borrar y
duplicar una sección plegada, buscar dentro, guardar y abrir en `.integra`, `.wxmx` y `.wxm`),
`copiar` (elegir un resultado con un clic, Ctrl+C, Ctrl+Mayús+C, Esc, el botón de copiar y
pulsar en un hueco de la celda), `formato` (texto con formato: verse pintado, abrirse al pulsar,
Ctrl+B y Ctrl+I, LaTeX y PDF), `graficas` (modo gráficas: lo escrito, deslizadores, puntos
notables, arrastrar, encuadrar, llevarlo al cuaderno y traer una gráfica, guardar y abrir,
Ctrl+G y el selector), `preferencias` (Ctrl+, y el engranaje, el tema, cada cuánto se guarda, el
tiempo máximo de un cálculo que para un bucle sin fin, valores de fábrica), `aspecto` (las pistas del cuaderno vacío, la barra de
herramientas según el modo, la barra de estado con sus singulares y el salto a la celda con error, la ventana de atajos y las
potencias como x²) y `azar` (600 acciones al azar sobre la interfaz, con semilla
`INTEGRA_AZAR=n`, comprobando después de cada una que nada se rompe, que no hay dos diálogos,
que guardar y abrir da el mismo cuaderno, que ningún cálculo se queda colgado y que la celda
activa nunca queda dentro de una sección plegada).
`bash herramientas/autopruebas.sh <integra.exe> <carpeta>` los pasa todos, ocultos.
`menu`, `calculando`, `recuperar`, `elegido`, `editar_texto`, `ver_graficas` y
`ver_construcciones` no comprueban nada: dejan en la captura un menú abierto, un cálculo en
marcha, la franja de recuperación, un resultado elegido, una celda de texto con formato mientras
se escribe, el modo gráficas con el ratón sobre un punto notable y una tangente, unos trapecios
y una región, para revisarlos a ojo.
Los cuadernos de prueba se buscan al usarlos (en `crates/integra-core/tests/cuadernos`, subiendo
desde la carpeta de trabajo o la del ejecutable, o en la carpeta de `INTEGRA_CUADERNOS`): lanza
las autopruebas desde la carpeta del proyecto.
`integra.exe --icono hoja.png` dibuja el logotipo en todos sus tamaños y `--abrir iconos`
enseña los iconos de los botones.

Además del motor hay dos pruebas que buscan fallos solas: `tests/azar.rs` (miles de celdas al
azar, bien y mal escritas: nada puede cerrar el programa ni tardar; semilla con
`INTEGRA_AZAR=n`, cantidad con `INTEGRA_AZAR_N`) y `tests/propiedades.rs` (comprueba con
números, en expresiones al azar, que `expand`, `factor`, `ratsimp` y `simplify` no cambian el
valor, que la derivada de cada primitiva es la función y que las soluciones de `solve` cumplen
la ecuación; semilla con `INTEGRA_SEMILLA=n`). Con `--oculto` la
ventana se abre fuera de la pantalla y sin botón en la barra de tareas. Para revisar la
interfaz: `--tam 1280x720`, `--escala 1.5`, `--dark`, `--prueba practica2` (abre un cuaderno de
prueba: `practica1` a `practica4` o `primeros_pasos`), `--ir n` (baja hasta la celda n) y `--abrir
ayuda,acerca,atajos,integrar,matriz,grafica,resolver,guardar,iconos,buscar,indice` (`indice` abre el
panel del índice, que solo sale con 900 puntos de ancho o más: con `--tam 1280x720`, usa `--escala 1`). `herramientas\mosaico.py` junta
capturas en una sola imagen reducida y `herramientas\recorte.py` recorta un trozo de una.

## Banco de problemas

Un guion aparte (que no va en el repositorio público) da 119 problemas de Análisis de primer curso (derivadas, primitivas,
integrales definidas, límites, series, Taylor y ecuaciones) al motor de Integra y a SymPy y
comprueba cada respuesta con números, sin fiarse de ninguno de los dos; escribe
`resultados.csv` y `resumen.txt`. El motor se usa sin ventana con el ejemplo `banco`
(`cargo build --release --offline -p integra-core --example banco`). 

## Instalador (desde la 0.2.0)

El instalador es el mismo `integra.exe` (`setup.rs`): si el archivo se llama con «instalador» o
«setup» (se publica como `Integra-instalador-x64.exe`) o se abre con `--instalar`, enseña una
ventana para instalarlo. Instala solo para el usuario, sin administrador, en
`%LOCALAPPDATA%\Programs\Integra\integra.exe`; crea el acceso del menú Inicio (y, si se quiere,
el del escritorio, con PowerShell y `WScript.Shell`), asocia los `.integra` si se quiere y se da
de alta en «Aplicaciones instaladas» (`HKCU\…\Uninstall\Integra`). Si ya había uno (abierto o
no), se aparta como `integra.exe.viejo`, como al actualizarse.

- `--instalar --sin-ventana [--sin-escritorio] [--sin-asociar]`: instala de una vez.
- `--desinstalar [--silencioso]`: lo quita todo (accesos, asociación, la entrada y los archivos
  del programa, por su nombre); los cuadernos y las preferencias (`%APPDATA%\Integra`) se quedan.
- Desde la versión portable: *Ayuda → Instalar en este equipo…*.
- Al actualizarse solo, si es el instalado, la versión de «Aplicaciones instaladas» se pone al día.
- `INTEGRA_SIMULAR_INSTALACION=<carpeta>`: instala dentro de esa carpeta y apunta en
  `registro.txt` lo que escribiría en el registro, sin escribirlo. Así se prueba (con `--shot`,
  además, pulsa «Instalar» solo y captura la pantalla final).


Al abrirse (si está marcado en Preferencias → Actualizaciones) y desde Ayuda → Buscar
actualizaciones, Integra lee `latest.json` de la última versión publicada en GitHub. Si es
posterior a la que se está usando, baja el ejecutable de ese procesador al lado del actual,
comprueba su SHA-256 y avisa con una franja encima del cuaderno. «Actualizar» renombra el
ejecutable en uso a `integra.exe.viejo`, pone el nuevo en su sitio y ofrece reiniciar (con el
cuaderno abierto, y preguntando antes si hay cambios sin guardar); el viejo se borra la
siguiente vez que se abre. «Ahora no» deja el aviso para el día siguiente. Sin ventana:
`integra.exe --actualizar`. Para bajar y comprobar se usan `curl.exe` y `certutil.exe` de
Windows: el programa no lleva cliente de red, solo consulta github.com y no envía datos. La
variable de entorno `INTEGRA_NO_UPDATE=1` lo desactiva. El código está en
`crates/integra-app/src/update.rs`, y el guion de autoprueba `actualizar` lo prueba sin salir
a la red.

## Reglas del proyecto

Implementación independiente: el comportamiento se toma de la documentación pública de Maxima
y de los libros de cálculo. No se copia código, textos ni gráficos de Maxima ni de sus
interfaces; el formato `.integra` es propio, y los `.wxm`/`.wxmx` se leen y escriben según su estructura
pública.

## Autoría

Integra es un programa de **SifG22** (<https://www.sifg.net>).

## Licencia

[GPL-3.0](../LICENSE). El nombre «Integra» y los logotipos de Integra y de SifG22 no entran en la
licencia.
