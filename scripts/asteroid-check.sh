#!/usr/bin/env bash
# ASTEROID · Smoke test de APK de confianza en Ubuntu. Sin instalación persistente.
set -euo pipefail
repo=$(dirname "$(dirname "$(readlink -f -- "$0")")")
apps=${1:-"$repo/../android-2.0-local/apps"}
bin="$repo/target/release/apk-run"
[[ -x $bin ]] || { echo "Falta $bin. Compila apk-run en release." >&2; exit 2; }
out=$(mktemp -d "${TMPDIR:-/tmp}/asteroid-check.XXXXXXXX")
echo "ASTEROID · Resultados en $out"
git -C "$repo" rev-parse HEAD >"$out/commit"
sha256sum "$bin" >"$out/SHA256SUMS"
printf 'APK\tsalida\tcaptura\tresultado\treposo\n' >"$out/resultados.tsv"
failed=0
for name in Calculator AlarmClock Camera Browser; do
    apk="$apps/$name.apk"
    if [[ ! -r $apk ]]; then
        printf '%s\t-\t-\tAPK ausente\t-\n' "$name" >>"$out/resultados.tsv"
        failed=1
        continue
    fi
    sha256sum "$apk" >>"$out/SHA256SUMS"
    dir="$out/$name"
    mkdir -p "$dir/data" "$dir/sdcard"
    code=0
    actions=()
    if [[ $name == Calculator ]]; then
        # Teclado vertical del SDK 2.x a 720x1560. El resultado debe
        # llegar al campo visible, incluso si hay otro EditText oculto.
        actions=(--click 267,1090 --click 630,1308 --click 452,1090 --click 448,1300
                 --wait 1200 --dump-tree)
    elif [[ $name == AlarmClock ]]; then
        actions=(--dump-tree)
    fi
    timeout -k 5s 40s "$bin" "$apk" --size 720x1560 --density 2 --nav \
        --data-dir "$dir/data" --storage-dir "$dir/sdcard" "${actions[@]}" --bench-idle 100 \
        --screenshot "$dir/frame.png" >"$dir/run.log" 2>&1 || code=$?
    shot=no
    if [[ -s $dir/frame.png ]]; then shot=sí; fi
    result=$(sed -n 's/^RESULTADO: //p' "$dir/run.log" | tail -1)
    if [[ $name == Calculator && $code == 0 ]]; then
        if grep -Eq ' - EditText .* vis=0 .* text="5" ' "$dir/run.log"; then
            result="$result · 2+3=5 en el campo activo"
        else
            result="$result · fallo de 2+3 en el campo activo"
            failed=1
        fi
    elif [[ $name == AlarmClock && $code == 0 ]]; then
        if grep -Eq ' - AnalogClock .* bounds=\([0-9]+, [0-9]+, [1-9][0-9]*, [1-9][0-9]*\) vis=0 ' "$dir/run.log"; then
            result="$result · reloj visible con tamaño positivo"
        else
            result="$result · falta el reloj en el diseño inicial"
            failed=1
        fi
    fi
    if [[ $name == AlarmClock && $code == 0 ]]; then
        # El APK de Éclair guarda el segundo diseño en sus preferencias.
        if timeout -k 5s 40s "$bin" "$apk" --size 720x1560 --density 2 --nav \
            --data-dir "$dir/data" --storage-dir "$dir/sdcard" \
            --click 360,310 --swipe 536,1350,184,1350 --swipe 184,1350,360,1350 \
            --click 360,1350 --screenshot "$dir/choice.png" \
            >"$dir/choice.log" 2>&1 &&
            grep -Fxq 'Gallery: selección 2' "$dir/choice.log" &&
            grep -Fxq 'Gallery: selección 1' "$dir/choice.log" &&
            grep -Fq 'fila 1 onItemClick' "$dir/choice.log" &&
            grep -Fxq $'i\tface\t1' "$dir/data/shared_prefs/AlarmClock.txt"; then
            result="$result · segundo diseño guardado"
        else
            result="$result · fallo de selección de reloj"
            failed=1
        fi
    fi
    idle=$(sed -n 's/^bench-idle: //p' "$dir/run.log" | tail -1)
    printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$code" "$shot" "${result:-sin resultado}" "${idle:--}" >>"$out/resultados.tsv"
    if [[ $code != 0 || $shot != sí || -z $idle || -z $result ]]; then failed=1; fi
done
cat "$out/resultados.tsv"
exit "$failed"
