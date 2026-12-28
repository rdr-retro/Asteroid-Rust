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

- Gota grande en movimiento: ~23 ms/frame; píldora 320×88: ~4,7 ms/frame.
- Frame sin cambios: 0 ms (saltado entero).
- Buffer compartido: 230.400 bytes (180×320) para 720×1280; en `Fake`, 0.
- Tests: 6/6 (`cargo test --release -p asteroid-liquid-glass`).

APK demo compilado y firmado (debug, esquemas v2+v3 verificados):
`es.raul.asteroid.liquidglassdemo` 1.0, minSdk 26, targetSdk 37.

## Qué falta (hito 2)

- Que el compositor de la VM intercepte los elementos marcados por apps
  reales y los componga con este material (hoy la demo de escritorio
  prueba el render del sistema; la app demo marca el hueco y en Asteroid
  aún no se rellena solo).
- Verificación en hardware: M11, S3 mini y Xperia sin probar.
- Defectos visuales conocidos frente a Apple: el especular superior aún
  lava algo el texto, la banda difuminada inferior es más gruesa que la
  de Apple, no hay dispersión cromática ni luz según giroscopio/toque.
