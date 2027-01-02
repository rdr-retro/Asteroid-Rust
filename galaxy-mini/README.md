# Versión Galaxy Mini

ASTEROID como un Galaxy Mini (GT-S5570, Android 2.2.1): TouchWiz 3, su barra de
estado, su panel rápido y sus apps. Ninguna pieza de Android 17.

Aquí solo están los scripts. Las apps y las imágenes son de Samsung y salen del
volcado de tu propio teléfono, que no va al repositorio.

Carpetas que esperan los scripts, una junto a otra:

    galaxy-mini-s5570/system/   volcado de /system del teléfono
    asteroid-mini/              copia de esta carpeta
    asteroid-mini/motor/        este repositorio, rama galaxy-mini

Desde `asteroid-mini/`:

1. `herramientas/convertir.sh TouchWiz30Launcher Calculator ...` convierte las apps
2. `herramientas/convertir.sh --marco` convierte las bibliotecas del teléfono
3. `herramientas/sistema.sh` saca las imágenes de la barra, los menús y los diálogos
4. `herramientas/motor.sh` compila el motor
5. `./runmini.sh` arranca

Hacen falta Android Studio (dexlib2), las build-tools del SDK (aapt), Java 17 y
Python con Pillow.
