#!/bin/bash
# build.sh : compila la prueba de GPU de 32 bits (necesita el NDK de Android)
set -e
cd "$(dirname "$0")"
NDK=${NDK:-$HOME/Android/Sdk/ndk/27.0.12077973}
"$NDK"/toolchains/llvm/prebuilt/linux-x86_64/bin/armv7a-linux-androideabi29-clang -O2 -s -Wall -Wl,--dynamic-linker=/system/bin/bootstrap/linker -rdynamic prueba.c rastro.c -o ../../../crates/galaxy-m11-init/assets/gpu-prueba -ldl
