#!/usr/bin/env bash
# Lanzador local para Ubuntu. Los APK y datos viven fuera del repositorio.
set -euo pipefail
if (( EUID == 0 )); then
    if [[ -z ${SUDO_USER:-} || ${SUDO_UID:-0} == 0 ]]; then
        echo 'Ejecuta ./run.sh desde tu cuenta de Ubuntu, sin sudo.' >&2
        exit 1
    fi
    # Cargo, X11 y los datos de las apps pertenecen al usuario del escritorio.
    exec /usr/sbin/runuser -u "$SUDO_USER" -- /bin/bash "$0" "$@"
fi
repo=$(dirname "$(readlink -f -- "$0")")
base=$(dirname "$repo")
cd "$base"
usage() {
    echo "ASTEROID · Android 2.x Compatibility Layer"
    echo 'Uso: ./run.sh                Escritorio de Android 17'
    echo '     ./run.sh eclair         Escritorio antiguo, con las apps de Android 2.0'
    echo '     ./run.sh Minecraft      Minecraft 1.26.62.1 (Android 17)'
    echo '     ./run.sh Calculator     APK individual de Android 2.0'
    echo '     ./run.sh --lista        APK disponibles de Android 2.0'
    echo 'Apps de Android 3/4: copia el APK en android-3-4-local/instaladas/'
    echo 'Apps de Android 17: copia el APK en android-17-local/instaladas/'
    echo '  (si viene en partes, en una subcarpeta: base.apk y sus split_*.apk)'
    echo 'Esc cierra la ventana; F2 bloquea la pantalla. Registro en la carpeta de datos de cada sesión.'
}
if (( $# > 1 )); then usage >&2; exit 2; fi
case "${1:-}" in
    --help|-h) usage; exit 0 ;;
    --lista) for f in android-2.0-local/apps/*.apk; do basename "$f" .apk; done; exit 0 ;;
    ''|eclair) ;;
    Minecraft) [[ -r android-17-local/instaladas/Minecraft.apk ]] || {
        echo 'Falta android-17-local/instaladas/Minecraft.apk' >&2; exit 1; } ;;
    *) if [[ ! $1 =~ ^[A-Za-z0-9_]+$ || ! -r android-2.0-local/apps/$1.apk ]]; then
           echo "APK desconocido. Consulta ./run.sh --lista" >&2; exit 2
       fi ;;
esac
if [[ -z ${DISPLAY:-} && -z ${WAYLAND_DISPLAY:-} ]]; then
    echo 'Ejecuta este script desde la sesión gráfica de Ubuntu.' >&2; exit 1
fi
# En Ubuntu con XWayland usar el backend X11 de minifb.
if [[ -n ${DISPLAY:-} ]]; then unset WAYLAND_DISPLAY; fi
# SDK APKs and the user's Market stay outside the source tree. Only fetch
# Market on first use, and never replace the local copy during launch.
market="$base/android-2.0-local/market/market.apk"
market_url='https://github.com/rdr-retro/Android-Market-2-Engine/raw/refs/heads/main/market.apk'
market_sha='ac55fc799151862eca981023e06dece67f96ea15225b9f3f4ac698f43030e8d9'
prepare_market() {
    if [[ ! -f $market ]]; then
        mkdir -p "$(dirname "$market")" || return 1
        local tmp
        tmp=$(mktemp "$market.XXXXXX") || return 1
        if ! curl -fsSL --proto '=https' --proto-redir '=https' --max-time 5 "$market_url" -o "$tmp" ||
           ! printf '%s  %s\n' "$market_sha" "$tmp" | sha256sum --check --status; then
            rm -f -- "$tmp"
            return 1
        fi
        mv -n -- "$tmp" "$market" || return 1
    fi
    printf '%s  %s\n' "$market_sha" "$market" | sha256sum --check --status
}
args=()
size=720x1280
if [[ -z ${1:-} || $1 == eclair ]]; then
    # Los dos escritorios comparten tarjeta SD y datos; cada app guarda los
    # suyos en el espacio de su versión de Android.
    state="$base/android-2.0-local/escritorio-eclair"
    apk="$repo/crates/apk/assets/inicio.apk"
    classic=()
    if [[ ${1:-} == eclair ]]; then
        apk="$base/android-2.0-local/apps/Launcher.apk"
        classic=(Calculator Settings Music AlarmClock Browser Contacts Camera Mms)
    fi
    storage="$base/froyo-local/sdcard"
    for name in "${classic[@]}"; do
        file="$base/android-2.0-local/apps/$name.apk"
        if [[ -r $file ]]; then args+=(--install "$file"); else echo "Falta $file" >&2; fi
    done
    # Instalador de paquetes original de Android 2.0: recibe el APK
    # que descarga Market 2 (ACTION_VIEW application/vnd.android.package-archive).
    installer="$base/android-2.0-local/apps/PackageInstaller.apk"
    if [[ -r $installer ]]; then args+=(--install "$installer"); else echo "Falta $installer" >&2; fi
    # Apps de Android 3/4 instaladas (perfil automático por minSdk/targetSdk):
    # cualquier APK copiado en android-3-4-local/instaladas aparece en el cajón.
    for file in "$base"/android-3-4-local/instaladas/*.apk; do
        [[ -r $file ]] && args+=(--install "$file")
    done
    # Apps de Android 17 (perfil Android17, SystemUI 17): Peek 1.1.39.
    # Las que vienen en varias partes (App Bundle) van en su propia carpeta:
    # base.apk y, al lado, sus split_*.apk.
    for file in "$base"/android-17-local/instaladas/*.apk "$base"/android-17-local/instaladas/*/base.apk; do
        [[ -r $file ]] && args+=(--install "$file")
    done
    # Motor web del sistema (WebView de Android 17) y nuestro navegador.
    engine="$base/android-17-local/webview-xperia/base.apk"
    if [[ -r $engine ]]; then
        args+=(--install "$engine" --install "$repo/crates/apk/assets/navegador.apk")
    else
        echo "Sin motor web: falta $engine" >&2
    fi
    if prepare_market; then
        args+=(--install "$market")
    else
        echo 'Market 2 no se pudo descargar o verificar. Se abrirá el escritorio sin la tienda.' >&2
    fi
elif [[ ${1:-} == Minecraft ]]; then
    state="$base/android-17-local/ventana/Minecraft"
    apk="$base/android-17-local/instaladas/Minecraft.apk"
    storage="$state/sdcard"
    args+=(--profile Android17)
    size=1280x720
else
    state="$base/android-2.0-local/ventana/$1"
    apk="$base/android-2.0-local/apps/$1.apk"
    storage="$state/sdcard"
fi
[[ -r $apk ]] || { echo "Falta $apk" >&2; exit 1; }
mkdir -p "$state/data" "$storage"
cd "$repo"
bin=target/release/apk-run
if [[ ! -x $bin ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
    if ! command -v cargo >/dev/null; then
        echo "Falta apk-run y no encuentro Cargo en $HOME/.cargo/bin ni en PATH." >&2
        exit 1
    fi
    CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
    CARGO_PROFILE_RELEASE_PANIC=unwind cargo build --release -p asteroid-apk --bin apk-run
fi
log="$state/ventana.log"
echo "ASTEROID · Abriendo $(basename "$apk") · Esc para salir · F2 bloquea · Registro en $log"
# Tamaño inicial. La ventana se puede redimensionar: la pantalla toma su forma
# en vivo (crates/apk/src/window.rs) y todo se escala con ella.
if "$bin" "$apk" "${args[@]}" --nav --size "$size" --density 2.0 --data-dir "$state/data" --storage-dir "$storage" --window --bridge >"$log" 2>&1; then
    exit 0
else
    code=$?
    tail -n 8 "$log" >&2
    exit "$code"
fi
