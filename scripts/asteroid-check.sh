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
    timeout -k 5s 40s "$bin" "$apk" --size 720x1560 --density 2 --nav \
        --data-dir "$dir/data" --storage-dir "$dir/sdcard" --bench-idle 100 \
        --screenshot "$dir/frame.png" >"$dir/run.log" 2>&1 || code=$?
    shot=no
    if [[ -s $dir/frame.png ]]; then shot=sí; fi
    result=$(sed -n 's/^RESULTADO: //p' "$dir/run.log" | tail -1)
    idle=$(sed -n 's/^bench-idle: //p' "$dir/run.log" | tail -1)
    printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$code" "$shot" "${result:-sin resultado}" "${idle:--}" >>"$out/resultados.tsv"
    if [[ $code != 0 || $shot != sí || -z $idle || -z $result ]]; then failed=1; fi
done
cat "$out/resultados.tsv"
exit "$failed"
