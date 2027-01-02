#!/usr/bin/env bash
# Cubo 3D Java para ARM32/S3 mini, sin biblioteca nativa.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
sdk=${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/Android/Sdk}}
bt=$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)
jar=$(ls -d "$sdk"/platforms/android-37*/android.jar | sort -V | tail -1)
export JAVA_HOME=${JAVA_HOME:-$HOME/Applications/android-studio/jbr}
export PATH="$JAVA_HOME/bin:$PATH"
out=$(realpath -m "${1:-../../crates/apk/assets/cubo-java.apk}")
w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
mkdir -p "$w"/{gen,cls,dex} "$(dirname "$out")"
"$bt/aapt2" compile --dir res -o "$w/res.zip"
"$bt/aapt2" link -o "$w/app.apk" -I "$jar" --manifest AndroidManifest-java.xml --java "$w/gen" "$w/res.zip"
find src/es/raul/asteroid/cubo "$w/gen" -name '*.java' -print0 | xargs -0 javac -nowarn -source 17 -target 17 -classpath "$jar" -d "$w/cls"
"$bt/d8" --release --min-api 17 --lib "$jar" --output "$w/dex" $(find "$w/cls" -name '*.class')
(cd "$w/dex" && zip -q -0 "$w/app.apk" classes.dex)
"$bt/zipalign" -f -p 4 "$w/app.apk" "$w/aligned.apk"
key=${DEBUG_KEYSTORE:-$HOME/.android/debug.keystore}
[ -f "$key" ] || { echo "falta $key" >&2; exit 1; }
"$bt/apksigner" sign --ks "$key" --ks-key-alias androiddebugkey --ks-pass pass:android --key-pass pass:android --out "$out" "$w/aligned.apk"
"$bt/apksigner" verify "$out"
echo "$out"
