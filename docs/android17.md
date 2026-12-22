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

## Peek: por qué sigue negro y qué se ha arreglado (2026-12-21, tarde)
- Causa del negro, medida: no es Choreographer ni Compose. Peek usa SplashScreen
  (`setKeepOnScreenCondition`): `onPreDraw` devuelve false hasta que
  `PeekApplication.h.g` (repositorio) deja de ser null. Ese estado lo llenan
  corrutinas en `Dispatchers.IO` que cargan `assets/peek/Brand.json` (3 MB) y
  `Localization.json` (1,5 MB). Sin datos no hay composición: la raíz Compose
  (`LayoutNode`) dibuja sin hijos, por eso cero `Canvas.draw*`. Choreographer/
  AndroidUiDispatcher funcionan (post + removeFrameCallback es lo normal).
- Fallos de VM encontrados en esa carga y portados (todos genéricos, no de Peek):
  - `String(byte[],int,int,Charset)`/`(byte[],Charset)`/`getBytes(Charset)` no
    existían: la cadena quedaba vacía y el JSON se leía como `length=0`
    (`ArrayIndexOutOfBounds` → la corrutina se cancelaba en silencio). Ahora
    decodifican/codifican UTF-8, ISO-8859-1, US-ASCII y UTF-16(BE/LE, BOM).
  - `HashMap$Values` (e `IdentityHashMap` vistas) no eran `Collection/Iterable`
    → `ClassCastException`.
  - Regex: `\x{h..h}`, lookahead/lookbehind (`(?=)(?!)(?<=)(?<!)`, lookbehind
    acotado como Java/ICU), intersección `[a&&[^b]]`, clases anidadas,
    `\p{..}`/`\P{..}` (categorías, scripts, propiedades Unicode con tablas de
    `regex-syntax`; POSIX Java ASCII; `java*`), grupos con nombre `(?<n>..)`.
  - `ByteArrayOutputStream.write` era O(tamaño) por escritura (cuadrático):
    4.697 ms → 26 ms para Brand.json. `size()` O(1).
  - `LockSupport` no existía (stub): `parkNanos` volvía al instante y los
    workers ociosos de kotlinx giraban 2,8 M veces robando el turno. Ahora
    park/parkNanos/parkUntil/unpark reales con permiso por hilo sobre el
    planificador (el worker cede el testigo en `Wait`).
  - `Runtime.availableProcessors()` devolvía 1: las tareas IO/Default hacían
    cola tras la primera. Ahora el número real de núcleos (M11: 8).
  - `write(int)` vs `write(byte[])` en FileOutputStream/Zip/GZIP/CRC32/Adler32
    se distinguía por «¿el entero es un handle de array?»: un byte cuyo valor
    coincidía con un array vivo se perdía (MODE_APPEND). Ahora por firma.
  - `Paint$FontMetricsInt` declarado; `getFontMetricsInt(null)` devuelve alto.
- Estado medido (host, sin traza): bloque Brand.json 10,1 s; Localization.json
  no termina en 30 s; captura aún solo barra/título (contenido 1 color). No hay
  excepciones. Peor frame 27 ms (antes ~700 ms).
- Siguiente cuello: velocidad bruta del intérprete (~1 µs por byte recorrido en
  el parser JSON de Peek, ~100× ART con JIT). No fingir la pantalla.
- Diagnóstico nuevo: `A2_TRACE_ONLY="Lclase;->metodo,..."` traza solo esas
  llamadas con argumentos, retorno, excepción y tiempo, a velocidad casi normal.
- Tests: 276 OK (3 fallos preexistentes en `da79bc2` corregidos).

## SystemUI de Android 17 (sustituye a la de Android 2.0)

- `crates/vm/src/gui/systemui17.rs`: barra de estado y barra de navegación de 3 botones
  dibujadas con los vectores originales de AOSP `android17-qpr2-release`
  (`ic_sysbar_back`, `ic_sysbar_home`, `ic_menu_moreoverflow_material` para la tecla MENÚ,
  `ic_wifi_signal_0..4`, `ic_mobile_4_4_bar`, `battery_unified_frame`), con un parser propio de
  `pathData` SVG (M L H V C S Q T A Z, relativos y abreviados).
- Medidas AOSP: barra de navegación 48dp, barra de estado 28dp (24dp + recorte de cámara del M11),
  reloj a la izquierda, wifi/cobertura/batería a la derecha; batería ≤15 % en rojo, cargando en verde.
- Edge-to-edge como Android 15+: las barras toman el color del contenido de la app y eligen iconos
  claros u oscuros por contraste.
- `run.sh` instala además todo APK de `android-17-local/instaladas/` (Peek 1.1.39 queda instalado).

## Peek: avances

- `List.subList()` es ahora una vista real: `clear/set/add/remove/addAll` escriben en la lista
  original (la slot table de Compose hace `subList(a, b).clear()`; antes daba UnsupportedOperation).
- Peek pinta su fondo real #F4F5F1 a pantalla completa; el contenido (texto/iconos) aún no:
  solo 2 grabaciones de RenderNode. Pendiente: recomposición tras cambios de estado.

## Cortina y Ajustes rápidos de Android 17

- Al deslizar hacia abajo desde la barra de estado se abre el panel de SystemUI 17: reloj grande y
  fecha, botones de Ajustes y Apagado, control de brillo y 8 baldosas (Internet, Bluetooth, Linterna,
  No molestar, Girar automáticamente, Modo avión, Ahorro de batería, Ubicación) con los iconos AOSP
  (`ic_qs_*`, `ic_location`, `ic_qs_footer_*`, `ic_brightness_full`), tarjetas de notificación
  agrupadas y botón «Borrar todo».
- Efectos reales: Internet/Modo avión cambian los iconos de la barra; No molestar pone el timbre en
  silencio (`getRingerMode`); Ahorro de batería tiñe la batería; el brillo escribe en
  `/sys/class/backlight/*` (M11) o atenúa el fotograma en el escritorio; la linterna usa
  `/sys/class/camera/flash/rear_flash` si el kernel lo expone; Ajustes abre la app; Apagado abre el
  menú de apagado.
- `apk-run --swipe x,y,x2,y2` pasa primero por SystemUI, igual que la ventana y el táctil del M11.

## WhatsApp como dispositivo vinculado

En un PC no hay telefonía, así que WhatsApp ofrece vincularse a un teléfono
con un código QR. Funciona sin modificar la app: claves con sus bibliotecas
nativas, conexión cifrada con el servidor (certificado verificado de verdad)
y QR legible por un lector externo.

- `sockets.rs`: `java.net` (direcciones, `Socket`, `SocketFactory`).
- `messages.rs`: `Message`/`Handler` con copias, tokens y tiempos.
- `zlib.rs`: `Deflater`/`Inflater` y sus streams.
- `spans.rs`: texto con estilo, spans propios de la app y `TextUtils`.

**Sin comprobar:** completar la vinculación con una cuenta real. La
integridad del dispositivo se informa como no disponible; no se falsifica.

**Pendiente:** iconos dentro del texto, diferencias visuales en la pantalla de
bienvenida, unos 3,3 GB de memoria y 60-75 s la primera vez (claves).
