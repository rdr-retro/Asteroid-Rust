#!/usr/bin/env bash
# Build an AEmulator Plus-importable package from the current port state.
#
# Output (default: target/aemulator/):
#   system.img                          ext4 image, root = /system contents
#   android2-rust-aemulator-plus.zip    system.img + README + SHA256SUMS
#
# Honest scope: this packages what exists today (Android 2.3.7/API 10
# build.prop, Launcher2/Music/notPipe APKs, Droid Sans fonts). It does
# NOT make the port boot inside AEmulator Plus: there is still no guest
# ARM executable, zygote/app_process, SurfaceFlinger, framework.jar or
# bionic in the image. See docs/aemulator-plus.md.
#
# Optional: ANDROID2_GUEST_BIN=/path/to/arm-binary copies that binary
# to /system/bin/android2-system (for the day a guest ARM build of the
# port exists). Without it, no executable is faked.
#
# Requirements: bash, mke2fs + debugfs (e2fsprogs), zip, sha256sum.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT_DIR="${1:-$REPO_ROOT/target/aemulator}"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
SYS="$STAGE/system"
mkdir -p "$SYS/app" "$SYS/bin" "$SYS/etc" "$SYS/fonts" "$SYS/framework" "$SYS/lib" "$OUT_DIR"

# --- Apps (real APKs already in the repo; binaries, not in git snapshot)
for pair in "launcher2.apk:Launcher2.apk" "music.apk:Music.apk" "notpipe.apk:notPipe.apk"; do
    src="$REPO_ROOT/crates/android-app/assets/${pair%%:*}"
    dst="$SYS/app/${pair##*:}"
    if [ ! -f "$src" ]; then
        echo "error: falta $src (asset binario, no va en el snapshot de GitHub)" >&2
        exit 1
    fi
    cp "$src" "$dst"
done

# --- Fonts (Droid Sans, Apache 2.0, NOTICE included)
cp "$REPO_ROOT/crates/vm/assets/fonts/DroidSans.ttf" "$SYS/fonts/"
cp "$REPO_ROOT/crates/vm/assets/fonts/DroidSans-Bold.ttf" "$SYS/fonts/"
cp "$REPO_ROOT/crates/vm/assets/fonts/DroidSansMono.ttf" "$SYS/fonts/"
cp "$REPO_ROOT/crates/vm/assets/fonts/NOTICE" "$SYS/fonts/NOTICE-DroidSans.txt"

# --- build.prop: identifies as Android 2.3.7 / API 10, armeabi-v7a.
# The port's framework already reports 2.3.3/API 10; the image claims
# 2.3.7 because the bundled Launcher2/Music come from the API 10 image.
cat > "$SYS/build.prop" <<'EOF'
ro.build.id=android2-rust
ro.build.display.id=android2-rust 2.3.7 (port en Rust, sin boot en AEmulator todavia)
ro.build.version.incremental=0.1.2
ro.build.version.sdk=10
ro.build.version.codename=REL
ro.build.version.release=2.3.7
ro.build.date.utc=0
ro.build.type=userdebug
ro.build.user=raul
ro.build.host=android2-rust
ro.build.tags=test-keys
ro.product.model=Android2Rust
ro.product.brand=android2-rust
ro.product.name=android2rust
ro.product.device=android2rust
ro.product.board=android2rust
ro.product.cpu.abi=armeabi-v7a
ro.product.cpu.abi2=armeabi
ro.product.manufacturer=Raul Diaz
ro.build.description=android2rust-userdebug 2.3.7 android2-rust test-keys
ro.build.fingerprint=android2-rust/android2rust/android2rust:2.3.7/android2-rust/0.1.2:userdebug/test-keys
ro.sf.lcd_density=160
dalvik.vm.heapsize=32m
EOF

# --- init fragment: declares the future service, disabled on purpose.
# Nothing in this image can start it yet; enabling it would fake a boot.
cat > "$SYS/etc/init.android2rust.rc" <<'EOF'
# android2-rust: servicio del port, todavia sin binario guest ARM.
# Queda disabled a proposito: ver docs/aemulator-plus.md.
service android2rust /system/bin/android2-system
    class main
    user root
    disabled
EOF

# --- Explicit missing pieces, inside the image so nobody is fooled.
cat > "$SYS/framework/README-android2-rust.txt" <<'EOF'
Este directorio deberia llevar core.jar/framework.jar de un Android 2.x
real. El port android2-rust NO los usa: su framework vive en Rust
(crates/vm) y ejecuta los APK directamente en su VM Dalvik.
Sin zygote/app_process, SurfaceFlinger, servicemanager real ni bionic
ARM, AEmulator Plus no puede arrancar esta imagen todavia.
Ver docs/aemulator-plus.md en el repo.
EOF
cat > "$SYS/bin/README-android2-rust.txt" <<'EOF'
Sin ejecutable guest ARM todavia. El port corre hoy en host Linux
(apk-run) y como libreria arm64 dentro de su APK host. Cuando exista
un binario ARM del sistema, build-image.sh lo copia aqui como
android2-system via ANDROID2_GUEST_BIN.
EOF
if [ -n "${ANDROID2_GUEST_BIN:-}" ]; then
    cp "$ANDROID2_GUEST_BIN" "$SYS/bin/android2-system"
    chmod 755 "$SYS/bin/android2-system"
    echo "binario guest incluido: $ANDROID2_GUEST_BIN"
fi

# Real /system permissions: dirs 755, files 644 (umask here gives 770/660)
chmod -R a+rX,go-w "$SYS"

# --- ext4 system.img, root = contents of /system (like a real partition)
SIZE_KB="$(du -sk "$SYS" | cut -f1)"
SIZE_MB=$(( SIZE_KB / 1024 + 32 ))
IMG="$OUT_DIR/system.img"
rm -f "$IMG"
mke2fs -q -t ext4 -b 4096 -L system -d "$SYS" "$IMG" "${SIZE_MB}M"

# --- Verify by reading the image back (no mount needed)
for p in /build.prop /app/Launcher2.apk /app/Music.apk /app/notPipe.apk /fonts/DroidSans.ttf; do
    debugfs -R "stat $p" "$IMG" >/dev/null 2>&1 || { echo "error: $p no esta en la imagen" >&2; exit 1; }
done
echo "system.img verificada con debugfs:"
debugfs -R "ls -l /app" "$IMG" 2>/dev/null | tail -n +2

# --- Importable ZIP: system.img + notes + checksums
cat > "$STAGE/README-AEMULATOR.txt" <<'EOF'
android2-rust para AEmulator Plus (paquete preparatorio, sin boot)
==================================================================
Contiene system.img (ext4, Android 2.3.7/API 10) con Launcher2,
Music y notPipe reales y fuentes Droid Sans.

Importar: AEmulator Plus -> Add firmware -> elegir este ZIP
(o system.img suelto) -> Start.

Aviso honesto: hoy NO arranca. Faltan zygote/app_process,
SurfaceFlinger, framework.jar, bionic ARM y un ejecutable guest
del port. El paquete sirve para probar la importacion y dejar la
estructura lista. Detalle: docs/aemulator-plus.md del repo
rdr-retro/Asteroid-Rust.
EOF
(cd "$OUT_DIR" && sha256sum system.img > "$STAGE/SHA256SUMS")
ZIP="$OUT_DIR/android2-rust-aemulator-plus.zip"
rm -f "$ZIP"
(cd "$OUT_DIR" && zip -q "$ZIP" system.img)
(cd "$STAGE" && zip -q "$ZIP" README-AEMULATOR.txt SHA256SUMS)

echo "OK:"
ls -lh "$IMG" "$ZIP"
sha256sum "$IMG" "$ZIP"
unzip -l "$ZIP"
