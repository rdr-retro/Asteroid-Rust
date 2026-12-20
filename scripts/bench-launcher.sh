#!/usr/bin/env bash
# Measure the installed Éclair launcher with the local APKs used by run.sh.
set -euo pipefail
repo=$(dirname "$(dirname "$(readlink -f -- "$0")")")
base=$(dirname "$repo")
bin="$repo/target/release/apk-run"
launcher="$base/android-2.0-local/apps/Launcher.apk"
[[ -x $bin ]] || { echo "Compila apk-run en release" >&2; exit 2; }
apps=()
for name in Calculator Settings Music AlarmClock Browser Contacts Camera Mms PackageInstaller; do
    apps+=("$base/android-2.0-local/apps/$name.apk")
done
apps+=("$base/android-2.0-local/market/market.apk")
for apk in "$launcher" "${apps[@]}"; do
    [[ -r $apk ]] || { echo "Falta $apk" >&2; exit 2; }
done
out=$(mktemp -d "${TMPDIR:-/tmp}/asteroid-perf.XXXXXXXX")
echo "ASTEROID · resultados en $out"
git -C "$repo" rev-parse HEAD >"$out/commit"
sha256sum "$bin" "$launcher" "${apps[@]}" >"$out/SHA256SUMS"
mkdir "$out/data" "$out/sdcard"
args=()
for apk in "${apps[@]}"; do args+=(--install "$apk"); done
cmd=("$bin" "$launcher" "${args[@]}" --data-dir "$out/data" --storage-dir "$out/sdcard"
     --size "${SIZE:-720x1560}" --density 2 --nav --bench-drawer "${CYCLES:-2}" --bench-idle 5000)
case ${1:-} in
    --window)
        # Match the backend selected by run.sh on Ubuntu.
        if [[ -n ${DISPLAY:-} ]]; then unset WAYLAND_DISPLAY; fi
        cmd+=(--window)
        ;;
    "") ;;
    *) echo "Uso: $0 [--window]" >&2; exit 2 ;;
esac
if [[ -x /usr/bin/time ]]; then
    cmd=(/usr/bin/time -f 'real=%e user=%U sys=%S RSS_KB=%M' "${cmd[@]}")
fi
if ! "${cmd[@]}" >"$out/run.log" 2>&1; then
    tail -15 "$out/run.log" >&2
    exit 1
fi
grep -E '^(RESULTADO:|bench-|real=)' "$out/run.log"
