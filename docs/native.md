# Código nativo de las apps (JNI real en Rust)

ASTEROID ejecuta las bibliotecas nativas (`lib*.so`) de las apps **tal
cual vienen en el APK**, como hace Android, sin modificarlas y sin
emular la CPU: la ABI es la del dispositivo (x86_64 en un PC con Ubuntu,
arm64-v8a en el Galaxy M11).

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
