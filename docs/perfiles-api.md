# Perfiles de API: Android 2 y Android 3

Objetivo de Raúl: que el sistema soporte apps de todos los
Android, por etapas. De momento Android 3 (Honeycomb) sin
romper la compatibilidad Android 2.

## Arquitectura

- `crates/vm/src/profile.rs` — `ApiProfile::{Android2, Android3}`,
  bien diferenciado: SDK (10 / 13), release (2.3.3 / 3.2),
  etiqueta y `supports_min_sdk`.
- La VM que gestiona las apps (`Vm`) guarda el perfil activo y
  lo cambia en tiempo real con `switch_api_profile` /
  `toggle_api_profile`, sin reiniciar ni perder apps vivas.
- Interruptor del sistema: en la cortina de notificaciones,
  fila «Android 2 | Android 3» bajo la cabecera. Tocar cambia
  el perfil al instante; el activo va en verde.
- Host: `apk-run --profile android3` arranca en ese perfil y
  `--switch-profile android2|android3` lo cambia entre acciones.

## Qué cambia al pasar a Android 3

- Identidad: `Build.VERSION.SDK_INT` 10 → 13, `RELEASE`
  2.3.3 → 3.2 y propiedades `ro.build.version.*`.
- API Honeycomb registrada solo en ese perfil
  (`register_honeycomb_framework` en `crates/vm/src/android.rs`):
  `Fragment`/`DialogFragment`/`ListFragment`,
  `FragmentManager`/`FragmentTransaction`, `ActionBar`
  (+ `Activity.getActionBar/getFragmentManager/getLoaderManager`),
  animación de propiedades (`Animator`, `ValueAnimator`,
  `ObjectAnimator`, `AnimatorSet`), `Loader`/`AsyncTaskLoader`/
  `CursorLoader`/`LoaderManager` y `ClipData`.
  Estado real en campos; lo no implementado falla claro.

## Compatibilidad Android 2

- Por defecto el sistema arranca en Android 2, identidad
  Froyo/Gingerbread exacta como antes.
- Volver de Android 3 a Android 2 restaura SDK 10 / 2.3.3.
  Las clases Honeycomb ya registradas no se borran (una app
  Android 2 no las usa; borrarlas rompería objetos vivos).
- Verificado: tests vm+apk 180 pasan, 0 fallos, con tests
  nuevos de perfil e interruptor; Launcher Froyo abre y la
  cortina cambia de perfil con clic real a 720×1560.

## Pendiente declarado

- Tema Holo y ActionBar dibujada en ventana (hoy estado real,
  sin chrome visual Honeycomb).
- Fragment adjunto a vistas de verdad (transacciones con
  layout), Loader con callbacks y animación de propiedades
  interpolada por frame.
- Siguiente etapa tras Honeycomb: Android 4 (API 14-15).
