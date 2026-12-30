package es.raul.asteroid.navegador;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.MotionEvent;
import android.view.View;

// Enseña lo que pinta Toby y le cuenta lo que hacen los dedos.
final class ScreenView extends View implements Runnable {
    private static final int HOLD = 450;
    private final float density;
    private Bitmap picture;
    private boolean started, visible, late;
    private float downX, downY, lastY, speed;
    private long lastTime, downTime;
    // 0: aún no se sabe; 1: desplazando; 2: eligiendo texto; 3: suelto y deslizando.
    private int mode;
    private boolean down;

    ScreenView(Context c) {
        super(c);
        density = getResources().getDisplayMetrics().density;
        setFocusable(true);
        setFocusableInTouchMode(true);
    }

    void show(boolean on) {
        visible = on;
        if (started) Engine.shown(on);
        if (on && !late) { late = true; postDelayed(this, 16); }
    }

    void open(String url) { if (started) Engine.start(this, url, getWidth(), getHeight(), density); }

    @Override protected void onSizeChanged(int w, int h, int oldW, int oldH) {
        super.onSizeChanged(w, h, oldW, oldH);
        if (w <= 0 || h <= 0) return;
        picture = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        if (started) { Engine.resize(w, h, density); return; }
        WebActivity a = (WebActivity) getContext();
        started = Engine.start(this, a.asked(), w, h, density);
        if (started) Engine.shown(true); else a.missing();
    }

    // Cada imagen: qué hay de nuevo, y seguir deslizando si el dedo iba deprisa.
    @Override public void run() {
        late = false;
        if (!visible) return;
        if (started) {
            long now = System.currentTimeMillis();
            if (down && mode == 0 && now - downTime > HOLD) {
                mode = 2;
                Engine.touch(1, downX, downY);
            }
            if (mode == 3) {
                float dt = Math.min(50, now - lastTime);
                lastTime = now;
                Engine.touch(3, 0, speed * dt);
                speed *= (float) Math.exp(-dt / 325f);
                if (Math.abs(speed) < 0.03f) mode = 0;
            }
            if (picture != null && Engine.frame(picture)) invalidate();
            ((WebActivity) getContext()).look(Engine.state());
        }
        late = true;
        postDelayed(this, 16);
    }

    @Override protected void onDraw(Canvas c) { if (picture != null) c.drawBitmap(picture, 0, 0, null); }

    @Override public boolean onTouchEvent(MotionEvent e) {
        if (!started) return true;
        float x = e.getX(), y = e.getY();
        long now = System.currentTimeMillis();
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                // Tocar mientras se desliza solo lo para, no pulsa.
                mode = mode == 3 ? 1 : 0;
                down = true;
                downX = x; downY = lastY = y;
                downTime = lastTime = now;
                speed = 0;
                Engine.touch(0, x, y);
                break;
            case MotionEvent.ACTION_MOVE:
                if (mode == 0 && Math.hypot(x - downX, y - downY) > 8 * density) { mode = 1; lastY = y; lastTime = now; }
                if (mode == 1 && y != lastY) {
                    Engine.touch(3, 0, y - lastY);
                    float dt = Math.max(1, now - lastTime);
                    speed = speed * 0.4f + (y - lastY) / dt * 0.6f;
                    lastY = y;
                    lastTime = now;
                }
                if (mode == 2) Engine.touch(0, x, y);
                break;
            case MotionEvent.ACTION_UP:
                down = false;
                if (mode == 0) {
                    Engine.touch(1, downX, downY);
                    Engine.touch(2, downX, downY);
                } else if (mode == 2) {
                    Engine.touch(2, x, y);
                    mode = 0;
                } else {
                    mode = Math.abs(speed) > 0.25f && now - lastTime < 90 ? 3 : 0;
                    lastTime = now;
                }
                break;
            case MotionEvent.ACTION_CANCEL:
                if (mode == 2) Engine.touch(2, x, y);
                down = false;
                mode = 0;
                break;
        }
        return true;
    }
}
