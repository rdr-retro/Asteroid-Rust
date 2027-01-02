//! Elegir: la lista de «¿con qué app?» de Android (`Intent.createChooser`) y lo
//! que necesita el selector de fondos animados del teléfono: qué fondo es cada
//! uno (`WallpaperInfo`), verlo antes de ponerlo y dejarlo puesto.
use super::*;

const OBJ: &str = "Ljava/lang/Object;";
const STR: &str = "Ljava/lang/String;";
const INTENT: &str = "Landroid/content/Intent;";
const CONTEXT: &str = "Landroid/content/Context;";
const ACTIVITY: &str = "Landroid/app/Activity;";
const BUILDER: &str = "Landroid/app/AlertDialog$Builder;";
const LIST: &str = "Ljava/util/ArrayList;";
const RESOLVE: &str = "Landroid/content/pm/ResolveInfo;";
const DRAWABLE: &str = "Landroid/graphics/drawable/Drawable;";
const TEXT: &str = "Ljava/lang/CharSequence;";
/// Las filas de la lista, que también atienden al toque.
const ROWS: &str = "Lcom/android/internal/app/ResolverActivity$ResolveListAdapter;";
/// `R.layout.resolve_list_item`, su dibujo y su texto.
const ROW: (u32, u32, u32) = (0x0109_0054, 0x0102_0006, 0x0102_0014);

const INFO: &str = "Landroid/app/WallpaperInfo;";
const MANAGER: &str = "Landroid/app/IWallpaperManager;";
const REMOTE: &str = "Landroid/service/wallpaper/IWallpaperService;";
const REMOTE_STUB: &str = "Landroid/service/wallpaper/IWallpaperService$Stub;";
const ENGINE: &str = "Landroid/service/wallpaper/IWallpaperEngine;";
const CONNECTION: &str = "Landroid/service/wallpaper/IWallpaperConnection$Stub;";
pub(crate) const PICKER: &str = "com.android.wallpaper.livepicker";

pub(crate) fn ours(d: &str) -> bool { matches!(d, ROWS | INFO | MANAGER | REMOTE | REMOTE_STUB | ENGINE | CONNECTION) }

impl Vm {
    pub(crate) fn register_livepick(&mut self) {
        let list = |m: &[(&str, &str, u32)]| m.iter().map(|(n, s, f)| MethodInfo { name: (*n).into(), access_flags: *f, signature: (*s).into(), kind: MethodKind::Native(NativeFn::MiniFn) }).collect::<Vec<_>>();
        let put = |vm: &mut Vm, class: &str, sup: &str, methods| { vm.classes.insert(class.into(), ClassInfo { descriptor: class.into(), superclass: Some(sup.into()), static_fields: vec![], instance_fields: vec![], methods }); };
        put(self, ROWS, "Landroid/widget/BaseAdapter;", list(&[("getCount", "()I", 1), ("getItem", "(I)Ljava/lang/Object;", 1), ("getItemId", "(I)J", 1), ("getView", "(ILandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;", 1), ("onClick", "(Landroid/content/DialogInterface;I)V", 1)]));
        put(self, INFO, OBJ, list(&[("<init>", "(Landroid/content/Context;Landroid/content/pm/ResolveInfo;)V", 1), ("getPackageName", "()Ljava/lang/String;", 1), ("getServiceName", "()Ljava/lang/String;", 1), ("getSettingsActivity", "()Ljava/lang/String;", 1),
            ("getComponent", "()Landroid/content/ComponentName;", 1), ("loadLabel", "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;", 1), ("loadIcon", "(Landroid/content/pm/PackageManager;)Landroid/graphics/drawable/Drawable;", 1),
            ("loadThumbnail", "(Landroid/content/pm/PackageManager;)Landroid/graphics/drawable/Drawable;", 1), ("loadDescription", "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;", 1), ("loadAuthor", "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;", 1)]));
        put(self, MANAGER, OBJ, list(&[("setWallpaperComponent", "(Landroid/content/ComponentName;)V", 1), ("getWallpaperInfo", "()Landroid/app/WallpaperInfo;", 1), ("clearWallpaper", "()V", 1)]));
        put(self, REMOTE, OBJ, list(&[("attach", "(Landroid/service/wallpaper/IWallpaperConnection;Landroid/os/IBinder;IZII)V", 1)]));
        put(self, REMOTE_STUB, REMOTE, list(&[("asInterface", "(Landroid/os/IBinder;)Landroid/service/wallpaper/IWallpaperService;", 9)]));
        put(self, ENGINE, OBJ, list(&[("setVisibility", "(Z)V", 1), ("dispatchPointer", "(Landroid/view/MotionEvent;)V", 1), ("setDesiredSize", "(II)V", 1), ("dispatchWallpaperCommand", "(Ljava/lang/String;IIILandroid/os/Bundle;)V", 1), ("destroy", "()V", 1)]));
        put(self, CONNECTION, "Landroid/os/Binder;", list(&[("<init>", "()V", 1), ("asBinder", "()Landroid/os/IBinder;", 1)]));
        self.mini_add("Landroid/app/WallpaperManager;", "getIWallpaperManager", "()Landroid/app/IWallpaperManager;", 1);
    }

    fn pick_text(&self, h: u32, class: &str, field: &str) -> String { self.string_value(self.obj_field(h, class, field, STR)).unwrap_or("").to_string() }

    pub(crate) fn livepick_call(&mut self, declaring: &str, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let (me, void) = (a(0), Ok(Outcome::ReturnVoid));
        let object = |h: u32| Ok(Outcome::ReturnObject(h));
        if declaring == ROWS { return self.pick_rows(args, name); }
        match (declaring, name) {
            (INFO, "<init>") => {
                let service = self.obj_field(a(2), RESOLVE, "serviceInfo", "Landroid/content/pm/ServiceInfo;");
                const ITEM: &str = "Landroid/content/pm/PackageItemInfo;";
                let (package, class) = (self.pick_text(service, ITEM, "packageName"), self.pick_text(service, ITEM, "name"));
                self.pick_describe(me, &package, &class);
                void
            }
            (INFO, "getPackageName") => object(self.obj_field(me, INFO, "mini:package", STR)),
            (INFO, "getServiceName") => object(self.obj_field(me, INFO, "mini:class", STR)),
            (INFO, "getSettingsActivity") => object(self.obj_field(me, INFO, "mini:settings", STR)),
            (INFO, "getComponent") => { let (p, c) = (self.pick_text(me, INFO, "mini:package"), self.pick_text(me, INFO, "mini:class")); self.make_component_name(&p, &c).map(Outcome::ReturnObject) }
            (INFO, "loadLabel") => {
                let p = self.pick_text(me, INFO, "mini:package");
                let label = self.installed_packages.iter().find(|i| i.package == p).map_or(p, |i| i.label.clone());
                object(self.alloc_string(&label))
            }
            (INFO, "loadDescription" | "loadAuthor") => object(self.alloc_string("")),
            (INFO, "loadThumbnail" | "loadIcon") => {
                let (p, id) = (self.pick_text(me, INFO, "mini:package"), self.obj_field(me, INFO, "mini:thumbnail", "I"));
                if id == 0 || name == "loadIcon" { return object(0); }
                let app = self.ensure_application(&p)?;
                self.as_package(&p, |vm| {
                    let Outcome::ReturnObject(res) = vm.call_instance(app, "getResources", "()Landroid/content/res/Resources;", &[app])? else { return Ok(Outcome::ReturnObject(0)) };
                    vm.call_instance(res, "getDrawable", "(I)Landroid/graphics/drawable/Drawable;", &[res, id])
                })
            }
            (MANAGER, "setWallpaperComponent") => {
                let Outcome::ReturnObject(s) = (if a(1) == 0 { Outcome::ReturnObject(0) } else { self.call_instance(a(1), "flattenToString", "()Ljava/lang/String;", &[a(1)])? }) else { return void };
                let which = self.string_value(s).map(|s| s.replace("/.", &format!("/{}.", s.split('/').next().unwrap_or(""))));
                self.set_live_wallpaper(which.as_deref());
                void
            }
            (MANAGER, "getWallpaperInfo") => self.live_info().map(Outcome::ReturnObject),
            (MANAGER, _) => { self.set_live_wallpaper(None); void }
            (REMOTE_STUB, "asInterface") => object(me),
            (REMOTE, "attach") | (REMOTE_STUB, "attach") => {
                let which = self.pick_text(me, REMOTE, "mini:which");
                if let Err(e) = self.live_preview(&which) { let why = self.describe_error(&e); eprintln!("fondo animado {which}: {why}"); return void; }
                let engine = self.alloc_object(ENGINE)?;
                self.run_as_owner(&[a(1)], |vm| vm.call_instance(a(1), "attachEngine", "(Landroid/service/wallpaper/IWallpaperEngine;)V", &[a(1), engine])).map(|_| Outcome::ReturnVoid)
            }
            (ENGINE, "setVisibility") => { self.mini.live_shown = a(1) != 0; void }
            (ENGINE, "destroy") => { self.live_preview_end(); void }
            (CONNECTION, "asBinder") => object(me),
            _ => void,
        }
    }

    /// Lo que da `WallpaperService.onBind`.
    pub(crate) fn live_binder(&mut self, service: u32) -> Result<Outcome, VmError> {
        let class = self.object_class(service).unwrap_or("").to_string();
        let package = self.package_name.clone().unwrap_or_default();
        let h = self.alloc_object(REMOTE_STUB)?;
        let s = self.alloc_string(&format!("{package}/{class}"));
        self.set_obj_field(h, REMOTE, "mini:which", STR, s);
        Ok(Outcome::ReturnObject(h))
    }

    /// Paquete, clase, ajustes y miniatura, del XML que declara el fondo.
    fn pick_describe(&mut self, info: u32, package: &str, class: &str) {
        let (p, c) = (self.alloc_string(package), self.alloc_string(&crate::spaces::java_name(class)));
        self.set_obj_field(info, INFO, "mini:package", STR, p);
        self.set_obj_field(info, INFO, "mini:class", STR, c);
        let java = crate::spaces::java_name(class);
        let xml = self.component_meta.get(package).and_then(|v| v.iter().find(|(c, n, _)| crate::spaces::java_name(c) == java && n == "android.service.wallpaper")).and_then(|m| match m.2 { crate::MetaValue::Res(x) | crate::MetaValue::Ref(x) => Some(x), _ => None });
        let Some(xml) = xml else { return };
        let found = self.as_package(package, |vm| vm.own_resources().map(|p| p.xml_events(xml)).unwrap_or_default()).into_iter().find(|e| e.name == "wallpaper");
        for (_, name, value, _, data, _) in found.map(|e| e.attributes).unwrap_or_default() {
            match name.as_str() {
                "settingsActivity" => { let s = self.alloc_string(&value); self.set_obj_field(info, INFO, "mini:settings", STR, s); }
                "thumbnail" => self.set_obj_field(info, INFO, "mini:thumbnail", "I", data),
                _ => {}
            }
        }
    }

    /// `WallpaperManager.getWallpaperInfo`: el fondo animado puesto, o nada.
    pub(crate) fn live_info(&mut self) -> Result<u32, VmError> {
        let which = self.settings_get("system", mini_live::KEY).unwrap_or_default();
        let Some((package, class)) = which.split_once('/') else { return Ok(0) };
        let h = self.alloc_object(INFO)?;
        self.pick_describe(h, package, class);
        Ok(h)
    }

    // ---- «¿Con qué app?» ----

    /// `Intent.createChooser`: se apunta el título en lo que se va a abrir.
    pub(crate) fn mini_chooser_title(&mut self, intent: u32, title: u32) {
        if intent == 0 { return; }
        let text = match self.call_instance(title, "toString", "()Ljava/lang/String;", &[title]) { Ok(Outcome::ReturnObject(h)) if title != 0 => h, _ => self.alloc_string("") };
        self.set_obj_field(intent, INTENT, "mini:chooser", STR, text);
    }

    /// Si lo pueden abrir varias apps, pregunta con la lista del teléfono.
    pub(crate) fn mini_choose(&mut self, intent: u32, context: u32, code: i32) -> Result<bool, VmError> {
        let title = self.obj_field(intent, INTENT, "mini:chooser", STR);
        if !self.mini.on || title == 0 || self.on_worker() { return Ok(false); }
        self.set_obj_field(intent, INTENT, "mini:chooser", STR, 0);
        let mut found = self.declared_activity_matches(intent);
        found.dedup();
        if found.len() < 2 { return Ok(false); }
        // Como Android, por su nombre.
        let label = |vm: &Vm, p: &str| vm.installed_packages.iter().find(|i| i.package == p).map_or(String::new(), |i| i.label.to_lowercase());
        found.sort_by_key(|f| label(self, &f.0));
        let rows = self.alloc_object(ROWS)?;
        let kept = self.extra_gc_roots.len();
        self.extra_gc_roots.push(rows);
        let made = self.pick_open(rows, intent, context, code, title, &found);
        self.extra_gc_roots.truncate(kept);
        made.map(|_| true)
    }

    fn pick_open(&mut self, rows: u32, intent: u32, context: u32, code: i32, title: u32, found: &[(String, String)]) -> Result<(), VmError> {
        self.stamp_owner(rows);
        self.set_obj_field(rows, ROWS, "intent", INTENT, intent);
        self.set_obj_field(rows, ROWS, "context", CONTEXT, context);
        self.set_obj_field(rows, ROWS, "code", "I", code as u32);
        let list = self.alloc_object(LIST)?;
        self.set_obj_field(rows, ROWS, "list", LIST, list);
        self.call_instance(list, "<init>", "()V", &[list])?;
        for (package, class) in found {
            let info = self.make_declared_resolve_info(package, class)?;
            self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, info])?;
        }
        let top = self.top_activity();
        let builder = self.alloc_object(BUILDER)?;
        self.set_obj_field(rows, ROWS, "builder", BUILDER, builder);
        self.call_instance(builder, "<init>", "(Landroid/content/Context;)V", &[builder, top])?;
        self.call_instance(builder, "setTitle", "(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;", &[builder, title])?;
        self.call_instance(builder, "setAdapter", "(Landroid/widget/ListAdapter;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;", &[builder, rows, rows])?;
        self.call_instance(builder, "show", "()Landroid/app/AlertDialog;", &[builder])?;
        Ok(())
    }

    fn pick_rows(&mut self, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let me = a(0);
        let list = self.obj_field(me, ROWS, "list", LIST);
        let item = |vm: &mut Vm, i: u32| match vm.call_instance(list, "get", "(I)Ljava/lang/Object;", &[list, i]) { Ok(Outcome::ReturnObject(h)) => h, _ => 0 };
        match name {
            "getCount" => self.call_instance(list, "size", "()I", &[list]),
            "getItem" => Ok(Outcome::ReturnObject(item(self, a(1)))),
            "getItemId" => Ok(Outcome::ReturnWide(i64::from(a(1)))),
            "getView" => {
                let info = item(self, a(1));
                let top = self.top_activity();
                let mut view = a(2);
                if view == 0 {
                    let Outcome::ReturnObject(from) = self.call_static_sig("Landroid/view/LayoutInflater;", "from", "(Landroid/content/Context;)Landroid/view/LayoutInflater;", &[top])? else { return Ok(Outcome::ReturnObject(0)) };
                    let Outcome::ReturnObject(v) = self.call_instance(from, "inflate", "(ILandroid/view/ViewGroup;Z)Landroid/view/View;", &[from, ROW.0, a(3), 0])? else { return Ok(Outcome::ReturnObject(0)) };
                    view = v;
                }
                let Outcome::ReturnObject(pm) = self.call_instance(top, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[top])? else { return Ok(Outcome::ReturnObject(view)) };
                if let Outcome::ReturnObject(icon) = self.call_instance(info, "loadIcon", &format!("(Landroid/content/pm/PackageManager;){DRAWABLE}"), &[info, pm])? {
                    if let Outcome::ReturnObject(v) = self.call_instance(view, "findViewById", "(I)Landroid/view/View;", &[view, ROW.1])? { if v != 0 { self.call_instance(v, "setImageDrawable", &format!("({DRAWABLE})V"), &[v, icon])?; } }
                }
                if let Outcome::ReturnObject(text) = self.call_instance(info, "loadLabel", &format!("(Landroid/content/pm/PackageManager;){TEXT}"), &[info, pm])? {
                    if let Outcome::ReturnObject(v) = self.call_instance(view, "findViewById", "(I)Landroid/view/View;", &[view, ROW.2])? { if v != 0 { self.call_instance(v, "setText", &format!("({TEXT})V"), &[v, text])?; } }
                }
                // La segunda línea no se usa: si se queda, descentra la primera.
                if let Outcome::ReturnObject(v) = self.call_instance(view, "findViewById", "(I)Landroid/view/View;", &[view, 0x0102_0015])? { if v != 0 { self.call_instance(v, "setVisibility", "(I)V", &[v, 8])?; } }
                Ok(Outcome::ReturnObject(view))
            }
            _ => {
                let info = item(self, a(2));
                let act = self.obj_field(info, RESOLVE, "activityInfo", "Landroid/content/pm/ActivityInfo;");
                let of = |vm: &Vm, f| vm.pick_text(act, "Landroid/content/pm/ActivityInfo;", f);
                let (package, class) = (of(self, "packageName"), of(self, "name"));
                let intent = self.obj_field(me, ROWS, "intent", INTENT);
                let (context, code) = (self.obj_field(me, ROWS, "context", CONTEXT), self.obj_field(me, ROWS, "code", "I") as i32);
                let (p, c) = (self.alloc_string(&package), self.alloc_string(&class));
                self.call_instance(intent, "setClassName", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[intent, p, c])?;
                // Android lo abre después de cerrar la lista: aquí, lo mismo.
                if a(1) != 0 { self.call_instance(a(1), "dismiss", "()V", &[a(1)])?; }
                // Lo abre quien lo pidió, así que la respuesta también es suya.
                self.start_activity_for_result(intent, context, code)?;
                Ok(Outcome::ReturnVoid)
            }
        }
    }

    // ---- La ventana de una actividad ----

    /// `Activity.onAttachedToWindow`, una vez; y su contrario al cerrarse.
    pub(crate) fn mini_activity_attach(&mut self) {
        let Some((top, package)) = self.activity_stack.last().map(|r| (r.handle, r.package.clone())) else { return };
        if self.obj_field(top, ACTIVITY, "mini:attached", "Z") != 0 { return; }
        self.set_obj_field(top, ACTIVITY, "mini:attached", "Z", 1);
        if !self.mini_own(top, "onAttachedToWindow", "()V") { return; }
        if let Err(e) = self.as_package(&package, |vm| vm.call_instance(top, "onAttachedToWindow", "()V", &[top])) { let why = self.describe_error(&e); self.log_framework(format!("onAttachedToWindow: {why}")); }
    }

    pub(crate) fn mini_activity_detach(&mut self, act: u32) {
        if self.obj_field(act, ACTIVITY, "mini:attached", "Z") == 0 || !self.mini_own(act, "onDetachedFromWindow", "()V") { return; }
        self.set_obj_field(act, ACTIVITY, "mini:attached", "Z", 0);
        if let Err(e) = self.call_instance(act, "onDetachedFromWindow", "()V", &[act]) { let why = self.describe_error(&e); self.log_framework(format!("onDetachedFromWindow: {why}")); }
    }
}
