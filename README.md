# ASTEROID

Android 2.x Compatibility Layer · Rust

ASTEROID ejecuta APK originales en un entorno gráfico propio. La primera fase cubre Android 2.x y toma Android 2.3.3 (API 10) como referencia. El soporte es parcial.

- [Matriz de compatibilidad](docs/ANDROID2_COMPATIBILITY.md)
- [Auditor de APK, pruebas de API y prioridades](docs/apk-audit.md)
- [Pruebas, aplicaciones y pendientes](docs/ASTEROID_PROGRESS.md)
- [Historial técnico](PORTING.md)
- [Project documentation](project-documentation/README.md) (en inglés: cómo funciona y cómo continuarlo)

En Ubuntu con los recursos locales preparados, usa `./run.sh` desde tu cuenta de escritorio. La ventana se puede redimensionar: la pantalla se recoloca y los iconos se escalan en vivo. La opción `--help` muestra los modos de arranque. Los APK del sistema, fuentes y recursos originales quedan fuera del repositorio. El primer arranque del escritorio intenta descargar Market 2 y verifica su SHA-256. Ejecuta solo APK de confianza. El aislamiento de datos está pendiente.

Las apps propias del sistema (pantalla de bloqueo y launcher) están en [`asteroid-apps/`](asteroid-apps/README.md).

## Mapa histórico del port

| AOSP (2.0_r1) | Rust crate (planned) | Notes |
|---|---|---|
| `prebuilt/android-arm/kernel/kernel-qemu` | unchanged | Goldfish/ARM Linux kernel, booted by QEMU |
| `bionic/` | FFI boundary | Rust std links the platform libc; no pure-Rust libc |
| `system/core/init` + `rootdir/init.rc` | `android-init` | Parses `init.rc`, spawns services, properties |
| `system/core` daemons (`vold`, `installd`, `debuggerd`, `toolbox`…) | one binary crate each | Same socket protocols (`vold`, `installd`) |
| `frameworks/base/libs/binder`, `cmds/servicemanager` | `binder` | Binder wire protocol + service registry |
| `frameworks/base/libs/{ui,surfaceflinger,audioflinger,utils}` | `surfaceflinger`, `audioflinger` | Services behind Binder, HAL via FFI to `hardware/` drivers |
| `hardware/{libhardware,libhardware_legacy,ril,msm7k}` | FFI/HAL boundary | Vendor drivers stay C; Rust calls them |
| `dalvik/vm` + `dalvik/libdex` | `dalvik-vm` | New Dalvik VM in Rust: DEX interpreter first, GC/monitors/JNI emulating Java object semantics |
| `dalvik/libcore` (Apache Harmony core classes) | — | Runs as dex bytecode from `core.jar` on the VM; Rust implements only the native methods (`OSFileSystem`, `Math`, `System`, …), not the Java classes — avoids reimplementing `ArrayList`/`HashMap`/`Calendar` etc. |
| `dalvik/dx`, `dexopt` tools | reimplemented in Rust | Host tools; Cargo replaces GNU Make/`Android.mk` build |
| `frameworks/base` Java framework | — | The original `framework.jar` dex executes on the VM unmodified; Rust provides dex-native overlays for platform services (`SystemClock`, `SystemProperties`, `Binder`, `Parcel`, …) rather than rewriting `Activity`/`View` in Rust. |
| `frameworks/base/services` (`SystemServer`) | `system-server` | AMS, PMS, WMS, … as Rust services registered with Binder |
| `packages/apps/*` | **unchanged** | Original APKs/DEX run on top — that is the point of the port |
| `external/` (SQLite, WebKit, ICU…) | crates/FFI | Third-party C/C++; wrap or use existing Rust crates, do not rewrite |

## Phases

1. **DEX parser** (`crates/dex`, done first): read `classes.dex` exactly
   like `libdex` — header, string/type/proto/field/method ids.
2. **Dalvik VM skeleton**: class loading from DEX, interpreter loop,
   object model + GC, monitors, JNI entry points.
3. **libcore**: boot classes (`java.lang.Object/String/Math`, collections…).
4. **Binder + servicemanager** in Rust (wire-compatible), then
   `system-server` services one by one.
5. **Native daemons** (`init`, `vold`, `installd`, SurfaceFlinger…) in Rust.
6. **Framework**: `android.*` APIs in Rust; boot the original system
   image layout (`/system/framework`, `/system/app`…) in QEMU and run
   the original `packages/apps` APKs.

## QEMU target

- Kernel: `~/android-2.0-aosp/prebuilt/android-arm/kernel/kernel-qemu-armv7`
  (ARMv7, matches the `armv7-linux-androideabi` userland — `kernel-qemu` is ARMv5/ARM926
  and would *not* execute ARMv7 binaries; using it is a latent bug).
  Pending: a bootable ramdisk/rootfs to run a "hello world" on the 2.6.29 kernel and
  confirm the Rust std works on it. `armv7-linux-androideabi` and
  `armv5te-unknown-linux-gnueabi` Rust targets are installed (rust-std
  components) and the workspace compiles for both — verified
  `cargo build --workspace --target armv7-linux-androideabi` and
  `--target armv5te-unknown-linux-gnueabi` (libraries; the `asteroid-init`
  CLI binary in `crates/init/cli` is built for the host and its e2e tests
  run via `cargo test --manifest-path crates/init/cli/Cargo.toml`).
  Remaining: a C cross-compiler for
  linking (only binutils installed) and a bootable ramdisk/rootfs.
- Userland built as `armv7-linux-androideabi` (Bionic) or static musl
  for the standalone Rust services, packaged in a ramdisk/system image
  following the 2.0 layout.

## Raspberry Pi Zero (ARMv6) Target

**Hardware:** Raspberry Pi Zero v1.2/v1.3 (BCM2835, ARM1176JZF-S, ARMv6, 512MB RAM)

**Rust target:** `arm-unknown-linux-gnueabihf` (ARMv6 with VFPv2 hard float)

**Build status:** Infrastructure complete, cross-compilation ready

### Quick Start (on Linux build machine)

```bash
# Install dependencies
sudo apt-get install -y rustup gcc-arm-linux-gnueabihf qemu-system-arm parted dosfstools e2fsprogs

# Add ARMv6 target
rustup target add arm-unknown-linux-gnueabihf

# Build image
./scripts/build_rpi_image_linux.sh

# Flash to SD card
sudo dd if=output/android-rust-rpi-zero.img of=/dev/sdX bs=4M status=progress conv=fsync
```

### Image Structure

```
android-rust-rpi-zero.img (1GB)
├── BOOT (FAT32, 128MB)
│   ├── bootcode.bin          # GPU bootloader
│   ├── start.elf             # GPU firmware
│   ├── fixup.dat             # GPU memory fixup
│   ├── kernel.img            # Linux kernel (zImage)
│   ├── bcm2708-rpi-zero.dtb  # Device tree
│   ├── config.txt            # Boot configuration
│   └── cmdline.txt           # Kernel command line
└── ROOTFS (EXT4, ~896MB)
    ├── init → /system/bin/asteroid-init
    ├── sbin/init → /system/bin/asteroid-init
    ├── system/
    │   ├── bin/
    │   │   ├── asteroid-init   # Our Rust init (ARMv6)
    │   │   ├── servicemanager  # Placeholder
    │   │   ├── vold            # Placeholder
    │   │   ├── netd            # Placeholder
    │   │   ├── debuggerd       # Placeholder
    │   │   ├── system_server   # Placeholder
    │   │   ├── app_process     # Placeholder
    │   │   ├── adbd            # Placeholder
    │   │   ├── sh              # Shell
    │   │   └── toybox          # Toybox (placeholder)
    │   ├── lib/
    │   ├── framework/
    │   ├── app/
    │   └── etc/
    ├── data/
    ├── cache/
    └── etc/
        ├── init.rc             # Android init script
        ├── fstab
        ├── passwd
        └── group
```

### Required for Full Android Boot

1. **Custom BCM2835 kernel** with Android config (`CONFIG_ANDROID_BINDER_IPC`, `CONFIG_ASHMEM`, etc.)
2. **Binder kernel module** for IPC
3. **Real Android services** (servicemanager, vold, netd, etc.) ported to Rust
4. **Toybox/busybox** for shell utilities
5. **SurfaceFlinger** with VideoCore IV driver
6. **Dalvik VM** integration for DEX execution

See `RPI_ZERO_BUILD.md` for detailed documentation.

## Status real (verificado 2026-12-17)

Sin porcentajes inventados. El progreso se mide por subsistema con tests y por
hitos de arranque demostrados. Inventario completo y siguiente paso exacto en
`PORTING.md`.

| Subsistema | Estado real | Qué hay realmente |
|---|---|---|
| DEX parser (`crates/dex`) | Parser real | Header, ids, class defs, opcodes, dexdump; validado contra DEX del AOSP que están fuera del repo. |
| Dalvik VM (`crates/vm`) | Intérprete parcial | Muchos nativos funcionan, pero sin heap compartido entre hilos reales, sin GC con raíces por hilo, sin monitores completos, sin class loaders, sin dexopt/odex, sin JNI completo. No ejecuta core.jar/framework.jar reales. |
| libcore boot clases | Ausente | No hay core.jar/framework.jar en el repo. |
| Binder + servicemanager (`crates/binder`) | Parcial | Wire protocol, Parcel, driver en proceso, ServiceManager. Sin /dev/binder del kernel ni socket Unix para host/QEMU. |
| Init (`crates/init`) | Parcial | Parser y executor contra root aislado. Falta mount/chown/mknod/mkdir según init.rc. |
| Daemons nativos (servicemanager, vold, installd, netd, debuggerd, adbd, app_process/zygote, sh) | Ausente | Todos son scripts placeholder (`sleep infinity`) en `rpi-image/rootfs/system/bin`. |
| Framework android.* + SystemServer (`crates/framework`) | Juguete | 18 servicios como objetos en memoria, no procesos reales ni Binder entre procesos. |
| Gráficos e input | Ausente | Sin SurfaceFlinger, gralloc, framebuffer, Canvas, WindowManager, InputManager. |
| Audio, RIL, wifi, bluetooth, GPS, cámara, sensores, USB, media | Ausente | Sin HAL ni FFI documentada. |
| Imagen QEMU arrancable | Ausente | Sin ramdisk/system.img/data.img, sin script único de arranque hasta el Launcher. |
| Raspberry Pi Zero | Ausente | Sin kernel BCM2835 con binder/ashmem, sin imagen SD. |

### Arranque

- No arranca hasta el Launcher ni en QEMU (Goldfish ARM) ni en Raspberry Pi Zero.
- `init.rc` original falla: `mount /proc` da "Invalid argument".
- Sin mount/mknod/mkdir solo levanta los placeholders de `system/bin`.
- No hay entorno gráfico: ni SurfaceFlinger, ni launcher, ni un solo APK en el rootfs.

### Reproducibilidad de tests

- `cargo test --workspace` pasa en un clon limpio sin el árbol AOSP externo.
- 27 archivos leían `../../../android-2.0-aosp/…`: esas pruebas están `#[ignore]` con motivo (ver HITO 1 / PORTING.md).
- Los tests de `asteroid-init` usan directorios temporales aislados y pasan en paralelo.
- `crates/init/cli` es miembro del workspace (`CARGO_BIN_EXE_asteroid-init` resuelve).
- LICENSE: GPL-3.0-only. CI: `.github/workflows/ci.yml` (host + ARM cross-check).

### Qué NO es cierto (corregido en esta sesión)

- El index.html y este README decían "~99%" y fases "completas" (DEX, VM, libcore, Binder, init, framework, 334 tests). Eso es falso: ningún hito de arranque está demostrado y la mayoría de subsistemas están ausentes o a mitad.

## Hitos pendientes (en orden)

Ver `PORTING.md` para el inventario AOSP → crate, el estado real de cada
subsistema y el siguiente paso exacto de cada hito.

- HITO 0 — Auditoría honesta (PORTING.md, index.html, README corregidos): **hecho**.
- HITO 1 — Reproducibilidad (tests #[ignore], init paralelo, CI): **hecho**.
- HITO 2 — Init y servicios nativos reales.
- HITO 3 — Dalvik VM completa.
- HITO 4 — Framework y SystemServer reales.
- HITO 5 — Gráficos e input.
- HITO 6 — Resto de subsistemas.
- HITO 7 — Imagen QEMU arrancable en un comando.
- HITO 8 — Raspberry Pi Zero.
- HITO 9 — Compatibilidad demostrada con APK de API 5.

## Licencia

El código propio de ASTEROID se distribuye bajo la **GNU General Public
License versión 3.0 exclusivamente** (`GPL-3.0-only`). Se permite usarlo,
modificarlo y redistribuirlo, también con fines comerciales, cumpliendo los
términos de [LICENSE](LICENSE). El [NOTICE](NOTICE) identifica el material de
terceros y sus licencias. Las licencias de las versiones anteriores permanecen
vigentes para quienes recibieron esas versiones.
