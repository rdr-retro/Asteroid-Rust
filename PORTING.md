# PORTING.md — Android 2.0 (AOSP android-2.0_r1) → Rust port

Estado real y honesto del port. Este archivo es el único punto de verdad
sobre qué está hecho, qué está parcial y qué está ausente. Se actualiza al
final de cada sesión. Ningún porcentaje inventado: el progreso se mide por
subsistema con tests y por hitos de arranque demostrados.

## Reglas (innegociables)

1. No placeholders, ni stubs que devuelven OK, ni `sleep infinity`, ni
   servicios de mentira. Lo que no está implementado falla ruidosamente y se
   anota aquí como pendiente.
2. Nada de porcentajes inventados.
3. Nada se marca como "hecho" sin demostrarlo: test que pasa en un clon
   limpio y, cuando toque arranque, log de boot + captura reales.
4. Hitos pequeños y verificables, en orden de dependencias. Commits pequeños.
5. AOSP android-2.0_r1 es la referencia: se lee el código original antes de
   portar cada pieza y se respetan sus protocolos (Binder, sockets de
   vold/installd, init.rc, DEX/odex). No se inventan protocolos nuevos.
6. No se cambia la licencia sin preguntar. No se suben binarios ni el árbol
   AOSP al repo.

## Matriz AOSP android-2.0_r1 → crate Rust

| AOSP (2.0_r1) | Crate / path | Estado | Comentario real |
|---|---|---|---|
| `prebuilt/android-arm/kernel/kernel-qemu` | — (kernel se mantiene) | ausente | No hay kernel propio en el repo; QEMU usa el kernel de AOSP si se consigue. |
| `bionic/` | — | ausente | No hay libc Rust. Los binarios Rust usan `libc` crate sobre el host Linux; para ARM falta toolchain C de enlace. |
| `system/core/init` + `rootdir/init.rc` | `crates/init` | parcial | Parser y executor contra root aislado. Falta: orden de args de `mount` según init.rc, `mkdir` tolerante a EEXIST, `mknod`, chown/chmod reales, symlinks, propiedades, triggers y restart/onrestart de verdad; cli no es miembro del workspace. |
| daemons `servicemanager`, `vold`, `installd`, `netd`, `debuggerd`, `adbd`, `toolbox/sh`, `app_process/zygote` | `rpi-image/rootfs/system/bin/*` | ausente | Todos son scripts placeholder (`echo ...; sleep infinity`). Ningún binario Rust real. |
| `frameworks/base/libs/binder`, `cmds/servicemanager` | `crates/binder` | parcial | Wire protocol + in-process driver + ServiceManager. Falta: transporte real `/dev/binder` del kernel y socket Unix para host/QEMU sin binder. |
| `frameworks/base/libs/{ui,surfaceflinger,audioflinger,utils}` | — | ausente | No existe SurfaceFlinger ni gráfico alguno. |
| `hardware/{libhardware,libhardware_legacy,ril,msm7k}` | — | ausente | Sin HAL ni FFI documentada. |
| `dalvik/vm` + `dalvik/libdex` | `crates/dex`, `crates/vm` | parcial | dex: parser real. vm: intérprete con muchos natives, pero heap NO compartido entre hilos reales (VM clonada por hilo), sin GC correcto con raíces por hilo, sin monitores/wait/notify completos, sin class loaders reales, sin dexopt/odex, sin JNI completo. |
| `dalvik/libcore` (Java clases boot) | — | parcial | Clases Java vienen como dex de `core.jar`/`framework.jar` (no hay ni una sola .dex/.jar en el repo); VM ejecuta overlays Rust nativos, no las clases Java de libcore reimplementadas. |
| `dalvik/dx`, `dexopt` | — | ausente | Sin herramientas host. |
| `frameworks/base` Java framework | — | ausente | `framework.jar` no está en el repo. Rust no provee overlays reales de `Activity`/`View`. |
| `frameworks/base/services` (SystemServer) | `crates/framework` | parcial | 18 servicios como objetos de juguete en memoria (&mut self Binder handlers), no procesos reales, no Binder entre procesos. |
| `packages/apps/*` (Launcher, Settings, Browser, Market) | — | ausente | Ningún APK en el rootfs. El Launcher original no arranca ni se ve. |
| `external/` (SQLite, WebKit, ICU…) | — | ausente | Sin crates ni FFI. |
| Gráficos: SurfaceFlinger, gralloc, framebuffer | — | ausente | No hay entorno gráfico. |
| Input: evdev (teclado/ratón/táctil) | — | ausente | No hay InputManager. |
| Audio: AudioFlinger | — | ausente | No hay audio. |
| RIL/telefonía, wifi, bluetooth, GPS, cámara, sensores, vibrador, USB, media | — | ausente | Sin HAL. |
| SQLite / ICU | — | ausente | Sin crates. |

## Estado de los tests (sin ~/android-2.0-aosp, clon limpio)

- `cargo test --workspace`: **pasa** en clon limpio sin AOSP externo (verificado).
- 27 archivos leían `../../../android-2.0-aosp/…`: esas pruebas están `#[ignore]` con motivo escrito (ver `crates/vm/tests/*.rs` y `crates/init/tests/parser.rs`). Los tests que no dependen de AOSP siguen corriendo.
- Tests de `android2-init`: directorios temporales aislados por test (`temp_dir`/`temp_root` con `process::id()` + `AtomicU64` + tag); pasan en paralelo sin races.
- `crates/init/cli` es miembro del workspace (`CARGO_BIN_EXE_android2-init` resuelve desde la raíz).
- CI: `.github/workflows/ci.yml` (host: build+test+clippy; ARM: `cargo check --target` para `armv7-linux-androideabi` y `arm-unknown-linux-gnueabihf`).
- LICENSE: pendiente.

## Estado del arranque

- `init.rc` original falla: `mount /proc` da "Invalid argument".
- Sin mount/mknod/mkdir solo levanta los placeholders de `system/bin`.
- No hay entorno gráfico: ni SurfaceFlinger, ni launcher, ni APK en el rootfs.
- QEMU (Goldfish ARM) ni Raspberry Pi Zero arrancan hasta el Launcher.

## HITO 1 — Reproducibilidad: completo

Hecho:
1. Tests AOSP-dependientes marcados `#[ignore]` con motivo; `cargo test --workspace` pasa sin AOSP.
2. Carreras de init en paralelo arregladas (temp dirs únicos por test).
3. `crates/init/cli` añadido al workspace.
4. CI de GitHub Actions añadida (build + test host, cross-check ARM).

## Próximos hitos (pendientes, sin fecha)

- HITO 2: Init y servicios nativos reales (servicemanager, vold, installd, netd, debuggerd, adbd, toolbox/sh, app_process/zygote) en crates propias, protocolos idénticos al AOSP, Binder entre procesos real (/dev/binder cuando exista, socket Unix para host/QEMU).
- HITO 3: Dalvik VM completa (heap compartido, GC con raíces por hilo, monitores completos, carga de clases desde core.jar/framework.jar, dexopt/odex, JNI).
- HITO 4: Framework y SystemServer reales (procesos propios, Binder entre procesos, PackageManager, ActivityManager).
- HITO 5: Gráficos e input (SurfaceFlinger, gralloc, framebuffer, Canvas 2D, arsc, WindowManager, InputManager evdev, boot animation, Launcher original).
- HITO 6: Audio, RIL, wifi, bluetooth, GPS, cámara, sensores, vibrador, USB, media, WebKit, SQLite, ICU.
- HITO 7: Imagen QEMU arrancable en un comando (ramdisk + system.img + data.img, layout 2.0).
- HITO 8: Raspberry Pi Zero (kernel BCM2835, binder, ashmem, framebuffer, imagen SD).
- HITO 9: Compatibilidad demostrada con APK reales de API 5.

- HITO 2: Init y servicios nativos reales (servicemanager, vold, installd, netd, debuggerd, adbd, toolbox/sh, app_process/zygote) en crates propias, protocolos idénticos al AOSP, Binder entre procesos real (/dev/binder cuando exista, socket Unix para host/QEMU).
- HITO 3: Dalvik VM completa (heap compartido, GC con raíces por hilo, monitores completos, carga de clases desde core.jar/framework.jar, dexopt/odex, JNI).
- HITO 4: Framework y SystemServer reales (procesos propios, Binder entre procesos, PackageManager, ActivityManager).
- HITO 5: Gráficos e input (SurfaceFlinger, gralloc, framebuffer, Canvas 2D, arsc, WindowManager, InputManager evdev, boot animation, Launcher original).
- HITO 6: Audio, RIL, wifi, bluetooth, GPS, cámara, sensores, vibrador, USB, media, WebKit, SQLite, ICU.
- HITO 7: Imagen QEMU arrancable en un comando (ramdisk + system.img + data.img, layout 2.0).
- HITO 8: Raspberry Pi Zero (kernel BCM2835, binder, ashmem, framebuffer, imagen SD).
- HITO 9: Compatibilidad demostrada con APK reales de API 5.
