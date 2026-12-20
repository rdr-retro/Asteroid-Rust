# ASTEROID · Compatibilidad Android 2.x

Auditoría de partida en `3485cc3`, rama `apk-open`. Referencia principal Android 2.3.3, API 10. Evidencia local en Ubuntu x86_64. Se revisó el inventario de archivos versionados y las rutas de ejecución y pruebas de cada subsistema. No hay certificación de dispositivo ni comprobación individual de todos los métodos.

## Arquitectura

El workspace de Cargo reúne nueve paquetes. En Ubuntu, `run.sh` llama a `crates/apk/src/bin/apk-run.rs`. El lector APK proporciona los recursos y el DEX a la VM. El intérprete usa marcos de registros, referencias al heap y métodos nativos de Rust. El framework integrado crea el árbol de vistas y el framebuffer. minifb presenta la imagen y recibe eventos. El init del M11 tiene su propio bucle en `crates/galaxy-m11-init`. Las pruebas del host no ejercitan ese backend.

`crates/binder` y `crates/framework` contienen el transporte local y servicios. El camino de APK también despacha muchas API directamente en `vm/src/android.rs`. Los paquetes de init y su CLI, las imágenes de Raspberry Pi y los scripts de compilación son caminos separados. El antiguo host de Android queda fuera de esta fase. Se mantienen los identificadores internos del workspace y del invitado.

Dependencias directas de la ruta habitual según los Cargo.toml de vm y apk: ab_glyph para fuentes, minifb opcional, rusqlite con SQLite integrado y rustls con webpki-roots opcionales. No se presupone que una compilación sin esas funciones tenga el mismo alcance.

## Matriz

IMPLEMENTADO indica un caso acotado ejercitado. PARCIAL indica cobertura incompleta. DEFECTUOSO identifica una desviación concreta. NO IMPLEMENTADO indica que falta la operación. NO VERIFICADO indica evidencia insuficiente. Las rutas cortas se refieren a `crates/vm/src` y las pruebas a `crates/vm/tests`, salvo indicación.

| Área | Estado | Evidencia y límites |
|---|---|---|
| Identidad API 10 | IMPLEMENTADO | `profile.rs`, prueba `build_identifies_as_android_2_3_3_api_10`. |
| Diferencias API 5, 6, 7, 8 y 9 | NO VERIFICADO | `ApiProfile::for_app` agrupa versiones. Un APK de Éclair no acredita su comportamiento en cada SDK. |
| Cabecera DEX, tablas, CodeItem, formatos | PARCIAL | `crates/dex/tests/{parser,opcode}.rs` incluye truncamiento, constantes anchas e invocaciones. Sin verificador completo de bytecode. |
| move, move-result, return, const y variantes wide | PARCIAL | `lib.rs` despacho 0x01–0x19, pruebas interpreter e invoke_super. Faltan combinaciones de solapamiento y extremos de registros. |
| goto, if-test, if-testz, packed/sparse-switch | PARCIAL | `interpreter.rs` prueba bucle y ambas tablas. No se han recorrido todos los destinos y formatos. |
| Operaciones enteras, lógicas, 64 bits, coma flotante, comparación y conversión | PARCIAL | 0x2d–31 y 0x7b–e2. Se prueban suma, multiplicación, long, NaN, conversiones y división por cero. |
| new-instance, check-cast, instance-of, new-array, filled-new-array, aget y aput | PARCIAL | `lib.rs` 0x1f–25 y 0x44–51. Pendientes las restricciones de tipo y todas las variantes range. |
| fill-array-data | PARCIAL | En la base se exige igualdad de longitud y se devuelve ClassCast. [Dalvik 2.3.3, dvmInterpHandleFillArrayData](https://android.googlesource.com/platform/dalvik/+/android-2.3.3_r1/vm/interp/Interp.c) acepta prefijos y lanza ArrayIndexOutOfBoundsException si no caben. Se corrigieron ambos casos y se validan ancho y datos truncados antes de escribir. Pruebas asteroid_fill en exceptions.rs. Falta equiparar los errores de verificación para DEX inválido. |
| iget/iput, sget/sput, resolución de clases y campos | PARCIAL | `get_instance_field`, `resolve_static_field_class`, `ensure_initialized`. Faltan pruebas de acceso, enlace fallido y separación entre cargadores. |
| invoke-virtual, super, direct, static e interface | PARCIAL | `find_method_declaring` con caché, 0x6e–72 y 0x74–78. `invoke_super.rs` discrimina override y super. Falta validar todas las interfaces y errores de enlace. |
| throw, try/catch, propagación y trazas | PARCIAL | `raise_at`, `capture_stack_trace`, `exceptions.rs` comprueba captura y propagación entre marcos. Pendientes inicializadores fallidos y finally anidado. |
| Heap, GC, referencias débiles | PARCIAL | `object.rs`, `Vm::gc`, `gc_large_graph.rs` conserva un array de 200 000 elementos en una raíz estática. `weakref.rs` cubre get/clear. Sin prueba prolongada de fugas ni de todas las raíces. |
| monitor-enter/exit, wait, notify, notifyAll e hilos | PARCIAL | `thread.rs` usa Mutex y Condvar. `threading.rs` serializa el acceso a la VM. HandlerThread y AsyncTask pueden ejecutar trabajo en el hilo del host. Falta validar interrupciones y paralelismo Java. |
| Carga JNI de bibliotecas de APK | NO IMPLEMENTADO | `SystemLoadLibrary` devolvía éxito sin cargar. Ahora registra la carencia y lanza UnsatisfiedLinkError capturable. Prueba asteroid_missing_library_is_catchable_as_link_error. |
| Identidad cooperativa | IMPLEMENTADO | `thread_start_and_join` observa isAlive y currentThread dentro del trabajador, restaura al padre y comprueba la terminación. Los padres suspendidos son raíces de GC. |
| Debug.threadCpuTimeNanos | PARCIAL | `android.rs` consulta /proc/thread-self/schedstat en Linux. Devuelve -1 y registra la carencia sin contador utilizable. Mide el hilo anfitrión compartido, sin contabilidad por hilo Java. |
| ViewSwitcher y EditText | PARCIAL | Pruebas `view_switcher_returns_active_child_and_alternates_next_view` y `edit_text_null_background_exposes_parent_color`. Se verifica la selección del hijo activo, su ancho y el fondo transparente al retirar el drawable. Animaciones sin validar. |
| Calculator de Éclair y Froyo | PARCIAL | En Ubuntu a 720×1560, el APK de cada versión muestra 5 tras pulsar 2 + 3 =. Verificación del campo visible y de la captura. Con datos previos de Éclair se reprodujo 45 en la iteración 8. Falta aislar la persistencia. Sin certificar la aplicación entera. |
| Launcher de Éclair | PARCIAL | SlidingDrawer vertical sigue al cursor en Ubuntu. El tirador y la cuadrícula se desplazan juntos. Sin inercia ni prueba táctil en M11. |
| AlarmClock de Éclair | PARCIAL | Dibuja el reloj con recursos del APK. Sin proveedor de alarmas. ClockPicker permite elegir la segunda esfera y la conserva al reiniciar. Gallery cambia la vista previa al soltar el arrastre horizontal en Ubuntu. |
| Browser de Éclair | DEFECTUOSO | Bloqueo reproducible en onCreate por Lcom/google/android/collect/Maps;. |
| Resolución de símbolos, JNIEnv, referencias globales y ejecución ARM en x86_64 | NO IMPLEMENTADO | El despacho NativeFn enlaza rutinas propias. No hay cargador JNI de APK ni traductor ARM en esta ruta. |
| ZIP, manifiesto, DEX y recursos | PARCIAL | `crates/apk/src/lib.rs`, `Apk::open`, `parse_manifest`, `res.rs`. Lee classes.dex, SDK, permisos, actividades, servicios y receptores. Manifest no contiene providers. No se garantiza multidex ni validación de firma. |
| Registro de paquetes | PARCIAL | `Vm::install_package`, `register_package_runtime` y --install. El lanzador vuelve a aportar APK en cada inicio. |
| Instalar/desinstalar de forma atómica y persistente en Ubuntu | NO IMPLEMENTADO | Falta catálogo transaccional con reversión, permisos, datos privados y desinstalación. Descargar el APK de Market una vez no equivale a persistir el registro. |
| Application, Context, Activity, Intents y resultados | PARCIAL | `android.rs`, `resolve_intent_activity`, `launch_activity`, `finish_top_activity`. Hay pila y tareas aparcadas. Sin ciclo completo demostrado para rotación, muerte y restauración. |
| Gráficos, estilos, temas, densidad y entrada | PARCIAL | `apk/src/layout.rs`, `gui.rs`, `render_gui_inner_timed`. Pruebas de pesos, GridView, adaptadores, texto y clics. Camera registra measureChild pendiente. Sin comparación píxel a píxel con API 10. |
| Binder, ActivityManager, PackageManager, ventanas, notificaciones y servicios | PARCIAL | `crates/binder/src/{driver,parcel,servicemanager}.rs` opera en proceso. `android_framework.rs` comprueba notificaciones y grupos de servicios. El inventario previo de 29 servicios en servicios-android2.md no acredita hardware. |
| java.lang, util, io, net, javax y paquetes Android | PARCIAL | `bootstrap.rs`, `natives.rs`, `android.rs`. Las pruebas de streams, objetos y red son parciales. El inventario de api-android2.md mide resolución contra Froyo, no semántica API 10. |
| Archivos, preferencias, SQLite y sdcard | PARCIAL | `storage_root`, --data-dir, --storage-dir, prueba de Bundle y preferencias. No se ha certificado aislamiento por UID, permisos ni borrado entre apps. |
| Sonido y cámara | PARCIAL | `media_player_wav_duration_and_position` mide estado y duración. SoundPool y AudioTrack no acreditan PCM audible. Cámara y sensores sin validar. |
| GL10 en Ubuntu x86_64 | PARCIAL | EGL y OpenGL de escritorio con glDrawArrays, GL_FLOAT, matrices, color uniforme y profundidad. Prueba propia en Intel Iris Xe. Lectura de píxeles para composición en CPU. Sin texturas, glDrawElements ni aceleración en M11. |
| Fluidez, CPU y memoria | PARCIAL | Launcher de Éclair en XWayland, 600 envíos en 10 s a 720×1560 y 720×1280. Sin ventana, 6.000 fotogramas de arrastre con RSS estable tras el arranque. Faltan el panel, consumo eléctrico, otras apps y M11. AsyncTask de Market ha llegado al límite de instrucciones. |

## Validación reproducible

Ejecutar desde la raíz con Rust estable. Los APK y el DEX CTS son entradas locales externas. Los tests ignorados se cuentan aparte.

```sh
cargo test -p android2-dex -p android2-binder
cargo test -p android2-vm -p android2-apk
cargo test -p android2-vm --test streams -- --ignored
```

Las aplicaciones y los resultados por iteración figuran en [ASTEROID_PROGRESS.md](ASTEROID_PROGRESS.md). Se prioriza corregir fallos de ejecución antes de ampliar el registro de paquetes. Una instalación persistente necesita definir primero los límites entre datos, permisos y clases de cada aplicación.
