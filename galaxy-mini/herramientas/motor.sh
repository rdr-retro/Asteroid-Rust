#!/usr/bin/env bash
# Compila el motor del Galaxy Mini (rama galaxy-mini) con memoria limitada.
set -euo pipefail
cd "$(dirname "$(readlink -f -- "$0")")/../motor"
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=1 CARGO_PROFILE_RELEASE_LTO=off \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=256 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_PANIC=unwind
exec systemd-run --user --scope -q -p MemoryMax=6G cargo build -j6 --release -p asteroid-apk --bin apk-run --bin apk-audit "$@"
