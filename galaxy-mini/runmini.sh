#!/usr/bin/env bash
# ASTEROID como un Galaxy Mini (GT-S5570, Android 2.2.1): escritorio TouchWiz,
# barra y panel de Samsung y sus apps. Nada de Android 17.
#   ./runmini.sh              escritorio con todas las apps
#   ./runmini.sh Calculator   abre una sola app
#   ./runmini.sh --lista      apps disponibles
#   ./runmini.sh --foto escritorio.png [App]   captura sin abrir ventana
set -euo pipefail
cd "$(dirname "$(readlink -f -- "$0")")"
foto=
case "${1:-}" in
    -h|--help) sed -n '2,7s/^# \{0,1\}//p' "$0"; exit 0 ;;
    --lista) for f in apps/*.apk; do basename "$f" .apk; done; exit 0 ;;
    --foto) foto=${2:?Falta el archivo de la captura}; shift 2 ;;
esac
motor=motor/target/release/apk-run
[[ -x $motor ]] || { echo 'Falta el motor: herramientas/motor.sh' >&2; exit 1; }
[[ -r sistema/framework.txt ]] || { echo 'Faltan las imágenes del sistema: herramientas/sistema.sh' >&2; exit 1; }
args=()
datos=datos-touchwiz
if [[ -n ${1:-} ]]; then
    apk=apps/$1.apk
    [[ $1 =~ ^[A-Za-z0-9_]+$ && -r $apk ]] || { echo 'App desconocida. Consulta ./runmini.sh --lista' >&2; exit 2; }
    datos=datos-apps/$1
else
    apk=apps/TouchWiz30Launcher.apk
    for f in apps/*.apk; do
        [[ $f == */TouchWiz30Launcher.apk ]] || args+=(--install "$f")
    done
fi
mkdir -p "$datos" sdcard
if [[ -n $foto ]]; then
    args+=(--wait 3500 --screenshot "$foto")
else
    [[ -n ${DISPLAY:-}${WAYLAND_DISPLAY:-} ]] || { echo 'Ejecútalo desde la sesión gráfica.' >&2; exit 1; }
    [[ -z ${DISPLAY:-} ]] || unset WAYLAND_DISPLAY
    args+=(--window)
fi
# La pantalla del Mini (240x320 a 120 ppp) al doble de resolución.
echo "ASTEROID · Galaxy Mini · teclas menú, inicio y atrás bajo la pantalla · Esc para salir · Registro en $PWD/$datos/ventana.log"
"$motor" "$apk" "${args[@]}" --mini sistema --size 480x640 --density 1.5 \
    --data-dir "$datos" --storage-dir sdcard >"$datos/ventana.log" 2>&1 || {
    codigo=$?; tail -n 8 "$datos/ventana.log" >&2; exit "$codigo"; }
