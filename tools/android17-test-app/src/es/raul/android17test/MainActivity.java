package es.raul.android17test;
import android.app.Activity;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.widget.TextView;
// App de prueba hecha por Muse para medir Android 17/API 37. No es app real de terceros.
public class MainActivity extends Activity {
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        TextView t = new TextView(this);
        t.setText("Android 17 test\nAPI " + Build.VERSION.SDK_INT + "\nRelease " + Build.VERSION.RELEASE + "\nCodename " + Build.VERSION.CODENAME);
        t.setTextSize(32); t.setTextColor(Color.WHITE); t.setBackgroundColor(Color.rgb(20,60,120)); t.setPadding(48,48,48,48);
        setContentView(t);
    }
}
