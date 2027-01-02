//! Ver los vídeos de la cámara: el `VideoView` y los botones del Galaxy Mini
//! son los del teléfono; aquí está lo que les falta debajo, quien lee el
//! archivo y pone cada imagen en su sitio. También sus miniaturas.
use super::*;
use crate::film::Reader;
use crate::gui::{self, GuiImage};

pub(crate) const PLAYER: &str = "Landroid/media/MediaPlayer;";
pub(crate) const BUTTONS: &str = "Landroid/widget/MediaController;";
pub(crate) const THUMBS: &str = "Landroid/provider/MediaStore$Video$Thumbnails;";
pub(crate) const THUMB_UTILS: &str = "Landroid/media/ThumbnailUtils;";
const HOLDER: &str = "Landroid/view/SurfaceHolder;";
const VIDEO: &str = "Landroid/widget/VideoView;";
const MANAGER: &str = "Landroid/view/WindowManager;";
const URI: &str = "Landroid/net/Uri;";
const STR: &str = "Ljava/lang/String;";

/// Un vídeo abierto por un `MediaPlayer`.
pub(crate) struct Movie { player: u32, holder: u32, reader: Reader, size: (usize, usize), shown: Option<usize>, ready: bool }
impl Movie { pub(crate) fn roots(&self) -> [u32; 2] { [self.player, self.holder] } }

fn first(path: &std::path::Path) -> Option<GuiImage> { Reader::open(path)?.jpeg(0).and_then(|j| pictures17::decode(&j, 1, false)).map(|p| p.image) }

impl Vm {
    pub(crate) fn mini_movie_methods(&mut self) {
        for (name, sig) in [
            ("setDataSource", "(Landroid/content/Context;Landroid/net/Uri;)V"), ("setDataSource", "(Landroid/content/Context;Landroid/net/Uri;Ljava/util/Map;)V"), ("setDataSource", "(Ljava/lang/String;)V"),
            ("setDisplay", "(Landroid/view/SurfaceHolder;)V"), ("prepare", "()V"), ("prepareAsync", "()V"), ("getVideoWidth", "()I"), ("getVideoHeight", "()I"), ("seekTo", "(I)V"),
            ("getMetadata", "(ZZ)Landroid/media/Metadata;"), ("suspend", "()Z"), ("resume", "()Z"), ("reset", "()V"), ("release", "()V"),
            ("setOnVideoSizeChangedListener", "(Landroid/media/MediaPlayer$OnVideoSizeChangedListener;)V"), ("setOnBufferingUpdateListener", "(Landroid/media/MediaPlayer$OnBufferingUpdateListener;)V"),
        ] { self.mini_add(PLAYER, name, sig, 1); }
        for name in ["isWMAEnabled", "isWMVEnabled"] { self.mini_add("Landroid/media/MediaFile;", name, "()Z", 9); }
        self.mini_add(BUTTONS, "initFloatingWindow", "()V", 2);
        self.mini_add(THUMBS, "getThumbnail", "(Landroid/content/ContentResolver;JILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;", 9);
        self.mini_add(THUMB_UTILS, "createVideoThumbnail", "(Ljava/lang/String;I)Landroid/graphics/Bitmap;", 9);
    }

    pub(crate) fn mini_movie_call(&mut self, declaring: &str, args: &[u32], sig: &str, name: &str, pc: usize) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let me = a(0);
        let void = Ok(Outcome::ReturnVoid);
        match (declaring, name) {
            (BUTTONS, _) => {
                // Su propia ventana, sin ventana: la vista misma se pone encima.
                let m = self.alloc_object(MANAGER)?;
                self.set_obj_field(me, BUTTONS, "mWindowManager", MANAGER, m);
                self.set_obj_field(me, BUTTONS, "mDecor", "Landroid/view/View;", me);
                return void;
            }
            (THUMBS, _) => {
                let id = u64::from(a(1)) | u64::from(a(2)) << 32;
                let path = match self.photo_path(&format!("content://media/external/video/media/{id}"), false) { Some(r) => r?, None => return Ok(Outcome::ReturnObject(0)) };
                return self.mini_movie_thumb(&path, a(3));
            }
            (THUMB_UTILS, _) => { let path = self.string_value(me).unwrap_or("").to_string(); return self.mini_movie_thumb(&self.host_path_for(&path), a(1)); }
            _ => {}
        }
        let pos = self.mini.movies.iter().position(|m| m.player == me);
        match (name, pos) {
            ("setDataSource", _) => {
                self.mini.movies.retain(|m| m.player != me);
                let (text, by_uri) = if sig.starts_with("(Ljava/lang/String;)") { (self.string_value(a(1)).unwrap_or("").to_string(), false) } else { (self.string_value(self.obj_field(a(2), URI, "mUri", STR)).unwrap_or("").to_string(), true) };
                let path = match self.photo_path(&text, false).filter(|_| by_uri) { Some(r) => r?, None => self.host_path_for(&gui_path(&text)) };
                let Some(mut reader) = Reader::open(&path) else {
                    let (args, sig) = if sig.contains("Map;") { (&args[..3], "(Landroid/content/Context;Landroid/net/Uri;)V") } else { (args, sig) };
                    return self.native_android_framework_fn(declaring, args, sig, name, pc);
                };
                let size = reader.jpeg(0).and_then(|j| pictures17::decode(&j, 1, true)).map_or((0, 0), |p| p.size);
                self.log_framework(format!("vídeo: {} de {}x{}, {} ms", path.display(), size.0, size.1, reader.length));
                // El reloj y los avisos los lleva el `MediaPlayer` del motor.
                let mine = self.alloc_string(&path.to_string_lossy());
                self.native_android_framework_fn(declaring, &[me, mine], "(Ljava/lang/String;)V", name, pc)?;
                if let Some(s) = self.services.media_players.get_mut(&me) { s.duration_ms = reader.length as i32; }
                self.mini.movies.push(Movie { player: me, holder: 0, reader, size, shown: None, ready: true });
                void
            }
            ("setDisplay", Some(i)) => { let m = &mut self.mini.movies[i]; (m.holder, m.shown) = (a(1), None); void }
            ("prepare" | "prepareAsync", Some(i)) => {
                if let Some(s) = self.services.media_players.get_mut(&me) { s.prepared = true; }
                // El aviso, después: quien lo pide aún está apuntando que espera.
                self.mini.movies[i].ready = name == "prepare";
                void
            }
            ("getVideoWidth", i) => Ok(Outcome::ReturnInt(i.map_or(0, |i| self.mini.movies[i].size.0 as i32))),
            ("getVideoHeight", i) => Ok(Outcome::ReturnInt(i.map_or(0, |i| self.mini.movies[i].size.1 as i32))),
            ("seekTo", Some(i)) => { self.mini.movies[i].shown = None; self.native_android_framework_fn(declaring, args, sig, name, pc) }
            ("release" | "reset", i) => { if let Some(i) = i { self.mini.movies.remove(i); } self.native_android_framework_fn(declaring, args, sig, name, pc) }
            ("getMetadata", _) => Ok(Outcome::ReturnObject(0)),
            ("suspend" | "resume", _) => Ok(Outcome::ReturnInt(0)),
            ("setDisplay" | "setOnVideoSizeChangedListener" | "setOnBufferingUpdateListener", _) => void,
            _ => self.native_android_framework_fn(declaring, args, sig, name, pc),
        }
    }

    /// La primera imagen; la pequeña (`MICRO_KIND`), cuadrada.
    fn mini_movie_thumb(&mut self, path: &std::path::Path, kind: u32) -> Result<Outcome, VmError> {
        let Some(img) = first(path) else { return Ok(Outcome::ReturnObject(0)) };
        let img = if kind == 3 {
            let side = img.width.min(img.height);
            let (x, y) = ((img.width - side) / 2, (img.height - side) / 2);
            let pixels = (0..side).flat_map(|r| img.pixels[(y + r) * img.width + x..][..side].iter().copied()).collect();
            GuiImage { width: side, height: side, pixels, nine_patch: false, shape: None }.resized(96, 96)
        } else { let w = img.width.min(512); let h = (img.height * w / img.width.max(1)).max(1); img.resized(w, h) };
        self.make_bitmap(img).map(Outcome::ReturnObject)
    }

    /// Avisa de que está listo y pone la imagen que toca.
    pub(crate) fn mini_movie_tick(&mut self) {
        for i in 0..self.mini.movies.len() {
            let Some(m) = self.mini.movies.get_mut(i) else { break };
            let (player, holder, size) = (m.player, m.holder, m.size);
            let Some(s) = self.services.media_players.get(&player) else { continue };
            if !m.ready {
                m.ready = true;
                let listener = s.prepared_listener;
                let view = self.obj_field(holder, HOLDER, "holder:view", "Landroid/view/View;");
                let told = self.run_as_owner(&[listener, view], |vm| {
                    if listener != 0 { vm.call_instance(listener, "onPrepared", "(Landroid/media/MediaPlayer;)V", &[listener, player])?; }
                    // `setFixedSize`: la superficie pasa a medir lo que el vídeo.
                    let back = if view != 0 && vm.mini_is(view, VIDEO) { vm.obj_field(view, VIDEO, "mSHCallback", "Landroid/view/SurfaceHolder$Callback;") } else { 0 };
                    if back != 0 { vm.call_instance(back, "surfaceChanged", "(Landroid/view/SurfaceHolder;III)V", &[back, holder, 4, size.0 as u32, size.1 as u32])?; }
                    Ok::<_, VmError>(())
                });
                if let Err(e) = told { let why = self.describe_error(&e); self.log_framework(format!("vídeo: {why}")); }
                self.services.layout_requested = true;
                continue;
            }
            let now = s.base_position_ms + s.started_at.filter(|_| s.playing).map_or(0, |t| t.elapsed().as_millis() as i32);
            let frame = m.reader.at(now.clamp(0, s.duration_ms.max(0)) as u32);
            if holder == 0 || m.shown == Some(frame) { continue; }
            m.shown = Some(frame);
            let Some(img) = m.reader.jpeg(frame).and_then(|j| pictures17::decode(&j, 1, false)).map(|p| p.image) else { continue };
            let view = self.obj_field(holder, HOLDER, "holder:view", "Landroid/view/View;");
            if let Some(node) = self.find_view_node_mut(view) {
                node.surface_image = Some(img);
                node.dirty_rect = Some((0, 0, node.bounds.2, node.bounds.3));
                self.force_render = true;
            }
        }
    }

    /// `WindowManager.addView` de una vista suelta: va encima de la actividad.
    pub(crate) fn mini_float(&mut self, view: u32, params: u32) -> Result<(), VmError> {
        const FRAME: &str = "Landroid/widget/FrameLayout;";
        let Some(mut node) = self.take_detached_tree(view) else { return Ok(()) };
        let (gravity, y) = (self.obj_field(params, "Landroid/view/WindowManager$LayoutParams;", "gravity", "I") as i32, self.obj_field(params, "Landroid/view/WindowManager$LayoutParams;", "y", "I") as i32);
        (node.layout_width, node.layout_height) = (gui::MATCH_PARENT, gui::WRAP_CONTENT);
        node.layout_gravity = if gravity & 0x70 == 0x30 && y > self.display_height / 2 { 0x50 } else { gravity };
        let root = self.content_view.take();
        let own = self.mini.float_root;
        self.content_view = match root {
            Some(mut r) if own != 0 && r.handle == own => { r.children.push(node); Some(r) }
            r => {
                let mut top = gui::ViewNode::new(FRAME);
                top.handle = self.alloc_object(FRAME)?;
                (top.layout_width, top.layout_height) = (gui::MATCH_PARENT, gui::MATCH_PARENT);
                top.children.extend(r);
                top.children.push(node);
                self.mini.float_root = top.handle;
                Some(top)
            }
        };
        self.services.layout_requested = true;
        Ok(())
    }

    pub(crate) fn mini_unfloat(&mut self, view: u32) {
        if let Some(node) = self.take_view_subtree(view) { self.detached_views.push(node); self.services.layout_requested = true; self.force_render = true; }
    }
}

fn gui_path(text: &str) -> String { text.strip_prefix("file://").unwrap_or(text).replace("%20", " ") }
