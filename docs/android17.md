# Android 17 / API 37 — hito inicial

- AOSP mínimo descargado fuera del repo: `frameworks/base` sparse/blobless, rama `android17-qpr2-release`, commit `008444ab4b0b846a884dcbe6de97d8d5cd4e7451` (2026-11-02), 71 MB. No todo AOSP.
- Android 17 = API 37, Cinnamon Bun (`VERSION_CODES.CINNAMON_BUN=37` en `core/java/android/os/Build.java`).
- App de prueba hecha por Muse: `tools/android17-test-app`, minSdk/targetSdk 37. No es app real de terceros.
- Fallo medido antes: `classes.dex: unsupported DEX version 039` (solo se aceptaba 035).
- Hecho: perfil automático Android17/API37 invisible, identidad Build, VERSION_CODES/VERSION_CODES_FULL, DEX 037-041 aceptado, opcodes modernos fa-ff decodificados.
- No hecho / no fingir: API Android 5-16 y 17 entera, invoke-custom/invoke-polymorphic ejecutándose, ART, native .so, Compose/AndroidX reales. Apps modernas fallarán claro por API/opcode que falte.
