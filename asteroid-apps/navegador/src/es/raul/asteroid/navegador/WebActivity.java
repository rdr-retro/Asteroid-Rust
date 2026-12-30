package es.raul.asteroid.navegador;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Insets;
import android.os.Bundle;
import android.view.Gravity;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.widget.FrameLayout;
import android.widget.TextView;

// Pone la pantalla de Toby nav y lo que necesita del sistema.
public final class WebActivity extends Activity {
    private ScreenView screen;
    private FrameLayout root;
    private String asked = "";

    @Override protected void onCreate(Bundle old) {
        super.onCreate(old);
        asked = address(getIntent());
        root = new FrameLayout(this);
        root.setBackgroundColor(Color.rgb(0xf3, 0xf6, 0xfb));
        screen = new ScreenView(this);
        root.addView(screen, new FrameLayout.LayoutParams(-1, -1));
        getWindow().setDecorFitsSystemWindows(false);
        getWindow().setNavigationBarColor(Color.TRANSPARENT);
        getWindow().setStatusBarColor(Color.TRANSPARENT);
        // La página termina donde empiezan las barras y el teclado.
        root.setOnApplyWindowInsetsListener((v, in) -> {
            Insets i = in.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            v.setPadding(i.left, i.top, i.right, i.bottom);
            return WindowInsets.CONSUMED;
        });
        setContentView(root);
        int light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
        if (getWindow().getInsetsController() != null) getWindow().getInsetsController().setSystemBarsAppearance(light, light);
    }

    // Solo direcciones de la web: otra app no puede abrir nada más.
    private static String address(Intent i) {
        String u = i == null || !Intent.ACTION_VIEW.equals(i.getAction()) ? null : i.getDataString();
        return u != null && (u.startsWith("https://") || u.startsWith("http://")) ? u : "";
    }

    String asked() { return asked; }

    void missing() {
        TextView t = new TextView(this);
        t.setText("Esta versión de ASTEROID no lleva el navegador.");
        t.setGravity(Gravity.CENTER);
        root.addView(t, new FrameLayout.LayoutParams(-1, -1));
    }

    void look(int state) {
        if ((state & 4) != 0) getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("Toby", Engine.copied()));
        if ((state & 8) != 0) finish();
    }

    @Override protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        String url = address(i);
        if (!url.isEmpty()) { asked = url; screen.open(url); }
    }

    @Override protected void onResume() { super.onResume(); screen.show(true); }
    @Override protected void onPause() { super.onPause(); screen.show(false); }

    @Override public void onBackPressed() {
        if ((Engine.state() & 2) != 0) Engine.back(); else super.onBackPressed();
    }
}
