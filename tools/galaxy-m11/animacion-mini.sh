#!/usr/bin/env bash
# La animación de arranque del Galaxy Mini al tamaño de un panel de 1080x1920.
#   animacion-mini.sh CARPETA_CON_bootani_Y_samsungani SALIDA.arb [CARPETA_DE_FOTOGRAMAS_YA_HECHOS]
# De 240x320 y 10 fotogramas por segundo a 1080x1920 y 30. Con la tercera
# carpeta (001.jpg, 002.jpg...) solo los empaqueta.
# ARB2: ancho, alto, por segundo, entrada y total (u16), inicios y final (u32) y los JPEG.
set -euo pipefail
src=$1 out=$2 made=${3:-}
tmp=$(mktemp -d); trap 'rm -rf -- "$tmp"' EXIT
if [[ -z $made ]]; then
    made=$tmp/fin; mkdir -p "$tmp"/{seq,mov,mez,fin}; i=0
    for f in "$src"/bootani/*.png "$src"/samsungani/*.png "$src"/samsungani/00.png; do cp "$f" "$tmp/seq/$(printf %03d $i).png"; i=$((i+1)); done
    last='crop=1080:1920,unsharp=7:7:0.6,format=yuvj420p'
    ffmpeg -v error -framerate 10 -i "$tmp/seq/%03d.png" -vf "scale=720:960:flags=lanczos,minterpolate=fps=30:mi_mode=mci:mc_mode=aobmc:me_mode=bidir:vsbmc=1:scd=none,scale=1440:1920:flags=lanczos,$last" -q:v 3 "$tmp/mov/%03d.jpg"
    ffmpeg -v error -framerate 10 -i "$tmp/seq/%03d.png" -vf "scale=1440:1920:flags=lanczos,minterpolate=fps=30:mi_mode=blend:scd=none,$last" -q:v 3 "$tmp/mez/%03d.jpg"
    # Cuando el anillo se cierra todo cambia de golpe: ahí se funde, sin seguir el movimiento.
    for f in "$tmp"/mov/*.jpg; do n=$((10#$(basename "$f" .jpg))); if (( n >= 34 && n <= 46 )); then cp "$tmp/mez/$(basename "$f")" "$made"; else cp "$f" "$made"; fi; done
fi
python3 -I - "$made" "$out" <<'P'
import os, struct, sys
d, out = sys.argv[1:]
data = [open(os.path.join(d, f), "rb").read() for f in sorted(os.listdir(d)) if f.endswith(".jpg")]
at, offs = 14 + 4 * (len(data) + 1), []
for b in data: offs.append(at); at += len(b)
with open(out, "wb") as f:
    f.write(b"ARB2" + struct.pack("<5H", 1080, 1920, 30, 69, len(data)) + struct.pack(f"<{len(data) + 1}I", *offs, at))
    for b in data: f.write(b)
print(len(data), "fotogramas,", at, "bytes")
P
