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
# El teclado de Samsung.
mkdir -p sistema/teclado
unzip -qoj "$marco/../app/AxT9IME.apk" 'res/drawable-ldpi/sip_bg_keyboard.png' 'res/drawable-ldpi/sip_key_bg_*' 'res/drawable-ldpi/sip_bubble_bg.9.png' 'res/drawable-ldpi/qwerty_icon_*' -d sistema/teclado
rm -f sistema/teclado/qwerty_icon_number_*
# El sonido de los toques, en muestras sin comprimir (s16le, estéreo, 44100 Hz).
mkdir -p sistema/sonidos
unzip -qoj "$marco/../app/AxT9IME.apk" 'res/raw-ldpi/keypress_*' -d "$tmp"
for f in "$marco/../media/audio/ui/"{TW_Touch,Lock,Unlock,Charger_Connection}.ogg "$tmp"/keypress_*; do
    n=${f##*/}
    ffmpeg -nostdin -v error -y -i "$f" -f s16le -ac 2 -ar 44100 "sistema/sonidos/${n%.*}.pcm"
done
echo "sistema/: $(ls sistema | wc -l) archivos"
