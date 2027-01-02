//! Vistas de Android 2.2 para TouchWiz 3, el escritorio del Galaxy Mini.
//!
//! TouchWiz se dibuja a sí mismo (`dispatchDraw`, `drawChild`) y reparte los
//! toques con `onInterceptTouchEvent`, así que aquí se hace como en Android:
//! cada vista pinta en el lienzo de su padre, y el dedo baja por el árbol.
//! Solo se activa con `enable_mini`; sin ella nada de esto se registra.
use super::*;
use crate::gui::{GuiImage, Matrix2D, PaintData, ViewNode};
use crate::object::{ClassInfo, FieldInfo, MethodInfo, MethodKind, NativeFn};

pub const TOUCHWIZ: &str = "com.sec.android.app.twlauncher";

const VIEW: &str = "Landroid/view/View;";
const GROUP: &str = "Landroid/view/ViewGroup;";
const RECT: &str = "Landroid/graphics/Rect;";
const MATRIX: &str = "Landroid/graphics/Matrix;";
const CANVAS: &str = "Landroid/graphics/Canvas;";
const BITMAP: &str = "Landroid/graphics/Bitmap;";
const DRAWABLE: &str = "Landroid/graphics/drawable/Drawable;";
const ANIM: &str = "Landroid/view/animation/Animation;";
const CONTROLLER: &str = "Landroid/view/animation/LayoutAnimationController;";
const ANIM_LISTENER: &str = "Landroid/view/animation/Animation$AnimationListener;";
const LONG_LISTENER: &str = "Landroid/view/View$OnLongClickListener;";
const BUILDER: &str = "Landroid/database/sqlite/SQLiteQueryBuilder;";
const STR: &str = "Ljava/lang/String;";
const DRAW: &str = "(Landroid/graphics/Canvas;)V";
const DRAW_CHILD: &str = "(Landroid/graphics/Canvas;Landroid/view/View;J)Z";
const TOUCH: &str = "(Landroid/view/MotionEvent;)Z";
/// ViewConfiguration.getLongPressTimeout() de Android 2.2.
/// Clave del escritorio anotado; no es de ninguna vista.
pub(crate) const RECORDED: u32 = u32::MAX - 7;
const LONG_PRESS: std::time::Duration = std::time::Duration::from_millis(500);

const EVENT: &str = "Landroid/view/MotionEvent;";
const WALL: &str = "Landroid/app/WallpaperManager;";
const DATA_OUT: &str = "Ljava/io/DataOutputStream;";
const INTENT: &str = "Landroid/content/Intent;";
const INTENT_4: &str = "(Ljava/lang/String;Landroid/net/Uri;Landroid/content/Context;Ljava/lang/Class;)V";
const AUDIO: &str = "Landroid/media/AudioManager;";
const RESOLVER: &str = "Landroid/content/ContentResolver;";
const RESOLVER_METHODS: [(&str, &str); 6] = [
    ("query", "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
    ("insert", "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"),
    ("bulkInsert", "(Landroid/net/Uri;[Landroid/content/ContentValues;)I"),
    ("update", "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I"),
    ("delete", "(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I"),
    ("getType", "(Landroid/net/Uri;)Ljava/lang/String;"),
];
const PROVIDER: &str = "Landroid/content/ContentProvider;";
const CONTEXT: &str = "Landroid/content/Context;";

/// Métodos de las vistas que cambian mientras manda TouchWiz.
const VIEW_METHODS: [(&str, &str); 31] = [
    ("playSoundEffect", "(I)V"), ("setSoundEffectsEnabled", "(Z)V"), ("isSoundEffectsEnabled", "()Z"),
    ("invalidate", "()V"), ("invalidate", "(IIII)V"), ("invalidate", "(Landroid/graphics/Rect;)V"), ("postInvalidate", "()V"),
    ("postInvalidate", "(IIII)V"), ("postInvalidateDelayed", "(J)V"), ("postInvalidateDelayed", "(JIIII)V"), ("invalidateDrawable", "(Landroid/graphics/drawable/Drawable;)V"),
    ("scrollTo", "(II)V"), ("scrollBy", "(II)V"),
    ("draw", DRAW), ("onDraw", DRAW), ("dispatchDraw", DRAW), ("drawChild", DRAW_CHILD),
    ("onTouchEvent", TOUCH), ("performLongClick", "()Z"),
    ("setOnLongClickListener", "(Landroid/view/View$OnLongClickListener;)V"),
    ("requestDisallowInterceptTouchEvent", "(Z)V"),
    ("getDrawingCache", "()Landroid/graphics/Bitmap;"), ("getDrawingCache", "(Z)Landroid/graphics/Bitmap;"),
    ("setLayoutAnimation", "(Landroid/view/animation/LayoutAnimationController;)V"),
    ("setLayoutAnimationListener", "(Landroid/view/animation/Animation$AnimationListener;)V"),
    ("startLayoutAnimation", "()V"), ("scheduleLayoutAnimation", "()V"),
    ("measure", "(II)V"), ("onMeasure", "(II)V"), ("layout", "(IIII)V"), ("onLayout", "(ZIIII)V"),
];

#[derive(Default)]
pub(crate) struct Mini {
    pub(crate) on: bool,
    /// Se está pintando un fotograma de OpenGL.
    pub(crate) in_gl: bool,
    /// Fondo animado: el elegido, el que corre y su contexto mientras dibuja.
    pub(crate) live_read: bool,
    pub(crate) live_wanted: Option<String>,
    pub(crate) live: Option<mini_live::LiveWall>,
    pub(crate) live_view: u32,
    pub(crate) live_rest: Option<std::time::Duration>,
    pub(crate) gles: Option<gles2::Context>,
    /// Lo que el fondo animado manda a su hilo de dibujo, mientras es suyo el turno.
    pub(crate) live_tasks: Option<std::collections::VecDeque<u32>>,
    pub(crate) live_count: u32,
    pub(crate) live_visible: bool,
    /// Se está viendo uno antes de ponerlo, y si su pantalla se ve.
    pub(crate) live_preview: bool,
    pub(crate) live_shown: bool,
    /// Ha entregado un fotograma con `eglSwapBuffers`.
    pub(crate) live_swapped: bool,
    /// Velocidad del dedo al soltar, y cuándo.
    pub(crate) finger: Option<(f32, std::time::Instant)>,
    pub(crate) sensors: mini_sensors::Sensors,
    pub(crate) battery: mini_battery::Battery,
    pub(crate) sounds: mini_sounds::Sounds,
    /// Hay un ordenador al otro lado del cable.
    pub(crate) usb_host: bool,
    /// Al enchufar el cargador.
    pub(crate) charger: Option<sound::Pcm>,
    /// Se usa la cámara de delante.
    pub(crate) front: bool,
    pub(crate) recorder: mini_recorder::Recorder,
    /// Los vídeos que se están viendo y la raíz con algo puesto encima.
    pub(crate) movies: Vec<mini_movie::Movie>,
    pub(crate) float_root: u32,
    /// La cámara que tiene abierta una app.
    pub(crate) camera: Option<mini_camera::Open>,
    /// Campos de `Build` del equipo de verdad.
    about: Vec<(&'static str, String)>,
    /// Se está pintando el árbol: `onDraw` y compañía van al lienzo.
    painting: bool,
    /// Vistas que tienen el dedo, de fuera adentro; la última lo recibe.
    chain: Vec<u32>,
    /// El dedo está sobre una lista: lo lleva el camino normal.
    passed: bool,
    disallow: bool,
    /// El toque no lo quiso ninguna vista y lo sigue la actividad.
    by_activity: bool,
    /// Dónde se posó el dedo.
    down: (i32, i32),
    /// Arrastrando un ScrollView: dónde se posó y la última altura.
    scroll: Option<(i32, i32, i32)>,
    pressed: Option<Press>,
    /// Desplazamiento del fondo, de 0 a 1.
    pub(crate) wallpaper: f32,
    wallpaper_hidden: bool,
    /// Lo último que se dijo del Wi-Fi a las apps que escuchan.
    pub(crate) wifi_told: Option<mini_wifi::Told>,
    /// Ya se miró si el usuario había elegido otro.
    wallpaper_read: bool,
    /// La actividad de delante usa vistas de Samsung.
    classic: bool,
    /// Clases del framework del teléfono de las que se toman métodos.
    pub(crate) borrowed: std::cell::RefCell<HashMap<String, Arc<ClassInfo>>>,
    /// Las que aún no han preparado sus campos estáticos.
    pub(crate) to_init: std::cell::RefCell<Vec<String>>,
    /// La app está atendiendo la tecla atrás: sus `finish()` esperan a que acabe.
    pub(crate) in_back: bool,
    /// Colocando: lo que ya midió lo justo no se vuelve a medir.
    pub(crate) placing: bool,
    /// Avisos de que unos datos han cambiado, y los ya atendidos: (avisos, actividad).
    pub(crate) changes: u32,
    pub(crate) changes_seen: (u32, u32),
    /// Actividades que trabajan en una pantalla de 240x320.
    pub(crate) small: Vec<u32>,
    /// La actividad de delante, y si se ve el fondo de pantalla detrás.
    pub(crate) over_wall: Option<(u32, bool)>,
    /// Alguna vista ha pedido repintarse desde la última vez.
    stale: bool,
    /// Lo último que pintó la app con la cortina encima, y de qué estado es.
    #[allow(clippy::type_complexity)]
    kept: Option<((u64, usize, usize, bool, u32), GuiImage, Option<gui::Framebuffer>)>,
    /// El fondo ya preparado para la GPU, y de qué imagen es.
    wall_tex: Option<(Arc<GuiImage>, Arc<crate::record::Texture>)>,
    /// Tamaño y vista raíz de la última colocación.
    pub(crate) root: u32,
    /// Tamaño de la última colocación.
    pub(crate) size: (usize, usize),
    /// Nombre e icono propios de cada actividad, por paquete y clase.
    faces: HashMap<(String, String), (Option<String>, Option<GuiImage>)>,
    scaled: Option<(usize, std::sync::Arc<GuiImage>)>,
    /// El sonido de los toques.
    touch: Option<sound::Pcm>,
    /// Los del teclado de Samsung: letra, espacio, borrar e intro.
    keys: [Option<sound::Pcm>; 4],
    /// Bloquear y desbloquear (KeyguardViewMediator).
    lock: [Option<sound::Pcm>; 2],
}

/// `mini:title`: 1, lleva título; esto, no.
const NO: u32 = 2;
const RULES_OF: &str = "Landroid/widget/RelativeLayout$LayoutParams;";
const LIST: &str = "Landroid/widget/ListView;";
const POOLS: &str = "Ljava/util/concurrent/Executors;";
const PHONE: &str = "Lcom/android/internal/telephony/ITelephony$Stub;";
const PHONE_PROXY: &str = "Lcom/android/internal/telephony/ITelephony$Stub$Proxy;";
const ROWS: &str = "Landroid/widget/ArrayAdapter;";
const PARSED: &str = "Landroid/content/pm/PackageParser$Package;";
const LINEAR: &str = "Landroid/widget/LinearLayout;";
const TEXT: &str = "Landroid/widget/TextView;";
const LAYOUT: &str = "Landroid/text/Layout;";
const ADAPTER: &str = "Landroid/widget/BaseAdapter;";
const OBSERVER: &str = "Landroid/database/DataSetObserver;";
/// Observadores que caben en un adaptador.
const OBSERVERS: usize = 4;
const COMPONENT: &str = "Landroid/content/ComponentName;";
const MENU_ITEM: &str = "Landroid/view/MenuItem;";
/// Celdas, tramos y páginas no pasan de aquí; un sitio en píxeles, sí.
const MAX_CELL: i32 = 7;
const MESSAGE: &str = "Landroid/os/Message;";
const LOCAL: &str = "Landroid/app/LocalActivityManager;";
const ACTIVITY: &str = "Landroid/app/Activity;";
const WINDOW: &str = "Landroid/view/Window;";
const TABLE: &str = "Landroid/widget/TableLayout;";
const SCROLL: &str = "Landroid/widget/ScrollView;";
const HSCROLL: &str = "Landroid/widget/HorizontalScrollView;";
const ABSOLUTE: &str = "Landroid/widget/AbsoluteLayout;";
const URI: &str = "Landroid/net/Uri;";
const RELATIVE: &str = "Landroid/widget/RelativeLayout;";
const RAF: &str = "Ljava/io/RandomAccessFile;";
const TIME: &str = "Landroid/text/format/Time;";
const DATES: &str = "Landroid/text/format/DateUtils;";
const SWITCHER: &str = "Landroid/widget/ViewSwitcher;";
const EXACTLY: u32 = 0x4000_0000;
const AT_MOST: u32 = 0x8000_0000;
const MODE: u32 = 0xc000_0000;

struct Kid { view: u32, w: i32, h: i32, margin: [i32; 4], weight: f32, gravity: i32 }

/// `ViewGroup.getChildMeasureSpec`.
fn child_spec(spec: u32, used: i32, size: i32) -> u32 {
    let room = ((spec & !MODE) as i32 - used).max(0) as u32;
    match (size, spec & MODE) {
        (px, _) if px >= 0 => EXACTLY | px as u32,
        (-1, EXACTLY) => EXACTLY | room,
        (_, EXACTLY | AT_MOST) => AT_MOST | room,
        _ => 0,
    }
}

/// `View.resolveSize`.
fn resolve(size: i32, spec: u32) -> i32 {
    let max = (spec & !MODE) as i32;
    match spec & MODE { EXACTLY => max, AT_MOST => size.min(max), _ => size }
}

struct Press { view: u32, since: std::time::Instant, long: bool }

fn method(name: &str, sig: &str, flags: u32) -> MethodInfo {
    MethodInfo { name: name.into(), access_flags: flags, signature: sig.into(), kind: MethodKind::Native(NativeFn::MiniFn) }
}

impl Vm {
    pub fn mini(&self) -> bool { self.mini.on }

    /// build.prop del GT-S5570 y, encima, el equipo de verdad.
    pub(crate) fn mini_identity(&mut self) {
        for (class, field, value) in [
            ("Landroid/os/Build;", "BOARD", "GT-S5570"), ("Landroid/os/Build;", "BRAND", "Samsung"), ("Landroid/os/Build;", "CPU_ABI", "armeabi"),
            ("Landroid/os/Build;", "CPU_ABI2", "unknown"), ("Landroid/os/Build;", "BOOTLOADER", "unknown"), ("Landroid/os/Build;", "RADIO", "unknown"),
            ("Landroid/os/Build;", "HARDWARE", "gt-s5570"), ("Landroid/os/Build;", "HOST", "DELL106"), ("Landroid/os/Build;", "ID", "FROYO"),
            ("Landroid/os/Build;", "DEVICE", "GT-S5570"), ("Landroid/os/Build;", "DISPLAY", "FROYO.XWKAB"), ("Landroid/os/Build;", "MANUFACTURER", "Samsung"),
            ("Landroid/os/Build;", "MODEL", "GT-S5570"), ("Landroid/os/Build;", "PRODUCT", "GT-S5570"), ("Landroid/os/Build;", "TAGS", "release-keys"),
            ("Landroid/os/Build;", "TYPE", "user"), ("Landroid/os/Build;", "USER", "root"),
            ("Landroid/os/Build;", "FINGERPRINT", "Samsung/GT-S5570/GT-S5570/GT-S5570:2.2.1/FROYO/XWKAB:user/release-keys"),
            ("Landroid/os/Build$VERSION;", "RELEASE", "2.2.1"), ("Landroid/os/Build$VERSION;", "SDK", "8"),
            ("Landroid/os/Build$VERSION;", "INCREMENTAL", "XWKAB"), ("Landroid/os/Build$VERSION;", "CODENAME", "REL"),
        ] {
            // La versión de Android la dice cada perfil.
            if class.ends_with("$VERSION;") && self.api_profile != ApiProfile::Android2 { continue; }
            let h = self.alloc_string(value);
            self.statics.insert((class.into(), field.into(), STR.into()), h);
        }
        if self.api_profile == ApiProfile::Android2 { self.statics.insert(("Landroid/os/Build$VERSION;".into(), "SDK_INT".into(), "I".into()), 8); }
        for (field, value) in self.mini.about.clone() {
            let h = self.alloc_string(&value);
            self.statics.insert(("Landroid/os/Build;".into(), field.into(), STR.into()), h);
        }
    }

    /// Lo que cuenta «Acerca del teléfono»: el equipo de verdad y ASTEROID.
    pub fn mini_about(&mut self, maker: &str, model: &str, device: &str, version: &str) {
        self.mini.about = [("MODEL", model), ("MANUFACTURER", maker), ("BRAND", maker), ("DEVICE", device), ("PRODUCT", device), ("DISPLAY", version)]
            .map(|(f, v)| (f, v.to_string())).to_vec();
        self.mini_identity();
    }

    /// ¿Lo que hay delante se mide, dibuja y toca como en Android 2.2? TouchWiz
    /// siempre; las demás apps, si usan vistas de Samsung.
    pub(crate) fn mini_home_on_top(&self) -> bool {
        self.mini.on && (self.mini.classic || self.activity_stack.last().is_some_and(|r| r.package == TOUCHWIZ))
    }

    /// El dedo se ha levantado, haya servido de algo o no: la tecla que
    /// estuviera en azul vuelve a su color.
    pub fn mini_finger_up(&mut self) {
        if self.mini.on && gui::mini_keys::finger(None) { self.force_render = true; }
    }

    pub(crate) fn mini_desktop_in_front(&self) -> bool { self.activity_stack.last().is_some_and(|r| r.package == TOUCHWIZ) }

    /// Un método que el motor no tiene en una de sus clases: el del framework
    /// del teléfono, que trabaja con los mismos campos.
    pub(crate) fn mini_borrowed(&self, class: &str, name: &str, sig: &str) -> Option<(String, MethodInfo)> {
        if !self.mini.on { return None; }
        let mut cur = Some(class.to_string());
        while let Some(c) = cur {
            // Las colecciones guardan sus datos en Rust: su código Java no los vería.
            let ours = c.starts_with("Ljava/util/") || c.starts_with("Ljava/io/RandomAccessFile");
            if let Some((d, n)) = self.shadowed.get(&c).copied().filter(|_| !ours) {
                let info = self.mini.borrowed.borrow_mut().entry(c.clone())
                    .or_insert_with(|| { self.mini.to_init.borrow_mut().push(c.clone()); Arc::new(crate::classmap::build(&self.dexes[d], n, d)) }).clone();
                if let Some(m) = info.methods.iter().find(|m| m.name == name && m.signature == sig && matches!(m.kind, MethodKind::Code { .. })) {
                    // Un `...Manager` solo habla con su servicio, que aquí no está.
                    let service = (c.starts_with("Landroid/") && c.ends_with("Manager;") || c.starts_with("Landroid/webkit/Web")) && m.access_flags & 8 == 0;
                    // Sin administrador del equipo, todo está permitido.
                    if service && name.starts_with("getAllow") { return Some((c, MethodInfo { kind: MethodKind::Native(NativeFn::MiniFn), ..m.clone() })); }
                    return Some((c, if service { MethodInfo { kind: MethodKind::Native(NativeFn::MiniDefault), ..m.clone() } } else { m.clone() }));
                }
            }
            cur = self.classes.get(&c).and_then(|i| i.superclass.clone());
        }
        None
    }

    /// Modo Galaxy Mini: SystemUI de `art` y vistas clásicas.
    pub fn enable_mini(&mut self, art: std::path::PathBuf) {
        let touch = sound::load(&art.join("sonidos/TW_Touch.pcm"));
        let keys = ["standard", "spacebar", "delete", "return"].map(|k| sound::load(&art.join(format!("sonidos/keypress_{k}.pcm"))));
        let lock = ["Lock", "Unlock"].map(|k| sound::load(&art.join(format!("sonidos/{k}.pcm"))));
        self.mini.charger = sound::load(&art.join("sonidos/Charger_Connection.pcm"));
        gui::set_mini(art);
        self.mini.on = true;
        self.mini.wallpaper = 0.5;
        self.mini.touch = touch;
        self.mini.keys = keys;
        self.mini.lock = lock;
        for (class, sup, methods) in [
            ("Lcom/android/internal/app/AlertActivity;", "Landroid/app/Activity;", vec![("<init>", "()V"), ("setupAlert", "()V")]),
            ("Landroid/provider/SearchRecentSuggestions;", "Ljava/lang/Object;", vec![("<init>", "(Landroid/content/Context;Ljava/lang/String;I)V"),
                ("saveRecentQuery", "(Ljava/lang/String;Ljava/lang/String;)V"), ("clearHistory", "()V")]),
            ("Landroid/view/AbsSavedState;", "Ljava/lang/Object;", vec![("<init>", "(Landroid/os/Parcelable;)V"), ("<init>", "(Landroid/os/Parcel;)V"),
                ("getSuperState", "()Landroid/os/Parcelable;"), ("writeToParcel", "(Landroid/os/Parcel;I)V"), ("describeContents", "()I")]),
            ("Landroid/content/pm/LabeledIntent;", "Landroid/content/Intent;", vec![("<init>", "(Ljava/lang/String;II)V")]),
            ("Lcom/android/internal/telephony/gsm/stk/StkEventDownload;", "Ljava/lang/Object;", vec![("<init>", "(I)V")]),
            ("Ljavax/xml/parsers/DocumentBuilderFactory;", "Ljava/lang/Object;", vec![("newDocumentBuilder", "()Ljavax/xml/parsers/DocumentBuilder;")]),
            ("Landroid/view/animation/LayoutAnimationController$AnimationParameters;", "Ljava/lang/Object;", vec![("<init>", "()V")]),
            ("Ljavax/xml/parsers/DocumentBuilder;", "Ljava/lang/Object;", vec![("parse", "(Ljava/io/File;)Lorg/w3c/dom/Document;")]),
        ] {
            if self.classes.contains_key(class) { continue; }
            self.classes.insert(class.into(), ClassInfo {
                descriptor: class.into(), superclass: Some(sup.into()), static_fields: vec![], instance_fields: vec![],
                methods: methods.into_iter().map(|(n, s)| method(n, s, 1)).collect(),
            });
        }
        self.mini_add("Ljavax/xml/parsers/DocumentBuilderFactory;", "newInstance", "()Ljavax/xml/parsers/DocumentBuilderFactory;", 9);
        self.mini_add("Landroid/graphics/Typeface;", "createFromFile", "(Ljava/lang/String;)Landroid/graphics/Typeface;", 9);
        for class in ["Landroid/widget/BaseAdapter;", "Landroid/widget/ArrayAdapter;", "Landroid/widget/CursorAdapter;", "Landroid/widget/SimpleAdapter;"] {
            for (name, sig) in [("registerDataSetObserver", "(Landroid/database/DataSetObserver;)V"), ("unregisterDataSetObserver", "(Landroid/database/DataSetObserver;)V"),
                ("notifyDataSetChanged", "()V")] { self.mini_add(class, name, sig, 1); }
        }
        for (name, sig) in RESOLVER_METHODS { self.mini_add(RESOLVER, name, sig, 1); }
        self.mini_add(RESOLVER, "openFileDescriptor", "(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;", 1);
        for class in ["Landroid/content/pm/ResolveInfo;", "Landroid/content/pm/PackageItemInfo;"] {
            self.mini_add(class, "loadLabel", "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;", 1);
            self.mini_add(class, "loadIcon", "(Landroid/content/pm/PackageManager;)Landroid/graphics/drawable/Drawable;", 1);
        }
        self.mini_add("Landroid/content/pm/PackageManager;", "getActivityIcon", "(Landroid/content/ComponentName;)Landroid/graphics/drawable/Drawable;", 1);
        self.mini_add("Landroid/content/res/TypedArray;", "getString", "(I)Ljava/lang/String;", 1);
        // Lo que piden las demás apps del teléfono al arrancar.
        self.mini_add("Landroid/os/Message;", "obtain", "(Landroid/os/Handler;III)Landroid/os/Message;", 9);
        self.mini_add(VIEW, "setVerticalFadingEdgeEnabled", "(Z)V", 1);
        for name in ["getNetworkOperator", "getSimOperator", "getNetworkCountryIso", "getSimCountryIso", "getSimOperatorName"] {
            self.mini_add("Landroid/telephony/TelephonyManager;", name, "()Ljava/lang/String;", 1);
        }
        self.mini_add(MENU_ITEM, "setIcon", "(I)Landroid/view/MenuItem;", 1);
        self.mini_add(MENU_ITEM, "setIcon", "(Landroid/graphics/drawable/Drawable;)Landroid/view/MenuItem;", 1);
        self.mini_add(VIEW, "inflate", "(Landroid/content/Context;ILandroid/view/ViewGroup;)Landroid/view/View;", 9);
        let q = "(Landroid/database/sqlite/SQLiteDatabase;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;";
        for (class, name, sig) in [
            ("Landroid/app/Activity;", "addContentView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
            ("Landroid/app/Activity;", "startManagingCursor", "(Landroid/database/Cursor;)V"),
            ("Landroid/app/Activity;", "stopManagingCursor", "(Landroid/database/Cursor;)V"),
            ("Landroid/app/ActivityGroup;", "<init>", "(Z)V"),
            ("Landroid/app/LocalActivityManager;", "removeAllActivities", "()V"),
            ("Landroid/app/WallpaperManager;", "getFastDrawable", "()Landroid/graphics/drawable/Drawable;"),
            ("Landroid/app/WallpaperManager;", "getDrawable", "()Landroid/graphics/drawable/Drawable;"),
            ("Landroid/app/WallpaperManager;", "getWallpaperInfo", "()Landroid/app/WallpaperInfo;"),
            ("Landroid/app/WallpaperManager;", "setWallpaperOffsets", "(Landroid/os/IBinder;FF)V"),
            ("Landroid/app/WallpaperManager;", "sendWallpaperCommand", "(Landroid/os/IBinder;Ljava/lang/String;IIILandroid/os/Bundle;)V"),
            ("Landroid/content/ContentProvider;", "getContext", "()Landroid/content/Context;"),
            ("Landroid/content/pm/ComponentInfo;", "getIconResource", "()I"),
            ("Landroid/content/res/TypedArray;", "getInteger", "(II)I"),
            ("Landroid/content/res/TypedArray;", "getTextArray", "(I)[Ljava/lang/CharSequence;"),
            (COMPONENT, "equals", "(Ljava/lang/Object;)Z"),
            (COMPONENT, "hashCode", "()I"),
            (VIEW, "isInTouchMode", "()Z"),
            (BUILDER, "setTables", "(Ljava/lang/String;)V"),
            (BUILDER, "query", q),
            ("Landroid/graphics/Camera;", "getMatrix", "(Landroid/graphics/Matrix;)V"),
            (DRAWABLE, "getIntrinsicWidth", "()I"),
            (DRAWABLE, "getIntrinsicHeight", "()I"),
            (DRAWABLE, "copyBounds", "()Landroid/graphics/Rect;"),
            ("Landroid/graphics/drawable/ShapeDrawable;", "setIntrinsicHeight", "(I)V"),
            ("Landroid/graphics/drawable/ShapeDrawable;", "setIntrinsicWidth", "(I)V"),
            ("Landroid/net/ConnectivityManager;", "setMobileDataEnabled", "(Z)V"),
            ("Landroid/telephony/TelephonyManager;", "getSimSerialNumber", "()Ljava/lang/String;"),
            ("Landroid/view/KeyEvent;", "getFlags", "()I"),
            (VIEW, "buildDrawingCache", "(Z)V"),
            (VIEW, "getDrawingCacheBackgroundColor", "()I"),
            (VIEW, "setDrawingCacheBackgroundColor", "(I)V"),
            (VIEW, "getGlobalVisibleRect", "(Landroid/graphics/Rect;)Z"),
            (VIEW, "getWindowAttachCount", "()I"),
            (VIEW, "hasWindowFocus", "()Z"),
            (VIEW, "onAttachedToWindow", "()V"),
            (VIEW, "onRestoreInstanceState", "(Landroid/os/Parcelable;)V"),
            (VIEW, "onSaveInstanceState", "()Landroid/os/Parcelable;"),
            (VIEW, "onScrollChanged", "(IIII)V"),
            (VIEW, "requestFocus", "(ILandroid/graphics/Rect;)Z"),
            (GROUP, "requestFocus", "(ILandroid/graphics/Rect;)Z"),
            (VIEW, "requestRectangleOnScreen", "(Landroid/graphics/Rect;)Z"),
            (GROUP, "addFocusables", "(Ljava/util/ArrayList;II)V"),
            (GROUP, "dispatchKeyEvent", "(Landroid/view/KeyEvent;)Z"),
            (GROUP, "offsetDescendantRectToMyCoords", "(Landroid/view/View;Landroid/graphics/Rect;)V"),
            ("Landroid/view/Window;", "closeAllPanels", "()V"),
            ("Landroid/view/Window;", "setBackgroundDrawableResource", "(I)V"),
            ("Landroid/view/Window;", "setFormat", "(I)V"),
            (CONTROLLER, "<init>", "(Landroid/view/animation/Animation;)V"),
            (CONTROLLER, "<init>", "(Landroid/view/animation/Animation;F)V"),
            (CONTROLLER, "getDelayForView", "(Landroid/view/View;)J"),
            (CONTROLLER, "setDelay", "(F)V"),
            ("Landroid/view/inputmethod/InputMethodManager;", "isFullscreenMode", "()Z"),
            ("Landroid/widget/ImageView;", "getImageMatrix", "()Landroid/graphics/Matrix;"),
            ("Landroid/widget/ImageView;", "getScaleType", "()Landroid/widget/ImageView$ScaleType;"),
            ("Landroid/widget/ImageView;", "setImageMatrix", "(Landroid/graphics/Matrix;)V"),
            (TEXT, "getLayout", "()Landroid/text/Layout;"),
            (TEXT, "getExtendedPaddingTop", "()I"),
            (LAYOUT, "getLineCount", "()I"),
            (LAYOUT, "getEllipsisCount", "(I)I"),
            (LAYOUT, "getLineTop", "(I)I"),
            (LAYOUT, "getLineBottom", "(I)I"),
            (LAYOUT, "getLineLeft", "(I)F"),
            (LAYOUT, "getLineRight", "(I)F"),
            ("Landroid/widget/TextView;", "setFrame", "(IIII)Z"),
            ("Landroid/widget/TextView;", "verifyDrawable", "(Landroid/graphics/drawable/Drawable;)Z"),
        ] {
            self.mini_add(class, name, sig, 1);
        }
        // Los que el motor ya sabe hacer y solo faltaba declarar.
        for (class, name, sig) in [
            ("Landroid/content/Intent;", "putExtra", "(Ljava/lang/String;[Landroid/os/Parcelable;)Landroid/content/Intent;"),
            ("Landroid/content/Intent;", "toURI", "()Ljava/lang/String;"),
            (DRAWABLE, "setColorFilter", "(Landroid/graphics/ColorFilter;)V"),
            ("Landroid/text/Layout;", "getLineEnd", "(I)I"),
            ("Landroid/widget/AdapterView;", "getAdapter", "()Landroid/widget/Adapter;"),
            ("Landroid/widget/AdapterView;", "setAdapter", "(Landroid/widget/Adapter;)V"),
        ] {
            let Some(info) = self.classes.get_mut(class) else { continue };
            if info.methods.iter().any(|m| m.name == name && m.signature == sig) { continue; }
            let kind = if name == "toURI" { NativeFn::MiniFn } else { NativeFn::AndroidFrameworkFn };
            info.methods.push(MethodInfo { kind: MethodKind::Native(kind), ..method(name, sig, 1) });
        }
        // Las vistas del sistema repiten métodos de sus padres: cambian todas.
        let views: Vec<String> = self.classes.values().map(|c| &c.descriptor).filter(|c| c.starts_with("Landroid/") && self.class_is(c, VIEW)).cloned().collect();
        for class in views {
            let Some(info) = self.classes.get_mut(&class) else { continue };
            for m in &mut info.methods {
                if VIEW_METHODS.contains(&(m.name.as_str(), m.signature.as_str())) { m.kind = MethodKind::Native(NativeFn::MiniFn); }
            }
        }
        self.mini_add(AUDIO, "playSoundEffect", "(I)V", 1);
        self.mini_add(INTENT, "<init>", INTENT_4, 1);
        for (name, sig) in [("writeBoolean", "(Z)V"), ("writeByte", "(I)V"), ("writeChar", "(I)V"), ("writeFloat", "(F)V"), ("writeDouble", "(D)V"), ("writeBytes", "(Ljava/lang/String;)V"), ("writeChars", "(Ljava/lang/String;)V")] {
            self.mini_add(DATA_OUT, name, sig, 1);
        }
        for class in ["Ljava/util/ArrayList;", "Ljava/util/Vector;"] { self.mini_add(class, "ensureCapacity", "(I)V", 1); }
        // Las anotaciones no se guardan: ninguna presente.
        for class in ["Ljava/lang/reflect/Field;", "Ljava/lang/reflect/Method;", "Ljava/lang/Class;"] {
            let there = self.classes.get(class).is_some_and(|c| c.methods.iter().any(|m| m.name == "getAnnotation" && !matches!(m.kind, MethodKind::Code { .. })));
            if there || !self.classes.contains_key(class) { continue; }
            self.mini_add(class, "getAnnotation", "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;", 1);
            self.mini_add(class, "isAnnotationPresent", "(Ljava/lang/Class;)Z", 1);
        }
        for (name, sig) in [("setResource", "(I)V"), ("setBitmap", "(Landroid/graphics/Bitmap;)V"), ("setStream", "(Ljava/io/InputStream;)V"), ("clear", "()V")] {
            self.mini_add(WALL, name, sig, 1);
        }
        for class in ["Landroid/util/AttributeSet;", "Landroid/content/res/XmlResourceParser;"] { self.mini_add(class, "getAttributeNameResource", "(I)I", 1); self.mini_add(class, "getAttributeBooleanValue", "(IZ)Z", 1); }
        for name in ["obtain", "obtainNoHistory"] { self.mini_add(EVENT, name, "(Landroid/view/MotionEvent;)Landroid/view/MotionEvent;", 9); }
        self.mini_add(EVENT, "obtain", "(JJIFFI)Landroid/view/MotionEvent;", 9);
        for (name, sig) in VIEW_METHODS {
            let group = matches!(name, "drawChild" | "requestDisallowInterceptTouchEvent") || name.contains("LayoutAnimation");
            self.mini_add(if group { GROUP } else { VIEW }, name, sig, 1);
        }
        self.method_cache.borrow_mut().clear();
    }

    /// Nombre e icono de una actividad que no usa los de su app.
    pub fn set_activity_face(&mut self, package: &str, class: &str, label: Option<String>, icon: Option<GuiImage>) {
        self.mini.faces.insert((package.into(), class.into()), (label, icon));
    }

    /// «Acerca del teléfono» enseña la versión de ASTEROID; para las apps, que
    /// la miran para saber qué pueden usar, sigue siendo la de Android.
    pub(crate) fn mini_about_version(&mut self, descriptor: &str) {
        let about = descriptor == "Lcom/android/settings/DeviceInfoSettings;";
        let whole = self.mini.about.iter().find(|(f, _)| *f == "DISPLAY").map_or("ASTEROID", |(_, v)| v);
        let own = whole.split(" para ").next().and_then(|v| v.split(" (").next()).unwrap_or(whole).to_string();
        let h = self.alloc_string(if about { &own } else { "2.2.1" });
        self.statics.insert(("Landroid/os/Build$VERSION;".into(), "RELEASE".into(), STR.into()), h);
    }

    /// El título de una pantalla que no usa el nombre de su app.
    pub(crate) fn mini_title(&self, package: &str, descriptor: &str) -> Option<String> {
        let class = descriptor.trim_start_matches('L').trim_end_matches(';').replace('/', ".");
        self.mini.faces.get(&(package.into(), class))?.0.clone()
    }

    /// La cara propia de la actividad de un ResolveInfo o ActivityInfo.
    fn mini_face(&self, info: u32) -> Option<&(Option<String>, Option<GuiImage>)> {
        const ITEM: &str = "Landroid/content/pm/PackageItemInfo;";
        let act = self.obj_field(info, "Landroid/content/pm/ResolveInfo;", "activityInfo", "Landroid/content/pm/ActivityInfo;");
        let act = if act != 0 { act } else { info };
        let text = |f| self.string_value(self.obj_field(act, ITEM, f, STR)).map(str::to_string);
        self.mini.faces.get(&(text("packageName")?, text("name")?))
    }

    /// Las conexiones HTTP del teléfono son código Java completo: mejor que
    /// las piezas sueltas del motor.
    pub fn mini_before_system(&mut self) {
        self.classes.drop_native(|c| mini_dialog::real(c) || mini_camera::real(c) || c == "Landroid/widget/VideoView;" || c.starts_with("Lcom/android/internal/R$") || c.starts_with("Landroid/preference/") || mini_wifi::REAL.contains(&c) || c.starts_with("Lorg/apache/http/") || c.starts_with("Landroid/net/http/AndroidHttpClient"));
    }

    /// Lo que el framework del teléfono pide a servicios o a código nativo.
    pub fn mini_after_system(&mut self) {
        for c in std::mem::take(&mut self.bc.later) { self.bc_patch(&c); }
        self.mini_camera_methods();
        self.mini_recorder_methods(); self.mini_movie_methods();
        self.mini_phone_service();
        self.mini_sound_constants();
        self.register_live();
        self.register_mini_egl();
        self.register_livepick();
        // `Uri` se guarda como texto, también dentro de otros objetos (una alarma).
        self.mini_add(URI, "writeToParcel", "(Landroid/os/Parcel;I)V", 1);
        self.mini_add("Landroid/net/Uri$StringUri;", "readFrom", "(Landroid/os/Parcel;)Landroid/net/Uri;", 9);
        if let Ok(c) = self.alloc_object("Landroid/net/Uri$1;") { self.statics.insert((URI.into(), "CREATOR".into(), "Landroid/os/Parcelable$Creator;".into()), c); }
        self.register_mini_widgets();
        for (class, name, sig, flags) in mini_wifi::METHODS.into_iter().chain(mini_dialog::METHODS).chain(mini_bars::METHODS).chain(mini_sensors::METHODS).chain(mini_tasks::METHODS).chain(mini_sounds::METHODS) { self.mini_add(class, name, sig, flags); }
        for (class, name, sig, flags) in [
(ACTIVITY, "requestWindowFeature", "(I)Z", 1),
            (ROWS, "<init>", "(Landroid/content/Context;II[Ljava/lang/Object;)V", 1), (ROWS, "<init>", "(Landroid/content/Context;IILjava/util/List;)V", 1),
            (ROWS, "<init>", "(Landroid/content/Context;II)V", 1),
            (LIST, "setItemChecked", "(IZ)V", 1), (LIST, "getCheckedItemPosition", "()I", 1), (LIST, "isItemChecked", "(I)Z", 1),
            (POOLS, "newSingleThreadExecutor", "(Ljava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ExecutorService;", 9),
            (POOLS, "newFixedThreadPool", "(ILjava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ExecutorService;", 9),
            (POOLS, "newCachedThreadPool", "(Ljava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ExecutorService;", 9),
            (POOLS, "newScheduledThreadPool", "(ILjava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ScheduledExecutorService;", 9),
            (POOLS, "newSingleThreadScheduledExecutor", "(Ljava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ScheduledExecutorService;", 9),
            (PARSED, "setPackageName", "(Ljava/lang/String;)V", 1),
            ("Landroid/net/Uri;", "fromFile", "(Ljava/io/File;)Landroid/net/Uri;", 9),
            (RULES_OF, "addRule", "(I)V", 1), (RULES_OF, "addRule", "(II)V", 1),
                        ("Landroid/opengl/Matrix;", "multiplyMM", "([FI[FI[FI)V", 9),
            ("Landroid/opengl/Matrix;", "multiplyMV", "([FI[FI[FI)V", 9),
            ("Landroid/util/EventLog;", "writeEvent", "(II)I", 9),
            ("Landroid/net/ConnectivityManager;", "getTetherableIfaces", "()[Ljava/lang/String;", 1), ("Landroid/net/ConnectivityManager;", "getTetheredIfaces", "()[Ljava/lang/String;", 1),
            ("Landroid/net/ConnectivityManager;", "getTetheringErroredIfaces", "()[Ljava/lang/String;", 1), ("Landroid/net/ConnectivityManager;", "getTetherableUsbRegexs", "()[Ljava/lang/String;", 1),
            ("Landroid/net/ConnectivityManager;", "getTetherableWifiRegexs", "()[Ljava/lang/String;", 1), ("Landroid/net/ConnectivityManager;", "isTetheringSupported", "()Z", 1),
            ("Ljava/util/Calendar;", "getFirstDayOfWeek", "()I", 1),
            (TEXT, "onKeyDown", "(ILandroid/view/KeyEvent;)Z", 1),
            (SWITCHER, "setFactory", "(Landroid/widget/ViewSwitcher$ViewFactory;)V", 1),
            (SWITCHER, "getCurrentView", "()Landroid/view/View;", 1),
            (SWITCHER, "getNextView", "()Landroid/view/View;", 1),
            ("Landroid/media/ToneGenerator;", "setVolume", "(F)V", 1),
            (DATES, "getDayOfWeekString", "(II)Ljava/lang/String;", 9), (DATES, "getMonthString", "(II)Ljava/lang/String;", 9),
            (DATES, "getAMPMString", "(I)Ljava/lang/String;", 9), (DATES, "isToday", "(J)Z", 9),
            (DATES, "formatDateTime", "(Landroid/content/Context;JI)Ljava/lang/String;", 9),
            (DATES, "formatDateRange", "(Landroid/content/Context;JJI)Ljava/lang/String;", 9),
            (TIME, "normalize", "(Z)J", 1), (TIME, "toMillis", "(Z)J", 1), (TIME, "set", "(J)V", 1), (TIME, "setToNow", "()V", 1),
            (TIME, "before", "(Landroid/text/format/Time;)Z", 1), (TIME, "after", "(Landroid/text/format/Time;)Z", 1),
            (TIME, "parse", "(Ljava/lang/String;)Z", 1), (TIME, "format2445", "()Ljava/lang/String;", 1), (TIME, "switchTimezone", "(Ljava/lang/String;)V", 1),
            ("Landroid/media/AudioManager;", "getParameters", "(Ljava/lang/String;)Ljava/lang/String;", 1),
            ("Landroid/content/SharedPreferences;", "registerOnSharedPreferenceChangeListener", "(Landroid/content/SharedPreferences$OnSharedPreferenceChangeListener;)V", 1),
            ("Landroid/content/SharedPreferences;", "unregisterOnSharedPreferenceChangeListener", "(Landroid/content/SharedPreferences$OnSharedPreferenceChangeListener;)V", 1),
            (RAF, "seek", "(J)V", 1), (RAF, "getFilePointer", "()J", 1), (RAF, "read", "([B)I", 1), (RAF, "read", "([BII)I", 1),
            (RAF, "readFully", "([B)V", 1), (RAF, "readFully", "([BII)V", 1), (RAF, "write", "([B)V", 1), (RAF, "write", "([BII)V", 1),
            ("Landroid/app/Activity;", "getCallingPackage", "()Ljava/lang/String;", 1),
            ("Landroid/app/admin/DevicePolicyManager;", "getAllowCamera", "(Landroid/content/ComponentName;)Z", 1),
            ("Landroid/util/EventLog;", "writeEvent", "(IJ)I", 9),
            ("Landroid/util/EventLog;", "writeEvent", "(ILjava/lang/String;)I", 9),
            ("Landroid/util/EventLog;", "writeEvent", "(I[Ljava/lang/Object;)I", 9),
            ("Landroid/app/StatusBarManager;", "disable", "(I)V", 1),
            ("Landroid/app/StatusBarManager;", "expand", "()V", 1),
            ("Landroid/app/StatusBarManager;", "collapse", "()V", 1),
            ("Landroid/app/SearchManager;", "getSearchablesInGlobalSearch", "()Ljava/util/List;", 1),
            ("Landroid/app/SearchManager;", "getSearchablesForWebSearch", "()Ljava/util/List;", 1),
            ("Landroid/graphics/drawable/BitmapDrawable;", "start", "()V", 1),
            ("Landroid/graphics/drawable/BitmapDrawable;", "stop", "()V", 1),
            ("Landroid/graphics/drawable/BitmapDrawable;", "isRunning", "()Z", 1),
            ("Landroid/app/Activity;", "setContentView", "(I)V", 1),
            ("Landroid/app/Activity;", "setContentView", "(Landroid/view/View;)V", 1),
            ("Landroid/app/Activity;", "setContentView", "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V", 1),
            ("Landroid/app/Activity;", "findViewById", "(I)Landroid/view/View;", 1),
            ("Landroid/app/Activity;", "getParent", "()Landroid/app/Activity;", 1),
            ("Landroid/app/Activity;", "isChild", "()Z", 1),
            ("Landroid/app/Activity;", "moveTaskToBack", "(Z)Z", 1),
            ("Landroid/view/Window;", "getDecorView", "()Landroid/view/View;", 1),
            (LOCAL, "startActivity", "(Ljava/lang/String;Landroid/content/Intent;)Landroid/view/Window;", 1),
            (LOCAL, "destroyActivity", "(Ljava/lang/String;Z)Landroid/view/Window;", 1),
            (LOCAL, "getActivity", "(Ljava/lang/String;)Landroid/app/Activity;", 1),
            (LOCAL, "getCurrentActivity", "()Landroid/app/Activity;", 1),
            (LOCAL, "getCurrentId", "()Ljava/lang/String;", 1),
            ("Landroid/app/ActivityGroup;", "getCurrentActivity", "()Landroid/app/Activity;", 1),
        ] {
            self.mini_add(class, name, sig, flags);
        }
        // Un drawable animado llega como mapa de bits: se deja arrancar y parar.
        self.dex_interfaces.entry("Landroid/graphics/drawable/BitmapDrawable;".into()).or_default().push("Landroid/graphics/drawable/Animatable;".into());
        self.mini_identity();
        // Hashtable guarda lo mismo que HashMap: le valen sus métodos.
        let extra: Vec<MethodInfo> = self.classes.get("Ljava/util/HashMap;").map(|c| c.methods.clone()).unwrap_or_default();
        if let Some(t) = self.classes.get_mut("Ljava/util/Hashtable;") {
            for m in extra { if m.name != "<init>" && !t.methods.iter().any(|o| o.name == m.name && o.signature == m.signature) { t.methods.push(m); } }
        }
        self.method_cache.borrow_mut().clear();
    }

    /// La actividad que contiene a esta, si vive dentro de otra.
    pub(crate) fn mini_outer(&self, act: u32) -> u32 {
        if self.activity_stack.iter().any(|r| r.handle == act) { return 0; }
        self.obj_field(act, ACTIVITY, "mini:parent", ACTIVITY)
    }

    /// De qué actividad es lo tocado: la de dentro si la vista cuelga de ella.
    pub(crate) fn mini_owner(&self, path: &[u32]) -> Option<u32> {
        if !self.mini.on { return None; }
        path.iter().rev().map(|v| self.obj_field(*v, VIEW, "mini:owner", ACTIVITY)).find(|a| *a != 0)
    }

    /// `Activity.finishFromChild`: si la app no dice otra cosa, se cierra entera.
    pub(crate) fn mini_finish_outer(&mut self, outer: u32, child: u32) -> Result<(), VmError> {
        const SIG: &str = "(Landroid/app/Activity;)V";
        let class = self.object_class(outer).unwrap_or(ACTIVITY).to_string();
        let asks = self.find_method_declaring(&class, "finishFromChild", SIG).is_some_and(|(at, _)| at != ACTIVITY);
        if asks { self.call_instance(outer, "finishFromChild", SIG, &[outer, child])?; } else { self.call_instance(outer, "finish", "()V", &[outer])?; }
        Ok(())
    }

    /// Un `wait` sobre una vista de OpenGL que tiene un fotograma pedido.
    pub(crate) fn mini_gl_answer(&mut self, view: u32) -> bool {
        const GL: &str = "Landroid/opengl/GLSurfaceView;";
        if !self.mini.on || self.on_worker() || self.mini.in_gl || !self.mini_is(view, GL) || self.obj_field(view, GL, "gl:requestRender", "I") == 0 { return false; }
        self.mini.in_gl = true;
        self.dispatch_gl_frames(0, 0);
        self.mini.in_gl = false;
        // Sin pintar (en pausa o sin sitio aún) no hay respuesta que dar.
        self.obj_field(view, GL, "gl:requestRender", "I") == 0
    }

    /// `LocalActivityManager.startActivity`: la actividad de una pestaña vive
    /// dentro de otra. Se crea aparte y su contenido queda como una vista más.
    fn mini_local_start(&mut self, manager: u32, id: &str, intent: u32) -> Result<u32, VmError> {
        let (act_key, win_key) = (format!("mini:act:{id}"), format!("mini:win:{id}"));
        let name = self.alloc_string(id);
        self.set_obj_field(manager, LOCAL, "mini:current", STR, name);
        let open = self.obj_field(manager, LOCAL, &win_key, WINDOW);
        if open != 0 { return Ok(open); }
        let Some((package, class)) = self.resolve_intent_activity(intent) else {
            return Err(VmError::Throw("Landroid/content/ActivityNotFoundException;".into(), "Unable to find explicit activity class".into()));
        };
        let parent = self.activity_stack.last().map_or(0, |r| r.handle);
        // La de fuera sigue viva mientras: la de dentro busca vistas en ella.
        let outer = self.content_view.take().map(|t| { let h = t.handle; self.detached_views.push(t); h }).unwrap_or(0);
        if outer != 0 { self.set_obj_field(parent, ACTIVITY, "mini:root", VIEW, outer); }
        let saved = (None::<ViewNode>, std::mem::take(&mut self.window_title), std::mem::take(&mut self.window_object));
        let depth = self.activity_stack.len();
        let made = self.as_package(&package, |vm| {
            let app = vm.ensure_application(&package)?;
            let act = vm.alloc_object(&vm.class_in_app(&package, &class))?;
            vm.set_obj_field(manager, LOCAL, &act_key, ACTIVITY, act);
            vm.set_obj_field(act, ACTIVITY, "mini:parent", ACTIVITY, parent);
            vm.call_instance(act, "<init>", "()V", &[act])?;
            let record = ActivityStackRecord {
                handle: act, package: package.clone(), descriptor: class.clone(), content_view: None, window: [0; 3], window_title: String::new(),
                resources: None, request_code: -1, result_code: 0, result_data: 0, finishing: false, task: 0, night: false,
            };
            vm.activity_stack.push(record);
            let run = (|| {
                vm.call_instance(act, "attachBaseContext", "(Landroid/content/Context;)V", &[act, app])?;
                vm.call_instance(act, "setIntent", "(Landroid/content/Intent;)V", &[act, intent])?;
                for step in ["onCreate", "onStart", "onResume"] { vm.perform_activity_lifecycle(act, step, 0)?; }
                Ok(act)
            })();
            vm.activity_stack.truncate(depth);
            run
        });
        self.activity_stack.truncate(depth);
        let tree = self.content_view.take();
        (self.content_view, self.window_title, self.window_object) = saved;
        if outer != 0 { self.content_view = self.take_detached_tree(outer); self.set_obj_field(parent, ACTIVITY, "mini:root", VIEW, 0); }
        let act = match made {
            Ok(a) => a,
            Err(e) => { self.set_obj_field(manager, LOCAL, &act_key, ACTIVITY, 0); return Err(e); }
        };
        let mut tree = match tree { Some(t) => t, None => {
            let mut t = ViewNode::new("Landroid/widget/FrameLayout;");
            t.handle = self.alloc_object("Landroid/widget/FrameLayout;")?;
            t
        } };
        (tree.layout_width, tree.layout_height) = (gui::MATCH_PARENT, gui::MATCH_PARENT);
        let decor = tree.handle;
        self.detached_views.push(tree);
        self.set_obj_field(act, ACTIVITY, "mini:decor", VIEW, decor);
        self.set_obj_field(decor, VIEW, "mini:owner", ACTIVITY, act);
        let window = self.alloc_object(WINDOW)?;
        self.set_obj_field(window, WINDOW, "mini:decor", VIEW, decor);
        self.set_obj_field(manager, LOCAL, &win_key, WINDOW, window);
        self.log_framework(format!("actividad {class} abierta dentro de otra ({id})"));
        Ok(window)
    }

    /// `ITelephony` sin otro proceso detrás: cada método lo atiende el motor.
    fn mini_phone_service(&mut self) {
        let all: Vec<(String, String)> = self.classes.get(PHONE_PROXY).map(|c| c.methods.iter().filter(|m| m.access_flags & 8 == 0 && m.name != "<init>" && m.name != "asBinder").map(|m| (m.name.to_string(), m.signature.to_string())).collect()).unwrap_or_default();
        for (name, sig) in all { self.mini_add(PHONE_PROXY, &name, &sig, 1); }
        self.mini_add(PHONE, "asInterface", "(Landroid/os/IBinder;)Lcom/android/internal/telephony/ITelephony;", 9);
    }

    pub(crate) fn mini_add(&mut self, class: &str, name: &str, sig: &str, flags: u32) {
        let Some(info) = self.classes.get_mut(class) else {
            eprintln!("mini: falta la clase {class}");
            return;
        };
        let new = method(name, sig, flags);
        match info.methods.iter_mut().find(|m| m.name == name && m.signature == sig) {
            Some(m) => *m = new,
            None => info.methods.push(new),
        }
        if name == "getDelayForView" {
            info.instance_fields.push(FieldInfo { name: "mAnimation".into(), type_desc: ANIM.into(), access_flags: 4 });
        }
    }

    pub(crate) fn native_mini_fn(&mut self, declaring: &str, args: &[u32], sig: &str, name: &str, pc: usize) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let me = a(0);
        let void = Ok(Outcome::ReturnVoid);
        let int = |v: i32| Ok(Outcome::ReturnInt(v));
        if declaring == URI && name == "writeToParcel" {
            self.call_instance(a(1), "writeInt", "(I)V", &[a(1), 1])?;
            let text = match self.call_instance(me, "toString", "()Ljava/lang/String;", &[me])? { Outcome::ReturnObject(h) => h, _ => 0 };
            self.call_instance(a(1), "writeString", "(Ljava/lang/String;)V", &[a(1), text])?;
            return void;
        }
        if declaring == "Landroid/net/Uri$StringUri;" && name == "readFrom" {
            let Outcome::ReturnObject(text) = self.call_instance(me, "readString", "()Ljava/lang/String;", &[me])? else { return Ok(Outcome::ReturnObject(0)) };
            return self.call_static_sig(URI, "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[text]);
        }
        if declaring == "Landroid/net/wifi/WifiManager;" || declaring == "Landroid/net/NetworkInfo;" { return self.mini_wifi_call(declaring, args, name); }
        if declaring == ROWS && name == "<init>" {
            // Con el texto en una vista concreta: el motor ya da con ella.
            let kept: Vec<u32> = args.iter().enumerate().filter(|(i, _)| *i != 3).map(|(_, v)| *v).collect();
            return self.native_android_framework_fn(ROWS, &kept, &sig.replacen(";II", ";I", 1), name, pc);
        }
        if declaring == mini_sensors::LISTENER || declaring == mini_sensors::MANAGER { return self.mini_sensor_call(declaring, args, name); }
        if declaring == gles2::GLES20 { return self.gles2_call(args, sig, name); }
        if mini_live::ours(declaring) { return self.live_call(args, name); }
        if mini_widgets::ours(declaring, name, sig) { return self.mini_widgets_call(args, name); }
        if mini_livepick::ours(declaring) { return self.livepick_call(declaring, args, name); }
        if mini_egl::ours(declaring) { return self.mini_egl_call(declaring, args, name); }
        if declaring == mini_sounds::POOL { return self.mini_sounds_call(args, sig, name); }
        if mini_tasks::ours(declaring, name) { return self.mini_tasks_call(args, name); }
        if [mini_movie::PLAYER, mini_movie::BUTTONS, mini_movie::THUMBS, mini_movie::THUMB_UTILS].contains(&declaring) { return self.mini_movie_call(declaring, args, sig, name, pc); }
        if bc_fast::ours(declaring) { return self.bc_call(declaring, args, sig, name); }
        if declaring == mini_recorder::RECORDER { return self.mini_recorder_call(args, sig, name); }
        if declaring.starts_with(mini_camera::APP) { return self.mini_camera_wrapped(args, sig, name); }
        if mini_camera::ours(declaring) { return self.mini_camera_call(declaring, args, name); }
        if declaring == PHONE || declaring == PHONE_PROXY {
            // `ITelephony`: lo que se sabe de la llamada; lo demás, vacío.
            let call = crate::phone::call().is_some();
            return match (name, sig.rsplit(')').next().unwrap_or("V")) {
                ("asInterface", _) => self.alloc_object(PHONE_PROXY).map(Outcome::ReturnObject),
                ("isIdle", _) => int(!call as i32),
                ("isOffhook", _) => int(call as i32),
                (_, "V") => void,
                (_, r) if r.starts_with(['L', '[']) => Ok(Outcome::ReturnObject(0)),
                _ => int(0),
            };
        }
        if mini_bars::ours(declaring) { return if name == "asInterface" { self.mini_service(declaring) } else { self.mini_bars_call(args, name) }; }
        if declaring == "Landroid/app/Dialog;" || declaring == WINDOW && mini_dialog::METHODS.iter().any(|m| m.0 == WINDOW && m.1 == name) { return self.mini_dialog_call(declaring, args, sig, name, pc); }
        if declaring == "Landroid/media/MediaFile;" { return int(0); }
        if declaring == RESOLVER && name == "openFileDescriptor" {
            let uri = self.string_value(self.obj_field(a(1), "Landroid/net/Uri;", "mUri", STR)).unwrap_or("").to_string();
            let write = self.string_value(a(2)).is_some_and(|m| m.contains('w'));
            let path = match self.photo_path(&uri, write) { Some(p) => p?, None => self.host_path_for(uri.strip_prefix("file://").unwrap_or(&uri)) };
            let file = std::fs::OpenOptions::new().read(true).write(write).open(&path).map_err(|e| VmError::FileNotFound(format!("{uri}: {e}")))?;
            let fd = self.alloc_object("Ljava/io/FileDescriptor;")?;
            self.set_obj_field(fd, "Ljava/io/FileDescriptor;", "descriptor", "I", std::os::fd::AsRawFd::as_raw_fd(&file) as u32);
            self.raf_files.insert(fd, file);
            self.local_roots.push(fd);
            let pfd = self.alloc_object("Landroid/os/ParcelFileDescriptor;")?;
            self.local_roots.push(pfd);
            let made = self.call_instance(pfd, "<init>", "(Ljava/io/FileDescriptor;)V", &[pfd, fd]);
            let n = self.local_roots.len(); self.local_roots.truncate(n - 2);
            return made.map(|_| Outcome::ReturnObject(pfd));
        }
        if declaring == RESOLVER {
            // Las fotos y los vídeos los lleva el motor.
            if matches!(name, "insert" | "update" | "delete") {
                let (values, sel, given) = if name == "delete" { (0, a(2), a(3)) } else { (a(2), a(3), a(4)) };
                if let Some(r) = self.photos_change(name, a(1), values, sel, given) { return r; }
            }
            return match self.mini_provider(a(1))? {
                Some((package, h)) => {
                    let full: Vec<u32> = std::iter::once(h).chain(args[1..].iter().copied()).collect();
                    let r = self.as_package(&package, |vm| vm.call_instance(h, name, sig, &full))?;
                    if let (Outcome::ReturnObject(c @ 1..), "query") = (&r, name) { self.mini_keep_query(*c, args); }
                    Ok(r)
                }
                None => self.native_android_framework_fn(declaring, args, sig, name, pc),
            };
        }
        match name {
            "createFromFile" => {
                // Las fuentes del sistema van dentro del motor.
                let path = self.string_value(me).unwrap_or("").to_string();
                if !path.starts_with("/system/fonts/") { return self.native_android_framework_fn(declaring, args, sig, name, pc); }
                self.call_static_sig("Landroid/graphics/Typeface;", "create", "(Ljava/lang/String;I)Landroid/graphics/Typeface;", &[0, path.contains("Bold") as u32])
            }
            "draw" if self.mini.painting => { self.mini_body(a(1), me)?; void }
            "onDraw" if self.mini.painting => { self.mini_content(a(1), me); void }
            "dispatchDraw" if self.mini.painting => { self.mini_children(a(1), me)?; void }
            "drawChild" if self.mini.painting => Ok(Outcome::ReturnInt(self.mini_child(a(1), me, a(2))? as i32)),
            "onTouchEvent" if self.mini_home_on_top() => int(self.mini_view_touch(me, a(1))? as i32),
            "setOnLongClickListener" => {
                self.set_obj_field(me, VIEW, "mini:onLongClick", LONG_LISTENER, a(1));
                void
            }
            // Compartir la conexión: aquí no se puede, y ninguna interfaz vale.
            "getTetherableIfaces" | "getTetheredIfaces" | "getTetheringErroredIfaces" | "getTetherableUsbRegexs" | "getTetherableWifiRegexs" => self.alloc_array("[Ljava/lang/String;", 0).map(Outcome::ReturnObject),
            "isTetheringSupported" => int(0),
            "performLongClick" => {
                let l = self.obj_field(me, VIEW, "mini:onLongClick", LONG_LISTENER);
                if l == 0 { return int(0); }
                self.call_instance(l, "onLongClick", "(Landroid/view/View;)Z", &[l, me])
            }
            "<init>" if declaring == INTENT => {
                self.call_instance(me, "<init>", "(Landroid/content/Context;Ljava/lang/Class;)V", &[me, a(3), a(4)])?;
                self.call_instance(me, "setAction", "(Ljava/lang/String;)Landroid/content/Intent;", &[me, a(1)])?;
                if a(2) != 0 { self.call_instance(me, "setData", "(Landroid/net/Uri;)Landroid/content/Intent;", &[me, a(2)])?; }
                void
            }
            "obtain" | "obtainNoHistory" if declaring == EVENT => {
                let e = self.alloc_object(EVENT)?;
                if sig.starts_with("(J") {
                    for (f, t, v) in [("mAction", "I", a(4)), ("mX", "F", a(5)), ("mY", "F", a(6))] { self.set_obj_field(e, EVENT, f, t, v); }
                } else {
                    if me == 0 { return Err(VmError::NullPointer { pc }); }
                    let fields = self.object(me).map(|o| o.fields.clone()).unwrap_or_default();
                    if let Some(o) = (e as usize).checked_sub(1).and_then(|i| self.heap.get_mut(i)) { o.fields = fields; }
                }
                Ok(Outcome::ReturnObject(e))
            }
            "writeBoolean" | "writeByte" | "writeChar" | "writeFloat" | "writeDouble" | "writeBytes" | "writeChars" if declaring == DATA_OUT => {
                match name {
                    "writeBoolean" | "writeByte" => { self.call_instance(me, "write", "(I)V", &[me, a(1) & 0xff])?; }
                    "writeChar" => { self.call_instance(me, "writeShort", "(I)V", &[me, a(1)])?; }
                    "writeFloat" => { self.call_instance(me, "writeInt", "(I)V", &[me, a(1)])?; }
                    "writeDouble" => { self.call_instance(me, "writeLong", "(J)V", &[me, a(1), a(2)])?; }
                    _ => for u in self.string_value(a(1)).unwrap_or("").encode_utf16().collect::<Vec<_>>() {
                        if name == "writeChars" { self.call_instance(me, "writeShort", "(I)V", &[me, u.into()])?; } else { self.call_instance(me, "write", "(I)V", &[me, u32::from(u) & 0xff])?; }
                    },
                }
                void
            }
            "setResource" | "setBitmap" | "setStream" | "clear" if declaring == WALL => {
                const FACTORY: &str = "Landroid/graphics/BitmapFactory;";
                let made = match name {
                    "clear" => Outcome::ReturnObject(0),
                    "setBitmap" => Outcome::ReturnObject(a(1)),
                    "setStream" => self.call_static_sig(FACTORY, "decodeStream", "(Ljava/io/InputStream;)Landroid/graphics/Bitmap;", &[a(1)])?,
                    _ => {
                        let top = self.top_activity();
                        let Outcome::ReturnObject(res) = self.call_instance(top, "getResources", "()Landroid/content/res/Resources;", &[top])? else { return void };
                        self.call_static_sig(FACTORY, "decodeResource", "(Landroid/content/res/Resources;I)Landroid/graphics/Bitmap;", &[res, a(1)])?
                    }
                };
                let img = match made { Outcome::ReturnObject(h) => self.bitmaps.get(&h).cloned(), _ => None };
                if img.is_none() && name != "clear" { return Err(VmError::Throw("Ljava/io/IOException;".into(), "wallpaper".into())); }
                self.mini_set_wallpaper(img);
                void
            }
            "getAnnotation" => Ok(Outcome::ReturnObject(0)),
            "isAnnotationPresent" => int(0),
            // Las listas crecen solas.
            "ensureCapacity" => void,
            // Todos los efectos del teléfono son el mismo sonido (AudioService.SOUND_EFFECT_FILES).
            "playSoundEffect" => { if declaring == AUDIO { self.touch_sound() } else { self.view_touch_sound(me) } void }
            "setSoundEffectsEnabled" => { self.set_obj_field(me, VIEW, "mini:mute", "Z", u32::from(a(1) == 0)); void }
            "isSoundEffectsEnabled" => int(i32::from(self.obj_field(me, VIEW, "mini:mute", "Z") == 0)),
            "requestDisallowInterceptTouchEvent" => { self.mini.disallow = a(1) != 0; void }
            "getDrawingCache" => {
                let img = if self.mini_home_on_top() { self.mini_snapshot(me) } else { None };
                Ok(Outcome::ReturnObject(match img { Some(i) => self.make_bitmap(i)?, None => 0 }))
            }
            "setLayoutAnimation" => {
                self.set_obj_field(me, VIEW, "mini:controller", CONTROLLER, a(1));
                self.set_obj_field(me, VIEW, "mini:controllerState", "I", (a(1) != 0) as u32);
                self.force_render = true;
                void
            }
            "setLayoutAnimationListener" => { self.set_obj_field(me, VIEW, "mini:controllerListener", ANIM_LISTENER, a(1)); void }
            "startLayoutAnimation" | "scheduleLayoutAnimation" => {
                let has = self.obj_field(me, VIEW, "mini:controller", CONTROLLER) != 0;
                self.set_obj_field(me, VIEW, "mini:controllerState", "I", has as u32);
                self.force_render = true;
                void
            }
            "scrollTo" | "scrollBy" => {
                let r = self.native_android_framework_fn(declaring, args, sig, name, pc)?;
                // La app lee mScrollX y mScrollY directamente.
                if let Some((x, y)) = self.find_view_node_mut(me).map(|n| (n.scroll_x, n.scroll_y)) {
                    self.set_obj_field(me, VIEW, "mScrollX", "I", x as u32);
                    self.set_obj_field(me, VIEW, "mScrollY", "I", y as u32);
                }
                Ok(r)
            }
            // Los observadores de la app también se enteran, no solo las listas.
            "registerDataSetObserver" | "unregisterDataSetObserver" => {
                let slot = |i: usize| format!("mini:observer{i}");
                let kept: Vec<u32> = (0..OBSERVERS).map(|i| self.obj_field(me, ADAPTER, &slot(i), OBSERVER)).filter(|o| *o != 0 && *o != a(1)).collect();
                let all = kept.into_iter().chain((name == "registerDataSetObserver").then(|| a(1))).chain(std::iter::repeat(0));
                for (i, o) in all.take(OBSERVERS).enumerate() { self.set_obj_field(me, ADAPTER, &slot(i), OBSERVER, o); }
                void
            }
            "notifyDataSetChanged" => {
                let r = self.native_android_framework_fn(declaring, args, sig, name, pc);
                for i in 0..OBSERVERS {
                    let o = self.obj_field(me, ADAPTER, &format!("mini:observer{i}"), OBSERVER);
                    if o != 0 { self.call_instance(o, "onChanged", "()V", &[o])?; }
                }
                r
            }
            "equals" | "hashCode" if declaring == COMPONENT => {
                let text = |vm: &Vm, h: u32| ["mPackage", "mClass"].map(|f| vm.string_value(vm.obj_field(h, COMPONENT, f, STR)).unwrap_or("").to_string());
                let mine = text(self, me);
                if name == "hashCode" { return int(mine.concat().bytes().fold(0i32, |h, b| h.wrapping_mul(31).wrapping_add(b as i32))); }
                int((a(1) != 0 && self.object_class(a(1)) == Some(COMPONENT) && text(self, a(1)) == mine) as i32)
            }
            "loadLabel" | "loadIcon" => {
                let own = self.mini_face(me).cloned().unwrap_or_default();
                match own {
                    (Some(label), _) if name == "loadLabel" => Ok(Outcome::ReturnObject(self.alloc_string(&label))),
                    (_, Some(icon)) if name == "loadIcon" => Ok(Outcome::ReturnObject(self.make_bitmap_drawable(icon)?)),
                    _ => self.native_android_framework_fn(declaring, args, sig, name, pc),
                }
            }
            "getActivityIcon" => {
                let text = ["mPackage", "mClass"].map(|f| self.string_value(self.obj_field(a(1), COMPONENT, f, STR)).unwrap_or("").to_string());
                match self.mini.faces.get(&text.into()).and_then(|f| f.1.clone()) {
                    Some(icon) => Ok(Outcome::ReturnObject(self.make_bitmap_drawable(icon)?)),
                    None => self.native_android_framework_fn(declaring, args, sig, name, pc),
                }
            }
            "invalidate" | "postInvalidate" | "postInvalidateDelayed" | "invalidateDrawable" => {
                self.mini.stale = true;
                // Pedido durante un fotograma, vale para el siguiente.
                if self.mini_home_on_top() { self.next_frame = true; self.force_render = true; }
                self.native_android_framework_fn(declaring, args, sig, name, pc)
            }
            "setIcon" => {
                let (kind, field) = if sig.starts_with("(I)") { ("I", "mini:iconRes") } else { (DRAWABLE, "mini:icon") };
                self.set_obj_field(me, MENU_ITEM, field, kind, a(1));
                Ok(Outcome::ReturnObject(me))
            }
            "getNetworkOperator" | "getSimOperator" | "getNetworkCountryIso" | "getSimCountryIso" | "getSimOperatorName" =>
                Ok(Outcome::ReturnObject(self.alloc_string(""))),
            "setDefaultValues" => self.call_static_sig("Landroid/preference/PreferenceManager;", "setDefaultValues", "(Landroid/content/Context;IZ)V", &[a(0), a(3), a(4)]),
            "obtain" => {
                let r = self.call_static_sig(MESSAGE, "obtain", "(Landroid/os/Handler;I)Landroid/os/Message;", &[a(0), a(1)])?;
                if let Outcome::ReturnObject(m @ 1..) = r {
                    self.set_obj_field(m, MESSAGE, "arg1", "I", a(2));
                    self.set_obj_field(m, MESSAGE, "arg2", "I", a(3));
                }
                Ok(r)
            }
            "getString" => {
                let r = self.native_android_framework_fn(declaring, args, sig, name, pc)?;
                // TouchWiz guarda el sitio de las miniaturas en píxeles de 240x320.
                let px = match r { Outcome::ReturnObject(h) if self.mini_home_on_top() => self.string_value(h).and_then(|s| s.parse::<i32>().ok()).filter(|v| *v > MAX_CELL), _ => None };
                Ok(match px { Some(v) => Outcome::ReturnObject(self.alloc_string(&(v * self.display_width / 240).to_string())), None => r })
            }
            "startActivity" if declaring == LOCAL => {
                let id = self.string_value(a(1)).unwrap_or("").to_string();
                Ok(Outcome::ReturnObject(self.mini_local_start(me, &id, a(2))?))
            }
            "getActivity" | "getCurrentActivity" | "getCurrentId" | "destroyActivity" if matches!(declaring, LOCAL | "Landroid/app/ActivityGroup;") => {
                let manager = if declaring == LOCAL { me } else { self.obj_field(me, "Landroid/app/ActivityGroup;", "mLocalActivityManager", LOCAL) };
                let current = self.obj_field(manager, LOCAL, "mini:current", STR);
                if name == "getCurrentId" { return Ok(Outcome::ReturnObject(current)); }
                let id = self.string_value(if name == "getCurrentActivity" { current } else { a(1) }).unwrap_or("").to_string();
                let act = self.obj_field(manager, LOCAL, &format!("mini:act:{id}"), ACTIVITY);
                if name != "destroyActivity" { return Ok(Outcome::ReturnObject(act)); }
                let window = self.obj_field(manager, LOCAL, &format!("mini:win:{id}"), WINDOW);
                if act != 0 { self.perform_activity_lifecycle(act, "onDestroy", 0)?; }
                self.set_obj_field(manager, LOCAL, &format!("mini:act:{id}"), ACTIVITY, 0);
                self.set_obj_field(manager, LOCAL, &format!("mini:win:{id}"), WINDOW, 0);
                Ok(Outcome::ReturnObject(window))
            }
            "getDecorView" => {
                let own = self.obj_field(me, WINDOW, "mini:decor", VIEW);
                // Hay apps que cuelgan sus vistas de la ventana sin setContentView.
                if own == 0 && self.content_view.is_none() {
                    const FRAME: &str = "Landroid/widget/FrameLayout;";
                    let mut root = ViewNode::new(FRAME);
                    root.handle = self.alloc_object(FRAME)?;
                    root.id = 0x0102_0002;
                    (root.layout_width, root.layout_height) = (gui::MATCH_PARENT, gui::MATCH_PARENT);
                    let h = root.handle;
                    self.set_obj_field(h, VIEW, "mId", "I", 0x0102_0002);
                    self.content_view = Some(root);
                    return Ok(Outcome::ReturnObject(h));
                }
                if own != 0 { Ok(Outcome::ReturnObject(own)) } else { self.native_android_framework_fn(declaring, args, sig, name, pc) }
            }
            // La app se aparta sin cerrarse y queda a la vista lo que tenía debajo.
            "moveTaskToBack" => {
                let moved = self.activity_stack.len() > 1;
                if moved { self.park_above(1); self.force_render = true; }
                int(moved as i32)
            }
            "getParent" if declaring == ACTIVITY => Ok(Outcome::ReturnObject(self.obj_field(me, ACTIVITY, "mini:parent", ACTIVITY))),
            "isChild" => int((self.obj_field(me, ACTIVITY, "mini:parent", ACTIVITY) != 0) as i32),
            "findViewById" => {
                let own = self.obj_field(me, ACTIVITY, "mini:decor", VIEW);
                if own != 0 { return self.call_instance(own, "findViewById", sig, &[own, a(1)]); }
                self.native_android_framework_fn(declaring, args, sig, name, pc)
            }
            "setContentView" => {
                let r = self.native_android_framework_fn(declaring, args, sig, name, pc)?;
                if self.mini_own(me, "onContentChanged", "()V") { self.call_instance(me, "onContentChanged", "()V", &[me])?; }
                Ok(r)
            }
            "expand" | "collapse" => { self.set_shade_open(name == "expand"); void }
            "getSearchablesInGlobalSearch" | "getSearchablesForWebSearch" => {
                let l = self.alloc_object("Ljava/util/ArrayList;")?;
                self.call_instance(l, "<init>", "()V", &[l])?;
                Ok(Outcome::ReturnObject(l))
            }
            // Matrices de OpenGL ES 1, por columnas.
            "multiplyMM" | "multiplyMV" => {
                let get = |vm: &Vm, h: u32, at: u32, i: usize| vm.array_get_at(h, at as usize + i).map(|v| f32::from_bits(v as u32));
                let columns = if name == "multiplyMM" { 4 } else { 1 };
                let mut out = [0f32; 16];
                for c in 0..columns { for r in 0..4 { for k in 0..4 {
                    out[c * 4 + r] += get(self, a(2), a(3), k * 4 + r)? * get(self, a(4), a(5), c * 4 + k)?;
                } } }
                for (i, v) in out[..columns * 4].iter().enumerate() { self.array_set_at(a(0), a(1) as usize + i, v.to_bits() as u64)?; }
                void
            }
            // Sin ese atributo, null: una lista no debe creerse que trae filas.
            "getTextArray" => match self.call_instance(me, "hasValue", "(I)Z", &[me, a(1)])? {
                Outcome::ReturnInt(v) if v != 0 => {
                    // El hueco guarda qué lista de los recursos es.
                    let list = self.obj_field(me, "Landroid/content/res/TypedArray;", &format!("typedarray:value:{}", a(1)), "I");
                    self.native_android_framework_fn("Landroid/content/res/Resources;", &[0, list], sig, name, pc)
                }
                _ => Ok(Outcome::ReturnObject(0)),
            },
            n if n.starts_with("getAllow") => int(1),
            "seek" | "getFilePointer" | "read" | "readFully" | "write" if declaring == RAF => {
                use crate::object::ObjectKind;
                let bytes = a(1);
                let whole = sig.starts_with("([B)");
                let (from, len) = if name == "seek" || name == "getFilePointer" { (0, 0) } else if whole { (0, self.array_len(bytes).unwrap_or(0)) } else { (a(2) as usize, a(3) as usize) };
                let given: Vec<u8> = if name == "write" { (0..len).map(|i| self.array_get_at(bytes, from + i).unwrap_or(0) as u8).collect() } else { vec![] };
                let Some(ObjectKind::RustRandomAccessFile { path, data, pos }) = self.heap.get_mut((me as usize).wrapping_sub(1)).map(|o| &mut o.kind) else { return Err(VmError::Io("archivo cerrado".into())) };
                match name {
                    "seek" => { *pos = (u64::from(a(1)) | u64::from(a(2)) << 32) as usize; return void; }
                    "getFilePointer" => return Ok(Outcome::ReturnWide(*pos as i64)),
                    "write" => {
                        if data.len() < *pos + len { data.resize(*pos + len, 0); }
                        data[*pos..*pos + len].copy_from_slice(&given);
                        crate::natives::raf_store(path, *pos, &given)?;
                        *pos += len;
                        return void;
                    }
                    _ => {}
                }
                let got: Vec<u8> = data.get(*pos..).unwrap_or(&[]).iter().take(len).copied().collect();
                *pos += got.len();
                if name == "readFully" && got.len() < len { return Err(VmError::Throw("Ljava/io/EOFException;".into(), String::new())); }
                for (i, b) in got.iter().enumerate() { self.array_set_at(bytes, from + i, *b as i8 as i64 as u64)?; }
                if name == "readFully" { void } else { int(if got.is_empty() && len > 0 { -1 } else { got.len() as i32 }) }
            }
            _ if declaring == TIME || declaring == DATES => match self.time_call(declaring, me, args, sig, name) {
                Some(r) => r,
                None => self.mini_default(sig),
            },
            // El volumen de los tonos: el normal.
            "getParameters" => Ok(Outcome::ReturnObject(self.alloc_string("1.0"))),
            // Las teclas escriben en el campo, como con un teclado de verdad.
            "onKeyDown" if declaring == TEXT => {
                if !self.mini_is(me, "Landroid/widget/EditText;") { return int(0); }
                let key = a(1);
                let typed = match key {
                    7..=16 => char::from_digit(key - 7, 10),
                    17 => Some('*'), 18 => Some('#'), 55 => Some(','), 56 => Some('.'), 62 => Some(' '), 81 => Some('+'),
                    29..=54 => char::from_u32('a' as u32 + key - 29),
                    67 => None,
                    _ => return int(0),
                };
                let mut text = self.find_view_node_mut(me).map(|n| n.text.clone()).unwrap_or_default();
                match typed { Some(c) => text.push(c), None => { text.pop(); } }
                let t = self.alloc_string(&text);
                self.call_instance(me, "setText", "(Ljava/lang/CharSequence;)V", &[me, t])?;
                int(1)
            }
            "setFactory" => {
                for _ in 0..2 {
                    if let Outcome::ReturnObject(v @ 1..) = self.call_instance(a(1), "makeView", "()Landroid/view/View;", &[a(1)])? {
                        self.call_instance(me, "addView", "(Landroid/view/View;)V", &[me, v])?;
                    }
                }
                void
            }
            "getCurrentView" | "getNextView" if declaring == SWITCHER => {
                let v = self.find_view_node_mut(me).map_or(0, |n| {
                    let at = n.displayed_child.max(0) as usize;
                    n.children.get(if name == "getCurrentView" { at } else { 1 - at.min(1) }).map_or(0, |c| c.handle)
                });
                Ok(Outcome::ReturnObject(v))
            }
            // En España la semana empieza en lunes (Calendar.MONDAY).
            "getFirstDayOfWeek" => int(2),
            // De momento sin la marca de la opción elegida.
            "getInteger" => self.call_instance(me, "getInt", "(II)I", args),
            "measure" if self.mini_home_on_top() => { self.mini_measure(me, a(1), a(2))?; void }
            "onMeasure" if self.mini_home_on_top() => { self.mini_on_measure(me, a(1), a(2))?; void }
            "layout" if self.mini_home_on_top() => { self.mini_layout(me, [a(1) as i32, a(2) as i32, a(3) as i32, a(4) as i32])?; void }
            "onLayout" if self.mini_home_on_top() => { self.mini_on_layout(me, a(4) as i32 - a(2) as i32, a(5) as i32 - a(3) as i32)?; void }
            "measure" | "onMeasure" | "layout" | "onLayout" | "draw" | "onDraw" | "dispatchDraw" | "drawChild" | "onTouchEvent" =>
                self.native_android_framework_fn(declaring, args, sig, name, pc),
            "<init>" if declaring == CONTROLLER => {
                self.set_obj_field(me, CONTROLLER, "mAnimation", ANIM, a(1));
                let delay = if sig.ends_with("F)V") { a(2) } else { 0.5f32.to_bits() };
                self.set_obj_field(me, CONTROLLER, "mini:delay", "F", delay);
                void
            }
            "setDelay" => { self.set_obj_field(me, CONTROLLER, "mini:delay", "F", a(1)); void }
            "getDelayForView" => {
                let index = self.obj_field(a(1), VIEW, "mini:index", "I") as f32;
                let anim = self.obj_field(me, CONTROLLER, "mAnimation", ANIM);
                let each = f32::from_bits(self.obj_field(me, CONTROLLER, "mini:delay", "F")) * self.mini_long(anim, "getDuration") as f32;
                Ok(Outcome::ReturnWide((index * each) as i64))
            }
            "getLayout" => {
                let l = self.alloc_object(LAYOUT)?;
                self.set_obj_field(l, LAYOUT, "mini:view", VIEW, me);
                Ok(Outcome::ReturnObject(l))
            }
            "getExtendedPaddingTop" => int(self.find_view_node_mut(me).map_or(0, |n| gui::mini::text_top(n))),
            // La fila elegida de una lista; se guarda una más, que cero es ninguna.
            "setItemChecked" => {
                let now = self.obj_field(me, LIST, "mini:chosen", "I");
                let next = if a(2) != 0 { a(1) + 1 } else if now == a(1) + 1 { 0 } else { now };
                self.set_obj_field(me, LIST, "mini:chosen", "I", next);
                self.force_render = true;
                void
            }
            "getCheckedItemPosition" => int(self.obj_field(me, LIST, "mini:chosen", "I") as i32 - 1),
            "isItemChecked" => int((self.obj_field(me, LIST, "mini:chosen", "I") == a(1) + 1) as i32),
            // Los hilos los pone el motor: la fábrica de la app no cambia nada.
            _ if declaring == POOLS => {
                let plain = sig.replace("Ljava/util/concurrent/ThreadFactory;", "");
                self.call_static_sig(POOLS, name, &plain, &args[..args.len() - 1])
            }
            "setPackageName" => { self.set_obj_field(me, PARSED, "packageName", STR, a(1)); void }
            "fromFile" => Ok(self.uri17_call(args, sig, name)?.unwrap_or(Outcome::ReturnObject(0))),
            // Se guarda en los LayoutParams; los lee la colocación.
            "addRule" if declaring == RULES_OF => {
                let class = self.object_class(me).unwrap_or(RULES_OF).to_string();
                let value = if sig == "(I)V" { 1 } else if a(2) as i32 == -1 { 1 } else { a(2) };
                self.set_obj_field(me, &class, &format!("mini:rule{}", a(1)), "I", value);
                self.set_obj_field(me, &class, &format!("mini:ruled{}", a(1)), "Z", 1);
                self.set_obj_field(me, &class, "mini:ruled", "Z", 1);
                self.services.layout_requested = true;
                void
            }
            "requestWindowFeature" => {
                if a(1) == 1 { self.set_obj_field(me, ACTIVITY, "mini:title", "I", NO); }
                int(1)
            }
            // El motor recorta el texto al pintar: para la app cabe siempre.
            "getEllipsisCount" => int(0),
            "getLineCount" | "getLineTop" | "getLineBottom" | "getLineLeft" | "getLineRight" if declaring == LAYOUT => {
                let view = self.obj_field(me, LAYOUT, "mini:view", VIEW);
                if view == 0 { return self.native_android_framework_fn(declaring, args, sig, name, pc); }
                let (lines, width, room, height, centred) = self.find_view_node_mut(view).map_or((0, 0.0, 0, 0, false), |n| gui::mini::text_box(n));
                let line = a(1) as i32;
                let left = if centred { (room as f32 - width).max(0.0) / 2.0 } else { 0.0 };
                int(match name {
                    "getLineCount" => lines,
                    "getLineTop" => line * height,
                    "getLineBottom" => (line + 1) * height,
                    "getLineLeft" => left.to_bits() as i32,
                    _ => (left + width).to_bits() as i32,
                })
            }
            "addContentView" => self.mini_add_content(a(1)),
            "getFastDrawable" | "getDrawable" => {
                let wall = self.mini_wallpaper(self.display_height.max(1) as usize);
                Ok(Outcome::ReturnObject(match wall { Some(w) => self.make_bitmap_drawable((*w).clone())?, None => 0 }))
            }
            "getIWallpaperManager" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/app/IWallpaperManager;")?)),
            "getWallpaperInfo" if declaring == WALL => self.live_info().map(Outcome::ReturnObject),
            "getAttributeBooleanValue" if sig == "(IZ)Z" => {
                let c = self.object_class(me).unwrap_or("").to_string();
                let ev = self.obj_field(me, &c, "xml:index", "I");
                let g = |k: &str| self.obj_field(me, &c, &format!("xml:ev{ev}:attr{}:{k}", a(1)), "I");
                int(if g("datatype") == 0x12 { (g("data") != 0) as i32 } else { a(2) as i32 })
            }
            "getAttributeNameResource" => {
                let c = self.object_class(me).unwrap_or("").to_string();
                let ev = self.obj_field(me, &c, "xml:index", "I");
                int(self.obj_field(me, &c, &format!("xml:ev{ev}:attr{}:resid", a(1)), "I") as i32)
            }
            "sendWallpaperCommand" => { self.live_command(args)?; void }
            "setWallpaperOffsets" => {
                let x = f32::from_bits(a(2)).clamp(0.0, 1.0);
                if x != self.mini.wallpaper { self.mini.wallpaper = x; self.force_render = true; }
                void
            }
            "getContext" => Ok(Outcome::ReturnObject(self.obj_field(me, PROVIDER, "mini:context", CONTEXT))),
            "getIconResource" => {
                const ITEM: &str = "Landroid/content/pm/PackageItemInfo;";
                const APP: &str = "Landroid/content/pm/ApplicationInfo;";
                let own = self.obj_field_loose(me, ITEM, "icon", "I");
                let app = self.obj_field_loose(me, "Landroid/content/pm/ComponentInfo;", "applicationInfo", APP);
                int(if own != 0 || app == 0 { own } else { self.obj_field_loose(app, ITEM, "icon", "I") } as i32)
            }
            "setTables" => { self.set_obj_field(me, BUILDER, "tables", STR, a(1)); void }
            "query" => {
                let table = self.obj_field(me, BUILDER, "tables", STR);
                let db = a(1);
                let mut all = vec![db, table];
                all.extend_from_slice(&args[2..]);
                self.call_instance(db, "query",
                    "(Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;", &all)
            }
            "toURI" => self.call_instance(me, "toUri", "(I)Ljava/lang/String;", &[me, 0]),
            // El borde de marcas de un nine-patch no cuenta.
            "getIntrinsicWidth" | "getIntrinsicHeight" => {
                let edge = |i: &GuiImage| if i.nine_patch { 2 } else { 0 };
                int(self.drawable_image_of(me).map_or(-1, |i| (if name == "getIntrinsicWidth" { i.width } else { i.height }) as i32 - edge(&i)))
            }
            "copyBounds" => {
                let r = self.alloc_object(RECT)?;
                for (to, from) in [("left", "boundsLeft"), ("top", "boundsTop"), ("right", "boundsRight"), ("bottom", "boundsBottom")] {
                    let v = self.obj_field(me, DRAWABLE, from, "I");
                    self.set_obj_field(r, RECT, to, "I", v);
                }
                Ok(Outcome::ReturnObject(r))
            }
            "getGlobalVisibleRect" => {
                let Some(b) = self.find_view_node_mut(me).map(|n| n.bounds) else { return int(0) };
                self.mini_rect(a(1), (b.0, b.1, b.0 + b.2, b.1 + b.3));
                int((b.2 > 0 && b.3 > 0) as i32)
            }
            "offsetDescendantRectToMyCoords" => {
                let at = |vm: &mut Vm, h| vm.find_view_node_mut(h).map_or((0, 0), |n| (n.bounds.0, n.bounds.1));
                let (p, c) = (at(self, me), at(self, a(1)));
                let get = |vm: &Vm, f| vm.obj_field(a(2), RECT, f, "I") as i32;
                let (dx, dy) = (c.0 - p.0, c.1 - p.1);
                let r = (get(self, "left") + dx, get(self, "top") + dy, get(self, "right") + dx, get(self, "bottom") + dy);
                self.mini_rect(a(2), r);
                void
            }
            "inflate" => {
                let service = self.alloc_string("layout_inflater");
                let Outcome::ReturnObject(li) = self.call_instance(a(0), "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[a(0), service])? else { return Ok(Outcome::ReturnObject(0)) };
                self.call_instance(li, "inflate", "(ILandroid/view/ViewGroup;)Landroid/view/View;", &[li, a(1), a(2)])
            }
            "getImageMatrix" => {
                let m = self.obj_field(me, VIEW, "mini:matrix", MATRIX);
                if m != 0 { return Ok(Outcome::ReturnObject(m)); }
                let m = self.alloc_object(MATRIX)?;
                self.call_instance(m, "<init>", "()V", &[m])?;
                Ok(Outcome::ReturnObject(m))
            }
            "setImageMatrix" => { self.set_obj_field(me, VIEW, "mini:matrix", MATRIX, a(1)); void }
            "getScaleType" => {
                const TYPE: &str = "Landroid/widget/ImageView$ScaleType;";
                let kind = self.find_view_node_mut(me).map_or(3, |n| n.scale_type);
                let name = ["MATRIX", "FIT_XY", "FIT_START", "FIT_CENTER", "FIT_END", "CENTER", "CENTER_CROP", "CENTER_INSIDE"].get(kind as usize).unwrap_or(&"FIT_CENTER");
                Ok(Outcome::ReturnObject(self.statics.get(&(TYPE.into(), (*name).into(), TYPE.into())).copied().unwrap_or(0)))
            }
            "newInstance" => Ok(Outcome::ReturnObject(self.alloc_object("Ljavax/xml/parsers/DocumentBuilderFactory;")?)),
            "newDocumentBuilder" => Ok(Outcome::ReturnObject(self.alloc_object("Ljavax/xml/parsers/DocumentBuilder;")?)),
            // La personalización del operador (/system/csc) no existe aquí.
            "parse" => Err(VmError::Throw("Ljava/io/FileNotFoundException;".into(), "/system/csc".into())),
            "onSaveInstanceState" => Ok(Outcome::ReturnObject(self.alloc_object("Landroid/view/AbsSavedState;")?)),
            "isInTouchMode" | "requestFocus" | "hasWindowFocus" | "getWindowAttachCount" | "setFrame" => int(1),
            _ => match sig.rsplit(')').next() {
                Some("V") => void,
                Some("I" | "Z") => int(0),
                Some("J") => Ok(Outcome::ReturnWide(0)),
                _ => Ok(Outcome::ReturnObject(0)),
            },
        }
    }

    /// Icono de una entrada del menú de opciones.
    pub(crate) fn mini_menu_icon(&mut self, item: u32) -> Option<GuiImage> {
        if !self.mini.on { return None; }
        let own = self.obj_field(item, MENU_ITEM, "mini:icon", DRAWABLE);
        if own != 0 { return self.drawable_image_of(own); }
        let id = self.obj_field(item, MENU_ITEM, "mini:iconRes", "I");
        if id >> 24 == 1 { return gui::framework_art(id).map(|i| (*i).clone()); }
        if id == 0 { return None; }
        let me = self.activity_stack.last()?.handle;
        let Ok(Outcome::ReturnObject(res @ 1..)) = self.call_instance(me, "getResources", "()Landroid/content/res/Resources;", &[me]) else { return None };
        let Ok(Outcome::ReturnObject(d)) = self.call_instance(res, "getDrawable", "(I)Landroid/graphics/drawable/Drawable;", &[res, id]) else { return None };
        self.drawable_image_of(d)
    }

    /// Respuesta vacía según lo que devuelve el método.
    pub(crate) fn mini_default(&mut self, sig: &str) -> Result<Outcome, VmError> {
        Ok(match sig.rsplit(')').next().unwrap_or("V") {
            "V" => Outcome::ReturnVoid,
            "J" | "D" => Outcome::ReturnWide(0),
            "Ljava/util/List;" | "Ljava/util/ArrayList;" | "Ljava/util/Collection;" => {
                let l = self.alloc_object("Ljava/util/ArrayList;")?;
                self.call_instance(l, "<init>", "()V", &[l])?;
                Outcome::ReturnObject(l)
            }
            r if r.starts_with(['L', '[']) => Outcome::ReturnObject(0),
            _ => Outcome::ReturnInt(0),
        })
    }

    fn mini_rect(&mut self, r: u32, v: (i32, i32, i32, i32)) {
        for (f, v) in [("left", v.0), ("top", v.1), ("right", v.2), ("bottom", v.3)] { self.set_obj_field(r, RECT, f, "I", v as u32); }
    }

    fn mini_long(&mut self, h: u32, name: &str) -> i64 {
        if h == 0 { return 0; }
        match self.call_instance(h, name, "()J", &[h]) { Ok(Outcome::ReturnWide(v)) => v, _ => 0 }
    }

    /// La ventana de Android es un FrameLayout con las vistas apiladas.
    fn mini_add_content(&mut self, view: u32) -> Result<Outcome, VmError> {
        const FRAME: &str = "Landroid/widget/FrameLayout;";
        if view == 0 { return Err(VmError::NullPointer { pc: 0 }); }
        self.ensure_view_node(view);
        let Some(mut node) = self.take_detached_tree(view) else { return Ok(Outcome::ReturnVoid) };
        node.layout_width = gui::MATCH_PARENT;
        node.layout_height = gui::MATCH_PARENT;
        let mut root = ViewNode::new(FRAME);
        root.handle = self.alloc_object(FRAME)?;
        root.layout_width = gui::MATCH_PARENT;
        root.layout_height = gui::MATCH_PARENT;
        root.children.extend(self.content_view.take());
        root.children.push(node);
        self.content_view = Some(root);
        self.services.layout_requested = true;
        Ok(Outcome::ReturnVoid)
    }

    /// El proveedor de una app instalada que atiende esa dirección, creado si
    /// hacía falta. `None`: lo lleva el sistema.
    fn mini_provider(&mut self, uri: u32) -> Result<Option<(String, u32)>, VmError> {
        let text = self.string_value(self.obj_field(uri, "Landroid/net/Uri;", "mUri", STR)).unwrap_or("").to_string();
        let authority = text.strip_prefix("content://").and_then(|t| t.split(['/', '?']).next()).unwrap_or("").to_string();
        let found = self.provider_decls.iter()
            .find_map(|(p, l)| l.iter().find(|d| d.authorities.contains(&authority)).map(|d| (p.clone(), d.descriptor.clone())));
        let Some((package, class)) = found else { return Ok(None) };
        let key = (package.clone(), class.clone());
        if let Some(r) = self.providers.get(&key) { return Ok(Some((package, r.handle))); }
        let h = self.as_package(&package, |vm| {
            let app = vm.ensure_application(&package)?;
            if let Some(r) = vm.providers.get(&key) { return Ok(r.handle); }
            let h = vm.alloc_object(&vm.class_in_app(&package, &class))?;
            vm.providers.insert(key.clone(), crate::providers17::Running { handle: h, ready: true, thread: vm.monitor_tid });
            vm.set_obj_field(h, PROVIDER, "mini:context", CONTEXT, app);
            let made = vm.call_instance(h, "<init>", "()V", &[h]).and_then(|_| vm.call_instance(h, "onCreate", "()Z", &[h]));
            if let Err(e) = made { vm.providers.remove(&key); return Err(e); }
            vm.log_framework(format!("proveedor {class} de {package} creado"));
            Ok(h)
        })?;
        Ok(Some((package, h)))
    }

    // ---- Medida y colocación ----

    /// En Android la colocación pendiente es un mensaje más, por delante de lo
    /// que la app deje con `View.post` para leer tamaños.
    pub(crate) fn mini_layout_first(&mut self) {
        // Antes del primer fotograma aún no hay tamaño: es el de la pantalla.
        let (w, h) = if self.mini.size.0 > 0 { self.mini.size } else { (self.display_width.max(0) as usize, self.display_height.max(0) as usize) };
        if self.mini.on && self.services.layout_requested && w > 0 && self.mini_home_on_top() { self.mini_layout_pass(w, h); }
    }

    /// Una pasada como la de ViewRoot, cuando algo la ha pedido.
    pub(crate) fn mini_layout_pass(&mut self, w: usize, h: usize) {
        self.mini_check_title();
        for _ in 0..3 {
            let Some(root) = self.content_view.as_ref().map(|n| n.handle) else { return };
            if !self.services.layout_requested && self.mini.size == (w, h) && self.mini.root == root { return; }
            self.mini.root = root;
            self.services.layout_requested = false;
            self.services.layout_dirty.clear();
            self.mini.size = (w, h);
            self.mini_app_density();
            let (fit, top) = (self.mini_fit(), self.mini_top());
            let (w, h, top) = match fit { Some(f) => { let (w, h) = f.size(w as i32, h as i32); (w as usize, h as usize, 0) } None => (w, h, top) };
            let before = gui::density();
            gui::set_density(self.app_density());
            let r = if self.mini.live_preview { self.mini_layout_floating(root, w as i32, top, h as i32) } else {
                self.mini_measure(root, EXACTLY | w as u32, EXACTLY | (h as i32 - top) as u32)
                    .and_then(|_| self.mini_layout(root, [0, top, w as i32, h as i32]))
            };
            gui::set_density(before);
            if let Err(e) = r {
                let why = self.describe_error(&e);
                self.log_framework(format!("TouchWiz: colocación interrumpida: {why}"));
            }
            if std::mem::take(&mut self.mini_show_focus) { self.mini_reveal_focus(); }
        }
    }

    /// Un contenido que no llena su ventana va donde pide su `layout_gravity`
    /// (los botones de la vista previa de un fondo, abajo y en el centro).
    fn mini_layout_floating(&mut self, root: u32, w: i32, top: i32, h: i32) -> Result<(), VmError> {
        let Some((lw, lh, g)) = self.content_view.as_ref().map(|n| (n.layout_width, n.layout_height, n.layout_gravity)) else { return Ok(()) };
        let spec = |want: i32, room: i32| match want { gui::MATCH_PARENT => EXACTLY | room as u32, n if n >= 0 => EXACTLY | n.min(room) as u32, _ => 0x8000_0000 | room as u32 };
        self.mini_measure(root, spec(lw, w), spec(lh, h - top))?;
        let (mw, mh) = self.mini_measured(root);
        let x = match g & 7 { 1 => (w - mw) / 2, 5 => w - mw, _ => 0 };
        let y = match g & 0x70 { 0x10 => top + (h - top - mh) / 2, 0x50 => h - mh, _ => top };
        self.mini_layout(root, [x, y, x + mw, y + mh]).map(|_| ())
    }

    /// `requestChildRectangleOnScreen`: el campo en el que se escribe queda a
    /// la vista dentro de su `ScrollView`.
    fn mini_reveal_focus(&mut self) {
        fn roll(n: &ViewNode, target: u32, above: Option<(u32, (i32, i32, i32, i32))>, is: &dyn Fn(u32) -> bool) -> Option<(u32, i32)> {
            if n.handle == target {
                let (h, b) = above?;
                let (top, low) = (n.bounds.1 - b.1, n.bounds.1 + n.bounds.3 - b.1 - b.3);
                return Some((h, if low > 0 { low.min(top) } else { top.min(0) }));
            }
            let above = if is(n.handle) { Some((n.handle, n.bounds)) } else { above };
            n.children.iter().find_map(|c| roll(c, target, above, is))
        }
        let focus = self.focused_view;
        let Some((view, by)) = self.content_view.as_ref().and_then(|r| roll(r, focus, None, &|h| self.mini_is(h, SCROLL))) else { return };
        if by == 0 { return; }
        if let Some(n) = self.find_view_node_mut(view) { n.scroll_offset = (n.scroll_offset + by).max(0); }
        self.services.layout_requested = true;
    }

    /// `computeScroll` escribe mScrollX a mano: el árbol lo sigue.
    pub(crate) fn mini_sync_scroll(&mut self) {
        fn walk(n: &ViewNode, out: &mut Vec<u32>) {
            if n.handle != 0 && !n.children.is_empty() { out.push(n.handle); }
            for c in &n.children { walk(c, out); }
        }
        let mut groups = vec![];
        if let Some(root) = self.content_view.as_ref() { walk(root, &mut groups); }
        for h in groups {
            let at = ["mScrollX", "mScrollY"].map(|f| self.obj_field(h, VIEW, f, "I") as i32);
            let class = self.object_class(h).unwrap_or(VIEW).to_string();
            let Some(n) = self.find_view_node_mut(h) else { continue };
            if (n.scroll_x, n.scroll_y) == (at[0], at[1]) { continue; }
            (n.scroll_x, n.scroll_y) = (at[0], at[1]);
            for (f, v) in ["mScrollX", "mScrollY"].into_iter().zip(at) { self.set_obj_field(h, &class, f, "I", v as u32); }
        }
    }

    /// ¿La pantalla de delante pidió ir sin título, ella (`FEATURE_NO_TITLE`)
    /// o su tema (`windowNoTitle`)?
    pub(crate) fn mini_untitled(&self) -> bool {
        if self.api_profile == ApiProfile::Android17 { return true; }
        let Some(top) = self.activity_stack.last().map(|r| r.handle) else { return false };
        self.obj_field(top, ACTIVITY, "mini:title", "I") == NO
    }

    /// Lo mira al ponerse delante y tras cada petición.
    pub(crate) fn mini_check_title(&mut self) {
        let Some(top) = self.activity_stack.last().map(|r| r.handle) else { return };
        if self.obj_field(top, ACTIVITY, "mini:title", "I") != 0 { return; }
        let none = self.own_resources().and_then(|p| p.style_value(0, 0x0101_0056)).is_some_and(|v| v.1 != 0);
        self.set_obj_field(top, ACTIVITY, "mini:title", "I", if none { NO } else { 1 });
        // `windowFullscreen` en su tema: sin barra de estado, como la Cámara.
        if self.own_resources().and_then(|p| p.style_value(0, 0x0101_020d)).is_some_and(|v| v.1 != 0) { self.window_flags(0x400, 0x400); }
        self.services.layout_requested = true;
    }

    /// Dónde empieza la app: bajo la barra y, si lo hay, el título.
    pub(crate) fn mini_top(&self) -> i32 {
        let title = if self.window_title.is_empty() || self.window_title == "\u{0}" || self.mini_untitled() { 0 } else { gui::dp(25.0) };
        title + if self.status_bar { gui::status_bar_h() } else { 0 }
    }

    pub(crate) fn mini_measured(&self, view: u32) -> (i32, i32) {
        let class = self.object_class(view).unwrap_or(VIEW);
        (self.obj_field(view, class, "view:measuredW", "I") as i32, self.obj_field(view, class, "view:measuredH", "I") as i32)
    }

    fn mini_set_measured(&mut self, view: u32, w: i32, h: i32) {
        let class = self.object_class(view).unwrap_or(VIEW).to_string();
        for (k, t, v) in [("view:measuredW", "I", w.max(0)), ("view:measuredH", "I", h.max(0)), ("view:measSet", "Z", 1)] {
            self.set_obj_field(view, &class, k, t, v as u32);
        }
    }

    fn mini_measure(&mut self, view: u32, ws: u32, hs: u32) -> Result<(), VmError> {
        if view == 0 { return Ok(()); }
        if self.mini_own(view, "onMeasure", "(II)V") {
            self.call_instance(view, "onMeasure", "(II)V", &[view, ws, hs])?;
        } else {
            self.mini_on_measure(view, ws, hs)?;
        }
        if let Some((w, h)) = self.mini_fixed_size(view, ws, hs) { self.mini_set_measured(view, w, h); }
        Ok(())
    }

    pub(crate) fn mini_is(&self, view: u32, class: &str) -> bool { self.object_class(view).is_some_and(|c| self.class_is(c, class)) }

    fn mini_kids(&mut self, view: u32) -> Vec<Kid> {
        self.find_view_node_mut(view).map_or(vec![], |n| n.children.iter().filter(|c| c.visibility != 8 && c.handle != 0)
            .map(|c| Kid { view: c.handle, w: c.layout_width, h: c.layout_height, margin: c.margin, weight: c.weight, gravity: c.layout_gravity }).collect())
    }

    /// `onMeasure` de las clases del sistema.
    fn mini_on_measure(&mut self, view: u32, ws: u32, hs: u32) -> Result<(), VmError> {
        let Some(n) = self.find_view_node_mut(view) else { return Ok(()) };
        // `getSuggestedMinimumWidth`: el fondo también pide su sitio.
        let back = n.background_image.as_ref().or_else(|| n.background_states.iter().find_map(|s| s.2.as_ref())).map_or((0, 0), |i| (i.width as i32, i.height as i32));
        let bare = n.children.is_empty() && n.text.is_empty() && n.src_image.is_none();
        let least = if bare { (n.min_width.max(back.0), n.min_height.max(back.1)) } else { (n.min_width, n.min_height) };
        let (pad, vertical) = (n.padding, n.orientation_vertical);
        if back.0 > 0 && ws & MODE == EXACTLY { self.mini_button_face(view, back, (ws & !MODE) as i32); }
        let across = pad[0] + pad[2];
        let down = pad[1] + pad[3];
        if self.mini_is(view, RELATIVE) {
            let (w, h) = self.mini_relative(view, ws, hs)?;
            self.mini_set_measured(view, resolve(w.max(least.0), ws), resolve(h.max(least.1), hs));
        } else if self.mini_is(view, TABLE) {
            self.mini_table(view, ws, hs, across, down, least)?;
        } else if self.mini_is(view, LINEAR) {
            let kids = self.mini_kids(view);
            let (mut used, mut wide, mut weights) = (0, 0, 0.0);
            for k in &kids {
                let (mw, mh) = (k.margin[0] + k.margin[2], k.margin[1] + k.margin[3]);
                weights += k.weight;
                // Desde el primer hijo con peso, cada uno se mide con todo el
                // sitio: el reparto de después quita lo que sobre.
                let before = if weights == 0.0 { used } else { 0 };
                // Un hijo a peso de tamaño 0 espera al reparto; sin tamaño que
                // repartir, se ajusta a su contenido.
                let (size, spec) = if vertical { (k.h, hs) } else { (k.w, ws) };
                let free = k.weight > 0.0 && size == 0;
                if free && spec & MODE == EXACTLY {
                    self.mini_set_measured(k.view, 0, 0);
                    used += if vertical { mh } else { mw };
                    continue;
                }
                let size = if free { -2 } else { size };
                let (cw, ch) = if vertical { (child_spec(ws, across + mw, k.w), child_spec(hs, down + mh + before, size)) }
                    else { (child_spec(ws, across + mw + before, size), child_spec(hs, down + mh, k.h)) };
                self.mini_measure(k.view, cw, ch)?;
                let m = self.mini_measured(k.view);
                if vertical { used += m.1 + mh; wide = wide.max(m.0 + mw); } else { used += m.0 + mw; wide = wide.max(m.1 + mh); }
            }
            // Lo que sobra (o falta) se reparte según el peso.
            let (main, pads) = if vertical { (hs, down) } else { (ws, across) };
            // Con un tope, solo se reparte lo que falta: así encogen los diálogos.
            let over = main & MODE == AT_MOST && used + pads > (main & !MODE) as i32;
            if weights > 0.0 && (main & MODE == EXACTLY || over) {
                let mut left = (main & !MODE) as i32 - pads - used;
                for k in kids.iter().filter(|k| k.weight > 0.0) {
                    let share = (left as f32 * k.weight / weights) as i32;
                    (left, weights) = (left - share, weights - k.weight);
                    let m = self.mini_measured(k.view);
                    let (mw, mh) = (k.margin[0] + k.margin[2], k.margin[1] + k.margin[3]);
                    if vertical {
                        self.mini_measure(k.view, child_spec(ws, across + mw, k.w), EXACTLY | (m.1 + share).max(0) as u32)?;
                    } else {
                        self.mini_measure(k.view, EXACTLY | (m.0 + share).max(0) as u32, child_spec(hs, down + mh, k.h))?;
                    }
                }
                used = (main & !MODE) as i32 - pads;
                // Con su tamaño definitivo, el grupo puede ser más bajo o más alto.
                wide = 0;
                for k in &kids {
                    let m = self.mini_measured(k.view);
                    wide = wide.max(if vertical { m.0 + k.margin[0] + k.margin[2] } else { m.1 + k.margin[1] + k.margin[3] });
                }
            }
            // Quien pide MATCH_PARENT en un grupo que se ajusta toma el tamaño del mayor.
            let (cross, pads) = if vertical { (ws, across) } else { (hs, down) };
            if cross & MODE != EXACTLY {
                let full = resolve(wide + pads, cross) - pads;
                for k in kids.iter().filter(|k| if vertical { k.w == -1 } else { k.h == -1 }) {
                    let m = self.mini_measured(k.view);
                    if vertical { self.mini_measure(k.view, EXACTLY | (full - k.margin[0] - k.margin[2]).max(0) as u32, EXACTLY | m.1 as u32)?; }
                    else { self.mini_measure(k.view, EXACTLY | m.0 as u32, EXACTLY | (full - k.margin[1] - k.margin[3]).max(0) as u32)?; }
                }
            }
            let (w, h) = if vertical { (wide, used) } else { (used, wide) };
            self.mini_set_measured(view, resolve((w + across).max(least.0), ws), resolve((h + down).max(least.1), hs));
        } else if self.mini_is(view, "Landroid/widget/FrameLayout;") {
            let (mut w, mut h) = (0, 0);
            // Lo que se desplaza deja crecer a su hijo cuanto quiera.
            let (roll, side) = (self.mini_is(view, SCROLL), self.mini_is(view, HSCROLL));
            let fills = self.find_view_node_mut(view).is_some_and(|n| n.raw_attrs.iter().any(|r| r.0 == 0x0101_017a && r.1 != 0));
            for k in self.mini_kids(view) {
                let (mw, mh) = (k.margin[0] + k.margin[2], k.margin[1] + k.margin[3]);
                self.mini_measure(k.view, if side { 0 } else { child_spec(ws, across + mw, k.w) }, if roll { 0 } else { child_spec(hs, down + mh, k.h) })?;
                let mut m = self.mini_measured(k.view);
                // `fillViewport`: el contenido corto ocupa toda la vista.
                let room = (hs & !MODE) as i32 - down - mh;
                if roll && hs & MODE == EXACTLY && m.1 < room && fills {
                    self.mini_measure(k.view, child_spec(ws, across + mw, k.w), EXACTLY | room.max(0) as u32)?;
                    m = self.mini_measured(k.view);
                }
                (w, h) = (w.max(m.0 + mw), h.max(m.1 + mh));
            }
            self.mini_set_measured(view, resolve((w + across).max(least.0), ws), resolve((h + down).max(least.1), hs));
        } else if self.mini_is(view, ABSOLUTE) {
            let (mut w, mut h) = (0, 0);
            let spare = self.mini_spare(view, (hs & 0x3fff_ffff) as i32);
            for k in self.mini_kids(view) {
                let tall = k.h + spare.filter(|s| s.0 == k.view).map_or(0, |s| s.2);
                self.mini_measure(k.view, child_spec(ws, across, k.w), child_spec(hs, down, tall))?;
                let (m, at) = (self.mini_measured(k.view), self.mini_absolute(k.view));
                (w, h) = (w.max(at.0 + m.0), h.max(at.1 + m.1));
            }
            self.mini_set_measured(view, resolve((w + across).max(least.0), ws), resolve((h + down).max(least.1), hs));
        } else if self.mini_is(view, "Landroid/widget/GridView;") {
            // Todo el ancho que le dejen, y de alto sus filas hasta donde quepan.
            let wide = resolve(if ws & MODE == 0 { gui::dp(200.0) } else { (ws & !MODE) as i32 }, ws);
            let cols = self.find_view_node_mut(view).map_or(2, |n| if n.num_columns > 0 { n.num_columns } else { 2 });
            let (mut tall, mut row) = (0, 0);
            for (i, k) in self.mini_kids(view).iter().enumerate() {
                if i as i32 % cols == 0 { tall += row + if i > 0 { gui::dp(1.0).max(1) } else { 0 }; row = 0; }
                self.mini_measure(k.view, EXACTLY | ((wide - across) / cols).max(1) as u32, if k.h > 0 { EXACTLY | k.h as u32 } else { 0 })?;
                row = row.max(self.mini_measured(k.view).1);
            }
            self.mini_set_measured(view, wide, resolve((tall + row + down).max(least.1), hs));
        } else if hs & MODE != EXACTLY && self.mini_is(view, "Landroid/widget/ListView;") {
            // Una lista que se ajusta a lo que lleva (la de un diálogo).
            let line = self.mini_divider(view);
            let (mut wide, mut tall) = (0, 0);
            for k in self.mini_kids(view) {
                self.mini_measure(k.view, child_spec(ws, across, k.w), if k.h > 0 { EXACTLY | k.h as u32 } else { 0 })?;
                let m = self.mini_measured(k.view);
                (wide, tall) = (wide.max(m.0), tall + m.1 + line);
            }
            self.mini_set_measured(view, resolve((wide + across).max(least.0), ws), resolve((tall + down).max(least.1), hs));
        } else if self.mini_is(view, mini_bars::SEEK) || self.mini_is(view, mini_bars::PROGRESS) && self.mini_fills(view) {
            let look = self.mini_bar_look(view);
            // Una barra se estira a lo que le dejen; `wrap_content` no la encoge.
            let wide = if self.mini_is(view, mini_bars::SEEK) { gui::dp(120.0) } else { look.width() };
            self.mini_set_measured(view, resolve((wide + across).max(least.0), if ws & MODE == AT_MOST && self.mini_is(view, mini_bars::SEEK) { EXACTLY | ws & !MODE } else { ws }),
                resolve((look.height() + down).max(least.1), hs));
        } else {
            let plain = {
                let class = self.object_class(view).unwrap_or(VIEW).to_string();
                let base = self.framework_ancestor(&class);
                base == VIEW || base == GROUP
            };
            let limit = |s: u32| if s & MODE == 0 { 100_000 } else { (s & !MODE) as i32 };
            let size = |s: u32, least: i32| if s & MODE == 0 { least } else { (s & !MODE) as i32 };
            let (w, h) = if plain { (size(ws, least.0), size(hs, least.1)) } else {
                self.mini_box(view);
                let Some(n) = self.find_view_node_mut(view) else { return Ok(()) };
                let saved = (n.layout_width, n.layout_height, n.java_measured.take());
                (n.layout_width, n.layout_height) = (if ws & MODE == EXACTLY { limit(ws) } else { -2 }, -2);
                let m = gui::measure(n, limit(ws), limit(hs));
                (n.layout_width, n.layout_height, n.java_measured) = saved;
                (resolve(m.0.max(least.0), ws), resolve(m.1.max(least.1), hs))
            };
            self.mini_set_measured(view, w, h);
        }
        Ok(())
    }

    /// `RelativeLayout`: mide y sitúa a los hijos según sus reglas, primero
    /// aquellos de los que dependen otros. Devuelve el tamaño del contenido.
    /// `TableLayout.onMeasure`: cada columna, tan ancha como su celda mayor;
    /// lo que sobra es para las que se estiran.
    fn mini_table(&mut self, view: u32, ws: u32, hs: u32, across: i32, down: i32, least: (i32, i32)) -> Result<(), VmError> {
        const ROW: &str = "Landroid/widget/TableRow;";
        let (stretch, shrink) = self.find_view_node_mut(view).map_or((vec![], vec![]), |n| (n.stretch_columns.clone(), n.shrink_columns.clone()));
        let rows = self.mini_kids(view);
        let mut cols: Vec<i32> = vec![];
        for row in rows.iter().filter(|r| self.mini_is(r.view, ROW)).map(|r| r.view).collect::<Vec<_>>() {
            for (i, c) in self.mini_kids(row).into_iter().enumerate() {
                self.mini_measure(c.view, if c.w >= 0 { EXACTLY | c.w as u32 } else { 0 }, child_spec(0, 0, if c.h == -1 { -2 } else { c.h }))?;
                let w = self.mini_measured(c.view).0 + c.margin[0] + c.margin[2];
                if i < cols.len() { cols[i] = cols[i].max(w) } else { cols.push(w) }
            }
        }
        let total: i32 = cols.iter().sum();
        if ws & MODE != 0 {
            let spare = (ws & !MODE) as i32 - across - total;
            let of = |list: &[i32]| (0..cols.len()).filter(|i| list.contains(&-1) || list.contains(&(*i as i32))).collect::<Vec<_>>();
            let which = if spare > 0 { of(&stretch) } else { of(&shrink) };
            if ws & MODE == EXACTLY || spare < 0 {
                for (k, i) in which.iter().enumerate() {
                    let n = which.len() as i32;
                    cols[*i] = (cols[*i] + spare / n + if k == 0 { spare % n } else { 0 }).max(0);
                }
            }
        }
        let wide = cols.iter().sum::<i32>();
        let full = resolve((wide + across).max(least.0), ws) - across;
        let mut used = 0;
        for r in &rows {
            let mw = r.margin[0] + r.margin[2];
            if self.mini_is(r.view, ROW) {
                let pad = self.find_view_node_mut(r.view).map_or(0, |n| n.padding[1] + n.padding[3]);
                let mut tall = 0;
                for (i, c) in self.mini_kids(r.view).into_iter().enumerate() {
                    let w = (cols[i] - c.margin[0] - c.margin[2]).max(0);
                    self.mini_measure(c.view, EXACTLY | w as u32, child_spec(0, 0, if c.h == -1 { -2 } else { c.h }))?;
                    tall = tall.max(self.mini_measured(c.view).1 + c.margin[1] + c.margin[3]);
                }
                self.mini_set_measured(r.view, (full - mw).max(0), if r.h >= 0 { r.h } else { tall + pad });
            } else {
                self.mini_measure(r.view, EXACTLY | (full - mw).max(0) as u32, child_spec(hs, down + used, if r.h == -1 { -2 } else { r.h }))?;
            }
            used += self.mini_measured(r.view).1 + r.margin[1] + r.margin[3];
        }
        self.mini_set_measured(view, full + across, resolve((used + down).max(least.1), hs));
        Ok(())
    }

    /// Las reglas puestas con `addRule` pasan de los LayoutParams al árbol.
    fn mini_java_rules(&mut self, view: u32) {
        let kids: Vec<u32> = self.find_view_node_mut(view).map_or(vec![], |n| n.children.iter().map(|c| c.handle).filter(|h| *h != 0).collect());
        for k in kids {
            let class = self.object_class(k).unwrap_or(VIEW).to_string();
            let lp = self.obj_field(k, &class, "mLayoutParams", "Landroid/view/ViewGroup$LayoutParams;");
            let Some(of) = self.object_class(lp).map(str::to_string).filter(|_| lp != 0) else { continue };
            if self.obj_field(lp, &of, "mini:ruled", "Z") == 0 { continue; }
            let set: Vec<(&str, i32)> = crate::api17::RULES.iter().take(16).enumerate()
                .filter(|(i, _)| self.obj_field(lp, &of, &format!("mini:ruled{i}"), "Z") != 0)
                .map(|(i, name)| (*name, self.obj_field(lp, &of, &format!("mini:rule{i}"), "I") as i32)).collect();
            let Some(n) = self.find_view_node_mut(k) else { continue };
            for (name, value) in set {
                n.relative_rules.retain(|r| r.0 != name);
                if value != 0 { n.relative_rules.push((name.into(), value)); }
            }
        }
    }

    fn mini_relative(&mut self, view: u32, ws: u32, hs: u32) -> Result<(i32, i32), VmError> {
        struct Child { view: u32, id: i32, size: (i32, i32), margin: [i32; 4], rules: Vec<(String, i32)>, gone: bool, at: Option<[i32; 4]> }
        self.mini_java_rules(view);
        let Some(n) = self.find_view_node_mut(view) else { return Ok((0, 0)) };
        let (pad, gravity) = (n.padding, n.gravity.max(0));
        let mut kids: Vec<Child> = n.children.iter().filter(|c| c.handle != 0).map(|c| Child { view: c.handle, id: c.id, size: (c.layout_width, c.layout_height),
            margin: c.margin, rules: c.relative_rules.clone(), gone: c.visibility == 8, at: None }).collect();
        // Con AT_MOST hay un tope, pero aún no un tamaño contra el que centrar.
        let size = |s: u32| (s & MODE == EXACTLY).then_some((s & !MODE) as i32);
        let limit = |s: u32| (s & MODE != 0).then_some((s & !MODE) as i32);
        let (w, h) = (size(ws), size(hs));
        for _ in 0..=kids.len() {
            let mut waiting = false;
            for i in 0..kids.len() {
                if kids[i].at.is_some() { continue; }
                // Un ancla en GONE no cuenta; una sin colocar, hay que esperarla.
                let find = |name: &str| kids[i].rules.iter().find(|r| r.0 == name).and_then(|r| kids.iter().find(|k| k.id == r.1 && k.id > 0 && !k.gone)).map(|k| k.at);
                let yes = |name: &str| kids[i].rules.iter().any(|r| r.0 == name && r.1 != 0);
                const ANCHORS: [&str; 9] = ["layout_toLeftOf", "layout_toRightOf", "layout_above", "layout_below", "layout_alignLeft", "layout_alignRight", "layout_alignTop", "layout_alignBottom", "layout_alignBaseline"];
                if ANCHORS.iter().any(|a| find(a) == Some(None)) { waiting = true; continue; }
                let anchor = |name: &str| find(name).flatten();
                let m = kids[i].margin;
                let left = anchor("layout_toRightOf").map(|a| a[2]).or(anchor("layout_alignLeft").map(|a| a[0])).or(yes("layout_alignParentLeft").then_some(pad[0])).map(|v| v + m[0]);
                let right = anchor("layout_toLeftOf").map(|a| a[0]).or(anchor("layout_alignRight").map(|a| a[2])).or(w.filter(|_| yes("layout_alignParentRight")).map(|w| w - pad[2])).map(|v| v - m[2]);
                let top = anchor("layout_below").map(|a| a[3]).or(anchor("layout_alignTop").or(anchor("layout_alignBaseline")).map(|a| a[1])).or(yes("layout_alignParentTop").then_some(pad[1])).map(|v| v + m[1]);
                let bottom = anchor("layout_above").map(|a| a[1]).or(anchor("layout_alignBottom").map(|a| a[3])).or(h.filter(|_| yes("layout_alignParentBottom")).map(|h| h - pad[3])).map(|v| v - m[3]);
                let spec = |start: Option<i32>, end: Option<i32>, own: i32, room: Option<i32>, fixed: bool, p: (i32, i32), m: (i32, i32)| match (start, end) {
                    (Some(a), Some(b)) => EXACTLY | (b - a).max(0) as u32,
                    _ if own >= 0 => EXACTLY | own as u32,
                    _ => match room {
                        None => 0,
                        Some(r) => {
                            let free = (end.unwrap_or(r - p.1 - m.1) - start.unwrap_or(p.0 + m.0)).max(0) as u32;
                            if own == -1 && fixed { EXACTLY | free } else { AT_MOST | free }
                        }
                    },
                };
                let (cw, ch) = (spec(left, right, kids[i].size.0, limit(ws), w.is_some(), (pad[0], pad[2]), (m[0], m[2])), spec(top, bottom, kids[i].size.1, limit(hs), h.is_some(), (pad[1], pad[3]), (m[1], m[3])));
                let (centre_x, centre_y) = (yes("layout_centerHorizontal") || yes("layout_centerInParent"), yes("layout_centerVertical") || yes("layout_centerInParent"));
                let v = kids[i].view;
                // Una segunda medida con su mismo tamaño ya no es la de Android: un
                // grupo con pesos repartiría otra vez (la cabecera de una nota).
                let same = |spec: u32, now: i32| spec & MODE == EXACTLY && (spec & !MODE) as i32 == now || spec & MODE == AT_MOST && now > 0 && now <= (spec & !MODE) as i32;
                let now = self.mini_measured(v);
                if !(self.mini.placing && same(cw, now.0) && same(ch, now.1)) { self.mini_measure(v, cw, ch)?; }
                let (mw, mh) = self.mini_measured(v);
                let put = |start: Option<i32>, end: Option<i32>, size: i32, room: Option<i32>, centre: bool, first: i32| match (start, end) {
                    (Some(a), _) => a,
                    (None, Some(b)) => b - size,
                    _ if centre && room.is_some() => (room.unwrap_or(0) - size) / 2,
                    _ => first,
                };
                let (x, y) = (put(left, right, mw, w, centre_x, pad[0] + m[0]), put(top, bottom, mh, h, centre_y, pad[1] + m[1]));
                kids[i].at = Some([x, y, x + mw, y + mh]);
            }
            if !waiting { break; }
        }
        let shown: Vec<[i32; 4]> = kids.iter().filter(|k| !k.gone).filter_map(|k| k.at.map(|a| [a[0] - k.margin[0], a[1] - k.margin[1], a[2] + k.margin[2], a[3] + k.margin[3]])).collect();
        let used = shown.iter().fold((0, 0), |u, a| (u.0.max(a[2]), u.1.max(a[3])));
        // gravity mueve el conjunto entero.
        let first = shown.iter().fold((i32::MAX, i32::MAX), |u, a| (u.0.min(a[0]), u.1.min(a[1])));
        let move_by = |g: i32, room: Option<i32>, lo: i32, hi: i32, p: (i32, i32)| match (room, g) {
            (Some(r), 1) => (r - p.0 - p.1 - (hi - lo)) / 2 + p.0 - lo,
            (Some(r), 5) => r - p.1 - hi,
            _ => 0,
        };
        let full = |k: &Child, names: &[&str]| k.rules.iter().any(|r| names.contains(&r.0.as_str()) && r.1 != 0);
        let (dx, dy) = if shown.is_empty() { (0, 0) } else { (move_by(gravity & 7, w, first.0, used.0, (pad[0], pad[2])), move_by(gravity >> 4 & 7, h, first.1, used.1, (pad[1], pad[3]))) };
        for k in &kids {
            let Some(a) = k.at else { continue };
            // El centrado horizontal ya está hecho; gravity no lo repite.
            let dx = if full(k, &["layout_centerHorizontal", "layout_centerInParent"]) { 0 } else { dx };
            for (f, v) in ["mini:rl", "mini:rt", "mini:rr", "mini:rb"].into_iter().zip([a[0] + dx, a[1] + dy, a[2] + dx, a[3] + dy]) { self.set_obj_field(k.view, VIEW, f, "I", v as u32); }
        }
        Ok((used.0 + pad[2], used.1 + pad[3]))
    }

    /// `View.layout`: sitio nuevo, y `onLayout` para los hijos.
    fn mini_layout(&mut self, view: u32, at: [i32; 4]) -> Result<(), VmError> {
        let class = self.object_class(view).unwrap_or(VIEW).to_string();
        let old = self.find_view_node_mut(view).map_or((0, 0, 0, 0), |n| n.bounds);
        let v = at.map(|v| v as u32);
        // Las vistas de la app leen sus bordes sin pasar por getLeft().
        for (k, v) in ["mLeft", "mTop", "mRight", "mBottom"].into_iter().zip(v) { self.set_obj_field(view, VIEW, k, "I", v); }
        self.native_android_framework_fn(VIEW, &[view, v[0], v[1], v[2], v[3]], "(IIII)V", "layout", 0)?;
        if self.mini_own(view, "setFrame", "(IIII)Z") { self.call_instance(view, "setFrame", "(IIII)Z", &[view, v[0], v[1], v[2], v[3]])?; }
        let new = self.find_view_node_mut(view).map_or((0, 0, 0, 0), |n| n.bounds);
        let (w, h) = (at[2] - at[0], at[3] - at[1]);
        let before = (self.obj_field(view, &class, "mini:w", "I"), self.obj_field(view, &class, "mini:h", "I"));
        if before != (w as u32, h as u32) {
            self.set_obj_field(view, &class, "mini:w", "I", w as u32);
            self.set_obj_field(view, &class, "mini:h", "I", h as u32);
            if self.mini_own(view, "onSizeChanged", "(IIII)V") {
                self.call_instance(view, "onSizeChanged", "(IIII)V", &[view, w as u32, h as u32, before.0, before.1])?;
            }
        }
        if self.mini_own(view, "onLayout", "(ZIIII)V") {
            self.call_instance(view, "onLayout", "(ZIIII)V", &[view, (old != new) as u32, v[0], v[1], v[2], v[3]]).map(|_| ())
        } else {
            self.mini_on_layout(view, w, h)
        }
    }

    /// `onLayout` de las clases del sistema.
    fn mini_on_layout(&mut self, view: u32, w: i32, h: i32) -> Result<(), VmError> {
        let Some(n) = self.find_view_node_mut(view) else { return Ok(()) };
        let (pad, vertical, gravity) = (n.padding, n.orientation_vertical, n.gravity.max(0));
        let place = |start: i32, end: i32, size: i32, m: (i32, i32), g: i32| match g {
            1 => start + (end - start - size) / 2 + m.0 - m.1,
            5 => end - size - m.1,
            _ => start + m.0,
        };
        if self.mini_is(view, RELATIVE) {
            // Ya sabe el tamaño final: se coloca con él.
            let before = std::mem::replace(&mut self.mini.placing, true);
            let r = self.mini_relative(view, EXACTLY | w as u32, EXACTLY | h as u32);
            self.mini.placing = before;
            r?;
            for k in self.mini_kids(view) {
                let at = ["mini:rl", "mini:rt", "mini:rr", "mini:rb"].map(|f| self.obj_field(k.view, VIEW, f, "I") as i32);
                self.mini_layout(k.view, at)?;
            }
        } else if self.mini_is(view, LINEAR) {
            let vertical = vertical || self.mini_is(view, TABLE);
            let kids = self.mini_kids(view);
            let mut sizes = vec![];
            for k in &kids { sizes.push(self.mini_measured(k.view)); }
            let total: i32 = kids.iter().zip(&sizes).map(|(k, m)| if vertical { m.1 + k.margin[1] + k.margin[3] } else { m.0 + k.margin[0] + k.margin[2] }).sum();
            let mut at = if vertical { place(pad[1], h - pad[3], total, (0, 0), gravity >> 4 & 7) } else { place(pad[0], w - pad[2], total, (0, 0), gravity & 7) };
            for (k, m) in kids.iter().zip(sizes) {
                let own = if k.gravity >= 0 { k.gravity } else { gravity };
                let (x, y) = if vertical {
                    at += k.margin[1];
                    (place(pad[0], w - pad[2], m.0, (k.margin[0], k.margin[2]), own & 7), at)
                } else {
                    at += k.margin[0];
                    (at, place(pad[1], h - pad[3], m.1, (k.margin[1], k.margin[3]), own >> 4 & 7))
                };
                self.mini_layout(k.view, [x, y, x + m.0, y + m.1])?;
                at += if vertical { m.1 + k.margin[3] } else { m.0 + k.margin[2] };
            }
        } else if self.mini_is(view, "Landroid/widget/FrameLayout;") {
            let (roll, side) = (self.mini_is(view, SCROLL), self.mini_is(view, HSCROLL));
            let mut moved = (0, 0);
            if roll || side {
                let (mut cw, mut ch) = (pad[0] + pad[2], pad[1] + pad[3]);
                for k in self.mini_kids(view) {
                    let m = self.mini_measured(k.view);
                    (cw, ch) = (cw.max(m.0 + k.margin[0] + k.margin[2] + pad[0] + pad[2]), ch.max(m.1 + k.margin[1] + k.margin[3] + pad[1] + pad[3]));
                }
                if let Some(n) = self.find_view_node_mut(view) {
                    (n.content_width, n.content_height) = (cw, ch);
                    n.scroll_offset = n.scroll_offset.clamp(0, if side { cw - w } else { ch - h }.max(0));
                    moved = if side { (n.scroll_offset, 0) } else { (0, n.scroll_offset) };
                }
            }
            for k in self.mini_kids(view) {
                let m = self.mini_measured(k.view);
                let g = k.gravity.max(0);
                let x = place(pad[0], w - pad[2], m.0, (k.margin[0], k.margin[2]), g & 7);
                let y = place(pad[1], h - pad[3], m.1, (k.margin[1], k.margin[3]), g >> 4 & 7);
                let (x, y) = if roll || side { (pad[0] + k.margin[0] - moved.0, pad[1] + k.margin[1] - moved.1) } else { (x, y) };
                self.mini_layout(k.view, [x, y, x + m.0, y + m.1])?;
            }
        } else if self.mini_is(view, ABSOLUTE) {
            let spare = self.mini_spare(view, h - pad[1] - pad[3]);
            for k in self.mini_kids(view) {
                let (m, at) = (self.mini_measured(k.view), self.mini_absolute(k.view));
                let (x, mut y) = (pad[0] + at.0, pad[1] + at.1);
                if let Some((_, _, extra)) = spare.filter(|s| at.1 >= s.1) { y += extra; }
                self.mini_layout(k.view, [x, y, x + m.0, y + m.1])?;
            }
        } else if self.mini_is(view, GROUP) {
            let list = self.mini_is(view, "Landroid/widget/ListView;") && self.find_view_node_mut(view).is_some_and(|n| n.children.iter().all(|c| c.handle != 0));
            if list { return self.mini_list(view, w, pad); }
            // Lo demás lo coloca el árbol del motor.
            if let Some(n) = self.find_view_node_mut(view) { let b = n.bounds; n.manual_bounds = false; gui::layout(n, b.0, b.1, b.2, b.3); }
        }
        Ok(())
    }

    /// `x` e `y` de `AbsoluteLayout.LayoutParams`: las de Java si la app las
    /// ha tocado; si no, las del XML.
    pub(crate) fn mini_absolute(&mut self, view: u32) -> (i32, i32) {
        let class = self.object_class(view).unwrap_or(VIEW).to_string();
        let params = self.obj_field(view, &class, "mLayoutParams", "Landroid/view/ViewGroup$LayoutParams;");
        if params != 0 {
            let c = self.object_class(params).unwrap_or("").to_string();
            let at = |f| self.obj_field_loose(params, &c, f, "I") as i32;
            return (at("x"), at("y"));
        }
        let Some(n) = self.content_view.as_ref().and_then(|r| r.find_by_handle_ref(view)) else { return (0, 0) };
        (self.raw_px(n, 0x0101_017f).unwrap_or(0), self.raw_px(n, 0x0101_0180).unwrap_or(0))
    }

    /// Las filas de un `ListView`, una bajo otra.
    fn mini_list(&mut self, view: u32, w: i32, pad: [i32; 4]) -> Result<(), VmError> {
        let kids = self.mini_kids(view);
        let (mut tall, mut rows) = (0, vec![]);
        for k in &kids {
            self.mini_measure(k.view, EXACTLY | (w - pad[0] - pad[2]).max(0) as u32, if k.h > 0 { EXACTLY | k.h as u32 } else { 0 })?;
            let one = self.mini_measured(k.view).1 + self.mini_divider(view);
            tall += one;
            rows.push(one);
        }
        let room = self.find_view_node_mut(view).map_or(0, |n| n.bounds.3);
        if let Some(at) = self.mini_list_goto(view, &rows, room) { if let Some(n) = self.find_view_node_mut(view) { n.scroll_offset = at; } }
        let mut y = pad[1];
        if let Some(n) = self.find_view_node_mut(view) {
            n.content_height = tall + pad[1] + pad[3];
            n.scroll_offset = n.scroll_offset.clamp(0, (n.content_height - n.bounds.3).max(0));
            y -= n.scroll_offset;
        }
        for k in &kids {
            let m = self.mini_measured(k.view);
            self.mini_layout(k.view, [pad[0], y, pad[0] + m.0, y + m.1])?;
            y += m.1 + self.mini_divider(view);
        }
        Ok(())
    }

    fn mini_divider(&mut self, view: u32) -> i32 { self.find_view_node_mut(view).map_or(0, |n| if n.divider_height > 0 { gui::dp(1.0).max(1) } else { 0 }) }

    // ---- Dibujo ----

    pub(crate) fn mini_own(&self, view: u32, name: &str, sig: &str) -> bool {
        self.object_class(view).and_then(|c| self.find_method_declaring(c, name, sig))
            .is_some_and(|(_, m)| matches!(m.kind, MethodKind::Code { .. }))
    }

    fn mini_wallpaper(&mut self, height: usize) -> Option<std::sync::Arc<GuiImage>> {
        if let Some((h, img)) = &self.mini.scaled { if *h == height { return Some(img.clone()); } }
        let src = gui::mini::wallpaper_art()?;
        let img = std::sync::Arc::new(src.resized(src.width * height / src.height.max(1), height));
        self.mini.scaled = Some((height, img.clone()));
        Some(img)
    }

    /// Con la cortina por encima la app casi nunca cambia: mientras baja se usa
    /// lo último que pintó.
    pub(crate) fn mini_paint_kept(&mut self, print: u64, w: usize, h: usize) -> Option<GuiImage> {
        let recorded = crate::record::recording();
        let key = (print, w, h, recorded, self.mini.wallpaper.to_bits());
        fn dirty(n: &ViewNode) -> bool { n.dirty_rect.is_some() || n.children.iter().any(dirty) }
        let stale = std::mem::take(&mut self.mini.stale) || self.content_view.as_ref().is_some_and(dirty);
        if self.shade_fraction <= 0.001 { self.mini.kept = None; return self.mini_paint(w, h); }
        if let Some((k, img, view)) = self.mini.kept.as_ref().filter(|k| k.0 == key && !stale) {
            debug_assert_eq!(*k, key);
            if let Some(fb) = view { crate::record::clear_views(); crate::record::keep_view(RECORDED, fb.clone()); }
            return Some(img.clone());
        }
        let img = self.mini_paint(w, h)?;
        // Lo que se pidió repintar mientras se pintaba es para el siguiente.
        let view = if img.pixels.is_empty() { crate::record::view(RECORDED) } else { None };
        self.mini.kept = Some((key, img.clone(), view));
        Some(img)
    }

    /// El escritorio entero, con el fondo desplazado como pida TouchWiz.
    /// Lo mismo, anotado para la GPU: queda en las vistas de `record` con la
    /// clave [`RECORDED`] y la imagen vuelve vacía. Con píxeles si algo no se
    /// supo anotar.
    fn mini_record(&mut self, root: u32, w: usize, h: usize) -> Option<GuiImage> {
        use crate::record;
        record::clear_views();
        record::open_canvas(w, h);
        let blank = GuiImage { width: w, height: h, pixels: vec![], nine_patch: false, shape: None };
        let home = self.activity_stack.last().is_some_and(|r| r.package == TOUCHWIZ);
        let behind = home && !self.mini.wallpaper_hidden || !home && self.mini_over_wallpaper();
        let wall = self.mini_wallpaper(h).filter(|_| behind);
        let tex = wall.map(|img| match &self.mini.wall_tex {
            Some((of, t)) if std::sync::Arc::ptr_eq(of, &img) => t.clone(),
            _ => { let t = record::texture(&img); self.mini.wall_tex = Some((img, t.clone())); t }
        });
        let (live, picture) = if home || behind || self.mini.live_preview { (self.live_scene(), self.live_picture()) } else { (None, None) };
        let at = self.mini.wallpaper;
        record::on_canvas(&blank, |fb| {
            let all = [0.0, 0.0, w as f32, h as f32];
            fb.rec_fill(all, 0xff00_0000);
            if let Some(l) = &live { return fb.rec_gles(l, all); }
            if let Some(p) = &picture { return fb.rec_live(p, (0, 0, w as i32, h as i32), (0, 0, w as i32, h as i32)); }
            if let Some(t) = tex {
                let off = (t.width.saturating_sub(w) as f32 * at).round();
                fb.rec_image_at(&t, all, [-off, 0.0, t.width as f32 - off, t.height as f32]);
            }
        });
        let img = self.mini_canvas(blank, |vm, canvas| {
            let b = vm.content_view.as_ref().map_or((0, 0), |n| (n.bounds.0, n.bounds.1));
            let fit = vm.mini_fit();
            let state = vm.canvas_states.entry(canvas).or_default();
            if let Some(f) = fit { state.translate(0.0, f.top as f32); state.scale(f.scale, f.scale); }
            state.translate(b.0 as f32, b.1 as f32);
            let before = gui::density();
            gui::set_density(vm.app_density());
            let r = vm.mini_draw(canvas, root);
            gui::set_density(before);
            r
        });
        let Some(img) = img else { record::take_canvas(&GuiImage::new(1, 1, 0)); return None };
        if let Some(fb) = record::take_canvas(&img) { record::keep_view(RECORDED, fb); }
        Some(img)
    }

    pub(crate) fn mini_paint(&mut self, w: usize, h: usize) -> Option<GuiImage> {
        let root = self.content_view.as_ref()?.handle;
        if crate::record::recording() { return self.mini_record(root, w, h); }
        let mut img = GuiImage::new(w, h, 0xff00_0000);
        let home = self.activity_stack.last().is_some_and(|r| r.package == TOUCHWIZ);
        let behind = home && !self.mini.wallpaper_hidden || !home && self.mini_over_wallpaper();
        if let Some(wall) = self.mini_wallpaper(h).filter(|_| behind) {
            let off = (wall.width.saturating_sub(w) as f32 * self.mini.wallpaper).round() as usize;
            let n = w.min(wall.width);
            for y in 0..h.min(wall.height) { img.pixels[y * w..y * w + n].copy_from_slice(&wall.pixels[y * wall.width + off..][..n]); }
        }
        self.mini_canvas(img, |vm, canvas| {
            let b = vm.content_view.as_ref().map_or((0, 0), |n| (n.bounds.0, n.bounds.1));
            let fit = vm.mini_fit();
            let state = vm.canvas_states.entry(canvas).or_default();
            if let Some(f) = fit { state.translate(0.0, f.top as f32); state.scale(f.scale, f.scale); }
            state.translate(b.0 as f32, b.1 as f32);
            let before = gui::density();
            gui::set_density(vm.app_density());
            let r = vm.mini_draw(canvas, root);
            gui::set_density(before);
            r
        })
    }

    /// Una vista sola, para `getDrawingCache`.
    fn mini_snapshot(&mut self, view: u32) -> Option<GuiImage> {
        let (_, _, w, h) = self.find_view_node_mut(view)?.bounds;
        let s = self.find_view_node_mut(view).map(|n| (n.scroll_x, n.scroll_y))?;
        if w <= 0 || h <= 0 || w > 4096 || h > 4096 { return None; }
        self.mini_canvas(GuiImage::new(w as usize, h as usize, 0), |vm, canvas| {
            vm.canvas_states.entry(canvas).or_default().translate(-s.0 as f32, -s.1 as f32);
            vm.mini_draw(canvas, view)
        })
    }

    fn mini_canvas(&mut self, img: GuiImage, f: impl FnOnce(&mut Vm, u32) -> Result<(), VmError>) -> Option<GuiImage> {
        let canvas = self.alloc_object(CANVAS).ok()?;
        let bitmap = self.alloc_object(BITMAP).ok()?;
        self.set_obj_field(bitmap, BITMAP, "mWidth", "I", img.width as u32);
        self.set_obj_field(bitmap, BITMAP, "mHeight", "I", img.height as u32);
        self.bitmaps.insert(bitmap, img);
        self.canvas_targets.insert(canvas, bitmap);
        let before = std::mem::replace(&mut self.mini.painting, true);
        let r = f(self, canvas);
        self.mini.painting = before;
        self.canvas_targets.remove(&canvas);
        self.canvas_states.remove(&canvas);
        if let Err(e) = r {
            let why = self.describe_error(&e);
            self.log_framework(format!("TouchWiz: dibujo interrumpido: {why}"));
        }
        self.bitmaps.remove(&bitmap)
    }

    fn mini_draw(&mut self, canvas: u32, view: u32) -> Result<(), VmError> {
        if self.mini_own(view, "draw", DRAW) {
            self.call_instance(view, "draw", DRAW, &[view, canvas]).map(|_| ())
        } else {
            self.mini_body(canvas, view)
        }
    }

    /// `View.draw`: fondo, contenido e hijos.
    fn mini_body(&mut self, canvas: u32, view: u32) -> Result<(), VmError> {
        let Some(n) = self.find_view_node_mut(view) else { return Ok(()) };
        let mut back = None;
        if n.background.is_some() || n.background_image.is_some() || !n.background_states.is_empty() {
            let mut b = ViewNode::new(VIEW);
            b.background = n.background;
            b.background_image = n.background_image.clone();
            b.background_states = n.background_states.clone();
            (b.pressed, b.selected, b.enabled, b.focused, b.checked) = (n.pressed, n.selected, n.enabled, n.focused, n.checked);
            // Sin estado propio no hay velo naranja: aquí manda el dibujo de la app.
            if b.background_states.is_empty() { (b.pressed, b.selected) = (false, false); }
            b.bounds = (0, 0, n.bounds.2, n.bounds.3);
            back = Some((b, (n.scroll_x, n.scroll_y)));
        }
        if let Some((b, at)) = back { self.mini_put(canvas, &b, at); }
        if self.mini_own(view, "onDraw", DRAW) { self.call_instance(view, "onDraw", DRAW, &[view, canvas])?; } else { self.mini_content(canvas, view); }
        if self.mini_own(view, "dispatchDraw", DRAW) { self.call_instance(view, "dispatchDraw", DRAW, &[view, canvas]).map(|_| ()) } else { self.mini_children(canvas, view) }
    }

    /// Lo que pinta la propia clase del sistema: texto, imagen, reloj...
    fn mini_content(&mut self, canvas: u32, view: u32) {
        if self.mini_is(view, mini_bars::SEEK) || self.mini_is(view, mini_bars::PROGRESS) && self.mini_fills(view) {
            if let Some(img) = self.mini_bar_picture(view) { self.mini_stamp(canvas, &img, (0, 0)); }
            return;
        }
        let boxed = self.mini_box(view);
        // Un TextView propio de la app se pinta como tal, sin fondo de botón.
        let title = self.mini_is(view, TEXT) && !["Button;", "EditText;"].iter().any(|k| self.mini_is(view, &format!("Landroid/widget/{k}")));
        let Some(n) = self.find_view_node_mut(view) else { return };
        let plain = matches!(n.class.as_str(), VIEW | GROUP | "Landroid/widget/FrameLayout;" | "Landroid/widget/LinearLayout;" | "Landroid/widget/RelativeLayout;");
        let has = !n.text.is_empty() || !n.hint.is_empty() || n.src_image.is_some() || n.surface_image.is_some()
            || n.compound_drawables.iter().any(Option::is_some) || n.clock_hands.iter().any(Option::is_some);
        if !has && (plain || !n.children.is_empty() || n.class.starts_with("Lcom/sec/")) { return; }
        // Un campo sin fondo propio lleva el del sistema.
        let field = (n.class.ends_with("EditText;") || n.class.ends_with("AutoCompleteTextView;")) && n.background.is_none() && n.background_image.is_none() && n.background_states.is_empty();
        let kids = std::mem::take(&mut n.children);
        let mut c = n.clone();
        n.children = kids;
        // La casilla ya va como dibujo: el resto es un texto.
        if boxed || title { c.class = TEXT.into(); }
        if boxed && c.gravity & 0x70 <= 0 { c.gravity = c.gravity.max(0) | 0x10; }
        c.text_color = c.resolved_text_color();
        c.text_color_states.clear();
        // Su fondo ya está pintado: que nadie ponga el de serie encima.
        let dressed = c.background.is_some() || c.background_image.is_some() || !c.background_states.is_empty();
        (c.background, c.background_image, c.custom_on_draw, c.turn, c.visibility) = (dressed.then_some(0), None, false, None, 0);
        c.background_states.clear();
        (c.pressed, c.selected, c.dirty_rect) = (false, false, None);
        (c.anim_alpha, c.anim_dx, c.anim_dy, c.anim_sx, c.anim_sy, c.anim_rotate_deg) = (1.0, 0.0, 0.0, 1.0, 1.0, 0.0);
        let at = (c.scroll_x, c.scroll_y);
        c.bounds = (0, 0, c.bounds.2, c.bounds.3);
        if field {
            let mut b = ViewNode::new(VIEW);
            b.background_image = gui::mini::art(if !c.enabled { "textfield_disabled.9" } else if c.focused { "textfield_selected.9" } else { "textfield_default.9" }).map(|i| (*i).clone());
            b.bounds = c.bounds;
            self.mini_put(canvas, &b, at);
            for (p, least) in c.padding.iter_mut().zip([8.0, 4.0, 8.0, 4.0]) { *p = (*p).max(gui::dp(least)); }
        }
        self.mini_put(canvas, &c, at);
    }

    /// La casilla de un `CheckBox` o el punto de un `RadioButton`, tal como
    /// esté, a la izquierda del texto. Cierto si la vista lleva una.
    fn mini_box(&mut self, view: u32) -> bool {
        if self.mini_is(view, "Landroid/widget/CheckedTextView;") { return self.mini_mark(view); }
        let kind = if self.mini_is(view, "Landroid/widget/CheckBox;") { "check" }
            else if self.mini_is(view, "Landroid/widget/RadioButton;") { "radio" } else { return false };
        // La app puede haber puesto la suya.
        let ours = self.obj_field(view, VIEW, "mini:box", "Z") != 0;
        let Some(n) = self.find_view_node_mut(view) else { return false };
        if n.compound_drawables[0].is_some() && !ours { return true; }
        let state = if !n.enabled && kind == "check" { "_disable" } else if n.pressed { "_pressed" } else { "" };
        let Some(art) = gui::mini::art(&format!("btn_{kind}_{}{state}", if n.checked { "on" } else { "off" })) else { return false };
        // Los dibujos del teléfono son de 120 ppp.
        let to = |v: usize| (v as f32 * gui::density() / 0.75).round().max(1.0) as usize;
        n.compound_drawables[0] = Some(art.resized(to(art.width), to(art.height)));
        self.set_obj_field(view, VIEW, "mini:box", "Z", 1);
        true
    }

    /// La marca de una fila que se elige (`CheckedTextView`), a la derecha.
    fn mini_mark(&mut self, view: u32) -> bool {
        const MARK: u32 = 0x0101_0108;
        let Some(n) = self.find_view_node_mut(view) else { return false };
        let Some(mark) = n.raw_attrs.iter().find(|r| r.0 == MARK).map(|r| r.1 as u32).filter(|m| *m != 0) else { return false };
        // `btn_radio` y su versión de los avisos; lo demás son casillas.
        let kind = if matches!(mark, 0x0108_0009 | 0x0108_0365) { "radio" } else { "check" };
        let state = if n.checked { "on" } else { "off" };
        let Some(art) = [format!("zzzz_tw_popup_btn_{kind}_{state}"), format!("btn_{kind}_{state}")].iter().find_map(|a| gui::mini::art(a)) else { return false };
        let to = |v: usize| (v as f32 * gui::density() / 0.75).round().max(1.0) as usize;
        n.compound_drawables[2] = Some(art.resized(to(art.width), to(art.height)));
        true
    }

    fn mini_put(&mut self, canvas: u32, node: &ViewNode, at: (i32, i32)) {
        let (w, h) = (node.bounds.2, node.bounds.3);
        if w <= 0 || h <= 0 || w > 4096 || h > 4096 { return; }
        // Anotando: lo de dentro también son órdenes, si el lienzo no está girado ni ampliado.
        let (target, state) = self.canvas_draw_target(canvas);
        let m = state.matrix;
        let straight = m == gui::Matrix2D::translate(m.e, m.f);
        if let (true, Some(c), Some(dst)) = (straight, state.clip.as_rect(), self.bitmaps.get(&target).filter(|b| crate::record::is_canvas(b))) {
            let mut fb = gui::Framebuffer::screen(w as usize, h as usize, 0);
            gui::draw_subtree(&mut fb, node);
            fb.settle();
            let (l, t) = (c.0.max(-1e6).round() as i32, c.1.max(-1e6).round() as i32);
            let clip = (l, t, c.2.min(1e6).round() as i32 - l, c.3.min(1e6).round() as i32 - t);
            let to = ((m.e + at.0 as f32).round() as i32, (m.f + at.1 as f32).round() as i32);
            crate::record::on_canvas(dst, |out| out.embed(&fb, clip, to.0, to.1));
            return;
        }
        let mut fb = gui::Framebuffer::new(w as usize, h as usize, 0);
        gui::draw_subtree(&mut fb, node);
        let img = GuiImage { width: fb.width, height: fb.height, pixels: fb.pixels, nine_patch: false, shape: None };
        self.mini_stamp(canvas, &img, at);
    }

    fn mini_stamp(&mut self, canvas: u32, img: &GuiImage, at: (i32, i32)) {
        let (target, state) = self.canvas_draw_target(canvas);
        if let Some(dst) = self.bitmaps.get_mut(&target) { state.draw_bitmap(dst, img, at.0 as f32, at.1 as f32, &PaintData::default()); }
    }

    /// `ViewGroup.dispatchDraw`.
    fn mini_children(&mut self, canvas: u32, view: u32) -> Result<(), VmError> {
        let kids: Vec<(u32, i32)> = self.find_view_node_mut(view).map_or(vec![], |n| n.children.iter().map(|c| (c.handle, c.visibility)).collect());
        if kids.is_empty() { return Ok(()); }
        self.mini_layout_animation(view, &kids)?;
        if self.mini_is(view, LIST) {
            let chosen = self.obj_field(view, LIST, "mini:chosen", "I") as i32 - 1;
            if let Some(n) = self.find_view_node_mut(view) {
                for (i, c) in n.children.iter_mut().filter(|c| c.class == "Landroid/widget/CheckedTextView;").enumerate() { c.checked = i as i32 == chosen; }
            }
        }
        let own = self.mini_own(view, "drawChild", DRAW_CHILD);
        for (child, visibility) in kids {
            if child == 0 || visibility != 0 { continue; }
            if own {
                let now = self.uptime_ns() / 1_000_000;
                self.call_instance(view, "drawChild", DRAW_CHILD, &[view, canvas, child, now as u32, (now >> 32) as u32])?;
            } else {
                self.mini_child(canvas, view, child)?;
            }
        }
        if self.mini_is(view, "Landroid/widget/ListView;") { self.mini_dividers(canvas, view); }
        Ok(())
    }

    /// Las rayas entre las filas de un `ListView`.
    fn mini_dividers(&mut self, canvas: u32, view: u32) {
        let Some(n) = self.find_view_node_mut(view) else { return };
        let (b, tall) = (n.bounds, n.divider_height);
        if tall <= 0 { return; }
        let color = n.divider_color.unwrap_or(0xff33_3333);
        let rows: Vec<i32> = n.children.iter().filter(|c| c.visibility == 0 && c.bounds.3 > 0).map(|c| c.bounds.1 + c.bounds.3 - b.1).filter(|y| (0..b.3).contains(y)).collect();
        for y in rows {
            let mut line = ViewNode::new(VIEW);
            line.background = Some(color);
            line.bounds = (0, 0, b.2, tall.min(b.3 - y));
            self.mini_put(canvas, &line, (0, y));
        }
    }

    /// `ViewGroup.drawChild`: dice si el hijo sigue moviéndose.
    fn mini_child(&mut self, canvas: u32, parent: u32, child: u32) -> Result<bool, VmError> {
        // Las filas de una lista no se salen de ella.
        let Some((from, clips)) = self.find_view_node_mut(parent).map(|n| (n.bounds, n.adapter_view || n.class.ends_with("ScrollView;"))) else { return Ok(false) };
        let Some(n) = self.find_view_node_mut(child) else { return Ok(false) };
        let (b, s) = (n.bounds, (n.scroll_x, n.scroll_y));
        let moves = n.anim_dx != 0.0 || n.anim_dy != 0.0 || n.anim_sx != 1.0 || n.anim_sy != 1.0 || n.anim_rotate_deg != 0.0;
        let alpha = n.anim_alpha.clamp(0.0, 1.0);
        let pivot = (n.anim_pivot_x, n.anim_pivot_y);
        let m = moves.then(|| Matrix2D::translate(pivot.0 + n.anim_dx, pivot.1 + n.anim_dy)
            .multiply(Matrix2D::rotate_deg(n.anim_rotate_deg))
            .multiply(Matrix2D::scale(n.anim_sx.max(0.001), n.anim_sy.max(0.001)))
            .multiply(Matrix2D::translate(-pivot.0, -pivot.1)));
        let running = moves || alpha < 0.999;
        if b.2 <= 0 || b.3 <= 0 || alpha <= 0.001 { return Ok(running); }
        let target = self.canvas_draw_target(canvas).0;
        let Some(size) = self.bitmaps.get(&target).map(|i| (i.width, i.height)) else { return Ok(running) };
        let state = self.canvas_states.entry(canvas).or_default();
        let count = state.save();
        if clips { state.clip_rect(0.0, 0.0, from.2 as f32, from.3 as f32, gui::RegionOp::Intersect); }
        state.translate((b.0 - from.0) as f32, (b.1 - from.1) as f32);
        if let Some(m) = m { state.concat(m); }
        // Fuera del lienzo no hay nada que pintar (páginas vecinas).
        let (l, t, r, d) = state.matrix.map_rect_bounds(0.0, 0.0, b.2 as f32, b.3 as f32);
        state.translate(-s.0 as f32, -s.1 as f32);
        let seen = r > 0.0 && d > 0.0 && l < size.0 as f32 && t < size.1 as f32;
        let done = if !seen { Ok(()) } else if alpha >= 0.999 { self.mini_draw(canvas, child) } else if self.bitmaps.get(&target).is_some_and(crate::record::is_canvas) {
            // Anotando: una capa con esa transparencia, que la mezcle la GPU.
            let blank = GuiImage { width: size.0, height: size.1, pixels: vec![], nine_patch: false, shape: None };
            crate::record::on_canvas(&blank, |fb| fb.begin_layer());
            let r = self.mini_draw(canvas, child);
            let all = (0, 0, size.0 as i32, size.1 as i32);
            crate::record::on_canvas(&blank, |fb| fb.end_layer([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], all, all, alpha));
            r
        } else {
            let under = self.bitmaps.insert(target, GuiImage::new(size.0, size.1, 0));
            let r = self.mini_draw(canvas, child);
            if let (Some(mut under), Some(layer)) = (under, self.bitmaps.remove(&target)) {
                let paint = PaintData { color: ((alpha * 255.0).round() as u32) << 24, ..Default::default() };
                gui::Canvas2D::new().draw_bitmap(&mut under, &layer, 0.0, 0.0, &paint);
                self.bitmaps.insert(target, under);
            }
            r
        };
        self.canvas_states.entry(canvas).or_default().restore_to_count(count);
        done.map(|_| running)
    }

    /// Reparte la animación de entrada de un grupo entre sus hijos.
    fn mini_layout_animation(&mut self, view: u32, kids: &[(u32, i32)]) -> Result<(), VmError> {
        let state = self.obj_field(view, VIEW, "mini:controllerState", "I");
        if state == 0 { return Ok(()); }
        let controller = self.obj_field(view, VIEW, "mini:controller", CONTROLLER);
        let listener = self.obj_field(view, VIEW, "mini:controllerListener", ANIM_LISTENER);
        let seen: Vec<u32> = kids.iter().filter(|k| k.0 != 0 && k.1 == 0).map(|k| k.0).collect();
        if state == 1 {
            self.set_obj_field(view, VIEW, "mini:controllerState", "I", 2);
            let mut used = vec![];
            for (i, child) in seen.iter().enumerate() {
                self.set_obj_field(*child, VIEW, "mini:index", "I", i as u32);
                if let Outcome::ReturnObject(lp @ 1..) = self.call_instance(*child, "getLayoutParams", "()Landroid/view/ViewGroup$LayoutParams;", &[*child])? {
                    const PARAMS: &str = "Landroid/view/animation/LayoutAnimationController$AnimationParameters;";
                    let p = self.alloc_object(PARAMS)?;
                    self.set_obj_field(p, PARAMS, "count", "I", seen.len() as u32);
                    self.set_obj_field(p, PARAMS, "index", "I", i as u32);
                    self.set_obj_field(lp, "Landroid/view/ViewGroup$LayoutParams;", "layoutAnimationParameters", PARAMS, p);
                }
                let delay = match self.call_instance(controller, "getDelayForView", "(Landroid/view/View;)J", &[controller, *child])? { Outcome::ReturnWide(v) => v, _ => 0 };
                let mut anim = self.obj_field(controller, CONTROLLER, "mAnimation", ANIM);
                if anim == 0 { continue; }
                if used.contains(&anim) {
                    let class = self.object_class(anim).unwrap_or(ANIM).to_string();
                    let fields = self.object(anim).map(|o| o.fields.clone());
                    anim = self.alloc_object(&class)?;
                    if let Some(f) = fields { self.heap[anim as usize - 1].fields = f; }
                } else {
                    let own = self.mini_long(anim, "getStartOffset");
                    self.call_instance(anim, "setStartOffset", "(J)V", &[anim, (own + delay) as u32, ((own + delay) >> 32) as u32])?;
                }
                used.push(anim);
                self.call_instance(*child, "startAnimation", "(Landroid/view/animation/Animation;)V", &[*child, anim])?;
            }
            if listener != 0 { self.call_instance(listener, "onAnimationStart", "(Landroid/view/animation/Animation;)V", &[listener, 0])?; }
            self.sync_animations();
            self.force_render = true;
            return Ok(());
        }
        let busy = seen.iter().any(|c| {
            let anim = self.obj_field(*c, VIEW, "mAnimation", ANIM);
            let class = self.object_class(anim).unwrap_or(ANIM).to_string();
            anim != 0 && self.obj_field(anim, &class, "anim:endFired", "I") == 0
        });
        self.next_frame = true;
        if !busy {
            self.set_obj_field(view, VIEW, "mini:controllerState", "I", 0);
            for c in seen { self.call_instance(c, "clearAnimation", "()V", &[c])?; }
            if listener != 0 { self.call_instance(listener, "onAnimationEnd", "(Landroid/view/animation/Animation;)V", &[listener, 0])?; }
        }
        Ok(())
    }

    // ---- Fondo de pantalla ----

    fn mini_wallpaper_file(&self) -> std::path::PathBuf { self.data_root().join("system").join("fondo-mini.raw") }

    /// Cambia el fondo del escritorio y del bloqueo, y lo recuerda.
    fn mini_set_wallpaper(&mut self, img: Option<GuiImage>) {
        let file = self.mini_wallpaper_file();
        let saved = match &img {
            Some(i) => {
                let mut b = Vec::with_capacity(8 + i.pixels.len() * 4);
                for n in [i.width as u32, i.height as u32].iter().chain(&i.pixels) { b.extend(n.to_le_bytes()); }
                file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&file, b))
            }
            None => match std::fs::remove_file(&file) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) },
        };
        if let Err(e) = saved { self.log_framework(format!("fondo de pantalla sin guardar: {e}")); }
        self.log_framework("fondo de pantalla cambiado".into());
        // Una imagen quita el animado, como en Android.
        self.set_live_wallpaper(None);
        gui::mini::set_wallpaper(img.map(Arc::new));
        self.mini.scaled = None;
        self.force_render = true;
    }

    /// El que se eligió la otra vez.
    fn mini_load_wallpaper(&mut self) {
        let Ok(b) = std::fs::read(self.mini_wallpaper_file()) else { return };
        let word = |i: usize| b.get(i * 4..i * 4 + 4).map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        let (width, height) = (word(0) as usize, word(1) as usize);
        if width == 0 || height == 0 || width > 8192 || height > 8192 || b.len() != 8 + width * height * 4 { return; }
        let pixels = b[8..].chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        gui::mini::set_wallpaper(Some(Arc::new(GuiImage { width, height, pixels, nine_patch: false, shape: None })));
        self.mini.scaled = None;
    }

    // ---- Sonido ----

    /// `AudioManager.playSoundEffect`: el toque de Samsung, salvo en silencio
    /// o con los sonidos quitados en Ajustes.
    pub(crate) fn touch_sound(&mut self) {
        if let Some(pcm) = self.mini.touch.clone() { self.effect(&pcm, "TW_Touch"); }
    }

    fn effect(&mut self, pcm: &sound::Pcm, name: &str) {
        if self.services.ringer_mode != 2 || self.settings_get("system", "sound_effects_enabled").as_deref() == Some("0") { return; }
        sound::effect(pcm);
        self.log_framework(format!("sonido: {name}"));
    }

    pub(crate) fn mini_lock_sound(&mut self, locks: bool) {
        if let Some(pcm) = self.mini.lock[usize::from(!locks)].clone() { self.effect(&pcm, if locks { "Lock" } else { "Unlock" }); }
    }

    /// Una tecla del teclado en pantalla.
    pub(crate) fn key_sound(&mut self, key: gui::KeyHit) {
        let which = match key {
            gui::KeyHit::Space => 1,
            gui::KeyHit::Backspace => 2,
            gui::KeyHit::Enter => 3,
            _ => 0,
        };
        if let Some(pcm) = self.mini.keys[which].clone() { self.effect(&pcm, "tecla"); }
    }

    /// Lo mismo desde una vista, que puede tener su sonido quitado.
    pub(crate) fn view_touch_sound(&mut self, view: u32) {
        if self.mini.touch.is_some() && self.obj_field(view, VIEW, "mini:mute", "Z") == 0 { self.touch_sound(); }
    }

    // ---- Dedo ----

    /// `None` si el gesto no es de TouchWiz.
    pub(crate) fn mini_touch(&mut self, phase: u8, x: i32, y: i32) -> Option<bool> {
        if !self.mini.on { return None; }
        self.live_touch(phase, x, y);
        if gui::mini_keys::finger((phase != 2 && self.keyboard_open()).then_some((x, y))) && self.keyboard_open() { self.force_render = true; }
        if phase == 0 {
            self.mini.chain.clear();
            self.mini.pressed = None;
            (self.mini.passed, self.mini.disallow, self.mini.scroll) = (false, false, None);
            self.mini.down = (x, y);
            if !self.mini_home_on_top() || !self.home_free(x, y) { return None; }
            let (x, y) = self.mini_to_app((x, y));
            self.mini.down = (x, y);
            self.touch_down_at = self.uptime_ns();
            let root = self.content_view.as_ref()?.handle;
            self.mini.by_activity = false;
            if let Some(top) = self.activity_stack.last().map(|r| r.handle).filter(|h| self.mini_own(*h, "onUserInteraction", "()V")) {
                if let Err(e) = self.call_instance(top, "onUserInteraction", "()V", &[top]) { let why = self.describe_error(&e); self.log_framework(format!("onUserInteraction: {why}")); }
            }
            self.mini_down(root, x, y);
            self.force_render = true;
            if self.mini.passed { self.mini.chain.clear(); return Some(false); }
            if self.mini.chain.is_empty() { self.mini.by_activity = self.mini_activity_touch(0, x, y); }
            return Some(!self.mini.chain.is_empty() || self.mini.by_activity);
        }
        let (x, y) = self.mini_to_app((x, y));
        if let Some((x0, y0, last)) = self.mini.scroll {
            self.mini.scroll = (phase == 1).then_some((x0, y0, y));
            self.scroll_at(x0, y0, last - y);
            return Some(true);
        }
        if self.mini.by_activity {
            self.mini.by_activity = phase == 1;
            self.mini_activity_touch(if phase == 1 { 2 } else { 1 }, x, y);
            self.force_render = true;
            return Some(true);
        }
        if self.mini.chain.is_empty() { return None; }
        let action = if !self.mini_home_on_top() || self.is_locked() { 3 } else if phase == 1 { 2 } else { 1 };
        self.mini_step(action, x, y);
        if action != 2 {
            self.mini.chain.clear();
            self.mini.pressed = None;
            // Lo que la pulsación haya cambiado de sitio también se suelta.
            fn let_go(n: &mut ViewNode) { n.pressed = false; n.children.iter_mut().for_each(let_go); }
            if let Some(root) = self.content_view.as_mut() { let_go(root); }
        }
        self.force_render = true;
        Some(true)
    }

    /// `Activity.onTouchEvent`: le llega lo que no ha querido ninguna vista.
    /// La Cámara enseña y esconde así sus mandos.
    fn mini_activity_touch(&mut self, action: u32, x: i32, y: i32) -> bool {
        let Some(top) = self.activity_stack.last().map(|r| r.handle).filter(|h| self.mini_own(*h, "onTouchEvent", TOUCH)) else { return false };
        let Some(root) = self.content_view.as_ref().map(|r| r.handle) else { return false };
        let Some(event) = self.touch_event(root, action, x, y) else { return false };
        match self.call_instance(top, "onTouchEvent", TOUCH, &[top, event]) {
            Ok(Outcome::ReturnInt(v)) => v != 0,
            Ok(_) => false,
            Err(e) => { let why = self.describe_error(&e); self.log_framework(format!("onTouchEvent de la actividad: {why}")); false }
        }
    }

    fn mini_down(&mut self, view: u32, x: i32, y: i32) -> bool {
        let Some(root) = self.content_view.as_ref() else { return false };
        let Some(node) = root.find_by_handle_ref(view) else { return false };
        // Una cuadrícula que se queda los toques (los menús de la Cámara) no se
        // desplaza con el dedo: es un grupo más y deciden sus botones.
        if node.adapter_view && !self.mini_own(view, "onTouchEvent", TOUCH) { self.mini.passed = true; return true; }
        let kids: Vec<u32> = node.children.iter().rev()
            .filter(|c| c.handle != 0 && c.visibility == 0)
            .filter(|c| gui::point_in(root, c.handle, x, y).is_some_and(|p| p.0 >= 0 && p.1 >= 0 && p.0 < c.bounds.2 && p.1 < c.bounds.3))
            .map(|c| c.handle).collect();
        // Un grupo sin hijos bajo el dedo también se entera (CellLayout apunta la celda).
        if !self.send_touch(view, "onInterceptTouchEvent", 0, x, y) {
            for k in kids {
                if self.mini_down(k, x, y) { self.mini.chain.insert(0, view); return true; }
            }
        }
        if !self.mini_give(view, 0, x, y) { return false; }
        self.mini.chain = vec![view];
        true
    }

    fn mini_step(&mut self, action: u32, x: i32, y: i32) {
        let chain = self.mini.chain.clone();
        let Some((&target, above)) = chain.split_last() else { return };
        // `ScrollView.onInterceptTouchEvent`: el arrastre es suyo.
        let (x0, y0) = self.mini.down;
        if action == 2 && !self.mini.disallow && (y - y0).abs() > gui::dp(16.0) && above.iter().any(|h| self.mini_is(*h, SCROLL)) {
            self.mini_give(target, 3, x, y);
            self.mini.chain.clear();
            self.mini.scroll = Some((x0, y0, y));
            return;
        }
        if !self.mini.disallow && action != 3 {
            if let Some(i) = above.iter().position(|h| self.send_touch(*h, "onInterceptTouchEvent", action, x, y)) {
                self.mini_give(target, 3, x, y);
                self.mini.chain.truncate(i + 1);
                return;
            }
        }
        self.mini_give(target, action, x, y);
    }

    fn mini_give(&mut self, view: u32, action: u32, x: i32, y: i32) -> bool {
        let Some(event) = self.touch_event(view, action, x, y) else { return false };
        let listener = self.content_view.as_ref().and_then(|r| r.find_by_handle_ref(view)).map_or(0, |n| n.on_touch_listener);
        let mut call = |vm: &mut Vm, h: u32, name: &str, sig: &str, args: &[u32]| match vm.call_instance(h, name, sig, args) {
            Ok(Outcome::ReturnInt(v)) => v != 0,
            Ok(_) => false,
            Err(e) => {
                let why = vm.describe_error(&e);
                vm.log_framework(format!("TouchWiz: {name} falló: {why}"));
                // Un toque que acaba en error casi siempre es una app que no arranca.
                if action == 1 {
                    println!("la app no ha podido abrirse: {why}");
                    vm.toast_text = Some("Esta aplicación todavía no puede abrirse".into());
                    vm.toast_until = Some((0, std::time::Instant::now() + std::time::Duration::from_millis(3500)));
                    vm.force_render = true;
                }
                false
            }
        };
        (listener != 0 && call(self, listener, "onTouch", "(Landroid/view/View;Landroid/view/MotionEvent;)Z", &[listener, view, event]))
            || call(self, view, "onTouchEvent", TOUCH, &[view, event])
    }

    /// `View.onTouchEvent`: pulsar, soltar y mantener.
    fn mini_view_touch(&mut self, view: u32, event: u32) -> Result<bool, VmError> {
        const MOTION: &str = "Landroid/view/MotionEvent;";
        if self.mini_is(view, mini_bars::SEEK) {
            let action = self.obj_field(event, MOTION, "mAction", "I") & 0xff;
            let x = f32::from_bits(self.obj_field(event, MOTION, "mX", "F")) as i32;
            // El arrastre es suyo: ni una lista ni un ScrollView se lo quitan.
            if action == 0 { self.mini.disallow = true; }
            return self.mini_seek_touch(view, action, x);
        }
        let long = self.obj_field(view, VIEW, "mini:onLongClick", LONG_LISTENER) != 0;
        let click = self.obj_field(view, VIEW, "mOnClickListener", "Landroid/view/View$OnClickListener;");
        let Some(n) = self.find_view_node_mut(view) else { return Ok(false) };
        if click != 0 { n.on_click_listener = click; }
        if !(n.clickable || n.on_click_listener != 0 || long) { return Ok(false); }
        let (w, h) = (n.bounds.2, n.bounds.3);
        let at = |vm: &Vm, f| f32::from_bits(vm.obj_field(event, MOTION, f, "F")) as i32;
        let (x, y) = (at(self, "mX"), at(self, "mY"));
        match self.obj_field(event, MOTION, "mAction", "I") & 0xff {
            0 => {
                self.mini.pressed = Some(Press { view, since: std::time::Instant::now(), long: false });
                self.mini_pressed(view, true);
            }
            1 => {
                let held = self.mini.pressed.take_if(|p| p.view == view);
                self.mini_pressed(view, false);
                if held.is_some_and(|p| !p.long) { self.call_instance(view, "performClick", "()Z", &[view])?; }
            }
            2 => {
                let slop = gui::dp(16.0);
                let away = x < -slop || y < -slop || x >= w + slop || y >= h + slop;
                if away && self.mini.pressed.take_if(|p| p.view == view).is_some() { self.mini_pressed(view, false); }
            }
            _ => {
                self.mini.pressed.take_if(|p| p.view == view);
                self.mini_pressed(view, false);
            }
        }
        Ok(true)
    }

    fn mini_pressed(&mut self, view: u32, on: bool) {
        let Some(n) = self.find_view_node_mut(view) else { return };
        if n.pressed == on { return; }
        n.pressed = on;
        self.force_render = true;
        if self.mini_own(view, "drawableStateChanged", "()V") { let _ = self.call_instance(view, "drawableStateChanged", "()V", &[view]); }
    }

    /// En cada vuelta: la pulsación larga salta sola con el dedo quieto.
    pub(crate) fn mini_tick(&mut self) {
        if self.mini.on && !std::mem::replace(&mut self.mini.wallpaper_read, true) { self.mini_load_wallpaper(); self.volume_apply(); }
        if self.mini.on {
            // MINI_ARBOL=1: la colocación genérica del motor, para comparar.
            // Las páginas web son un árbol propio del motor: las coloca y pinta él.
            fn web(n: &ViewNode, is: &dyn Fn(&str) -> bool) -> bool { n.visibility == 0 && (is(&n.class) || n.children.iter().any(|c| web(c, is))) }
            let classic = std::env::var_os("MINI_ARBOL").is_none()
                && !self.content_view.as_ref().is_some_and(|r| web(r, &|c| self.class_is(c, "Landroid/webkit/WebView;")));
            if classic != self.mini.classic { self.mini.classic = classic; self.services.layout_requested = true; }
        }
        // Una tira recién llena empieza con el primero elegido.
        if self.mini.on {
            fn strips(n: &ViewNode, out: &mut Vec<u32>) {
                if n.class == "Landroid/widget/Gallery;" && n.gallery_position < 0 && !n.children.is_empty() { out.push(n.handle); }
                for c in &n.children { strips(c, out); }
            }
            let mut new = vec![];
            if let Some(root) = self.content_view.as_ref() { strips(root, &mut new); }
            for g in new {
                if let Err(e) = self.call_instance(g, "setSelection", "(I)V", &[g, 0]) {
                    let why = self.describe_error(&e);
                    self.log_framework(format!("Gallery: {why}"));
                }
                self.services.layout_requested = true;
            }
        }
        if !self.mini_news.is_empty() && self.mini_desktop_in_front() {
            for (action, package) in std::mem::take(&mut self.mini_news) { self.inst_broadcast(&action, &package); }
        }
        if !self.mini_opening.is_empty() { self.mini_open_dialogs(); }
        if !self.mini_closing.is_empty() { self.mini_close_dialogs(); }
        self.mini_window_room();
        if self.mini.on { self.mini_check_title(); }
        let Some(p) = &self.mini.pressed else { return };
        if p.long || p.since.elapsed() < LONG_PRESS { return; }
        // El aviso sube por los padres hasta quien tenga la pulsación larga.
        let mut path = self.mini.chain.clone();
        if path.last() != Some(&p.view) { path.push(p.view); }
        if let Some(p) = &mut self.mini.pressed { p.long = true; }
        let view = *path.last().unwrap_or(&0);
        match self.call_instance(view, "performLongClick", "()Z", &[view]) {
            Ok(Outcome::ReturnInt(0)) => if let Some(p) = &mut self.mini.pressed { p.long = false; p.since = std::time::Instant::now() + std::time::Duration::from_secs(3600); },
            Ok(_) => self.mini_pressed(view, false),
            Err(e) => { let why = self.describe_error(&e); self.log_framework(format!("TouchWiz: pulsación larga: {why}")); }
        }
        self.force_render = true;
    }
}
