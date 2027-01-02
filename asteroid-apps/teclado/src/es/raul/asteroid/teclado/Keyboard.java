package es.raul.asteroid.teclado;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Typeface;
import java.util.ArrayList;
import java.util.List;

/**
 * El teclado de ASTEROID: qué teclas hay, dónde están y cómo se pintan.
 *
 * El sistema le da el sitio y el tema en cada dibujo, le pregunta con
 * `press` qué se ha tocado y es él quien escribe. No guarda lo escrito.
 * Sale también sobre las apps de Android 2: aquí solo valen órdenes de dibujo
 * que ya existían entonces.
 */
public final class Keyboard {
    /** Lo que devuelve `press` si no es una letra; los números, los de Android. */
    public static final int NOTHING = 0, SHIFT = -1, SYMBOLS = -2, HIDE = -3, ENTER = -4, DELETE = -5;

    /** Letras, mayúsculas y dos páginas de símbolos. */
    private static final String[][] PAGES = {
        { "1234567890", "qwertyuiop", "asdfghjklñ", "zxcvbnm" },
        { "1234567890", "QWERTYUIOP", "ASDFGHJKLÑ", "ZXCVBNM" },
        { "1234567890", "@#€_&-+()/", "*\"':;!?=%$", ",.<>~^|" },
        { "1234567890", "[]{}\\`´¨·°", "áéíóúüçàè¿", "¡£¥§«»ª" },
    };
    private static final int ROWS = 5;
    /** Márgenes a los lados, sobre la primera fila y bajo la última, y esquinas de arriba, en dp. */
    private static final int SIDE = 10, ABOVE = 24, BELOW = 14, CORNER = 24;

    /** Todas las teclas, grises con la letra blanca, en los dos temas. */
    private static final int KEY = 0xff5b6067, LETTER = 0xffffffff;
    /** La que tiene el dedo encima, gris claro. */
    private static final int HELD = 0xffa3a9b1;

    private static final class Key {
        final int code;
        final String label;
        final float left, top, right, bottom;

        Key(int code, String label, float left, float top, float right, float bottom) {
            this.code = code;
            this.label = label;
            this.left = left;
            this.top = top;
            this.right = right;
            this.bottom = bottom;
        }
    }

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF box = new RectF();
    private final List<Key> keys = new ArrayList<>();
    private int page, width, height, held = -1;
    private float dp = 1;

    private void row(int r, int[] codes, String[] labels, int[] widths) {
        float top = ABOVE * dp, tall = (height - top - BELOW * dp) / ROWS;
        float side = SIDE * dp, wide = width - 2 * side;
        int total = 0, at = 0;
        for (int w : widths) total += w;
        for (int i = 0; i < codes.length; i++) {
            float left = side + wide * at / total;
            at += widths[i];
            keys.add(new Key(codes[i], labels[i], left, top + r * tall, side + wide * at / total, top + (r + 1) * tall));
        }
    }

    private void lay(int w, int h, float density) {
        if (w == width && h == height && density == dp && !keys.isEmpty()) return;
        width = w;
        height = h;
        dp = density;
        keys.clear();
        for (int r = 0; r < 4; r++) {
            String text = PAGES[page][r];
            int side = r == 3 ? 1 : 0, n = text.length() + 2 * side;
            int[] codes = new int[n], widths = new int[n];
            String[] labels = new String[n];
            for (int i = 0; i < text.length(); i++) {
                codes[i + side] = text.charAt(i);
                labels[i + side] = text.substring(i, i + 1);
                widths[i + side] = 2;
            }
            if (side == 1) {
                codes[0] = SHIFT;
                labels[0] = page == 2 ? "1/2" : page == 3 ? "2/2" : "";
                codes[n - 1] = DELETE;
                labels[n - 1] = "";
                widths[0] = widths[n - 1] = 3;
            }
            row(r, codes, labels, widths);
        }
        row(4, new int[] { HIDE, SYMBOLS, '@', ' ', '.', ENTER },
            new String[] { "", page < 2 ? "?123" : "abc", "@", "", ".", "" }, new int[] { 2, 3, 2, 7, 2, 4 });
    }

    private int at(int x, int y) {
        // Cada margen cuenta como la tecla que tiene al lado.
        float across = Math.max(SIDE * dp, Math.min(x, width - SIDE * dp - 1));
        float inside = Math.max(ABOVE * dp, Math.min(y, height - BELOW * dp - 1));
        for (int i = 0; i < keys.size(); i++) {
            Key k = keys.get(i);
            if (across >= k.left && across < k.right && inside >= k.top && inside < k.bottom) return i;
        }
        return -1;
    }

    /** Qué hay en ese punto. Mayúsculas y símbolos cambian aquí de página. */
    public int press(int x, int y) {
        int i = at(x, y);
        if (i < 0) return NOTHING;
        int code = keys.get(i).code, before = page;
        if (code == SHIFT) page ^= 1;
        else if (code == SYMBOLS) page = page < 2 ? 2 : 0;
        else if (code == HIDE || code == ENTER) page = 0;
        // La mayúscula vale para una letra.
        else if (page == 1 && Character.isLetter(code)) page = 0;
        if (page != before) keys.clear();
        return code;
    }

    /** ¿Hay que volver a pintarlo? */
    public int page() { return page; }

    public void draw(Canvas canvas, int w, int h, float density, boolean dark) {
        lay(w, h, density);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(dark ? 0xff111417 : 0xffe1e7f1);
        // Solo se redondea arriba: lo de abajo queda fuera del lienzo.
        box.set(0, 0, w, h + CORNER * dp);
        canvas.drawRoundRect(box, CORNER * dp, CORNER * dp, paint);
        for (int i = 0; i < keys.size(); i++) paint(canvas, keys.get(i), 0, 0, KEY);
    }

    /** Pinta una tecla con el origen del lienzo en `x`, `y`. */
    private void paint(Canvas canvas, Key k, float x, float y, int color) {
        float gapX = 2.5f * dp, gapY = 3.5f * dp, round = 9 * dp;
        boolean plain = k.code > 0;
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(color);
        box.set(k.left - x + gapX, k.top - y + gapY, k.right - x - gapX, k.bottom - y - gapY);
        canvas.drawRoundRect(box, round, round, paint);
        paint.setColor(LETTER);
        float cx = (k.left + k.right) / 2 - x, cy = (k.top + k.bottom) / 2 - y;
        if (k.label.isEmpty()) {
            if (k.code < 0) sign(canvas, k.code, cx, cy);
            return;
        }
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setTextSize((plain ? 21 : 15) * dp);
        paint.setTypeface(plain ? Typeface.DEFAULT : Typeface.DEFAULT_BOLD);
        canvas.drawText(k.label, cx, cy - (paint.ascent() + paint.descent()) / 2, paint);
    }

    /** El dedo está ahí: qué tecla queda debajo, contando desde cero, o -1. */
    public int touch(int x, int y) {
        held = at(x, y);
        return held;
    }

    /** Dónde está la tecla con el dedo: 0 izquierda, 1 arriba, 2 derecha y 3 abajo. */
    public int edge(int side) {
        if (held < 0 || held >= keys.size()) return 0;
        Key k = keys.get(held);
        return side == 0 ? (int) k.left : side == 1 ? (int) k.top
            : side == 2 ? (int) Math.ceil(k.right) : (int) Math.ceil(k.bottom);
    }

    /** Solo la tecla con el dedo, más clara, en un lienzo de su tamaño. */
    public void drawHeld(Canvas canvas) {
        if (held >= 0 && held < keys.size()) paint(canvas, keys.get(held), edge(0), edge(1), HELD);
    }

    /** Los dibujos de las teclas sin letra. */
    private void sign(Canvas canvas, int code, float cx, float cy) {
        Path p = new Path();
        float u = dp;
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(2 * u);
        if (code == SHIFT) {
            p.moveTo(cx, cy - 8 * u);
            p.lineTo(cx + 8 * u, cy);
            p.lineTo(cx + 4 * u, cy);
            p.lineTo(cx + 4 * u, cy + 7 * u);
            p.lineTo(cx - 4 * u, cy + 7 * u);
            p.lineTo(cx - 4 * u, cy);
            p.lineTo(cx - 8 * u, cy);
            p.close();
            // Rellena: la siguiente letra va en mayúscula.
            if (page == 1) paint.setStyle(Paint.Style.FILL);
        } else if (code == DELETE) {
            p.moveTo(cx - 11 * u, cy);
            p.lineTo(cx - 5 * u, cy - 7 * u);
            p.lineTo(cx + 10 * u, cy - 7 * u);
            p.lineTo(cx + 10 * u, cy + 7 * u);
            p.lineTo(cx - 5 * u, cy + 7 * u);
            p.close();
            p.moveTo(cx - 1 * u, cy - 3 * u);
            p.lineTo(cx + 5 * u, cy + 3 * u);
            p.moveTo(cx + 5 * u, cy - 3 * u);
            p.lineTo(cx - 1 * u, cy + 3 * u);
        } else if (code == HIDE) {
            p.moveTo(cx - 7 * u, cy - 3 * u);
            p.lineTo(cx, cy + 4 * u);
            p.lineTo(cx + 7 * u, cy - 3 * u);
        } else {
            p.moveTo(cx + 9 * u, cy - 6 * u);
            p.lineTo(cx + 9 * u, cy + 1 * u);
            p.lineTo(cx - 8 * u, cy + 1 * u);
            p.moveTo(cx - 3 * u, cy - 4 * u);
            p.lineTo(cx - 8 * u, cy + 1 * u);
            p.lineTo(cx - 3 * u, cy + 6 * u);
        }
        canvas.drawPath(p, paint);
    }
}
