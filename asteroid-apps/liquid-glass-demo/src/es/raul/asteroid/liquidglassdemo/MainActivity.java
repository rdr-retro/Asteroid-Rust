package es.raul.asteroid.liquidglassdemo;

import android.app.Activity;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.os.Bundle;
import android.text.Layout;
import android.text.StaticLayout;
import android.text.TextPaint;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.TextView;

/**
 * Demo hecha por Muse. La app NO lleva Liquid Glass dentro: solo lo pide.
 *
 * - En Asteroid, el sistema anuncia la feature
 *   {@code es.raul.asteroid.liquid_glass}; la app marca cada elemento con
 *   {@code setTag("asteroid:liquid-glass;...")} y el compositor del
 *   sistema lo rellena con su material (refracción, lupa, RGB puro).
 *   Galería de tipos: botón normal, el mismo botón con desenfoque
 *   gaussiano ligero por encima ({@code blur=2}, sin perder el glass),
 *   prominente con tinte, píldora de navegación, segmentado, circular
 *   de icono e interruptor.
 * - En Android normal (Xperia) la feature no existe y la misma app cae a
 *   Material Design: los mismos tipos dibujados en Material, sin cristal.
 */
public class MainActivity extends Activity {
    static final String FEATURE = "es.raul.asteroid.liquid_glass";

    // Geometría de la galería en dp (x, y, ancho, alto), compartida por
    // el cristal de Asteroid y el fallback Material.
    static final float[][] BOXES = {
        {22, 114, 150, 46},   // botón normal
        {188, 114, 150, 46},  // mismo botón + blur ligero
        {22, 186, 200, 46},   // prominente con tinte
        {22, 258, 316, 48},   // píldora de navegación
        {22, 332, 316, 46},   // segmentado
        {22, 404, 56, 56},    // circular de icono
        {150, 412, 72, 40},   // interruptor (pista)
        {184, 415, 34, 34},   // interruptor (bola)
    };
    static final String[] TAGS = {
        "asteroid:liquid-glass;interactive=1",
        "asteroid:liquid-glass;interactive=1;blur=2",
        "asteroid:liquid-glass;interactive=1;tint=0xcc3366ff",
        "asteroid:liquid-glass;interactive=1",
        "asteroid:liquid-glass;shape=rounded;radius=14;interactive=1",
        "asteroid:liquid-glass;interactive=1",
        "asteroid:liquid-glass;tint=0x9933cc66",
        "asteroid:liquid-glass;interactive=1",
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        boolean asteroidGlass = getPackageManager().hasSystemFeature(FEATURE);
        float density = getResources().getDisplayMetrics().density;

        FrameLayout root = new FrameLayout(this);
        root.addView(new DemoView(this, asteroidGlass),
                new FrameLayout.LayoutParams(
                        FrameLayout.LayoutParams.MATCH_PARENT,
                        FrameLayout.LayoutParams.MATCH_PARENT));

        String[] labels = {
            "Botón normal",
            asteroidGlass ? "Mismo botón + blur ligero" : "Mismo botón (Material)",
            "Prominente con tinte",
            "Píldora de navegación",
            "Segmentado",
            "Circular",
            "Interruptor",
        };
        float[][] labelPos = {
            {22, 94}, {188, 94}, {22, 166}, {22, 238},
            {22, 312}, {22, 384}, {150, 384},
        };
        for (int i = 0; i < labels.length; i++) {
            TextView label = new TextView(this);
            label.setText(labels[i]);
            label.setTextSize(13);
            label.setTextColor(Color.rgb(60, 60, 60));
            label.setBackgroundColor(Color.argb(205, 247, 247, 245));
            FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                    (int) (170 * density), (int) (20 * density));
            lp.leftMargin = (int) (labelPos[i][0] * density);
            lp.topMargin = (int) (labelPos[i][1] * density);
            root.addView(label, lp);
        }

        if (asteroidGlass) {
            // Cada elemento: una View transparente marcada. Asteroid la
            // compone; las etiquetas van como hermanas fuera del cristal
            // (lo de dentro quedaría bajo la lente).
            for (int i = 0; i < BOXES.length; i++) {
                View glass = new View(this);
                glass.setTag(TAGS[i]);
                FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                        (int) (BOXES[i][2] * density), (int) (BOXES[i][3] * density));
                lp.leftMargin = (int) (BOXES[i][0] * density);
                lp.topMargin = (int) (BOXES[i][1] * density);
                root.addView(glass, lp);
            }
        }
        setContentView(root);
    }

    static class DemoView extends View {
        private final boolean asteroidGlass;
        private final TextPaint text = new TextPaint(Paint.ANTI_ALIAS_FLAG);
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

        DemoView(Context context, boolean asteroidGlass) {
            super(context);
            this.asteroidGlass = asteroidGlass;
            text.setColor(Color.rgb(26, 26, 26));
        }

        private RectF box(float density, int i) {
            float[] b = BOXES[i];
            return new RectF(b[0] * density, b[1] * density,
                    (b[0] + b[2]) * density, (b[1] + b[3]) * density);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            float density = getResources().getDisplayMetrics().density;
            canvas.drawColor(Color.rgb(247, 247, 245));
            float margin = 22 * density;

            text.setTextSize(28 * density);
            text.setFakeBoldText(true);
            canvas.drawText("Lorem ipsum", margin, 42 * density, text);
            text.setFakeBoldText(false);
            text.setTextSize(14 * density);
            text.setColor(Color.rgb(85, 85, 85));
            canvas.drawText(asteroidGlass
                    ? "Tipos de botón Liquid Glass (lo pone Asteroid)"
                    : "Material Design (sin Liquid Glass en este sistema)",
                    margin, 66 * density, text);
            text.setColor(Color.rgb(26, 26, 26));

            // Mucho Lorem ipsum llenando la pantalla, también bajo el cristal.
            StringBuilder lorem = new StringBuilder();
            String paragraph = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, "
                    + "sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. "
                    + "Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris "
                    + "nisi ut aliquip ex ea commodo consequat. Duis aute irure dolor in "
                    + "reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla "
                    + "pariatur. ";
            for (int i = 0; i < 8; i++) {
                lorem.append(paragraph);
            }
            text.setTextSize(16 * density);
            StaticLayout layout = StaticLayout.Builder
                    .obtain(lorem, 0, lorem.length(), text,
                            (int) (getWidth() - margin * 2))
                    .setLineSpacing(0, 1.35f)
                    .build();
            canvas.save();
            canvas.translate(margin, 80 * density);
            layout.draw(canvas);
            canvas.restore();

            if (asteroidGlass) {
                drawUnderGlass(canvas, density);
            } else {
                drawMaterial(canvas, density);
            }

            paint.setStyle(Paint.Style.FILL);
            paint.setColor(Color.rgb(247, 247, 245));
            canvas.drawRect(0, getHeight() - 34 * density, getWidth(), getHeight(), paint);
            text.setTextSize(13 * density);
            text.setColor(Color.rgb(51, 51, 51));
            canvas.drawText("Demo hecha por Muse", margin, getHeight() - 14 * density, text);
        }

        /** Detalles bajo el cristal: puntos de navegación, divisores del
         *  segmentado e icono del circular. La lente los refracta. */
        private void drawUnderGlass(Canvas canvas, float density) {
            paint.setStyle(Paint.Style.FILL);
            RectF nav = box(density, 3);
            paint.setColor(Color.rgb(40, 40, 40));
            for (int i = 0; i < 3; i++) {
                float cx = nav.left + nav.width() * (0.25f + 0.25f * i);
                canvas.drawCircle(cx, nav.centerY(), 5 * density, paint);
            }
            RectF seg = box(density, 4);
            paint.setColor(Color.argb(60, 51, 102, 255));
            RectF selected = new RectF(seg.left + 4 * density, seg.top + 4 * density,
                    seg.left + seg.width() / 3 - 2 * density, seg.bottom - 4 * density);
            canvas.drawRoundRect(selected, 10 * density, 10 * density, paint);
            paint.setColor(Color.rgb(90, 90, 90));
            for (int i = 1; i < 3; i++) {
                float x = seg.left + seg.width() * i / 3;
                canvas.drawRect(x - density, seg.top + 10 * density,
                        x + density, seg.bottom - 10 * density, paint);
            }
            RectF circle = box(density, 5);
            paint.setColor(Color.rgb(40, 40, 40));
            canvas.drawRect(circle.centerX() - 2 * density, circle.centerY() - 10 * density,
                    circle.centerX() + 2 * density, circle.centerY() + 10 * density, paint);
            canvas.drawRect(circle.centerX() - 10 * density, circle.centerY() - 2 * density,
                    circle.centerX() + 10 * density, circle.centerY() + 2 * density, paint);
        }

        /** Fallback Material Design: los mismos tipos sin cristal. */
        private void drawMaterial(Canvas canvas, float density) {
            paint.setStyle(Paint.Style.FILL);
            int purple = Color.rgb(103, 80, 164);
            // Botón normal y el mismo botón: rellenos Material.
            for (int i = 0; i < 2; i++) {
                RectF b = box(density, i);
                paint.setShadowLayer(6 * density, 0, 2 * density, Color.argb(70, 0, 0, 0));
                paint.setColor(purple);
                canvas.drawRoundRect(b, b.height() / 2, b.height() / 2, paint);
                paint.clearShadowLayer();
            }
            // Prominente: relleno más intenso.
            RectF prom = box(density, 2);
            paint.setColor(Color.rgb(51, 102, 255));
            canvas.drawRoundRect(prom, prom.height() / 2, prom.height() / 2, paint);
            // Píldora de navegación Material: barra tonal con puntos.
            RectF nav = box(density, 3);
            paint.setColor(Color.rgb(232, 222, 248));
            canvas.drawRoundRect(nav, nav.height() / 2, nav.height() / 2, paint);
            paint.setColor(Color.rgb(40, 40, 40));
            for (int i = 0; i < 3; i++) {
                float cx = nav.left + nav.width() * (0.25f + 0.25f * i);
                canvas.drawCircle(cx, nav.centerY(), 5 * density, paint);
            }
            // Segmentado Material: contorno y segmento elegido relleno.
            RectF seg = box(density, 4);
            paint.setColor(Color.WHITE);
            canvas.drawRoundRect(seg, 14 * density, 14 * density, paint);
            paint.setColor(Color.argb(90, 103, 80, 164));
            RectF selected = new RectF(seg.left + 4 * density, seg.top + 4 * density,
                    seg.left + seg.width() / 3 - 2 * density, seg.bottom - 4 * density);
            canvas.drawRoundRect(selected, 10 * density, 10 * density, paint);
            // Circular de icono Material.
            RectF circle = box(density, 5);
            paint.setColor(purple);
            canvas.drawCircle(circle.centerX(), circle.centerY(),
                    circle.width() / 2, paint);
            paint.setColor(Color.WHITE);
            canvas.drawRect(circle.centerX() - 2 * density, circle.centerY() - 10 * density,
                    circle.centerX() + 2 * density, circle.centerY() + 10 * density, paint);
            canvas.drawRect(circle.centerX() - 10 * density, circle.centerY() - 2 * density,
                    circle.centerX() + 10 * density, circle.centerY() + 2 * density, paint);
            // Interruptor Material: pista verde y bola blanca.
            RectF track = box(density, 6);
            paint.setColor(Color.rgb(51, 204, 102));
            canvas.drawRoundRect(track, track.height() / 2, track.height() / 2, paint);
            RectF knob = box(density, 7);
            paint.setColor(Color.WHITE);
            canvas.drawCircle(knob.centerX(), knob.centerY(), knob.width() / 2, paint);
        }
    }
}
