# -*- coding: utf-8 -*-
"""Prepara los archivos de una versión en una carpeta aparte (no en el repositorio):

    python herramientas/version.py <carpeta> <integra-x64.exe> <integra-arm64.exe>

Copia los ejecutables con sus nombres (con versión y fijos, portables e instaladores: el
instalador es el mismo programa, que se reconoce por llamarse «…instalador…»), comprueba que
no llevan el nombre del usuario ni piden VCRUNTIME140, y escribe latest.json (lo que lee la
actualización automática) y notas.md (el texto de la versión en GitHub).
"""
import hashlib, json, os, re, shutil, sys

v = "0.4.2"
# Primera línea de las notas de GitHub (lo de debajo, «Novedades», es `notes`).
titular = "Integra %s: arreglos importantes en las integrales definidas, y dos cierres del programa." % v
notes = """- **Integrales definidas de muchas vueltas**: con senos, cosenos, valores absolutos, `signum` o `if` en un intervalo de varias vueltas, el resultado podía ser falso sin avisar. Por ejemplo, `integrate(abs(sin(x)), x, 0, 10*pi)` daba 4 y es 20, e `integrate(1/(2 + cos(x)), x, 0, 100*pi)` daba 0. Pasaba también en algunos valores aproximados. Si usaste algo así en una versión anterior, repite la cuenta.
- **Integrales que divergen**: si la función se va a infinito dentro del intervalo, ahora lo dice. `integrate(tan(x), x, 0, pi)` daba 0, e `integrate(1/sin(x)^2, x, -1, 1)`, un número negativo.
- **Modo gráficas**: una función que se llama a sí misma sin fin, como `f(x) = f(x - 1) + 1`, cerraba el programa. Ahora sale un aviso.
- **Guardar una gráfica como imagen**: si estaba cortada por el borde de la ventana, se cerraba el programa. Ahora se guarda la parte que se ve, y lo dice.
- **Gráficas en SVG**: los colores con transparencia ya no salen más oscuros."""


def main():
    dst, exes = sys.argv[1], {"x64": sys.argv[2], "arm64": sys.argv[3]}
    os.makedirs(dst, exist_ok=True)
    yo = os.path.basename(os.path.expanduser("~")).encode()
    out = {"version": v, "notes": notes}
    sums = {}
    for arch, exe in exes.items():
        data = open(exe, "rb").read()
        assert not re.search(rb"(?i)" + yo, data), "nombre de usuario en " + exe
        assert b"VCRUNTIME140" not in data, "VCRUNTIME140 en " + exe
        for name in ("Integra-%s-%s.exe" % (v, arch), "Integra-%s.exe" % arch,
                     "Integra-%s-instalador-%s.exe" % (v, arch), "Integra-instalador-%s.exe" % arch):
            shutil.copyfile(exe, os.path.join(dst, name))
        h = hashlib.sha256(data).hexdigest()
        sums[arch] = h
        out[arch] = {"url": "https://github.com/SifG22-Team/Integra/releases/download/v%s/Integra-%s-%s.exe" % (v, v, arch), "sha256": h}
        print(arch, round(len(data) / 1048576, 2), "MB", h)
    json.dump(out, open(os.path.join(dst, "latest.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=2)
    body = """%(titular)s

## Novedades

%(notes)s

## Descarga

Windows 10 u 11. Quien ya tenga Integra (desde la 0.1.1) recibe el aviso de la versión nueva al abrirlo.

| Archivo | Para |
|---|---|
| `Integra-%(v)s-instalador-x64.exe` | **Instalador** para la mayoría de los PC (Intel o AMD) |
| `Integra-%(v)s-instalador-arm64.exe` | **Instalador** para equipos con procesador ARM (Snapdragon y similares) |
| `Integra-%(v)s-x64.exe` | Portable (sin instalar), Intel o AMD |
| `Integra-%(v)s-arm64.exe` | Portable (sin instalar), ARM |
| `Los-119-problemas-de-Integra.pdf` | Los 119 problemas del banco, resueltos y explicados (hecho con Integra) |

El instalador y el portable son el mismo programa: el instalador se reconoce por su nombre. No pide permisos de administrador. El programa no está firmado: la primera vez Windows puede avisar; «Más información» → «Ejecutar de todas formas».

## SHA-256

```
%(x64)s  Integra-%(v)s-x64.exe (y los instaladores x64)
%(arm64)s  Integra-%(v)s-arm64.exe (y los instaladores arm64)
```
""" % {"v": v, "titular": titular, "notes": notes, "x64": sums["x64"], "arm64": sums["arm64"]}
    open(os.path.join(dst, "notas.md"), "w", encoding="utf-8", newline="\n").write(body)
    shutil.copyfile(os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "anuncio", "Los-119-problemas-de-Integra.pdf"), os.path.join(dst, "Los-119-problemas-de-Integra.pdf"))


if __name__ == "__main__":
    main()
