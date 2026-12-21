# API Android 2.2/2.3: inventario medido (2026-12-18)

Medición: clases/métodos definidos en `framework.jar` + `core.jar` de
Android 2.2 Froyo (FRF91, paquete oficial del SDK de Android) contra lo registrado
en la VM (`Vm::registered_api`, ejemplo `crates/vm/examples/api_audit.rs`).
«Resoluble» = el método se encuentra subiendo por la cadena de
superclases, como hace la resolución en runtime. No mide semántica:
un método registrado puede ser parcial o declarado sin hardware.

## Antes / después de esta pasada

| Medida | Antes | Después |
|---|---|---|
| Clases registradas en la VM | 950 | 1.016 |
| Métodos registrados | 17.364 | 18.147 |
| Clases Froyo registradas | 879/7.213 (12,2%) | 943/7.213 (13,1%) |
| Clases públicas registradas | 863/4.847 (17,8%) | 925/4.847 (19,1%) |
| Métodos exactos | 5.745/65.889 (8,7%) | 6.301 (9,6%) |
| Métodos resolubles por herencia | 11.739 (17,8%) | 12.318 (18,7%) |
| Métodos públicos exactos | 5.498/39.590 (13,9%) | 5.753 (14,5%) |
| Métodos públicos resolubles | 9.173 (23,2%) | 9.428 (23,8%) |
| Referencias externas del corpus sin resolver | 4.245/8.750 (48,5%) | 4.093/8.750 (46,8%) |

Por paquete (público, después): `android/` 636/1.806 clases y
4.782/14.785 métodos resolubles; `java/` 253/780 y 2.862/7.210;
`javax/` 22/178 y 210/1.332; `org/apache/` 0/835 y 661/7.109 (el
HttpClient de Apache sigue sin ejecutar peticiones);
`com/android/` 6/384 y 286/3.629; `dalvik/` 1/31 y 14/118.

Corpus sin resolver por app (después): ES 2.406/5.659, Settings
556/1.555, Phone 502/1.216, Mms 344/1.160, Email 260/1.293,
Contacts 228/1.014, Browser 167/1.131, Camera 104/689, Gallery
80/634, Music 66/649, notPipe 47/533, Launcher 42/865, DeskClock
27/372, Calculator 14/233, Easy Note 11/102, Torch 9/106. Ojo:
referencias de interfaz pueden resolverse en runtime por la clase
receptora aunque la referencia estática no resuelva; y muchas
referencias sin resolver son de rutas que la app no ejecuta en su
flujo principal.

## Qué se implementó en esta pasada

Framework:

- Dispatch con clase declarante: `Settings.System/Secure/Global` ya
  no se confunden entre sí ni con Bundle/SharedPreferences.
- `CompoundButton/CheckBoxPreference.setChecked/toggle/isChecked` con
  estado real y listener (antes un brazo de Preference los sombreaba:
  `isChecked` siempre 0, `isEnabled` siempre 1). Preference completa:
  summary/value/entries/dependencias/listeners y
  `persist*/getPersisted*` escribiendo en SharedPreferences en disco.
- Proveedor Settings real: tablas system/secure/global persistidas en
  `<data>/settings/*.txt`, `get/putInt/Float/Long/String`, `getUriFor`
  por tabla y query `content://settings/...` con columnas.
- `provider_query` con selección (`col op ?`, AND, LIKE) y sortOrder
  reales; ids de álbum/artista MediaStore derivados del escaneo (antes
  constantes 1). Cursor de proveedor desconocido con las columnas de
  la proyección; `getColumnIndexOrThrow` lanza como Android.
- PendingIntent broadcast entrega a receptores registrados y service
  arranca el servicio real (antes error).
- Adaptadores: `notifyDataSetChanged/setAdapter/refresh` buscan listas
  también en árboles detached/ventanas secundarias, no solo en
  `content_view` (modelo multi-ventana de ES).
- `Typeface.createFromAsset/createFromFile` verifican los bytes reales
  (asset del APK o fichero) y declaran que el rasterizado sigue con
  Droid Sans; `Resources.openRawResource` devuelve el stream real.
- `ContentResolver.openInputStream/openOutputStream/getType` para
  `file://` y `content://media/.../<id>` sobre ficheros reales.
- MediaPlayer: `setOnPreparedListener/onError` llamados en
  `prepareAsync` (modelo síncrono declarado).
- `getSystemService` desconocido devuelve null, como Android.
- Superficie referenciada por el corpus: KeyEvent con
  action/keycode, callbacks de Activity, ContextMenu/MenuItem, Uri
  (fragment/query/userInfo/port/fromParts/withAppendedPath), Intent
  extras ArrayList y createChooser sin UI, Handler.obtainMessage con
  what/arg1/arg2/obj, ListPreference/EditTextPreference, Cursor
  observers/notificationUri, AppWidgetManager por componente, Parcel
  obtain/write/read (los overlays nativos ahora crean la clase si
  ningún DEX la define).

Libcore:

- `java.security.MessageDigest` MD5/SHA-1/SHA-256 reales (SHA-256
  nuevo), `javax.crypto.Mac` HmacMD5/SHA1/SHA256 y
  `android.util.Base64` (API 8) con flags.
- `java.text.DateFormatSymbols/DecimalFormatSymbols` con arrays
  reales; DeskClock ya pasa `DigitalClock.onFinishInflate` y pinta la
  fecha (la hora sigue sin salir: su actualización por Handler no
  llega todavía).
- `Thread.getStackTrace()` con frames reales del intérprete (ES lo
  pedía en onResume), getState/getThreadGroup/classloader/handler.
- 31 excepciones que faltaban (InterruptedException, EOFException,
  ParseException, errores de enlace, etc.) para que los catch casen.

## Límites honestos que quedan

- Corpus: 14/16 dibujan primera pantalla con ciclo completo, 2 sin
  LAUNCHER (Easy Note, Phone), 1/16 entera (Calculator). Esta pasada
  no suma ninguna app entera nueva; arregla semántica que bloqueaba
  flujos (Settings, Music, DeskClock, ES).
- ContentProviders declarados en el manifest de cada app siguen sin
  instanciarse ni enrutarse (alarmas de DeskClock, Email, MMS).
- Red: HTTP/HTTPS reales (rustls, feature `tls`), POST con cuerpo,
  cabeceras, redirecciones, chunked, proxy CONNECT y Socket TCP
  vivo (2026-12-19). Apache HttpClient sin execute; WebView sin
  motor; OpenGL no fingido; telefonía/SMS sin radio; código nativo
  `.so` sin ejecutar.
- Clases ausentes conocidas: SmsManager, AudioRecord, Geocoder,
  Calendar*, BackupAgent, BluetoothSocket, DatabaseUtils,
  BigInteger/BigDecimal, Executors/Future, MessageFormat.
- El dispatch principal sigue siendo por nombre+firma con guardas de
  clase puntuales; quedan brazos wildcard sombreados por auditar.
