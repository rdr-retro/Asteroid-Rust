#!/usr/bin/env bash
# Build a properly signed, installable Android2Rust APK.
#
# Why not cargo-apk: the 0.1.0 APK it produced had a malformed APK
# Signature Scheme v2 block (apksigner: "Malformed APK Signature
# Scheme v2 signature record"), which OEM installers reject with
# "package not valid". This script builds with the official SDK
# tools instead: aapt2 + javac + d8 + zipalign + apksigner (v1+v2).
#
# Requirements: JDK 17, Android SDK build-tools 34 + platform 34,
# NDK, Rust target aarch64-linux-android.
# Env: JAVA_HOME, ANDROID_SDK_ROOT (or ANDROID_HOME), ANDROID_NDK_ROOT.
set -euo pipefail

cd "$(dirname "$0")"
REPO_ROOT="$(cd ../.. && pwd)"
SDK="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/android-sdk}}"
BT="$SDK/build-tools/34.0.0"
NDK="${ANDROID_NDK_ROOT:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}"
export JAVA_HOME="${JAVA_HOME:?set JAVA_HOME to a JDK 17}"
export PATH="$JAVA_HOME/bin:$HOME/.cargo/bin:$PATH"

OUT="${1:-$REPO_ROOT/target/Android2Rust-0.1.1.apk}"
WORK="$REPO_ROOT/target/apk-build"
rm -rf "$WORK"
mkdir -p "$WORK/classes" "$WORK/dex" "$WORK/stage/lib/arm64-v8a"

# 1. Rust native library (the port itself).
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar"
cargo build --release -p android2-app --target aarch64-linux-android \
    --manifest-path "$REPO_ROOT/Cargo.toml"
cp "$REPO_ROOT/target/aarch64-linux-android/release/libandroid2_app.so" \
   "$WORK/stage/lib/arm64-v8a/"

# 2. Java host activity -> classes.dex.
javac -source 8 -target 8 \
    -bootclasspath "$SDK/platforms/android-34/android.jar" \
    -d "$WORK/classes" \
    android/java/es/raul/android2rust/MainActivity.java
"$BT/d8" --min-api 24 --output "$WORK/dex" \
    "$WORK/classes/es/raul/android2rust/MainActivity.class"
cp "$WORK/dex/classes.dex" "$WORK/stage/"

# 3. Resources + manifest -> unsigned APK.
"$BT/aapt2" compile --dir android/res -o "$WORK/res.zip"
"$BT/aapt2" link -o "$WORK/unsigned.apk" \
    -I "$SDK/platforms/android-34/android.jar" \
    --manifest android/AndroidManifest.xml \
    "$WORK/res.zip"

# 4. Add dex + native lib (stored, page-aligned by zipalign -p).
(cd "$WORK/stage" && zip -0 -r -q "$WORK/unsigned.apk" classes.dex lib)
"$BT/zipalign" -f -p 4 "$WORK/unsigned.apk" "$WORK/aligned.apk"

# 5. Sign v1 + v2 with the debug keystore.
KEYSTORE="${DEBUG_KEYSTORE:-$HOME/.android/debug.keystore}"
if [ ! -f "$KEYSTORE" ]; then
    mkdir -p "$(dirname "$KEYSTORE")"
    keytool -genkeypair -keystore "$KEYSTORE" -storepass android \
        -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 \
        -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
fi
mkdir -p "$(dirname "$OUT")"
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-pass pass:android \
    --key-pass pass:android --ks-key-alias androiddebugkey \
    --min-sdk-version 21 --v1-signing-enabled true --v2-signing-enabled true \
    --out "$OUT" "$WORK/aligned.apk"

# 6. Verify.
"$BT/apksigner" verify --verbose --print-certs "$OUT"
"$BT/zipalign" -c -p 4 "$OUT"
"$BT/aapt2" dump badging "$OUT"
echo "APK: $OUT"
sha256sum "$OUT"
