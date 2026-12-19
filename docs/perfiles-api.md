# Perfiles de API por app: automático, que no se note

Objetivo de Raúl: que el sistema soporte apps de todos los
Android, por etapas, sin que el usuario cambie nada. Instalas
la app y el sistema se encarga de abrirla con su perfil.

## Cómo se elige (sin interruptor)

- Al instalar, `install_package` lee `minSdkVersion` y
  `targetSdkVersion` del manifiesto y fija el perfil de la
  app en su runtime (`PackageRuntime.profile`):
  - minSdk o targetSdk >= 11 → **Android 3** (3.2, API 13).
  - Época 2.x o sin declarar → **Android 2** (2.3.3, API 10),
    identidad Froyo intacta.
- Al abrir una app (también al restaurarla de multitarea o
  volver a ella con atrás/home), la VM aplica su perfil antes
  de cualquier callback: `Build.VERSION`, propiedades y API
  Honeycomb solo para quien la necesita. Volver al Launcher
  restaura Android 2 exacto.
- La cortina ya no tiene fila «Android 2 | Android 3»: el
  perfil no se nota. `apk-run --profile/--switch-profile`
  queda solo como diagnóstico de host.

Ejemplos reales del corpus: Launcher (min 8, target 8) y
Market 2 (min 3, target 3) abren con Android 2; ES File
Explorer (min 8, target 19) se abre solo con Android 3.

## Base Android 3

- API Honeycomb registrada al entrar una app Android 3
  (`register_honeycomb_framework`): Fragment, ActionBar,
  animación de propiedades, Loader y ClipData, con estado
  real en campos. Las clases no se borran al volver a una
  app Android 2 (rompería objetos vivos); lo que cambia es
  la identidad que ve cada app.
- `ApplicationInfo.targetSdkVersion` devuelve el target real
  del manifiesto de cada app.

## Compatibilidad Android 2

- Apps 2.x nunca ven SDK 13 ni pierden su identidad.
- Verificado: tests vm+apk en verde con tests nuevos de
  selección automática por manifiesto y aplicación por app;
  ES abre con Android 3 sin excepciones a 720x1560 y la
  cortina ya no muestra interruptor.

## Pendiente declarado

- Tema Holo y ActionBar dibujada en ventana.
- Fragment adjunto a vistas de verdad, Loader con callbacks
  y animación de propiedades interpolada por frame.
- Siguiente etapa tras Honeycomb: Android 4 (API 14-15);
  una app con minSdk > 13 hoy recibe Android 3 como mejor
  esfuerzo de esta etapa.
