#!/usr/bin/env bash
# Convierte apps del volcado del Galaxy Mini: ./convertir.sh Memo Music ...
# Y sus bibliotecas, en sistema/marco:         ./convertir.sh --marco
set -euo pipefail
cd "$(dirname "$(readlink -f -- "$0")")/.."
studio=${ANDROID_STUDIO:-$HOME/Applications/android-studio}
lib=$studio/plugins/android/lib
salida=apps
[[ ${1:-} != --marco ]] || salida=sistema/marco
if [[ $salida == sistema/marco ]]; then mkdir -p "$salida"; cp ../galaxy-mini-s5570/system/framework/{framework-res,twframework-res}.apk "$salida"; fi
exec java -Xmx1500m -cp "$(echo "$lib"/smali-dexlib2-*.jar):$(echo "$lib"/smali-util-*.jar):$studio/lib/intellij.libraries.guava.jar" \
    herramientas/Deodex.java ../galaxy-mini-s5570/system "$salida" "$@"
