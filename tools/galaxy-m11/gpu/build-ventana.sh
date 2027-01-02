#!/bin/bash
# build-ventana.sh [CHIP] [destino]: el motor para Android 4 y 5 (HTC One M7: msm8960)
set -e
cd "$(dirname "$0")"
NDK=${NDK:-$HOME/Android/Sdk/ndk/27.0.12077973}
"$NDK"/toolchains/llvm/prebuilt/linux-x86_64/bin/armv7a-linux-androideabi21-clang -O2 -s -Wall -DVENTANA -DCHIP="\"${1:-msm8960}\"" $DEFS -rdynamic motor.c rastro.c -o "${2:-../../../crates/galaxy-m11-init/assets/gpu-motor-ventana}" -ldl -lm
