# Auditor de compatibilidad de APK

`apk-audit` permite decidir qué API implementar primero en la VM actual. El inventario lee el bytecode sin arrancar las aplicaciones. El modo `--comprobar` ejecuta casos mínimos de API con datos sintéticos en la VM y comprueba resultados concretos. Los dos modos están escritos en Rust.

## Prioridades de implementación

Medición de referencia de las ramas `apk-open` y `galaxy-mini` con los mismos casos de API. Los APK y los DEX del teléfono se aportan localmente. Las cifras de uso dependen de esa selección.

| Orden | Perfil | Evidencia y trabajo |
| --- | --- | --- |
| 1 | Android 17 | Corregir `Parcel`. Las tres firmas probadas aparecen en 23 APK, con 1.922 sitios en total. En `writeByteArray([B)` se pierden tres bytes (426 sitios). `writeParcelable(null, 0)` deja la posición en cero (864). `readParcelable(ClassLoader)` devuelve un objeto al leer la marca de nulo (632). Repetir las tres pruebas y ampliar a objetos con `CREATOR`, listas y estado de vistas. |
| 2 | Mini con sistema del teléfono | Resolver `TimeZone.getOffset(J)I` (4 APK, 11 sitios) y `Uri.getEncodedPath()` (3 APK, 12 sitios). La VM devuelve `NoSuchMethod` en ambos casos. Comprobar el desplazamiento de GMT+02:00 y la conservación de una barra codificada como `%2F`. Los mismos casos pasan en Android 17. |
| 3 | Mini | Revisar en conjunto los métodos de `java.util` y `android.content.pm`, en particular `inDaylightTime` y `getPackagesForUid`. Reproducir la actualización de adaptadores, el ciclo de los observadores y las consultas sin proveedor. Comprobar cuentas locales (10 APK, 65 sitios con respuesta por defecto) y eventos web (7 APK, 128 sitios) antes de sustituir cada respuesta. |
| 4 | Android 17 | Probar estado de actividades, foco y vistas. El registro automático afecta a referencias de `android.app` en 27 APK, `android.widget` en 26 y `android.view` en 23. Revisar la resolución de `TextureView.onWindowFocusChanged` y `onVisibilityChanged`. |
| 5 | Ambos | Probar interfaces con receptores concretos, constructores de excepciones y campos inicializados en ejecución. Separar las bibliotecas opcionales que la aplicación detecta y las llamadas a JNI que realmente necesita. |

### Medición inicial por rama

| Métrica | Normal · apk-open | Mini · galaxy-mini |
| --- | ---: | ---: |
| APK / DEX de aplicación | 35 / 82 | 34 / 34 |
| Referencias a métodos externos por APK, sumadas | 138.641 | 32.242 |
| Firmas registradas en la VM / código DEX del sistema | 82.121 / 837 | 25.715 / 3.944 |
| Referencias sin clase / sin método en clase conocida | 1.158 / 95 | 13 / 163 |
| Posible registro automático / respuesta por defecto identificada | 45.380 / 0 | 1 / 257 |
| Receptor pendiente / abstracto / firma o constructor por verificar | 6.920 / 80 / 2.050 | 1.536 / 121 / 492 |
| Campos por revisar / total | 3.819 / 8.943 | 332 / 2.004 |
| Métodos nativos de aplicaciones | 5.685 | 16 |
| Pruebas de API superadas | 3 de 6 | 4 de 6 |

Las dos ramas superan el control de escritura y lectura de un entero en Parcel. Mini también supera las otras tres pruebas de Parcel. Son seis casos acotados, sin cobertura de arranque, navegación ni rendimiento. Los resultados detallados de la rama están en [pruebas de API](apk-audit-pruebas.tsv).

## Repetir la auditoría

Desde la raíz del motor, con los recursos de compilación habituales ya preparados, incluidas las fuentes e imágenes locales de la VM, ejecuta las pruebas y compila el binario.

```bash
cargo test -p asteroid-dex
cargo test -p asteroid-apk --bin apk-audit
cargo build -p asteroid-apk --bin apk-audit
```

En la rama `galaxy-mini`, la carpeta que se pasa a `--mini` debe contener `marco/` con las bibliotecas del sistema del teléfono. Se validan `framework.dex`, `core.dex` y `twframework.dex`. Sin `--mini`, las pruebas de API usan Android 17.

```bash
target/debug/apk-audit --mini /ruta/al/sistema --comprobar
target/debug/apk-audit --mini /ruta/al/sistema --summary /ruta/a/apks/*.apk > resumen.tsv
target/debug/apk-audit --mini /ruta/al/sistema --prioridades /ruta/a/apks/*.apk > prioridades.tsv
target/debug/apk-audit --mini /ruta/al/sistema --familias /ruta/a/apks/*.apk > familias.tsv
```

Cada orden se puede ejecutar por separado. El código de salida 0 indica que el análisis terminó o que pasaron todas las comprobaciones. El código 1 señala un análisis parcial o una prueba de API fallida. El código 2 indica argumentos o configuración inválidos. Los fallos de API de la tabla son reproducibles y no impiden usar el inventario.

## Cómo interpretar las tablas TSV

- `--summary` cuenta una firma externa por APK, aun si aparece en varios DEX. El porcentaje de enlace exacto suma el registro de la VM y el código DEX del sistema y divide por las referencias a métodos externos. Una firma puede estar registrada y devolver un resultado incorrecto. Un APK sin DEX obtiene N/D.
- `--prioridades` ordena las firmas por número de APK y después por instrucciones que las usan. `--familias` agrupa por paquete, estado y tipo. `--informe` produce las tres tablas en ese orden, empezando por el resumen. Una instrucción en un bucle cuenta una vez.
- Sin opciones se listan las ausencias de clase y método. `--methods` añade el detalle de las clases ausentes. Para cada APK el manifiesto elige el perfil. Los perfiles usan registros independientes.
- `posible-automático` incluye firmas con una implementación especializada tras el registro, como algunos descriptores de recursos o llamadas de sincronización. `valor-por-defecto` identifica la ruta explícita de Mini. No detecta cualquier función que devuelva una constante.
- `receptor` necesita el objeto concreto. `firma-o-constructor` incluye retornos distintos y constructores encontrados en una superclase. `sin-código` indica una declaración abstracta. Los campos pendientes pueden inicializarse dinámicamente.
- La resolución de miembros heredados sigue las clases locales y sus interfaces para ancestros de Android y de `java.util.concurrent`. Las llamadas dinámicas se cuentan aparte. No se resuelven reflexión, bibliotecas nativas, DEX descargados ni módulos de APK externos al fichero abierto. El lector omite metadatos de texto y valores estáticos al recorrer el código.

El [lector de instrucciones](../crates/apk/src/bin/apk-audit.rs), el [índice de herencia](../crates/apk/src/bin/apk-audit/herencia.rs) y las [consultas a la VM](../crates/vm/src/audit.rs) generan el inventario. Para añadir un caso reproducible, ampliar [contratos.rs](../crates/apk/src/bin/apk-audit/contratos.rs) con una entrada pequeña y un resultado comprobable sin depender de un paquete.
