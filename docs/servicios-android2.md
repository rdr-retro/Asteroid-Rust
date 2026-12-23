# Servicios Android 2 en asteroid-rust: auditoría

Fecha: 2026-12-18. Rama `apk-open`, commit `8db72c7`.
Medido leyendo el código real. No se ha ejecutado nada para esta auditoría.

## Cómo leer esto

- **Completo**: hace lo que pide la API de Android 2.2/2.3 en su uso normal.
- **Parcial**: hay efecto o estado real, pero faltan métodos o casos.
- **Declarado**: la clase existe y responde valores fijos y honestos
  (sin hardware, sin cuentas, sin fondo…), pero no hace el trabajo.
- **Ausente**: no hay clase ni nombre; pedirlo da error.

Punto de entrada: `getSystemService` en `crates/vm/src/android.rs:22354`.
Reconoce **24 nombres** que dan **23 clases** distintas (`storage` y
`devicestoragemonitor` dan la misma `StorageManager`). Un nombre no
reconocido no devuelve `null` como en Android: devuelve error de VM
(`android.rs:22395`). Cada llamada crea un objeto nuevo, no un singleton;
el estado vive en la VM (`SystemServices`, `crates/vm/src/lib.rs:379`),
salvo casos como `UiModeManager.mNightMode`, que vive en el objeto y se
pierde entre llamadas. Las constantes `Context.*_SERVICE` registradas son
22 (`android.rs:2637` y `android.rs:6330`): faltan `UI_MODE_SERVICE` y la
oculta de `devicestoragemonitor`, aunque los nombres sí funcionan.

La semántica está repartida: `system_service_dispatch`
(`android.rs:9182`, 15 clases con brazo propio, más `Display` y
`MediaPlayer`) y brazos sueltos del dispatch general para el resto
(window, layout_inflater, notification, wifi, appwidget, statusbar,
uimode, keyguard, storage). Las clases se registran en
`register_system_services` (`android.rs:6106`) y registros anteriores.

## Conteos medidos

Servicios públicos de Android 2.2/2.3 por `getSystemService`: **29**
contando los 23 presentes y los 6 ausentes de la tabla.

| Estado | Cuántos | Cuáles |
|---|---|---|
| Completo | 1 | clipboard |
| Parcial | 12 | window, layout_inflater, activity, power, alarm, notification, connectivity, audio, appwidget, statusbar, uimode, storage |
| Declarado | 10 | keyguard, location, search, vibrator, wifi, phone, sensor, input_method, wallpaper, account |
| Ausente | 6 | accessibility, backup, device_policy, dropbox, download, nfc |

## Tabla de servicios

| Nombre | Clase | Estado | Evidencia (métodos reales / stub) |
|---|---|---|---|
| `window` | `WindowManager` | Parcial | `getDefaultDisplay` real y `Display` con tamaño/métricas reales (`android.rs:17210`, `android.rs:9590`). `addView`/`removeView`/`updateViewLayout` solo se registran en el log: la ventana flotante no se dibuja (`android.rs:17221`). |
| `layout_inflater` | `LayoutInflater` | Parcial | `inflate` real desde los recursos del APK, con attach al padre y filas genéricas `android.R.layout.simple_list_item_*` (`android.rs:15143`). `setFactory` se guarda pero la factory no se consulta; `setFilter` es stub (`android.rs:15125`). |
| `activity` | `ActivityManager` | Parcial | `getRunningTasks` y `getRunningAppProcesses` salen de la pila real de activities; `getMemoryInfo`/`getMemoryClass` son valores declarados (256 MB / 32); `restartPackage`/`killBackgroundProcesses` caen en el brazo genérico que solo loguea (`android.rs:9440`). |
| `power` | `PowerManager` | Parcial | `newWakeLock` + `acquire`/`release`/`isHeld` con contador real (`android.rs:9201`). `isScreenOn` siempre `true`; `goToSleep`/`wakeUp`/`userActivity` solo loguean. |
| `alarm` | `AlarmManager` | Parcial | `set`/`setRepeating`/`setInexactRepeating`/`cancel` guardan la alarma y al vencer se dispara el `PendingIntent` (`android.rs:9520`, tick en `android.rs:9015`). Pero el intervalo no se guarda: una repetitiva suena una sola vez. Y un `PendingIntent` de tipo servicio falla (`android.rs:9098`). |
| `notification` | `NotificationManager` | Parcial | `notify` (2 formas), `cancel` (2 formas) y `cancelAll` reales, con reemplazo por (paquete, tag, id) y cortina dibujada (`android.rs:9111`, `android.rs:16466`). Sin sonido/vibración/LED y sin clic: `contentIntent` se guarda pero nadie lo dispara. |
| `keyguard` | `KeyguardManager` | Declarado | Solo `inKeyguardRestrictedInputMode`/`isKeyguardLocked`/`isKeyguardSecure`, siempre `false` (`android.rs:22351`). No hay `newKeyguardLock`. La pantalla de bloqueo del sistema (`gui/keyguard.rs`) no la controlan las apps. |
| `location` | `LocationManager` | Declarado | Lista `gps`/`network`/`passive` como nombres, todos desactivados; `getLastKnownLocation` y `getBestProvider` dan `null`; `requestLocationUpdates` nunca llama (`android.rs:9317`). Sin posición inventada. |
| `search` | `SearchManager` | Declarado | `startSearch`/`triggerSearch` solo loguean; el resto devuelve `null` (`android.rs:9563`, `android.rs:22700`). No hay app de búsqueda del sistema. |
| `vibrator` | `Vibrator` | Declarado | `hasVibrator` = `false`, `vibrate` solo loguea (`android.rs:9355`). No llega al motor del M11 ni del host. |
| `connectivity` | `ConnectivityManager` | Parcial | Declara Wi-Fi conectado (tipo 1) y `NetworkInfo` coherente; el resto de tipos da `null` (`android.rs:9241`). Es un estado fijo, no se mide la red real, aunque el host sí tenga red. |
| `wifi` | `WifiManager` | Declarado | `getWifiState` = desactivado, `isWifiEnabled`/`setWifiEnabled`/`startScan` = `false`, listas vacías, `WifiInfo` a cero (`android.rs:14448`). Contradice a `connectivity`, que dice Wi-Fi conectado. |
| `audio` | `AudioManager` | Parcial | Volúmenes por stream, modo y ringer con estado real; `isMusicActive` mira los `MediaPlayer` reales; foco de audio siempre concedido (`android.rs:9393`). Sin salida audible detrás ni efectos. |
| `phone` | `TelephonyManager` | Declarado | Sin SIM (`getSimState`=1), sin teléfono (`getPhoneType`=0), cadenas a `null`, `listen` sin eventos (`android.rs:9305`). `ITelephony.Stub.asInterface` da `null` declarado (`android.rs:22572`). |
| `sensor` | `SensorManager` | Declarado | Lista vacía, `getDefaultSensor` = `null`, `registerListener` = `false` (`android.rs:9343`). |
| `clipboard` | `ClipboardManager` (text) | Completo | `getText`/`setText`/`hasText` sobre texto real guardado en la VM (`android.rs:9363`). Es toda la API de portapapeles de Android 2. No persiste entre arranques ni se comparte con el host. |
| `input_method` | `InputMethodManager` | Declarado | `showSoftInput`/`hideSoftInputFromWindow` devuelven `true` sin tocar nada (`android.rs:9384`). El teclado en pantalla existe (`crates/vm/src/gui.rs:374`) pero lo abre el foco de edición, no este servicio. |
| `wallpaper` | `WallpaperManager` | Declarado | `getDrawable`/`peekDrawable` = `null`; dimensiones deseadas reales; `setBitmap`/`setStream`/`clear` solo loguean (`android.rs:9570`). El fondo que se ve es el del Launcher, no de este servicio. |
| `appwidget` | `AppWidgetManager` | Parcial | `getInstalledProviders` lista proveedores reales de los paquetes instalados; `bindAppWidgetId`/`getAppWidgetInfo`/`deleteAppWidgetId` con estado real; el host infla el `initialLayout` real (`android.rs:22607`). `updateAppWidget` es stub y `getAppWidgetIds` siempre vacío (`android.rs:19927`, `android.rs:19923`): un widget no se actualiza. |
| `statusbar` | `StatusBarManager` | Parcial | API oculta: `expand`/`collapse`/`toggle` abren y cierran la cortina real (`android.rs:22706`). Solo `expand` está registrada en la clase; no hay `disable` ni iconos. |
| `uimode` | `UiModeManager` | Parcial | `getNightMode`/`setNightMode` guardan el valor en el objeto; `getCurrentModeType` fijo; modo coche stub (`android.rs:22340`). No cambia el tema de nada. |
| `storage` (+ `devicestoragemonitor`) | `StorageManager` | Parcial | Un volumen `/mnt/sdcard` real como directorio del host, creado con sus carpetas; `getVolumePaths`/`getVolumeList`/`getPrimaryVolume`/`getVolumeState` = `mounted` (`android.rs:6864`, `android.rs:20547`). Sin montar/desmontar ni más volúmenes. |
| `account` | `AccountManager` | Declarado | `getAccounts`/`getAccountsByType`/`getAuthenticatorTypes` devuelven arrays vacíos honestos (`android.rs:9543`). Sin cuentas ni autenticadores; el resto de la API no está registrada. |
| `accessibility` | `AccessibilityManager` | Ausente | 0 apariciones de la clase en `crates/vm/src`. Solo existe `AccessibilityEvent` suelto (`android.rs:5991`). |
| `backup` | `BackupManager` | Ausente | 0 apariciones en `crates/vm/src`. |
| `device_policy` | `DevicePolicyManager` | Ausente | 0 apariciones en `crates/vm/src`. |
| `dropbox` | `DropBoxManager` | Ausente | 0 apariciones en `crates/vm/src` (sí existe en el crate framework, ver abajo). |
| `download` | `DownloadManager` | Ausente | 0 apariciones en `crates/vm/src`. Tampoco el proveedor `content://downloads`. |
| `nfc` | `NfcManager` | Ausente | 0 apariciones en `crates/vm/src`. |

Extra fuera de `getSystemService` en Android 2.3: Bluetooth.
`BluetoothAdapter.getDefaultAdapter` devuelve un adaptador declarado sin
Bluetooth detrás (`android.rs:22923`).

## ContentProviders

`ContentResolver.query` va a `provider_query` (`android.rs:7237`), que solo
conoce **2 proveedores**. Todo lo demás recibe un cursor vacío real y un
log. `insert`/`update`/`delete` solo escriben en favoritos; en cualquier
otra URI, `insert` da `null` y `update`/`delete` dan 0
(`android.rs:21102`, `android.rs:21158`, `android.rs:21191`).
`registerContentObserver`/`notifyChange` solo loguean, sin notificaciones
(`android.rs:22720`). `acquireContentProviderClient` devuelve un cliente
sin proveedor detrás (`android.rs:22725`). Los proveedores que una app
declare en su manifest no se instancian ni se enrutan: `ContentProvider`
es una clase vacía (`android.rs:5782`).

| Proveedor | Estado | Evidencia |
|---|---|---|
| Launcher favoritos `content://com.android.launcher…/favorites` | Parcial (casi completo) | SQLite real: query/insert/update/delete sobre la tabla `favorites` (`android.rs:6966`, `android.rs:7238`). Sin `getType` ni observadores. |
| MediaStore audio `content://media/…/audio/…` | Parcial | Query real escaneando el directorio de medios: título/artista/álbum/duración ID3/WAV, álbumes y artistas derivados (`android.rs:7164`, `android.rs:7260`). Playlists y géneros: cursor vacío. Sin insert/update/delete. La selección y el orden de la query se ignoran: `provider_query` solo recibe URI y proyección. Ojo: cualquier URI con `media` y `external` entra aquí, así que imágenes/vídeo devuelven filas de audio. |
| MediaStore imágenes/vídeo/ficheros | Declarado | Constantes URI reales registradas (`android.rs:4395`), pero no hay escaneo de imágenes ni vídeo. |
| Contacts `content://com.android.contacts/…` | Declarado | Constantes URI reales (`android.rs:4458`); query = cursor vacío, sin escritura. No hay contactos. |
| Settings `content://settings/…` | Declarado | `Settings.System/Secure/Global` registrados (`android.rs:5963`); `getInt` devuelve el defecto, `getString` da `null`, `put*` devuelve `false` sin guardar (`android.rs:22767`). |
| Calendar | Ausente | 0 apariciones de `CalendarContract` ni de `content://calendar` en `crates/vm/src`. |
| Telephony SMS/MMS `content://sms`, `content://mms-sms` | Declarado | Constantes URI reales (`android.rs:4471`); query = cursor vacío. |
| CallLog `content://call_log/calls` | Declarado | Constantes URI reales (`android.rs:4469`); query = cursor vacío. |
| Browser `content://browser/bookmarks` | Declarado | Constantes y métodos `Browser.*` registrados (`android.rs:2058`); `getAllBookmarks`/`getVisitedLike` dan cursor vacío y `saveBookmark`/`updateVisitedHistory` son stub (`android.rs:19394`). |
| UserDictionary | Ausente | 0 apariciones en `crates/vm/src`. |

`AsyncQueryHandler.startQuery` sí funciona, de forma síncrona, sobre los
2 proveedores reales; `startInsert`/`startUpdate`/`startDelete` solo
loguean (`android.rs:20646`).

## Binder / AIDL

Hay dos mundos que no se tocan:

**1. Crate `crates/binder` (919 líneas de código, 200 de tests).**
Modelo en proceso del driver: `BinderDriver` con `transact`,
`transact_oneway`, handles, referencias débiles y notificaciones de
muerte (`crates/binder/src/driver.rs:78`); `Parcel` mínimo (u32 y
`flat_binder_object`, `crates/binder/src/parcel.rs:41`);
`ServiceManager` nombre → handle (`crates/binder/src/servicemanager.rs:24`);
constantes de protocolo (`crates/binder/src/protocol.rs`). No habla con
`/dev/binder` ni con otro proceso: todo es dentro del mismo proceso.

**2. La VM.** Tiene un `ServiceManager` propio que **arranca vacío**
(`crates/vm/src/lib.rs:623`): nadie registra `activity`, `window`, etc.
Desde DEX, `android.os.ServiceManager.getService/checkService/addService/
listService` existen como nativos (`crates/vm/src/bootstrap.rs:4402`,
`crates/vm/src/natives.rs:35820`), pero `addService` ignora el binder que
le pasan y registra un servicio eco que devuelve los datos tal cual
(`crates/vm/src/natives.rs:35804`). `Binder.transact` tiene código que
enruta al driver (`crates/vm/src/natives.rs:8633`) pero descarta los
Parcel de datos y respuesta (transact con `&[]`), y no está en la tabla
de nativos de `Binder` (`crates/vm/src/natives.rs:820`), así que desde
una app no se llega a él. `IBinder`/`Binder` registrados solo tienen
`attachInterface`, `queryLocalInterface`, `getInterfaceDescriptor`,
`isBinderAlive` y `pingBinder` (`android.rs:5802`, dispatch en
`android.rs:19511`): eso basta para el patrón AIDL local
(`Stub.asInterface` con `queryLocalInterface`), que es como funcionan los
servicios enlazados de las apps.

**Servicios de app (`bindService`): parcial pero real.** `bindService`
resuelve el servicio del manifest, crea la clase real del DEX, llama
`onCreate` y `onBind` reales y entrega el binder a
`onServiceConnected` (`android.rs:8523`, `android.rs:19964`).
`startService`/`stopService` llaman `onStartCommand`/`onDestroy` reales.
`unbindService` solo loguea: el servicio sigue vivo (`android.rs:19928`).
Todo en el mismo proceso y la misma VM, sin IPC.

## Servicios del sistema AOSP sin API pública

El crate `crates/framework` (1.773 líneas) define un `SystemServer` con
**18 servicios** Binder: `activity`, `package`, `window`, `power`,
`phone`, `location`, `alarm`, `bluetooth`, `sensor`, `vibrator`,
`statusbar`, `input`, `dropbox`, `common_time`, `mount`, `netmgr`,
`usb`, `camera` (`crates/framework/src/lib.rs:1002`). Cada uno entiende
2–3 códigos de transacción propios (inventados, no los de AIDL) con
estado en memoria.

Pero **ningún otro crate depende de `asteroid-framework`**: no aparece en
ningún `Cargo.toml` fuera del suyo, y `register_all_services` no se llama
desde la VM ni desde init. Es código aislado con sus tests, no el camino
que usan las apps. El camino real de las apps es el dispatch de la VM de
arriba, sin pasar por Binder.

Por eso, hoy: `ServiceManager.getService("activity")` desde una app da
`null`, aunque `getSystemService("activity")` funcione. Los servicios
internos de AOSP que una app podría buscar por nombre (`package`,
`mount`, `input`, `camera`, `bluetooth`, `common_time`, `netmgr`, `usb`,
`dropbox`) están ausentes en tiempo de ejecución, y solo existen como
modelo en el crate framework.

## Resumen honesto

- De 29 servicios públicos de Android 2.2/2.3: 1 completo, 12 parciales,
  10 declarados, 6 ausentes.
- Lo que una app nota como real: inflar layouts, notificaciones en la
  cortina, alarmas que disparan, portapapeles, volúmenes, widgets que se
  pintan, cortina que se abre, volumen SD, tareas en ejecución.
- Lo declarado es honesto (sin SIM, sin sensores, sin GPS, sin cuentas),
  pero dos servicios se contradicen: `connectivity` dice Wi-Fi conectado
  y `wifi` dice Wi-Fi apagado.
- Proveedores con datos: solo favoritos del Launcher y MediaStore audio.
  El resto son constantes URI con cursor vacío, o nada.
- Binder existe como modelo en proceso y `bindService` de apps funciona
  en local; el `ServiceManager` de la VM arranca vacío y el crate
  framework con los 18 servicios del sistema no está conectado a nada.

## Actualización 2026-12-18 (misma pasada)

Implementados los 6 ausentes: accessibility, backup, device_policy, dropbox,
download, nfc. Ya no queda constante pública Context API 8-10 sin servicio.
Estado tras la pasada, de 29: 1 completo (clipboard), 15 parciales
(+download registro real, dropbox real en memoria, device_policy),
13 declarados (+accessibility, backup, nfc sin hardware), 0 ausentes.
Test: system_services_accessibility_backup_policy_dropbox_download_nfc.
