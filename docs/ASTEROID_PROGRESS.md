# ASTEROID · Fase 1

**En curso.** La referencia es Android 2.3.3, API 10. Esta iteración cubre la auditoría inicial y correcciones de Dalvik y del runtime. Consulta la [matriz](ANDROID2_COMPATIBILITY.md) para el alcance de cada prueba.

## Iteración 1 · Ubuntu x86_64

- El host muestra ASTEROID en la ventana, el arranque, la ayuda y la documentación principal. Se conservan apk-run, los nombres de crates, los paquetes Android y las rutas de datos. No se alteró el arranque del teléfono.
- Dalvik admite prefijos en fill-array-data y conserva el resto del array. Si el destino es pequeño lanza ArrayIndexOutOfBoundsException capturable. Valida el ancho respecto al descriptor y la longitud antes de copiar. Lee las palabras DEX sin construir el vector temporal de bytes.
- System.loadLibrary registra la falta de JNI y entrega UnsatisfiedLinkError a Java. No se cargan bibliotecas de APK.
- Debug.threadCpuTimeNanos usa tiempo de ejecución del hilo en Linux. Camera supera onResume. Persisten errores en el constructor de IconIndicator, measureChild y Camera$Parameters.get(String).
- Thread.start usa la identidad del trabajador mientras ejecuta run y recupera la del padre al volver. Se mantienen los padres como raíces de GC. Sigue siendo ejecución cooperativa.

## Resultados

| Batería | Aprobadas | Fallidas | Omitidas |
|---|---:|---:|---:|
| VM y APK | 186 | 0 | 144 |
| DEX y Binder | 45 | 0 | 0 |
| Selección opcional de exceptions, streams y thread_start | 13 | 0 | 0 |

La última fila ejecuta por separado 13 casos omitidos en la primera. No se ejecutó el resto de los omitidos. Son pruebas del proyecto, algunas con datos del CTS, sin certificación CTS.

## Fallos reproducidos

- En la base, la primera suite vm+apk se detuvo en `render_if_needed_skips_idle_and_redraws_on_change` con `quieto: sin render`. Repetición completa con 182 aprobadas, 0 fallos, 144 omitidas. La huella visual incluye el minuto del reloj. Falta aislar la causa del fallo intermitente.
- Las cuatro pruebas nuevas de exceptions.rs fallaban antes de los cambios. Cubren prefijo y exceso, datos de 64 bits y ancho incorrecto, carga JNI y contador de CPU.
- La prueba opcional thread_start_and_join asumía que un hilo vacío seguía vivo tras volver start. En este modelo ya había terminado. Ahora una clase DEX de prueba propia comprueba isAlive dentro de run, además de antes del arranque y después de join. Descubrió que currentThread devolvía el padre, con identificador 3156 frente al 3157 esperado. El caso pasa tras corregirlo. El DEX de AOSP en disco se conserva intacto.
- Market 2 llegó a recargar el catálogo por TLS en una prueba anterior. Otra ejecución terminó con `StepLimitExceeded { limit: 1000000 }` en AsyncTask. Falta localizar el método y medir la latencia. Se mantiene el límite.

## Aplicaciones reales de la primera iteración

Prueba de apertura directa con APK locales del SDK Android 2.0 y datos nuevos. Se conservan fuera de Git. Los códigos de salida se refieren al proceso en el host. Terminar apk-run no demuestra onDestroy, liberación de recursos o persistencia.

| APK | Instalación persistente | Arranque y pantalla | Eventos | Datos | Audio | Cierre Android |
|---|---|---|---|---|---|---|
| Calculator | Sin probar | Ciclo inicial completado y teclado visible | Cuatro clics en 2 + 3 =. El campo visible del árbol sigue en 2+3 y el visor queda blanco | Sin probar | Sin probar | Sin probar |
| AlarmClock | Sin probar | Ciclo inicial completado, pero solo se ven el título y las barras. Área de contenido negra, adaptador con cero filas | Sin probar | Sin probar | Sin probar | Sin probar |
| Camera | Sin probar | Antes fallaba en onResume. Ahora dibuja controles con visor negro y cámara declarada sin hardware | Sin validar captura | Sin probar | Sin probar | Sin probar |
| Browser | Sin probar | Falla en onCreate por UnknownClass de com.<fabricante>.android.collect.Maps. Un PNG de error no acredita la app | Bloqueado | Sin probar | Sin probar | Sin probar |

Ninguna aplicación nueva certificada de extremo a extremo. La prueba de Calculator de Éclair no reproduce el éxito histórico de otro corpus. Sin comparación en un dispositivo API 10, sin flasheo y sin pruebas físicas en el Galaxy M11.

## Reproducción

```sh
cargo test -p asteroid-dex -p asteroid-binder
cargo test -p asteroid-vm -p asteroid-apk
cargo test -p asteroid-vm --test exceptions --test streams --test thread_start -- --ignored
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
CARGO_PROFILE_RELEASE_PANIC=unwind cargo build --release -p asteroid-apk --bin apk-run
./scripts/asteroid-check.sh ../android-2.0-local/apps
```

La tercera orden requiere el DEX local en `../android-2.0-aosp/cts/tools/dex-tools/dex/classes.dex`. El script registra revisión, hashes, salida, logs, PNG y 100 vueltas de reposo a 720×1560 con densidad 2. Un APK bloqueado o ausente produce salida 1 al terminar la tanda. Los directorios separados de la prueba no proporcionan un sandbox.

## Mediciones y comprobaciones manuales

En la compilación optimizada de `bcf892e`, 100 vueltas de reposo de Calculator tardaron 28,8 ms, AlarmClock 1,0 ms y Camera 9,2 ms. Las tres devolvieron 100 veces sin cambios. No se comparan como mejoras entre apps. La ejecución inicial de Calculator registró 25,2 ms. Es una muestra por versión en el host, sin controlar la carga del equipo. El script salió con 1 por Browser.

La ventana X11 del Launcher de Éclair se identificó como ASTEROID y salió con Esc. Se inspeccionaron capturas a 720×1560. Para repetir la comprobación de Calculator se añadieron `--click 267,1090 --click 630,1308 --click 452,1090 --click 448,1300 --wait 1200 --dump-tree` a su invocación. El EditText visible conserva la expresión en blanco sobre fondo blanco.

## Iteración 2 · Visor de Calculator

En el host Ubuntu, los APK originales de Éclair y Froyo dejaron el visor blanco al pulsar `2 + 3 =`. El código de AOSP 2.0 en `CalculatorDisplay.java` usa dos EditText y retira sus fondos. En Éclair, getCurrentView devolvía el campo oculto con ancho cero y el formateador recibía longitud cero. En Froyo el 5 quedaba en el campo oculto.

El framework ahora consulta el hijo que muestra el contenedor. Al recibir setBackgroundDrawable(null) retira la imagen y los estados de fondo y deja ver el color del padre. En Éclair se midieron 720 píxeles de ancho y ocho dígitos disponibles tras el cambio. Las capturas de ambos APK muestran 5 blanco sobre negro a 720×1560 y densidad 2. En Éclair se encadenó `× 4 =` y el visor mostró 20.

Las dos pruebas de regresión fallaron en la base y pasan ahora. La suite vm+apk completa registró 188 aprobadas, 0 fallidas y 144 omitidas. Se compilaron las versiones de desarrollo y optimizada. El script `scripts/asteroid-check.sh` ahora pulsa los botones y exige 5 en el EditText visible. La tanda del SDK 2.0 sigue devolviendo 1 por Browser. El tiempo de reposo de Calculator se mide tras el cálculo y no es comparable con el arranque en vacío de la primera iteración. Sin prueba en M11.

## Iteración 3 · Pantalla inicial de AlarmClock

En Ubuntu con datos nuevos, el APK de Éclair leía false para show_clock aunque pedía true por defecto. Se reprodujo el fallo en la prueba de SharedPreferences. Ahora se comprueban ambos valores por defecto y ambos valores guardados. AnalogClock carga hand_hour y hand_minute y gira los mapas de bits con la escala de la esfera y la hora UTC del host.

En las capturas a 720×1560 el reloj pasó de tamaño cero a 720×384 en (0, 120). El script comprueba la visibilidad y las dimensiones en el árbol. La revisión de la esfera y las agujas fue visual. Al pulsar (360, 310), ClockPicker.onCreate lanza NoSuchMethodException en Gallery.setSelection(IZ)V. ContentResolver.query devuelve un cursor vacío por falta de proveedor para content://com.android.alarmclock/alarm. Quedan sin verificar la programación y el disparo de alarmas, así como el M11.

La suite vm+apk registró 188 aprobadas, 0 fallidas y 144 omitidas. Compilación optimizada verificada. El script salió con 1 por Browser (falta com.<fabricante>.android.collect.Maps).

## Iteración 4 · Selector de AlarmClock

En Ubuntu a 720×1560, el toque (360,310) pasó de NoSuchMethodException a abrir ClockPicker con vista previa y cinco vistas del adaptador. El toque (536,1350) seleccionó la segunda esfera. Otro proceso con el mismo directorio de datos mostró el diseño elegido. Gallery centra la selección sin animación y aún no admite arrastre. No se verificaron las demás esferas ni el M11.

Se aisló la prueba de preferencias que fallaba al repetir la suite. Compilación optimizada y 189 pruebas aprobadas, 0 fallidas, 144 omitidas. El script comprueba el toque y la preferencia guardada. Sigue fallando Browser por la ausencia de com.<fabricante>.android.collect.Maps.

## Iteración 5 · Arrastre horizontal de Gallery

Antes, la ventana descartaba el toque al arrastrar, pero solo desplazaba en vertical. En Ubuntu, apk-run ahora selecciona al soltar sobre el eje horizontal. La prueba con AlarmClock de Éclair usa `--click 360,310 --swipe 536,1350,184,1350`. La tercera esfera queda centrada y aparece en la vista previa sin escribir preferencias. Tras `--swipe 184,1350,360,1350 --click 360,1350`, el APK recibe onItemClick y guarda face=1.

La suite registró 190 aprobadas, 0 fallidas y 144 omitidas. Se usó entrada automatizada a 720×1560. No se probó el ratón físico ni el M11. No hay animación continua ni inercia. El proveedor de alarmas sigue pendiente.

La tanda optimizada pasó AlarmClock. Browser sigue sin Maps. Calculator restauró un 4 y mostró 45 para 42+3. openFileInput usa /tmp/asteroid-rust-data/calculator.data aunque se indique --data-dir. En una prueba adicional el botón de borrado falló con NoSuchMethodException en CalculatorDisplay.dispatchKeyEvent. Pendiente aislar los datos y corregir el borrado.

## Iteración 6 · Tirador del Launcher de Éclair

En Ubuntu con nueve aplicaciones a 720×1560, el gesto vertical antes dejaba el tirador cerrado en y=1328. Con `--drag-hold 360,1380,360,800` queda en y=748 y la cuadrícula empieza en y=860. Al añadir `--swipe 360,1380,360,310` abre hasta y=80. Al arrastrar hacia abajo y soltar en y=1150 vuelve a y=1328. A 720×1280 se comprobó la posición intermedia en y=528 con el cursor en y=580.

Se conserva el punto de agarre. Al soltar se elige el extremo más cercano sin inercia. Compilación optimizada y suite con 190 aprobadas, 0 fallidas, 144 omitidas. Entrada automatizada, sin prueba física del ratón ni del M11.

## Iteración 7 · Primer dibujo 3D de GL10 con EGL

En Ubuntu x86_64, la prueba propia `gl10_depth_and_transform` llama a GL10 desde la VM con un búfer de tres vértices. Antes se obtenía solo el fondo. Tras el cambio, Mesa Intel Iris Xe Graphics (TGL GT2) dibujó dos triángulos con proyección en perspectiva a 720×1560. Se comprobó el color del fondo, la parte visible del triángulo lejano y la oclusión por el cercano. Pedir cuatro vértices al mismo búfer devolvió GL_INVALID_OPERATION.

El controlador recibe únicamente datos validados para glDrawArrays. Se conservan hasta cuatro superficies por VM. La prueba necesita EGL y se ejecuta por separado. Sin APK 3D externo, pruebas en M11 ni comparación de FPS. El Launcher 2D conserva la composición por CPU.

Compilación optimizada completada. La suite vm+apk registró 190 aprobadas, 0 fallos y 145 omitidas. De las omitidas se ejecutó por separado la de GL10 con éxito. El Launcher de Éclair abrió el cajón por entrada automatizada sin cargar libGL.so.1 ni libEGL.so.1 según LD_DEBUG=libs.

## Iteración 8 · Memoria y fluidez del Launcher

En Ubuntu x86_64 con Core i5-1135G7, Launcher oficial de Éclair y nueve APK locales, cada dibujo personalizado retenía el mapa de bits asociado al Canvas. Ahora se liberan los píxeles y el estado incluso tras una excepción. Se limita la caché de imágenes, texto y sombras. El fondo del cajón se reutiliza durante el gesto y se descarta al soltar o invalidar. Se recorta el repintado de las vistas vecinas. En las capturas a 720×1560 las sombras se ven más ligeras al eliminar las pasadas repetidas.

Comparación sin ventana con dos recorridos de 60 fotogramas a 720×1560, 5.000 comprobaciones en reposo y una captura final. El ejecutable de referencia usó la misma prueba enlazada con las bibliotecas de `713f0cb`. El pico RSS y el tiempo de CPU incluyen el arranque y la captura.

| Medida | Antes | Después |
|---|---:|---:|
| Tiempo medio de dibujo con el gesto | 108,94 ms | 4,48 ms |
| Percentil 95 | 114,84 ms | 5,52 ms |
| Fotogramas por encima de 16,67 ms | 120/120 | 0/120 |
| Pico RSS del proceso | 751.340 KiB | 142.516 KiB |
| CPU de usuario y sistema | 17,60 s | 3,15 s |
| Coste medio de comprobar reposo | 0,326 ms | 0,140 ms |
| Redibujos en reposo | 0/5.000 | 0/5.000 |

En 100 recorridos sin ventana, 6.000 fotogramas tardaron 4,65 ms de media, 6,07 ms en el percentil 95 y 12,59 ms de máximo. Las muestras de RSS de /proc tras el arranque se mantuvieron en 125.232 KiB. Es una prueba de unos 30 segundos.

En XWayland con el mismo backend que run.sh se enviaron 600 fotogramas en 10,000 s en cada resolución. El tiempo de trabajo en el percentil 95 fue de 7,13 ms a 720×1280 y 7,50 ms a 720×1560. Ningún envío superó 16,67 ms de trabajo. minifb muestra a mitad de tamaño. El gesto es automático y se mide hasta la entrega a la ventana. Faltan latencia táctil, refresco físico, energía y medición prolongada en el M11.

Compilación optimizada en Ubuntu y de las bibliotecas vm y apk con TLS para aarch64-unknown-linux-musl usando Clang 21. Sin ROM ni prueba en hardware. Pasaron 198 pruebas de vm y apk, 0 fallos, 145 omitidas. La prueba GL10 con EGL pasó por separado en Intel Iris Xe. En `scripts/asteroid-check.sh` AlarmClock guardó el segundo diseño y Camera completó el inicio. En la base y tras el cambio Calculator mostró 45 al probar 2 + 3 con datos previos y Browser falló en onCreate por com.<fabricante>.android.collect.Maps. Queda aislar el estado de Calculator.

## Iteración 9 · Escritorio de Ubuntu

El Launcher y las ocho aplicaciones del sistema se cargan desde el SDK 2.0. Se retiró la opción de Launcher2 y se mantuvo Market 2. Se inspeccionaron capturas a 720×1560 antes y después. Los datos del escritorio anterior siguen en disco. La barra y el fondo compartidos de Froyo se mantienen. El benchmark usa ahora los APK de Éclair, por lo que la iteración 8 corresponde al conjunto de APK anterior. Con PackageInstaller y Market 2, 120 fotogramas de arrastre sin ventana a 720×1560 dieron 5,64 ms de media y 0 por encima de 16,67 ms. Suite vm y apk con 215 aprobadas, 0 fallidas y 145 omitidas. Sin cambios en la ROM.

## Prioridades abiertas

1. Reproducir el coste de Market 2 por método y revisar la semántica de interrupción, espera y reanudación. El intérprete aún puede bloquear la interfaz.
2. Implementar el proveedor de AlarmClock, resolver el arranque de Browser y comprobar guardado, restauración y finalización de actividades con dos aplicaciones.
3. Diseñar registro persistente y atómico de paquetes, providers, permisos efectivos y separación de datos antes de certificar instalación o desinstalación.
4. Validar recursos por configuración, salida PCM, JNI por ABI y pruebas físicas. Medir tiempos de presentación, RAM y consumo energético en el M11.
