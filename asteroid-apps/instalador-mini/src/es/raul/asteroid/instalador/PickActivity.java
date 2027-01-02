package es.raul.asteroid.instalador;

import android.app.AlertDialog;
import android.app.ListActivity;
import android.app.ProgressDialog;
import android.content.DialogInterface;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.text.InputType;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.EditText;
import android.widget.ListView;
import android.widget.TextView;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

/** Elige un APK del teléfono o de Internet; lo instala el instalador de Samsung. */
public class PickActivity extends ListActivity {
    /** Filas de arriba: la web y volver a buscar. */
    private static final int WEB = 0, AGAIN = 1, FILES = 2;
    private static final int DEEP = 8, MOST = 500;

    private final Handler main = new Handler();
    private final List<File> found = new ArrayList<File>();
    private final Rows rows = new Rows();
    private boolean searching;
    /** La descarga en marcha; otra, o cancelarla, la deja sin efecto. */
    private volatile int turn;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        setTitle(R.string.title);
        setListAdapter(rows);
    }

    /** También al volver del instalador o de una descarga. */
    @Override
    protected void onResume() {
        super.onResume();
        search();
    }

    private void search() {
        if (searching) return;
        searching = true;
        rows.notifyDataSetChanged();
        new Thread() {
            @Override
            public void run() {
                final List<File> all = new ArrayList<File>();
                collect(Environment.getExternalStorageDirectory(), DEEP, all);
                collect(new File("/external_sd"), DEEP, all);
                Collections.sort(all, new Comparator<File>() {
                    public int compare(File a, File b) { return a.getName().compareToIgnoreCase(b.getName()); }
                });
                main.post(new Runnable() {
                    public void run() {
                        searching = false;
                        found.clear();
                        found.addAll(all);
                        rows.notifyDataSetChanged();
                    }
                });
            }
        }.start();
    }

    private static void collect(File dir, int deep, List<File> out) {
        File[] all = dir.listFiles();
        if (all == null) return;
        for (File f : all) {
            if (out.size() >= MOST) return;
            if (f.getName().startsWith(".")) continue;
            if (f.isDirectory()) {
                if (deep > 0) collect(f, deep - 1, out);
            } else if (f.getName().toLowerCase().endsWith(".apk")) {
                out.add(f);
            }
        }
    }

    @Override
    protected void onListItemClick(ListView list, View row, int at, long id) {
        if (at == WEB) ask("http://");
        else if (at == AGAIN) search();
        else if (at - FILES < found.size()) install(found.get(at - FILES));
    }

    private void install(File apk) {
        Intent go = new Intent(Intent.ACTION_VIEW);
        go.setDataAndType(Uri.fromFile(apk), "application/vnd.android.package-archive");
        try {
            startActivity(go);
        } catch (RuntimeException e) {
            tell(getString(R.string.no_installer));
        }
    }

    private void tell(String text) {
        new AlertDialog.Builder(this).setTitle(R.string.app_name).setMessage(text).setPositiveButton(android.R.string.ok, null).show();
    }

    // ---- Desde Internet ----

    private void ask(String before) {
        final EditText address = new EditText(this);
        address.setSingleLine(true);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        address.setText(before);
        address.setSelection(before.length());
        new AlertDialog.Builder(this).setTitle(R.string.address).setView(address)
            .setPositiveButton(R.string.download, new DialogInterface.OnClickListener() {
                public void onClick(DialogInterface d, int which) { download(address.getText().toString().trim()); }
            })
            .setNegativeButton(R.string.cancel, null).show();
    }

    private void download(final String text) {
        final URL url;
        try {
            url = new URL(text.indexOf("://") < 0 ? "http://" + text : text);
        } catch (IOException e) {
            tell(getString(R.string.bad_address));
            return;
        }
        if (url.getHost() == null || url.getHost().length() == 0 || !url.getProtocol().startsWith("http")) {
            tell(getString(R.string.bad_address));
            return;
        }
        final int mine = ++turn;
        final ProgressDialog wait = new ProgressDialog(this);
        wait.setMessage(getString(R.string.downloading));
        wait.setOnCancelListener(new DialogInterface.OnCancelListener() {
            public void onCancel(DialogInterface d) { turn++; }
        });
        wait.show();
        new Thread() {
            @Override
            public void run() {
                String wrong = null;
                File apk = null;
                try {
                    apk = fetch(url, mine, wait);
                    if (apk != null && !isZip(apk)) {
                        apk.delete();
                        wrong = getString(R.string.not_apk);
                    }
                } catch (Exception e) {
                    wrong = getString(R.string.failed, e.getMessage() == null ? e.toString() : e.getMessage());
                }
                final String problem = wrong;
                final File ready = apk;
                main.post(new Runnable() {
                    public void run() {
                        if (mine != turn || isFinishing()) return;
                        wait.dismiss();
                        if (problem != null) tell(problem);
                        else if (ready != null) install(ready);
                    }
                });
            }
        }.start();
    }

    /** Nulo si se ha cancelado. */
    private File fetch(URL from, final int mine, final ProgressDialog wait) throws IOException {
        URL url = from;
        HttpURLConnection c = null;
        // De http a https no salta solo.
        for (int hops = 0; ; hops++) {
            c = (HttpURLConnection) url.openConnection();
            c.setConnectTimeout(20000);
            c.setReadTimeout(30000);
            int code = c.getResponseCode();
            String next = c.getHeaderField("Location");
            if (code / 100 == 3 && next != null && hops < 8) {
                c.disconnect();
                url = new URL(url, next);
                continue;
            }
            if (code != 200) throw new IOException("HTTP " + code);
            break;
        }
        File dir = new File(Environment.getExternalStorageDirectory(), "Download");
        dir.mkdirs();
        File part = new File(dir, name(from) + ".parte"), apk = new File(dir, name(from));
        int total = c.getContentLength();
        InputStream in = c.getInputStream();
        FileOutputStream out = new FileOutputStream(part);
        try {
            byte[] piece = new byte[32768];
            long done = 0, told = 0;
            for (int n; (n = in.read(piece)) > 0; ) {
                if (mine != turn) { part.delete(); return null; }
                out.write(piece, 0, n);
                done += n;
                if (done - told < 262144) continue;
                told = done;
                final String how = total > 0 ? (done * 100 / total) + " %" : size(done);
                main.post(new Runnable() {
                    public void run() { if (mine == turn) wait.setMessage(getString(R.string.downloaded, how)); }
                });
            }
        } finally {
            out.close();
            in.close();
            c.disconnect();
        }
        apk.delete();
        if (!part.renameTo(apk)) throw new IOException(apk.getPath());
        return apk;
    }

    /** El nombre del archivo, sin nada que pueda salir de la carpeta. */
    private static String name(URL url) {
        String n = Uri.decode(url.getPath());
        n = n.substring(n.lastIndexOf('/') + 1).replaceAll("[^A-Za-z0-9 ._()-]", "_");
        while (n.startsWith(".")) n = n.substring(1);
        if (n.length() == 0) n = "aplicacion";
        if (n.length() > 80) n = n.substring(n.length() - 80);
        return n.toLowerCase().endsWith(".apk") ? n : n + ".apk";
    }

    private static boolean isZip(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        try { return in.read() == 'P' && in.read() == 'K'; } finally { in.close(); }
    }

    private static String size(long bytes) {
        long tenths = bytes * 10 / 1048576;
        return tenths < 1 ? (bytes / 1024) + " KB" : (tenths / 10) + "," + (tenths % 10) + " MB";
    }

    // ---- Lista ----

    private class Rows extends BaseAdapter {
        public int getCount() { return FILES + found.size(); }
        public Object getItem(int at) { return at < FILES ? null : found.get(at - FILES); }
        public long getItemId(int at) { return at; }

        public View getView(int at, View old, ViewGroup parent) {
            View row = old != null ? old : getLayoutInflater().inflate(android.R.layout.simple_list_item_2, parent, false);
            String big, small;
            if (at == WEB) {
                big = getString(R.string.from_web);
                small = getString(R.string.from_web_hint);
            } else if (at == AGAIN) {
                big = getString(R.string.again);
                small = searching ? getString(R.string.searching)
                    : found.isEmpty() ? getString(R.string.none) : getString(R.string.found, found.size());
            } else {
                File f = found.get(at - FILES);
                big = f.getName();
                small = size(f.length()) + "  ·  " + f.getParentFile().getName();
            }
            ((TextView) row.findViewById(android.R.id.text1)).setText(big);
            ((TextView) row.findViewById(android.R.id.text2)).setText(small);
            return row;
        }
    }
}
