# Auditoría de símbolos nativos de ASTEROID

La herramienta lee las bibliotecas de un APK o una carpeta, identifica sus importaciones y señala qué nombres requieren revisión. Funciona con Python 3.8 o posterior en Linux con glibc, `libm.so.6` y `libz.so.1`. Usa la biblioteca estándar de Python, incluido `ctypes`. No carga ni ejecuta las bibliotecas de la aplicación.

## Uso

Desde la raíz del repositorio, para analizar la variante de 64 bits de x86 y guardar el informe en Markdown, ejecuta

```sh
python3 tools/native-audit/audit.py WhatsApp.apk --abi x86_64 --out informe.md
```

Para ARM de 64 bits puedes indicar directamente el APK que contiene las bibliotecas o una carpeta ya extraída.

```sh
python3 tools/native-audit/audit.py split_config.arm64_v8a.apk --abi arm64-v8a --out arm64.md
python3 tools/native-audit/audit.py ./lib/arm64-v8a --abi arm64-v8a
```

- Sin `--abi` se usa `x86_64`. También se admiten `x86`, `arm64-v8a` (alias `aarch64`), `armeabi-v7a`, `armeabi` y `riscv64`.
- En un APK solo se descomprimen en memoria las entradas `lib/<abi>/*.so`. En una carpeta se admiten los archivos sueltos, la carpeta `lib` o su directorio padre.
- Sin `--out` el informe va a la salida estándar. Un error de entrada o una ABI sin bibliotecas devuelve un código distinto de cero. En instalaciones divididas, comprueba si el APK base contiene las bibliotecas o si están en un paquete de arquitectura separado.

## Lectura del informe

El resumen cuenta **bibliotecas distintas por símbolo** y ordena los hallazgos de mayor a menor alcance. Una misma biblioteca que importa dos versiones de un nombre cuenta una sola vez en ese resumen. Las tablas individuales conservan cada importación, su versión, el archivo que la exige, el vínculo débil o global y el proveedor previsto. Cada biblioteca incluye sus dependencias directas `DT_NEEDED`.

La búsqueda sigue el orden de `resolve` en `crates/vm/src/native/bionic.rs`.

1. **Shim ASTEROID**. Las funciones `shim`, `stdio_shim`, `android_shim`, `fs_shim`, `chk_shim` y `abi_shim` se leen en cada ejecución desde `bionic.rs` y `bionic_abi.rs` del mismo árbol de trabajo. Se reconocen también alternativas literales separadas por `|`.
2. **Otra .so**. Se enumeran las demás bibliotecas de la misma ABI con una definición visible. La disponibilidad real depende del orden de carga y del ámbito del símbolo.
3. **API NDK**. Se identifican familias de nombres de EGL, OpenGL ES, OpenSL ES, Vulkan y las API nativas de Android. Una clasificación por prefijo no garantiza que la API esté implementada.
4. **glibc/host**. Se consulta el proceso de Python mediante `ctypes.CDLL(None)` y después `libm.so.6` y `libz.so.1`. El proceso puede incluir símbolos de otras bibliotecas cargadas. Cambiar `--abi` selecciona el ELF analizado, pero la búsqueda sigue usando el host actual.
5. **FALTA**. Ningún proveedor anterior ofrece el nombre. Si la referencia es débil, el enlazador puede resolverla a cero.

**RIESGO ABI** es un aviso adicional que solo se aplica a importaciones resueltas en el host. Revisa el motivo antes de escribir un shim. Por ejemplo, el ELF no indica si `fcntl` recibe un comando de bloqueo o si un mutex usa el inicializador recursivo. Las reglas de `audit.py` comentan las cabeceras comparadas y los casos en que las estructuras coinciden en una misma arquitectura.

El lector interpreta ELF32 y ELF64 de orden de bytes little endian con tabla de secciones. Localiza `.dynsym`, `.dynstr`, `.dynamic`, `.gnu.version` y `.gnu.version_r` por tipo y enlaces de sección. Al igual que el enlazador, busca por nombre sin exigir que la versión de bionic exista en el host. Las consultas dinámicas por `dlsym` y las bibliotecas desempaquetadas durante la ejecución quedan fuera del inventario.

## Pruebas

Los casos de prueba generan pequeños ELF y APK temporales sin necesitar el SDK ni archivos de terceros.

```sh
python3 -B -m unittest discover -s tools/native-audit -v
```
