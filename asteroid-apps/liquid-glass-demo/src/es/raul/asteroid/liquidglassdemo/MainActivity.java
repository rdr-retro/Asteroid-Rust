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
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.TextView;

/**
 * Demo hecha por Muse. La app NO lleva Liquid Glass dentro: solo lo pide.
 *
 * - En Asteroid, el sistema anuncia la feature
 *   {@code es.raul.asteroid.liquid_glass}; la app marca la gota con
 *   {@code setTag("asteroid:liquid-glass;interactive=1")} y el compositor
 *   del sistema la rellena con su material (refracción, lupa, RGB puro).
 * - En Android normal (Xperia) la feature no existe y la misma app cae a
 *   Material Design: tarjeta y botón Material, sin cristal.
 */
public class MainActivity extends Activity {
    static final String FEATURE = "es.raul.asteroid.liquid_glass";
    static final String GLASS_TAG = "asteroid:liquid-glass;interactive=1";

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

        if (asteroidGlass) {
            // La gota: una View transparente marcada. Asteroid la compone.
            View drop = new View(this);
            drop.setTag(GLASS_TAG);
            FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                    (int) (getResources().getDisplayMetrics().widthPixels * 0.80f),
                    (int) (150 * density));
            lp.gravity = Gravity.CENTER_HORIZONTAL;
            lp.topMargin = (int) (getResources().getDisplayMetrics().heightPixels * 0.37f);
            root.addView(drop, lp);

            // Etiqueta como hermana encima: el contenido dentro de la
            // vista marcada quedaría bajo el cristal.
            TextView label = new TextView(this);
            label.setText("gota Liquid Glass (sistema)");
            label.setTextSize(14);
            label.setTextColor(Color.rgb(85, 85, 85));
            label.setGravity(Gravity.CENTER);
            FrameLayout.LayoutParams llp = new FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT, (int) (24 * density));
            llp.topMargin = lp.topMargin - (int) (28 * density);
            root.addView(label, llp);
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

        @Override
        protected void onDraw(Canvas canvas) {
            float density = getResources().getDisplayMetrics().density;
            canvas.drawColor(Color.rgb(247, 247, 245));
            float margin = 22 * density;

            text.setTextSize(30 * density);
            text.setFakeBoldText(true);
            canvas.drawText("Lorem ipsum", margin, 48 * density, text);
            text.setFakeBoldText(false);
            text.setTextSize(15 * density);
            text.setColor(Color.rgb(85, 85, 85));
            canvas.drawText(asteroidGlass
                    ? "Liquid Glass de Asteroid (lo pone el sistema)"
                    : "Material Design (sin Liquid Glass en este sistema)",
                    margin, 72 * density, text);
            text.setColor(Color.rgb(26, 26, 26));

            // Mucho Lorem ipsum llenando la pantalla, también bajo la gota.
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
            canvas.translate(margin, 92 * density);
            layout.draw(canvas);
            canvas.restore();

            if (!asteroidGlass) {
                // Fallback Material Design: tarjeta elevada y botón relleno.
                float w = getWidth();
                float h = getHeight();
                RectF drop = new RectF(w * 0.10f, h * 0.37f, w * 0.90f, h * 0.37f + 150 * density);
                paint.setStyle(Paint.Style.FILL);
                paint.setShadowLayer(8 * density, 0, 3 * density, Color.argb(70, 0, 0, 0));
                paint.setColor(Color.WHITE);
                canvas.drawRoundRect(drop, 16 * density, 16 * density, paint);
                paint.clearShadowLayer();
                text.setTextSize(16 * density);
                text.setColor(Color.rgb(26, 26, 26));
                canvas.drawText("Tarjeta Material", drop.left + 20 * density,
                        drop.top + 36 * density, text);
                RectF button = new RectF(drop.left + 20 * density, drop.bottom - 56 * density,
                        drop.left + 150 * density, drop.bottom - 16 * density);
                paint.setColor(Color.rgb(103, 80, 164));
                canvas.drawRoundRect(button, button.height() / 2, button.height() / 2, paint);
                text.setColor(Color.WHITE);
                canvas.drawText("Botón", button.left + 38 * density,
                        button.centerY() + 6 * density, text);
            }

            paint.setStyle(Paint.Style.FILL);
            paint.setColor(Color.rgb(247, 247, 245));
            canvas.drawRect(0, getHeight() - 34 * density, getWidth(), getHeight(), paint);
            text.setTextSize(13 * density);
            text.setColor(Color.rgb(51, 51, 51));
            canvas.drawText("Demo hecha por Muse", margin, getHeight() - 14 * density, text);
        }
    }
}
