# Liquid Glass interno de Asteroid

Orden de Raúl (2026-12-28): el cristal vive dentro de Asteroid, como en
Apple; la app solo lo pide. La misma app en Android normal (Xperia) cae a
Material Design. Este documento lo cubre todo: arquitectura, API,
fallback, rendimiento medido, verificación, historial y reproducción.

## Qué es

Liquid Glass es el material de cristal del sistema de Asteroid:
refracción real y nítida en los bordes (el fondo se dobla como en una
lente gruesa, sin difuminado), efecto lupa en el interior, separación
RGB pura en el filo sin marrones ni mezclas, filo especular estrecho,
sombra suave y tinte adaptativo según la luminancia de debajo para que
el contenido siga legible.

No es una librería dentro de cada app. El material y el compositor
viven en el sistema; la app marca qué elemento quiere de cristal y
Asteroid lo compone sobre el fondo ya dibujado. Es la misma
arquitectura que Apple: `GlassEffectContainer` agrupa los elementos y
comparten una región muestreada del fondo; aquí todos los elementos
marcados del árbol forman un único contenedor y un único pase.

## Arquitectura

- `crates/liquid-glass` (`asteroid-liquid-glass`, sin dependencias):
  el material. `GlassContainer` agrupa `GlassElement` en un solo
  pase y la lente muestrea la superficie ya compuesta, sin buffer de
  fondo compartido. Nunca una captura por botón.
  - `render(surface, backdrop_src, w, h, generation)`: fondo separado;
    si ni el fondo ni los elementos cambian, salta el frame entero.
  - `render_in_place(surface, w, h, generation)`: el camino del
    compositor. La superficie ya contiene lo dibujado por la app; se
    copia solo la caja unión exacta de los elementos a un snapshot
    reutilizado y la lente muestrea de ahí,
    nunca píxeles ya cristalizados ni la pantalla entera. No salta
    frames porque la superficie llega fresca en cada frame dibujado;
    el frame quieto lo salta la VM antes (`render_gui_if_needed`
    devuelve `Unchanged`). Un test prueba que
    `render_in_place` da píxel a píxel lo mismo que `render`.
- `crates/vm/src/liquid.rs`: el compositor. Tras dibujar el árbol de
  la app (`gui::draw_system`) y antes de los overlays del sistema
  (diálogos, cortina, recientes, navegación, que quedan encima del
  cristal), recoge las vistas marcadas visibles con sus bounds ya
  calculados y las compone en un solo contenedor. La primera vez deja
  constancia en el log del framework con nivel y buffers.
- Feature del sistema: Asteroid anuncia
  `es.raul.asteroid.liquid_glass` por
  `PackageManager.hasSystemFeature` (gancho en
  `crates/vm/src/camera.rs::camera_feature`).
- Bajo consumo, por diseño:
  - Ningún buffer de fondo compartido: se muestrea la superficie.
  - La refracción muestrea a resolución completa con desplazamiento:
    distorsión limpia sin blur (el blur de la v1 se eliminó; salía más
    caro y difuminaba, corrección de Raúl).
  - Frame quieto: 0 ms, no se redibuja nada.
  - Snapshot in-place solo de la caja de los elementos, reutilizado.
  - Degradación automática e invisible por RAM y píxeles de pantalla
    (RAM leída de `/proc/meminfo`; si no se puede leer, `Reduced`):
    - `Full`: RAM ≥ 2 GB y pantalla ≤ 2,5 Mpx. Lupa M=1,30,
      refracción completa, lupa 1,30, RGB puro.
    - `Reduced`: RAM 1–2 GB o pantalla grande. Lupa M=1,18,
      refracción algo más corta, lupa 1,18.
    - `Fake`: RAM < 1 GB (hardware débil tipo S3 mini sin GPU).
      Cristal falso: tinte translúcido, borde luminoso y sombra, sin
      lupa ni buffers de fondo.
  - Pruebas: `ASTEROID_LIQUID_GLASS=full|reduced|fake|off` fuerza el
    nivel o apaga el cristal.

## API para apps

### 1. Declarar la feature (opcional, instala en todas partes)

```xml
<uses-feature android:name="es.raul.asteroid.liquid_glass"
              android:required="false" />
```

### 2. Detectar el sistema

```java
boolean glass = getPackageManager()
        .hasSystemFeature("es.raul.asteroid.liquid_glass");
```

### 3. Marcar el elemento

La app crea una `View` (normalmente transparente) con el tamaño y la
posición del elemento de cristal y la marca con un tag. En código:

```java
View drop = new View(this);
drop.setTag("asteroid:liquid-glass;interactive=1");
```

O en XML, con `android:tag="asteroid:liquid-glass"`.

Parámetros opcionales, separados por `;`:

| Parámetro | Valores | Defecto |
|---|---|---|
| `shape` | `capsule` \| `rounded` | `capsule` (radio = alto/2) |
| `radius` | dp, p. ej. `radius=24` | cápsula, o 16 dp si `rounded` |
| `tint` | ARGB hex, p. ej. `tint=0x3366ccff` | neutro adaptativo |
| `interactive` | `1` \| `0` | `0`; con `1` el especular se refuerza |
| `blur` | dp 0–12, p. ej. `blur=2` | `0` (sin blur, aspecto aprobado) |
| `frost` | `light` \| `none` | alias: `light` = `blur=3`, `none` = `blur=0` |
| `hole` | `cx,cy,r` en dp relativos al elemento, repetible (máx. 4) | sin huecos; círculo sin cristal para contenido sobre el material (el dock ya no lo usa: ver `fg`) |
| `fg` | `cx,cy,r` en dp relativos al elemento, repetible (máx. 4) | sin iconos fg; el icono se redibuja nítido por encima del cristal y la lente muestrea el fondo real, sin disco difuminado debajo (píldoras de bloqueo y cada app del dock) |
| `alpha` | `0..1` | `1`; funde el cristal al retirar el elemento |
| `clean` | `1` \| `0` | `0`; cristal limpio sobre fondo de color (dock) |
| `noshade` | `1` \| `0` | `0`; sin sombra interior del rim (píldoras de bloqueo) |
| `panel` | `1` \| `0` | `0`; panel grande del sistema (cortina): lupa con desplazamiento saturado, borde inferior redondeado, blur reducido a 1/4 |
| marca `asteroid:liquid-glass-fg` | en un `TextView` | texto por encima del cristal: se retira de la primera pasada y se redibuja nítido tras componer (texto de las píldoras de bloqueo con gaussiano) |
| `ox` / `ow` / `oy` / `oh` | dp, p. ej. `ox=-32;ow=64;oy=-20;oh=40` | `0`; desplaza/ensancha la geometría del cristal respecto a la vista (tiradores pegados al borde: lado recto a ras de pantalla; slider de bloqueo: lente completa grande centrada en el tirador) |

### 3b. Cristal en la fuente de un texto (máscara de glifos)

Para texto de cristal (reloj de la pantalla de bloqueo, orden de
Raúl 2026-12-28) la app pone el texto transparente y marca el
`TextView` con `asteroid:liquid-glass-mask;tint=0xff004c6c`. El
compositor renderiza solo ese nodo en blanco sobre transparente,
lee su alfa como máscara de cobertura real de los glifos (misma
fuente, tamaño y posición) y compone el material dentro de esa
forma (`render_glass_mask` en el crate): lupa 1,30 hacia el centro
de la máscara, refracción limpia en el filo de cada glifo según su
distancia chamfer al borde y su normal, dispersión RGB pura sin
marrones, especular superior y tinte para legibilidad. Nada de
rectángulo detrás del reloj: fuera de los glifos no se toca ni un
píxel (test `glass_mask_lives_inside_the_glyph_shape`). Sin la
feature, el texto va sólido como siempre.

Con `canvas=<alfa>` la máscara sale del alfa del lienzo propio de
una vista que se dibuja a sí misma (la forma que morfea de la
pantalla de llamada, orden de Raúl 2026-12-28): la vista pinta su
forma con ese alfa bajo (24) para que el fondo se vea tras el
cristal, marca `asteroid:liquid-glass-mask;canvas=24;tint=0x…` con
el tinte del frame, y el compositor escala ese alfa a cobertura
completa conservando el antialias del borde. El cristal acompaña
el cambio de forma frame a frame, sin saltos ni recortes.

El `blur` es un desenfoque gaussiano ligero POR ENCIMA del cristal ya
pintado, opt-in por elemento (orden de Raúl: el mismo botón con el
mismo glass y gaussiano ligero encima, sin perder el glass). Se
aplica tras la refracción/lupa/RGB, separable y enmascarado a la forma
del elemento, con buffer reutilizado solo de su caja. Con `blur` la
dispersión RGB nace más suave (separación al 55 % y purificación
suave) y queda BAJO el gaussiano, integrada en el cristal
desenfocado; tras el gaussiano solo hay un empujón muy suave y
supresión del canal intermedio contra marrones, sin posterizar
(corrección de Raúl: antes la repurificación completa dejaba el RGB
nítido sobresaliendo sobre el desenfoque). Sin
`blur` el aspecto es exactamente el aprobado (refracción limpia, lupa
1,30, RGB puro). En nivel `Fake` el blur se ignora (cero buffers).

Ejemplo completo de marca:
`asteroid:liquid-glass;shape=rounded;radius=24;tint=0x3366ccff;interactive=1`

Reglas que importan:

- La geometría es la de la vista marcada: bounds tras el layout. Si la
  vista se mueve o cambia de tamaño, el cristal la sigue solo.
- Todos los elementos marcados de la pantalla comparten contenedor y
  pase automáticamente; no hay que agruparlos a mano.
- El contenido dentro de la vista marcada queda bajo el cristal (se
  refracta y amplía). Para contenido que va SOBRE el material
  (iconos del dock), se declara un disco `fg` circular por icono: el
  sistema guarda el icono, la lente muestrea el fondo real y el icono
  se restaura nítido por encima del cristal (con `hole` el disco bajo
  el icono se limpiaba por difusión y se veía una sombra difuminada
  debajo de cada app, corrección de Raúl 2026-12-29).
- Vistas invisibles (`INVISIBLE`/`GONE`) no componen cristal.
- La app no dibuja el cristal ni lleva código de render: solo pide.

### Ejemplo mínimo funcionando

`asteroid-apps/liquid-glass-demo` (demo hecha por Muse, 1.3):
pantalla llena de Lorem ipsum y solo los dos elementos pedidos por
Raúl, marcados con tag y compuestos por el sistema en Asteroid:

| Elemento | Marca |
|---|---|
| Botón normal | `interactive=1` |
| Mismo botón + blur ligero | `interactive=1;blur=2` |

En Android normal la misma app dibuja los dos botones en Material
Design, sin cristal.

## Primera app del sistema: dock de la pantalla de inicio

Orden de Raúl (2026-12-28): implementarlo en apps del sistema, la
primera el dock de la pantalla de inicio. Solo el dock; ninguna otra
app ni elemento.

- Dónde: `asteroid-apps/inicio` (`es.raul.asteroid.inicio`), la
  pantalla de inicio vigente. El dock lo dibujaba `HomeView` en su
  lienzo como caja translúcida pintada; ahora, si la feature existe,
  `HomeLayout` coloca una vista transparente marcada sobre la caja
  del dock (`shape=rounded;radius=28;interactive=1;clean=1;blur=3`,
  variante con desenfoque gaussiano ligero desde 2026-12-29)
  y Asteroid compone el cristal. Sin feature (Android normal) se
  pinta la caja de siempre: fallback intacto.
- Iconos sobre el cristal: un disco `fg` circular por icono del dock
  (radio = medio icono, 0,9 al pulsar), actualizado por `HomeView`
  al dibujar; el icono arrastrado también lleva disco. El compositor
  guarda cada icono, rellena con el fondo de pantalla real antes de
  componer (la lente muestrea textura real, sin disco difuminado
  debajo de cada app) y restaura el icono nítido por encima.
  Máximo 4 discos: arrastrar un icono de la página con el dock lleno
  deja el arrastrado sin disco mientras pasa sobre el dock.
- Cajón de apps: al abrirlo, `alpha` funde el cristal antes de que
  la hoja llegue al dock; con el cajón abierto no hay cristal
  flotando (verificado en escritorio).
- Toque: la vista de cristal no es clicable y `HomeLayout` intercepta
  el dedo como antes; verificado en escritorio tocando el icono de
  Teléfono del dock: `PhoneActivity` en primer plano, igual que
  antes del cristal.
- Captura: `liquid-glass-dock.png` (720×1560, densidad 2, Asteroid
  escritorio, solo Teléfono instalado en el dock). Antes era una
  caja blanca translúcida opaca sobre el fondo; ahora se ve el fondo
  azul refractado a través del dock, con el icono nítido encima.
  Cristal limpio (`clean=1`, corrección de Raúl «que no tenga nada
  dentro ese rectángulo ni líneas en las esquinas»): adaptativo
  uniforme interior/rim, sombra del rim reducida, sin dispersión
  ni purificación RGB sobre el fondo de color y lente que se apaga
  suave junto a los huecos sin muestrear nunca la placa del icono.
  Lupa del dock visible (corrección de Raúl «no se nota el efecto
  lupa»): en `clean`/huecos la lupa es M=1,45 en Full (1,30 en
  Reduced), el doblez del rim va a 0,85 x rim y la lente solo se
  apaga a 18 px del icono (antes 60 px y doblez 0,34: sobre el
  degradado del fondo el dock se veía plano). Es la misma lente de
  la demo aprobada, solo más aumento en el dock ancho y bajo; la
  demo sin `clean` queda idéntica píxel a píxel. Captura de prueba
  `liquid-glass-dock-lupa.png`: el dock real sobre Lorem ipsum
  (fondo de prueba etiquetado) con el texto ampliado y doblado.
  Antes salían un rectángulo interior claro con borde duro, una
  banda azul oscuro del rim y líneas diagonales blancas/cian desde
  las esquinas hasta el icono. Sobre fondo neutro/texto sin `clean`
  la purificación sigue completa y la salida aprobada es idéntica
  píxel a píxel (test de hashes).
- Rendimiento del dock (host compartido, release, solo cristal,
  688×160 con 4 huecos in-place, 120 frames, restaurando solo la
  caja): Full ~11,9 ms/frame, Reduced ~11,6, Fake ~7,2; snapshot
  reutilizado 440.320 bytes, backdrop 0. El frame quieto lo salta la
  VM (0 ms): el dock solo cuesta cuando el inicio se redibuja.
  Sin medir en M11 ni S3 mini.

## Segunda superficie del sistema: cortina de notificaciones

> **Desde el 2026-12-29 (orden de Raúl): sin tinte oscuro.** El panel
> usa `tint=0x00ffffff` (mezcla cero): solo desenfoque y lupa. Los
> botones apagados, la barra de brillo y las tarjetas son elementos
> `clean` + `no_shade` con un velo blanco del 20 %
> (`composite_shade_buttons`); los encendidos siguen en azul claro. Como
> nada oscurece el fondo, cada texto elige tinta clara u oscura según la
> luminancia que tiene detrás (`ink_over`). Lo que se dice abajo del
> tinte oscuro es historia. Sin cristal (grabación u `off`), el panel
> sigue siendo el oscuro opaco.

Orden de Raúl (2026-12-28): «la otra variante con desenfoque para la
cortina de la barra de notificaciones que tenga el borde redondeado».
El dock queda como estaba, sin tocar.

- Dónde: la cortina vigente es `draw_shade_17`
  (`crates/vm/src/gui/systemui17.rs`), invocada desde
  `gui::draw_system` con el reveal que sigue al dedo. Ahora el fondo
  lo pone el compositor (`liquid::composite_shade` en
  `crates/vm/src/liquid.rs`) y el contenido (reloj, brillo, tiles,
  notificaciones) se dibuja encima con `draw_shade_17_content`, sin
  fondo propio. En modo grabación (`rec`, sin píxeles) se mantiene
  el panel opaco de siempre, sin fingir cristal; con
  `ASTEROID_LIQUID_GLASS=off` también panel opaco (diagnóstico).
- Aspecto: panel `panel=1` a ras de pantalla por arriba y los lados,
  radio 28 dp solo visible en el borde inferior redondeado —y solo
  mientras la cortina no llega abajo del todo: pegada a la
  navegación el radio es 0 (esquinas rectas a ras) y al subir
  aparece y crece suave (smoothstep sobre la distancia al fondo)
  hasta los 28 dp completos a 28 dp de separación, siguiendo al
  dedo sin salto (orden de Raúl: «Cuando llegue la cortina abajo
  se quite el borde redondo y si lo subes aparece»; función
  `shade_radius` en `crates/vm/src/liquid.rs`)—, blur
  gaussiano ligero `blur=3dp` sin perder el glass, tinte oscuro
  uniforme (mezcla 55 % hacia `0x0f1013`) para que el contenido
  claro se lea, refracción y RGB suave solo en el rim inferior,
  integrado bajo el gaussiano sin sobresalir ni marrones, y
  contención estricta: nada blanco fuera de la forma, esquinas
  limpias sin líneas ni rectángulo interior.
- Lupa del panel (orden posterior de Raúl: «se tiene que
  distorsionar más efecto lupa el desenfoque está bien»; el
  gaussiano no cambió): un panel de 720x1464 con la lupa lineal de
  la gota desplazaría el fondo ~170 px en los extremos, así que el
  panel usa desplazamiento saturado tanh al ampliar el gaussiano
  reducido: amplía ~1,22 en el centro y dobla el fondo ~40 px en
  los lados y ~57 px en el borde inferior en `Full` (~0,7× en
  `Reduced`; en `Fake` no hay lupa ni blur). Además el doblez del
  rim inferior subió de 0,34×rim a 0,85×rim como el dock limpio.
  El gaussiano sigue reducido a 1/4 antes de aplicarlo (a
  resolución completa costaba ~140 ms/frame medidos; la gota a
  pantalla completa, ~181) y el snapshot in-place del panel sigue
  siendo solo la franja inferior (720x96), no la pantalla entera;
  en `Fake` snapshot y blur son cero y queda tinte translúcido con
  filo inferior. El contenido de la cortina va sobre el cristal y
  no se distorsiona.
- Barra de estado en modo liquid: al bajar la cortina, la barra
  (hora, señal, batería) es la misma pieza de cristal que el panel,
  sin corte entre barra y cortina: no se pinta fondo opaco sobre el
  cristal, solo los glifos encima, con la tinta fundiéndose a
  blanco según el reveal cubre la barra y fondo normal solo en lo
  aún sin tapar durante el arrastre parcial. Al cerrar, la barra
  vuelve a su aspecto normal de siempre.
- Bajada del todo, solo fondo de pantalla (orden de Raúl: «Cuando
  esté bajada del todo no se debe ver lo que hay detrás solo el
  fondo de pantalla»): hasta el 80 % del recorrido tras el cristal
  se ve lo de detrás como siempre; en el último tramo el backdrop
  se mezcla suave (smoothstep, `shade_wallpaper_mix` en
  `crates/vm/src/liquid.rs`) hacia el fondo del sistema —el mismo
  `default_wallpaper.png` que usa el inicio, único fondo accesible
  en el sistema; si no se puede leer se deja lo de detrás sin
  fingir otro fondo— y abajo del todo el cristal muestrea solo ese
  fondo, sin iconos ni texto de la app. Al empezar a subir, lo de
  detrás reaparece progresivo siguiendo al dedo, sin salto.
- Contenido que baja con el dedo, como en iOS (orden de Raúl: «Al
  deslizar la cortina hacia abajo los botones incluido la batería
  señal brillo wifi etc todo debe de bajar hasta ponerse su
  posición normal como en ios»): todo el contenido —reloj, fecha,
  botones de cabecera, brillo, tiles y notificaciones— empieza
  desplazado hacia arriba, recortado por arriba al inicio del
  gesto, y baja con el dedo hasta su posición normal abajo del
  todo (`shade_content_offset`: un tercio del recorrido restante,
  parallax tipo iOS; offset 0 al asentarse, sin salto). Al subirla
  todo sube con ella. Los glifos de la barra (hora, batería,
  señal, wifi) también bajan hasta su sitio
  (`shade_status_offset`), y el contenido se desliza por debajo de
  la franja de la barra, sin solapes. Antes el contenido ya estaba
  en su sitio final y el panel solo lo descubría al bajar.
- Gesto intacto: el panel revelado sigue al dedo píxel a píxel y al
  soltar se asienta como antes (v92). El contenido no se sale del
  panel revelado y el velo sobre lo no tapado se mantiene. Con la
  cortina bajada, el cristal de la app que queda bajo ella (el dock)
  no se compone encima; lo que asoma por debajo del borde conserva
  el suyo.
- Verificado en escritorio: captura `liquid-glass-cortina.png`
  (720x1560, densidad 2, con barra de navegación, cortina abierta
  sobre el inicio: fondo desenfocado y ampliado tras el cristal
  —la fecha y el icono de Teléfono se ven más grandes y doblados—,
  borde inferior redondeado sobre la navegación, contenido
  legible) y `liquid-glass-cortina-lupa.png` (la misma cortina
  sobre el Lorem ipsum de la demo, fondo de prueba: texto
  claramente ampliado y doblado en los bordes);
  arrastre parcial a fracción 0,51 con el borde redondeado siguiendo
  al dedo y el dock intacto debajo; toque en el tile Bluetooth con
  la cortina abierta: «Bluetooth activado». Log: «Liquid Glass:
  cortina con desenfoque compuesta por el sistema (Full, borde
  redondeado, snapshot+blur N bytes)».
- Rendimiento (host compartido, release, solo cristal, panel
  720x1464 con blur 6 px, 60 frames): antes de la lupa Full 35,0,
  Reduced 36,1, Fake 5,1 ms/frame; con la lupa Full ~33,7-38,5,
  Reduced ~31,8-33,6, Fake ~4,5-4,7: dentro del ruido del host,
  la lupa no añade buffers ni pases (solo cambia dónde muestrea
  la ampliación del gaussiano). Memoria retenida reutilizada: 803.520 bytes en
  Full/Reduced (franja snapshot 276.480 + buffers del gaussiano
  reducido 527.040), 0 en Fake. Es el elemento más caro del sistema
  por área (~1M de píxeles): solo cuesta en frames que se dibujan
  (arrastre/apertura); cortina quieta o cerrada, 0 ms. Sin medir en
  M11 ni S3 mini; en hardware débil el nivel automático baja a
  Reduced/Fake por RAM.

## Fallback Material Design (Android normal / Xperia)

1. La app declara la feature con `required="false"`: instala igual.
2. En runtime, `hasSystemFeature("es.raul.asteroid.liquid_glass")`
   devuelve `false` fuera de Asteroid.
3. La app no marca ningún elemento y dibuja su interfaz Material
   Design normal (en la demo: los dos botones en Material sobre el
   mismo Lorem ipsum; el de blur pasa a ser un botón Material más,
   sin gaussiano).
4. No hay código de cristal en la app que pueda fallar: sin feature,
   ni se crea la vista marcada.

Cómo se comprueba: instalar el APK demo en el Xperia y abrirlo; debe
verse «Material Design (sin Liquid Glass en este sistema)» y los dos
botones Material, sin cristal. En Asteroid debe verse «Botón Liquid
Glass (lo pone Asteroid)» y los dos botones refractando el texto,
con el segundo suavizado por el gaussiano. La comprobación
en el Xperia real está pendiente (ver verificación).

## Rendimiento medido

Host compartido, build release, solo el cristal (sin dibujar la app).
Método: `cargo run --release -p asteroid-liquid-glass --example demo`,
120 frames por medición, pantalla 720×1280 llena de Lorem ipsum.

- Optimización 2026-12-28 (orden de Raúl: «sin cambiar
  absolutamente nada»), A/B en el mismo host alternando binarios
  antes/después, 3 rondas, mediana, fondo tipo texto 720×1280 y
  generación nueva por frame: píldora 320×88 2,47 -> 1,90 ms/frame
  (-23 %); píldora con blur 4,96 -> 4,66 (-6 %, la mejora menor);
  gota 580×300 10,40 -> 7,13 (-31 %); dos botones de la demo
  7,17 -> 5,58 (-22 %); píldora `Reduced` 2,39 -> 1,83 (-24 %);
  píldora `Fake` 1,71 -> 1,61 (-6 %); gota in-place 10,64 -> 7,45
  (-30 %). Frame quieto sigue a 0 ms. Qué se hizo: filas en
  paralelo (máx. 4 hilos, solo áreas >= 12.000 px y más de un
  núcleo; en un núcleo no se crea ningún hilo), SDF sin normal
  donde no se usa, geometría precalculada, intervalos de fila que
  saltan las esquinas de la caja, gaussiano sin clonar la caja
  (antes una copia entera por frame) con núcleo en pila, y dos
  buffers eliminados: el backdrop reducido (230.400 bytes a
  720×1280; nadie leía sus píxeles) y el margen de 40 px del
  snapshot in-place (gota: 1.003.200 -> 696.000 bytes). Identidad
  visual probada con hashes FNV-1a de la superficie completa
  antes/después en píldora, píldora con blur, gota, `Reduced` y
  `Fake`, y test permanente `optimized_output_is_pixel_identical`.
- Gota grande 580×300 en movimiento: ~29,0 ms/frame (hito 2; en v5
  se midieron ~25,8 en el mismo host, la variación es del host
  compartido, no del material: el aspecto no cambió).
- Píldora de control 320×88 en movimiento: ~5,6 ms/frame en el hito
  2; remedida tras la corrección del borde, ~3,5 ms/frame (host compartido, la
  variación entre sesiones es del host).
- La misma píldora con blur ligero (`blur=2dp` a densidad 2 = 4 px):
  ~7,5 ms/frame en la remedición. El gaussiano añade ~4 ms solo en el elemento que
  lo pide y solo en frames que se dibujan; el frame quieto sigue a
  0 ms y el buffer es la caja del elemento reutilizada.
- Gota in-place (camino del compositor, superficie fresca):
  ~29,9 ms/frame incluyendo restaurar la superficie de prueba en
  cada frame, que en la VM ya viene dibujada por la app; el coste
  extra del in-place frente a `render` es el snapshot de la caja.
- Frame sin cambios: 0 ms (saltado entero).
- Buffer de fondo compartido: 0 bytes en todos los niveles (el
  backdrop reducido de 230.400 bytes se eliminó en la optimización:
  ningún píxel lo leía).
- Snapshot in-place: caja exacta del elemento; para la gota
  580×300, 580×300×4 = 696.000 bytes reutilizados, no por frame.
- Tests: 20/20 en el crate (nuevo: panel de cortina con blur,
  borde inferior redondeado contenido, sin lupa gigante y snapshot
  de franja; identidad demo/dock intacta) (nuevo: huecos dejan el contenido
  intacto y `alpha=0` no toca ni la sombra) (incluye identidad píxel a píxel tras
  optimizar y acabado del borde sin motas
  RGB sobre el contorno, corrección de Raúl) (refracción, nitidez sin blur, gaussiano
  ligero que suaviza sin comerse el glass y sin manchar fuera, dispersión
  RGB en el filo y ausencia en el centro, pureza de franjas ≥85 %,
  lupa M=1,30, cero buffers de fondo, frame quieto saltado,
  `Fake` sin buffers, especular superior, `render_in_place` idéntico
  a `render`) y test de parseo de la marca en la
  VM (`crates/vm/src/liquid.rs`).

Límites de la medición: host compartido con CPU limitada, no hardware
real; los ms absolutos no se trasladan al M11 ni al S3 mini. Lo que sí
vale en cualquier sitio: frame quieto gratis, cero buffers de fondo, coste
proporcional al área del cristal y cero buffers en `Fake`.

## Verificado y no verificado

Verificado en escritorio (2026-12-28):

- Material v1–v5 con capturas reales y correcciones de Raúl
  (distorsión limpia, RGB puro sin marrones, lupa 1,30).
- Hito 2: la app demo corriendo dentro de Asteroid en escritorio con
  la gota marcada compuesta por el compositor del sistema sobre el
  Lorem ipsum de la propia app (captura
  `liquid-glass-hito2.png`, demo hecha por Muse).
- APK demo 1.1 (`es.raul.asteroid.liquidglassdemo`, versionCode 2,
  minSdk 26, targetSdk 37, firma debug esquemas v2+v3 verificados).
- Dock de inicio con cristal en Asteroid escritorio (captura
  `liquid-glass-dock.png`): 1 elemento compuesto por el sistema
  (Full, snapshot 440.320 bytes), icono de Teléfono nítido sobre el
  cristal y toque verificado abriendo Teléfono; cajón abierto sin
  cristal flotando. Sin verificar en hardware.
- Cortina de notificaciones con desenfoque y borde inferior
  redondeado en Asteroid escritorio (captura
  `liquid-glass-cortina.png`): gesto que sigue al dedo y toque en
  tile Bluetooth verificados; dock intacto bajo la cortina.
- Botón + blur ligero: demo 1.4 (versionCode 5, firma debug v2+v3
  verificada) corriendo en Asteroid escritorio, 2 elementos
  compuestos por el sistema (log del compositor), captura
  `liquid-glass-botones.png` etiquetada demo hecha por Muse. El
  botón con blur se ve suavizado junto al mismo botón nítido, sin
  motas RGB en el contorno y sin nada blanco fuera de la forma
  (recorte ampliado revisado antes/después; test de contención).

No verificado:

- Hardware real: Galaxy M11, Galaxy S3 mini y Xperia sin probar. En
  el S3 mini el nivel esperado es `Fake` o `Reduced` por RAM, sin
  medir. En el Xperia el fallback Material está implementado pero no
  comprobado en el teléfono.
- Frente a Apple: sin luz según giroscopio/toque (solo refuerzo de
  especular con `interactive`), sin morphing entre elementos del
  contenedor, centro cristal claro casi sin velo (Apple mete un punto
  más de frost/tinte adaptativo según el fondo) y franjas RGB más
  saturadas que las de Apple, precio del «sin mezclas» pedido.
- Elementos marcados dentro de listas con scroll, diálogos o
  ventanas secundarias: el compositor recorre el árbol de contenido
  principal; lo demás no está probado.
- Modo grabación de órdenes del framebuffer (`rec`): sin píxeles, el
  cristal se omite a propósito.

## Historial

- v1 `d24035d`: material interno, contenedor con backdrop compartido,
  feature del sistema, demo Lorem ipsum + gota, APK demo con fallback
  Material. El borde difuminaba (backdrop reducido con blur).
- v2 `3abfa5d`: distorsión real y limpia. Refracción a resolución
  completa sin blur; más barato que la v1. Raúl: «Perfecta genial».
- v3 `2d4a4d0`: separación RGB ligera en el filo.
- v4 `de90166`: efecto lupa interior (M=1,10) y RGB puro sin
  marrones (purificación de canales, tinte apagado en la banda).
- v5 `f840c7b`: lupa aumentada a M=1,30 en `Full` (1,18 `Reduced`,
  sin lupa en `Fake`), RGB puro intacto.
- Hito 2 `19ea6a9`: API de marca por tag, compositor de la VM que
  rellena los elementos de apps reales (`crates/vm/src/liquid.rs`),
  `render_in_place` con snapshot de la caja de elementos, demo 1.1
  marcando la gota de verdad y esta documentación completa.
- Botones + blur `7b63f1d`: parámetro opt-in `blur=<dp>` /
  `frost=light` con gaussiano ligero sobre el cristal y
  repurificación RGB. Ese cambio añadió además una galería de tipos
  no pedida por Raúl.
- Corrección «se sale algo blanco»: contención estricta del efecto
  dentro de la forma (cobertura cero en el contorno y fuera,
  purificación RGB y gaussiano solo con d<0), sombra pegada bajo el
  cristal (antes saltaba el interior de la forma desplazada y
  quedaba una franja de fondo blanco entre botón y sombra), rim
  inferior definido en gris y etiquetas de la demo sin fondo casi
  blanco. Test nuevo: ningún píxel fuera de la forma se aclara
  (solo sombra oscura). Demo 1.4 (versionCode 5).
- Corrección exacta: fuera la galería no pedida
  (prominente, navegación, segmentado, circular, interruptor); la
  demo 1.3 deja solo el botón normal y el mismo con gaussiano
  ligero. Acabado del borde arreglado: cobertura y filo especular
  con smoothstep, sombra solo fuera del cristal y más suave, color
  apagado junto al contorno antes de purificar (sin motas RGB
  sueltas sobre la línea ni banda blanca dura), sin difuminar la
  refracción ni mezclar el RGB interior.

- Corrección «RGB sobresale sobre el desenfoque»: en el botón con
  blur la separación RGB quedaba nítida por encima del gaussiano
  (repurificación completa tras el blur). Ahora con blur la
  dispersión nace al 55 % con purificación suave y queda bajo el
  gaussiano; tras él solo empujón muy suave y supresión del canal
  intermedio contra marrones, sin posterizar. Botón normal intacto,
  RGB puro nítido. Test nuevo: filo con blur medido más suave que el
  normal (menos píxeles saturados), RGB presente y sin marrones;
  contención sin blanco fuera intacta.
- Optimización sin cambio visual: filas en paralelo, SDF sin normal
  fuera del rim, intervalos de fila, gaussiano sin clonar la caja y
  núcleo en pila, backdrop reducido eliminado (nadie leía sus
  píxeles, -230.400 bytes a 720×1280) y snapshot in-place sin el
  margen de 40 px que la lente nunca muestreaba (gota
  1.003.200 -> 696.000 bytes). Salida idéntica píxel a píxel
  probada con hashes antes/después y test permanente. Medido A/B:
  gota -31 %, píldora -23 %, dos botones -22 %, blur -6 %.

- Dock de inicio: primera app del sistema con Liquid Glass (solo el
  dock, orden de Raúl). Parámetros nuevos `hole` (contenido sobre el
  cristal) y `alpha` (fundido), lente que no muestrea los huecos y
  purificación RGB apagada sobre fondo de color. Tests 17/17 con la
  identidad aprobada intacta.
- Dock con lupa visible: M=1,45 y doblez de rim 0,85 en
  `clean`/huecos, lente activa desde 18 px del icono. Test nuevo
  `dock_loupe_is_visible_like_the_demo` (línea a 40 px del centro
  vista a ~58 y rim no plano sobre degradado); tests 19/19,
  identidad aprobada intacta, toque del dock reverificado.
- Dock limpio: parámetro `clean=1` (también automático con huecos):
  nada dentro del rectángulo ni líneas en las esquinas. Causas
  corregidas: salto de adaptativo interior/rim, sombra y
  purificación tiñendo la banda del rim sobre azul, y la lente
  muestreando la placa blanca del icono al cruzar el hueco. Test
  nuevo de dock limpio sin líneas; tests 18/18, identidad aprobada
  intacta, toque del dock reverificado en escritorio.

- Cortina de notificaciones: variante con desenfoque y borde
  inferior redondeado (orden de Raúl; dock sin tocar). Parámetro
  nuevo `panel=1`: interior identidad con tinte oscuro uniforme sin
  lupa gigante, refracción/RGB suave solo en el rim inferior,
  gaussiano reducido a 1/4 y snapshot de franja inferior. Contenido
  de la cortina separado del fondo (`draw_shade_17_content`) y
  dibujado sobre el cristal; gesto que sigue al dedo intacto y
  cristal de la app bajo la cortina sin componerse encima. Tests
  20/20, identidad aprobada intacta.
- Cortina con más lupa (orden de Raúl: «se tiene que distorsionar
  más efecto lupa el desenfoque está bien»): desenfoque intacto,
  lupa de desplazamiento saturado al ampliar el gaussiano
  (~1,22 en el centro, ~40 px de doblez lateral y ~57 px abajo en
  Full) y rim inferior a 0,85×rim. Test del panel actualizado:
  línea del fondo ampliada pero acotada en vertical y lateral.
  Tests 20/20, identidad demo/dock intacta, gesto y tile
  reverificados en escritorio.
- Barra de estado en modo liquid (orden de Raúl: «Veo un corte
  entre la barra de la batería señal y hora y la cortina debe
  ponerse modo liquid al bajarlo»): la causa era que el contenido
  de la cortina terminaba repintando la barra con fondo opaco sobre
  el cristal, una franja plana con corte sobre el panel, y que la
  barra opaca se pintaba antes de componer el cristal. Ahora, con
  la cortina bajando, la barra no se pinta opaca: es la misma pieza
  de cristal que el panel (`draw_status_bar_17_glass`, solo glifos
  de hora/batería/señal encima, tinta fundida a blanco según el
  reveal cubre la barra y fondo normal solo en lo aún sin tapar,
  sin salto en el arrastre parcial). Cerrada, la barra vuelve a su
  aspecto normal. Test nuevo
  `glass_status_bar_has_no_opaque_seam`; tests crate 20/20 y VM
  shade/glass/liquid/brightness 8/8, identidad demo/dock intacta,
  gesto y tile Bluetooth reverificados, capturas
  `liquid-glass-cortina.png` y `liquid-glass-cortina-media.png`
  sin corte en la zona barra/cortina.
- Borde redondo según posición (orden de Raúl: «Cuando llegue la
  cortina abajo se quite el borde redondo y si lo subes
  aparece»): `composite_shade` recibe también el recorrido
  completo (`shade_h`) y el radio inferior es
  `28dp * smoothstep(distancia_al_fondo / 28dp)`: 0 abajo del
  todo (esquinas rectas a ras de la navegación), aparece en
  cuanto se sube y llega a los 28 dp completos a 28 dp de
  separación, sin salto siguiendo al dedo. Test nuevo
  `shade_radius_vanishes_at_bottom_and_returns_when_lifted` en la
  VM y esquinas rectas con radio 0 en el test del panel del
  crate; tests crate 20/20, identidad demo/dock intacta, gesto y
  tile Bluetooth reverificados, capturas
  `liquid-glass-cortina.png` (abajo del todo, sin borde redondo)
  y `liquid-glass-cortina-media.png` (a media subida, con borde
  redondeado), esquinas inferiores revisadas ampliadas en ambas.
- Cortina abajo del todo solo con fondo de pantalla (orden de
  Raúl: «Cuando esté bajada del todo no se debe ver lo que hay
  detrás solo el fondo de pantalla»): mezcla smoothstep del
  backdrop hacia el fondo del sistema en el último 20 % del
  recorrido (`shade_wallpaper_mix`/`blend_to_wallpaper` en
  `crates/vm/src/liquid.rs`, fondo aplicado en `gui::draw_system`
  antes de componer el cristal). Fuente: el
  `default_wallpaper.png` del inicio, único fondo del sistema.
  Test nuevo `shade_backdrop_is_only_wallpaper_at_bottom`; tests
  crate 20/20 y VM shade/liquid/glass en verde, identidad
  demo/dock intacta. Captura `liquid-glass-cortina.png` sobre la
  demo Lorem ipsum: abajo del todo no se ve el texto, solo el
  fondo; `liquid-glass-cortina-media.png` a media subida sí se ve
  la app tras el cristal. Gesto y tile Bluetooth reverificados.
- Esquinas blancas de la cortina (orden de Raúl: «Y las esquinas
  esas blancas», con aclaración: «la parte de abajo donde todavía
  se ve el contenido real que no se opaque»): el triángulo fuera
  del borde redondeado quedaba con la app blanca tal cual contra
  el velo oscuro de debajo, como dos esquinas blancas. Arreglo:
  debajo del borde ya no hay velo oscuro ni opaco, el contenido
  real se ve nítido tal cual, y las esquinas restauran ese mismo
  contenido original sin oscurecer (`save_shade_corners`/
  `restore_shade_corners` en `crates/vm/src/liquid.rs`, enganchado
  en `gui::draw_system`), continuo con lo de debajo en todo el
  recorrido. Test nuevo `shade_corners_have_no_white_triangles`;
  tests crate 20/20 y VM liquid 4/4, identidad demo/dock intacta,
  gesto y tile Bluetooth reverificados, esquinas revisadas
  ampliadas en `liquid-glass-cortina.png` (abajo del todo, solo
  fondo) y `liquid-glass-cortina-media.png` (media subida,
  contenido real nítido debajo).
- Contenido de la cortina que baja como en iOS (orden de Raúl:
  «Al deslizar la cortina hacia abajo los botones incluido la
  batería señal brillo wifi etc todo debe de bajar hasta ponerse
  su posición normal como en ios»): `shade_content_offset` en
  `crates/vm/src/gui/systemui17.rs` desplaza todo el contenido
  (cabecera, brillo, tiles, notificaciones) hacia arriba un
  tercio del recorrido restante y lo asienta en su posición
  normal abajo del todo, monótono píxel a píxel sin saltos;
  `shade_status_offset` hace bajar igual hora, batería, señal y
  wifi, y el contenido pasa por debajo de la franja de la barra
  sin solaparla. Test nuevo
  `shade_content_descends_to_its_normal_position`; tests crate
  20/20 y VM shade/glass/liquid/brightness 12/12, identidad
  demo/dock intacta, gesto y tile Bluetooth reverificados
  («Bluetooth activado»), capturas `liquid-glass-cortina-media.png`
  (media bajada, contenido desplazado y recortado por arriba,
  contenido real nítido debajo) y `liquid-glass-cortina.png`
  (abajo del todo, todo en su sitio, solo fondo tras el cristal).
- Batería que sube con la cortina (orden de Raúl: «Pero al subir
  la cortina si debe de subir la batería»): `shade_status_offset`
  solo recorría media altura de barra y la batería parecía
  quedarse pegada al cerrar; ahora recorre la altura entera,
  simétrico bajar/subir (el offset solo depende del reveal),
  monótono píxel a píxel sin saltos, y cerrada del todo la barra
  vuelve a su aspecto normal en su sitio. Test de simetría en
  `shade_content_descends_to_its_normal_position`; tests crate
  20/20 y VM shade/glass/liquid/brightness 12/12, identidad
  demo/dock intacta, gesto y tile Bluetooth reverificados,
  capturas `liquid-glass-cortina-media.png` (media subida,
  batería visiblemente desplazada hacia arriba con la cortina) y
  `liquid-glass-cortina.png` (abajo del todo, posición normal).

- Tiradores y reloj de la pantalla de bloqueo (orden de Raúl:
  «Ahora añade glass a los tiradores de la pantalla de bloqueo» y
  ampliación: también la fuente del reloj). La pantalla vigente es
  la app `asteroid-apps/bloqueo`: tiradores laterales `SlidingTab`
  (candado a la izquierda, sonido a la derecha, 104×80 dp pegados
  al borde) marcados con geometría extendida `ox/ow` para el lado
  recto a ras de pantalla, fondo transparente y tinte del tema;
  reloj `DigitalClock` con texto transparente y marca de máscara
  de glifos. Solo lo pide `LockScreen` (`setLiquidGlass(true)`):
  los tiradores de llamada no cambian. La pantalla de reserva del
  sistema (`render_keyguard`) lleva el mismo cristal en su píldora
  de gesto y en los dígitos del reloj (máscara de glifos Storopia).
  Captura `liquid-glass-bloqueo.png` en escritorio 720×1560:
  dígitos de cristal legibles y tiradores refractando el fondo;
  gesto verificado arrastrando el tirador izquierdo hasta
  desbloquear («pantalla de bloqueo: desbloqueado»). Medido en
  host release: reloj enmascarado ~6,7 ms/frame (37.440 px de
  glifo en la prueba), tirador 208×160 ~3,3 ms/frame, frame quieto
  0 ms. Tests crate 21/21 (nuevo: cristal solo dentro del glifo,
  RGB puro en su filo sin marrones, fuera intacto) y VM liquid 5/5.
  Defecto exacto: sobre fondo claro el filo de los tiradores sale
  claro y grueso; sin verificar en hardware M11/S3 mini.
- Tiradores de bloqueo con el mismo estilo que el dock (orden de
  Raúl: «Se ve horrible arreglalo», «Los dígitos no los toques»,
  «Tienen color diferente en el centro», «Haz el mismo estilo que
  el dock»). Solo tiradores; dígitos intactos. Causas medidas: el
  tinte fuerte del tema dejaba el interior gris/azul plano con el
  centro de otro color, sin `clean` la banda del rim salía gruesa
  y despegada, y `setBackgroundColor(TRANSPARENT)` no retiraba la
  placa sólida de la pestaña en la VM, así que el cristal
  muestreaba esa placa (`primary_container`/`secondary_container`
  exactos) en vez del fondo de pantalla. Arreglo en
  `SlidingTab.setLiquidGlass`: marca `clean=1` sin tinte, como el
  dock aprobado, y `setBackground(null)` para retirar la placa.
  Resultado en captura 720×1560: ambos tiradores uniformes en
  centro y borde, refractando el fondo real, filo fino, iconos
  nítidos; gesto de desbloqueo reverificado y tests crate 21/21
  (identidad demo/dock/cortina intacta). Sin verificar en
  hardware M11/S3 mini.
- Fondo de pantalla nuevo elegido por Raúl (2026-12-28, océano
  azul con esfera de cristal, peces y ciudad). Sustituye a
  `crates/vm/assets/wallpaper/default_wallpaper.png`, la fuente
  que usan el inicio y la cortina al bajar del todo. Original
  944×2048 JPEG (351.431 bytes, sha256 `6d4958e9…`) adaptado sin
  deformar: recorte central a proporción 720×1560 y escala a
  720×1560 PNG (1.331.659 bytes, sha256 `732e4753…`); el sistema
  lo recorta tipo cover a cada pantalla, 480×800 del S3 mini
  incluido, sin estirarlo. Dock, cortina, bloqueo y dígitos sin
  tocar; su cristal sigue sobre el nuevo fondo. La imagen es
  binario local y no viaja en pushes de texto; detalle en
  `crates/vm/assets/wallpaper/NOTICE`.

- Dock sin cerco alrededor del icono (corrección de Raúl
  2026-12-28: «En el doc el efecto rodea al icono haz que no haga
  eso», sobre el fondo nuevo con detalle). Causa: la lente se
  apagaba y se recortaba junto al hueco del icono
  (`hole_lens_fade`/`clamp_lens_outside_holes`), y ese cambio de
  mapeo dibujaba arcos concéntricos rodeando la placa blanca.
  Arreglo en `crates/liquid-glass`: el fondo muestreado se rellena
  bajo cada hueco por difusión suave desde el borde del disco
  (`clean_hole_backdrop`, rejilla gruesa Laplace) y la lente va
  continua también junto al icono; `hole_factor` solo conserva el
  icono nítido encima del cristal uniforme. Reflejar el fondo no
  valió: junto al borde del dock salían remolinos. Resultado en
  captura 720×1560 con el fondo nuevo: icono sin anillo ni halo,
  cristal continuo, toque reverificado (Teléfono abre). Tests
  crate 22/22 (nuevo `dock_icon_has_no_glass_ring_around_it`;
  identidad demo/cortina/bloqueo intacta). Sin verificar en
  hardware M11/S3 mini.

- Pantalla de llamada (orden de Raúl 2026-12-28: «Ahora en la
  pantalla de la llamada tanto en los tiradores como en en la
  forma que cambia de animación»). Tiradores de contestar/rechazar
  (`SlidingTab` en `CallActivity`) con el mismo estilo que el dock
  y bloqueo (`setLiquidGlass(true)`, clean, centro uniforme, sin
  cerco ni blanco fuera). La forma que morfea es `MorphView` (las
  figuras Material 3 Expressive, 650 ms por paso, color cambiante
  e icono dentro): de cristal con máscara desde el alfa de su
  lienzo propio (`canvas=24`, tinte = color de la figura en cada
  frame), así el cristal sigue el cambio de forma continuo. La
  purificación RGB de la máscara quedó limitada a la banda del
  filo (9 px): en el interior posterizaba el tinte saturado
  (verde -> negro, rosa -> rojo puro). Verificado en escritorio
  con llamada entrante simulada (`phone::set_call` Ringing en el
  test `lock_screen.rs`, sin llamada real): log «2 elemento(s) y
  1 máscara(s)», gesto de contestar y rechazar reverificado
  (órdenes Answer/HangUp), capturas `liquid-glass-llamada.png` y
  `liquid-glass-llamada-morph.png` (otro paso de la animación).
  El icono dentro de la figura queda bajo el cristal tintado, algo
  suave. Tests crate 23/23 (nuevo
  `glass_mask_saturated_tint_is_not_posterized`), VM liquid 5/5,
  `lock_screen` 2/2 (su aserción de píxel sólido de la pestaña de
  bloqueo estaba obsoleta desde el cristal de bloqueo). Sin
  verificar en hardware M11/S3 mini ni llamada real.

- Bordes suaves en todo el cristal (orden de Raúl 2026-12-28: «Los
  bordes son demasiado exagerados no debe aumentar el color tanto
  intenta arreglarlo para todo»). Primera corrección global del
  material, sin cambiar geometría, lupa ni desenfoque: filo de
  9 -> 6 px, especular superior 0,38 -> 0,20 (interactivo
  1,25 -> 1,10), sombra interior inferior 0,36 -> 0,18,
  definición del filo 0,10 -> 0,05, grosor sobre fondo claro
  0,14 -> 0,07, techo de sombra 0,50 -> 0,30, sombra exterior
  0,11 -> 0,07, dispersión RGB 1,8 -> 1,6 px (máscara de
  dígitos/morph 3,6 -> 2,0 px) y purificación RGB 20 -> 14
  (con tinte saturado en máscara casi apagada, x0,10: dibujaba
  un contorno negro grueso en la figura de llamada; tinte de
  máscara 0,34/0,16 -> 0,20/0,08). Cortina: especular inferior
  0,10 -> 0,05 y sombra 0,18 -> 0,09. El RGB sigue puro sin
  marrones y presente pero ligero; bajar la purificación a 6
  rompía la pureza medida (219/341) y el RGB con blur, por eso
  14. La identidad píxel a píxel anterior dejó de valer por
  este cambio pedido: hashes de referencia regenerados en
  `optimized_output_is_pixel_identical`. Capturas de control
  regeneradas: `liquid-glass-botones.png`,
  `asteroid-fondo-nuevo.png`/`liquid-glass-dock.png`,
  `liquid-glass-cortina.png`, `liquid-glass-bloqueo.png` y
  `liquid-glass-llamada.png` (llamada simulada, sin llamada
  real), bordes revisados ampliados en demo, dígitos y llamada.
  Tests crate 23/23. Sin verificar en hardware M11/S3 mini.

- Fuera el borde gris en todo el cristal (orden de Raúl
  2026-12-28 sobre la captura de llamada: «Pero y el borde gris
  en todo lo demás porque»). Causas medidas en el material, no
  un borde dibujado: (1) la sombra exterior desplazada pintaba
  un halo oscuro/grisáceo de 26 px alrededor de cada elemento;
  (2) el tinte adaptativo se apagaba en la banda del filo, así
  que el contorno quedaba ~22 más oscuro que el interior en
  elemento y máscara; (3) el apagado de color junto al contorno
  desaturaba 6,5 px de banda a gris; (4) la sombra interior del
  rim (0,18), la definición oscura del filo (0,05) y el grosor
  sobre fondo claro (0,07) oscurecían el borde; (5) en la
  máscara con tinte, la purificación RGB y la dispersión ancha
  sobre fondo de color dibujaban el contorno oscuro de la
  figura que morfea. Arreglo solo en `crates/liquid-glass`:
  sin sombra exterior, adaptativo uniforme interior/rim,
  apagado de color solo en el último ~1,5 px, sombra interior
  0,18 -> 0,04 y definición/grosor a cero (cortina 0,09 ->
  0,02), purificación apagada con tinte en máscara y dispersión
  de máscara mínima (0,7 px) sobre fondo de color, completa
  sobre fondo neutro (dígitos). Queda el filo luminoso fino
  tipo Apple, sin línea gris. Refracción, lupa, RGB ligero,
  desenfoque y contención intactos. Hashes de identidad
  regenerados por el cambio pedido. Capturas de control
  regeneradas y revisadas ampliadas: demo, dock con fondo
  nuevo, cortina, bloqueo y llamada (simulada, sin llamada
  real). Tests crate 24/24 (nuevo
  `no_grey_border_around_glass`: fuera de la forma intacto y
  filo con el croma del fondo). Sin verificar en hardware
  M11/S3 mini ni llamada real.


- OTA v98 M11, cristal en ruta GPU (orden de Raúl 2026-12-28 tras
  probar la v97 en su M11: dock desaparecía, bloqueo blanquecino,
  cortina igual). Causa: con el motor GPU el init grababa órdenes
  sin píxeles y todo el cristal se saltaba; las capturas eran de
  escritorio CPU. Arreglo: la VM decide por fotograma; con cristal
  visible (dock, cortina bajando, bloqueo, llamada, cualquier
  marca en el árbol) pinta en CPU con píxeles y el presentador lo
  sube como imagen (`Scene::of`); sin cristal, ruta GPU de
  siempre. Inicio recompilado con `clean=1` en el dex (la v97
  llevaba el launcher atrasado sin él). Verificación en modo
  grabación (`apk-run --record`, parámetros M11 720x1560): inicio,
  cortina y bloqueo con cristal visible; tests de regresión
  `dock_glass_survives_gpu_recording_mode` y
  `glass_survives_gpu_recording_mode`. Coste host dev, frame
  completo 720x1560: inicio ~74 ms, cortina ~163 ms, bloqueo
  ~83 ms (solo en frames dibujados; quieto no se redibuja). Sin
  verificar en hardware M11 real hasta que Raúl pruebe la v98.

- Slider de bloqueo con forma completa de lente grande (orden de
  Raúl 2026-12-28: «No, la forma del slider debe ser completa
  como lentísima no una píldora pequeña», sobre la captura
  deslizando tras el arreglo de bugs v98; no se prepara OTA v99
  todavía). Solo forma del slider de bloqueo y su gemelo de
  sonido; dock, cortina, llamada, dígitos y fondo intactos, sin
  velo blanquecino. El tirador de 104x80 dp marcaba cristal de su
  mismo tamaño con radio 40: píldora pequeña. Ahora
  `LockScreen` pide `setLiquidGlass(true, true)` y la geometría
  del cristal es una lente completa de 168x120 dp (336x240 px a
  densidad 2) con radio 60, centrada en el tirador con los
  parámetros nuevos `oy`/`oh` de la API
  (`ox=-32;ow=64;oy=-20;oh=40`), en reposo pegada al borde
  (la lente sale de pantalla como una lente de verdad) y
  deslizando, sin encogerse ni perder la forma; icono nítido
  encima y cristal uniforme. La llamada sigue con la forma de
  siempre. Verificado en modo grabación simulado M11 720x1560:
  bloqueo en reposo y deslizando (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), fondo
  perfectísimo y gesto de desbloqueo reverificado. Tests crate
  25/25 y parseo VM con la lente 168x120. Sin verificar en
  hardware M11/S3 mini; no se firma OTA sin orden de Raúl.

- Slider de bloqueo entero de cristal, forma completa sin pildora
  (correccion de Raul 2026-12-28: «Fatal el slider completo con
  forma completa sin pildora»; la lente grande 168x120 de la
  entrada anterior tambien quedo rechazada). Solo slider de
  bloqueo y su gemelo de sonido; dock, cortina, llamada, digitos
  y fondo intactos, sin velo blanquecino. La zona completa del
  slider es la franja inferior de lado a lado del `SlidingTab`
  (`match_parent` x 80 dp; en el M11 720x1560 a densidad 2, la
  vista mide 688x160 px con insets y el cristal se extiende
  `ox=-40;ow=80` fuera de pantalla por ambos lados: 848x160 px de
  geometria, visible de borde a borde, radio 1 dp). La marca va
  en el `SlidingTab` entero, no en cada pestana, con el parametro
  nuevo `strip=1`: lente cilindrica, lupa solo en vertical, sin
  desplazar el fondo ni el icono en horizontal y sin huecos que
  dejaban discos visibles sobre el fondo. En reposo y deslizando
  la franja entera es cristal, icono nitido encima, sin picos
  oscuros ni pliegues. Verificado en escritorio con parametros
  M11 720x1560: bloqueo en reposo y deslizando
  (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), fondo perfectisimo
  fuera de la franja y gesto de desbloqueo reverificado
  (`--swipe 104,1320,620,1320`: desbloqueado). Test nuevo
  `full_strip_is_cylindrical_no_horizontal_shift` en el crate y
  parseo VM con la franja completa. Sin verificar en hardware
  M11/S3 mini; no se firma OTA sin orden de Raul.

- Sin la punta en el slider de bloqueo (correccion de Raul
  2026-12-28: «Y la punta»). La punta era el target clasico del
  `SlidingTab` (`jog_tab_target_*`): el ovalo blanco con la
  flecha que aparece al agarrar el tirador, dentro de la franja
  de cristal. Con la franja completa (`strip=1`) ya no se
  muestra (`Slider.showTarget` lo oculta solo en ese modo, para
  bloqueo y su gemelo de sonido): queda la franja uniforme de
  lado a lado, icono de candado nitido y texto como estaban, y
  el gesto y el umbral no cambian. La llamada, sin franja
  completa, conserva su target. Verificado en escritorio con
  parametros M11 720x1560: bloqueo en reposo y deslizando sin
  punta (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`) y gesto de
  desbloqueo reverificado. Sin verificar en hardware M11/S3
  mini; no se firma OTA sin orden de Raul.

- Reversion a la pildora de antes, solo alargada (correccion de
  Raul 2026-12-28: «No se que has hecho lo has roto es una
  pildora alargada arraglelo dejalo como antes solo alargando la
  pildora»). La franja completa de lado a lado y la lente grande
  quedan rechazadas y revertidas en el slider de bloqueo: vuelve
  la pildora anterior (104x80 dp, `clean=1` estilo dock, centro
  uniforme, sin cerco ni picos, sin velo, fondo perfectisimo),
  alargada a 160x80 dp (misma altura, icono centrado porque la
  pestana misma es la pildora), en reposo pegada al borde y
  deslizando sin encogerse. Sin la punta ovalo blanco con flecha.
  Solo slider de bloqueo y su gemelo de sonido; dock, cortina,
  llamada (pildora 104x80 de siempre), digitos y fondo intactos.
  Verificado en modo grabacion simulado M11 720x1560: bloqueo en
  reposo y deslizando (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), gesto de desbloqueo
  reverificado. Tests crate 25/25 en la base M11 y parseo VM 1/1.
  Sin verificar en hardware M11/S3 mini; no se firma OTA sin
  orden de Raul.

- Pildoras de bloqueo sin solaparse (correccion de Raul
  2026-12-28: «Sin solaparse»). Al deslizar, las dos pildoras
  alargadas 160x80 se solapaban con doble borde: `hide()` del
  otro slider solo lo anima con `TranslateAnimation` y el
  compositor de cristal marca por bounds/tag, ignorando la
  animacion, asi que la otra pildora de cristal se quedaba en
  su sitio. Arreglo solo en la pildora alargada de bloqueo:
  la otra pildora se funde segun la distancia entre ambas
  (`alpha` en la marca de cristal y en la vista, zona de
  fundido de 56 dp) y llega a alpha 0 antes de tocarse; nunca
  hay cristal sobre cristal ni doble borde, en ninguno de los
  dos sentidos. La llamada conserva su comportamiento.
  Verificado en escritorio parametros M11 720x1560: reposo y
  deslizando hasta el punto donde antes se solapaban, en ambos
  sentidos, sin solape (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), gesto de
  desbloqueo reverificado. Tests crate 26/26. Sin verificar en
  hardware M11/S3 mini; no se firma OTA sin orden de Raul.

- Pildoras de bloqueo sin skins grises y mas separadas en
  reposo (correccion de Raul 2026-12-28: «Al deslizar le salen
  skinss grises y estan demasiado cerca en modo estaticos
  alejalos mas»). Las skins eran el velo de pulsado: al agarrar,
  `setState(STATE_PRESSED)` marcaba pressed la pestana y el
  texto, y el dibujo moderno pinta un velo oscuro sobre los
  bounds sin fondo; la barra de texto (ancha como la pantalla)
  entraba en pantalla como un rectangulo gris tras el texto y
  la pildora se veia grisacea bajo el cristal. Arreglo solo en
  la pildora alargada de bloqueo: no se marca pressed en tab ni
  texto (el cristal ya muestra el agarre; la llamada conserva
  su pressed). En reposo cada pildora sale 24 dp por su borde:
  el hueco central pasa de 40 dp a 88 dp en pantalla de 360 dp,
  con mas aire en el centro. Sin solaparse al deslizar, como
  quedo: la otra se funde y desaparece antes de tocarse.
  Verificado en escritorio parametros M11 720x1560: reposo y
  deslizando en pasos en ambos sentidos, sin skins grises
  (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), gesto de
  desbloqueo reverificado. Tests crate 26/26. Sin verificar en
  hardware M11/S3 mini; no se firma OTA sin orden de Raul.

- Pildoras de bloqueo aun mas separadas en reposo (correccion
  de Raul 2026-12-28: «Mas separados»). Cada pildora sale
  56 dp por su borde (antes 24 dp): quedan 104 dp visibles
  por lado con el icono dentro y agarrrable, y el hueco
  central pasa de 88 dp a 152 dp en pantalla de 360 dp. Sin
  skins grises y sin solaparse al deslizar, como quedo.
  Verificado en escritorio parametros M11 720x1560: reposo
  y deslizando, gesto de desbloqueo reverificado
  (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`). Tests crate
  26/26. Sin verificar en hardware M11/S3 mini; no se firma
  OTA sin orden de Raul.

- Iconos de bloqueo justo en la punta (correccion de Raul
  2026-12-28: «ajusta los iconos justo en la punta ni muy
  cerca ni muy lejos»). Centrados en la pestana completa
  quedaban a 24 dp del borde exterior, con la punta interior
  vacia. Con 80 dp de padding hacia la punta (izquierda
  `paddingLeft`, derecha `paddingRight`), el centro de cada
  icono queda a 40 dp del extremo interior: el centro de la
  semicircunferencia de la punta (radio 40 dp), aire
  equilibrado a ambos lados, simetrico y moviendose con la
  pildora al deslizar. Separacion, forma, sin skins y sin
  solape intactos. Verificado en escritorio parametros M11
  720x1560: reposo y deslizando revisados ampliados
  (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), gesto de
  desbloqueo reverificado. Tests crate 26/26. Sin verificar
  en hardware M11/S3 mini; no se firma OTA sin orden de Raul.

- Iconos de bloqueo un poco mas atras y por encima del cristal
  (correccion de Raul 2026-12-28: «Los iconos un poco mas atras
  y deben de estar por encima de liquid glass para que no les
  afecte»). Centro de cada icono a 46 dp del extremo interior
  (antes 40 dp; padding hacia la punta 80 -> 68 dp), simetrico.
  Parametro nuevo `fg=<cx>,<cy>,<r>` en la marca: el disco del
  icono se limpia del fondo muestreado para que el icono
  original no salga refractado bajo el cristal, el cristal lo
  cubre sin dejar el circulo sin material de un `hole`, y el
  sistema redibuja el src de la vista despues de componer,
  nitido, sin refraccion, lupa, RGB ni tinte, fundido con el
  alpha de la pildora. Solo pildoras de bloqueo; la llamada no
  lo lleva. Verificado en escritorio parametros M11 720x1560:
  reposo y deslizando revisados ampliados, icono unico y
  nitido sin disco (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), gesto de
  desbloqueo reverificado. Tests crate 26/26 y parseo VM 1/1.
  Sin verificar en hardware M11/S3 mini; no se firma OTA sin
  orden de Raul.


- Pildoras de bloqueo sin sombra ni gaussiano (correccion de
  Raul 2026-12-28: «que no tenga sombra con gusiano nada»).
  Habia dos sombras: la del texto (`setShadowLayer` en
  `setLiquidGlass`, compartida con la llamada) y la sombra
  interior inferior del rim en el material `clean`
  (compartida con el dock). Gaussiano no habia: la marca ya
  iba sin `blur`. Parametro nuevo `noshade=1` solo en las
  pildoras de bloqueo (crate `no_shade`, parseo en la VM) y
  texto sin sombra solo en la pildora alargada; la llamada
  conserva su sombra de texto y el dock su sombra interior.
  Verificado en escritorio parametros M11 720x1560: reposo
  y deslizando revisados ampliados, bordes sin halo oscuro
  (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), gesto de
  desbloqueo reverificado. Tests crate 27/27 (nuevo
  `no_shade_pill_has_no_inner_shadow`) y parseo VM 1/1.
  Sin verificar en hardware M11/S3 mini; no se firma OTA sin
  orden de Raul.

- Sombra difuminada bajo los iconos de bloqueo (correccion de
  Raul 2026-12-28: «debajo de los iconos hay una sombra con
  desenfoque quitala»). Causa: el disco `fg` se limpiaba del
  fondo muestreado por difusion suave (Laplace), y ese disco
  liso se veia como sombra difuminada bajo el icono. Arreglo
  de raiz: el icono `fg` ya no se dibuja en la primera pasada
  (`take_fg_src`/`restore_fg_src` en la VM), el cristal
  muestrea el fondo real puro y el crate ya no limpia los
  discos `fg` (solo los huecos del dock). El icono se sigue
  redibujando por encima, nitido; con el cristal apagado
  tambien se dibuja. Verificado en escritorio parametros M11
  720x1560: reposo y deslizando revisados ampliados x4, cero
  sombra, textura real bajo el icono, gesto de desbloqueo
  reverificado. Tests crate 28/28 (nuevo
  `fg_disc_is_not_cleaned_into_a_blurred_shadow`) y parseo VM
  1/1. Sin verificar en hardware M11/S3 mini; no se firma OTA
  sin orden de Raul.

- Pildoras de bloqueo alargadas hasta el texto (orden de Raul
  2026-12-29: «la pildora es muy corta por detras hay un texto
  que pone desbloquear alargarlo los dos hasta el texto»). Las
  dos pildoras pasan de 160x80 dp a 350x80 dp creciendo hacia
  atras (190 dp mas, fuera de pantalla en reposo: sale 246 dp
  por su borde), para cubrir el texto mas largo («Desactivar
  sonido» 176 dp medidos en Roboto Medium 22sp;
  «Desbloquear» 124 dp). La punta visible en reposo no cambia
  (104 dp por lado, hueco central 152 dp, iconos a 46 dp de la
  punta por encima del cristal sin sombra), y el texto se
  ancla a 16 dp fuera: oculto en reposo y dentro del cristal
  al deslizar, no detras fuera de la pildora. La geometria del
  cristal no sale mas de 96 dp por el borde (la de reposo
  aprobada) y crece con la pildora al deslizar; con los 350 dp
  enteros fuera, el centro de la lente quedaba fuera de
  pantalla y el muestreo se pegaba a la columna del borde
  (franjas oscuras en reposo). El ancla del arrastre es el
  icono, no el centro de la pildora, y la vista no mide mas
  que su padre. Sin solaparse, como quedo. Verificado en modo
  grabacion simulado M11 720x1560: reposo identico al aprobado
  y deslizando en ambos sentidos con el texto dentro del
  cristal (`liquid-glass-m11-bloqueo.png`,
  `liquid-glass-m11-bloqueo-deslizando.png`), gesto de
  desbloqueo reverificado. Tests crate 28/28 y parseo VM 1/1.
  Sin verificar en hardware M11/S3 mini; no se firma OTA sin
  orden de Raul (la v99 sigue sin probar en el M11).

- Sombra difuminada bajo cada app del dock (correccion de Raul
  2026-12-29: «en el dock debajo de cada app hay una sombra con
  desenfoque quitala»). Misma causa que en bloqueo: el dock
  declaraba `hole` por icono y `clean_hole_backdrop` limpiaba el
  disco bajo cada icono por difusion Laplace en el fondo
  muestreado; la lente muestreaba ese disco liso alrededor del
  icono y se veia una sombra difuminada debajo de cada app.
  Arreglo: el dock declara `fg` por icono (como las pildoras de
  bloqueo); como sus iconos van pintados en el lienzo y no son el
  src de una vista, el compositor guarda el disco de cada icono
  del frame, rellena su zona con el fondo de pantalla real antes
  de componer y restaura el icono nitido por encima del cristal
  tras componer (`take_fg_discs`/`restore_fg_discs` en la VM).
  Forma, lupa, posicion de iconos y sin cerco intactos.
  Verificado en modo grabacion simulado M11 720x1560 con apps en
  el dock, recorte ampliado x4 sin sombra y textura real bajo los
  iconos (`liquid-glass-m11-inicio.png`), toque de icono del dock
  reverificado. Tests crate 28/28 y VM liquid 6/6 (nuevo
  `fg_disc_restore_puts_icon_over_glass_without_touching_outside`).
  Sin verificar en hardware M11/S3 mini; no se firma OTA sin
  orden de Raul.

- Dock y tiradores de bloqueo con gaussiano (orden de Raúl
  2026-12-29: «Ahora el glass del dock va a ser la variante con
  desenfoque gusiano y al de la pantalla de bloqueo también los
  tiradores»). Solo dock y píldoras de bloqueo: `blur=3` en sus
  marcas `clean`, la variante del botón con blur aprobado;
  cortina, llamada, dígitos y demo intactos. Iconos `fg` por
  encima nítidos sin sombra difuminada debajo (no regresa el
  disco limpiado) y texto de la píldora por encima con la marca
  nueva `asteroid:liquid-glass-fg` (fuera de la primera pasada,
  redibujado tras componer, sin que el gaussiano le afecte).
  La purificación RGB del pase de blur se salta en `clean`:
  posterizaba el filo sobre el fondo azul a azul eléctrico con
  motas de verde puro (test nuevo
  `clean_blur_rim_is_not_posterized`). Verificado en modo
  grabación simulado M11 720x1560: inicio, bloqueo en reposo y
  deslizando con desenfoque visible y cristal presente, toque
  del dock abre Teléfono y gesto de desbloqueo reverificado.
  Tests crate 29/29 y VM liquid 6/6. Sin verificar en hardware
  M11/S3 mini; no se firma OTA sin orden de Raúl.

- Tiradores de llamada con el estilo de bloqueo (orden de Raúl
  2026-12-29: «En los tiradores de la pantalla de bloqueo vas a
  poner el mismo estilo de tiradores a la pantalla de llamada»).
  Solo contestar/rechazar: `CallActivity` pide
  `setLiquidGlass(true, true)`, la misma píldora alargada
  350x80 dp hasta el texto («Coger» / «Colgar» dentro del
  cristal al deslizar), gaussiano ligero `blur=3`, iconos a
  46 dp de la punta y texto por encima nítidos sin sombra, sin
  punta óvalo, sin skins grises y sin solaparse (la otra se
  funde antes de tocarse). Morph, dock, cortina, bloqueo y
  dígitos intactos. Verificado con llamada entrante simulada
  (`phone::set_call` Ringing en el test `lock_screen.rs`, sin
  llamada real), capturas reposo y deslizando
  (`liquid-glass-llamada.png`,
  `liquid-glass-llamada-deslizando.png`, con `CALL_PNG`),
  gesto contestar/rechazar reverificado (órdenes
  Answer/HangUp). Sin verificar llamada real ni hardware
  M11/S3 mini; no se firma OTA sin orden de Raúl.

## Compilar, ejecutar y reproducir

Material y demo de escritorio (captura + mediciones):

```bash
cargo test --release -p asteroid-liquid-glass
cargo run --release -p asteroid-liquid-glass --example demo -- salida.png
```

APK demo (aapt2 + javac + d8 + zipalign + apksigner, firma debug):

```bash
asteroid-apps/liquid-glass-demo/build.sh liquid-glass-demo.apk
```

Demo dentro de Asteroid en escritorio (captura de los dos botones):

```bash
cargo build -p asteroid-apk --bin apk-run
./target/debug/apk-run liquid-glass-demo.apk \
  --size 720x1280 --density 2 --screenshot liquid-glass-botones.png
```

(Perfil dev en esta máquina: el release con LTO de la VM completa
murió por memoria en el host compartido; el cristal medido arriba sí
es release. El log debe decir «Liquid Glass: 2 elemento(s) de la app
compuestos por el sistema».)

Dock de inicio en escritorio:

```bash
asteroid-apps/inicio/build.sh /tmp/inicio-glass.apk
./target/debug/apk-run /tmp/inicio-glass.apk \
  --data-dir /tmp/asteroid-dock-data \
  --install crates/apk/assets/telefono.apk \
  --size 720x1560 --density 2 --screenshot liquid-glass-dock.png
# toque del dock: --click 108,1450 abre Teléfono
```

Cortina de notificaciones en escritorio:

```bash
./target/debug/apk-run /tmp/inicio-glass.apk \
  --data-dir /tmp/asteroid-cortina-data \
  --install crates/apk/assets/telefono.apk \
  --size 720x1560 --density 2 --nav --shade \
  --screenshot liquid-glass-cortina.png
# gesto + toque: --swipe 360,20,360,900 --click 528,396 (Bluetooth)
# parcial siguiendo al dedo: --drag-hold 360,20,360,760
```

Con `ASTEROID_LIQUID_GLASS=fake|reduced|full|off` se fuerza el nivel
para comparar o medir el coste en hardware débil simulado.

Pantalla de bloqueo en escritorio (tiradores + reloj de cristal):

```bash
asteroid-apps/bloqueo/build.sh   # deja el APK incrustado del sistema
cargo build -p asteroid-apk --bin apk-run
./target/debug/apk-run crates/apk/assets/inicio.apk \
  --data-dir /tmp/asteroid-bloqueo-data \
  --install crates/apk/assets/telefono.apk \
  --size 720x1560 --density 2 --nav --lock \
  --screenshot liquid-glass-bloqueo.png
# gesto: --swipe 100,1330,620,1330 desbloquea con el tirador izquierdo
```

Pantalla de llamada en escritorio (sin llamada real: el test simula
la entrante con `phone::set_call` Ringing y verifica gesto de
contestar/rechazar y el log de cristal):

```bash
asteroid-apps/bloqueo/build.sh   # deja el APK incrustado del sistema
RUST_MIN_STACK=67108864 cargo test -p asteroid-apk --test lock_screen
# log esperado: «Liquid Glass: 2 elemento(s) y 1 máscara(s)»
```
