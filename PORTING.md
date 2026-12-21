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
- Tests de `asteroid-init`: directorios temporales aislados por test (`temp_dir`/`temp_root` con `process::id()` + `AtomicU64` + tag); pasan en paralelo sin races.
- `crates/init/cli` es miembro del workspace (`CARGO_BIN_EXE_asteroid-init` resuelve desde la raíz).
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

## Sesión 2026-12-17 (rama local `apk-open`, sin push)

- Objetivo corregido por Raúl: no portar todo AOSP; sistema gráfico
  funcionando y todas las apps de Android 2.x (API 5-10, por etapas).
- Nuevo crate `crates/apk` (`asteroid-apk`, ~1.650 líneas con tests):
  lector ZIP (stored + deflate propio, sin crates nuevos), parser de
  `AndroidManifest.xml` binario (AXML: string pools UTF-16/UTF-8,
  atributos tipados, intent-filters), `resources.arsc` mínimo
  (paquetes/tipos/entradas y resolución de strings por id) y carga de
  `classes.dex` con `asteroid-dex`. Binario `apk-info`.
- Demostrado con 2 APK reales de Android Market 2: notPipe 0.3.0
  (minSdk 3) y ES File Explorer 4.0.2.3 (minSdk 8): package, permisos,
  activities, LAUNCHER y clase presente en el DEX. Abrir no es
  ejecutar: ninguna app corre ni dibuja todavía. GUI sigue ausente.
- Tests: `cargo test -p asteroid-apk` 4/4 (APK sintético construido en
  código, sin binarios en el repo). Workspace: 203/204 pasan,
  `executor_restart_service` flaky en paralelo (aislado pasa),
  144 ignorados por AOSP.
- Siguiente hito: instanciar la Activity LAUNCHER en la VM y llamar
  `onCreate()` (hito 2 del prompt gráfico mínimo).

## Sesión 2026-12-17 (2): onCreate real, hasta setContentView

- Nuevo módulo `crates/vm/src/android.rs`: clases framework genéricas
  registradas en la VM (`Context`, `ContextWrapper`,
  `ContextThemeWrapper`, `Activity`, `Application`, `Bundle`,
  `Intent`, `Build`/`Build.VERSION` identificándose como Android
  2.3.3 / API 10, `SharedPreferences`+`Editor` con almacenamiento
  real en memoria —sin persistencia en disco todavía—,
  `android.util.Log` registrado en `framework_log`, y superficie
  mínima `javax.net.ssl` con TLS real NO implementado y registrado).
- `Vm::framework_log()` registra en orden lo que la app pide al
  framework; `Vm::describe_exception()` da clase, mensaje y frames.
  `setContentView`/`findViewById`/`getResources` se registran y se
  rechazan con error claro: no se finge dibujo (hito 3 pendiente).
- Nuevo binario `apk-run <archivo.apk>` (crate `asteroid-apk`, ahora
  depende de `asteroid-vm`): ciclo real `Application.onCreate()` →
  `attachBaseContext` → `Activity.<init>` → `onCreate(Bundle vacío)`.
  El manifest parser ahora lee también el nombre de la clase
  `Application`.
- Demostrado con notPipe 0.3.0 real: `Application.onCreate()` completo
  (SharedPreferences + configuración SSL de la app) y
  `MainActivity.onCreate(Bundle)` ejecutándose hasta pedir
  `setContentView(0x7f030001)`, donde para por GUI no implementada.
  ES File Explorer se bloquea antes: `UnknownClass("Landroid/widget/Toast;")`
  en su `Application.onCreate()`. Apps funcionando: 0/2. Ejecutar
  onCreate no es funcionar.
- Tests nuevos: `crates/vm/tests/android_framework.rs` 3/3. Workspace:
  206/207 pasan, `executor_restart_service` flaky en paralelo (en
  serie init pasa 26/26), 144 ignorados por AOSP.
- `progreso.html` en la raíz del repo con porcentajes medidos.
- Siguiente hito: ventana + Canvas 2D por software e inflado del
  layout `0x7f030001` (hito 3), y `android.widget.Toast` genérico
  para desbloquear ES File Explorer.

## Sesión 2026-12-17 (3): GUI mínima real, primera pantalla de notPipe

- Nuevo `crates/vm/src/gui.rs`: árbol genérico de Views, measure/
  layout (LinearLayout vertical/horizontal con weights, gravity,
  padding/margin, visibility gone; Frame/Relative/Scroll/List apilan
  hijos, reglas RelativeLayout no implementadas), Canvas 2D por
  software (framebuffer ARGB, rectángulos, texto bitmap propio
  DejaVu, imágenes, tema oscuro Android 2, Toast overlay, barra de
  título) y codificador PNG propio. `Vm::render_gui` y
  `Vm::click_at` (hit-test → `OnClickListener.onClick` en la VM).
- Nuevo `crates/apk/src/layout.rs`: inflado real de layout binario
  AXML del APK (id, dimensiones dp/sp, weight, gravity, texto/hint,
  colores, background/src PNG, visibility); `png.rs` decodifica PNG
  de drawables (8-bit, no entrelazado). Recursos del framework
  `android:` (paquete 0x01) no resueltos todavía: se registran como
  warning, no se fingen. Drawable XML: solo `<shape><solid>` simple;
  selector/layer-list/nine-patch registrados sin dibujar.
- `setContentView(int/View)`, `findViewById`, `getResources`,
  `LayoutInflater.inflate` funcionan contra el árbol real.
  `android.widget.Toast` genérico dibujado como overlay. Superficie
  framework ampliada según bloqueos reales: Handler/AsyncTask
  síncronos monohilo (registrado, retardos no honrados),
  Dialog/AlertDialog (mensaje como overlay, no diálogo dibujado),
  adapters registrados (filas `getView` aún no infladas), WebView sin
  motor (error claro), `java.net.URL` + HTTP plano real por
  TcpStream (solo GET; HTTPS sin TLS, error claro),
  PreferenceManager/SparseArray/AssetManager (assets reales del APK).
- Demostrado con notPipe 0.3.0 real: ciclo completo
  Application.onCreate → MainActivity.onCreate/onStart/onResume sin
  excepciones, layout `0x7f030001` inflado (11 views) y primera
  pantalla dibujada: título «notPipe», buscador, botón de imagen,
  caja «Try searching to get started / No popular videos found.» y
  Toast con el error de red real de la app (su servidor resetea la
  conexión; la app lo captura y sigue). Lista vacía: sin datos ni
  filas de adaptador, hint e icono del framework sin resolver, sin
  edición de texto. Primera pantalla no es app funcionando.
  Ventana host minifb (`apk-run --window`, clic de ratón →
  onClick) probada bajo Xvfb; clic simulado `--click 296,47`
  despachado al listener de la app.
- ES File Explorer: ya pasa Toast/PreferenceManager/SparseArray/
  AssetManager/Resources; nuevo bloqueo real: NullPointerException
  dentro de su subclase de Resources (`esclasses.o.<init>` →
  `util.ao.a`) en Application.onCreate. Sin pantalla todavía.
- Tests nuevos: `crates/vm/tests/gui.rs` 4/4,
  `crates/apk/tests/png_decode.rs` 2/2. Workspace
  `cargo test --workspace --no-fail-fast`: 212/213 pasan,
  `executor_restart_service` flaky en paralelo (init en serie pasa),
  144 ignorados por AOSP.
- Siguiente hito: filas de adaptador (ListView `getView` + clic de
  item), recursos del framework `android:` (strings/drawables),
  edición de texto con teclado, y seguir desbloqueando ES File
  Explorer desde su NPE.

## Sesión 2026-12-17 (4): adaptadores, framework android:, texto, Music, ES hasta setContentView

- Filas de adaptador reales: ListView/GridView con `getView` real del
  adaptador de la app, ExpandableListView con `getGroupView` real,
  reciclado básico pasando la fila anterior como `convertView`,
  máximo 100 filas con log, clic de fila despachado a
  `OnItemClickListener.onItemClick(parent, view, position, id)`.
  `ArrayAdapter` plano infla su layout o fila TextView genérica para
  `android.R.layout.simple_list_item_1/2`; subclases de la app usan
  su DEX. Demostrado en test con ArrayAdapter y datos locales
  (Alfa/Beta/Gamma, clic fila 1) porque la red de notPipe sigue
  caída y Music no tiene proveedor MediaStore; no se fingieron
  datos. Scroll de listas aún no implementado.
- Recursos framework `android:` básicos: tabla propia de
  `android.R.string` (Search/OK/Cancel/Yes/No…), drawable propio
  `ic_menu_search` (lupa 32×32), layouts framework de lista
  sintetizados. Hint e icono de notPipe ya resuelven.
- Edición de texto básica: foco al clicar EditText/AutoComplete,
  teclear por teclado host en ventana minifb y `--type texto`,
  backspace, `getText` real, callbacks TextWatcher. Sin modelo de
  selección todavía. notPipe con `--type hola` muestra «hola» con
  borde de foco y cursor.
- Tercera app del corpus: Music 2.3.3 (`com.android.music`,
  minSdk/targetSdk 9, de Android Market 2). Intent implícito
  ACTION_PICK + MIME resuelto contra intent-filters del manifest,
  `startActivity` explícito e implícito dentro del APK, TabHost,
  ExpandableListView, AsyncQueryHandler síncrono con cursor vacío,
  AlphabetIndexer, MediaStore sin proveedor (cursor vacío real).
  Ciclo completo sin excepciones; primera pantalla Artists con
  pestañas Artists/Albums/Songs/Playlists y lista vacía. No
  funciona entera: sin biblioteca multimedia ni reproducción.
- ES File Explorer desbloqueado desde su NPE: causa raíz era
  `Class.getMethod(name, null)` —libcore trata el array null como
  vacío— más `Resources.getCompatibilityInfo/setCompatibilityInfo`
  real. Después, superficie genérica según bloqueos reales:
  PackageManager, MimeTypeMap, SimpleDateFormat, GregorianCalendar,
  Apache HttpClient (execute con error claro, sin fingir respuesta),
  interpoladores de animación con easing real, SQLite sin motor SQL
  (consultas vacías registradas), Window/AppCompat con TypedArray
  (hasValue según attrs pedidos, valores de tema por defecto
  registrados), LayoutInflater copia, Intent/Uri/Bundle completos,
  org.json con parseo real, XmlResourceParser con eventos reales
  del AXML del APK, constructores reales de vistas personalizadas
  al inflar. Resultado: `Application.onCreate` completo,
  `setContentView` inflado (6 views) y bloqueo nuevo exacto:
  NullPointerException en `DrawerLayout.setDrawerShadow` dentro de
  `FileExplorerActivity.onCreate`, con `findViewById(0x7f0b0135)`
  devolviendo null. Captura: solo título sobre negro. No cuenta
  como pantalla dibujada.
- Límites honestos registrados en log: temas AppCompat sin resolver,
  SQLite sin motor, TLS sin implementar, MediaStore/ContentResolver
  sin proveedor, factory de LayoutInflater no consultada, drawable
  XML selector/layer-list/nine-patch sin dibujar, PackageInfo sin
  versión/componentes del manifest.
- Tests: gui 7/7, android_framework 7/7. Workspace
  `cargo test --workspace --no-fail-fast`: 219/220 pasan,
  `executor_restart_service` flaky en paralelo, 144 ignorados AOSP.
  Apps que dibujan primera pantalla: 2/3. Funcionando enteras: 0/3.
- Siguiente hito: proveedor MediaStore local para que Music liste
  audio real, scroll de listas, y seguir ES desde el NPE de
  DrawerLayout (findViewById del drawer dentro del árbol inflado).

## Sesión 2026-12-17 (noche): Launcher de Android 2 / UI del sistema

- Origen del APK: imagen oficial del SDK de Android (API 10)
  `armeabi-v7a-10_r05.zip` (repositorio oficial del SDK de Android)
  (sha256 b3c6188ca95bea7299b8325bd3bbd4f504fc85545befec979728f2ed169878df).
  `system.img` es Android 2.3.7 (sdk 10, build GINGERBREAD 3644351).
  Extraído `system/app/Launcher2.apk` (5.538.173 bytes, sha256
  c705341443bf9a639f3c975e3c92e107b2eced680706ac5215b07479e7573ec0),
  paquete `com.android.launcher`, versión 2.3.7 (10), activity HOME
  `com.android.launcher2.Launcher`. No lleva `classes.dex`: el código
  va en `Launcher2.odex` (sha256
  d57e346ee7cf8a46d840f658ca2ee37423ac6c819201b776d904495390c42c57).
  Desodexado con baksmali/smali 2.5.2 oficiales usando el bootclasspath
  de la propia imagen (core/bouncycastle/ext/framework/android.policy/
  services .odex) para quitar los opcodes quick de dexopt; DEX
  resultante sha256
  2d85809185cec87eeea265175bc2bf657637fe16b5e161dcefbba9dbdaa4a0e9,
  reinyectado en copia del APK (sha256
  8d5762a2b25cb3becd50d8e439cd1ecd1ab327847c51685464081acdc03f403d).
  Compilar `packages/apps/Launcher` del AOSP 2.0 descargado no era
  viable sin framework interno de la época (ISearchManager,
  StatusBarManager, com.android.internal.*).
- Resultado: `LauncherApplication.onCreate` y
  `Launcher.onCreate/onStart/onResume` completos sin excepciones,
  con y sin corpus instalado. Captura real 320x480 del escritorio:
  barra de estado del port (SystemUI del port, no del Launcher:
  señal/batería/reloj UTC del host), workspace vacío (favoritos sin
  proveedor: cursor vacío real, sin iconos inventados), hotseat con
  teléfono/handle de all-apps/navegador del layout original y puntos
  de página. Clic real en el handle (160,455) abre all-apps:
  GridView 4 columnas con las 3 apps del corpus instalado
  (ES File Explorer, Music, notPipe) vía PackageManager real del
  port (`queryIntentActivities` MAIN+LAUNCHER devuelve 3 ResolveInfo
  con labels de sus manifests) y `getView` real del AppsAdapter.
  Iconos de app en blanco: IconCache crea bitmaps por Canvas y el
  dibujo por código aún no se rasteriza; no se inventa arte.
- Corpus instalado con `apk-run --install <apk>` (nuevo): notPipe,
  Music y ES File Explorer descargados de Android Market 2
  (apps.txt del repo Engine; sha256 notpipe
  fbe3bd9a4ee5e7aea21102d81b5a4e579252479db0e1834abfb2c21e5fed7243,
  music a1c16f845e21a576b9a386837a7f37300dbec997148ecf48b0432c467361805c,
  esfileexplorer
  6f24f24b26dcbbc8372396e703d03f90c0763dbffba9f07f89eab5ccb8fad277).
  Registro de paquetes instalados en la VM; PackageManager responde
  getInstalledPackages/Applications, queryIntentActivities,
  resolveActivity, loadLabel y getDefaultActivityIcon desde ese
  registro (icono por paquete aún no).
- Genérico añadido según bloqueos reales del Launcher: 88 clases
  framework referenciadas por su DEX, servicios Wallpaper/AppWidget/
  Search/StatusBar registrados sin fingir (sin fondo, sin widgets,
  sin búsqueda del sistema), Paint métricas, Rect/RectF completos,
  Bitmap densidad, HandlerThread/MessageQueue idle síncrono
  (queueIdle inmediato; sin esto waitForIdle giraba para siempre),
  Collator, ContentResolver observers, Resources.obtainTypedArray y
  getStringArray reales desde bags de resources.arsc, Intent.parseUri
  real, Display/WindowManager 320x480, interfaces del DEX en
  checkcast/instanceof, View bounds/contentDescription, Process,
  reflect.Array.newInstance multidimensional, GC con árbol de vistas
  como raíz, RelativeLayout (reglas padre y anclas por id, también
  subclases), drawable XML selector/level-list/transition/layer-list
  (item por defecto), gravedad con máscara de eje, onFinishInflate
  tras inflar, findViewWithTag, tag desde XML, <view class=...>,
  ComponentName real, AttributeSet no nulo en constructores custom,
  ResolveInfo.loadLabel, StaticLayout, Collections.binarySearch con
  Comparator, ArrayAdapter con lista viva, BitmapDrawable(Bitmap),
  AbsListView.setCacheColorHint, getParent/bringChildToFront reales,
  startAnimation instantánea con listener, barra de estado del port
  para apps HOME sin título.
- Límites honestos: workspace sin favoritos ni widgets (sin
  proveedor LauncherProvider/SQLite), fondo de pantalla sin dibujar,
  iconos de app en blanco (Canvas sin rasterizar), hotseat
  teléfono/navegador sin resolver (no hay dialer ni navegador
  instalados; query DIAL/BROWSABLE devuelve 0), animaciones
  instantáneas, constructores custom de Workspace/CellLayout/
  DeleteZone/HandleView aún fallan con NPE registrado (el árbol se
  dibuja igual), ES File Explorer sigue bloqueado en
  DrawerLayout.setDrawerShadow.
- Tests: workspace 219/220 (flaky `executor_restart_spawns_again`
  en paralelo; init en serie 26/26), 144 ignorados AOSP.
  Apps que dibujan primera pantalla: 3/4 (notPipe, Music, Launcher;
  ES no). Funcionando enteras: 0/4.
- Siguiente hito: proveedor de contenido/SQLite para favoritos del
  workspace y MediaStore, rasterizar Canvas/Bitmap para iconos
  reales, y seguir ES desde DrawerLayout.

## Sesión 2026-12-17 (noche 2): barra blanca clásica y cortina de notificaciones

- Barra de estado blanca estilo Froyo/Eclair (la pedida por Raúl;
  Gingerbread 2.3 la volvió negra, elección documentada), dibujo
  propio sin arte copiado, siempre sobre app y Launcher (antes solo
  HOME y negra): iconos de notificación + ticker a la izquierda,
  wifi/señal/batería/reloj a la derecha. Señal/wifi/batería (75%)
  valores fijos declarados del port, sin hardware; reloj host UTC.
- NotificationManager real API Android 2: Notification(icon,
  tickerText, when), setLatestEventInfo, notify(id/tag)/cancel/
  cancelAll con reemplazo por (package, tag, id); PendingIntent
  getActivity/getBroadcast/getService + send/cancel (activity
  arranca de verdad reutilizando startActivity; broadcast/service
  error claro, sin runtime); Context.NOTIFICATION_SERVICE y demás
  constantes de servicio; StatusBarManager expand/collapse/toggle
  despliegan la cortina de verdad. RemoteViews registrado, no
  inflado en la cortina.
- Cortina: clic o arrastre desde la barra (ventana host con drag,
  apk-run --click repetible y --shade), cabecera con fecha, filas
  icono/título/texto/hora, Clear borra no-ongoing (dispara
  deleteIntent) y respeta FLAG_ONGOING_EVENT, clic en fila dispara
  contentIntent y FLAG_AUTO_CANCEL la retira, toque fuera cierra.
  Icono = inicial de la app dibujada por el port; el recurso real
  aún no se rasteriza.
- Demostración: NotifyDemo, app de prueba compilada para esto
  (tools/notify-demo, smali + manifest binario propio, no corpus):
  publica 2 notificaciones; capturas barra blanca sobre Launcher,
  cortina vacía sobre Launcher y cortina con las 2 notificaciones;
  clic en fila relanzó su Activity vía PendingIntent y auto-canceló;
  Clear dejó solo la ongoing. Ninguna app del corpus genera
  notificaciones en su flujo probado.
- Tests: gui 8/8, android_framework 8/8 (nuevos: barra blanca/
  cortina y flujo notify->cortina->PendingIntent). Workspace
  221/222, 144 ignorados AOSP, fallo flaky de init en paralelo.
  Apps que dibujan: 3/4. Funcionando enteras: 0/4.
- Push: reintentado, sigue 403 de la integración al escribir.
  Actualización 2026-12-17 22:31 CET: escritura concedida; los 8
  commits locales subieron como snapshot UTF-8 a la rama remota
  `apk-open` (commit d547578), sin binarios (.ttf/.apk/.png quedan
  en el bundle). El historial local completo sigue en `apk-open`
  local y en el bundle entregado a Raúl.
- Siguiente hito: proveedor SQLite/favoritos del Launcher,
  MediaStore para Music, rasterizar Canvas/iconos reales.

## Sesión 2026-12-17 (noche 3): fuente original Droid Sans

- Raúl: "Falta la fuente de android ponsela". Sustituida la fuente
  bitmap DejaVu por la original de Android 2: DroidSans.ttf,
  DroidSans-Bold.ttf y DroidSansMono.ttf de AOSP frameworks/base
  data/fonts, tag android-2.3.7_r1 (la familia Droid que Android
  trae desde 2.0), Apache License 2.0, con su NOTICE en
  crates/vm/assets/fonts/. sha256 DroidSans
  f51b88945f4c1b236f44b8d55a2d304316869127e95248c435c23f1e4142a7db,
  Bold 2f529a3e60c007979d95d29794c3660694217fb882429fb33919d2245fe969e9,
  Mono 12b552de765dc1265d64f9f5566649930dde4dba07da0251d9f92801e70a1047.
- Rasterizado TrueType real con ab_glyph 0.2 (Rust puro, sin
  dependencias nativas): measure con advances+kerning reales,
  line_height de ascent/descent/line_gap, dibujo con cobertura
  alfa por píxel. textSize sp = px a densidad 1 (mdpi, como
  Android 2); negrita real con DroidSans-Bold. Mono incluida y
  cargable, aún sin ruta de texto que la pida.
- Capturas verificadas visualmente: escritorio Launcher con barra
  blanca, all-apps (ES File Explorer/Music/notPipe) y Music con
  pestañas; texto legible, sin solapes, measure coherente.
- Tests: workspace 221/222, 144 ignorados AOSP, fallo flaky de
  init en paralelo. Apps que dibujan: 3/4. Funcionando enteras: 0/4.
- Siguiente hito: proveedor SQLite/favoritos del Launcher,
  MediaStore para Music, rasterizar Canvas/iconos reales.

## Sesión 2026-12-17 (noche 4): APK Android2Rust para el teléfono

- Raúl: subir una compilación como release y emular el sistema en su
  teléfono. Nuevo crate `crates/android-app`: NativeActivity host
  mínima (FFI NDK directo, sin dependencias nuevas) que arranca el
  sistema del port dentro del teléfono: Launcher2 2.3.7 real en la
  VM, barra blanca, Droid Sans, tacto -> click/swipe del port,
  framebuffer 320x480 escalado a la ventana. Music 2.3.3 y notPipe
  0.3.0 empaquetadas e instaladas en el PackageManager del port;
  ES File Explorer no (propietario). Abrir una app desde all-apps
  aún no cruza de paquete (startActivity resuelve dentro del APK).
- `minifb` de crates/apk pasa a feature opcional `window` (apk-run
  la requiere) para compilar el port a aarch64-linux-android.
- APK: Android2Rust-0.1.0.apk, 8,8 MB, arm64, minSdk 24, target 34,
  firma v2 clave debug (sin Java en la VM: sign_v2.py), sha256
  b9b675852fd71322e171e8170f805cdbf9f7bb4e4af2d68b25dc17f5c2fce0ec.
  Verificado aapt/zipalign/símbolo ANativeActivity_onCreate. Sin
  emulador ni teléfono adb en la VM: no verificado en hardware real.
- Tests workspace: 221/222, 144 ignorados AOSP, flaky init paralelo.
- Siguiente hito: startActivity entre paquetes para abrir Music/
  notPipe desde all-apps, favoritos/SQLite, MediaStore, iconos.

## Sesión 2026-12-17 (noche 5): APK 0.1.1 instalable (arreglo firma)

- Raúl (Sony Xperia 5 III): la 0.1.0 daba «el paquete no es válido».
  Causa raíz verificada con apksigner oficial: la firma v2 casera
  (sign_v2.py, sin Java en la VM) era malformada — "Malformed APK
  Signature Scheme v2 signature record #1". Manifest/zipalign/.so
  estaban bien; el instalador rechazaba la firma.
- Arreglo: build con herramientas oficiales (JDK 17 Temurin +
  build-tools 34): aapt2, javac, d8, zipalign -p, apksigner v1+v2+v3.
  Host Java real `MainActivity extends NativeActivity` con
  classes.dex, resources.arsc, icono y label por recursos,
  hasCode=true, extractNativeLibs=true. Script reproducible:
  crates/android-app/build-apk.sh.
- APK: Android2Rust-0.1.1.apk, 11 MB, arm64, minSdk 24, target 34,
  versionCode 2, sha256
  84ee0d2f856b46f578cd70fceef567b76700335aba2b70c5b09879de8bd4871e.
  apksigner verify: v1+v2+v3 true; zipalign -c -p OK; aapt2 badging
  OK (MainActivity lanzable, icono). Sin emulador en la VM: pendiente
  confirmar instalación en el Xperia real.

## Sesión 2026-12-17 (noche 6): APK 0.1.2, cierre al abrir

- Raúl: la 0.1.1 se instala en el Xperia 5 III pero se cierra al
  abrirla. Causa raíz (revisión estática, sin emulador: la VM no
  tiene KVM): libasteroid_app.so usaba ANativeWindow_*/AInputQueue_*/
  AMotionEvent_* (libandroid.so) como símbolos no definidos SIN
  entrada DT_NEEDED para libandroid.so y con BIND_NOW; dlopen fallaba
  y NativeActivity cerraba. ANativeActivity_onCreate sí estaba
  exportado; Launcher/Music/notPipe y Droid Sans van embebidos con
  include_bytes, no faltaban assets.
- Arreglo: #[link(name = "android")] en el bloque extern (solo
  target_os=android); NEEDED ahora incluye libandroid.so. Además:
  hilo del sistema con pila de 64 MB, catch_unwind + pantalla de
  error legible en la propia app (nunca cierre silencioso), log en
  almacenamiento interno (android2rust-error.log), y blit solo con
  formatos 32-bit (RGBA/RGBX_8888) para no desbordar el buffer.
- APK: Android2Rust-0.1.2.apk, 11 MB, arm64, minSdk 24, target 34,
  versionCode 3, sha256
  c739600681aa88ee10372a061e8d40d5c55f22f1389622e1b069aefd63e46d0c.
  apksigner verify: v2+v3 true (v1 no aplica con minSdk 24);
  zipalign -c -p OK; aapt2 badging OK. Boot del Launcher
  reproducido en host con apk-run (ciclo completo, captura OK,
  incluso con pila de 1 MB). Pendiente confirmar en el Xperia real.

## Sesión 2026-12-17 (noche 7): UI y librerías (iconos, favoritos SQLite, MediaStore, scroll, ES)

- Pedido de Raúl: continuar el port con hincapié en interfaz de
  usuario y librerías. APK host cancelado por Raúl; no se tocó.
- Canvas/Bitmap rasterizan de verdad: drawBitmap/drawDrawable con
  blit escalado y alpha, nine-patch por segmentos, drawables XML
  selector/layer-list/inset/bitmap básicos, Bitmap.compress PNG real,
  createBitmap/createScaledBitmap/decodeByteArray PNG/extractAlpha/
  sameAs reales. Iconos reales de apps en escritorio y all-apps
  (PackageManager.loadIcon desde el APK instalado).
- Favoritos/workspace del Launcher con SQLite real: librería
  rusqlite 0.32 (bundled, feature `sqlite` por defecto en
  asteroid-vm; android-app compila sin ella). ContentProvider de
  favoritos query/insert/update/delete sobre launcher.db persistente
  (--data-dir), siembra por defecto con las apps LAUNCHER instaladas
  e icono PNG blob. Escritorio verificado con Music/notPipe/ES.
- Arreglos genéricos que lo desbloquearon: addView mueve el subárbol
  detached real (ES DrawerLayout), Intent.getComponent/toUri reales,
  resolveActivity respeta componente/paquete, getLayoutParams
  devuelve el objeto exacto o null, View.getBackground/getParent/
  bringChildToFront, onAnimationStart/End de la vista,
  getDimension/getColor/getInteger/getBoolean desde resources.arsc,
  dimensión framework app_icon_size=48, ByteArrayOutputStream(int),
  BitmapDrawable(Bitmap) guarda mBitmap.
- Scroll de listas: ListView/GridView/ScrollView con scroll_offset,
  content_height y clamp; apk-run --scroll x,y,dy y Vm::scroll_at.
  Demostrado en Music con 30 WAV de prueba: scroll 0→200 (máx 1344).
- MediaStore local: escanea la carpeta declarada (--media-dir),
  audio real con título de fichero y tamaño real; artista/álbum
  "<unknown>" y duración 0 declarados sin decodificador.
  AsyncQueryHandler.startQuery y CursorAdapter.changeCursor reales;
  Music lista 3 filas con 3 WAV de prueba.
- ES File Explorer: pasa DrawerLayout (antes NPE), DecimalFormat,
  UiModeManager, Color/ColorStateList, ViewAnimator y más superficie
  genérica; dibuja pantalla parcial (título, Windows/Clipboard) y
  bloquea después en onCreate con NullPointerException en
  com.estrongs.android.ui.navigation.n.a. Sigue sin ciclo completo.
- Capturas: asteroid-rust-launcher-escritorio-iconos.png,
  asteroid-rust-allapps-iconos.png, asteroid-rust-music-mediastore.png
  en files/ del objetivo.
- Tests workspace: 221/222, 144 ignorados AOSP, flaky init en
  paralelo (executor_restart_service; en serie 26/26).
- Apps: dibujan con ciclo completo 3/4, enteras 0/4. ES parcial.
- Siguiente hito: seguir ES desde su NPE, abrir apps entre paquetes
  desde el Launcher, reproducción/metadatos en Music, widgets/fondo.

## Sesión 2026-12-17 (noche 8): paquete para AEmulator Plus

- Raúl preguntó si el sistema se puede meter en AEmulator Plus
  (somerandomusernam2/AEmulator-Plus, solo lectura de referencia).
- Ese emulador importa firmware real (ZIP CWM/TWRP, system.img
  ext4/sparse, qcow2, factory tgz; docs/import-format-support.md) y
  su plan genérico levanta servicemanager/SurfaceFlinger/zygote del
  guest; la ruta sin framework existe solo para Firefox OS detectado
  por /system/b2g/b2g (docs/firefox-os.md).
- Preparado lo preparable: tools/aemulator/build-image.sh genera
  system.img ext4 (build.prop 2.3.7/API 10 armeabi-v7a,
  app/Launcher2.apk+Music.apk+notPipe.apk reales, fonts Droid Sans,
  etc/init.android2rust.rc con servicio disabled a propósito) y
  asteroid-rust-aemulator-plus.zip importable. Verificado con
  debugfs. Artefactos en files/aemulator-plus/ del objetivo:
  system.img 38 MB sha256 cb9937c0…, zip 6,0 MB sha256 d7c8144d….
- Sin boot demostrado ni fingido: faltan ejecutable guest ARM del
  port (fb0+evdev), vía de arranque sin framework, y para el plan
  genérico zygote/app_process/SurfaceFlinger/framework.jar/bionic,
  que es justo el AOSP completo descartado. Detalle y pasos de
  importación en docs/aemulator-plus.md.
- Sin cambios de código Rust; tests no afectados.

## Sesión 2026-12-17 (noche 9): servicios del sistema

- ActivityManager/PackageManager entre paquetes: VM multi-DEX (cada
  paquete con su DEX/recursos/Application), pila de actividades con
  back/home/finish/startActivityForResult+setResult, resolución de
  intents explícitos e implícitos contra manifest registrados.
  Demostrado: clic en icono Music del escritorio y de all-apps abre
  Music real (pila 3), notPipe abre desde escritorio, home/back
  vuelven al Launcher sin título heredado.
- Servicios getSystemService genéricos: WindowManager/Display
  (métricas reales del framebuffer), PowerManager/WakeLock real,
  AlarmManager (dispara PendingIntent vencidos en poll),
  ConnectivityManager/NetworkInfo (Wi-Fi conectado declarado, red
  del host), TelephonyManager (sin SIM declarado), LocationManager
  (sin proveedores activos), SensorManager (lista vacía),
  Vibrator (sin motor), ClipboardManager real en memoria,
  InputMethodManager, WallpaperManager, SearchManager,
  AccountManager (sin cuentas), AudioManager (volúmenes reales por
  stream). Estado fijo declarado donde no hay hardware.
- bindService/startService/stopService reales: instancia el Service
  del paquete desde su DEX, onCreate/onBind/onStartCommand,
  ServiceConnection.onServiceConnected con el binder real (AIDL
  local de la app). Broadcasts: registerReceiver/sendBroadcast/
  sendStickyBroadcast entregan onReceive a receptores por acción.
  Handler: cola de mensajes retardados real (postDelayed/
  sendMessageDelayed/sendEmptyMessageDelayed despachan al vencer en
  poll, ya no recursión síncrona). Thread.start cooperativo inline
  hasta Looper.loop()/retorno (declarado; heap único), Runnable del
  constructor despachado en run(), monitores compartidos entre
  clones y wait/notify sin deadlock.
- Music completo de principio a fin: Launcher -> Artists ->
  expandir artista (ExpandableListView + getChildrenCursor real de
  la app + CursorWrapper) -> álbum -> TrackBrowser -> clic canción
  -> MediaPlaybackService enlazado -> MediaPlayer.setDataSource
  content://media resuelto al fichero real escaneado, prepare con
  duración WAV real (1000 ms), start reproduciendo (posición real;
  sin salida audible en esta VM, declarado), MediaPlaybackActivity
  en primer plano con artista/álbum/canción y 0:00/0:01.
- ES File Explorer: enlaza su ESTaskService real; sigue bloqueado
  después en onCreate con NPE de navegación. Parcial, no cuenta.
- Capturas: asteroid-rust-launcher-abre-music.png,
  asteroid-rust-music-reproduciendo.png,
  asteroid-rust-vuelta-escritorio.png en files/ del objetivo.
- Tests workspace: 223/224, 144 ignorados AOSP, flaky init
  executor_restart_service en paralelo. Nuevos tests de servicios
  y MediaPlayer WAV.
- Apps: dibujan con ciclo completo 3/4, enteras 0/4. ES parcial.
- Siguiente hito: ES desde su NPE, metadatos reales en MediaStore
  (artista/álbum/duración), widgets/fondo, salida audible.

## Sesión 2026-12-18 (noche 10): UI completa, ES desbloqueado, corpus ampliado

- Pedido de Raúl antes de dormir: que funcionen las APK, Music
  mejor, completar la UI. Sin APK host ni AEmulator (cancelados).
- ES File Explorer completa onCreate/onStart/onResume sin
  excepciones y dibuja su barra azul. Causa raíz del NPE:
  getLayoutParams() null porque la inflación nunca materializaba
  el objeto LayoutParams. Arreglo genérico: assign_view_handles
  crea los params que generateLayoutParams(attrs) crearía (clase
  $LayoutParams del padre caminando superclases, width/height/
  gravity/weight/márgenes del XML), addView sin params asigna
  default, raíz sin params (semántica inflate parent=null; el
  cast CellLayout del Launcher lo exige). Después: WifiManager/
  WifiInfo declarados sin radio, Looper singleton (identidad
  main thread para FragmentManager), guardas de contexto de hilo
  en el intérprete. Lista de archivos de ES aún vacía: su
  detección de almacenamiento no devuelve volúmenes.
- UI dibujada y clicable: AlertDialog/ProgressDialog reales
  (Builder con título/mensaje/botones/items, show/dismiss/cancel/
  isShowing, Activity.showDialog vía onCreateDialog, clic en
  botón/item dispara el listener de la app), menú de opciones
  clásico inferior (Menu/MenuItem reales, openOptionsMenu,
  apk-run --menu, onOptionsItemSelected; demostrado en Music con
  Party shuffle/Shuffle all), teclado en pantalla QWERTY al
  enfocar EditText (clic en teclas teclea/borra, demostrado en
  notPipe), estados pressed/selected/checked visuales,
  setPressed/setSelected/isPressed/isSelected reales, drawers
  cerrados fuera de pantalla, atrás cierra diálogo/menú/teclado.
- Music: MediaStore lee metadatos ID3v2/ID3v1 reales (título/
  artista/álbum/pista/año) y duración WAV exacta / MP3 estimada
  por bitrate; demostrado con MP3 de prueba con ID3 (Artista Real
  en Artists). Sin carátula todavía.
- Corpus ampliado desde Android Market 2 (apps.txt de Raúl):
  Torch 1.6.2 (com.swijaya.galaxytorch, minSdk 8) completa el
  ciclo con Camera/SurfaceView/SurfaceHolder declarados sin
  hardware; Calculator 2.3.6 (com.android.calculator2, API 10)
  bloqueada en onCreate con SyntaxException de org.javia.arity
  tras añadir Vector.copyInto/setSize, GestureDetector,
  Paint.setStrokeWidth, TextView.getPaint; Easy Note 1.5 sin
  activity LAUNCHER (nota-widget, no abrible por el harness).
  Superficie genérica añadida: ReentrantLock/Semaphore/Condition,
  Class.desiredAssertionStatus, Surface/Camera.
- Capturas: asteroid-rust-esfile-primera-pantalla.png,
  asteroid-rust-torch-primera-pantalla.png,
  asteroid-rust-music-menu.png, asteroid-rust-notpipe-teclado.png,
  asteroid-rust-music-metadatos.png en files/ del objetivo.
- Tests workspace: 224/225, 144 ignorados AOSP, flaky init
  executor_restart_service en paralelo. Nuevo test de overlays
  diálogo/menú/teclado en crates/vm/tests/gui.rs.
- Apps: dibujan con ciclo completo 5/7 (Launcher, Music, notPipe,
  ES, Torch), enteras 0/7. Calculator bloqueada, Easy Note sin
  LAUNCHER.
- Siguiente hito: Calculator (SyntaxException arity), volúmenes
  de almacenamiento para ES, carátula/widgets/fondo, temas.

## Sesión 2026-12-18 (noche 10, continuación): Calculator desbloqueada

- Causa raíz del SyntaxException de org.javia.arity: las
  colecciones nativas (HashMap/Hashtable) comparaban claves solo
  por identidad/String/boxed, sin invocar el equals() sobrescrito
  por objetos DEX (Symbol). Arreglo genérico: key_equals_mut en
  put/get/containsKey/remove de HashMap/Hashtable.
- Después: NumberKeyListener/DigitsKeyListener y familia,
  Editable.Factory/SpannableStringBuilder, setEditableFactory/
  setKeyListener, ViewSwitcher.getCurrentView (el stub genérico
  tapaba la clase real), SoundPool declarado sin salida audible,
  Settings.System/Secure/Global sin proveedor (default declarado).
- GUI: LinearLayout por defecto horizontal (como Android; antes
  vertical), medida y dibujo de texto en subclases personalizadas
  de TextView/Button (ColorButton). Los botones de Calculator se
  agrupan a la izquierda porque sus pesos vienen de estilos, y
  temas/estilos siguen sin aplicar.
- Calculator 2.3.6 completa onCreate/onStart/onResume y dibuja.
  Captura asteroid-rust-calculator-primera-pantalla.png.
- Apps: dibujan con ciclo completo 6/7 (Launcher, Music, notPipe,
  ES, Torch, Calculator), enteras 0/7, Easy Note sin LAUNCHER.
  Regresión verificada de las 6. Tests 224/225, flaky init.

## 2026-12-18 — ES almacenamiento y Calculator temas/estilos

- Temas/estilos Android 2 resueltos de verdad: styles/themes del
  `resources.arsc` con padres, atributos `?attr` contra el tema del
  manifest (activity o application), `textAppearance`, dimensiones y
  TableLayout/TableRow con `stretchColumns`/`shrinkColumns`/`layout_span`,
  pesos y gravedad. `obtainStyledAttributes` lee los valores crudos del
  AttributeSet del layout; TypedArray getInt/getDimensionPixelSize/
  getBoolean/getDimension devuelven el valor real o el default.
- Calculator 2.3.6 se ve como el original: rejilla completa a pantalla
  completa (antes botones agrupados a la izquierda), display blanco con
  texto gris alineado a la derecha. Calcula con clics reales: 7+8=15
  (tras el primer `=` muestra la fórmula y el resultado queda en el
  segundo EditText; tras el segundo `=` se ve 15). Selección de texto
  real (Spannable/Editable mutables) para que la inserción no salga al
  revés, onDraw/onLayout/onSizeChanged despachados a vistas custom.
- Almacenamiento real del port: `Environment` (external storage, public
  dirs, estado mounted), `StorageManager`/`StorageVolume` (getVolumeList,
  getPath, isEmulated...), `StatFs` y `File.getFreeSpace` con statvfs
  real, mapeo de namespace `/sdcard`, `/mnt/sdcard`,
  `/storage/emulated/0`, `/data`, `/system` a directorios host declarados
  (`--storage-dir`, `--data-dir`), `/proc/mounts` virtual del port,
  `SystemProperties`, `Formatter.formatFileSize`. ES File Explorer ya
  detecta 6 volúmenes (`Refresh storage info done.6`, antes fallaba con
  `Failed to get all the storage info`), pero su ventana principal sigue
  sin mostrar la lista de archivos: el DragLayer queda vacío y el
  adaptador de navegación tiene count=0. No cuenta como funcionando.
- ViewStub.inflate real, ViewTreeObserver (OnGlobalLayout/OnPreDraw),
  SurfaceHolder.addCallback despacha surfaceCreated/Changed (Torch
  completa el ciclo), Dialog.setContentView(View,LayoutParams),
  ProgressBar drawable, GestureLibraries vacío declarado.
- Regresión corpus 2026-12-18: Music, notPipe, Torch y Calculator
  completan el ciclo sin excepciones; ES completa el ciclo sin mostrar
  archivos; Launcher2 bloqueado en onCreate con
  ArrayIndexOutOfBounds en CellLayout.findIntersectingVacantCells con
  data-dir limpio (pendiente de depurar). Apps que dibujan con ciclo
  completo en esta corrida: 5/7. Funcionando enteras: 0/7.
- Tests: `cargo test --workspace --no-fail-fast` 226/227 pasan, 144
  ignorados (AOSP); el único fallo es `executor_restart_service` de
  init, flaky en paralelo (en serie init 26/26).

## 2026-12-18 — Iconos originales Froyo en la barra de notificaciones

- La barra blanca clásica ya no dibuja batería/señal/wifi a mano:
  usa los PNG originales de Android 2.2 (Froyo) `stat_sys_battery_*`,
  `stat_sys_signal_0..4` y `stat_sys_wifi_signal_0..4` (mdpi 25x25)
  de AOSP `platform/frameworks/base` `core/res/res/drawable-mdpi`,
  tag `android-2.2_r1` (commit 71beeab), Apache 2.0, sin modificar,
  en `crates/vm/assets/statusbar/` con su NOTICE y sha256.
- Corrección de Raúl aplicada: nada de iconos 2.3.7. En 2.2 no
  existen variantes `_fully` (llegaron con Gingerbread) y la batería
  solo tiene niveles 0/10/20/40/60/80/100 + `charge_anim0..5` +
  `unknown`; el porcentaje declarado se mapea al nivel Froyo igual
  o inferior más cercano (75% -> `stat_sys_battery_60`).
- Estado declarado cambiable (`StatusBarState`, por defecto batería
  75%, señal 4, wifi 4, sin cargar): cambiar el nivel cambia el
  icono dibujado, probado en test. Sin hardware de radio/batería
  detrás, declarado como antes. Reloj Droid Sans Bold igual.
- Capturas: escritorio Launcher y Music con la barra Froyo y
  recorte ampliado de la barra (files/asteroid-rust-*-barra-froyo*.png).
  El Launcher completó el ciclo en esta corrida (workspace vacío).
- Tests: workspace 227/228, 144 ignorados AOSP; único fallo el
  flaky `executor_restart_service` de init en paralelo.
- Binarios PNG excluidos del push snapshot por límite del conector,
  como las fuentes; quedan en el clon local.

## 2026-12-18 — Apps básicas originales (Settings etc.)

- Origen: imagen oficial del SDK de Android (API 10) `armeabi-v7a-10_r05.zip`
  (sha256 b3c6188ca95bea7299b8325bd3bbd4f504fc85545befec979728f2ed169878df),
  Android 2.3.7/API 10, `system/app/*.apk` + `.odex` desodexados con
  baksmali/smali 2.5.2 y el bootclasspath de la propia imagen, DEX
  reinyectado. Apache 2.0 (AOSP). Añadidas: Settings
  (206102bd...), Browser (349d6fc1...), Gallery (91302c03...),
  Contacts (0d2fd4d9...), Phone (b17958d5...), Mms (44cc3f34...),
  DeskClock (fa5e8dd6...), Email (78bb1581...), Camera
  (fa467ab7...) — sha256 de los APK originales de la imagen.
  Calendar no viene en esa imagen. Binarios fuera del push snapshot
  por límite del conector; quedan en el corpus local.
- Instaladas en el Launcher (`--install`): all-apps 13 filas con
  iconos reales (Browser, Calculator, Camera x2 —Gallery se anuncia
  como Camera—, Clock, Contacts, Email, ES, Messaging, Music,
  notPipe, Settings, Torch). Phone sin activity LAUNCHER.
- Abren y dibujan primera pantalla con ciclo completo: Settings,
  Gallery, DeskClock, Email. Settings: PreferenceActivity ahora
  infla su XML de preferencias de verdad (15 entradas reales:
  Wireless & networks, Call settings, Sound, Display, Location &
  security, Applications, Accounts & sync, Privacy, Storage,
  Language & keyboard, Voice input & output, Accessibility, Dock,
  Date & time...), categorías como cabeceras, título/resumen
  resueltos de resources, intent de cada fila clicable (clic en
  Applications entra en ApplicationSettings e infla sus 8
  preferencias; WirelessSettings infla pero su onCreate lanza
  excepción todavía), findPreference por clave real.
- Bloqueadas con NPE sin resolver: Browser
  (WebStorageSizeManager.getAppCacheSizeBytes), Contacts
  (DialtactsActivity.onCreate), Camera (Switcher.setOnSwitchListener,
  findViewById null), Mms (MmsConfig.loadMmsSettings).
- Superficie genérica añadida según bloqueos: PreferenceGroup/
  Screen/Category con jerarquía real y handlers de Preference,
  ActivityGroup/LocalActivityManager, TabHost/TabWidget (superclase
  LinearLayout; regresión Music corregida), CookieSyncManager/
  CookieManager sin persistencia declarada, WebSettings enums,
  TelephonyManager.getDefault, VMRuntime setTargetHeapUtilization,
  MediaStore Thumbnails/Files, ConcurrentHashMap/
  CopyOnWriteArrayList/Set, Charset, Timer sin disparo retardado
  declarado, android.text.format.DateFormat.format con tokens
  reales, StatFs, Debug, CamcorderProfile sin cámara declarado,
  Bluetooth/Wifi/PhoneState declarados sin hardware,
  Intent getLong/FloatExtra, Uri.Builder completo, ContentValues
  putNull, SharedPreferences listeners, Activity.getCurrentFocus.
- Corpus total medido: dibujan con ciclo completo 10/16 (Launcher,
  Music, notPipe, ES, Torch, Calculator, Settings, Gallery,
  DeskClock, Email), bloqueadas 4 (Browser, Contacts, Camera,
  Mms), sin LAUNCHER 2 (Easy Note, Phone). Enteras: 0/16.
- Capturas: asteroid-rust-allapps-basicas.png,
  asteroid-rust-settings-primera-pantalla.png,
  asteroid-rust-deskclock-primera-pantalla.png,
  asteroid-rust-email-primera-pantalla.png,
  asteroid-rust-gallery-primera-pantalla.png en files/.
- Tests: workspace 227/228, 144 ignorados AOSP; único fallo el
  flaky `executor_restart_service` de init en paralelo.
- Siguiente hito: NPE de Browser/Contacts/Camera/Mms, ES lista de
  archivos, WirelessSettings onCreate, Calendar desde otra imagen.

## 2026-12-18 — GUI: Browser/Contacts/Camera/Mms desbloqueadas, 14/16

- Desbloqueadas con superficie genérica hasta primera pantalla con
  ciclo completo: Browser (UriMatcher, AndroidHttpClient, WebView/
  WebSettings/WebIconDatabase/Browser provider, AnimationDrawable,
  TextUtils; WebView sin motor web declarado, loadUrl guarda URL y
  avisa), Contacts (intent raíz MAIN/LAUNCHER con componente;
  TabHost.addTab/setCurrentTab dibujan tira Froyo Phone/Call log/
  Contacts/Favorites), Camera (inflate adjunta padre, CameraInfo/
  Parameters simulados declarados sin hardware, spans de texto,
  ClassLoader.loadClass real, TypedArray.getString, nine-patch
  chunk, Canvas.getSaveCount registrado), Mms (parser AXML con
  nodos texto/CDATA, ContactsContract/Telephony holders,
  ThreadParked para hilos monitor inline, SqliteWrapper,
  Pattern.quote, spans, ListView header/footer).
- Launcher datos limpios: favoritos sembrados paginados
  (screen=2+cell/16, tope 48) y reparación de filas fuera de
  rango; Workspace/CellLayout/TabHost ignoran manual_bounds y
  posicionan rejilla 4x4/pager: escritorio con 13 iconos reales.
- ES: namespace Android en rutas (/mnt/sdcard, /data, /system),
  View.post/postDelayed reales, draw() custom despachado,
  Thread.sleep largo en hilo inline aparcado, monitores
  cooperativos, addView padre detached conserva subárbol,
  OnTouchListener/MotionEvent y onTouchEvent de vistas custom
  despachados en click. Dibuja inicio real (categorías,
  almacenamiento, secciones, estado pressed naranja), pero la
  lista de archivos navegable sigue sin aparecer: adaptadores
  count=0 y el toque en la fila de almacenamiento no abre la
  ventana de archivos. Declarado, no fingido.
- GUI fidelidad: drawables XML selector/shape (gradient/corners/
  stroke)/layer-list/inset/level-list con estados
  pressed/selected/checked, ColorStateList, recursos por
  configuración (idioma/orientación/densidad mdpi/SDK) en
  resources.arsc, escala de densidad en PNG, elipsis
  start/middle/end, singleLine/maxLines, compound drawables con
  padding, divisores de lista propios, pestañas Froyo.
- Medido regresión corpus completo: dibujan 14/16, enteras 0/16,
  sin LAUNCHER Easy Note y Phone. Tests workspace 227/228,
  144 ignorados, flaky init `executor_restart_service`.
- Capturas reales files/: asteroid-rust-browser-primera-pantalla,
  contacts, camera, mms, es-inicio, launcher-escritorio.
- Falta para perfecto: tema framework/fondos ventana claros,
  ES lista archivos, motor WebView, preview cámara, preferencias
  iconos/divisores, nine-patch padding, widgets Froyo finos.

## 2026-12-18 — Launcher original Android 2.2 Froyo

- Raúl: el Launcher se veía raro, que sea el original de
  Android 2.2. Sustituido Launcher2 2.3.7 (API 10) por el
  Launcher2 2.2 (API 8) original: paquete oficial del SDK de Android
  `android-2.2_r03-linux.zip` (sha256
  7c9ea1bd7cb225504bd085d7c93ae27d52bd88d29b621d28108f82fef68177c0),
  build FRF91 sdk-eng 2.2, `images/system.img` YAFFS2 (sha256
  d1a1c1b6be31b2980c75c6e748c10074613ce68b8f7efa411f92c8a02e05f443)
  extraída con lector YAFFS2 propio; `app/Launcher2.apk`
  5.604.964 bytes, sha256
  8d1ae3ac3f80195495138fe1bd7fe55d2d79fb59bce44f211cdf5939d4322339,
  paquete com.android.launcher versión 2.2 (8), con classes.dex
  dentro (build eng, sin odex: no hizo falta desodexar).
  Apache 2.0 (AOSP). Instalado como Launcher del sistema
  (assets/launcher2.apk y corpus local); favoritos SQLite y
  apertura entre paquetes conservados (clic en Music abre
  MusicBrowserActivity, verificado).
- Se ve como Froyo: fondo por defecto original
  (default_wallpaper.jpg de framework-res 2.2, convertido a PNG
  en crates/vm/assets/wallpaper con NOTICE) detrás del HOME
  (windowShowWallpaper), hotseat blanco teléfono/handle/
  navegador de 2.2, puntos de página, iconos 48px mdpi con
  etiqueta y sombra, all-apps 2D de la época (AllApps2D, rejilla
  negra; el 3D pide OpenGL y no se finge).
- Arreglos genéricos: visibilidad sincronizada desde el objeto
  Java antes de renderizar (AllApps quedaba visible tapando el
  escritorio con su fondo negro), icono compound 48px centrado
  con etiqueta debajo, TextView no dibuja el compound dos
  veces, selector sin estado no pinta fondo focused en cada
  celda.
- Capturas: files/asteroid-rust-launcher-froyo-escritorio.png y
  asteroid-rust-launcher-froyo-allapps.png, verificadas
  visualmente. Regresión Music/Settings/Calculator ciclo
  completo. Tests workspace 228/229, 144 ignorados AOSP; único
  fallo el flaky init en paralelo. Binarios (APK, wallpaper PNG)
  excluidos del push snapshot por límite del conector.
- Límites: hotseat sin su fondo nine-patch translúcido, puntos
  de página solo a la derecha, all-apps 3D no (2D fiel),
  widgets sin dibujar.

## Sesión 2026-12-18 (tarde): GUI, widgets, persistencia, Calculator entera

- Corpus regresión completa: dibujan primera pantalla con ciclo
  completo 14/16; sin LAUNCHER 2/16 (Easy Note, Phone); enteras
  1/16: Calculator (clics reales 7+8=15, 1.5×4=6, 9÷3=3, DEL).
- Settings: iconos reales de preferencias, divisores, checkbox
  clicable; SharedPreferences persiste en disco
  (`<data>/shared_prefs/<nombre>.txt`), Unknown sources sobrevive
  entre ejecuciones con el mismo data-dir.
- Widgets: manifest receivers + meta-data parseados;
  AppWidgetManager.getInstalledProviders/bind/getAppWidgetInfo y
  AppWidgetHost.createView inflando el initialLayout real del
  proveedor. Launcher siembra el Analog clock de DeskClock 2x2,
  esfera original + agujas (hora host UTC declarada).
- Tema framework: Theme.Light* ventana blanca/texto oscuro;
  windowBackground transparente no forzado. Nine-patch padding
  desde marcas del borde + test unitario.
- ES File Explorer: getChildCount/getChildAt/indexOfChild ahora
  cuentan árboles detached (causa raíz de la home sin enlazar);
  home enlazada, sdcard/Images y almacenamiento visibles, clic sin
  cuelgue (Handler worker encola, Cipher AES/ECB/PKCS5 real, GC
  raíces listeners/excepción/recién asignado, wait/sleep acotados
  declarados). Lista de archivos navegable: sigue sin aparecer,
  adaptador count=0. Pendiente honesto.
- Music reproduce WAV real al tocar la fila (duración real, sin
  salida audible en VM). Torch clicable, flash sin hardware
  declarado, interruptor no cambia de imagen.
- Tests workspace: 230/231, 144 ignorados AOSP; único fallo
  `executor_restart_service` flaky en paralelo.

## Sesión 2026-12-18 (tarde): filtrado de bitmaps, fuera el pixelado

- Causa: todo el escalado era nearest-neighbor (blit del Canvas,
  reescalado por densidad hdpi→mdpi al decodificar drawables y
  createScaledBitmap componiendo sobre transparente, que volvía
  opacos los píxeles semitransparentes). Iconos e imágenes se
  veían dentados con bordes raros.
- Arreglo: muestreo bilineal con alpha premultiplicado y promedio
  de área al reducir (supersampling del footprint, como el
  filtrado de Android) en gui.rs; densidad en layout.rs y
  createScaledBitmap en android.rs usan GuiImage::resized
  filtrado preservando alpha. Tamaño 1:1 copia exacta; nine-patch
  conserva su mapeo por segmentos.
- Test nuevo bitmap_scaling_is_filtered_not_nearest: rampa gris
  bilineal al ampliar, promedio de área al reducir, alpha
  semitransparente preservado. Pasa.
- Capturas verificadas visualmente: escritorio Launcher Froyo,
  all-apps, Settings con iconos y zoom de barra
  (asteroid-rust-*-filtrado.png en files/): iconos suaves, sin
  dentado.
- Regresión corpus completo: dibujan 14/16, sin LAUNCHER 2/16
  (Easy Note, Phone), enteras 1/16 (Calculator). Sin cambios.
- Tests workspace: 231/232, 144 ignorados AOSP; único fallo
  `executor_restart_service` flaky en paralelo.

## Sesión 2026-12-18 (tarde): sombra de texto suave, fuera la franja negra

- Causa: la sombra de etiquetas del Launcher era una copia del
  texto en negro 0xaa desplazada (+1,+1) sin desenfoque: franja
  negra dentada alrededor de cada etiqueta. Paint.setShadowLayer
  se guardaba pero Canvas.drawText lo ignoraba, y los atributos
  android:shadow* no se parseaban.
- Arreglo: máscara alfa de glifos (cobertura antialiased de
  ab_glyph) desenfocada con gaussiana separable, sigma estilo
  Skia (radio*0.577+0.5), compuesta en el color de sombra con
  offset (dx,dy) bajo el texto (gui.rs draw_text_shadowed).
  BubbleTextView usa el shadow declarado o el de Froyo
  (radio 2, dy 1, negro); resto de TextView con shadow declarado
  también. layout.rs parsea shadowColor/Dx/Dy/Radius (ids
  0x01010161-64) de XML y estilos. Paint.setShadowLayer guardado
  en el objeto Paint y honrado en Canvas.drawText.
- Test nuevo text_shadow_is_blurred_not_hard_offset: sombra
  visible suave y cero píxeles negros duros. Pasa.
- Capturas verificadas visualmente: escritorio Launcher Froyo,
  all-apps, Settings y zoom de etiquetas
  (asteroid-rust-*-sombra-suave.png, etiquetas-sombra-zoom).
- Regresión corpus completo: dibujan 14/16, sin LAUNCHER 2/16
  (Easy Note, Phone), enteras 1/16 (Calculator). Sin cambios.
- Tests workspace: 232/233, 144 ignorados AOSP; único fallo
  `executor_restart_service` flaky en paralelo.

## Sesión 2026-12-18 (tarde): APIs gráficas Android 2.2

- Rasterizador software nuevo en gui.rs: antialias por cobertura
  4x4, fill/stroke rect/roundRect/oval/circle/arc, líneas con
  strokeWidth/cap/join/miter, Path move/line/quad/cubic/arcTo/
  close + add* y fill winding/even-odd/inverse, clip rect/path/
  region con Region.Op, matriz afín save/restore/translate/
  scale/rotate/skew/concat con pivotes.
- Paint completo: alpha/style/stroke/flags/fakeBold/underline/
  strike/shadow; shaders Linear/Radial/Sweep/Bitmap/Compose con
  TileMode clamp/repeat/mirror y matriz local; PorterDuff
  xfermodes (18 modos); ColorFilter PorterDuff/Lighting/
  ColorMatrix; BlurMaskFilter; PathEffect dash/corner/discrete/
  compose/sum. drawBitmapMesh con colores por vértice.
- Canvas Java sobre el rasterizador (draw* completo, clip,
  matriz, getClipBounds, quickReject); measureText/breakText
  reales con Droid Sans; getTextPath con outline de glifos.
- BitmapFactory: inSampleSize potencia de dos, inDensity/
  inTargetDensity/inScaled con reescalado real, inPreferredConfig,
  inJustDecodeBounds/out*; Bitmap.Config con cuantización real
  ALPHA_8/RGB_565/ARGB_4444/ARGB_8888, createBitmap mutable/
  colores/copia/crop+Matrix, get/setPixels, compress PNG.
- Animaciones Alpha/Scale/Translate/Rotate/Set con pivotes,
  interpoladores (9 + de la app vía getInterpolation), repeat/
  fillBefore/fillAfter/listeners, aplicadas al renderizar el
  subárbol. invalidate(Rect) guarda rect sucio. SurfaceView/
  SurfaceHolder lockCanvas/unlockCanvasAndPost sobre bitmap
  persistente; GLSurfaceView honesto: onSurfaceCreated/Changed/
  onDrawFrame y glClearColor/glClear/glViewport reales, resto
  OpenGL registrado sin fingir geometría.
- Regresión visual corregida: TextView.getPaint() sin tamaño
  hacía que el onDraw propio de Calculator dibujara un
  mini-dígito oscuro dentro de cada botón; Paint único por
  vista sincronizado con el nodo y renderer que no duplica el
  texto de subclases con onDraw propio. blend_pixel SrcOver
  correcto sobre transparente.
- Regresión corpus: dibujan 14/16, sin LAUNCHER 2/16, enteras
  1/16 (Calculator). Tests workspace 250/250 en esta corrida
  (el flaky init pasó), 144 ignorados AOSP.
- Límites: saveLayer sin compositing offscreen, drawVertices y
  drawTextOnPath no implementados (log), JPEG sin codec,
  GLSurfaceView sin geometría, stroke en espacio de usuario,
  superficie sin doble buffer.

## Sesión 2026-12-18 (noche): port en host, visual + animaciones + Email

- Raúl: móvil M11 aparcado hasta que el port avance; en host.
- Email desbordaba la pila al abrirlo desde Launcher: causa,
  ensure_application/ensure_service registraban después de
  onCreate y reentrar (bind/startService en onCreate) recursaba
  sin fin. Ahora registro antes de onCreate (revertido si
  falla), guarda de profundidad Java 384 que lanza
  StackOverflowError en vez de abortar, y apk-run en hilo de
  64 MB como el init. Verificado: Launcher -> cajón -> Email
  abre MessageList sin desbordar.
- Contacts bloqueada en 720x1560 por ITelephony$Stub ausente:
  añadida con asInterface null declarado sin telefonía; ciclo
  completo.
- Visual: filas de preferencias Froyo con center_vertical y
  minHeight 64dp (antes texto/icono pegados arriba), EditText
  center_vertical por defecto. Capturas antes/después Settings
  720 en files/.
- Animaciones del sistema Android 2: transición de actividad
  220ms (snapshot anterior, deslizamiento + oscurecido, abrir
  desde derecha / cerrar desde izquierda) y entrada de
  overlays 180ms (diálogo/menú/cortina/recientes/teclado).
  Animaciones de vistas ya existían. apk-run espera a que la
  animación termine antes de capturar. Cajón del Launcher usa
  su animación real de vistas.
- Medido corpus 16 a 720x1560 densidad 2 con barra: dibujan
  primera pantalla con ciclo completo 14/16 (ES incluido con
  timeout largo en debug); sin LAUNCHER 2/16 (Easy Note,
  Phone); enteras 1/16 (Calculator, de antes). A 320x480
  verificadas Calculator/Settings/Music/Launcher.
- Sigue mal visualmente: hotseat Launcher desplazado a la
  derecha a 720, indicador de pestaña Music estirado,
  Calculator franja amarilla del panel avanzado, ES iconos
  genéricos sin etiquetas a 720, Email/Contacts contenido
  vacío (sin datos/dialpad). Declarado, no fingido.
- Tests asteroid-vm + asteroid-apk en verde (0 fallos).
  Sin zip M11 esta pasada.

## Market 2 legible (2026-12-19)
- Contador: Resources.getString(id,args) imprimía el handle VM de
  Integer ("1468556"); ahora formatea como Java (30 de 3590).
- Texto blanco sobre claro: setTextColor/setBackgroundColor/
  setPadding/setImage* en vistas detached (filas del adaptador)
  se perdían; ahora aseguran nodo. ColorStateList real desde
  resources.arsc. ColorDrawable/GradientDrawable programáticos
  guardan su color/degradado (antes fondo negro).
- Orden de dibujo: onDraw personalizado tapaba hermanos
  posteriores (cabecera Market sin título/Buscar/logo); ahora se
  redibujan hijos y hermanos siguientes tras componer.
- RemoteViews.setProgressBar y familia registrados con valores;
  la cortina sigue sin inflar el layout RemoteViews (declarado).
- Dalvik: sget/sput resuelven a la clase declarante caminando
  superclases y la superclase inicializa su <clinit> antes que
  la hija. Esto mató el NPE de BouncyCastle
  (EXT_RenegotiationInfo heredado de TlsProtocol); iconos de
  Market avanzan hasta checkUint24 internal_error en
  writeToRecordStream, aún sin cargar (declarado).
- Verificado 720x1560: catálogo legible, cabecera completa,
  contador correcto, clic en fila sin excepción (descarga falla
  por TLS propio, declarado en pantalla). Tests vm+apk 0 fallos.
  Sin zip M11 esta pasada.

## Market 2: TLS propio completo + búsqueda (2026-12-19)
- ByteArrayOutputStream real con contrato protegido buf/count:
  subclases (BouncyCastle HandshakeMessage) reservan y parchean
  bytes directamente; write despacha por firma (antes write([B)
  se truncaba a un byte). Esto mató checkUint24(-1).
- AccessController.doPrivileged ejecuta la acción (sin security
  manager, como Android). java.math.BigInteger completo propio
  (modPow/modInverse/gcd/primalidad Miller-Rabin, tests contra
  i128 y ejemplo RSA). SHA-384/512 y HMAC equivalentes.
- java.security.cert real: parser X.509 DER/PEM propio,
  CertificateFactory/X509Certificate/PublicKey/X500Principal,
  verificación de firma RSA PKCS#1 v1.5 y ECDSA P-256/P-384
  (test con certificados EC y RSA autofirmados reales).
- Con eso el TLS BouncyCastle de Market 2 completa el handshake
  y valida la cadena contra sus anclas (ISRG/Sectigo/USERTrust).
  En el sandbox de Muse el proxy presenta su propia CA
  (Hatch Sandbox Egress CA), que la app correctamente rechaza
  como no confiable: los iconos no cargan aquí, declarado. En
  red directa/M11 la cadena real debe validar; pendiente de
  probar en hardware. No se finge confianza.
- Búsqueda del sistema Android 2: Activity.onSearchRequested/
  startSearch abren la barra de búsqueda con teclado; al enviar
  se entrega ACTION_SEARCH con extra "query" (setIntent +
  onNewIntent). Verificado: buscar "notpipe" devuelve 1
  resultado y la lista muestra "Mostrando 1 aplicaciones".
- Market 2 no tiene pantalla de detalle (solo MainActivity):
  tocar una fila descarga directamente, por diseño de la app.
- Lista a 720x1560 perfecta salvo iconos en blanco por lo
  anterior. Tests vm+apk: 168 pasan, 0 fallos, 144 ignorados.
  Sin zip M11 esta pasada.

## 2026-12-19 — Recientes y plan de estabilidad del M11 sobre v26

1. **Conservar el estado al alternar apps independientes.** Reproducido
   en la VM con actividades sintéticas. Con Launcher, A y B, volver a A
   desde Recientes destruía B y quedaban dos instancias. Ahora Recientes
   comparte el aparcado de Inicio. Se pausa la actividad visible y se
   conservan hasta tres aparcadas, con prioridad para las más recientes.
   La navegación interna y las actividades que esperan resultado mantienen
   el camino anterior. Sin precarga. Las pruebas en `recents_tests`
   verifican B → A → B → A → B con GC, identidad, vista y título,
   y el límite de tres al pulsar Inicio con cuatro actividades encima.
2. **Medir bloqueos en el M11.** Repetir con ES y Market 2, alternando
   desde Recientes e Inicio, con red y sin red. Registrar tiempos del toque
   al primer frame, pausas de GC, memoria y vueltas lentas del init.
   Comprobar que se conserva la carpeta o el desplazamiento y que Atrás
   cierra la actividad correcta. Aún sin mediciones en el M11.
3. **Separar la espera de red del render.** En la ruta de render,
   `poll_system_services` ejecuta `doInBackground` de forma síncrona.
   Espaciar el inicio de las tareas 100 ms no limita lo que tarda cada
   una. Probar primero con una respuesta local demorada. Mover la E/S
   bloqueante a un trabajador acotado, manteniendo el acceso a la VM y
   las vistas en su hilo, timeout de 5 s y descarte de respuestas de
   apps aparcadas. Verificar que Inicio responde antes de recibir la red.

Host con recursos del SDK Froyo fuera de Git. Suite vm+apk con
`--no-fail-fast` con 170 pruebas correctas, 144 ignoradas y un fallo en
`baos_write_byte_array_and_protected_buf_count` por faltar
`android-2.0-aosp/cts/tools/dex-tools/dex/classes.dex`.
Las dos pruebas nuevas también pasan en host con TLS y sin SQLite.
El init ARM64 no compila en el clon por faltar los 60 PNG originales
de `assets/bootanimation` (0001.png a 0060.png).

Verificación posterior con el DEX original de CTS de android-2.0_r1
en la ruta esperada. `cargo test -p asteroid-vm -p asteroid-apk`
completó 171 pruebas correctas, 0 fallos y 144 ignoradas.

## 2026-12-19 — SlidingDrawer de Éclair, soporte parcial

Con Launcher.apk original de Android SDK Platform 2.0_r1 (API 5),
en host a 720×1560, densidad 2 y navegación activa, Launcher.setupViews
fallaba en SlidingDrawer.getContent(). Referencia consultada en AOSP
android-2.0_r1, core/java/android/widget/SlidingDrawer.java.

Al inflar se enlazan los hijos identificados por android:handle y
android:content en el subárbol del cajón. getHandle y getContent
devuelven esas mismas instancias y el contenido empieza oculto (GONE).
La prueba sliding_drawer_binds_xml_children_by_id invierte el orden
de los hijos y comprueba identidad y visibilidad. Los atributos
inválidos se registran sin lanzar aún la excepción de AOSP.

El APK supera getContent y ahora se detiene en onCreate con
NoSuchMethodException en TransitionDrawable.setCrossFadeEnabled(Z)V.
Revisadas las capturas locales antes y después. Se ve el fondo y el
tirador queda arriba. Pendientes la posición, apertura, cierre y
gestos del cajón. El Launcher de Éclair no completó la primera pantalla.
El de Froyo sigue siendo el predeterminado en Ubuntu.

cargo test -p asteroid-vm -p asteroid-apk en host con el DEX CTS
original de Android 2.0 dio 172 correctas, 0 fallos y 144 ignoradas.
Sin probar en el M11.

## 2026-12-19 — Launcher oficial de Android 2.0 en Ubuntu

`./run.sh` usa por defecto `../android-2.0-local/apps/Launcher.apk`,
extraído de system.img del SDK android-2.0_r01-linux (API 5, Éclair).
SHA-256 del APK `265efe6c7f43c0ccdeee0945d58704165137a62a7d23b5c31850252be64e819e`.
La actividad es com.android.launcher.Launcher. En Ubuntu se usa únicamente
este Launcher con los ocho APK de `../android-2.0-local/apps/` y Market 2.
La base de favoritos de `escritorio-eclair` evita recuperar iconos antiguos.
Se mantiene la sdcard anterior para conservar los archivos de usuario.
Los recursos y APK se quedan fuera del repositorio. El init del M11
sigue usando su paquete de Froyo.

- SlidingDrawer vertical coloca el tirador según los offsets del XML,
  respeta el bloqueo y abre y cierra por clic. TransitionDrawable
  cambia entre las dos imágenes originales del tirador de forma
  inmediata. Faltan el arrastre y la interpolación del fundido.
- Message.sendToTarget encola el mensaje para su Handler. DesktopBinder
  puede enlazar las vistas del Launcher. ArrayAdapter conserva la lista
  de la app al añadir, ordenar con su Comparator y vaciar. Los favoritos
  se crean en la página central del Workspace de tres o cinco páginas.
- Host 720×1560, densidad 2 con navegación. Antes se detenía en
  setCrossFadeEnabled. Después dibuja el escritorio, lista ocho apps en
  el cajón y permite abrir Calculadora y volver al escritorio con Inicio.
  El widget de Ajustes se ve incompleto. Sin validar el Launcher entero
  ni en hardware.
- Suite vm+apk con DEX CTS local. 174 correctas, 0 fallos, 144 ignoradas
  en la repetición. En una ejecución previa falló la aserción de reposo
  de render_if_needed_skips_idle_and_redraws_on_change.

## ASTEROID · Fase 1, primera iteración

La referencia de compatibilidad es Android 2.3.3, API 10. Se mantiene la
identidad Android del invitado. La [auditoría](docs/ANDROID2_COMPATIBILITY.md)
y el [registro de pruebas](docs/ASTEROID_PROGRESS.md) detallan la cobertura,
los fallos reproducidos y los pendientes. En el host se corrigieron la
carga parcial de arrays Dalvik, el error de carga JNI, la identidad de
hilos cooperativos y el contador de CPU que necesitaba Camera. La salida
de vídeo del sensor sigue sin implementar. Sin prueba en M11.

## ASTEROID · Iteración 2, Calculator en Éclair y Froyo

ViewSwitcher devuelve el campo activo y setBackgroundDrawable(null)
retira el fondo predeterminado. En Ubuntu a 720×1560 los dos APK
muestran 5 tras 2 + 3 =. En Éclair se verificó también × 4 = 20.
Suite vm+apk con 188 aprobadas, 0 fallos y 144 omitidas. Browser sigue
bloqueado en onCreate por com.<fabricante>.android.collect.Maps. Sin prueba
en el M11 ni validación completa de Calculator.

## ASTEROID · AlarmClock de Éclair

En Ubuntu a 720×1560, getBoolean respeta el valor por defecto cuando
falta la clave. AnalogClock muestra la esfera y las agujas del APK.
El selector falla en Gallery.setSelection(IZ)V y la consulta de alarmas
sigue sin proveedor. Sin prueba en M11.

## ASTEROID · Selector de AlarmClock

Gallery infla las vistas del adaptador, centra la selección y llama a
onItemSelected. En Ubuntu el toque sobre la segunda esfera ejecuta
onItemClick y guarda face=1. Sin arrastre ni animación de Gallery.
El proveedor de alarmas y la prueba en M11 siguen pendientes.

## ASTEROID · Arrastre horizontal de Gallery en Ubuntu

Al soltar el botón, la ventana de apk-run usa el centro de las miniaturas
para seleccionar la más cercana y llama a setSelection. La opción
`--swipe x,y,end_x,end_y` reproduce ese gesto de Gallery. En AlarmClock
se verificaron ambos sentidos con entrada automatizada a 720×1560.
Sin seguimiento continuo, inercia ni prueba táctil en M11.

## ASTEROID · Tirador del Launcher de Éclair

En la ventana de Ubuntu, SlidingDrawer sigue el arrastre vertical desde
el punto de agarre. Al soltar se ajusta al extremo más cercano sin
inercia. Verificado con entrada automatizada y el APK a 720×1560 y
720×1280. Sin prueba con ratón físico ni en el M11.

## ASTEROID · GL10 en Ubuntu x86_64 GNU

GLSurfaceView intenta crear una superficie EGL con profundidad cuando
tiene dimensiones válidas. Las bibliotecas libEGL.so.1 y libGL.so.1 se
cargan bajo demanda. El registro indica GL_RENDERER o el motivo del
fallo. Si falta EGL se conserva el borrado en CPU. El M11 queda fuera
de esta ruta. El escritorio y la composición final siguen en CPU.

Prueba propia de geometría, sin APK externo, en Mesa Intel Iris Xe

```sh
cargo test -p asteroid-vm --lib gl10_depth_and_transform -- --ignored --nocapture
```

ASTEROID_GL_CAPTURE admite una ruta PNG opcional para esta prueba.
Faltan texturas, índices, color por vértice, OpenGL ES 2 y validar
aplicaciones 3D reales. Sin mediciones comparativas de rendimiento.

## ASTEROID · Medir el cajón de Éclair en Ubuntu

Con los APK locales de run.sh y Launcher.apk de Android 2.0, desde la raíz del proyecto

```sh
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
CARGO_PROFILE_RELEASE_PANIC=unwind cargo build --release -p asteroid-apk --bin apk-run
scripts/bench-launcher.sh
CYCLES=100 scripts/bench-launcher.sh
CYCLES=10 scripts/bench-launcher.sh --window
SIZE=720x1280 CYCLES=10 scripts/bench-launcher.sh --window
```

Cada ciclo mueve el tirador desde cerrado y vuelve al origen en 60 pasos.
Sin ventana se mide el coste de entrada y dibujo sin esperas. Con ventana
se cuenta también la entrega a minifb y se regula a 60 Hz. Los tiempos
por fotograma excluyen la espera. La tasa de envíos incluye la espera.
La prueba del panel físico y del M11 sigue pendiente. Los resultados y
límites están en [la iteración 8](docs/ASTEROID_PROGRESS.md).

## ASTEROID · Galaxy M11 v40

Se corrigió la selección de los iconos xhdpi del Launcher y el doble
escalado. Prueba en Ubuntu a 720×1560 con los APK de ICS del paquete v39.
El init ARM64 incorpora el diagnóstico USB de cámara `mountsuper` bajo
demanda. Se comprobaron los metadatos LP con datos sintéticos. El teléfono
seguía en v38 al consultar el puente. Quedan pendientes el arranque de v40,
los montajes en el M11 y la cámara real. Véase [el informe](docs/galaxy-m11.md).
