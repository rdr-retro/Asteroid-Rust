# Liquid Glass interno de Asteroid

Orden de Raúl (2026-12-28): el cristal vive dentro de Asteroid, como en
Apple; la app solo lo pide. La misma app en Android normal (Xperia) cae a
Material Design.

## Dónde vive

- `crates/liquid-glass` (`asteroid-liquid-glass`, sin dependencias): el
  material del sistema. `GlassContainer` agrupa elementos y comparte UNA
  región muestreada del fondo (backdrop reducido a 1/4 o 1/8, solo
  para tinte adaptativo), igual que `GlassEffectContainer` de Apple comparte la
  región de muestreo. Nunca una captura por botón.
- Refracción por SDF de rectángulo redondeado: cerca del borde se muestrea
  el fondo a resolución completa desplazado hacia dentro (lente gruesa),
  distorsión real y nítida sin difuminado — corrección de Raúl tras la v1,
  que parecía difuminada en el borde —, centro nítido, filo especular
  estrecho en el borde superior, sombra
  interior abajo, sombra suave exterior y tinte adaptativo según la
  luminancia de debajo (legibilidad).
- Efecto lupa (v4, aumentado en v5 por orden de Raúl): el interior
  muestrea el fondo hacia el centro (M=1,30 en `Full`, 1,18 en
  `Reduced`, sin lupa en `Fake`), así el texto bajo la
  gota se ve ampliado como con una lente y enlaza con el doblez del borde.
- RGB puro sin marrones (v4): la dispersión separa los canales en el filo
  y una purificación posterior empuja cada canal con color lejos del gris
  medio; el tinte se apaga en esa banda. Franjas rojo/verde/azul limpias,
  sin secundarios sucios ni marrones de canales a media tinta mezclados.
  El blanco/gris y el especular no se posterizan.
- Bajo consumo: si la generación del fondo y los elementos no cambian no
  se redibuja nada; mover un elemento reusa el backdrop. Degradación
  automática e invisible por RAM/pantalla: `Full` / `Reduced` / `Fake`
  (cristal falso sin buffers, para hardware débil tipo S3 mini sin GPU).
- Asteroid anuncia la feature `es.raul.asteroid.liquid_glass` por
  `PackageManager.hasSystemFeature` (gancho en
  `crates/vm/src/camera.rs::camera_feature`, único sitio que responde sin
  tocar `android.rs`).

## Cómo lo pide una app

La app declara `<uses-feature android:name="es.raul.asteroid.liquid_glass"
android:required="false"/>` y en runtime:

```java
boolean glass = getPackageManager()
        .hasSystemFeature("es.raul.asteroid.liquid_glass");
```

Si está, marca el elemento y el sistema lo compone. Si no está (Xperia),
dibuja Material Design. Ejemplo completo:
`asteroid-apps/liquid-glass-demo` (demo hecha por Muse).

## Demo y medición (escritorio, 2026-12-28)

`cargo run --release -p asteroid-liquid-glass --example demo -- salida.png`
Pantalla 720×1280 llena de Lorem ipsum y una gota cápsula 580×300 encima.
Medido en host compartido, release, solo el cristal:

- Gota grande en movimiento y píldora 320×88: ver salida de la demo
  (v5: lupa M=1,30 en `Full` y RGB puro en el filo; gota ~25,8
  ms/frame y píldora ~5,2 ms/frame en host compartido).
- Frame sin cambios: 0 ms (saltado entero).
- Buffer compartido: 230.400 bytes (180×320) para 720×1280; en `Fake`, 0.
- Tests: 10/10 (`cargo test --release -p asteroid-liquid-glass`),
  incluidos dispersión RGB en el filo y ausencia en el centro, lupa
  interior (línea a 40 px del centro se ve a ~52) y pureza de franjas
  (≥85 % de píxeles con color con cada canal cerca de un extremo).

APK demo compilado y firmado (debug, esquemas v2+v3 verificados):
`es.raul.asteroid.liquidglassdemo` 1.0, minSdk 26, targetSdk 37.

## Qué falta (hito 2)

- Que el compositor de la VM intercepte los elementos marcados por apps
  reales y los componga con este material (hoy la demo de escritorio
  prueba el render del sistema; la app demo marca el hueco y en Asteroid
  aún no se rellena solo).
- Verificación en hardware: M11, S3 mini y Xperia sin probar.
- Defectos visuales conocidos frente a Apple: sin luz según
  giroscopio/toque y el centro es cristal claro casi sin velo (Apple mete
  un punto más de frost/tinte adaptativo según el fondo).
