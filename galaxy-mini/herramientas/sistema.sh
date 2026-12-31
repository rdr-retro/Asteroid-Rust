#!/usr/bin/env bash
# Saca del volcado del Galaxy Mini las imágenes de su sistema (barra, panel,
# menús, diálogos y botones) a sistema/. Son de Samsung: no van al repositorio.
set -euo pipefail
cd "$(dirname "$(readlink -f -- "$0")")/.."
marco=../galaxy-mini-s5570/system/framework
aapt=${AAPT:-$(ls "$HOME"/Android/Sdk/build-tools/*/aapt | tail -1)}
mkdir -p sistema
unzip -qoj "$marco/framework-res.apk" 'res/drawable-ldpi/*.png' -d sistema
unzip -qoj "$marco/twframework-res.apk" 'res/drawable-ldpi/*.png' -d sistema
"$aapt" dump resources "$marco/framework-res.apk" | sed -n 's/.*spec resource 0x\(0108[0-9a-f]*\) android:drawable\/\([a-z0-9_]*\):.*/\1 \2/p' > sistema/framework.txt
tmp=$(mktemp -d "$PWD/sistema/.t.XXXX"); trap 'rm -rf -- "$tmp"' EXIT
unzip -qoj "$marco/framework-res.apk" res/drawable-ldpi/default_wallpaper.jpg -d "$tmp"
python3 -c 'import sys; from PIL import Image; Image.open(sys.argv[1]).convert("RGB").save(sys.argv[2])' "$tmp/default_wallpaper.jpg" sistema/default_wallpaper.png
echo "sistema/: $(ls sistema | wc -l) archivos"
