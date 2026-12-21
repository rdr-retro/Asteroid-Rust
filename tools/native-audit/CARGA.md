# Comprobación del orden de carga

`load_order.py` complementa la [auditoría de símbolos](README.md). Sirve para detectar dos situaciones que conviene separar al depurar una app.

- Una biblioteca exige otra mediante `DT_NEEDED`, pero el archivo no figura en las entradas ni en la lista de bibliotecas de sistema.
- Un símbolo figura como «Otra .so» en la auditoría y su único proveedor local queda fuera de las dependencias de la biblioteca que lo necesita.

## Uso

Desde la raíz del repositorio, para una aplicación en un solo APK, ejecuta

```sh
python3 -B tools/native-audit/load_order.py WhatsApp.apk --abi x86_64 --out carga.md
```

Para una instalación dividida, agrupa la base y los paquetes adicionales **de la misma app y versión**. Puedes repetir `--split`. Se permite que el APK base no contenga bibliotecas. El análisis rechaza nombres de biblioteca duplicados para la ABI elegida.

```sh
python3 -B tools/native-audit/load_order.py base.apk \
  --split split_config.arm64_v8a.apk --abi arm64-v8a --out carga-arm64.md
```

También puedes pasar una carpeta de archivos `.so`. Si omites `--out`, el informe se imprime en la terminal.

## Interpretación

Para cada biblioteca inicial, la herramienta recorre las dependencias en el orden declarado en el ELF. Consulta `SYSTEM_LIBRARIES` en [jni.rs](../../crates/vm/src/jni.rs) y sigue el orden de registro de [native_load](../../crates/vm/src/native/mod.rs). Parte de un registro vacío para cada fila. Considera que cada biblioteca local se registra después de sus dependencias y solo una vez.

**FALTA** muestra una ruta por cada dependencia ausente y biblioteca inicial. El resumen cuenta las bibliotecas iniciales afectadas, aunque haya varios caminos al mismo archivo. **CICLO** identifica una referencia a una biblioteca que todavía se está procesando. El recorrido sigue buscando otras incidencias tras detectar un problema. El orden de registro solo aparece si no hay ausencias ni ciclos.

La tabla de proveedores externos al árbol excluye los nombres cubiertos por shims y los que tienen al menos un proveedor entre las dependencias directas o transitivas. Una biblioteca cargada previamente por la aplicación podría cambiar el resultado.

El informe describe los archivos suministrados. No ejecuta inicializadores, no prueba `JNI_OnLoad` ni conoce las bibliotecas que la app desempaqueta o carga durante la ejecución. El análisis de varias ABI no implica que el enlazador pueda ejecutarlas en el equipo actual.

## Pruebas

```sh
python3 -B -m unittest discover -s tools/native-audit -v
```
