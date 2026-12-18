# android2-rust en Galaxy M11 (SM-M115F)

## Kernel Samsung

Fuente: https://opensource.samsung.com/uploadSearch?searchValue=m115f
Paquetes publicados para SM-M115F (consultado 2026-12-18):

- `M115FXXU3BVD1` — SM-M115F_SEA_RR_Opensource.zip (Android 11)
- `M115FXXS5CWK3` — SM-M115F_SEA_12_Opensource.zip (Android 12, el último)
- `M115FXXU2AUC1` — SM-M115F_CIS_QQ_Opensource.zip (Android 10)

Kernel Linux 4.19 (plataforma SDM450/Snapdragon 450, Cortex-A53,
Adreno 506, pantalla 720×1560), licencia GPL-2.0 como todo kernel
Linux; Samsung lo publica por obligación GPL. No hace falta
compilarlo: el zip TWRP no toca el kernel, solo el ramdisk del
boot que ya lleva el teléfono. Compilarlo desde aquí sería
posible (aarch64, defconfig de la plataforma msm8953/sdm450 del
paquete) pero innecesario y arriesgado sin el boot.img stock para
comparar. Drivers que usa este init: MDSS fbdev
(`/dev/graphics/fb0`) y táctil evdev (`/dev/input/event*`,
ABS_MT_POSITION_X/Y), ambos del kernel stock.

## Init Rust

`crates/galaxy-m11-init`: binario aarch64 musl estático
(`android2rust-init`, ~4,8 MB) que como PID 1 monta
/proc /sys /dev, abre fb0 y evdev, arranca el Launcher Froyo 2.2
desde `/android2rust/apps/` (bind desde `/cache/android2rust`,
sin cifrar; /data con FBE no se puede leer sin keymaster) y pinta
320×480 escalado bilineal a 720×1560 con barra blanca. Tacto =
clics, KEY_BACK = atrás. Nunca sale: error = página en pantalla
+ log en `/android2rust/init.log` y kmsg. Sin SQLite en este
build (sin compilador C cruzado): favoritos no persisten.

Compilar:
`RUSTFLAGS="-C linker=rust-lld" cargo build --release -p galaxy-m11-init --target aarch64-unknown-linux-musl`

## Paquete TWRP

`galaxy-m11-android2rust-twrp.zip` (16 MB): al flashearlo en TWRP

1. Copia previa del boot a `/sdcard/android2rust-backup-boot-<fecha>.img`
   (y copia fija `android2rust-backup-boot.img`). Sin copia, aborta.
2. Instala el sistema en `/cache/android2rust`.
3. Parchea solo el ramdisk: `/init` pasa a ser android2rust-init
   (original como `/init.stock`). Kernel intacto. Si el ramdisk
   nuevo no cabe en el hueco original, aborta sin escribir el boot.

Requisitos: bootloader desbloqueado (Raúl lo tiene), TWRP
instalado, vbmeta con verificación desactivada (si no, el boot
parcheado no arranca: flashear vbmeta desactivado antes).

## vbmeta desactivado

Generado como cabecera AVB mínima compatible con
`avbtool make_vbmeta_image --flags 3 --padding_size 4096`
(avbtool no estaba instalado; construcción documentada del
header `AvbVBMetaImageHeader` de 256 bytes y verificada
parseándola: magic `AVB0`, libavb 1.0, algoritmo NONE,
bloques auth/aux 0, sin descriptores, rollback 0,
**flags 3** = hashtree desactivado + verificación desactivada,
tamaño 4096):

- `vbmeta-disabled-m115f.img` — sha256
  `e67e844409a71b286f7d05839ce27130111289b279e58e514b6bcfc5aefc3ddc`
- `vbmeta-disabled-m115f-odin-AP.tar` (ustar con `vbmeta.img`
  en la raíz, para Odin) — sha256
  `96aa2a3ad940aec56fb01a8179b2faaab2198518582929c2dfb3c8a5b82650cf`

Aviso: es un vbmeta vacío sin descriptores. Desactiva la
verificación de arranque y dm-verity, baja la seguridad del
arranque, y el Android stock puede no arrancar con él hasta
restaurar el vbmeta original (backup TWRP si lo incluía, o
reflashear la ROM oficial por Odin). No probado en hardware.

## Pasos para Raúl

1. En TWRP: Backup completo (boot, system, data y vbmeta si
   TWRP lo expone) a la SD. Hecho por Raúl el 2026-12-18.
2. Vbmeta, una de dos vías:
   - Odin (vía Samsung habitual en el M115F): modo download
     (Vol+ y Vol- con USB), Odin > casilla **AP** >
     `vbmeta-disabled-m115f-odin-AP.tar` > Start. Al terminar,
     entrar directo en TWRP (Vol+ + Power), sin arrancar el
     sistema stock entre medias.
   - TWRP: Install > Install Image >
     `vbmeta-disabled-m115f.img` > partición **vbmeta**, solo
     si TWRP la expone en la lista. Si no aparece, vía Odin.
3. En TWRP: Install > `galaxy-m11-android2rust-twrp-v2.zip`
   (el v2, no el v1).
4. Reiniciar. Esperado: log breve y escritorio Froyo con barra
   blanca, tacto funcionando.
5. Si se salta el vbmeta: el bootloader rechaza el boot
   parcheado y no arranca el sistema (error de verificación /
   vuelta a download o recovery). No se rompe nada: se flashea
   el vbmeta y se repite.
6. Si no arranca o pantalla negra: TWRP > Install > Install
   Image > `/sdcard/android2rust-backup-boot.img` en boot,
   restaurar también el vbmeta original del backup, reiniciar,
   y decir a Muse qué se vio. Vuelta completa: ROM oficial
   por Odin (AP/BL/CP/CSC de su firmware) restaura boot y
   vbmeta stock.

## Riesgos y qué falta

- No probado en hardware: primera vez que este init corre en un
  M11 real. Puede fallar fbdev (si el kernel solo expone DRM),
  el rango táctil, o el tamaño del ramdisk.
- Sin boot.img stock aquí no se pudo verificar cabecera/ramdisk
  del M115F de Raúl; el instalador lo comprueba en el teléfono y
  aborta sin escribir si no encaja.
- Sin red, sonido, sensores ni telefonía: es el sistema gráfico
  con las apps del corpus, sobre el kernel Samsung.
- Restauración siempre posible con la copia del boot o firmware
  stock por Odin (modo download).
