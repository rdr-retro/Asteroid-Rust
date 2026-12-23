# Código nativo de las apps (JNI real en Rust)

ASTEROID ejecuta las bibliotecas nativas (`lib*.so`) de las apps **tal
cual vienen en el APK**, como hace Android, sin modificarlas. Si son de la
ABI del dispositivo (x86_64 en un PC, arm64-v8a en el Galaxy M11) corren
directamente en la CPU. En un PC, las que solo vienen para arm64-v8a se
traducen a x86-64 mientras se ejecutan. ARM de 32 bits aún no.

Código: `crates/vm/src/native/`.

| Pieza | Archivo | Qué hace |
|---|---|---|
| Enlazador dinámico | `linker.rs` | Mapea PT_LOAD, relocaciones RELA/JMPREL, empaquetadas de Android (APS2), RELR y DT_ANDROID_RELR, IRELATIVE; hash GNU/SysV; DT_INIT/INIT_ARRAY; protecciones y RELRO. |
| bionic | `bionic.rs` | La libc de Android sobre la libc del sistema (estilo libhybris): lo compatible se enlaza directo; liblog, propiedades, `dlopen`/`dlsym`/`dladdr`/`dl_iterate_phdr` (desenrollado de C++), fdsan, `__*_chk`, `strlcpy`... en Rust. |
| JNI | `jnienv.rs` + `jni_table.rs` | Las 229 funciones de `JNIEnv` y `JavaVM` en el orden de `jni.h`, sobre la VM: clases, métodos (incluidas las variantes `...`, `V` con `va_list` y `A`), campos, strings MUTF-8, arrays, excepciones, referencias globales, `RegisterNatives`. |
| Convención de llamada | `call.rs` | Llama a código C con la ABI System V x86-64 o AAPCS64 (registros enteros, de coma flotante y pila) y recibe llamadas variádicas. |
| Integración | `mod.rs`, `../jni.rs` | `System.loadLibrary`/`load` cargan la `.so` de la ABI del dispositivo (APK base, splits, `nativeLibraryDir`), dependencias, `JNI_OnLoad`; los métodos `native` se resuelven por `RegisterNatives` o por nombre `Java_...`. |

Si una app no trae bibliotecas de la ABI del dispositivo, se mantiene el
comportamiento de Android (`UnsatisfiedLinkError`) y, cuando existe, la
implementación en Rust de esa biblioteca (p. ej. superpack).

## Traducción de ARM64 (solo en x86-64)

| Pieza | Archivo | Qué hace |
|---|---|---|
| Traductor | `crates/arm/src/jit.rs`, `x86.rs` | Bloques de ARM64 a x86-64, enlazados entre sí. |
| Intérprete | `crates/arm/src/interp.rs`, `simd.rs` | Semántica de referencia y lo que el traductor no cubre. |
| Motor | `crates/arm/src/run.rs` | Hilos, pilas, caché de código y paso entre código ARM y del sistema. |
| Puente con la VM | `native/arm.rs` | JNI, bionic, llamadas al sistema y estructuras que cambian entre ABI. |

Las dos partes comparten memoria, así que los punteros valen en ambas.
`ASTEROID_ARM_INTERP=1` usa solo el intérprete, para buscar fallos. Las
pruebas de `asteroid-arm` comparan traductor e intérprete con
instrucciones al azar, y `cputest.cpp` compara el mismo C++ traducido y
nativo.

## 3D, ventanas y entrada

`native/ndk.rs` ofrece EGL, OpenGL ES, `ANativeWindow`, `ALooper`,
`AInputQueue`, `AConfiguration` y `NativeActivity`. OpenGL ES va directo al
controlador del sistema (`libGLESv2.so.2`). Una superficie de ventana es un
pbuffer: al presentar, el fotograma se copia sin parar a la app (tres PBO y
un hilo propio) y sale a 60 Hz. Con OpenGL ES 2 la copia es directa. Sin
controlador (M11), la app recibe `EGL_NO_DISPLAY`.

`native/vulkan.rs` lleva Vulkan al controlador del sistema y pone su propia
superficie Android y su cadena de imágenes.

`screen.rs` gira la pantalla si la actividad pide horizontal
(`screenOrientation`, `setRequestedOrientation`) y esconde las barras a
pantalla completa. En el escritorio, girar cambia la forma de la ventana.

`asteroid-apps/cubo` es la app de prueba, solo arm64-v8a. 3DMark se completa
entero en un PC. Medido por la propia app en un i5-1135G7 con Iris Xe:

| Prueba | API | Resultado |
| --- | --- | --- |
| Sling Shot (1080p) | OpenGL ES 3.0 | 60,09 y 58,72 FPS; «Maxed Out!» |
| Wild Life (1440p) | Vulkan | 39,92 FPS; 6 666 puntos |

El tope es 60 FPS. Las partes de física de Sling Shot miden la CPU y dan
42,7, 22,0 y 11,5 FPS. En Wild Life el límite es la gráfica, ocupada al 100 %.
Faltan el sonido nativo (AAudio, OpenSL ES), varios dedos y el teclado nativo.

Las apps no ven las variables de entorno del PC, solo las de Android.

`ASTEROID_PERFIL=5` escribe cada cinco segundos en qué funciones se va la CPU
(solo x86-64).

## Prueba

`crates/vm/tests/native/nativetest.c` se compila con el NDK
(`./build.sh`, con relocaciones empaquetadas y RELR) y el test
`native::e2e` la carga con el enlazador de Rust y la ejercita: JNI_OnLoad,
RegisterNatives, export `Java_`, strings, arrays, llamadas variádicas
C→Java, argumentos mixtos en pila, pthread y excepciones C→Java.

## Referencias

Implementado tomando como referencia el código libre de AOSP (Apache
License 2.0): `bionic/linker` (enlazador, relocaciones empaquetadas
APS2), `libnativehelper` y `art/runtime/jni` (semántica de JNI), y la
cabecera `jni.h` del NDK para el orden de la tabla. libhybris como idea
de cómo usar bibliotecas bionic sobre otra libc.
