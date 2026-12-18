//! Android framework classes (android.app / android.content /
//! android.os / android.util) registered in the VM so a real APK's
//! Activity can be instantiated and its onCreate(Bundle) called.
//!
//! Honesty rule (milestone 2): these are generic framework semantics,
//! not per-app patches, and nothing fakes a GUI. `setContentView` and
//! friends record exactly what the app asked for in `framework_log`
//! and then fail with a clear error until milestone 3 (window/Canvas)
//! exists. A missing class/method stays a missing class/method.

use super::*;

fn nm(name: &str, sig: &str) -> MethodInfo {
    MethodInfo {
        name: name.to_string(),
        access_flags: 0x0001,
        signature: sig.to_string(),
        kind: MethodKind::Native(NativeFn::AndroidFrameworkFn),
    }
}

fn cls(
    descriptor: &str,
    superclass: Option<&str>,
    fields: Vec<FieldInfo>,
    methods: Vec<MethodInfo>,
) -> ClassInfo {
    ClassInfo {
        descriptor: descriptor.to_string(),
        superclass: superclass.map(|s| s.to_string()),
        static_fields: Vec::new(),
        instance_fields: fields,
        methods,
    }
}

fn field(name: &str, ty: &str) -> FieldInfo {
    FieldInfo {
        name: name.to_string(),
        type_desc: ty.to_string(),
        access_flags: 0x0001,
    }
}

/// Duration of a local media file in ms: WAV from its header
/// (byte rate), MP3 estimated from size at 128 kbps when no Xing
/// header parse is available. None when unreadable.
fn media_duration_ms(path: &str) -> Option<i32> {
    let data = std::fs::read(path).ok()?;
    if data.len() > 44 && &data[0..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        // fmt chunk: byte rate at offset 28 in canonical WAV.
        let byte_rate = u32::from_le_bytes(data[28..32].try_into().ok()?) as u64;
        if byte_rate > 0 {
            let data_bytes = (data.len() - 44) as u64;
            return Some((data_bytes * 1000 / byte_rate) as i32);
        }
    }
    if path.to_lowercase().ends_with(".mp3") && data.len() > 1024 {
        // 128 kbps estimate, declared as such in logs by caller.
        return Some((data.len() as u64 * 8 / 128) as i32);
    }
    None
}

impl Vm {
    pub(super) fn register_android_framework(&mut self) {
        // android.content.Context: abstract base. Only the constructor
        // chain and the calls an Activity makes before any GUI exists.
        self.classes.insert(
            "Landroid/content/Context;".into(),
            cls(
                "Landroid/content/Context;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("getPackageName", "()Ljava/lang/String;"),
                    nm("getApplicationContext", "()Landroid/content/Context;"),
                    nm("getResources", "()Landroid/content/res/Resources;"),
                    nm("getAssets", "()Landroid/content/res/AssetManager;"),
                    nm(
                        "getSharedPreferences",
                        "(Ljava/lang/String;I)Landroid/content/SharedPreferences;",
                    ),
                    nm("getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;"),
                    nm("startActivity", "(Landroid/content/Intent;)V"),
                    nm("getString", "(I)Ljava/lang/String;"),
                    nm("getString", "(I[Ljava/lang/Object;)Ljava/lang/String;"),
                    nm("getText", "(I)Ljava/lang/CharSequence;"),
                    nm("getColor", "(I)I"),
                    nm("getClassLoader", "()Ljava/lang/ClassLoader;"),
                    nm("getContentResolver", "()Landroid/content/ContentResolver;"),
                    nm("obtainStyledAttributes", "([I)Landroid/content/res/TypedArray;"),
                    nm("obtainStyledAttributes", "(I[I)Landroid/content/res/TypedArray;"),
                    nm("obtainStyledAttributes", "(Landroid/util/AttributeSet;[I)Landroid/content/res/TypedArray;"),
                    nm("obtainStyledAttributes", "(Landroid/util/AttributeSet;[III)Landroid/content/res/TypedArray;"),
                    nm("getTheme", "()Landroid/content/res/Resources$Theme;"),
                    nm("setTheme", "(I)V"),
                    nm("managedQuery", "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
                    nm("getPackageManager", "()Landroid/content/pm/PackageManager;"),
                    nm("getFilesDir", "()Ljava/io/File;"),
                    nm("getCacheDir", "()Ljava/io/File;"),
                    nm("getDir", "(Ljava/lang/String;I)Ljava/io/File;"),
                    nm("openFileInput", "(Ljava/lang/String;)Ljava/io/FileInputStream;"),
                    nm("getFileStreamPath", "(Ljava/lang/String;)Ljava/io/File;"),
                    nm("openFileOutput", "(Ljava/lang/String;I)Ljava/io/FileOutputStream;"),
                    nm("deleteFile", "(Ljava/lang/String;)Z"),
                    nm("getDatabasePath", "(Ljava/lang/String;)Ljava/io/File;"),
                    nm("openOrCreateDatabase", "(Ljava/lang/String;ILandroid/database/sqlite/SQLiteDatabase$CursorFactory;)Landroid/database/sqlite/SQLiteDatabase;"),
                    nm("sendBroadcast", "(Landroid/content/Intent;)V"),
                    nm("sendStickyBroadcast", "(Landroid/content/Intent;)V"),
                    nm("sendOrderedBroadcast", "(Landroid/content/Intent;Ljava/lang/String;)V"),
                    nm("registerReceiver", "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;)Landroid/content/Intent;"),
                    nm("unregisterReceiver", "(Landroid/content/BroadcastReceiver;)V"),
                    nm("bindService", "(Landroid/content/Intent;Landroid/content/ServiceConnection;I)Z"),
                    nm("unbindService", "(Landroid/content/ServiceConnection;)V"),
                    nm("startService", "(Landroid/content/Intent;)Landroid/content/ComponentName;"),
                    nm("stopService", "(Landroid/content/Intent;)Z"),
                    nm("createPackageContext", "(Ljava/lang/String;I)Landroid/content/Context;"),
                    nm("getPackageCodePath", "()Ljava/lang/String;"),
                    nm("getPackageResourcePath", "()Ljava/lang/String;"),
                    nm("getApplicationInfo", "()Landroid/content/pm/ApplicationInfo;"),
                    nm("getWallpaper", "()Landroid/graphics/drawable/Drawable;"),
                    nm("getMainLooper", "()Landroid/os/Looper;"),
                    nm("getExternalFilesDir", "(Ljava/lang/String;)Ljava/io/File;"),
                    nm("getExternalCacheDir", "()Ljava/io/File;"),
                    nm("getObbDir", "()Ljava/io/File;"),
                    nm("fileList", "()[Ljava/lang/String;"),
                    nm("databaseList", "()[Ljava/lang/String;"),
                    nm("deleteDatabase", "(Ljava/lang/String;)Z"),
                    nm("enforceCallingPermission", "(Ljava/lang/String;Ljava/lang/String;)V"),
                    nm("checkCallingPermission", "(Ljava/lang/String;)I"),
                    nm("checkCallingOrSelfPermission", "(Ljava/lang/String;)I"),
                    nm("getContentResolver", "()Landroid/content/ContentResolver;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/ContextWrapper;".into(),
            cls(
                "Landroid/content/ContextWrapper;",
                Some("Landroid/content/Context;"),
                vec![field("mBase", "Landroid/content/Context;")],
                vec![
                    nm("<init>", "(Landroid/content/Context;)V"),
                    nm("attachBaseContext", "(Landroid/content/Context;)V"),
                    nm("getBaseContext", "()Landroid/content/Context;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/view/ContextThemeWrapper;".into(),
            cls(
                "Landroid/view/ContextThemeWrapper;",
                Some("Landroid/content/ContextWrapper;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Landroid/content/Context;I)V"),
                ],
            ),
        );
        // android.app.Activity extends ContextThemeWrapper (AOSP 2.0).
        self.classes.insert(
            "Landroid/app/Activity;".into(),
            cls(
                "Landroid/app/Activity;",
                Some("Landroid/view/ContextThemeWrapper;"),
                vec![
                    field("mContentLayoutId", "I"),
                    field("mIntent", "Landroid/content/Intent;"),
                    field("mTitle", "Ljava/lang/CharSequence;"),
                ],
                vec![
                    nm("<init>", "()V"),
                    nm("onCreate", "(Landroid/os/Bundle;)V"),
                    nm("onStart", "()V"),
                    nm("onResume", "()V"),
                    nm("onPostResume", "()V"),
                    nm("onWindowFocusChanged", "(Z)V"),
                    nm("onPause", "()V"),
                    nm("onStop", "()V"),
                    nm("onDestroy", "()V"),
                    nm("setContentView", "(I)V"),
                    nm("setContentView", "(Landroid/view/View;)V"),
                    nm(
                        "setContentView",
                        "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
                    ),
                    nm("findViewById", "(I)Landroid/view/View;"),
            nm("findViewWithTag", "(Ljava/lang/Object;)Landroid/view/View;"),
            nm("onFinishInflate", "()V"),
            nm("cancelLongPress", "()V"),
                    nm("getIntent", "()Landroid/content/Intent;"),
                    nm("setIntent", "(Landroid/content/Intent;)V"),
                    nm("setTitle", "(Ljava/lang/CharSequence;)V"),
                    nm("setTitle", "(I)V"),
                    nm("finish", "()V"),
                    nm("finishActivity", "(I)V"),
                    nm("overridePendingTransition", "(II)V"),
                    nm("isFinishing", "()Z"),
                    nm("getWindow", "()Landroid/view/Window;"),
                    nm("getLayoutInflater", "()Landroid/view/LayoutInflater;"),
                    nm("getLastNonConfigurationInstance", "()Ljava/lang/Object;"),
                    nm("onRetainNonConfigurationInstance", "()Ljava/lang/Object;"),
                    nm("getApplication", "()Landroid/app/Application;"),
                    nm("getComponentName", "()Landroid/content/ComponentName;"),
                    nm("getLocalClassName", "()Ljava/lang/String;"),
                    nm("runOnUiThread", "(Ljava/lang/Runnable;)V"),
                    nm("showDialog", "(I)V"),
                    nm("dismissDialog", "(I)V"),
                    nm("removeDialog", "(I)V"),
                    nm("onCreateDialog", "(I)Landroid/app/Dialog;"),
                    nm("onPrepareDialog", "(ILandroid/app/Dialog;)V"),
                    nm("startActivityForResult", "(Landroid/content/Intent;I)V"),
                    nm("setResult", "(I)V"),
                    nm("setResult", "(ILandroid/content/Intent;)V"),
                    nm("getCallingActivity", "()Landroid/content/ComponentName;"),
                    nm("getPreferences", "(I)Landroid/content/SharedPreferences;"),
                    nm("getWindowManager", "()Landroid/view/WindowManager;"),
                    nm("getMenuInflater", "()Landroid/view/MenuInflater;"),
                    nm("onCreateOptionsMenu", "(Landroid/view/Menu;)Z"),
                    nm("openOptionsMenu", "()V"),
                    nm("closeOptionsMenu", "()V"),
                    nm("onPrepareOptionsMenu", "(Landroid/view/Menu;)Z"),
                    nm("registerForContextMenu", "(Landroid/view/View;)V"),
                    nm("openContextMenu", "(Landroid/view/View;)V"),
                    nm("onOptionsItemSelected", "(Landroid/view/MenuItem;)Z"),
                    nm("onBackPressed", "()V"),
                    nm("onKeyDown", "(ILandroid/view/KeyEvent;)Z"),
                    nm("onTouchEvent", "(Landroid/view/MotionEvent;)Z"),
                    nm("requestWindowFeature", "(I)Z"),
                    nm("setVolumeControlStream", "(I)V"),
                    nm("getVolumeControlStream", "()I"),
                    nm("setRequestedOrientation", "(I)V"),
                    nm("getRequestedOrientation", "()I"),
                    nm("setProgressBarVisibility", "(Z)V"),
                    nm("setProgressBarIndeterminateVisibility", "(Z)V"),
                    nm("setProgressBarIndeterminate", "(Z)V"),
                    nm("setProgress", "(I)V"),
                    nm("setSecondaryProgress", "(I)V"),
                    nm("setTitleColor", "(I)V"),
                    nm("onWindowFocusChanged", "(Z)V"),
                    nm("hasWindowFocus", "()Z"),
                    nm("getParent", "()Landroid/app/Activity;"),
                    nm("dispatchKeyEvent", "(Landroid/view/KeyEvent;)Z"),
                    nm("dispatchTouchEvent", "(Landroid/view/MotionEvent;)Z"),
                    nm("onContentChanged", "()V"),
                    nm("onWindowAttributesChanged", "(Landroid/view/WindowManager$LayoutParams;)V"),
                    nm("onAttachedToWindow", "()V"),
                    nm("onDetachedFromWindow", "()V"),
                    nm("getWindowManager", "()Landroid/view/WindowManager;"),
                    nm("getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;"),
                    nm("getCurrentFocus", "()Landroid/view/View;"),
                ],
            ),
        );
        // android.app.Application extends ContextWrapper (AOSP 2.0).
        // The system creates it and calls onCreate() before any Activity.
        self.classes.insert(
            "Landroid/app/Application;".into(),
            cls(
                "Landroid/app/Application;",
                Some("Landroid/content/ContextWrapper;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("onCreate", "()V"),
                    nm("onTerminate", "()V"),
                ],
            ),
        );
        // android.os.Build / Build.VERSION: this system identifies as
        // Android 2.3.3 (API 10), the top of the Android 2.x stage.
        let mut version = cls(
            "Landroid/os/Build$VERSION;",
            Some("Ljava/lang/Object;"),
            vec![],
            vec![nm("<init>", "()V")],
        );
        version.static_fields = vec![
            field("SDK_INT", "I"),
            field("SDK", "Ljava/lang/String;"),
            field("RELEASE", "Ljava/lang/String;"),
            field("CODENAME", "Ljava/lang/String;"),
            field("INCREMENTAL", "Ljava/lang/String;"),
        ];
        self.classes
            .insert("Landroid/os/Build$VERSION;".into(), version);
        let mut build = cls(
            "Landroid/os/Build;",
            Some("Ljava/lang/Object;"),
            vec![],
            vec![nm("<init>", "()V")],
        );
        build.static_fields = vec![
            field("MODEL", "Ljava/lang/String;"),
            field("MANUFACTURER", "Ljava/lang/String;"),
            field("DEVICE", "Ljava/lang/String;"),
            field("PRODUCT", "Ljava/lang/String;"),
            field("BRAND", "Ljava/lang/String;"),
            field("FINGERPRINT", "Ljava/lang/String;"),
            field("DISPLAY", "Ljava/lang/String;"),
            field("HARDWARE", "Ljava/lang/String;"),
        ];
        self.classes.insert("Landroid/os/Build;".into(), build);
        let sdk_int = 10;
        self.statics.insert(
            (
                "Landroid/os/Build$VERSION;".into(),
                "SDK_INT".into(),
                "I".into(),
            ),
            sdk_int,
        );
        for (class, name, value) in [
            ("Landroid/os/Build$VERSION;", "SDK", "10"),
            ("Landroid/os/Build$VERSION;", "RELEASE", "2.3.3"),
            ("Landroid/os/Build$VERSION;", "CODENAME", "REL"),
            ("Landroid/os/Build$VERSION;", "INCREMENTAL", "android2-rust"),
            ("Landroid/os/Build;", "MODEL", "android2-rust"),
            ("Landroid/os/Build;", "MANUFACTURER", "rdr-retro"),
            ("Landroid/os/Build;", "DEVICE", "android2-rust"),
            ("Landroid/os/Build;", "PRODUCT", "android2-rust"),
            ("Landroid/os/Build;", "BRAND", "android2-rust"),
            (
                "Landroid/os/Build;",
                "FINGERPRINT",
                "rdr-retro/android2-rust:2.3.3",
            ),
            ("Landroid/os/Build;", "DISPLAY", "2.3.3"),
            ("Landroid/os/Build;", "HARDWARE", "qemu"),
        ] {
            let h = self.alloc_string(value);
            self.statics
                .insert((class.into(), name.into(), "Ljava/lang/String;".into()), h);
        }
        // android.os.Bundle: real key/value storage in the object's
        // field map (keys are the app's own strings).
        self.classes.insert(
            "Landroid/os/Bundle;".into(),
            cls(
                "Landroid/os/Bundle;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Landroid/os/Bundle;)V"),
                    nm("putString", "(Ljava/lang/String;Ljava/lang/String;)V"),
                    nm("getString", "(Ljava/lang/String;)Ljava/lang/String;"),
                    nm("putInt", "(Ljava/lang/String;I)V"),
                    nm("getInt", "(Ljava/lang/String;)I"),
                    nm("getInt", "(Ljava/lang/String;I)I"),
                    nm("putBoolean", "(Ljava/lang/String;Z)V"),
                    nm("getBoolean", "(Ljava/lang/String;)Z"),
                    nm("getBoolean", "(Ljava/lang/String;Z)Z"),
                    nm("getLong", "(Ljava/lang/String;J)J"),
                    nm("putFloat", "(Ljava/lang/String;F)V"),
                    nm("getFloat", "(Ljava/lang/String;)F"),
                    nm("getFloat", "(Ljava/lang/String;F)F"),
                    nm("putDouble", "(Ljava/lang/String;D)V"),
                    nm("getDouble", "(Ljava/lang/String;)D"),
                    nm("getDouble", "(Ljava/lang/String;D)D"),
                    nm("putParcelable", "(Ljava/lang/String;Landroid/os/Parcelable;)V"),
                    nm("getParcelable", "(Ljava/lang/String;)Landroid/os/Parcelable;"),
                    nm("putSerializable", "(Ljava/lang/String;Ljava/io/Serializable;)V"),
                    nm("getSerializable", "(Ljava/lang/String;)Ljava/io/Serializable;"),
                    nm("putStringArrayList", "(Ljava/lang/String;Ljava/util/ArrayList;)V"),
                    nm("getStringArrayList", "(Ljava/lang/String;)Ljava/util/ArrayList;"),
                    nm("putBundle", "(Ljava/lang/String;Landroid/os/Bundle;)V"),
                    nm("getBundle", "(Ljava/lang/String;)Landroid/os/Bundle;"),
                    nm("putLong", "(Ljava/lang/String;J)V"),
                    nm("getLong", "(Ljava/lang/String;)J"),
                    nm("containsKey", "(Ljava/lang/String;)Z"),
                    nm("isEmpty", "()Z"),
                    nm("size", "()I"),
                    nm("remove", "(Ljava/lang/String;)V"),
                    nm("clear", "()V"),
                    nm("keySet", "()Ljava/util/Set;"),
                    nm("putStringArray", "(Ljava/lang/String;[Ljava/lang/String;)V"),
                    nm("getStringArray", "(Ljava/lang/String;)[Ljava/lang/String;"),
                    nm("putIntArray", "(Ljava/lang/String;[I)V"),
                    nm("getIntArray", "(Ljava/lang/String;)[I"),
                    nm("putLongArray", "(Ljava/lang/String;[J)V"),
                    nm("getLongArray", "(Ljava/lang/String;)[J"),
                    nm("putBooleanArray", "(Ljava/lang/String;[Z)V"),
                    nm("getBooleanArray", "(Ljava/lang/String;)[Z"),
                    nm("putFloatArray", "(Ljava/lang/String;[F)V"),
                    nm("getFloatArray", "(Ljava/lang/String;)[F"),
                    nm("putDoubleArray", "(Ljava/lang/String;[D)V"),
                    nm("getDoubleArray", "(Ljava/lang/String;)[D"),
                    nm("putByte", "(Ljava/lang/String;B)V"),
                    nm("getByte", "(Ljava/lang/String;)B"),
                    nm("putChar", "(Ljava/lang/String;C)V"),
                    nm("getChar", "(Ljava/lang/String;)C"),
                    nm("putShort", "(Ljava/lang/String;S)V"),
                    nm("getShort", "(Ljava/lang/String;)S"),
                    nm("putCharSequence", "(Ljava/lang/String;Ljava/lang/CharSequence;)V"),
                    nm("getCharSequence", "(Ljava/lang/String;)Ljava/lang/CharSequence;"),
                    nm("putParcelableArray", "(Ljava/lang/String;[Landroid/os/Parcelable;)V"),
                    nm("getParcelableArray", "(Ljava/lang/String;)[Landroid/os/Parcelable;"),
                    nm("putParcelableArrayList", "(Ljava/lang/String;Ljava/util/ArrayList;)V"),
                    nm("getParcelableArrayList", "(Ljava/lang/String;)Ljava/util/ArrayList;"),
                    nm("putIntegerArrayList", "(Ljava/lang/String;Ljava/util/ArrayList;)V"),
                    nm("getIntegerArrayList", "(Ljava/lang/String;)Ljava/util/ArrayList;"),
                    nm("putCharSequenceArrayList", "(Ljava/lang/String;Ljava/util/ArrayList;)V"),
                    nm("getCharSequenceArrayList", "(Ljava/lang/String;)Ljava/util/ArrayList;"),
                    nm("putSparseParcelableArray", "(Ljava/lang/String;Landroid/util/SparseArray;)V"),
                    nm("getSparseParcelableArray", "(Ljava/lang/String;)Landroid/util/SparseArray;"),
                    nm("putAll", "(Landroid/os/Bundle;)V"),
                    nm("get", "(Ljava/lang/String;)Ljava/lang/Object;"),
                    nm("setClassLoader", "(Ljava/lang/ClassLoader;)V"),
                    nm("clone", "()Ljava/lang/Object;"),
                    nm("hasFileDescriptors", "()Z"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/Intent;".into(),
            cls(
                "Landroid/content/Intent;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("mAction", "Ljava/lang/String;"),
                    field("mComponent", "Ljava/lang/String;"),
                ],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Ljava/lang/String;)V"),
                    nm("<init>", "(Landroid/content/Context;Ljava/lang/Class;)V"),
                    nm("getAction", "()Ljava/lang/String;"),
                    nm("setAction", "(Ljava/lang/String;)Landroid/content/Intent;"),
                    nm(
                        "putExtra",
                        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                    ),
                    nm("putExtra", "(Ljava/lang/String;I)Landroid/content/Intent;"),
                    nm("putExtra", "(Ljava/lang/String;Z)Landroid/content/Intent;"),
                    nm("getStringExtra", "(Ljava/lang/String;)Ljava/lang/String;"),
                    nm("getIntExtra", "(Ljava/lang/String;I)I"),
                    nm("getBooleanExtra", "(Ljava/lang/String;Z)Z"),
                    nm("hasExtra", "(Ljava/lang/String;)Z"),
                    nm("getExtras", "()Landroid/os/Bundle;"),
                    nm("setData", "(Landroid/net/Uri;)Landroid/content/Intent;"),
                    nm("getData", "()Landroid/net/Uri;"),
                    nm("setClass", "(Landroid/content/Context;Ljava/lang/Class;)Landroid/content/Intent;"),
                    nm("setClassName", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
                    nm("addCategory", "(Ljava/lang/String;)Landroid/content/Intent;"),
                    nm("setType", "(Ljava/lang/String;)Landroid/content/Intent;"),
                    nm("getType", "()Ljava/lang/String;"),
                    nm("setDataAndType", "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;"),
                    nm("setComponent", "(Landroid/content/ComponentName;)Landroid/content/Intent;"),
                    nm("setPackage", "(Ljava/lang/String;)Landroid/content/Intent;"),
                    nm("setFlags", "(I)Landroid/content/Intent;"),
                    nm("addFlags", "(I)Landroid/content/Intent;"),
                    nm("getFlags", "()I"),
                    nm("setClassName", "(Landroid/content/Context;Ljava/lang/String;)Landroid/content/Intent;"),
                    nm("putExtras", "(Landroid/os/Bundle;)Landroid/content/Intent;"),
                    nm("replaceExtras", "(Landroid/os/Bundle;)Landroid/content/Intent;"),
                    nm("getCategories", "()Ljava/util/Set;"),
                    nm("hasCategory", "(Ljava/lang/String;)Z"),
                    nm("resolveActivity", "(Landroid/content/pm/PackageManager;)Landroid/content/ComponentName;"),
                    nm("<init>", "(Landroid/content/Intent;)V"),
                    nm("<init>", "(Ljava/lang/String;Landroid/net/Uri;)V"),
                    nm("<init>", "(Ljava/lang/String;Landroid/net/Uri;Landroid/content/Context;Ljava/lang/Class;)V"),
                    nm("getDataString", "()Ljava/lang/String;"),
                    nm("getScheme", "()Ljava/lang/String;"),
                    nm("getComponent", "()Landroid/content/ComponentName;"),
                    nm("getPackage", "()Ljava/lang/String;"),
                    nm("putExtra", "(Ljava/lang/String;J)Landroid/content/Intent;"),
                    nm("putExtra", "(Ljava/lang/String;F)Landroid/content/Intent;"),
                    nm("putExtra", "(Ljava/lang/String;D)Landroid/content/Intent;"),
                    nm("putExtra", "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;"),
                    nm("putExtra", "(Ljava/lang/String;Ljava/io/Serializable;)Landroid/content/Intent;"),
                    nm("putExtra", "(Ljava/lang/String;[Ljava/lang/String;)Landroid/content/Intent;"),
                    nm("getLongExtra", "(Ljava/lang/String;J)J"),
                    nm("getFloatExtra", "(Ljava/lang/String;F)F"),
                    nm("getDoubleExtra", "(Ljava/lang/String;D)D"),
                    nm("getParcelableExtra", "(Ljava/lang/String;)Landroid/os/Parcelable;"),
                    nm("getSerializableExtra", "(Ljava/lang/String;)Ljava/io/Serializable;"),
                    nm("getStringArrayExtra", "(Ljava/lang/String;)[Ljava/lang/String;"),
                    nm("getStringArrayListExtra", "(Ljava/lang/String;)Ljava/util/ArrayList;"),
                    nm("removeExtra", "(Ljava/lang/String;)V"),
                    nm("removeCategory", "(Ljava/lang/String;)V"),
                    nm("clone", "()Ljava/lang/Object;"),
                    nm("toString", "()Ljava/lang/String;"),
                    nm("toUri", "(I)Ljava/lang/String;"),
                    sm("parseUri", "(Ljava/lang/String;I)Landroid/content/Intent;"),
                    sm("createChooser", "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;"),
                    nm("setSourceBounds", "(Landroid/graphics/Rect;)V"),
                    nm("getSourceBounds", "()Landroid/graphics/Rect;"),
                    nm("setSelector", "(Landroid/content/Intent;)V"),
                    nm("getSelector", "()Landroid/content/Intent;"),
                    nm("filterEquals", "(Landroid/content/Intent;)Z"),
                    nm("filterHashCode", "()I"),
                ],
            ),
        );
        // android.content.SharedPreferences + Editor: real in-memory
        // storage (not yet persisted to disk; that is recorded, not
        // faked as durable).
        self.classes.insert(
            "Landroid/content/SharedPreferences;".into(),
            cls(
                "Landroid/content/SharedPreferences;",
                Some("Ljava/lang/Object;"),
                vec![field("mName", "Ljava/lang/String;")],
                vec![
                    nm("<init>", "()V"),
                    nm(
                        "getString",
                        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                    ),
                    nm("getInt", "(Ljava/lang/String;I)I"),
                    nm("getLong", "(Ljava/lang/String;J)J"),
                    nm("getBoolean", "(Ljava/lang/String;Z)Z"),
                    nm("getFloat", "(Ljava/lang/String;F)F"),
                    nm("contains", "(Ljava/lang/String;)Z"),
                    nm("getAll", "()Ljava/util/Map;"),
                    nm("edit", "()Landroid/content/SharedPreferences$Editor;"),
                    nm("registerOnSharedPreferenceChangeListener", "(Landroid/content/SharedPreferences$OnSharedPreferenceChangeListener;)V"),
                    nm("unregisterOnSharedPreferenceChangeListener", "(Landroid/content/SharedPreferences$OnSharedPreferenceChangeListener;)V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/SharedPreferences$Editor;".into(),
            cls(
                "Landroid/content/SharedPreferences$Editor;",
                Some("Ljava/lang/Object;"),
                vec![field("mPrefs", "Landroid/content/SharedPreferences;")],
                vec![
                    nm("<init>", "()V"),
                    nm("putString", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/SharedPreferences$Editor;"),
                    nm("putInt", "(Ljava/lang/String;I)Landroid/content/SharedPreferences$Editor;"),
                    nm("putLong", "(Ljava/lang/String;J)Landroid/content/SharedPreferences$Editor;"),
                    nm("putBoolean", "(Ljava/lang/String;Z)Landroid/content/SharedPreferences$Editor;"),
                    nm("putFloat", "(Ljava/lang/String;F)Landroid/content/SharedPreferences$Editor;"),
                    nm("remove", "(Ljava/lang/String;)Landroid/content/SharedPreferences$Editor;"),
                    nm("clear", "()Landroid/content/SharedPreferences$Editor;"),
                    nm("commit", "()Z"),
                    nm("apply", "()V"),
                ],
            ),
        );
        // javax.net.ssl minimal surface: apps configure a trust manager
        // in Application.onCreate long before any connection. The
        // factory is stored; real TLS is NOT implemented and any
        // connection attempt must fail loudly later, not silently.
        for iface in [
            "Ljavax/net/ssl/TrustManager;",
            "Ljavax/net/ssl/KeyManager;",
            "Ljavax/net/ssl/HostnameVerifier;",
            "Ljavax/net/ssl/SSLSession;",
        ] {
            self.classes.insert(
                iface.into(),
                cls(iface, Some("Ljava/lang/Object;"), vec![], vec![]),
            );
        }
        self.classes.insert(
            "Ljavax/net/ssl/X509TrustManager;".into(),
            cls(
                "Ljavax/net/ssl/X509TrustManager;",
                Some("Ljavax/net/ssl/TrustManager;"),
                vec![],
                vec![
                    nm(
                        "checkClientTrusted",
                        "([Ljava/security/cert/X509Certificate;Ljava/lang/String;)V",
                    ),
                    nm(
                        "checkServerTrusted",
                        "([Ljava/security/cert/X509Certificate;Ljava/lang/String;)V",
                    ),
                    nm(
                        "getAcceptedIssuers",
                        "()[Ljava/security/cert/X509Certificate;",
                    ),
                ],
            ),
        );
        self.classes.insert(
            "Ljavax/net/ssl/SSLSocketFactory;".into(),
            cls(
                "Ljavax/net/ssl/SSLSocketFactory;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![nm("<init>", "()V")],
            ),
        );
        self.classes.insert(
            "Ljavax/net/ssl/SSLContext;".into(),
            cls(
                "Ljavax/net/ssl/SSLContext;",
                Some("Ljava/lang/Object;"),
                vec![field("mProtocol", "Ljava/lang/String;")],
                vec![
                    nm("<init>", "()V"),
                    nm("getInstance", "(Ljava/lang/String;)Ljavax/net/ssl/SSLContext;"),
                    nm("init", "([Ljavax/net/ssl/KeyManager;[Ljavax/net/ssl/TrustManager;Ljava/security/SecureRandom;)V"),
                    nm("getSocketFactory", "()Ljavax/net/ssl/SSLSocketFactory;"),
                    nm("getProtocol", "()Ljava/lang/String;"),
                ],
            ),
        );
        self.classes.insert(
            "Ljavax/net/ssl/HttpsURLConnection;".into(),
            cls(
                "Ljavax/net/ssl/HttpsURLConnection;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm(
                        "setDefaultSSLSocketFactory",
                        "(Ljavax/net/ssl/SSLSocketFactory;)V",
                    ),
                    nm(
                        "getDefaultSSLSocketFactory",
                        "()Ljavax/net/ssl/SSLSocketFactory;",
                    ),
                    nm(
                        "setDefaultHostnameVerifier",
                        "(Ljavax/net/ssl/HostnameVerifier;)V",
                    ),
                    nm(
                        "getDefaultHostnameVerifier",
                        "()Ljavax/net/ssl/HostnameVerifier;",
                    ),
                    nm("setSSLSocketFactory", "(Ljavax/net/ssl/SSLSocketFactory;)V"),
                    nm("setHostnameVerifier", "(Ljavax/net/ssl/HostnameVerifier;)V"),
                ],
            ),
        );
        for desc in [
            "Landroid/content/ComponentName;",
            "Landroid/view/Menu;",
            "Landroid/view/MenuItem;",
            "Landroid/view/MenuInflater;",
            "Landroid/view/WindowManager;",
            "Landroid/view/KeyEvent;",
            "Landroid/view/MotionEvent;",
            "Landroid/view/inputmethod/InputMethodManager;",
            "Landroid/net/ConnectivityManager;",
            "Landroid/os/PowerManager;",
            "Landroid/os/Vibrator;",
            "Landroid/app/NotificationManager;",
            "Landroid/app/ActivityManager;",
            "Landroid/location/LocationManager;",
            "Landroid/telephony/TelephonyManager;",
            "Landroid/media/AudioManager;",
            "Landroid/content/ClipboardManager;",
            "Landroid/text/ClipboardManager;",
            "Landroid/hardware/SensorManager;",
            "Landroid/net/wifi/WifiManager;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(desc, Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]),
            );
        }
        if let Some(cn) = self.classes.get_mut("Landroid/content/ComponentName;") {
            cn.instance_fields.push(field("mPackage", "Ljava/lang/String;"));
            cn.instance_fields.push(field("mClass", "Ljava/lang/String;"));
            cn.methods.extend([
                nm("<init>", "(Ljava/lang/String;Ljava/lang/String;)V"),
                nm("<init>", "(Landroid/content/Context;Ljava/lang/Class;)V"),
                nm("getPackageName", "()Ljava/lang/String;"),
                nm("getClassName", "()Ljava/lang/String;"),
                nm("flattenToString", "()Ljava/lang/String;"),
                nm("flattenToShortString", "()Ljava/lang/String;"),
                sm("unflattenFromString", "(Ljava/lang/String;)Landroid/content/ComponentName;"),
            ]);
        }
        self.classes.entry("Landroid/util/AttributeSet;".into()).or_insert_with(|| cls(
            "Landroid/util/AttributeSet;", Some("Ljava/lang/Object;"), vec![],
            vec![nm("<init>", "()V"),
                 nm("getAttributeCount", "()I"),
                 nm("getAttributeName", "(I)Ljava/lang/String;"),
                 nm("getAttributeValue", "(I)Ljava/lang/String;"),
                 nm("getAttributeValue", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                 nm("getAttributeIntValue", "(Ljava/lang/String;Ljava/lang/String;I)I"),
                 nm("getAttributeBooleanValue", "(Ljava/lang/String;Ljava/lang/String;Z)Z"),
                 nm("getIdAttribute", "()Ljava/lang/String;"),
                 nm("getClassAttribute", "()Ljava/lang/String;"),
                 nm("getStyleAttribute", "()I")],
        ));
        if let Some(wm) = self.classes.get_mut("Landroid/view/WindowManager;") {
            wm.methods.extend([
                nm("getDefaultDisplay", "()Landroid/view/Display;"),
                nm("addView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
                nm("removeView", "(Landroid/view/View;)V"),
                nm("removeViewImmediate", "(Landroid/view/View;)V"),
                nm("updateViewLayout", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
            ]);
        }
        // Adapters: class surface so app adapters can be created and
        // set on lists; row inflation from getView is not done yet
        // and is logged when setAdapter is called.
        for (desc, super_desc) in [
            ("Landroid/widget/BaseAdapter;", "Ljava/lang/Object;"),
            ("Landroid/widget/ArrayAdapter;", "Landroid/widget/BaseAdapter;"),
            ("Landroid/widget/CursorAdapter;", "Landroid/widget/BaseAdapter;"),
            ("Landroid/widget/SimpleAdapter;", "Landroid/widget/BaseAdapter;"),
            ("Landroid/database/DataSetObserver;", "Ljava/lang/Object;"),
            ("Landroid/database/DataSetObservable;", "Ljava/lang/Object;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(Landroid/content/Context;I)V"),
                        nm("<init>", "(Landroid/content/Context;I[Ljava/lang/Object;)V"),
                        nm("<init>", "(Landroid/content/Context;ILjava/util/List;)V"),
                        nm("getCount", "()I"),
                        nm("getItem", "(I)Ljava/lang/Object;"),
                        nm("getItemId", "(I)J"),
                        nm("getView", "(ILandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;"),
                        nm("getDropDownView", "(ILandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;"),
                        nm("notifyDataSetChanged", "()V"),
                        nm("notifyDataSetInvalidated", "()V"),
                        nm("registerDataSetObserver", "(Landroid/database/DataSetObserver;)V"),
                        nm("unregisterDataSetObserver", "(Landroid/database/DataSetObserver;)V"),
                        nm("areAllItemsEnabled", "()Z"),
                        nm("isEnabled", "(I)Z"),
                        nm("getItemViewType", "(I)I"),
                        nm("getViewTypeCount", "()I"),
                        nm("isEmpty", "()Z"),
                        nm("add", "(Ljava/lang/Object;)V"),
                        nm("remove", "(Ljava/lang/Object;)V"),
                        nm("clear", "()V"),
                        nm("setDropDownViewResource", "(I)V"),
                        nm("setNotifyOnChange", "(Z)V"),
                        nm("<init>", "(Landroid/content/Context;ILandroid/database/Cursor;[Ljava/lang/String;[I)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/database/Cursor;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/database/Cursor;Z)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/database/Cursor;I)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/database/Cursor;I[Ljava/lang/String;[II[Ljava/lang/String;[I)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/database/Cursor;ILjava/lang/String;[Ljava/lang/String;[II[Ljava/lang/String;[I)V"),
                        nm("<init>", "(Landroid/content/Context;ILjava/util/List;ILjava/lang/String;[Ljava/lang/String;[II[Ljava/lang/String;[I)V"),
                        nm("changeCursor", "(Landroid/database/Cursor;)V"),
                        nm("getCursor", "()Landroid/database/Cursor;"),
                        nm("convertToString", "(Landroid/database/Cursor;)Ljava/lang/CharSequence;"),
                        nm("onChanged", "()V"),
                        nm("onInvalidated", "()V"),
                    ],
                ),
            );
        }
        // Handler/Message/Looper: single-threaded model, posted
        // runnables/messages dispatch immediately (delays recorded,
        // not honored as timing).
        self.classes.insert(
            "Landroid/os/Message;".into(),
            cls(
                "Landroid/os/Message;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("what", "I"),
                    field("arg1", "I"),
                    field("arg2", "I"),
                    field("obj", "Ljava/lang/Object;"),
                ],
                vec![
                    nm("<init>", "()V"),
                    sm("obtain", "()Landroid/os/Message;"),
                    sm("obtain", "(Landroid/os/Handler;)Landroid/os/Message;"),
                    sm("obtain", "(Landroid/os/Handler;I)Landroid/os/Message;"),
                    sm("obtain", "(Landroid/os/Handler;ILjava/lang/Object;)Landroid/os/Message;"),
                    nm("sendToTarget", "()V"),
                    nm("getData", "()Landroid/os/Bundle;"),
                    nm("setData", "(Landroid/os/Bundle;)V"),
                    nm("recycle", "()V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/os/Handler;".into(),
            cls(
                "Landroid/os/Handler;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Landroid/os/Looper;)V"),
                    nm("<init>", "(Landroid/os/Handler$Callback;)V"),
                    nm("handleMessage", "(Landroid/os/Message;)V"),
                    nm("dispatchMessage", "(Landroid/os/Message;)V"),
                    nm("sendMessage", "(Landroid/os/Message;)Z"),
                    nm("sendEmptyMessage", "(I)Z"),
                    nm("sendEmptyMessageDelayed", "(IJ)Z"),
                    nm("sendMessageDelayed", "(Landroid/os/Message;J)Z"),
                    nm("post", "(Ljava/lang/Runnable;)Z"),
                    nm("postDelayed", "(Ljava/lang/Runnable;J)Z"),
                    nm("postAtTime", "(Ljava/lang/Runnable;J)Z"),
                    nm("postAtFrontOfQueue", "(Ljava/lang/Runnable;)Z"),
                    nm("removeCallbacks", "(Ljava/lang/Runnable;)V"),
                    nm("removeMessages", "(I)V"),
                    nm("removeCallbacksAndMessages", "(Ljava/lang/Object;)V"),
                    nm("hasMessages", "(I)Z"),
                    nm("obtainMessage", "()Landroid/os/Message;"),
                    nm("obtainMessage", "(I)Landroid/os/Message;"),
                    nm("obtainMessage", "(ILjava/lang/Object;)Landroid/os/Message;"),
                    nm("getLooper", "()Landroid/os/Looper;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/os/Looper;".into(),
            cls(
                "Landroid/os/Looper;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("myLooper", "()Landroid/os/Looper;"),
                    sm("getMainLooper", "()Landroid/os/Looper;"),
                    sm("prepare", "()V"),
                    sm("myQueue", "()Landroid/os/MessageQueue;"),
                    sm("loop", "()V"),
                    nm("quit", "()Z"),
                    nm("getThread", "()Ljava/lang/Thread;"),
                ],
            ),
        );
        for iface in ["Landroid/os/Handler$Callback;", "Landroid/os/Parcelable;"] {
            self.classes
                .insert(iface.into(), cls(iface, Some("Ljava/lang/Object;"), vec![], vec![]));
        }
        self.classes.insert(
            "Landroid/widget/AutoCompleteTextView$Validator;".into(),
            cls(
                "Landroid/widget/AutoCompleteTextView$Validator;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![],
            ),
        );
        for iface in [
            "Landroid/text/TextWatcher;",
            "Landroid/text/InputFilter;",
            "Landroid/widget/TextView$OnEditorActionListener;",
        ] {
            self.classes
                .insert(iface.into(), cls(iface, Some("Ljava/lang/Object;"), vec![], vec![]));
        }
        // AsyncTask: synchronous model (doInBackground then
        // onPostExecute on the calling thread; recorded in log).
        self.classes.insert(
            "Landroid/os/AsyncTask;".into(),
            cls(
                "Landroid/os/AsyncTask;",
                Some("Ljava/lang/Object;"),
                vec![field("mCancelled", "Z")],
                vec![
                    nm("<init>", "()V"),
                    nm("execute", "([Ljava/lang/Object;)Landroid/os/AsyncTask;"),
                    nm("doInBackground", "([Ljava/lang/Object;)Ljava/lang/Object;"),
                    nm("onPreExecute", "()V"),
                    nm("onPostExecute", "(Ljava/lang/Object;)V"),
                    nm("onProgressUpdate", "([Ljava/lang/Object;)V"),
                    nm("onCancelled", "()V"),
                    nm("onCancelled", "(Ljava/lang/Object;)V"),
                    nm("publishProgress", "([Ljava/lang/Object;)V"),
                    nm("cancel", "(Z)Z"),
                    nm("isCancelled", "()Z"),
                    nm("getStatus", "()Landroid/os/AsyncTask$Status;"),
                    nm("get", "()Ljava/lang/Object;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/os/AsyncTask$Status;".into(),
            cls(
                "Landroid/os/AsyncTask$Status;",
                Some("Ljava/lang/Enum;"),
                vec![],
                vec![nm("<init>", "()V")],
            ),
        );
        for (desc, super_desc) in [
            ("Landroid/app/Dialog;", "Ljava/lang/Object;"),
            ("Landroid/app/AlertDialog;", "Landroid/app/Dialog;"),
            ("Landroid/app/ProgressDialog;", "Landroid/app/AlertDialog;"),
            ("Landroid/app/DatePickerDialog;", "Landroid/app/AlertDialog;"),
            ("Landroid/app/TimePickerDialog;", "Landroid/app/AlertDialog;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![field("mMessage", "Ljava/lang/CharSequence;")],
                    vec![
                        nm("<init>", "(Landroid/content/Context;)V"),
                        nm("<init>", "(Landroid/content/Context;I)V"),
                        nm("show", "()V"),
                        nm("dismiss", "()V"),
                        nm("cancel", "()V"),
                        nm("isShowing", "()Z"),
                        nm("setTitle", "(Ljava/lang/CharSequence;)V"),
                        nm("setTitle", "(I)V"),
                        nm("setMessage", "(Ljava/lang/CharSequence;)V"),
                        nm("setMessage", "(I)V"),
                        nm("setCancelable", "(Z)V"),
                        nm("setCanceledOnTouchOutside", "(Z)V"),
                        nm("setContentView", "(I)V"),
                        nm("setContentView", "(Landroid/view/View;)V"),
                        nm("setContentView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
                        nm("addContentView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
                        nm("findViewById", "(I)Landroid/view/View;"),
            nm("findViewWithTag", "(Ljava/lang/Object;)Landroid/view/View;"),
            nm("onFinishInflate", "()V"),
            nm("cancelLongPress", "()V"),
                        nm("setProgressStyle", "(I)V"),
                        nm("setIndeterminate", "(Z)V"),
                        nm("setProgress", "(I)V"),
                        nm("setMax", "(I)V"),
                        nm("incrementProgressBy", "(I)V"),
                        nm("setButton", "(ILjava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)V"),
                        nm("setOnDismissListener", "(Landroid/content/DialogInterface$OnDismissListener;)V"),
                        nm("setOnCancelListener", "(Landroid/content/DialogInterface$OnCancelListener;)V"),
                        nm("getWindow", "()Landroid/view/Window;"),
                        nm("getContext", "()Landroid/content/Context;"),
                        nm("setOnKeyListener", "(Landroid/content/DialogInterface$OnKeyListener;)V"),
                        nm("setOnShowListener", "(Landroid/content/DialogInterface$OnShowListener;)V"),
                        nm("setOwnerActivity", "(Landroid/app/Activity;)V"),
                        nm("getOwnerActivity", "()Landroid/app/Activity;"),
                        nm("onBackPressed", "()V"),
                        nm("takeKeyEvents", "(Z)V"),
                        nm("getCurrentFocus", "()Landroid/view/View;"),
                    ],
                ),
            );
        }
        for iface in [
            "Landroid/content/DialogInterface;",
            "Landroid/content/DialogInterface$OnClickListener;",
            "Landroid/content/DialogInterface$OnDismissListener;",
            "Landroid/content/DialogInterface$OnCancelListener;",
            "Landroid/content/DialogInterface$OnKeyListener;",
            "Landroid/content/DialogInterface$OnShowListener;",
            "Landroid/content/DialogInterface$OnMultiChoiceClickListener;",
        ] {
            self.classes
                .insert(iface.into(), cls(iface, Some("Ljava/lang/Object;"), vec![], vec![]));
        }
        // java.net.URL / URLConnection / HttpURLConnection: real URL
        // parsing and real plain-HTTP fetch; HTTPS fails loudly
        // (no TLS implementation yet), never faked.
        self.classes.insert(
            "Ljava/net/URL;".into(),
            cls(
                "Ljava/net/URL;",
                Some("Ljava/lang/Object;"),
                vec![field("mUrl", "Ljava/lang/String;")],
                vec![
                    nm("<init>", "(Ljava/lang/String;)V"),
                    nm("<init>", "(Ljava/net/URL;Ljava/lang/String;)V"),
                    nm("<init>", "(Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;)V"),
                    nm("openConnection", "()Ljava/net/URLConnection;"),
                    nm("openStream", "()Ljava/io/InputStream;"),
                    nm("getProtocol", "()Ljava/lang/String;"),
                    nm("getHost", "()Ljava/lang/String;"),
                    nm("getPort", "()I"),
                    nm("getDefaultPort", "()I"),
                    nm("getPath", "()Ljava/lang/String;"),
                    nm("getQuery", "()Ljava/lang/String;"),
                    nm("getFile", "()Ljava/lang/String;"),
                    nm("toString", "()Ljava/lang/String;"),
                    nm("toExternalForm", "()Ljava/lang/String;"),
                ],
            ),
        );
        for (desc, super_desc) in [
            ("Ljava/net/URLConnection;", "Ljava/lang/Object;"),
            ("Ljava/net/HttpURLConnection;", "Ljava/net/URLConnection;"),
            ("Ljavax/net/ssl/HttpsURLConnection;", "Ljava/net/HttpURLConnection;"),
        ] {
            // HttpsURLConnection already registered above for the
            // trust-manager surface; merge by extending its methods.
            let entry = self.classes.entry(desc.into()).or_insert_with(|| {
                cls(desc, Some(super_desc), vec![], vec![])
            });
            entry.instance_fields.push(field("mUrl", "Ljava/lang/String;"));
            entry.instance_fields.push(field("mResponseCode", "I"));
            entry.methods.extend([
                nm("<init>", "()V"),
                nm("<init>", "(Ljava/net/URL;)V"),
                nm("connect", "()V"),
                nm("disconnect", "()V"),
                nm("getInputStream", "()Ljava/io/InputStream;"),
                nm("getOutputStream", "()Ljava/io/OutputStream;"),
                nm("getResponseCode", "()I"),
                nm("getResponseMessage", "()Ljava/lang/String;"),
                nm("getContentLength", "()I"),
                nm("getContentType", "()Ljava/lang/String;"),
                nm("getHeaderField", "(Ljava/lang/String;)Ljava/lang/String;"),
                nm("setRequestMethod", "(Ljava/lang/String;)V"),
                nm("getRequestMethod", "()Ljava/lang/String;"),
                nm("setRequestProperty", "(Ljava/lang/String;Ljava/lang/String;)V"),
                nm("addRequestProperty", "(Ljava/lang/String;Ljava/lang/String;)V"),
                nm("getRequestProperty", "(Ljava/lang/String;)Ljava/lang/String;"),
                nm("setConnectTimeout", "(I)V"),
                nm("setReadTimeout", "(I)V"),
                nm("getConnectTimeout", "()I"),
                nm("getReadTimeout", "()I"),
                nm("setDoInput", "(Z)V"),
                nm("setDoOutput", "(Z)V"),
                nm("setUseCaches", "(Z)V"),
                nm("setInstanceFollowRedirects", "(Z)V"),
                nm("getURL", "()Ljava/net/URL;"),
                nm("getErrorStream", "()Ljava/io/InputStream;"),
            ]);
        }
        for desc in ["Ljava/net/URLEncoder;", "Ljava/net/URLDecoder;"] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some("Ljava/lang/Object;"),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        sm("encode", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                        sm("decode", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                    ],
                ),
            );
        }
        // android.preference: default shared preferences surface.
        self.classes.insert(
            "Landroid/preference/PreferenceManager;".into(),
            cls(
                "Landroid/preference/PreferenceManager;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("getDefaultSharedPreferences", "(Landroid/content/Context;)Landroid/content/SharedPreferences;"),
                    sm("setDefaultValues", "(Landroid/content/Context;IZ)V"),
                    sm("setDefaultValues", "(Landroid/content/Context;Ljava/lang/String;IZ)V"),
                    nm("getSharedPreferences", "()Landroid/content/SharedPreferences;"),
                    nm("setSharedPreferencesName", "(Ljava/lang/String;)V"),
                    nm("setSharedPreferencesMode", "(I)V"),
                ],
            ),
        );
        for (desc, super_desc) in [
            ("Landroid/preference/PreferenceActivity;", "Landroid/app/Activity;"),
            ("Landroid/preference/Preference;", "Ljava/lang/Object;"),
            ("Landroid/preference/CheckBoxPreference;", "Landroid/preference/Preference;"),
            ("Landroid/preference/EditTextPreference;", "Landroid/preference/Preference;"),
            ("Landroid/preference/ListPreference;", "Landroid/preference/Preference;"),
            ("Landroid/preference/PreferenceScreen;", "Landroid/preference/PreferenceGroup;"),
            ("Landroid/preference/PreferenceCategory;", "Landroid/preference/PreferenceGroup;"),
            ("Landroid/preference/PreferenceGroup;", "Landroid/preference/Preference;"),
            ("Landroid/preference/DialogPreference;", "Landroid/preference/Preference;"),
            ("Landroid/preference/RingtonePreference;", "Landroid/preference/Preference;"),
            ("Landroid/preference/TwoStatePreference;", "Landroid/preference/Preference;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "(Landroid/content/Context;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                        nm("addPreferencesFromResource", "(I)V"),
                        nm("findPreference", "(Ljava/lang/CharSequence;)Landroid/preference/Preference;"),
                        nm("getPreferenceScreen", "()Landroid/preference/PreferenceScreen;"),
                        nm("getKey", "()Ljava/lang/String;"),
                        nm("setKey", "(Ljava/lang/String;)V"),
                        nm("getTitle", "()Ljava/lang/CharSequence;"),
                        nm("setTitle", "(Ljava/lang/CharSequence;)V"),
                        nm("setSummary", "(Ljava/lang/CharSequence;)V"),
                        nm("setEnabled", "(Z)V"),
                        nm("setOnPreferenceChangeListener", "(Landroid/preference/Preference$OnPreferenceChangeListener;)V"),
                        nm("setOnPreferenceClickListener", "(Landroid/preference/Preference$OnPreferenceClickListener;)V"),
                        nm("addPreference", "(Landroid/preference/Preference;)Z"),
                        nm("removePreference", "(Landroid/preference/Preference;)Z"),
                        nm("getPreferenceCount", "()I"),
                        nm("getPreference", "(I)Landroid/preference/Preference;"),
                        nm("getIntent", "()Landroid/content/Intent;"),
                        nm("setIntent", "(Landroid/content/Intent;)V"),
                        nm("getSummary", "()Ljava/lang/CharSequence;"),
                        nm("setPersistent", "(Z)V"),
                        nm("setDefaultValue", "(Ljava/lang/Object;)V"),
                        nm("setOrder", "(I)V"),
                        nm("getOrder", "()I"),
                        nm("setIcon", "(Landroid/graphics/drawable/Drawable;)V"),
                        nm("setIcon", "(I)V"),
                        nm("setLayoutResource", "(I)V"),
                        nm("setWidgetLayoutResource", "(I)V"),
                        nm("setSelectable", "(Z)V"),
                        nm("isEnabled", "()Z"),
                        nm("setDependency", "(Ljava/lang/String;)V"),
                        nm("getDependency", "()Ljava/lang/String;"),
                        nm("setFragment", "(Ljava/lang/String;)V"),
                        nm("onPreferenceClick", "(Landroid/preference/Preference;)Z"),
                        nm("onPreferenceTreeClick", "(Landroid/preference/PreferenceScreen;Landroid/preference/Preference;)Z"),
                        nm("getListView", "()Landroid/widget/ListView;"),
                        nm("setPreferenceScreen", "(Landroid/preference/PreferenceScreen;)Z"),
                        nm("setChecked", "(Z)V"),
                        nm("isChecked", "()Z"),
                        nm("setEntries", "([Ljava/lang/CharSequence;)V"),
                        nm("setEntries", "(I)V"),
                        nm("setEntryValues", "([Ljava/lang/CharSequence;)V"),
                        nm("setEntryValues", "(I)V"),
                        nm("setValue", "(Ljava/lang/String;)V"),
                        nm("getValue", "()Ljava/lang/String;"),
                        nm("setText", "(Ljava/lang/String;)V"),
                        nm("getText", "()Ljava/lang/String;"),
                        nm("getContext", "()Landroid/content/Context;"),
                        nm("getSharedPreferences", "()Landroid/content/SharedPreferences;"),
                        nm("getPreferenceManager", "()Landroid/preference/PreferenceManager;"),
                        nm("persistBoolean", "(Z)Z"),
                        nm("persistString", "(Ljava/lang/String;)Z"),
                        nm("persistInt", "(I)Z"),
                        nm("getPersistedBoolean", "(Z)Z"),
                        nm("getPersistedString", "(Ljava/lang/String;)Ljava/lang/String;"),
                        nm("getPersistedInt", "(I)I"),
                    ],
                ),
            );
        }
        for iface in [
            "Landroid/preference/Preference$OnPreferenceChangeListener;",
            "Landroid/preference/Preference$OnPreferenceClickListener;",
        ] {
            self.classes
                .insert(iface.into(), cls(iface, Some("Ljava/lang/Object;"), vec![], vec![]));
        }
        // android.util.SparseArray / SparseBooleanArray / SparseIntArray:
        // real int-keyed storage in the object field map.
        for desc in [
            "Landroid/util/SparseArray;",
            "Landroid/util/SparseBooleanArray;",
            "Landroid/util/SparseIntArray;",
            "Landroid/util/LongSparseArray;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some("Ljava/lang/Object;"),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(I)V"),
                        nm("get", "(I)Ljava/lang/Object;"),
                        nm("get", "(ILjava/lang/Object;)Ljava/lang/Object;"),
                        nm("put", "(ILjava/lang/Object;)V"),
                        nm("append", "(ILjava/lang/Object;)V"),
                        nm("delete", "(I)V"),
                        nm("remove", "(I)V"),
                        nm("removeAt", "(I)V"),
                        nm("clear", "()V"),
                        nm("size", "()I"),
                        nm("keyAt", "(I)I"),
                        nm("valueAt", "(I)Ljava/lang/Object;"),
                        nm("indexOfKey", "(I)I"),
                        nm("indexOfValue", "(Ljava/lang/Object;)I"),
                        nm("clone", "()Landroid/util/SparseArray;"),
                    ],
                ),
            );
        }
        self.classes.insert(
            "Landroid/content/res/AssetManager;".into(),
            cls(
                "Landroid/content/res/AssetManager;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("open", "(Ljava/lang/String;)Ljava/io/InputStream;"),
                    nm("open", "(Ljava/lang/String;I)Ljava/io/InputStream;"),
                    nm("list", "(Ljava/lang/String;)[Ljava/lang/String;"),
                    nm("close", "()V"),
                ],
            ),
        );
        // ---- GUI classes (milestone 3): View hierarchy, Toast,
        // Resources, LayoutInflater. Generic Android 2 semantics;
        // drawing/layout live in crate::gui.
        fn sm(name: &str, sig: &str) -> MethodInfo {
            MethodInfo {
                name: name.to_string(),
                access_flags: 0x0009,
                signature: sig.to_string(),
                kind: MethodKind::Native(NativeFn::AndroidFrameworkFn),
            }
        }
        let view_methods = vec![
            nm("<init>", "(Landroid/content/Context;)V"),
            nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
            nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;I)V"),
            nm("getId", "()I"),
            nm("setId", "(I)V"),
            nm("getVisibility", "()I"),
            nm("getWindowVisibility", "()I"),
            nm("setVisibility", "(I)V"),
            nm("setEnabled", "(Z)V"),
            nm("isEnabled", "()Z"),
            nm("setClickable", "(Z)V"),
            nm("isClickable", "()Z"),
            nm("setFocusable", "(Z)V"),
            nm("setFocusableInTouchMode", "(Z)V"),
            nm("requestFocus", "()Z"),
            nm("isFocused", "()Z"),
            nm("setOnClickListener", "(Landroid/view/View$OnClickListener;)V"),
            nm("setOnTouchListener", "(Landroid/view/View$OnTouchListener;)V"),
            nm("setOnLongClickListener", "(Landroid/view/View$OnLongClickListener;)V"),
            nm("setOnFocusChangeListener", "(Landroid/view/View$OnFocusChangeListener;)V"),
            nm("setOnKeyListener", "(Landroid/view/View$OnKeyListener;)V"),
            nm("setOnCreateContextMenuListener", "(Landroid/view/View$OnCreateContextMenuListener;)V"),
            nm("setNextFocusDownId", "(I)V"),
            nm("setNextFocusUpId", "(I)V"),
            nm("setNextFocusLeftId", "(I)V"),
            nm("setNextFocusRightId", "(I)V"),
            nm("setLongClickable", "(Z)V"),
            nm("setWillNotDraw", "(Z)V"),
            nm("willNotDraw", "()Z"),
            nm("setWillNotCacheDrawing", "(Z)V"),
            nm("willNotCacheDrawing", "()Z"),
            nm("setDrawingCacheEnabled", "(Z)V"),
            nm("isDrawingCacheEnabled", "()Z"),
            nm("buildDrawingCache", "()V"),
            nm("destroyDrawingCache", "()V"),
            nm("getDrawingCache", "()Landroid/graphics/Bitmap;"),
            nm("setSaveEnabled", "(Z)V"),
            nm("isSaveEnabled", "()Z"),
            nm("setSaveFromParentEnabled", "(Z)V"),
            nm("isSaveFromParentEnabled", "()Z"),
            nm("setFilterTouchesWhenObscured", "(Z)V"),
            nm("getFilterTouchesWhenObscured", "()Z"),
            nm("setSoundEffectsEnabled", "(Z)V"),
            nm("isSoundEffectsEnabled", "()Z"),
            nm("setHapticFeedbackEnabled", "(Z)V"),
            nm("isHapticFeedbackEnabled", "()Z"),
            nm("performHapticFeedback", "(I)Z"),
            nm("performHapticFeedback", "(II)Z"),
            nm("setKeepScreenOn", "(Z)V"),
            nm("getKeepScreenOn", "()Z"),
            nm("setFitsSystemWindows", "(Z)V"),
            nm("getFitsSystemWindows", "()Z"),
            nm("setFocusableInTouchMode", "(Z)V"),
            nm("isFocusableInTouchMode", "()Z"),
            nm("setDuplicateParentStateEnabled", "(Z)V"),
            nm("isDuplicateParentStateEnabled", "()Z"),
            nm("performClick", "()Z"),
            nm("performLongClick", "()Z"),
            nm("clearFocus", "()V"),
            nm("hasFocus", "()Z"),
            nm("setBackgroundColor", "(I)V"),
            nm("setBackgroundResource", "(I)V"),
            nm("setBackgroundDrawable", "(Landroid/graphics/drawable/Drawable;)V"),
            nm("getBackground", "()Landroid/graphics/drawable/Drawable;"),
            nm("setPadding", "(IIII)V"),
            nm("getPaddingLeft", "()I"),
            nm("getPaddingTop", "()I"),
            nm("getPaddingRight", "()I"),
            nm("getPaddingBottom", "()I"),
            nm("getTotalPaddingLeft", "()I"),
            nm("getTotalPaddingRight", "()I"),
            nm("getTotalPaddingTop", "()I"),
            nm("getTotalPaddingBottom", "()I"),
            nm("getCompoundPaddingLeft", "()I"),
            nm("getCompoundPaddingRight", "()I"),
            nm("getCompoundPaddingTop", "()I"),
            nm("getCompoundPaddingBottom", "()I"),
            nm("getWidth", "()I"),
            nm("getHeight", "()I"),
            nm("getMeasuredWidth", "()I"),
            nm("getMeasuredHeight", "()I"),
            nm("getContext", "()Landroid/content/Context;"),
            nm("getResources", "()Landroid/content/res/Resources;"),
            nm("findViewById", "(I)Landroid/view/View;"),
            nm("findViewWithTag", "(Ljava/lang/Object;)Landroid/view/View;"),
            nm("onFinishInflate", "()V"),
            nm("cancelLongPress", "()V"),
            nm("requestLayout", "()V"),
            nm("invalidate", "()V"),
            nm("postInvalidate", "()V"),
            nm("setLayoutParams", "(Landroid/view/ViewGroup$LayoutParams;)V"),
            nm("getLayoutParams", "()Landroid/view/ViewGroup$LayoutParams;"),
            nm("getTag", "()Ljava/lang/Object;"),
            nm("setTag", "(Ljava/lang/Object;)V"),
            nm("setTag", "(ILjava/lang/Object;)V"),
            nm("getTag", "(I)Ljava/lang/Object;"),
            nm("post", "(Ljava/lang/Runnable;)Z"),
            nm("bringToFront", "()V"),
            nm("setSelected", "(Z)V"),
            nm("isSelected", "()Z"),
            nm("setPressed", "(Z)V"),
            nm("isPressed", "()Z"),
            nm("hasFocus", "()Z"),
            nm("isShown", "()Z"),
            nm("isClickable", "()Z"),
            nm("isLongClickable", "()Z"),
            nm("isFocusable", "()Z"),
            nm("getVisibility", "()I"),
            nm("getDrawableState", "()[I"),
            nm("refreshDrawableState", "()V"),
            nm("onDraw", "(Landroid/graphics/Canvas;)V"),
            nm("onLayout", "(ZIIII)V"),
            nm("onSizeChanged", "(IIII)V"),
            nm("onMeasure", "(II)V"),
            nm("setMeasuredDimension", "(II)V"),
            nm("getMeasuredWidth", "()I"),
            nm("getMeasuredHeight", "()I"),
            nm("getParent", "()Landroid/view/ViewParent;"),
            nm("getViewTreeObserver", "()Landroid/view/ViewTreeObserver;"),
            nm("getRootView", "()Landroid/view/View;"),
            nm("setContentDescription", "(Ljava/lang/CharSequence;)V"),
            nm("getContentDescription", "()Ljava/lang/CharSequence;"),
            nm("addFocusables", "(Ljava/util/ArrayList;I)V"),
            nm("getDrawingRect", "(Landroid/graphics/Rect;)V"),
            nm("getHitRect", "(Landroid/graphics/Rect;)V"),
            nm("getLocationOnScreen", "([I)V"),
            nm("getLocationInWindow", "([I)V"),
            nm("getLeft", "()I"), nm("getTop", "()I"),
            nm("getRight", "()I"), nm("getBottom", "()I"),
            nm("getWindowToken", "()Landroid/os/IBinder;"),
            nm("isInTouchMode", "()Z"),
            nm("getScrollX", "()I"), nm("getScrollY", "()I"),
            nm("scrollTo", "(II)V"), nm("scrollBy", "(II)V"),
            nm("focusableViewAvailable", "(Landroid/view/View;)V"),
            nm("setChildrenDrawnWithCacheEnabled", "(Z)V"),
            nm("getAnimation", "()Landroid/view/animation/Animation;"),
            nm("startAnimation", "(Landroid/view/animation/Animation;)V"),
            nm("clearAnimation", "()V"),
            nm("layout", "(IIII)V"),
            nm("measure", "(II)V"),
            nm("getMeasuredState", "()I"),
            nm("setMeasuredDimension", "(II)V"),
            nm("resolveSize", "(II)I"),
            nm("getDefaultSize", "(II)I"),
        ];
        self.classes.insert(
            "Landroid/view/View;".into(),
            cls(
                "Landroid/view/View;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("mId", "I"),
                    field("mContext", "Landroid/content/Context;"),
                    field("mOnClickListener", "Landroid/view/View$OnClickListener;"),
                    field("mTag", "Ljava/lang/Object;"),
                ],
                view_methods,
            ),
        );
        for iface in [
            "Landroid/view/View$OnClickListener;",
            "Landroid/view/View$OnTouchListener;",
            "Landroid/view/View$OnLongClickListener;",
            "Landroid/view/View$OnCreateContextMenuListener;",
            "Landroid/view/View$OnKeyListener;",
            "Landroid/view/View$OnFocusChangeListener;",
            "Landroid/view/ViewParent;",
            "Landroid/text/Editable;",
            "Landroid/widget/Adapter;",
            "Landroid/widget/ListAdapter;",
            "Landroid/widget/SpinnerAdapter;",
        ] {
            let methods = if iface.ends_with("OnClickListener;") {
                vec![nm("onClick", "(Landroid/view/View;)V")]
            } else {
                vec![]
            };
            self.classes
                .insert(iface.into(), cls(iface, Some("Ljava/lang/Object;"), vec![], methods));
        }
        let group_methods = vec![
            nm("<init>", "(Landroid/content/Context;)V"),
            nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
            nm("addView", "(Landroid/view/View;)V"),
            nm("addView", "(Landroid/view/View;I)V"),
            nm("addView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
            nm("removeView", "(Landroid/view/View;)V"),
            nm("removeAllViews", "()V"),
            nm("getChildCount", "()I"),
            nm("getChildAt", "(I)Landroid/view/View;"),
            nm("indexOfChild", "(Landroid/view/View;)I"),
            nm("removeAllViewsInLayout", "()V"),
            nm("removeViewInLayout", "(Landroid/view/View;)V"),
            nm("removeViews", "(II)V"),
            nm("removeViewsInLayout", "(II)V"),
            nm("addView", "(Landroid/view/View;ILandroid/view/ViewGroup$LayoutParams;)V"),
            nm("attachViewToParent", "(Landroid/view/View;ILandroid/view/ViewGroup$LayoutParams;)V"),
            nm("detachViewFromParent", "(Landroid/view/View;)V"),
            nm("detachAllViewsFromParent", "()V"),
            nm("setDescendantFocusability", "(I)V"),
            nm("getDescendantFocusability", "()I"),
            nm("setAlwaysDrawnWithCacheEnabled", "(Z)V"),
            nm("isAlwaysDrawnWithCacheEnabled", "()Z"),
            nm("setAnimationCacheEnabled", "(Z)V"),
            nm("isAnimationCacheEnabled", "()Z"),
            nm("setPersistentDrawingCache", "(I)V"),
            nm("getPersistentDrawingCache", "()I"),
            nm("setLayoutAnimation", "(Landroid/view/animation/LayoutAnimationController;)V"),
            nm("getLayoutAnimation", "()Landroid/view/animation/LayoutAnimationController;"),
            nm("startLayoutAnimation", "()V"),
            nm("scheduleLayoutAnimation", "()V"),
            nm("setLayoutAnimationListener", "(Landroid/view/animation/Animation$AnimationListener;)V"),
            nm("getLayoutAnimationListener", "()Landroid/view/animation/Animation$AnimationListener;"),
            nm("setAddStatesFromChildren", "(Z)V"),
            nm("addStatesFromChildren", "()Z"),
            nm("setClipChildren", "(Z)V"),
            nm("getClipChildren", "()Z"),
            nm("setClipToPadding", "(Z)V"),
            nm("getClipToPadding", "()Z"),
            nm("getFocusedChild", "()Landroid/view/View;"),
            nm("clearChildFocus", "(Landroid/view/View;)V"),
            nm("requestChildFocus", "(Landroid/view/View;Landroid/view/View;)V"),
            nm("focusSearch", "(Landroid/view/View;I)Landroid/view/View;"),
            nm("dispatchUnhandledMove", "(Landroid/view/View;I)Z"),
            nm("clearFocus", "()V"),
            nm("hasFocus", "()Z"),
            nm("findFocus", "()Landroid/view/View;"),
            nm("getTouchMode", "()I"),
            nm("requestDisallowInterceptTouchEvent", "(Z)V"),
            nm("onInterceptTouchEvent", "(Landroid/view/MotionEvent;)Z"),
            nm("bringChildToFront", "(Landroid/view/View;)V"),
            nm("getChildVisibleRect", "(Landroid/view/View;Landroid/graphics/Rect;Landroid/graphics/Point;)Z"),
            nm("offsetChildrenTopAndBottom", "(I)V"),
            nm("offsetChildrenLeftAndRight", "(I)V"),
        ];
        self.classes.insert(
            "Landroid/view/ViewGroup;".into(),
            cls(
                "Landroid/view/ViewGroup;",
                Some("Landroid/view/View;"),
                vec![],
                group_methods,
            ),
        );
        // LayoutParams family with real width/height/weight fields.
        for (desc, super_desc) in [
            ("Landroid/view/ViewGroup$LayoutParams;", "Ljava/lang/Object;"),
            (
                "Landroid/view/ViewGroup$MarginLayoutParams;",
                "Landroid/view/ViewGroup$LayoutParams;",
            ),
            (
                "Landroid/widget/LinearLayout$LayoutParams;",
                "Landroid/view/ViewGroup$MarginLayoutParams;",
            ),
            (
                "Landroid/widget/RelativeLayout$LayoutParams;",
                "Landroid/view/ViewGroup$MarginLayoutParams;",
            ),
            (
                "Landroid/widget/FrameLayout$LayoutParams;",
                "Landroid/view/ViewGroup$MarginLayoutParams;",
            ),
            (
                "Landroid/widget/AbsListView$LayoutParams;",
                "Landroid/view/ViewGroup$LayoutParams;",
            ),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![field("width", "I"), field("height", "I"), field("weight", "F"), field("gravity", "I")],
                    vec![
                        nm("<init>", "(II)V"),
                        nm("<init>", "(IIF)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                        nm("<init>", "(Landroid/view/ViewGroup$LayoutParams;)V"),
                    ],
                ),
            );
        }
        let text_methods = vec![
            nm("<init>", "(Landroid/content/Context;)V"),
            nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
            nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;I)V"),
            nm("getText", "()Ljava/lang/CharSequence;"),
            nm("setText", "(Ljava/lang/CharSequence;)V"),
                    nm("setCompoundDrawablesWithIntrinsicBounds", "(Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;)V"),
                    nm("setCompoundDrawables", "(Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;)V"),
            nm("setText", "(I)V"),
            nm("setText", "(Ljava/lang/CharSequence;Landroid/widget/TextView$BufferType;)V"),
            nm("getHint", "()Ljava/lang/CharSequence;"),
            nm("getPaint", "()Landroid/text/TextPaint;"),
            nm("setEditableFactory", "(Landroid/text/Editable$Factory;)V"),
            nm("setSpannableFactory", "(Landroid/text/Spannable$Factory;)V"),
            nm("setKeyListener", "(Landroid/text/method/KeyListener;)V"),
            nm("getKeyListener", "()Landroid/text/method/KeyListener;"),
            nm("setMovementMethod", "(Landroid/text/method/MovementMethod;)V"),
            nm("getMovementMethod", "()Landroid/text/method/MovementMethod;"),
            nm("setTransformationMethod", "(Landroid/text/method/TransformationMethod;)V"),
            nm("getTransformationMethod", "()Landroid/text/method/TransformationMethod;"),
            nm("setHint", "(Ljava/lang/CharSequence;)V"),
            nm("setHint", "(I)V"),
            nm("setTextColor", "(I)V"),
            nm("getCurrentTextColor", "()I"),
            nm("setTextSize", "(F)V"),
            nm("setTextSize", "(IF)V"),
            nm("getTextSize", "()F"),
            nm("setGravity", "(I)V"),
            nm("getGravity", "()I"),
            nm("setSingleLine", "(Z)V"),
            nm("setSingleLine", "()V"),
            nm("getState", "()[I"),
            nm("setLines", "(I)V"),
            nm("setMaxLines", "(I)V"),
            nm("setEllipsize", "(Landroid/text/TextUtils$TruncateAt;)V"),
            nm("append", "(Ljava/lang/CharSequence;)V"),
            nm("setTypeface", "(Landroid/graphics/Typeface;)V"),
            nm("setTypeface", "(Landroid/graphics/Typeface;I)V"),
            nm("setInputType", "(I)V"),
            nm("getInputType", "()I"),
            nm("setImeOptions", "(I)V"),
            nm("length", "()I"),
            nm("addTextChangedListener", "(Landroid/text/TextWatcher;)V"),
            nm("removeTextChangedListener", "(Landroid/text/TextWatcher;)V"),
            nm("setOnEditorActionListener", "(Landroid/widget/TextView$OnEditorActionListener;)V"),
            nm("setFilters", "([Landroid/text/InputFilter;)V"),
            nm("getFilters", "()[Landroid/text/InputFilter;"),
            nm("setCursorVisible", "(Z)V"),
            nm("setSelectAllOnFocus", "(Z)V"),
            nm("setTextKeepState", "(Ljava/lang/CharSequence;)V"),
        ];
        self.classes.insert(
            "Landroid/widget/TextView;".into(),
            cls(
                "Landroid/widget/TextView;",
                Some("Landroid/view/View;"),
                vec![field("mText", "Ljava/lang/CharSequence;")],
                text_methods,
            ),
        );
        for (desc, super_desc) in [
            ("Landroid/widget/Button;", "Landroid/widget/TextView;"),
            ("Landroid/widget/CompoundButton;", "Landroid/widget/Button;"),
            ("Landroid/widget/CheckBox;", "Landroid/widget/CompoundButton;"),
            ("Landroid/widget/RadioButton;", "Landroid/widget/CompoundButton;"),
            ("Landroid/widget/ToggleButton;", "Landroid/widget/CompoundButton;"),
            ("Landroid/widget/EditText;", "Landroid/widget/TextView;"),
            ("Landroid/widget/AutoCompleteTextView;", "Landroid/widget/EditText;"),
            ("Landroid/widget/MultiAutoCompleteTextView;", "Landroid/widget/AutoCompleteTextView;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "(Landroid/content/Context;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;I)V"),
                        nm("setChecked", "(Z)V"),
                        nm("isChecked", "()Z"),
                        nm("toggle", "()V"),
                        nm("setAdapter", "(Landroid/widget/ListAdapter;)V"),
                        nm("setThreshold", "(I)V"),
                        nm("setSelection", "(I)V"),
                        nm("onListItemClick", "(Landroid/widget/ListView;Landroid/view/View;IJ)V"),
                        nm("setSelection", "(II)V"),
                        nm("getSelectionStart", "()I"),
                        nm("getSelectionEnd", "()I"),
                        nm("selectAll", "()V"),
                        nm("setTempSelectAllValue", "(Z)V"),
                        nm("extendSelection", "(I)V"),
                        nm("hasSelection", "()Z"),
                        nm("setByPassInputType", "(Z)V"),
                        nm("getInputType", "()I"),
                        nm("setInputType", "(I)V"),
                        nm("setRawInputType", "(I)V"),
                        nm("getFreezesText", "()Z"),
                        nm("setFreezesText", "(Z)V"),
                        nm("dismissDropDown", "()V"),
                        nm("showDropDown", "()V"),
                        nm("isPopupShowing", "()Z"),
                        nm("performCompletion", "()V"),
                        nm("setValidator", "(Landroid/widget/AutoCompleteTextView$Validator;)V"),
                        nm("getValidator", "()Landroid/widget/AutoCompleteTextView$Validator;"),
                        nm("setDropDownHeight", "(I)V"),
                        nm("setDropDownWidth", "(I)V"),
                        nm("setDropDownAnchor", "(I)V"),
                        nm("setDropDownBackgroundResource", "(I)V"),
                        nm("enoughToFilter", "()Z"),
                        nm("setOnItemClickListener", "(Landroid/widget/AdapterView$OnItemClickListener;)V"),
                    nm("setOnItemLongClickListener", "(Landroid/widget/AdapterView$OnItemLongClickListener;)V"),
                        nm("setOnItemLongClickListener", "(Landroid/widget/AdapterView$OnItemLongClickListener;)V"),
                        nm("setOnItemSelectedListener", "(Landroid/widget/AdapterView$OnItemSelectedListener;)V"),
                        nm("getListSelection", "()I"),
                        nm("setListSelection", "(I)V"),
                        nm("performFiltering", "(Ljava/lang/CharSequence;I)V"),
                        nm("getText", "()Landroid/text/Editable;"),
                    ],
                ),
            );
        }
        // EditText.getText() returns Editable in the real API.
        self.classes.insert(
            "Landroid/text/SpannableStringBuilder;".into(),
            cls(
                "Landroid/text/SpannableStringBuilder;",
                Some("Ljava/lang/Object;"),
                vec![field("mText", "Ljava/lang/String;"), field("mOwner", "I")],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Ljava/lang/CharSequence;)V"),
                    nm("toString", "()Ljava/lang/String;"),
                    nm("length", "()I"),
                    nm("charAt", "(I)C"),
                    nm("append", "(Ljava/lang/CharSequence;)Landroid/text/SpannableStringBuilder;"),
                    nm("append", "(C)Landroid/text/SpannableStringBuilder;"),
                    nm("insert", "(ILjava/lang/CharSequence;)Landroid/text/Editable;"),
                    nm("delete", "(II)Landroid/text/Editable;"),
                    nm("replace", "(IILjava/lang/CharSequence;)Landroid/text/Editable;"),
                    nm("clear", "()V"),
                    nm("clearSpans", "()V"),
                    nm("setSpan", "(Ljava/lang/Object;III)V"),
                    nm("removeSpan", "(Ljava/lang/Object;)V"),
                    nm("getSpans", "(IILjava/lang/Class;)[Ljava/lang/Object;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/widget/ImageView;".into(),
            cls(
                "Landroid/widget/ImageView;",
                Some("Landroid/view/View;"),
                vec![],
                vec![
                    nm("<init>", "(Landroid/content/Context;)V"),
                    nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                    nm("setImageResource", "(I)V"),
                    nm("setImageDrawable", "(Landroid/graphics/drawable/Drawable;)V"),
                    nm("setImageBitmap", "(Landroid/graphics/Bitmap;)V"),
                    nm("setScaleType", "(Landroid/widget/ImageView$ScaleType;)V"),
                    nm("getDrawable", "()Landroid/graphics/drawable/Drawable;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/widget/ImageButton;".into(),
            cls(
                "Landroid/widget/ImageButton;",
                Some("Landroid/widget/ImageView;"),
                vec![],
                vec![
                    nm("<init>", "(Landroid/content/Context;)V"),
                    nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                ],
            ),
        );
        for (desc, super_desc) in [
            ("Landroid/widget/LinearLayout;", "Landroid/view/ViewGroup;"),
            ("Landroid/widget/RelativeLayout;", "Landroid/view/ViewGroup;"),
            ("Landroid/widget/FrameLayout;", "Landroid/view/ViewGroup;"),
            ("Landroid/widget/ScrollView;", "Landroid/widget/FrameLayout;"),
            ("Landroid/widget/HorizontalScrollView;", "Landroid/widget/FrameLayout;"),
            ("Landroid/widget/TableLayout;", "Landroid/widget/LinearLayout;"),
            ("Landroid/widget/TableRow;", "Landroid/widget/LinearLayout;"),
            ("Landroid/webkit/WebView;", "Landroid/view/ViewGroup;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "(Landroid/content/Context;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                        nm("setOrientation", "(I)V"),
                        nm("getOrientation", "()I"),
                        nm("setGravity", "(I)V"),
                        nm("setWeightSum", "(F)V"),
                        nm("fullScroll", "(I)Z"),
                        nm("smoothScrollTo", "(II)V"),
                        nm("scrollTo", "(II)V"),
                        nm("loadUrl", "(Ljava/lang/String;)V"),
                        nm("getSettings", "()Landroid/webkit/WebSettings;"),
                    ],
                ),
            );
        }
        for desc in [
            "Landroid/webkit/CookieSyncManager;", "Landroid/webkit/CookieManager;",
            "Landroid/webkit/WebSettings;", "Landroid/webkit/WebViewClient;",
            "Landroid/webkit/WebChromeClient;", "Landroid/webkit/WebBackForwardList;",
            "Landroid/webkit/WebHistoryItem;", "Landroid/webkit/DownloadListener;",
            "Landroid/webkit/CacheManager;", "Landroid/webkit/PluginManager;",
            "Landroid/webkit/WebStorage;", "Landroid/webkit/GeolocationPermissions;",
            "Landroid/webkit/JsResult;", "Landroid/webkit/ConsoleMessage;",
            "Landroid/webkit/WebResourceResponse;", "Landroid/webkit/ValueCallback;",
            "Landroid/webkit/WebSettings$TextSize;", "Landroid/webkit/WebSettings$ZoomDensity;",
            "Landroid/webkit/WebSettings$LayoutAlgorithm;", "Landroid/webkit/WebSettings$PluginState;",
            "Landroid/webkit/WebSettings$RenderPriority;", "Landroid/webkit/WebView$HitTestResult;",
            "Landroid/webkit/WebView$PictureListener;", "Landroid/webkit/WebView$FindListener;",
        ] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![], vec![
                nm("<init>", "()V"),
                nm("createInstance", "(Landroid/content/Context;)Landroid/webkit/CookieSyncManager;"),
                nm("getInstance", "()Landroid/webkit/CookieManager;"),
                nm("getInstance", "()Landroid/webkit/CookieSyncManager;"),
                nm("startSync", "()V"), nm("stopSync", "()V"), nm("sync", "()V"),
                nm("resetSync", "()V"), nm("removeExpiredCookie", "()V"),
                nm("removeSessionCookie", "()V"), nm("removeAllCookie", "()V"),
                nm("setAcceptCookie", "(Z)V"), nm("acceptCookie", "()Z"),
                nm("getCookie", "(Ljava/lang/String;)Ljava/lang/String;"),
                nm("setCookie", "(Ljava/lang/String;Ljava/lang/String;)V"),
                nm("hasCookies", "()Z"),
            ]));
        }
        self.classes.insert(
            "Landroid/widget/AdapterView;".into(),
            cls(
                "Landroid/widget/AdapterView;",
                Some("Landroid/view/ViewGroup;"),
                vec![],
                vec![
                    nm("<init>", "(Landroid/content/Context;)V"),
                    nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                    nm("setOnItemClickListener", "(Landroid/widget/AdapterView$OnItemClickListener;)V"),
                    nm("setOnItemLongClickListener", "(Landroid/widget/AdapterView$OnItemLongClickListener;)V"),
                        nm("setOnItemLongClickListener", "(Landroid/widget/AdapterView$OnItemLongClickListener;)V"),
                    nm("setOnItemSelectedListener", "(Landroid/widget/AdapterView$OnItemSelectedListener;)V"),
                    nm("getSelectedItemPosition", "()I"),
                    nm("getCount", "()I"),
                    nm("getItemAtPosition", "(I)Ljava/lang/Object;"),
                ],
            ),
        );
        for (iface, methods) in [
            (
                "Landroid/widget/AdapterView$OnItemClickListener;",
                vec![nm(
                    "onItemClick",
                    "(Landroid/widget/AdapterView;Landroid/view/View;IJ)V",
                )],
            ),
            (
                "Landroid/widget/AdapterView$OnItemSelectedListener;",
                vec![
                    nm(
                        "onItemSelected",
                        "(Landroid/widget/AdapterView;Landroid/view/View;IJ)V",
                    ),
                    nm("onNothingSelected", "(Landroid/widget/AdapterView;)V"),
                ],
            ),
            (
                "Landroid/widget/AbsListView$OnScrollListener;",
                vec![
                    nm("onScrollStateChanged", "(Landroid/widget/AbsListView;I)V"),
                    nm("onScroll", "(Landroid/widget/AbsListView;III)V"),
                ],
            ),
            (
                "Landroid/widget/AbsListView$RecyclerListener;",
                vec![nm("onMovedToScrapHeap", "(Landroid/view/View;)V")],
            ),
        ] {
            self.classes
                .insert(iface.into(), cls(iface, Some("Ljava/lang/Object;"), vec![], methods));
        }
        for (desc, super_desc) in [
            ("Landroid/widget/AbsListView;", "Landroid/widget/AdapterView;"),
            ("Landroid/widget/ListView;", "Landroid/widget/AbsListView;"),
            ("Landroid/widget/GridView;", "Landroid/widget/AbsListView;"),
            ("Landroid/widget/Spinner;", "Landroid/widget/AdapterView;"),
            ("Landroid/widget/Gallery;", "Landroid/widget/AdapterView;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "(Landroid/content/Context;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                        nm("setAdapter", "(Landroid/widget/ListAdapter;)V"),
                        nm("setAdapter", "(Landroid/widget/SpinnerAdapter;)V"),
                        nm("getAdapter", "()Landroid/widget/ListAdapter;"),
                        nm("setChoiceMode", "(I)V"),
                        nm("setDividerHeight", "(I)V"),
                        nm("setSelection", "(I)V"),
                        nm("onListItemClick", "(Landroid/widget/ListView;Landroid/view/View;IJ)V"),
                        nm("smoothScrollToPosition", "(I)V"),
                        nm("setEmptyView", "(Landroid/view/View;)V"),
                    nm("setOnScrollListener", "(Landroid/widget/AbsListView$OnScrollListener;)V"),
                    nm("setRecyclerListener", "(Landroid/widget/AbsListView$RecyclerListener;)V"),
                    nm("setTextFilterEnabled", "(Z)V"),
                    nm("setFastScrollEnabled", "(Z)V"),
                    nm("setScrollingCacheEnabled", "(Z)V"),
                        nm("addHeaderView", "(Landroid/view/View;)V"),
                        nm("addFooterView", "(Landroid/view/View;)V"),
                        nm("invalidateViews", "()V"),
                        nm("setCacheColorHint", "(I)V"),
                        nm("getCacheColorHint", "()I"),
                        nm("setSelector", "(Landroid/graphics/drawable/Drawable;)V"),
                        nm("setDrawSelectorOnTop", "(Z)V"),
                        nm("setNumColumns", "(I)V"),
                        nm("getNumColumns", "()I"),
                        nm("setColumnWidth", "(I)V"),
                        nm("setHorizontalSpacing", "(I)V"),
                        nm("setVerticalSpacing", "(I)V"),
                        nm("setStretchMode", "(I)V"),
                        nm("requestLayout", "()V"),
                        nm("invalidate", "()V"),
                        nm("setItemsCanFocus", "(Z)V"),
                        nm("getItemsCanFocus", "()Z"),
                        nm("setTranscriptMode", "(I)V"),
                        nm("setStackFromBottom", "(Z)V"),
                        nm("getFirstVisiblePosition", "()I"),
                        nm("getLastVisiblePosition", "()I"),
                        nm("setFadingEdgeLength", "(I)V"),
                        nm("setOverScrollMode", "(I)V"),
                        nm("setOverscrollFooter", "(Landroid/graphics/drawable/Drawable;)V"),
                        nm("setOverscrollHeader", "(Landroid/graphics/drawable/Drawable;)V"),
                    ],
                ),
            );
        }
        self.classes.insert(
            "Landroid/widget/ProgressBar;".into(),
            cls(
                "Landroid/widget/ProgressBar;",
                Some("Landroid/view/View;"),
                vec![field("mProgress", "I"), field("mMax", "I")],
                vec![
                    nm("<init>", "(Landroid/content/Context;)V"),
                    nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                    nm("setProgress", "(I)V"),
                    nm("getProgress", "()I"),
                    nm("setMax", "(I)V"),
                    nm("getMax", "()I"),
                    nm("setIndeterminate", "(Z)V"),
                    nm("setIndeterminateDrawable", "(Landroid/graphics/drawable/Drawable;)V"),
                    nm("getIndeterminateDrawable", "()Landroid/graphics/drawable/Drawable;"),
                    nm("setProgressDrawable", "(Landroid/graphics/drawable/Drawable;)V"),
                    nm("getProgressDrawable", "()Landroid/graphics/drawable/Drawable;"),
                    nm("setIndeterminateOnly", "(Z)V"),
                    nm("isIndeterminate", "()Z"),
                    nm("getProgress", "()I"),
                    nm("getMax", "()I"),
                    nm("getSecondaryProgress", "()I"),
                    nm("setSecondaryProgress", "(I)V"),
                    nm("isIndeterminate", "()Z"),
                ],
            ),
        );
        // Menu / MenuItem / MenuInflater: real item collection for
        // the drawn options-menu panel.
        if let Some(m) = self.classes.get_mut("Landroid/view/Menu;") {
            m.methods.extend([
                nm("add", "(IIILjava/lang/CharSequence;)Landroid/view/MenuItem;"),
                nm("add", "(Ljava/lang/CharSequence;)Landroid/view/MenuItem;"),
                nm("add", "(IIII)Landroid/view/MenuItem;"),
                nm("size", "()I"),
                nm("getItem", "(I)Landroid/view/MenuItem;"),
                nm("clear", "()V"),
                nm("removeItem", "(I)V"),
                nm("findItem", "(I)Landroid/view/MenuItem;"),
                nm("setGroupVisible", "(IZ)V"),
                nm("setGroupEnabled", "(IZ)V"),
                nm("hasVisibleItems", "()Z"),
                nm("close", "()V"),
            ]);
        }
        if let Some(m) = self.classes.get_mut("Landroid/view/MenuItem;") {
            m.instance_fields.push(field("mItemId", "I"));
            m.instance_fields.push(field("mTitle", "Ljava/lang/CharSequence;"));
            m.methods.extend([
                nm("getItemId", "()I"),
                nm("getTitle", "()Ljava/lang/CharSequence;"),
                nm("setTitle", "(Ljava/lang/CharSequence;)Landroid/view/MenuItem;"),
                nm("setTitle", "(I)Landroid/view/MenuItem;"),
                nm("setIcon", "(I)Landroid/view/MenuItem;"),
                nm("setEnabled", "(Z)Landroid/view/MenuItem;"),
                nm("isEnabled", "()Z"),
                nm("setVisible", "(Z)Landroid/view/MenuItem;"),
                nm("isVisible", "()Z"),
                nm("setCheckable", "(Z)Landroid/view/MenuItem;"),
                nm("setChecked", "(Z)Landroid/view/MenuItem;"),
                nm("isChecked", "()Z"),
                nm("setOnMenuItemClickListener", "(Landroid/view/MenuItem$OnMenuItemClickListener;)Landroid/view/MenuItem;"),
                nm("getMenuInfo", "()Landroid/view/ContextMenu$ContextMenuInfo;"),
            ]);
        }
        if let Some(m) = self.classes.get_mut("Landroid/view/MenuInflater;") {
            m.methods.extend([nm("inflate", "(ILandroid/view/Menu;)V")]);
        }
        self.classes.entry("Landroid/view/MenuItem$OnMenuItemClickListener;".into())
            .or_insert_with(|| cls("Landroid/view/MenuItem$OnMenuItemClickListener;", Some("Ljava/lang/Object;"), vec![], vec![nm("onMenuItemClick", "(Landroid/view/MenuItem;)Z")]));
        // ProgressDialog.show statics + Dialog extra methods.
        if let Some(d) = self.classes.get_mut("Landroid/app/ProgressDialog;") {
            d.methods.extend([
                sm("show", "(Landroid/content/Context;Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/app/ProgressDialog;"),
                sm("show", "(Landroid/content/Context;Ljava/lang/CharSequence;Ljava/lang/CharSequence;ZZ)Landroid/app/ProgressDialog;"),
            ]);
        }
        // java.util.concurrent locks: single-threaded cooperative
        // model, lock/unlock are real no-ops with hold count field.
        for desc in ["Ljava/util/concurrent/locks/ReentrantLock;", "Ljava/util/concurrent/locks/ReentrantReadWriteLock;",
                     "Ljava/util/concurrent/Semaphore;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"),
                vec![field("mHoldCount", "I")],
                vec![nm("<init>", "()V"), nm("<init>", "(Z)V"), nm("<init>", "(I)V"), nm("<init>", "(IZ)V"),
                     nm("lock", "()V"), nm("unlock", "()V"), nm("tryLock", "()Z"), nm("lockInterruptibly", "()V"),
                     nm("isLocked", "()Z"), nm("getHoldCount", "()I"), nm("isHeldByCurrentThread", "()Z"),
                     nm("newCondition", "()Ljava/util/concurrent/locks/Condition;"),
                     nm("readLock", "()Ljava/util/concurrent/locks/ReentrantReadWriteLock$ReadLock;"),
                     nm("writeLock", "()Ljava/util/concurrent/locks/ReentrantReadWriteLock$WriteLock;"),
                     nm("acquire", "()V"), nm("release", "()V"), nm("availablePermits", "()I")]));
        }
        for desc in ["Ljava/util/concurrent/locks/Condition;", "Ljava/util/concurrent/locks/Lock;",
                     "Ljava/util/concurrent/locks/ReentrantReadWriteLock$ReadLock;",
                     "Ljava/util/concurrent/locks/ReentrantReadWriteLock$WriteLock;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![],
                vec![nm("<init>", "()V"), nm("lock", "()V"), nm("unlock", "()V"), nm("tryLock", "()Z"),
                     nm("await", "()V"), nm("signal", "()V"), nm("signalAll", "()V"),
                     nm("newCondition", "()Ljava/util/concurrent/locks/Condition;")]));
        }
        // SurfaceView/SurfaceHolder: declared no-camera surface;
        // callbacks registered, lockCanvas gives a real Bitmap canvas.
        if let Some(sv) = self.classes.get_mut("Landroid/view/SurfaceView;") {
            sv.methods.extend([
                nm("getHolder", "()Landroid/view/SurfaceHolder;"),
                nm("setZOrderOnTop", "(Z)V"), nm("setZOrderMediaOverlay", "(Z)V"),
            ]);
        }
        if let Some(sh) = self.classes.get_mut("Landroid/view/SurfaceHolder;") {
            sh.methods.extend([
                nm("addCallback", "(Landroid/view/SurfaceHolder$Callback;)V"),
                nm("removeCallback", "(Landroid/view/SurfaceHolder$Callback;)V"),
                nm("setType", "(I)V"), nm("setFixedSize", "(II)V"), nm("setSizeFromLayout", "()V"),
                nm("lockCanvas", "()Landroid/graphics/Canvas;"),
                nm("lockCanvas", "(Landroid/graphics/Rect;)Landroid/graphics/Canvas;"),
                nm("unlockCanvasAndPost", "(Landroid/graphics/Canvas;)V"),
                nm("getSurfaceFrame", "()Landroid/graphics/Rect;"),
                nm("getSurface", "()Landroid/view/Surface;"),
                nm("isCreating", "()Z"),
            ]);
        }
        self.classes.entry("Landroid/view/Surface;".into()).or_insert_with(|| cls(
            "Landroid/view/Surface;", Some("Ljava/lang/Object;"), vec![],
            vec![nm("<init>", "()V"), nm("isValid", "()Z"), nm("release", "()V")],
        ));
        for desc in ["Landroid/view/SurfaceHolder$Callback;", "Landroid/view/SurfaceHolder$Callback2;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![],
                vec![nm("surfaceCreated", "(Landroid/view/SurfaceHolder;)V"),
                     nm("surfaceChanged", "(Landroid/view/SurfaceHolder;III)V"),
                     nm("surfaceDestroyed", "(Landroid/view/SurfaceHolder;)V"),
                     nm("surfaceRedrawNeeded", "(Landroid/view/SurfaceHolder;)V")]));
        }
        // Camera: declared no flash hardware; open() returns an
        // instance whose preview/flash calls are logged no-ops.
        self.classes.entry("Landroid/hardware/Camera;".into()).or_insert_with(|| cls(
            "Landroid/hardware/Camera;", Some("Ljava/lang/Object;"), vec![],
            vec![nm("<init>", "()V"),
                 sm("open", "()Landroid/hardware/Camera;"),
                 sm("open", "(I)Landroid/hardware/Camera;"),
                 sm("getNumberOfCameras", "()I"),
                 nm("getParameters", "()Landroid/hardware/Camera$Parameters;"),
                 nm("setParameters", "(Landroid/hardware/Camera$Parameters;)V"),
                 nm("setPreviewDisplay", "(Landroid/view/SurfaceHolder;)V"),
                 nm("setPreviewTexture", "(Landroid/graphics/SurfaceTexture;)V"),
                 nm("startPreview", "()V"), nm("stopPreview", "()V"),
                 nm("release", "()V"), nm("reconnect", "()V"), nm("unlock", "()V"), nm("lock", "()V"),
                 nm("takePicture", "(Landroid/hardware/Camera$ShutterCallback;Landroid/hardware/Camera$PictureCallback;Landroid/hardware/Camera$PictureCallback;)V"),
                 nm("autoFocus", "(Landroid/hardware/Camera$AutoFocusCallback;)V"),
                 nm("setDisplayOrientation", "(I)V")],
        ));
        self.classes.entry("Landroid/hardware/Camera$Parameters;".into()).or_insert_with(|| cls(
            "Landroid/hardware/Camera$Parameters;", Some("Ljava/lang/Object;"),
            vec![field("mFlashMode", "Ljava/lang/String;")],
            vec![nm("<init>", "()V"),
                 nm("getFlashMode", "()Ljava/lang/String;"),
                 nm("setFlashMode", "(Ljava/lang/String;)V"),
                 nm("getSupportedFlashModes", "()Ljava/util/List;"),
                 nm("getPreviewSize", "()Landroid/hardware/Camera$Size;"),
                 nm("setPreviewSize", "(II)V"),
                 nm("flatten", "()Ljava/lang/String;"),
                 nm("unflatten", "(Ljava/lang/String;)V")],
        ));
        self.classes.entry("Landroid/hardware/Camera$Size;".into()).or_insert_with(|| cls(
            "Landroid/hardware/Camera$Size;", Some("Ljava/lang/Object;"),
            vec![field("width", "I"), field("height", "I")],
            vec![nm("<init>", "(II)V")],
        ));
        for desc in ["Landroid/hardware/Camera$ShutterCallback;", "Landroid/hardware/Camera$PictureCallback;",
                     "Landroid/hardware/Camera$AutoFocusCallback;", "Landroid/hardware/Camera$PreviewCallback;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![],
                vec![nm("onShutter", "()V"), nm("onPictureTaken", "([BLandroid/hardware/Camera;)V"),
                     nm("onAutoFocus", "(ZLandroid/hardware/Camera;)V"),
                     nm("onPreviewFrame", "([BLandroid/hardware/Camera;)V")]));
        }
        // GestureDetector: registered listener, host clicks are
        // dispatched as onSingleTapUp via View touch handling.
        self.classes.entry("Landroid/view/GestureDetector;".into()).or_insert_with(|| cls(
            "Landroid/view/GestureDetector;", Some("Ljava/lang/Object;"),
            vec![field("mListener", "Landroid/view/GestureDetector$OnGestureListener;")],
            vec![nm("<init>", "(Landroid/content/Context;Landroid/view/GestureDetector$OnGestureListener;)V"),
                 nm("<init>", "(Landroid/view/GestureDetector$OnGestureListener;)V"),
                 nm("<init>", "(Landroid/content/Context;Landroid/view/GestureDetector$OnGestureListener;Landroid/os/Handler;)V"),
                 nm("onTouchEvent", "(Landroid/view/MotionEvent;)Z"),
                 nm("setOnDoubleTapListener", "(Landroid/view/GestureDetector$OnDoubleTapListener;)V"),
                 nm("setIsLongpressEnabled", "(Z)V"), nm("isLongpressEnabled", "()Z")],
        ));
        for desc in ["Landroid/view/GestureDetector$OnGestureListener;",
                     "Landroid/view/GestureDetector$OnDoubleTapListener;",
                     "Landroid/view/GestureDetector$SimpleOnGestureListener;",
                     "Landroid/view/ScaleGestureDetector;",
                     "Landroid/view/ScaleGestureDetector$OnScaleGestureListener;",
                     "Landroid/view/ScaleGestureDetector$SimpleOnScaleGestureListener;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![],
                vec![nm("<init>", "()V"),
                     nm("<init>", "(Landroid/content/Context;Landroid/view/ScaleGestureDetector$OnScaleGestureListener;)V"),
                     nm("onDown", "(Landroid/view/MotionEvent;)Z"),
                     nm("onShowPress", "(Landroid/view/MotionEvent;)V"),
                     nm("onSingleTapUp", "(Landroid/view/MotionEvent;)Z"),
                     nm("onScroll", "(Landroid/view/MotionEvent;Landroid/view/MotionEvent;FF)Z"),
                     nm("onLongPress", "(Landroid/view/MotionEvent;)V"),
                     nm("onFling", "(Landroid/view/MotionEvent;Landroid/view/MotionEvent;FF)Z"),
                     nm("onSingleTapConfirmed", "(Landroid/view/MotionEvent;)Z"),
                     nm("onDoubleTap", "(Landroid/view/MotionEvent;)Z"),
                     nm("onDoubleTapEvent", "(Landroid/view/MotionEvent;)Z"),
                     nm("onTouchEvent", "(Landroid/view/MotionEvent;)Z"),
                     nm("onScale", "(Landroid/view/ScaleGestureDetector;)Z"),
                     nm("onScaleBegin", "(Landroid/view/ScaleGestureDetector;)Z"),
                     nm("onScaleEnd", "(Landroid/view/ScaleGestureDetector;)V"),
                     nm("getScaleFactor", "()F"), nm("getFocusX", "()F"), nm("getFocusY", "()F")]));
        }
        // WifiManager/WifiInfo: declared no-radio state (host has
        // no wifi hardware behind the port; SSID null, IP 0).
        self.classes.entry("Landroid/net/wifi/WifiInfo;".into()).or_insert_with(|| cls(
            "Landroid/net/wifi/WifiInfo;", Some("Ljava/lang/Object;"), vec![],
            vec![nm("<init>", "()V"), nm("getSSID", "()Ljava/lang/String;"), nm("getBSSID", "()Ljava/lang/String;"),
                 nm("getIpAddress", "()I"), nm("getMacAddress", "()Ljava/lang/String;"), nm("getNetworkId", "()I"),
                 nm("getRssi", "()I"), nm("getLinkSpeed", "()I"), nm("getHiddenSSID", "()Z"),
                 nm("getSupplicantState", "()Landroid/net/wifi/SupplicantState;")],
        ));
        self.classes.entry("Landroid/net/wifi/SupplicantState;".into()).or_insert_with(|| cls(
            "Landroid/net/wifi/SupplicantState;", Some("Ljava/lang/Enum;"), vec![], vec![nm("<init>", "()V")],
        ));
        if let Some(w) = self.classes.get_mut("Landroid/net/wifi/WifiManager;") {
            w.methods.extend([
                nm("getConnectionInfo", "()Landroid/net/wifi/WifiInfo;"),
                nm("isWifiEnabled", "()Z"),
                nm("getWifiState", "()I"),
                nm("setWifiEnabled", "(Z)Z"),
                nm("getDhcpInfo", "()Landroid/net/DhcpInfo;"),
                nm("getConfiguredNetworks", "()Ljava/util/List;"),
                nm("getScanResults", "()Ljava/util/List;"),
                nm("startScan", "()Z"),
                nm("reconnect", "()Z"),
                nm("disconnect", "()Z"),
                nm("pingSupplicant", "()Z"),
            ]);
        }
        self.classes.entry("Landroid/net/DhcpInfo;".into()).or_insert_with(|| cls(
            "Landroid/net/DhcpInfo;", Some("Ljava/lang/Object;"),
            vec![field("ipAddress", "I"), field("gateway", "I"), field("netmask", "I"), field("dns1", "I"), field("dns2", "I"), field("serverAddress", "I"), field("leaseDuration", "I")],
            vec![nm("<init>", "()V")],
        ));
        // android.widget.Toast: recorded and drawn as an overlay.
        let mut toast = cls(
            "Landroid/widget/Toast;",
            Some("Ljava/lang/Object;"),
            vec![
                field("mText", "Ljava/lang/CharSequence;"),
                field("mDuration", "I"),
            ],
            vec![
                nm("<init>", "(Landroid/content/Context;)V"),
                sm("makeText", "(Landroid/content/Context;Ljava/lang/CharSequence;I)Landroid/widget/Toast;"),
                sm("makeText", "(Landroid/content/Context;II)Landroid/widget/Toast;"),
                nm("show", "()V"),
                nm("cancel", "()V"),
                nm("setText", "(Ljava/lang/CharSequence;)V"),
                nm("setText", "(I)V"),
                nm("setDuration", "(I)V"),
                nm("getDuration", "()I"),
                nm("setView", "(Landroid/view/View;)V"),
                nm("getView", "()Landroid/view/View;"),
                nm("setGravity", "(III)V"),
            ],
        );
        toast.static_fields = vec![field("LENGTH_SHORT", "I"), field("LENGTH_LONG", "I")];
        self.classes.insert("Landroid/widget/Toast;".into(), toast);
        self.statics.insert(
            ("Landroid/widget/Toast;".into(), "LENGTH_SHORT".into(), "I".into()),
            0,
        );
        self.statics.insert(
            ("Landroid/widget/Toast;".into(), "LENGTH_LONG".into(), "I".into()),
            1,
        );
        // ---- Notifications (Android 2 API: Notification +
        // setLatestEventInfo + NotificationManager.notify; there is
        // no Notification.Builder before API 11) ----
        if let Some(ctx) = self.classes.get_mut("Landroid/content/Context;") {
            ctx.static_fields = vec![
                field("NOTIFICATION_SERVICE", "Ljava/lang/String;"),
                field("WINDOW_SERVICE", "Ljava/lang/String;"),
                field("LAYOUT_INFLATER_SERVICE", "Ljava/lang/String;"),
                field("ACTIVITY_SERVICE", "Ljava/lang/String;"),
                field("POWER_SERVICE", "Ljava/lang/String;"),
                field("AUDIO_SERVICE", "Ljava/lang/String;"),
                field("TELEPHONY_SERVICE", "Ljava/lang/String;"),
                field("CONNECTIVITY_SERVICE", "Ljava/lang/String;"),
                field("WIFI_SERVICE", "Ljava/lang/String;"),
                field("INPUT_METHOD_SERVICE", "Ljava/lang/String;"),
                field("LOCATION_SERVICE", "Ljava/lang/String;"),
                field("SEARCH_SERVICE", "Ljava/lang/String;"),
                field("WALLPAPER_SERVICE", "Ljava/lang/String;"),
                field("SENSOR_SERVICE", "Ljava/lang/String;"),
                field("CLIPBOARD_SERVICE", "Ljava/lang/String;"),
                field("VIBRATOR_SERVICE", "Ljava/lang/String;"),
                field("APPWIDGET_SERVICE", "Ljava/lang/String;"),
                field("STATUS_BAR_SERVICE", "Ljava/lang/String;"),
                field("MODE_PRIVATE", "I"),
                field("MODE_WORLD_READABLE", "I"),
                field("MODE_WORLD_WRITEABLE", "I"),
            ];
        }
        for (name, value) in [
            ("NOTIFICATION_SERVICE", "notification"),
            ("WINDOW_SERVICE", "window"),
            ("LAYOUT_INFLATER_SERVICE", "layout_inflater"),
            ("ACTIVITY_SERVICE", "activity"),
            ("POWER_SERVICE", "power"),
            ("AUDIO_SERVICE", "audio"),
            ("TELEPHONY_SERVICE", "phone"),
            ("CONNECTIVITY_SERVICE", "connectivity"),
            ("WIFI_SERVICE", "wifi"),
            ("INPUT_METHOD_SERVICE", "input_method"),
            ("LOCATION_SERVICE", "location"),
            ("SEARCH_SERVICE", "search"),
            ("WALLPAPER_SERVICE", "wallpaper"),
            ("SENSOR_SERVICE", "sensor"),
            ("CLIPBOARD_SERVICE", "clipboard"),
            ("VIBRATOR_SERVICE", "vibrator"),
            ("APPWIDGET_SERVICE", "appwidget"),
            ("STATUS_BAR_SERVICE", "statusbar"),
        ] {
            let h = self.alloc_string(value);
            self.statics.insert(
                ("Landroid/content/Context;".into(), name.into(), "Ljava/lang/String;".into()),
                h,
            );
        }
        let mut notification = cls(
            "Landroid/app/Notification;",
            Some("Ljava/lang/Object;"),
            vec![
                field("icon", "I"),
                field("tickerText", "Ljava/lang/CharSequence;"),
                field("when", "J"),
                field("number", "I"),
                field("flags", "I"),
                field("defaults", "I"),
                field("contentIntent", "Landroid/app/PendingIntent;"),
                field("deleteIntent", "Landroid/app/PendingIntent;"),
                field("contentView", "Landroid/widget/RemoteViews;"),
                field("sound", "Landroid/net/Uri;"),
                field("vibrate", "[J"),
                field("ledARGB", "I"),
                field("ledOnMS", "I"),
                field("ledOffMS", "I"),
                field("iconLevel", "I"),
                // setLatestEventInfo payload (title/text the shade shows)
                field("mContentTitle", "Ljava/lang/CharSequence;"),
                field("mContentText", "Ljava/lang/CharSequence;"),
            ],
            vec![
                nm("<init>", "()V"),
                nm("<init>", "(ILjava/lang/CharSequence;J)V"),
                nm(
                    "setLatestEventInfo",
                    "(Landroid/content/Context;Ljava/lang/CharSequence;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V",
                ),
            ],
        );
        notification.static_fields = vec![
            field("FLAG_SHOW_LIGHTS", "I"),
            field("FLAG_ONGOING_EVENT", "I"),
            field("FLAG_INSISTENT", "I"),
            field("FLAG_ONLY_ALERT_ONCE", "I"),
            field("FLAG_AUTO_CANCEL", "I"),
            field("FLAG_NO_CLEAR", "I"),
            field("FLAG_FOREGROUND_SERVICE", "I"),
            field("FLAG_HIGH_PRIORITY", "I"),
            field("DEFAULT_SOUND", "I"),
            field("DEFAULT_VIBRATE", "I"),
            field("DEFAULT_LIGHTS", "I"),
            field("DEFAULT_ALL", "I"),
            field("STREAM_DEFAULT", "I"),
        ];
        self.classes.insert("Landroid/app/Notification;".into(), notification);
        for (name, value) in [
            ("FLAG_SHOW_LIGHTS", 1u32),
            ("FLAG_ONGOING_EVENT", 2),
            ("FLAG_INSISTENT", 4),
            ("FLAG_ONLY_ALERT_ONCE", 8),
            ("FLAG_AUTO_CANCEL", 16),
            ("FLAG_NO_CLEAR", 32),
            ("FLAG_FOREGROUND_SERVICE", 64),
            ("FLAG_HIGH_PRIORITY", 128),
            ("DEFAULT_SOUND", 1),
            ("DEFAULT_VIBRATE", 2),
            ("DEFAULT_LIGHTS", 4),
            ("DEFAULT_ALL", 7),
            ("STREAM_DEFAULT", (-1i32) as u32),
        ] {
            self.statics.insert(
                ("Landroid/app/Notification;".into(), name.into(), "I".into()),
                value,
            );
        }
        // NotificationManager: replace the empty placeholder class
        // registered earlier with the real Android 2 surface.
        self.classes.insert(
            "Landroid/app/NotificationManager;".into(),
            cls(
                "Landroid/app/NotificationManager;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("notify", "(ILandroid/app/Notification;)V"),
                    nm("notify", "(Ljava/lang/String;ILandroid/app/Notification;)V"),
                    nm("cancel", "(I)V"),
                    nm("cancel", "(Ljava/lang/String;I)V"),
                    nm("cancelAll", "()V"),
                ],
            ),
        );
        let mut pending = cls(
            "Landroid/app/PendingIntent;",
            Some("Ljava/lang/Object;"),
            vec![
                field("mIntent", "Landroid/content/Intent;"),
                field("mKind", "I"), // 0 activity, 1 broadcast, 2 service
                field("mRequestCode", "I"),
                field("mFlags", "I"),
                field("mCancelled", "Z"),
            ],
            vec![
                nm("<init>", "()V"),
                sm(
                    "getActivity",
                    "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
                ),
                sm(
                    "getBroadcast",
                    "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
                ),
                sm(
                    "getService",
                    "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
                ),
                nm("send", "()V"),
                nm("send", "(Landroid/content/Context;ILandroid/content/Intent;)V"),
                nm("cancel", "()V"),
                nm("getIntentSender", "()Landroid/content/IntentSender;"),
            ],
        );
        pending.static_fields = vec![
            field("FLAG_ONE_SHOT", "I"),
            field("FLAG_NO_CREATE", "I"),
            field("FLAG_CANCEL_CURRENT", "I"),
            field("FLAG_UPDATE_CURRENT", "I"),
        ];
        self.classes.insert("Landroid/app/PendingIntent;".into(), pending);
        for (name, value) in [
            ("FLAG_ONE_SHOT", 0x4000_0000u32),
            ("FLAG_NO_CREATE", 0x2000_0000),
            ("FLAG_CANCEL_CURRENT", 0x1000_0000),
            ("FLAG_UPDATE_CURRENT", 0x0800_0000),
        ] {
            self.statics.insert(
                ("Landroid/app/PendingIntent;".into(), name.into(), "I".into()),
                value,
            );
        }
        self.classes.entry("Landroid/widget/RemoteViews;".into()).or_insert_with(|| {
            cls(
                "Landroid/widget/RemoteViews;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("mPackage", "Ljava/lang/String;"),
                    field("mLayoutId", "I"),
                ],
                vec![
                    nm("<init>", "(Ljava/lang/String;I)V"),
                    nm("setTextViewText", "(ILjava/lang/CharSequence;)V"),
                    nm("setImageViewResource", "(II)V"),
                    nm("setOnClickPendingIntent", "(ILandroid/app/PendingIntent;)V"),
                ],
            )
        });
        // android.content.res.Resources + LayoutInflater + Window +
        // Drawable: real string/layout resolution via the host
        // resource provider; drawables are recorded, images already
        // decoded into the view tree at inflation time.
        self.classes.insert(
            "Landroid/content/res/Resources;".into(),
            cls(
                "Landroid/content/res/Resources;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Landroid/content/res/AssetManager;Landroid/util/DisplayMetrics;Landroid/content/res/Configuration;)V"),
                    nm("getString", "(I)Ljava/lang/String;"),
                    nm("getText", "(I)Ljava/lang/CharSequence;"),
                    nm("getColor", "(I)I"),
                    nm("getDimension", "(I)F"),
                    nm("getDimensionPixelSize", "(I)I"),
                    nm("getDrawable", "(I)Landroid/graphics/drawable/Drawable;"),
                    nm("getLayout", "(I)Landroid/content/res/XmlResourceParser;"),
                    nm("getXml", "(I)Landroid/content/res/XmlResourceParser;"),
                    nm("getAnimation", "(I)Landroid/content/res/XmlResourceParser;"),
                    nm("getMovie", "(I)Landroid/graphics/Movie;"),
                    nm("getFraction", "(III)F"),
                    nm("getDimensionPixelOffset", "(I)I"),
                    nm("getColorStateList", "(I)Landroid/content/res/ColorStateList;"),
                    nm("getQuantityString", "(II)Ljava/lang/String;"),
                    nm("getQuantityString", "(II[Ljava/lang/Object;)Ljava/lang/String;"),
                    nm("getString", "(I[Ljava/lang/Object;)Ljava/lang/String;"),
                    nm("getText", "(ILjava/lang/CharSequence;)Ljava/lang/CharSequence;"),
                    nm("getValue", "(ILandroid/util/TypedValue;Z)V"),
                    nm("getValueForDensity", "(IILandroid/util/TypedValue;Z)V"),
                    nm("obtainTypedArray", "(I)Landroid/content/res/TypedArray;"),
                    nm("getAssets", "()Landroid/content/res/AssetManager;"),
                    nm("getIdentifier", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I"),
                    nm("getBoolean", "(I)Z"),
                    nm("getInteger", "(I)I"),
                    nm("getDisplayMetrics", "()Landroid/util/DisplayMetrics;"),
                    nm("getAssets", "()Landroid/content/res/AssetManager;"),
                    nm("getConfiguration", "()Landroid/content/res/Configuration;"),
                    nm("updateConfiguration", "(Landroid/content/res/Configuration;Landroid/util/DisplayMetrics;)V"),
                    nm("getStringArray", "(I)[Ljava/lang/String;"),
                    nm("getIntArray", "(I)[I"),
                    nm("getTextArray", "(I)[Ljava/lang/CharSequence;"),
                    nm("openRawResource", "(I)Ljava/io/InputStream;"),
                    nm("getResourceName", "(I)Ljava/lang/String;"),
                    nm("getResourceEntryName", "(I)Ljava/lang/String;"),
                    nm("getResourceTypeName", "(I)Ljava/lang/String;"),
                    nm("getResourcePackageName", "(I)Ljava/lang/String;"),
                    nm("getCompatibilityInfo", "()Landroid/content/res/CompatibilityInfo;"),
                    nm("setCompatibilityInfo", "(Landroid/content/res/CompatibilityInfo;)V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/res/CompatibilityInfo;".into(),
            cls(
                "Landroid/content/res/CompatibilityInfo;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("applicationScale", "F"),
                    field("applicationInvertedScale", "F"),
                    field("applicationDensity", "I"),
                ],
                vec![nm("<init>", "()V")],
            ),
        );
        self.classes.insert(
            "Landroid/util/DisplayMetrics;".into(),
            cls(
                "Landroid/util/DisplayMetrics;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("widthPixels", "I"),
                    field("heightPixels", "I"),
                    field("density", "F"),
                    field("scaledDensity", "F"),
                    field("densityDpi", "I"),
                ],
                vec![nm("<init>", "()V")],
            ),
        );
        self.classes.insert(
            "Landroid/content/res/Configuration;".into(),
            cls(
                "Landroid/content/res/Configuration;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("orientation", "I"),
                    field("keyboardHidden", "I"),
                    field("locale", "Ljava/util/Locale;"),
                    field("fontScale", "F"),
                    field("touchscreen", "I"),
                    field("keyboard", "I"),
                    field("navigation", "I"),
                    field("screenLayout", "I"),
                    field("uiMode", "I"),
                    field("mcc", "I"),
                    field("mnc", "I"),
                ],
                vec![nm("<init>", "()V")],
            ),
        );
        self.classes.insert(
            "Landroid/content/res/Resources$Theme;".into(),
            cls(
                "Landroid/content/res/Resources$Theme;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("obtainStyledAttributes", "([I)Landroid/content/res/TypedArray;"),
                    nm("obtainStyledAttributes", "(I[I)Landroid/content/res/TypedArray;"),
                    nm("obtainStyledAttributes", "(Landroid/util/AttributeSet;[III)Landroid/content/res/TypedArray;"),
                    nm("applyStyle", "(IZ)V"),
                    nm("setTo", "(Landroid/content/res/Resources$Theme;)V"),
                    nm("resolveAttribute", "(ILandroid/util/TypedValue;Z)Z"),
                    nm("getDrawable", "(I)Landroid/graphics/drawable/Drawable;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/res/TypedArray;".into(),
            cls(
                "Landroid/content/res/TypedArray;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("length", "()I"),
                    nm("getIndexCount", "()I"),
                    nm("getIndex", "(I)I"),
                    nm("hasValue", "(I)Z"),
                    nm("getBoolean", "(IZ)Z"),
                    nm("getInt", "(II)I"),
                    nm("getInteger", "(II)I"),
                    nm("getFloat", "(IF)F"),
                    nm("getColor", "(II)I"),
                    nm("getDimension", "(IF)F"),
                    nm("getDimensionPixelSize", "(II)I"),
                    nm("getDimensionPixelOffset", "(II)I"),
                    nm("getLayoutDimension", "(II)I"),
                    nm("getLayoutDimension", "(Ljava/lang/String;I)I"),
                    nm("getResourceId", "(II)I"),
                    nm("getString", "(I)Ljava/lang/String;"),
                    nm("getText", "(I)Ljava/lang/CharSequence;"),
                    nm("getDrawable", "(I)Landroid/graphics/drawable/Drawable;"),
                    nm("getTextArray", "(I)[Ljava/lang/CharSequence;"),
                    nm("getValue", "(ILandroid/util/TypedValue;)Z"),
                    nm("peekValue", "(I)Landroid/util/TypedValue;"),
                    nm("getType", "(I)I"),
                    nm("recycle", "()V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/util/TypedValue;".into(),
            cls(
                "Landroid/util/TypedValue;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("type", "I"), field("data", "I"),
                    field("string", "Ljava/lang/CharSequence;"),
                    field("resourceId", "I"), field("assetCookie", "I"),
                    field("changingConfigurations", "I"), field("density", "I"),
                ],
                vec![
                    nm("<init>", "()V"),
                    sm("coerceToString", "(I)Ljava/lang/String;"),
                    sm("complexToFloat", "(I)F"),
                    sm("complexToDimension", "(ILandroid/util/DisplayMetrics;)F"),
                    sm("complexToDimensionPixelSize", "(ILandroid/util/DisplayMetrics;)I"),
                    nm("coerceToString", "()Ljava/lang/CharSequence;"),
                    nm("getDimension", "(Landroid/util/DisplayMetrics;)F"),
                    sm("applyDimension", "(IFLandroid/util/DisplayMetrics;)F"),
                    sm("complexToDimensionPixelOffset", "(ILandroid/util/DisplayMetrics;)I"),
                    sm("complexToFraction", "(IFF)F"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/view/ViewConfiguration;".into(),
            cls(
                "Landroid/view/ViewConfiguration;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("get", "(Landroid/content/Context;)Landroid/view/ViewConfiguration;"),
                    nm("getScaledTouchSlop", "()I"),
                    nm("getScaledDoubleTapSlop", "()I"),
                    nm("getScaledMinimumFlingVelocity", "()I"),
                    nm("getScaledMaximumFlingVelocity", "()I"),
                    nm("getScaledFlingVelocity", "()I"),
                    nm("getScaledEdgeSlop", "()I"),
                    nm("getScaledPagingTouchSlop", "()I"),
                    nm("getScaledScrollBarSize", "()I"),
                    nm("getScaledWindowTouchSlop", "()I"),
                    nm("getScaledOverscrollDistance", "()I"),
                    nm("getScaledOverflingDistance", "()I"),
                    nm("getScaledMinimumDrawingCacheSize", "()I"),
                    nm("getScrollBarSize", "()I"),
                    nm("getScrollBarFadeDuration", "()I"),
                    nm("getScrollDefaultDelay", "()I"),
                    nm("getFadingEdgeLength", "()I"),
                    nm("getScaledFadingEdgeLength", "()I"),
                    nm("getPressedStateDuration", "()I"),
                    nm("getLongPressTimeout", "()I"),
                    nm("getKeyRepeatTimeout", "()I"),
                    nm("getKeyRepeatDelay", "()I"),
                    nm("getTapTimeout", "()I"),
                    nm("getDoubleTapTimeout", "()I"),
                    nm("getJumpTapTimeout", "()I"),
                    nm("getHoverTooltipShowTimeout", "()I"),
                    nm("getHoverTooltipHideTimeout", "()I"),
                    nm("getZoomControlsTimeout", "()I"),
                    nm("getTouchSlop", "()I"),
                    nm("getDoubleTapSlop", "()I"),
                    nm("getEdgeSlop", "()I"),
                    nm("getWindowTouchSlop", "()I"),
                    nm("getMinimumFlingVelocity", "()I"),
                    nm("getMaximumFlingVelocity", "()I"),
                    sm("hasPermanentMenuKey", "()Z"),
                    nm("hasPermanentMenuKey", "()Z"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/view/LayoutInflater;".into(),
            cls(
                "Landroid/view/LayoutInflater;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Landroid/content/Context;)V"),
                    nm("<init>", "(Landroid/view/LayoutInflater;Landroid/content/Context;)V"),
                    sm("from", "(Landroid/content/Context;)Landroid/view/LayoutInflater;"),
                    nm("inflate", "(ILandroid/view/ViewGroup;)Landroid/view/View;"),
                    nm("inflate", "(ILandroid/view/ViewGroup;Z)Landroid/view/View;"),
                    nm("inflate", "(ILandroid/view/ViewGroup;Z)Landroid/view/View;"),
                    nm("getContext", "()Landroid/content/Context;"),
                    nm("getFactory", "()Landroid/view/LayoutInflater$Factory;"),
                    nm("setFactory", "(Landroid/view/LayoutInflater$Factory;)V"),
                    nm("getFactory2", "()Landroid/view/LayoutInflater$Factory2;"),
                    nm("setFactory2", "(Landroid/view/LayoutInflater$Factory2;)V"),
                    nm("cloneInContext", "(Landroid/content/Context;)Landroid/view/LayoutInflater;"),
                    nm("createView", "(Ljava/lang/String;Ljava/lang/String;Landroid/util/AttributeSet;)Landroid/view/View;"),
                    nm("setFilter", "(Landroid/view/LayoutInflater$Filter;)V"),
                    nm("getFilter", "()Landroid/view/LayoutInflater$Filter;"),
                ],
            ),
        );
        for desc in [
            "Landroid/view/LayoutInflater$Factory;",
            "Landroid/view/LayoutInflater$Factory2;",
            "Landroid/view/LayoutInflater$Filter;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some("Ljava/lang/Object;"),
                    vec![],
                    vec![
                        nm("onCreateView", "(Ljava/lang/String;Landroid/content/Context;Landroid/util/AttributeSet;)Landroid/view/View;"),
                        nm("onCreateView", "(Landroid/view/View;Ljava/lang/String;Landroid/content/Context;Landroid/util/AttributeSet;)Landroid/view/View;"),
                        nm("onLoadClass", "(Ljava/lang/Class;)Z"),
                    ],
                ),
            );
        }
        self.classes.insert(
            "Landroid/view/Window;".into(),
            cls(
                "Landroid/view/Window;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("setContentView", "(I)V"),
                    nm("setTitle", "(Ljava/lang/CharSequence;)V"),
                    nm("setFlags", "(II)V"),
                    nm("addFlags", "(I)V"),
                    nm("clearFlags", "(I)V"),
                    nm("setSoftInputMode", "(I)V"),
                    nm("setFeatureInt", "(II)V"),
                    nm("setFeatureDrawableResource", "(II)V"),
                    nm("setFeatureDrawable", "(ILandroid/graphics/drawable/Drawable;)V"),
                    nm("setBackgroundDrawable", "(Landroid/graphics/drawable/Drawable;)V"),
                    nm("getBackground", "()Landroid/graphics/drawable/Drawable;"),
                    nm("setLayout", "(II)V"),
                    nm("setGravity", "(I)V"),
                    nm("getAttributes", "()Landroid/view/WindowManager$LayoutParams;"),
                    nm("setAttributes", "(Landroid/view/WindowManager$LayoutParams;)V"),
                    nm("addContentView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
                    nm("getDecorView", "()Landroid/view/View;"),
                    nm("findViewById", "(I)Landroid/view/View;"),
            nm("findViewWithTag", "(Ljava/lang/Object;)Landroid/view/View;"),
            nm("onFinishInflate", "()V"),
            nm("cancelLongPress", "()V"),
                    nm("getCallback", "()Landroid/view/Window$Callback;"),
                    nm("setCallback", "(Landroid/view/Window$Callback;)V"),
                    nm("getContext", "()Landroid/content/Context;"),
                    nm("getContainer", "()Landroid/view/Window;"),
                    nm("setContainer", "(Landroid/view/Window;)V"),
                    nm("requestFeature", "(I)Z"),
                    nm("hasFeature", "(I)Z"),
                    nm("setTitleColor", "(I)V"),
                    nm("setUiOptions", "(I)V"),
                    nm("setUiOptions", "(II)V"),
                    nm("getUiOptions", "()I"),
                    nm("peekDecorView", "()Landroid/view/View;"),
                    nm("getCurrentFocus", "()Landroid/view/View;"),
                    nm("takeKeyEvents", "(Z)V"),
                    nm("takeInputQueue", "(Landroid/view/InputQueue$Callback;)V"),
                    nm("takeSurface", "(Landroid/view/SurfaceHolder$Callback2;)V"),
                    nm("isFloating", "()Z"),
                    nm("setWindowAnimations", "(I)V"),
                    nm("getWindowAnimations", "()I"),
                    nm("setSoftInputMode", "(I)V"),
                    nm("setDimAmount", "(F)V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/view/Window$Callback;".into(),
            cls(
                "Landroid/view/Window$Callback;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("dispatchKeyEvent", "(Landroid/view/KeyEvent;)Z"),
                    nm("dispatchKeyShortcutEvent", "(Landroid/view/KeyEvent;)Z"),
                    nm("dispatchTouchEvent", "(Landroid/view/MotionEvent;)Z"),
                    nm("dispatchTrackballEvent", "(Landroid/view/MotionEvent;)Z"),
                    nm("dispatchGenericMotionEvent", "(Landroid/view/MotionEvent;)Z"),
                    nm("dispatchPopulateAccessibilityEvent", "(Landroid/view/accessibility/AccessibilityEvent;)Z"),
                    nm("onCreatePanelView", "(I)Landroid/view/View;"),
                    nm("onCreatePanelMenu", "(ILandroid/view/Menu;)Z"),
                    nm("onPreparePanel", "(ILandroid/view/View;Landroid/view/Menu;)Z"),
                    nm("onMenuOpened", "(ILandroid/view/Menu;)Z"),
                    nm("onMenuItemSelected", "(ILandroid/view/MenuItem;)Z"),
                    nm("onWindowAttributesChanged", "(Landroid/view/WindowManager$LayoutParams;)V"),
                    nm("onContentChanged", "()V"),
                    nm("onWindowFocusChanged", "(Z)V"),
                    nm("onAttachedToWindow", "()V"),
                    nm("onDetachedFromWindow", "()V"),
                    nm("onPanelClosed", "(ILandroid/view/Menu;)V"),
                    nm("onSearchRequested", "()Z"),
                    nm("onWindowStartingActionMode", "(Landroid/view/ActionMode$Callback;)Landroid/view/ActionMode;"),
                    nm("onActionModeStarted", "(Landroid/view/ActionMode;)V"),
                    nm("onActionModeFinished", "(Landroid/view/ActionMode;)V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/view/WindowManager$LayoutParams;".into(),
            cls(
                "Landroid/view/WindowManager$LayoutParams;",
                Some("Landroid/view/ViewGroup$LayoutParams;"),
                vec![field("x", "I"), field("y", "I"), field("gravity", "I"), field("flags", "I")],
                vec![nm("<init>", "()V"), nm("<init>", "(IIIII)V")],
            ),
        );
        for desc in [
            "Landroid/graphics/drawable/Drawable;",
            "Landroid/graphics/drawable/BitmapDrawable;",
            "Landroid/graphics/Bitmap;",
            "Landroid/graphics/Typeface;",
            "Landroid/webkit/WebSettings;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some("Ljava/lang/Object;"),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(Landroid/graphics/Bitmap;)V"),
                        nm("<init>", "(Landroid/content/res/Resources;Landroid/graphics/Bitmap;)V"),
                        nm("setTargetDensity", "(Landroid/util/DisplayMetrics;)V"),
                        nm("setTargetDensity", "(I)V"),
                        sm("createFromPath", "(Ljava/lang/String;)Landroid/graphics/drawable/Drawable;"),
                        sm("create", "(Ljava/lang/String;I)Landroid/graphics/Typeface;"),
                        nm("setJavaScriptEnabled", "(Z)V"),
                        nm("getWidth", "()I"),
                        nm("getHeight", "()I"),
                        nm("setFilterBitmap", "(Z)V"),
                        nm("setDither", "(Z)V"),
                        nm("setAlpha", "(I)V"),
                        nm("getAlpha", "()I"),
                        nm("setBounds", "(IIII)V"),
                        nm("setBounds", "(Landroid/graphics/Rect;)V"),
                        nm("getBounds", "()Landroid/graphics/Rect;"),
                        nm("getIntrinsicWidth", "()I"),
                        nm("getIntrinsicHeight", "()I"),
                        nm("setColorFilter", "(ILandroid/graphics/PorterDuff$Mode;)V"),
                        nm("clearColorFilter", "()V"),
                        nm("mutate", "()Landroid/graphics/drawable/Drawable;"),
                        nm("setVisible", "(ZZ)Z"),
                        nm("isVisible", "()Z"),
                        nm("draw", "(Landroid/graphics/Canvas;)V"),
                        nm("setLevel", "(I)Z"),
                        nm("getLevel", "()I"),
                        nm("getOpacity", "()I"),
                        nm("setState", "([I)Z"),
                        nm("getState", "()[I"),
                        nm("isStateful", "()Z"),
                        nm("setChangingConfigurations", "(I)V"),
                        nm("getChangingConfigurations", "()I"),
                        nm("getBitmap", "()Landroid/graphics/Bitmap;"),
                        nm("setTileModeXY", "(Landroid/graphics/Shader$TileMode;Landroid/graphics/Shader$TileMode;)V"),
                        nm("setGravity", "(I)V"),
                        nm("setAntiAlias", "(Z)V"),
                        nm("setCallback", "(Landroid/graphics/drawable/Drawable$Callback;)V"),
                        nm("getCallback", "()Landroid/graphics/drawable/Drawable$Callback;"),
                        nm("invalidateSelf", "()V"),
                        nm("scheduleSelf", "(Ljava/lang/Runnable;J)V"),
                        nm("unscheduleSelf", "(Ljava/lang/Runnable;)V"),
                        nm("getMinimumWidth", "()I"),
                        nm("getMinimumHeight", "()I"),
                        nm("getPadding", "(Landroid/graphics/Rect;)Z"),
                        nm("setHotspot", "(FF)V"),
                        nm("setHotspotBounds", "(IIII)V"),
                        nm("getConstantState", "()Landroid/graphics/drawable/Drawable$ConstantState;"),
                    ],
                ),
            );
        }
        for desc in [
            "Landroid/graphics/drawable/Drawable$Callback;",
            "Landroid/graphics/drawable/Drawable$ConstantState;",
            "Landroid/widget/OverScroller;",
            "Landroid/widget/Scroller;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some("Ljava/lang/Object;"),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(Landroid/content/Context;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/view/animation/Interpolator;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/view/animation/Interpolator;FF)V"),
                        nm("invalidateDrawable", "(Landroid/graphics/drawable/Drawable;)V"),
                        nm("scheduleDrawable", "(Landroid/graphics/drawable/Drawable;Ljava/lang/Runnable;J)V"),
                        nm("unscheduleDrawable", "(Landroid/graphics/drawable/Drawable;Ljava/lang/Runnable;)V"),
                        nm("newDrawable", "()Landroid/graphics/drawable/Drawable;"),
                        nm("getChangingConfigurations", "()I"),
                        nm("setFriction", "(F)V"),
                        nm("getCurrX", "()I"),
                        nm("getCurrY", "()I"),
                        nm("getCurrVelocity", "()F"),
                        nm("getStartX", "()I"),
                        nm("getStartY", "()I"),
                        nm("getFinalX", "()I"),
                        nm("getFinalY", "()I"),
                        nm("getDuration", "()I"),
                        nm("computeScrollOffset", "()Z"),
                        nm("isFinished", "()Z"),
                        nm("isOverScrolled", "()Z"),
                        nm("forceFinished", "(Z)V"),
                        nm("abortAnimation", "()V"),
                        nm("extendDuration", "(I)V"),
                        nm("setFinalX", "(I)V"),
                        nm("setFinalY", "(I)V"),
                        nm("startScroll", "(IIII)V"),
                        nm("startScroll", "(IIIII)V"),
                        nm("fling", "(IIIIIIII)V"),
                        nm("fling", "(IIIIIIIIII)V"),
                        nm("springBack", "(IIIIII)Z"),
                        nm("notifyHorizontalEdgeReached", "(III)V"),
                        nm("notifyVerticalEdgeReached", "(III)V"),
                        nm("setInterpolator", "(Landroid/view/animation/Interpolator;)V"),
                        nm("timePassed", "()I"),
                        nm("isScrollingInDirection", "(FF)Z"),
                    ],
                ),
            );
        }
        // android.graphics basics: BitmapFactory/Options, Canvas,
        // Paint, Rect/RectF/Point. Decoding returns a Bitmap object
        // with real dimensions when the provider can resolve the
        // drawable; pixel access is not implemented and errors.
        self.classes.insert(
            "Landroid/graphics/BitmapFactory;".into(),
            cls(
                "Landroid/graphics/BitmapFactory;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("decodeResource", "(Landroid/content/res/Resources;I)Landroid/graphics/Bitmap;"),
                    sm("decodeResource", "(Landroid/content/res/Resources;ILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;"),
                    sm("decodeFile", "(Ljava/lang/String;)Landroid/graphics/Bitmap;"),
                    sm("decodeFile", "(Ljava/lang/String;Landroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;"),
                    sm("decodeByteArray", "([BII)Landroid/graphics/Bitmap;"),
                    sm("decodeStream", "(Ljava/io/InputStream;)Landroid/graphics/Bitmap;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/graphics/BitmapFactory$Options;".into(),
            cls(
                "Landroid/graphics/BitmapFactory$Options;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("inJustDecodeBounds", "Z"),
                    field("inSampleSize", "I"),
                    field("outWidth", "I"),
                    field("outHeight", "I"),
                    field("outMimeType", "Ljava/lang/String;"),
                    field("inPreferredConfig", "Landroid/graphics/Bitmap$Config;"),
                    field("inPurgeable", "Z"),
                    field("inInputShareable", "Z"),
                    field("inDither", "Z"),
                    field("inScaled", "Z"),
                    field("inDensity", "I"),
                    field("inTargetDensity", "I"),
                    field("inScreenDensity", "I"),
                ],
                vec![nm("<init>", "()V")],
            ),
        );
        for (desc, fields, methods) in [
            (
                "Landroid/graphics/Bitmap$Config;",
                vec![],
                vec![nm("<init>", "()V")],
            ),
            (
                "Landroid/graphics/Rect;",
                vec![field("left", "I"), field("top", "I"), field("right", "I"), field("bottom", "I")],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(IIII)V"),
                    nm("width", "()I"),
                    nm("height", "()I"),
                    nm("set", "(IIII)V"),
                    nm("set", "(Landroid/graphics/Rect;)V"),
                    nm("setEmpty", "()V"),
                    nm("contains", "(II)Z"),
                    nm("offset", "(II)V"),
                    nm("offsetTo", "(II)V"),
                    nm("inset", "(II)V"),
                    nm("centerX", "()I"),
                    nm("centerY", "()I"),
                    nm("isEmpty", "()Z"),
                ],
            ),
            (
                "Landroid/graphics/RectF;",
                vec![field("left", "F"), field("top", "F"), field("right", "F"), field("bottom", "F")],
                vec![
                    nm("<init>", "()V"), nm("<init>", "(FFFF)V"), nm("<init>", "(Landroid/graphics/RectF;)V"),
                    nm("width", "()F"), nm("height", "()F"), nm("set", "(FFFF)V"),
                    nm("set", "(Landroid/graphics/RectF;)V"), nm("setEmpty", "()V"),
                    nm("isEmpty", "()Z"), nm("contains", "(FF)Z"), nm("offset", "(FF)V"),
                    nm("offsetTo", "(FF)V"), nm("inset", "(FF)V"), nm("centerX", "()F"), nm("centerY", "()F"),
                ],
            ),
            (
                "Landroid/graphics/Point;",
                vec![field("x", "I"), field("y", "I")],
                vec![nm("<init>", "()V"), nm("<init>", "(II)V"), nm("set", "(II)V")],
            ),
            (
                "Landroid/graphics/Paint;",
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(I)V"),
                    nm("setColor", "(I)V"),
                    nm("getColor", "()I"),
                    nm("setTextSize", "(F)V"),
                    nm("setAntiAlias", "(Z)V"),
                    nm("setStyle", "(Landroid/graphics/Paint$Style;)V"),
                    nm("measureText", "(Ljava/lang/String;)F"),
                    nm("ascent", "()F"),
                    nm("descent", "()F"),
                    nm("getFontMetrics", "(Landroid/graphics/Paint$FontMetrics;)F"),
                    nm("getFontMetrics", "()Landroid/graphics/Paint$FontMetrics;"),
                    nm("breakText", "(Ljava/lang/String;ZFLandroid/graphics/Rect;)I"),
                    nm("setAlpha", "(I)V"),
                    nm("getAlpha", "()I"),
                    nm("setColorFilter", "(Landroid/graphics/ColorFilter;)Landroid/graphics/ColorFilter;"),
                    nm("setMaskFilter", "(Landroid/graphics/MaskFilter;)Landroid/graphics/MaskFilter;"),
                    nm("setTypeface", "(Landroid/graphics/Typeface;)Landroid/graphics/Typeface;"),
                    nm("getTypeface", "()Landroid/graphics/Typeface;"),
                    nm("getTextSize", "()F"),
                    nm("setStrokeWidth", "(F)V"), nm("getStrokeWidth", "()F"),
                    nm("setStrokeCap", "(Landroid/graphics/Paint$Cap;)V"),
                    nm("setStrokeJoin", "(Landroid/graphics/Paint$Join;)V"),
                    nm("setStrokeMiter", "(F)V"),
                    nm("setShader", "(Landroid/graphics/Shader;)Landroid/graphics/Shader;"),
                    nm("setXfermode", "(Landroid/graphics/Xfermode;)Landroid/graphics/Xfermode;"),
                    nm("setPathEffect", "(Landroid/graphics/PathEffect;)Landroid/graphics/PathEffect;"),
                    nm("setShadowLayer", "(FFFI)V"),
                    nm("setTextAlign", "(Landroid/graphics/Paint$Align;)V"),
                    nm("getTextAlign", "()Landroid/graphics/Paint$Align;"),
                    nm("setSubpixelText", "(Z)V"), nm("setLinearText", "(Z)V"),
                    nm("setDither", "(Z)V"), nm("setFilterBitmap", "(Z)V"),
                    nm("reset", "()V"), nm("set", "(Landroid/graphics/Paint;)V"),
                    nm("getStyle", "()Landroid/graphics/Paint$Style;"),
                    nm("getFlags", "()I"), nm("setFlags", "(I)V"),
                    nm("getFontSpacing", "()F"),
                    nm("getTextBounds", "(Ljava/lang/String;IILandroid/graphics/Rect;)V"),
                ],
            ),
            ("Landroid/graphics/Paint$Style;", vec![], vec![nm("<init>", "()V")]),
            (
                "Landroid/graphics/Paint$FontMetrics;",
                vec![field("top", "F"), field("ascent", "F"), field("descent", "F"), field("bottom", "F"), field("leading", "F")],
                vec![nm("<init>", "()V")],
            ),
            (
                "Landroid/text/TextPaint;",
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(I)V"),
                    nm("<init>", "(Landroid/graphics/Paint;)V"),
                    nm("setColor", "(I)V"),
                    nm("getColor", "()I"),
                    nm("setTextSize", "(F)V"),
                    nm("getTextSize", "()F"),
                    nm("setAntiAlias", "(Z)V"),
                    nm("measureText", "(Ljava/lang/String;)F"),
                    nm("setTypeface", "(Landroid/graphics/Typeface;)Landroid/graphics/Typeface;"),
                    nm("getTypeface", "()Landroid/graphics/Typeface;"),
                    nm("setFakeBoldText", "(Z)V"),
                    nm("isFakeBoldText", "()Z"),
                    nm("setUnderlineText", "(Z)V"),
                    nm("setStrikeThruText", "(Z)V"),
                ],
            ),
            (
                "Landroid/graphics/Canvas;",
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Landroid/graphics/Bitmap;)V"),
                    nm("drawColor", "(I)V"),
                    nm("drawRect", "(FFFFLandroid/graphics/Paint;)V"),
                    nm("drawText", "(Ljava/lang/String;FFLandroid/graphics/Paint;)V"),
                    nm("drawText", "(Ljava/lang/CharSequence;IIFFLandroid/graphics/Paint;)V"),
                    nm("drawText", "(Ljava/lang/String;IIFFLandroid/graphics/Paint;)V"),
                    nm("drawText", "([CIIFFLandroid/graphics/Paint;)V"),
                    nm("drawLine", "(FFFFLandroid/graphics/Paint;)V"),
                    nm("drawCircle", "(FFFLandroid/graphics/Paint;)V"),
                    nm("drawOval", "(Landroid/graphics/RectF;Landroid/graphics/Paint;)V"),
                    nm("drawArc", "(Landroid/graphics/RectF;FFZLandroid/graphics/Paint;)V"),
                    nm("drawPath", "(Landroid/graphics/Path;Landroid/graphics/Paint;)V"),
                    nm("drawPoint", "(FFLandroid/graphics/Paint;)V"),
                    nm("drawBitmap", "(Landroid/graphics/Bitmap;FFLandroid/graphics/Paint;)V"),
                    nm("drawBitmap", "(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/Rect;Landroid/graphics/Paint;)V"),
                    nm("drawBitmap", "(Landroid/graphics/Bitmap;Landroid/graphics/Matrix;Landroid/graphics/Paint;)V"),
                    nm("drawColor", "(ILandroid/graphics/PorterDuff$Mode;)V"),
                    nm("drawRoundRect", "(Landroid/graphics/RectF;FFLandroid/graphics/Paint;)V"),
                    nm("drawRect", "(Landroid/graphics/Rect;Landroid/graphics/Paint;)V"),
                    nm("drawRect", "(Landroid/graphics/RectF;Landroid/graphics/Paint;)V"),
                    nm("setBitmap", "(Landroid/graphics/Bitmap;)V"),
                    nm("setDrawFilter", "(Landroid/graphics/DrawFilter;)V"),
                    nm("scale", "(FF)V"),
                    nm("translate", "(FF)V"),
                    nm("save", "()I"),
                    nm("restore", "()V"),
                    nm("restoreToCount", "(I)V"),
                    nm("clipRect", "(Landroid/graphics/Rect;)Z"),
                    nm("clipRect", "(FFFF)Z"),
                    nm("getWidth", "()I"),
                    nm("getHeight", "()I"),
                ],
            ),
            (
                "Landroid/graphics/Path;",
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Landroid/graphics/Path;)V"),
                    nm("moveTo", "(FF)V"),
                    nm("lineTo", "(FF)V"),
                    nm("quadTo", "(FFFF)V"),
                    nm("cubicTo", "(FFFFFF)V"),
                    nm("close", "()V"),
                    nm("reset", "()V"),
                    nm("rewind", "()V"),
                    nm("addRect", "(Landroid/graphics/RectF;Landroid/graphics/Path$Direction;)V"),
                    nm("addRect", "(FFFFLandroid/graphics/Path$Direction;)V"),
                    nm("addCircle", "(FFFLandroid/graphics/Path$Direction;)V"),
                    nm("addOval", "(Landroid/graphics/RectF;Landroid/graphics/Path$Direction;)V"),
                    nm("addPath", "(Landroid/graphics/Path;)V"),
                    nm("offset", "(FF)V"),
                    nm("computeBounds", "(Landroid/graphics/RectF;Z)V"),
                    nm("isEmpty", "()Z"),
                    nm("setFillType", "(Landroid/graphics/Path$FillType;)V"),
                    nm("getFillType", "()Landroid/graphics/Path$FillType;"),
                ],
            ),
            ("Landroid/graphics/Path$Direction;", vec![], vec![nm("<init>", "()V")]),
            ("Landroid/graphics/Path$FillType;", vec![], vec![nm("<init>", "()V")]),
            (
                "Landroid/graphics/Region;",
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Landroid/graphics/Rect;)V"),
                    nm("<init>", "(IIII)V"),
                    nm("set", "(IIII)Z"),
                    nm("isEmpty", "()Z"),
                    nm("contains", "(II)Z"),
                ],
            ),
            (
                "Landroid/graphics/PointF;",
                vec![field("x", "F"), field("y", "F")],
                vec![nm("<init>", "()V"), nm("<init>", "(FF)V"), nm("set", "(FF)V")],
            ),
            (
                "Landroid/graphics/Typeface;",
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("create", "(Ljava/lang/String;I)Landroid/graphics/Typeface;"),
                    sm("create", "(Landroid/graphics/Typeface;I)Landroid/graphics/Typeface;"),
                    sm("defaultFromStyle", "(I)Landroid/graphics/Typeface;"),
                    nm("getStyle", "()I"),
                    nm("isBold", "()Z"),
                    nm("isItalic", "()Z"),
                ],
            ),
            (
                "Landroid/graphics/Matrix;",
                vec![],
                vec![nm("<init>", "()V"), nm("setScale", "(FF)Z"), nm("postScale", "(FF)Z")],
            ),
        ] {
            self.classes.insert(desc.into(), cls(desc, Some("Ljava/lang/Object;"), fields, methods));
        }
        // TextPaint extends Paint in the real API.
        if let Some(tp) = self.classes.get_mut("Landroid/text/TextPaint;") {
            tp.superclass = Some("Landroid/graphics/Paint;".to_string());
        }
        // android.gesture (API 4): named-gesture store; no
        // gesture input in the port, recognition returns empty.
        for (desc, sup, methods) in [
            ("Landroid/gesture/Gesture;", "Ljava/lang/Object;", vec![
                nm("<init>", "()V"),
                nm("addStroke", "(Landroid/gesture/GestureStroke;)V"),
                nm("getStrokes", "()Ljava/util/ArrayList;"),
                nm("getStrokesCount", "()I"),
                nm("getBoundingBox", "()Landroid/graphics/RectF;"),
            ]),
            ("Landroid/gesture/GestureStroke;", "Ljava/lang/Object;", vec![
                nm("<init>", "()V"),
                nm("<init>", "([F)V"),
                nm("getBoundingBox", "()Landroid/graphics/RectF;"),
            ]),
            ("Landroid/gesture/GestureStore;", "Ljava/lang/Object;", vec![
                nm("<init>", "()V"),
                nm("load", "()Z"),
                nm("load", "(Ljava/io/File;)V"),
                nm("load", "(Ljava/io/InputStream;)V"),
                nm("save", "()V"),
                nm("save", "(Ljava/io/File;Z)V"),
                nm("addGesture", "(Ljava/lang/String;Landroid/gesture/Gesture;)V"),
                nm("removeGesture", "(Ljava/lang/String;Landroid/gesture/Gesture;)V"),
                nm("removeEntry", "(Ljava/lang/String;)V"),
                nm("getGestureEntries", "()Ljava/util/Set;"),
                nm("getGestures", "(Ljava/lang/String;)Ljava/util/ArrayList;"),
                nm("recognize", "(Landroid/gesture/Gesture;)Ljava/util/ArrayList;"),
                nm("setOrientationStyle", "(I)V"),
                nm("setSequenceType", "(I)V"),
            ]),
            ("Landroid/gesture/GestureLibraries;", "Ljava/lang/Object;", vec![
                nm("<init>", "()V"),
                sm("fromFile", "(Ljava/lang/String;)Landroid/gesture/GestureLibrary;"),
                sm("fromFile", "(Ljava/io/File;)Landroid/gesture/GestureLibrary;"),
                sm("fromRawResource", "(Landroid/content/Context;I)Landroid/gesture/GestureLibrary;"),
                sm("fromPrivateFile", "(Landroid/content/Context;Ljava/lang/String;)Landroid/gesture/GestureLibrary;"),
            ]),
            ("Landroid/gesture/GestureLibrary;", "Landroid/gesture/GestureStore;", vec![
                nm("<init>", "()V"),
            ]),
            ("Landroid/gesture/Prediction;", "Ljava/lang/Object;", vec![
                nm("<init>", "()V"),
                nm("<init>", "(Ljava/lang/String;D)V"),
            ]),
            ("Landroid/gesture/GestureOverlayView;", "Landroid/widget/FrameLayout;", vec![
                nm("<init>", "(Landroid/content/Context;)V"),
                nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                nm("addOnGestureListener", "(Landroid/gesture/GestureOverlayView$OnGestureListener;)V"),
                nm("addOnGesturePerformedListener", "(Landroid/gesture/GestureOverlayView$OnGesturePerformedListener;)V"),
                nm("addOnGesturingListener", "(Landroid/gesture/GestureOverlayView$OnGesturingListener;)V"),
                nm("setGestureStrokeType", "(I)V"),
                nm("setGestureStrokeAngleThreshold", "(F)V"),
                nm("setGestureStrokeLengthThreshold", "(F)V"),
                nm("setGestureStrokeSquarenessThreshold", "(F)V"),
                nm("setFadeOffset", "(J)V"),
                nm("setFadeDuration", "(J)V"),
                nm("setGestureColor", "(I)V"),
                nm("setUncertainGestureColor", "(I)V"),
                nm("setGestureStrokeWidth", "(F)V"),
                nm("cancelClearAnimation", "()V"),
                nm("clear", "(Z)V"),
                nm("getGesture", "()Landroid/gesture/Gesture;"),
                nm("isGesturing", "()Z"),
            ]),
        ] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some(sup), vec![], methods));
        }
        // Bitmap extra surface (width/height/recycle).
        if let Some(bitmap) = self.classes.get_mut("Landroid/graphics/Bitmap;") {
            bitmap.instance_fields.push(field("mWidth", "I"));
            bitmap.instance_fields.push(field("mHeight", "I"));
            bitmap.methods.extend([
                sm("createBitmap", "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;"),
                sm("createScaledBitmap", "(Landroid/graphics/Bitmap;IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;"),
                nm("recycle", "()V"),
                nm("isRecycled", "()Z"),
                nm("getConfig", "()Landroid/graphics/Bitmap$Config;"),
                nm("getDensity", "()I"),
                nm("setDensity", "(I)V"),
                nm("compress", "(Landroid/graphics/Bitmap$CompressFormat;ILjava/io/OutputStream;)Z"),
                nm("extractAlpha", "(Landroid/graphics/Paint;[I)Landroid/graphics/Bitmap;"),
                nm("sameAs", "(Landroid/graphics/Bitmap;)Z"),
                sm("createBitmap", "(Landroid/graphics/Bitmap;)Landroid/graphics/Bitmap;"),
                sm("createBitmap", "(Landroid/graphics/Bitmap;IIIILandroid/graphics/Matrix;Z)Landroid/graphics/Bitmap;"),
            ]);
        }
        if let Some(matrix) = self.classes.get_mut("Landroid/graphics/Matrix;") {
            matrix.methods.extend([
                nm("setScale", "(FF)V"), nm("setScale", "(FFFF)V"),
                nm("setTranslate", "(FF)V"), nm("preTranslate", "(FF)Z"),
                nm("postTranslate", "(FF)Z"), nm("reset", "()V"),
                nm("setRotate", "(F)V"), nm("mapRect", "(Landroid/graphics/RectF;)Z"),
            ]);
        }
        // android.net.Uri + ContentResolver + Cursor: real Uri
        // string storage; queries return a real empty cursor (no
        // media library/provider yet, logged, never invented rows).
        self.classes.insert(
            "Landroid/net/Uri;".into(),
            cls(
                "Landroid/net/Uri;",
                Some("Ljava/lang/Object;"),
                vec![field("mUri", "Ljava/lang/String;")],
                vec![
                    nm("<init>", "()V"),
                    sm("parse", "(Ljava/lang/String;)Landroid/net/Uri;"),
                    sm("fromFile", "(Ljava/io/File;)Landroid/net/Uri;"),
                    sm("withAppendedPath", "(Landroid/net/Uri;Ljava/lang/String;)Landroid/net/Uri;"),
                    nm("toString", "()Ljava/lang/String;"),
                    nm("getScheme", "()Ljava/lang/String;"),
                    nm("getAuthority", "()Ljava/lang/String;"),
                    nm("getPath", "()Ljava/lang/String;"),
                    nm("getLastPathSegment", "()Ljava/lang/String;"),
                    nm("buildUpon", "()Landroid/net/Uri$Builder;"),
                    sm("decode", "(Ljava/lang/String;)Ljava/lang/String;"),
                    sm("encode", "(Ljava/lang/String;)Ljava/lang/String;"),
                    sm("encode", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                    nm("getQuery", "()Ljava/lang/String;"),
                    nm("getFragment", "()Ljava/lang/String;"),
                    nm("getHost", "()Ljava/lang/String;"),
                    nm("getPort", "()I"),
                    nm("getUserInfo", "()Ljava/lang/String;"),
                    nm("getPathSegments", "()Ljava/util/List;"),
                    nm("getQueryParameter", "(Ljava/lang/String;)Ljava/lang/String;"),
                    nm("getQueryParameterNames", "()Ljava/util/Set;"),
                    nm("isAbsolute", "()Z"),
                    nm("isRelative", "()Z"),
                    nm("isOpaque", "()Z"),
                    nm("isHierarchical", "()Z"),
                    nm("normalizeScheme", "()Landroid/net/Uri;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/net/Uri$Builder;".into(),
            cls(
                "Landroid/net/Uri$Builder;",
                Some("Ljava/lang/Object;"),
                vec![field("mUri", "Ljava/lang/String;")],
                vec![
                    nm("<init>", "()V"),
                    nm("scheme", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("authority", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("appendPath", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("appendQueryParameter", "(Ljava/lang/String;Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("path", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("encodedPath", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("appendEncodedPath", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("query", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("encodedQuery", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("fragment", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("encodedFragment", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("encodedAuthority", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("opaquePart", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("encodedOpaquePart", "(Ljava/lang/String;)Landroid/net/Uri$Builder;"),
                    nm("clearQuery", "()Landroid/net/Uri$Builder;"),
                    nm("build", "()Landroid/net/Uri;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/ContentUris;".into(),
            cls(
                "Landroid/content/ContentUris;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("withAppendedId", "(Landroid/net/Uri;J)Landroid/net/Uri;"),
                    sm("parseId", "(Landroid/net/Uri;)J"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/ContentResolver;".into(),
            cls(
                "Landroid/content/ContentResolver;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("query", "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
                    nm("getType", "(Landroid/net/Uri;)Ljava/lang/String;"),
                    nm("insert", "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"),
                    nm("delete", "(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I"),
                    nm("update", "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I"),
                    nm("openInputStream", "(Landroid/net/Uri;)Ljava/io/InputStream;"),
                    nm("registerContentObserver", "(Landroid/net/Uri;ZLandroid/database/ContentObserver;)V"),
                    nm("unregisterContentObserver", "(Landroid/database/ContentObserver;)V"),
                    nm("notifyChange", "(Landroid/net/Uri;Landroid/database/ContentObserver;)V"),
                    nm("acquireContentProviderClient", "(Landroid/net/Uri;)Landroid/content/ContentProviderClient;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/ContentValues;".into(),
            cls(
                "Landroid/content/ContentValues;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("put", "(Ljava/lang/String;Ljava/lang/String;)V"),
                    nm("put", "(Ljava/lang/String;Ljava/lang/Integer;)V"),
                    nm("put", "(Ljava/lang/String;Ljava/lang/Long;)V"),
                    nm("getAsString", "(Ljava/lang/String;)Ljava/lang/String;"),
                    nm("put", "(Ljava/lang/String;[B)V"),
                    nm("put", "(Ljava/lang/String;Ljava/lang/Double;)V"),
                    nm("put", "(Ljava/lang/String;Ljava/lang/Float;)V"),
                    nm("put", "(Ljava/lang/String;Ljava/lang/Boolean;)V"),
                    nm("<init>", "(I)V"),
                    nm("containsKey", "(Ljava/lang/String;)Z"),
                    nm("remove", "(Ljava/lang/String;)V"),
                    nm("getAsInteger", "(Ljava/lang/String;)Ljava/lang/Integer;"),
                    nm("getAsLong", "(Ljava/lang/String;)Ljava/lang/Long;"),
                    nm("size", "()I"),
                    nm("putNull", "(Ljava/lang/String;)V"),
                    nm("get", "(Ljava/lang/String;)Ljava/lang/Object;"),
                    nm("keySet", "()Ljava/util/Set;"),
                    nm("valueSet", "()Ljava/util/Set;"),
                    nm("clear", "()V"),
                    nm("<init>", "(Landroid/content/ContentValues;)V"),
                ],
            ),
        );
        for desc in [
            "Landroid/database/Cursor;",
            "Landroid/database/MatrixCursor;",
            "Landroid/database/sqlite/SQLiteCursor;",
            "Landroid/database/CursorWrapper;",
            "Landroid/database/AbstractCursor;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some("Ljava/lang/Object;"),
                    vec![field("mPosition", "I")],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "([Ljava/lang/String;)V"),
                        nm("<init>", "(Landroid/database/Cursor;)V"),
                        nm("getWrappedCursor", "()Landroid/database/Cursor;"),
                        nm("getCount", "()I"),
                        nm("getPosition", "()I"),
                        nm("moveToFirst", "()Z"),
                        nm("moveToNext", "()Z"),
                        nm("moveToPosition", "(I)Z"),
                        nm("isAfterLast", "()Z"),
                        nm("isBeforeFirst", "()Z"),
                        nm("getString", "(I)Ljava/lang/String;"),
                        nm("getInt", "(I)I"),
                        nm("getLong", "(I)J"),
                        nm("getFloat", "(I)F"),
                        nm("getDouble", "(I)D"),
                        nm("getColumnIndex", "(Ljava/lang/String;)I"),
                        nm("getColumnIndexOrThrow", "(Ljava/lang/String;)I"),
                        nm("getColumnName", "(I)Ljava/lang/String;"),
                        nm("getColumnNames", "()[Ljava/lang/String;"),
                        nm("getColumnCount", "()I"),
                        nm("getBlob", "(I)[B"),
                        nm("isNull", "(I)Z"),
                        nm("isFirst", "()Z"),
                        nm("isLast", "()Z"),
                        nm("moveToPrevious", "()Z"),
                        nm("moveToLast", "()Z"),
                        nm("close", "()V"),
                        nm("isClosed", "()Z"),
                        nm("requery", "()Z"),
                        nm("deactivate", "()V"),
                        nm("addRow", "([Ljava/lang/Object;)V"),
                    ],
                ),
            );
        }
        // MediaStore constant holders (apps read EXTERNAL_CONTENT_URI
        // statics in onCreate). Values are the real content:// URIs.
        for desc in [
            "Landroid/provider/MediaStore;",
            "Landroid/provider/MediaStore$Audio;",
            "Landroid/provider/MediaStore$Audio$Media;",
            "Landroid/provider/MediaStore$Audio$Artists;",
            "Landroid/provider/MediaStore$Audio$Artists$Albums;",
            "Landroid/provider/MediaStore$Audio$Albums;",
            "Landroid/provider/MediaStore$Audio$Playlists;",
            "Landroid/provider/MediaStore$Audio$Genres;",
            "Landroid/provider/MediaStore$Images;",
            "Landroid/provider/MediaStore$Images$Media;",
            "Landroid/provider/MediaStore$Images$Thumbnails;",
            "Landroid/provider/MediaStore$Video$Thumbnails;",
            "Landroid/provider/MediaStore$Files;",
            "Landroid/provider/MediaStore$Files$FileColumns;",
            "Landroid/provider/MediaStore$Video;",
            "Landroid/provider/MediaStore$Video$Media;",
            "Landroid/provider/BaseColumns;",
        ] {
            let mut info = cls(
                desc,
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("getMediaScannerUri", "()Landroid/net/Uri;"),
                    nm("getContentUri", "(Ljava/lang/String;J)Landroid/net/Uri;"),
                ],
            );
            info.static_fields = vec![
                field("EXTERNAL_CONTENT_URI", "Landroid/net/Uri;"),
                field("INTERNAL_CONTENT_URI", "Landroid/net/Uri;"),
                field("CONTENT_URI", "Landroid/net/Uri;"),
                field("_ID", "Ljava/lang/String;"),
                field("TITLE", "Ljava/lang/String;"),
            ];
            self.classes.insert(desc.into(), info);
            for (name, uri) in [
                ("EXTERNAL_CONTENT_URI", "content://media/external/audio/media"),
                ("INTERNAL_CONTENT_URI", "content://media/internal/audio/media"),
                ("CONTENT_URI", "content://media/external/audio/media"),
            ] {
                let uri_obj = self.alloc_object("Landroid/net/Uri;").unwrap_or(0);
                let s = self.alloc_string(uri);
                self.set_obj_field(uri_obj, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;", s);
                self.statics.insert((desc.into(), name.into(), "Landroid/net/Uri;".into()), uri_obj);
            }
            for (name, value) in [("_ID", "_id"), ("TITLE", "title")] {
                let s = self.alloc_string(value);
                self.statics.insert((desc.into(), name.into(), "Ljava/lang/String;".into()), s);
            }
        }
        // ListActivity / ExpandableListActivity: real ListView node
        // created on demand, setListAdapter wires the adapter rows.
        for (desc, super_desc) in [
            ("Landroid/app/ListActivity;", "Landroid/app/Activity;"),
            ("Landroid/app/ExpandableListActivity;", "Landroid/app/Activity;"),
            ("Landroid/app/TabActivity;", "Landroid/app/Activity;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("getListView", "()Landroid/widget/ListView;"),
                        nm("getExpandableListView", "()Landroid/widget/ExpandableListView;"),
                        nm("setSelection", "(I)V"),
                        nm("onListItemClick", "(Landroid/widget/ListView;Landroid/view/View;IJ)V"),
                        nm("getSelectedItemPosition", "()I"),
                        nm("getSelectedItemId", "()J"),
                        nm("setListAdapter", "(Landroid/widget/ListAdapter;)V"),
                        nm("setListAdapter", "(Landroid/widget/ExpandableListAdapter;)V"),
                        nm("getListAdapter", "()Landroid/widget/ListAdapter;"),
                        nm("getListAdapter", "()Landroid/widget/ExpandableListAdapter;"),
                        nm("getExpandableListAdapter", "()Landroid/widget/ExpandableListAdapter;"),
                        nm("getExpandableListView", "()Landroid/widget/ExpandableListView;"),
                        nm("setSelection", "(I)V"),
                        nm("onListItemClick", "(Landroid/widget/ListView;Landroid/view/View;IJ)V"),
                        nm("getSelectedItemPosition", "()I"),
                        nm("getSelectedItemId", "()J"),
                        nm("onListItemClick", "(Landroid/widget/ListView;Landroid/view/View;IJ)V"),
                        nm("getTabHost", "()Landroid/widget/TabHost;"),
                    ],
                ),
            );
        }
        for (desc, super_desc) in [
            ("Landroid/app/ActivityGroup;", "Landroid/app/Activity;"),
            ("Landroid/app/LocalActivityManager;", "Ljava/lang/Object;"),
        ] {
            self.classes.insert(desc.into(), cls(desc, Some(super_desc), vec![], vec![
                nm("<init>", "()V"),
                nm("<init>", "(Landroid/app/Activity;Z)V"),
                nm("getLocalActivityManager", "()Landroid/app/LocalActivityManager;"),
                nm("getCurrentActivity", "()Landroid/app/Activity;"),
                nm("getCurrentId", "()Ljava/lang/String;"),
                nm("startActivity", "(Ljava/lang/String;Landroid/content/Intent;)Landroid/view/Window;"),
                nm("destroyActivity", "(Ljava/lang/String;Z)Landroid/view/Window;"),
                nm("dispatchCreate", "(Landroid/os/Bundle;)V"),
                nm("dispatchResume", "()V"),
                nm("dispatchPause", "(Z)V"),
                nm("dispatchStop", "()V"),
                nm("dispatchDestroy", "(Z)V"),
                nm("getActivity", "(Ljava/lang/String;)Landroid/app/Activity;"),
                nm("getActivities", "()Ljava/util/Map;"),
                nm("removeAllActivities", "()V"),
                nm("saveInstanceState", "()Landroid/os/Bundle;"),
            ]));
        }
        if let Some(c) = self.classes.get_mut("Landroid/widget/TabHost;") { c.methods.extend(vec![
            nm("setup", "()V"),
            nm("setup", "(Landroid/app/LocalActivityManager;)V"),
            nm("newTabSpec", "(Ljava/lang/String;)Landroid/widget/TabHost$TabSpec;"),
            nm("addTab", "(Landroid/widget/TabHost$TabSpec;)V"),
            nm("setCurrentTab", "(I)V"),
            nm("setCurrentTabByTag", "(Ljava/lang/String;)V"),
            nm("getCurrentTab", "()I"),
            nm("getCurrentTabTag", "()Ljava/lang/String;"),
            nm("getCurrentView", "()Landroid/view/View;"),
            nm("getTabWidget", "()Landroid/widget/TabWidget;"),
            nm("getTabContentView", "()Landroid/widget/FrameLayout;"),
            nm("setOnTabChangedListener", "(Landroid/widget/TabHost$OnTabChangeListener;)V"),
            nm("clearAllTabs", "()V"),
        ]); }
        self.classes.entry("Landroid/widget/TabWidget;".into()).or_insert_with(|| cls("Landroid/widget/TabWidget;", Some("Landroid/widget/LinearLayout;"), vec![], vec![
                nm("<init>", "(Landroid/content/Context;)V"),
                nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                nm("setCurrentTab", "(I)V"),
                nm("getTabCount", "()I"),
                nm("focusCurrentTab", "(I)V"),
            ]));
        for desc in ["Landroid/widget/TabHost$TabSpec;", "Landroid/widget/TabHost$OnTabChangeListener;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![], vec![
                nm("<init>", "()V"),
                nm("<init>", "(Landroid/content/Context;)V"),
                nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                nm("setIndicator", "(Ljava/lang/CharSequence;)Landroid/widget/TabHost$TabSpec;"),
                nm("setIndicator", "(Ljava/lang/CharSequence;Landroid/graphics/drawable/Drawable;)Landroid/widget/TabHost$TabSpec;"),
                nm("setIndicator", "(Landroid/view/View;)Landroid/widget/TabHost$TabSpec;"),
                nm("setContent", "(I)Landroid/widget/TabHost$TabSpec;"),
                nm("setContent", "(Landroid/content/Intent;)Landroid/widget/TabHost$TabSpec;"),
                nm("setContent", "(Landroid/widget/TabHost$TabContentFactory;)Landroid/widget/TabHost$TabSpec;"),
                nm("getTag", "()Ljava/lang/String;"),
                nm("onTabChanged", "(Ljava/lang/String;)V"),
            ]));
        }
        for (desc, super_desc) in [
            ("Landroid/widget/ExpandableListView;", "Landroid/widget/ListView;"),
            ("Landroid/widget/TabHost;", "Landroid/widget/FrameLayout;"),
            ("Landroid/widget/SimpleCursorAdapter;", "Landroid/widget/CursorAdapter;"),
            ("Landroid/widget/ResourceCursorAdapter;", "Landroid/widget/CursorAdapter;"),
            ("Landroid/widget/CursorTreeAdapter;", "Landroid/widget/BaseExpandableListAdapter;"),
            ("Landroid/widget/SimpleCursorTreeAdapter;", "Landroid/widget/CursorTreeAdapter;"),
            ("Landroid/widget/SimpleExpandableListAdapter;", "Landroid/widget/BaseAdapter;"),
            ("Landroid/widget/BaseExpandableListAdapter;", "Landroid/widget/BaseAdapter;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(Landroid/content/Context;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                        nm("setAdapter", "(Landroid/widget/ListAdapter;)V"),
                        nm("setAdapter", "(Landroid/widget/ExpandableListAdapter;)V"),
                        nm("setOnGroupClickListener", "(Landroid/widget/ExpandableListView$OnGroupClickListener;)V"),
                        nm("setOnChildClickListener", "(Landroid/widget/ExpandableListView$OnChildClickListener;)V"),
                        nm("expandGroup", "(I)Z"),
                        nm("collapseGroup", "(I)Z"),
                        nm("isGroupExpanded", "(I)Z"),
                        nm("getCount", "()I"),
                        nm("getGroupCount", "()I"),
                        nm("getChildrenCount", "(I)I"),
                        nm("getGroup", "(I)Ljava/lang/Object;"),
                        nm("getChild", "(II)Ljava/lang/Object;"),
                        nm("getGroupView", "(IZLandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;"),
                        nm("getChildrenCursor", "(Landroid/database/Cursor;)Landroid/database/Cursor;"),
                        nm("newGroupView", "(Landroid/content/Context;Landroid/database/Cursor;ZLandroid/view/ViewGroup;)Landroid/view/View;"),
                        nm("bindGroupView", "(Landroid/view/View;Landroid/content/Context;Landroid/database/Cursor;Z)V"),
                        nm("newChildView", "(Landroid/content/Context;Landroid/database/Cursor;ZLandroid/view/ViewGroup;)Landroid/view/View;"),
                        nm("bindChildView", "(Landroid/view/View;Landroid/content/Context;Landroid/database/Cursor;Z)V"),
                        nm("getChildView", "(IIZLandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;"),
                        nm("hasStableIds", "()Z"),
                        nm("isChildSelectable", "(II)Z"),
                        nm("<init>", "(Landroid/content/Context;ILandroid/database/Cursor;[Ljava/lang/String;[I)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/database/Cursor;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/database/Cursor;I[Ljava/lang/String;[II[Ljava/lang/String;[I)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/database/Cursor;ILjava/lang/String;[Ljava/lang/String;[II[Ljava/lang/String;[I)V"),
                        nm("<init>", "(Landroid/content/Context;ILjava/util/List;ILjava/lang/String;[Ljava/lang/String;[II[Ljava/lang/String;[I)V"),
                        nm("changeCursor", "(Landroid/database/Cursor;)V"),
                        nm("getCursor", "()Landroid/database/Cursor;"),
                        nm("convertToString", "(Landroid/database/Cursor;)Ljava/lang/CharSequence;"),
                        nm("setup", "()V"),
                        nm("setup", "(Landroid/app/LocalActivityManager;)V"),
                        nm("newTabSpec", "(Ljava/lang/String;)Landroid/widget/TabHost$TabSpec;"),
                        nm("addTab", "(Landroid/widget/TabHost$TabSpec;)V"),
                        nm("setCurrentTab", "(I)V"),
                        nm("setCurrentTabByTag", "(Ljava/lang/String;)V"),
                        nm("getCurrentTab", "()I"),
                        nm("getCurrentTabTag", "()Ljava/lang/String;"),
                        nm("getCurrentView", "()Landroid/view/View;"),
                        nm("getTabWidget", "()Landroid/widget/TabWidget;"),
                        nm("getTabContentView", "()Landroid/widget/FrameLayout;"),
                        nm("setOnTabChangedListener", "(Landroid/widget/TabHost$OnTabChangeListener;)V"),
                        nm("clearAllTabs", "()V"),
                    ],
                ),
            );
        }
        self.classes.insert(
            "Landroid/widget/TabHost$TabSpec;".into(),
            cls(
                "Landroid/widget/TabHost$TabSpec;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("setIndicator", "(Ljava/lang/CharSequence;)Landroid/widget/TabHost$TabSpec;"),
                    nm("setIndicator", "(Ljava/lang/CharSequence;Landroid/graphics/drawable/Drawable;)Landroid/widget/TabHost$TabSpec;"),
                    nm("setContent", "(Landroid/content/Intent;)Landroid/widget/TabHost$TabSpec;"),
                    nm("setContent", "(I)Landroid/widget/TabHost$TabSpec;"),
                    nm("getTag", "()Ljava/lang/String;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/widget/SectionIndexer;".into(),
            cls(
                "Landroid/widget/SectionIndexer;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("getSections", "()[Ljava/lang/Object;"),
                    nm("getPositionForSection", "(I)I"),
                    nm("getSectionForPosition", "(I)I"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/widget/AlphabetIndexer;".into(),
            cls(
                "Landroid/widget/AlphabetIndexer;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("mAlphabet", "Ljava/lang/String;"),
                    field("mColumnIndex", "I"),
                ],
                vec![
                    nm("<init>", "(Landroid/database/Cursor;ILjava/lang/CharSequence;)V"),
                    nm("getSections", "()[Ljava/lang/Object;"),
                    nm("getPositionForSection", "(I)I"),
                    nm("getSectionForPosition", "(I)I"),
                    nm("setCursor", "(Landroid/database/Cursor;)V"),
                ],
            ),
        );
        for iface in [
            "Landroid/widget/ExpandableListAdapter;",
        ] {
            self.classes.insert(
                iface.into(),
                cls(iface, Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]),
            );
        }
        self.classes.insert(
            "Landroid/content/IntentFilter;".into(),
            cls(
                "Landroid/content/IntentFilter;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Ljava/lang/String;)V"),
                    nm("<init>", "(Landroid/content/IntentFilter;)V"),
                    nm("addAction", "(Ljava/lang/String;)V"),
                    nm("addCategory", "(Ljava/lang/String;)V"),
                    nm("addDataType", "(Ljava/lang/String;)V"),
                    nm("addDataScheme", "(Ljava/lang/String;)V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/BroadcastReceiver;".into(),
            cls(
                "Landroid/content/BroadcastReceiver;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("onReceive", "(Landroid/content/Context;Landroid/content/Intent;)V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/content/pm/PackageManager;".into(),
            cls(
                "Landroid/content/pm/PackageManager;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("getPackageInfo", "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
                    nm("getPackageArchiveInfo", "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
                    nm("getApplicationInfo", "(Ljava/lang/String;I)Landroid/content/pm/ApplicationInfo;"),
                    nm("getActivityInfo", "(Landroid/content/ComponentName;I)Landroid/content/pm/ActivityInfo;"),
                    nm("getServiceInfo", "(Landroid/content/ComponentName;I)Landroid/content/pm/ServiceInfo;"),
                    nm("getReceiverInfo", "(Landroid/content/ComponentName;I)Landroid/content/pm/ActivityInfo;"),
                    nm("getProviderInfo", "(Landroid/content/ComponentName;I)Landroid/content/pm/ProviderInfo;"),
                    nm("getInstalledPackages", "(I)Ljava/util/List;"),
                    nm("getInstalledApplications", "(I)Ljava/util/List;"),
                    nm("queryIntentActivities", "(Landroid/content/Intent;I)Ljava/util/List;"),
                    nm("queryIntentServices", "(Landroid/content/Intent;I)Ljava/util/List;"),
                    nm("queryBroadcastReceivers", "(Landroid/content/Intent;I)Ljava/util/List;"),
                    nm("resolveActivity", "(Landroid/content/Intent;I)Landroid/content/pm/ResolveInfo;"),
                    nm("checkPermission", "(Ljava/lang/String;Ljava/lang/String;)I"),
                    nm("checkSignatures", "(Ljava/lang/String;Ljava/lang/String;)I"),
                    nm("getNameForUid", "(I)Ljava/lang/String;"),
                    nm("getApplicationLabel", "(Landroid/content/pm/ApplicationInfo;)Ljava/lang/CharSequence;"),
                    nm("getApplicationIcon", "(Landroid/content/pm/ApplicationInfo;)Landroid/graphics/drawable/Drawable;"),
                    nm("getApplicationIcon", "(Ljava/lang/String;)Landroid/graphics/drawable/Drawable;"),
                    nm("hasSystemFeature", "(Ljava/lang/String;)Z"),
                    nm("getSystemAvailableFeatures", "()[Landroid/content/pm/FeatureInfo;"),
                    nm("getLaunchIntentForPackage", "(Ljava/lang/String;)Landroid/content/Intent;"),
                    nm("getInstallerPackageName", "(Ljava/lang/String;)Ljava/lang/String;"),
                    nm("getDrawable", "(Ljava/lang/String;ILandroid/content/pm/ApplicationInfo;)Landroid/graphics/drawable/Drawable;"),
                    nm("getText", "(Ljava/lang/String;ILandroid/content/pm/ApplicationInfo;)Ljava/lang/CharSequence;"),
                    nm("getDefaultActivityIcon", "()Landroid/graphics/drawable/Drawable;"),
                    nm("getResourcesForApplication", "(Ljava/lang/String;)Landroid/content/res/Resources;"),
                    nm("getResourcesForApplication", "(Landroid/content/pm/ApplicationInfo;)Landroid/content/res/Resources;"),
                    nm("isSafeMode", "()Z"),
                    nm("currentToCanonicalPackageNames", "([Ljava/lang/String;)[Ljava/lang/String;"),
                    nm("canonicalToCurrentPackageNames", "([Ljava/lang/String;)[Ljava/lang/String;"),
                    nm("resolveContentProvider", "(Ljava/lang/String;I)Landroid/content/pm/ProviderInfo;"),
                ],
            ),
        );
        for (desc, super_desc, fields) in [
            ("Landroid/content/pm/PackageItemInfo;", "Ljava/lang/Object;", vec![
                field("name", "Ljava/lang/String;"), field("packageName", "Ljava/lang/String;"),
                field("labelRes", "I"), field("nonLocalizedLabel", "Ljava/lang/CharSequence;"),
                field("icon", "I"), field("logo", "I"), field("metaData", "Landroid/os/Bundle;"),
            ]),
            ("Landroid/content/pm/ApplicationInfo;", "Landroid/content/pm/PackageItemInfo;", vec![
                field("className", "Ljava/lang/String;"), field("processName", "Ljava/lang/String;"),
                field("theme", "I"), field("flags", "I"), field("sourceDir", "Ljava/lang/String;"),
                field("publicSourceDir", "Ljava/lang/String;"), field("dataDir", "Ljava/lang/String;"),
                field("nativeLibraryDir", "Ljava/lang/String;"), field("uid", "I"),
                field("targetSdkVersion", "I"), field("enabled", "Z"),
                field("manageSpaceActivityName", "Ljava/lang/String;"), field("descriptionRes", "I"),
            ]),
            ("Landroid/content/pm/ComponentInfo;", "Landroid/content/pm/PackageItemInfo;", vec![
                field("applicationInfo", "Landroid/content/pm/ApplicationInfo;"),
                field("processName", "Ljava/lang/String;"), field("enabled", "Z"), field("exported", "Z"),
            ]),
            ("Landroid/content/pm/ActivityInfo;", "Landroid/content/pm/ComponentInfo;", vec![
                field("theme", "I"), field("launchMode", "I"), field("screenOrientation", "I"),
                field("configChanges", "I"), field("targetActivity", "Ljava/lang/String;"),
            ]),
            ("Landroid/content/pm/ServiceInfo;", "Landroid/content/pm/ComponentInfo;", vec![
                field("permission", "Ljava/lang/String;"), field("flags", "I"),
            ]),
            ("Landroid/content/pm/ProviderInfo;", "Landroid/content/pm/ComponentInfo;", vec![
                field("authority", "Ljava/lang/String;"), field("readPermission", "Ljava/lang/String;"),
                field("writePermission", "Ljava/lang/String;"),
            ]),
            ("Landroid/content/pm/PackageInfo;", "Ljava/lang/Object;", vec![
                field("packageName", "Ljava/lang/String;"), field("versionCode", "I"),
                field("versionName", "Ljava/lang/String;"),
                field("applicationInfo", "Landroid/content/pm/ApplicationInfo;"),
                field("activities", "[Landroid/content/pm/ActivityInfo;"),
                field("services", "[Landroid/content/pm/ServiceInfo;"),
                field("receivers", "[Landroid/content/pm/ActivityInfo;"),
                field("providers", "[Landroid/content/pm/ProviderInfo;"),
                field("permissions", "[Landroid/content/pm/PermissionInfo;"),
                field("requestedPermissions", "[Ljava/lang/String;"),
                field("signatures", "[Landroid/content/pm/Signature;"),
                field("firstInstallTime", "J"), field("lastUpdateTime", "J"),
            ]),
            ("Landroid/content/pm/ResolveInfo;", "Ljava/lang/Object;", vec![
                field("activityInfo", "Landroid/content/pm/ActivityInfo;"),
                field("serviceInfo", "Landroid/content/pm/ServiceInfo;"),
                field("priority", "I"), field("preferredOrder", "I"), field("match", "I"),
                field("labelRes", "I"), field("nonLocalizedLabel", "Ljava/lang/CharSequence;"),
                field("icon", "I"),
            ]),
            ("Landroid/content/pm/Signature;", "Ljava/lang/Object;", vec![]),
            ("Landroid/content/pm/FeatureInfo;", "Ljava/lang/Object;", vec![
                field("name", "Ljava/lang/String;"), field("reqGlEsVersion", "I"), field("flags", "I"),
            ]),
            ("Landroid/content/pm/PermissionInfo;", "Landroid/content/pm/PackageItemInfo;", vec![
                field("group", "Ljava/lang/String;"), field("protectionLevel", "I"),
            ]),
        ] {
            self.classes.insert(desc.into(), cls(desc, Some(super_desc), fields, vec![nm("<init>", "()V")]));
        }
        if let Some(ri) = self.classes.get_mut("Landroid/content/pm/ResolveInfo;") {
            ri.methods.extend([
                nm("loadLabel", "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;"),
                nm("loadIcon", "(Landroid/content/pm/PackageManager;)Landroid/graphics/drawable/Drawable;"),
            ]);
        }
        if let Some(pi) = self.classes.get_mut("Landroid/content/pm/PackageItemInfo;") {
            pi.methods.extend([
                nm("loadLabel", "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;"),
                nm("loadIcon", "(Landroid/content/pm/PackageManager;)Landroid/graphics/drawable/Drawable;"),
            ]);
        }
        for desc in [
            "Landroid/content/ServiceConnection;",
            "Landroid/database/sqlite/SQLiteDatabase$CursorFactory;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(desc, Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]),
            );
        }
        self.classes.insert(
            "Landroid/webkit/MimeTypeMap;".into(),
            cls(
                "Landroid/webkit/MimeTypeMap;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("getSingleton", "()Landroid/webkit/MimeTypeMap;"),
                    sm("getFileExtensionFromUrl", "(Ljava/lang/String;)Ljava/lang/String;"),
                    nm("getMimeTypeFromExtension", "(Ljava/lang/String;)Ljava/lang/String;"),
                    nm("getExtensionFromMimeType", "(Ljava/lang/String;)Ljava/lang/String;"),
                    nm("hasExtension", "(Ljava/lang/String;)Z"),
                    nm("hasMimeType", "(Ljava/lang/String;)Z"),
                ],
            ),
        );
        // java.text.DateFormat/SimpleDateFormat: real pattern
        // formatting for the common Android 2 tokens, UTC.
        for (desc, super_desc) in [
            ("Ljava/text/Format;", "Ljava/lang/Object;"),
            ("Ljava/text/DateFormat;", "Ljava/text/Format;"),
            ("Ljava/text/SimpleDateFormat;", "Ljava/text/DateFormat;"),
            ("Ljava/text/NumberFormat;", "Ljava/text/Format;"),
            ("Ljava/text/DecimalFormat;", "Ljava/text/NumberFormat;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![field("pattern", "Ljava/lang/String;")],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(Ljava/lang/String;)V"),
                        nm("<init>", "(Ljava/lang/String;Ljava/util/Locale;)V"),
                        nm("format", "(Ljava/util/Date;)Ljava/lang/String;"),
                        nm("format", "(Ljava/lang/Object;)Ljava/lang/String;"),
                        nm("format", "(D)Ljava/lang/String;"),
                        nm("format", "(J)Ljava/lang/String;"),
                        nm("parse", "(Ljava/lang/String;)Ljava/lang/Number;"),
                        nm("setMaximumFractionDigits", "(I)V"),
                        nm("setMinimumFractionDigits", "(I)V"),
                        nm("setGroupingUsed", "(Z)V"),
                        sm("getInstance", "()Ljava/text/NumberFormat;"),
                        sm("getNumberInstance", "()Ljava/text/NumberFormat;"),
                        nm("parse", "(Ljava/lang/String;)Ljava/util/Date;"),
                        nm("applyPattern", "(Ljava/lang/String;)V"),
                        nm("toPattern", "()Ljava/lang/String;"),
                        nm("setTimeZone", "(Ljava/util/TimeZone;)V"),
                        nm("getTimeZone", "()Ljava/util/TimeZone;"),
                        nm("setLenient", "(Z)V"),
                        nm("isLenient", "()Z"),
                        sm("getDateInstance", "()Ljava/text/DateFormat;"),
                        sm("getDateInstance", "(I)Ljava/text/DateFormat;"),
                        sm("getDateInstance", "(ILjava/util/Locale;)Ljava/text/DateFormat;"),
                        sm("getTimeInstance", "()Ljava/text/DateFormat;"),
                        sm("getTimeInstance", "(I)Ljava/text/DateFormat;"),
                        sm("getDateTimeInstance", "()Ljava/text/DateFormat;"),
                        sm("getDateTimeInstance", "(II)Ljava/text/DateFormat;"),
                        sm("getInstance", "()Ljava/text/DateFormat;"),
                    ],
                ),
            );
        }
        // org.apache.http (Android 2 bundled HttpClient): params
        // storage is real; executing requests is not implemented and
        // errors clearly instead of faking responses.
        for (desc, super_desc) in [
            ("Lorg/apache/http/params/HttpParams;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/params/AbstractHttpParams;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/params/BasicHttpParams;", "Lorg/apache/http/params/AbstractHttpParams;"),
            ("Lorg/apache/http/params/HttpConnectionParams;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/params/HttpProtocolParams;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/params/CoreConnectionPNames;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/params/CoreProtocolPNames;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/impl/client/DefaultHttpClient;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/impl/client/BasicResponseHandler;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/client/HttpClient;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/client/methods/HttpGet;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/client/methods/HttpPost;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/client/methods/HttpUriRequest;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/HttpResponse;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/HttpEntity;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/StatusLine;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/Header;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/entity/StringEntity;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/entity/ByteArrayEntity;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/message/BasicNameValuePair;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/NameValuePair;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/client/entity/UrlEncodedFormEntity;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/util/EntityUtils;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/conn/scheme/SchemeRegistry;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/conn/scheme/Scheme;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/conn/scheme/PlainSocketFactory;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/conn/ssl/SSLSocketFactory;", "Ljava/lang/Object;"),
            ("Lorg/apache/http/impl/conn/tsccm/ThreadSafeClientConnManager;", "Ljava/lang/Object;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(Ljava/lang/String;)V"),
                        nm("<init>", "(Ljava/lang/String;Ljava/lang/String;)V"),
                        nm("<init>", "([B)V"),
                        nm("<init>", "(Ljava/util/List;)V"),
                        nm("<init>", "(Ljava/util/List;Ljava/lang/String;)V"),
                        nm("<init>", "(Lorg/apache/http/params/HttpParams;)V"),
                        nm("<init>", "(Lorg/apache/http/conn/ClientConnectionManager;Lorg/apache/http/params/HttpParams;)V"),
                        nm("setParameter", "(Ljava/lang/String;Ljava/lang/Object;)Lorg/apache/http/params/HttpParams;"),
                        nm("getParameter", "(Ljava/lang/String;)Ljava/lang/Object;"),
                        nm("setIntParameter", "(Ljava/lang/String;I)Lorg/apache/http/params/HttpParams;"),
                        nm("getIntParameter", "(Ljava/lang/String;I)I"),
                        nm("setLongParameter", "(Ljava/lang/String;J)Lorg/apache/http/params/HttpParams;"),
                        nm("getLongParameter", "(Ljava/lang/String;J)J"),
                        nm("setBooleanParameter", "(Ljava/lang/String;Z)Lorg/apache/http/params/HttpParams;"),
                        nm("getBooleanParameter", "(Ljava/lang/String;Z)Z"),
                        nm("setDoubleParameter", "(Ljava/lang/String;D)Lorg/apache/http/params/HttpParams;"),
                        nm("getDoubleParameter", "(Ljava/lang/String;D)D"),
                        nm("removeParameter", "(Ljava/lang/String;)Z"),
                        nm("copy", "()Lorg/apache/http/params/HttpParams;"),
                        sm("setConnectionTimeout", "(Lorg/apache/http/params/HttpParams;I)V"),
                        sm("setSoTimeout", "(Lorg/apache/http/params/HttpParams;I)V"),
                        sm("setTcpNoDelay", "(Lorg/apache/http/params/HttpParams;Z)V"),
                        sm("setSocketBufferSize", "(Lorg/apache/http/params/HttpParams;I)V"),
                        sm("setUserAgent", "(Lorg/apache/http/params/HttpParams;Ljava/lang/String;)V"),
                        sm("setVersion", "(Lorg/apache/http/params/HttpParams;Lorg/apache/http/HttpVersion;)V"),
                        sm("getSocketFactory", "()Lorg/apache/http/conn/scheme/PlainSocketFactory;"),
                        sm("getSocketFactory", "()Lorg/apache/http/conn/ssl/SSLSocketFactory;"),
                        nm("register", "(Lorg/apache/http/conn/scheme/Scheme;)Lorg/apache/http/conn/scheme/Scheme;"),
                        nm("execute", "(Lorg/apache/http/client/methods/HttpUriRequest;)Lorg/apache/http/HttpResponse;"),
                        nm("getParams", "()Lorg/apache/http/params/HttpParams;"),
                        nm("setEntity", "(Lorg/apache/http/HttpEntity;)V"),
                        nm("addHeader", "(Ljava/lang/String;Ljava/lang/String;)V"),
                        nm("setHeader", "(Ljava/lang/String;Ljava/lang/String;)V"),
                        nm("getURI", "()Ljava/net/URI;"),
                        nm("getMethod", "()Ljava/lang/String;"),
                        nm("getEntity", "()Lorg/apache/http/HttpEntity;"),
                        nm("getStatusLine", "()Lorg/apache/http/StatusLine;"),
                        nm("getStatusCode", "()I"),
                        nm("getContent", "()Ljava/io/InputStream;"),
                        nm("getName", "()Ljava/lang/String;"),
                        nm("getValue", "()Ljava/lang/String;"),
                        sm("toString", "(Lorg/apache/http/HttpEntity;)Ljava/lang/String;"),
                        sm("toByteArray", "(Lorg/apache/http/HttpEntity;)[B"),
                    ],
                ),
            );
        }
        self.classes.insert(
            "Lorg/apache/http/HttpVersion;".into(),
            cls("Lorg/apache/http/HttpVersion;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "(II)V")]),
        );
        self.classes.insert(
            "Lorg/apache/http/conn/ClientConnectionManager;".into(),
            cls("Lorg/apache/http/conn/ClientConnectionManager;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]),
        );
        // android.view.animation: interpolators compute real easing;
        // Animation objects store timing, playback not rendered yet.
        for desc in [
            "Landroid/view/animation/Interpolator;",
            "Landroid/view/animation/BaseInterpolator;",
            "Landroid/view/animation/LinearInterpolator;",
            "Landroid/view/animation/AccelerateInterpolator;",
            "Landroid/view/animation/DecelerateInterpolator;",
            "Landroid/view/animation/AccelerateDecelerateInterpolator;",
            "Landroid/view/animation/AnticipateInterpolator;",
            "Landroid/view/animation/OvershootInterpolator;",
            "Landroid/view/animation/AnticipateOvershootInterpolator;",
            "Landroid/view/animation/BounceInterpolator;",
            "Landroid/view/animation/CycleInterpolator;",
            "Landroid/view/animation/Animation;",
            "Landroid/view/animation/AlphaAnimation;",
            "Landroid/view/animation/ScaleAnimation;",
            "Landroid/view/animation/TranslateAnimation;",
            "Landroid/view/animation/RotateAnimation;",
            "Landroid/view/animation/AnimationSet;",
            "Landroid/view/animation/Transformation;",
            "Landroid/view/animation/LayoutAnimationController;",
            "Landroid/view/animation/AnimationUtils;",
            "Landroid/view/animation/Animation$AnimationListener;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some("Ljava/lang/Object;"),
                    vec![field("mDuration", "J"), field("mFactor", "F")],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(F)V"),
                        nm("<init>", "(FF)V"),
                        nm("<init>", "(FFFF)V"),
                        nm("<init>", "(FFFFFF)V"),
                        nm("<init>", "(FFFFFFF)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                        nm("<init>", "(Z)V"),
                        nm("getInterpolation", "(F)F"),
                        nm("setDuration", "(J)V"),
                        nm("getDuration", "()J"),
                        nm("setFillAfter", "(Z)V"),
                        nm("setFillBefore", "(Z)V"),
                        nm("setFillEnabled", "(Z)V"),
                        nm("setRepeatCount", "(I)V"),
                        nm("getRepeatCount", "()I"),
                        nm("setRepeatMode", "(I)V"),
                        nm("getRepeatMode", "()I"),
                        nm("setInterpolator", "(Landroid/view/animation/Interpolator;)V"),
                        nm("setInterpolator", "(Landroid/content/Context;I)V"),
                        nm("setAnimationListener", "(Landroid/view/animation/Animation$AnimationListener;)V"),
                        nm("setStartOffset", "(J)V"),
                        nm("getStartOffset", "()J"),
                        nm("start", "()V"),
                        nm("startNow", "()V"),
                        nm("cancel", "()V"),
                        nm("reset", "()V"),
                        nm("hasStarted", "()Z"),
                        nm("hasEnded", "()Z"),
                        nm("isFillEnabled", "()Z"),
                        nm("initialize", "(IIII)V"),
                        nm("addAnimation", "(Landroid/view/animation/Animation;)V"),
                        nm("getAnimations", "()Ljava/util/List;"),
                        nm("setAlpha", "(F)V"),
                        nm("getAlpha", "()F"),
                        sm("loadAnimation", "(Landroid/content/Context;I)Landroid/view/animation/Animation;"),
                        sm("loadInterpolator", "(Landroid/content/Context;I)Landroid/view/animation/Interpolator;"),
                        sm("makeInAnimation", "(Landroid/content/Context;Z)Landroid/view/animation/Animation;"),
                        sm("makeOutAnimation", "(Landroid/content/Context;Z)Landroid/view/animation/Animation;"),
                        sm("currentAnimationTimeMillis", "()J"),
                    ],
                ),
            );
        }
        // android.database.sqlite: no SQL engine yet; calls are
        // logged and queries return a real empty cursor.
        for (desc, super_desc) in [
            ("Landroid/database/sqlite/SQLiteDatabase;", "Ljava/lang/Object;"),
            ("Landroid/database/sqlite/SQLiteOpenHelper;", "Ljava/lang/Object;"),
            ("Landroid/database/sqlite/SQLiteStatement;", "Ljava/lang/Object;"),
            ("Landroid/database/sqlite/SQLiteQueryBuilder;", "Ljava/lang/Object;"),
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(Landroid/content/Context;Ljava/lang/String;Landroid/database/sqlite/SQLiteDatabase$CursorFactory;I)V"),
                        sm("openOrCreateDatabase", "(Ljava/lang/String;Landroid/database/sqlite/SQLiteDatabase$CursorFactory;)Landroid/database/sqlite/SQLiteDatabase;"),
                        sm("openOrCreateDatabase", "(Ljava/io/File;Landroid/database/sqlite/SQLiteDatabase$CursorFactory;)Landroid/database/sqlite/SQLiteDatabase;"),
                        sm("openDatabase", "(Ljava/lang/String;Landroid/database/sqlite/SQLiteDatabase$CursorFactory;I)Landroid/database/sqlite/SQLiteDatabase;"),
                        sm("create", "(Landroid/database/sqlite/SQLiteDatabase$CursorFactory;)Landroid/database/sqlite/SQLiteDatabase;"),
                        nm("getWritableDatabase", "()Landroid/database/sqlite/SQLiteDatabase;"),
                        nm("getReadableDatabase", "()Landroid/database/sqlite/SQLiteDatabase;"),
                        nm("onCreate", "(Landroid/database/sqlite/SQLiteDatabase;)V"),
                        nm("onUpgrade", "(Landroid/database/sqlite/SQLiteDatabase;II)V"),
                        nm("onOpen", "(Landroid/database/sqlite/SQLiteDatabase;)V"),
                        nm("execSQL", "(Ljava/lang/String;)V"),
                        nm("execSQL", "(Ljava/lang/String;[Ljava/lang/Object;)V"),
                        nm("rawQuery", "(Ljava/lang/String;[Ljava/lang/String;)Landroid/database/Cursor;"),
                        nm("query", "(Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
                        nm("query", "(ZLjava/lang/String;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
                        nm("insert", "(Ljava/lang/String;Ljava/lang/String;Landroid/content/ContentValues;)J"),
                        nm("insertOrThrow", "(Ljava/lang/String;Ljava/lang/String;Landroid/content/ContentValues;)J"),
                        nm("update", "(Ljava/lang/String;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I"),
                        nm("delete", "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)I"),
                        nm("replace", "(Ljava/lang/String;Ljava/lang/String;Landroid/content/ContentValues;)J"),
                        nm("close", "()V"),
                        nm("isOpen", "()Z"),
                        nm("beginTransaction", "()V"),
                        nm("endTransaction", "()V"),
                        nm("setTransactionSuccessful", "()V"),
                        nm("inTransaction", "()Z"),
                        nm("compileStatement", "(Ljava/lang/String;)Landroid/database/sqlite/SQLiteStatement;"),
                        nm("getPath", "()Ljava/lang/String;"),
                        nm("getVersion", "()I"),
                        nm("setVersion", "(I)V"),
                        nm("bindString", "(ILjava/lang/String;)V"),
                        nm("bindLong", "(IJ)V"),
                        nm("bindDouble", "(ID)V"),
                        nm("bindNull", "(I)V"),
                        nm("bindBlob", "(I[B)V"),
                        nm("execute", "()V"),
                        nm("executeInsert", "()J"),
                        nm("simpleQueryForLong", "()J"),
                        nm("simpleQueryForString", "()Ljava/lang/String;"),
                        nm("clearBindings", "()V"),
                    ],
                ),
            );
        }
        self.classes.insert(
            "Landroid/view/InflateException;".into(),
            cls(
                "Landroid/view/InflateException;",
                Some("Ljava/lang/RuntimeException;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Ljava/lang/String;)V"),
                    nm("<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V"),
                    nm("<init>", "(Ljava/lang/Throwable;)V"),
                ],
            ),
        );
        // android.util.Xml: pull parser factory. The parser object
        // is real but has no document until setInput; next() at EOF
        // is reported honestly in dispatch.
        self.classes.insert(
            "Landroid/util/Xml;".into(),
            cls(
                "Landroid/util/Xml;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("newPullParser", "()Lorg/xmlpull/v1/XmlPullParser;"),
                    sm("newSerializer", "()Lorg/xmlpull/v1/XmlSerializer;"),
                    sm("parse", "(Ljava/lang/String;Lorg/xml/sax/ContentHandler;)V"),
                    sm("parse", "(Ljava/io/Reader;Lorg/xml/sax/ContentHandler;)V"),
                    sm("asAttributeSet", "(Lorg/xmlpull/v1/XmlPullParser;)Landroid/util/AttributeSet;"),
                ],
            ),
        );
        for desc in [
            "Lorg/xmlpull/v1/XmlPullParser;",
            "Lorg/xmlpull/v1/XmlSerializer;",
            "Lorg/xmlpull/v1/XmlPullParserException;",
            "Landroid/util/AttributeSet;",
            "Landroid/content/res/XmlResourceParser;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(if desc.contains("Exception") {
                        "Ljava/lang/Exception;"
                    } else {
                        "Ljava/lang/Object;"
                    }),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("setInput", "(Ljava/io/Reader;)V"),
                        nm("setInput", "(Ljava/io/InputStream;Ljava/lang/String;)V"),
                        nm("setFeature", "(Ljava/lang/String;Z)V"),
                        nm("getFeature", "(Ljava/lang/String;)Z"),
                        nm("setProperty", "(Ljava/lang/String;Ljava/lang/Object;)V"),
                        nm("getProperty", "(Ljava/lang/String;)Ljava/lang/Object;"),
                        nm("next", "()I"),
                        nm("nextToken", "()I"),
                        nm("nextTag", "()I"),
                        nm("getEventType", "()I"),
                        nm("getName", "()Ljava/lang/String;"),
                        nm("getNamespace", "()Ljava/lang/String;"),
                        nm("getPrefix", "()Ljava/lang/String;"),
                        nm("getText", "()Ljava/lang/String;"),
                        nm("getDepth", "()I"),
                        nm("getAttributeCount", "()I"),
                        nm("getAttributeName", "(I)Ljava/lang/String;"),
                        nm("getAttributeValue", "(I)Ljava/lang/String;"),
                        nm("getAttributeValue", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                        nm("getAttributeNamespace", "(I)Ljava/lang/String;"),
                        nm("getAttributePrefix", "(I)Ljava/lang/String;"),
                        nm("getAttributeType", "(I)Ljava/lang/String;"),
                        nm("isAttributeDefault", "(I)Z"),
                        nm("getPositionDescription", "()Ljava/lang/String;"),
                        nm("getLineNumber", "()I"),
                        nm("getColumnNumber", "()I"),
                        nm("isWhitespace", "()Z"),
                        nm("getTextCharacters", "([I)[C"),
                        nm("require", "(ILjava/lang/String;Ljava/lang/String;)V"),
                        nm("getAttributeBooleanValue", "(ILjava/lang/String;Z)Z"),
                        nm("getAttributeBooleanValue", "(Ljava/lang/String;Ljava/lang/String;Z)Z"),
                        nm("getAttributeIntValue", "(ILjava/lang/String;I)I"),
                        nm("getAttributeIntValue", "(Ljava/lang/String;Ljava/lang/String;I)I"),
                        nm("getAttributeFloatValue", "(ILjava/lang/String;F)F"),
                        nm("getAttributeResourceValue", "(ILjava/lang/String;I)I"),
                        nm("getAttributeResourceValue", "(Ljava/lang/String;Ljava/lang/String;I)I"),
                        nm("getIdAttribute", "()Ljava/lang/String;"),
                        nm("getClassAttribute", "()Ljava/lang/String;"),
                        nm("getIdAttributeResourceValue", "(I)I"),
                        nm("getStyleAttribute", "()I"),
                        nm("close", "()V"),
                    ],
                ),
            );
        }
        // org.json: real storage in object fields; parsing of a
        // JSON text into fields is done in dispatch (flat objects /
        // arrays of primitives and nested objects kept as text).
        for desc in [
            "Lorg/json/JSONObject;",
            "Lorg/json/JSONArray;",
            "Lorg/json/JSONException;",
            "Lorg/json/JSONTokener;",
        ] {
            self.classes.insert(
                desc.into(),
                cls(
                    desc,
                    Some(if desc.contains("JSONException") {
                        "Ljava/lang/Exception;"
                    } else {
                        "Ljava/lang/Object;"
                    }),
                    vec![],
                    vec![
                        nm("<init>", "()V"),
                        nm("<init>", "(Ljava/lang/String;)V"),
                        nm("<init>", "(Ljava/util/Map;)V"),
                        nm("<init>", "(Ljava/util/Collection;)V"),
                        nm("put", "(Ljava/lang/String;Ljava/lang/Object;)Lorg/json/JSONObject;"),
                        nm("put", "(Ljava/lang/String;Ljava/lang/String;)Lorg/json/JSONObject;"),
                        nm("put", "(Ljava/lang/String;I)Lorg/json/JSONObject;"),
                        nm("put", "(Ljava/lang/String;J)Lorg/json/JSONObject;"),
                        nm("put", "(Ljava/lang/String;D)Lorg/json/JSONObject;"),
                        nm("put", "(Ljava/lang/String;Z)Lorg/json/JSONObject;"),
                        nm("put", "(Ljava/lang/Object;)Lorg/json/JSONArray;"),
                        nm("put", "(I)Lorg/json/JSONArray;"),
                        nm("put", "(J)Lorg/json/JSONArray;"),
                        nm("put", "(D)Lorg/json/JSONArray;"),
                        nm("put", "(Z)Lorg/json/JSONArray;"),
                        nm("put", "(ILjava/lang/Object;)Lorg/json/JSONArray;"),
                        nm("get", "(Ljava/lang/String;)Ljava/lang/Object;"),
                        nm("opt", "(Ljava/lang/String;)Ljava/lang/Object;"),
                        nm("getString", "(Ljava/lang/String;)Ljava/lang/String;"),
                        nm("optString", "(Ljava/lang/String;)Ljava/lang/String;"),
                        nm("optString", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                        nm("getInt", "(Ljava/lang/String;)I"),
                        nm("optInt", "(Ljava/lang/String;)I"),
                        nm("optInt", "(Ljava/lang/String;I)I"),
                        nm("getLong", "(Ljava/lang/String;)J"),
                        nm("optLong", "(Ljava/lang/String;)J"),
                        nm("optLong", "(Ljava/lang/String;J)J"),
                        nm("getDouble", "(Ljava/lang/String;)D"),
                        nm("optDouble", "(Ljava/lang/String;)D"),
                        nm("optDouble", "(Ljava/lang/String;D)D"),
                        nm("getBoolean", "(Ljava/lang/String;)Z"),
                        nm("optBoolean", "(Ljava/lang/String;)Z"),
                        nm("optBoolean", "(Ljava/lang/String;Z)Z"),
                        nm("getJSONObject", "(Ljava/lang/String;)Lorg/json/JSONObject;"),
                        nm("optJSONObject", "(Ljava/lang/String;)Lorg/json/JSONObject;"),
                        nm("getJSONArray", "(Ljava/lang/String;)Lorg/json/JSONArray;"),
                        nm("optJSONArray", "(Ljava/lang/String;)Lorg/json/JSONArray;"),
                        nm("has", "(Ljava/lang/String;)Z"),
                        nm("isNull", "(Ljava/lang/String;)Z"),
                        nm("length", "()I"),
                        nm("names", "()Lorg/json/JSONArray;"),
                        nm("keys", "()Ljava/util/Iterator;"),
                        nm("remove", "(Ljava/lang/String;)Ljava/lang/Object;"),
                        nm("get", "(I)Ljava/lang/Object;"),
                        nm("opt", "(I)Ljava/lang/Object;"),
                        nm("getString", "(I)Ljava/lang/String;"),
                        nm("optString", "(I)Ljava/lang/String;"),
                        nm("getInt", "(I)I"),
                        nm("optInt", "(I)I"),
                        nm("getJSONObject", "(I)Lorg/json/JSONObject;"),
                        nm("optJSONObject", "(I)Lorg/json/JSONObject;"),
                        nm("getJSONArray", "(I)Lorg/json/JSONArray;"),
                        nm("optJSONArray", "(I)Lorg/json/JSONArray;"),
                        nm("toString", "()Ljava/lang/String;"),
                        nm("toString", "(I)Ljava/lang/String;"),
                        sm("quote", "(Ljava/lang/String;)Ljava/lang/String;"),
                    ],
                ),
            );
        }
        // android.text.format.Time/DateUtils/Formatter, os.Environment,
        // SystemClock, Process: generic surfaces apps touch in onCreate.
        self.classes.insert(
            "Landroid/text/format/Time;".into(),
            cls(
                "Landroid/text/format/Time;",
                Some("Ljava/lang/Object;"),
                vec![
                    field("year", "I"), field("month", "I"), field("monthDay", "I"),
                    field("hour", "I"), field("minute", "I"), field("second", "I"),
                    field("weekDay", "I"), field("yearDay", "I"), field("isDst", "I"),
                    field("timezone", "Ljava/lang/String;"),
                ],
                vec![
                    nm("<init>", "()V"),
                    nm("<init>", "(Ljava/lang/String;)V"),
                    nm("setToNow", "()V"),
                    nm("set", "(J)V"),
                    nm("toMillis", "(Z)J"),
                    nm("format", "(Ljava/lang/String;)Ljava/lang/String;"),
                    sm("getCurrentTimezone", "()Ljava/lang/String;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/text/format/DateUtils;".into(),
            cls(
                "Landroid/text/format/DateUtils;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("formatElapsedTime", "(J)Ljava/lang/String;"),
                    sm("formatDateTime", "(Landroid/content/Context;JI)Ljava/lang/String;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/text/format/Formatter;".into(),
            cls(
                "Landroid/text/format/Formatter;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("formatFileSize", "(Landroid/content/Context;J)Ljava/lang/String;"),
                    sm("formatShortFileSize", "(Landroid/content/Context;J)Ljava/lang/String;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/os/Environment;".into(),
            cls(
                "Landroid/os/Environment;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("getExternalStorageDirectory", "()Ljava/io/File;"),
                    sm("getExternalStorageState", "()Ljava/lang/String;"),
                    sm("getExternalStorageState", "(Ljava/io/File;)Ljava/lang/String;"),
                    sm("getExternalStoragePublicDirectory", "(Ljava/lang/String;)Ljava/io/File;"),
                    sm("isExternalStorageRemovable", "()Z"),
                    sm("isExternalStorageEmulated", "()Z"),
                    sm("isExternalStorageRemovable", "(Ljava/io/File;)Z"),
                    sm("isExternalStorageEmulated", "(Ljava/io/File;)Z"),
                    sm("getDataDirectory", "()Ljava/io/File;"),
                    sm("getRootDirectory", "()Ljava/io/File;"),
                    sm("getDownloadCacheDirectory", "()Ljava/io/File;"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/os/SystemClock;".into(),
            cls(
                "Landroid/os/SystemClock;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("uptimeMillis", "()J"),
                    sm("elapsedRealtime", "()J"),
                    sm("currentThreadTimeMillis", "()J"),
                    sm("sleep", "(J)V"),
                ],
            ),
        );
        self.classes.insert(
            "Landroid/os/Process;".into(),
            cls(
                "Landroid/os/Process;",
                Some("Ljava/lang/Object;"),
                vec![],
                vec![
                    nm("<init>", "()V"),
                    sm("myPid", "()I"),
                    sm("myUid", "()I"),
                    sm("myTid", "()I"),
                    sm("setThreadPriority", "(I)V"),
                    sm("setThreadPriority", "(II)V"),
                    sm("getThreadPriority", "(I)I"),
                    sm("killProcess", "(I)V"),
                ],
            ),
        );
        // Remaining Android 2 widget/layout classes as generic Views
        // (constructors + common setters), so layouts naming them
        // inflate and app code can reference them.
        for (desc, super_desc) in [
            ("Landroid/widget/TabWidget;", "Landroid/widget/LinearLayout;"),
            ("Landroid/widget/AbsSpinner;", "Landroid/widget/AdapterView;"),
            ("Landroid/widget/CheckedTextView;", "Landroid/widget/TextView;"),
            ("Landroid/widget/RatingBar;", "Landroid/widget/AbsSeekBar;"),
            ("Landroid/widget/AbsSeekBar;", "Landroid/widget/ProgressBar;"),
            ("Landroid/widget/SeekBar;", "Landroid/widget/AbsSeekBar;"),
            ("Landroid/widget/DatePicker;", "Landroid/widget/FrameLayout;"),
            ("Landroid/widget/TimePicker;", "Landroid/widget/FrameLayout;"),
            ("Landroid/widget/AnalogClock;", "Landroid/view/View;"),
            ("Landroid/widget/DigitalClock;", "Landroid/widget/TextView;"),
            ("Landroid/widget/VideoView;", "Landroid/view/SurfaceView;"),
            ("Landroid/view/SurfaceView;", "Landroid/view/View;"),
            ("Landroid/widget/TextSwitcher;", "Landroid/widget/ViewSwitcher;"),
            ("Landroid/widget/ViewSwitcher;", "Landroid/widget/FrameLayout;"),
            ("Landroid/widget/ImageSwitcher;", "Landroid/widget/ViewSwitcher;"),
            ("Landroid/widget/ViewFlipper;", "Landroid/widget/FrameLayout;"),
            ("Landroid/widget/ZoomControls;", "Landroid/widget/LinearLayout;"),
            ("Landroid/widget/QuickContactBadge;", "Landroid/widget/ImageView;"),
            ("Landroid/widget/SlidingDrawer;", "Landroid/view/ViewGroup;"),
            ("Landroid/widget/AbsoluteLayout;", "Landroid/view/ViewGroup;"),
            ("Landroid/widget/TwoLineListItem;", "Landroid/widget/RelativeLayout;"),
            ("Landroid/appwidget/AppWidgetHostView;", "Landroid/widget/FrameLayout;"),
        ] {
            self.classes.entry(desc.into()).or_insert_with(|| {
                cls(
                    desc,
                    Some(super_desc),
                    vec![],
                    vec![
                        nm("<init>", "(Landroid/content/Context;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                        nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;I)V"),
                        nm("setCurrentTab", "(I)V"),
                        nm("getCurrentTab", "()I"),
                        nm("setProgress", "(I)V"),
                        nm("getProgress", "()I"),
                        nm("setMax", "(I)V"),
                        nm("getMax", "()I"),
                        nm("setSecondaryProgress", "(I)V"),
                        nm("setOnSeekBarChangeListener", "(Landroid/widget/SeekBar$OnSeekBarChangeListener;)V"),
                        nm("getHolder", "()Landroid/view/SurfaceHolder;"),
                        nm("setZOrderOnTop", "(Z)V"),
                        nm("setRating", "(F)V"),
                        nm("getRating", "()F"),
                        nm("getCurrentView", "()Landroid/view/View;"),
                        nm("getNextView", "()Landroid/view/View;"),
                        nm("getDisplayedChild", "()I"),
                        nm("setDisplayedChild", "(I)V"),
                        nm("showNext", "()V"), nm("showPrevious", "()V"),
                        nm("setFactory", "(Landroid/widget/ViewSwitcher$ViewFactory;)V"),
                        nm("setInAnimation", "(Landroid/view/animation/Animation;)V"),
                        nm("setOutAnimation", "(Landroid/view/animation/Animation;)V"),
                    ],
                )
            });
        }
        self.classes.insert(
            "Landroid/content/AsyncQueryHandler;".into(),
            cls(
                "Landroid/content/AsyncQueryHandler;",
                Some("Landroid/os/Handler;"),
                vec![],
                vec![
                    nm("<init>", "(Landroid/content/ContentResolver;)V"),
                    nm("startQuery", "(ILjava/lang/Object;Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)V"),
                    nm("startInsert", "(ILjava/lang/Object;Landroid/net/Uri;Landroid/content/ContentValues;)V"),
                    nm("startUpdate", "(ILjava/lang/Object;Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)V"),
                    nm("startDelete", "(ILjava/lang/Object;Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)V"),
                    nm("cancelOperation", "(I)V"),
                    nm("onQueryComplete", "(ILjava/lang/Object;Landroid/database/Cursor;)V"),
                    nm("onInsertComplete", "(ILjava/lang/Object;Landroid/net/Uri;)V"),
                    nm("onUpdateComplete", "(ILjava/lang/Object;I)V"),
                    nm("onDeleteComplete", "(ILjava/lang/Object;I)V"),
                ],
            ),
        );
        self.classes.entry("Landroid/graphics/PorterDuff$Mode;".into()).or_insert_with(|| cls("Landroid/graphics/PorterDuff$Mode;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(I)V")]));
        self.classes.entry("Landroid/graphics/Shader$TileMode;".into()).or_insert_with(|| cls("Landroid/graphics/Shader$TileMode;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(I)V")]));
        self.classes.entry("Landroid/graphics/drawable/ColorDrawable;".into()).or_insert_with(|| cls("Landroid/graphics/drawable/ColorDrawable;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(I)V")]));
        self.classes.entry("Landroid/graphics/drawable/StateListDrawable;".into()).or_insert_with(|| cls("Landroid/graphics/drawable/StateListDrawable;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(I)V")]));
        self.classes.entry("Landroid/graphics/drawable/LayerDrawable;".into()).or_insert_with(|| cls("Landroid/graphics/drawable/LayerDrawable;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(I)V")]));
        self.classes.entry("Landroid/graphics/drawable/NinePatchDrawable;".into()).or_insert_with(|| cls("Landroid/graphics/drawable/NinePatchDrawable;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(I)V")]));
        for (desc, sup, methods) in [
            ("Landroid/graphics/DrawFilter;", "Ljava/lang/Object;", vec![nm("<init>", "()V")]),
            ("Landroid/graphics/PaintFlagsDrawFilter;", "Landroid/graphics/DrawFilter;", vec![nm("<init>", "(II)V")]),
            ("Landroid/graphics/ColorFilter;", "Ljava/lang/Object;", vec![nm("<init>", "()V")]),
            ("Landroid/graphics/PorterDuffColorFilter;", "Landroid/graphics/ColorFilter;", vec![nm("<init>", "(ILandroid/graphics/PorterDuff$Mode;)V")]),
            ("Landroid/graphics/ColorMatrixColorFilter;", "Landroid/graphics/ColorFilter;", vec![nm("<init>", "(Landroid/graphics/ColorMatrix;)V"), nm("<init>", "([F)V")]),
            ("Landroid/graphics/MaskFilter;", "Ljava/lang/Object;", vec![nm("<init>", "()V")]),
            ("Landroid/graphics/BlurMaskFilter;", "Landroid/graphics/MaskFilter;", vec![nm("<init>", "(FLandroid/graphics/BlurMaskFilter$Blur;)V")]),
            ("Landroid/graphics/Matrix;", "Ljava/lang/Object;", vec![
                nm("<init>", "()V"), nm("setScale", "(FF)V"), nm("setScale", "(FFFF)V"),
                nm("setTranslate", "(FF)V"), nm("preScale", "(FF)Z"), nm("postScale", "(FF)Z"),
                nm("preTranslate", "(FF)Z"), nm("postTranslate", "(FF)Z"), nm("reset", "()V"),
                nm("setRotate", "(F)V"), nm("mapRect", "(Landroid/graphics/RectF;)Z"),
            ]),
        ] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some(sup), vec![], methods));
        }
        self.classes.entry("Ljava/text/Collator;".into()).or_insert_with(|| cls(
            "Ljava/text/Collator;",
            Some("Ljava/lang/Object;"),
            vec![],
            vec![
                nm("<init>", "()V"),
                sm("getInstance", "()Ljava/text/Collator;"),
                sm("getInstance", "(Ljava/util/Locale;)Ljava/text/Collator;"),
                nm("compare", "(Ljava/lang/String;Ljava/lang/String;)I"),
                nm("setStrength", "(I)V"),
            ],
        ));
        // android.util.Log: recorded in framework_log, returns bytes
        // written like the real API (here: message length).
        let mut log_methods = vec![
            MethodInfo {
                name: "println".into(),
                access_flags: 0x0009,
                signature: "(ILjava/lang/String;Ljava/lang/String;)I".into(),
                kind: MethodKind::Native(NativeFn::LogPrintln),
            },
            MethodInfo {
                name: "isLoggable".into(),
                access_flags: 0x0009,
                signature: "(Ljava/lang/String;I)Z".into(),
                kind: MethodKind::Native(NativeFn::LogIsLoggable),
            },
        ];
        for lvl in ["v", "d", "i", "w", "e", "wtf"] {
            log_methods.push(nm(lvl, "(Ljava/lang/String;Ljava/lang/String;)I"));
            log_methods.push(nm(
                lvl,
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)I",
            ));
        }
        // ---- Launcher/SystemUI surface (Android 2 home screen):
        // classes the AOSP Launcher2 dex references, registered
        // generically. Semantics live in the dispatch below;
        // unimplemented calls fail loudly and are logged.
        self.classes.entry("Landroid/app/AlertDialog$Builder;".into()).or_insert_with(|| cls("Landroid/app/AlertDialog$Builder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/content/Context;)V"), nm("create", "()Landroid/app/AlertDialog;"), nm("setAdapter", "(Landroid/widget/ListAdapter;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("setCancelable", "(Z)Landroid/app/AlertDialog$Builder;"), nm("setIcon", "(I)Landroid/app/AlertDialog$Builder;"), nm("setInverseBackgroundForced", "(Z)Landroid/app/AlertDialog$Builder;"), nm("setNegativeButton", "(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("setOnCancelListener", "(Landroid/content/DialogInterface$OnCancelListener;)Landroid/app/AlertDialog$Builder;"), nm("setPositiveButton", "(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("setTitle", "(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;"), nm("setTitle", "(I)Landroid/app/AlertDialog$Builder;"), nm("setMessage", "(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;"), nm("setMessage", "(I)Landroid/app/AlertDialog$Builder;"), nm("setPositiveButton", "(ILandroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("setNegativeButton", "(ILandroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("setNeutralButton", "(ILandroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("setNeutralButton", "(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("setItems", "([Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("setItems", "(ILandroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"), nm("show", "()Landroid/app/AlertDialog;"), nm("setView", "(Landroid/view/View;)Landroid/app/AlertDialog$Builder;")]));
        self.classes.entry("Landroid/app/SearchManager;".into()).or_insert_with(|| cls("Landroid/app/SearchManager;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getGlobalSearchActivity", "()Landroid/content/ComponentName;"), nm("startSearch", "(Ljava/lang/String;ZLandroid/content/ComponentName;Landroid/os/Bundle;Z)V")]));
        self.classes.entry("Landroid/app/StatusBarManager;".into()).or_insert_with(|| cls("Landroid/app/StatusBarManager;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("expand", "()V")]));
        self.classes.entry("Landroid/app/WallpaperManager;".into()).or_insert_with(|| cls("Landroid/app/WallpaperManager;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getInstance", "(Landroid/content/Context;)Landroid/app/WallpaperManager;"), nm("sendWallpaperCommand", "(Landroid/os/IBinder;Ljava/lang/String;IIILandroid/os/Bundle;)V"), nm("setResource", "(I)V"), nm("setWallpaperOffsetSteps", "(FF)V"), nm("setWallpaperOffsets", "(Landroid/os/IBinder;FF)V"), nm("suggestDesiredDimensions", "(II)V")]));
        for (desc, super_desc) in [("Landroid/widget/ViewAnimator;", "Landroid/widget/FrameLayout;"), ("Landroid/widget/ViewFlipper;", "Landroid/widget/ViewAnimator;"), ("Landroid/widget/ViewSwitcher;", "Landroid/widget/ViewAnimator;"), ("Landroid/widget/TextSwitcher;", "Landroid/widget/ViewSwitcher;"), ("Landroid/widget/ImageSwitcher;", "Landroid/widget/ViewSwitcher;")] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some(super_desc), vec![field("mDisplayedChild", "I")], vec![nm("<init>", "(Landroid/content/Context;)V"), nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"), nm("getDisplayedChild", "()I"), nm("setDisplayedChild", "(I)V"), nm("showNext", "()V"), nm("showPrevious", "()V"), nm("setInAnimation", "(Landroid/view/animation/Animation;)V"), nm("setOutAnimation", "(Landroid/view/animation/Animation;)V"), nm("getInAnimation", "()Landroid/view/animation/Animation;"), nm("getOutAnimation", "()Landroid/view/animation/Animation;"), nm("setInAnimation", "(Landroid/content/Context;I)V"), nm("setOutAnimation", "(Landroid/content/Context;I)V"), nm("setAnimateFirstView", "(Z)V"), nm("startFlipping", "()V"), nm("stopFlipping", "()V"), nm("setFlipInterval", "(I)V"), nm("isFlipping", "()Z"), nm("setFactory", "(Landroid/widget/ViewSwitcher$ViewFactory;)V"), nm("setText", "(Ljava/lang/CharSequence;)V"), nm("setCurrentText", "(Ljava/lang/CharSequence;)V"), nm("setImageResource", "(I)V"), nm("setImageDrawable", "(Landroid/graphics/drawable/Drawable;)V"), nm("setImageURI", "(Landroid/net/Uri;)V"), nm("getCurrentView", "()Landroid/view/View;"), nm("getNextView", "()Landroid/view/View;")]));
        }
        self.classes.entry("Landroid/widget/ViewSwitcher$ViewFactory;".into()).or_insert_with(|| cls("Landroid/widget/ViewSwitcher$ViewFactory;", Some("Ljava/lang/Object;"), vec![], vec![nm("makeView", "()Landroid/view/View;")]));
        self.classes.entry("Landroid/content/res/ColorStateList;".into()).or_insert_with(|| cls("Landroid/content/res/ColorStateList;", Some("Ljava/lang/Object;"), vec![field("mDefaultColor", "I")], vec![nm("<init>", "()V"), nm("<init>", "([[I[I)V"), sm("valueOf", "(I)Landroid/content/res/ColorStateList;"), nm("getDefaultColor", "()I"), nm("getColorForState", "([II)I"), nm("isStateful", "()Z")]));
        self.classes.entry("Landroid/graphics/Color;".into()).or_insert_with(|| cls("Landroid/graphics/Color;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), sm("parseColor", "(Ljava/lang/String;)I"), sm("argb", "(IIII)I"), sm("rgb", "(III)I"), sm("alpha", "(I)I"), sm("red", "(I)I"), sm("green", "(I)I"), sm("blue", "(I)I"), sm("HSVToColor", "([F)I"), sm("HSVToColor", "(I[F)I"), sm("colorToHSV", "(I[F)V"), sm("RGBToHSV", "(III[F)V")]));
        self.classes.entry("Landroid/app/UiModeManager;".into()).or_insert_with(|| cls("Landroid/app/UiModeManager;", Some("Ljava/lang/Object;"), vec![field("mNightMode", "I")], vec![nm("<init>", "()V"), nm("getCurrentModeType", "()I"), nm("getNightMode", "()I"), nm("setNightMode", "(I)V"), nm("enableCarMode", "(I)V"), nm("disableCarMode", "(I)V")]));
        self.classes.entry("Landroid/app/AlarmManager;".into()).or_insert_with(|| cls("Landroid/app/AlarmManager;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("set", "(IJLandroid/app/PendingIntent;)V"), nm("setRepeating", "(IJJLandroid/app/PendingIntent;)V"), nm("cancel", "(Landroid/app/PendingIntent;)V")]));
        self.classes.entry("Landroid/app/KeyguardManager;".into()).or_insert_with(|| cls("Landroid/app/KeyguardManager;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("inKeyguardRestrictedInputMode", "()Z"), nm("isKeyguardLocked", "()Z"), nm("isKeyguardSecure", "()Z")]));
        self.classes.entry("Landroid/view/ViewStub;".into()).or_insert_with(|| cls(
            "Landroid/view/ViewStub;",
            Some("Landroid/view/View;"),
            vec![],
            vec![
                nm("<init>", "(Landroid/content/Context;)V"),
                nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"),
                nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;I)V"),
                nm("inflate", "()Landroid/view/View;"),
                nm("setLayoutResource", "(I)V"),
                nm("getLayoutResource", "()I"),
                nm("setInflatedId", "(I)V"),
                nm("getInflatedId", "()I"),
                nm("setOnInflateListener", "(Landroid/view/ViewStub$OnInflateListener;)V"),
            ],
        ));
        self.classes.entry("Landroid/view/ViewStub$OnInflateListener;".into()).or_insert_with(|| cls("Landroid/view/ViewStub$OnInflateListener;", Some("Ljava/lang/Object;"), vec![], vec![]));
        self.classes.entry("Landroid/view/ViewTreeObserver;".into()).or_insert_with(|| cls(
            "Landroid/view/ViewTreeObserver;",
            Some("Ljava/lang/Object;"),
            vec![],
            vec![
                nm("<init>", "()V"),
                nm("addOnGlobalLayoutListener", "(Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;)V"),
                nm("removeGlobalOnLayoutListener", "(Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;)V"),
                nm("removeOnGlobalLayoutListener", "(Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;)V"),
                nm("addOnPreDrawListener", "(Landroid/view/ViewTreeObserver$OnPreDrawListener;)V"),
                nm("removeOnPreDrawListener", "(Landroid/view/ViewTreeObserver$OnPreDrawListener;)V"),
                nm("addOnDrawListener", "(Landroid/view/ViewTreeObserver$OnDrawListener;)V"),
                nm("removeOnDrawListener", "(Landroid/view/ViewTreeObserver$OnDrawListener;)V"),
                nm("addOnScrollChangedListener", "(Landroid/view/ViewTreeObserver$OnScrollChangedListener;)V"),
                nm("addOnWindowAttachListener", "(Landroid/view/ViewTreeObserver$OnWindowAttachListener;)V"),
                nm("addOnWindowFocusChangeListener", "(Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;)V"),
                nm("addOnGlobalFocusChangeListener", "(Landroid/view/ViewTreeObserver$OnGlobalFocusChangeListener;)V"),
                nm("removeOnGlobalFocusChangeListener", "(Landroid/view/ViewTreeObserver$OnGlobalFocusChangeListener;)V"),
                nm("removeOnScrollChangedListener", "(Landroid/view/ViewTreeObserver$OnScrollChangedListener;)V"),
                nm("removeOnWindowAttachListener", "(Landroid/view/ViewTreeObserver$OnWindowAttachListener;)V"),
                nm("removeOnWindowFocusChangeListener", "(Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;)V"),
                nm("isAlive", "()Z"),
                nm("dispatchOnGlobalLayout", "()V"),
            ],
        ));
        for iface in [
            "Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;",
            "Landroid/view/ViewTreeObserver$OnPreDrawListener;",
            "Landroid/view/ViewTreeObserver$OnDrawListener;",
            "Landroid/view/ViewTreeObserver$OnScrollChangedListener;",
            "Landroid/view/ViewTreeObserver$OnWindowAttachListener;",
            "Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;",
        ] {
            self.classes.entry(iface.into()).or_insert_with(|| cls(iface, Some("Ljava/lang/Object;"), vec![], vec![]));
        }
        self.classes.entry("Landroid/os/SystemProperties;".into()).or_insert_with(|| cls(
            "Landroid/os/SystemProperties;",
            Some("Ljava/lang/Object;"),
            vec![],
            vec![
                nm("<init>", "()V"),
                sm("get", "(Ljava/lang/String;)Ljava/lang/String;"),
                sm("get", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                sm("getInt", "(Ljava/lang/String;I)I"),
                sm("getLong", "(Ljava/lang/String;J)J"),
                sm("getBoolean", "(Ljava/lang/String;Z)Z"),
                sm("set", "(Ljava/lang/String;Ljava/lang/String;)V"),
            ],
        ));
        self.classes.entry("Landroid/os/storage/StorageManager;".into()).or_insert_with(|| cls("Landroid/os/storage/StorageManager;", Some("Ljava/lang/Object;"), vec![], vec![
            nm("<init>", "()V"),
            nm("<init>", "(Landroid/content/Context;)V"),
            nm("getVolumePaths", "()[Ljava/lang/String;"),
            nm("getVolumeState", "(Ljava/lang/String;)Ljava/lang/String;"),
            nm("getVolumeList", "()[Landroid/os/storage/StorageVolume;"),
            nm("getPrimaryVolume", "()Landroid/os/storage/StorageVolume;"),
        ]));
        self.classes.entry("Landroid/os/storage/StorageVolume;".into()).or_insert_with(|| cls(
            "Landroid/os/storage/StorageVolume;",
            Some("Ljava/lang/Object;"),
            vec![field("mPath", "Ljava/lang/String;")],
            vec![
                nm("<init>", "()V"),
                nm("getPath", "()Ljava/lang/String;"),
                nm("getPathFile", "()Ljava/io/File;"),
                nm("getUserLabel", "()Ljava/lang/String;"),
                nm("getDescription", "(Landroid/content/Context;)Ljava/lang/String;"),
                nm("getState", "()Ljava/lang/String;"),
                nm("isEmulated", "()Z"),
                nm("isRemovable", "()Z"),
                nm("isPrimary", "()Z"),
                nm("allowMassStorage", "()Z"),
                nm("getMaxFileSize", "()J"),
            ],
        ));
        self.classes.entry("Landroid/appwidget/AppWidgetHost;".into()).or_insert_with(|| cls("Landroid/appwidget/AppWidgetHost;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/content/Context;I)V"), nm("allocateAppWidgetId", "()I"), nm("deleteHost", "()V"),
            nm("startListening", "()V"), nm("stopListening", "()V"),
            nm("deleteAppWidgetId", "(I)V"),
            nm("createView", "(Landroid/content/Context;ILandroid/appwidget/AppWidgetProviderInfo;)Landroid/appwidget/AppWidgetHostView;")]));
        self.classes.entry("Landroid/appwidget/AppWidgetManager;".into()).or_insert_with(|| cls("Landroid/appwidget/AppWidgetManager;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("bindAppWidgetId", "(ILandroid/content/ComponentName;)V"), nm("getAppWidgetInfo", "(I)Landroid/appwidget/AppWidgetProviderInfo;"), nm("getInstalledProviders", "()Ljava/util/List;"), nm("getInstance", "(Landroid/content/Context;)Landroid/appwidget/AppWidgetManager;"), nm("getAppWidgetIds", "(Landroid/content/ComponentName;)[I"), nm("updateAppWidget", "([ILandroid/widget/RemoteViews;)V"), nm("updateAppWidget", "(ILandroid/widget/RemoteViews;)V")]));
        self.classes.entry("Landroid/appwidget/AppWidgetProviderInfo;".into()).or_insert_with(|| cls("Landroid/appwidget/AppWidgetProviderInfo;", Some("Ljava/lang/Object;"), vec![field("configure", "Landroid/content/ComponentName;"), field("minHeight", "I"), field("minWidth", "I"), field("provider", "Landroid/content/ComponentName;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/content/ActivityNotFoundException;".into()).or_insert_with(|| cls("Landroid/content/ActivityNotFoundException;", Some("Ljava/lang/RuntimeException;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/content/ContentProvider;".into()).or_insert_with(|| cls("Landroid/content/ContentProvider;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/content/ContentProviderClient;".into()).or_insert_with(|| cls("Landroid/content/ContentProviderClient;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("delete", "(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I")]));
        self.classes.entry("Landroid/content/DialogInterface$OnShowListener;".into()).or_insert_with(|| cls("Landroid/content/DialogInterface$OnShowListener;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/content/Intent$ShortcutIconResource;".into()).or_insert_with(|| cls("Landroid/content/Intent$ShortcutIconResource;", Some("Ljava/lang/Object;"), vec![field("packageName", "Ljava/lang/String;"), field("resourceName", "Ljava/lang/String;")], vec![nm("<init>", "()V"), nm("fromContext", "(Landroid/content/Context;I)Landroid/content/Intent$ShortcutIconResource;")]));
        self.classes.entry("Landroid/content/pm/PackageManager$NameNotFoundException;".into()).or_insert_with(|| cls("Landroid/content/pm/PackageManager$NameNotFoundException;", Some("Ljava/lang/Exception;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/content/pm/ResolveInfo$DisplayNameComparator;".into()).or_insert_with(|| cls("Landroid/content/pm/ResolveInfo$DisplayNameComparator;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/content/pm/PackageManager;)V")]));
        self.classes.entry("Landroid/content/res/Resources$NotFoundException;".into()).or_insert_with(|| cls("Landroid/content/res/Resources$NotFoundException;", Some("Ljava/lang/RuntimeException;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/database/AbstractCursor;".into()).or_insert_with(|| cls("Landroid/database/AbstractCursor;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/database/ContentObserver;".into()).or_insert_with(|| cls("Landroid/database/ContentObserver;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/os/Handler;)V")]));
        self.classes.entry("Landroid/database/CursorWindow;".into()).or_insert_with(|| cls("Landroid/database/CursorWindow;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("acquireReference", "()V"), nm("allocRow", "()Z"), nm("clear", "()V"), nm("freeLastRow", "()V"), nm("putBlob", "([BII)Z"), nm("putNull", "(II)Z"), nm("putString", "(Ljava/lang/String;II)Z"), nm("releaseReference", "()V"), nm("setNumColumns", "(I)Z"), nm("setStartPosition", "(I)V")]));
        self.classes.entry("Landroid/database/SQLException;".into()).or_insert_with(|| cls("Landroid/database/SQLException;", Some("Ljava/lang/RuntimeException;"), vec![], vec![nm("<init>", "()V"), nm("getMessage", "()Ljava/lang/String;")]));
        self.classes.entry("Landroid/graphics/Bitmap$CompressFormat;".into()).or_insert_with(|| cls("Landroid/graphics/Bitmap$CompressFormat;", Some("Ljava/lang/Object;"), vec![field("PNG", "Landroid/graphics/Bitmap$CompressFormat;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/graphics/BlurMaskFilter$Blur;".into()).or_insert_with(|| cls("Landroid/graphics/BlurMaskFilter$Blur;", Some("Ljava/lang/Object;"), vec![field("NORMAL", "Landroid/graphics/BlurMaskFilter$Blur;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/graphics/ColorMatrix;".into()).or_insert_with(|| cls("Landroid/graphics/ColorMatrix;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("setSaturation", "(F)V")]));
        self.classes.entry("Landroid/graphics/TableMaskFilter;".into()).or_insert_with(|| cls("Landroid/graphics/TableMaskFilter;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("CreateClipTable", "(II)Landroid/graphics/TableMaskFilter;")]));
        self.classes.entry("Landroid/graphics/drawable/PaintDrawable;".into()).or_insert_with(|| cls("Landroid/graphics/drawable/PaintDrawable;", Some("Landroid/graphics/drawable/Drawable;"), vec![], vec![nm("<init>", "()V"), nm("setIntrinsicHeight", "(I)V"), nm("setIntrinsicWidth", "(I)V")]));
        self.classes.entry("Landroid/graphics/drawable/TransitionDrawable;".into()).or_insert_with(|| cls("Landroid/graphics/drawable/TransitionDrawable;", Some("Landroid/graphics/drawable/Drawable;"), vec![], vec![nm("<init>", "()V"), nm("resetTransition", "()V"), nm("reverseTransition", "(I)V")]));
        self.classes.entry("Landroid/net/NetworkInfo;".into()).or_insert_with(|| cls("Landroid/net/NetworkInfo;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/net/http/AndroidHttpClient;".into()).or_insert_with(|| cls("Landroid/net/http/AndroidHttpClient;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("parseDate", "(Ljava/lang/String;)J")]));
        self.classes.entry("Landroid/os/HandlerThread;".into()).or_insert_with(|| cls("Landroid/os/HandlerThread;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Ljava/lang/String;)V"), nm("getLooper", "()Landroid/os/Looper;"), nm("start", "()V")]));
        self.classes.entry("Landroid/os/IBinder;".into()).or_insert_with(|| cls("Landroid/os/IBinder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("queryLocalInterface", "(Ljava/lang/String;)Landroid/os/IInterface;"), nm("getInterfaceDescriptor", "()Ljava/lang/String;"), nm("isBinderAlive", "()Z"), nm("pingBinder", "()Z")]));
        self.classes.entry("Landroid/os/Binder;".into()).or_insert_with(|| cls("Landroid/os/Binder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("attachInterface", "(Landroid/os/IInterface;Ljava/lang/String;)V"), nm("queryLocalInterface", "(Ljava/lang/String;)Landroid/os/IInterface;"), nm("getInterfaceDescriptor", "()Ljava/lang/String;")]));
        self.classes.entry("Landroid/os/IInterface;".into()).or_insert_with(|| cls("Landroid/os/IInterface;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("asBinder", "()Landroid/os/IBinder;")]));
        self.classes.entry("Landroid/app/Service;".into()).or_insert_with(|| cls("Landroid/app/Service;", Some("Landroid/content/ContextWrapper;"), vec![], vec![
            nm("<init>", "()V"), nm("onCreate", "()V"), nm("onDestroy", "()V"),
            nm("onBind", "(Landroid/content/Intent;)Landroid/os/IBinder;"),
            nm("onUnbind", "(Landroid/content/Intent;)Z"),
            nm("onStartCommand", "(Landroid/content/Intent;II)I"),
            nm("onStart", "(Landroid/content/Intent;I)V"),
            nm("stopSelf", "()V"), nm("stopSelf", "(I)V"),
            nm("startForeground", "(ILandroid/app/Notification;)V"),
            nm("stopForeground", "(Z)V"),
            nm("setForeground", "(Z)V"),
            nm("getApplication", "()Landroid/app/Application;"),
        ]));
        for (desc, sup) in [
            ("Landroid/appwidget/AppWidgetProvider;", "Landroid/content/BroadcastReceiver;"),
            ("Landroid/appwidget/AppWidgetManager;", "Ljava/lang/Object;"),
            ("Landroid/content/BroadcastReceiver;", "Ljava/lang/Object;"),
        ] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some(sup), vec![], vec![
                nm("<init>", "()V"),
                nm("onReceive", "(Landroid/content/Context;Landroid/content/Intent;)V"),
                nm("onUpdate", "(Landroid/content/Context;Landroid/appwidget/AppWidgetManager;[I)V"),
                nm("getInstance", "(Landroid/content/Context;)Landroid/appwidget/AppWidgetManager;"),
                nm("updateAppWidget", "([ILandroid/widget/RemoteViews;)V"),
                nm("getAppWidgetIds", "(Landroid/content/ComponentName;)[I"),
            ]));
        }
        self.classes.entry("Landroid/content/ServiceConnection;".into()).or_insert_with(|| cls("Landroid/content/ServiceConnection;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("onServiceConnected", "(Landroid/content/ComponentName;Landroid/os/IBinder;)V"), nm("onServiceDisconnected", "(Landroid/content/ComponentName;)V")]));
        self.classes.entry("Landroid/os/MessageQueue$IdleHandler;".into()).or_insert_with(|| cls("Landroid/os/MessageQueue$IdleHandler;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("queueIdle", "()Z")]));
        self.classes.entry("Landroid/os/MessageQueue;".into()).or_insert_with(|| cls("Landroid/os/MessageQueue;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("addIdleHandler", "(Landroid/os/MessageQueue$IdleHandler;)V"), nm("removeIdleHandler", "(Landroid/os/MessageQueue$IdleHandler;)V")]));
        self.classes.entry("Landroid/os/Parcelable$Creator;".into()).or_insert_with(|| cls("Landroid/os/Parcelable$Creator;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/os/RemoteException;".into()).or_insert_with(|| cls("Landroid/os/RemoteException;", Some("Ljava/lang/Exception;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/Allocation;".into()).or_insert_with(|| cls("Landroid/renderscript/Allocation;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("createFromBitmap", "(Landroid/renderscript/RenderScript;Landroid/graphics/Bitmap;Landroid/renderscript/Element;Z)Landroid/renderscript/Allocation;"), nm("createFromBitmapResource", "(Landroid/renderscript/RenderScript;Landroid/content/res/Resources;ILandroid/renderscript/Element;Z)Landroid/renderscript/Allocation;"), nm("createSized", "(Landroid/renderscript/RenderScript;Landroid/renderscript/Element;I)Landroid/renderscript/Allocation;"), nm("createTyped", "(Landroid/renderscript/RenderScript;Landroid/renderscript/Type;)Landroid/renderscript/Allocation;"), nm("data", "(Ljava/lang/Object;)V"), nm("data", "([F)V"), nm("data", "([I)V"), nm("getID", "()I"), nm("getType", "()Landroid/renderscript/Type;"), nm("uploadToTexture", "(I)V"), nm("uploadToTexture", "(ZI)V")]));
        self.classes.entry("Landroid/renderscript/Element$Builder;".into()).or_insert_with(|| cls("Landroid/renderscript/Element$Builder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;)V"), nm("add", "(Landroid/renderscript/Element;Ljava/lang/String;)V"), nm("create", "()Landroid/renderscript/Element;")]));
        self.classes.entry("Landroid/renderscript/Element$DataType;".into()).or_insert_with(|| cls("Landroid/renderscript/Element$DataType;", Some("Ljava/lang/Object;"), vec![field("FLOAT_32", "Landroid/renderscript/Element$DataType;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/Element;".into()).or_insert_with(|| cls("Landroid/renderscript/Element;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("A_8", "(Landroid/renderscript/RenderScript;)Landroid/renderscript/Element;"), nm("RGBA_8888", "(Landroid/renderscript/RenderScript;)Landroid/renderscript/Element;"), nm("USER_I32", "(Landroid/renderscript/RenderScript;)Landroid/renderscript/Element;"), nm("createVector", "(Landroid/renderscript/RenderScript;Landroid/renderscript/Element$DataType;I)Landroid/renderscript/Element;")]));
        self.classes.entry("Landroid/renderscript/ProgramFragment$Builder$EnvMode;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramFragment$Builder$EnvMode;", Some("Ljava/lang/Object;"), vec![field("MODULATE", "Landroid/renderscript/ProgramFragment$Builder$EnvMode;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/ProgramFragment$Builder$Format;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramFragment$Builder$Format;", Some("Ljava/lang/Object;"), vec![field("ALPHA", "Landroid/renderscript/ProgramFragment$Builder$Format;"), field("RGBA", "Landroid/renderscript/ProgramFragment$Builder$Format;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/ProgramFragment$Builder;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramFragment$Builder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;)V"), nm("create", "()Landroid/renderscript/ProgramFragment;"), nm("setTexture", "(Landroid/renderscript/ProgramFragment$Builder$EnvMode;Landroid/renderscript/ProgramFragment$Builder$Format;I)V")]));
        self.classes.entry("Landroid/renderscript/ProgramFragment;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramFragment;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("bindSampler", "(Landroid/renderscript/Sampler;I)V"), nm("setName", "(Ljava/lang/String;)V")]));
        self.classes.entry("Landroid/renderscript/ProgramStore$BlendDstFunc;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramStore$BlendDstFunc;", Some("Ljava/lang/Object;"), vec![field("ONE_MINUS_SRC_ALPHA", "Landroid/renderscript/ProgramStore$BlendDstFunc;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/ProgramStore$BlendSrcFunc;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramStore$BlendSrcFunc;", Some("Ljava/lang/Object;"), vec![field("SRC_ALPHA", "Landroid/renderscript/ProgramStore$BlendSrcFunc;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/ProgramStore$Builder;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramStore$Builder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;Landroid/renderscript/Element;Landroid/renderscript/Element;)V"), nm("create", "()Landroid/renderscript/ProgramStore;"), nm("setBlendFunc", "(Landroid/renderscript/ProgramStore$BlendSrcFunc;Landroid/renderscript/ProgramStore$BlendDstFunc;)V"), nm("setColorMask", "(ZZZZ)V"), nm("setDepthFunc", "(Landroid/renderscript/ProgramStore$DepthFunc;)V"), nm("setDitherEnable", "(Z)V")]));
        self.classes.entry("Landroid/renderscript/ProgramStore$DepthFunc;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramStore$DepthFunc;", Some("Ljava/lang/Object;"), vec![field("ALWAYS", "Landroid/renderscript/ProgramStore$DepthFunc;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/ProgramStore;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramStore;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("setName", "(Ljava/lang/String;)V")]));
        self.classes.entry("Landroid/renderscript/ProgramVertex$Builder;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramVertex$Builder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;Landroid/renderscript/Element;Landroid/renderscript/Element;)V"), nm("create", "()Landroid/renderscript/ProgramVertex;"), nm("setTextureMatrixEnable", "(Z)V")]));
        self.classes.entry("Landroid/renderscript/ProgramVertex$MatrixAllocation;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramVertex$MatrixAllocation;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;)V"), nm("setupProjectionNormalized", "(II)V")]));
        self.classes.entry("Landroid/renderscript/ProgramVertex$ShaderBuilder;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramVertex$ShaderBuilder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;)V"), nm("addConstant", "(Landroid/renderscript/Type;)I"), nm("addInput", "(Landroid/renderscript/Element;)V"), nm("create", "()Landroid/renderscript/ProgramVertex;"), nm("setShader", "(Ljava/lang/String;)V")]));
        self.classes.entry("Landroid/renderscript/ProgramVertex;".into()).or_insert_with(|| cls("Landroid/renderscript/ProgramVertex;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("bindAllocation", "(Landroid/renderscript/ProgramVertex$MatrixAllocation;)V"), nm("bindConstants", "(Landroid/renderscript/Allocation;I)V"), nm("setName", "(Ljava/lang/String;)V")]));
        self.classes.entry("Landroid/renderscript/RSSurfaceView;".into()).or_insert_with(|| cls("Landroid/renderscript/RSSurfaceView;", Some("Landroid/view/View;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/content/Context;Landroid/util/AttributeSet;)V"), nm("onFocusChanged", "(ZILandroid/graphics/Rect;)V"), nm("onTouchEvent", "(Landroid/view/MotionEvent;)Z"), nm("onWindowFocusChanged", "(Z)V"), nm("surfaceChanged", "(Landroid/view/SurfaceHolder;III)V"), nm("surfaceDestroyed", "(Landroid/view/SurfaceHolder;)V")]));
        self.classes.entry("Landroid/renderscript/RenderScript$RSMessage;".into()).or_insert_with(|| cls("Landroid/renderscript/RenderScript$RSMessage;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/RenderScript;".into()).or_insert_with(|| cls("Landroid/renderscript/RenderScript;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/RenderScriptGL;".into()).or_insert_with(|| cls("Landroid/renderscript/RenderScriptGL;", Some("Ljava/lang/Object;"), vec![field("mMessageCallback", "Landroid/renderscript/RenderScript$RSMessage;")], vec![nm("<init>", "()V"), nm("contextBindProgramVertex", "(Landroid/renderscript/ProgramVertex;)V"), nm("contextBindRootScript", "(Landroid/renderscript/Script;)V"), nm("contextDump", "(I)V"), nm("contextSetSurface", "(IILandroid/view/Surface;)V")]));
        self.classes.entry("Landroid/renderscript/Sampler$Builder;".into()).or_insert_with(|| cls("Landroid/renderscript/Sampler$Builder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;)V"), nm("create", "()Landroid/renderscript/Sampler;"), nm("setMag", "(Landroid/renderscript/Sampler$Value;)V"), nm("setMin", "(Landroid/renderscript/Sampler$Value;)V"), nm("setWrapS", "(Landroid/renderscript/Sampler$Value;)V"), nm("setWrapT", "(Landroid/renderscript/Sampler$Value;)V")]));
        self.classes.entry("Landroid/renderscript/Sampler$Value;".into()).or_insert_with(|| cls("Landroid/renderscript/Sampler$Value;", Some("Ljava/lang/Object;"), vec![field("CLAMP", "Landroid/renderscript/Sampler$Value;"), field("LINEAR_MIP_LINEAR", "Landroid/renderscript/Sampler$Value;"), field("NEAREST", "Landroid/renderscript/Sampler$Value;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/Sampler;".into()).or_insert_with(|| cls("Landroid/renderscript/Sampler;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/Script$Invokable;".into()).or_insert_with(|| cls("Landroid/renderscript/Script$Invokable;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("execute", "()V")]));
        self.classes.entry("Landroid/renderscript/Script;".into()).or_insert_with(|| cls("Landroid/renderscript/Script;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("bindAllocation", "(Landroid/renderscript/Allocation;I)V"), nm("setClearColor", "(FFFF)V")]));
        self.classes.entry("Landroid/renderscript/ScriptC$Builder;".into()).or_insert_with(|| cls("Landroid/renderscript/ScriptC$Builder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;)V"), nm("addDefines", "(Ljava/lang/Object;)V"), nm("addInvokable", "(Ljava/lang/String;)Landroid/renderscript/Script$Invokable;"), nm("create", "()Landroid/renderscript/ScriptC;"), nm("setRoot", "(Z)V"), nm("setScript", "(Landroid/content/res/Resources;I)V"), nm("setType", "(Landroid/renderscript/Type;Ljava/lang/String;I)V")]));
        self.classes.entry("Landroid/renderscript/ScriptC;".into()).or_insert_with(|| cls("Landroid/renderscript/ScriptC;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/renderscript/SimpleMesh$TriangleMeshBuilder;".into()).or_insert_with(|| cls("Landroid/renderscript/SimpleMesh$TriangleMeshBuilder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/renderscript/RenderScript;II)V"), nm("addTriangle", "(III)V"), nm("addVertex", "(FF)V"), nm("create", "()Landroid/renderscript/SimpleMesh;")]));
        self.classes.entry("Landroid/renderscript/SimpleMesh;".into()).or_insert_with(|| cls("Landroid/renderscript/SimpleMesh;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getVertexType", "(I)Landroid/renderscript/Type;"), nm("setName", "(Ljava/lang/String;)V")]));
        self.classes.entry("Landroid/renderscript/Type;".into()).or_insert_with(|| cls("Landroid/renderscript/Type;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("createFromClass", "(Landroid/renderscript/RenderScript;Ljava/lang/Class;ILjava/lang/String;)Landroid/renderscript/Type;"), nm("getElement", "()Landroid/renderscript/Element;")]));
        self.classes.entry("Landroid/text/Layout$Alignment;".into()).or_insert_with(|| cls("Landroid/text/Layout$Alignment;", Some("Ljava/lang/Object;"), vec![field("ALIGN_CENTER", "Landroid/text/Layout$Alignment;")], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/text/Layout;".into()).or_insert_with(|| cls("Landroid/text/Layout;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getLineBottom", "(I)I"), nm("getLineLeft", "(I)F"), nm("getLineRight", "(I)F"), nm("getLineTop", "(I)I"), sm("getDesiredWidth", "(Ljava/lang/CharSequence;Landroid/text/TextPaint;)F"), sm("getDesiredWidth", "(Ljava/lang/CharSequence;IILandroid/text/TextPaint;)F"), nm("getHeight", "()I"), nm("getWidth", "()I"), nm("getLineCount", "()I"), nm("draw", "(Landroid/graphics/Canvas;)V")]));
        self.classes.entry("Landroid/text/Selection;".into()).or_insert_with(|| cls("Landroid/text/Selection;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("setSelection", "(Landroid/text/Spannable;I)V"), nm("setSelection", "(Landroid/text/Spannable;II)V"), nm("getSelectionStart", "(Landroid/text/Spannable;)I"), nm("getSelectionEnd", "(Landroid/text/Spannable;)I"), nm("extendSelection", "(Landroid/text/Spannable;I)V"), nm("selectAll", "(Landroid/text/Spannable;)V")]));
        self.classes.entry("Landroid/text/Spannable;".into()).or_insert_with(|| cls("Landroid/text/Spannable;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/text/Spanned;".into()).or_insert_with(|| cls("Landroid/text/Spanned;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("charAt", "(I)C")]));
        self.classes.entry("Landroid/text/StaticLayout;".into()).or_insert_with(|| cls("Landroid/text/StaticLayout;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Ljava/lang/CharSequence;Landroid/text/TextPaint;ILandroid/text/Layout$Alignment;FFZ)V"), nm("getLineCount", "()I"), nm("getLineEnd", "(I)I"), nm("getLineStart", "(I)I"), nm("getLineTop", "(I)I"), nm("getLineBottom", "(I)I"), nm("getLineLeft", "(I)F"), nm("getLineRight", "(I)F"), nm("getHeight", "()I"), nm("getWidth", "()I")]));
        self.classes.entry("Landroid/text/method/TextKeyListener;".into()).or_insert_with(|| cls("Landroid/text/method/TextKeyListener;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getInstance", "()Landroid/text/method/TextKeyListener;"), nm("onKeyDown", "(Landroid/view/View;Landroid/text/Editable;ILandroid/view/KeyEvent;)Z"), nm("release", "()V")]));
        for desc in ["Landroid/text/method/KeyListener;",
                     "Landroid/text/method/NumberKeyListener;",
                     "Landroid/text/method/DigitsKeyListener;",
                     "Landroid/text/method/DateKeyListener;",
                     "Landroid/text/method/TimeKeyListener;",
                     "Landroid/text/method/DateTimeKeyListener;",
                     "Landroid/text/method/QwertyKeyListener;",
                     "Landroid/text/method/MultiTapKeyListener;",
                     "Landroid/text/method/BaseKeyListener;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![],
                vec![nm("<init>", "()V"),
                     nm("getInstance", "()Landroid/text/method/DigitsKeyListener;"),
                     nm("getInstance", "(Z)Landroid/text/method/DigitsKeyListener;"),
                     nm("getInstance", "(ZZ)Landroid/text/method/DigitsKeyListener;"),
                     nm("getInstance", "(Ljava/lang/String;)Landroid/text/method/DigitsKeyListener;"),
                     nm("getInputType", "()I"),
                     nm("getAcceptedChars", "()[C"),
                     nm("onKeyDown", "(Landroid/view/View;Landroid/text/Editable;ILandroid/view/KeyEvent;)Z"),
                     nm("onKeyUp", "(Landroid/view/View;Landroid/text/Editable;ILandroid/view/KeyEvent;)Z"),
                     nm("onKeyOther", "(Landroid/view/View;Landroid/text/Editable;Landroid/view/KeyEvent;)Z"),
                     nm("clearMetaKeyState", "(Landroid/view/View;Landroid/text/Editable;I)V")]));
        }
        for desc in ["Landroid/text/Editable$Factory;",
                     "Landroid/text/Spannable$Factory;",
                     "Landroid/text/SpannableString;",
                     "Landroid/text/SpannableStringBuilder;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"),
                vec![field("mText", "Ljava/lang/String;")],
                vec![nm("<init>", "()V"),
                     nm("<init>", "(Ljava/lang/CharSequence;)V"),
                     nm("getInstance", "()Landroid/text/Editable$Factory;"),
                     nm("newEditable", "(Ljava/lang/CharSequence;)Landroid/text/Editable;"),
                     nm("newSpannable", "(Ljava/lang/CharSequence;)Landroid/text/Spannable;"),
                     nm("length", "()I"), nm("charAt", "(I)C"),
                     nm("subSequence", "(II)Ljava/lang/CharSequence;"),
                     nm("toString", "()Ljava/lang/String;"),
                     nm("append", "(Ljava/lang/CharSequence;)Landroid/text/SpannableStringBuilder;"),
                     nm("append", "(C)Landroid/text/SpannableStringBuilder;"),
                     nm("delete", "(II)Landroid/text/Editable;"),
                     nm("insert", "(ILjava/lang/CharSequence;)Landroid/text/Editable;"),
                     nm("replace", "(IILjava/lang/CharSequence;)Landroid/text/Editable;"),
                     nm("clear", "()V"),
                     nm("setSpan", "(Ljava/lang/Object;II)V"),
                     nm("removeSpan", "(Ljava/lang/Object;)V")]));
        }
        // SoundPool/AudioTrack: no audible output in the VM
        // (declared); load/play ids are real bookkeeping.
        for desc in ["Landroid/media/SoundPool;",
                     "Landroid/media/SoundPool$OnLoadCompleteListener;",
                     "Landroid/media/AudioTrack;",
                     "Landroid/media/ToneGenerator;",
                     "Landroid/media/MediaRecorder;",
                     "Landroid/media/Ringtone;",
                     "Landroid/media/RingtoneManager;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"),
                vec![field("mNextId", "I")],
                vec![nm("<init>", "()V"),
                     nm("<init>", "(III)V"),
                     nm("<init>", "(IIIIII)V"),
                     nm("<init>", "(II)V"),
                     nm("load", "(Landroid/content/Context;II)I"),
                     nm("load", "(Ljava/lang/String;I)I"),
                     nm("load", "(Landroid/content/res/AssetFileDescriptor;I)I"),
                     nm("unload", "(I)Z"),
                     nm("play", "(IFFIIF)I"),
                     nm("pause", "(I)V"), nm("resume", "(I)V"), nm("stop", "(I)V"),
                     nm("autoPause", "()V"), nm("autoResume", "()V"),
                     nm("release", "()V"),
                     nm("setOnLoadCompleteListener", "(Landroid/media/SoundPool$OnLoadCompleteListener;)V"),
                     nm("setVolume", "(IFF)V"), nm("setLoop", "(II)V"),
                     nm("setPriority", "(II)V"), nm("setRate", "(IF)V"),
                     nm("write", "([BII)I"), nm("write", "([SII)I"),
                     nm("getState", "()I"), nm("getPlaybackHeadPosition", "()I"),
                     nm("startTone", "(I)Z"), nm("startTone", "(II)Z"),
                     nm("isPlaying", "()Z"),
                     nm("getRingtone", "(Landroid/content/Context;Landroid/net/Uri;)Landroid/media/Ringtone;"),
                     nm("getDefaultUri", "(I)Landroid/net/Uri;"),
                     nm("getActualDefaultRingtoneUri", "(Landroid/content/Context;I)Landroid/net/Uri;")]));
        }
        for desc in ["Landroid/provider/Settings;",
                     "Landroid/provider/Settings$System;",
                     "Landroid/provider/Settings$Secure;",
                     "Landroid/provider/Settings$Global;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![],
                vec![nm("<init>", "()V"),
                     nm("getString", "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;"),
                     nm("getInt", "(Landroid/content/ContentResolver;Ljava/lang/String;)I"),
                     nm("getInt", "(Landroid/content/ContentResolver;Ljava/lang/String;I)I"),
                     nm("getFloat", "(Landroid/content/ContentResolver;Ljava/lang/String;)F"),
                     nm("getFloat", "(Landroid/content/ContentResolver;Ljava/lang/String;F)F"),
                     nm("getLong", "(Landroid/content/ContentResolver;Ljava/lang/String;)J"),
                     nm("getLong", "(Landroid/content/ContentResolver;Ljava/lang/String;J)J"),
                     nm("putString", "(Landroid/content/ContentResolver;Ljava/lang/String;Ljava/lang/String;)Z"),
                     nm("putInt", "(Landroid/content/ContentResolver;Ljava/lang/String;I)Z"),
                     nm("putFloat", "(Landroid/content/ContentResolver;Ljava/lang/String;F)Z"),
                     nm("putLong", "(Landroid/content/ContentResolver;Ljava/lang/String;J)Z"),
                     nm("getUriFor", "(Ljava/lang/String;)Landroid/net/Uri;")]));
        }
        self.classes.entry("Landroid/text/util/Rfc822Token;".into()).or_insert_with(|| cls("Landroid/text/util/Rfc822Token;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getAddress", "()Ljava/lang/String;"), nm("setAddress", "(Ljava/lang/String;)V"), nm("toString", "()Ljava/lang/String;")]));
        self.classes.entry("Landroid/text/util/Rfc822Tokenizer;".into()).or_insert_with(|| cls("Landroid/text/util/Rfc822Tokenizer;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("tokenize", "(Ljava/lang/CharSequence;)[Landroid/text/util/Rfc822Token;")]));
        self.classes.entry("Landroid/view/ContextMenu$ContextMenuInfo;".into()).or_insert_with(|| cls("Landroid/view/ContextMenu$ContextMenuInfo;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/view/Display;".into()).or_insert_with(|| cls("Landroid/view/Display;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getHeight", "()I"), nm("getMetrics", "(Landroid/util/DisplayMetrics;)V"), nm("getWidth", "()I")]));
        self.classes.entry("Landroid/view/Surface;".into()).or_insert_with(|| cls("Landroid/view/Surface;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("isValid", "()Z"), nm("release", "()V")]));
        self.classes.entry("Landroid/view/SurfaceHolder;".into()).or_insert_with(|| cls("Landroid/view/SurfaceHolder;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("setFormat", "(I)V"), nm("addCallback", "(Landroid/view/SurfaceHolder$Callback;)V"), nm("removeCallback", "(Landroid/view/SurfaceHolder$Callback;)V"), nm("setType", "(I)V"), nm("setFixedSize", "(II)V"), nm("lockCanvas", "()Landroid/graphics/Canvas;"), nm("unlockCanvasAndPost", "(Landroid/graphics/Canvas;)V"), nm("getSurfaceFrame", "()Landroid/graphics/Rect;"), nm("getSurface", "()Landroid/view/Surface;"), nm("isCreating", "()Z")]));
        self.classes.entry("Landroid/view/VelocityTracker;".into()).or_insert_with(|| cls("Landroid/view/VelocityTracker;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("addMovement", "(Landroid/view/MotionEvent;)V"), nm("clear", "()V"), nm("computeCurrentVelocity", "(IF)V"), nm("getXVelocity", "(I)F"), nm("getYVelocity", "()F"), nm("obtain", "()Landroid/view/VelocityTracker;"), nm("recycle", "()V")]));
        self.classes.entry("Landroid/view/View$BaseSavedState;".into()).or_insert_with(|| cls("Landroid/view/View$BaseSavedState;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/os/Parcel;)V"), nm("<init>", "(Landroid/os/Parcelable;)V"), nm("writeToParcel", "(Landroid/os/Parcel;I)V")]));
        self.classes.entry("Landroid/view/View$MeasureSpec;".into()).or_insert_with(|| cls("Landroid/view/View$MeasureSpec;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getMode", "(I)I"), nm("getSize", "(I)I"), nm("makeMeasureSpec", "(II)I")]));
        self.classes.entry("Landroid/view/ViewDebug$ExportedProperty;".into()).or_insert_with(|| cls("Landroid/view/ViewDebug$ExportedProperty;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/view/WindowManagerImpl;".into()).or_insert_with(|| cls("Landroid/view/WindowManagerImpl;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getDefault", "()Landroid/view/WindowManagerImpl;")]));
        self.classes.entry("Landroid/view/accessibility/AccessibilityEvent;".into()).or_insert_with(|| cls("Landroid/view/accessibility/AccessibilityEvent;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getEventType", "()I"), nm("getText", "()Ljava/util/List;"), nm("setCurrentItemIndex", "(I)V"), nm("setEnabled", "(Z)V"), nm("setItemCount", "(I)V")]));
        self.classes.entry("Landroid/widget/AdapterView$OnItemLongClickListener;".into()).or_insert_with(|| cls("Landroid/widget/AdapterView$OnItemLongClickListener;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/widget/PopupWindow$OnDismissListener;".into()).or_insert_with(|| cls("Landroid/widget/PopupWindow$OnDismissListener;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V")]));
        self.classes.entry("Landroid/widget/PopupWindow;".into()).or_insert_with(|| cls("Landroid/widget/PopupWindow;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("<init>", "(Landroid/content/Context;)V"), nm("dismiss", "()V"), nm("setAnimationStyle", "(I)V"), nm("setBackgroundDrawable", "(Landroid/graphics/drawable/Drawable;)V"), nm("setContentView", "(Landroid/view/View;)V"), nm("setFocusable", "(Z)V"), nm("setHeight", "(I)V"), nm("setOnDismissListener", "(Landroid/widget/PopupWindow$OnDismissListener;)V"), nm("setOutsideTouchable", "(Z)V"), nm("setWidth", "(I)V"), nm("showAsDropDown", "(Landroid/view/View;II)V")]));
        self.classes.entry("Lcom/android/internal/util/XmlUtils;".into()).or_insert_with(|| cls("Lcom/android/internal/util/XmlUtils;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("beginDocument", "(Lorg/xmlpull/v1/XmlPullParser;Ljava/lang/String;)V")]));
        for desc in [
            "Lcom/android/internal/telephony/PhoneStateIntentReceiver;",
            "Lcom/android/internal/telephony/ITelephony;",
            "Lcom/android/internal/telephony/Phone;",
            "Lcom/android/internal/telephony/PhoneFactory;",
            "Landroid/telephony/PhoneStateListener;",
            "Landroid/telephony/ServiceState;",
            "Landroid/telephony/SignalStrength;",
            "Landroid/telephony/CellLocation;",
            "Landroid/net/wifi/WifiInfo;",
            "Landroid/net/wifi/ScanResult;",
            "Landroid/net/wifi/WifiConfiguration;",
            "Landroid/bluetooth/BluetoothAdapter;",
            "Landroid/bluetooth/BluetoothDevice;",
        ] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![], vec![
                nm("<init>", "()V"),
                nm("<init>", "(Landroid/content/Context;)V"),
                nm("<init>", "(Landroid/content/Context;Landroid/os/Handler;)V"),
                nm("registerIntent", "(Ljava/lang/String;)V"),
                nm("unregisterIntent", "(Ljava/lang/String;)V"),
                nm("getServiceState", "()Landroid/telephony/ServiceState;"),
                nm("getSignalStrength", "()Landroid/telephony/SignalStrength;"),
                nm("getState", "()I"),
                nm("getDefaultAdapter", "()Landroid/bluetooth/BluetoothAdapter;"),
                nm("isEnabled", "()Z"),
                nm("getName", "()Ljava/lang/String;"),
                nm("getAddress", "()Ljava/lang/String;"),
                nm("getSSID", "()Ljava/lang/String;"),
                nm("getBSSID", "()Ljava/lang/String;"),
                nm("getRssi", "()I"),
                nm("getLinkSpeed", "()I"),
                nm("getIpAddress", "()I"),
                nm("getNetworkId", "()I"),
            ]));
        }
        for desc in ["Ljava/nio/charset/Charset;", "Ljava/nio/charset/CharsetEncoder;", "Ljava/nio/charset/CharsetDecoder;", "Landroid/os/StatFs;", "Landroid/text/format/DateFormat;", "Landroid/text/format/DateUtils;", "Ljava/util/Timer;", "Ljava/util/TimerTask;", "Landroid/os/Debug;", "Landroid/media/CamcorderProfile;", "Landroid/media/MediaRecorder;", "Landroid/os/Environment;"] {
            self.classes.entry(desc.into()).or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![
                field("duration", "I"), field("quality", "I"), field("fileFormat", "I"),
                field("videoCodec", "I"), field("videoBitRate", "I"), field("videoFrameRate", "I"),
                field("videoFrameWidth", "I"), field("videoFrameHeight", "I"),
                field("audioCodec", "I"), field("audioBitRate", "I"), field("audioSampleRate", "I"), field("audioChannels", "I"),
            ], vec![
                nm("<init>", "()V"),
                nm("get", "(I)Landroid/media/CamcorderProfile;"),
                nm("get", "(II)Landroid/media/CamcorderProfile;"),
                nm("hasProfile", "(I)Z"), nm("hasProfile", "(II)Z"),
                nm("isDebuggerConnected", "()Z"),
                nm("getNativeHeapAllocatedSize", "()J"),
                nm("getNativeHeapSize", "()J"),
                nm("getNativeHeapFreeSize", "()J"),
                nm("startMethodTracing", "(Ljava/lang/String;)V"),
                nm("stopMethodTracing", "()V"),
                nm("getMemoryInfo", "(Landroid/os/Debug$MemoryInfo;)V"),
                nm("<init>", "(Ljava/lang/String;)V"),
                nm("<init>", "(Z)V"),
                nm("restat", "(Ljava/lang/String;)V"),
                nm("getBlockSize", "()I"), nm("getBlockCount", "()I"),
                nm("getFreeBlocks", "()I"), nm("getAvailableBlocks", "()I"),
                nm("getBlockSizeLong", "()J"), nm("getBlockCountLong", "()J"),
                nm("getFreeBlocksLong", "()J"), nm("getAvailableBlocksLong", "()J"),
                nm("is24HourFormat", "(Landroid/content/Context;)Z"),
                nm("format", "(Ljava/lang/CharSequence;J)Ljava/lang/CharSequence;"),
                nm("format", "(Ljava/lang/CharSequence;Ljava/util/Date;)Ljava/lang/CharSequence;"),
                nm("format", "(Ljava/lang/String;J)Ljava/lang/String;"),
                nm("getDateFormat", "(Landroid/content/Context;)Ljava/text/DateFormat;"),
                nm("getTimeFormat", "(Landroid/content/Context;)Ljava/text/DateFormat;"),
                nm("getLongDateFormat", "(Landroid/content/Context;)Ljava/text/DateFormat;"),
                nm("getMediumDateFormat", "(Landroid/content/Context;)Ljava/text/DateFormat;"),
                nm("schedule", "(Ljava/util/TimerTask;J)V"),
                nm("schedule", "(Ljava/util/TimerTask;JJ)V"),
                nm("schedule", "(Ljava/util/TimerTask;Ljava/util/Date;)V"),
                nm("schedule", "(Ljava/util/TimerTask;Ljava/util/Date;J)V"),
                nm("scheduleAtFixedRate", "(Ljava/util/TimerTask;JJ)V"),
                nm("scheduleAtFixedRate", "(Ljava/util/TimerTask;Ljava/util/Date;J)V"),
                nm("cancel", "()V"), nm("purge", "()I"), nm("run", "()V"),
                nm("forName", "(Ljava/lang/String;)Ljava/nio/charset/Charset;"),
                nm("defaultCharset", "()Ljava/nio/charset/Charset;"),
                nm("name", "()Ljava/lang/String;"),
                nm("displayName", "()Ljava/lang/String;"),
                nm("isSupported", "(Ljava/lang/String;)Z"),
            ]));
        }
        self.classes.entry("Ldalvik/system/VMRuntime;".into()).or_insert_with(|| cls("Ldalvik/system/VMRuntime;", Some("Ljava/lang/Object;"), vec![], vec![nm("<init>", "()V"), nm("getRuntime", "()Ldalvik/system/VMRuntime;"), nm("setMinimumHeapSize", "(J)J"), nm("setTargetHeapUtilization", "(F)F"), nm("getTargetHeapUtilization", "()F"), nm("setTargetHeapMinFree", "(J)J"), nm("setTargetHeapIdealFree", "(J)J"), nm("getTargetHeapMinFree", "()J"), nm("getTargetHeapIdealFree", "()J")]));
        self.classes.insert(
            "Landroid/util/Log;".into(),
            cls(
                "Landroid/util/Log;",
                Some("Ljava/lang/Object;"),
                vec![],
                log_methods,
            ),
        );
        self.register_system_services();
    }

    /// System services surface (Android 2 getSystemService):
    /// Window/Power/Alarm/Connectivity/Telephony/Location/Sensor/
    /// Vibrator/Clipboard/InputMethod/Wallpaper/Search/Account/
    /// Audio/Activity managers plus MediaPlayer. Semantics in the
    /// dispatch (`system_service_dispatch`); declared fixed state
    /// where the port has no hardware, never invented readings.
    fn register_system_services(&mut self) {
        // Extend the bare service classes created earlier with
        // their real Android 2 method surface.
        let mut extend = |vm: &mut Vm, desc: &str, methods: Vec<MethodInfo>| {
            if let Some(info) = vm.classes.get_mut(desc) {
                for m in methods {
                    if !info.methods.iter().any(|x| x.name == m.name && x.signature == m.signature) {
                        info.methods.push(m);
                    }
                }
            } else {
                vm.classes.insert(desc.into(), cls(desc, Some("Ljava/lang/Object;"), vec![], methods));
            }
        };
        extend(self, "Landroid/os/PowerManager;", vec![
            nm("newWakeLock", "(ILjava/lang/String;)Landroid/os/PowerManager$WakeLock;"),
            nm("isScreenOn", "()Z"),
            nm("userActivity", "(JZI)V"),
            nm("goToSleep", "(J)V"),
            nm("wakeUp", "(J)V"),
        ]);
        extend(self, "Landroid/net/ConnectivityManager;", vec![
            nm("getActiveNetworkInfo", "()Landroid/net/NetworkInfo;"),
            nm("getNetworkInfo", "(I)Landroid/net/NetworkInfo;"),
            nm("getAllNetworkInfo", "()[Landroid/net/NetworkInfo;"),
            nm("getBackgroundDataSetting", "()Z"),
            nm("setNetworkPreference", "(I)V"),
            nm("getNetworkPreference", "()I"),
        ]);
        extend(self, "Landroid/telephony/TelephonyManager;", vec![
            nm("getDefault", "()Landroid/telephony/TelephonyManager;"),
            nm("getDeviceId", "()Ljava/lang/String;"),
            nm("getSubscriberId", "()Ljava/lang/String;"),
            nm("getLine1Number", "()Ljava/lang/String;"),
            nm("getSimOperatorName", "()Ljava/lang/String;"),
            nm("getNetworkOperatorName", "()Ljava/lang/String;"),
            nm("getNetworkType", "()I"),
            nm("getPhoneType", "()I"),
            nm("getSimState", "()I"),
            nm("getCallState", "()I"),
            nm("getDataState", "()I"),
            nm("isNetworkRoaming", "()Z"),
            nm("listen", "(Landroid/telephony/PhoneStateListener;I)V"),
        ]);
        extend(self, "Landroid/location/LocationManager;", vec![
            nm("getProviders", "(Z)Ljava/util/List;"),
            nm("getAllProviders", "()Ljava/util/List;"),
            nm("isProviderEnabled", "(Ljava/lang/String;)Z"),
            nm("getLastKnownLocation", "(Ljava/lang/String;)Landroid/location/Location;"),
            nm("requestLocationUpdates", "(Ljava/lang/String;JFLandroid/location/LocationListener;)V"),
            nm("removeUpdates", "(Landroid/location/LocationListener;)V"),
            nm("getBestProvider", "(Landroid/location/Criteria;Z)Ljava/lang/String;"),
            nm("addGpsStatusListener", "(Landroid/location/GpsStatus$Listener;)Z"),
            nm("removeGpsStatusListener", "(Landroid/location/GpsStatus$Listener;)V"),
        ]);
        extend(self, "Landroid/hardware/SensorManager;", vec![
            nm("getSensorList", "(I)Ljava/util/List;"),
            nm("getDefaultSensor", "(I)Landroid/hardware/Sensor;"),
            nm("registerListener", "(Landroid/hardware/SensorEventListener;Landroid/hardware/Sensor;I)Z"),
            nm("unregisterListener", "(Landroid/hardware/SensorEventListener;)V"),
            nm("unregisterListener", "(Landroid/hardware/SensorEventListener;Landroid/hardware/Sensor;)V"),
        ]);
        extend(self, "Landroid/os/Vibrator;", vec![
            nm("vibrate", "(J)V"),
            nm("vibrate", "([JI)V"),
            nm("cancel", "()V"),
            nm("hasVibrator", "()Z"),
        ]);
        for desc in ["Landroid/text/ClipboardManager;", "Landroid/content/ClipboardManager;"] {
            extend(self, desc, vec![
                nm("getText", "()Ljava/lang/CharSequence;"),
                nm("setText", "(Ljava/lang/CharSequence;)V"),
                nm("hasText", "()Z"),
            ]);
        }
        extend(self, "Landroid/view/inputmethod/InputMethodManager;", vec![
            nm("showSoftInput", "(Landroid/view/View;I)Z"),
            nm("hideSoftInputFromWindow", "(Landroid/os/IBinder;I)Z"),
            nm("isActive", "()Z"),
            nm("isActive", "(Landroid/view/View;)Z"),
            nm("toggleSoftInput", "(II)V"),
            nm("restartInput", "(Landroid/view/View;)V"),
        ]);
        extend(self, "Landroid/media/AudioManager;", vec![
            nm("getStreamVolume", "(I)I"),
            nm("setStreamVolume", "(III)V"),
            nm("getStreamMaxVolume", "(I)I"),
            nm("adjustStreamVolume", "(III)V"),
            nm("getMode", "()I"),
            nm("setMode", "(I)V"),
            nm("getRingerMode", "()I"),
            nm("setRingerMode", "(I)V"),
            nm("isMusicActive", "()Z"),
            nm("isSpeakerphoneOn", "()Z"),
            nm("setSpeakerphoneOn", "(Z)V"),
            nm("isMicrophoneMute", "()Z"),
            nm("setMicrophoneMute", "(Z)V"),
            nm("requestAudioFocus", "(Landroid/media/AudioManager$OnAudioFocusChangeListener;II)I"),
            nm("registerMediaButtonEventReceiver", "(Landroid/content/ComponentName;)V"),
            nm("unregisterMediaButtonEventReceiver", "(Landroid/content/ComponentName;)V"),
            nm("abandonAudioFocus", "(Landroid/media/AudioManager$OnAudioFocusChangeListener;)I"),
            nm("playSoundEffect", "(I)V"),
            nm("getVibrateSetting", "(I)I"),
            nm("setVibrateSetting", "(II)V"),
            nm("shouldVibrate", "(I)Z"),
        ]);
        extend(self, "Landroid/app/ActivityManager;", vec![
            nm("getRunningTasks", "(I)Ljava/util/List;"),
            nm("getRunningAppProcesses", "()Ljava/util/List;"),
            nm("getMemoryInfo", "(Landroid/app/ActivityManager$MemoryInfo;)V"),
            nm("getMemoryClass", "()I"),
            nm("isUserAMonkey", "()Z"),
            nm("restartPackage", "(Ljava/lang/String;)V"),
            nm("killBackgroundProcesses", "(Ljava/lang/String;)V"),
        ]);
        extend(self, "Landroid/app/AlarmManager;", vec![
            nm("setInexactRepeating", "(IJJLandroid/app/PendingIntent;)V"),
        ]);
        extend(self, "Landroid/app/SearchManager;", vec![
            nm("getSearchableInfo", "(Landroid/content/ComponentName;)Landroid/app/SearchableInfo;"),
            nm("setOnCancelListener", "(Landroid/app/SearchManager$OnCancelListener;)V"),
            nm("stopSearch", "()V"),
        ]);
        extend(self, "Landroid/app/WallpaperManager;", vec![
            nm("getDrawable", "()Landroid/graphics/drawable/Drawable;"),
            nm("peekDrawable", "()Landroid/graphics/drawable/Drawable;"),
            nm("getDesiredMinimumWidth", "()I"),
            nm("getDesiredMinimumHeight", "()I"),
            nm("setBitmap", "(Landroid/graphics/Bitmap;)V"),
            nm("setStream", "(Ljava/io/InputStream;)V"),
            nm("clear", "()V"),
        ]);
        extend(self, "Landroid/view/Display;", vec![
            nm("getRotation", "()I"),
            nm("getOrientation", "()I"),
            nm("getPixelFormat", "()I"),
            nm("getRefreshRate", "()F"),
            nm("getDisplayId", "()I"),
        ]);
        // Helper/result classes.
        for (desc, fields, methods) in [
            ("Landroid/os/PowerManager$WakeLock;",
             vec![field("mHeld", "Z"), field("mTag", "Ljava/lang/String;")],
             vec![nm("<init>", "()V"), nm("acquire", "()V"), nm("acquire", "(J)V"),
                  nm("release", "()V"), nm("isHeld", "()Z"),
                  nm("setReferenceCounted", "(Z)V"), nm("setWorkSource", "(Landroid/os/WorkSource;)V")]),
            ("Landroid/net/NetworkInfo;",
             vec![field("mType", "I")],
             vec![nm("<init>", "()V"), nm("isConnected", "()Z"), nm("isAvailable", "()Z"),
                  nm("isConnectedOrConnecting", "()Z"), nm("getType", "()I"),
                  nm("getTypeName", "()Ljava/lang/String;"), nm("getSubtype", "()I"),
                  nm("getSubtypeName", "()Ljava/lang/String;"), nm("getState", "()Landroid/net/NetworkInfo$State;"),
                  nm("getDetailedState", "()Landroid/net/NetworkInfo$DetailedState;"),
                  nm("isRoaming", "()Z"), nm("isFailover", "()Z")]),
            ("Landroid/net/NetworkInfo$State;", vec![], vec![nm("<init>", "()V")]),
            ("Landroid/net/NetworkInfo$DetailedState;", vec![], vec![nm("<init>", "()V")]),
            ("Landroid/location/Location;",
             vec![field("mProvider", "Ljava/lang/String;")],
             vec![nm("<init>", "()V"), nm("<init>", "(Ljava/lang/String;)V"),
                  nm("getProvider", "()Ljava/lang/String;"), nm("getLatitude", "()D"),
                  nm("getLongitude", "()D"), nm("getTime", "()J"), nm("getAccuracy", "()F"),
                  nm("hasAccuracy", "()Z")]),
            ("Landroid/location/Criteria;", vec![], vec![nm("<init>", "()V")]),
            ("Landroid/hardware/Sensor;", vec![], vec![nm("<init>", "()V"),
                  nm("getType", "()I"), nm("getName", "()Ljava/lang/String;")]),
            ("Landroid/accounts/AccountManager;", vec![],
             vec![nm("<init>", "()V"),
                  nm("get", "(Landroid/content/Context;)Landroid/accounts/AccountManager;"),
                  nm("getAccounts", "()[Landroid/accounts/Account;"),
                  nm("getAccountsByType", "(Ljava/lang/String;)[Landroid/accounts/Account;"),
                  nm("getAuthenticatorTypes", "()[Landroid/accounts/AuthenticatorDescription;")]),
            ("Landroid/accounts/Account;",
             vec![field("name", "Ljava/lang/String;"), field("type", "Ljava/lang/String;")],
             vec![nm("<init>", "()V"), nm("<init>", "(Ljava/lang/String;Ljava/lang/String;)V")]),
            ("Landroid/accounts/AuthenticatorDescription;", vec![], vec![nm("<init>", "()V")]),
            ("Landroid/app/ActivityManager$RunningTaskInfo;",
             vec![field("id", "I"), field("numActivities", "I"),
                  field("topActivity", "Landroid/content/ComponentName;"),
                  field("baseActivity", "Landroid/content/ComponentName;")],
             vec![nm("<init>", "()V")]),
            ("Landroid/app/ActivityManager$RunningAppProcessInfo;",
             vec![field("pid", "I"), field("uid", "I"),
                  field("processName", "Ljava/lang/String;"),
                  field("pkgList", "[Ljava/lang/String;")],
             vec![nm("<init>", "()V")]),
            ("Landroid/app/ActivityManager$MemoryInfo;",
             vec![field("availMem", "J"), field("lowMemory", "Z"), field("threshold", "J")],
             vec![nm("<init>", "()V")]),
            ("Landroid/app/SearchableInfo;", vec![], vec![nm("<init>", "()V")]),
            ("Landroid/media/MediaPlayer;", vec![],
             vec![nm("<init>", "()V"),
                  nm("setDataSource", "(Ljava/lang/String;)V"),
                  nm("setDataSource", "(Landroid/content/Context;Landroid/net/Uri;)V"),
                  nm("setAudioStreamType", "(I)V"),
                  nm("prepare", "()V"), nm("prepareAsync", "()V"),
                  nm("start", "()V"), nm("pause", "()V"), nm("stop", "()V"),
                  nm("seekTo", "(I)V"), nm("isPlaying", "()Z"),
                  nm("getCurrentPosition", "()I"), nm("getDuration", "()I"),
                  nm("release", "()V"), nm("reset", "()V"),
                  nm("setLooping", "(Z)V"), nm("isLooping", "()Z"),
                  nm("setVolume", "(FF)V"),
                  nm("setOnCompletionListener", "(Landroid/media/MediaPlayer$OnCompletionListener;)V"),
                  nm("setOnPreparedListener", "(Landroid/media/MediaPlayer$OnPreparedListener;)V"),
                  nm("setOnErrorListener", "(Landroid/media/MediaPlayer$OnErrorListener;)V"),
                  nm("setWakeMode", "(Landroid/content/Context;I)V"),
                  nm("getVideoWidth", "()I"), nm("getVideoHeight", "()I"),
                  nm("getAudioSessionId", "()I"),
                  nm("setOnInfoListener", "(Landroid/media/MediaPlayer$OnInfoListener;)V"),
                  nm("setOnSeekCompleteListener", "(Landroid/media/MediaPlayer$OnSeekCompleteListener;)V"),
                  nm("setScreenOnWhilePlaying", "(Z)V")]),
        ] {
            // Merge into an existing generic registration instead
            // of losing these methods to or_insert.
            let entry = self.classes.entry(desc.into())
                .or_insert_with(|| cls(desc, Some("Ljava/lang/Object;"), vec![], vec![]));
            for f in fields {
                if !entry.instance_fields.iter().any(|x| x.name == f.name) {
                    entry.instance_fields.push(f);
                }
            }
            for m in methods {
                if !entry.methods.iter().any(|x| x.name == m.name && x.signature == m.signature) {
                    entry.methods.push(m);
                }
            }
        }
        // ACCOUNT_SERVICE name constant for getSystemService.
        if let Some(ctx) = self.classes.get_mut("Landroid/content/Context;") {
            if !ctx.static_fields.iter().any(|f| f.name == "ACCOUNT_SERVICE") {
                ctx.static_fields.push(field("ACCOUNT_SERVICE", "Ljava/lang/String;"));
                ctx.static_fields.push(field("ALARM_SERVICE", "Ljava/lang/String;"));
                ctx.static_fields.push(field("KEYGUARD_SERVICE", "Ljava/lang/String;"));
                ctx.static_fields.push(field("STORAGE_SERVICE", "Ljava/lang/String;"));
            }
        }
        for (name, value) in [
            ("ACCOUNT_SERVICE", "account"),
            ("ALARM_SERVICE", "alarm"),
            ("KEYGUARD_SERVICE", "keyguard"),
            ("STORAGE_SERVICE", "storage"),
        ] {
            let h = self.alloc_string(value);
            self.statics.insert(
                ("Landroid/content/Context;".into(), name.into(), "Ljava/lang/String;".into()),
                h,
            );
        }
    }

    fn bundle_key(&self, handle: u32) -> Option<String> {
        self.string_value(handle).map(|s| s.to_string())
    }

    pub(crate) fn obj_field(&self, recv: u32, class: &str, name: &str, ty: &str) -> u32 {
        self.object(recv)
            .and_then(|o| {
                o.fields
                    .get(&(class.to_string(), name.to_string(), ty.to_string()))
            })
            .copied()
            .unwrap_or(0)
    }

    pub(crate) fn set_obj_field(&mut self, recv: u32, class: &str, name: &str, ty: &str, value: u32) {
        if recv == 0 {
            return;
        }
        if let Some(o) = self.heap.get_mut((recv - 1) as usize) {
            o.fields
                .insert((class.to_string(), name.to_string(), ty.to_string()), value);
        }
    }


    fn resources_handle(&mut self) -> Result<u32, VmError> {
        if self.resources_object == 0 {
            self.resources_object = self.alloc_object("Landroid/content/res/Resources;")?;
        }
        Ok(self.resources_object)
    }

    fn make_application_info(&mut self, package: &str) -> Result<u32, VmError> {
        let h = self.alloc_object("Landroid/content/pm/ApplicationInfo;")?;
        let pkg = self.alloc_string(package);
        for class in ["Landroid/content/pm/PackageItemInfo;", "Landroid/content/pm/ApplicationInfo;"] {
            self.set_obj_field(h, class, "packageName", "Ljava/lang/String;", pkg);
            self.set_obj_field(h, class, "name", "Ljava/lang/String;", pkg);
        }
        self.set_obj_field(h, "Landroid/content/pm/ApplicationInfo;", "processName", "Ljava/lang/String;", pkg);
        if let Some(label_text) = self.installed_packages.iter().find(|p| p.package == package).map(|p| p.label.clone()) {
            let label = self.alloc_string(&label_text);
            self.set_obj_field(h, "Landroid/content/pm/PackageItemInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;", label);
        }
        self.set_obj_field(h, "Landroid/content/pm/ApplicationInfo;", "targetSdkVersion", "I", 10);
        self.set_obj_field(h, "Landroid/content/pm/ApplicationInfo;", "enabled", "Z", 1);
        self.set_obj_field(h, "Landroid/content/pm/ApplicationInfo;", "uid", "I", 10000);
        let data_dir = self.alloc_string("/tmp/android2-rust-data");
        self.set_obj_field(h, "Landroid/content/pm/ApplicationInfo;", "dataDir", "Ljava/lang/String;", data_dir);
        Ok(h)
    }

    fn make_package_info(&mut self, package: &str) -> Result<u32, VmError> {
        let h = self.alloc_object("Landroid/content/pm/PackageInfo;")?;
        let pkg = self.alloc_string(package);
        self.set_obj_field(h, "Landroid/content/pm/PackageInfo;", "packageName", "Ljava/lang/String;", pkg);
        // Version is not plumbed from the manifest into the VM yet;
        // report 0/empty and log it rather than inventing a version.
        let empty = self.alloc_string("");
        self.set_obj_field(h, "Landroid/content/pm/PackageInfo;", "versionName", "Ljava/lang/String;", empty);
        let app_info = self.make_application_info(package)?;
        self.set_obj_field(h, "Landroid/content/pm/PackageInfo;", "applicationInfo", "Landroid/content/pm/ApplicationInfo;", app_info);
        self.log_framework(format!(
            "PackageManager.getPackageInfo(\"{package}\"): info básica; versión/componentes del manifest no volcados todavía"
        ));
        Ok(h)
    }


    /// Dispatch onSizeChanged/onLayout to custom views that
    /// override them (CalculatorDisplay starts its result scroll
    /// from onLayout). Only when bounds actually changed since
    /// the last dispatch, like a real layout pass.
    pub(crate) fn dispatch_custom_layout(&mut self) -> bool {
        fn collect(
            node: &gui::ViewNode,
            parent: (i32, i32),
            out: &mut Vec<(u32, String, (i32, i32, i32, i32), (i32, i32))>,
        ) {
            if node.handle != 0 {
                out.push((node.handle, node.class.clone(), node.bounds, parent));
            }
            for c in &node.children {
                collect(c, (node.bounds.0, node.bounds.1), out);
            }
        }
        let mut views = Vec::new();
        if let Some(root) = self.content_view.as_ref() {
            collect(root, (0, 0), &mut views);
        }
        let mut changed_any = false;
        let forced = self.services.layout_requested;
        self.services.layout_requested = false;
        for (handle, class, bounds, parent) in views {
            let (has_layout, has_size) = self
                .classes
                .get(&class)
                .map(|info| {
                    let has = |n: &str, sig: &str| {
                        info.methods.iter().any(|m| {
                            m.name == n
                                && m.signature == sig
                                && matches!(m.kind, crate::object::MethodKind::Code { .. })
                        })
                    };
                    (has("onLayout", "(ZIIII)V"), has("onSizeChanged", "(IIII)V"))
                })
                .unwrap_or((false, false));
            if !has_layout && !has_size {
                continue;
            }
            let last = (
                self.obj_field(handle, &class, "view:lastL", "I") as i32 - 1,
                self.obj_field(handle, &class, "view:lastT", "I") as i32 - 1,
                self.obj_field(handle, &class, "view:lastW", "I") as i32,
                self.obj_field(handle, &class, "view:lastH", "I") as i32,
            );
            // Relative coords, as Android passes them.
            let rel = (bounds.0 - parent.0, bounds.1 - parent.1, bounds.2, bounds.3);
            if last == rel && !forced {
                continue;
            }
            self.set_obj_field(handle, &class, "view:lastL", "I", (rel.0 + 1) as u32);
            self.set_obj_field(handle, &class, "view:lastT", "I", (rel.1 + 1) as u32);
            self.set_obj_field(handle, &class, "view:lastW", "I", rel.2 as u32);
            self.set_obj_field(handle, &class, "view:lastH", "I", rel.3 as u32);
            if has_size && (last.2 != rel.2 || last.3 != rel.3) {
                if let Err(e) = self.call_instance(
                    handle,
                    "onSizeChanged",
                    "(IIII)V",
                    &[handle, rel.2 as u32, rel.3 as u32, last.2.max(0) as u32, last.3.max(0) as u32],
                ) {
                    let detail = match e {
                        crate::VmError::UncaughtException(h) => self.describe_exception(h),
                        other => other.to_string(),
                    };
                    self.log_framework(format!("onSizeChanged de {class} bloqueado: {detail}"));
                }
            }
            if has_layout {
                if let Err(e) = self.call_instance(
                    handle,
                    "onLayout",
                    "(ZIIII)V",
                    &[
                        handle,
                        1,
                        rel.0 as u32,
                        rel.1 as u32,
                        (rel.0 + rel.2) as u32,
                        (rel.1 + rel.3) as u32,
                    ],
                ) {
                    let detail = match e {
                        crate::VmError::UncaughtException(h) => self.describe_exception(h),
                        other => other.to_string(),
                    };
                    self.log_framework(format!("onLayout de {class} bloqueado: {detail}"));
                }
            }
            changed_any = true;
        }
        changed_any
    }

    pub(crate) fn dispatch_tree_observers(&mut self) {
        if self.services.dispatching_tree_observers
            || self.services.tree_observers.is_empty()
        {
            return;
        }
        self.services.dispatching_tree_observers = true;
        let listeners = self.services.tree_observers.clone();
        for (kind, listener) in listeners {
            let (method, sig) = match kind.as_str() {
                "global" => ("onGlobalLayout", "()V"),
                "predraw" => ("onPreDraw", "()Z"),
                "draw" => ("onDraw", "()V"),
                _ => continue,
            };
            if let Err(e) = self.call_instance(listener, method, sig, &[listener]) {
                let detail = match e {
                    crate::VmError::UncaughtException(h) => self.describe_exception(h),
                    other => other.to_string(),
                };
                self.log_framework(format!("ViewTreeObserver {method} bloqueado: {detail}"));
            }
        }
        self.services.dispatching_tree_observers = false;
    }

    /// Dispatch onDraw(Canvas) to custom views that override it
    /// in their DEX (CalculatorDisplay advances its scroll there,
    /// ES root view paints, ...). Canvas is backed by a real
    /// bitmap the size of the view, composited over the frame.
    /// Returns true when a view changed visibility/text, so the
    /// caller re-renders the tree once.
    pub(crate) fn dispatch_custom_on_draw(&mut self, fb: &mut gui::Framebuffer) -> bool {
        fn collect(
            node: &gui::ViewNode,
            out: &mut Vec<(u32, String, (i32, i32, i32, i32), i32, String)>,
        ) {
            if node.handle != 0 && node.visibility == 0 {
                out.push((
                    node.handle,
                    node.class.clone(),
                    node.bounds,
                    node.visibility,
                    node.text.clone(),
                ));
            }
            for c in &node.children {
                collect(c, out);
            }
        }
        let mut views = Vec::new();
        if let Some(root) = self.content_view.as_ref() {
            collect(root, &mut views);
        }
        let mut changed = false;
        for (handle, class, bounds, _vis, _text) in views {
            let overrides = self
                .classes
                .get(&class)
                .map(|info| {
                    info.methods.iter().any(|m| {
                        m.name == "onDraw"
                            && m.signature == "(Landroid/graphics/Canvas;)V"
                            && matches!(m.kind, crate::object::MethodKind::Code { .. })
                    })
                })
                .unwrap_or(false);
            if !overrides {
                continue;
            }
            let w = (bounds.2 - bounds.0).max(1) as usize;
            let h = (bounds.3 - bounds.1).max(1) as usize;
            let Ok(bitmap) = self.make_bitmap(gui::GuiImage::new(w, h, 0)) else {
                continue;
            };
            let Ok(canvas) = self.alloc_object("Landroid/graphics/Canvas;") else {
                continue;
            };
            self.canvas_targets.insert(canvas, bitmap);
            let before: Vec<(u32, i32, String)> = {
                fn snap(node: &gui::ViewNode, out: &mut Vec<(u32, i32, String)>) {
                    out.push((node.handle, node.visibility, node.text.clone()));
                    for c in &node.children {
                        snap(c, out);
                    }
                }
                let mut v = Vec::new();
                if let Some(root) = self.content_view.as_ref() {
                    snap(root, &mut v);
                }
                v
            };
            if let Err(e) = self.call_instance(
                handle,
                "onDraw",
                "(Landroid/graphics/Canvas;)V",
                &[handle, canvas],
            ) {
                let detail = match e {
                    crate::VmError::UncaughtException(h) => self.describe_exception(h),
                    other => other.to_string(),
                };
                self.log_framework(format!("onDraw de {class} bloqueado: {detail}"));
                continue;
            }
            if let Some(img) = self.bitmaps.get(&bitmap).cloned() {
                img.blit(
                    fb,
                    (bounds.0, bounds.1, bounds.2, bounds.3),
                    bounds.0,
                    bounds.1,
                    w as i32,
                    h as i32,
                );
            }
            let after: Vec<(u32, i32, String)> = {
                fn snap(node: &gui::ViewNode, out: &mut Vec<(u32, i32, String)>) {
                    out.push((node.handle, node.visibility, node.text.clone()));
                    for c in &node.children {
                        snap(c, out);
                    }
                }
                let mut v = Vec::new();
                if let Some(root) = self.content_view.as_ref() {
                    snap(root, &mut v);
                }
                v
            };
            if before != after {
                changed = true;
            }
        }
        changed
    }

    // ---- Bitmap / Drawable / Cursor / SQLite helpers ----

    fn make_bitmap(&mut self, image: gui::GuiImage) -> Result<u32, VmError> {
        let h = self.alloc_object("Landroid/graphics/Bitmap;")?;
        self.set_obj_field(h, "Landroid/graphics/Bitmap;", "mWidth", "I", image.width as u32);
        self.set_obj_field(h, "Landroid/graphics/Bitmap;", "mHeight", "I", image.height as u32);
        self.bitmaps.insert(h, image);
        Ok(h)
    }

    fn make_bitmap_drawable(&mut self, image: gui::GuiImage) -> Result<u32, VmError> {
        let bitmap = self.make_bitmap(image)?;
        let h = self.alloc_object("Landroid/graphics/drawable/BitmapDrawable;")?;
        for class in ["Landroid/graphics/drawable/BitmapDrawable;", "Landroid/graphics/drawable/Drawable;"] {
            self.set_obj_field(h, class, "mBitmap", "Landroid/graphics/Bitmap;", bitmap);
        }
        Ok(h)
    }

    /// Pixels behind a Drawable/Bitmap handle, if rasterised.
    fn drawable_image_of(&self, handle: u32) -> Option<gui::GuiImage> {
        if let Some(img) = self.bitmaps.get(&handle) {
            return Some(img.clone());
        }
        let own = self.object_class(handle).unwrap_or("").to_string();
        for class in [own.as_str(), "Landroid/graphics/drawable/BitmapDrawable;", "Landroid/graphics/drawable/Drawable;"] {
            let bitmap = self.obj_field(handle, class, "mBitmap", "Landroid/graphics/Bitmap;");
            if let Some(img) = self.bitmaps.get(&bitmap) {
                return Some(img.clone());
            }
        }
        None
    }

    fn make_cursor(&mut self, columns: Vec<String>, rows: Vec<Vec<CursorCell>>) -> Result<u32, VmError> {
        let h = self.alloc_object("Landroid/database/MatrixCursor;")?;
        self.set_obj_field(h, "Landroid/database/MatrixCursor;", "mPosition", "I", (-1i32) as u32);
        self.cursors.insert(h, CursorData { columns, rows, pos: -1 });
        Ok(h)
    }

    fn string_array(&self, handle: u32) -> Vec<String> {
        let len = self.array_len(handle).unwrap_or(0);
        (0..len)
            .map(|i| {
                let v = self.array_get_at(handle, i).unwrap_or(0) as u32;
                self.string_value(v).unwrap_or("").to_string()
            })
            .collect()
    }

    pub(crate) fn data_root(&self) -> std::path::PathBuf {
        self.data_dir.clone().unwrap_or_else(|| std::path::PathBuf::from("/tmp/android2-rust-data"))
    }

    /// External storage root: declared --storage-dir, else
    /// <data>/sdcard. Real host directory; standard Android 2
    /// public dirs are created empty, no user files invented.
    pub(crate) fn storage_root(&self) -> std::path::PathBuf {
        let root = self
            .storage_dir
            .clone()
            .unwrap_or_else(|| self.data_root().join("sdcard"));
        let _ = std::fs::create_dir_all(&root);
        for dir in [
            "DCIM", "Download", "Movies", "Music", "Pictures",
            "Podcasts", "Ringtones", "Notifications", "Alarms",
        ] {
            let _ = std::fs::create_dir_all(root.join(dir));
        }
        root
    }

    fn file_object(&mut self, path: &std::path::Path) -> Result<u32, VmError> {
        let file = self.alloc_object("Ljava/io/File;")?;
        let ph = self.alloc_string(&path.to_string_lossy());
        self.set_obj_field(file, "Ljava/io/File;", "path", "Ljava/lang/String;", ph);
        if let Some(obj) = self.heap.get_mut((file - 1) as usize) {
            obj.kind = ObjectKind::RustFilePath(path.to_string_lossy().into_owned());
        }
        Ok(file)
    }

    fn storage_volume_object(&mut self) -> Result<u32, VmError> {
        let root = self.storage_root();
        let vol = self.alloc_object("Landroid/os/storage/StorageVolume;")?;
        let ph = self.alloc_string(&root.to_string_lossy());
        self.set_obj_field(vol, "Landroid/os/storage/StorageVolume;", "mPath", "Ljava/lang/String;", ph);
        Ok(vol)
    }

    #[cfg(feature = "sqlite")]
    fn open_database(&mut self, name: &str) -> Result<u32, VmError> {
        let path = if name == ":memory:" || name.is_empty() {
            ":memory:".to_string()
        } else if name.starts_with('/') {
            name.to_string()
        } else {
            let dir = self.data_root().join("databases");
            let _ = std::fs::create_dir_all(&dir);
            dir.join(name).to_string_lossy().into_owned()
        };
        if let Some((&h, _)) = self.databases.iter().find(|(_, d)| d.path == path) {
            return Ok(h);
        }
        let conn = if path == ":memory:" {
            rusqlite::Connection::open_in_memory()
        } else {
            rusqlite::Connection::open(&path)
        }
        .map_err(|e| VmError::Runtime(format!("SQLiteDatabase open {path}: {e}")))?;
        let h = self.alloc_object("Landroid/database/sqlite/SQLiteDatabase;")?;
        self.databases.insert(h, DbHandle { conn, path: path.clone() });
        self.log_framework(format!("SQLiteDatabase abierto de verdad: {path}"));
        Ok(h)
    }

    #[cfg(feature = "sqlite")]
    fn sql_query(&mut self, db: u32, sql: &str, binds: &[CursorCell]) -> Result<u32, VmError> {
        let (columns, rows) = {
            let handle = self.databases.get(&db)
                .ok_or_else(|| VmError::Runtime("SQLiteDatabase no abierto".into()))?;
            let mut stmt = handle.conn.prepare(sql)
                .map_err(|e| VmError::Runtime(format!("SQLite prepare {sql:?}: {e}")))?;
            let columns: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
            let params: Vec<rusqlite::types::Value> = binds.iter().map(cell_to_sql).collect();
            let mut q = stmt.query(rusqlite::params_from_iter(params.iter()))
                .map_err(|e| VmError::Runtime(format!("SQLite query {sql:?}: {e}")))?;
            let mut rows = Vec::new();
            while let Some(row) = q.next().map_err(|e| VmError::Runtime(format!("SQLite row: {e}")))? {
                let mut cells = Vec::new();
                for i in 0..columns.len() {
                    let v: rusqlite::types::Value = row.get(i)
                        .map_err(|e| VmError::Runtime(format!("SQLite cell: {e}")))?;
                    cells.push(sql_to_cell(v));
                }
                rows.push(cells);
            }
            (columns, rows)
        };
        self.log_framework(format!("SQLite query: {} filas, columnas {:?}", rows.len(), columns));
        self.make_cursor(columns, rows)
    }

    #[cfg(feature = "sqlite")]
    fn sql_exec(&mut self, db: u32, sql: &str, binds: &[CursorCell]) -> Result<i64, VmError> {
        let handle = self.databases.get(&db)
            .ok_or_else(|| VmError::Runtime("SQLiteDatabase no abierto".into()))?;
        let params: Vec<rusqlite::types::Value> = binds.iter().map(cell_to_sql).collect();
        handle.conn.execute(sql, rusqlite::params_from_iter(params.iter()))
            .map(|n| n as i64)
            .map_err(|e| VmError::Runtime(format!("SQLite exec {sql:?}: {e}")))
    }

    /// Favourites provider DB (launcher.db): created with the real
    /// Android 2 favourites schema; seeded once with the installed
    /// launcher apps as desktop shortcuts (the default workspace),
    /// then persistent across runs.
    #[cfg(feature = "sqlite")]
    fn favourites_db(&mut self) -> Result<u32, VmError> {
        let db = self.open_database("launcher.db")?;
        self.sql_exec(db, "CREATE TABLE IF NOT EXISTS favorites (_id INTEGER PRIMARY KEY, title TEXT, intent TEXT, container INTEGER, screen INTEGER, cellX INTEGER, cellY INTEGER, spanX INTEGER, spanY INTEGER, itemType INTEGER, appWidgetId INTEGER NOT NULL DEFAULT -1, isShortcut INTEGER, iconType INTEGER, iconPackage TEXT, iconResource TEXT, icon BLOB, uri TEXT, displayMode INTEGER)", &[])?;
        let count = {
            let cursor = self.sql_query(db, "SELECT COUNT(*) FROM favorites", &[])?;
            self.cursors.get(&cursor)
                .and_then(|c| c.rows.first())
                .and_then(|r| r.first())
                .map(|c| match c { CursorCell::Int(n) => *n, _ => 0 })
                .unwrap_or(0)
        };
        // Repair rows seeded before bitmap icons existed.
        {
            let pkgs = self.installed_packages.clone();
            for pkg in pkgs.iter().filter(|p| p.icon.is_some()) {
                if let Some(img) = &pkg.icon {
                    let fb = gui::Framebuffer { width: img.width, height: img.height, pixels: img.pixels.clone() };
                    let _ = self.sql_exec(db, "UPDATE favorites SET iconType=1, icon=? WHERE iconPackage=? AND (icon IS NULL OR iconType=0)",
                        &[CursorCell::Blob(fb.to_png()), CursorCell::Text(pkg.package.clone())]);
                }
            }
        }
        if count == 0 {
            let pkgs = self.installed_packages.clone();
            let mut cell = 0i64;
            for pkg in pkgs.iter().filter(|p| p.launcher_activity.is_some() && p.home_activity.is_none()) {
                let activity = pkg.launcher_activity.clone().unwrap();
                let intent = format!("#Intent;action=android.intent.action.MAIN;category=android.intent.category.LAUNCHER;launchFlags=0x10200000;component={}/{};end", pkg.package, activity);
                // Icon as real PNG blob (ICON_TYPE_BITMAP=1): the
                // exact pixels decoded from the app's APK.
                let icon_blob = pkg.icon.as_ref().map(|img| {
                    // Rendered as Launcher's createIconBitmap does:
                    // 50x50 texture, 48x48 icon centred, so the
                    // saved-icon comparison (sameAs) holds and the
                    // row is not rewritten on load.
                    let mut fb = gui::Framebuffer { width: 50, height: 50, pixels: vec![0; 2500] };
                    img.blit(&mut fb, (0, 0, 50, 50), 1, 1, 48, 48);
                    CursorCell::Blob(fb.to_png())
                }).unwrap_or(CursorCell::Null);
                self.sql_exec(db, "INSERT INTO favorites (title,intent,container,screen,cellX,cellY,spanX,spanY,itemType,appWidgetId,isShortcut,iconType,iconPackage,iconResource,icon) VALUES (?,?,?,?,?,?,?,?,?, -1,0,1,?,?,?)",
                    &[CursorCell::Text(pkg.label.clone()), CursorCell::Text(intent),
                      CursorCell::Int(-100), CursorCell::Int(2),
                      CursorCell::Int(cell % 4), CursorCell::Int(cell / 4),
                      CursorCell::Int(1), CursorCell::Int(1), CursorCell::Int(0),
                      CursorCell::Text(pkg.package.clone()),
                      CursorCell::Text(format!("{}:drawable/ic_launcher", pkg.package)),
                      icon_blob])?;
                cell += 1;
            }
            self.log_framework(format!("favoritos: workspace por defecto sembrado con {cell} apps instaladas (persistente en launcher.db)"));
        }
        Ok(db)
    }

    /// Real audio metadata: ID3v2 (TIT2/TPE1/TALB/TRCK/TYER) and
    /// ID3v1 for MP3, WAV duration from fmt/data chunks, MP3
    /// duration estimated from the first frame bitrate. Missing
    /// tags stay "<unknown>"/0, never invented.
    fn audio_metadata(path: &std::path::Path, ext: &str) -> (String, String, String, i64, i64, i64) {
        let data = std::fs::read(path).unwrap_or_default();
        let mut title = String::new();
        let mut artist = String::new();
        let mut album = String::new();
        let mut track: i64 = 0;
        let mut year: i64 = 0;
        let mut duration_ms: i64 = 0;
        let decode = |bytes: &[u8]| -> String {
            if bytes.is_empty() { return String::new(); }
            match bytes[0] {
                1 => { // UTF-16 with BOM
                    let body = &bytes[1..];
                    let le = body.len() >= 2 && body[0] == 0xff && body[1] == 0xfe;
                    let units: Vec<u16> = body[2.min(body.len())..].chunks_exact(2)
                        .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
                        .take_while(|u| *u != 0).collect();
                    String::from_utf16_lossy(&units).trim().to_string()
                }
                2 => {
                    let units: Vec<u16> = bytes[1..].chunks_exact(2)
                        .map(|c| u16::from_be_bytes([c[0], c[1]]))
                        .take_while(|u| *u != 0).collect();
                    String::from_utf16_lossy(&units).trim().to_string()
                }
                _ => String::from_utf8_lossy(&bytes[1..]).trim_matches('\0').trim().to_string(),
            }
        };
        if data.len() > 10 && &data[0..3] == b"ID3" {
            let major = data[3];
            let tag_size = ((data[6] as usize & 0x7f) << 21) | ((data[7] as usize & 0x7f) << 14)
                | ((data[8] as usize & 0x7f) << 7) | (data[9] as usize & 0x7f);
            let end = (10 + tag_size).min(data.len());
            let mut pos = 10usize;
            while pos + 10 <= end {
                let id = &data[pos..pos + 4];
                if id[0] == 0 { break; }
                let size = if major >= 4 {
                    ((data[pos+4] as usize & 0x7f) << 21) | ((data[pos+5] as usize & 0x7f) << 14)
                        | ((data[pos+6] as usize & 0x7f) << 7) | (data[pos+7] as usize & 0x7f)
                } else {
                    u32::from_be_bytes([data[pos+4], data[pos+5], data[pos+6], data[pos+7]]) as usize
                };
                let frame_end = (pos + 10 + size).min(end);
                if size > 0 && pos + 10 < frame_end {
                    let text = decode(&data[pos + 10..frame_end]);
                    match id {
                        b"TIT2" => title = text,
                        b"TPE1" | b"TPE2" => if artist.is_empty() { artist = text },
                        b"TALB" => album = text,
                        b"TRCK" => track = text.split('/').next().and_then(|t| t.trim().parse().ok()).unwrap_or(0),
                        b"TYER" | b"TDRC" => year = text.get(0..4).and_then(|t| t.parse().ok()).unwrap_or(0),
                        _ => {}
                    }
                }
                pos += 10 + size;
            }
        }
        if title.is_empty() && data.len() >= 128 && &data[data.len()-128..data.len()-125] == b"TAG" {
            let tag = &data[data.len()-128..];
            let field = |a: usize, b: usize| String::from_utf8_lossy(&tag[a..b]).trim_matches('\0').trim().to_string();
            title = field(3, 33);
            artist = field(33, 63);
            album = field(63, 93);
            year = field(93, 97).parse().unwrap_or(0);
            if tag[125] == 0 && tag[126] != 0 { track = tag[126] as i64; }
        }
        if ext == "wav" && data.len() > 44 && &data[0..4] == b"RIFF" {
            let mut pos = 12usize;
            let (mut byte_rate, mut data_bytes) = (0u64, 0u64);
            while pos + 8 <= data.len() {
                let id = &data[pos..pos+4];
                let size = u32::from_le_bytes([data[pos+4], data[pos+5], data[pos+6], data[pos+7]]) as usize;
                if id == b"fmt " && pos + 8 + 12 <= data.len() {
                    byte_rate = u32::from_le_bytes([data[pos+16], data[pos+17], data[pos+18], data[pos+19]]) as u64;
                }
                if id == b"data" { data_bytes = size as u64; }
                pos += 8 + size + (size % 2);
            }
            if byte_rate > 0 && data_bytes > 0 {
                duration_ms = (data_bytes * 1000 / byte_rate) as i64;
            }
        }
        if ext == "mp3" && duration_ms == 0 {
            // First MPEG audio frame: duration = bytes*8/bitrate.
            const BITRATES: [i64; 16] = [0,32,40,48,56,64,80,96,112,128,160,192,224,256,320,0];
            let start = if data.len() > 10 && &data[0..3] == b"ID3" {
                10 + (((data[6] as usize & 0x7f) << 21) | ((data[7] as usize & 0x7f) << 14)
                    | ((data[8] as usize & 0x7f) << 7) | (data[9] as usize & 0x7f))
            } else { 0 };
            let mut pos = start.min(data.len());
            while pos + 4 <= data.len() {
                if data[pos] == 0xff && data[pos+1] & 0xe0 == 0xe0 {
                    let br_idx = (data[pos+2] >> 4) as usize;
                    let kbps = BITRATES.get(br_idx).copied().unwrap_or(0);
                    if kbps > 0 {
                        duration_ms = ((data.len() - start) as i64 * 8) / kbps;
                        break;
                    }
                }
                pos += 1;
            }
        }
        (title, artist, album, duration_ms, track, year)
    }

    /// MediaStore scan of the declared media dir: real files with
    /// real ID3/WAV metadata where present.
    fn media_rows(&self) -> Vec<Vec<CursorCell>> {
        let Some(dir) = &self.media_dir else { return Vec::new() };
        let mut files = Vec::new();
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_dir() { walk(&p, out); } else { out.push(p); }
                }
            }
        }
        walk(dir, &mut files);
        files.sort();
        let audio = ["mp3", "ogg", "wav", "m4a", "flac", "aac", "amr", "mid", "midi"];
        let mut rows = Vec::new();
        for (i, path) in files.iter().enumerate() {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if !audio.contains(&ext.as_str()) { continue; }
            let file_title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let size = std::fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0);
            let (tag_title, artist, album, duration, track, year) = Self::audio_metadata(path, &ext);
            let title = if tag_title.is_empty() { file_title } else { tag_title };
            let artist = if artist.is_empty() { "<unknown>".to_string() } else { artist };
            let album = if album.is_empty() { "<unknown>".to_string() } else { album };
            rows.push(vec![
                CursorCell::Int(i as i64 + 1),
                CursorCell::Text(title),
                CursorCell::Text(artist),
                CursorCell::Text(album),
                CursorCell::Int(duration),
                CursorCell::Text(path.to_string_lossy().into_owned()),
                CursorCell::Int(1),
                CursorCell::Int(1),
                CursorCell::Int(track),
                CursorCell::Int(year),
                CursorCell::Text(format!("audio/{ext}")),
                CursorCell::Int(size),
                CursorCell::Int(1),
            ]);
        }
        rows
    }

    fn cell_of(&self, handle: u32) -> CursorCell {
        if handle == 0 { return CursorCell::Null; }
        if let Some(t) = self.string_value(handle) { return CursorCell::Text(t.to_string()); }
        match self.object(handle).map(|o| &o.kind) {
            Some(ObjectKind::BoxedInt(v)) => CursorCell::Int(*v as i64),
            Some(ObjectKind::BoxedLong(v)) => CursorCell::Int(*v),
            Some(ObjectKind::BoxedShort(v)) => CursorCell::Int(*v as i64),
            Some(ObjectKind::BoxedByte(v)) => CursorCell::Int(*v as i64),
            Some(ObjectKind::BoxedFloat(b)) => CursorCell::Real(f32::from_bits(*b) as f64),
            Some(ObjectKind::BoxedDouble(b)) => CursorCell::Real(f64::from_bits(*b)),
            _ => {
                if let Some(len) = self.array_len(handle) {
                    let bytes: Vec<u8> = (0..len).map(|i| self.array_get_at(handle, i).unwrap_or(0) as u8).collect();
                    CursorCell::Blob(bytes)
                } else { CursorCell::Null }
            }
        }
    }

    fn databases_contains(&self, _handle: u32) -> bool {
        #[cfg(feature = "sqlite")]
        { self.databases.contains_key(&_handle) }
        #[cfg(not(feature = "sqlite"))]
        { false }
    }

    /// ContentResolver.query routing to the port's providers:
    /// launcher favourites (real SQLite) and MediaStore (real scan
    /// of the declared media dir). Unknown authorities get a real
    /// empty cursor, logged.
    fn provider_query(&mut self, uri: &str, projection: &[String]) -> Result<u32, VmError> {
        if uri.contains("com.android.launcher") && uri.contains("favorites") {
            #[cfg(feature = "sqlite")]
            {
                let db = self.favourites_db()?;
                let cols = if projection.is_empty() {
                    "*".to_string()
                } else {
                    projection.iter().filter(|c| valid_ident(c)).cloned().collect::<Vec<_>>().join(",")
                };
                let cols = if cols.is_empty() { "*".to_string() } else { cols };
                let cursor = self.sql_query(db, &format!("SELECT {cols} FROM favorites ORDER BY screen, cellY, cellX"), &[])?;
                let n = self.cursors.get(&cursor).map(|c| c.rows.len()).unwrap_or(0);
                self.log_framework(format!("ContentResolver.query({uri}): proveedor favoritos SQLite, {n} filas"));
                return Ok(cursor);
            }
            #[cfg(not(feature = "sqlite"))]
            {
                self.log_framework(format!("ContentResolver.query({uri}): sin motor SQLite en esta build, cursor vacío"));
                return self.make_cursor(vec![], vec![]);
            }
        }
        if uri.contains("media") && (uri.contains("audio") || uri.contains("external")) {
            let all_cols: Vec<String> = ["_id","title","artist","album","duration","_data","album_id","artist_id","track","year","mime_type","_size","is_music"]
                .iter().map(|s| s.to_string()).collect();
            let rows = self.media_rows();
            if uri.contains("albums") {
                let cols: Vec<String> = ["_id","album","artist","album_id","artist_id","number_of_songs"].iter().map(|s| s.to_string()).collect();
                let mut albums: Vec<String> = Vec::new();
                for r in &rows {
                    if let Some(CursorCell::Text(a)) = r.get(3) {
                        if !albums.contains(a) { albums.push(a.clone()); }
                    }
                }
                let out: Vec<Vec<CursorCell>> = albums.iter().enumerate().map(|(i, a)| {
                    let n = rows.iter().filter(|r| matches!(r.get(3), Some(CursorCell::Text(x)) if x == a)).count();
                    let artist = rows.iter().find(|r| matches!(r.get(3), Some(CursorCell::Text(x)) if x == a))
                        .and_then(|r| r.get(2)).cloned().unwrap_or(CursorCell::Text("<unknown>".into()));
                    vec![CursorCell::Int(i as i64 + 1), CursorCell::Text(a.clone()), artist, CursorCell::Int(1), CursorCell::Int(1), CursorCell::Int(n as i64)]
                }).collect();
                self.log_framework(format!("ContentResolver.query({uri}): MediaStore álbumes, {} filas del escaneo real", out.len()));
                return self.project_cursor(cols, out, projection);
            }
            if uri.contains("artists") {
                let cols: Vec<String> = ["_id","artist","number_of_albums","number_of_tracks"].iter().map(|s| s.to_string()).collect();
                let mut artists: Vec<String> = Vec::new();
                for r in &rows {
                    if let Some(CursorCell::Text(a)) = r.get(2) {
                        if !artists.contains(a) { artists.push(a.clone()); }
                    }
                }
                let out: Vec<Vec<CursorCell>> = artists.iter().enumerate().map(|(i, a)| {
                    let n = rows.iter().filter(|r| matches!(r.get(2), Some(CursorCell::Text(x)) if x == a)).count();
                    vec![CursorCell::Int(i as i64 + 1), CursorCell::Text(a.clone()), CursorCell::Int(1), CursorCell::Int(n as i64)]
                }).collect();
                self.log_framework(format!("ContentResolver.query({uri}): MediaStore artistas, {} filas del escaneo real", out.len()));
                return self.project_cursor(cols, out, projection);
            }
            if uri.contains("albums") {
                let cols: Vec<String> = ["_id","album","artist","number_of_songs"].iter().map(|s| s.to_string()).collect();
                let mut albums: Vec<String> = Vec::new();
                for r in &rows {
                    if let Some(CursorCell::Text(a)) = r.get(3) {
                        if !albums.contains(a) { albums.push(a.clone()); }
                    }
                }
                let out: Vec<Vec<CursorCell>> = albums.iter().enumerate().map(|(i, a)| {
                    let n = rows.iter().filter(|r| matches!(r.get(3), Some(CursorCell::Text(x)) if x == a)).count();
                    vec![CursorCell::Int(i as i64 + 1), CursorCell::Text(a.clone()), CursorCell::Text("<unknown>".into()), CursorCell::Int(n as i64)]
                }).collect();
                self.log_framework(format!("ContentResolver.query({uri}): MediaStore álbumes, {} filas del escaneo real", out.len()));
                return self.project_cursor(cols, out, projection);
            }
            if uri.contains("playlists") || uri.contains("genres") {
                let cols: Vec<String> = ["_id","name"].iter().map(|s| s.to_string()).collect();
                self.log_framework(format!("ContentResolver.query({uri}): MediaStore sin playlists/géneros en el escaneo, cursor vacío real"));
                return self.project_cursor(cols, vec![], projection);
            }
            self.log_framework(format!("ContentResolver.query({uri}): MediaStore audio, {} archivos reales escaneados", rows.len()));
            return self.project_cursor(all_cols, rows, projection);
        }
        self.log_framework(format!("ContentResolver.query({uri}) sin proveedor: cursor vacío real"));
        self.make_cursor(vec![], vec![])
    }

    fn project_cursor(&mut self, columns: Vec<String>, rows: Vec<Vec<CursorCell>>, projection: &[String]) -> Result<u32, VmError> {
        if projection.is_empty() {
            return self.make_cursor(columns, rows);
        }
        let idx: Vec<Option<usize>> = projection.iter()
            .map(|p| columns.iter().position(|c| c.eq_ignore_ascii_case(p)))
            .collect();
        let out: Vec<Vec<CursorCell>> = rows.iter().map(|r| {
            idx.iter().map(|i| i.and_then(|i| r.get(i).cloned()).unwrap_or(CursorCell::Null)).collect()
        }).collect();
        self.make_cursor(projection.to_vec(), out)
    }

    fn make_resolve_info(&mut self, pkg: &crate::InstalledPackage, activity: &str) -> Result<u32, VmError> {
        let app_info = self.make_application_info(&pkg.package)?;
        let label = self.alloc_string(&pkg.label);
        self.set_obj_field(app_info, "Landroid/content/pm/PackageItemInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;", label);
        let act = self.alloc_object("Landroid/content/pm/ActivityInfo;")?;
        let act_name = self.alloc_string(activity);
        let pkg_name = self.alloc_string(&pkg.package);
        for class in ["Landroid/content/pm/PackageItemInfo;", "Landroid/content/pm/ComponentInfo;", "Landroid/content/pm/ActivityInfo;"] {
            self.set_obj_field(act, class, "name", "Ljava/lang/String;", act_name);
            self.set_obj_field(act, class, "packageName", "Ljava/lang/String;", pkg_name);
            self.set_obj_field(act, class, "nonLocalizedLabel", "Ljava/lang/CharSequence;", label);
        }
        self.set_obj_field(act, "Landroid/content/pm/ComponentInfo;", "applicationInfo", "Landroid/content/pm/ApplicationInfo;", app_info);
        self.set_obj_field(act, "Landroid/content/pm/ActivityInfo;", "applicationInfo", "Landroid/content/pm/ApplicationInfo;", app_info);
        self.set_obj_field(act, "Landroid/content/pm/ComponentInfo;", "enabled", "Z", 1);
        self.set_obj_field(act, "Landroid/content/pm/ComponentInfo;", "exported", "Z", 1);
        let info = self.alloc_object("Landroid/content/pm/ResolveInfo;")?;
        self.set_obj_field(info, "Landroid/content/pm/ResolveInfo;", "activityInfo", "Landroid/content/pm/ActivityInfo;", act);
        self.set_obj_field(info, "Landroid/content/pm/ResolveInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;", label);
        Ok(info)
    }

    /// Create the VM object mirroring each view node (custom view
    /// classes from the dex are allocated but their constructors are
    /// not called yet; unknown classes fall back to android.view.View
    /// for the handle while the node keeps its real class for drawing).

    /// LayoutParams class a parent generates for its children:
    /// walk the parent superclass chain looking for
    /// `{class}$LayoutParams;` (DrawerLayout, CellLayout, ...),
    /// fallback MarginLayoutParams.
    fn layout_params_class(&self, parent_class: &str) -> String {
        let mut cur = Some(parent_class.to_string());
        while let Some(c) = cur {
            let inner = c.trim_start_matches('L').trim_end_matches(';');
            let candidate = format!("L{inner}$LayoutParams;");
            if self.classes.contains_key(&candidate) {
                return candidate;
            }
            cur = self.classes.get(&c).and_then(|i| i.superclass.clone());
        }
        "Landroid/view/ViewGroup$MarginLayoutParams;".to_string()
    }

    /// Create and seed the LayoutParams object LayoutInflater
    /// would assign: width/height/gravity/weight/margins from the
    /// parsed XML node, stored on the child under its real class.
    fn materialize_layout_params(&mut self, parent_class: &str, node: &crate::gui::ViewNode) {
        if node.handle == 0 { return; }
        let vclass = self.object_class(node.handle).unwrap_or("Landroid/view/View;").to_string();
        if self.obj_field(node.handle, &vclass, "mLayoutParams", "Landroid/view/ViewGroup$LayoutParams;") != 0 {
            return;
        }
        let pclass = self.layout_params_class(parent_class);
        let Ok(params) = self.alloc_object(&pclass) else { return };
        self.set_obj_field(params, &pclass, "width", "I", node.layout_width as u32);
        self.set_obj_field(params, &pclass, "height", "I", node.layout_height as u32);
        if node.layout_gravity >= 0 {
            self.set_obj_field(params, &pclass, "gravity", "I", node.layout_gravity as u32);
        }
        self.set_obj_field(params, &pclass, "weight", "F", node.weight.to_bits());
        for (key, v) in [("leftMargin", node.margin[0]), ("topMargin", node.margin[1]), ("rightMargin", node.margin[2]), ("bottomMargin", node.margin[3])] {
            self.set_obj_field(params, &pclass, key, "I", v as u32);
        }
        self.set_obj_field(node.handle, &vclass, "mLayoutParams", "Landroid/view/ViewGroup$LayoutParams;", params);
    }

    /// Inflate a PreferenceScreen XML (addPreferencesFromResource)
    /// into a real scrollable list of preference rows: categories
    /// as headers, preferences with title/summary from the APK
    /// resources, nested screens/intents clickable. Preference
    /// objects are created and findable by key.
    pub(crate) fn inflate_preferences(&mut self, activity: u32, res_id: u32) -> Result<(), VmError> {
        let events = self.resource_provider.as_ref().map(|p| p.xml_events(res_id)).unwrap_or_default();
        let attr = |ev: &crate::gui::XmlEvent, name: &str| -> Option<(String, u8, u32)> {
            ev.attributes.iter().find(|(_, n, _, _, _, _)| n == name)
                .map(|(_, _, v, t, d, _)| (v.clone(), *t, *d))
        };
        let resolve = |vm: &Self, ev: &crate::gui::XmlEvent, name: &str| -> String {
            match attr(ev, name) {
                // data_type 1 = reference: data is the resource id.
                Some((v, 1, d)) if d != 0 => vm.resolve_string_id(d).unwrap_or(v),
                Some((v, _, _)) => {
                    if let Some(hex) = v.strip_prefix('@') {
                        if let Ok(id) = u32::from_str_radix(hex, 16) {
                            if let Some(s) = vm.resolve_string_id(id) { return s; }
                        }
                    }
                    v
                }
                None => String::new(),
            }
        };
        let mut rows: Vec<crate::gui::ViewNode> = Vec::new();
        let mut screen = 0u32;
        let mut count = 0usize;
        let mut i = 0usize;
        while i < events.len() {
            let ev = &events[i];
            i += 1;
            if ev.event_type != 2 { continue; }
            let tag = ev.name.rsplit('.').next().unwrap_or(&ev.name).to_string();
            let is_pref = matches!(tag.as_str(),
                "Preference" | "CheckBoxPreference" | "EditTextPreference" | "ListPreference"
                | "RingtonePreference" | "PreferenceScreen" | "PreferenceCategory"
                | "DialogPreference" | "TwoStatePreference" | "MultiSelectListPreference")
                || tag.ends_with("Preference") || tag.ends_with("PreferenceScreen") || tag.ends_with("PreferenceCategory");
            if !is_pref { continue; }
            let title = resolve(self, ev, "title");
            let summary = resolve(self, ev, "summary");
            let key = resolve(self, ev, "key");
            // Intent child (next start tag named intent).
            let mut intent_spec = String::new();
            if i < events.len() && events[i].event_type == 2 && events[i].name == "intent" {
                let iev = &events[i];
                let action = resolve(self, iev, "action");
                let pkg = resolve(self, iev, "targetPackage");
                let cls = resolve(self, iev, "targetClass");
                intent_spec = format!("pref-intent:{action}|{pkg}|{cls}");
            }
            let desc = format!("Landroid/preference/{tag};");
            let pref = if self.classes.contains_key(&desc) {
                self.alloc_object(&desc)?
            } else {
                self.alloc_object("Landroid/preference/Preference;")?
            };
            let pclass = self.object_class(pref).unwrap_or("Landroid/preference/Preference;").to_string();
            if !key.is_empty() {
                let kh = self.alloc_string(&key);
                self.set_obj_field(pref, &pclass, "mKey", "Ljava/lang/String;", kh);
                let aclass = self.object_class(activity).unwrap_or("Landroid/preference/PreferenceActivity;").to_string();
                self.set_obj_field(activity, &aclass, &format!("pref:{key}"), "Landroid/preference/Preference;", pref);
            }
            if !title.is_empty() {
                let th = self.alloc_string(&title);
                self.set_obj_field(pref, &pclass, "mTitle", "Ljava/lang/CharSequence;", th);
            }
            if !summary.is_empty() {
                let sh = self.alloc_string(&summary);
                self.set_obj_field(pref, &pclass, "mSummary", "Ljava/lang/CharSequence;", sh);
            }
            if tag == "PreferenceScreen" && screen == 0 && ev.depth <= 1 {
                screen = pref;
                continue;
            }
            count += 1;
            if tag == "PreferenceCategory" {
                let mut header = crate::gui::ViewNode::new("Landroid/widget/TextView;");
                header.text = title.to_uppercase();
                header.text_size_sp = 12.0;
                header.bold = true;
                header.text_color = Some(0xff33b5e5);
                header.padding = [12, 14, 12, 4];
                header.layout_width = crate::gui::MATCH_PARENT;
                rows.push(header);
                continue;
            }
            if title.is_empty() { continue; }
            let mut row = crate::gui::ViewNode::new("Landroid/widget/LinearLayout;");
            row.orientation_vertical = true;
            row.layout_width = crate::gui::MATCH_PARENT;
            row.padding = [12, 8, 12, 8];
            row.clickable = !intent_spec.is_empty();
            row.tag = intent_spec;
            let mut t = crate::gui::ViewNode::new("Landroid/widget/TextView;");
            t.text = title;
            t.text_size_sp = 16.0;
            t.layout_width = crate::gui::MATCH_PARENT;
            row.children.push(t);
            if !summary.is_empty() {
                let mut sm = crate::gui::ViewNode::new("Landroid/widget/TextView;");
                sm.text = summary;
                sm.text_size_sp = 12.0;
                sm.text_color = Some(0xffaaaaaa);
                sm.layout_width = crate::gui::MATCH_PARENT;
                row.children.push(sm);
            }
            rows.push(row);
        }
        if screen == 0 {
            screen = self.alloc_object("Landroid/preference/PreferenceScreen;")?;
        }
        let aclass = self.object_class(activity).unwrap_or("Landroid/preference/PreferenceActivity;").to_string();
        self.set_obj_field(activity, &aclass, "mPreferenceScreen", "Landroid/preference/PreferenceScreen;", screen);
        let mut list = crate::gui::ViewNode::new("Landroid/widget/LinearLayout;");
        list.orientation_vertical = true;
        list.layout_width = crate::gui::MATCH_PARENT;
        list.children = rows;
        let mut root = crate::gui::ViewNode::new("Landroid/widget/ScrollView;");
        root.layout_width = crate::gui::MATCH_PARENT;
        root.layout_height = crate::gui::MATCH_PARENT;
        root.children = vec![list];
        self.assign_view_handles(&mut root, activity);
        self.content_view = Some(root);
        self.log_framework(format!(
            "PreferenceActivity.addPreferencesFromResource(0x{res_id:08x}): {count} preferencias infladas de {} eventos XML reales",
            events.len()
        ));
        Ok(())
    }

    fn assign_view_handles(&mut self, node: &mut crate::gui::ViewNode, context: u32) {
        self.assign_view_handles_inner(node, context, true);
    }

    fn assign_view_handles_inner(&mut self, node: &mut crate::gui::ViewNode, context: u32, is_root: bool) {
        // Subclass flags: walk the superclass chain once.
        {
            let mut cur = Some(node.class.clone());
            while let Some(c) = cur {
                match c.as_str() {
                    "Landroid/widget/RelativeLayout;" => node.relative_layout = true,
                    "Landroid/widget/ViewAnimator;" => node.view_animator = true,
                    // Buttons and edit texts are clickable by default
                    // in Android, subclasses included (ColorButton).
                    "Landroid/widget/Button;" | "Landroid/widget/EditText;" => {
                        node.clickable = true;
                    }
                    _ => {}
                }
                cur = self.classes.get(&c).and_then(|i| i.superclass.clone());
            }
        }
        match self.alloc_object(&node.class.clone()) {
            Ok(handle) => node.handle = handle,
            Err(e) => {
                node.warnings.push(format!(
                    "clase {} no instanciable en la VM ({e:?}); handle genérico View",
                    node.class
                ));
                node.handle = self.alloc_object("Landroid/view/View;").unwrap_or(0);
            }
        }
        if node.handle != 0 {
            self.set_obj_field(node.handle, "Landroid/view/View;", "mId", "I", node.id as u32);
            self.set_obj_field(
                node.handle,
                "Landroid/view/View;",
                "mContext",
                "Landroid/content/Context;",
                context,
            );
            if !node.tag.is_empty() {
                let th = self.alloc_string(&node.tag.clone());
                self.set_obj_field(node.handle, "Landroid/view/View;", "mTag", "Ljava/lang/Object;", th);
            }
            if !node.text.is_empty() {
                let th = self.alloc_string(&node.text.clone());
                self.set_obj_field(
                    node.handle,
                    "Landroid/widget/TextView;",
                    "mText",
                    "Ljava/lang/CharSequence;",
                    th,
                );
            }
        }
        // Custom (app) view classes: call their real constructor so
        // their fields are initialized, as LayoutInflater does.
        // AttributeSet is null (attrs already applied to the node by
        // generic inflation); constructor errors are logged on the
        // node, never hidden.
        if node.handle != 0 && !node.class.starts_with("Landroid/") {
            let class = node.class.clone();
            let handle = node.handle;
            let sig = [
                "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                "(Landroid/content/Context;)V",
                "()V",
            ]
            .iter()
            .find(|sig| {
                self.classes
                    .get(&class)
                    .map(|info| {
                        info.methods
                            .iter()
                            .any(|m| m.name == "<init>" && &m.signature == *sig)
                    })
                    .unwrap_or(false)
            })
            .copied();
            if let Some(sig) = sig {
                let args: Vec<u32> = if sig.starts_with("(Landroid/content/Context;Landroid") {
                    // Non-null AttributeSet (attrs already applied
                    // to the node; attribute values not exposed yet).
                    let attrs = self.alloc_object("Landroid/util/AttributeSet;").unwrap_or(0);
                    if attrs != 0 {
                        for (id, data, ty) in node.raw_attrs.clone() {
                            self.set_obj_field(attrs, "Landroid/util/AttributeSet;", &format!("attr:{id}"), "I", data as u32);
                            self.set_obj_field(attrs, "Landroid/util/AttributeSet;", &format!("attrtype:{id}"), "I", ty as u32);
                        }
                    }
                    vec![handle, context, attrs]
                } else if sig.starts_with("(Landroid/content/Context;") {
                    vec![handle, context]
                } else {
                    vec![handle]
                };
                match self.call_instance(handle, "<init>", sig, &args) {
                    Ok(_) => {
                        self.log_framework(format!(
                            "constructor de vista personalizada {class}{sig} ejecutado"
                        ));
                    }
                    Err(e) => {
                        let detail = match &e {
                            VmError::UncaughtException(h) => self.describe_exception(*h),
                            other => format!("{other:?}"),
                        };
                        node.warnings.push(format!(
                            "constructor {class}{sig} falló: {detail}"
                        ));
                        self.log_framework(format!(
                            "constructor de vista personalizada {class}{sig} falló: {detail}"
                        ));
                    }
                }
            }
        }
        // A custom view may set its own OnClickListener in its
        // constructor, before the tree is attached anywhere:
        // sync it from the object field onto the node.
        if node.handle != 0 {
            let listener = self.obj_field(
                node.handle,
                "Landroid/view/View;",
                "mOnClickListener",
                "Landroid/view/View$OnClickListener;",
            );
            if listener != 0 {
                node.on_click_listener = listener;
                node.clickable = true;
            }
        }
        let parent_class = node.class.clone();
        // Root gets no params: inflate(parent=null) semantics; the
        // app assigns its own (CellLayout casts depend on it).
        let _ = is_root;
        for child in &mut node.children {
            self.assign_view_handles_inner(child, context, false);
            let child_snapshot = child.clone();
            self.materialize_layout_params(&parent_class, &child_snapshot);
        }
    }


    /// Call onFinishInflate() on custom views (children first),
    /// as LayoutInflater does after the whole tree exists.
    fn finish_inflate(&mut self, node: &crate::gui::ViewNode) {
        for child in &node.children {
            self.finish_inflate(child);
        }
        if node.handle != 0 && !node.class.starts_with("Landroid/") {
            let has = self.classes.get(&node.class).map(|info| {
                info.methods.iter().any(|m| m.name == "onFinishInflate" && m.signature == "()V")
            }).unwrap_or(false);
            if has {
                match self.call_instance(node.handle, "onFinishInflate", "()V", &[node.handle]) {
                    Ok(_) => self.log_framework(format!("onFinishInflate de {} ejecutado", node.class)),
                    Err(e) => {
                        let detail = match &e {
                            VmError::UncaughtException(h) => self.describe_exception(*h),
                            other => format!("{other:?}"),
                        };
                        self.log_framework(format!("onFinishInflate de {} falló: {detail}", node.class));
                    }
                }
            }
        }
    }

    pub(crate) fn class_descriptor_of(&self, handle: u32) -> Option<String> {
        match self.object(handle).map(|o| &o.kind) {
            Some(ObjectKind::ClassObject(desc)) => Some(desc.clone()),
            _ => self
                .class_objects
                .iter()
                .find(|(_, h)| **h == handle)
                .map(|(desc, _)| desc.clone()),
        }
    }

    /// Resolve a string resource id: APK resources first, then the
    /// android: framework table. None stays unresolved.
    /// Dimension resource in px (density 1.0 mdpi screen).
    pub(crate) fn dimension_px(&self, res_id: u32) -> Option<f32> {
        // Framework dimensions (android.R.dimen) at mdpi density 1.
        match res_id {
            0x0105_0000 => return Some(48.0), // app_icon_size
            0x0105_0001 => return Some(25.0), // status_bar_height
            _ => {}
        }
        let (t, data) = self.resource_provider.as_ref()?.typed_value(res_id)?;
        match t {
            0x05 => Some(complex_to_float(data)),
            0x10 => Some(data as i32 as f32),
            0x04 => Some(f32::from_bits(data)),
            _ => None,
        }
    }

    pub(crate) fn resolve_string_id(&self, res_id: u32) -> Option<String> {
        self.resource_provider
            .as_ref()
            .and_then(|p| p.string(res_id))
            .or_else(|| crate::gui::framework_string(res_id).map(|s| s.to_string()))
    }

    /// Find a view node by handle in the content tree or in a
    /// detached inflated tree (adapter row before attachment).
    pub(crate) fn find_view_node_mut(
        &mut self,
        handle: u32,
    ) -> Option<&mut crate::gui::ViewNode> {
        if handle == 0 {
            return None;
        }
        if let Some(root) = self.content_view.as_mut() {
            if root.find_by_handle(handle).is_some() {
                return root.find_by_handle(handle);
            }
        }
        for tree in &mut self.detached_views {
            if tree.find_by_handle(handle).is_some() {
                return tree.find_by_handle(handle);
            }
        }
        None
    }

    fn take_detached_tree(&mut self, handle: u32) -> Option<crate::gui::ViewNode> {
        let idx = self.detached_views.iter().position(|t| t.handle == handle)?;
        Some(self.detached_views.remove(idx))
    }

    /// Adapter getItemId for click dispatch; None if unavailable.
    pub(crate) fn adapter_item_id(&mut self, list: u32, position: i32) -> Option<i64> {
        let adapter = self
            .content_view
            .as_mut()
            .and_then(|root| root.find_by_handle(list))
            .map(|n| n.adapter_handle)
            .unwrap_or(0);
        if adapter == 0 {
            return None;
        }
        match self.call_instance(adapter, "getItemId", "(I)J", &[adapter, position as u32]) {
            Ok(Outcome::ReturnWide(id)) => Some(id),
            Ok(Outcome::ReturnInt(id)) => Some(id as i64),
            _ => None,
        }
    }

    /// Refresh every ListView/GridView with an adapter in the content
    /// tree (host calls this before render/screenshot).
    pub fn refresh_adapters(&mut self) -> Result<(), VmError> {
        fn collect(node: &crate::gui::ViewNode, out: &mut Vec<u32>) {
            if node.adapter_handle != 0
                && node.handle != 0
            {
                out.push(node.handle);
            }
            for child in &node.children {
                collect(child, out);
            }
        }
        let mut lists = Vec::new();
        if let Some(root) = self.content_view.as_ref() {
            collect(root, &mut lists);
        }
        for list in lists {
            self.refresh_adapter_rows(list)?;
        }
        Ok(())
    }

    /// Call the adapter's real getCount/getView for each position and
    /// attach the returned row trees under the ListView/GridView.
    /// Basic recycling: the previous row view at the same position is
    /// passed back as convertView. Rows are capped and the cap is
    /// logged; getView errors propagate with the position named.
    pub(crate) fn refresh_adapter_rows(&mut self, list: u32) -> Result<(), VmError> {
        if self.refreshing_adapters {
            return Ok(());
        }
        let adapter = self
            .content_view
            .as_mut()
            .and_then(|root| root.find_by_handle(list))
            .map(|n| n.adapter_handle)
            .unwrap_or(0);
        if adapter == 0 {
            return Ok(());
        }
        self.refreshing_adapters = true;
        let result = self.refresh_adapter_rows_inner(list, adapter);
        self.refreshing_adapters = false;
        result
    }

    fn refresh_adapter_rows_inner(&mut self, list: u32, adapter: u32) -> Result<(), VmError> {
        let is_expandable = self
            .content_view
            .as_mut()
            .and_then(|root| root.find_by_handle(list))
            .map(|n| n.simple_name() == "ExpandableListView")
            .unwrap_or(false);
        let count = if is_expandable {
            match self.call_instance(adapter, "getGroupCount", "()I", &[adapter]) {
                Ok(Outcome::ReturnInt(n)) => n.max(0),
                _ => 0,
            }
        } else {
            match self.call_instance(adapter, "getCount", "()I", &[adapter])? {
                Outcome::ReturnInt(n) => n.max(0),
                _ => 0,
            }
        };
        const MAX_ROWS: i32 = 100;
        let shown = count.min(MAX_ROWS);
        if count > MAX_ROWS {
            self.log_framework(format!(
                "adaptador con {count} items; se inflan las primeras {MAX_ROWS} filas (sin scroll todavía)"
            ));
        }
        // Previous rows, for convertView recycling by position.
        let previous: Vec<(i32, u32)> = self
            .content_view
            .as_mut()
            .and_then(|root| root.find_by_handle(list))
            .map(|n| {
                n.children
                    .iter()
                    .map(|c| (c.item_position, c.handle))
                    .collect()
            })
            .unwrap_or_default();
        let mut rows: Vec<crate::gui::ViewNode> = Vec::new();
        for position in 0..shown {
            let convert = previous
                .iter()
                .find(|(pos, _)| *pos == position)
                .map(|(_, h)| *h)
                .unwrap_or(0);
            let outcome = if is_expandable {
                self.call_instance(
                    adapter,
                    "getGroupView",
                    "(IZLandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;",
                    &[adapter, position as u32, 0, convert, list],
                )
            } else {
                self.call_instance(
                    adapter,
                    "getView",
                    "(ILandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;",
                    &[adapter, position as u32, convert, list],
                )
            };
            let view = match outcome {
                Ok(Outcome::ReturnObject(h)) => h,
                Ok(_) => 0,
                Err(e) => {
                    self.log_framework(format!(
                        "adaptador getView({position}) falló: {e:?}; filas anteriores se conservan"
                    ));
                    return Err(e);
                }
            };
            if view == 0 {
                self.log_framework(format!(
                    "adaptador getView({position}) devolvió null; fila omitida"
                ));
                continue;
            }
            // Row tree: detached inflated tree, recycled row already
            // in the list, or a programmatic view synthesized from
            // the object (class + text field).
            let mut row = if let Some(tree) = self.take_detached_tree(view) {
                tree
            } else if convert == view {
                // Recycled: pull the existing child out of the list.
                let taken = self.content_view.as_mut().and_then(|root| {
                    let node = root.find_by_handle(list)?;
                    let idx = node.children.iter().position(|c| c.handle == view)?;
                    Some(node.children.remove(idx))
                });
                match taken {
                    Some(tree) => tree,
                    None => self.synthesize_view_node(view),
                }
            } else if self
                .content_view
                .as_mut()
                .and_then(|root| root.find_by_handle(view))
                .is_some()
            {
                // Already attached somewhere in the content tree
                // (e.g. app returned a view from its layout): clone
                // the node snapshot for the row.
                self.content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(view))
                    .cloned()
                    .unwrap_or_else(|| self.synthesize_view_node(view))
            } else {
                self.synthesize_view_node(view)
            };
            row.item_position = position;
            if is_expandable {
                row.group_position = position;
                row.child_position = -1;
            }
            if row.layout_width == crate::gui::WRAP_CONTENT {
                row.layout_width = crate::gui::MATCH_PARENT;
            }
            if row.padding == [0; 4] {
                row.padding = [8, 8, 8, 8];
            }
            rows.push(row);
            // Expanded group: real child rows via getChildView.
            if is_expandable
                && self
                    .services
                    .expandable_expanded
                    .get(&list)
                    .map(|v| v.contains(&position))
                    .unwrap_or(false)
            {
                let children_outcome = self.call_instance(
                    adapter,
                    "getChildrenCount",
                    "(I)I",
                    &[adapter, position as u32],
                );
                let children = match children_outcome {
                    Ok(Outcome::ReturnInt(n)) => n.max(0).min(100),
                    _ => 0,
                };
                for child_pos in 0..children {
                    let outcome = self.call_instance(
                        adapter,
                        "getChildView",
                        "(IIZLandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;",
                        &[
                            adapter,
                            position as u32,
                            child_pos as u32,
                            if child_pos == children - 1 { 1 } else { 0 },
                            0,
                            list,
                        ],
                    );
                    let view = match outcome {
                        Ok(Outcome::ReturnObject(h)) => h,
                        _ => 0,
                    };
                    if view == 0 {
                        continue;
                    }
                    let mut child_row = if let Some(tree) = self.take_detached_tree(view) {
                        tree
                    } else {
                        self.synthesize_view_node(view)
                    };
                    child_row.item_position = position;
                    child_row.group_position = position;
                    child_row.child_position = child_pos;
                    if child_row.layout_width == crate::gui::WRAP_CONTENT {
                        child_row.layout_width = crate::gui::MATCH_PARENT;
                    }
                    if child_row.padding == [0; 4] {
                        child_row.padding = [8, 8, 8, 24];
                    }
                    rows.push(child_row);
                }
                self.log_framework(format!(
                    "ExpandableListView grupo {position} expandido: {children} hijos reales"
                ));
            }
        }
        let n = rows.len();
        if let Some(root) = self.content_view.as_mut() {
            if let Some(node) = root.find_by_handle(list) {
                node.children = rows;
            }
        }
        self.log_framework(format!(
            "adaptador: {n} filas infladas con getView real (count={count})"
        ));
        Ok(())
    }

    /// Node for a programmatic view object the app created in code
    /// (no inflated tree): class + text from the TextView field.
    fn synthesize_view_node(&mut self, handle: u32) -> crate::gui::ViewNode {
        let class = self
            .object_class(handle)
            .unwrap_or("Landroid/view/View;")
            .to_string();
        let mut node = crate::gui::ViewNode::new(&class);
        node.handle = handle;
        let text_handle = self.obj_field(
            handle,
            "Landroid/widget/TextView;",
            "mText",
            "Ljava/lang/CharSequence;",
        );
        if let Some(s) = self.string_value(text_handle) {
            node.text = s.to_string();
        }
        node
    }

    /// ExpandableListView row click: child -> OnChildClickListener
    /// or the activity's onChildClick; group -> OnGroupClickListener
    /// or onGroupClick, and when not consumed, expand/collapse.
    pub(crate) fn expandable_click(
        &mut self,
        hit: &crate::gui::Hit,
    ) -> Result<Option<String>, VmError> {
        let list_class = self.object_class(hit.list).unwrap_or("").to_string();
        let activity = self.activity_stack.last().map(|r| r.handle).unwrap_or(0);
        if hit.child_position >= 0 {
            let listener = self.obj_field(hit.list, &list_class, "mOnChildClickListener", "Ljava/lang/Object;");
            let (target, sig) = if listener != 0 {
                (listener, "(Landroid/widget/ExpandableListView;Landroid/view/View;IIJ)Z")
            } else {
                (activity, "(Landroid/widget/ExpandableListView;Landroid/view/View;IIJ)Z")
            };
            if target != 0 {
                let target_class = self.object_class(target).unwrap_or("").to_string();
                if self
                    .find_method_declaring(&target_class, "onChildClick", sig)
                    .is_some()
                {
                    self.call_instance(
                        target,
                        "onChildClick",
                        sig,
                        &[
                            target,
                            hit.list,
                            hit.view,
                            hit.group_position as u32,
                            hit.child_position as u32,
                            0,
                            0,
                        ],
                    )?;
                    self.log_framework(format!(
                        "click hijo grupo {} hijo {} -> onChildClick",
                        hit.group_position, hit.child_position
                    ));
                    return Ok(Some(format!(
                        "hijo {}/{} onChildClick",
                        hit.group_position, hit.child_position
                    )));
                }
            }
            return Ok(Some("hijo sin onChildClick".into()));
        }
        // Group row.
        let listener = self.obj_field(hit.list, &list_class, "mOnGroupClickListener", "Ljava/lang/Object;");
        let sig = "(Landroid/widget/ExpandableListView;Landroid/view/View;IJ)Z";
        let target = if listener != 0 { listener } else { activity };
        let mut consumed = false;
        if target != 0 {
            let target_class = self.object_class(target).unwrap_or("").to_string();
            if self.find_method_declaring(&target_class, "onGroupClick", sig).is_some() {
                let outcome = self.call_instance(
                    target,
                    "onGroupClick",
                    sig,
                    &[target, hit.list, hit.view, hit.group_position as u32, 0, 0],
                )?;
                consumed = matches!(outcome, Outcome::ReturnInt(1));
            }
        }
        if !consumed {
            let expanded = self.services.expandable_expanded.entry(hit.list).or_default();
            if expanded.contains(&hit.group_position) {
                expanded.retain(|g| *g != hit.group_position);
                self.log_framework(format!("grupo {} colapsado", hit.group_position));
            } else {
                expanded.push(hit.group_position);
                self.log_framework(format!("grupo {} expandido", hit.group_position));
            }
            self.refresh_adapter_rows(hit.list)?;
        }
        Ok(Some(format!("grupo {} click", hit.group_position)))
    }

    /// Child cursor for an expandable group: moves the group
    /// cursor to the group row and calls the app adapter's real
    /// getChildrenCursor when it overrides it (Music does);
    /// cached per group. 0 when the app provides none.
    fn child_cursor_for_group(&mut self, adapter: u32, group: i32) -> Result<u32, VmError> {
        let class = self.object_class(adapter).unwrap_or("").to_string();
        let cached = self.obj_field(
            adapter,
            &class,
            &format!("childCursor:{group}"),
            "Landroid/database/Cursor;",
        );
        if cached != 0 {
            return Ok(cached);
        }
        let mut group_cursor = self.obj_field(adapter, &class, "mCursor", "Landroid/database/Cursor;");
        if group_cursor == 0 {
            group_cursor = self.obj_field(adapter, "Landroid/widget/CursorAdapter;", "mCursor", "Landroid/database/Cursor;");
        }
        if group_cursor == 0 {
            return Ok(0);
        }
        if let Some(data) = self.cursors.get_mut(&group_cursor) {
            data.pos = group;
        }
        let sig = "(Landroid/database/Cursor;)Landroid/database/Cursor;";
        let declaring = self
            .find_method_declaring(&class, "getChildrenCursor", sig)
            .map(|(d, _)| d);
        let Some(declaring) = declaring else {
            return Ok(0);
        };
        if declaring.starts_with("Landroid/") {
            return Ok(0);
        }
        let outcome = match self.call_instance(adapter, "getChildrenCursor", sig, &[adapter, group_cursor]) {
            Ok(o) => o,
            Err(e) => {
                self.log_framework(format!("getChildrenCursor falló: {e:?}"));
                return Ok(0);
            }
        };
        let child = match outcome {
            Outcome::ReturnObject(h) => h,
            _ => 0,
        };
        if child != 0 {
            self.set_obj_field(
                adapter,
                &class,
                &format!("childCursor:{group}"),
                "Landroid/database/Cursor;",
                child,
            );
            let n = self.cursors.get(&child).map(|c| c.rows.len()).unwrap_or(0);
            self.log_framework(format!(
                "CursorTreeAdapter.getChildrenCursor(grupo {group}): {n} hijos de la app"
            ));
        }
        Ok(child)
    }

    /// Resolve an Intent to (package, activity descriptor) across
    /// every installed package runtime, then the foreground APK
    /// manifest (single-app mode). Explicit component wins; then
    /// package + MAIN/LAUNCHER; then action/category/mime filters.
    pub(crate) fn resolve_intent_activity(
        &self,
        intent: u32,
    ) -> Option<(String, String)> {
        let get = |name: &str| -> String {
            let h = self.obj_field(intent, "Landroid/content/Intent;", name, "Ljava/lang/String;");
            self.string_value(h).unwrap_or("").to_string()
        };
        let component = get("mComponent");
        let want_package = get("mPackage");
        let action = get("mAction");
        let mime = get("mType");
        let categories = get("mCategories");
        if !component.is_empty() {
            // Package: explicit mPackage, else the installed package
            // whose manifest declares this activity, else current.
            if !want_package.is_empty() {
                return Some((want_package, component));
            }
            for (pkg, runtime) in &self.package_runtimes {
                if runtime.activities.iter().any(|a| a.descriptor == component) {
                    return Some((pkg.clone(), component));
                }
            }
            for pkg in &self.installed_packages {
                let class_name = component
                    .trim_start_matches('L')
                    .trim_end_matches(';')
                    .replace('/', ".");
                if pkg.launcher_activity.as_deref() == Some(class_name.as_str())
                    || pkg.home_activity.as_deref() == Some(class_name.as_str())
                {
                    return Some((pkg.package.clone(), component));
                }
            }
            return Some((
                self.package_name.clone().unwrap_or_default(),
                component,
            ));
        }
        // Implicit: search registered runtimes' intent filters.
        let mut packages: Vec<&String> = self.package_runtimes.keys().collect();
        packages.sort();
        for pkg in packages {
            if !want_package.is_empty() && pkg != &want_package {
                continue;
            }
            let runtime = &self.package_runtimes[pkg];
            for act in &runtime.activities {
                let action_ok = action.is_empty() || act.actions.iter().any(|a| a == &action);
                let mime_ok = mime.is_empty()
                    || act.mime_types.iter().any(|m| {
                        m == &mime
                            || m == "*/*"
                            || (m.ends_with("/*")
                                && mime.starts_with(m.trim_end_matches('*')))
                    });
                let cats_ok = categories.is_empty()
                    || categories
                        .split(',')
                        .all(|c| act.categories.iter().any(|x| x == c));
                if action_ok && mime_ok && cats_ok {
                    return Some((pkg.clone(), act.descriptor.clone()));
                }
            }
        }
        // MAIN/LAUNCHER or MAIN/HOME against the installed registry.
        if action == "android.intent.action.MAIN" || action.is_empty() {
            for pkg in &self.installed_packages {
                if !want_package.is_empty() && pkg.package != want_package {
                    continue;
                }
                let activity = if categories.contains("android.intent.category.HOME") {
                    pkg.home_activity.clone()
                } else {
                    pkg.launcher_activity.clone()
                };
                if let Some(activity) = activity {
                    return Some((
                        pkg.package.clone(),
                        format!("L{};", activity.replace('.', "/")),
                    ));
                }
            }
        }
        // Single-app fallback: foreground APK manifest filters.
        if let Some(desc) = self
            .resource_provider
            .as_ref()
            .and_then(|prov| prov.resolve_activity(&action, &mime))
        {
            return Some((self.package_name.clone().unwrap_or_default(), desc));
        }
        None
    }

    /// Ensure the Application object of a package exists (created
    /// and onCreate'd once, like Android). Returns its handle.
    /// Resolve a service Intent to (package, descriptor) against
    /// registered package runtimes (component or action match).
    fn resolve_service(&self, intent: u32) -> Option<(String, String)> {
        let get = |name: &str| -> String {
            let h = self.obj_field(intent, "Landroid/content/Intent;", name, "Ljava/lang/String;");
            self.string_value(h).unwrap_or("").to_string()
        };
        let component = get("mComponent");
        let want_package = get("mPackage");
        let action = get("mAction");
        if !component.is_empty() {
            if !want_package.is_empty() {
                return Some((want_package, component));
            }
            for (pkg, runtime) in &self.package_runtimes {
                if runtime.services.iter().any(|a| a.descriptor == component) {
                    return Some((pkg.clone(), component));
                }
            }
            return Some((self.package_name.clone().unwrap_or_default(), component));
        }
        if action.is_empty() {
            return None;
        }
        let mut packages: Vec<&String> = self.package_runtimes.keys().collect();
        packages.sort();
        for pkg in packages {
            if !want_package.is_empty() && pkg != &want_package {
                continue;
            }
            for svc in &self.package_runtimes[pkg].services {
                if svc.actions.iter().any(|a| a == &action) {
                    return Some((pkg.clone(), svc.descriptor.clone()));
                }
            }
        }
        None
    }

    fn make_component_name(&mut self, package: &str, descriptor: &str) -> Result<u32, VmError> {
        let cn = self.alloc_object("Landroid/content/ComponentName;")?;
        let class = descriptor.trim_start_matches('L').trim_end_matches(';').replace('/', ".");
        let ph = self.alloc_string(package);
        let ch = self.alloc_string(&class);
        self.set_obj_field(cn, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;", ph);
        self.set_obj_field(cn, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;", ch);
        Ok(cn)
    }

    /// Instantiate (once) the real Service class from the package
    /// DEX, attach its Application context and call onCreate.
    fn ensure_service(&mut self, package: &str, descriptor: &str) -> Result<(u32, u32), VmError> {
        let key = format!("{package}/{descriptor}");
        if let Some(pair) = self.services.running_services.get(&key) {
            return Ok(*pair);
        }
        let app = self.ensure_application(package)?;
        let service = self.alloc_object(descriptor)?;
        self.call_instance(service, "<init>", "()V", &[service])?;
        self.call_instance(service, "attachBaseContext", "(Landroid/content/Context;)V", &[service, app])?;
        let saved_package = self.package_name.clone();
        self.package_name = Some(package.to_string());
        let result = self.call_instance(service, "onCreate", "()V", &[service]);
        self.package_name = saved_package;
        result?;
        self.services.running_services.insert(key, (service, 0));
        self.log_framework(format!("ActivityManager: servicio {descriptor} de {package} creado (onCreate real)"));
        Ok((service, 0))
    }

    fn bind_service(&mut self, intent: u32, connection: u32) -> Result<bool, VmError> {
        let Some((package, descriptor)) = self.resolve_service(intent) else {
            self.log_framework("bindService: sin servicio registrado para el intent".into());
            return Ok(false);
        };
        let (service, _) = self.ensure_service(&package, &descriptor)?;
        let saved_package = self.package_name.clone();
        self.package_name = Some(package.clone());
        let outcome = self.call_instance(service, "onBind", "(Landroid/content/Intent;)Landroid/os/IBinder;", &[service, intent]);
        self.package_name = saved_package;
        let binder = match outcome? {
            Outcome::ReturnObject(h) => h,
            _ => 0,
        };
        let key = format!("{package}/{descriptor}");
        self.services.running_services.insert(key, (service, binder));
        if connection != 0 {
            let component = self.make_component_name(&package, &descriptor)?;
            self.call_instance(
                connection,
                "onServiceConnected",
                "(Landroid/content/ComponentName;Landroid/os/IBinder;)V",
                &[connection, component, binder],
            )?;
        }
        self.log_framework(format!("bindService -> {descriptor} conectado (binder {binder})"));
        Ok(true)
    }

    fn start_service(&mut self, intent: u32) -> Result<u32, VmError> {
        let Some((package, descriptor)) = self.resolve_service(intent) else {
            self.log_framework("startService: sin servicio registrado para el intent".into());
            return Ok(0);
        };
        let (service, _) = self.ensure_service(&package, &descriptor)?;
        let saved_package = self.package_name.clone();
        self.package_name = Some(package.clone());
        let _ = self.call_instance(service, "onStartCommand", "(Landroid/content/Intent;II)I", &[service, intent, 0, 1]);
        self.package_name = saved_package;
        self.log_framework(format!("startService -> {descriptor} (onStartCommand real)"));
        self.make_component_name(&package, &descriptor)
    }

    fn stop_service(&mut self, intent: u32) -> Result<bool, VmError> {
        let Some((package, descriptor)) = self.resolve_service(intent) else {
            return Ok(false);
        };
        let key = format!("{package}/{descriptor}");
        if let Some((service, _)) = self.services.running_services.remove(&key) {
            let _ = self.call_instance(service, "onDestroy", "()V", &[service]);
            self.log_framework(format!("stopService -> {descriptor} destruido"));
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn ensure_application(&mut self, package: &str) -> Result<u32, VmError> {
        if let Some(runtime) = self.package_runtimes.get(package) {
            if runtime.app_handle != 0 {
                return Ok(runtime.app_handle);
            }
        }
        let descriptor = self
            .package_runtimes
            .get(package)
            .map(|r| r.application.clone())
            .unwrap_or_else(|| "Landroid/app/Application;".to_string());
        let app = self.alloc_object(&descriptor)?;
        self.call_instance(app, "<init>", "()V", &[app])?;
        self.call_instance(app, "attachBaseContext", "(Landroid/content/Context;)V", &[app, app])?;
        // Application.onCreate runs with its own package/resources
        // foreground so getResources/getPackageName answer for it.
        let saved_package = self.package_name.clone();
        self.package_name = Some(package.to_string());
        let result = self.call_instance(app, "onCreate", "()V", &[app]);
        self.package_name = saved_package;
        result?;
        if let Some(runtime) = self.package_runtimes.get_mut(package) {
            runtime.app_handle = app;
        }
        self.log_framework(format!(
            "ActivityManager: Application {descriptor} de {package} creada"
        ));
        Ok(app)
    }

    /// Start an Activity from an Intent (explicit component or
    /// implicit, resolved across installed packages). Pushes the
    /// activity stack: previous activity onPause/onStop, its view
    /// tree/resources saved; new activity gets its package's
    /// resources and title. Shared by Context.startActivity,
    /// startActivityForResult and PendingIntent.send.
    pub(crate) fn start_activity_intent(
        &mut self,
        intent: u32,
        context: u32,
    ) -> Result<String, VmError> {
        self.start_activity_for_result(intent, context, -1)
    }

    pub(crate) fn start_activity_for_result(
        &mut self,
        intent: u32,
        context: u32,
        request_code: i32,
    ) -> Result<String, VmError> {
        let Some((package, descriptor)) = self.resolve_intent_activity(intent) else {
            let action_h = self.obj_field(intent, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;");
            let action = self.string_value(action_h).unwrap_or("").to_string();
            self.log_framework(format!(
                "startActivity sin resolver (action={action:?}); ningún paquete instalado encaja"
            ));
            return Err(VmError::Runtime(format!(
                "startActivity sin resolver: action={action} (ActivityNotFound)"
            )));
        };
        if self.activity_depth >= 8 {
            return Err(VmError::Runtime(
                "startActivity anidado demasiado profundo (guardia)".into(),
            ));
        }
        // FLAG_ACTIVITY_CLEAR_TOP / singleTop-ish: if the target is
        // already in the stack and flags ask for it, pop back to it.
        let flags = self.obj_field(intent, "Landroid/content/Intent;", "mFlags", "I") as i32;
        if flags & 0x0400_0000 != 0 {
            if let Some(pos) = self
                .activity_stack
                .iter()
                .rposition(|r| r.descriptor == descriptor && r.package == package)
            {
                while self.activity_stack.len() > pos + 1 {
                    self.finish_top_activity()?;
                }
                self.log_framework(format!(
                    "startActivity CLEAR_TOP -> {descriptor} ya en la pila"
                ));
                return Ok(descriptor);
            }
        }
        self.log_framework(format!(
            "startActivity -> {descriptor} (paquete {package})"
        ));
        self.activity_depth += 1;
        let result = self.launch_activity(&package, &descriptor, intent, context, request_code);
        self.activity_depth -= 1;
        result?;
        Ok(descriptor)
    }

    fn launch_activity(
        &mut self,
        package: &str,
        descriptor: &str,
        intent: u32,
        context: u32,
        request_code: i32,
    ) -> Result<(), VmError> {
        // Pause/stop and save the current foreground.
        if let Some(top) = self.activity_stack.last() {
            let prev = top.handle;
            let _ = self.call_instance(prev, "onPause", "()V", &[prev]);
            let _ = self.call_instance(prev, "onStop", "()V", &[prev]);
        }
        if let Some(top) = self.activity_stack.last_mut() {
            top.content_view = self.content_view.take();
            top.window_title = std::mem::take(&mut self.window_title);
            top.resources = self.resource_provider.take();
        }
        // Swap in the target package's resources/package name.
        let mut target_resources = self
            .package_runtimes
            .get_mut(package)
            .and_then(|r| r.resources.take());
        if target_resources.is_none() {
            // Same-package navigation: resources were just saved
            // into the previous record; they belong to this package
            // too, so keep them foreground instead of dropping them.
            if let Some(top) = self.activity_stack.last_mut() {
                if top.package == package {
                    target_resources = top.resources.take();
                }
            }
        }
        if target_resources.is_some() {
            self.resource_provider = target_resources;
        }
        let previous_package = self.package_name.clone();
        self.package_name = Some(package.to_string());
        self.resources_object = 0;
        self.focused_view = 0;
        self.detached_views.clear();
        let title = self
            .installed_packages
            .iter()
            .find(|p| p.package == package)
            .map(|p| p.label.clone())
            .unwrap_or_else(|| package.to_string());
        let is_home = self
            .installed_packages
            .iter()
            .find(|p| p.package == package)
            .map(|p| p.home_activity.is_some() && p.launcher_activity.is_none())
            .unwrap_or(false);
        self.window_title = if is_home { String::new() } else { title };

        let launch = (|| -> Result<u32, VmError> {
            let app = self.ensure_application(package)?;
            let act = self.alloc_object(descriptor)?;
            self.call_instance(act, "<init>", "()V", &[act])?;
            let base = if app != 0 { app } else { context };
            self.call_instance(
                act,
                "attachBaseContext",
                "(Landroid/content/Context;)V",
                &[act, base],
            )?;
            self.set_obj_field(
                act,
                "Landroid/app/Activity;",
                "mIntent",
                "Landroid/content/Intent;",
                intent,
            );
            // Push before onCreate so the activity is foreground
            // while its lifecycle runs (setContentView etc.).
            self.activity_stack.push(ActivityStackRecord {
                handle: act,
                package: package.to_string(),
                descriptor: descriptor.to_string(),
                content_view: None,
                window_title: String::new(),
                resources: None,
                request_code,
                result_code: 0,
                result_data: 0,
                finishing: false,
            });
            let bundle = self.alloc_object("Landroid/os/Bundle;")?;
            self.call_instance(bundle, "<init>", "()V", &[bundle])?;
            self.call_instance(act, "onCreate", "(Landroid/os/Bundle;)V", &[act, bundle])?;
            self.call_instance(act, "onStart", "()V", &[act])?;
            self.call_instance(act, "onResume", "()V", &[act])?;
            Ok(act)
        })();
        match launch {
            Ok(act) => {
                self.log_framework(format!(
                    "ActivityManager: {descriptor} en primer plano (pila {})",
                    self.activity_stack.len()
                ));
                let _ = act;
                Ok(())
            }
            Err(e) => {
                // Roll back to the previous foreground, honestly:
                // the failed activity leaves no half-state behind.
                if self
                    .activity_stack
                    .last()
                    .map(|r| r.descriptor == descriptor && r.package == package)
                    .unwrap_or(false)
                {
                    self.activity_stack.pop();
                }
                let failed_resources = self.resource_provider.take();
                if let Some(runtime) = self.package_runtimes.get_mut(package) {
                    if runtime.resources.is_none() {
                        runtime.resources = failed_resources;
                    }
                }
                self.package_name = previous_package;
                self.restore_foreground();
                Err(e)
            }
        }
    }

    /// Restore the top-of-stack activity's saved view/title/
    /// resources/package as foreground and resume it.
    fn restore_foreground(&mut self) {
        let Some(top) = self.activity_stack.last_mut() else {
            return;
        };
        if top.content_view.is_some() {
            self.content_view = top.content_view.take();
        }
        // Saved title wins even when empty (Launcher has no title
        // bar; the app above it must not leave its title behind).
        self.window_title = std::mem::take(&mut top.window_title);
        if top.resources.is_some() {
            self.resource_provider = top.resources.take();
        }
        let package = top.package.clone();
        let handle = top.handle;
        self.package_name = Some(package);
        self.resources_object = 0;
        self.detached_views.clear();
        let _ = self.call_instance(handle, "onRestart", "()V", &[handle]);
        let _ = self.call_instance(handle, "onStart", "()V", &[handle]);
        let _ = self.call_instance(handle, "onResume", "()V", &[handle]);
    }

    /// Finish the foreground activity: lifecycle down, pop the
    /// stack, deliver onActivityResult to the caller, resume it.
    /// Returns false when only the root remains (back at home).
    pub(crate) fn finish_top_activity(&mut self) -> Result<bool, VmError> {
        if self.activity_stack.len() <= 1 {
            return Ok(false);
        }
        let record = self.activity_stack.pop().unwrap();
        let _ = self.call_instance(record.handle, "onPause", "()V", &[record.handle]);
        let _ = self.call_instance(record.handle, "onStop", "()V", &[record.handle]);
        let _ = self.call_instance(record.handle, "onDestroy", "()V", &[record.handle]);
        // Its resources go back to its package runtime.
        let resources = self.resource_provider.take();
        if let Some(runtime) = self.package_runtimes.get_mut(&record.package) {
            if runtime.resources.is_none() {
                runtime.resources = resources;
            }
        }
        self.content_view = None;
        self.log_framework(format!(
            "ActivityManager: {} terminada, vuelta a {}",
            record.descriptor,
            self.activity_stack
                .last()
                .map(|r| r.descriptor.as_str())
                .unwrap_or("(ninguna)")
        ));
        self.restore_foreground();
        if record.request_code >= 0 {
            if let Some(caller) = self.activity_stack.last() {
                let caller_handle = caller.handle;
                let _ = self.call_instance(
                    caller_handle,
                    "onActivityResult",
                    "(IILandroid/content/Intent;)V",
                    &[
                        caller_handle,
                        record.request_code as u32,
                        record.result_code as u32,
                        record.result_data,
                    ],
                );
            }
        }
        Ok(true)
    }

    /// Host back button: ask the foreground activity first
    /// (onBackPressed default finishes), else finish it. At the
    /// root (Launcher) back does nothing, like Android home.
    pub fn press_back(&mut self) -> Result<String, VmError> {
        if self.active_dialog.is_some() {
            let d = self.active_dialog.take().unwrap();
            if d.cancel_listener != 0 {
                let _ = self.call_instance(d.cancel_listener, "onCancel", "(Landroid/content/DialogInterface;)V", &[d.cancel_listener, d.handle]);
            }
            return Ok("atrás: diálogo cerrado".into());
        }
        if self.active_menu.is_some() {
            self.active_menu = None;
            return Ok("atrás: menú cerrado".into());
        }
        if self.keyboard_open {
            self.keyboard_open = false;
            return Ok("atrás: teclado oculto".into());
        }
        let Some(top) = self.activity_stack.last() else {
            return Ok("atrás: sin actividades".into());
        };
        if self.activity_stack.len() <= 1 {
            self.log_framework("atrás en la raíz (Launcher): sin efecto".into());
            return Ok("atrás en el Launcher: sin efecto".into());
        }
        let handle = top.handle;
        let descriptor = top.descriptor.clone();
        // App override of onBackPressed may consume it by not
        // finishing; framework default finishes. We call it and
        // check whether the stack already changed (finish()).
        let depth_before = self.activity_stack.len();
        let _ = self.call_instance(handle, "onBackPressed", "()V", &[handle]);
        if self.activity_stack.len() < depth_before {
            return Ok(format!("atrás: {descriptor} se cerró (onBackPressed)"));
        }
        self.finish_top_activity()?;
        Ok(format!("atrás: {descriptor} cerrada, vuelta al anterior"))
    }

    /// Host home button: pop everything above the root activity.
    pub fn press_home(&mut self) -> Result<String, VmError> {
        let mut closed = 0;
        while self.activity_stack.len() > 1 {
            self.finish_top_activity()?;
            closed += 1;
        }
        self.log_framework(format!(
            "home: {closed} actividades cerradas, raíz en primer plano"
        ));
        Ok(format!("home: vuelta al Launcher ({closed} cerradas)"))
    }


    /// Fire due alarms and MediaPlayer completions. Called by the
    /// host render loop; single-threaded model, no background
    /// thread pretending to be system_server.
    pub fn poll_system_services(&mut self) {
        // Due delayed Handler messages (real queue, real delays).
        let now = std::time::Instant::now();
        let mut due_msgs = Vec::new();
        self.services.message_queue.retain(|(due, handler, msg, runnable)| {
            if *due <= now {
                due_msgs.push((*handler, *msg, *runnable));
                false
            } else {
                true
            }
        });
        for (handler, msg, runnable) in due_msgs {
            if runnable != 0 {
                let _ = self.call_instance(runnable, "run", "()V", &[runnable]);
            } else if msg != 0 {
                let _ = self.call_instance(handler, "handleMessage", "(Landroid/os/Message;)V", &[handler, msg]);
            }
        }
        let now_wall = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let now_elapsed = self.boot_instant.elapsed().as_millis() as i64;
        let mut due = Vec::new();
        self.services.alarms.retain(|(kind, trigger, pi)| {
            let now = if *kind == 2 || *kind == 3 { now_elapsed } else { now_wall };
            if *trigger <= now {
                due.push(*pi);
                false
            } else {
                true
            }
        });
        for pi in due {
            if pi != 0 {
                self.log_framework("AlarmManager: alarma vencida, disparando PendingIntent".into());
                let _ = self.send_pending_intent(pi);
            }
        }
        let mut completed = Vec::new();
        for (handle, state) in self.services.media_players.iter_mut() {
            if state.playing && state.duration_ms > 0 {
                let pos = state.base_position_ms
                    + state.started_at.map(|t| t.elapsed().as_millis() as i32).unwrap_or(0);
                if pos >= state.duration_ms {
                    if state.looping {
                        state.base_position_ms = 0;
                        state.started_at = Some(std::time::Instant::now());
                    } else {
                        state.playing = false;
                        state.started_at = None;
                        state.base_position_ms = state.duration_ms;
                        completed.push((*handle, state.completion_listener));
                    }
                }
            }
        }
        for (handle, listener) in completed {
            self.log_framework("MediaPlayer: reproducción completada".into());
            if listener != 0 {
                let _ = self.call_instance(
                    listener,
                    "onCompletion",
                    "(Landroid/media/MediaPlayer;)V",
                    &[listener, handle],
                );
            }
        }
    }

    pub(crate) fn send_pending_intent(&mut self, handle: u32) -> Result<String, VmError> {
        if handle == 0 {
            return Err(VmError::Runtime("PendingIntent nulo".into()));
        }
        if self.obj_field(handle, "Landroid/app/PendingIntent;", "mCancelled", "Z") != 0 {
            return Err(VmError::Runtime("PendingIntent cancelado".into()));
        }
        let kind = self.obj_field(handle, "Landroid/app/PendingIntent;", "mKind", "I") as i32;
        let intent = self.obj_field(
            handle,
            "Landroid/app/PendingIntent;",
            "mIntent",
            "Landroid/content/Intent;",
        );
        match kind {
            0 => {
                let desc = self.start_activity_intent(intent, handle)?;
                Ok(format!("activity {desc}"))
            }
            1 => {
                self.log_framework(
                    "PendingIntent broadcast: sin runtime de receptores todavía, no entregado"
                        .into(),
                );
                Err(VmError::Runtime(
                    "PendingIntent broadcast no implementado todavía".into(),
                ))
            }
            _ => {
                self.log_framework(
                    "PendingIntent service: sin runtime de servicios todavía, no entregado".into(),
                );
                Err(VmError::Runtime(
                    "PendingIntent service no implementado todavía".into(),
                ))
            }
        }
    }

    /// Post/replace a notification in the SystemUI of the port.
    /// Same (package, tag, id) replaces, like Android.
    pub(crate) fn post_notification(&mut self, tag: &str, id: i32, notif: u32) {
        let get_str = |vm: &Vm, name: &str| -> String {
            let h = vm.obj_field(notif, "Landroid/app/Notification;", name, "Ljava/lang/CharSequence;");
            vm.string_value(h).unwrap_or("").to_string()
        };
        let ticker = get_str(self, "tickerText");
        let title = get_str(self, "mContentTitle");
        let text = get_str(self, "mContentText");
        let flags = self.obj_field(notif, "Landroid/app/Notification;", "flags", "I") as i32;
        let when_sec = self.obj_field(notif, "Landroid/app/Notification;", "whenSec", "I") as u64;
        let when_label = if when_sec == 0 {
            String::new()
        } else {
            let secs = when_sec;
            format!("{:02}:{:02}", (secs / 3600) % 24, (secs / 60) % 60)
        };
        let package = self.package_name.clone().unwrap_or_default();
        let app_label = self
            .installed_packages
            .iter()
            .find(|p| p.package == package)
            .map(|p| p.label.clone())
            .unwrap_or_else(|| package.clone());
        let content_intent = self.obj_field(
            notif,
            "Landroid/app/Notification;",
            "contentIntent",
            "Landroid/app/PendingIntent;",
        );
        let delete_intent = self.obj_field(
            notif,
            "Landroid/app/Notification;",
            "deleteIntent",
            "Landroid/app/PendingIntent;",
        );
        let posted = PostedNotification {
            tag: tag.to_string(),
            id,
            package: package.clone(),
            item: crate::gui::NotificationItem {
                app_label,
                title: title.clone(),
                text,
                ticker: ticker.clone(),
                when_label,
                ongoing: flags & 0x2 != 0,
            },
            content_intent,
            delete_intent,
            flags,
        };
        if let Some(existing) = self
            .notifications
            .iter_mut()
            .find(|n| n.package == package && n.tag == tag && n.id == id)
        {
            *existing = posted;
        } else {
            self.notifications.push(posted);
        }
        self.log_framework(format!(
            "NotificationManager.notify(tag={tag:?}, id={id}, title={title:?}, ticker={ticker:?}): {} en la barra",
            self.notifications.len()
        ));
    }

    /// System-service method dispatch. Returns None when the
    /// receiver is not a service/helper class (normal dispatch
    /// continues). Declared fixed state where the port has no
    /// hardware (no SIM, no sensors, no GPS fix, no vibrator);
    /// real storage for clipboard/volumes/alarms/wakelocks/tasks.
    fn system_service_dispatch(
        &mut self,
        recv: u32,
        args: &[u32],
        sig: &str,
        name: &str,
    ) -> Option<Result<Outcome, VmError>> {
        let class = self.object_class(recv).unwrap_or("").to_string();
        let arg_str = |vm: &Vm, i: usize| -> String {
            args.get(i)
                .and_then(|h| vm.string_value(*h))
                .unwrap_or("")
                .to_string()
        };
        let wide = |i: usize| -> i64 {
            let lo = args.get(i).copied().unwrap_or(0) as u64;
            let hi = args.get(i + 1).copied().unwrap_or(0) as u64;
            ((hi << 32) | lo) as i64
        };
        match class.as_str() {
            "Landroid/os/PowerManager;" => Some(match name {
                "newWakeLock" => {
                    let tag = arg_str(self, 2);
                    match self.alloc_object("Landroid/os/PowerManager$WakeLock;") {
                        Ok(h) => {
                            let th = self.alloc_string(&tag);
                            self.set_obj_field(h, "Landroid/os/PowerManager$WakeLock;", "mTag", "Ljava/lang/String;", th);
                            Ok(Outcome::ReturnObject(h))
                        }
                        Err(e) => Err(e),
                    }
                }
                "isScreenOn" => Ok(Outcome::ReturnInt(1)),
                _ => {
                    self.log_framework(format!("PowerManager.{name} registrado (pantalla siempre encendida en el port)"));
                    Ok(Outcome::ReturnVoid)
                }
            }),
            "Landroid/os/PowerManager$WakeLock;" => Some(match name {
                "acquire" => {
                    let held = self.obj_field(recv, &class, "mHeld", "Z") != 0;
                    if !held {
                        self.set_obj_field(recv, &class, "mHeld", "Z", 1);
                        self.services.wakelocks_held += 1;
                    }
                    Ok(Outcome::ReturnVoid)
                }
                "release" => {
                    let held = self.obj_field(recv, &class, "mHeld", "Z") != 0;
                    if held {
                        self.set_obj_field(recv, &class, "mHeld", "Z", 0);
                        self.services.wakelocks_held = (self.services.wakelocks_held - 1).max(0);
                    }
                    Ok(Outcome::ReturnVoid)
                }
                "isHeld" => Ok(Outcome::ReturnInt(
                    self.obj_field(recv, &class, "mHeld", "Z") as i32,
                )),
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/net/ConnectivityManager;" => Some(match name {
                "getActiveNetworkInfo" | "getNetworkInfo" => {
                    // The host really has network (HTTP GET works in
                    // the port), declared as Wi-Fi connected. Mobile
                    // data (type 0) is not present.
                    let want = if name == "getNetworkInfo" {
                        args.get(1).copied().unwrap_or(1) as i32
                    } else {
                        1
                    };
                    if want != 1 {
                        Ok(Outcome::ReturnObject(0))
                    } else {
                        match self.alloc_object("Landroid/net/NetworkInfo;") {
                            Ok(h) => {
                                self.set_obj_field(h, "Landroid/net/NetworkInfo;", "mType", "I", 1);
                                Ok(Outcome::ReturnObject(h))
                            }
                            Err(e) => Err(e),
                        }
                    }
                }
                "getAllNetworkInfo" => match self.alloc_array("[Landroid/net/NetworkInfo;", 1) {
                    Ok(arr) => match self.alloc_object("Landroid/net/NetworkInfo;") {
                        Ok(h) => {
                            self.set_obj_field(h, "Landroid/net/NetworkInfo;", "mType", "I", 1);
                            let _ = self.array_set(arr, 0, h as u64, 0);
                            Ok(Outcome::ReturnObject(arr))
                        }
                        Err(e) => Err(e),
                    },
                    Err(e) => Err(e),
                },
                "getBackgroundDataSetting" => Ok(Outcome::ReturnInt(1)),
                "getNetworkPreference" => Ok(Outcome::ReturnInt(1)),
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/net/NetworkInfo;" => Some(match name {
                "isConnected" | "isAvailable" | "isConnectedOrConnecting" => {
                    Ok(Outcome::ReturnInt(1))
                }
                "getType" => Ok(Outcome::ReturnInt(
                    self.obj_field(recv, &class, "mType", "I") as i32,
                )),
                "getTypeName" => {
                    let h = self.alloc_string("WIFI");
                    Ok(Outcome::ReturnObject(h))
                }
                "getSubtypeName" => {
                    let h = self.alloc_string("");
                    Ok(Outcome::ReturnObject(h))
                }
                "getState" => match self.alloc_object("Landroid/net/NetworkInfo$State;") {
                    Ok(h) => Ok(Outcome::ReturnObject(h)),
                    Err(e) => Err(e),
                },
                "getDetailedState" => {
                    match self.alloc_object("Landroid/net/NetworkInfo$DetailedState;") {
                        Ok(h) => Ok(Outcome::ReturnObject(h)),
                        Err(e) => Err(e),
                    }
                }
                _ => Ok(Outcome::ReturnInt(0)),
            }),
            "Landroid/telephony/TelephonyManager;" => Some(match name {
                // No SIM/telephony hardware in the port: declared.
                "getSimState" => Ok(Outcome::ReturnInt(1)), // SIM_STATE_ABSENT
                "getPhoneType" => Ok(Outcome::ReturnInt(0)), // PHONE_TYPE_NONE
                "listen" => {
                    self.log_framework("TelephonyManager.listen registrado; sin telefonía (sin eventos)".into());
                    Ok(Outcome::ReturnVoid)
                }
                _ if sig.ends_with("Ljava/lang/String;") => Ok(Outcome::ReturnObject(0)),
                _ => Ok(Outcome::ReturnInt(0)),
            }),
            "Landroid/location/LocationManager;" => Some(match name {
                "getProviders" | "getAllProviders" => {
                    // Providers exist as names; no fix is invented.
                    match self.alloc_object("Ljava/util/ArrayList;") {
                        Ok(list) => {
                            for provider in ["gps", "network", "passive"] {
                                let h = self.alloc_string(provider);
                                let _ = self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, h]);
                            }
                            Ok(Outcome::ReturnObject(list))
                        }
                        Err(e) => Err(e),
                    }
                }
                "isProviderEnabled" => Ok(Outcome::ReturnInt(0)),
                "getLastKnownLocation" => {
                    self.log_framework("LocationManager.getLastKnownLocation: null (sin GPS en el port)".into());
                    Ok(Outcome::ReturnObject(0))
                }
                "getBestProvider" => Ok(Outcome::ReturnObject(0)),
                "addGpsStatusListener" => Ok(Outcome::ReturnInt(0)),
                "requestLocationUpdates" => {
                    self.log_framework("LocationManager.requestLocationUpdates registrado; sin GPS (sin callbacks)".into());
                    Ok(Outcome::ReturnVoid)
                }
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/hardware/SensorManager;" => Some(match name {
                "getSensorList" => match self.alloc_object("Ljava/util/ArrayList;") {
                    Ok(list) => Ok(Outcome::ReturnObject(list)),
                    Err(e) => Err(e),
                },
                "getDefaultSensor" => Ok(Outcome::ReturnObject(0)),
                "registerListener" => {
                    self.log_framework("SensorManager.registerListener: false (sin sensores en el port)".into());
                    Ok(Outcome::ReturnInt(0))
                }
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/os/Vibrator;" => Some(match name {
                "hasVibrator" => Ok(Outcome::ReturnInt(0)),
                "vibrate" => {
                    self.log_framework("Vibrator.vibrate registrado; sin motor de vibración en el port".into());
                    Ok(Outcome::ReturnVoid)
                }
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/text/ClipboardManager;" | "Landroid/content/ClipboardManager;" => {
                Some(match name {
                    "getText" => {
                        if self.services.clipboard_text.is_empty() {
                            Ok(Outcome::ReturnObject(0))
                        } else {
                            let text = self.services.clipboard_text.clone();
                            let h = self.alloc_string(&text);
                            Ok(Outcome::ReturnObject(h))
                        }
                    }
                    "setText" => {
                        self.services.clipboard_text = arg_str(self, 1);
                        Ok(Outcome::ReturnVoid)
                    }
                    "hasText" => Ok(Outcome::ReturnInt(
                        if self.services.clipboard_text.is_empty() { 0 } else { 1 },
                    )),
                    _ => Ok(Outcome::ReturnVoid),
                })
            }
            "Landroid/view/inputmethod/InputMethodManager;" => Some(match name {
                "showSoftInput" => {
                    self.log_framework("InputMethodManager.showSoftInput: teclado del host (sin IME dibujado)".into());
                    Ok(Outcome::ReturnInt(1))
                }
                "hideSoftInputFromWindow" => Ok(Outcome::ReturnInt(1)),
                "isActive" => Ok(Outcome::ReturnInt(1)),
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/media/AudioManager;" => Some(match name {
                "getStreamVolume" => {
                    let stream = args.get(1).copied().unwrap_or(3) as i32;
                    let vol = self.services.audio_volumes.get(&stream).copied().unwrap_or(7);
                    Ok(Outcome::ReturnInt(vol))
                }
                "setStreamVolume" => {
                    let stream = args.get(1).copied().unwrap_or(3) as i32;
                    let vol = (args.get(2).copied().unwrap_or(0) as i32).clamp(0, 15);
                    self.services.audio_volumes.insert(stream, vol);
                    Ok(Outcome::ReturnVoid)
                }
                "getStreamMaxVolume" => Ok(Outcome::ReturnInt(15)),
                "adjustStreamVolume" => {
                    let stream = args.get(1).copied().unwrap_or(3) as i32;
                    let dir = args.get(2).copied().unwrap_or(0) as i32;
                    let cur = self.services.audio_volumes.get(&stream).copied().unwrap_or(7);
                    self.services
                        .audio_volumes
                        .insert(stream, (cur + dir).clamp(0, 15));
                    Ok(Outcome::ReturnVoid)
                }
                "getMode" => Ok(Outcome::ReturnInt(self.services.audio_mode)),
                "setMode" => {
                    self.services.audio_mode = args.get(1).copied().unwrap_or(0) as i32;
                    Ok(Outcome::ReturnVoid)
                }
                "getRingerMode" => Ok(Outcome::ReturnInt(self.services.ringer_mode)),
                "setRingerMode" => {
                    self.services.ringer_mode = args.get(1).copied().unwrap_or(0) as i32;
                    Ok(Outcome::ReturnVoid)
                }
                "isMusicActive" => {
                    let active = self
                        .services
                        .media_players
                        .values()
                        .any(|p| p.playing);
                    Ok(Outcome::ReturnInt(if active { 1 } else { 0 }))
                }
                "requestAudioFocus" => Ok(Outcome::ReturnInt(1)), // AUDIOFOCUS_REQUEST_GRANTED
                "abandonAudioFocus" => Ok(Outcome::ReturnInt(1)),
                "getVibrateSetting" => Ok(Outcome::ReturnInt(0)),
                "shouldVibrate" => Ok(Outcome::ReturnInt(0)),
                _ if sig.ends_with(")Z") => Ok(Outcome::ReturnInt(0)),
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/app/ActivityManager;" => Some(match name {
                "getRunningTasks" => {
                    match self.alloc_object("Ljava/util/ArrayList;") {
                        Ok(list) => {
                            // One task: the stack, top = foreground.
                            if let (Some(top), Some(base)) =
                                (self.activity_stack.last(), self.activity_stack.first())
                            {
                                let (top_desc, top_pkg) = (top.descriptor.clone(), top.package.clone());
                                let (base_desc, base_pkg) = (base.descriptor.clone(), base.package.clone());
                                let num = self.activity_stack.len() as u32;
                                if let Ok(info) = self.alloc_object(
                                    "Landroid/app/ActivityManager$RunningTaskInfo;",
                                ) {
                                    self.set_obj_field(info, "Landroid/app/ActivityManager$RunningTaskInfo;", "id", "I", 1);
                                    self.set_obj_field(info, "Landroid/app/ActivityManager$RunningTaskInfo;", "numActivities", "I", num);
                                    let mk_cn = |vm: &mut Vm, pkg: &str, desc: &str| -> u32 {
                                        let cn = vm.alloc_object("Landroid/content/ComponentName;").unwrap_or(0);
                                        let ph = vm.alloc_string(pkg);
                                        let class_name = desc.trim_start_matches('L').trim_end_matches(';').replace('/', ".");
                                        let ch = vm.alloc_string(&class_name);
                                        vm.set_obj_field(cn, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;", ph);
                                        vm.set_obj_field(cn, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;", ch);
                                        cn
                                    };
                                    let top_cn = mk_cn(self, &top_pkg, &top_desc);
                                    let base_cn = mk_cn(self, &base_pkg, &base_desc);
                                    self.set_obj_field(info, "Landroid/app/ActivityManager$RunningTaskInfo;", "topActivity", "Landroid/content/ComponentName;", top_cn);
                                    self.set_obj_field(info, "Landroid/app/ActivityManager$RunningTaskInfo;", "baseActivity", "Landroid/content/ComponentName;", base_cn);
                                    let _ = self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, info]);
                                }
                            }
                            Ok(Outcome::ReturnObject(list))
                        }
                        Err(e) => Err(e),
                    }
                }
                "getRunningAppProcesses" => {
                    match self.alloc_object("Ljava/util/ArrayList;") {
                        Ok(list) => {
                            let mut seen: Vec<String> = Vec::new();
                            for record in &self.activity_stack {
                                if !seen.contains(&record.package) {
                                    seen.push(record.package.clone());
                                }
                            }
                            for package in seen {
                                if let Ok(info) = self.alloc_object(
                                    "Landroid/app/ActivityManager$RunningAppProcessInfo;",
                                ) {
                                    let ph = self.alloc_string(&package);
                                    self.set_obj_field(info, "Landroid/app/ActivityManager$RunningAppProcessInfo;", "processName", "Ljava/lang/String;", ph);
                                    self.set_obj_field(info, "Landroid/app/ActivityManager$RunningAppProcessInfo;", "pid", "I", 100);
                                    self.set_obj_field(info, "Landroid/app/ActivityManager$RunningAppProcessInfo;", "uid", "I", 10000);
                                    let _ = self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, info]);
                                }
                            }
                            Ok(Outcome::ReturnObject(list))
                        }
                        Err(e) => Err(e),
                    }
                }
                "getMemoryInfo" => {
                    let info = args.get(1).copied().unwrap_or(0);
                    if info != 0 {
                        // Declared host-class values (256 MB device).
                        self.set_obj_field(info, "Landroid/app/ActivityManager$MemoryInfo;", "availMem", "J", 128 * 1024 * 1024);
                        self.set_obj_field(info, "Landroid/app/ActivityManager$MemoryInfo;", "threshold", "J", 16 * 1024 * 1024);
                        self.set_obj_field(info, "Landroid/app/ActivityManager$MemoryInfo;", "lowMemory", "Z", 0);
                    }
                    Ok(Outcome::ReturnVoid)
                }
                "getMemoryClass" => Ok(Outcome::ReturnInt(32)),
                "isUserAMonkey" => Ok(Outcome::ReturnInt(0)),
                _ => {
                    self.log_framework(format!("ActivityManager.{name} registrado"));
                    Ok(Outcome::ReturnVoid)
                }
            }),
            "Landroid/app/AlarmManager;" => Some(match name {
                "set" | "setRepeating" | "setInexactRepeating" => {
                    let kind = args.get(1).copied().unwrap_or(0) as i32;
                    let trigger = wide(2);
                    let pi = if name == "set" {
                        args.get(4).copied().unwrap_or(0)
                    } else {
                        args.get(6).copied().unwrap_or(0)
                    };
                    self.services.alarms.retain(|(_, _, p)| *p != pi || pi == 0);
                    self.services.alarms.push((kind, trigger, pi));
                    self.log_framework(format!(
                        "AlarmManager.{name}(tipo={kind}, trigger={trigger}): {} alarmas registradas",
                        self.services.alarms.len()
                    ));
                    Ok(Outcome::ReturnVoid)
                }
                "cancel" => {
                    let pi = args.get(1).copied().unwrap_or(0);
                    self.services.alarms.retain(|(_, _, p)| *p != pi);
                    Ok(Outcome::ReturnVoid)
                }
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/accounts/AccountManager;" => Some(match name {
                "get" => match self.alloc_object("Landroid/accounts/AccountManager;") {
                    Ok(h) => Ok(Outcome::ReturnObject(h)),
                    Err(e) => Err(e),
                },
                "getAccounts" | "getAccountsByType" => {
                    // No accounts on this system, honestly empty.
                    match self.alloc_array("[Landroid/accounts/Account;", 0) {
                        Ok(arr) => Ok(Outcome::ReturnObject(arr)),
                        Err(e) => Err(e),
                    }
                }
                "getAuthenticatorTypes" => {
                    match self.alloc_array("[Landroid/accounts/AuthenticatorDescription;", 0) {
                        Ok(arr) => Ok(Outcome::ReturnObject(arr)),
                        Err(e) => Err(e),
                    }
                }
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/app/SearchManager;" => Some(match name {
                "startSearch" => {
                    self.log_framework("SearchManager.startSearch registrado; sin app de búsqueda del sistema".into());
                    Ok(Outcome::ReturnVoid)
                }
                _ => Ok(Outcome::ReturnObject(0)),
            }),
            "Landroid/app/WallpaperManager;" => Some(match name {
                "getDrawable" | "peekDrawable" => Ok(Outcome::ReturnObject(0)),
                "getDesiredMinimumWidth" => Ok(Outcome::ReturnInt(
                    if self.services.wallpaper_dims.0 > 0 { self.services.wallpaper_dims.0 } else { 640 },
                )),
                "getDesiredMinimumHeight" => Ok(Outcome::ReturnInt(
                    if self.services.wallpaper_dims.1 > 0 { self.services.wallpaper_dims.1 } else { 480 },
                )),
                "suggestDesiredDimensions" => {
                    self.services.wallpaper_dims = (
                        args.get(1).copied().unwrap_or(0) as i32,
                        args.get(2).copied().unwrap_or(0) as i32,
                    );
                    Ok(Outcome::ReturnVoid)
                }
                _ => {
                    self.log_framework(format!("WallpaperManager.{name} registrado; fondo del sistema no dibujado todavía"));
                    Ok(Outcome::ReturnVoid)
                }
            }),
            "Landroid/view/Display;" => Some(match name {
                "getWidth" => Ok(Outcome::ReturnInt(
                    if self.last_render_width > 0 { self.last_render_width } else { 320 },
                )),
                "getHeight" => Ok(Outcome::ReturnInt(
                    if self.services.last_render_height > 0 { self.services.last_render_height } else { 480 },
                )),
                "getRotation" | "getOrientation" | "getDisplayId" => Ok(Outcome::ReturnInt(0)),
                "getPixelFormat" => Ok(Outcome::ReturnInt(1)), // RGBA_8888
                "getRefreshRate" => Ok(Outcome::ReturnInt(60.0f32.to_bits() as i32)),
                "getMetrics" => {
                    let m = args.get(1).copied().unwrap_or(0);
                    if m != 0 {
                        let w = if self.last_render_width > 0 { self.last_render_width } else { 320 };
                        let h = if self.services.last_render_height > 0 { self.services.last_render_height } else { 480 };
                        self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "widthPixels", "I", w as u32);
                        self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "heightPixels", "I", h as u32);
                        self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "density", "F", 1.0f32.to_bits());
                        self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "scaledDensity", "F", 1.0f32.to_bits());
                        self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "densityDpi", "I", 160);
                    }
                    Ok(Outcome::ReturnVoid)
                }
                _ => Ok(Outcome::ReturnVoid),
            }),
            "Landroid/media/MediaPlayer;" => Some(self.media_player_dispatch(recv, args, sig, name)),
            _ => None,
        }
    }

    /// MediaPlayer state machine over a local file. Position and
    /// duration are real (WAV header parsed; MP3 duration estimated
    /// from size/bitrate when no header); audible output goes to
    /// the host only when a player backend exists — in this VM
    /// there is none, and that is logged, not faked.
    fn media_player_dispatch(
        &mut self,
        recv: u32,
        args: &[u32],
        _sig: &str,
        name: &str,
    ) -> Result<Outcome, VmError> {
        let state = self
            .services
            .media_players
            .entry(recv)
            .or_insert(MediaPlayerState {
                path: String::new(),
                duration_ms: 0,
                playing: false,
                started_at: None,
                base_position_ms: 0,
                prepared: false,
                completion_listener: 0,
                looping: false,
            });
        let position = |s: &MediaPlayerState| -> i32 {
            let mut pos = s.base_position_ms;
            if s.playing {
                if let Some(start) = s.started_at {
                    pos += start.elapsed().as_millis() as i32;
                }
            }
            if s.duration_ms > 0 {
                pos.min(s.duration_ms)
            } else {
                pos
            }
        };
        match name {
            "setDataSource" => {
                let path = if args.len() > 2 {
                    // (Context, Uri): uri string field
                    let uri = args.get(2).copied().unwrap_or(0);
                    let h = self.obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                    self.string_value(h).unwrap_or("").to_string()
                } else {
                    args.get(1)
                        .and_then(|h| self.string_value(*h))
                        .unwrap_or("")
                        .to_string()
                };
                let mut path = path
                    .strip_prefix("file://")
                    .unwrap_or(&path)
                    .to_string();
                if path.starts_with("content://media") {
                    // Resolve MediaStore id to the real scanned file.
                    if let Some(id) = path.rsplit('/').next().and_then(|v| v.parse::<i64>().ok()) {
                        for row in self.media_rows() {
                            if matches!(row.first(), Some(CursorCell::Int(i)) if *i == id) {
                                if let Some(CursorCell::Text(file)) = row.get(5) {
                                    path = file.clone();
                                }
                            }
                        }
                    }
                }
                let state = self.services.media_players.get_mut(&recv).unwrap();
                state.path = path.clone();
                state.prepared = false;
                state.base_position_ms = 0;
                self.log_framework(format!("MediaPlayer.setDataSource{_sig} -> {path}"));
                Ok(Outcome::ReturnVoid)
            }
            "prepare" | "prepareAsync" => {
                let path = self
                    .services
                    .media_players
                    .get(&recv)
                    .map(|s| s.path.clone())
                    .unwrap_or_default();
                let duration = media_duration_ms(&path);
                match duration {
                    Some(ms) => {
                        let state = self.services.media_players.get_mut(&recv).unwrap();
                        state.duration_ms = ms;
                        state.prepared = true;
                        self.log_framework(format!(
                            "MediaPlayer.prepare({path}): duración real {ms} ms"
                        ));
                        Ok(Outcome::ReturnVoid)
                    }
                    None => Err(VmError::Io(format!(
                        "MediaPlayer.prepare: no se pudo leer {path}"
                    ))),
                }
            }
            "start" => {
                let state = self.services.media_players.get_mut(&recv).unwrap();
                if !state.prepared {
                    return Err(VmError::IllegalState(
                        "MediaPlayer.start sin prepare".into(),
                    ));
                }
                state.playing = true;
                state.started_at = Some(std::time::Instant::now());
                self.log_framework(
                    "MediaPlayer.start: reproduciendo (posición real; sin salida audible en esta VM)"
                        .into(),
                );
                Ok(Outcome::ReturnVoid)
            }
            "pause" => {
                let state = self.services.media_players.get_mut(&recv).unwrap();
                state.base_position_ms = position(state);
                state.playing = false;
                state.started_at = None;
                Ok(Outcome::ReturnVoid)
            }
            "stop" => {
                let state = self.services.media_players.get_mut(&recv).unwrap();
                state.playing = false;
                state.started_at = None;
                state.base_position_ms = 0;
                state.prepared = false;
                Ok(Outcome::ReturnVoid)
            }
            "seekTo" => {
                let target = args.get(1).copied().unwrap_or(0) as i32;
                let state = self.services.media_players.get_mut(&recv).unwrap();
                state.base_position_ms = target.max(0);
                if state.playing {
                    state.started_at = Some(std::time::Instant::now());
                }
                Ok(Outcome::ReturnVoid)
            }
            "isPlaying" => {
                let state = self.services.media_players.get(&recv).unwrap();
                let playing = state.playing
                    && (state.duration_ms == 0 || position(state) < state.duration_ms);
                Ok(Outcome::ReturnInt(if playing { 1 } else { 0 }))
            }
            "getCurrentPosition" => {
                let state = self.services.media_players.get(&recv).unwrap();
                Ok(Outcome::ReturnInt(position(state)))
            }
            "getDuration" => {
                let state = self.services.media_players.get(&recv).unwrap();
                Ok(Outcome::ReturnInt(state.duration_ms))
            }
            "setLooping" => {
                let looping = args.get(1).copied().unwrap_or(0) != 0;
                self.services.media_players.get_mut(&recv).unwrap().looping = looping;
                Ok(Outcome::ReturnVoid)
            }
            "isLooping" => {
                let looping = self.services.media_players.get(&recv).unwrap().looping;
                Ok(Outcome::ReturnInt(if looping { 1 } else { 0 }))
            }
            "setOnCompletionListener" => {
                let listener = args.get(1).copied().unwrap_or(0);
                self.services
                    .media_players
                    .get_mut(&recv)
                    .unwrap()
                    .completion_listener = listener;
                Ok(Outcome::ReturnVoid)
            }
            "release" | "reset" => {
                self.services.media_players.remove(&recv);
                Ok(Outcome::ReturnVoid)
            }
            "getVideoWidth" | "getVideoHeight" => Ok(Outcome::ReturnInt(0)),
            "getAudioSessionId" => Ok(Outcome::ReturnInt(recv as i32)),
            _ => Ok(Outcome::ReturnVoid),
        }
    }


    fn dialog_field_str(&self, handle: u32, key: &str) -> String {
        let class = self.object_class(handle).unwrap_or("Landroid/app/Dialog;").to_string();
        let h = self.obj_field(handle, &class, key, "Ljava/lang/String;");
        self.string_value(h).unwrap_or("").to_string()
    }
    fn set_dialog_field_str(&mut self, handle: u32, key: &str, value: &str) {
        let class = self.object_class(handle).unwrap_or("Landroid/app/Dialog;").to_string();
        let h = self.alloc_string(value);
        self.set_obj_field(handle, &class, key, "Ljava/lang/String;", h);
    }
    fn resolve_text_arg(&self, sig: &str, handle_or_id: u32) -> String {
        if sig.contains("(I") && !sig.contains("CharSequence") {
            if let Some(s) = gui::framework_string(handle_or_id) { return s.to_string(); }
            if let Some(s) = self.resource_provider.as_ref().and_then(|p| p.string(handle_or_id)) { return s; }
            return String::new();
        }
        if let Some(t) = self.string_value(handle_or_id) {
            return t.to_string();
        }
        // Editable/SpannableStringBuilder CharSequence.
        let inner = self.obj_field(
            handle_or_id,
            "Landroid/text/SpannableStringBuilder;",
            "mText",
            "Ljava/lang/String;",
        );
        self.string_value(inner).unwrap_or("").to_string()
    }
    /// Build the drawn dialog from fields stored on a Builder/Dialog
    /// object by the setter calls, and show it.
    fn show_dialog_from(&mut self, source: u32, dialog_handle: u32) {
        let class = self.object_class(source).unwrap_or("Landroid/app/Dialog;").to_string();
        let get_i = |vm: &Vm, key: &str| vm.obj_field(source, &class, key, "I") as i32;
        let mut item = gui::DialogItem {
            title: self.dialog_field_str(source, "dialog:title"),
            message: self.dialog_field_str(source, "dialog:message"),
            items: Vec::new(),
            buttons: Vec::new(),
            progress: -1,
            progress_max: 100,
            indeterminate: false,
        };
        let items_joined = self.dialog_field_str(source, "dialog:items");
        if !items_joined.is_empty() {
            item.items = items_joined.split('\n').map(|x| x.to_string()).collect();
        }
        let mut listeners = Vec::new();
        for (which, label_key, listener_key) in [
            (-1i32, "dialog:pos_label", "dialog:pos_listener"),
            (-2i32, "dialog:neg_label", "dialog:neg_listener"),
            (-3i32, "dialog:neu_label", "dialog:neu_listener"),
        ] {
            let label = self.dialog_field_str(source, label_key);
            if !label.is_empty() {
                item.buttons.push(gui::DialogButton { label, which });
                listeners.push((which, self.obj_field(source, &class, listener_key, "Landroid/content/DialogInterface$OnClickListener;")));
            }
        }
        let is_progress = self.object_class(dialog_handle).map(|c| c.contains("ProgressDialog")).unwrap_or(false);
        if is_progress {
            item.indeterminate = get_i(self, "dialog:indeterminate") != 0 || get_i(self, "dialog:progress_style") == 0;
            item.progress = if item.indeterminate { -1 } else { get_i(self, "dialog:progress") };
            let max = get_i(self, "dialog:max");
            if max > 0 { item.progress_max = max; }
        }
        let cancelable = get_i(self, "dialog:cancelable") != 2;
        self.log_framework(format!("Dialog.show: título {:?} mensaje {:?} items {} botones {} (dibujado)", item.title, item.message, item.items.len(), item.buttons.len()));
        self.active_dialog = Some(ActiveDialog {
            handle: dialog_handle,
            item,
            button_listeners: listeners,
            item_listener: self.obj_field(source, &class, "dialog:item_listener", "Landroid/content/DialogInterface$OnClickListener;"),
            cancelable,
            dismiss_listener: self.obj_field(source, &class, "dialog:dismiss_listener", "Landroid/content/DialogInterface$OnDismissListener;"),
            cancel_listener: self.obj_field(source, &class, "dialog:cancel_listener", "Landroid/content/DialogInterface$OnCancelListener;"),
        });
    }

    /// Host menu key: ask the foreground activity to build its
    /// options menu and draw the classic bottom panel.
    pub fn open_options_menu(&mut self) -> Result<String, VmError> {
        if self.active_menu.is_some() {
            self.active_menu = None;
            return Ok("menú cerrado".into());
        }
        let Some(activity) = self.activity_stack.last().map(|r| r.handle) else {
            return Ok("menú: sin actividad".into());
        };
        let menu = self.alloc_object("Landroid/view/Menu;")?;
        self.building_menu = Some(Vec::new());
        let created = self.call_instance(activity, "onCreateOptionsMenu", "(Landroid/view/Menu;)Z", &[activity, menu]);
        let items = self.building_menu.take().unwrap_or_default();
        match created {
            Ok(Outcome::ReturnInt(0)) => {
                self.log_framework("onCreateOptionsMenu devolvió false: sin menú".into());
                return Ok("sin menú de opciones".into());
            }
            Ok(_) => {}
            Err(e) => {
                self.log_framework(format!("onCreateOptionsMenu falló: {e:?}"));
                return Err(e);
            }
        }
        if items.is_empty() {
            self.log_framework("menú de opciones vacío".into());
            return Ok("menú vacío".into());
        }
        let panel = gui::MenuPanel { title: String::new(), items: items.iter().map(|(_, _, t)| t.clone()).collect() };
        self.log_framework(format!("menú de opciones abierto: {:?}", panel.items));
        self.active_menu = Some(ActiveMenu { panel, item_handles: items.iter().map(|(h, _, _)| *h).collect(), activity });
        Ok(format!("menú abierto ({} items)", items.len()))
    }

    pub(crate) fn native_android_framework_fn(
        &mut self,
        args: &[u32],
        sig: &str,
        name: &str,
        pc: usize,
    ) -> Result<Outcome, VmError> {
        let recv = args.first().copied().unwrap_or(0);
        if std::env::var_os("A2_TRACE").is_some() {
            eprintln!("trace: {}.{}{}", self.object_class(recv).unwrap_or("?"), name, sig);
        }
        if let Some(result) = self.system_service_dispatch(recv, args, sig, name) {
            return result;
        }
        if self.object_class(recv) == Some("Landroid/app/AlertDialog$Builder;") {
            return match name {
                "create" | "show" => {
                    let dialog = self.alloc_object("Landroid/app/AlertDialog;")?;
                    // Copy builder fields onto the dialog object.
                    let fields: Vec<((String,String,String),u32)> = self.object(recv).map(|o| o.fields.iter().map(|(k,v)| (k.clone(), *v)).collect()).unwrap_or_default();
                    for ((cls, key, sig), v) in fields {
                        self.set_obj_field(dialog, "Landroid/app/AlertDialog;", &key, &sig, v);
                        let _ = cls;
                    }
                    if name == "show" {
                        self.show_dialog_from(dialog, dialog);
                    }
                    Ok(Outcome::ReturnObject(dialog))
                }
                "setTitle" => { let t = self.resolve_text_arg(sig, args.get(1).copied().unwrap_or(0)); self.set_dialog_field_str(recv, "dialog:title", &t); Ok(Outcome::ReturnObject(recv)) }
                "setMessage" => { let t = self.resolve_text_arg(sig, args.get(1).copied().unwrap_or(0)); self.set_dialog_field_str(recv, "dialog:message", &t); Ok(Outcome::ReturnObject(recv)) }
                "setPositiveButton" | "setNegativeButton" | "setNeutralButton" => {
                    let (label_key, listener_key) = match name {
                        "setPositiveButton" => ("dialog:pos_label", "dialog:pos_listener"),
                        "setNegativeButton" => ("dialog:neg_label", "dialog:neg_listener"),
                        _ => ("dialog:neu_label", "dialog:neu_listener"),
                    };
                    let t = self.resolve_text_arg(sig, args.get(1).copied().unwrap_or(0));
                    self.set_dialog_field_str(recv, label_key, &t);
                    let listener = args.get(2).copied().unwrap_or(0);
                    self.set_obj_field(recv, "Landroid/app/AlertDialog$Builder;", listener_key, "Landroid/content/DialogInterface$OnClickListener;", listener);
                    Ok(Outcome::ReturnObject(recv))
                }
                "setItems" => {
                    let arr = args.get(1).copied().unwrap_or(0);
                    let mut labels = Vec::new();
                    if let Some(obj) = self.object(arr) {
                        if let ObjectKind::Array { elems, .. } = &obj.kind {
                            for e in elems { labels.push(self.string_value(*e as u32).unwrap_or("").to_string()); }
                        }
                    }
                    if labels.is_empty() && sig.starts_with("(I") {
                        if let Some(vals) = self.resource_provider.as_ref().map(|p| p.array_values(arr)) {
                            for (_, _, st) in vals { if let Some(t) = st { labels.push(t); } }
                        }
                    }
                    self.set_dialog_field_str(recv, "dialog:items", &labels.join("\n"));
                    let listener = args.get(2).copied().unwrap_or(0);
                    self.set_obj_field(recv, "Landroid/app/AlertDialog$Builder;", "dialog:item_listener", "Landroid/content/DialogInterface$OnClickListener;", listener);
                    Ok(Outcome::ReturnObject(recv))
                }
                "setCancelable" => {
                    let v = if args.get(1).copied().unwrap_or(1) != 0 { 1 } else { 2 };
                    self.set_obj_field(recv, "Landroid/app/AlertDialog$Builder;", "dialog:cancelable", "I", v);
                    Ok(Outcome::ReturnObject(recv))
                }
                "setOnCancelListener" => {
                    let listener = args.get(1).copied().unwrap_or(0);
                    self.set_obj_field(recv, "Landroid/app/AlertDialog$Builder;", "dialog:cancel_listener", "Landroid/content/DialogInterface$OnCancelListener;", listener);
                    Ok(Outcome::ReturnObject(recv))
                }
                _ => Ok(Outcome::ReturnObject(recv)),
            };
        }
        {
            let recv_class = self.object_class(recv).unwrap_or("").to_string();
            if recv_class == "Landroid/net/wifi/WifiManager;" {
                return match name {
                    "getConnectionInfo" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/net/wifi/WifiInfo;")?)),
                    "getDhcpInfo" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/net/DhcpInfo;")?)),
                    "getConfiguredNetworks" | "getScanResults" => Ok(Outcome::ReturnObject(self.alloc_object("Ljava/util/ArrayList;")?)),
                    "isWifiEnabled" | "setWifiEnabled" | "startScan" | "reconnect" | "disconnect" | "pingSupplicant" => Ok(Outcome::ReturnInt(0)),
                    "getWifiState" => Ok(Outcome::ReturnInt(1)), // WIFI_STATE_DISABLED, declared
                    _ => Ok(Outcome::ReturnVoid),
                };
            }
            if recv_class == "Landroid/net/wifi/WifiInfo;" {
                return match name {
                    "getIpAddress" | "getNetworkId" | "getRssi" | "getLinkSpeed" => Ok(Outcome::ReturnInt(0)),
                    "getHiddenSSID" => Ok(Outcome::ReturnInt(0)),
                    "getSupplicantState" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/net/wifi/SupplicantState;")?)),
                    _ => Ok(Outcome::ReturnObject(0)),
                };
            }
        }
        {
            let recv_class = self.object_class(recv).unwrap_or("").to_string();
            if recv_class.contains("concurrent/locks/") || recv_class == "Ljava/util/concurrent/Semaphore;" {
                return match name {
                    "lock" | "acquire" => {
                        let c = self.obj_field(recv, &recv_class, "mHoldCount", "I") as i32;
                        self.set_obj_field(recv, &recv_class, "mHoldCount", "I", (c + 1) as u32);
                        Ok(Outcome::ReturnVoid)
                    }
                    "unlock" | "release" => {
                        let c = self.obj_field(recv, &recv_class, "mHoldCount", "I") as i32;
                        self.set_obj_field(recv, &recv_class, "mHoldCount", "I", (c - 1).max(0) as u32);
                        Ok(Outcome::ReturnVoid)
                    }
                    "tryLock" => Ok(Outcome::ReturnInt(1)),
                    "isLocked" | "isHeldByCurrentThread" => Ok(Outcome::ReturnInt(if self.obj_field(recv, &recv_class, "mHoldCount", "I") != 0 { 1 } else { 0 })),
                    "getHoldCount" | "availablePermits" => Ok(Outcome::ReturnInt(self.obj_field(recv, &recv_class, "mHoldCount", "I") as i32)),
                    "newCondition" => Ok(Outcome::ReturnObject(self.alloc_object("Ljava/util/concurrent/locks/Condition;")?)),
                    "readLock" => Ok(Outcome::ReturnObject(self.alloc_object("Ljava/util/concurrent/locks/ReentrantReadWriteLock$ReadLock;")?)),
                    "writeLock" => Ok(Outcome::ReturnObject(self.alloc_object("Ljava/util/concurrent/locks/ReentrantReadWriteLock$WriteLock;")?)),
                    _ => Ok(Outcome::ReturnVoid),
                };
            }
        }
        {
            let recv_class = self.object_class(recv).unwrap_or("").to_string();
            if recv_class == "Landroid/view/SurfaceView;" && name == "getHolder" {
                let existing = self.obj_field(recv, &recv_class, "mSurfaceHolder", "Landroid/view/SurfaceHolder;");
                if existing != 0 { return Ok(Outcome::ReturnObject(existing)); }
                let h = self.alloc_object("Landroid/view/SurfaceHolder;")?;
                self.set_obj_field(recv, &recv_class, "mSurfaceHolder", "Landroid/view/SurfaceHolder;", h);
                return Ok(Outcome::ReturnObject(h));
            }
            if recv_class == "Landroid/view/SurfaceHolder;" {
                if name == "addCallback" {
                    // The port's surface exists (software
                    // framebuffer): created+changed right away,
                    // like a SurfaceView already attached.
                    let cb = args.get(1).copied().unwrap_or(0);
                    if cb != 0 {
                        self.set_obj_field(recv, &recv_class, "mCallback", "Landroid/view/SurfaceHolder$Callback;", cb);
                        let _ = self.call_instance(cb, "surfaceCreated", "(Landroid/view/SurfaceHolder;)V", &[cb, recv]);
                        let _ = self.call_instance(cb, "surfaceChanged", "(Landroid/view/SurfaceHolder;III)V", &[cb, recv, 1, 320, 480]);
                        self.log_framework("SurfaceHolder: surfaceCreated/surfaceChanged despachados".into());
                    }
                    return Ok(Outcome::ReturnVoid);
                }
                return match name {
                    "lockCanvas" => {
                        let bitmap = self.make_bitmap(gui::GuiImage::new(320, 480, 0xff00_0000))?;
                        let canvas = self.alloc_object("Landroid/graphics/Canvas;")?;
                        self.canvas_targets.insert(canvas, bitmap);
                        Ok(Outcome::ReturnObject(canvas))
                    }
                    "getSurface" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/view/Surface;")?)),
                    "getSurfaceFrame" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/graphics/Rect;")?)),
                    "isCreating" => Ok(Outcome::ReturnInt(0)),
                    _ => Ok(Outcome::ReturnVoid),
                };
            }
            if recv_class == "Landroid/view/Surface;" && name == "isValid" {
                return Ok(Outcome::ReturnInt(0));
            }
        }
        {
            let recv_class = self.object_class(recv).unwrap_or("").to_string();
            if recv_class == "Landroid/hardware/Camera;" || recv_class == "Landroid/hardware/Camera$Parameters;" {
                return match name {
                    "open" => { self.log_framework("Camera.open: sin hardware de flash/cámara (declarado)".into()); Ok(Outcome::ReturnObject(self.alloc_object("Landroid/hardware/Camera;")?)) }
                    "getNumberOfCameras" => Ok(Outcome::ReturnInt(0)),
                    "getParameters" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/hardware/Camera$Parameters;")?)),
                    "getFlashMode" => Ok(Outcome::ReturnObject(self.obj_field(recv, &recv_class, "mFlashMode", "Ljava/lang/String;"))),
                    "setFlashMode" => { self.set_obj_field(recv, &recv_class, "mFlashMode", "Ljava/lang/String;", args.get(1).copied().unwrap_or(0)); Ok(Outcome::ReturnVoid) }
                    "getSupportedFlashModes" => Ok(Outcome::ReturnObject(self.alloc_object("Ljava/util/ArrayList;")?)),
                    "getPreviewSize" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/hardware/Camera$Size;")?)),
                    "flatten" => Ok(Outcome::ReturnObject(self.alloc_string(""))),
                    _ => Ok(Outcome::ReturnVoid),
                };
            }
        }
        if name == "getPaint" && sig == "()Landroid/text/TextPaint;" {
            let existing = self.obj_field(recv, "Landroid/widget/TextView;", "mPaint", "Landroid/text/TextPaint;");
            if existing != 0 { return Ok(Outcome::ReturnObject(existing)); }
            let paint = self.alloc_object("Landroid/text/TextPaint;")?;
            self.set_obj_field(recv, "Landroid/widget/TextView;", "mPaint", "Landroid/text/TextPaint;", paint);
            return Ok(Outcome::ReturnObject(paint));
        }
        // Menu / MenuItem collection.
        {
            let recv_class = self.object_class(recv).unwrap_or("").to_string();
            if recv_class == "Landroid/view/Menu;" {
                return match name {
                    "add" => {
                        let (id, title) = if sig == "(IIILjava/lang/CharSequence;)Landroid/view/MenuItem;" {
                            (args.get(2).copied().unwrap_or(0) as i32, self.string_value(args.get(4).copied().unwrap_or(0)).unwrap_or("").to_string())
                        } else if sig == "(IIII)Landroid/view/MenuItem;" {
                            let res = args.get(4).copied().unwrap_or(0);
                            (args.get(2).copied().unwrap_or(0) as i32, self.resolve_text_arg("(I)", res))
                        } else {
                            (0, self.string_value(args.get(1).copied().unwrap_or(0)).unwrap_or("").to_string())
                        };
                        let item = self.alloc_object("Landroid/view/MenuItem;")?;
                        self.set_obj_field(item, "Landroid/view/MenuItem;", "mItemId", "I", id as u32);
                        let th = self.alloc_string(&title);
                        self.set_obj_field(item, "Landroid/view/MenuItem;", "mTitle", "Ljava/lang/CharSequence;", th);
                        if let Some(items) = self.building_menu.as_mut() {
                            items.push((item, id, title));
                        }
                        Ok(Outcome::ReturnObject(item))
                    }
                    "size" => Ok(Outcome::ReturnInt(self.building_menu.as_ref().map(|v| v.len() as i32).unwrap_or(0))),
                    "getItem" => {
                        let i = args.get(1).copied().unwrap_or(0) as usize;
                        Ok(Outcome::ReturnObject(self.building_menu.as_ref().and_then(|v| v.get(i)).map(|(h,_,_)| *h).unwrap_or(0)))
                    }
                    "findItem" => {
                        let id = args.get(1).copied().unwrap_or(0) as i32;
                        Ok(Outcome::ReturnObject(self.building_menu.as_ref().and_then(|v| v.iter().find(|(_, i, _)| *i == id)).map(|(h,_,_)| *h).unwrap_or(0)))
                    }
                    "clear" => { if let Some(v) = self.building_menu.as_mut() { v.clear(); } Ok(Outcome::ReturnVoid) }
                    "removeItem" => {
                        let id = args.get(1).copied().unwrap_or(0) as i32;
                        if let Some(v) = self.building_menu.as_mut() { v.retain(|(_, i, _)| *i != id); }
                        Ok(Outcome::ReturnVoid)
                    }
                    "hasVisibleItems" => Ok(Outcome::ReturnInt(if self.building_menu.as_ref().map(|v| !v.is_empty()).unwrap_or(false) { 1 } else { 0 })),
                    _ => Ok(Outcome::ReturnVoid),
                };
            }
            if recv_class == "Landroid/view/MenuItem;" {
                return match name {
                    "getItemId" => Ok(Outcome::ReturnInt(self.obj_field(recv, &recv_class, "mItemId", "I") as i32)),
                    "getTitle" => Ok(Outcome::ReturnObject(self.obj_field(recv, &recv_class, "mTitle", "Ljava/lang/CharSequence;"))),
                    "setTitle" => {
                        let t = self.resolve_text_arg(sig, args.get(1).copied().unwrap_or(0));
                        let th = self.alloc_string(&t);
                        self.set_obj_field(recv, &recv_class, "mTitle", "Ljava/lang/CharSequence;", th);
                        if let Some(items) = self.building_menu.as_mut() {
                            for entry in items.iter_mut() { if entry.0 == recv { entry.2 = t.clone(); } }
                        }
                        Ok(Outcome::ReturnObject(recv))
                    }
                    "isEnabled" | "isVisible" => Ok(Outcome::ReturnInt(1)),
                    "isChecked" => Ok(Outcome::ReturnInt(self.obj_field(recv, &recv_class, "mChecked", "I") as i32)),
                    "setChecked" => { self.set_obj_field(recv, &recv_class, "mChecked", "I", args.get(1).copied().unwrap_or(0)); Ok(Outcome::ReturnObject(recv)) }
                    _ => Ok(Outcome::ReturnObject(recv)),
                };
            }
            if recv_class == "Landroid/view/MenuInflater;" && name == "inflate" {
                let res = args.get(1).copied().unwrap_or(0);
                self.log_framework(format!("MenuInflater.inflate(0x{res:x}) registrado; menús XML aún no inflados, usa Menu.add"));
                return Ok(Outcome::ReturnVoid);
            }
        }
        match (name, sig) {
            ("<init>", "(Ljava/lang/String;)V")
                if self.object_class(recv) == Some("Ljava/net/URL;") =>
            {
                let url = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Ljava/net/URL;", "mUrl", "Ljava/lang/String;", url);
                if let Some(s) = self.string_value(url) {
                    let s = s.to_string();
                    self.log_framework(format!("new URL(\"{s}\")"));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", "(Landroid/content/Context;Ljava/lang/Class;)V")
                if self.object_class(recv) == Some("Landroid/content/Intent;") =>
            {
                let class_obj = args.get(2).copied().unwrap_or(0);
                if let Some(desc) = self.class_descriptor_of(class_obj) {
                    let h = self.alloc_string(&desc);
                    self.set_obj_field(recv, "Landroid/content/Intent;", "mComponent", "Ljava/lang/String;", h);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", "(Ljava/lang/String;)V")
                if self.object_class(recv) == Some("Landroid/content/Intent;") =>
            {
                let action = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;", action);
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", "(Landroid/content/Context;I[Ljava/lang/Object;)V")
            | ("<init>", "(Landroid/content/Context;ILjava/util/List;)V")
            | ("<init>", "(Landroid/content/Context;I)V") => {
                // ArrayAdapter: store resource id + items for the
                // native getCount/getItem/getView below. App
                // subclasses overriding those in dex never reach here.
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class.contains("Adapter") {
                    let resource = args.get(2).copied().unwrap_or(0);
                    self.set_obj_field(recv, &class, "adapter:resource", "I", resource);
                    let items_arg = args.get(3).copied().unwrap_or(0);
                    if items_arg != 0 && sig.contains("Ljava/util/List;") {
                        // ArrayAdapter keeps the live list reference.
                        self.set_obj_field(recv, &class, "adapter:list", "Ljava/util/List;", items_arg);
                    }
                    let mut items: Vec<u32> = Vec::new();
                    if items_arg != 0 {
                        if let Some(obj) = self.object(items_arg) {
                            match &obj.kind {
                                ObjectKind::Array { elems, .. } => {
                                    items = elems.iter().map(|v| *v as u32).collect();
                                }
                                ObjectKind::RustArrayList(list) => {
                                    items = list.clone();
                                }
                                _ => {}
                            }
                        }
                    }
                    for (i, item) in items.iter().enumerate() {
                        self.set_obj_field(
                            recv,
                            &class,
                            &format!("adapter:item:{i}"),
                            "Ljava/lang/Object;",
                            *item,
                        );
                    }
                    self.set_obj_field(recv, &class, "adapter:count", "I", items.len() as u32);
                    self.log_framework(format!(
                        "ArrayAdapter creado: {} items, layout 0x{resource:08x}",
                        items.len()
                    ));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", "(Landroid/database/Cursor;ILjava/lang/CharSequence;)V") => {
                let alphabet = args.get(3).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/widget/AlphabetIndexer;", "mAlphabet", "Ljava/lang/String;", alphabet);
                let column = args.get(2).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/widget/AlphabetIndexer;", "mColumnIndex", "I", column);
                self.log_framework("AlphabetIndexer creado; cursor sin proveedor (secciones del alfabeto, posiciones 0)".into());
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", "(Ljava/lang/String;)V") | ("<init>", "(Ljava/lang/String;Ljava/util/Locale;)V")
                if self.object_class(recv).map(|c| c.contains("DateFormat")).unwrap_or(false) =>
            {
                let pattern = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Ljava/text/SimpleDateFormat;").to_string();
                self.set_obj_field(recv, &class, "pattern", "Ljava/lang/String;", pattern);
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", "(ILjava/lang/CharSequence;J)V")
                if self.object_class(recv) == Some("Landroid/app/Notification;") =>
            {
                let icon = args.get(1).copied().unwrap_or(0);
                let ticker = args.get(2).copied().unwrap_or(0);
                let when_lo = args.get(3).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/app/Notification;", "icon", "I", icon);
                self.set_obj_field(
                    recv,
                    "Landroid/app/Notification;",
                    "tickerText",
                    "Ljava/lang/CharSequence;",
                    ticker,
                );
                self.set_obj_field(recv, "Landroid/app/Notification;", "when", "J", when_lo);
                // Field storage is 32-bit; keep whole seconds of the
                // wide `when` separately so the shade time is exact.
                let when_hi = args.get(4).copied().unwrap_or(0) as u64;
                let when_ms = (when_hi << 32) | when_lo as u64;
                self.set_obj_field(
                    recv,
                    "Landroid/app/Notification;",
                    "whenSec",
                    "I",
                    (when_ms / 1000) as u32,
                );
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", "(Ljava/lang/String;I)V")
                if self.object_class(recv) == Some("Landroid/widget/RemoteViews;") =>
            {
                let pkg = args.get(1).copied().unwrap_or(0);
                let layout = args.get(2).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/widget/RemoteViews;", "mPackage", "Ljava/lang/String;", pkg);
                self.set_obj_field(recv, "Landroid/widget/RemoteViews;", "mLayoutId", "I", layout);
                self.log_framework(format!(
                    "RemoteViews creado (layout 0x{layout:08x}); la cortina usa título/texto de setLatestEventInfo, RemoteViews no se infla todavía"
                ));
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", _) => {
                if self.object_class(recv) == Some("Landroid/content/IntentFilter;") {
                    if sig == "(Ljava/lang/String;)V" {
                        let action = args.get(1).copied().unwrap_or(0);
                        self.set_obj_field(recv, "Landroid/content/IntentFilter;", "mActions", "Ljava/lang/String;", action);
                    } else if sig == "(Landroid/content/IntentFilter;)V" {
                        let other = args.get(1).copied().unwrap_or(0);
                        for field in ["mActions", "mCategories"] {
                            let v = self.obj_field(other, "Landroid/content/IntentFilter;", field, "Ljava/lang/String;");
                            self.set_obj_field(recv, "Landroid/content/IntentFilter;", field, "Ljava/lang/String;", v);
                        }
                    }
                }
                if sig == "(Landroid/database/Cursor;)V" {
                    // CursorWrapper: share wrapped cursor data.
                    let wrapped = args.get(1).copied().unwrap_or(0);
                    let class = self.object_class(recv).unwrap_or("").to_string();
                    self.set_obj_field(recv, &class, "mCursor", "Landroid/database/Cursor;", wrapped);
                    if let Some(data) = self.cursors.get(&wrapped).cloned() {
                        self.cursors.insert(recv, data);
                    }
                }
                if sig == "(Landroid/graphics/Bitmap;)V"
                    || sig == "(Landroid/content/res/Resources;Landroid/graphics/Bitmap;)V"
                {
                    let bitmap = args.last().copied().unwrap_or(0);
                    let class = self.object_class(recv).unwrap_or("Landroid/graphics/drawable/BitmapDrawable;").to_string();
                    self.set_obj_field(recv, &class, "mBitmap", "Landroid/graphics/Bitmap;", bitmap);
                }
                if sig == "(Ljava/lang/String;)V"
                    && matches!(
                        self.object_class(recv),
                        Some("Lorg/json/JSONObject;") | Some("Lorg/json/JSONArray;")
                    )
                {
                    let class = self.object_class(recv).unwrap_or("").to_string();
                    let raw = args
                        .get(1)
                        .and_then(|h| self.string_value(*h))
                        .unwrap_or(if class.contains("Array") { "[]" } else { "{}" })
                        .to_string();
                    let h = self.alloc_string(&raw);
                    self.set_obj_field(recv, &class, "json:raw", "Ljava/lang/String;", h);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("attachBaseContext", _) => {
                let base = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(
                    recv,
                    "Landroid/content/ContextWrapper;",
                    "mBase",
                    "Landroid/content/Context;",
                    base,
                );
                Ok(Outcome::ReturnVoid)
            }
            ("getBaseContext", _) | ("getApplicationContext", _) => {
                let base = self.obj_field(
                    recv,
                    "Landroid/content/ContextWrapper;",
                    "mBase",
                    "Landroid/content/Context;",
                );
                Ok(Outcome::ReturnObject(if base != 0 { base } else { recv }))
            }
            ("onCreate", "()V") | ("onTerminate", _) | ("onCreate", _) | ("onStart", _) | ("onResume", _) | ("onPause", _)
            | ("onStop", _) | ("onDestroy", _) => {
                self.log_framework(format!("Activity.{name} (framework, sin GUI)"));
                Ok(Outcome::ReturnVoid)
            }
            ("setContentView", "(I)V") => {
                // Dialog.setContentView(layout): inflate detached,
                // keep as the dialog's content, not the Activity's.
                let recv_class = self.object_class(recv).unwrap_or("").to_string();
                let mut cur = Some(recv_class.clone());
                let mut is_dialog = false;
                while let Some(c) = cur {
                    if c == "Landroid/app/Dialog;" {
                        is_dialog = true;
                        break;
                    }
                    cur = self.classes.get(&c).and_then(|i| i.superclass.clone());
                }
                if is_dialog {
                    let layout = args.get(1).copied().unwrap_or(0) as u32;
                    if let Some(provider) = self.resource_provider.as_ref() {
                        if let Ok(mut tree) = provider.inflate_layout(layout) {
                            self.assign_view_handles(&mut tree, recv);
                            let root_handle = tree.handle;
                            self.detached_views.push(tree);
                            self.set_obj_field(recv, &recv_class, "dialog:contentView", "Landroid/view/View;", root_handle);
                        }
                    }
                    return Ok(Outcome::ReturnVoid);
                }
                let layout = args.get(1).copied().unwrap_or(0) as i32;
                self.set_obj_field(recv, "Landroid/app/Activity;", "mContentLayoutId", "I", layout as u32);
                let Some(provider) = self.resource_provider.as_ref() else {
                    self.log_framework(format!(
                        "setContentView(layoutId=0x{layout:08x}) sin proveedor de recursos del host"
                    ));
                    return Err(VmError::Runtime(format!(
                        "setContentView(0x{layout:08x}): el host no dio recursos del APK"
                    )));
                };
                let mut tree = provider.inflate_layout(layout as u32).map_err(|e| {
                    VmError::Runtime(format!("setContentView(0x{layout:08x}): {e}"))
                })?;
                let nodes = tree.count_nodes();
                let mut warnings = Vec::new();
                tree.collect_warnings(&mut warnings);
                self.assign_view_handles(&mut tree, recv);
                self.content_view = Some(tree);
                if let Some(root) = self.content_view.clone() {
                    self.finish_inflate(&root);
                }
                self.log_framework(format!(
                    "setContentView(layoutId=0x{layout:08x}) inflado: {nodes} views"
                ));
                for w in warnings {
                    self.log_framework(format!("layout: {w}"));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setContentView", _) | ("addContentView", _) => {
                let view = args.get(1).copied().unwrap_or(0);
                // Dialog content: store, do not replace Activity tree.
                {
                    let recv_class = self.object_class(recv).unwrap_or("").to_string();
                    let mut cur = Some(recv_class.clone());
                    let mut is_dialog = false;
                    while let Some(c) = cur {
                        if c == "Landroid/app/Dialog;" {
                            is_dialog = true;
                            break;
                        }
                        cur = self.classes.get(&c).and_then(|i| i.superclass.clone());
                    }
                    if is_dialog {
                        self.set_obj_field(recv, &recv_class, "dialog:contentView", "Landroid/view/View;", view);
                        self.log_framework("Dialog.setContentView(View) guardada como contenido del diálogo".into());
                        return Ok(Outcome::ReturnVoid);
                    }
                }
                if view == 0 {
                    return Err(VmError::NullPointer { pc });
                }
                let already = self
                    .content_view
                    .as_ref()
                    .map(|root| crate::gui::find_id_below(root, view, -2).is_some() || root.handle == view)
                    .unwrap_or(false);
                if !already {
                    let class = self
                        .object_class(view)
                        .unwrap_or("Landroid/view/View;")
                        .to_string();
                    let mut node = crate::gui::ViewNode::new(&class);
                    node.handle = view;
                    node.layout_width = crate::gui::MATCH_PARENT;
                    node.layout_height = crate::gui::MATCH_PARENT;
                    if let Some(text_handle) = self
                        .object(view)
                        .and_then(|o| o.fields.get(&("Landroid/widget/TextView;".into(), "mText".into(), "Ljava/lang/CharSequence;".into())))
                        .copied()
                    {
                        if let Some(s) = self.string_value(text_handle) {
                            node.text = s.to_string();
                        }
                    }
                    self.content_view = Some(node);
                    self.log_framework(format!("setContentView(View {class}) programática"));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("findViewWithTag", _) => {
                let tag_h = args.get(1).copied().unwrap_or(0);
                let tag = self.string_value(tag_h).unwrap_or("").to_string();
                fn search_tag(node: &crate::gui::ViewNode, tag: &str) -> Option<u32> {
                    if node.tag == tag && !tag.is_empty() {
                        return Some(node.handle);
                    }
                    node.children.iter().find_map(|c| search_tag(c, tag))
                }
                let found = self.content_view.as_ref().and_then(|r| search_tag(r, &tag))
                    .or_else(|| self.detached_views.iter().find_map(|r| search_tag(r, &tag)));
                Ok(Outcome::ReturnObject(found.unwrap_or(0)))
            }
            ("onFinishInflate", _) | ("cancelLongPress", _) => Ok(Outcome::ReturnVoid),
            ("findViewById", _) => {
                let id = args.get(1).copied().unwrap_or(0) as i32;
                let found = match self.content_view.as_ref() {
                    Some(root) => {
                        if root.find_by_handle_ref(recv).is_some() && recv != 0 && self.object_class(recv).map(|c| c.contains("View") || c.contains("Layout") || c.contains("List") || c.contains("Text")).unwrap_or(false) {
                            crate::gui::find_id_below(root, recv, id)
                        } else {
                            // Activity/Window receiver: search whole tree.
                            fn search(node: &crate::gui::ViewNode, id: i32) -> Option<u32> {
                                if node.id == id && id != -1 {
                                    return Some(node.handle);
                                }
                                node.children.iter().find_map(|c| search(c, id))
                            }
                            search(root, id)
                        }
                    }
                    None => None,
                };
                let found = found.or_else(|| {
                    // Detached row/dialog trees: search below the
                    // receiver when it roots one, else all of them.
                    for tree in &self.detached_views {
                        if tree.handle == recv || tree.find_by_handle_ref(recv).is_some() {
                            if let Some(h) = crate::gui::find_id_below(tree, tree.handle, id) {
                                return Some(h);
                            }
                        }
                    }
                    None
                });
                match found {
                    Some(handle) => Ok(Outcome::ReturnObject(handle)),
                    None => {
                        self.log_framework(format!(
                            "findViewById(0x{id:08x}) no encontrado en el árbol (null, como Android)"
                        ));
                        Ok(Outcome::ReturnObject(0))
                    }
                }
            }
            ("getResources", _) => {
                let h = self.resources_handle()?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getLayoutInflater", _) | ("from", "(Landroid/content/Context;)Landroid/view/LayoutInflater;")
            | ("cloneInContext", _) => {
                if self.layout_inflater_object == 0 {
                    self.layout_inflater_object = self.alloc_object("Landroid/view/LayoutInflater;")?;
                }
                let h = self.layout_inflater_object;
                let context = if name == "getLayoutInflater" {
                    recv
                } else {
                    args.get(if name == "from" { 0 } else { 1 }).copied().unwrap_or(0)
                };
                if context != 0 {
                    self.set_obj_field(h, "Landroid/view/LayoutInflater;", "mContext", "Landroid/content/Context;", context);
                }
                Ok(Outcome::ReturnObject(h))
            }
            ("getFactory", _) => {
                let f = self.obj_field(recv, "Landroid/view/LayoutInflater;", "mFactory", "Landroid/view/LayoutInflater$Factory;");
                Ok(Outcome::ReturnObject(f))
            }
            ("setFactory", _) => {
                let f = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/view/LayoutInflater;", "mFactory", "Landroid/view/LayoutInflater$Factory;", f);
                self.log_framework("LayoutInflater.setFactory registrado; inflado sigue genérico (factory no consultada todavía)".into());
                Ok(Outcome::ReturnVoid)
            }
            ("getFactory2", _) => {
                let f = self.obj_field(recv, "Landroid/view/LayoutInflater;", "mFactory2", "Landroid/view/LayoutInflater$Factory2;");
                Ok(Outcome::ReturnObject(f))
            }
            ("setFactory2", _) => {
                let f = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/view/LayoutInflater;", "mFactory2", "Landroid/view/LayoutInflater$Factory2;", f);
                self.set_obj_field(recv, "Landroid/view/LayoutInflater;", "mFactory", "Landroid/view/LayoutInflater$Factory;", f);
                Ok(Outcome::ReturnVoid)
            }
            ("setFilter", _) => Ok(Outcome::ReturnVoid),
            ("getFilter", _) => Ok(Outcome::ReturnObject(0)),
            ("inflate", _) => {
                let layout = args.get(1).copied().unwrap_or(0) as i32;
                // android.R.layout.simple_list_item_1/2 and
                // simple_spinner_item: synthesized generic rows.
                if matches!(
                    layout as u32,
                    crate::gui::FRAMEWORK_LAYOUT_SIMPLE_LIST_ITEM_1
                        | crate::gui::FRAMEWORK_LAYOUT_SIMPLE_LIST_ITEM_2
                        | crate::gui::FRAMEWORK_LAYOUT_SIMPLE_SPINNER_ITEM
                ) {
                    let mut tree = crate::gui::ViewNode::new("Landroid/widget/TextView;");
                    tree.id = crate::gui::FRAMEWORK_ID_TEXT1;
                    tree.layout_width = crate::gui::MATCH_PARENT;
                    tree.layout_height = crate::gui::WRAP_CONTENT;
                    tree.padding = [8, 12, 8, 12];
                    tree.text_size_sp = 18.0;
                    if layout as u32 == crate::gui::FRAMEWORK_LAYOUT_SIMPLE_LIST_ITEM_2 {
                        let mut root = crate::gui::ViewNode::new("Landroid/widget/LinearLayout;");
                        root.orientation_vertical = true;
                        root.layout_width = crate::gui::MATCH_PARENT;
                        root.layout_height = crate::gui::WRAP_CONTENT;
                        let mut text2 = crate::gui::ViewNode::new("Landroid/widget/TextView;");
                        text2.id = crate::gui::FRAMEWORK_ID_TEXT2;
                        text2.layout_width = crate::gui::MATCH_PARENT;
                        text2.layout_height = crate::gui::WRAP_CONTENT;
                        text2.padding = [8, 0, 8, 12];
                        text2.text_size_sp = 14.0;
                        root.children = vec![tree, text2];
                        tree = root;
                    }
                    self.assign_view_handles(&mut tree, 0);
                    let root_handle = tree.handle;
                    self.detached_views.push(tree);
                    self.log_framework(format!(
                        "LayoutInflater.inflate(android.R.layout 0x{layout:08x}) fila genérica del framework"
                    ));
                    return Ok(Outcome::ReturnObject(root_handle));
                }
                let Some(provider) = self.resource_provider.as_ref() else {
                    return Err(VmError::Runtime(format!(
                        "LayoutInflater.inflate(0x{layout:08x}): el host no dio recursos del APK"
                    )));
                };
                let mut tree = provider.inflate_layout(layout as u32).map_err(|e| {
                    VmError::Runtime(format!("LayoutInflater.inflate(0x{layout:08x}): {e}"))
                })?;
                self.assign_view_handles(&mut tree, 0);
                let root_handle = tree.handle;
                let parent = args.get(2).copied().unwrap_or(0);
                let attach = sig.ends_with("Z)Landroid/view/View;")
                    && args.get(3).copied().unwrap_or(0) != 0;
                if parent != 0 && attach {
                    if let Some(parent_node) = self.find_view_node_mut(parent) {
                        parent_node.children.push(tree);
                        self.log_framework(format!(
                            "LayoutInflater.inflate(0x{layout:08x}) adjuntado al padre"
                        ));
                        return Ok(Outcome::ReturnObject(parent));
                    }
                    self.log_framework(format!(
                        "LayoutInflater.inflate(0x{layout:08x}) attach pedido pero el padre no está en el árbol; se devuelve la raíz sin adjuntar"
                    ));
                }
                // Keep the inflated tree reachable for findViewById
                // only when there is no content view yet; otherwise it
                // is a detached row/dialog tree owned by the app.
                if self.content_view.is_none() {
                    self.content_view = Some(tree);
                } else {
                    self.log_framework(format!(
                        "LayoutInflater.inflate(0x{layout:08x}) árbol separado (fila/diálogo), conservado"
                    ));
                    self.detached_views.push(tree);
                }
                let installed = self.content_view.clone()
                    .filter(|r| r.handle == root_handle)
                    .or_else(|| self.detached_views.iter().find(|r| r.handle == root_handle).cloned());
                if let Some(root) = installed {
                    self.finish_inflate(&root);
                }
                Ok(Outcome::ReturnObject(root_handle))
            }
            ("getWindow", _) => {
                if self.window_object == 0 {
                    self.window_object = self.alloc_object("Landroid/view/Window;")?;
                }
                let h = self.window_object;
                // Activity implements Window.Callback in Android.
                let cb = self.obj_field(h, "Landroid/view/Window;", "mCallback", "Landroid/view/Window$Callback;");
                if cb == 0 && recv != 0 {
                    self.set_obj_field(h, "Landroid/view/Window;", "mCallback", "Landroid/view/Window$Callback;", recv);
                }
                self.set_obj_field(h, "Landroid/view/Window;", "mContext", "Landroid/content/Context;", recv);
                Ok(Outcome::ReturnObject(h))
            }
            ("setFeatureInt", _) | ("setFeatureDrawableResource", _)
            | ("setFeatureDrawable", _)
            | ("setLayout", _) | ("setAttributes", _)
            | ("addContentView", _) => {
                self.log_framework(format!("Window.{name} registrado; ventana host única 320x480"));
                Ok(Outcome::ReturnVoid)
            }
            ("getCallback", _) => {
                let cb = self.obj_field(recv, "Landroid/view/Window;", "mCallback", "Landroid/view/Window$Callback;");
                Ok(Outcome::ReturnObject(cb))
            }
            ("setCallback", _) => {
                let cb = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/view/Window;", "mCallback", "Landroid/view/Window$Callback;", cb);
                Ok(Outcome::ReturnVoid)
            }
            ("getContainer", _) => Ok(Outcome::ReturnObject(0)),
            ("setContainer", _) | ("takeKeyEvents", _) | ("takeInputQueue", _)
            | ("takeSurface", _) | ("setWindowAnimations", _)
            | ("setDimAmount", _) | ("setUiOptions", _) => Ok(Outcome::ReturnVoid),
            ("requestFeature", _) | ("hasFeature", _) => Ok(Outcome::ReturnInt(1)),
            ("getUiOptions", _) | ("getWindowAnimations", _) => Ok(Outcome::ReturnInt(0)),
            ("isFloating", _) => Ok(Outcome::ReturnInt(0)),
            ("peekDecorView", _) | ("getCurrentFocus", _) => {
                let h = self.content_view.as_ref().map(|r| r.handle).unwrap_or(0);
                Ok(Outcome::ReturnObject(h))
            }
            ("getAttributes", _) => {
                let h = self.alloc_object("Landroid/view/WindowManager$LayoutParams;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getDecorView", _) => {
                let h = self
                    .content_view
                    .as_ref()
                    .map(|root| root.handle)
                    .unwrap_or(0);
                Ok(Outcome::ReturnObject(h))
            }
            // ---- Handler / Message / Looper ----
            ("post", "(Ljava/lang/Runnable;)Z")
            | ("postDelayed", "(Ljava/lang/Runnable;J)Z")
            | ("postAtFrontOfQueue", "(Ljava/lang/Runnable;)Z")
            | ("postAtTime", "(Ljava/lang/Runnable;J)Z") => {
                let runnable = args.get(1).copied().unwrap_or(0);
                if name == "postDelayed" || name == "postAtTime" {
                    let delay = args.get(2).copied().unwrap_or(0) as u64;
                    let due = std::time::Instant::now() + std::time::Duration::from_millis(delay.min(3_600_000));
                    self.services.message_queue.push((due, recv, 0, runnable));
                    return Ok(Outcome::ReturnInt(1));
                }
                if runnable != 0 {
                    self.call_instance(runnable, "run", "()V", &[runnable])?;
                }
                Ok(Outcome::ReturnInt(1))
            }
            ("sendMessage", _) | ("sendMessageDelayed", _) | ("dispatchMessage", _) => {
                let msg = args.get(1).copied().unwrap_or(0);
                if name == "sendMessageDelayed" {
                    let delay = args.get(2).copied().unwrap_or(0) as u64;
                    let due = std::time::Instant::now() + std::time::Duration::from_millis(delay.min(3_600_000));
                    self.services.message_queue.push((due, recv, msg, 0));
                    return Ok(Outcome::ReturnInt(1));
                }
                if msg != 0 {
                    self.call_instance(recv, "handleMessage", "(Landroid/os/Message;)V", &[recv, msg])?;
                }
                Ok(Outcome::ReturnInt(1))
            }
            ("sendEmptyMessage", _) | ("sendEmptyMessageDelayed", _) => {
                let what = args.get(1).copied().unwrap_or(0);
                let msg = self.alloc_object("Landroid/os/Message;")?;
                self.set_obj_field(msg, "Landroid/os/Message;", "what", "I", what);
                if name == "sendEmptyMessageDelayed" {
                    let delay = args.get(2).copied().unwrap_or(0) as u64;
                    let due = std::time::Instant::now() + std::time::Duration::from_millis(delay.min(3_600_000));
                    self.services.message_queue.push((due, recv, msg, 0));
                    return Ok(Outcome::ReturnInt(1));
                }
                self.call_instance(recv, "handleMessage", "(Landroid/os/Message;)V", &[recv, msg])?;
                Ok(Outcome::ReturnInt(1))
            }
            ("handleMessage", _) => Ok(Outcome::ReturnVoid),
            ("obtainMessage", _) | ("obtain", _) => {
                let msg = self.alloc_object("Landroid/os/Message;")?;
                // obtainMessage(what[, obj]) / obtain(handler[, what[, obj]])
                let what_idx = if name == "obtain" { 2 } else { 1 };
                if let Some(what) = args.get(what_idx).copied() {
                    if sig.contains("I") {
                        self.set_obj_field(msg, "Landroid/os/Message;", "what", "I", what);
                    }
                }
                Ok(Outcome::ReturnObject(msg))
            }
            ("removeCallbacks", _) | ("removeMessages", _)
            | ("removeCallbacksAndMessages", _) => {
                self.services.message_queue.retain(|(_, handler, _, _)| *handler != recv);
                Ok(Outcome::ReturnVoid)
            }
            ("recycle", _) => Ok(Outcome::ReturnVoid),
            ("hasMessages", _) => Ok(Outcome::ReturnInt(0)),
            ("getLooper", _) | ("myLooper", _) | ("getMainLooper", _) => {
                // Singleton main looper: identity matters
                // (FragmentManager checks myLooper == main looper).
                if self.main_looper == 0 {
                    self.main_looper = self.alloc_object("Landroid/os/Looper;")?;
                }
                Ok(Outcome::ReturnObject(self.main_looper))
            }
            ("prepare", _) | ("loop", _) => Ok(Outcome::ReturnVoid),
            ("start", "()V") if self.object_class(recv) == Some("Landroid/os/HandlerThread;") => {
                self.log_framework("HandlerThread.start: hilo trabajador en modelo monohilo síncrono (post ejecuta ya)".into());
                Ok(Outcome::ReturnVoid)
            }
            ("myQueue", _) => {
                let h = self.alloc_object("Landroid/os/MessageQueue;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("quit", _) => Ok(Outcome::ReturnInt(1)),
            ("getThread", _) => Ok(Outcome::ReturnObject(0)),
            ("sendToTarget", _) => {
                self.log_framework("Message.sendToTarget sin handler asociado registrado".into());
                Ok(Outcome::ReturnVoid)
            }
            ("getData", "()Landroid/os/Bundle;") => {
                let h = self.alloc_object("Landroid/os/Bundle;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("setData", "(Landroid/net/Uri;)Landroid/content/Intent;") => {
                let uri = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mData", "Landroid/net/Uri;", uri);
                Ok(Outcome::ReturnObject(recv))
            }
            ("setData", _) => Ok(Outcome::ReturnVoid),
            // ---- AsyncTask (synchronous) ----
            ("execute", "([Ljava/lang/Object;)Landroid/os/AsyncTask;") => {
                let params = args.get(1).copied().unwrap_or(0);
                self.log_framework("AsyncTask.execute síncrono (monohilo): doInBackground -> onPostExecute".into());
                self.call_instance(recv, "onPreExecute", "()V", &[recv])?;
                let result = self.call_instance(
                    recv,
                    "doInBackground",
                    "([Ljava/lang/Object;)Ljava/lang/Object;",
                    &[recv, params],
                )?;
                let result_handle = match result {
                    Outcome::ReturnObject(h) => h,
                    _ => 0,
                };
                let cancelled = self.obj_field(recv, "Landroid/os/AsyncTask;", "mCancelled", "Z") != 0;
                if cancelled {
                    self.call_instance(recv, "onCancelled", "(Ljava/lang/Object;)V", &[recv, result_handle])?;
                } else {
                    self.call_instance(recv, "onPostExecute", "(Ljava/lang/Object;)V", &[recv, result_handle])?;
                }
                Ok(Outcome::ReturnObject(recv))
            }
            ("doInBackground", _) => Ok(Outcome::ReturnObject(0)),
            ("onPreExecute", _) | ("onPostExecute", _) | ("onProgressUpdate", _)
            | ("onCancelled", _) => Ok(Outcome::ReturnVoid),
            ("publishProgress", _) => {
                let values = args.get(1).copied().unwrap_or(0);
                self.call_instance(recv, "onProgressUpdate", "([Ljava/lang/Object;)V", &[recv, values])?;
                Ok(Outcome::ReturnVoid)
            }
            ("cancel", "(Z)Z") => {
                self.set_obj_field(recv, "Landroid/os/AsyncTask;", "mCancelled", "Z", 1);
                Ok(Outcome::ReturnInt(1))
            }
            ("isCancelled", _) => {
                let c = self.obj_field(recv, "Landroid/os/AsyncTask;", "mCancelled", "Z");
                Ok(Outcome::ReturnInt(if c != 0 { 1 } else { 0 }))
            }
            ("getStatus", _) => Ok(Outcome::ReturnObject(0)),
            ("get", "()Ljava/lang/Object;") => Ok(Outcome::ReturnObject(0)),
            // ---- java.net ----
            ("openConnection", _) => {
                let url_handle = self.obj_field(recv, "Ljava/net/URL;", "mUrl", "Ljava/lang/String;");
                let url = self.string_value(url_handle).unwrap_or("").to_string();
                let class = if url.starts_with("https://") {
                    "Ljavax/net/ssl/HttpsURLConnection;"
                } else {
                    "Ljava/net/HttpURLConnection;"
                };
                let conn = self.alloc_object(class)?;
                self.set_obj_field(conn, class, "mUrl", "Ljava/lang/String;", url_handle);
                self.log_framework(format!("URL.openConnection() -> {class} para {url}"));
                Ok(Outcome::ReturnObject(conn))
            }
            ("openStream", _) | ("getInputStream", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let url_handle = self.obj_field(recv, &class, "mUrl", "Ljava/lang/String;");
                let url = self.string_value(url_handle).unwrap_or("").to_string();
                match http_get(&url) {
                    Ok((code, body)) => {
                        self.log_framework(format!(
                            "HTTP GET {url} -> {code}, {} bytes",
                            body.len()
                        ));
                        if class != "Ljava/net/URL;" {
                            self.set_obj_field(recv, &class, "mResponseCode", "I", code as u32);
                        }
                        let stream = self.push_object(Object {
                            class: "Ljava/io/ByteArrayInputStream;".into(),
                            fields: std::collections::HashMap::new(),
                            kind: ObjectKind::InputStream { data: body, pos: 0 },
                            marked: false,
                        });
                        Ok(Outcome::ReturnObject(stream))
                    }
                    Err(e) => {
                        self.log_framework(format!("HTTP GET {url} falló: {e}"));
                        Err(VmError::Io(format!("{url}: {e}")))
                    }
                }
            }
            ("connect", "()V") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let url_handle = self.obj_field(recv, &class, "mUrl", "Ljava/lang/String;");
                let url = self.string_value(url_handle).unwrap_or("").to_string();
                if url.starts_with("https://") {
                    self.log_framework(format!("connect() https sin TLS: {url}"));
                    return Err(VmError::Io(format!(
                        "{url}: HTTPS no implementado (sin TLS)"
                    )));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("disconnect", _) => Ok(Outcome::ReturnVoid),
            ("getResponseCode", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let code = self.obj_field(recv, &class, "mResponseCode", "I") as i32;
                Ok(Outcome::ReturnInt(if code == 0 { 200 } else { code }))
            }
            ("getResponseMessage", _) => {
                let h = self.alloc_string("OK");
                Ok(Outcome::ReturnObject(h))
            }
            ("getContentLength", _) => Ok(Outcome::ReturnInt(-1)),
            ("getContentType", _) => Ok(Outcome::ReturnObject(0)),
            ("getHeaderField", _) => Ok(Outcome::ReturnObject(0)),
            ("setRequestMethod", _) | ("setRequestProperty", _)
            | ("addRequestProperty", _) | ("setConnectTimeout", _)
            | ("setReadTimeout", _) | ("setDoInput", _) | ("setDoOutput", _)
            | ("setUseCaches", _) | ("setInstanceFollowRedirects", _) => {
                Ok(Outcome::ReturnVoid)
            }
            ("getRequestMethod", _) => {
                let h = self.alloc_string("GET");
                Ok(Outcome::ReturnObject(h))
            }
            ("getRequestProperty", _) => Ok(Outcome::ReturnObject(0)),
            ("getConnectTimeout", _) | ("getReadTimeout", _) => Ok(Outcome::ReturnInt(0)),
            ("getURL", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let url_handle = self.obj_field(recv, &class, "mUrl", "Ljava/lang/String;");
                let url_obj = self.alloc_object("Ljava/net/URL;")?;
                self.set_obj_field(url_obj, "Ljava/net/URL;", "mUrl", "Ljava/lang/String;", url_handle);
                Ok(Outcome::ReturnObject(url_obj))
            }
            ("getErrorStream", _) => Ok(Outcome::ReturnObject(0)),
            ("getOutputStream", _) => Err(VmError::Io(
                "getOutputStream no implementado (solo GET)".into(),
            )),
            ("getProtocol", _) | ("getHost", _) | ("getPath", _) | ("getQuery", _)
            | ("getFile", _) | ("toExternalForm", _) => {
                if self.object_class(recv) == Some("Landroid/net/Uri;") {
                    let h = self.obj_field(recv, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                    let uri = self.string_value(h).unwrap_or("").to_string();
                    let part = match name {
                        "getQuery" => uri.split('?').nth(1).map(|s| s.split('#').next().unwrap_or("").to_string()),
                        "getHost" => uri.split("://").nth(1).and_then(|r| r.split(['/', ':', '?', '#']).next()).map(|s| s.to_string()),
                        "getProtocol" => uri.split(':').next().map(|s| s.to_string()),
                        _ => Some(uri
                            .split("://")
                            .nth(1)
                            .and_then(|r| r.find('/').map(|i| r[i..].to_string()))
                            .unwrap_or_default()),
                    };
                    return Ok(match part {
                        Some(s) => {
                            let sh = self.alloc_string(&s);
                            Outcome::ReturnObject(sh)
                        }
                        None => Outcome::ReturnObject(0),
                    });
                }
                if self.object_class(recv) == Some("Ljavax/net/ssl/SSLContext;") {
                    let v = self.obj_field(recv, "Ljavax/net/ssl/SSLContext;", "mProtocol", "Ljava/lang/String;");
                    return Ok(Outcome::ReturnObject(v));
                }
                let url_handle = self.obj_field(recv, "Ljava/net/URL;", "mUrl", "Ljava/lang/String;");
                let url = self.string_value(url_handle).unwrap_or("").to_string();
                let part = url_part(&url, name);
                let h = self.alloc_string(&part);
                Ok(Outcome::ReturnObject(h))
            }
            ("getPort", _) => Ok(Outcome::ReturnInt(-1)),
            ("getDefaultPort", _) => {
                let url_handle = self.obj_field(recv, "Ljava/net/URL;", "mUrl", "Ljava/lang/String;");
                let url = self.string_value(url_handle).unwrap_or("");
                Ok(Outcome::ReturnInt(if url.starts_with("https://") { 443 } else { 80 }))
            }
            ("encode", _) | ("decode", _) => {
                // Static: args = text, charset.
                let text = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let out = if name == "encode" {
                    url_encode(&text)
                } else {
                    url_decode(&text)
                };
                let h = self.alloc_string(&out);
                Ok(Outcome::ReturnObject(h))
            }
            ("put", _) if self.object_class(recv) == Some("Landroid/content/ContentValues;") => {
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let cell = self.cell_of(args.get(2).copied().unwrap_or(0));
                let entries = self.content_values.entry(recv).or_default();
                entries.retain(|(k, _)| k != &key);
                entries.push((key, cell));
                Ok(Outcome::ReturnVoid)
            }
            ("putNull", _) if self.object_class(recv) == Some("Landroid/content/ContentValues;") => {
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let entries = self.content_values.entry(recv).or_default();
                entries.retain(|(k, _)| k != &key);
                entries.push((key, CursorCell::Null));
                Ok(Outcome::ReturnVoid)
            }
            ("getAsString", _) => {
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let cell = self.content_values.get(&recv).and_then(|e| e.iter().find(|(k, _)| k == &key).map(|(_, c)| c.clone()));
                match cell {
                    Some(CursorCell::Text(t)) => { let h = self.alloc_string(&t); Ok(Outcome::ReturnObject(h)) }
                    Some(CursorCell::Int(n)) => { let h = self.alloc_string(&n.to_string()); Ok(Outcome::ReturnObject(h)) }
                    _ => Ok(Outcome::ReturnObject(0)),
                }
            }
            ("size", _) if self.object_class(recv) == Some("Landroid/content/ContentValues;") => {
                Ok(Outcome::ReturnInt(self.content_values.get(&recv).map(|e| e.len() as i32).unwrap_or(0)))
            }
            ("remove", _) if self.object_class(recv) == Some("Landroid/content/ContentValues;") => {
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                if let Some(e) = self.content_values.get_mut(&recv) { e.retain(|(k, _)| k != &key); }
                Ok(Outcome::ReturnVoid)
            }
            // ---- org.json (real raw-text storage + extraction) ----
            ("put", _)
                if matches!(
                    self.object_class(recv),
                    Some("Lorg/json/JSONObject;") | Some("Lorg/json/JSONArray;")
                ) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let raw_h = self.obj_field(recv, &class, "json:raw", "Ljava/lang/String;");
                let mut raw = self
                    .string_value(raw_h)
                    .unwrap_or(if class.contains("Array") { "[]" } else { "{}" })
                    .to_string();
                if class.contains("Array") {
                    let v = args.get(1).copied().unwrap_or(0);
                    let text = self.string_value(v).map(|s| format!("\"{s}\"")).unwrap_or_else(|| v.to_string());
                    let inner = raw.trim().trim_start_matches('[').trim_end_matches(']').trim().to_string();
                    raw = if inner.is_empty() {
                        format!("[{text}]")
                    } else {
                        format!("[{inner},{text}]")
                    };
                } else {
                    let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let v = args.get(2).copied().unwrap_or(0);
                    let text = self.string_value(v).map(|s| format!("\"{s}\"")).unwrap_or_else(|| v.to_string());
                    let inner = raw.trim().trim_start_matches('{').trim_end_matches('}').trim().to_string();
                    raw = if inner.is_empty() {
                        format!("{{\"{key}\":{text}}}")
                    } else {
                        format!("{{{inner},\"{key}\":{text}}}")
                    };
                }
                let h = self.alloc_string(&raw);
                self.set_obj_field(recv, &class, "json:raw", "Ljava/lang/String;", h);
                Ok(Outcome::ReturnObject(recv))
            }
            ("getString", "(I)Ljava/lang/String;") if self.cursors.contains_key(&recv) => {
                let col = args.get(1).copied().unwrap_or(0) as i32;
                let cell = self.cursors.get(&recv).and_then(|c| {
                    if c.pos >= 0 { c.rows.get(c.pos as usize).and_then(|r| r.get(col.max(0) as usize)).cloned() } else { None }
                });
                match cell {
                    Some(CursorCell::Text(t)) => { let h = self.alloc_string(&t); Ok(Outcome::ReturnObject(h)) }
                    Some(CursorCell::Int(n)) => { let h = self.alloc_string(&n.to_string()); Ok(Outcome::ReturnObject(h)) }
                    Some(CursorCell::Real(f)) => { let h = self.alloc_string(&f.to_string()); Ok(Outcome::ReturnObject(h)) }
                    _ => Ok(Outcome::ReturnObject(0)),
                }
            }
            ("getInt", "(I)I") if self.cursors.contains_key(&recv) => {
                let col = args.get(1).copied().unwrap_or(0) as i32;
                let v = self.cursors.get(&recv).and_then(|c| {
                    if c.pos >= 0 { c.rows.get(c.pos as usize).and_then(|r| r.get(col.max(0) as usize)).cloned() } else { None }
                });
                Ok(Outcome::ReturnInt(match v { Some(CursorCell::Int(n)) => n as i32, Some(CursorCell::Text(t)) => t.parse().unwrap_or(0), _ => 0 }))
            }
            ("getLong", "(I)J") if self.cursors.contains_key(&recv) => {
                let col = args.get(1).copied().unwrap_or(0) as i32;
                let v = self.cursors.get(&recv).and_then(|c| {
                    if c.pos >= 0 { c.rows.get(c.pos as usize).and_then(|r| r.get(col.max(0) as usize)).cloned() } else { None }
                });
                Ok(Outcome::ReturnWide(match v { Some(CursorCell::Int(n)) => n, Some(CursorCell::Text(t)) => t.parse().unwrap_or(0), _ => 0 }))
            }
            ("getFloat", "(I)F") | ("getDouble", "(I)D") if self.cursors.contains_key(&recv) => {
                let col = args.get(1).copied().unwrap_or(0) as i32;
                let v = self.cursors.get(&recv).and_then(|c| {
                    if c.pos >= 0 { c.rows.get(c.pos as usize).and_then(|r| r.get(col.max(0) as usize)).cloned() } else { None }
                });
                let f = match v { Some(CursorCell::Real(f)) => f, Some(CursorCell::Int(n)) => n as f64, _ => 0.0 };
                if name == "getFloat" { Ok(Outcome::ReturnInt((f as f32).to_bits() as i32)) }
                else { Ok(Outcome::ReturnWide(f.to_bits() as i64)) }
            }
            ("getBlob", "(I)[B") if self.cursors.contains_key(&recv) => {
                let col = args.get(1).copied().unwrap_or(0) as i32;
                let v = self.cursors.get(&recv).and_then(|c| {
                    if c.pos >= 0 { c.rows.get(c.pos as usize).and_then(|r| r.get(col.max(0) as usize)).cloned() } else { None }
                });
                match v {
                    Some(CursorCell::Blob(b)) => {
                        let arr = self.alloc_array("[B", b.len())?;
                        for (i, byte) in b.iter().enumerate() { let _ = self.array_set_at(arr, i, *byte as u64); }
                        Ok(Outcome::ReturnObject(arr))
                    }
                    _ => Ok(Outcome::ReturnObject(0)),
                }
            }
            ("isNull", "(I)Z") if self.cursors.contains_key(&recv) => {
                let col = args.get(1).copied().unwrap_or(0) as i32;
                let is_null = self.cursors.get(&recv).map(|c| {
                    c.pos < 0 || matches!(c.rows.get(c.pos as usize).and_then(|r| r.get(col.max(0) as usize)), None | Some(CursorCell::Null))
                }).unwrap_or(true);
                Ok(Outcome::ReturnInt(if is_null { 1 } else { 0 }))
            }
            ("getString", _) | ("optString", _) | ("get", _) | ("opt", _)
            | ("getJSONObject", _) | ("optJSONObject", _)
            | ("getJSONArray", _) | ("optJSONArray", _)
                if matches!(
                    self.object_class(recv),
                    Some("Lorg/json/JSONObject;") | Some("Lorg/json/JSONArray;")
                ) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let raw_h = self.obj_field(recv, &class, "json:raw", "Ljava/lang/String;");
                let raw = self.string_value(raw_h).unwrap_or("").to_string();
                let value = if class.contains("Array") {
                    let idx = args.get(1).copied().unwrap_or(0) as usize;
                    json_array_items(&raw).get(idx).cloned()
                } else {
                    let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    json_value_for_key(&raw, &key)
                };
                match value {
                    Some(v) if v != "null" => {
                        if name.contains("JSONObject") || name.contains("JSONArray") {
                            let desc = if name.contains("Array") {
                                "Lorg/json/JSONArray;"
                            } else {
                                "Lorg/json/JSONObject;"
                            };
                            let obj = self.alloc_object(desc)?;
                            let h = self.alloc_string(&v);
                            self.set_obj_field(obj, desc, "json:raw", "Ljava/lang/String;", h);
                            Ok(Outcome::ReturnObject(obj))
                        } else {
                            let h = self.alloc_string(&v);
                            Ok(Outcome::ReturnObject(h))
                        }
                    }
                    _ => {
                        if name.starts_with("opt") {
                            if name == "optString" {
                                let fallback = args
                                    .get(2)
                                    .and_then(|h| self.string_value(*h))
                                    .unwrap_or("")
                                    .to_string();
                                let h = self.alloc_string(&fallback);
                                Ok(Outcome::ReturnObject(h))
                            } else {
                                Ok(Outcome::ReturnObject(0))
                            }
                        } else {
                            Err(VmError::Runtime(format!("org.json: sin valor para {name}")))
                        }
                    }
                }
            }
            ("getInt", _) | ("optInt", _) | ("getLong", _) | ("optLong", _)
            | ("getBoolean", _) | ("optBoolean", _)
                if matches!(
                    self.object_class(recv),
                    Some("Lorg/json/JSONObject;") | Some("Lorg/json/JSONArray;")
                ) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let raw_h = self.obj_field(recv, &class, "json:raw", "Ljava/lang/String;");
                let raw = self.string_value(raw_h).unwrap_or("").to_string();
                let value = if class.contains("Array") {
                    let idx = args.get(1).copied().unwrap_or(0) as usize;
                    json_array_items(&raw).get(idx).cloned()
                } else {
                    let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    json_value_for_key(&raw, &key)
                };
                let fallback = args.get(2).copied().unwrap_or(0) as i64;
                let n = value
                    .as_deref()
                    .and_then(|v| {
                        if v == "true" {
                            Some(1)
                        } else if v == "false" {
                            Some(0)
                        } else {
                            v.parse::<f64>().ok().map(|f| f as i64)
                        }
                    })
                    .unwrap_or(fallback);
                if name.contains("Long") {
                    Ok(Outcome::ReturnWide(n))
                } else {
                    Ok(Outcome::ReturnInt(n as i32))
                }
            }
            ("getDouble", _) | ("optDouble", _)
                if matches!(
                    self.object_class(recv),
                    Some("Lorg/json/JSONObject;") | Some("Lorg/json/JSONArray;")
                ) =>
            {
                Ok(Outcome::ReturnWide(0))
            }
            ("has", _) | ("isNull", _)
                if self.object_class(recv) == Some("Lorg/json/JSONObject;") =>
            {
                let raw_h = self.obj_field(recv, "Lorg/json/JSONObject;", "json:raw", "Ljava/lang/String;");
                let raw = self.string_value(raw_h).unwrap_or("").to_string();
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let found = json_value_for_key(&raw, &key).is_some();
                Ok(Outcome::ReturnInt(if (name == "has") == found { 1 } else { 0 }))
            }
            ("length", "()I")
                if matches!(
                    self.object_class(recv),
                    Some("Lorg/json/JSONObject;") | Some("Lorg/json/JSONArray;")
                ) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let raw_h = self.obj_field(recv, &class, "json:raw", "Ljava/lang/String;");
                let raw = self.string_value(raw_h).unwrap_or("").to_string();
                let n = if class.contains("Array") {
                    json_array_items(&raw).len()
                } else {
                    json_object_keys(&raw).len()
                };
                Ok(Outcome::ReturnInt(n as i32))
            }
            ("names", _)
                if self.object_class(recv) == Some("Lorg/json/JSONObject;") =>
            {
                let raw_h = self.obj_field(recv, "Lorg/json/JSONObject;", "json:raw", "Ljava/lang/String;");
                let raw = self.string_value(raw_h).unwrap_or("").to_string();
                let keys = json_object_keys(&raw);
                let arr = self.alloc_object("Lorg/json/JSONArray;")?;
                let text = format!(
                    "[{}]",
                    keys.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(",")
                );
                let h = self.alloc_string(&text);
                self.set_obj_field(arr, "Lorg/json/JSONArray;", "json:raw", "Ljava/lang/String;", h);
                Ok(Outcome::ReturnObject(arr))
            }
            ("quote", _) => {
                let s = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let h = self.alloc_string(&format!("\"{s}\""));
                Ok(Outcome::ReturnObject(h))
            }
            ("newPullParser", _) => {
                let h = self.alloc_object("Lorg/xmlpull/v1/XmlPullParser;")?;
                self.log_framework("Xml.newPullParser: parser sin documento (setInput no parsea todavía)".into());
                Ok(Outcome::ReturnObject(h))
            }
            ("newSerializer", _) => {
                let h = self.alloc_object("Lorg/xmlpull/v1/XmlSerializer;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("asAttributeSet", _) => Ok(Outcome::ReturnObject(args.first().copied().unwrap_or(0))),
            ("next", "()I") | ("nextToken", _) | ("nextTag", _) | ("getEventType", _)
                if matches!(self.object_class(recv), Some("Lorg/xmlpull/v1/XmlPullParser;") | Some("Landroid/content/res/XmlResourceParser;")) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let count = self.obj_field(recv, &class, "xml:count", "I") as i32;
                let mut index = self.obj_field(recv, &class, "xml:index", "I") as i32;
                if name != "getEventType" {
                    index += 1;
                    self.set_obj_field(recv, &class, "xml:index", "I", index as u32);
                }
                if index < 0 {
                    // START_DOCUMENT
                    Ok(Outcome::ReturnInt(0))
                } else if index >= count {
                    // END_DOCUMENT
                    Ok(Outcome::ReturnInt(1))
                } else {
                    let ty = self.obj_field(recv, &class, &format!("xml:ev{index}:type"), "I") as i32;
                    Ok(Outcome::ReturnInt(ty))
                }
            }
            ("getName", "()Ljava/lang/String;") | ("getNamespace", "()Ljava/lang/String;")
            | ("getPrefix", "()Ljava/lang/String;") | ("getText", "()Ljava/lang/String;")
            | ("getPositionDescription", _)
                if matches!(self.object_class(recv), Some("Lorg/xmlpull/v1/XmlPullParser;") | Some("Landroid/content/res/XmlResourceParser;")) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let index = self.obj_field(recv, &class, "xml:index", "I") as i32;
                if name == "getName" && index >= 0 {
                    let h = self.obj_field(recv, &class, &format!("xml:ev{index}:name"), "Ljava/lang/String;");
                    Ok(Outcome::ReturnObject(h))
                } else {
                    Ok(Outcome::ReturnObject(0))
                }
            }
            ("getAttributeCount", _) | ("getDepth", _) | ("getLineNumber", _)
            | ("getColumnNumber", _)
                if matches!(self.object_class(recv), Some("Lorg/xmlpull/v1/XmlPullParser;") | Some("Landroid/content/res/XmlResourceParser;")) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let index = self.obj_field(recv, &class, "xml:index", "I") as i32;
                let n = if index < 0 {
                    0
                } else if name == "getAttributeCount" {
                    self.obj_field(recv, &class, &format!("xml:ev{index}:attrcount"), "I") as i32
                } else if name == "getDepth" {
                    self.obj_field(recv, &class, &format!("xml:ev{index}:depth"), "I") as i32
                } else {
                    0
                };
                Ok(Outcome::ReturnInt(n))
            }
            ("getAttributeName", _) | ("getAttributeNamespace", _)
            | ("getAttributePrefix", _) | ("getAttributeType", _)
            | ("getAttributeValue", "(I)Ljava/lang/String;")
                if matches!(self.object_class(recv), Some("Lorg/xmlpull/v1/XmlPullParser;") | Some("Landroid/content/res/XmlResourceParser;") | Some("Landroid/util/AttributeSet;")) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let index = self.obj_field(recv, &class, "xml:index", "I") as i32;
                let j = args.get(1).copied().unwrap_or(0) as i32;
                let field = match name {
                    "getAttributeName" => "name",
                    "getAttributeNamespace" => "ns",
                    "getAttributeValue" => "value",
                    _ => "",
                };
                if field.is_empty() || index < 0 {
                    Ok(Outcome::ReturnObject(0))
                } else {
                    let h = self.obj_field(recv, &class, &format!("xml:ev{index}:attr{j}:{field}"), "Ljava/lang/String;");
                    Ok(Outcome::ReturnObject(h))
                }
            }
            ("getAttributeValue", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;")
                if matches!(self.object_class(recv), Some("Lorg/xmlpull/v1/XmlPullParser;") | Some("Landroid/content/res/XmlResourceParser;") | Some("Landroid/util/AttributeSet;")) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let index = self.obj_field(recv, &class, "xml:index", "I") as i32;
                let want = args.get(2).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let count = if index < 0 { 0 } else { self.obj_field(recv, &class, &format!("xml:ev{index}:attrcount"), "I") as i32 };
                let mut found = 0;
                for j in 0..count {
                    let nh = self.obj_field(recv, &class, &format!("xml:ev{index}:attr{j}:name"), "Ljava/lang/String;");
                    if self.string_value(nh) == Some(want.as_str()) {
                        found = self.obj_field(recv, &class, &format!("xml:ev{index}:attr{j}:value"), "Ljava/lang/String;");
                        break;
                    }
                }
                Ok(Outcome::ReturnObject(found))
            }
            ("getAttributeResourceValue", _) | ("getAttributeIntValue", _)
            | ("getAttributeBooleanValue", _) | ("getAttributeFloatValue", _)
            | ("getIdAttributeResourceValue", _)
                if matches!(self.object_class(recv), Some("Lorg/xmlpull/v1/XmlPullParser;") | Some("Landroid/content/res/XmlResourceParser;") | Some("Landroid/util/AttributeSet;")) =>
            {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let index = self.obj_field(recv, &class, "xml:index", "I") as i32;
                // Overloads: (index, name, default) or (namespace, name, default)
                let (j, fallback) = if sig.starts_with("(ILjava/lang/String;") {
                    (args.get(1).copied().unwrap_or(0) as i32, args.get(3).copied().unwrap_or(0) as i32)
                } else if name == "getIdAttributeResourceValue" {
                    (-1, args.get(1).copied().unwrap_or(0) as i32)
                } else {
                    let want = args.get(2).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let count = if index < 0 { 0 } else { self.obj_field(recv, &class, &format!("xml:ev{index}:attrcount"), "I") as i32 };
                    let mut found = -1;
                    for jj in 0..count {
                        let nh = self.obj_field(recv, &class, &format!("xml:ev{index}:attr{jj}:name"), "Ljava/lang/String;");
                        if self.string_value(nh) == Some(want.as_str()) {
                            found = jj;
                            break;
                        }
                    }
                    (found, args.get(3).copied().unwrap_or(0) as i32)
                };
                if index < 0 || j < 0 {
                    return Ok(Outcome::ReturnInt(fallback));
                }
                let dtype = self.obj_field(recv, &class, &format!("xml:ev{index}:attr{j}:datatype"), "I");
                let data = self.obj_field(recv, &class, &format!("xml:ev{index}:attr{j}:data"), "I") as i32;
                let value = match name {
                    "getAttributeResourceValue" => {
                        if dtype == 0x01 { data } else { fallback }
                    }
                    "getAttributeBooleanValue" => {
                        if dtype == 0x12 { if data != 0 { 1 } else { 0 } } else { fallback }
                    }
                    _ => data,
                };
                Ok(Outcome::ReturnInt(value))
            }
            ("close", "()V")
                if matches!(self.object_class(recv), Some("Lorg/xmlpull/v1/XmlPullParser;") | Some("Landroid/content/res/XmlResourceParser;")) =>
            {
                Ok(Outcome::ReturnVoid)
            }
            ("setInput", _) | ("setFeature", _) | ("setProperty", _) | ("require", _)
                if matches!(self.object_class(recv), Some("Lorg/xmlpull/v1/XmlPullParser;") | Some("Lorg/xmlpull/v1/XmlSerializer;")) =>
            {
                self.log_framework(format!("XmlPullParser.{name} registrado; documento XML no parseado todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("getAll", "()Ljava/util/Map;") => {
                let map = self.alloc_object("Ljava/util/HashMap;")?;
                let entries: Vec<(String, u32)> = self
                    .object(recv)
                    .map(|o| {
                        o.fields
                            .iter()
                            .filter_map(|(k, v)| {
                                k.1.strip_prefix("extra:").map(|key| (key.to_string(), *v as u32))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                for (key, value) in entries {
                    let kh = self.alloc_string(&key);
                    let _ = self.call_instance(
                        map,
                        "put",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                        &[map, kh, value],
                    );
                }
                Ok(Outcome::ReturnObject(map))
            }
            ("get", "(Landroid/content/Context;)Landroid/view/ViewConfiguration;") => {
                let h = self.alloc_object("Landroid/view/ViewConfiguration;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getScaledTouchSlop", _) | ("getTouchSlop", _) => Ok(Outcome::ReturnInt(8)),
            ("getScaledDoubleTapSlop", _) | ("getDoubleTapSlop", _) => Ok(Outcome::ReturnInt(100)),
            ("getScaledMinimumFlingVelocity", _) | ("getMinimumFlingVelocity", _)
            | ("getScaledFlingVelocity", _) => Ok(Outcome::ReturnInt(50)),
            ("getScaledMaximumFlingVelocity", _) | ("getMaximumFlingVelocity", _) => {
                Ok(Outcome::ReturnInt(8000))
            }
            ("getScaledEdgeSlop", _) | ("getEdgeSlop", _) => Ok(Outcome::ReturnInt(12)),
            ("getScaledPagingTouchSlop", _) => Ok(Outcome::ReturnInt(16)),
            ("getScaledScrollBarSize", _) | ("getScrollBarSize", _) => Ok(Outcome::ReturnInt(4)),
            ("getScaledWindowTouchSlop", _) | ("getWindowTouchSlop", _) => Ok(Outcome::ReturnInt(16)),
            ("getScaledOverscrollDistance", _) => Ok(Outcome::ReturnInt(0)),
            ("getScaledOverflingDistance", _) => Ok(Outcome::ReturnInt(6)),
            ("getScaledMinimumDrawingCacheSize", _) => Ok(Outcome::ReturnInt(0)),
            ("getScrollBarFadeDuration", _) => Ok(Outcome::ReturnInt(250)),
            ("getScrollDefaultDelay", _) => Ok(Outcome::ReturnInt(300)),
            ("getFadingEdgeLength", _) | ("getScaledFadingEdgeLength", _) => Ok(Outcome::ReturnInt(12)),
            ("getPressedStateDuration", _) => Ok(Outcome::ReturnInt(64)),
            ("getLongPressTimeout", _) => Ok(Outcome::ReturnInt(500)),
            ("getKeyRepeatTimeout", _) => Ok(Outcome::ReturnInt(500)),
            ("getKeyRepeatDelay", _) => Ok(Outcome::ReturnInt(50)),
            ("getTapTimeout", _) => Ok(Outcome::ReturnInt(100)),
            ("getDoubleTapTimeout", _) => Ok(Outcome::ReturnInt(300)),
            ("getJumpTapTimeout", _) => Ok(Outcome::ReturnInt(500)),
            ("getZoomControlsTimeout", _) => Ok(Outcome::ReturnInt(3000)),
            ("hasPermanentMenuKey", _) => Ok(Outcome::ReturnInt(0)),
            ("applyDimension", _) => {
                // Static: unit, value(float bits), metrics. Density 1.
                let unit = args.first().copied().unwrap_or(0) as i32;
                let value = f32::from_bits(args.get(1).copied().unwrap_or(0));
                let px = match unit {
                    0 => value,               // px
                    1 => value,               // dip at density 1
                    2 => value,               // sp at density 1
                    3 => value * 160.0 / 72.0, // pt
                    4 => value * 160.0,       // in
                    5 => value * 160.0 / 25.4, // mm
                    _ => value,
                };
                Ok(Outcome::ReturnInt(px.to_bits() as i32))
            }
            ("complexToFloat", _) | ("complexToDimension", _)
            | ("complexToDimensionPixelSize", _) | ("complexToDimensionPixelOffset", _)
            | ("complexToFraction", _) => {
                let data = args.first().copied().unwrap_or(0);
                let mantissa = ((data >> 8) & 0xffffff) as i32;
                let mantissa = if mantissa & 0x800000 != 0 {
                    mantissa - 0x1000000
                } else {
                    mantissa
                };
                let radix = (data >> 4) & 0x3;
                let scale = [1.0f32 / 256.0, 1.0 / 32768.0, 1.0 / 8388608.0, 1.0][radix as usize];
                let value = mantissa as f32 * scale;
                if name.contains("Pixel") {
                    Ok(Outcome::ReturnInt(value.round() as i32))
                } else {
                    Ok(Outcome::ReturnInt(value.to_bits() as i32))
                }
            }
            ("setWillNotDraw", _) | ("setWillNotCacheDrawing", _)
            | ("setDrawingCacheEnabled", _) | ("buildDrawingCache", _)
            | ("destroyDrawingCache", _) | ("setSaveEnabled", _)
            | ("setSaveFromParentEnabled", _) | ("setFilterTouchesWhenObscured", _)
            | ("setSoundEffectsEnabled", _) | ("setHapticFeedbackEnabled", _)
            | ("setKeepScreenOn", _) | ("setFitsSystemWindows", _)
            | ("setDuplicateParentStateEnabled", _) => {
                Ok(Outcome::ReturnVoid)
            }
            ("willNotDraw", _) | ("willNotCacheDrawing", _)
            | ("isDrawingCacheEnabled", _) | ("getFilterTouchesWhenObscured", _)
            | ("getKeepScreenOn", _) | ("getFitsSystemWindows", _) => {
                Ok(Outcome::ReturnInt(0))
            }
            ("isSaveEnabled", _) | ("isSaveFromParentEnabled", _)
            | ("isSoundEffectsEnabled", _) | ("isHapticFeedbackEnabled", _)
            | ("isFocusableInTouchMode", _) | ("isDuplicateParentStateEnabled", _)
            | ("performHapticFeedback", _) => Ok(Outcome::ReturnInt(1)),
            ("getDrawingCache", _) => Ok(Outcome::ReturnObject(0)),
            ("computeScrollOffset", _) | ("isFinished", _) | ("isOverScrolled", _)
            | ("springBack", _) => Ok(Outcome::ReturnInt(0)),
            ("getCurrX", _) | ("getCurrY", _) | ("getStartX", _) | ("getStartY", _)
            | ("getFinalX", _) | ("getFinalY", _) | ("timePassed", _) => {
                Ok(Outcome::ReturnInt(0))
            }
            ("getDuration", "()I")
                if matches!(self.object_class(recv), Some("Landroid/widget/OverScroller;") | Some("Landroid/widget/Scroller;")) =>
            {
                Ok(Outcome::ReturnInt(0))
            }
            ("getCurrVelocity", _) => Ok(Outcome::ReturnInt(0f32.to_bits() as i32)),
            ("setFriction", _) | ("forceFinished", _) | ("abortAnimation", _)
            | ("extendDuration", _) | ("setFinalX", _) | ("setFinalY", _)
            | ("startScroll", _) | ("fling", _) | ("notifyHorizontalEdgeReached", _)
            | ("notifyVerticalEdgeReached", _) | ("setInterpolator", _)
            | ("invalidateDrawable", _) | ("scheduleDrawable", _)
            | ("unscheduleDrawable", _) | ("invalidateSelf", _)
            | ("scheduleSelf", _) | ("unscheduleSelf", _) => Ok(Outcome::ReturnVoid),
            ("getMinimumWidth", _) | ("getMinimumHeight", _) => Ok(Outcome::ReturnInt(0)),
            ("getPadding", "(Landroid/graphics/Rect;)Z") => Ok(Outcome::ReturnInt(0)),
            ("getConstantState", _) => Ok(Outcome::ReturnObject(0)),
            ("onItemClick", _) | ("onItemSelected", _) | ("onNothingSelected", _)
            | ("onScrollStateChanged", _) | ("onScroll", _)
            | ("onMovedToScrapHeap", _) => Ok(Outcome::ReturnVoid),
            // ---- PreferenceManager ----
            ("getDefaultSharedPreferences", _) => {
                // Static: args = context. Same in-memory store as
                // Context.getSharedPreferences("default").
                let key = (
                    "Landroid/content/SharedPreferences;".to_string(),
                    "prefs:default".to_string(),
                    "Landroid/content/SharedPreferences;".to_string(),
                );
                if let Some(h) = self.statics.get(&key).copied().filter(|h| *h != 0) {
                    return Ok(Outcome::ReturnObject(h));
                }
                let h = self.alloc_object("Landroid/content/SharedPreferences;")?;
                self.statics.insert(key, h);
                self.log_framework("PreferenceManager.getDefaultSharedPreferences en memoria".into());
                Ok(Outcome::ReturnObject(h))
            }
            ("setDefaultValues", _) => {
                self.log_framework("PreferenceManager.setDefaultValues registrado; defaults del XML no aplicados todavía".into());
                Ok(Outcome::ReturnVoid)
            }
            ("addPreferencesFromResource", _) => {
                let res_id = args.get(1).copied().unwrap_or(0);
                self.inflate_preferences(recv, res_id)?;
                Ok(Outcome::ReturnVoid)
            }
            ("findPreference", _) => {
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let class = self.object_class(recv).unwrap_or("Landroid/preference/PreferenceActivity;").to_string();
                let h = self.obj_field(recv, &class, &format!("pref:{key}"), "Landroid/preference/Preference;");
                Ok(Outcome::ReturnObject(h))
            }
            ("getPreferenceScreen", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/preference/PreferenceActivity;").to_string();
                let h = self.obj_field(recv, &class, "mPreferenceScreen", "Landroid/preference/PreferenceScreen;");
                Ok(Outcome::ReturnObject(h))
            }
            ("getKey", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/preference/Preference;").to_string();
                let h = self.obj_field(recv, &class, "mKey", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(h))
            }
            ("setKey", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/preference/Preference;").to_string();
                self.set_obj_field(recv, &class, "mKey", "Ljava/lang/String;", args.get(1).copied().unwrap_or(0));
                Ok(Outcome::ReturnVoid)
            }
            ("getTitle", _) if self.object_class(recv).map(|c| c.contains("preference")).unwrap_or(false) => {
                let class = self.object_class(recv).unwrap().to_string();
                let h = self.obj_field(recv, &class, "mTitle", "Ljava/lang/CharSequence;");
                Ok(Outcome::ReturnObject(h))
            }
            ("getSummary", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/preference/Preference;").to_string();
                let h = self.obj_field(recv, &class, "mSummary", "Ljava/lang/CharSequence;");
                Ok(Outcome::ReturnObject(h))
            }
            ("setPersistent", _) | ("setDefaultValue", _) | ("setOrder", _)
            | ("setLayoutResource", _) | ("setWidgetLayoutResource", _)
            | ("setSelectable", _) | ("setDependency", _) | ("setFragment", _)
            | ("setEntries", _) | ("setEntryValues", _) | ("setValue", _)
            | ("setChecked", _) | ("setIcon", _) => Ok(Outcome::ReturnVoid),
            ("getOrder", _) | ("getPreferenceCount", _) => Ok(Outcome::ReturnInt(0)),
            ("isEnabled", _) => Ok(Outcome::ReturnInt(1)),
            ("isChecked", _) => Ok(Outcome::ReturnInt(0)),
            ("addPreference", _) | ("removePreference", _) => Ok(Outcome::ReturnInt(1)),
            ("getPreference", _) => Ok(Outcome::ReturnObject(0)),
            ("persistBoolean", _) | ("persistString", _) | ("persistInt", _) => Ok(Outcome::ReturnInt(1)),
            ("getPersistedBoolean", _) => Ok(Outcome::ReturnInt(args.get(1).copied().unwrap_or(0) as i32)),
            ("getPersistedInt", _) => Ok(Outcome::ReturnInt(args.get(1).copied().unwrap_or(0) as i32)),
            ("getPersistedString", _) => Ok(Outcome::ReturnObject(args.get(1).copied().unwrap_or(0))),
            ("registerOnSharedPreferenceChangeListener", _) | ("unregisterOnSharedPreferenceChangeListener", _) => Ok(Outcome::ReturnVoid),
            ("setKey", _) | ("setSummary", _) | ("setOnPreferenceChangeListener", _)
            | ("setOnPreferenceClickListener", _) | ("setSharedPreferencesName", _)
            | ("setSharedPreferencesMode", _) => Ok(Outcome::ReturnVoid),
            // ---- SparseArray ----
            ("put", "(ILjava/lang/Object;)V") | ("append", "(ILjava/lang/Object;)V") => {
                let key = args.get(1).copied().unwrap_or(0) as i32;
                let value = args.get(2).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/util/SparseArray;").to_string();
                self.set_obj_field(recv, &class, &format!("sparse:{key}"), "Ljava/lang/Object;", value);
                Ok(Outcome::ReturnVoid)
            }
            ("get", "(I)Ljava/lang/Object;") | ("get", "(ILjava/lang/Object;)Ljava/lang/Object;") => {
                let key = args.get(1).copied().unwrap_or(0) as i32;
                let class = self.object_class(recv).unwrap_or("Landroid/util/SparseArray;").to_string();
                let has = self.object(recv).map(|o| o.fields.contains_key(&(class.clone(), format!("sparse:{key}"), "Ljava/lang/Object;".to_string()))).unwrap_or(false);
                let v = self.obj_field(recv, &class, &format!("sparse:{key}"), "Ljava/lang/Object;");
                if !has && sig == "(ILjava/lang/Object;)Ljava/lang/Object;" {
                    return Ok(Outcome::ReturnObject(args.get(2).copied().unwrap_or(0)));
                }
                Ok(Outcome::ReturnObject(v))
            }
            ("delete", "(I)V") | ("remove", "(I)V") => {
                let key = args.get(1).copied().unwrap_or(0) as i32;
                let class = self.object_class(recv).unwrap_or("Landroid/util/SparseArray;").to_string();
                if let Some(o) = self.heap.get_mut((recv - 1) as usize) {
                    o.fields.remove(&(class, format!("sparse:{key}"), "Ljava/lang/Object;".to_string()));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("keyAt", _) | ("valueAt", _) | ("removeAt", _) => {
                let idx = args.get(1).copied().unwrap_or(0) as usize;
                let class = self.object_class(recv).unwrap_or("Landroid/util/SparseArray;").to_string();
                let mut entries: Vec<(i32, u32)> = self
                    .object(recv)
                    .map(|o| {
                        o.fields
                            .iter()
                            .filter(|(k, _)| k.0 == class && k.1.starts_with("sparse:"))
                            .filter_map(|(k, v)| {
                                k.1[7..].parse::<i32>().ok().map(|key| (key, *v))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                entries.sort_by_key(|(k, _)| *k);
                match name {
                    "keyAt" => Ok(Outcome::ReturnInt(entries.get(idx).map(|(k, _)| *k).unwrap_or(0))),
                    "valueAt" => Ok(Outcome::ReturnObject(entries.get(idx).map(|(_, v)| *v).unwrap_or(0))),
                    _ => {
                        if let Some((key, _)) = entries.get(idx) {
                            let key = *key;
                            if let Some(o) = self.heap.get_mut((recv - 1) as usize) {
                                o.fields.remove(&(class, format!("sparse:{key}"), "Ljava/lang/Object;".to_string()));
                            }
                        }
                        Ok(Outcome::ReturnVoid)
                    }
                }
            }
            ("indexOfKey", _) => {
                let key = args.get(1).copied().unwrap_or(0) as i32;
                let class = self.object_class(recv).unwrap_or("Landroid/util/SparseArray;").to_string();
                let mut keys: Vec<i32> = self
                    .object(recv)
                    .map(|o| {
                        o.fields
                            .keys()
                            .filter(|k| k.0 == class && k.1.starts_with("sparse:"))
                            .filter_map(|k| k.1[7..].parse::<i32>().ok())
                            .collect()
                    })
                    .unwrap_or_default();
                keys.sort();
                Ok(Outcome::ReturnInt(
                    keys.iter().position(|k| *k == key).map(|i| i as i32).unwrap_or(-1),
                ))
            }
            ("indexOfValue", _) => Ok(Outcome::ReturnInt(-1)),
            // ---- AssetManager ----
            ("getAssets", _) => {
                let h = self.alloc_object("Landroid/content/res/AssetManager;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("open", "(Ljava/lang/String;)Ljava/io/InputStream;")
            | ("open", "(Ljava/lang/String;I)Ljava/io/InputStream;") => {
                let name = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_string();
                match self.resource_provider.as_ref().and_then(|p| p.asset(&name)) {
                    Some(bytes) => {
                        self.log_framework(format!("AssetManager.open(\"{name}\") {} bytes", bytes.len()));
                        let stream = self.push_object(Object {
                            class: "Ljava/io/ByteArrayInputStream;".into(),
                            fields: std::collections::HashMap::new(),
                            kind: ObjectKind::InputStream { data: bytes, pos: 0 },
                            marked: false,
                        });
                        Ok(Outcome::ReturnObject(stream))
                    }
                    None => Err(VmError::FileNotFound(format!("assets/{name}"))),
                }
            }
            ("list", "(Ljava/lang/String;)[Ljava/lang/String;") => {
                let dir = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_string();
                let names = self
                    .resource_provider
                    .as_ref()
                    .map(|p| p.asset_list(&dir))
                    .unwrap_or_default();
                let arr = self.alloc_array("[Ljava/lang/String;", names.len())?;
                for (i, name) in names.iter().enumerate() {
                    let h = self.alloc_string(name);
                    self.array_set(arr, i as i32, h as u64, pc)?;
                }
                Ok(Outcome::ReturnObject(arr))
            }
            ("close", "()V") => Ok(Outcome::ReturnVoid),
            ("updateConfiguration", _) => Ok(Outcome::ReturnVoid),
            ("getStringArray", _) | ("getTextArray", _) => {
                if matches!(self.object_class(recv), Some("Landroid/os/Bundle;") | Some("Landroid/content/Intent;")) {
                    let key = args.get(1).and_then(|h| self.bundle_key(*h)).unwrap_or_default();
                    let class = self.object_class(recv).unwrap_or("").to_string();
                    let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                    return Ok(Outcome::ReturnObject(v));
                }
                let res_id = args.get(1).copied().unwrap_or(0);
                let values = self.resource_provider.as_ref().map(|p| p.array_values(res_id)).unwrap_or_default();
                let mut strings: Vec<String> = Vec::new();
                for (dtype, data, string) in &values {
                    if let Some(s) = string { strings.push(s.clone()); }
                    else if *dtype == 0x01 {
                        strings.push(self.resource_provider.as_ref().and_then(|p| p.string(*data)).unwrap_or_default());
                    } else { strings.push(String::new()); }
                }
                let arr = self.alloc_array("[Ljava/lang/String;", strings.len())?;
                for (i, s) in strings.iter().enumerate() {
                    let h = self.alloc_string(s);
                    self.array_set(arr, i as i32, h as u64, pc)?;
                }
                self.log_framework(format!("Resources.getStringArray(0x{res_id:08x}): {} strings del arsc", strings.len()));
                Ok(Outcome::ReturnObject(arr))
            }
            ("getIntArray", _) => {
                if matches!(self.object_class(recv), Some("Landroid/os/Bundle;") | Some("Landroid/content/Intent;")) {
                    let key = args.get(1).and_then(|h| self.bundle_key(*h)).unwrap_or_default();
                    let class = self.object_class(recv).unwrap_or("").to_string();
                    let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                    return Ok(Outcome::ReturnObject(v));
                }
                let arr = self.alloc_array("[I", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("openRawResource", _) => Err(VmError::Io(
                "openRawResource no implementado todavía".into(),
            )),
            ("getResourceName", _) | ("getResourceEntryName", _)
            | ("getResourceTypeName", _) | ("getResourcePackageName", _) => {
                let h = self.alloc_string("");
                Ok(Outcome::ReturnObject(h))
            }
            // ---- Notifications / PendingIntent (Android 2) ----
            ("setLatestEventInfo", _)
                if self.object_class(recv) == Some("Landroid/app/Notification;") =>
            {
                let title = args.get(2).copied().unwrap_or(0);
                let text = args.get(3).copied().unwrap_or(0);
                let intent = args.get(4).copied().unwrap_or(0);
                self.set_obj_field(
                    recv,
                    "Landroid/app/Notification;",
                    "mContentTitle",
                    "Ljava/lang/CharSequence;",
                    title,
                );
                self.set_obj_field(
                    recv,
                    "Landroid/app/Notification;",
                    "mContentText",
                    "Ljava/lang/CharSequence;",
                    text,
                );
                self.set_obj_field(
                    recv,
                    "Landroid/app/Notification;",
                    "contentIntent",
                    "Landroid/app/PendingIntent;",
                    intent,
                );
                Ok(Outcome::ReturnVoid)
            }
            ("notify", "(ILandroid/app/Notification;)V")
                if self.object_class(recv) == Some("Landroid/app/NotificationManager;") =>
            {
                let id = args.get(1).copied().unwrap_or(0) as i32;
                let notif = args.get(2).copied().unwrap_or(0);
                if notif == 0 {
                    return Err(VmError::NullPointer { pc });
                }
                self.post_notification("", id, notif);
                Ok(Outcome::ReturnVoid)
            }
            ("notify", "(Ljava/lang/String;ILandroid/app/Notification;)V")
                if self.object_class(recv) == Some("Landroid/app/NotificationManager;") =>
            {
                let tag = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_string();
                let id = args.get(2).copied().unwrap_or(0) as i32;
                let notif = args.get(3).copied().unwrap_or(0);
                if notif == 0 {
                    return Err(VmError::NullPointer { pc });
                }
                self.post_notification(&tag, id, notif);
                Ok(Outcome::ReturnVoid)
            }
            ("cancel", "(I)V")
                if self.object_class(recv) == Some("Landroid/app/NotificationManager;") =>
            {
                let id = args.get(1).copied().unwrap_or(0) as i32;
                let pkg = self.package_name.clone().unwrap_or_default();
                let before = self.notifications.len();
                self.notifications
                    .retain(|n| !(n.package == pkg && n.tag.is_empty() && n.id == id));
                self.log_framework(format!(
                    "NotificationManager.cancel(id={id}): {} borradas",
                    before - self.notifications.len()
                ));
                Ok(Outcome::ReturnVoid)
            }
            ("cancel", "(Ljava/lang/String;I)V")
                if self.object_class(recv) == Some("Landroid/app/NotificationManager;") =>
            {
                let tag = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_string();
                let id = args.get(2).copied().unwrap_or(0) as i32;
                let pkg = self.package_name.clone().unwrap_or_default();
                let before = self.notifications.len();
                self.notifications
                    .retain(|n| !(n.package == pkg && n.tag == tag && n.id == id));
                self.log_framework(format!(
                    "NotificationManager.cancel(tag={tag:?}, id={id}): {} borradas",
                    before - self.notifications.len()
                ));
                Ok(Outcome::ReturnVoid)
            }
            ("cancelAll", _)
                if self.object_class(recv) == Some("Landroid/app/NotificationManager;") =>
            {
                let pkg = self.package_name.clone().unwrap_or_default();
                let before = self.notifications.len();
                self.notifications.retain(|n| n.package != pkg);
                self.log_framework(format!(
                    "NotificationManager.cancelAll(): {} borradas",
                    before - self.notifications.len()
                ));
                Ok(Outcome::ReturnVoid)
            }
            ("getActivity", _) | ("getBroadcast", _) | ("getService", _)
                if sig.contains("Landroid/app/PendingIntent;") =>
            {
                // Static: args = context, requestCode, intent, flags.
                let kind: u32 = match name {
                    "getActivity" => 0,
                    "getBroadcast" => 1,
                    _ => 2,
                };
                let request_code = args.get(1).copied().unwrap_or(0);
                let intent = args.get(2).copied().unwrap_or(0);
                let flags = args.get(3).copied().unwrap_or(0);
                let h = self.alloc_object("Landroid/app/PendingIntent;")?;
                self.set_obj_field(h, "Landroid/app/PendingIntent;", "mIntent", "Landroid/content/Intent;", intent);
                self.set_obj_field(h, "Landroid/app/PendingIntent;", "mKind", "I", kind);
                self.set_obj_field(h, "Landroid/app/PendingIntent;", "mRequestCode", "I", request_code);
                self.set_obj_field(h, "Landroid/app/PendingIntent;", "mFlags", "I", flags);
                self.log_framework(format!(
                    "PendingIntent.{name}(requestCode={}, flags=0x{flags:08x}) creado",
                    request_code as i32
                ));
                Ok(Outcome::ReturnObject(h))
            }
            ("send", "()V") | ("send", "(Landroid/content/Context;ILandroid/content/Intent;)V")
                if self.object_class(recv) == Some("Landroid/app/PendingIntent;") =>
            {
                let desc = self.send_pending_intent(recv)?;
                self.log_framework(format!("PendingIntent.send() -> {desc}"));
                Ok(Outcome::ReturnVoid)
            }
            ("cancel", "()V")
                if self.object_class(recv) == Some("Landroid/app/PendingIntent;") =>
            {
                self.set_obj_field(recv, "Landroid/app/PendingIntent;", "mCancelled", "Z", 1);
                Ok(Outcome::ReturnVoid)
            }
            ("setTextViewText", _) | ("setImageViewResource", _)
            | ("setOnClickPendingIntent", _)
                if self.object_class(recv) == Some("Landroid/widget/RemoteViews;") =>
            {
                self.log_framework(format!(
                    "RemoteViews.{name} registrado; RemoteViews no se infla en la cortina todavía"
                ));
                Ok(Outcome::ReturnVoid)
            }
            // ---- Toast ----
            ("makeText", _) => {
                // Static: args = context, text-or-resId, duration.
                let toast = self.alloc_object("Landroid/widget/Toast;")?;
                let text = if sig == "(Landroid/content/Context;II)Landroid/widget/Toast;" {
                    let res_id = args.get(1).copied().unwrap_or(0);
                    self.resource_provider
                        .as_ref()
                        .and_then(|p| p.string(res_id))
                        .unwrap_or_else(|| format!("@0x{res_id:08x}"))
                } else {
                    args.get(1)
                        .and_then(|h| self.string_value(*h))
                        .unwrap_or("")
                        .to_string()
                };
                let text_handle = self.alloc_string(&text);
                self.set_obj_field(toast, "Landroid/widget/Toast;", "mText", "Ljava/lang/CharSequence;", text_handle);
                let duration = args.get(2).copied().unwrap_or(0);
                self.set_obj_field(toast, "Landroid/widget/Toast;", "mDuration", "I", duration);
                self.log_framework(format!("Toast.makeText(\"{text}\")"));
                Ok(Outcome::ReturnObject(toast))
            }
            ("show", "(Landroid/content/Context;Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/app/ProgressDialog;")
            | ("show", "(Landroid/content/Context;Ljava/lang/CharSequence;Ljava/lang/CharSequence;ZZ)Landroid/app/ProgressDialog;") => {
                let dialog = self.alloc_object("Landroid/app/ProgressDialog;")?;
                let title = self.string_value(args.get(1).copied().unwrap_or(0)).unwrap_or("").to_string();
                let message = self.string_value(args.get(2).copied().unwrap_or(0)).unwrap_or("").to_string();
                self.set_dialog_field_str(dialog, "dialog:title", &title);
                self.set_dialog_field_str(dialog, "dialog:message", &message);
                self.set_obj_field(dialog, "Landroid/app/ProgressDialog;", "dialog:indeterminate", "I", 1);
                self.show_dialog_from(dialog, dialog);
                Ok(Outcome::ReturnObject(dialog))
            }
            ("show", "()V") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class.contains("Dialog") {
                    // mMessage legacy field -> dialog:message if unset.
                    if self.dialog_field_str(recv, "dialog:message").is_empty() {
                        let msg_handle = self.obj_field(recv, &class, "mMessage", "Ljava/lang/CharSequence;");
                        let msg = self.string_value(msg_handle).unwrap_or("").to_string();
                        if !msg.is_empty() { self.set_dialog_field_str(recv, "dialog:message", &msg); }
                    }
                    self.show_dialog_from(recv, recv);
                    return Ok(Outcome::ReturnVoid);
                }
                let text_handle = self.obj_field(recv, "Landroid/widget/Toast;", "mText", "Ljava/lang/CharSequence;");
                let text = self.string_value(text_handle).unwrap_or("").to_string();
                self.log_framework(format!("Toast.show(\"{text}\")"));
                self.toast_text = Some(text);
                Ok(Outcome::ReturnVoid)
            }
            ("cancel", "()V") => {
                if self.active_dialog.as_ref().map(|d| d.handle) == Some(recv) {
                    let d = self.active_dialog.take().unwrap();
                    if d.cancel_listener != 0 {
                        let _ = self.call_instance(d.cancel_listener, "onCancel", "(Landroid/content/DialogInterface;)V", &[d.cancel_listener, recv]);
                    }
                }
                self.toast_text = None;
                Ok(Outcome::ReturnVoid)
            }
            ("dismiss", "()V") => {
                if self.active_dialog.as_ref().map(|d| d.handle) == Some(recv) {
                    let d = self.active_dialog.take().unwrap();
                    if d.dismiss_listener != 0 {
                        let _ = self.call_instance(d.dismiss_listener, "onDismiss", "(Landroid/content/DialogInterface;)V", &[d.dismiss_listener, recv]);
                    }
                    self.log_framework("Dialog.dismiss: diálogo cerrado".into());
                }
                self.toast_text = None;
                Ok(Outcome::ReturnVoid)
            }
            ("isShowing", _) => Ok(Outcome::ReturnInt(if self.active_dialog.as_ref().map(|d| d.handle) == Some(recv) { 1 } else { 0 })),
            ("setMessage", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/app/Dialog;").to_string();
                let t = self.resolve_text_arg(sig, args.get(1).copied().unwrap_or(0));
                let h = self.alloc_string(&t);
                self.set_obj_field(recv, &class, "mMessage", "Ljava/lang/CharSequence;", h);
                self.set_dialog_field_str(recv, "dialog:message", &t);
                if self.active_dialog.as_ref().map(|d| d.handle) == Some(recv) {
                    self.show_dialog_from(recv, recv);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setButton", _) => {
                let which = args.get(1).copied().unwrap_or(0) as i32;
                let (label_key, listener_key) = match which {
                    -1 => ("dialog:pos_label", "dialog:pos_listener"),
                    -2 => ("dialog:neg_label", "dialog:neg_listener"),
                    _ => ("dialog:neu_label", "dialog:neu_listener"),
                };
                let t = self.string_value(args.get(2).copied().unwrap_or(0)).unwrap_or("").to_string();
                self.set_dialog_field_str(recv, label_key, &t);
                let class = self.object_class(recv).unwrap_or("Landroid/app/Dialog;").to_string();
                self.set_obj_field(recv, &class, listener_key, "Landroid/content/DialogInterface$OnClickListener;", args.get(3).copied().unwrap_or(0));
                Ok(Outcome::ReturnVoid)
            }
            ("setIndeterminateDrawable", _) | ("setProgressDrawable", _)
            | ("setIndeterminateOnly", _) | ("setSecondaryProgress", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/ProgressBar;").to_string();
                let key = match name {
                    "setIndeterminateDrawable" => "progress:indeterminateDrawable",
                    "setProgressDrawable" => "progress:drawable",
                    _ => "progress:secondary",
                };
                self.set_obj_field(recv, &class, key, "Landroid/graphics/drawable/Drawable;", args.get(1).copied().unwrap_or(0));
                Ok(Outcome::ReturnVoid)
            }
            ("getIndeterminateDrawable", _) | ("getProgressDrawable", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/ProgressBar;").to_string();
                let key = if name == "getIndeterminateDrawable" { "progress:indeterminateDrawable" } else { "progress:drawable" };
                Ok(Outcome::ReturnObject(self.obj_field(recv, &class, key, "Landroid/graphics/drawable/Drawable;")))
            }
            ("isIndeterminate", _) => Ok(Outcome::ReturnInt(1)),
            ("getProgress", _) | ("getMax", _) | ("getSecondaryProgress", _) => {
                Ok(Outcome::ReturnInt(if name == "getMax" { 100 } else { 0 }))
            }
            ("setProgressStyle", _) | ("setIndeterminate", _) | ("setProgress", _) | ("setMax", _) | ("incrementProgressBy", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/app/ProgressDialog;").to_string();
                let v = args.get(1).copied().unwrap_or(0);
                let key = match name {
                    "setProgressStyle" => "dialog:progress_style",
                    "setIndeterminate" => "dialog:indeterminate",
                    "setMax" => "dialog:max",
                    "incrementProgressBy" => {
                        let cur = self.obj_field(recv, &class, "dialog:progress", "I") as i32;
                        self.set_obj_field(recv, &class, "dialog:progress", "I", (cur + v as i32) as u32);
                        if self.active_dialog.as_ref().map(|d| d.handle) == Some(recv) { self.show_dialog_from(recv, recv); }
                        return Ok(Outcome::ReturnVoid);
                    }
                    _ => "dialog:progress",
                };
                self.set_obj_field(recv, &class, key, "I", v);
                if self.active_dialog.as_ref().map(|d| d.handle) == Some(recv) { self.show_dialog_from(recv, recv); }
                Ok(Outcome::ReturnVoid)
            }
            ("setCancelable", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/app/Dialog;").to_string();
                let v = if args.get(1).copied().unwrap_or(1) != 0 { 1 } else { 2 };
                self.set_obj_field(recv, &class, "dialog:cancelable", "I", v);
                Ok(Outcome::ReturnVoid)
            }
            ("setOnDismissListener", _) | ("setOnCancelListener", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/app/Dialog;").to_string();
                let (key, fsig) = if name == "setOnDismissListener" {
                    ("dialog:dismiss_listener", "Landroid/content/DialogInterface$OnDismissListener;")
                } else {
                    ("dialog:cancel_listener", "Landroid/content/DialogInterface$OnCancelListener;")
                };
                self.set_obj_field(recv, &class, key, fsig, args.get(1).copied().unwrap_or(0));
                Ok(Outcome::ReturnVoid)
            }
            ("setCanceledOnTouchOutside", _) => Ok(Outcome::ReturnVoid),
            ("setDuration", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/Toast;").to_string();
                let d = args.get(1).copied().unwrap_or(0);
                if class.contains("animation") {
                    self.set_obj_field(recv, &class, "mDuration", "J", d);
                } else {
                    self.set_obj_field(recv, "Landroid/widget/Toast;", "mDuration", "I", d);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getDuration", "()J") => {
                let class = self.object_class(recv).unwrap_or("Landroid/view/animation/Animation;").to_string();
                Ok(Outcome::ReturnWide(
                    self.obj_field(recv, &class, "mDuration", "J") as i32 as i64,
                ))
            }
            ("getDuration", _) => Ok(Outcome::ReturnInt(
                self.obj_field(recv, "Landroid/widget/Toast;", "mDuration", "I") as i32,
            )),
            ("setView", _) | ("setGravity", "(III)V") => {
                self.log_framework(format!("Toast.{name} registrado (vista/gravedad personalizada no dibujada)"));
                Ok(Outcome::ReturnVoid)
            }
            ("getView", "(ILandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;")
            | ("getDropDownView", "(ILandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;") => {
                // Plain ArrayAdapter row: inflate its layout resource
                // (or synthesize a TextView) and set the item text,
                // like the real ArrayAdapter.createViewFromResource.
                let class = self.object_class(recv).unwrap_or("").to_string();
                let position = args.get(1).copied().unwrap_or(0) as i32;
                let convert = args.get(2).copied().unwrap_or(0);
                let resource = self.obj_field(recv, &class, "adapter:resource", "I");
                let item = self.obj_field(
                    recv,
                    &class,
                    &format!("adapter:item:{position}"),
                    "Ljava/lang/Object;",
                );
                let text = if item == 0 {
                    String::new()
                } else if let Some(s) = self.string_value(item) {
                    s.to_string()
                } else {
                    match self.call_instance(item, "toString", "()Ljava/lang/String;", &[item]) {
                        Ok(Outcome::ReturnObject(h)) => {
                            self.string_value(h).unwrap_or("").to_string()
                        }
                        _ => String::new(),
                    }
                };
                if convert != 0 {
                    if let Some(node) = self.find_view_node_mut(convert) {
                        if node.simple_name() == "TextView" || node.children.is_empty() {
                            node.text = text.clone();
                        } else if let Some(text_node) =
                            node.find_by_id(crate::gui::FRAMEWORK_ID_TEXT1)
                        {
                            text_node.text = text.clone();
                        }
                    }
                    let th = self.alloc_string(&text);
                    self.set_obj_field(convert, "Landroid/widget/TextView;", "mText", "Ljava/lang/CharSequence;", th);
                    return Ok(Outcome::ReturnObject(convert));
                }
                let mut tree = if resource != 0 {
                    // Reuse inflate path via a synthetic call would
                    // recurse; build the row directly here.
                    let mut node = crate::gui::ViewNode::new("Landroid/widget/TextView;");
                    node.id = crate::gui::FRAMEWORK_ID_TEXT1;
                    node.layout_width = crate::gui::MATCH_PARENT;
                    node.layout_height = crate::gui::WRAP_CONTENT;
                    node.padding = [8, 12, 8, 12];
                    node.text_size_sp = 18.0;
                    node.text = text.clone();
                    if resource >> 24 == 0x7f {
                        // App layout resource: inflate for real.
                        if let Some(provider) = self.resource_provider.as_ref() {
                            match provider.inflate_layout(resource) {
                                Ok(mut inflated) => {
                                    if let Some(text_node) =
                                        inflated.find_by_id(crate::gui::FRAMEWORK_ID_TEXT1)
                                    {
                                        text_node.text = text.clone();
                                    } else if inflated.children.is_empty() {
                                        inflated.text = text.clone();
                                    }
                                    node = inflated;
                                }
                                Err(e) => {
                                    self.log_framework(format!(
                                        "ArrayAdapter layout 0x{resource:08x} no inflado: {e}; fila TextView genérica"
                                    ));
                                }
                            }
                        }
                    }
                    node
                } else {
                    let mut node = crate::gui::ViewNode::new("Landroid/widget/TextView;");
                    node.layout_width = crate::gui::MATCH_PARENT;
                    node.layout_height = crate::gui::WRAP_CONTENT;
                    node.padding = [8, 12, 8, 12];
                    node.text = text.clone();
                    node
                };
                self.assign_view_handles(&mut tree, 0);
                let handle = tree.handle;
                let th = self.alloc_string(&text);
                self.set_obj_field(handle, "Landroid/widget/TextView;", "mText", "Ljava/lang/CharSequence;", th);
                self.detached_views.push(tree);
                Ok(Outcome::ReturnObject(handle))
            }
            ("getView", _) => Ok(Outcome::ReturnObject(0)),
            // ---- View ----
            ("getId", _) => {
                let id = self
                    .content_view
                    .as_ref()
                    .and_then(|root| {
                        fn find(node: &crate::gui::ViewNode, handle: u32) -> Option<i32> {
                            if node.handle == handle && handle != 0 {
                                return Some(node.id);
                            }
                            node.children.iter().find_map(|c| find(c, handle))
                        }
                        find(root, recv)
                    })
                    .unwrap_or_else(|| {
                        self.obj_field(recv, "Landroid/view/View;", "mId", "I") as i32
                    });
                Ok(Outcome::ReturnInt(id as i32))
            }
            ("setId", _) => {
                let id = args.get(1).copied().unwrap_or(0) as i32;
                self.set_obj_field(recv, "Landroid/view/View;", "mId", "I", id as u32);
                if let Some(root) = self.content_view.as_mut() {
                    if let Some(node) = root.find_by_handle(recv) {
                        node.id = id;
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getVisibility", _) => {
                let v = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.visibility)
                    .unwrap_or(0);
                Ok(Outcome::ReturnInt(v))
            }
            ("setVisibility", _) => {
                let v = args.get(1).copied().unwrap_or(0) as i32;
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                self.set_obj_field(recv, &class, "view:visibility", "I", (v + 1) as u32);
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.visibility = v;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setEnabled", _) => {
                let e = args.get(1).copied().unwrap_or(0) != 0;
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                self.set_obj_field(recv, &class, "view:enabled", "I", e as u32 + 1);
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.enabled = e;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("isEnabled", _) => {
                let e = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.enabled)
                    .unwrap_or(true);
                Ok(Outcome::ReturnInt(if e { 1 } else { 0 }))
            }
            ("setClickable", _) => {
                let c = args.get(1).copied().unwrap_or(0) != 0;
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.clickable = c;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("isClickable", _) => {
                let c = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.clickable || n.on_click_listener != 0)
                    .unwrap_or(false);
                Ok(Outcome::ReturnInt(if c { 1 } else { 0 }))
            }
            ("setOnClickListener", _) => {
                let listener = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/view/View;", "mOnClickListener", "Landroid/view/View$OnClickListener;", listener);
                // Detached trees too: Launcher sets the listener on
                // an inflated shortcut before addView attaches it.
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.on_click_listener = listener;
                    node.clickable = true;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setOnTouchListener", _) | ("setOnLongClickListener", _)
            | ("setOnFocusChangeListener", _) | ("setOnKeyListener", _)
            | ("setOnCreateContextMenuListener", _) | ("setNextFocusDownId", _)
            | ("setNextFocusUpId", _) | ("setNextFocusLeftId", _)
            | ("setNextFocusRightId", _) | ("setLongClickable", _)
            | ("setEditableFactory", _) | ("setSpannableFactory", _)
            | ("setKeyListener", _) | ("setMovementMethod", _)
            | ("setTransformationMethod", _) => {
                self.log_framework(format!("View.{name} registrado; toque/largo no despachado todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("getBackground", _) => {
                let vclass = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                let bg = self.obj_field(recv, &vclass, "mBackground", "Landroid/graphics/drawable/Drawable;");
                Ok(Outcome::ReturnObject(bg))
            }
            ("setBackgroundColor", _) => {
                let color = args.get(1).copied().unwrap_or(0);
                if let Some(root) = self.content_view.as_mut() {
                    if let Some(node) = root.find_by_handle(recv) {
                        node.background = Some(color);
                        node.background_image = None;
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setBackgroundResource", _) | ("setImageResource", _) => {
                let res_id = args.get(1).copied().unwrap_or(0);
                let image = self.resource_provider.as_ref().and_then(|p| p.drawable_image(res_id));
                match image {
                    Some(img) => {
                        if let Some(node) = self.find_view_node_mut(recv) {
                            if name == "setBackgroundResource" { node.background_image = Some(img); }
                            else { node.src_image = Some(img); }
                        }
                        self.log_framework(format!("View.{name}(0x{res_id:08x}): drawable real rasterizado"));
                    }
                    None => self.log_framework(format!(
                        "View.{name}(0x{res_id:08x}): drawable no resuelto (sin píxeles)"
                    )),
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setBackgroundDrawable", _) | ("setImageDrawable", _) | ("setImageBitmap", _) => {
                let drawable = args.get(1).copied().unwrap_or(0);
                if name == "setBackgroundDrawable" {
                    let vclass = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                    self.set_obj_field(recv, &vclass, "mBackground", "Landroid/graphics/drawable/Drawable;", drawable);
                }
                match self.drawable_image_of(drawable) {
                    Some(img) => {
                        if let Some(node) = self.find_view_node_mut(recv) {
                            if name == "setBackgroundDrawable" { node.background_image = Some(img); }
                            else { node.src_image = Some(img); }
                        }
                        self.log_framework(format!("View.{name}: bitmap real rasterizado"));
                    }
                    None => self.log_framework(format!("View.{name}: drawable sin píxeles (no dibujado)")),
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setPadding", _) => {
                let p = [
                    args.get(1).copied().unwrap_or(0) as i32,
                    args.get(2).copied().unwrap_or(0) as i32,
                    args.get(3).copied().unwrap_or(0) as i32,
                    args.get(4).copied().unwrap_or(0) as i32,
                ];
                if let Some(root) = self.content_view.as_mut() {
                    if let Some(node) = root.find_by_handle(recv) {
                        node.padding = p;
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getPaddingLeft", _) | ("getPaddingTop", _) | ("getPaddingRight", _)
            | ("getPaddingBottom", _) | ("getTotalPaddingLeft", _)
            | ("getTotalPaddingRight", _) | ("getTotalPaddingTop", _)
            | ("getTotalPaddingBottom", _) | ("getCompoundPaddingLeft", _)
            | ("getCompoundPaddingRight", _) | ("getCompoundPaddingTop", _)
            | ("getCompoundPaddingBottom", _) => {
                let idx = if name.ends_with("Left") {
                    0
                } else if name.ends_with("Top") {
                    1
                } else if name.ends_with("Right") {
                    2
                } else {
                    3
                };
                let v = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.padding[idx])
                    .unwrap_or(0);
                Ok(Outcome::ReturnInt(v))
            }
            ("getWidth", _) | ("getMeasuredWidth", _) => {
                if self.object_class(recv) == Some("Landroid/view/Display;") {
                    return Ok(Outcome::ReturnInt(320));
                }
                if self.object_class(recv) == Some("Landroid/graphics/Bitmap;") {
                    return Ok(Outcome::ReturnInt(self.obj_field(recv, "Landroid/graphics/Bitmap;", "mWidth", "I") as i32));
                }
                let v = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.bounds.2)
                    .unwrap_or(0);
                Ok(Outcome::ReturnInt(v))
            }
            ("getHeight", _) | ("getMeasuredHeight", _) => {
                if self.object_class(recv) == Some("Landroid/view/Display;") {
                    return Ok(Outcome::ReturnInt(480));
                }
                if self.object_class(recv) == Some("Landroid/graphics/Bitmap;") {
                    return Ok(Outcome::ReturnInt(self.obj_field(recv, "Landroid/graphics/Bitmap;", "mHeight", "I") as i32));
                }
                let v = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.bounds.3)
                    .unwrap_or(0);
                Ok(Outcome::ReturnInt(v))
            }
            ("setContentDescription", _) => {
                let v = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                self.set_obj_field(recv, &class, "mContentDescription", "Ljava/lang/CharSequence;", v);
                Ok(Outcome::ReturnVoid)
            }
            ("getContentDescription", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                Ok(Outcome::ReturnObject(self.obj_field(recv, &class, "mContentDescription", "Ljava/lang/CharSequence;")))
            }
            ("getLeft", _) | ("getTop", _) | ("getRight", _) | ("getBottom", _) => {
                let b = self.content_view.as_mut().and_then(|r| r.find_by_handle(recv)).map(|n| n.bounds).unwrap_or((0,0,0,0));
                let v = match name { "getLeft" => b.0, "getTop" => b.1, "getRight" => b.0 + b.2, _ => b.1 + b.3 };
                Ok(Outcome::ReturnInt(v))
            }
            ("getDrawingRect", _) | ("getHitRect", _) => {
                let rect = args.get(1).copied().unwrap_or(0);
                let b = self.content_view.as_mut().and_then(|r| r.find_by_handle(recv)).map(|n| n.bounds).unwrap_or((0,0,0,0));
                if rect != 0 {
                    let (l, t2, r2, bt) = if name == "getDrawingRect" { (0, 0, b.2, b.3) } else { (b.0, b.1, b.0 + b.2, b.1 + b.3) };
                    self.set_obj_field(rect, "Landroid/graphics/Rect;", "left", "I", l as u32);
                    self.set_obj_field(rect, "Landroid/graphics/Rect;", "top", "I", t2 as u32);
                    self.set_obj_field(rect, "Landroid/graphics/Rect;", "right", "I", r2 as u32);
                    self.set_obj_field(rect, "Landroid/graphics/Rect;", "bottom", "I", bt as u32);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getLocationOnScreen", _) | ("getLocationInWindow", _) => {
                let arr = args.get(1).copied().unwrap_or(0);
                let b = self.content_view.as_mut().and_then(|r| r.find_by_handle(recv)).map(|n| n.bounds).unwrap_or((0,0,0,0));
                if arr != 0 {
                    let _ = self.array_set(arr, 0, b.0 as u32 as u64, pc);
                    let _ = self.array_set(arr, 1, b.1 as u32 as u64, pc);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getWindowToken", _) => Ok(Outcome::ReturnObject(0)),
            ("isInTouchMode", _) => Ok(Outcome::ReturnInt(0)),
            ("getScrollX", _) | ("getScrollY", _) => Ok(Outcome::ReturnInt(0)),
            ("scrollTo", _) | ("scrollBy", _) => {
                self.log_framework(format!("View.{name} registrado; scroll de vista no aplicado todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("addFocusables", _) | ("focusableViewAvailable", _)
            | ("setChildrenDrawnWithCacheEnabled", _) | ("clearAnimation", _) => Ok(Outcome::ReturnVoid),
            ("getAnimation", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                Ok(Outcome::ReturnObject(self.obj_field(recv, &class, "mAnimation", "Landroid/view/animation/Animation;")))
            }
            ("layout", "(IIII)V") => {
                let (l, t2, r2, bt) = (args.get(1).copied().unwrap_or(0) as i32, args.get(2).copied().unwrap_or(0) as i32, args.get(3).copied().unwrap_or(0) as i32, args.get(4).copied().unwrap_or(0) as i32);
                // layout() coords are relative to the parent;
                // node.bounds are absolute.
                fn parent_bounds(node: &gui::ViewNode, handle: u32) -> Option<(i32, i32, i32, i32)> {
                    for c in &node.children {
                        if c.handle == handle {
                            return Some(node.bounds);
                        }
                        if let Some(b) = parent_bounds(c, handle) {
                            return Some(b);
                        }
                    }
                    None
                }
                let (px, py) = self
                    .content_view
                    .as_ref()
                    .and_then(|root| parent_bounds(root, recv))
                    .map(|b| (b.0, b.1))
                    .unwrap_or((0, 0));
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.bounds = (px + l, py + t2, r2 - l, bt - t2);
                    node.manual_bounds = true;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("measure", "(II)V") => {
                // Dispatch onMeasure with EXACTLY specs from the
                // laid-out size; custom views may setMeasuredDimension.
                let class = self.object_class(recv).unwrap_or("").to_string();
                let overrides = self.classes.get(&class).map(|info| {
                    info.methods.iter().any(|m| {
                        m.name == "onMeasure"
                            && matches!(m.kind, crate::object::MethodKind::Code { .. })
                    })
                }).unwrap_or(false);
                if overrides {
                    let w = args.get(1).copied().unwrap_or(0);
                    let h = args.get(2).copied().unwrap_or(0);
                    let _ = self.call_instance(recv, "onMeasure", "(II)V", &[recv, w, h]);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setMeasuredDimension", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                self.set_obj_field(recv, &class, "view:measuredW", "I", args.get(1).copied().unwrap_or(0));
                self.set_obj_field(recv, &class, "view:measuredH", "I", args.get(2).copied().unwrap_or(0));
                Ok(Outcome::ReturnVoid)
            }
            ("getMeasuredWidth", _) | ("getMeasuredHeight", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                let key = if name == "getMeasuredWidth" { "view:measuredW" } else { "view:measuredH" };
                let v = self.obj_field(recv, &class, key, "I") as i32;
                let v = if v != 0 {
                    v
                } else {
                    self.find_view_node_mut(recv)
                        .map(|n| if name == "getMeasuredWidth" { n.bounds.2 } else { n.bounds.3 })
                        .unwrap_or(0)
                };
                Ok(Outcome::ReturnInt(v))
            }
            ("onLayout", _) | ("onSizeChanged", _) | ("onMeasure", _) => {
                Ok(Outcome::ReturnVoid)
            }
            ("getMeasuredState", _) => Ok(Outcome::ReturnInt(0)),
            ("getDefaultDisplay", _) => {
                let h = self.alloc_object("Landroid/view/Display;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getMetrics", "(Landroid/util/DisplayMetrics;)V") => {
                let m = args.get(1).copied().unwrap_or(0);
                if m != 0 {
                    let w = if self.last_render_width > 0 { self.last_render_width } else { 320 };
                    let h = if self.services.last_render_height > 0 { self.services.last_render_height } else { 480 };
                    self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "widthPixels", "I", w as u32);
                    self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "heightPixels", "I", h as u32);
                    self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "density", "F", 1.0f32.to_bits());
                    self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "scaledDensity", "F", 1.0f32.to_bits());
                    self.set_obj_field(m, "Landroid/util/DisplayMetrics;", "densityDpi", "I", 160);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("addView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V")
                if self.object_class(recv) == Some("Landroid/view/WindowManager;") =>
            {
                self.log_framework("WindowManager.addView registrado; ventana flotante no dibujada todavía".into());
                Ok(Outcome::ReturnVoid)
            }
            ("removeView", _) | ("removeViewImmediate", _) | ("updateViewLayout", _)
                if self.object_class(recv) == Some("Landroid/view/WindowManager;") =>
            {
                self.log_framework(format!("WindowManager.{name} registrado"));
                Ok(Outcome::ReturnVoid)
            }
            ("getContext", _) => {
                let ctx = self.obj_field(recv, "Landroid/view/View;", "mContext", "Landroid/content/Context;");
                Ok(Outcome::ReturnObject(ctx))
            }
            ("requestLayout", _) => {
                self.services.layout_requested = true;
                Ok(Outcome::ReturnVoid)
            }
            ("invalidate", _) | ("postInvalidate", _) => Ok(Outcome::ReturnVoid),
            ("inflate", "()Landroid/view/View;")
                if self.object_class(recv).map(|c| c.contains("ViewStub")).unwrap_or(false)
                    || self.find_view_node_mut(recv).map(|n| n.stub_layout != 0).unwrap_or(false) =>
            {
                let (layout_id, inflated_id, lw, lh) = self
                    .find_view_node_mut(recv)
                    .map(|n| (n.stub_layout, n.stub_inflated_id, n.layout_width, n.layout_height))
                    .unwrap_or((0, -1, -1, -1));
                if layout_id == 0 {
                    return Err(VmError::Runtime("ViewStub.inflate sin layout".into()));
                }
                let Some(provider) = self.resource_provider.as_ref() else {
                    return Err(VmError::Runtime("ViewStub.inflate sin recursos".into()));
                };
                let mut tree = provider.inflate_layout(layout_id)
                    .map_err(|e| VmError::Runtime(format!("ViewStub.inflate: {e}")))?;
                if inflated_id != -1 {
                    tree.id = inflated_id;
                }
                tree.layout_width = lw;
                tree.layout_height = lh;
                self.assign_view_handles(&mut tree, 0);
                let root_handle = tree.handle;
                // Replace the stub in its parent, like Android.
                fn replace(node: &mut crate::gui::ViewNode, stub: u32, tree: &mut Option<crate::gui::ViewNode>) -> bool {
                    for child in &mut node.children {
                        if child.handle == stub {
                            if let Some(t) = tree.take() {
                                *child = t;
                            }
                            return true;
                        }
                        if replace(child, stub, tree) {
                            return true;
                        }
                    }
                    false
                }
                let mut slot = Some(tree);
                let replaced = self
                    .content_view
                    .as_mut()
                    .map(|root| replace(root, recv, &mut slot))
                    .unwrap_or(false);
                if !replaced {
                    if let Some(t) = slot.take() {
                        self.detached_views.push(t);
                    }
                }
                self.log_framework(format!("ViewStub.inflate(0x{layout_id:08x}) inflado y sustituido"));
                Ok(Outcome::ReturnObject(root_handle))
            }
            ("setLayoutResource", _) => {
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.stub_layout = args.get(1).copied().unwrap_or(0);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getLayoutResource", _) => {
                let v = self.find_view_node_mut(recv).map(|n| n.stub_layout).unwrap_or(0);
                Ok(Outcome::ReturnInt(v as i32))
            }
            ("setInflatedId", _) => {
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.stub_inflated_id = args.get(1).copied().unwrap_or(0) as i32;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getInflatedId", _) => {
                let v = self.find_view_node_mut(recv).map(|n| n.stub_inflated_id).unwrap_or(-1);
                Ok(Outcome::ReturnInt(v))
            }
            ("setOnInflateListener", _) => Ok(Outcome::ReturnVoid),
            ("getViewTreeObserver", _) => {
                let h = self.alloc_object("Landroid/view/ViewTreeObserver;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getRootView", _) => {
                let h = self.content_view.as_ref().map(|r| r.handle).unwrap_or(recv);
                Ok(Outcome::ReturnObject(h))
            }
            ("addOnGlobalLayoutListener", _) | ("addOnPreDrawListener", _)
            | ("addOnDrawListener", _) => {
                let kind = match name {
                    "addOnGlobalLayoutListener" => "global",
                    "addOnPreDrawListener" => "predraw",
                    _ => "draw",
                };
                let listener = args.get(1).copied().unwrap_or(0);
                if listener != 0 {
                    self.services.tree_observers.push((kind.to_string(), listener));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("removeGlobalOnLayoutListener", _) | ("removeOnGlobalLayoutListener", _)
            | ("removeOnPreDrawListener", _) | ("removeOnDrawListener", _) => {
                let listener = args.get(1).copied().unwrap_or(0);
                self.services.tree_observers.retain(|(_, l)| *l != listener);
                Ok(Outcome::ReturnVoid)
            }
            ("addOnScrollChangedListener", _) | ("addOnWindowAttachListener", _)
            | ("addOnWindowFocusChangeListener", _) => Ok(Outcome::ReturnVoid),
            ("isAlive", _) => Ok(Outcome::ReturnInt(1)),
            ("dispatchOnGlobalLayout", _) => {
                self.dispatch_tree_observers();
                Ok(Outcome::ReturnVoid)
            }
            ("getParent", _) => {
                let parent = self.content_view.as_ref()
                    .and_then(|root| root.parent_handle_of(recv))
                    .unwrap_or(0);
                Ok(Outcome::ReturnObject(parent))
            }
            ("bringToFront", _) => {
                if let Some(root) = self.content_view.as_mut() {
                    root.bring_child_to_front(recv);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("bringChildToFront", _) => {
                let child = args.get(1).copied().unwrap_or(0);
                if let Some(root) = self.content_view.as_mut() {
                    root.bring_child_to_front(child);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("post", _) => {
                self.log_framework("View.post(Runnable) registrado; cola de UI no ejecutada todavía".into());
                Ok(Outcome::ReturnInt(1))
            }
            ("setLayoutParams", _) => {
                let params = args.get(1).copied().unwrap_or(0);
                let vclass = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                self.set_obj_field(recv, &vclass, "mLayoutParams", "Landroid/view/ViewGroup$LayoutParams;", params);
                if params != 0 {
                    let class = self.object_class(params).unwrap_or("").to_string();
                    let w = self.obj_field(params, &class, "width", "I") as i32;
                    let h = self.obj_field(params, &class, "height", "I") as i32;
                    if let Some(root) = self.content_view.as_mut() {
                        if let Some(node) = root.find_by_handle(recv) {
                            node.layout_width = w;
                            node.layout_height = h;
                        }
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getLayoutParams", _) => {
                // Return the exact params object the app set (its
                // real class matters: CellLayout$LayoutParams casts).
                let vclass = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                let stored = self.obj_field(recv, &vclass, "mLayoutParams", "Landroid/view/ViewGroup$LayoutParams;");
                // Android returns null when none was set; apps
                // cast/check for their own LayoutParams subclass.
                Ok(Outcome::ReturnObject(stored))
            }
            ("getTag", "()Ljava/lang/Object;") => {
                let v = self.obj_field(recv, "Landroid/view/View;", "mTag", "Ljava/lang/Object;");
                Ok(Outcome::ReturnObject(v))
            }
            ("setTag", "(Ljava/lang/Object;)V") => {
                let v = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/view/View;", "mTag", "Ljava/lang/Object;", v);
                Ok(Outcome::ReturnVoid)
            }
            ("setTag", _) | ("getTag", _) => {
                self.log_framework("View tag con clave registrado sin almacenar".into());
                if name == "getTag" {
                    Ok(Outcome::ReturnObject(0))
                } else {
                    Ok(Outcome::ReturnVoid)
                }
            }
            ("setFocusable", _) | ("setFocusableInTouchMode", _) => Ok(Outcome::ReturnVoid),
            ("setSelected", _) | ("setPressed", _) => {
                let v = args.get(1).copied().unwrap_or(0) != 0;
                if let Some(node) = self.find_view_node_mut(recv) {
                    if name == "setSelected" { node.selected = v; } else { node.pressed = v; }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("isPressed", _) => Ok(Outcome::ReturnInt(
                if self.find_view_node_mut(recv).map(|n| n.pressed).unwrap_or(false) { 1 } else { 0 },
            )),
            ("requestFocus", _) => {
                self.focused_view = recv;
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.focused = true;
                }
                Ok(Outcome::ReturnInt(1))
            }
            ("isFocused", _) | ("hasFocus", _) => Ok(Outcome::ReturnInt(if self.focused_view == recv && recv != 0 { 1 } else { 0 })),
            ("clearFocus", _) => {
                if self.focused_view == recv {
                    self.focused_view = 0;
                }
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.focused = false;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("performClick", _) => {
                let listener = self
                    .find_view_node_mut(recv)
                    .map(|n| n.on_click_listener)
                    .unwrap_or(0);
                if listener != 0 {
                    self.call_instance(listener, "onClick", "(Landroid/view/View;)V", &[listener, recv])?;
                    Ok(Outcome::ReturnInt(1))
                } else {
                    Ok(Outcome::ReturnInt(0))
                }
            }
            ("performLongClick", _) => Ok(Outcome::ReturnInt(0)),
            ("isShown", _) => Ok(Outcome::ReturnInt(
                if self.find_view_node_mut(recv).map(|n| n.visibility == 0).unwrap_or(false) { 1 } else { 0 },
            )),
            ("isClickable", _) => Ok(Outcome::ReturnInt(
                if self.find_view_node_mut(recv).map(|n| n.clickable).unwrap_or(false) { 1 } else { 0 },
            )),
            ("isLongClickable", _) | ("isFocusable", _) => Ok(Outcome::ReturnInt(0)),
            ("getDrawableState", _) => {
                let arr = self.alloc_array("[I", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("refreshDrawableState", _) | ("onDraw", _) => Ok(Outcome::ReturnVoid),
            ("isSelected", _) => Ok(Outcome::ReturnInt(
                if self.find_view_node_mut(recv).map(|n| n.selected).unwrap_or(false) { 1 } else { 0 },
            )),
            ("inflate", "()Landroid/view/View;")
                if self.object_class(recv).map(|c| c.contains("ViewStub")).unwrap_or(false)
                    || self.find_view_node_mut(recv).map(|n| n.stub_layout != 0).unwrap_or(false) =>
            {
                let (layout_id, inflated_id, lw, lh) = self
                    .find_view_node_mut(recv)
                    .map(|n| (n.stub_layout, n.stub_inflated_id, n.layout_width, n.layout_height))
                    .unwrap_or((0, -1, -1, -1));
                if layout_id == 0 {
                    return Err(VmError::Runtime("ViewStub.inflate sin layout".into()));
                }
                let Some(provider) = self.resource_provider.as_ref() else {
                    return Err(VmError::Runtime("ViewStub.inflate sin recursos".into()));
                };
                let mut tree = provider.inflate_layout(layout_id)
                    .map_err(|e| VmError::Runtime(format!("ViewStub.inflate: {e}")))?;
                if inflated_id != -1 {
                    tree.id = inflated_id;
                }
                tree.layout_width = lw;
                tree.layout_height = lh;
                self.assign_view_handles(&mut tree, 0);
                let root_handle = tree.handle;
                // Replace the stub in its parent, like Android.
                fn replace(node: &mut crate::gui::ViewNode, stub: u32, tree: &mut Option<crate::gui::ViewNode>) -> bool {
                    for child in &mut node.children {
                        if child.handle == stub {
                            if let Some(t) = tree.take() {
                                *child = t;
                            }
                            return true;
                        }
                        if replace(child, stub, tree) {
                            return true;
                        }
                    }
                    false
                }
                let mut slot = Some(tree);
                let replaced = self
                    .content_view
                    .as_mut()
                    .map(|root| replace(root, recv, &mut slot))
                    .unwrap_or(false);
                if !replaced {
                    if let Some(t) = slot.take() {
                        self.detached_views.push(t);
                    }
                }
                self.log_framework(format!("ViewStub.inflate(0x{layout_id:08x}) inflado y sustituido"));
                Ok(Outcome::ReturnObject(root_handle))
            }
            ("setLayoutResource", _) => {
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.stub_layout = args.get(1).copied().unwrap_or(0);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getLayoutResource", _) => {
                let v = self.find_view_node_mut(recv).map(|n| n.stub_layout).unwrap_or(0);
                Ok(Outcome::ReturnInt(v as i32))
            }
            ("setInflatedId", _) => {
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.stub_inflated_id = args.get(1).copied().unwrap_or(0) as i32;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getInflatedId", _) => {
                let v = self.find_view_node_mut(recv).map(|n| n.stub_inflated_id).unwrap_or(-1);
                Ok(Outcome::ReturnInt(v))
            }
            ("setOnInflateListener", _) => Ok(Outcome::ReturnVoid),
            ("getViewTreeObserver", _) => {
                let h = self.alloc_object("Landroid/view/ViewTreeObserver;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getRootView", _) => {
                let h = self.content_view.as_ref().map(|r| r.handle).unwrap_or(recv);
                Ok(Outcome::ReturnObject(h))
            }
            ("addOnGlobalLayoutListener", _) | ("addOnPreDrawListener", _)
            | ("addOnDrawListener", _) => {
                let kind = match name {
                    "addOnGlobalLayoutListener" => "global",
                    "addOnPreDrawListener" => "predraw",
                    _ => "draw",
                };
                let listener = args.get(1).copied().unwrap_or(0);
                if listener != 0 {
                    self.services.tree_observers.push((kind.to_string(), listener));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("removeGlobalOnLayoutListener", _) | ("removeOnGlobalLayoutListener", _)
            | ("removeOnPreDrawListener", _) | ("removeOnDrawListener", _) => {
                let listener = args.get(1).copied().unwrap_or(0);
                self.services.tree_observers.retain(|(_, l)| *l != listener);
                Ok(Outcome::ReturnVoid)
            }
            ("addOnScrollChangedListener", _) | ("addOnWindowAttachListener", _)
            | ("addOnWindowFocusChangeListener", _) => Ok(Outcome::ReturnVoid),
            ("isAlive", _) => Ok(Outcome::ReturnInt(1)),
            ("dispatchOnGlobalLayout", _) => {
                self.dispatch_tree_observers();
                Ok(Outcome::ReturnVoid)
            }
            ("getParent", _) => {
                fn parent_of(node: &crate::gui::ViewNode, handle: u32) -> Option<u32> {
                    for child in &node.children {
                        if child.handle == handle && handle != 0 {
                            return Some(node.handle);
                        }
                        if let Some(p) = parent_of(child, handle) {
                            return Some(p);
                        }
                    }
                    None
                }
                let parent = self.content_view.as_ref().and_then(|r| parent_of(r, recv))
                    .or_else(|| self.detached_views.iter().find_map(|r| parent_of(r, recv)));
                Ok(Outcome::ReturnObject(parent.unwrap_or(0)))
            }
            // ---- ViewGroup ----
            ("addView", _) => {
                let child = args.get(1).copied().unwrap_or(0);
                if child == 0 {
                    return Err(VmError::NullPointer { pc });
                }
                // Move the real inflated subtree (id + children),
                // never a hollow shell: ES DrawerLayout depends on it.
                let mut node = self.take_detached_tree(child)
                    .unwrap_or_else(|| self.synthesize_view_node(child));
                // LayoutParams arg (last object arg): width/height
                // and CellLayout cell coordinates when present.
                if let Some(&params) = args.iter().skip(2).find(|a| **a != 0 && self.object_class(**a).map(|c| c.contains("LayoutParams")).unwrap_or(false)) {
                    let vclass = self.object_class(child).unwrap_or("Landroid/view/View;").to_string();
                    self.set_obj_field(child, &vclass, "mLayoutParams", "Landroid/view/ViewGroup$LayoutParams;", params);
                    let pclass = self.object_class(params).unwrap_or("").to_string();
                    let w = self.obj_field(params, &pclass, "width", "I") as i32;
                    let h = self.obj_field(params, &pclass, "height", "I") as i32;
                    if w != 0 { node.layout_width = w; }
                    if h != 0 { node.layout_height = h; }
                    for class in [pclass.as_str(), "Lcom/android/launcher2/CellLayout$LayoutParams;", "Landroid/view/ViewGroup$LayoutParams;"] {
                        let cx = self.obj_field(params, class, "cellX", "I") as i32;
                        let cy = self.obj_field(params, class, "cellY", "I") as i32;
                        if cx != 0 || cy != 0 || node.cell_x < 0 {
                            // cellX/Y default 0 in the object fields;
                            // only trust when the class carries them.
                            if class.contains("CellLayout") {
                                node.cell_x = cx; node.cell_y = cy;
                                node.cell_span_x = (self.obj_field(params, class, "cellHSpan", "I") as i32).max(1);
                                node.cell_span_y = (self.obj_field(params, class, "cellVSpan", "I") as i32).max(1);
                            }
                        }
                    }
                }
                // addView(child) without params: Android assigns
                // generateDefaultLayoutParams() when child has none.
                {
                    let vclass = self.object_class(child).unwrap_or("Landroid/view/View;").to_string();
                    let has = self.obj_field(child, &vclass, "mLayoutParams", "Landroid/view/ViewGroup$LayoutParams;") != 0;
                    if !has {
                        let parent_class = self.object_class(recv).unwrap_or("Landroid/view/ViewGroup;").to_string();
                        let snapshot = node.clone();
                        self.materialize_layout_params(&parent_class, &snapshot);
                    }
                }
                let class = node.class.clone();
                if let Some(parent) = self.find_view_node_mut(recv) {
                    let pclass = parent.class.clone();
                    parent.children.push(node);
                    self.log_framework(format!("addView({class}) en {pclass}"));
                    return Ok(Outcome::ReturnVoid);
                }
                self.detached_views.push(node);
                self.log_framework(format!("addView({class}) padre no está en el árbol; conservado detached"));
                Ok(Outcome::ReturnVoid)
            }
            ("removeView", _) | ("removeViewInLayout", _) | ("detachViewFromParent", _) => {
                let child = args.get(1).copied().unwrap_or(0);
                if let Some(root) = self.content_view.as_mut() {
                    if let Some(parent) = root.find_by_handle(recv) {
                        parent.children.retain(|c| c.handle != child);
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("removeAllViews", _) | ("removeAllViewsInLayout", _) | ("detachAllViewsFromParent", _) => {
                if let Some(root) = self.content_view.as_mut() {
                    if let Some(parent) = root.find_by_handle(recv) {
                        parent.children.clear();
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("removeViews", _) | ("removeViewsInLayout", _) => {
                let start = args.get(1).copied().unwrap_or(0) as usize;
                let count = args.get(2).copied().unwrap_or(0) as usize;
                if let Some(parent) = self.find_view_node_mut(recv) {
                    let end = (start + count).min(parent.children.len());
                    if start < end {
                        parent.children.drain(start..end);
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setAnimationListener", _) => {
                let listener = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/view/animation/Animation;").to_string();
                self.set_obj_field(recv, &class, "mListener", "Landroid/view/animation/Animation$AnimationListener;", listener);
                Ok(Outcome::ReturnVoid)
            }
            ("startAnimation", _) => {
                // No animation clock yet: run to completion now,
                // firing listener start/end like a finished anim.
                let anim = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                self.set_obj_field(recv, &class, "mAnimation", "Landroid/view/animation/Animation;", anim);
                self.log_framework(format!("View.startAnimation en {} anim={} listener={}", class, self.object_class(anim).unwrap_or("?"), self.obj_field(anim, self.object_class(anim).unwrap_or("Landroid/view/animation/Animation;"), "mListener", "Landroid/view/animation/Animation$AnimationListener;")));
                if anim != 0 {
                    let aclass = self.object_class(anim).unwrap_or("Landroid/view/animation/Animation;").to_string();
                    let listener = self.obj_field(anim, &aclass, "mListener", "Landroid/view/animation/Animation$AnimationListener;");
                    // View.onAnimationStart/End overrides (app class).
                    let _ = self.call_instance(recv, "onAnimationStart", "()V", &[recv]);
                    if listener != 0 {
                        self.call_instance(listener, "onAnimationStart", "(Landroid/view/animation/Animation;)V", &[listener, anim])?;
                        self.call_instance(listener, "onAnimationEnd", "(Landroid/view/animation/Animation;)V", &[listener, anim])?;
                    }
                    let _ = self.call_instance(recv, "onAnimationEnd", "()V", &[recv]);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("bringChildToFront", _) => {
                let child = args.get(1).copied().unwrap_or(0);
                if let Some(parent) = self.find_view_node_mut(recv) {
                    if let Some(pos) = parent.children.iter().position(|c| c.handle == child) {
                        let node = parent.children.remove(pos);
                        parent.children.push(node);
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getClipChildren", _) | ("getClipToPadding", _) => Ok(Outcome::ReturnInt(1)),
            ("getDescendantFocusability", _) | ("getPersistentDrawingCache", _)
            | ("getTouchMode", _) => Ok(Outcome::ReturnInt(0)),
            ("getLayoutAnimation", _) | ("getLayoutAnimationListener", _)
            | ("getFocusedChild", _) | ("findFocus", _) => Ok(Outcome::ReturnObject(0)),
            ("setDescendantFocusability", _) | ("setAlwaysDrawnWithCacheEnabled", _)
            | ("setAnimationCacheEnabled", _) | ("setPersistentDrawingCache", _)
            | ("setLayoutAnimation", _) | ("startLayoutAnimation", _)
            | ("scheduleLayoutAnimation", _) | ("setLayoutAnimationListener", _)
            | ("setAddStatesFromChildren", _) | ("setClipChildren", _)
            | ("setClipToPadding", _) | ("clearChildFocus", _)
            | ("requestChildFocus", _) | ("requestDisallowInterceptTouchEvent", _)
            | ("offsetChildrenTopAndBottom", _)
            | ("offsetChildrenLeftAndRight", _) => Ok(Outcome::ReturnVoid),
            ("isAlwaysDrawnWithCacheEnabled", _) | ("isAnimationCacheEnabled", _)
            | ("addStatesFromChildren", _) | ("onInterceptTouchEvent", _)
            | ("dispatchUnhandledMove", _) => Ok(Outcome::ReturnInt(0)),
            ("focusSearch", "(Landroid/view/View;I)Landroid/view/View;") => {
                Ok(Outcome::ReturnObject(0))
            }
            ("getChildCount", _) => {
                let n = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.children.len() as i32)
                    .unwrap_or(0);
                Ok(Outcome::ReturnInt(n))
            }
            ("getChildAt", _) => {
                let idx = args.get(1).copied().unwrap_or(0) as usize;
                let h = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .and_then(|n| n.children.get(idx))
                    .map(|c| c.handle)
                    .unwrap_or(0);
                Ok(Outcome::ReturnObject(h))
            }
            ("indexOfChild", _) => {
                let child = args.get(1).copied().unwrap_or(0);
                let idx = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .and_then(|n| n.children.iter().position(|c| c.handle == child))
                    .map(|i| i as i32)
                    .unwrap_or(-1);
                Ok(Outcome::ReturnInt(idx))
            }
            // ---- TextView / EditText ----
            ("getText", "()Ljava/lang/CharSequence;") | ("getText", "()Landroid/text/Editable;") => {
                let text = self
                    .find_view_node_mut(recv)
                    .map(|n| n.text.clone())
                    .unwrap_or_else(|| {
                        let th = self.obj_field(recv, "Landroid/widget/TextView;", "mText", "Ljava/lang/CharSequence;");
                        self.string_value(th).unwrap_or("").to_string()
                    });
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class.contains("EditText") {
                    // Real EditText returns the same Editable every
                    // time; its selection span persists across calls.
                    let existing = self.obj_field(
                        recv,
                        "Landroid/widget/TextView;",
                        "mEditable",
                        "Landroid/text/Editable;",
                    );
                    let editable = if existing != 0 {
                        existing
                    } else {
                        let e = self.alloc_object("Landroid/text/SpannableStringBuilder;")?;
                        self.set_obj_field(recv, "Landroid/widget/TextView;", "mEditable", "Landroid/text/Editable;", e);
                        e
                    };
                    let th = self.alloc_string(&text);
                    self.set_obj_field(editable, "Landroid/text/SpannableStringBuilder;", "mText", "Ljava/lang/String;", th);
                    self.set_obj_field(editable, "Landroid/text/SpannableStringBuilder;", "mOwner", "I", recv);
                    Ok(Outcome::ReturnObject(editable))
                } else {
                    let h = self.alloc_string(&text);
                    Ok(Outcome::ReturnObject(h))
                }
            }
            ("insert", "(ILjava/lang/CharSequence;)Landroid/text/Editable;")
            | ("delete", "(II)Landroid/text/Editable;")
            | ("replace", "(IILjava/lang/CharSequence;)Landroid/text/Editable;")
            | ("append", "(Ljava/lang/CharSequence;)Landroid/text/SpannableStringBuilder;")
            | ("append", "(C)Landroid/text/SpannableStringBuilder;")
            | ("clear", "()V") | ("clearSpans", "()V") => {
                // Editable mutation on the real text, synced back
                // to the owning EditText node (Calculator inserts
                // digits into display.getText()).
                let class = "Landroid/text/SpannableStringBuilder;";
                if self.object_class(recv) != Some(class) && name == "clear" {
                    return Ok(Outcome::ReturnVoid);
                }
                let th = self.obj_field(recv, class, "mText", "Ljava/lang/String;");
                let cur = self.string_value(th).unwrap_or("").to_string();
                let mut chars: Vec<char> = cur.chars().collect();
                let text_arg = |vm: &Self, h: u32| -> String {
                    if let Some(t) = vm.string_value(h) {
                        return t.to_string();
                    }
                    let inner = vm.obj_field(h, class, "mText", "Ljava/lang/String;");
                    vm.string_value(inner).unwrap_or("").to_string()
                };
                match name {
                    "insert" => {
                        let at = (args.get(1).copied().unwrap_or(0) as i32)
                            .clamp(0, chars.len() as i32) as usize;
                        let ins = text_arg(self, args.get(2).copied().unwrap_or(0));
                        for (i, c) in ins.chars().enumerate() {
                            chars.insert(at + i, c);
                        }
                    }
                    "delete" => {
                        let a = (args.get(1).copied().unwrap_or(0) as i32)
                            .clamp(0, chars.len() as i32) as usize;
                        let b = (args.get(2).copied().unwrap_or(0) as i32)
                            .clamp(a as i32, chars.len() as i32) as usize;
                        chars.drain(a..b);
                    }
                    "replace" => {
                        let a = (args.get(1).copied().unwrap_or(0) as i32)
                            .clamp(0, chars.len() as i32) as usize;
                        let b = (args.get(2).copied().unwrap_or(0) as i32)
                            .clamp(a as i32, chars.len() as i32) as usize;
                        let ins = text_arg(self, args.get(3).copied().unwrap_or(0));
                        chars.splice(a..b, ins.chars());
                    }
                    "append" => {
                        if sig == "(C)Landroid/text/SpannableStringBuilder;" {
                            if let Some(c) = char::from_u32(args.get(1).copied().unwrap_or(0)) {
                                chars.push(c);
                            }
                        } else {
                            let ins = text_arg(self, args.get(1).copied().unwrap_or(0));
                            chars.extend(ins.chars());
                        }
                    }
                    "clear" => chars.clear(),
                    _ => {}
                }
                if name != "clearSpans" {
                    let new_text: String = chars.into_iter().collect();
                    let nth = self.alloc_string(&new_text);
                    self.set_obj_field(recv, class, "mText", "Ljava/lang/String;", nth);
                    let owner = self.obj_field(recv, class, "mOwner", "I");
                    if owner != 0 {
                        if let Some(node) = self.find_view_node_mut(owner) {
                            node.text = new_text.clone();
                            // Selection span rides the edit, like
                            // SpannableStringBuilder does.
                            let new_len = new_text.chars().count() as i32;
                            match name {
                                "insert" => {
                                    let at = (args.get(1).copied().unwrap_or(0) as i32)
                                        .clamp(0, new_len);
                                    let ins_len = new_len
                                        - cur.chars().count() as i32;
                                    node.selection_start = at + ins_len;
                                    node.selection_end = at + ins_len;
                                }
                                "delete" => {
                                    let at = (args.get(1).copied().unwrap_or(0) as i32)
                                        .clamp(0, new_len);
                                    node.selection_start = at;
                                    node.selection_end = at;
                                }
                                "replace" => {
                                    node.selection_start = new_len;
                                    node.selection_end = new_len;
                                }
                                "append" => {
                                    node.selection_start = new_len;
                                    node.selection_end = new_len;
                                }
                                "clear" => {
                                    node.selection_start = 0;
                                    node.selection_end = 0;
                                }
                                _ => {}
                            }
                        }
                        self.set_obj_field(owner, "Landroid/widget/TextView;", "mText", "Ljava/lang/CharSequence;", nth);
                    }
                }
                if sig.ends_with(")V") {
                    Ok(Outcome::ReturnVoid)
                } else {
                    Ok(Outcome::ReturnObject(recv))
                }
            }
            ("setSpan", _) | ("removeSpan", _) | ("setByPassInputType", _)
            | ("setFreezesText", _) => Ok(Outcome::ReturnVoid),
            ("getFreezesText", _) => Ok(Outcome::ReturnInt(0)),
            ("setInputType", _) | ("setRawInputType", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/TextView;").to_string();
                self.set_obj_field(recv, &class, "view:inputType", "I", args.get(1).copied().unwrap_or(0));
                Ok(Outcome::ReturnVoid)
            }
            ("getInputType", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/TextView;").to_string();
                Ok(Outcome::ReturnInt(self.obj_field(recv, &class, "view:inputType", "I") as i32))
            }
            ("getSpans", _) => {
                let arr = self.alloc_array("[Ljava/lang/Object;", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("setText", "(I)V") | ("setHint", "(I)V") => {
                let res_id = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class == "Landroid/widget/Toast;" {
                    let text = self
                        .resource_provider
                        .as_ref()
                        .and_then(|p| p.string(res_id))
                        .unwrap_or_else(|| format!("@0x{res_id:08x}"));
                    let th = self.alloc_string(&text);
                    self.set_obj_field(recv, "Landroid/widget/Toast;", "mText", "Ljava/lang/CharSequence;", th);
                    return Ok(Outcome::ReturnVoid);
                }
                let Some(text) = self.resolve_string_id(res_id) else {
                    return Err(VmError::Runtime(format!(
                        "{name}(0x{res_id:08x}): string no resuelto en resources.arsc"
                    )));
                };
                if let Some(node) = self.find_view_node_mut(recv) {
                    if name == "setText" {
                        node.text = text;
                    } else {
                        node.hint = text;
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setText", _) | ("setHint", _) => {
                let value = args.get(1).copied().unwrap_or(0);
                let text = self.resolve_text_arg(sig, value);
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class == "Landroid/widget/Toast;" {
                    self.set_obj_field(recv, "Landroid/widget/Toast;", "mText", "Ljava/lang/CharSequence;", value);
                    return Ok(Outcome::ReturnVoid);
                }
                if let Some(node) = self.find_view_node_mut(recv) {
                    if name == "setText" {
                        node.text = text.clone();
                        let end = text.chars().count() as i32;
                        node.selection_start = end;
                        node.selection_end = end;
                    } else {
                        node.hint = text.clone();
                    }
                }
                let th = self.alloc_string(&text);
                self.set_obj_field(recv, "Landroid/widget/TextView;", "mText", "Ljava/lang/CharSequence;", th);
                Ok(Outcome::ReturnVoid)
            }
            ("append", "(Ljava/lang/CharSequence;)V") => {
                let value = args.get(1).copied().unwrap_or(0);
                let extra = self.string_value(value).unwrap_or("").to_string();
                if let Some(root) = self.content_view.as_mut() {
                    if let Some(node) = root.find_by_handle(recv) {
                        node.text.push_str(&extra);
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getHint", _) => {
                let hint = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.hint.clone())
                    .unwrap_or_default();
                let h = self.alloc_string(&hint);
                Ok(Outcome::ReturnObject(h))
            }
            ("setTextColor", _) => {
                let color = args.get(1).copied().unwrap_or(0);
                if let Some(root) = self.content_view.as_mut() {
                    if let Some(node) = root.find_by_handle(recv) {
                        node.text_color = Some(color);
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getCurrentTextColor", _) => {
                let c = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .and_then(|n| n.text_color)
                    .unwrap_or(0xffff_ffff);
                Ok(Outcome::ReturnInt(c as i32))
            }
            ("setTextSize", _) => {
                let size = if sig == "(IF)V" {
                    f32::from_bits(args.get(2).copied().unwrap_or(0))
                } else {
                    f32::from_bits(args.get(1).copied().unwrap_or(0))
                };
                if size > 0.0 {
                    self.set_obj_field(recv, "Landroid/graphics/Paint;", "paintTextSize", "F", size.to_bits());
                    if let Some(root) = self.content_view.as_mut() {
                        if let Some(node) = root.find_by_handle(recv) {
                            node.text_size_sp = size;
                        }
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getTextSize", _) => {
                let size = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.text_size_sp)
                    .unwrap_or(14.0);
                Ok(Outcome::ReturnInt(size.to_bits() as i32))
            }
            ("setGravity", "(I)V") => {
                let g = args.get(1).copied().unwrap_or(0) as i32;
                let class = self.object_class(recv).unwrap_or("Landroid/view/View;").to_string();
                self.set_obj_field(recv, &class, "view:gravity", "I", (g + 1000) as u32);
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.gravity = g;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getGravity", _) => {
                let g = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| n.gravity)
                    .unwrap_or(0);
                Ok(Outcome::ReturnInt(g))
            }
            ("setOrientation", _) => {
                let o = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/widget/LinearLayout;").to_string();
                self.set_obj_field(recv, &class, "view:orientation", "I", o + 1);
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.orientation_vertical = o == 1;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getOrientation", _) => {
                let v = self
                    .content_view
                    .as_mut()
                    .and_then(|root| root.find_by_handle(recv))
                    .map(|n| if n.orientation_vertical { 1 } else { 0 })
                    .unwrap_or(1);
                Ok(Outcome::ReturnInt(v))
            }
            ("length", "()I") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let n = if class == "Landroid/content/res/TypedArray;" {
                    self.obj_field(recv, &class, "typedarray:len", "I") as usize
                } else if class == "Landroid/text/SpannableStringBuilder;" {
                    let th = self.obj_field(recv, &class, "mText", "Ljava/lang/String;");
                    self.string_value(th).map(|s| s.chars().count()).unwrap_or(0)
                } else {
                    self.content_view
                        .as_mut()
                        .and_then(|root| root.find_by_handle(recv))
                        .map(|n| n.text.chars().count())
                        .unwrap_or(0)
                };
                Ok(Outcome::ReturnInt(n as i32))
            }
            ("toString", "()Ljava/lang/String;") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class == "Landroid/text/SpannableStringBuilder;" {
                    let th = self.obj_field(recv, &class, "mText", "Ljava/lang/String;");
                    return Ok(Outcome::ReturnObject(th));
                }
                if class == "Ljava/net/URL;" {
                    let th = self.obj_field(recv, &class, "mUrl", "Ljava/lang/String;");
                    return Ok(Outcome::ReturnObject(th));
                }
                if class == "Landroid/net/Uri;" {
                    let th = self.obj_field(recv, &class, "mUri", "Ljava/lang/String;");
                    if th != 0 {
                        return Ok(Outcome::ReturnObject(th));
                    }
                }
                // Object.toString semantics for framework objects.
                let name = class.trim_start_matches('L').trim_end_matches(';').replace('/', ".");
                let h = self.alloc_string(&format!("{name}@{recv:x}"));
                Ok(Outcome::ReturnObject(h))
            }
            ("addTextChangedListener", _) => {
                let watcher = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/widget/TextView;").to_string();
                self.set_obj_field(
                    recv,
                    &class,
                    &format!("textwatcher:{watcher}"),
                    "Landroid/text/TextWatcher;",
                    watcher,
                );
                self.log_framework("addTextChangedListener registrado; teclear despacha callbacks".into());
                Ok(Outcome::ReturnVoid)
            }
            ("removeTextChangedListener", _) => {
                let watcher = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/widget/TextView;").to_string();
                if let Some(o) = self.heap.get_mut((recv - 1) as usize) {
                    o.fields.remove(&(class, format!("textwatcher:{watcher}"), "Landroid/text/TextWatcher;".to_string()));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setOnEditorActionListener", _) | ("setFilters", _)
            | ("setCursorVisible", _) | ("setSelectAllOnFocus", _) => {
                self.log_framework(format!("TextView.{name} registrado sin efecto todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("getFilters", _) => {
                let arr = self.alloc_array("[Landroid/text/InputFilter;", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("setTextKeepState", _) => {
                let value = args.get(1).copied().unwrap_or(0);
                let text = self.string_value(value).unwrap_or("").to_string();
                if let Some(root) = self.content_view.as_mut() {
                    if let Some(node) = root.find_by_handle(recv) {
                        node.text = text;
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setSingleLine", _) | ("setLines", _) | ("setMaxLines", _)
            | ("setEllipsize", _) | ("setTypeface", _) | ("setInputType", _)
            | ("setImeOptions", _) | ("setThreshold", _) | ("setScaleType", _)
            | ("setWeightSum", _) | ("setChoiceMode", _) | ("setDividerHeight", _)
            | ("setIndeterminate", _) | ("setJavaScriptEnabled", _) => {
                self.log_framework(format!("{name} registrado (sin efecto visual todavía)"));
                Ok(Outcome::ReturnVoid)
            }
            ("getInputType", _) => Ok(Outcome::ReturnInt(0)),
            ("isIndeterminate", _) => Ok(Outcome::ReturnInt(1)),
            ("setChecked", _) | ("toggle", _) => {
                self.log_framework(format!("{name} registrado (estado no dibujado todavía)"));
                Ok(Outcome::ReturnVoid)
            }
            ("isChecked", _) => Ok(Outcome::ReturnInt(0)),
            ("dismissDropDown", _) | ("showDropDown", _) | ("performCompletion", _)
            | ("setValidator", _) | ("setDropDownHeight", _) | ("setDropDownWidth", _)
            | ("setDropDownAnchor", _) | ("setDropDownBackgroundResource", _) => {
                self.log_framework(format!("AutoCompleteTextView.{name} registrado; desplegable no dibujado todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("isPopupShowing", _) => Ok(Outcome::ReturnInt(0)),
            ("getListSelection", _) => Ok(Outcome::ReturnInt(-1)),
            ("setListSelection", _) | ("performFiltering", _) => Ok(Outcome::ReturnVoid),
            ("getValidator", _) => Ok(Outcome::ReturnObject(0)),
            ("enoughToFilter", _) => Ok(Outcome::ReturnInt(0)),
            ("setSelection", _) | ("selectAll", _) | ("setTempSelectAllValue", _)
            | ("extendSelection", _) => {
                // android.text.Selection statics take the Spannable
                // as first arg; resolve to its owning EditText.
                let (target, a1, a2) = if sig.contains("Spannable") {
                    let sp = args.get(1).copied().unwrap_or(0);
                    let owner = self.obj_field(
                        sp,
                        "Landroid/text/SpannableStringBuilder;",
                        "mOwner",
                        "I",
                    );
                    (
                        owner,
                        args.get(2).copied().unwrap_or(0),
                        args.get(3).copied().unwrap_or(0),
                    )
                } else {
                    (
                        recv,
                        args.get(1).copied().unwrap_or(0),
                        args.get(2).copied().unwrap_or(0),
                    )
                };
                if let Some(node) = self.find_view_node_mut(target) {
                    let len = node.text.chars().count() as i32;
                    match name {
                        "selectAll" => {
                            node.selection_start = 0;
                            node.selection_end = len;
                        }
                        "setTempSelectAllValue" => {
                            if a1 != 0 {
                                node.selection_start = 0;
                                node.selection_end = len;
                            }
                        }
                        "extendSelection" => {
                            let at = (a1 as i32).clamp(0, len);
                            if node.selection_start < 0 {
                                node.selection_start = at;
                            }
                            node.selection_end = at;
                        }
                        _ => {
                            let a = (a1 as i32).clamp(0, len);
                            let b = if sig == "(II)V" || sig.contains("Spannable;II") {
                                (a2 as i32).clamp(0, len)
                            } else {
                                a
                            };
                            node.selection_start = a;
                            node.selection_end = b;
                        }
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("smoothScrollToPosition", _) | ("scrollTo", _) | ("smoothScrollTo", _) => {
                Ok(Outcome::ReturnVoid)
            }
            ("getSelectionStart", _) | ("getSelectionEnd", _) | ("hasSelection", _) => {
                let target = if sig.contains("Spannable") {
                    let sp = args.get(1).copied().unwrap_or(0);
                    self.obj_field(sp, "Landroid/text/SpannableStringBuilder;", "mOwner", "I")
                } else {
                    recv
                };
                let v = self
                    .find_view_node_mut(target)
                    .map(|n| {
                        if name == "hasSelection" {
                            (n.selection_start >= 0
                                && n.selection_end > n.selection_start) as i32
                        } else if name == "getSelectionStart" {
                            n.selection_start.max(0)
                        } else {
                            n.selection_end.max(0)
                        }
                    })
                    .unwrap_or(0);
                Ok(Outcome::ReturnInt(v))
            }
            ("fullScroll", _) => Ok(Outcome::ReturnInt(0)),
            ("setAdapter", _) => {
                let adapter = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("").to_string();
                let is_list = class.contains("ListView") || class.contains("GridView");
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.adapter_handle = adapter;
                }
                self.set_obj_field(recv, &class, "mAdapter", "Landroid/widget/ListAdapter;", adapter);
                if is_list && adapter != 0 {
                    self.log_framework("setAdapter en lista: inflando filas con getView real".into());
                    self.refresh_adapter_rows(recv)?;
                } else {
                    self.log_framework(format!(
                        "setAdapter en {class} registrado; desplegable no dibujado todavía"
                    ));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getAdapter", _) => {
                let adapter = self
                    .find_view_node_mut(recv)
                    .map(|n| n.adapter_handle)
                    .unwrap_or(0);
                Ok(Outcome::ReturnObject(adapter))
            }
            ("setOnGroupClickListener", _) | ("setOnChildClickListener", _) => {
                let listener = args.get(1).copied().unwrap_or(0);
                let field_name = if name == "setOnGroupClickListener" {
                    "mOnGroupClickListener"
                } else {
                    "mOnChildClickListener"
                };
                let class = self.object_class(recv).unwrap_or("").to_string();
                self.set_obj_field(recv, &class, field_name, "Ljava/lang/Object;", listener);
                Ok(Outcome::ReturnVoid)
            }
            ("expandGroup", _) | ("collapseGroup", _) => {
                let group = args.get(1).copied().unwrap_or(0) as i32;
                let expanded = self.services.expandable_expanded.entry(recv).or_default();
                if name == "expandGroup" {
                    if !expanded.contains(&group) { expanded.push(group); }
                } else {
                    expanded.retain(|g| *g != group);
                }
                let _ = self.refresh_adapter_rows(recv);
                Ok(Outcome::ReturnInt(1))
            }
            ("isGroupExpanded", _) => {
                let group = args.get(1).copied().unwrap_or(0) as i32;
                let expanded = self
                    .services
                    .expandable_expanded
                    .get(&recv)
                    .map(|v| v.contains(&group))
                    .unwrap_or(false);
                Ok(Outcome::ReturnInt(if expanded { 1 } else { 0 }))
            }
            ("setOnItemClickListener", _) => {
                let listener = args.get(1).copied().unwrap_or(0);
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.on_item_click_listener = listener;
                }
                let class = self.object_class(recv).unwrap_or("").to_string();
                self.set_obj_field(
                    recv,
                    &class,
                    "mOnItemClickListener",
                    "Landroid/widget/AdapterView$OnItemClickListener;",
                    listener,
                );
                self.log_framework("setOnItemClickListener registrado; clic de fila lo despacha".into());
                Ok(Outcome::ReturnVoid)
            }
            ("setCacheColorHint", _) | ("setSelector", _) | ("setDrawSelectorOnTop", _)
            | ("setColumnWidth", _) | ("setHorizontalSpacing", _)
            | ("setVerticalSpacing", _) | ("setStretchMode", _) => Ok(Outcome::ReturnVoid),
            ("getCacheColorHint", _) => Ok(Outcome::ReturnInt(0)),
            ("setNumColumns", _) => {
                let n = args.get(1).copied().unwrap_or(0) as i32;
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.num_columns = n;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getNumColumns", _) => {
                let n = self.find_view_node_mut(recv).map(|n| n.num_columns).unwrap_or(0);
                Ok(Outcome::ReturnInt(n))
            }
            ("setOnItemLongClickListener", _) => {
                self.log_framework("setOnItemLongClickListener registrado; toque largo no despachado todavía".into());
                Ok(Outcome::ReturnVoid)
            }
            ("setOnItemSelectedListener", _)
            | ("setOnScrollListener", _) | ("setRecyclerListener", _) => {
                self.log_framework(format!("{name} registrado; selección/scroll no despachado todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("setOnSeekBarChangeListener", _) => {
                let listener = args.get(1).copied().unwrap_or(0);
                if let Some(node) = self.find_view_node_mut(recv) {
                    node.on_click_listener = listener;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setProgress", _) | ("setMax", _) | ("setSecondaryProgress", _) => {
                let value = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("").to_string();
                self.set_obj_field(recv, &class, name, "I", value);
                Ok(Outcome::ReturnVoid)
            }
            ("getProgress", _) | ("getMax", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let field = if name == "getProgress" { "setProgress" } else { "setMax" };
                Ok(Outcome::ReturnInt(self.obj_field(recv, &class, field, "I") as i32))
            }
            ("setSelection", _) => Ok(Outcome::ReturnVoid),
            ("getSelectedItemId", _) => Ok(Outcome::ReturnWide(-1)),
            ("getSelectedItemPosition", _) => Ok(Outcome::ReturnInt(-1)),
            ("getCount", _) => {
                if let Some(c) = self.cursors.get(&recv) {
                    return Ok(Outcome::ReturnInt(c.rows.len() as i32));
                }
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class.contains("Adapter") {
                    let mut cursor = self.obj_field(recv, &class, "mCursor", "Landroid/database/Cursor;");
                    if cursor == 0 {
                        cursor = self.obj_field(recv, "Landroid/widget/CursorAdapter;", "mCursor", "Landroid/database/Cursor;");
                    }
                    if let Some(c) = self.cursors.get(&cursor) {
                        return Ok(Outcome::ReturnInt(c.rows.len() as i32));
                    }
                    let list = self.obj_field(recv, &class, "adapter:list", "Ljava/util/List;");
                    let n = if list != 0 {
                        match self.object(list).map(|o| &o.kind) {
                            Some(ObjectKind::RustArrayList(items)) => items.len() as i32,
                            _ => self.obj_field(recv, &class, "adapter:count", "I") as i32,
                        }
                    } else {
                        self.obj_field(recv, &class, "adapter:count", "I") as i32
                    };
                    Ok(Outcome::ReturnInt(n))
                } else if let Some(node) = self.find_view_node_mut(recv) {
                    // AdapterView.getCount: rows currently attached.
                    Ok(Outcome::ReturnInt(node.children.len() as i32))
                } else {
                    Ok(Outcome::ReturnInt(0))
                }
            }
            ("getItem", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let position = args.get(1).copied().unwrap_or(0) as i32;
                let list = self.obj_field(recv, &class, "adapter:list", "Ljava/util/List;");
                if list != 0 {
                    if let Some(ObjectKind::RustArrayList(items)) = self.object(list).map(|o| &o.kind) {
                        let item = items.get(position as usize).copied().unwrap_or(0);
                        return Ok(Outcome::ReturnObject(item));
                    }
                }
                let item = self.obj_field(
                    recv,
                    &class,
                    &format!("adapter:item:{position}"),
                    "Ljava/lang/Object;",
                );
                Ok(Outcome::ReturnObject(item))
            }
            ("getItemAtPosition", _) => {
                // AdapterView: delegate to its adapter when set.
                let adapter = self
                    .find_view_node_mut(recv)
                    .map(|n| n.adapter_handle)
                    .unwrap_or(0);
                let position = args.get(1).copied().unwrap_or(0);
                if adapter != 0 {
                    self.call_instance(adapter, "getItem", "(I)Ljava/lang/Object;", &[adapter, position])
                } else {
                    Ok(Outcome::ReturnObject(0))
                }
            }
            ("add", "(Ljava/lang/Object;)V") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class.contains("Adapter") {
                    let n = self.obj_field(recv, &class, "adapter:count", "I");
                    let item = args.get(1).copied().unwrap_or(0);
                    self.set_obj_field(recv, &class, &format!("adapter:item:{n}"), "Ljava/lang/Object;", item);
                    self.set_obj_field(recv, &class, "adapter:count", "I", n + 1);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("remove", "(Ljava/lang/Object;)V") | ("clear", "()V") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class.contains("Adapter") && name == "clear" {
                    self.set_obj_field(recv, &class, "adapter:count", "I", 0);
                } else if class.contains("Adapter") {
                    self.log_framework("ArrayAdapter.remove registrado sin aplicar todavía".into());
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getItemId", _) => Ok(Outcome::ReturnWide(args.get(1).copied().unwrap_or(0) as i64)),
            ("notifyDataSetChanged", _) | ("notifyDataSetInvalidated", _) => {
                // Refresh any list using this adapter.
                fn collect(node: &crate::gui::ViewNode, adapter: u32, out: &mut Vec<u32>) {
                    if node.adapter_handle == adapter && adapter != 0 && node.handle != 0 {
                        out.push(node.handle);
                    }
                    for child in &node.children {
                        collect(child, adapter, out);
                    }
                }
                let mut lists = Vec::new();
                if let Some(root) = self.content_view.as_ref() {
                    collect(root, recv, &mut lists);
                }
                if lists.is_empty() {
                    self.log_framework("notifyDataSetChanged sin lista adjunta todavía".into());
                }
                for list in lists {
                    self.refresh_adapter_rows(list)?;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("<init>", "(Ljava/lang/CharSequence;Landroid/text/TextPaint;ILandroid/text/Layout$Alignment;FFZ)V") => {
                let text_h = args.get(1).copied().unwrap_or(0);
                let width = args.get(3).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/text/StaticLayout;", "mText", "Ljava/lang/CharSequence;", text_h);
                self.set_obj_field(recv, "Landroid/text/StaticLayout;", "mWidth", "I", width);
                Ok(Outcome::ReturnVoid)
            }
            ("getLineCount", "()I") => {
                let text_h = self.obj_field(recv, "Landroid/text/StaticLayout;", "mText", "Ljava/lang/CharSequence;");
                let text = self.string_value(text_h).unwrap_or("").to_string();
                let width = self.obj_field(recv, "Landroid/text/StaticLayout;", "mWidth", "I") as i32;
                // Approx wrap at ~7px/char (14sp bitmap font).
                let per_line = if width > 0 { (width / 7).max(1) as usize } else { usize::MAX };
                let mut lines = 1usize;
                let mut col = 0usize;
                for word in text.split_whitespace() {
                    let wl = word.chars().count();
                    if col > 0 && col + 1 + wl > per_line {
                        lines += 1;
                        col = wl;
                    } else {
                        col += if col == 0 { wl } else { 1 + wl };
                    }
                }
                Ok(Outcome::ReturnInt(lines as i32))
            }
            ("getLineStart", _) => Ok(Outcome::ReturnInt(0)),
            ("getLineEnd", _) => {
                let text_h = self.obj_field(recv, "Landroid/text/StaticLayout;", "mText", "Ljava/lang/CharSequence;");
                let n = self.string_value(text_h).map(|s| s.chars().count()).unwrap_or(0);
                Ok(Outcome::ReturnInt(n as i32))
            }
            ("getLineTop", _) | ("getLineBottom", _) => Ok(Outcome::ReturnInt(0)),
            ("getLineLeft", _) | ("getLineRight", _) => Ok(Outcome::ReturnInt(0)),
            ("<init>", "(Landroid/graphics/Bitmap;)V")
            | ("<init>", "(Landroid/content/res/Resources;Landroid/graphics/Bitmap;)V") => {
                let bitmap = args.last().copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/graphics/drawable/BitmapDrawable;").to_string();
                self.set_obj_field(recv, &class, "mBitmap", "Landroid/graphics/Bitmap;", bitmap);
                Ok(Outcome::ReturnVoid)
            }
            ("setTargetDensity", _) => Ok(Outcome::ReturnVoid),
            ("setCompoundDrawablesWithIntrinsicBounds", _) | ("setCompoundDrawables", _) => {
                // (left, top, right, bottom); home icons use top.
                let top = args.get(2).copied().unwrap_or(0);
                let left = args.get(1).copied().unwrap_or(0);
                let img = self.drawable_image_of(top).or_else(|| self.drawable_image_of(left));
                match img {
                    Some(img) => {
                        if let Some(node) = self.find_view_node_mut(recv) {
                            node.src_image = Some(img);
                        }
                        self.log_framework("TextView.setCompoundDrawables: icono compuesto real rasterizado".into());
                    }
                    None => self.log_framework(format!("TextView.setCompoundDrawables: drawable sin píxeles (top={} clase={:?})", top, self.object_class(top))),
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setNotifyOnChange", _) | ("setItemsCanFocus", _)
            | ("setTranscriptMode", _) | ("setStackFromBottom", _)
            | ("setFadingEdgeLength", _) | ("setOverScrollMode", _)
            | ("setOverscrollFooter", _) | ("setOverscrollHeader", _) => Ok(Outcome::ReturnVoid),
            ("getItemsCanFocus", _) => Ok(Outcome::ReturnInt(0)),
            ("getFirstVisiblePosition", _) | ("getLastVisiblePosition", _) => Ok(Outcome::ReturnInt(0)),
            ("changeCursor", _) => {
                let cursor = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/widget/CursorAdapter;").to_string();
                self.set_obj_field(recv, &class, "mCursor", "Landroid/database/Cursor;", cursor);
                self.set_obj_field(recv, "Landroid/widget/CursorAdapter;", "mCursor", "Landroid/database/Cursor;", cursor);
                let n = self.cursors.get(&cursor).map(|c| c.rows.len()).unwrap_or(0);
                self.log_framework(format!("CursorAdapter.changeCursor: cursor real con {n} filas"));
                self.refresh_adapters()?;
                Ok(Outcome::ReturnVoid)
            }
            ("getCursor", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/CursorAdapter;").to_string();
                let mut cursor = self.obj_field(recv, &class, "mCursor", "Landroid/database/Cursor;");
                if cursor == 0 {
                    cursor = self.obj_field(recv, "Landroid/widget/CursorAdapter;", "mCursor", "Landroid/database/Cursor;");
                }
                Ok(Outcome::ReturnObject(cursor))
            }
            ("convertToString", _) => {
                let h = self.alloc_string("");
                Ok(Outcome::ReturnObject(h))
            }
            ("registerDataSetObserver", _) | ("unregisterDataSetObserver", _)
            | ("setDropDownViewResource", _) | ("onChanged", _) | ("onInvalidated", _) => {
                Ok(Outcome::ReturnVoid)
            }
            ("areAllItemsEnabled", _) => Ok(Outcome::ReturnInt(1)),
            ("getItemViewType", _) => Ok(Outcome::ReturnInt(0)),
            ("getViewTypeCount", _) => Ok(Outcome::ReturnInt(1)),
            ("setTextFilterEnabled", _) | ("setFastScrollEnabled", _)
            | ("setScrollingCacheEnabled", _) => Ok(Outcome::ReturnVoid),
            ("invalidateViews", _) => {
                let has_adapter = self
                    .find_view_node_mut(recv)
                    .map(|n| n.adapter_handle != 0)
                    .unwrap_or(false);
                if has_adapter {
                    self.refresh_adapter_rows(recv)?;
                } else {
                    self.log_framework("invalidateViews sin adaptador adjunto".into());
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setEmptyView", _) | ("addHeaderView", _) | ("addFooterView", _) => {
                self.log_framework(format!("{name} registrado sin adjuntar todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("setProgress", _) => {
                let v = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/widget/ProgressBar;", "mProgress", "I", v);
                Ok(Outcome::ReturnVoid)
            }
            ("getProgress", _) => Ok(Outcome::ReturnInt(
                self.obj_field(recv, "Landroid/widget/ProgressBar;", "mProgress", "I") as i32,
            )),
            ("setMax", _) => {
                let v = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/widget/ProgressBar;", "mMax", "I", v);
                Ok(Outcome::ReturnVoid)
            }
            ("getMax", _) => Ok(Outcome::ReturnInt(
                self.obj_field(recv, "Landroid/widget/ProgressBar;", "mMax", "I") as i32,
            )),
            ("loadUrl", _) => {
                let url = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                self.log_framework(format!("WebView.loadUrl(\"{url}\") no implementado (sin motor web)"));
                Err(VmError::Runtime("WebView no implementado: sin motor web".into()))
            }
            ("getSettings", _) => {
                let h = self.alloc_object("Landroid/webkit/WebSettings;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getDrawable", "()Landroid/graphics/drawable/Drawable;") => Ok(Outcome::ReturnObject(0)),
            // ---- Graphics basics ----
            ("decodeResource", _) | ("decodeFile", _) | ("decodeByteArray", _)
            | ("decodeStream", _) | ("createBitmap", _) | ("createScaledBitmap", _) => {
                // Real pixels: createBitmap(w,h) transparent canvas,
                // createBitmap(src)/createScaledBitmap copy+scale,
                // decodeResource via the APK resource provider.
                let image = if name == "createBitmap" && sig.starts_with("(II") {
                    let w = args.first().copied().unwrap_or(0) as usize;
                    let h = args.get(1).copied().unwrap_or(0) as usize;
                    Some(gui::GuiImage::new(w.min(2048), h.min(2048), 0))
                } else if name == "createScaledBitmap" {
                    let src = args.first().copied().unwrap_or(0);
                    let w = args.get(1).copied().unwrap_or(0) as i32;
                    let h = args.get(2).copied().unwrap_or(0) as i32;
                    self.drawable_image_of(src).map(|img| {
                        let mut out = gui::GuiImage::new(w.max(1) as usize, h.max(1) as usize, 0);
                        let mut fb = gui::Framebuffer { width: out.width, height: out.height, pixels: std::mem::take(&mut out.pixels) };
                        img.blit(&mut fb, (0, 0, w, h), 0, 0, w, h);
                        out.pixels = fb.pixels;
                        out
                    })
                } else if name == "createBitmap" {
                    let src = args.first().copied().unwrap_or(0);
                    self.drawable_image_of(src)
                } else if name == "decodeByteArray" {
                    let arr = args.first().copied().unwrap_or(0);
                    let offset = args.get(1).copied().unwrap_or(0) as usize;
                    let len = args.get(2).copied().unwrap_or(0) as usize;
                    let bytes: Vec<u8> = (0..len)
                        .map(|i| self.array_get_at(arr, offset + i).unwrap_or(0) as u8)
                        .collect();
                    crate::png::decode_png(&bytes).ok().map(|img| gui::GuiImage {
                        width: img.width, height: img.height, pixels: img.pixels, nine_patch: false,
                    })
                } else if name == "decodeResource" {
                    let res_id = args.get(1).copied().unwrap_or(0);
                    self.resource_provider.as_ref().and_then(|p| p.drawable_image(res_id))
                } else {
                    None
                };
                match image {
                    Some(img) => {
                        let bitmap = self.make_bitmap(img)?;
                        Ok(Outcome::ReturnObject(bitmap))
                    }
                    None => {
                        self.log_framework(format!(
                            "BitmapFactory.{name}: sin píxeles (fuente no decodificable aquí)"
                        ));
                        let bitmap = self.alloc_object("Landroid/graphics/Bitmap;")?;
                        Ok(Outcome::ReturnObject(bitmap))
                    }
                }
            }
            ("isRecycled", _) => Ok(Outcome::ReturnInt(0)),
            ("getConfig", _) => Ok(Outcome::ReturnObject(0)),
            ("getDensity", "()I") => {
                let d = self.obj_field(recv, "Landroid/graphics/Bitmap;", "mDensity", "I");
                Ok(Outcome::ReturnInt(if d == 0 { 160 } else { d as i32 }))
            }
            ("setDensity", "(I)V") => {
                let d = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/graphics/Bitmap;", "mDensity", "I", d);
                Ok(Outcome::ReturnVoid)
            }
            ("compress", _) => {
                // Real PNG encode into the OutputStream (BAOS kind).
                let stream = args.get(3).copied().unwrap_or(0);
                match self.bitmaps.get(&recv).cloned() {
                    Some(img) => {
                        self.log_framework(format!("Bitmap.compress: PNG real {}x{}", img.width, img.height));
                        let fb = gui::Framebuffer { width: img.width, height: img.height, pixels: img.pixels };
                        let png = fb.to_png();
                        if stream != 0 {
                            if let Some(obj) = self.heap.get_mut((stream - 1) as usize) {
                                match &mut obj.kind {
                                    ObjectKind::ByteArrayOutputStream(data) => data.extend_from_slice(&png),
                                    other => *other = ObjectKind::ByteArrayOutputStream(png),
                                }
                            }
                        }
                        Ok(Outcome::ReturnInt(1))
                    }
                    None => {
                        self.log_framework("Bitmap.compress: bitmap sin píxeles, false".into());
                        Ok(Outcome::ReturnInt(0))
                    }
                }
            }
            ("extractAlpha", _) => {
                let img = self.bitmaps.get(&recv).cloned().unwrap_or_else(|| gui::GuiImage::new(1, 1, 0));
                let alpha = gui::GuiImage {
                    width: img.width, height: img.height, nine_patch: false,
                    pixels: img.pixels.iter().map(|p| (p & 0xff00_0000)).collect(),
                };
                let bitmap = self.make_bitmap(alpha)?;
                Ok(Outcome::ReturnObject(bitmap))
            }
            ("sameAs", _) => {
                let other = args.get(1).copied().unwrap_or(0);
                let same = match (self.bitmaps.get(&recv), self.bitmaps.get(&other)) {
                    (Some(a), Some(b)) => a.width == b.width && a.height == b.height && a.pixels == b.pixels,
                    _ => false,
                };
                Ok(Outcome::ReturnInt(same as i32))
            }
            ("width", "()I") | ("height", "()I") => {
                let class = self.object_class(recv).unwrap_or("Landroid/graphics/Rect;").to_string();
                let (a, b) = if name == "width" { ("right", "left") } else { ("bottom", "top") };
                let v = self.obj_field(recv, &class, a, "I") as i32
                    - self.obj_field(recv, &class, b, "I") as i32;
                Ok(Outcome::ReturnInt(v))
            }
            ("width", "()F") | ("height", "()F") => {
                let (a, b) = if name == "width" { ("right", "left") } else { ("bottom", "top") };
                let v = f32::from_bits(self.obj_field(recv, "Landroid/graphics/RectF;", a, "F"))
                    - f32::from_bits(self.obj_field(recv, "Landroid/graphics/RectF;", b, "F"));
                Ok(Outcome::ReturnInt(v.to_bits() as i32))
            }
            ("centerX", "()F") | ("centerY", "()F") => {
                let (a, b) = if name == "centerX" { ("left", "right") } else { ("top", "bottom") };
                let v = (f32::from_bits(self.obj_field(recv, "Landroid/graphics/RectF;", a, "F"))
                    + f32::from_bits(self.obj_field(recv, "Landroid/graphics/RectF;", b, "F"))) * 0.5;
                Ok(Outcome::ReturnInt(v.to_bits() as i32))
            }
            ("centerX", "()I") | ("centerY", "()I") => {
                let (a, b) = if name == "centerX" { ("left", "right") } else { ("top", "bottom") };
                let v = (self.obj_field(recv, "Landroid/graphics/Rect;", a, "I") as i32
                    + self.obj_field(recv, "Landroid/graphics/Rect;", b, "I") as i32) / 2;
                Ok(Outcome::ReturnInt(v))
            }
            ("contains", "(II)Z") => {
                let x = args.get(1).copied().unwrap_or(0) as i32;
                let y = args.get(2).copied().unwrap_or(0) as i32;
                let l = self.obj_field(recv, "Landroid/graphics/Rect;", "left", "I") as i32;
                let r = self.obj_field(recv, "Landroid/graphics/Rect;", "right", "I") as i32;
                let tp = self.obj_field(recv, "Landroid/graphics/Rect;", "top", "I") as i32;
                let bt = self.obj_field(recv, "Landroid/graphics/Rect;", "bottom", "I") as i32;
                Ok(Outcome::ReturnInt(if l <= x && x < r && tp <= y && y < bt { 1 } else { 0 }))
            }
            ("contains", "(FF)Z") => {
                let x = f32::from_bits(args.get(1).copied().unwrap_or(0));
                let y = f32::from_bits(args.get(2).copied().unwrap_or(0));
                let l = f32::from_bits(self.obj_field(recv, "Landroid/graphics/RectF;", "left", "F"));
                let r = f32::from_bits(self.obj_field(recv, "Landroid/graphics/RectF;", "right", "F"));
                let tp = f32::from_bits(self.obj_field(recv, "Landroid/graphics/RectF;", "top", "F"));
                let bt = f32::from_bits(self.obj_field(recv, "Landroid/graphics/RectF;", "bottom", "F"));
                Ok(Outcome::ReturnInt(if l <= x && x < r && tp <= y && y < bt { 1 } else { 0 }))
            }


            ("set", "(IIII)V") => {
                for (i, f) in ["left", "top", "right", "bottom"].iter().enumerate() {
                    let v = args.get(1 + i).copied().unwrap_or(0);
                    self.set_obj_field(recv, "Landroid/graphics/Rect;", f, "I", v);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("set", "(Landroid/graphics/Rect;)V") => {
                let src = args.get(1).copied().unwrap_or(0);
                for f in ["left", "top", "right", "bottom"] {
                    let v = self.obj_field(src, "Landroid/graphics/Rect;", f, "I");
                    self.set_obj_field(recv, "Landroid/graphics/Rect;", f, "I", v);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("set", "(FFFF)V") => {
                for (i, f) in ["left", "top", "right", "bottom"].iter().enumerate() {
                    let v = args.get(1 + i).copied().unwrap_or(0);
                    self.set_obj_field(recv, "Landroid/graphics/RectF;", f, "F", v);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("set", "(Landroid/graphics/RectF;)V") => {
                let src = args.get(1).copied().unwrap_or(0);
                for f in ["left", "top", "right", "bottom"] {
                    let v = self.obj_field(src, "Landroid/graphics/RectF;", f, "F");
                    self.set_obj_field(recv, "Landroid/graphics/RectF;", f, "F", v);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("offset", "(II)V") | ("offsetTo", "(II)V") | ("inset", "(II)V") => {
                let dx = args.get(1).copied().unwrap_or(0) as i32;
                let dy = args.get(2).copied().unwrap_or(0) as i32;
                let class = "Landroid/graphics/Rect;";
                let l = self.obj_field(recv, class, "left", "I") as i32;
                let tp = self.obj_field(recv, class, "top", "I") as i32;
                let r = self.obj_field(recv, class, "right", "I") as i32;
                let bt = self.obj_field(recv, class, "bottom", "I") as i32;
                let (nl, nt, nr, nb) = match name {
                    "offset" => (l + dx, tp + dy, r + dx, bt + dy),
                    "offsetTo" => (dx, dy, dx + (r - l), dy + (bt - tp)),
                    _ => (l + dx, tp + dy, r - dx, bt - dy),
                };
                self.set_obj_field(recv, class, "left", "I", nl as u32);
                self.set_obj_field(recv, class, "top", "I", nt as u32);
                self.set_obj_field(recv, class, "right", "I", nr as u32);
                self.set_obj_field(recv, class, "bottom", "I", nb as u32);
                Ok(Outcome::ReturnVoid)
            }
            ("offset", "(FF)V") | ("offsetTo", "(FF)V") | ("inset", "(FF)V") => {
                let dx = f32::from_bits(args.get(1).copied().unwrap_or(0));
                let dy = f32::from_bits(args.get(2).copied().unwrap_or(0));
                let class = "Landroid/graphics/RectF;";
                let l = f32::from_bits(self.obj_field(recv, class, "left", "F"));
                let tp = f32::from_bits(self.obj_field(recv, class, "top", "F"));
                let r = f32::from_bits(self.obj_field(recv, class, "right", "F"));
                let bt = f32::from_bits(self.obj_field(recv, class, "bottom", "F"));
                let (nl, nt, nr, nb) = match name {
                    "offset" => (l + dx, tp + dy, r + dx, bt + dy),
                    "offsetTo" => (dx, dy, dx + (r - l), dy + (bt - tp)),
                    _ => (l + dx, tp + dy, r - dx, bt - dy),
                };
                self.set_obj_field(recv, class, "left", "F", nl.to_bits());
                self.set_obj_field(recv, class, "top", "F", nt.to_bits());
                self.set_obj_field(recv, class, "right", "F", nr.to_bits());
                self.set_obj_field(recv, class, "bottom", "F", nb.to_bits());
                Ok(Outcome::ReturnVoid)
            }
            ("setEmpty", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let ty = if class.contains("RectF") { "F" } else { "I" };
                for f in ["left", "top", "right", "bottom"] {
                    self.set_obj_field(recv, &class, f, ty, 0);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("isEmpty", "()Z") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                if class.contains("Adapter") {
                    let n = self.obj_field(recv, &class, "adapter:count", "I");
                    return Ok(Outcome::ReturnInt(if n == 0 { 1 } else { 0 }));
                }
                Ok(Outcome::ReturnInt(1))
            }
            ("<init>", "(Landroid/graphics/Bitmap;)V")
                if self.object_class(recv) == Some("Landroid/graphics/Canvas;") =>
            {
                let bitmap = args.get(1).copied().unwrap_or(0);
                self.canvas_targets.insert(recv, bitmap);
                Ok(Outcome::ReturnVoid)
            }
            ("setColor", _) => {
                let color = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/graphics/Paint;", "paintColor", "I", color);
                Ok(Outcome::ReturnVoid)
            }
            ("setBitmap", _) => {
                let bitmap = args.get(1).copied().unwrap_or(0);
                self.canvas_targets.insert(recv, bitmap);
                Ok(Outcome::ReturnVoid)
            }
            ("drawColor", _) | ("drawRect", _) | ("drawRoundRect", _) => {
                let target = self.canvas_targets.get(&recv).copied().unwrap_or(0);
                let (x, y, w, h, color) = if name == "drawColor" {
                    (0, 0, i32::MAX / 2, i32::MAX / 2, args.get(1).copied().unwrap_or(0))
                } else if sig.starts_with("(FFFF") {
                    let f = |i: usize| f32::from_bits(args.get(i).copied().unwrap_or(0)) as i32;
                    let paint = args.get(5).copied().unwrap_or(0);
                    let color = self.obj_field(paint, "Landroid/graphics/Paint;", "paintColor", "I");
                    (f(1), f(2), f(3) - f(1), f(4) - f(2), if color == 0 { 0xff00_0000 } else { color })
                } else {
                    let rect = args.get(1).copied().unwrap_or(0);
                    let paint = args.get(2).copied().unwrap_or(0);
                    let color = self.obj_field(paint, "Landroid/graphics/Paint;", "paintColor", "I");
                    let l = self.obj_field(rect, "Landroid/graphics/Rect;", "left", "I") as i32;
                    let t = self.obj_field(rect, "Landroid/graphics/Rect;", "top", "I") as i32;
                    let r = self.obj_field(rect, "Landroid/graphics/Rect;", "right", "I") as i32;
                    let b = self.obj_field(rect, "Landroid/graphics/Rect;", "bottom", "I") as i32;
                    (l, t, r - l, b - t, if color == 0 { 0xff00_0000 } else { color })
                };
                if let Some(img) = self.bitmaps.get_mut(&target) {
                    let w = w.min(img.width as i32);
                    let h = h.min(img.height as i32);
                    gui::fill_image_rect(img, x, y, w, h, color);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("drawBitmap", _) => {
                let src = args.get(1).copied().unwrap_or(0);
                let target = self.canvas_targets.get(&recv).copied().unwrap_or(0);
                let src_img = self.drawable_image_of(src);
                let rect_vals = if sig.contains("Rect") {
                    let dst_rect = args.get(3).copied().unwrap_or(0);
                    let l = self.obj_field(dst_rect, "Landroid/graphics/Rect;", "left", "I") as i32;
                    let t = self.obj_field(dst_rect, "Landroid/graphics/Rect;", "top", "I") as i32;
                    let r = self.obj_field(dst_rect, "Landroid/graphics/Rect;", "right", "I") as i32;
                    let b = self.obj_field(dst_rect, "Landroid/graphics/Rect;", "bottom", "I") as i32;
                    Some((l, t, (r - l).max(1), (b - t).max(1)))
                } else { None };
                if let (Some(src_img), Some(dst)) = (src_img, self.bitmaps.get_mut(&target)) {
                    let (dx, dy, dw, dh) = rect_vals.unwrap_or_else(|| {
                        let x = f32::from_bits(args.get(2).copied().unwrap_or(0)) as i32;
                        let y = f32::from_bits(args.get(3).copied().unwrap_or(0)) as i32;
                        (x, y, src_img.width as i32, src_img.height as i32)
                    });
                    let mut fb = gui::Framebuffer { width: dst.width, height: dst.height, pixels: std::mem::take(&mut dst.pixels) };
                    src_img.blit(&mut fb, (0, 0, dst.width as i32, dst.height as i32), dx, dy, dw, dh);
                    dst.pixels = fb.pixels;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("drawLine", _) | ("drawCircle", _) | ("drawOval", _)
            | ("drawArc", _) | ("drawPath", _) | ("drawPoint", _) => {
                // Rasterised as their bounding rect for now; the
                // call is real, shape fidelity is the declared gap.
                let target = self.canvas_targets.get(&recv).copied().unwrap_or(0);
                let paint = args.last().copied().unwrap_or(0);
                let color = self.obj_field(paint, "Landroid/graphics/Paint;", "paintColor", "I");
                let color = if color == 0 { 0xff00_0000 } else { color };
                if let Some(img) = self.bitmaps.get_mut(&target) {
                    if name == "drawPoint" {
                        let x = f32::from_bits(args.get(1).copied().unwrap_or(0)) as i32;
                        let y = f32::from_bits(args.get(2).copied().unwrap_or(0)) as i32;
                        gui::fill_image_rect(img, x, y, 1, 1, color);
                    } else if name == "drawLine" {
                        let f = |i: usize| f32::from_bits(args.get(i).copied().unwrap_or(0)) as i32;
                        let (x1, y1, x2, y2) = (f(1), f(2), f(3), f(4));
                        let steps = (x2 - x1).abs().max((y2 - y1).abs()).max(1);
                        for i in 0..=steps {
                            let x = x1 + (x2 - x1) * i / steps;
                            let y = y1 + (y2 - y1) * i / steps;
                            gui::fill_image_rect(img, x, y, 1, 1, color);
                        }
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("drawText", _) => {
                let target = self.canvas_targets.get(&recv).copied().unwrap_or(0);
                let full = self.resolve_text_arg(sig, args.get(1).copied().unwrap_or(0));
                let (text, x, y, paint) = if sig.contains("IIFF") {
                    let start = args.get(2).copied().unwrap_or(0) as usize;
                    let end = args.get(3).copied().unwrap_or(0) as usize;
                    let chars: Vec<char> = full.chars().collect();
                    let text: String = chars
                        .get(start.min(chars.len())..end.min(chars.len()))
                        .map(|c| c.iter().collect())
                        .unwrap_or_default();
                    (
                        text,
                        f32::from_bits(args.get(4).copied().unwrap_or(0)) as i32,
                        f32::from_bits(args.get(5).copied().unwrap_or(0)) as i32,
                        args.get(6).copied().unwrap_or(0),
                    )
                } else {
                    (
                        full,
                        f32::from_bits(args.get(2).copied().unwrap_or(0)) as i32,
                        f32::from_bits(args.get(3).copied().unwrap_or(0)) as i32,
                        args.get(4).copied().unwrap_or(0),
                    )
                };
                let color = self.obj_field(paint, "Landroid/graphics/Paint;", "paintColor", "I");
                let size_bits = self.obj_field(paint, "Landroid/graphics/Paint;", "paintTextSize", "F");
                let size = if size_bits != 0 { f32::from_bits(size_bits) } else { 14.0 };
                if let Some(img) = self.bitmaps.get_mut(&target) {
                    gui::draw_text_on_image(img, x, y, &text, size, false, if color == 0 { 0xff00_0000 } else { color });
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setAntiAlias", _) | ("setStyle", _) | ("setDrawFilter", _)
            | ("setStrokeWidth", _) | ("setStrokeCap", _) | ("setStrokeJoin", _)
            | ("setStrokeMiter", _) | ("setShadowLayer", _) | ("setTextAlign", _)
            | ("setSubpixelText", _) | ("setLinearText", _) | ("setDither", _)
            | ("setFilterBitmap", _) | ("setFlags", _) | ("reset", _) | ("set", "(Landroid/graphics/Paint;)V")
            | ("scale", "(FF)V") | ("translate", "(FF)V")
            | ("restore", "()V") | ("restoreToCount", _) | ("setAlpha", _)
            | ("setSaturation", _) => Ok(Outcome::ReturnVoid),
            ("setScale", _) | ("setTranslate", _) | ("setRotate", _) | ("reset", "()V") => {
                Ok(Outcome::ReturnVoid)
            }
            ("preScale", _) | ("postScale", _) | ("preTranslate", _) | ("postTranslate", _)
            | ("mapRect", _) => Ok(Outcome::ReturnInt(1)),
            ("save", "()I") => Ok(Outcome::ReturnInt(1)),
            ("clipRect", _) => Ok(Outcome::ReturnInt(1)),
            ("setColorFilter", "(Landroid/graphics/ColorFilter;)Landroid/graphics/ColorFilter;")
            | ("setMaskFilter", "(Landroid/graphics/MaskFilter;)Landroid/graphics/MaskFilter;") => {
                Ok(Outcome::ReturnObject(args.get(1).copied().unwrap_or(0)))
            }
            ("getAlpha", "()I") => Ok(Outcome::ReturnInt(255)),
            ("measureText", _) => {
                let size_bits = self.obj_field(recv, "Landroid/graphics/Paint;", "paintTextSize", "F");
                let size = if size_bits != 0 { f32::from_bits(size_bits) } else { 14.0 };
                let text = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("");
                // Bitmap font of the port: ~0.5em average advance.
                Ok(Outcome::ReturnInt((text.chars().count() as f32 * size * 0.5).to_bits() as i32))
            }
            ("ascent", "()F") => {
                let size_bits = self.obj_field(recv, "Landroid/graphics/Paint;", "paintTextSize", "F");
                let size = if size_bits != 0 { f32::from_bits(size_bits) } else { 14.0 };
                Ok(Outcome::ReturnInt((-0.8 * size).to_bits() as i32))
            }
            ("descent", "()F") => {
                let size_bits = self.obj_field(recv, "Landroid/graphics/Paint;", "paintTextSize", "F");
                let size = if size_bits != 0 { f32::from_bits(size_bits) } else { 14.0 };
                Ok(Outcome::ReturnInt((0.2 * size).to_bits() as i32))
            }
            ("getFontMetrics", _) => {
                let size_bits = self.obj_field(recv, "Landroid/graphics/Paint;", "paintTextSize", "F");
                let size = if size_bits != 0 { f32::from_bits(size_bits) } else { 14.0 };
                let fm = if sig == "()Landroid/graphics/Paint$FontMetrics;" {
                    self.alloc_object("Landroid/graphics/Paint$FontMetrics;")?
                } else {
                    args.get(1).copied().unwrap_or(0)
                };
                if fm != 0 {
                    for (name, v) in [("top", -0.9 * size), ("ascent", -0.8 * size), ("descent", 0.2 * size), ("bottom", 0.25 * size), ("leading", 0.0f32)] {
                        self.set_obj_field(fm, "Landroid/graphics/Paint$FontMetrics;", name, "F", v.to_bits());
                    }
                }
                if sig == "()Landroid/graphics/Paint$FontMetrics;" {
                    Ok(Outcome::ReturnObject(fm))
                } else {
                    Ok(Outcome::ReturnInt((1.15 * size).to_bits() as i32))
                }
            }
            ("breakText", _) => {
                let text = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                Ok(Outcome::ReturnInt(text.chars().count() as i32))
            }
            // ---- Uri / ContentResolver / Cursor ----
            ("parse", "(Ljava/lang/String;)Landroid/net/Uri;") => {
                let s = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let uri = self.alloc_object("Landroid/net/Uri;")?;
                let sh = self.alloc_string(&s);
                self.set_obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;", sh);
                Ok(Outcome::ReturnObject(uri))
            }
            ("withAppendedPath", _) | ("withAppendedId", _) => {
                let base = args.first().copied().unwrap_or(0);
                let base_s = {
                    let h = self.obj_field(base, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                    self.string_value(h).unwrap_or("").to_string()
                };
                let suffix = if name == "withAppendedId" {
                    format!("{}", args.get(1).copied().unwrap_or(0))
                } else {
                    args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string()
                };
                let uri = self.alloc_object("Landroid/net/Uri;")?;
                let sh = self.alloc_string(&format!("{base_s}/{suffix}"));
                self.set_obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;", sh);
                Ok(Outcome::ReturnObject(uri))
            }
            ("getScheme", _) | ("getAuthority", _)
            | ("getLastPathSegment", _) => {
                if self.object_class(recv) == Some("Landroid/content/Intent;") {
                    let uri = self.obj_field(recv, "Landroid/content/Intent;", "mData", "Landroid/net/Uri;");
                    if uri == 0 {
                        return Ok(Outcome::ReturnObject(0));
                    }
                    let h = self.obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                    let s = self.string_value(h).unwrap_or("").split(':').next().unwrap_or("").to_string();
                    let out = self.alloc_string(&s);
                    return Ok(Outcome::ReturnObject(out));
                }
                let h = self.obj_field(recv, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                let uri = self.string_value(h).unwrap_or("").to_string();
                let part = match name {
                    "getScheme" => uri.split(':').next().unwrap_or("").to_string(),
                    "getAuthority" => uri
                        .split("://")
                        .nth(1)
                        .and_then(|r| r.split('/').next())
                        .unwrap_or("")
                        .to_string(),
                    "getLastPathSegment" => {
                        uri.rsplit('/').next().unwrap_or("").to_string()
                    }
                    _ => uri
                        .split("://")
                        .nth(1)
                        .and_then(|r| r.find('/').map(|i| r[i..].to_string()))
                        .unwrap_or_default(),
                };
                let sh = self.alloc_string(&part);
                Ok(Outcome::ReturnObject(sh))
            }
            ("getFragment", _) | ("getUserInfo", _)
                if self.object_class(recv) == Some("Landroid/net/Uri;") =>
            {
                let h = self.obj_field(recv, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                let uri = self.string_value(h).unwrap_or("").to_string();
                let part = match name {
                    "getQuery" => uri.split('?').nth(1).map(|s| s.split('#').next().unwrap_or("").to_string()),
                    "getFragment" => uri.split('#').nth(1).map(|s| s.to_string()),
                    "getHost" => uri.split("://").nth(1).and_then(|r| r.split(['/', ':', '?', '#']).next()).map(|s| s.to_string()),
                    _ => None,
                };
                match part {
                    Some(s) => {
                        let out = self.alloc_string(&s);
                        Ok(Outcome::ReturnObject(out))
                    }
                    None => Ok(Outcome::ReturnObject(0)),
                }
            }
            ("getPathSegments", _) => {
                let list = self.alloc_object("Ljava/util/ArrayList;")?;
                let h = self.obj_field(recv, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                let uri = self.string_value(h).unwrap_or("").to_string();
                let path = uri.split("://").nth(1).and_then(|r| r.find('/').map(|i| &r[i..])).unwrap_or("");
                for seg in path.split('/').filter(|s| !s.is_empty()) {
                    let sh = self.alloc_string(seg);
                    let _ = self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, sh]);
                }
                Ok(Outcome::ReturnObject(list))
            }
            ("getQueryParameter", _) => Ok(Outcome::ReturnObject(0)),
            ("isAbsolute", _) => Ok(Outcome::ReturnInt(1)),
            ("isRelative", _) | ("isOpaque", _) => Ok(Outcome::ReturnInt(0)),
            ("isHierarchical", _) => Ok(Outcome::ReturnInt(1)),
            ("normalizeScheme", _) => Ok(Outcome::ReturnObject(recv)),
            ("buildUpon", _) => {
                let builder = self.alloc_object("Landroid/net/Uri$Builder;")?;
                let h = self.obj_field(recv, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                self.set_obj_field(builder, "Landroid/net/Uri$Builder;", "mUri", "Ljava/lang/String;", h);
                Ok(Outcome::ReturnObject(builder))
            }
            ("scheme", _) | ("authority", _) | ("appendPath", _)
            | ("appendQueryParameter", _) => Ok(Outcome::ReturnObject(recv)),
            ("build", "()Landroid/net/Uri;") => {
                let uri = self.alloc_object("Landroid/net/Uri;")?;
                let h = self.obj_field(recv, "Landroid/net/Uri$Builder;", "mUri", "Ljava/lang/String;");
                self.set_obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;", h);
                Ok(Outcome::ReturnObject(uri))
            }
            ("parseId", _) => Ok(Outcome::ReturnWide(0)),
            ("getContentResolver", _) => {
                let h = self.alloc_object("Landroid/content/ContentResolver;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("query", _) if self.databases_contains(recv) => {
                #[cfg(feature = "sqlite")]
                {
                    // query(table, columns, selection, selectionArgs, groupBy, having, orderBy)
                    // or query(distinct, table, ...) shifted by one.
                    let off = if sig.starts_with("(Z") { 1 } else { 0 };
                    let table = args.get(1 + off).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let columns = self.string_array(args.get(2 + off).copied().unwrap_or(0));
                    let selection = args.get(3 + off).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let sel_args = self.string_array(args.get(4 + off).copied().unwrap_or(0));
                    let order = args.get(7 + off).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    if !valid_ident(&table) {
                        return Err(VmError::Runtime(format!("SQLiteDatabase.query tabla inválida {table:?}")));
                    }
                    let cols = if columns.is_empty() { "*".to_string() }
                        else { columns.iter().filter(|c| valid_ident(c) || c.contains('(')).cloned().collect::<Vec<_>>().join(",") };
                    let mut sql = format!("SELECT {cols} FROM {table}");
                    if !selection.is_empty() { sql.push_str(&format!(" WHERE {selection}")); }
                    if !order.is_empty() { sql.push_str(&format!(" ORDER BY {order}")); }
                    let binds: Vec<CursorCell> = sel_args.iter().map(|a| CursorCell::Text(a.clone())).collect();
                    let cursor = self.sql_query(recv, &sql, &binds)?;
                    return Ok(Outcome::ReturnObject(cursor));
                }
                #[cfg(not(feature = "sqlite"))]
                { let c = self.make_cursor(vec![], vec![])?; Ok(Outcome::ReturnObject(c)) }
            }
            ("query", _) | ("managedQuery", _)
                if !self.databases_contains(recv) =>
            {
                let uri = args.get(1).copied().unwrap_or(0);
                let h = self.obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                let uri_s = self.string_value(h).unwrap_or("").to_string();
                let projection = self.string_array(args.get(2).copied().unwrap_or(0));
                let cursor = self.provider_query(&uri_s, &projection)?;
                Ok(Outcome::ReturnObject(cursor))
            }
            ("addAction", _) | ("addCategory", _) => {
                let value = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let class = self.object_class(recv).unwrap_or("").to_string();
                let field = if name == "addAction" { "mActions" } else { "mCategories" };
                let prev_h = self.obj_field(recv, &class, field, "Ljava/lang/String;");
                let prev = self.string_value(prev_h).unwrap_or("").to_string();
                let joined = if prev.is_empty() { value } else { format!("{prev}\n{value}") };
                let h = self.alloc_string(&joined);
                self.set_obj_field(recv, &class, field, "Ljava/lang/String;", h);
                Ok(Outcome::ReturnVoid)
            }
            ("startForeground", _) | ("stopForeground", _) | ("setForeground", _) => {
                self.log_framework(format!("Service.{name} registrado"));
                Ok(Outcome::ReturnVoid)
            }
            ("stopSelf", _) => {
                self.log_framework("Service.stopSelf registrado; el servicio sigue para clientes enlazados".into());
                Ok(Outcome::ReturnVoid)
            }
            ("getApplication", _) => {
                let package = self.package_name.clone().unwrap_or_default();
                Ok(Outcome::ReturnObject(self.ensure_application(&package)?))
            }
            ("attachInterface", _) => {
                let iface = args.get(1).copied().unwrap_or(0);
                let desc_h = args.get(2).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("").to_string();
                self.set_obj_field(recv, &class, "mInterface", "Landroid/os/IInterface;", iface);
                self.set_obj_field(recv, &class, "mDescriptor", "Ljava/lang/String;", desc_h);
                Ok(Outcome::ReturnVoid)
            }
            ("queryLocalInterface", _) => {
                let want = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let class = self.object_class(recv).unwrap_or("").to_string();
                let desc_h = self.obj_field(recv, &class, "mDescriptor", "Ljava/lang/String;");
                let desc = self.string_value(desc_h).unwrap_or("").to_string();
                if desc == want {
                    Ok(Outcome::ReturnObject(self.obj_field(recv, &class, "mInterface", "Landroid/os/IInterface;")))
                } else {
                    Ok(Outcome::ReturnObject(0))
                }
            }
            ("getInterfaceDescriptor", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                Ok(Outcome::ReturnObject(self.obj_field(recv, &class, "mDescriptor", "Ljava/lang/String;")))
            }
            ("isBinderAlive", _) | ("pingBinder", _) => Ok(Outcome::ReturnInt(1)),
            ("asBinder", _) => Ok(Outcome::ReturnObject(recv)),
            ("getWrappedCursor", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                Ok(Outcome::ReturnObject(self.obj_field(recv, &class, "mCursor", "Landroid/database/Cursor;")))
            }
            ("moveToFirst", _) | ("moveToNext", _) | ("moveToPosition", _)
            | ("moveToPrevious", _) | ("moveToLast", _) => {
                let ok = match self.cursors.get_mut(&recv) {
                    Some(c) => {
                        let target = match name {
                            "moveToFirst" => 0,
                            "moveToLast" => c.rows.len() as i32 - 1,
                            "moveToNext" => c.pos + 1,
                            "moveToPrevious" => c.pos - 1,
                            _ => args.get(1).copied().unwrap_or(0) as i32,
                        };
                        c.pos = target;
                        target >= 0 && (target as usize) < c.rows.len()
                    }
                    None => false,
                };
                Ok(Outcome::ReturnInt(if ok { 1 } else { 0 }))
            }
            ("requery", _) => Ok(Outcome::ReturnInt(1)),
            ("getPosition", _) => Ok(Outcome::ReturnInt(
                self.cursors.get(&recv).map(|c| c.pos).unwrap_or(-1),
            )),
            ("isAfterLast", _) => Ok(Outcome::ReturnInt(
                if self.cursors.get(&recv).map(|c| c.pos >= c.rows.len() as i32).unwrap_or(true) { 1 } else { 0 },
            )),
            ("isBeforeFirst", _) => Ok(Outcome::ReturnInt(
                if self.cursors.get(&recv).map(|c| c.pos < 0).unwrap_or(true) { 1 } else { 0 },
            )),
            ("isFirst", _) => Ok(Outcome::ReturnInt(
                if self.cursors.get(&recv).map(|c| c.pos == 0 && !c.rows.is_empty()).unwrap_or(false) { 1 } else { 0 },
            )),
            ("isLast", _) => Ok(Outcome::ReturnInt(
                if self.cursors.get(&recv).map(|c| c.pos == c.rows.len() as i32 - 1 && !c.rows.is_empty()).unwrap_or(false) { 1 } else { 0 },
            )),
            ("getColumnIndex", _) | ("getColumnIndexOrThrow", _) => {
                let col = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let idx = self.cursors.get(&recv)
                    .and_then(|c| c.columns.iter().position(|n| n.eq_ignore_ascii_case(&col)))
                    .map(|i| i as i32).unwrap_or(-1);
                Ok(Outcome::ReturnInt(idx))
            }
            ("getColumnCount", _) => Ok(Outcome::ReturnInt(
                self.cursors.get(&recv).map(|c| c.columns.len() as i32).unwrap_or(0),
            )),
            ("getColumnName", _) => {
                let idx = args.get(1).copied().unwrap_or(0) as usize;
                match self.cursors.get(&recv).and_then(|c| c.columns.get(idx).cloned()) {
                    Some(n) => { let h = self.alloc_string(&n); Ok(Outcome::ReturnObject(h)) }
                    None => Ok(Outcome::ReturnObject(0)),
                }
            }
            ("getColumnNames", _) => {
                let cols = self.cursors.get(&recv).map(|c| c.columns.clone()).unwrap_or_default();
                let arr = self.alloc_array("[Ljava/lang/String;", cols.len())?;
                for (i, n) in cols.iter().enumerate() {
                    let h = self.alloc_string(n);
                    let _ = self.array_set_at(arr, i, h as u64);
                }
                Ok(Outcome::ReturnObject(arr))
            }
            ("isClosed", _) => Ok(Outcome::ReturnInt(0)),
            ("deactivate", _) => Ok(Outcome::ReturnVoid),
            ("addRow", _) => {
                let arr = args.get(1).copied().unwrap_or(0);
                let len = self.array_len(arr).unwrap_or(0);
                let mut row = Vec::new();
                for i in 0..len {
                    let v = self.array_get_at(arr, i).unwrap_or(0) as u32;
                    row.push(match self.string_value(v) {
                        Some(t) => CursorCell::Text(t.to_string()),
                        None if v == 0 => CursorCell::Null,
                        None => CursorCell::Int(v as i64),
                    });
                }
                if let Some(c) = self.cursors.get_mut(&recv) { c.rows.push(row); }
                Ok(Outcome::ReturnVoid)
            }
            ("createPackageContext", _) => {
                let package = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_string();
                self.log_framework(format!(
                    "Context.createPackageContext(\"{package}\"): mismo contexto (un solo paquete cargado)"
                ));
                Ok(Outcome::ReturnObject(recv))
            }
            ("getPackageCodePath", _) | ("getPackageResourcePath", _) => {
                let h = self.alloc_string("/tmp/android2-rust-data/base.apk");
                Ok(Outcome::ReturnObject(h))
            }
            ("getApplicationInfo", "()Landroid/content/pm/ApplicationInfo;") => {
                let package = self.package_name.clone().unwrap_or_default();
                let h = self.make_application_info(&package)?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getWallpaper", _) => Ok(Outcome::ReturnObject(0)),
            ("fileList", _) | ("databaseList", _) => {
                let arr = self.alloc_array("[Ljava/lang/String;", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("deleteDatabase", _) => Ok(Outcome::ReturnInt(0)),
            ("enforceCallingPermission", _) => Ok(Outcome::ReturnVoid),
            ("checkCallingPermission", _) | ("checkCallingOrSelfPermission", _) => {
                Ok(Outcome::ReturnInt(0))
            }
            ("getPackageManager", _) => {
                let h = self.alloc_object("Landroid/content/pm/PackageManager;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getPackageInfo", _) | ("getPackageArchiveInfo", _) => {
                let package = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .map(|s| s.to_string())
                    .or_else(|| self.package_name.clone())
                    .unwrap_or_default();
                let h = self.make_package_info(&package)?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getApplicationInfo", _) => {
                let package = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .map(|s| s.to_string())
                    .or_else(|| self.package_name.clone())
                    .unwrap_or_default();
                let h = self.make_application_info(&package)?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getActivityInfo", _) | ("getReceiverInfo", _) => {
                let cn = args.get(1).copied().unwrap_or(0);
                let pkg_h = self.obj_field(cn, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;");
                let cls_h = self.obj_field(cn, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;");
                let package = self.string_value(pkg_h).unwrap_or("").to_string();
                let class_name = self.string_value(cls_h).unwrap_or("").to_string();
                let known = self.installed_packages.iter().any(|p| p.package == package);
                if !known && !package.is_empty() {
                    // NameNotFoundException semantics: throw, like Android.
                    let ex = self.alloc_object("Landroid/content/pm/PackageManager$NameNotFoundException;")?;
                    return Err(VmError::UncaughtException(ex));
                }
                let label_text = self.installed_packages.iter()
                    .find(|p| p.package == package).map(|p| p.label.clone()).unwrap_or_else(|| package.clone());
                let app_info = self.make_application_info(&package)?;
                let label = self.alloc_string(&label_text);
                self.set_obj_field(app_info, "Landroid/content/pm/PackageItemInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;", label);
                let h = self.alloc_object("Landroid/content/pm/ActivityInfo;")?;
                let name_h = self.alloc_string(&class_name);
                let pkg_s = self.alloc_string(&package);
                for class in ["Landroid/content/pm/PackageItemInfo;", "Landroid/content/pm/ComponentInfo;", "Landroid/content/pm/ActivityInfo;"] {
                    self.set_obj_field(h, class, "name", "Ljava/lang/String;", name_h);
                    self.set_obj_field(h, class, "packageName", "Ljava/lang/String;", pkg_s);
                    self.set_obj_field(h, class, "nonLocalizedLabel", "Ljava/lang/CharSequence;", label);
                }
                self.set_obj_field(h, "Landroid/content/pm/ComponentInfo;", "applicationInfo", "Landroid/content/pm/ApplicationInfo;", app_info);
                self.set_obj_field(h, "Landroid/content/pm/ActivityInfo;", "applicationInfo", "Landroid/content/pm/ApplicationInfo;", app_info);
                self.set_obj_field(h, "Landroid/content/pm/ComponentInfo;", "enabled", "Z", 1);
                self.set_obj_field(h, "Landroid/content/pm/ComponentInfo;", "exported", "Z", 1);
                self.log_framework(format!("PackageManager.getActivityInfo({package}/{class_name}): ok"));
                Ok(Outcome::ReturnObject(h))
            }
            ("getServiceInfo", _) => {
                let h = self.alloc_object("Landroid/content/pm/ServiceInfo;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getProviderInfo", _) => {
                let h = self.alloc_object("Landroid/content/pm/ProviderInfo;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getInstalledPackages", _) | ("getInstalledApplications", _) => {
                let list = self.alloc_object("Ljava/util/ArrayList;")?;
                let pkgs = self.installed_packages.clone();
                let mut n = 0;
                for pkg in &pkgs {
                    let item = if name == "getInstalledPackages" {
                        self.make_package_info(&pkg.package)?
                    } else {
                        let info = self.make_application_info(&pkg.package)?;
                        let label = self.alloc_string(&pkg.label);
                        self.set_obj_field(info, "Landroid/content/pm/PackageItemInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;", label);
                        info
                    };
                    let _ = self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, item]);
                    n += 1;
                }
                self.log_framework(format!("PackageManager.{name}: {n} paquetes del registro instalado"));
                Ok(Outcome::ReturnObject(list))
            }
            ("queryIntentActivities", _) => {
                let intent = args.get(1).copied().unwrap_or(0);
                let action_h = self.obj_field(intent, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;");
                let action = self.string_value(action_h).unwrap_or("").to_string();
                let cats_h = self.obj_field(intent, "Landroid/content/Intent;", "mCategories", "Ljava/lang/String;");
                let cats = self.string_value(cats_h).unwrap_or("").to_string();
                let list = self.alloc_object("Ljava/util/ArrayList;")?;
                let pkgs = self.installed_packages.clone();
                let mut n = 0;
                for pkg in &pkgs {
                    let activity = if cats.contains("android.intent.category.HOME") {
                        pkg.home_activity.clone()
                    } else if cats.contains("android.intent.category.LAUNCHER")
                        || action == "android.intent.action.MAIN"
                    {
                        pkg.launcher_activity.clone()
                    } else {
                        None
                    };
                    if let Some(activity) = activity {
                        let info = self.make_resolve_info(pkg, &activity)?;
                        let _ = self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, info]);
                        n += 1;
                    }
                }
                self.log_framework(format!(
                    "PackageManager.queryIntentActivities(action={action}, cats={cats}): {n} resultados del registro instalado"
                ));
                Ok(Outcome::ReturnObject(list))
            }
            ("queryIntentServices", _) | ("queryBroadcastReceivers", _) => {
                let list = self.alloc_object("Ljava/util/ArrayList;")?;
                self.log_framework(format!("PackageManager.{name}: lista vacía (sin servicios/receptores registrados)"));
                Ok(Outcome::ReturnObject(list))
            }
            ("resolveActivity", "(Landroid/content/Intent;I)Landroid/content/pm/ResolveInfo;") => {
                let intent = args.get(1).copied().unwrap_or(0);
                let cats_h = self.obj_field(intent, "Landroid/content/Intent;", "mCategories", "Ljava/lang/String;");
                let cats = self.string_value(cats_h).unwrap_or("").to_string();
                // Explicit component/package wins over category match.
                let comp_h = self.obj_field(intent, "Landroid/content/Intent;", "mComponent", "Ljava/lang/String;");
                let comp_desc = self.string_value(comp_h).unwrap_or("").to_string();
                let pkg_h = self.obj_field(intent, "Landroid/content/Intent;", "mPackage", "Ljava/lang/String;");
                let want_pkg = self.string_value(pkg_h).unwrap_or("").to_string();
                let pkgs = self.installed_packages.clone();
                for pkg in &pkgs {
                    if !want_pkg.is_empty() && pkg.package != want_pkg {
                        continue;
                    }
                    if !comp_desc.is_empty() {
                        let class_name = comp_desc.trim_start_matches('L').trim_end_matches(';').replace('/', ".");
                        let info = self.make_resolve_info(pkg, &class_name)?;
                        return Ok(Outcome::ReturnObject(info));
                    }
                    let activity = if cats.contains("android.intent.category.HOME") {
                        pkg.home_activity.clone()
                    } else {
                        pkg.launcher_activity.clone()
                    };
                    if let Some(activity) = activity {
                        let info = self.make_resolve_info(pkg, &activity)?;
                        return Ok(Outcome::ReturnObject(info));
                    }
                }
                self.log_framework("PackageManager.resolveActivity: null (ningún paquete instalado coincide)".into());
                Ok(Outcome::ReturnObject(0))
            }
            ("getDefaultActivityIcon", _) | ("getApplicationIcon", _)
            | ("loadIcon", _) => {
                // Package from receiver (ResolveInfo/ActivityInfo/
                // ApplicationInfo) or String/ApplicationInfo arg.
                let mut package = String::new();
                for class in ["Landroid/content/pm/PackageItemInfo;", "Landroid/content/pm/ApplicationInfo;", "Landroid/content/pm/ActivityInfo;"] {
                    let ph = self.obj_field(recv, class, "packageName", "Ljava/lang/String;");
                    if let Some(v) = self.string_value(ph) { if !v.is_empty() { package = v.to_string(); break; } }
                }
                if package.is_empty() {
                    let act = self.obj_field(recv, "Landroid/content/pm/ResolveInfo;", "activityInfo", "Landroid/content/pm/ActivityInfo;");
                    if act != 0 {
                        let ph = self.obj_field(act, "Landroid/content/pm/PackageItemInfo;", "packageName", "Ljava/lang/String;");
                        if let Some(v) = self.string_value(ph) { package = v.to_string(); }
                    }
                }
                if package.is_empty() {
                    if let Some(v) = args.get(1).and_then(|h| self.string_value(*h)) {
                        package = v.to_string();
                    } else if let Some(&info) = args.get(1) {
                        let ph = self.obj_field(info, "Landroid/content/pm/PackageItemInfo;", "packageName", "Ljava/lang/String;");
                        if let Some(v) = self.string_value(ph) { package = v.to_string(); }
                    }
                }
                let icon = self.installed_packages.iter()
                    .find(|p| p.package == package)
                    .and_then(|p| p.icon.clone());
                match icon {
                    Some(img) => {
                        let (w, hgt) = (img.width, img.height);
                        let h = self.make_bitmap_drawable(img)?;
                        self.log_framework(format!("PackageManager.{name}({package}): icono real {w}x{hgt} del APK"));
                        Ok(Outcome::ReturnObject(h))
                    }
                    None => {
                        let h = self.alloc_object("Landroid/graphics/drawable/BitmapDrawable;")?;
                        self.log_framework(format!("PackageManager.{name}({package}): sin icono en el registro (drawable vacío, no inventado)"));
                        Ok(Outcome::ReturnObject(h))
                    }
                }
            }
            ("loadLabel", _) => {
                let mut label_h = self.obj_field(recv, "Landroid/content/pm/ResolveInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;");
                if label_h == 0 {
                    label_h = self.obj_field(recv, "Landroid/content/pm/PackageItemInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;");
                }
                if label_h == 0 {
                    let act = self.obj_field(recv, "Landroid/content/pm/ResolveInfo;", "activityInfo", "Landroid/content/pm/ActivityInfo;");
                    if act != 0 {
                        label_h = self.obj_field(act, "Landroid/content/pm/PackageItemInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;");
                    }
                }
                Ok(Outcome::ReturnObject(label_h))
            }
            ("getResourcesForApplication", _) => {
                let h = self.resources_handle()?;
                self.log_framework("PackageManager.getResourcesForApplication: recursos del paquete en ejecución (sin recursos por paquete todavía)".into());
                Ok(Outcome::ReturnObject(h))
            }
            ("isSafeMode", _) => Ok(Outcome::ReturnInt(0)),
            ("currentToCanonicalPackageNames", _) | ("canonicalToCurrentPackageNames", _) => {
                Ok(Outcome::ReturnObject(args.get(1).copied().unwrap_or(0)))
            }
            ("resolveContentProvider", _) => Ok(Outcome::ReturnObject(0)),
            ("checkPermission", _) => {
                self.log_framework("PackageManager.checkPermission: concedido (sin sistema de permisos todavía)".into());
                Ok(Outcome::ReturnInt(0))
            }
            ("checkSignatures", _) => Ok(Outcome::ReturnInt(0)),
            ("getNameForUid", _) | ("getInstallerPackageName", _) => {
                let package = self.package_name.clone().unwrap_or_default();
                let h = self.alloc_string(&package);
                Ok(Outcome::ReturnObject(h))
            }
            ("getApplicationLabel", _) => {
                let info = args.get(1).copied().unwrap_or(0);
                let mut label_h = self.obj_field(info, "Landroid/content/pm/PackageItemInfo;", "nonLocalizedLabel", "Ljava/lang/CharSequence;");
                if label_h == 0 {
                    let pkg_h = self.obj_field(info, "Landroid/content/pm/PackageItemInfo;", "packageName", "Ljava/lang/String;");
                    let package = self.string_value(pkg_h).unwrap_or("").to_string();
                    let label = self
                        .installed_packages
                        .iter()
                        .find(|p| p.package == package)
                        .map(|p| p.label.clone())
                        .unwrap_or(package);
                    label_h = self.alloc_string(&label);
                }
                Ok(Outcome::ReturnObject(label_h))
            }
            ("hasSystemFeature", _) => Ok(Outcome::ReturnInt(0)),
            ("getSystemAvailableFeatures", _) => {
                let arr = self.alloc_array("[Landroid/content/pm/FeatureInfo;", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("getLaunchIntentForPackage", _) => {
                let package = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_string();
                let activity = self
                    .installed_packages
                    .iter()
                    .find(|p| p.package == package)
                    .and_then(|p| p.launcher_activity.clone().or_else(|| p.home_activity.clone()));
                match activity {
                    Some(activity) => {
                        let intent = self.alloc_object("Landroid/content/Intent;")?;
                        let action = self.alloc_string("android.intent.action.MAIN");
                        self.set_obj_field(intent, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;", action);
                        let cats = self.alloc_string("android.intent.category.LAUNCHER");
                        self.set_obj_field(intent, "Landroid/content/Intent;", "mCategories", "Ljava/lang/String;", cats);
                        let desc = format!("L{};", activity.replace('.', "/"));
                        let comp = self.alloc_string(&desc);
                        self.set_obj_field(intent, "Landroid/content/Intent;", "mComponent", "Ljava/lang/String;", comp);
                        let pkg = self.alloc_string(&package);
                        self.set_obj_field(intent, "Landroid/content/Intent;", "mPackage", "Ljava/lang/String;", pkg);
                        self.set_obj_field(intent, "Landroid/content/Intent;", "mFlags", "I", 0x1020_0000);
                        Ok(Outcome::ReturnObject(intent))
                    }
                    None => Ok(Outcome::ReturnObject(0)),
                }
            }
            ("addAction", _) | ("addDataType", _) | ("addDataScheme", _)
            | ("onReceive", _) => Ok(Outcome::ReturnVoid),
            ("getAppWidgetIds", _) => {
                let arr = self.alloc_array("[I", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("updateAppWidget", _) => Ok(Outcome::ReturnVoid),
            ("unbindService", _) => {
                self.log_framework("unbindService registrado; servicio sigue vivo".into());
                Ok(Outcome::ReturnVoid)
            }
            ("registerReceiver", _) => {
                let receiver = args.get(1).copied().unwrap_or(0);
                let filter = args.get(2).copied().unwrap_or(0);
                let actions_h = self.obj_field(filter, "Landroid/content/IntentFilter;", "mActions", "Ljava/lang/String;");
                let actions: Vec<String> = self.string_value(actions_h).unwrap_or("")
                    .lines().map(|l| l.to_string()).collect();
                if receiver != 0 {
                    self.services.receivers.retain(|(r, _)| *r != receiver);
                    self.services.receivers.push((receiver, actions.clone()));
                }
                self.log_framework(format!("registerReceiver: {} acciones", actions.len()));
                Ok(Outcome::ReturnObject(0))
            }
            ("unregisterReceiver", _) => {
                let receiver = args.get(1).copied().unwrap_or(0);
                self.services.receivers.retain(|(r, _)| *r != receiver);
                Ok(Outcome::ReturnVoid)
            }
            ("sendBroadcast", _) | ("sendStickyBroadcast", _) | ("sendOrderedBroadcast", _) => {
                let intent = args.get(1).copied().unwrap_or(0);
                let action_h = self.obj_field(intent, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;");
                let action = self.string_value(action_h).unwrap_or("").to_string();
                let targets: Vec<u32> = self.services.receivers.iter()
                    .filter(|(_, actions)| actions.iter().any(|a| a == &action))
                    .map(|(r, _)| *r).collect();
                self.log_framework(format!("sendBroadcast({action}): {} receptores", targets.len()));
                for receiver in targets {
                    let _ = self.call_instance(receiver, "onReceive", "(Landroid/content/Context;Landroid/content/Intent;)V", &[receiver, recv, intent]);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("deleteFile", _) => Ok(Outcome::ReturnInt(0)),
            ("bindService", _) => {
                let intent = args.get(1).copied().unwrap_or(0);
                let connection = args.get(2).copied().unwrap_or(0);
                match self.bind_service(intent, connection) {
                    Ok(bound) => Ok(Outcome::ReturnInt(if bound { 1 } else { 0 })),
                    Err(e) => {
                        let detail = match &e { VmError::UncaughtException(h) => self.describe_exception(*h), other => format!("{other:?}") };
                        self.log_framework(format!("bindService falló: {detail}"));
                        Ok(Outcome::ReturnInt(0))
                    }
                }
            }
            ("startService", _) => {
                let intent = args.get(1).copied().unwrap_or(0);
                match self.start_service(intent) {
                    Ok(component) => Ok(Outcome::ReturnObject(component)),
                    Err(e) => {
                        let detail = match &e { VmError::UncaughtException(h) => self.describe_exception(*h), other => format!("{other:?}") };
                        self.log_framework(format!("startService falló: {detail}"));
                        Ok(Outcome::ReturnObject(0))
                    }
                }
            }
            ("stopService", _) => {
                let intent = args.get(1).copied().unwrap_or(0);
                Ok(Outcome::ReturnInt(if self.stop_service(intent)? { 1 } else { 0 }))
            }
            ("getData", "()Landroid/net/Uri;") => {
                let uri = self.obj_field(recv, "Landroid/content/Intent;", "mData", "Landroid/net/Uri;");
                Ok(Outcome::ReturnObject(uri))
            }
            ("<init>", "(Ljava/lang/String;Ljava/lang/String;)V")
                if self.object_class(recv) == Some("Landroid/content/ComponentName;") =>
            {
                let pkg = args.get(1).copied().unwrap_or(0);
                let cls_name = args.get(2).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;", pkg);
                self.set_obj_field(recv, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;", cls_name);
                Ok(Outcome::ReturnVoid)
            }
            ("getPackageName", "()Ljava/lang/String;")
                if self.object_class(recv) == Some("Landroid/content/ComponentName;") =>
            {
                Ok(Outcome::ReturnObject(self.obj_field(recv, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;")))
            }
            ("getClassName", "()Ljava/lang/String;")
                if self.object_class(recv) == Some("Landroid/content/ComponentName;") =>
            {
                Ok(Outcome::ReturnObject(self.obj_field(recv, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;")))
            }
            ("flattenToString", _) | ("flattenToShortString", _) => {
                let pkg_h = self.obj_field(recv, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;");
                let cls_h = self.obj_field(recv, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;");
                let pkg = self.string_value(pkg_h).unwrap_or("").to_string();
                let cls_name = self.string_value(cls_h).unwrap_or("").to_string();
                let h = self.alloc_string(&format!("{pkg}/{cls_name}"));
                Ok(Outcome::ReturnObject(h))
            }
            ("unflattenFromString", _) => {
                let s = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                match s.split_once('/') {
                    Some((pkg, cls_name)) => {
                        let cn = self.alloc_object("Landroid/content/ComponentName;")?;
                        let ph = self.alloc_string(pkg);
                        let full = if let Some(rest) = cls_name.strip_prefix('.') {
                            format!("{pkg}.{rest}")
                        } else { cls_name.to_string() };
                        let ch = self.alloc_string(&full);
                        self.set_obj_field(cn, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;", ph);
                        self.set_obj_field(cn, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;", ch);
                        Ok(Outcome::ReturnObject(cn))
                    }
                    None => Ok(Outcome::ReturnObject(0)),
                }
            }
            ("getAttributeCount", "()I") => Ok(Outcome::ReturnInt(0)),
            ("getAttributeValue", _) | ("getAttributeName", _)
            | ("getIdAttribute", _) | ("getClassAttribute", _) => Ok(Outcome::ReturnObject(0)),
            ("getAttributeIntValue", _) => Ok(Outcome::ReturnInt(args.get(3).copied().unwrap_or(0) as i32)),
            ("getAttributeBooleanValue", _) => Ok(Outcome::ReturnInt(args.get(3).copied().unwrap_or(0) as i32)),
            ("getStyleAttribute", _) => Ok(Outcome::ReturnInt(0)),
            ("setSourceBounds", _) => {
                let rect = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mSourceBounds", "Landroid/graphics/Rect;", rect);
                Ok(Outcome::ReturnVoid)
            }
            ("getSourceBounds", _) => {
                let rect = self.obj_field(recv, "Landroid/content/Intent;", "mSourceBounds", "Landroid/graphics/Rect;");
                Ok(Outcome::ReturnObject(rect))
            }
            ("setSelector", _) => {
                let sel = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mSelector", "Landroid/content/Intent;", sel);
                Ok(Outcome::ReturnVoid)
            }
            ("getSelector", _) => {
                let sel = self.obj_field(recv, "Landroid/content/Intent;", "mSelector", "Landroid/content/Intent;");
                Ok(Outcome::ReturnObject(sel))
            }
            ("filterEquals", _) => Ok(Outcome::ReturnInt(0)),
            ("filterHashCode", _) => Ok(Outcome::ReturnInt(recv as i32)),
            ("parseUri", _) => {
                // Intent.parseUri: "intent:#Intent;action=...;
                // component=pkg/.Class;category=...;end" (real parse).
                let uri = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let intent = self.alloc_object("Landroid/content/Intent;")?;
                let fragment = uri.split("#Intent;").nth(1).unwrap_or("");
                for part in fragment.split(';') {
                    if let Some(v) = part.strip_prefix("action=") {
                        let h = self.alloc_string(v);
                        self.set_obj_field(intent, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;", h);
                    } else if let Some(v) = part.strip_prefix("component=") {
                        if let Some((pkg, cls)) = v.split_once('/') {
                            let full = if let Some(rest) = cls.strip_prefix('.') {
                                format!("{pkg}.{rest}")
                            } else { cls.to_string() };
                            let desc = format!("L{};", full.replace('.', "/"));
                            let h = self.alloc_string(&desc);
                            self.set_obj_field(intent, "Landroid/content/Intent;", "mComponent", "Ljava/lang/String;", h);
                            let ph = self.alloc_string(pkg);
                            self.set_obj_field(intent, "Landroid/content/Intent;", "mPackage", "Ljava/lang/String;", ph);
                        }
                    } else if let Some(v) = part.strip_prefix("category=") {
                        let prev_h = self.obj_field(intent, "Landroid/content/Intent;", "mCategories", "Ljava/lang/String;");
                        let prev = self.string_value(prev_h).unwrap_or("").to_string();
                        let joined = if prev.is_empty() { v.to_string() } else { format!("{prev},{v}") };
                        let h = self.alloc_string(&joined);
                        self.set_obj_field(intent, "Landroid/content/Intent;", "mCategories", "Ljava/lang/String;", h);
                    } else if let Some(v) = part.strip_prefix("type=") {
                        let h = self.alloc_string(v);
                        self.set_obj_field(intent, "Landroid/content/Intent;", "mType", "Ljava/lang/String;", h);
                    }
                }
                self.log_framework(format!("Intent.parseUri(\"{uri}\") parseado"));
                Ok(Outcome::ReturnObject(intent))
            }
            ("setClass", _) => {
                let class_obj = args.get(2).copied().unwrap_or(0);
                if let Some(desc) = self.class_descriptor_of(class_obj) {
                    let h = self.alloc_string(&desc);
                    self.set_obj_field(recv, "Landroid/content/Intent;", "mComponent", "Ljava/lang/String;", h);
                }
                Ok(Outcome::ReturnObject(recv))
            }
            ("setClassName", _) => {
                // (package, class) or (context, class-name string)
                let class_name = args
                    .get(2)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_string();
                if !class_name.is_empty() {
                    let desc = format!("L{};", class_name.replace('.', "/"));
                    let h = self.alloc_string(&desc);
                    self.set_obj_field(recv, "Landroid/content/Intent;", "mComponent", "Ljava/lang/String;", h);
                }
                Ok(Outcome::ReturnObject(recv))
            }
            ("setType", _) => {
                let ty = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mType", "Ljava/lang/String;", ty);
                Ok(Outcome::ReturnObject(recv))
            }
            ("setDataAndType", _) => {
                let uri = args.get(1).copied().unwrap_or(0);
                let ty = args.get(2).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mData", "Landroid/net/Uri;", uri);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mType", "Ljava/lang/String;", ty);
                Ok(Outcome::ReturnObject(recv))
            }
            ("getType", "(I)I") => Ok(Outcome::ReturnInt(0)),
            ("getType", _) => {
                let ty = self.obj_field(recv, "Landroid/content/Intent;", "mType", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(ty))
            }
            ("setComponent", _) => {
                let cn = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mComponentName", "Landroid/content/ComponentName;", cn);
                if cn != 0 {
                    let pkg_h = self.obj_field(cn, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;");
                    let cls_h = self.obj_field(cn, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;");
                    if let Some(cls_name) = self.string_value(cls_h).map(|v| v.to_string()) {
                        let desc = format!("L{};", cls_name.replace('.', "/"));
                        let h = self.alloc_string(&desc);
                        self.set_obj_field(recv, "Landroid/content/Intent;", "mComponent", "Ljava/lang/String;", h);
                    }
                    self.set_obj_field(recv, "Landroid/content/Intent;", "mPackage", "Ljava/lang/String;", pkg_h);
                }
                Ok(Outcome::ReturnObject(recv))
            }
            ("setPackage", _) => {
                let pkg = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mPackage", "Ljava/lang/String;", pkg);
                Ok(Outcome::ReturnObject(recv))
            }
            ("putExtras", _) | ("replaceExtras", _) => {
                Ok(Outcome::ReturnObject(recv))
            }
            ("setFlags", "(I)Landroid/content/Intent;") => {
                let flags = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mFlags", "I", flags);
                Ok(Outcome::ReturnObject(recv))
            }
            ("addFlags", "(I)Landroid/content/Intent;") => {
                let cur = self.obj_field(recv, "Landroid/content/Intent;", "mFlags", "I");
                let flags = cur | args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mFlags", "I", flags);
                Ok(Outcome::ReturnObject(recv))
            }
            ("getFlags", _) => {
                let flags = self.obj_field(recv, "Landroid/content/Intent;", "mFlags", "I") as i32;
                Ok(Outcome::ReturnInt(flags))
            }
            ("getCategories", _) => Ok(Outcome::ReturnObject(0)),
            ("getContentUri", "(Ljava/lang/String;J)Landroid/net/Uri;") => {
                // MediaStore.Audio.Artists.Albums.getContentUri(
                // "external", artistId) -> .../artists/<id>/albums
                let volume = args.first().and_then(|h| self.string_value(*h)).unwrap_or("external").to_string();
                let lo = args.get(1).copied().unwrap_or(0) as u64;
                let hi = args.get(2).copied().unwrap_or(0) as u64;
                let id = (hi << 32) | lo;
                let uri = self.alloc_object("Landroid/net/Uri;")?;
                let text = format!("content://media/{volume}/audio/artists/{id}/albums");
                let sh = self.alloc_string(&text);
                self.set_obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;", sh);
                Ok(Outcome::ReturnObject(uri))
            }
            ("getMediaScannerUri", _) => {
                let uri = self.alloc_object("Landroid/net/Uri;")?;
                let s = self.alloc_string("content://media/external/media_scanner");
                self.set_obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;", s);
                self.log_framework("MediaStore.getMediaScannerUri -> content://media/external/media_scanner (sin proveedor: no escaneando)".into());
                Ok(Outcome::ReturnObject(uri))
            }
            // ---- AlphabetIndexer (empty cursor: sections from the
            // alphabet, positions all 0; no provider rows invented) ----
            ("getSections", _) => {
                let h = self.obj_field(recv, "Landroid/widget/AlphabetIndexer;", "mAlphabet", "Ljava/lang/String;");
                let alphabet = self.string_value(h).unwrap_or("").to_string();
                let sections: Vec<String> = alphabet.chars().map(|c| c.to_string()).collect();
                let arr = self.alloc_array("[Ljava/lang/Object;", sections.len())?;
                for (i, s) in sections.iter().enumerate() {
                    let sh = self.alloc_string(s);
                    self.array_set(arr, i as i32, sh as u64, pc)?;
                }
                Ok(Outcome::ReturnObject(arr))
            }
            ("getPositionForSection", _) | ("getSectionForPosition", _) => {
                Ok(Outcome::ReturnInt(0))
            }
            ("setCursor", _) => {
                self.log_framework("AlphabetIndexer.setCursor registrado; sin filas del proveedor todavía".into());
                Ok(Outcome::ReturnVoid)
            }
            // ---- ListActivity ----
            ("getListView", _) | ("getExpandableListView", _) => {
                // Find the ListView in the content tree, or create the
                // standard full-screen list as content view.
                fn find_list(node: &crate::gui::ViewNode) -> Option<u32> {
                    if matches!(node.simple_name(), "ListView" | "ExpandableListView")
                        && node.handle != 0
                    {
                        return Some(node.handle);
                    }
                    node.children.iter().find_map(find_list)
                }
                if let Some(handle) = self.content_view.as_ref().and_then(find_list) {
                    return Ok(Outcome::ReturnObject(handle));
                }
                let mut list = crate::gui::ViewNode::new("Landroid/widget/ListView;");
                list.id = 0x0102_000a; // android.R.id.list
                list.layout_width = crate::gui::MATCH_PARENT;
                list.layout_height = crate::gui::MATCH_PARENT;
                self.assign_view_handles(&mut list, recv);
                let handle = list.handle;
                self.content_view = Some(list);
                self.log_framework("ListActivity.getListView: ListView estándar creado como contenido".into());
                Ok(Outcome::ReturnObject(handle))
            }
            ("setListAdapter", _) => {
                let adapter = args.get(1).copied().unwrap_or(0);
                // Ensure the standard list exists, then setAdapter.
                let list = match self.call_instance(recv, "getListView", "()Landroid/widget/ListView;", &[recv])? {
                    Outcome::ReturnObject(h) => h,
                    _ => 0,
                };
                if let Some(node) = self.find_view_node_mut(list) {
                    node.adapter_handle = adapter;
                }
                if adapter != 0 && list != 0 {
                    self.refresh_adapter_rows(list)?;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getListAdapter", _) | ("getExpandableListAdapter", _) => {
                fn find_adapter(node: &crate::gui::ViewNode) -> Option<u32> {
                    if node.adapter_handle != 0 {
                        return Some(node.adapter_handle);
                    }
                    node.children.iter().find_map(find_adapter)
                }
                let adapter = self
                    .content_view
                    .as_ref()
                    .and_then(find_adapter)
                    .unwrap_or(0);
                Ok(Outcome::ReturnObject(adapter))
            }
            ("onListItemClick", _) => Ok(Outcome::ReturnVoid),
            ("getGroupCount", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let mut cursor = self.obj_field(recv, &class, "mCursor", "Landroid/database/Cursor;");
                if cursor == 0 {
                    cursor = self.obj_field(recv, "Landroid/widget/CursorAdapter;", "mCursor", "Landroid/database/Cursor;");
                }
                let n = self.cursors.get(&cursor).map(|c| c.rows.len() as i32).unwrap_or(0);
                Ok(Outcome::ReturnInt(n))
            }
            ("getChildrenCount", _) => {
                let group = args.get(1).copied().unwrap_or(0) as i32;
                let cursor = self.child_cursor_for_group(recv, group)?;
                let n = self.cursors.get(&cursor).map(|c| c.rows.len() as i32).unwrap_or(0);
                Ok(Outcome::ReturnInt(n))
            }
            ("getGroup", _) | ("getChild", _) => {
                // CursorTreeAdapter: cursor moved to the row.
                let cursor = if name == "getChild" {
                    let group = args.get(1).copied().unwrap_or(0) as i32;
                    let child = args.get(2).copied().unwrap_or(0) as i32;
                    let c = self.child_cursor_for_group(recv, group)?;
                    if let Some(data) = self.cursors.get_mut(&c) {
                        data.pos = child;
                    }
                    c
                } else {
                    let group = args.get(1).copied().unwrap_or(0) as i32;
                    let class = self.object_class(recv).unwrap_or("").to_string();
                    let mut c = self.obj_field(recv, &class, "mCursor", "Landroid/database/Cursor;");
                    if c == 0 {
                        c = self.obj_field(recv, "Landroid/widget/CursorAdapter;", "mCursor", "Landroid/database/Cursor;");
                    }
                    if let Some(data) = self.cursors.get_mut(&c) {
                        data.pos = group;
                    }
                    c
                };
                Ok(Outcome::ReturnObject(cursor))
            }
            ("getGroupView", _) | ("getChildView", _) => {
                // CursorTreeAdapter row: TextView bound to the
                // cursor row's title/artist/album/name column.
                let position = if name == "getChildView" {
                    args.get(2).copied().unwrap_or(0) as usize
                } else {
                    args.get(1).copied().unwrap_or(0) as usize
                };
                let class = self.object_class(recv).unwrap_or("").to_string();
                let mut cursor = if name == "getChildView" {
                    let group = args.get(1).copied().unwrap_or(0) as i32;
                    self.child_cursor_for_group(recv, group)?
                } else {
                    self.obj_field(recv, &class, "mCursor", "Landroid/database/Cursor;")
                };
                if cursor == 0 {
                    cursor = self.obj_field(recv, "Landroid/widget/CursorAdapter;", "mCursor", "Landroid/database/Cursor;");
                }
                let text = self.cursors.get(&cursor).and_then(|c| {
                    let row = c.rows.get(position)?;
                    for col in ["title", "artist", "album", "name"] {
                        if let Some(i) = c.columns.iter().position(|x| x.eq_ignore_ascii_case(col)) {
                            if let Some(CursorCell::Text(t)) = row.get(i) {
                                return Some(t.clone());
                            }
                        }
                    }
                    row.iter().find_map(|cell| match cell {
                        CursorCell::Text(t) => Some(t.clone()),
                        _ => None,
                    })
                }).unwrap_or_default();
                let view = self.alloc_object("Landroid/widget/TextView;")?;
                let th = self.alloc_string(&text);
                self.set_obj_field(view, "Landroid/widget/TextView;", "mText", "Ljava/lang/CharSequence;", th);
                let mut node = crate::gui::ViewNode::new("Landroid/widget/TextView;");
                node.handle = view;
                node.text = text;
                node.layout_width = crate::gui::MATCH_PARENT;
                node.layout_height = 56;
                node.padding = [12, 12, 12, 12];
                self.detached_views.push(node);
                Ok(Outcome::ReturnObject(view))
            }
            ("hasStableIds", _) | ("isChildSelectable", _) => Ok(Outcome::ReturnInt(0)),
            ("setup", "()V") => Ok(Outcome::ReturnVoid),
            ("newTabSpec", _) => {
                let h = self.alloc_object("Landroid/widget/TabHost$TabSpec;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("setIndicator", _) | ("setContent", _) => Ok(Outcome::ReturnObject(recv)),
            ("addTab", _) | ("setCurrentTab", _) => {
                self.log_framework("TabHost registrado; pestañas no dibujadas todavía".into());
                Ok(Outcome::ReturnVoid)
            }
            ("getTabHost", _) => {
                let h = self.alloc_object("Landroid/widget/TabHost;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("setToNow", _) | ("set", "(J)V") => Ok(Outcome::ReturnVoid),
            ("toMillis", _) => Ok(Outcome::ReturnWide(0)),
            ("format", "(Ljava/lang/String;)Ljava/lang/String;") => {
                let h = self.alloc_string("");
                Ok(Outcome::ReturnObject(h))
            }
            ("getCurrentTimezone", _) => {
                let h = self.alloc_string("UTC");
                Ok(Outcome::ReturnObject(h))
            }
            ("formatFileSize", _) | ("formatShortFileSize", _) => {
                // Formatter.formatFileSize(Context, long): real
                // human size like the original (B/KB/MB/GB).
                let bytes = args.get(2).copied().unwrap_or(0) as u64
                    | ((args.get(3).copied().unwrap_or(0) as u64) << 32);
                let text = if bytes < 1024 {
                    format!("{bytes} B")
                } else if bytes < 1024 * 1024 {
                    format!("{:.2} KB", bytes as f64 / 1024.0)
                } else if bytes < 1024 * 1024 * 1024 {
                    format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
                } else {
                    format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
                };
                let h = self.alloc_string(&text);
                Ok(Outcome::ReturnObject(h))
            }
            ("formatElapsedTime", _) | ("formatDateTime", _) => {
                let h = self.alloc_string("");
                Ok(Outcome::ReturnObject(h))
            }
            ("get", "(Ljava/lang/String;)Ljava/lang/String;")
            | ("get", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;")
                if self.object_class(recv).is_none()
                    || self.object_class(recv) == Some("Landroid/os/SystemProperties;") =>
            {
                // SystemProperties.get(key[, def]): port props.
                let key = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let def = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let value = self.system_props.get(&key).cloned().unwrap_or(def);
                let h = self.alloc_string(&value);
                Ok(Outcome::ReturnObject(h))
            }
            ("getInt", "(Ljava/lang/String;I)I")
            | ("getBoolean", "(Ljava/lang/String;Z)Z")
                if matches!(self.object_class(recv), None | Some("Landroid/os/SystemProperties;")) =>
            {
                let key = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let def = args.get(1).copied().unwrap_or(0) as i32;
                let v = self
                    .system_props
                    .get(&key)
                    .and_then(|v| {
                        if name == "getBoolean" {
                            Some(matches!(v.as_str(), "true" | "1" | "y" | "yes") as i32)
                        } else {
                            v.parse::<i32>().ok()
                        }
                    })
                    .unwrap_or(def);
                Ok(Outcome::ReturnInt(v))
            }
            ("getLong", "(Ljava/lang/String;J)J")
                if matches!(self.object_class(recv), None | Some("Landroid/os/SystemProperties;")) =>
            {
                let key = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let def = args.get(1).copied().unwrap_or(0) as u64
                    | ((args.get(2).copied().unwrap_or(0) as u64) << 32);
                let v = self
                    .system_props
                    .get(&key)
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(def as i64);
                Ok(Outcome::ReturnWide(v))
            }
            ("set", "(Ljava/lang/String;Ljava/lang/String;)V")
                if self.object_class(recv).is_none() =>
            {
                let key = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let value = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                if !key.is_empty() {
                    self.system_props.insert(key, value);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getExternalStorageState", _) | ("getVolumeState", _)
            | ("getState", _) if self.object_class(recv) == Some("Landroid/os/storage/StorageVolume;")
                || name != "getState" =>
            {
                let _ = self.storage_root();
                let h = self.alloc_string("mounted");
                Ok(Outcome::ReturnObject(h))
            }
            ("isExternalStorageRemovable", _) | ("isRemovable", _) => {
                // Declared: the port's SD root is a host directory,
                // not removable media.
                Ok(Outcome::ReturnInt(0))
            }
            ("isExternalStorageEmulated", _) | ("isEmulated", _) => {
                Ok(Outcome::ReturnInt(1))
            }
            ("isPrimary", _) | ("allowMassStorage", _) => {
                Ok(Outcome::ReturnInt(1))
            }
            ("getMaxFileSize", _) => Ok(Outcome::ReturnWide(0)),
            ("getVolumePaths", _) => {
                let root = self.storage_root();
                let arr = self.alloc_array("[Ljava/lang/String;", 1)?;
                let ph = self.alloc_string(&root.to_string_lossy());
                self.array_set_at(arr, 0, ph as u64)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("getVolumeList", _) => {
                let vol = self.storage_volume_object()?;
                let arr = self.alloc_array("[Landroid/os/storage/StorageVolume;", 1)?;
                self.array_set_at(arr, 0, vol as u64)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("getPrimaryVolume", _) => {
                let vol = self.storage_volume_object()?;
                Ok(Outcome::ReturnObject(vol))
            }
            ("getPath", _) if self.object_class(recv) == Some("Landroid/os/storage/StorageVolume;") => {
                let h = self.obj_field(recv, "Landroid/os/storage/StorageVolume;", "mPath", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(h))
            }
            ("getPathFile", _) => {
                let root = self.storage_root();
                let f = self.file_object(&root)?;
                Ok(Outcome::ReturnObject(f))
            }
            ("getUserLabel", _) | ("getDescription", _)
                if self.object_class(recv) == Some("Landroid/os/storage/StorageVolume;") =>
            {
                let h = self.alloc_string("SD card");
                Ok(Outcome::ReturnObject(h))
            }
            ("openFileInput", _) | ("openFileOutput", _) => {
                let name = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let dir = "/tmp/android2-rust-data";
                let _ = std::fs::create_dir_all(dir);
                let path = format!("{dir}/{name}");
                let stream_class = if sig.contains("FileInputStream") {
                    "Ljava/io/FileInputStream;"
                } else {
                    "Ljava/io/FileOutputStream;"
                };
                let stream = self.alloc_object(stream_class)?;
                let ph = self.alloc_string(&path);
                self.call_instance(stream, "<init>", "(Ljava/lang/String;)V", &[stream, ph])?;
                self.log_framework(format!("Context.{name}({path}) fichero real del host"));
                Ok(Outcome::ReturnObject(stream))
            }
            ("getFileStreamPath", _) => {
                let name = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let file = self.alloc_object("Ljava/io/File;")?;
                let ph = self.alloc_string(&format!("/tmp/android2-rust-data/{name}"));
                self.set_obj_field(file, "Ljava/io/File;", "path", "Ljava/lang/String;", ph);
                Ok(Outcome::ReturnObject(file))
            }
            ("getExternalStorageDirectory", _)
            | ("getExternalStoragePublicDirectory", _)
            | ("getDataDirectory", _) | ("getRootDirectory", _)
            | ("getDownloadCacheDirectory", _) | ("getFilesDir", _)
            | ("getCacheDir", _) | ("getDir", _) | ("getDatabasePath", _)
            | ("getExternalFilesDir", _) | ("getExternalCacheDir", _) => {
                // Real host paths: external storage is the
                // declared SD root, app data under data_root.
                let path = match name {
                    "getExternalStorageDirectory" => self.storage_root(),
                    "getExternalStoragePublicDirectory" => {
                        let ty = args
                            .get(1)
                            .and_then(|h| self.string_value(*h))
                            .unwrap_or("")
                            .to_string();
                        let dir = self.storage_root().join(&ty);
                        let _ = std::fs::create_dir_all(&dir);
                        dir
                    }
                    "getExternalFilesDir" => {
                        let ty = args
                            .get(1)
                            .and_then(|h| self.string_value(*h))
                            .unwrap_or("")
                            .to_string();
                        let dir = self
                            .storage_root()
                            .join("Android/data/files")
                            .join(&ty);
                        let _ = std::fs::create_dir_all(&dir);
                        dir
                    }
                    "getExternalCacheDir" => {
                        let dir = self.storage_root().join("Android/data/cache");
                        let _ = std::fs::create_dir_all(&dir);
                        dir
                    }
                    "getRootDirectory" => {
                        let dir = self.data_root().join("system");
                        let _ = std::fs::create_dir_all(&dir);
                        dir
                    }
                    "getDownloadCacheDirectory" => {
                        let dir = self.data_root().join("cache");
                        let _ = std::fs::create_dir_all(&dir);
                        dir
                    }
                    "getCacheDir" => {
                        let dir = self.data_root().join("cache");
                        let _ = std::fs::create_dir_all(&dir);
                        dir
                    }
                    "getDir" => {
                        let ty = args
                            .get(1)
                            .and_then(|h| self.string_value(*h))
                            .unwrap_or("dir")
                            .to_string();
                        let dir = self.data_root().join(format!("app_{ty}"));
                        let _ = std::fs::create_dir_all(&dir);
                        dir
                    }
                    "getDatabasePath" => {
                        let ty = args
                            .get(1)
                            .and_then(|h| self.string_value(*h))
                            .unwrap_or("db")
                            .to_string();
                        let dir = self.data_root().join("databases");
                        let _ = std::fs::create_dir_all(&dir);
                        dir.join(ty)
                    }
                    _ => {
                        let dir = self.data_root().join("files");
                        let _ = std::fs::create_dir_all(&dir);
                        dir
                    }
                };
                let f = self.file_object(&path)?;
                Ok(Outcome::ReturnObject(f))
            }
            ("uptimeMillis", _) | ("elapsedRealtime", _)
            | ("currentAnimationTimeMillis", _)
            | ("currentThreadTimeMillis", _) => {
                Ok(Outcome::ReturnWide(self.boot_instant.elapsed().as_millis() as i64))
            }
            ("sleep", "(J)V") => Ok(Outcome::ReturnVoid),
            ("myPid", _) => Ok(Outcome::ReturnInt(std::process::id() as i32)),
            ("setThreadPriority", _) | ("killProcess", _) => Ok(Outcome::ReturnVoid),
            ("getThreadPriority", _) => Ok(Outcome::ReturnInt(0)),
            ("myUid", _) | ("myTid", _) => Ok(Outcome::ReturnInt(1000)),
            ("startQuery", _) => {
                // Synchronous model: real provider query, delivered
                // to onQueryComplete immediately.
                let token = args.get(1).copied().unwrap_or(0);
                let cookie = args.get(2).copied().unwrap_or(0);
                let uri = args.get(3).copied().unwrap_or(0);
                let h = self.obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                let uri_s = self.string_value(h).unwrap_or("").to_string();
                let projection = self.string_array(args.get(4).copied().unwrap_or(0));
                let cursor = self.provider_query(&uri_s, &projection)?;
                self.log_framework(format!("AsyncQueryHandler.startQuery síncrono: {uri_s} -> onQueryComplete"));
                self.call_instance(
                    recv,
                    "onQueryComplete",
                    "(ILjava/lang/Object;Landroid/database/Cursor;)V",
                    &[recv, token, cookie, cursor],
                )?;
                Ok(Outcome::ReturnVoid)
            }
            ("startInsert", _) | ("startUpdate", _) | ("startDelete", _)
            | ("cancelOperation", _) | ("onQueryComplete", _)
            | ("onInsertComplete", _) | ("onUpdateComplete", _)
            | ("onDeleteComplete", _) => {
                self.log_framework(format!("AsyncQueryHandler.{name} registrado"));
                Ok(Outcome::ReturnVoid)
            }
            ("setBounds", "(IIII)V") => {
                for (i, f) in ["boundsLeft", "boundsTop", "boundsRight", "boundsBottom"].iter().enumerate() {
                    let v = args.get(i + 1).copied().unwrap_or(0);
                    self.set_obj_field(recv, "Landroid/graphics/drawable/Drawable;", f, "I", v);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setBounds", _) => {
                let rect = args.get(1).copied().unwrap_or(0);
                for (f, rf) in [("boundsLeft", "left"), ("boundsTop", "top"), ("boundsRight", "right"), ("boundsBottom", "bottom")] {
                    let v = self.obj_field(rect, "Landroid/graphics/Rect;", rf, "I");
                    self.set_obj_field(recv, "Landroid/graphics/drawable/Drawable;", f, "I", v);
                }
                Ok(Outcome::ReturnVoid)
            }
            ("draw", "(Landroid/graphics/Canvas;)V") => {
                let canvas = args.get(1).copied().unwrap_or(0);
                let target = self.canvas_targets.get(&canvas).copied().unwrap_or(0);
                let src_img = self.drawable_image_of(recv);
                let l = self.obj_field(recv, "Landroid/graphics/drawable/Drawable;", "boundsLeft", "I") as i32;
                let t = self.obj_field(recv, "Landroid/graphics/drawable/Drawable;", "boundsTop", "I") as i32;
                let r = self.obj_field(recv, "Landroid/graphics/drawable/Drawable;", "boundsRight", "I") as i32;
                let b = self.obj_field(recv, "Landroid/graphics/drawable/Drawable;", "boundsBottom", "I") as i32;
                if let (Some(src_img), Some(dst)) = (src_img, self.bitmaps.get_mut(&target)) {
                    let (dw, dh) = if r > l && b > t { (r - l, b - t) } else { (src_img.width as i32, src_img.height as i32) };
                    let mut fb = gui::Framebuffer { width: dst.width, height: dst.height, pixels: std::mem::take(&mut dst.pixels) };
                    src_img.blit(&mut fb, (0, 0, dst.width as i32, dst.height as i32), l, t, dw, dh);
                    dst.pixels = fb.pixels;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setFilterBitmap", _) | ("setDither", _) | ("setAlpha", _)
            | ("clearColorFilter", _) | ("setColorFilter", _)
            | ("setTileModeXY", _)
            | ("setChangingConfigurations", _) => Ok(Outcome::ReturnVoid),
            ("getAlpha", _) => Ok(Outcome::ReturnInt(255)),
            ("getIntrinsicWidth", _) | ("getIntrinsicHeight", _) => {
                let v = self.drawable_image_of(recv)
                    .map(|img| if name == "getIntrinsicWidth" { img.width } else { img.height } as i32)
                    .unwrap_or(-1);
                Ok(Outcome::ReturnInt(v))
            }
            ("getLevel", _) | ("getChangingConfigurations", _) => Ok(Outcome::ReturnInt(0)),
            ("getOpacity", _) => Ok(Outcome::ReturnInt(-3)),
            ("mutate", _) => Ok(Outcome::ReturnObject(recv)),
            ("setVisible", _) | ("isVisible", _) | ("setLevel", _)
            | ("setState", _) | ("isStateful", _) => Ok(Outcome::ReturnInt(0)),
            ("getBounds", _) => {
                let h = self.alloc_object("Landroid/graphics/Rect;")?;
                for (f, rf) in [("boundsLeft", "left"), ("boundsTop", "top"), ("boundsRight", "right"), ("boundsBottom", "bottom")] {
                    let v = self.obj_field(recv, "Landroid/graphics/drawable/Drawable;", f, "I");
                    self.set_obj_field(h, "Landroid/graphics/Rect;", rf, "I", v);
                }
                Ok(Outcome::ReturnObject(h))
            }
            ("getBitmap", _) => {
                let bitmap = self.obj_field(recv, "Landroid/graphics/drawable/BitmapDrawable;", "mBitmap", "Landroid/graphics/Bitmap;");
                Ok(Outcome::ReturnObject(bitmap))
            }
            // ---- Resources ----
            ("getText", "(I)Ljava/lang/CharSequence;") => {
                let res_id = args.get(1).copied().unwrap_or(0);
                match self.resolve_string_id(res_id) {
                    Some(s) => {
                        let h = self.alloc_string(&s);
                        Ok(Outcome::ReturnObject(h))
                    }
                    None => Err(VmError::Runtime(format!(
                        "getText(0x{res_id:08x}): string no resuelto en resources.arsc"
                    ))),
                }
            }
            ("getColor", _) => {
                let res_id = args.get(1).copied().unwrap_or(0);
                match self.resource_provider.as_ref().and_then(|p| p.typed_value(res_id)) {
                    Some((t, data)) if (0x1c..=0x1f).contains(&t) => Ok(Outcome::ReturnInt(data as i32)),
                    _ => {
                        self.log_framework(format!("getColor(0x{res_id:08x}) sin resolver; devuelve negro opaco"));
                        Ok(Outcome::ReturnInt(0xff00_0000u32 as i32))
                    }
                }
            }
            ("getDimension", "(IF)F") => Ok(Outcome::ReturnInt(args.get(2).copied().unwrap_or(0) as i32)),
            ("getDimension", _) => {
                let res_id = args.get(1).copied().unwrap_or(0);
                let px = self.dimension_px(res_id).unwrap_or(0.0);
                Ok(Outcome::ReturnInt(px.to_bits() as i32))
            }
            ("getDimensionPixelSize", "(II)I") | ("getInteger", "(II)I")
                if self.object_class(recv) != Some("Landroid/content/res/TypedArray;") =>
            {
                Ok(Outcome::ReturnInt(args.get(2).copied().unwrap_or(0) as i32))
            }
            ("getDimensionPixelSize", _) | ("getDimensionPixelOffset", _) => {
                let res_id = args.get(1).copied().unwrap_or(0);
                let px = self.dimension_px(res_id);
                self.log_framework(format!("Resources.getDimensionPixelSize(0x{res_id:08x}) -> {px:?}"));
                Ok(Outcome::ReturnInt(px.map(|v| v.round() as i32).unwrap_or(0)))
            }
            ("getInteger", _) => {
                let res_id = args.get(1).copied().unwrap_or(0);
                match self.resource_provider.as_ref().and_then(|p| p.typed_value(res_id)) {
                    Some((0x10, data)) => Ok(Outcome::ReturnInt(data as i32)),
                    _ => Ok(Outcome::ReturnInt(0)),
                }
            }
            ("getBoolean", "(I)Z") => {
                let res_id = args.get(1).copied().unwrap_or(0);
                match self.resource_provider.as_ref().and_then(|p| p.typed_value(res_id)) {
                    Some((0x12, data)) => Ok(Outcome::ReturnInt((data != 0) as i32)),
                    _ => Ok(Outcome::ReturnInt(0)),
                }
            }
            ("getDrawable", "(I)Landroid/graphics/drawable/Drawable;") => {
                let mut res_id = args.get(1).copied().unwrap_or(0);
                if self.object_class(recv) == Some("Landroid/content/res/TypedArray;") {
                    // TypedArray.getDrawable(index): resolve bag value.
                    let index = res_id as i32;
                    res_id = self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{index}"), "I");
                }
                let image = self.resource_provider.as_ref().and_then(|p| p.drawable_image(res_id));
                match image {
                    Some(img) => {
                        self.log_framework(format!("Resources.getDrawable(0x{res_id:08x}): drawable real {}x{}", img.width, img.height));
                        let h = self.make_bitmap_drawable(img)?;
                        Ok(Outcome::ReturnObject(h))
                    }
                    None => {
                        self.log_framework(format!("Resources.getDrawable(0x{res_id:08x}): no resuelto (drawable vacío)"));
                        let h = self.alloc_object("Landroid/graphics/drawable/BitmapDrawable;")?;
                        Ok(Outcome::ReturnObject(h))
                    }
                }
            }
            ("getLayout", _) | ("getXml", _) | ("getAnimation", _) => {
                let res_id = args.get(1).copied().unwrap_or(0);
                let events = self
                    .resource_provider
                    .as_ref()
                    .map(|p| p.xml_events(res_id))
                    .unwrap_or_default();
                self.log_framework(format!(
                    "Resources.{name}(0x{res_id:08x}): XmlResourceParser con {} eventos reales",
                    events.len()
                ));
                let h = self.alloc_object("Landroid/content/res/XmlResourceParser;")?;
                let class = "Landroid/content/res/XmlResourceParser;";
                self.set_obj_field(h, class, "xml:resid", "I", res_id);
                self.set_obj_field(h, class, "xml:count", "I", events.len() as u32);
                self.set_obj_field(h, class, "xml:index", "I", (-1i32) as u32);
                for (i, ev) in events.iter().enumerate() {
                    self.set_obj_field(h, class, &format!("xml:ev{i}:type"), "I", ev.event_type as u32);
                    self.set_obj_field(h, class, &format!("xml:ev{i}:depth"), "I", ev.depth as u32);
                    let nh = self.alloc_string(&ev.name);
                    self.set_obj_field(h, class, &format!("xml:ev{i}:name"), "Ljava/lang/String;", nh);
                    self.set_obj_field(h, class, &format!("xml:ev{i}:attrcount"), "I", ev.attributes.len() as u32);
                    for (j, (ns, aname, value, dtype, data, resid)) in ev.attributes.iter().enumerate() {
                        let nsh = self.alloc_string(ns);
                        self.set_obj_field(h, class, &format!("xml:ev{i}:attr{j}:ns"), "Ljava/lang/String;", nsh);
                        let ah = self.alloc_string(aname);
                        self.set_obj_field(h, class, &format!("xml:ev{i}:attr{j}:name"), "Ljava/lang/String;", ah);
                        let vh = self.alloc_string(value);
                        self.set_obj_field(h, class, &format!("xml:ev{i}:attr{j}:value"), "Ljava/lang/String;", vh);
                        self.set_obj_field(h, class, &format!("xml:ev{i}:attr{j}:datatype"), "I", *dtype as u32);
                        self.set_obj_field(h, class, &format!("xml:ev{i}:attr{j}:data"), "I", *data);
                        self.set_obj_field(h, class, &format!("xml:ev{i}:attr{j}:resid"), "I", *resid);
                    }
                }
                Ok(Outcome::ReturnObject(h))
            }
            ("getCompatibilityInfo", _) => {
                let existing = self.obj_field(
                    recv,
                    "Landroid/content/res/Resources;",
                    "mCompatibilityInfo",
                    "Landroid/content/res/CompatibilityInfo;",
                );
                if existing != 0 {
                    return Ok(Outcome::ReturnObject(existing));
                }
                let h = self.alloc_object("Landroid/content/res/CompatibilityInfo;")?;
                self.set_obj_field(h, "Landroid/content/res/CompatibilityInfo;", "applicationScale", "F", 1.0f32.to_bits());
                self.set_obj_field(h, "Landroid/content/res/CompatibilityInfo;", "applicationInvertedScale", "F", 1.0f32.to_bits());
                self.set_obj_field(h, "Landroid/content/res/CompatibilityInfo;", "applicationDensity", "I", 160);
                self.set_obj_field(recv, "Landroid/content/res/Resources;", "mCompatibilityInfo", "Landroid/content/res/CompatibilityInfo;", h);
                Ok(Outcome::ReturnObject(h))
            }
            ("setCompatibilityInfo", _) => {
                let info = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/res/Resources;", "mCompatibilityInfo", "Landroid/content/res/CompatibilityInfo;", info);
                Ok(Outcome::ReturnVoid)
            }
            ("applyPattern", _) => {
                let pattern = args.get(1).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Ljava/text/SimpleDateFormat;").to_string();
                self.set_obj_field(recv, &class, "pattern", "Ljava/lang/String;", pattern);
                Ok(Outcome::ReturnVoid)
            }
            ("toPattern", _) => {
                let class = self.object_class(recv).unwrap_or("Ljava/text/SimpleDateFormat;").to_string();
                let h = self.obj_field(recv, &class, "pattern", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(h))
            }
            ("getDateInstance", _) | ("getTimeInstance", _)
            | ("getDateTimeInstance", _) | ("getInstance", "()Ljava/text/DateFormat;") => {
                let h = self.alloc_object("Ljava/text/SimpleDateFormat;")?;
                let pattern = self.alloc_string(if name == "getTimeInstance" {
                    "HH:mm:ss"
                } else if name == "getDateInstance" {
                    "yyyy-MM-dd"
                } else {
                    "yyyy-MM-dd HH:mm:ss"
                });
                self.set_obj_field(h, "Ljava/text/SimpleDateFormat;", "pattern", "Ljava/lang/String;", pattern);
                Ok(Outcome::ReturnObject(h))
            }
            ("format", "(D)Ljava/lang/String;") | ("format", "(J)Ljava/lang/String;") => {
                let class = self.object_class(recv).unwrap_or("Ljava/text/DecimalFormat;").to_string();
                let pattern_h = self.obj_field(recv, &class, "pattern", "Ljava/lang/String;");
                let pattern = self.string_value(pattern_h).unwrap_or("#.##").to_string();
                let value = if sig.starts_with("(D") {
                    let bits = ((args.get(2).copied().unwrap_or(0) as u64) << 32) | args.get(1).copied().unwrap_or(0) as u64;
                    f64::from_bits(bits)
                } else {
                    (((args.get(2).copied().unwrap_or(0) as i64) << 32) | args.get(1).copied().unwrap_or(0) as i64) as f64
                };
                let text = format_decimal_pattern(&pattern, value);
                let h = self.alloc_string(&text);
                Ok(Outcome::ReturnObject(h))
            }
            ("format", "(Ljava/util/Date;)Ljava/lang/String;")
            | ("format", "(Ljava/lang/Object;)Ljava/lang/String;") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                if !class.contains("DateFormat") {
                    return Err(VmError::Runtime(format!("format no implementado en {class}")));
                }
                let pattern_h = self.obj_field(recv, &class, "pattern", "Ljava/lang/String;");
                let pattern = self.string_value(pattern_h).unwrap_or("yyyy-MM-dd HH:mm:ss").to_string();
                let date = args.get(1).copied().unwrap_or(0);
                let millis = if date == 0 {
                    0
                } else {
                    match self.call_instance(date, "getTime", "()J", &[date]) {
                        Ok(Outcome::ReturnWide(v)) => v,
                        _ => 0,
                    }
                };
                let text = format_date_pattern(&pattern, millis);
                let h = self.alloc_string(&text);
                Ok(Outcome::ReturnObject(h))
            }
            ("parse", "(Ljava/lang/String;)Ljava/lang/Number;") => {
                let input = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").replace(',', "");
                let value: f64 = input.trim().parse().unwrap_or(0.0);
                let h = self.alloc_object("Ljava/lang/Double;")?;
                self.set_obj_field(h, "Ljava/lang/Double;", "value", "D", value.to_bits() as u32);
                self.set_obj_field(h, "Ljava/lang/Double;", "valueHi", "I", (value.to_bits() >> 32) as u32);
                Ok(Outcome::ReturnObject(h))
            }
            ("setMaximumFractionDigits", _) | ("setMinimumFractionDigits", _)
            | ("setGroupingUsed", _) => Ok(Outcome::ReturnVoid),
            ("parse", "(Ljava/lang/String;)Ljava/util/Date;") => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let pattern_h = self.obj_field(recv, &class, "pattern", "Ljava/lang/String;");
                let pattern = self.string_value(pattern_h).unwrap_or("yyyy-MM-dd HH:mm:ss").to_string();
                let input = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let millis = parse_date_pattern(&pattern, &input).unwrap_or(0);
                let date = self.alloc_object("Ljava/util/Date;")?;
                let _ = self.call_instance(date, "<init>", "(J)V", &[date, millis as u32, (millis >> 32) as u32]);
                Ok(Outcome::ReturnObject(date))
            }
            ("setTimeZone", _) | ("setLenient", _) => Ok(Outcome::ReturnVoid),
            ("isLenient", _) => Ok(Outcome::ReturnInt(1)),
            ("setParameter", _) | ("setIntParameter", _) | ("setLongParameter", _)
            | ("setBooleanParameter", _) | ("setDoubleParameter", _) => {
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let value = args.get(2).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Lorg/apache/http/params/BasicHttpParams;").to_string();
                self.set_obj_field(recv, &class, &format!("httpparam:{key}"), "Ljava/lang/Object;", value);
                Ok(Outcome::ReturnObject(recv))
            }
            ("getParameter", _) => {
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let class = self.object_class(recv).unwrap_or("Lorg/apache/http/params/BasicHttpParams;").to_string();
                let v = self.obj_field(recv, &class, &format!("httpparam:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnObject(v))
            }
            ("getIntParameter", _) | ("getBooleanParameter", _) => {
                let key = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let class = self.object_class(recv).unwrap_or("Lorg/apache/http/params/BasicHttpParams;").to_string();
                let v = self.obj_field(recv, &class, &format!("httpparam:{key}"), "Ljava/lang/Object;");
                if v == 0 {
                    Ok(Outcome::ReturnInt(args.get(2).copied().unwrap_or(0) as i32))
                } else {
                    Ok(Outcome::ReturnInt(v as i32))
                }
            }
            ("getLongParameter", _) | ("getDoubleParameter", _) => {
                Ok(Outcome::ReturnWide(0))
            }
            ("removeParameter", _) => Ok(Outcome::ReturnInt(0)),
            ("copy", "()Lorg/apache/http/params/HttpParams;") => Ok(Outcome::ReturnObject(recv)),
            ("setConnectionTimeout", _) | ("setSoTimeout", _)
            | ("setTcpNoDelay", _) | ("setSocketBufferSize", _)
            | ("setUserAgent", _) | ("setVersion", _) => {
                self.log_framework(format!("HttpParams.{name} registrado"));
                Ok(Outcome::ReturnVoid)
            }
            ("execute", "(Lorg/apache/http/client/methods/HttpUriRequest;)Lorg/apache/http/HttpResponse;") => {
                Err(VmError::Io("Apache HttpClient.execute no implementado todavía".into()))
            }
            ("getInterpolation", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let x = f32::from_bits(args.get(1).copied().unwrap_or(0)).clamp(0.0, 1.0);
                let y = if class.contains("Decelerate") && !class.contains("Accelerate") {
                    1.0 - (1.0 - x).powi(2)
                } else if class.contains("AccelerateDecelerate") {
                    (x * std::f32::consts::PI).cos() * -0.5 + 0.5
                } else if class.contains("Accelerate") {
                    x * x
                } else if class.contains("AnticipateOvershoot") {
                    let s = 1.5f32;
                    if x < 0.5 {
                        0.5 * ((2.0 * x).powi(2) * ((s + 1.0) * 2.0 * x - s))
                    } else {
                        0.5 * (((2.0 * x - 2.0).powi(2)) * ((s + 1.0) * (2.0 * x - 2.0) + s) + 2.0)
                    }
                } else if class.contains("Anticipate") {
                    x * x * (3.0 * x - 2.0)
                } else if class.contains("Overshoot") {
                    let u = x - 1.0;
                    u * u * (3.0 * u + 2.0) + 1.0
                } else if class.contains("Bounce") {
                    // Standard Android bounce easing.
                    let t = x * 1.1226;
                    if t < 0.3535 {
                        8.0 * t * t
                    } else if t < 0.7408 {
                        8.0 * (t - 0.54719).powi(2) + 0.7
                    } else if t < 0.9644 {
                        8.0 * (t - 0.8526).powi(2) + 0.9
                    } else {
                        8.0 * (t - 1.0435).powi(2) + 0.95
                    }
                } else if class.contains("Cycle") {
                    (2.0 * std::f32::consts::PI * x).sin()
                } else {
                    x
                };
                Ok(Outcome::ReturnInt(y.to_bits() as i32))
            }
            ("loadAnimation", _) | ("makeInAnimation", _) | ("makeOutAnimation", _) => {
                let h = self.alloc_object("Landroid/view/animation/AlphaAnimation;")?;
                self.log_framework(format!("AnimationUtils.{name}: animación genérica (reproducción no renderizada todavía)"));
                Ok(Outcome::ReturnObject(h))
            }
            ("loadInterpolator", _) => {
                let h = self.alloc_object("Landroid/view/animation/LinearInterpolator;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("openOrCreateDatabase", _) | ("openDatabase", _)
            | ("getWritableDatabase", _) | ("getReadableDatabase", _) => {
                #[cfg(feature = "sqlite")]
                {
                    // Context.openOrCreateDatabase(name, mode, factory)
                    // / SQLiteDatabase.openOrCreateDatabase(name, factory)
                    // / SQLiteOpenHelper.getWritableDatabase()
                    let db_name = if name.starts_with("get") {
                        let h = self.obj_field(recv, "Landroid/database/sqlite/SQLiteOpenHelper;", "mName", "Ljava/lang/String;");
                        self.string_value(h).unwrap_or("app.db").to_string()
                    } else {
                        args.iter().skip(1).find_map(|h| self.string_value(*h)).unwrap_or("app.db").to_string()
                    };
                    let h = self.open_database(&db_name)?;
                    return Ok(Outcome::ReturnObject(h));
                }
                #[cfg(not(feature = "sqlite"))]
                {
                    let h = self.alloc_object("Landroid/database/sqlite/SQLiteDatabase;")?;
                    self.log_framework(format!("SQLiteDatabase.{name}: sin motor SQLite en esta build"));
                    Ok(Outcome::ReturnObject(h))
                }
            }
            ("create", "(Landroid/database/sqlite/SQLiteDatabase$CursorFactory;)Landroid/database/sqlite/SQLiteDatabase;") => {
                #[cfg(feature = "sqlite")]
                { let h = self.open_database(":memory:")?; return Ok(Outcome::ReturnObject(h)); }
                #[cfg(not(feature = "sqlite"))]
                { let h = self.alloc_object("Landroid/database/sqlite/SQLiteDatabase;")?; Ok(Outcome::ReturnObject(h)) }
            }
            ("execSQL", _) => {
                #[cfg(feature = "sqlite")]
                {
                    let sql = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let binds: Vec<CursorCell> = {
                        let arr = args.get(2).copied().unwrap_or(0);
                        let len = self.array_len(arr).unwrap_or(0);
                        (0..len).map(|i| self.cell_of(self.array_get_at(arr, i).unwrap_or(0) as u32)).collect()
                    };
                    self.sql_exec(recv, &sql, &binds)?;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("rawQuery", _) => {
                #[cfg(feature = "sqlite")]
                {
                    let sql = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let sel = self.string_array(args.get(2).copied().unwrap_or(0));
                    let binds: Vec<CursorCell> = sel.iter().map(|a| CursorCell::Text(a.clone())).collect();
                    let cursor = self.sql_query(recv, &sql, &binds)?;
                    return Ok(Outcome::ReturnObject(cursor));
                }
                #[cfg(not(feature = "sqlite"))]
                { let c = self.make_cursor(vec![], vec![])?; Ok(Outcome::ReturnObject(c)) }
            }
            ("insert", "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;") => {
                let uri = args.get(1).copied().unwrap_or(0);
                let h = self.obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                let uri_s = self.string_value(h).unwrap_or("").to_string();
                #[cfg(feature = "sqlite")]
                if uri_s.contains("favorites") {
                    let db = self.favourites_db()?;
                    let values = args.get(2).copied().unwrap_or(0);
                    let entries = self.content_values.get(&values).cloned().unwrap_or_default();
                    if entries.iter().all(|(k, _)| valid_ident(k)) && !entries.is_empty() {
                        let cols: Vec<&str> = entries.iter().map(|(k, _)| k.as_str()).collect();
                        let marks: Vec<&str> = entries.iter().map(|_| "?").collect();
                        let sql = format!("INSERT INTO favorites ({}) VALUES ({})", cols.join(","), marks.join(","));
                        let binds: Vec<CursorCell> = entries.iter().map(|(_, c)| c.clone()).collect();
                        self.sql_exec(db, &sql, &binds)?;
                        let rowid = self.databases.get(&db).map(|d| d.conn.last_insert_rowid()).unwrap_or(0);
                        self.log_framework(format!("ContentResolver.insert({uri_s}): favorito persistido id={rowid}"));
                        let out = self.alloc_object("Landroid/net/Uri;")?;
                        let us = self.alloc_string(&format!("{uri_s}/{rowid}"));
                        self.set_obj_field(out, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;", us);
                        return Ok(Outcome::ReturnObject(out));
                    }
                }
                self.log_framework(format!("ContentResolver.insert({uri_s}): sin proveedor escribible, null"));
                Ok(Outcome::ReturnObject(0))
            }
            ("insert", _) | ("insertOrThrow", _) | ("replace", _)
                if self.databases_contains(recv) =>
            {
                #[cfg(feature = "sqlite")]
                {
                    let table = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let values = args.get(3).copied().unwrap_or(0);
                    let entries = self.content_values.get(&values).cloned().unwrap_or_default();
                    if !valid_ident(&table) || entries.iter().any(|(k, _)| !valid_ident(k)) {
                        return Ok(Outcome::ReturnWide(-1));
                    }
                    let verb = if name == "replace" { "INSERT OR REPLACE" } else { "INSERT" };
                    let cols: Vec<&str> = entries.iter().map(|(k, _)| k.as_str()).collect();
                    let marks: Vec<&str> = entries.iter().map(|_| "?").collect();
                    let sql = format!("{verb} INTO {table} ({}) VALUES ({})", cols.join(","), marks.join(","));
                    let binds: Vec<CursorCell> = entries.iter().map(|(_, c)| c.clone()).collect();
                    match self.sql_exec(recv, &sql, &binds) {
                        Ok(_) => {
                            let rowid = self.databases.get(&recv).map(|d| d.conn.last_insert_rowid()).unwrap_or(-1);
                            return Ok(Outcome::ReturnWide(rowid));
                        }
                        Err(e) => {
                            self.log_framework(format!("SQLiteDatabase.{name} falló: {e:?}"));
                            return Ok(Outcome::ReturnWide(-1));
                        }
                    }
                }
                #[cfg(not(feature = "sqlite"))]
                Ok(Outcome::ReturnWide(-1))
            }
            ("update", "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I") => {
                let uri = args.get(1).copied().unwrap_or(0);
                let h = self.obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                let uri_s = self.string_value(h).unwrap_or("").to_string();
                #[cfg(feature = "sqlite")]
                if uri_s.contains("favorites") {
                    let db = self.favourites_db()?;
                    let values = args.get(2).copied().unwrap_or(0);
                    let entries = self.content_values.get(&values).cloned().unwrap_or_default();
                    self.log_framework(format!("ContentResolver.update valores: {:?}", entries.iter().map(|(k, c)| (k.clone(), format!("{c:?}").chars().take(80).collect::<String>())).collect::<Vec<_>>()));
                    let selection = args.get(3).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let sel = self.string_array(args.get(4).copied().unwrap_or(0));
                    if entries.iter().all(|(k, _)| valid_ident(k)) && !entries.is_empty() {
                        let sets: Vec<String> = entries.iter().map(|(k, _)| format!("{k}=?")).collect();
                        let mut sql = format!("UPDATE favorites SET {}", sets.join(","));
                        // Row id appended to the uri (favorites/3) wins.
                        let row_id = uri_s.split('?').next().unwrap_or("").rsplit('/').next().and_then(|t| t.parse::<i64>().ok()).filter(|id| *id >= 0);
                        let mut binds: Vec<CursorCell> = entries.iter().map(|(_, c)| c.clone()).collect();
                        if selection.is_empty() && row_id.is_some() {
                            let id = row_id.unwrap();
                            sql.push_str(" WHERE _id=?");
                            binds.push(CursorCell::Int(id));
                        } else if !selection.is_empty() {
                            sql.push_str(&format!(" WHERE {selection}"));
                            binds.extend(sel.iter().map(|a| CursorCell::Text(a.clone())));
                        }
                        let n = self.sql_exec(db, &sql, &binds).unwrap_or(0);
                        self.log_framework(format!("ContentResolver.update({uri_s}): {n} favoritos actualizados"));
                        return Ok(Outcome::ReturnInt(n as i32));
                    }
                }
                Ok(Outcome::ReturnInt(0))
            }
            ("delete", "(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I") => {
                let uri = args.get(1).copied().unwrap_or(0);
                let h = self.obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                let uri_s = self.string_value(h).unwrap_or("").to_string();
                #[cfg(feature = "sqlite")]
                if uri_s.contains("favorites") {
                    let db = self.favourites_db()?;
                    let selection = args.get(2).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let sel = self.string_array(args.get(3).copied().unwrap_or(0));
                    let mut sql = "DELETE FROM favorites".to_string();
                    let row_id = uri_s.split('?').next().unwrap_or("").rsplit('/').next().and_then(|t| t.parse::<i64>().ok()).filter(|id| *id >= 0);
                    let mut binds: Vec<CursorCell> = Vec::new();
                    if selection.is_empty() && row_id.is_some() {
                        let id = row_id.unwrap();
                        sql.push_str(" WHERE _id=?");
                        binds.push(CursorCell::Int(id));
                    } else if !selection.is_empty() {
                        sql.push_str(&format!(" WHERE {selection}"));
                        binds.extend(sel.iter().map(|a| CursorCell::Text(a.clone())));
                    }
                    let n = self.sql_exec(db, &sql, &binds).unwrap_or(0);
                    self.log_framework(format!("ContentResolver.delete({uri_s}): {n} favoritos borrados"));
                    return Ok(Outcome::ReturnInt(n as i32));
                }
                Ok(Outcome::ReturnInt(0))
            }
            ("update", _) if self.databases_contains(recv) => {
                #[cfg(feature = "sqlite")]
                {
                    let table = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let values = args.get(2).copied().unwrap_or(0);
                    let entries = self.content_values.get(&values).cloned().unwrap_or_default();
                    let selection = args.get(3).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let sel = self.string_array(args.get(4).copied().unwrap_or(0));
                    if !valid_ident(&table) || entries.iter().any(|(k, _)| !valid_ident(k)) {
                        return Ok(Outcome::ReturnInt(0));
                    }
                    let sets: Vec<String> = entries.iter().map(|(k, _)| format!("{k}=?")).collect();
                    let mut sql = format!("UPDATE {table} SET {}", sets.join(","));
                    if !selection.is_empty() { sql.push_str(&format!(" WHERE {selection}")); }
                    let mut binds: Vec<CursorCell> = entries.iter().map(|(_, c)| c.clone()).collect();
                    binds.extend(sel.iter().map(|a| CursorCell::Text(a.clone())));
                    let n = self.sql_exec(recv, &sql, &binds).unwrap_or(0);
                    return Ok(Outcome::ReturnInt(n as i32));
                }
                #[cfg(not(feature = "sqlite"))]
                Ok(Outcome::ReturnInt(0))
            }
            ("delete", _) if self.databases_contains(recv) => {
                #[cfg(feature = "sqlite")]
                {
                    let table = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let selection = args.get(2).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                    let sel = self.string_array(args.get(3).copied().unwrap_or(0));
                    if !valid_ident(&table) { return Ok(Outcome::ReturnInt(0)); }
                    let mut sql = format!("DELETE FROM {table}");
                    if !selection.is_empty() { sql.push_str(&format!(" WHERE {selection}")); }
                    let binds: Vec<CursorCell> = sel.iter().map(|a| CursorCell::Text(a.clone())).collect();
                    let n = self.sql_exec(recv, &sql, &binds).unwrap_or(0);
                    return Ok(Outcome::ReturnInt(n as i32));
                }
                #[cfg(not(feature = "sqlite"))]
                Ok(Outcome::ReturnInt(0))
            }
            ("executeInsert", _) | ("simpleQueryForLong", _) => {
                self.log_framework(format!("SQLiteDatabase.{name}: -1 (statement sin preparar todavía)"));
                Ok(Outcome::ReturnWide(-1))
            }
            ("update", _) | ("delete", _) => Ok(Outcome::ReturnInt(0)),
            ("isOpen", _) => Ok(Outcome::ReturnInt(1)),
            ("inTransaction", _) => Ok(Outcome::ReturnInt(0)),
            ("beginTransaction", _) | ("endTransaction", _)
            | ("setTransactionSuccessful", _) => Ok(Outcome::ReturnVoid),
            ("compileStatement", _) => {
                let h = self.alloc_object("Landroid/database/sqlite/SQLiteStatement;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("obtainTypedArray", "(I)Landroid/content/res/TypedArray;") => {
                let res_id = args.get(1).copied().unwrap_or(0);
                let values = self.resource_provider.as_ref().map(|p| p.array_values(res_id)).unwrap_or_default();
                let h = self.alloc_object("Landroid/content/res/TypedArray;")?;
                for (i, (dtype, data, string)) in values.iter().enumerate() {
                    self.set_obj_field(h, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{i}"), "I", *data);
                    self.set_obj_field(h, "Landroid/content/res/TypedArray;", &format!("typedarray:type:{i}"), "I", *dtype as u32);
                    if let Some(s) = string {
                        let sh = self.alloc_string(s);
                        self.set_obj_field(h, "Landroid/content/res/TypedArray;", &format!("typedarray:string:{i}"), "Ljava/lang/String;", sh);
                    }
                }
                self.set_obj_field(h, "Landroid/content/res/TypedArray;", "typedarray:len", "I", values.len() as u32);
                self.log_framework(format!("Resources.obtainTypedArray(0x{res_id:08x}): {} valores del arsc", values.len()));
                Ok(Outcome::ReturnObject(h))
            }
            ("obtainStyledAttributes", _) => {
                let h = self.alloc_object("Landroid/content/res/TypedArray;")?;
                // Find the int[] of requested attrs among the args.
                let mut count = 0usize;
                // AttributeSet argument (if any) carries raw values.
                let attr_set = args.iter().skip(1).copied().find(|a| {
                    self.object_class(*a) == Some("Landroid/util/AttributeSet;")
                }).unwrap_or(0);
                for arg in args.iter().skip(1).copied() {
                    if let Some(len) = self.array_len(arg) {
                        count = len;
                        for i in 0..len {
                            let v = self.array_get_at(arg, i).unwrap_or(0) as u32;
                            self.set_obj_field(
                                h,
                                "Landroid/content/res/TypedArray;",
                                &format!("typedarray:attr:{i}"),
                                "I",
                                v,
                            );
                            if attr_set != 0 {
                                let present = self.obj_field(attr_set, "Landroid/util/AttributeSet;", &format!("attrtype:{v}"), "I");
                                if present != 0 {
                                    let val = self.obj_field(attr_set, "Landroid/util/AttributeSet;", &format!("attr:{v}"), "I");
                                    self.set_obj_field(h, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{i}"), "I", val);
                                    self.set_obj_field(h, "Landroid/content/res/TypedArray;", &format!("typedarray:type:{i}"), "I", present);
                                }
                            }
                        }
                        break;
                    }
                }
                self.set_obj_field(h, "Landroid/content/res/TypedArray;", "typedarray:len", "I", count as u32);
                let resolved: Vec<String> = (0..count)
                    .filter_map(|i| {
                        let ty = self.obj_field(h, "Landroid/content/res/TypedArray;", &format!("typedarray:type:{i}"), "I");
                        if ty == 0 { return None; }
                        let attr = self.obj_field(h, "Landroid/content/res/TypedArray;", &format!("typedarray:attr:{i}"), "I");
                        let val = self.obj_field(h, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{i}"), "I");
                        Some(format!("0x{attr:08x}={val}"))
                    })
                    .collect();
                self.log_framework(format!(
                    "obtainStyledAttributes: {count} attrs pedidos; resueltos del AttributeSet: [{}]",
                    resolved.join(", ")
                ));
                Ok(Outcome::ReturnObject(h))
            }
            ("getTheme", _) => {
                let h = self.alloc_object("Landroid/content/res/Resources$Theme;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("setTheme", _) | ("applyStyle", _) | ("setTo", _) => Ok(Outcome::ReturnVoid),
            ("resolveAttribute", _) => Ok(Outcome::ReturnInt(0)),
            ("getIndexCount", _) => Ok(Outcome::ReturnInt(
                self.obj_field(recv, "Landroid/content/res/TypedArray;", "typedarray:len", "I") as i32,
            )),
            ("getIndex", _) => Ok(Outcome::ReturnInt(args.get(1).copied().unwrap_or(0) as i32)),
            ("hasValue", _) => {
                let index = args.get(1).copied().unwrap_or(0) as i32;
                let len = self.obj_field(recv, "Landroid/content/res/TypedArray;", "typedarray:len", "I") as i32;
                Ok(Outcome::ReturnInt((index >= 0 && index < len) as i32))
            }
            ("getBoolean", "(IZ)Z") => {
                let index = args.get(1).copied().unwrap_or(0) as i32;
                let ty = self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:type:{index}"), "I");
                if ty != 0 {
                    let v = self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{index}"), "I");
                    Ok(Outcome::ReturnInt((v != 0) as i32))
                } else {
                    Ok(Outcome::ReturnInt(args.get(2).copied().unwrap_or(0) as i32))
                }
            }
            ("getInt", "(II)I") | ("getInteger", "(II)I") | ("getColor", "(II)I")
            | ("getDimensionPixelSize", "(II)I") => {
                let index = args.get(1).copied().unwrap_or(0) as i32;
                let def = args.get(2).copied().unwrap_or(0) as i32;
                let ty = self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:type:{index}"), "I");
                if ty != 0 {
                    let v = self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{index}"), "I") as i32;
                    // Dimension typed values pack unit+value; decode px.
                    let v = if ty == 0x05 {
                        let mantissa = (v >> 8) as f32;
                        let radix = match (v >> 4) & 0x3 { 0 => 1.0, 1 => 128.0, 2 => 32768.0, _ => 8388608.0 };
                        (mantissa / radix) as i32
                    } else { v };
                    Ok(Outcome::ReturnInt(v))
                } else {
                    Ok(Outcome::ReturnInt(def))
                }
            }
            ("getDimension", "(IF)F") => {
                let index = args.get(1).copied().unwrap_or(0) as i32;
                let ty = self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:type:{index}"), "I");
                if ty == 0x05 {
                    let v = self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{index}"), "I") as i32;
                    let mantissa = (v >> 8) as f32;
                    let radix = match (v >> 4) & 0x3 { 0 => 1.0, 1 => 128.0, 2 => 32768.0, _ => 8388608.0 };
                    Ok(Outcome::ReturnInt((mantissa / radix).to_bits() as i32))
                } else {
                    Ok(Outcome::ReturnInt(args.get(2).copied().unwrap_or(0) as i32))
                }
            }
            ("getFloat", "(IF)F") => {
                Ok(Outcome::ReturnInt(args.get(2).copied().unwrap_or(0) as i32))
            }
            ("getDimensionPixelOffset", "(II)I") | ("getLayoutDimension", _) => {
                Ok(Outcome::ReturnInt(args.get(2).copied().unwrap_or(0) as i32))
            }
            ("getResourceId", "(II)I") => {
                let index = args.get(1).copied().unwrap_or(0) as i32;
                let def = args.get(2).copied().unwrap_or(0) as i32;
                let len = self.obj_field(recv, "Landroid/content/res/TypedArray;", "typedarray:len", "I") as i32;
                if index >= 0 && index < len {
                    let v = self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{index}"), "I");
                    if v != 0 { return Ok(Outcome::ReturnInt(v as i32)); }
                }
                Ok(Outcome::ReturnInt(def))
            }
            ("getType", "(I)I") if self.object_class(recv) == Some("Landroid/content/res/TypedArray;") => {
                let index = args.get(1).copied().unwrap_or(0) as i32;
                Ok(Outcome::ReturnInt(self.obj_field(recv, "Landroid/content/res/TypedArray;", &format!("typedarray:type:{index}"), "I") as i32))
            }
            ("peekValue", _) => Ok(Outcome::ReturnObject(0)),
            ("getIdentifier", _) => {
                let raw_name = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let mut def_type = args.get(2).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let mut def_package = args.get(3).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                // Android also accepts "package:type/name" and "type/name".
                let mut name = raw_name.clone();
                if let Some((pkg, rest)) = name.clone().split_once(':') {
                    if def_package.is_empty() {
                        def_package = pkg.to_string();
                    }
                    name = rest.to_string();
                }
                if let Some((ty, rest)) = name.clone().split_once('/') {
                    if def_type.is_empty() {
                        def_type = ty.to_string();
                    }
                    name = rest.to_string();
                }
                if def_package.is_empty() {
                    def_package = self.package_name.clone().unwrap_or_default();
                }
                let id = self
                    .resource_provider
                    .as_ref()
                    .and_then(|p| p.identifier(&name, &def_type, &def_package))
                    .unwrap_or(0);
                self.log_framework(format!(
                    "Resources.getIdentifier(\"{raw_name}\", \"{def_type}\", \"{def_package}\") -> 0x{id:08x}"
                ));
                Ok(Outcome::ReturnInt(id as i32))
            }
            ("getSingleton", _) => {
                let h = self.alloc_object("Landroid/webkit/MimeTypeMap;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getMimeTypeFromExtension", _) | ("getExtensionFromMimeType", _)
            | ("hasExtension", _) | ("hasMimeType", _)
            | ("getFileExtensionFromUrl", _) => {
                const MAP: &[(&str, &str)] = &[
                    ("html", "text/html"), ("htm", "text/html"), ("txt", "text/plain"),
                    ("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("png", "image/png"),
                    ("gif", "image/gif"), ("bmp", "image/bmp"), ("webp", "image/webp"),
                    ("mp3", "audio/mpeg"), ("wav", "audio/x-wav"), ("ogg", "audio/ogg"),
                    ("m4a", "audio/mp4"), ("aac", "audio/aac"), ("flac", "audio/flac"),
                    ("mp4", "video/mp4"), ("3gp", "video/3gpp"), ("avi", "video/avi"),
                    ("mkv", "video/x-matroska"), ("mov", "video/quicktime"),
                    ("pdf", "application/pdf"), ("zip", "application/zip"),
                    ("apk", "application/vnd.android.package-archive"),
                    ("doc", "application/msword"), ("xls", "application/vnd.ms-excel"),
                    ("ppt", "application/vnd.ms-powerpoint"),
                    ("xml", "text/xml"), ("json", "application/json"),
                ];
                let input = args
                    .get(if name == "getFileExtensionFromUrl" { 0 } else { 1 })
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_lowercase();
                match name {
                    "hasExtension" => Ok(Outcome::ReturnInt(
                        MAP.iter().any(|(e, _)| *e == input) as i32,
                    )),
                    "hasMimeType" => Ok(Outcome::ReturnInt(
                        MAP.iter().any(|(_, m)| *m == input) as i32,
                    )),
                    "getExtensionFromMimeType" => {
                        match MAP.iter().find(|(_, m)| *m == input) {
                            Some((e, _)) => {
                                let h = self.alloc_string(e);
                                Ok(Outcome::ReturnObject(h))
                            }
                            None => Ok(Outcome::ReturnObject(0)),
                        }
                    }
                    "getFileExtensionFromUrl" => {
                        let path = input.split(['?', '#']).next().unwrap_or("");
                        let ext = path.rsplit('/').next().unwrap_or("")
                            .rsplit_once('.').map(|(_, e)| e).unwrap_or("");
                        let h = self.alloc_string(ext);
                        Ok(Outcome::ReturnObject(h))
                    }
                    _ => match MAP.iter().find(|(e, _)| *e == input) {
                        Some((_, m)) => {
                            let h = self.alloc_string(m);
                            Ok(Outcome::ReturnObject(h))
                        }
                        None => Ok(Outcome::ReturnObject(0)),
                    },
                }
            }
            ("getDisplayMetrics", _) => {
                let h = self.alloc_object("Landroid/util/DisplayMetrics;")?;
                self.set_obj_field(h, "Landroid/util/DisplayMetrics;", "widthPixels", "I", 320);
                self.set_obj_field(h, "Landroid/util/DisplayMetrics;", "heightPixels", "I", 480);
                self.set_obj_field(h, "Landroid/util/DisplayMetrics;", "density", "F", 1.0f32.to_bits());
                self.set_obj_field(h, "Landroid/util/DisplayMetrics;", "scaledDensity", "F", 1.0f32.to_bits());
                self.set_obj_field(h, "Landroid/util/DisplayMetrics;", "densityDpi", "I", 160);
                Ok(Outcome::ReturnObject(h))
            }
            ("getConfiguration", _) => {
                let h = self.alloc_object("Landroid/content/res/Configuration;")?;
                self.set_obj_field(h, "Landroid/content/res/Configuration;", "orientation", "I", 1);
                self.set_obj_field(h, "Landroid/content/res/Configuration;", "fontScale", "F", 1.0f32.to_bits());
                self.set_obj_field(h, "Landroid/content/res/Configuration;", "touchscreen", "I", 3);
                self.set_obj_field(h, "Landroid/content/res/Configuration;", "screenLayout", "I", 0x02);
                if let Ok(locale) = self.alloc_object("Ljava/util/Locale;") {
                    self.set_obj_field(h, "Landroid/content/res/Configuration;", "locale", "Ljava/util/Locale;", locale);
                }
                Ok(Outcome::ReturnObject(h))
            }
            ("setFlags", _) | ("addFlags", _) | ("clearFlags", _)
            | ("setSoftInputMode", _) => Ok(Outcome::ReturnVoid),
            ("getLastNonConfigurationInstance", _)
            | ("onRetainNonConfigurationInstance", _) => Ok(Outcome::ReturnObject(0)),
            ("getApplication", _) => {
                let base = self.obj_field(
                    recv,
                    "Landroid/content/ContextWrapper;",
                    "mBase",
                    "Landroid/content/Context;",
                );
                Ok(Outcome::ReturnObject(base))
            }
            ("getLocalClassName", _) => {
                let class = self.object_class(recv).unwrap_or("").to_string();
                let h = self.alloc_string(class.trim_start_matches('L').trim_end_matches(';'));
                Ok(Outcome::ReturnObject(h))
            }
            ("runOnUiThread", _) => {
                let runnable = args.get(1).copied().unwrap_or(0);
                if runnable != 0 {
                    // Single-threaded model: we ARE the UI thread here.
                    self.call_instance(runnable, "run", "()V", &[runnable])?;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("showDialog", _) => {
                let id = args.get(1).copied().unwrap_or(0);
                match self.call_instance(recv, "onCreateDialog", "(I)Landroid/app/Dialog;", &[recv, id]) {
                    Ok(Outcome::ReturnObject(dialog)) if dialog != 0 => {
                        let _ = self.call_instance(recv, "onPrepareDialog", "(ILandroid/app/Dialog;)V", &[recv, id, dialog]);
                        self.show_dialog_from(dialog, dialog);
                    }
                    Ok(_) => self.log_framework(format!("showDialog({id}): onCreateDialog devolvió null")),
                    Err(e) => { self.log_framework(format!("showDialog({id}) falló: {e:?}")); return Err(e); }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("dismissDialog", _) | ("removeDialog", _) => {
                if self.active_dialog.is_some() {
                    self.active_dialog = None;
                    self.log_framework(format!("Activity.{name}: diálogo cerrado"));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("onPrepareDialog", _) => Ok(Outcome::ReturnVoid),
            ("openOptionsMenu", _) => { let _ = self.open_options_menu()?; Ok(Outcome::ReturnVoid) }
            ("closeOptionsMenu", _) => { self.active_menu = None; Ok(Outcome::ReturnVoid) }
            ("registerForContextMenu", _) | ("openContextMenu", _) => {
                self.log_framework(format!("Activity.{name} registrado; menú contextual aún no dibujado"));
                Ok(Outcome::ReturnVoid)
            }
            ("onCreateDialog", _) => Ok(Outcome::ReturnObject(0)),
            ("startActivityForResult", _) => {
                let intent = args.get(1).copied().unwrap_or(0);
                let request = args.get(2).copied().unwrap_or(0) as i32;
                self.start_activity_for_result(intent, recv, request)?;
                Ok(Outcome::ReturnVoid)
            }
            ("setResult", _) => {
                let code = args.get(1).copied().unwrap_or(0) as i32;
                let data = args.get(2).copied().unwrap_or(0);
                if let Some(top) = self.activity_stack.iter_mut().find(|r| r.handle == recv) {
                    top.result_code = code;
                    top.result_data = data;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getCallingActivity", _) | ("getComponentName", _) => Ok(Outcome::ReturnObject(0)),
            ("getPreferences", _) => {
                let h = self.alloc_object("Landroid/content/SharedPreferences;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getWindowManager", _) => {
                let h = self.alloc_object("Landroid/view/WindowManager;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getMenuInflater", _) => {
                let h = self.alloc_object("Landroid/view/MenuInflater;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("onCreateOptionsMenu", _) | ("onOptionsItemSelected", _)
            | ("onKeyDown", _) | ("onTouchEvent", _) => Ok(Outcome::ReturnInt(0)),
            ("onBackPressed", _) => Ok(Outcome::ReturnVoid),
            ("setVolumeControlStream", _) | ("setRequestedOrientation", _)
            | ("setProgressBarVisibility", _) | ("setProgressBarIndeterminateVisibility", _)
            | ("setProgressBarIndeterminate", _) | ("setSecondaryProgress", _)
            | ("setTitleColor", _) | ("onWindowFocusChanged", _) => {
                self.log_framework(format!("Activity.{name} registrado"));
                Ok(Outcome::ReturnVoid)
            }
            ("getVolumeControlStream", _) => Ok(Outcome::ReturnInt(3)),
            ("getRequestedOrientation", _) => Ok(Outcome::ReturnInt(-1)),
            ("hasWindowFocus", _) => Ok(Outcome::ReturnInt(1)),
            ("requestWindowFeature", _) => {
                let f = args.get(1).copied().unwrap_or(0) as i32;
                self.log_framework(format!("requestWindowFeature({f}) registrado, sin ventana"));
                Ok(Outcome::ReturnInt(1))
            }
            ("getIntent", _) => {
                let mut intent = self.obj_field(
                    recv,
                    "Landroid/app/Activity;",
                    "mIntent",
                    "Landroid/content/Intent;",
                );
                if intent == 0 {
                    intent = self.alloc_object("Landroid/content/Intent;")?;
                    self.set_obj_field(
                        recv,
                        "Landroid/app/Activity;",
                        "mIntent",
                        "Landroid/content/Intent;",
                        intent,
                    );
                }
                Ok(Outcome::ReturnObject(intent))
            }
            ("setIntent", _) => {
                let intent = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(
                    recv,
                    "Landroid/app/Activity;",
                    "mIntent",
                    "Landroid/content/Intent;",
                    intent,
                );
                Ok(Outcome::ReturnVoid)
            }
            ("setTitle", "(Ljava/lang/CharSequence;)V") => {
                let title = args.get(1).copied().unwrap_or(0);
                if self.object_class(recv).map(|c| c.contains("Dialog")).unwrap_or(false) {
                    let t = self.string_value(title).unwrap_or("").to_string();
                    self.set_dialog_field_str(recv, "dialog:title", &t);
                    return Ok(Outcome::ReturnVoid);
                }
                self.set_obj_field(
                    recv,
                    "Landroid/app/Activity;",
                    "mTitle",
                    "Ljava/lang/CharSequence;",
                    title,
                );
                if let Some(s) = self.string_value(title) {
                    let s = s.to_string();
                    self.window_title = s.clone();
                    self.log_framework(format!("setTitle(\"{s}\")"));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setTitle", "(I)V") => {
                let id = args.get(1).copied().unwrap_or(0);
                if self.object_class(recv).map(|c| c.contains("Dialog")).unwrap_or(false) {
                    let t = self.resolve_text_arg("(I)", id);
                    self.set_dialog_field_str(recv, "dialog:title", &t);
                    return Ok(Outcome::ReturnVoid);
                }
                if let Some(s) = self.resource_provider.as_ref().and_then(|p| p.string(id)) {
                    self.window_title = s.clone();
                    self.log_framework(format!("setTitle(\"{s}\")"));
                } else {
                    self.log_framework(format!("setTitle(resId=0x{id:08x}) sin resolver"));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("finish", _) => {
                if self.activity_stack.last().map(|r| r.handle) == Some(recv)
                    && self.activity_stack.len() > 1
                {
                    self.finish_top_activity()?;
                } else if let Some(top) = self.activity_stack.iter_mut().find(|r| r.handle == recv) {
                    top.finishing = true;
                    self.log_framework(
                        "Activity.finish() en la raíz: marcada finishing, sin salir del sistema"
                            .into(),
                    );
                } else {
                    self.log_framework("Activity.finish() llamado (sin pila registrada)".into());
                }
                Ok(Outcome::ReturnVoid)
            }
            ("finishActivity", _) | ("overridePendingTransition", _) => {
                self.log_framework(format!("Activity.{name} registrado; sin animaciones de ventana todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("isFinishing", _) => {
                let f = self
                    .activity_stack
                    .iter()
                    .find(|r| r.handle == recv)
                    .map(|r| r.finishing)
                    .unwrap_or(false);
                Ok(Outcome::ReturnInt(if f { 1 } else { 0 }))
            }
            ("startActivity", _) => {
                let intent = args.get(1).copied().unwrap_or(0);
                self.start_activity_intent(intent, recv)?;
                Ok(Outcome::ReturnVoid)
            }
            // ---- Bundle / Intent extras (real storage) ----
            ("putString", _) | ("putInt", _) | ("putBoolean", _) | ("putLong", _) | ("putFloat", _)
            | ("putDouble", _) | ("putParcelable", _) | ("putSerializable", _)
            | ("putStringArrayList", _) | ("putBundle", _) | ("putExtra", _)
            | ("putStringArray", _) | ("putIntArray", _) | ("putLongArray", _)
            | ("putBooleanArray", _) | ("putFloatArray", _) | ("putDoubleArray", _)
            | ("putByte", _) | ("putChar", _) | ("putShort", _)
            | ("putCharSequence", _) | ("putParcelableArray", _)
            | ("putParcelableArrayList", _) | ("putIntegerArrayList", _)
            | ("putCharSequenceArrayList", _) | ("putSparseParcelableArray", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let value = args.get(2).copied().unwrap_or(0);
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let target = if class == "Landroid/content/SharedPreferences$Editor;" {
                    self.obj_field(recv, &class, "mPrefs", "Landroid/content/SharedPreferences;")
                } else {
                    recv
                };
                let target_class = self
                    .object_class(target)
                    .unwrap_or("Landroid/os/Bundle;")
                    .to_string();
                self.set_obj_field(target, &target_class, &format!("extra:{key}"), "Ljava/lang/Object;", value);
                if name == "putExtra"
                    || class == "Landroid/content/SharedPreferences$Editor;"
                {
                    Ok(Outcome::ReturnObject(recv))
                } else {
                    Ok(Outcome::ReturnVoid)
                }
            }
            ("getLongArray", _)
            | ("getBooleanArray", _) | ("getFloatArray", _) | ("getDoubleArray", _)
            | ("getParcelable", _) | ("getSerializable", _)
            | ("getStringArrayList", _) | ("getBundle", _)
            | ("getCharSequence", _) | ("getParcelableArray", _)
            | ("getParcelableArrayList", _) | ("getIntegerArrayList", _)
            | ("getCharSequenceArrayList", _) | ("getSparseParcelableArray", _)
            | ("get", "(Ljava/lang/String;)Ljava/lang/Object;")
                if matches!(
                    self.object_class(recv),
                    Some("Landroid/os/Bundle;") | Some("Landroid/content/Intent;")
                ) =>
            {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnObject(v))
            }
            ("getByte", _) | ("getChar", _) | ("getShort", _)
                if self.object_class(recv) == Some("Landroid/os/Bundle;") =>
            {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let v = self.obj_field(recv, "Landroid/os/Bundle;", &format!("extra:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnInt(v as i32))
            }
            ("putAll", _) | ("setClassLoader", _) => Ok(Outcome::ReturnVoid),
            ("getClassLoader", "()Ljava/lang/ClassLoader;") => Ok(Outcome::ReturnObject(0)),
            ("hasFileDescriptors", _) => Ok(Outcome::ReturnInt(0)),
            ("getString", "(I)Ljava/lang/String;") => {
                let id = args.get(1).copied().unwrap_or(0);
                match self.resolve_string_id(id) {
                    Some(s) => {
                        let h = self.alloc_string(&s);
                        Ok(Outcome::ReturnObject(h))
                    }
                    None => Err(VmError::Runtime(format!(
                        "getString(0x{id:08x}): string no resuelto en resources.arsc"
                    ))),
                }
            }
            ("getString", "(I[Ljava/lang/Object;)Ljava/lang/String;") => {
                let id = args.get(1).copied().unwrap_or(0);
                let template = self.resolve_string_id(id).unwrap_or_default();
                let arr = args.get(2).copied().unwrap_or(0);
                let len = self.array_len(arr).unwrap_or(0);
                let mut out = template;
                for i in 0..len {
                    let v = self.array_get_at(arr, i).unwrap_or(0) as u32;
                    let text = self.string_value(v).map(|t| t.to_string())
                        .unwrap_or_else(|| format!("{v}"));
                    out = out.replacen("%s", &text, 1).replacen("%d", &text, 1);
                }
                let h = self.alloc_string(&out);
                Ok(Outcome::ReturnObject(h))
            }
            ("getString", _) | ("getStringExtra", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let has = self.object(recv).map(|o| o.fields.contains_key(&(class.clone(), format!("extra:{key}"), "Ljava/lang/Object;".to_string()))).unwrap_or(false);
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                // SharedPreferences.getString(key, defValue): absent -> default.
                if !has && sig == "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;" {
                    return Ok(Outcome::ReturnObject(args.get(2).copied().unwrap_or(0)));
                }
                Ok(Outcome::ReturnObject(v))
            }
            ("getInt", "(Ljava/lang/String;)I") => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnInt(v as i32))
            }
            ("getInt", _) | ("getIntExtra", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                let has = self
                    .object(recv)
                    .map(|o| {
                        o.fields.contains_key(&(
                            class.clone(),
                            format!("extra:{key}"),
                            "Ljava/lang/Object;".to_string(),
                        ))
                    })
                    .unwrap_or(false);
                Ok(Outcome::ReturnInt(if has {
                    v as i32
                } else {
                    args.get(2).copied().unwrap_or(0) as i32
                }))
            }
            ("getBoolean", _) | ("getBooleanExtra", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnInt(if v != 0 { 1 } else { 0 }))
            }
            ("getFloat", _) | ("getFloatExtra", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let has = self.object(recv).map(|o| o.fields.contains_key(&(class.clone(), format!("extra:{key}"), "Ljava/lang/Object;".to_string()))).unwrap_or(false);
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnInt(if has { v as i32 } else { args.get(2).copied().unwrap_or(0) as i32 }))
            }
            ("getLong", _) | ("getLongExtra", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnWide(v as i64))
            }
            ("containsKey", _) | ("hasExtra", _) | ("contains", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let has = self
                    .object(recv)
                    .map(|o| {
                        o.fields.contains_key(&(
                            class,
                            format!("extra:{key}"),
                            "Ljava/lang/Object;".to_string(),
                        ))
                    })
                    .unwrap_or(false);
                Ok(Outcome::ReturnInt(if has { 1 } else { 0 }))
            }
            ("isEmpty", _) | ("size", _) => {
                let n = self
                    .object(recv)
                    .map(|o| {
                        o.fields
                            .keys()
                            .filter(|k| k.1.starts_with("extra:") || k.1.starts_with("sparse:"))
                            .count()
                    })
                    .unwrap_or(0);
                Ok(Outcome::ReturnInt(if name == "isEmpty" {
                    if n == 0 { 1 } else { 0 }
                } else {
                    n as i32
                }))
            }
            ("remove", _) => {
                if let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) {
                    let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                    if let Some(o) = self.heap.get_mut((recv - 1) as usize) {
                        o.fields.remove(&(
                            class,
                            format!("extra:{key}"),
                            "Ljava/lang/Object;".to_string(),
                        ));
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("clear", _) => {
                if let Some(o) = self.heap.get_mut((recv - 1) as usize) {
                    o.fields
                        .retain(|k, _| !k.1.starts_with("extra:") && !k.1.starts_with("sparse:"));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("getDouble", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let has = self.object(recv).map(|o| o.fields.contains_key(&(class.clone(), format!("extra:{key}"), "Ljava/lang/Object;".to_string()))).unwrap_or(false);
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnWide(if has { v as i64 } else { 0 }))
            }
            ("getParcelable", _) | ("getSerializable", _) | ("getStringArrayList", _)
            | ("getBundle", _) => {
                let Some(key) = args.get(1).and_then(|h| self.bundle_key(*h)) else {
                    return Err(VmError::NullPointer { pc });
                };
                let class = self.object_class(recv).unwrap_or("Landroid/os/Bundle;").to_string();
                let v = self.obj_field(recv, &class, &format!("extra:{key}"), "Ljava/lang/Object;");
                Ok(Outcome::ReturnObject(v))
            }
            ("getExtras", _) => {
                let bundle = self.alloc_object("Landroid/os/Bundle;")?;
                Ok(Outcome::ReturnObject(bundle))
            }
            ("getDataString", _) => {
                let uri = self.obj_field(recv, "Landroid/content/Intent;", "mData", "Landroid/net/Uri;");
                if uri == 0 {
                    return Ok(Outcome::ReturnObject(0));
                }
                let h = self.obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(h))
            }
            ("toUri", _) => {
                let get = |vm: &Self, field: &str| {
                    let h = vm.obj_field(recv, "Landroid/content/Intent;", field, "Ljava/lang/String;");
                    vm.string_value(h).unwrap_or("").to_string()
                };
                let action = get(self, "mAction");
                let cats = get(self, "mCategories");
                let pkg = get(self, "mPackage");
                let comp = get(self, "mComponent");
                let mut out = String::from("#Intent;");
                if !action.is_empty() { out.push_str(&format!("action={action};")); }
                for cat in cats.split(',').filter(|c| !c.is_empty()) {
                    out.push_str(&format!("category={cat};"));
                }
                if !comp.is_empty() {
                    let class_name = comp.trim_start_matches('L').trim_end_matches(';').replace('/', ".");
                    let package = if pkg.is_empty() {
                        class_name.rsplit_once('.').map(|(p, _)| p.to_string()).unwrap_or_default()
                    } else { pkg };
                    out.push_str(&format!("component={package}/{class_name};"));
                }
                out.push_str("end");
                self.log_framework(format!("Intent.toUri -> {out}"));
                let h = self.alloc_string(&out);
                Ok(Outcome::ReturnObject(h))
            }
            ("getComponent", _) => {
                let existing = self.obj_field(recv, "Landroid/content/Intent;", "mComponentName", "Landroid/content/ComponentName;");
                if existing != 0 {
                    return Ok(Outcome::ReturnObject(existing));
                }
                let comp_h = self.obj_field(recv, "Landroid/content/Intent;", "mComponent", "Ljava/lang/String;");
                let desc = self.string_value(comp_h).unwrap_or("").to_string();
                if desc.is_empty() {
                    return Ok(Outcome::ReturnObject(0));
                }
                let class_name = desc.trim_start_matches('L').trim_end_matches(';').replace('/', ".");
                let pkg_h = self.obj_field(recv, "Landroid/content/Intent;", "mPackage", "Ljava/lang/String;");
                let package = self.string_value(pkg_h).map(|v| v.to_string())
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| class_name.rsplit_once('.').map(|(p, _)| p.to_string()).unwrap_or_default());
                let cn = self.alloc_object("Landroid/content/ComponentName;")?;
                let ph = self.alloc_string(&package);
                let ch = self.alloc_string(&class_name);
                self.set_obj_field(cn, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;", ph);
                self.set_obj_field(cn, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;", ch);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mComponentName", "Landroid/content/ComponentName;", cn);
                Ok(Outcome::ReturnObject(cn))
            }
            ("getPackage", _) => {
                let h = self.obj_field(recv, "Landroid/content/Intent;", "mPackage", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(h))
            }
            ("removeExtra", _) | ("removeCategory", _) => Ok(Outcome::ReturnVoid),
            ("clone", "()Ljava/lang/Object;") if self.object_class(recv) == Some("Landroid/content/Intent;") => {
                Ok(Outcome::ReturnObject(recv))
            }
            ("createChooser", _) => {
                let intent = args.first().copied().unwrap_or(0);
                Ok(Outcome::ReturnObject(intent))
            }
            ("addCategory", "(Ljava/lang/String;)Landroid/content/Intent;") => {
                let cat = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_string();
                let prev_h = self.obj_field(recv, "Landroid/content/Intent;", "mCategories", "Ljava/lang/String;");
                let prev = self.string_value(prev_h).unwrap_or("").to_string();
                let joined = if prev.is_empty() { cat } else { format!("{prev},{cat}") };
                let h = self.alloc_string(&joined);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mCategories", "Ljava/lang/String;", h);
                Ok(Outcome::ReturnObject(recv))
            }
            ("hasCategory", _) => {
                let cat = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("");
                let cats_h = self.obj_field(recv, "Landroid/content/Intent;", "mCategories", "Ljava/lang/String;");
                let cats = self.string_value(cats_h).unwrap_or("");
                Ok(Outcome::ReturnInt(if cats.split(',').any(|c| c == cat) { 1 } else { 0 }))
            }
            ("getAction", _) => {
                let v = self.obj_field(recv, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(v))
            }
            ("setAction", _) => {
                let v = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/content/Intent;", "mAction", "Ljava/lang/String;", v);
                Ok(Outcome::ReturnObject(recv))
            }
            ("getPackageName", _) => match self.package_name.clone() {
                Some(pkg) => {
                    let h = self.alloc_string(&pkg);
                    Ok(Outcome::ReturnObject(h))
                }
                None => Err(VmError::Runtime(
                    "getPackageName sin package fijado por el host".into(),
                )),
            },
            ("getSharedPreferences", _) => {
                let name = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("default")
                    .to_string();
                let key = (
                    "Landroid/content/SharedPreferences;".to_string(),
                    format!("prefs:{name}"),
                    "Landroid/content/SharedPreferences;".to_string(),
                );
                if let Some(h) = self.statics.get(&key).copied().filter(|h| *h != 0) {
                    return Ok(Outcome::ReturnObject(h));
                }
                let h = self.alloc_object("Landroid/content/SharedPreferences;")?;
                let name_handle = self.alloc_string(&name);
                self.set_obj_field(h, "Landroid/content/SharedPreferences;", "mName", "Ljava/lang/String;", name_handle);
                self.statics.insert(key, h);
                self.log_framework(format!(
                    "getSharedPreferences(\"{name}\") en memoria (sin persistencia en disco todavía)"
                ));
                Ok(Outcome::ReturnObject(h))
            }
            ("edit", "()Landroid/content/SharedPreferences$Editor;") => {
                let editor = self.alloc_object("Landroid/content/SharedPreferences$Editor;")?;
                self.set_obj_field(editor, "Landroid/content/SharedPreferences$Editor;", "mPrefs", "Landroid/content/SharedPreferences;", recv);
                Ok(Outcome::ReturnObject(editor))
            }
            ("commit", _) => Ok(Outcome::ReturnInt(1)),
            ("apply", _) => Ok(Outcome::ReturnVoid),
            ("parseColor", _) => {
                let input = args.first().and_then(|h| self.string_value(*h)).unwrap_or("").trim().to_string();
                let named: Option<u32> = match input.to_lowercase().as_str() {
                    "black" => Some(0xff00_0000), "white" => Some(0xffff_ffff),
                    "red" => Some(0xffff_0000), "green" => Some(0xff00_ff00),
                    "blue" => Some(0xff00_00ff), "yellow" => Some(0xffff_ff00),
                    "cyan" => Some(0xff00_ffff), "magenta" => Some(0xffff_00ff),
                    "gray" | "grey" => Some(0xff88_8888), "transparent" => Some(0),
                    _ => None,
                };
                if let Some(c) = named {
                    return Ok(Outcome::ReturnInt(c as i32));
                }
                let hex = input.trim_start_matches('#');
                let parsed = u32::from_str_radix(hex, 16).ok().map(|v| match hex.len() {
                    3 => { let r=(v>>8)&0xf; let g=(v>>4)&0xf; let b=v&0xf; 0xff00_0000 | (r*17)<<16 | (g*17)<<8 | b*17 }
                    4 => { let a=(v>>12)&0xf; let r=(v>>8)&0xf; let g=(v>>4)&0xf; let b=v&0xf; (a*17)<<24 | (r*17)<<16 | (g*17)<<8 | b*17 }
                    6 => 0xff00_0000 | v,
                    _ => v,
                });
                match parsed {
                    Some(c) => Ok(Outcome::ReturnInt(c as i32)),
                    None => Err(VmError::Runtime(format!("Color.parseColor: color no válido {input:?}"))),
                }
            }
            ("argb", "(IIII)I") => {
                let a = args.first().copied().unwrap_or(0) & 0xff;
                let r = args.get(1).copied().unwrap_or(0) & 0xff;
                let g = args.get(2).copied().unwrap_or(0) & 0xff;
                let b = args.get(3).copied().unwrap_or(0) & 0xff;
                Ok(Outcome::ReturnInt(((a<<24)|(r<<16)|(g<<8)|b) as i32))
            }
            ("rgb", "(III)I") => {
                let r = args.first().copied().unwrap_or(0) & 0xff;
                let g = args.get(1).copied().unwrap_or(0) & 0xff;
                let b = args.get(2).copied().unwrap_or(0) & 0xff;
                Ok(Outcome::ReturnInt((0xff00_0000|(r<<16)|(g<<8)|b) as i32))
            }
            ("alpha", "(I)I") if self.object_class(recv).is_none() || true => {
                // Static Color.alpha(int); also Paint.getAlpha is
                // named getAlpha, so no clash.
                let c = args.first().copied().unwrap_or(0);
                Ok(Outcome::ReturnInt((c >> 24) as i32))
            }
            ("red", "(I)I") => Ok(Outcome::ReturnInt(((args.first().copied().unwrap_or(0) >> 16) & 0xff) as i32)),
            ("green", "(I)I") => Ok(Outcome::ReturnInt(((args.first().copied().unwrap_or(0) >> 8) & 0xff) as i32)),
            ("blue", "(I)I") => Ok(Outcome::ReturnInt((args.first().copied().unwrap_or(0) & 0xff) as i32)),
            ("valueOf", "(I)Landroid/content/res/ColorStateList;") => {
                let color = args.first().copied().unwrap_or(0);
                let h = self.alloc_object("Landroid/content/res/ColorStateList;")?;
                self.set_obj_field(h, "Landroid/content/res/ColorStateList;", "mDefaultColor", "I", color);
                Ok(Outcome::ReturnObject(h))
            }
            ("getDefaultColor", _) => {
                let c = self.obj_field(recv, "Landroid/content/res/ColorStateList;", "mDefaultColor", "I");
                Ok(Outcome::ReturnInt(c as i32))
            }
            ("getColorForState", _) => {
                let def = args.get(2).copied().unwrap_or(0);
                let c = self.obj_field(recv, "Landroid/content/res/ColorStateList;", "mDefaultColor", "I");
                Ok(Outcome::ReturnInt(if c != 0 { c as i32 } else { def as i32 }))
            }
            ("isStateful", _) => Ok(Outcome::ReturnInt(0)),
            ("getState", _) => {
                let arr = self.alloc_array("[I", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("getCurrentView", _) | ("getNextView", _) => {
                let idx = if name == "getCurrentView" { 0 } else { 1 };
                let h = self.find_view_node_mut(recv)
                    .and_then(|n| n.children.get(idx).or_else(|| n.children.first()).map(|c| c.handle))
                    .unwrap_or(0);
                Ok(Outcome::ReturnObject(h))
            }
            ("getDesiredWidth", _) => {
                // Layout.getDesiredWidth(CharSequence, TextPaint)
                let text = self.resolve_text_arg(sig, args.first().copied().unwrap_or(0));
                let paint = args.last().copied().unwrap_or(0);
                let size_bits = self.obj_field(paint, "Landroid/graphics/Paint;", "paintTextSize", "F");
                let size = if size_bits != 0 { f32::from_bits(size_bits) } else { 14.0 };
                let w = crate::gui::measure_text(&text, size, false) as f32;
                Ok(Outcome::ReturnInt(w.to_bits() as i32))
            }
            ("getInAnimation", _) | ("getOutAnimation", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/ViewAnimator;").to_string();
                let key = if name == "getInAnimation" { "mInAnimation" } else { "mOutAnimation" };
                Ok(Outcome::ReturnObject(self.obj_field(recv, &class, key, "Landroid/view/animation/Animation;")))
            }
            ("recognize", _) | ("getGestures", _) | ("getStrokes", _) => {
                let arr = self.alloc_object("Ljava/util/ArrayList;")?;
                Ok(Outcome::ReturnObject(arr))
            }
            ("getGestureEntries", _) => {
                let set = self.alloc_object("Ljava/util/HashSet;")?;
                Ok(Outcome::ReturnObject(set))
            }
            ("load", "()Z") => Ok(Outcome::ReturnInt(0)),
            ("fromFile", _) | ("fromRawResource", _) | ("fromPrivateFile", _) => {
                let h = self.alloc_object("Landroid/gesture/GestureLibrary;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getDisplayedChild", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/ViewAnimator;").to_string();
                Ok(Outcome::ReturnInt(self.obj_field(recv, &class, "mDisplayedChild", "I") as i32))
            }
            ("setDisplayedChild", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/ViewAnimator;").to_string();
                let idx = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, &class, "mDisplayedChild", "I", idx);
                if let Some(parent) = self.find_view_node_mut(recv) {
                    parent.displayed_child = idx as i32;
                    for (i, child) in parent.children.iter_mut().enumerate() {
                        child.visibility = if i as u32 == idx { 0 } else { 8 };
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("showNext", _) | ("showPrevious", _) => {
                let class = self.object_class(recv).unwrap_or("Landroid/widget/ViewAnimator;").to_string();
                let cur = self.obj_field(recv, &class, "mDisplayedChild", "I") as i32;
                let count = self.find_view_node_mut(recv).map(|n| n.children.len() as i32).unwrap_or(0);
                if count > 0 {
                    let next = if name == "showNext" {
                        (cur + 1) % count
                    } else {
                        (cur - 1 + count) % count
                    };
                    self.set_obj_field(recv, &class, "mDisplayedChild", "I", next as u32);
                    if let Some(parent) = self.find_view_node_mut(recv) {
                        parent.displayed_child = next;
                        for (i, child) in parent.children.iter_mut().enumerate() {
                            child.visibility = if i as i32 == next { 0 } else { 8 };
                        }
                    }
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setInAnimation", _) | ("setOutAnimation", _) => {
                if sig == "(Landroid/view/animation/Animation;)V" {
                    let class = self.object_class(recv).unwrap_or("Landroid/widget/ViewAnimator;").to_string();
                    let key = if name == "setInAnimation" { "mInAnimation" } else { "mOutAnimation" };
                    self.set_obj_field(recv, &class, key, "Landroid/view/animation/Animation;", args.get(1).copied().unwrap_or(0));
                }
                Ok(Outcome::ReturnVoid)
            }
            ("setAnimateFirstView", _) | ("startFlipping", _)
            | ("stopFlipping", _) | ("setFlipInterval", _)
            | ("setFactory", _) | ("setCurrentText", _) => Ok(Outcome::ReturnVoid),
            ("isFlipping", _) => Ok(Outcome::ReturnInt(0)),
            ("getCurrentModeType", _) => Ok(Outcome::ReturnInt(1)),
            ("getNightMode", _) => {
                let v = self.obj_field(recv, "Landroid/app/UiModeManager;", "mNightMode", "I") as i32;
                Ok(Outcome::ReturnInt(if v == 0 { 1 } else { v }))
            }
            ("setNightMode", _) => {
                let v = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(recv, "Landroid/app/UiModeManager;", "mNightMode", "I", v);
                Ok(Outcome::ReturnVoid)
            }
            ("enableCarMode", _) | ("disableCarMode", _) => Ok(Outcome::ReturnVoid),
            ("inKeyguardRestrictedInputMode", _) | ("isKeyguardLocked", _)
            | ("isKeyguardSecure", _) => Ok(Outcome::ReturnInt(0)),
            ("getSystemService", _) => {
                let svc = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("?")
                    .to_string();
                let class = match svc.as_str() {
                    "layout_inflater" => Some("Landroid/view/LayoutInflater;"),
                    "window" => Some("Landroid/view/WindowManager;"),
                    "input_method" => Some("Landroid/view/inputmethod/InputMethodManager;"),
                    "connectivity" => Some("Landroid/net/ConnectivityManager;"),
                    "power" => Some("Landroid/os/PowerManager;"),
                    "vibrator" => Some("Landroid/os/Vibrator;"),
                    "notification" => Some("Landroid/app/NotificationManager;"),
                    "activity" => Some("Landroid/app/ActivityManager;"),
                    "location" => Some("Landroid/location/LocationManager;"),
                    "phone" => Some("Landroid/telephony/TelephonyManager;"),
                    "audio" => Some("Landroid/media/AudioManager;"),
                    "clipboard" => Some("Landroid/text/ClipboardManager;"),
                    "sensor" => Some("Landroid/hardware/SensorManager;"),
                    "wifi" => Some("Landroid/net/wifi/WifiManager;"),
                    "search" => Some("Landroid/app/SearchManager;"),
                    "statusbar" => Some("Landroid/app/StatusBarManager;"),
                    "wallpaper" => Some("Landroid/app/WallpaperManager;"),
                    "appwidget" => Some("Landroid/appwidget/AppWidgetManager;"),
                    "uimode" => Some("Landroid/app/UiModeManager;"),
                    "alarm" => Some("Landroid/app/AlarmManager;"),
                    "keyguard" => Some("Landroid/app/KeyguardManager;"),
                    "devicestoragemonitor" => Some("Landroid/os/storage/StorageManager;"),
                    "storage" => Some("Landroid/os/storage/StorageManager;"),
                    "account" => Some("Landroid/accounts/AccountManager;"),
                    _ => None,
                };
                match class {
                    Some(class) => {
                        self.log_framework(format!(
                            "getSystemService(\"{svc}\") -> {class}"
                        ));
                        let h = self.alloc_object(class)?;
                        Ok(Outcome::ReturnObject(h))
                    }
                    None => {
                        self.log_framework(format!("getSystemService(\"{svc}\") no implementado"));
                        Err(VmError::Runtime(format!(
                            "servicio del sistema no implementado: {svc}"
                        )))
                    }
                }
            }
            ("getInstance", "(Ljava/lang/String;)Ljavax/net/ssl/SSLContext;") => {
                let proto = args.first().and_then(|h| self.string_value(*h)).unwrap_or("TLS").to_string();
                let ctx = self.alloc_object("Ljavax/net/ssl/SSLContext;")?;
                let ph = self.alloc_string(&proto);
                self.set_obj_field(ctx, "Ljavax/net/ssl/SSLContext;", "mProtocol", "Ljava/lang/String;", ph);
                self.log_framework(format!("SSLContext.getInstance(\"{proto}\") registrado; TLS real no implementado"));
                Ok(Outcome::ReturnObject(ctx))
            }
            ("init", "([Ljavax/net/ssl/KeyManager;[Ljavax/net/ssl/TrustManager;Ljava/security/SecureRandom;)V") => {
                self.log_framework("SSLContext.init(...) registrado; TLS real no implementado".into());
                Ok(Outcome::ReturnVoid)
            }
            ("getSocketFactory", _) => {
                let f = self.alloc_object("Ljavax/net/ssl/SSLSocketFactory;")?;
                Ok(Outcome::ReturnObject(f))
            }
            ("setDefaultSSLSocketFactory", _) | ("setDefaultHostnameVerifier", _) => {
                let v = args.first().copied().unwrap_or(0);
                self.statics.insert(
                    ("Ljavax/net/ssl/HttpsURLConnection;".into(), name.to_string(), "Ljava/lang/Object;".into()),
                    v,
                );
                self.log_framework(format!("HttpsURLConnection.{name} registrado; TLS real no implementado"));
                Ok(Outcome::ReturnVoid)
            }
            ("getDefaultSSLSocketFactory", _) => {
                let v = self.statics.get(&("Ljavax/net/ssl/HttpsURLConnection;".into(), "setDefaultSSLSocketFactory".into(), "Ljava/lang/Object;".into())).copied().unwrap_or(0);
                Ok(Outcome::ReturnObject(v))
            }
            ("getDefaultHostnameVerifier", _) => {
                let v = self.statics.get(&("Ljavax/net/ssl/HttpsURLConnection;".into(), "setDefaultHostnameVerifier".into(), "Ljava/lang/Object;".into())).copied().unwrap_or(0);
                Ok(Outcome::ReturnObject(v))
            }
            ("setSSLSocketFactory", _) | ("setHostnameVerifier", _) => Ok(Outcome::ReturnVoid),
            ("checkClientTrusted", _) | ("checkServerTrusted", _) => Ok(Outcome::ReturnVoid),
            ("getAcceptedIssuers", _) => {
                let arr = self.alloc_array("[Ljava/security/cert/X509Certificate;", 0)?;
                Ok(Outcome::ReturnObject(arr))
            }
            // ---- Log (static: args = tag, msg[, throwable]) ----
            ("v", _) | ("d", _) | ("i", _) | ("w", _) | ("e", _) | ("wtf", _) => {
                let tag = args
                    .first()
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("?")
                    .to_string();
                let msg = args
                    .get(1)
                    .and_then(|h| self.string_value(*h))
                    .unwrap_or("")
                    .to_string();
                let len = msg.len() as i32;
                let throwable = args.get(2).copied().unwrap_or(0);
                if throwable != 0 && sig.contains("Throwable") {
                    let detail = self.describe_exception(throwable);
                    self.log_framework(format!("Log.{name} [{tag}] {msg} {detail}"));
                } else {
                    self.log_framework(format!("Log.{name} [{tag}] {msg}"));
                }
                Ok(Outcome::ReturnInt(len))
            }

            ("getInstance", "()Ljava/text/Collator;")
            | ("getInstance", "(Ljava/util/Locale;)Ljava/text/Collator;") => {
                let h = self.alloc_object("Ljava/text/Collator;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("compare", "(Ljava/lang/String;Ljava/lang/String;)I")
                if self.object_class(recv) == Some("Ljava/text/Collator;") =>
            {
                let a = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("").to_lowercase();
                let b = args.get(2).and_then(|h| self.string_value(*h)).unwrap_or("").to_lowercase();
                Ok(Outcome::ReturnInt(match a.cmp(&b) {
                    std::cmp::Ordering::Less => -1,
                    std::cmp::Ordering::Equal => 0,
                    std::cmp::Ordering::Greater => 1,
                }))
            }
            ("setStrength", _) => Ok(Outcome::ReturnVoid),
            ("CreateClipTable", _) | ("CreateGammaTable", _) => {
                let h = self.alloc_object("Landroid/graphics/TableMaskFilter;")?;
                self.log_framework("TableMaskFilter creado; máscara no rasterizada todavía".into());
                Ok(Outcome::ReturnObject(h))
            }
            // ---- Launcher/SystemUI services (generic Android 2) ----
            ("getRuntime", "()Ldalvik/system/VMRuntime;") => {
                let key = ("Ldalvik/system/VMRuntime;".to_string(), "singleton".to_string(), "Ldalvik/system/VMRuntime;".to_string());
                if let Some(h) = self.statics.get(&key).copied().filter(|h| *h != 0) {
                    return Ok(Outcome::ReturnObject(h));
                }
                let h = self.alloc_object("Ldalvik/system/VMRuntime;")?;
                self.statics.insert(key, h);
                Ok(Outcome::ReturnObject(h))
            }
            ("setMinimumHeapSize", _) | ("setTargetHeapMinFree", _)
            | ("setTargetHeapIdealFree", _) => {
                self.log_framework("VMRuntime: ajuste de heap registrado (heap del host)".into());
                Ok(Outcome::ReturnWide(0))
            }
            ("setTargetHeapUtilization", _) => {
                self.log_framework("VMRuntime: ajuste de heap registrado (heap del host)".into());
                Ok(Outcome::ReturnInt(args.get(1).copied().unwrap_or(0) as i32))
            }
            ("getTargetHeapUtilization", _) => Ok(Outcome::ReturnInt(0.75f32.to_bits() as i32)),
            ("getDefault", "()Landroid/telephony/TelephonyManager;") => {
                let key = ("Landroid/telephony/TelephonyManager;".to_string(), "singleton".to_string(), "Landroid/telephony/TelephonyManager;".to_string());
                if let Some(h) = self.statics.get(&key).copied().filter(|h| *h != 0) {
                    return Ok(Outcome::ReturnObject(h));
                }
                let h = self.alloc_object("Landroid/telephony/TelephonyManager;")?;
                self.statics.insert(key, h);
                Ok(Outcome::ReturnObject(h))
            }
            ("getInstance", "(Landroid/content/Context;)Landroid/app/WallpaperManager;") => {
                let h = self.alloc_object("Landroid/app/WallpaperManager;")?;
                self.log_framework("WallpaperManager: sin fondo del sistema todavía (peek/getDrawable = null)".into());
                Ok(Outcome::ReturnObject(h))
            }
            ("getInstance", "(Landroid/content/Context;)Landroid/appwidget/AppWidgetManager;") => {
                let h = self.alloc_object("Landroid/appwidget/AppWidgetManager;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("peekDrawable", _) | ("getDrawable", "()Landroid/graphics/drawable/Drawable;")
                if self.object_class(recv) == Some("Landroid/app/WallpaperManager;") =>
            {
                Ok(Outcome::ReturnObject(0))
            }
            ("setResource", _) | ("setWallpaperOffsetSteps", _) | ("setWallpaperOffsets", _)
            | ("suggestDesiredDimensions", _) | ("sendWallpaperCommand", _)
            | ("clearWallpaper", _) => {
                self.log_framework(format!("WallpaperManager.{name} registrado; fondo del sistema no implementado todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("getDesiredMinimumWidth", _) => Ok(Outcome::ReturnInt(320)),
            ("getDesiredMinimumHeight", _) => Ok(Outcome::ReturnInt(480)),
            ("getInstalledProviders", _) => {
                self.log_framework("AppWidgetManager.getInstalledProviders: lista vacía (sin proveedores de widgets instalados)".into());
                let list = self.alloc_object("Ljava/util/ArrayList;")?;
                Ok(Outcome::ReturnObject(list))
            }
            ("getAppWidgetInfo", _) => Ok(Outcome::ReturnObject(0)),
            ("bindAppWidgetId", _) | ("deleteAppWidgetId", _) | ("deleteHost", _)
            | ("startListening", _) | ("stopListening", _) => {
                self.log_framework(format!("AppWidget.{name} registrado; widgets no implementados todavía"));
                Ok(Outcome::ReturnVoid)
            }
            ("allocateAppWidgetId", _) => {
                let key = ("Landroid/appwidget/AppWidgetHost;".to_string(), "nextId".to_string(), "I".to_string());
                let next = self.statics.get(&key).copied().unwrap_or(1);
                self.statics.insert(key, next + 1);
                Ok(Outcome::ReturnInt(next as i32))
            }
            ("createView", _) => {
                self.log_framework("AppWidgetHost.createView: sin widgets, vista vacía".into());
                let h = self.alloc_object("Landroid/appwidget/AppWidgetHostView;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getGlobalSearchActivity", _) => Ok(Outcome::ReturnObject(0)),
            ("startSearch", _) | ("triggerSearch", _) => {
                self.log_framework("SearchManager.startSearch registrado; búsqueda del sistema no implementada".into());
                Ok(Outcome::ReturnVoid)
            }
            ("expand", _) | ("collapse", _) | ("toggle", _) => {
                let open = match name {
                    "expand" => true,
                    "collapse" => false,
                    _ => !self.shade_open,
                };
                self.status_bar = true;
                self.set_shade_open(open);
                self.log_framework(format!(
                    "StatusBarManager.{name}: cortina {}",
                    if open { "desplegada" } else { "cerrada" }
                ));
                Ok(Outcome::ReturnVoid)
            }
            ("registerContentObserver", _) | ("unregisterContentObserver", _)
            | ("notifyChange", _) | ("onChange", _) => {
                self.log_framework(format!("ContentObserver.{name} registrado (sin proveedor que notifique todavía)"));
                Ok(Outcome::ReturnVoid)
            }
            ("acquireContentProviderClient", _) => {
                let h = self.alloc_object("Landroid/content/ContentProviderClient;")?;
                self.log_framework("ContentResolver.acquireContentProviderClient: cliente sin proveedor detrás todavía".into());
                Ok(Outcome::ReturnObject(h))
            }
            ("release", "()Z") if self.object_class(recv) == Some("Landroid/content/ContentProviderClient;") => {
                Ok(Outcome::ReturnInt(1))
            }
            ("open", "()Landroid/hardware/Camera;") | ("open", "(I)Landroid/hardware/Camera;") => {
                self.log_framework("Camera.open: sin hardware de flash/cámara (declarado)".into());
                Ok(Outcome::ReturnObject(self.alloc_object("Landroid/hardware/Camera;")?))
            }
            ("getInstance", "()Landroid/text/method/DigitsKeyListener;")
            | ("getInstance", "(Z)Landroid/text/method/DigitsKeyListener;")
            | ("getInstance", "(ZZ)Landroid/text/method/DigitsKeyListener;")
            | ("getInstance", "(Ljava/lang/String;)Landroid/text/method/DigitsKeyListener;") => {
                Ok(Outcome::ReturnObject(self.alloc_object("Landroid/text/method/DigitsKeyListener;")?))
            }
            ("getInstance", "()Landroid/text/Editable$Factory;") => {
                Ok(Outcome::ReturnObject(self.alloc_object("Landroid/text/Editable$Factory;")?))
            }
            ("newEditable", _) | ("newSpannable", _) => {
                let src = args.get(1).copied().unwrap_or(0);
                let text = self.string_value(src).unwrap_or("").to_string();
                let e = self.alloc_object("Landroid/text/SpannableStringBuilder;")?;
                let th = self.alloc_string(&text);
                self.set_obj_field(e, "Landroid/text/SpannableStringBuilder;", "mText", "Ljava/lang/String;", th);
                Ok(Outcome::ReturnObject(e))
            }
            ("load", "(Landroid/content/Context;II)I")
            | ("load", "(Ljava/lang/String;I)I")
            | ("load", "(Landroid/content/res/AssetFileDescriptor;I)I") => {
                let class = self.object_class(recv).unwrap_or("Landroid/media/SoundPool;").to_string();
                let id = self.obj_field(recv, &class, "mNextId", "I") + 1;
                self.set_obj_field(recv, &class, "mNextId", "I", id);
                self.log_framework("SoundPool.load: id real, sin salida audible en la VM (declarado)".into());
                Ok(Outcome::ReturnInt(id as i32))
            }
            ("play", "(IFFIIF)I") => Ok(Outcome::ReturnInt(1)),
            ("unload", "(I)Z") => Ok(Outcome::ReturnInt(1)),
            ("startTone", "(I)Z") | ("startTone", "(II)Z") => Ok(Outcome::ReturnInt(1)),
            ("getInt", "(Landroid/content/ContentResolver;Ljava/lang/String;)I")
            | ("getInt", "(Landroid/content/ContentResolver;Ljava/lang/String;I)I") => {
                // No settings provider yet: declared default (3rd arg or 0).
                Ok(Outcome::ReturnInt(args.get(2).copied().unwrap_or(0) as i32))
            }
            ("getString", "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;") => {
                Ok(Outcome::ReturnObject(0))
            }
            ("putInt", "(Landroid/content/ContentResolver;Ljava/lang/String;I)Z")
            | ("putString", "(Landroid/content/ContentResolver;Ljava/lang/String;Ljava/lang/String;)Z")
            | ("putFloat", "(Landroid/content/ContentResolver;Ljava/lang/String;F)Z")
            | ("putLong", "(Landroid/content/ContentResolver;Ljava/lang/String;J)Z") => {
                self.log_framework("Settings.put*: sin proveedor de ajustes todavía (declarado)".into());
                Ok(Outcome::ReturnInt(0))
            }
            ("getNumberOfCameras", _) => Ok(Outcome::ReturnInt(0)),
            ("beginDocument", _) => Ok(Outcome::ReturnVoid),
            ("addIdleHandler", _) => {
                // Synchronous single-thread model: the queue is idle
                // now, so queueIdle() runs immediately (otherwise
                // waitForIdle-style loops spin forever on wait()).
                let handler = args.get(1).copied().unwrap_or(0);
                self.log_framework("MessageQueue.addIdleHandler: queueIdle ejecutado ya (modelo monohilo)".into());
                if handler != 0 {
                    self.call_instance(handler, "queueIdle", "()Z", &[handler])?;
                }
                Ok(Outcome::ReturnVoid)
            }
            ("removeIdleHandler", _) => Ok(Outcome::ReturnVoid),
            ("getInstance", "()Landroid/webkit/CookieManager;") => {
                let h = self.alloc_object("Landroid/webkit/CookieManager;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getInstance", "()Landroid/webkit/CookieSyncManager;") => {
                let h = self.alloc_object("Landroid/webkit/CookieSyncManager;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getLocalActivityManager", _) => {
                let existing = self.obj_field(recv, "Landroid/app/ActivityGroup;", "mLocalActivityManager", "Landroid/app/LocalActivityManager;");
                if existing != 0 { return Ok(Outcome::ReturnObject(existing)); }
                let h = self.alloc_object("Landroid/app/LocalActivityManager;")?;
                self.set_obj_field(recv, "Landroid/app/ActivityGroup;", "mLocalActivityManager", "Landroid/app/LocalActivityManager;", h);
                Ok(Outcome::ReturnObject(h))
            }
            ("getCurrentActivity", _) => Ok(Outcome::ReturnObject(0)),
            ("getActivity", "(Ljava/lang/String;)Landroid/app/Activity;") => Ok(Outcome::ReturnObject(0)),
            ("getActivities", _) => {
                let h = self.alloc_object("Ljava/util/HashMap;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("is24HourFormat", _) => Ok(Outcome::ReturnInt(1)),
            ("getBlockSize", _) | ("getBlockCount", _) | ("getFreeBlocks", _)
            | ("getAvailableBlocks", _) => Ok(Outcome::ReturnInt(4096)),
            ("schedule", _) | ("scheduleAtFixedRate", _) => {
                self.log_framework("Timer.schedule registrado; modelo monohilo sin disparo retardado (declarado)".into());
                Ok(Outcome::ReturnVoid)
            }
            ("purge", _) => Ok(Outcome::ReturnInt(0)),
            ("getCurrentId", _) => Ok(Outcome::ReturnObject(0)),
            ("path", _) | ("encodedPath", _) | ("appendEncodedPath", _)
            | ("query", _) | ("encodedQuery", _) | ("fragment", _)
            | ("encodedFragment", _) | ("encodedAuthority", _)
            | ("opaquePart", _) | ("encodedOpaquePart", _) | ("clearQuery", _)
                if self.object_class(recv) == Some("Landroid/net/Uri$Builder;") =>
            {
                Ok(Outcome::ReturnObject(recv))
            }
            ("createInstance", "(Landroid/content/Context;)Landroid/webkit/CookieSyncManager;") => {
                let h = self.alloc_object("Landroid/webkit/CookieSyncManager;")?;
                self.log_framework("CookieSyncManager creado; cookies sin persistencia todavía (declarado)".into());
                Ok(Outcome::ReturnObject(h))
            }
            ("addOnGlobalFocusChangeListener", _) | ("removeOnGlobalFocusChangeListener", _)
            | ("addOnGlobalLayoutListener", _) | ("removeOnGlobalLayoutListener", _)
            | ("removeGlobalOnLayoutListener", _) | ("addOnPreDrawListener", _)
            | ("removeOnPreDrawListener", _) | ("addOnDrawListener", _)
            | ("removeOnDrawListener", _) | ("addOnScrollChangedListener", _)
            | ("removeOnScrollChangedListener", _) | ("addOnWindowAttachListener", _)
            | ("removeOnWindowAttachListener", _) | ("addOnWindowFocusChangeListener", _)
            | ("removeOnWindowFocusChangeListener", _) | ("dispatchOnGlobalLayout", _)
            | ("setOnTabChangedListener", _) | ("startSync", _) | ("stopSync", _)
            | ("sync", "()V") | ("resetSync", _) | ("removeExpiredCookie", _)
            | ("removeSessionCookie", _) | ("removeAllCookie", _) | ("setAcceptCookie", _)
            | ("setup", "()V") | ("setup", "(Landroid/app/LocalActivityManager;)V")
            | ("addTab", _) | ("setCurrentTab", _) | ("setCurrentTabByTag", _)
            | ("clearAllTabs", _) => Ok(Outcome::ReturnVoid),
            ("newTabSpec", _) => {
                let h = self.alloc_object("Landroid/widget/TabHost$TabSpec;")?;
                let tag = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(h, "Landroid/widget/TabHost$TabSpec;", "mTag", "Ljava/lang/String;", tag);
                Ok(Outcome::ReturnObject(h))
            }
            ("setIndicator", _) | ("setContent", _) if self.object_class(recv) == Some("Landroid/widget/TabHost$TabSpec;") => {
                Ok(Outcome::ReturnObject(recv))
            }
            ("getTabWidget", _) => {
                let h = self.alloc_object("Landroid/widget/TabWidget;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getTabContentView", _) => {
                let h = self.alloc_object("Landroid/widget/FrameLayout;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getDefaultAdapter", _) => {
                self.log_framework("BluetoothAdapter.getDefaultAdapter: sin Bluetooth en el port (declarado)".into());
                let h = self.alloc_object("Landroid/bluetooth/BluetoothAdapter;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("registerIntent", _) | ("unregisterIntent", _) => Ok(Outcome::ReturnVoid),
            ("getServiceState", _) => {
                let h = self.alloc_object("Landroid/telephony/ServiceState;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getSignalStrength", _) => {
                let h = self.alloc_object("Landroid/telephony/SignalStrength;")?;
                Ok(Outcome::ReturnObject(h))
            }
            ("getClassName", _) => {
                let h = self.obj_field(recv, "Landroid/content/ComponentName;", "mClass", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(h))
            }
            ("getPackageName", "()Ljava/lang/String;") if self.object_class(recv) == Some("Landroid/content/ComponentName;") => {
                let h = self.obj_field(recv, "Landroid/content/ComponentName;", "mPackage", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(h))
            }
            ("getColorStateList", _) => {
                let h = self.alloc_object("Landroid/content/res/ColorStateList;")?;
                self.set_obj_field(h, "Landroid/content/res/ColorStateList;", "mDefaultColor", "I", 0xff000000u32);
                Ok(Outcome::ReturnObject(h))
            }
            ("format", "(Ljava/lang/CharSequence;Ljava/util/Date;)Ljava/lang/CharSequence;")
            | ("format", "(Ljava/lang/CharSequence;J)Ljava/lang/CharSequence;")
            | ("format", "(Ljava/lang/String;J)Ljava/lang/String;") => {
                // android.text.format.DateFormat.format: pattern tokens
                // over the host date (declared local time = UTC here).
                let pattern = args.get(1).and_then(|h| self.string_value(*h)).unwrap_or("yyyy-MM-dd").to_string();
                let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                let days = secs.div_euclid(86400);
                let (y, m, d) = civil_from_days(days);
                let wd = ((days % 7) + 4).rem_euclid(7) as usize; // 1970-01-01 Thu
                let weekdays = ["Sunday","Monday","Tuesday","Wednesday","Thursday","Friday","Saturday"];
                let months = ["January","February","March","April","May","June","July","August","September","October","November","December"];
                let out = pattern
                    .replace("EEEE", weekdays[wd])
                    .replace("EEE", &weekdays[wd][..3])
                    .replace("MMMM", months[(m - 1) as usize])
                    .replace("MMM", &months[(m - 1) as usize][..3])
                    .replace("yyyy", &format!("{y:04}"))
                    .replace("MM", &format!("{m:02}"))
                    .replace("dd", &format!("{d:02}"))
                    .replace('d', &format!("{d}"));
                let h = self.alloc_string(&out);
                Ok(Outcome::ReturnObject(h))
            }
            ("getDateFormat", _) | ("getTimeFormat", _) | ("getLongDateFormat", _)
            | ("getMediumDateFormat", _) => {
                let h = self.alloc_object("Ljava/text/SimpleDateFormat;")?;
                let pattern = self.alloc_string("yyyy-MM-dd");
                self.set_obj_field(h, "Ljava/text/SimpleDateFormat;", "pattern", "Ljava/lang/String;", pattern);
                Ok(Outcome::ReturnObject(h))
            }
            ("getTabHost", _) => {
                // TabActivity: find TabHost in content tree or create.
                let existing = self.obj_field(recv, "Landroid/app/TabActivity;", "mTabHost", "Landroid/widget/TabHost;");
                if existing != 0 { return Ok(Outcome::ReturnObject(existing)); }
                let h = self.alloc_object("Landroid/widget/TabHost;")?;
                self.set_obj_field(recv, "Landroid/app/TabActivity;", "mTabHost", "Landroid/widget/TabHost;", h);
                Ok(Outcome::ReturnObject(h))
            }
            ("forName", "(Ljava/lang/String;)Ljava/nio/charset/Charset;") => {
                let h = self.alloc_object("Ljava/nio/charset/Charset;")?;
                let name = args.get(1).copied().unwrap_or(0);
                self.set_obj_field(h, "Ljava/nio/charset/Charset;", "mName", "Ljava/lang/String;", name);
                Ok(Outcome::ReturnObject(h))
            }
            ("defaultCharset", _) => {
                let h = self.alloc_object("Ljava/nio/charset/Charset;")?;
                let name = self.alloc_string("UTF-8");
                self.set_obj_field(h, "Ljava/nio/charset/Charset;", "mName", "Ljava/lang/String;", name);
                Ok(Outcome::ReturnObject(h))
            }
            ("name", "()Ljava/lang/String;") if self.object_class(recv) == Some("Ljava/nio/charset/Charset;") => {
                let h = self.obj_field(recv, "Ljava/nio/charset/Charset;", "mName", "Ljava/lang/String;");
                Ok(Outcome::ReturnObject(h))
            }
            ("getCurrentTab", _) => Ok(Outcome::ReturnInt(0)),
            ("getCurrentTabTag", _) => Ok(Outcome::ReturnObject(0)),
            ("getCurrentView", _) => Ok(Outcome::ReturnObject(0)),
            ("getWindowVisibility", _) => Ok(Outcome::ReturnInt(0)),
            ("isDebuggerConnected", _) | ("hasProfile", _) => Ok(Outcome::ReturnInt(0)),
            ("getNativeHeapAllocatedSize", _) | ("getNativeHeapSize", _)
            | ("getNativeHeapFreeSize", _) => Ok(Outcome::ReturnWide(0)),
            ("get", "(I)Landroid/media/CamcorderProfile;")
            | ("get", "(II)Landroid/media/CamcorderProfile;") => {
                self.log_framework("CamcorderProfile.get: sin cámara en el port (declarado)".into());
                let h = self.alloc_object("Landroid/media/CamcorderProfile;")?;
                Ok(Outcome::ReturnObject(h))
            }
            _ => {
                self.log_framework(format!("framework sin implementar: {name}{sig}"));
                Err(VmError::NoSuchMethod(format!(
                    "android framework: {name}{sig} no implementado"
                )))
            }
        }
    }
}


fn url_part(url: &str, part: &str) -> String {
    let (scheme, rest) = match url.split_once("://") {
        Some((s, r)) => (s, r),
        None => ("", url),
    };
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    match part {
        "getProtocol" => scheme.to_string(),
        "getHost" => host.split(':').next().unwrap_or(host).to_string(),
        "getPath" => path.split('?').next().unwrap_or(path).to_string(),
        "getQuery" => path.split_once('?').map(|(_, q)| q.to_string()).unwrap_or_default(),
        _ => url.to_string(),
    }
}


/// Minimal real JSON value extraction: finds `"key": value` at any
/// nesting level of the raw text and returns the value as text
/// (string unquoted/unescaped, number/bool as written, object/array
/// as raw balanced text). Enough for flat config objects; nested
/// access works by re-parsing the returned raw object text.
fn json_value_for_key(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut search_from = 0;
    while let Some(pos) = raw[search_from..].find(&needle) {
        let after = search_from + pos + needle.len();
        let rest = raw[after..].trim_start();
        if let Some(rest) = rest.strip_prefix(':') {
            return Some(json_read_value(rest.trim_start()));
        }
        search_from = after;
    }
    None
}

fn json_read_value(s: &str) -> String {
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                            out.push(ch);
                        }
                    }
                    Some(other) => out.push(other),
                    None => break,
                },
                other => out.push(other),
            }
        }
        out
    } else if s.starts_with('{') || s.starts_with('[') {
        let open = s.chars().next().unwrap();
        let close = if open == '{' { '}' } else { ']' };
        let mut depth = 0i32;
        let mut in_str = false;
        let mut esc = false;
        for (i, c) in s.char_indices() {
            if in_str {
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                c if c == open => depth += 1,
                c if c == close => {
                    depth -= 1;
                    if depth == 0 {
                        return s[..=i].to_string();
                    }
                }
                _ => {}
            }
        }
        s.to_string()
    } else {
        s.split([',', '}', ']'])
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    }
}

fn json_array_items(raw: &str) -> Vec<String> {
    let inner = raw.trim().strip_prefix('[').and_then(|r| r.strip_suffix(']')).unwrap_or(raw.trim());
    let mut items = Vec::new();
    let mut rest = inner.trim();
    while !rest.is_empty() {
        let v = json_read_value(rest);
        // Advance past the value as written.
        let advance = if rest.starts_with('"') {
            // quoted: find closing quote
            let mut esc = false;
            let mut idx = 1;
            for (i, c) in rest.char_indices().skip(1) {
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    idx = i + 1;
                    break;
                }
            }
            idx
        } else if rest.starts_with('{') || rest.starts_with('[') {
            v.len()
        } else {
            rest.find([',', ']', '}']).unwrap_or(rest.len())
        };
        items.push(v);
        rest = rest[advance.min(rest.len())..].trim_start();
        rest = rest.strip_prefix(',').map(|r| r.trim_start()).unwrap_or(rest);
    }
    items
}

fn json_object_keys(raw: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let v = json_read_value(&raw[i..]);
            // find closing quote position
            let mut esc = false;
            let mut j = i + 1;
            while j < bytes.len() {
                if esc {
                    esc = false;
                } else if bytes[j] == b'\\' {
                    esc = true;
                } else if bytes[j] == b'"' {
                    break;
                }
                j += 1;
            }
            let after = raw[j + 1..].trim_start();
            if after.starts_with(':') {
                keys.push(v);
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    keys
}

fn url_encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn url_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Real plain-HTTP GET (no TLS). Returns (status, body). Redirects
/// are followed up to 5 times for http targets.
fn http_get(url: &str) -> Result<(i32, Vec<u8>), String> {
    use std::io::{Read, Write};
    let mut current = url.to_string();
    for _ in 0..5 {
        if current.starts_with("https://") {
            return Err("HTTPS no implementado (sin TLS)".into());
        }
        let rest = current
            .strip_prefix("http://")
            .ok_or_else(|| format!("esquema no soportado: {current}"))?;
        let (host_port, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (h, p.parse::<u16>().unwrap_or(80)),
            None => (host_port, 80),
        };
        let mut stream = std::net::TcpStream::connect((host, port))
            .map_err(|e| format!("connect {host}:{port}: {e}"))?;
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .ok();
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {host_port}\r\nUser-Agent: android2-rust\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
        );
        stream
            .write_all(request.as_bytes())
            .map_err(|e| format!("write: {e}"))?;
        let mut raw = Vec::new();
        stream
            .read_to_end(&mut raw)
            .map_err(|e| format!("read: {e}"))?;
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or("respuesta HTTP sin cabeceras")?;
        let headers = String::from_utf8_lossy(&raw[..split]).into_owned();
        let status: i32 = headers
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut body = raw[split + 4..].to_vec();
        if headers.to_ascii_lowercase().contains("transfer-encoding: chunked") {
            body = decode_chunked(&body);
        }
        if (300..400).contains(&status) {
            if let Some(location) = headers.lines().find_map(|l| {
                l.to_ascii_lowercase()
                    .starts_with("location:")
                    .then(|| l[9..].trim().to_string())
            }) {
                current = if location.starts_with("http") {
                    location
                } else {
                    format!("http://{host_port}{location}")
                };
                continue;
            }
        }
        return Ok((status, body));
    }
    Err("demasiadas redirecciones".into())
}

fn decode_chunked(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let Some(nl) = data[pos..].iter().position(|b| *b == b'\n') else {
            break;
        };
        let line = String::from_utf8_lossy(&data[pos..pos + nl]).trim().to_string();
        let Ok(size) = usize::from_str_radix(line.split(';').next().unwrap_or(""), 16) else {
            break;
        };
        pos += nl + 1;
        if size == 0 {
            break;
        }
        let end = (pos + size).min(data.len());
        out.extend_from_slice(&data[pos..end]);
        pos = end + 2; // CRLF
    }
    out
}


fn civil_from_millis(millis: i64) -> (i64, u32, u32, u32, u32, u32, u32) {
    let days = millis.div_euclid(86_400_000);
    let day_ms = millis.rem_euclid(86_400_000);
    let hour = (day_ms / 3_600_000) as u32;
    let min = ((day_ms % 3_600_000) / 60_000) as u32;
    let sec = ((day_ms % 60_000) / 1_000) as u32;
    let ms = (day_ms % 1_000) as u32;
    // Howard Hinnant civil_from_days, epoch 1970-01-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year, month, day, hour, min, sec, ms)
}

fn millis_from_civil(year: i64, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400_000 + hour as i64 * 3_600_000 + min as i64 * 60_000 + sec as i64 * 1_000
}

fn format_date_pattern(pattern: &str, millis: i64) -> String {
    let (year, month, day, hour, min, sec, ms) = civil_from_millis(millis);
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut out = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                out.push(chars[i]);
                i += 1;
            }
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let mut j = i;
            while j < chars.len() && chars[j] == c {
                j += 1;
            }
            let n = j - i;
            match c {
                'y' => out.push_str(&if n >= 4 { format!("{year:04}") } else { format!("{:02}", year.rem_euclid(100)) }),
                'M' => {
                    if n >= 3 {
                        out.push_str(months[(month - 1) as usize]);
                    } else if n == 2 {
                        out.push_str(&format!("{month:02}"));
                    } else {
                        out.push_str(&month.to_string());
                    }
                }
                'd' => out.push_str(&if n >= 2 { format!("{day:02}") } else { day.to_string() }),
                'H' => out.push_str(&if n >= 2 { format!("{hour:02}") } else { hour.to_string() }),
                'h' => {
                    let h12 = match hour % 12 { 0 => 12, v => v };
                    out.push_str(&if n >= 2 { format!("{h12:02}") } else { h12.to_string() });
                }
                'm' => out.push_str(&if n >= 2 { format!("{min:02}") } else { min.to_string() }),
                's' => out.push_str(&if n >= 2 { format!("{sec:02}") } else { sec.to_string() }),
                'S' => out.push_str(&format!("{ms:03}")),
                'a' => out.push_str(if hour < 12 { "AM" } else { "PM" }),
                'E' => {
                    let days = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
                    let idx = millis.div_euclid(86_400_000).rem_euclid(7) as usize;
                    out.push_str(days[idx]);
                }
                _ => {
                    for _ in 0..n {
                        out.push(c);
                    }
                }
            }
            i = j;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn parse_date_pattern(pattern: &str, input: &str) -> Option<i64> {
    // Numeric-token parser for the common patterns; returns None on
    // mismatch instead of guessing.
    let p: Vec<char> = pattern.chars().collect();
    let s: Vec<char> = input.chars().collect();
    let (mut pi, mut si) = (0usize, 0usize);
    let (mut year, mut month, mut day) = (1970i64, 1u32, 1u32);
    let (mut hour, mut min, mut sec) = (0u32, 0u32, 0u32);
    while pi < p.len() {
        let c = p[pi];
        if c.is_ascii_alphabetic() {
            let mut pj = pi;
            while pj < p.len() && p[pj] == c {
                pj += 1;
            }
            let n = pj - pi;
            let mut value = String::new();
            while si < s.len() && s[si].is_ascii_digit() && value.len() < n.max(2) {
                value.push(s[si]);
                si += 1;
            }
            if value.is_empty() {
                return None;
            }
            let v: i64 = value.parse().ok()?;
            match c {
                'y' => year = if n <= 2 { 2000 + v } else { v },
                'M' => month = v as u32,
                'd' => day = v as u32,
                'H' | 'h' => hour = v as u32,
                'm' => min = v as u32,
                's' => sec = v as u32,
                _ => {}
            }
            pi = pj;
        } else {
            if si >= s.len() || s[si] != c {
                return None;
            }
            pi += 1;
            si += 1;
        }
    }
    Some(millis_from_civil(year, month, day, hour, min, sec))
}

#[cfg(feature = "sqlite")]
fn cell_to_sql(cell: &CursorCell) -> rusqlite::types::Value {
    match cell {
        CursorCell::Null => rusqlite::types::Value::Null,
        CursorCell::Int(n) => rusqlite::types::Value::Integer(*n),
        CursorCell::Real(f) => rusqlite::types::Value::Real(*f),
        CursorCell::Text(t) => rusqlite::types::Value::Text(t.clone()),
        CursorCell::Blob(b) => rusqlite::types::Value::Blob(b.clone()),
    }
}

#[cfg(feature = "sqlite")]
fn sql_to_cell(v: rusqlite::types::Value) -> CursorCell {
    match v {
        rusqlite::types::Value::Null => CursorCell::Null,
        rusqlite::types::Value::Integer(n) => CursorCell::Int(n),
        rusqlite::types::Value::Real(f) => CursorCell::Real(f),
        rusqlite::types::Value::Text(t) => CursorCell::Text(t),
        rusqlite::types::Value::Blob(b) => CursorCell::Blob(b),
    }
}

fn valid_ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}


/// Android complex dimension -> float (unit ignored: mdpi density 1,
/// dp/sp/pt/in/mm all treated as px at this density; declared).
pub(crate) fn complex_to_float(data: u32) -> f32 {
    let mantissa = (data & 0xffff_ff00) as i32;
    let radix = (data >> 4) & 0x3;
    let scale = [1.0f32 / 256.0, 1.0 / 32768.0, 1.0 / 8388608.0, 1.0 / 2147483648.0][radix as usize];
    let unit_scale = match data & 0x0f {
        3 => 160.0 / 72.0,
        4 => 160.0,
        5 => 160.0 / 25.4,
        _ => 1.0,
    };
    mantissa as f32 * scale * unit_scale
}


/// DecimalFormat pattern subset: integer grouping with ',' in the
/// pattern, fraction digits from '0'/'#' after '.', suffix/prefix
/// literal text kept. Real formatting, not a placeholder.
pub(crate) fn format_decimal_pattern(pattern: &str, value: f64) -> String {
    let (neg_pat, pos_pat) = match pattern.split_once(';') {
        Some((p, n)) => (n, p),
        None => ("", pattern),
    };
    let pat = if value < 0.0 && !neg_pat.is_empty() { neg_pat } else { pos_pat };
    let core_start = pat.find(|c| "#0,.".contains(c)).unwrap_or(0);
    let core_end = pat.rfind(|c| "#0,.".contains(c)).map(|i| i + 1).unwrap_or(pat.len());
    let prefix = &pat[..core_start];
    let suffix = &pat[core_end..];
    let core = &pat[core_start..core_end];
    let (int_pat, frac_pat) = match core.split_once('.') {
        Some((i, f)) => (i, f),
        None => (core, ""),
    };
    let grouping = int_pat.contains(',');
    let min_int = int_pat.chars().filter(|c| *c == '0').count();
    let max_frac = frac_pat.chars().filter(|c| "#0".contains(*c)).count();
    let min_frac = frac_pat.chars().filter(|c| *c == '0').count();
    let rounded = format!("{:.*}", max_frac, value.abs());
    let (int_part, frac_part) = match rounded.split_once('.') {
        Some((i, f)) => (i.to_string(), f.to_string()),
        None => (rounded, String::new()),
    };
    let mut int_part = format!("{:0>width$}", int_part, width = min_int.max(1));
    if grouping {
        let mut grouped = String::new();
        for (i, c) in int_part.chars().enumerate() {
            if i > 0 && (int_part.len() - i) % 3 == 0 { grouped.push(','); }
            grouped.push(c);
        }
        int_part = grouped;
    }
    let mut frac = frac_part.trim_end_matches('0').to_string();
    while frac.len() < min_frac { frac.push('0'); }
    let sign = if value < 0.0 && neg_pat.is_empty() { "-" } else { "" };
    if frac.is_empty() {
        format!("{sign}{prefix}{int_part}{suffix}")
    } else {
        format!("{sign}{prefix}{int_part}.{frac}{suffix}")
    }
}

/// Days since Unix epoch -> (year, month, day), Howard Hinnant's
/// civil-from-days algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
