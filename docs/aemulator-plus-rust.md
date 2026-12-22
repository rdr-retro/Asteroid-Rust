# AEmulator Plus + asteroid-rust

Fecha: 2026-12-18. Repo analizado: somerandomusernam2/AEmulator-Plus,
commit local be052f3 «Version 0.0.0.3.22», clon de solo lectura.
No se sube nada a ese repo; solo se toca rdr-retro/Asteroid-Rust.

## Qué es AEmulator Plus

App Android (GPL-3.0, fork de uxazu/AEmulator) que arranca imágenes
reales de Android 1.0-17 desde un firmware que aporta el usuario
(system.img, qcow2, ZIP CWM/TWRP, factory tgz, sparse, ISO x86...).
Traduce el ARM del guest con un QEMU parcheado, emula el binder del
kernel, dibuja con la GPU del teléfono y suena por la pila de audio
de Android, todo dentro de una app normal. Requisitos: Android 8+,
arm64-v8a, 1-3 GB por firmware. Build con JDK 21 + Android SDK 36
(`./gradlew copyReleaseApks`).

Su plan genérico de arranque levanta servicemanager, SurfaceFlinger
y zygote del guest; por eso el paquete anterior de asteroid-rust
falló con «no Android framework (framework.jar) and no native
MMI/FTM test program»: asteroid-rust no es un firmware, es VM
Dalvik + framework + GUI en un proceso Rust.

## Dónde enganchar el motor Rust

No como firmware guest en QEMU, sino como motor alternativo dentro
de la app anfitriona, en paralelo al motor QEMU:

1. Entrada nueva en la biblioteca: «Android2Rust» junto a los ROM.
2. Al abrirla, la app descarga el paquete del sistema desde la
   release de GitHub de rdr-retro/Asteroid-Rust
   (`asteroid-rust-system-<version>.zip` + `.sha256`), verifica el
   hash y lo descomprime en su almacenamiento interno.
3. La librería nativa arm64 del port (`libasteroid_app.so`, crate
   `crates/android-app`) se carga con `System.loadLibrary` dentro
   de try/catch Throwable: si falla, pantalla de error con el log,
   nunca cierre silencioso (lección del APK 0.1.1/0.1.2 en el
   Xperia 5 III de Raúl).
4. La superficie y el tacto los pone la UI de VM de AEmulator
   (barra, temas, logs); el port pinta su framebuffer 320x480 con
   barra blanca Froyo y recibe clics/arrastres como en el host
   NativeActivity actual.
5. Las apps del sistema salen del paquete descargado (Launcher
   Froyo 2.2, Settings, Browser, Gallery, Contacts, Phone, Mms,
   DeskClock, Email, Camera, Music, Calculator, Torch, notPipe),
   no embebidas en el APK modificado: actualizar el sistema es
   publicar una release nueva, sin recompilar la app.

## Licencia

AEmulator Plus es GPL-3.0: la app modificada, si se distribuye,
debe distribuirse con su código fuente bajo GPL-3.0 y avisos de
modificación. El propio repo advierte de una auditoría de
licencias pendiente sobre precompilados. asteroid-rust es CC BY-NC-SA
4.0, que prohíbe el uso comercial y **no es compatible con GPL-3.0**:
para distribuir un binario que los una hace falta que los titulares de
asteroid-rust den un permiso aparte para ese caso. Las apps del paquete son
originales de AOSP y de Android Market 2: cada una con su
licencia; ES File Explorer (propietario) queda fuera del paquete.

## Estado y bloqueo

- Paquete del sistema: generado con
  `tools/aemulator-rust/package-system.py`, manifiesto con
  versión y sha256 por archivo.
- Release: el conector de GitHub no crea releases ni sube
  binarios. `.github/workflows/release-system.yml` genera el
  paquete y crea la release al empujar un tag `system-v*`.
  Paso de Raúl: `git tag system-v0.1.0 && git push origin system-v0.1.0`
  desde un clon con los binarios del corpus (o dejar que CI los
  tome de `crates/android-app/assets` y `corpus/` si se suben).
- App modificada: el clon de AEmulator-Plus falló una
  comprobación de riesgo de ejecución al descargarlo, así que no
  se ha modificado ni compilado su código sin confirmación
  expresa de Raúl. Con su sí, el trabajo es: actividad/modo
  Android2Rust en la app, descargador con verificación hash,
  carga protegida de la .so, build con JDK 21/SDK 36 y prueba en
  emulador antes de entregar APK.

## Actualización 2026-12-18 (confirmación de Raúl)

- Repo privado `rdr-retro/aeplus-android2rust`: creación intentada,
  GitHub devuelve 403 a la integración al crear repositorios. Raúl
  debe crearlo privado y dar acceso, o subir el árbol desde su Mac.
- Modificación local hecha sobre AEmulator-Plus `be052f3`:
  `Android2RustActivity` descarga el sistema de la release, verifica
  SHA-256, descomprime y carga `libasteroid_app.so` protegida con
  pantalla de error. Parche y README del fork en files/aemulator-rust.
- Build completo no conseguido en esta máquina: Gradle no puede bajar
  su distribución/dependencias (proxy rompe el túnel HTTPS de Java).
  La actividad sí compila con javac contra API 36. Sin APK probado.
- Falta: release creada con el zip+sha256, puente superficie/tacto
  con la UI de VM, y build en una máquina con red Java normal.

## Sistema embebido y puente superficie/tacto (2026-12-18)

El APK AEPlus modificado ya no depende de la release de GitHub:
el paquete del sistema va embebido en assets, se verifica su
SHA-256 al abrir, se descomprime y `Android2RustActivity`
(SurfaceView) pasa superficie y tacto al motor Rust por JNI
(`nativeStart/nativeTouch/nativeKey/nativeStop` en
`crates/android-app`), que arranca el Launcher 2.2 del paquete
con todas sus apps registradas y pinta 320x480 escalado con
barra Froyo. APK 139 MB sha256 64e9577b…, firma v2+v3 y
zipalign verificados, sin prueba en hardware/emulador arm64.
