#!/usr/bin/env bash
# Pasa las autopruebas de la interfaz con la ventana oculta, de dos en dos (A_LA_VEZ=4, más).
# Uso: herramientas/autopruebas.sh <integra.exe> <carpeta de informes> [guiones...]
# Usa una copia del ejecutable (así se puede seguir compilando) y siempre --oculto.
exe="$1"; out="$2"; shift 2
guiones=("$@")
if [ ${#guiones[@]} -eq 0 ]; then
  guiones=(basico autocompletar paleta asistente maxima practicas errores grafica3d parar pdf autoguardado oscuro deshacer interfaz buscar recientes plegar copiar formato graficas preferencias aspecto actualizar)
fi
mkdir -p "$out"
cp "$exe" "$out/integra_prueba.exe"
n=0; a_la_vez="${A_LA_VEZ:-2}"
for g in "${guiones[@]}"; do
  rm -f "$out/$g.txt"
  nice -n 10 timeout 300 "$out/integra_prueba.exe" --oculto --selftest "$g" --shot "$out/$g.png" &
  n=$((n+1))
  if [ $((n % a_la_vez)) -eq 0 ]; then wait; fi
done
wait
fallos=0
for g in "${guiones[@]}"; do
  if [ -f "$out/$g.txt" ]; then
    r=$(tail -1 "$out/$g.txt")
    echo "$g: $r"
    case "$r" in *OK*) ;; *) fallos=1; grep -v "^\[OK\]" "$out/$g.txt";; esac
  else
    echo "$g: SIN INFORME (se cerró o no terminó)"; fallos=1
    [ -f "$out/$g.panico.txt" ] && cat "$out/$g.panico.txt"
  fi
done
exit $fallos
