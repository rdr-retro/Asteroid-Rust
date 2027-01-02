// Lo que el sistema le manda al motor de dibujo, en palabras de 32 bits
// little-endian. Cada mensaje: tipo, número de bytes que siguen y los datos.
// La pareja en Rust es `crates/vm/src/record.rs`: cambian a la vez.
#pragma once
#include <stdint.h>
enum { M_TEXTURA = 1, M_BORRA = 2, M_CUADRO = 3, M_LEE = 4, M_GIRO = 5, M_CALLA = 6, M_PANEL = 7, M_VIVO = 8, M_GLES = 9 };
// M_TEXTURA: id, ancho, alto, formato (0 color ARGB, 1 máscara de un byte) y píxeles.
// M_BORRA: id. M_LEE: nada. M_CUADRO: número, cuántas capas; por capa: clave
// (64 bits), cuántas órdenes y órdenes; y lo mismo, sin clave, para la pantalla.
// Una capa es una imagen del tamaño de la pantalla. Solo usa capas anteriores.
// M_GIRO (solo con VENTANA): ancho y alto del lienzo y cómo se ve: 0 de pie, 1 o
// 3 tumbado hacia un lado o el otro.
// M_CALLA (solo con VENTANA): deja de enseñar; las imágenes se piden con M_LEE.
// M_PANEL (solo con VENTANA): enseña él mismo por la memoria del panel; contesta R_PANEL.
// M_VIVO: abre un lienzo de OpenGL ES 2 de una app: id, ancho, alto y órdenes de
// `gles.h`. M_GLES: id y las de un fotograma más.
// Con la misma clave que en un fotograma reciente no se vuelve a dibujar.
enum { COLOR = 0, IMAGEN = 1, MASCARA = 2, REDONDO = 3, SOMBRA = 4, ARO = 5, LINEA = 6, CAPA = 7, CAMARA = 8, TRIANGULO = 9, VIVO = 10 };
// CAPA: `textura` es su número; `origen` es la matriz (por columnas) que lleva
// un punto de la pantalla a uno de la capa y `dato`: traslación y opacidad.
// CAMARA: lo que ve la cámara; `textura` es el número de imagen, `origen` la
// matriz que lleva de la esquina de `destino` a la imagen (0 a 1) y `dato`
// como en CAPA. Los búferes no van por aquí: ver `../camera/camara.h`.
// VIVO: como CAPA, pero `textura` es el id de un lienzo de M_VIVO.
// TRIANGULO: de OpenGL, con perspectiva. Por vértice x, y, 1/w, u, v (texeles):
// origen x0 y0 w0 x1, dato y1 w1 x2 y2, redondo w2 u0 v0 u1, radio 0 v1 u2 v2.
// `opaca`: 0 tapa, 1 el color ya lleva su opacidad, 2 por opacidad; +4 sin textura,
// +8 apunta su profundidad. `destino`: profundidad de cada vértice (0 a 1) y la
// función de GL con la que se compara; 0, sin mirarla. Un COLOR con `opaca` a
// 32 borra además la profundidad.
struct orden {
    uint32_t tipo, textura, color, opaca;  // opaca: la imagen no tiene transparencias
    float destino[4];  // x0, y0, x1, y1
    float recorte[4];  // x0, y0, x1, y1
    float origen[4];   // en píxeles de la textura; formas: su rectángulo
    float dato[4];     // radio, suavidad o grosor, opacidad, 0
    float redondo[4];  // recorte con esquinas: rectángulo
    float radio[4];    // recorte con esquinas: radio (0: sin él)
};
_Static_assert(sizeof(struct orden) == 112, "orden");
// Respuestas, por la salida estándar: tipo, bytes, datos.
enum { R_LISTO = 1, R_CUADRO = 2, R_PIXELES = 3, R_PANEL = 4 };
// R_PANEL: 1 si puede.
// R_CUADRO: número, microsegundos de GPU, microsegundos hasta la pantalla.
