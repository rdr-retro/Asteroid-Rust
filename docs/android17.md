# Android 17 / API 37 — hito inicial

- AOSP mínimo descargado fuera del repo: `frameworks/base` sparse/blobless, rama `android17-qpr2-release`, commit `008444ab4b0b846a884dcbe6de97d8d5cd4e7451` (2026-11-02), 71 MB. No todo AOSP.
- Android 17 = API 37, Cinnamon Bun (`VERSION_CODES.CINNAMON_BUN=37` en `core/java/android/os/Build.java`).
- App de prueba hecha por Muse: `tools/android17-test-app`, minSdk/targetSdk 37. No es app real de terceros.
- Fallo medido antes: `classes.dex: unsupported DEX version 039` (solo se aceptaba 035).
- Hecho: perfil automático Android17/API37 invisible, identidad Build, VERSION_CODES/VERSION_CODES_FULL, DEX 037-041 aceptado, opcodes modernos fa-ff decodificados.
- No hecho / no fingir: API Android 5-16 y 17 entera, invoke-custom/invoke-polymorphic ejecutándose, ART, native .so, Compose/AndroidX reales. Apps modernas fallarán claro por API/opcode que falte.

## App real target37: Peek 1.1.39 (2026-12-20)
- App real de terceros: Peek `com.plhery.peekdeliverytracker` 1.1.39 (versionCode 33), F-Droid, minSdk 31 / targetSdk 37, 13,2 MB, sha256 `d40d9c83…`. No es app de Muse.
- Fallos medidos en cadena y portados en Rust: `sun.misc.Unsafe` ausente → Unsafe real sobre campos (offsets registro, CAS, volátiles, allocateInstance, array base/scale) + AtomicReference/Atomic*Array; `Arrays.fill([JIIJ)V` (firmas range corregidas); Lifecycle «must be called on main thread» (`Looper.getThread()` devolvía null → hilo principal real); `Character.getType(I)I` (+ overloads int); `String.subSequence`.
- Cadena completa portada: Unsafe, AtomicReference/*Array/*FieldUpdater, Arrays.fill range, Looper.getThread, Character int, String.subSequence, multidex classes2 (4.284 clases extra), TimeUnit constantes+conversiones, Handler.createAsync, LocaleList, Locale.forLanguageTag, Float/Double.compare/min/max/sum, Paint.setHinting y setters modernos.
- Estado final hito: Peek entra en `PeekApplication.onCreate` con perfil Android 17 automático y avanza hasta inicializar Compose (`qf.<init>`), donde muere con NullPointerException sin mensaje. Aún no dibuja primera pantalla; no fingirla. Dalvik/Android 2 intacto (app test target37 sigue abriendo, captura).
- Test: `crates/vm/tests/unsafe_atomic.rs`.

## Peek hasta ComposeView (2026-12-21)
- Causa del NPE: `Typeface.DEFAULT` devolvía null; portadas constantes Typeface y estilos.
- Peek completa Application y MainActivity (onCreate/onStart/onResume), crea ComposeView/AndroidComposeView y termina ciclo sin excepciones; 175 frames, peor 19 ms en host.
- Aún no dibuja contenido Compose: captura 720x1560 solo barra/título, resto negro. Falta trazar Choreographer/onPreDraw/measure/Flow/coroutines. No dar por dibujada.
- Superficie moderna en `crates/vm/src/modern.rs`; 1.456 métodos referenciados registrados con superficie declarada, no implementaciones completas.
