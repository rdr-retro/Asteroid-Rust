//! Toby nav, el navegador del sistema, dentro de la VM. Es el mismo programa que
//! en el escritorio y en los teléfonos: aquí solo están las puertas de su app
//! (`asteroid-apps/navegador`), que enseña lo que pinta y le pasa los dedos y el
//! teclado. La red la lleva Toby con el `curl` del equipo.
use super::super::*;

#[cfg(feature = "toby")]
mod on {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
    use toby_nav::phone;

    /// La vista donde se ve, la última imagen copiada y si estaba escribiendo.
    static VIEW: AtomicU32 = AtomicU32::new(0);
    static SEEN: AtomicU64 = AtomicU64::new(0);
    static WRITING: AtomicBool = AtomicBool::new(false);
    /// Ancho, alto y puntos por píxel de la vista, y lo que le tapa el teclado.
    static ROOM: std::sync::Mutex<(i32, i32, f32, i32)> = std::sync::Mutex::new((0, 0, 1.0, 0));
    fn room() -> std::sync::MutexGuard<'static, (i32, i32, f32, i32)> { ROOM.lock().unwrap_or_else(|e| e.into_inner()) }

    impl Vm {
        pub(crate) fn toby_native(&mut self, name: &str, args: &[u32]) -> Result<Outcome, VmError> {
            let a = |i: usize| args.get(i).copied().unwrap_or(0);
            let f = |i: usize| f32::from_bits(a(i));
            match name {
                "start" => {
                    let url = self.string_value(a(1)).unwrap_or("").to_string();
                    VIEW.store(a(0), Relaxed);
                    SEEN.store(0, Relaxed);
                    let place = self.host_path_for("/data/data/es.raul.asteroid.navegador/files");
                    let _ = std::fs::create_dir_all(&place);
                    *room() = (a(2) as i32, a(3) as i32, f(4), 0);
                    phone::start(&place.to_string_lossy(), None, &url, a(2) as i32, a(3) as i32, f(4));
                    return Ok(Outcome::ReturnInt(1));
                }
                "resize" => {
                    let mut r = room();
                    (r.0, r.1, r.2) = (a(0) as i32, a(1) as i32, f(2));
                    phone::resize(r.0, (r.1 - r.3).max(1), r.2);
                }
                "touch" => {
                    // Tocar con el teclado escondido y el campo aún elegido lo saca.
                    if a(0) == 2 { WRITING.store(false, Relaxed) }
                    phone::touch(a(0) as i32, f(1), f(2));
                }
                "back" => phone::press(-6, false, true, false),
                "frame" => {
                    let had = SEEN.load(Relaxed);
                    let Some(to) = self.bitmaps.get_mut(&a(0)) else { return Ok(Outcome::ReturnInt(0)) };
                    let now = phone::frame(had, |from, w, h| {
                        let (w, h) = (w as usize, h as usize);
                        // Al cambiar de medida, lo que falte repite el borde.
                        for y in 0..to.height {
                            let row = &from[y.min(h - 1) * w..][..w];
                            let out = &mut to.pixels[y * to.width..][..to.width];
                            let n = w.min(out.len());
                            out[..n].copy_from_slice(&row[..n]);
                            out[n..].fill(row[w - 1]);
                        }
                    });
                    SEEN.store(now, Relaxed);
                    return Ok(Outcome::ReturnInt((now != had) as i32));
                }
                "state" => {
                    let s = phone::state();
                    let writing = s & 1 != 0;
                    if writing != WRITING.swap(writing, Relaxed) {
                        self.keyboard_open = writing;
                        if writing { self.focused_view = VIEW.load(Relaxed) }
                        self.force_render = true;
                    }
                    // La página acaba donde empieza el teclado.
                    let keys = if self.keyboard_open() {
                        gui::set_density(self.density);
                        let tall = if self.services.last_render_height > 0 { self.services.last_render_height } else { self.display_height };
                        let low = self.find_view_node_mut(VIEW.load(Relaxed)).map_or(tall, |n| n.bounds.1 + n.bounds.3);
                        (low - (tall - self.nav_inset() - gui::keyboard_h())).max(0)
                    } else { 0 };
                    let mut r = room();
                    if r.3 != keys { r.3 = keys; phone::resize(r.0, (r.1 - keys).max(1), r.2) }
                    return Ok(Outcome::ReturnInt(s));
                }
                "copied" => { let h = self.alloc_string(&phone::copied()); return Ok(Outcome::ReturnObject(h)) }
                "clip" => { let t = self.string_value(a(0)).unwrap_or("").to_string(); phone::set_clip(t) }
                "shown" => {
                    let on = a(0) != 0;
                    phone::shown(on);
                    // Guardar puede esperar al almacén de claves: aparte.
                    if !on { std::thread::spawn(phone::keep); }
                }
                _ => return Err(VmError::UnsatisfiedLink(format!("No implementation found for Toby Engine.{name}"))),
            }
            Ok(Outcome::ReturnVoid)
        }

        /// La vista donde se ve Toby: recibe los dedos tal cual.
        pub(crate) fn toby_view(&self) -> u32 { VIEW.load(Relaxed) }

        /// La rueda del ratón sobre Toby. Cierto si es para él.
        pub fn toby_wheel(&mut self, x: i32, y: i32, dy: i32) -> bool {
            let view = self.toby_view();
            if view == 0 || self.web_view_at(x, y) != view { return false }
            phone::touch(3, 0.0, -dy as f32);
            true
        }

        /// Lo que se teclea, si se está escribiendo en Toby.
        pub(crate) fn toby_text(&mut self, text: &str) -> Option<String> {
            let view = VIEW.load(Relaxed);
            // Con un teclado de verdad se escribe aunque el de la pantalla no esté.
            if view == 0 || self.focused_view != 0 && self.focused_view != view || self.find_view_node_mut(view).is_none() { return None }
            match text {
                "\u{8}" => phone::press(-1, false, false, false),
                _ => for c in text.chars() { phone::press(c as i32, false, false, false) },
            }
            self.force_render = true;
            Some("(en la página)".into())
        }
    }
}

/// Sin navegador: la app lo dice en pantalla.
#[cfg(not(feature = "toby"))]
impl Vm {
    pub(crate) fn toby_native(&mut self, name: &str, _: &[u32]) -> Result<Outcome, VmError> {
        Ok(match name { "copied" => Outcome::ReturnObject(self.alloc_string("")), "start" | "frame" | "state" => Outcome::ReturnInt(0), _ => Outcome::ReturnVoid })
    }
    pub(crate) fn toby_view(&self) -> u32 { 0 }
    pub fn toby_wheel(&mut self, _: i32, _: i32, _: i32) -> bool { false }
    pub(crate) fn toby_text(&mut self, _: &str) -> Option<String> { None }
}
