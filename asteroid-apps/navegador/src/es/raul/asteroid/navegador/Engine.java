package es.raul.asteroid.navegador;

import android.graphics.Bitmap;
import android.view.View;

// El navegador entero es Toby nav, en Rust. Dentro de ASTEROID estas puertas las
// atiende la propia máquina virtual (crates/vm/src/toby.rs).
final class Engine {
    // Falso: esta ASTEROID se ha compilado sin navegador.
    static native boolean start(View view, String url, int w, int h, float scale);
    static native void resize(int w, int h, float scale);
    // 0 mover, 1 apretar, 2 soltar y 3 desplazar.
    static native void touch(int kind, float x, float y);
    static native void back();
    // Copia la última imagen; falso si es la que ya tenía.
    static native boolean frame(Bitmap to);
    // 1: se está escribiendo; 2: se puede ir atrás; 4: hay algo copiado; 8: ha acabado.
    static native int state();
    static native String copied();
    static native void clip(String text);
    static native void shown(boolean on);
}
