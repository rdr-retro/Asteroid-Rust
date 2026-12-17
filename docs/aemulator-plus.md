# android2-rust en AEmulator Plus

Estado: **paquete preparatorio importable, sin boot demostrado.**
Nada de esto se ha ejecutado dentro de AEmulator Plus todavía.

## Qué espera AEmulator Plus

Referencia: `somerandomusernam2/AEmulator-Plus` (solo lectura),
`README.md`, `docs/import-format-support.md`, `docs/firefox-os.md`.

- Arranca imágenes reales Android 1.0–17 desde firmware: traduce el
  ARM viejo con QEMU parcheado, emula el binder del kernel, GPU y
  sonido del host. Host: Android 8+, arm64.
- Importa, entre otros: ZIP CWM/TWRP (también anidados), `system.img`
  ext2/3/4 y sparse, qcow2, factory `.tgz`, OTA `system.new.dat.br`,
  árboles rootfs y boot/recovery con ramdisk cpio
  (`docs/import-format-support.md`).
- Su plan de arranque genérico levanta los servicios del firmware
  (servicemanager, SurfaceFlinger, zygote; ver `docs/firefox-os.md`,
  donde la ruta sin framework existe solo para Firefox OS/factory-test
  detectados por `/system/b2g/b2g`). Es decir: espera un Android
  completo con `init`, `app_process`/zygote, `framework.jar`,
  SurfaceFlinger, HALs y bionic de la arquitectura guest (ARM 32-bit
  en Android 2.x), no un programa suelto.

## Qué es android2-rust hoy

Port en Rust del userspace Android 2: VM Dalvik propia, framework y
GUI Canvas en Rust (`crates/vm`), Launcher2 2.3.7 real dibujando
escritorio y all-apps, barra blanca clásica y cortina de
notificaciones, Music y notPipe reales dibujando primera pantalla.
Corre en host Linux (`apk-run`) y como librería arm64 en su APK host.

No es un firmware: no hay kernel, zygote, `system_server` ni
SurfaceFlinger reales, ni `core.jar`/`framework.jar`, ni bionic.
El framework vive dentro del proceso Rust que ejecuta los APK.

## Qué se preparó

`tools/aemulator/build-image.sh` genera, desde el estado actual:

- `system.img`: ext4 con raíz = contenido de `/system`:
  - `build.prop` Android 2.3.7 / API 10, `armeabi-v7a`.
  - `app/Launcher2.apk`, `app/Music.apk`, `app/notPipe.apk` (reales).
  - `fonts/DroidSans*.ttf` + NOTICE (Apache 2.0).
  - `etc/init.android2rust.rc`: servicio del port declarado y
    **disabled a propósito**; no hay binario que arrancar.
  - `framework/` y `bin/` con README explícitos de lo que falta.
- `android2-rust-aemulator-plus.zip`: `system.img` +
  `README-AEMULATOR.txt` + `SHA256SUMS`, para importar de una pieza.

El script verifica la imagen leyéndola con `debugfs` (build.prop y
los tres APK presentes). Si algún día hay binario guest ARM del
sistema, `ANDROID2_GUEST_BIN=/ruta ./build-image.sh` lo copia a
`/system/bin/android2-system`.

## Cómo importarlo (Raúl)

1. Instala AEmulator Plus en el teléfono (Android 8+, arm64).
2. **Add firmware** y elige `android2-rust-aemulator-plus.zip`
   (o `system.img` suelto).
3. **Start**. Hoy lo esperable es que la importación lo reconozca
   como Android 2.3.7 y el arranque falle o se quede sin servicios:
   no hay zygote ni SurfaceFlinger que levantar. El log de la VM
   (menú ⋮) dirá dónde para; ese log es el siguiente dato útil.

## Qué falta para que arranque de verdad

En orden de dependencias:

1. **Ejecutable guest ARM del port**: compilar el sistema Rust para
   ARM 32-bit (armeabi-v7a) enlazado contra bionic de Android 2.x o
   estático musl, que dibuje en `/dev/graphics/fb0` y lea input evdev
   que AEmulator expone al guest. Hoy `apk-run` es x86_64 host con
   ventana minifb y la librería del APK host es arm64/API 24+.
2. **Punto de entrada tipo init**: que AEmulator lo lance como
   servicio (o ruta sin framework, como Firefox OS, que hoy detecta
   solo `/system/b2g/b2g`; haría falta acuerdo/parche upstream o
   disfrazar la estructura, que no se ha hecho por honestidad).
3. **Binder/servicios**: si se quiere el plan genérico, hacen falta
   servicemanager, SurfaceFlinger, zygote/`app_process` y
   `framework.jar` reales — eso es portar el Android 2 completo,
   justo lo que Raúl descartó. La vía coherente con el port es la
   ruta sin framework: un solo programa Rust que es VM + framework +
   GUI, como Gecko en Firefox OS.
4. HALs de audio/sensores/telefonía si se quieren; la GUI básica no
   los necesita.

Conclusión directa: el paquete deja la estructura lista y prueba la
importación, pero el boot real depende del punto 1 y de una vía de
arranque sin framework en AEmulator Plus.
