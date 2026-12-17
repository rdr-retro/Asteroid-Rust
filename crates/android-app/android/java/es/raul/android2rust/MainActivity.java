package es.raul.android2rust;

import android.app.NativeActivity;

/**
 * Real Java host activity. NativeActivity loads the Rust library named
 * by the android.app.lib_name meta-data (android2_app), which boots the
 * Android 2 port. Keeping a real classes.dex in the APK avoids the
 * native-only package shape that some OEM installers reject.
 */
public class MainActivity extends NativeActivity {
}
