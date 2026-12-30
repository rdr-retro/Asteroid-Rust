# Toby nav

El navegador de ASTEROID (`es.raul.asteroid.navegador`). Es el mismo Toby nav
que en el escritorio y en los teléfonos, del repositorio
[Toby-webkit](https://github.com/rdr-retro/Toby-webkit): la VM lo lleva dentro
como una pieza de Rust (`toby-nav`), sin copia del motor.

- `src/` es la app: enseña lo que pinta Toby y le pasa los dedos.
- `crates/vm/src/toby.rs` son las puertas entre la app y el navegador: la
  imagen, los toques, el teclado de ASTEROID y el portapapeles.
- Va con la función `toby` de `asteroid-vm`, puesta de serie en `apk-run`. La red
  la lleva el `curl` del equipo, así que en el teléfono M11 no está: allí la app
  lo dice en pantalla.
- La sesión y los marcadores se guardan en los datos de la app, aparte de los
  del Toby de escritorio.

Los enlaces `http` y `https` de otras apps se abren aquí (`BROWSER_PACKAGE`).

Para compilar la app: `asteroid-apps/navegador/build.sh`.

Licencia [GPL-3.0-only](LICENSE).
