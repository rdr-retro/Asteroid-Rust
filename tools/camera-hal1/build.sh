#!/bin/bash
# build.sh [destino]: compila el motor de cámara para Android 4 y 5 (necesita el NDK)
set -e
cd "$(dirname "$0")"
NDK=${NDK:-$HOME/Android/Sdk/ndk/27.0.12077973}
"$NDK"/toolchains/llvm/prebuilt/linux-x86_64/bin/armv7a-linux-androideabi21-clang -O2 -s -w -rdynamic $DEFS motor.c -o "${1:-../../crates/galaxy-m11-init/assets/camara-hal1}" -ldl
