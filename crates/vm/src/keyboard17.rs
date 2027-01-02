//! El teclado es una app de ASTEROID (asteroid-apps/teclado). Ella sabe qué
//! teclas hay, las pinta y dice cuál se ha tocado; aquí se le da el sitio y se
//! escribe. Lo pintado se guarda: solo se le vuelve a pedir si cambia de
//! página, de tamaño o de tema. Si falta o falla, queda el de `gui`.
use crate::gui::{self, KeyHit};
use crate::object::Outcome;
use crate::record::Texture;
use crate::{FrameState, Vm};
use std::sync::Arc;
use std::time::{Duration, Instant};

const BOARD: &str = "Les/raul/asteroid/teclado/Keyboard;";

#[derive(Default)]
pub(crate) struct KeyboardApp {
    /// Su objeto `Keyboard`; 0, sin crear.
    pub(crate) board: u32,
    broken: bool,
    shown: Option<(Look, gui::GuiImage)>,
    /// La tecla tocada, más clara, y dónde va dentro del teclado.
    lit: Option<(gui::GuiImage, i32, i32)>,
    /// Cuál es, mientras tiene el dedo encima.
    held: Option<i32>,
    since: Option<Instant>,
    /// Hacia dónde va, desde qué parte subida (0..=1), a qué velocidad iba y
    /// cuándo empezó.
    open: bool,
    from: f32,
    speed: f32,
    moved: Option<Instant>,
    inset: i32,
    /// La pantalla sin él, y de qué estado es: mientras se mueve o se enciende
    /// una tecla, la app de detrás no se vuelve a dibujar.
    under: Option<(u64, gui::Framebuffer)>,
    /// Solo ha cambiado el teclado.
    pub(crate) redraw: bool,
    /// Su imagen para la GPU: buscarla cada vez obliga a leerla entera.
    texture: Option<Arc<Texture>>,
}

/// El muelle del teclado del iPhone desde iOS 26: masa 1, rigidez 555,0265 y
/// amortiguación 47,118 (lo miden así en react-native-keyboard-controller). Es
/// la justa para llegar lo antes posible sin pasarse, así que basta su ritmo:
/// la raíz de rigidez entre masa.
const SPRING: f32 = 23.559;
/// Cuándo le falta menos de un píxel.
const SETTLED: Duration = Duration::from_millis(400);

/// Dónde está y a qué velocidad va a los `t` segundos lo que salió de `from`
/// a `speed` hacia `end`.
fn spring(from: f32, speed: f32, end: f32, t: f32) -> (f32, f32) {
    let (a, fade) = (from - end, (-SPRING * t).exp());
    let b = speed + SPRING * a;
    (end + (a + b * t) * fade, (b - SPRING * (a + b * t)) * fade)
}

impl KeyboardApp {
    /// Cuánto está subido (0, fuera de la pantalla; 1, en su sitio) y su velocidad.
    fn up(&self, now: Instant) -> (f32, f32) {
        let end = if self.open { 1.0 } else { 0.0 };
        match self.moved {
            Some(start) if now - start < SETTLED => {
                let (at, speed) = spring(self.from, self.speed, end, (now - start).as_secs_f32());
                (at.clamp(0.0, 1.0), speed)
            }
            _ => (end, 0.0),
        }
    }
}

/// Lo menos que se ve encendida una tecla: un toque rápido dura menos que un
/// fotograma.
const LIT: Duration = Duration::from_millis(90);

/// Página, ancho, alto, densidad y tema con los que se pintó.
type Look = (i32, i32, i32, u32, bool);

impl Vm {
    fn keyboard_failed(&mut self, what: &str) {
        self.log_framework(format!("app de teclado: {what}; se usa el del sistema"));
        self.keyboard_app = KeyboardApp { broken: true, ..Default::default() };
    }

    fn keyboard_board(&mut self) -> Option<u32> {
        // El Mini lleva el de Samsung (`gui/mini_keys.rs`).
        if self.keyboard_app.broken || self.mini.on { return None; }
        if self.keyboard_app.board != 0 { return Some(self.keyboard_app.board); }
        let made = self.alloc_object(BOARD).and_then(|b| self.call_instance(b, "<init>", "()V", &[b]).map(|_| b));
        match made {
            Ok(b) => { self.keyboard_app.board = b; Some(b) }
            Err(e) => { let why = self.describe_error(&e); self.keyboard_failed(&why); None }
        }
    }

    fn keyboard_page(&mut self, board: u32) -> Option<i32> {
        match self.call_instance(board, "page", "()I", &[board]) {
            Ok(Outcome::ReturnInt(v)) => Some(v as i32),
            _ => { self.keyboard_failed("no dice su página"); None }
        }
    }

    /// Que esté pintado como toca ahora.
    fn keyboard_paint(&mut self, w: i32) -> bool {
        let Some(board) = self.keyboard_board() else { return false };
        let Some(page) = self.keyboard_page(board) else { return false };
        let (h, dark) = (gui::keyboard_h(), gui::lock_dark());
        let look = (page, w, h, self.density.to_bits(), dark);
        if self.keyboard_app.shown.as_ref().is_some_and(|s| s.0 == look) { return true; }
        let args = [w as u32, h as u32, look.3, dark as u32];
        let img = self.draw_on_canvas(board, BOARD, "draw", "(Landroid/graphics/Canvas;IIFZ)V", &args, w as usize, h as usize);
        match img.filter(|i| i.pixels.last().is_some_and(|p| p >> 24 == 255)) {
            Some(img) => {
                self.keyboard_app.texture = None;
                self.keyboard_app.shown = Some((look, img));
                true
            }
            None => { self.keyboard_failed("no se pinta"); false }
        }
    }

    /// Está subiendo o bajando: hacen falta más fotogramas.
    pub(crate) fn keyboard_moving(&self) -> bool { self.keyboard_app.moved.is_some() }

    /// Lo pone abajo, sobre `inset` píxeles para la línea de gestos. Se abre
    /// subiendo desde debajo de la pantalla y se cierra bajando. `false`: que
    /// lo dibuje el sistema.
    pub(crate) fn draw_keyboard_app(&mut self, fb: &mut gui::Framebuffer, open: bool, inset: i32) -> bool {
        if self.mini.on { return false; }
        let w = fb.width as i32;
        if open {
            if !self.keyboard_paint(w) { return false; }
            self.keyboard_app.inset = inset;
        }
        let k = &mut self.keyboard_app;
        k.redraw = false;
        // Pintarlo la primera vez cuesta: el movimiento empieza después.
        let now = Instant::now();
        if open != k.open {
            // Cortado a medias, sigue con la velocidad que llevaba.
            (k.from, k.speed) = k.up(now);
            (k.open, k.moved) = (open, Some(now));
        }
        let (up, _) = k.up(now);
        if k.moved.is_some_and(|m| now - m >= SETTLED) { k.moved = None; }
        if up <= 0.0 { return true; }
        // Si la pantalla ha girado mientras bajaba, la imagen ya no vale.
        let Some((_, img)) = k.shown.as_ref().filter(|(_, i)| i.width as i32 == w) else { k.moved = None; return true };
        let (all, h) = (fb.height as i32, img.height as i32);
        let top = all - ((h + k.inset) as f32 * up).round() as i32;
        // Hasta el borde, del color de su fondo. Arriba tiene las esquinas
        // redondas y transparentes: detrás se ve la app.
        if top + h < all { fb.fill_rect(0, top + h, w, all - top - h, *img.pixels.last().unwrap_or(&0)); }
        if fb.recorded() {
            let tex = k.texture.get_or_insert_with(|| crate::record::texture(img)).clone();
            fb.rec_image(tex, (0, 0, w, all), (0, top, w, h));
        } else {
            img.blit(fb, (0, 0, w, all), 0, top, w, h);
        }
        if let Some((key, x, y)) = &k.lit {
            key.blit(fb, (0, 0, w, all), *x, top + y, key.width as i32, key.height as i32);
        }
        true
    }

    /// Guarda la pantalla sin teclado, si está a la vista o a punto.
    pub(crate) fn keep_under_keyboard(&mut self, fb: &gui::Framebuffer, print: u64, open: bool) {
        if self.mini.on { return; }
        let k = &mut self.keyboard_app;
        if k.broken || !(open || k.open || k.moved.is_some()) { k.under = None; return; }
        let mut kept = k.under.take().map_or_else(|| gui::Framebuffer { width: 0, height: 0, pixels: Vec::new(), rec: None }, |u| u.1);
        (kept.width, kept.height) = (fb.width, fb.height);
        kept.rec.clone_from(&fb.rec);
        kept.pixels.clone_from(&fb.pixels);
        k.under = Some((print, kept));
    }

    /// Fotograma en el que solo cambia el teclado: el resto, el que ya había.
    /// `None`: que lo haga el camino general.
    pub(crate) fn keyboard_frame(&mut self, print: u64) -> Option<FrameState> {
        if self.is_locked() || self.recents_open || self.shade_fraction > 0.001 || self.active_dialog.is_some()
            || self.active_menu.is_some() || self.search_dialog.is_some() { return None; }
        let (_, under) = self.keyboard_app.under.take().filter(|u| u.0 == print)?;
        let mut fb = gui::Framebuffer { width: under.width, height: under.height, pixels: Vec::new(), rec: under.rec.clone() };
        if fb.rec.is_none() {
            fb.pixels = self.spare_pixels();
            fb.pixels.resize(under.pixels.len(), 0);
            let from = &under.pixels;
            crate::pool::in_bands(&mut fb.pixels, under.width, |first, rows| {
                let at = first * under.width;
                rows.copy_from_slice(&from[at..at + rows.len()]);
            });
        }
        let (open, inset) = (self.keyboard_open(), self.nav_inset());
        if !self.draw_keyboard_app(&mut fb, open, inset) { return None; }
        if self.nav_bar && !self.home_on_top() { gui::draw_nav_bar(&mut fb, self.nav_press.map(|(b, _, _)| b)); }
        gui::apply_brightness(&mut fb);
        fb.seal();
        if self.keyboard_app.open || self.keyboard_moving() { self.keyboard_app.under = Some((print, under)); }
        self.plain_frame_print = None;
        let fb = Arc::new(fb);
        self.show_frame(fb.clone());
        Some(FrameState::Drawn(fb))
    }

    /// La pantalla de bloqueo lo tapa: se va sin moverse.
    pub(crate) fn keyboard_drop(&mut self) {
        let k = &mut self.keyboard_app;
        (k.open, k.moved, k.under) = (false, None, None);
    }

    fn keyboard_asks(&mut self, board: u32, name: &str, sig: &str, args: &[u32]) -> Option<i32> {
        let all: Vec<u32> = std::iter::once(board).chain(args.iter().copied()).collect();
        match self.call_instance(board, name, sig, &all) {
            Ok(Outcome::ReturnInt(v)) => Some(v as i32),
            _ => { self.keyboard_failed(&format!("falla {name}")); None }
        }
    }

    /// El dedo baja (0), se mueve (1) o se levanta (2): enciende la tecla que
    /// tiene debajo. Escribir es cosa del clic, que llega al levantarlo.
    pub fn keyboard_touch(&mut self, phase: u8, x: i32, y: i32) {
        if phase == 2 { self.keyboard_app.held = None; return; }
        if phase == 1 && self.keyboard_app.held.is_none() { return; }
        if !self.keyboard_open() || self.keyboard_app.shown.is_none() || self.is_locked() || self.power_menu || self.recents_open
            || self.shade_open || self.active_dialog.is_some() || self.active_menu.is_some() { return; }
        gui::set_density(self.density);
        let bottom = self.services.last_render_height - self.nav_inset();
        let top = bottom - gui::keyboard_h();
        let board = self.keyboard_app.board;
        let key = if y < top || y >= bottom { None } else {
            self.keyboard_asks(board, "touch", "(II)I", &[x as u32, (y - top) as u32]).filter(|k| *k >= 0)
        };
        if phase == 1 {
            // El dedo se ha ido de la tecla: ya no se va a escribir.
            if key != self.keyboard_app.held { (self.keyboard_app.held, self.keyboard_app.since) = (None, None); }
            return;
        }
        let Some(key) = key else { return };
        let mut edges = [0; 4];
        for (n, e) in edges.iter_mut().enumerate() {
            let Some(v) = self.keyboard_asks(board, "edge", "(I)I", &[n as u32]) else { return };
            *e = v;
        }
        let [left, up, right, down] = edges;
        if right <= left || down <= up { return; }
        let img = self.draw_on_canvas(board, BOARD, "drawHeld", "(Landroid/graphics/Canvas;)V", &[], (right - left) as usize, (down - up) as usize);
        self.keyboard_app.lit = img.map(|i| (i, left, up));
        (self.keyboard_app.held, self.keyboard_app.since) = (Some(key), Some(Instant::now()));
        self.keyboard_app.redraw = true;
    }

    /// Antes de cada fotograma: apaga la tecla que ya no se toca.
    pub(crate) fn keyboard_tick(&mut self) {
        let k = &self.keyboard_app;
        if k.lit.is_none() || (k.held.is_some() && self.keyboard_open()) || k.since.is_some_and(|s| s.elapsed() < LIT) { return; }
        self.keyboard_app.lit = None;
        self.keyboard_app.redraw = true;
    }

    /// Tecla en ese punto de la pantalla, que acaba en `height` sin la zona de
    /// gestos. `None`: no es del teclado.
    pub(crate) fn keyboard_press(&mut self, x: i32, y: i32, width: i32, height: i32) -> Option<KeyHit> {
        let top = height - gui::keyboard_h();
        if y < top { return None; }
        let Some(board) = self.keyboard_board().filter(|_| self.keyboard_app.shown.is_some()) else {
            let key = gui::keyboard_hit(x, y, width, height)?;
            gui::turn_key_page(key);
            return Some(key);
        };
        let code = match self.call_instance(board, "press", "(II)I", &[board, x as u32, (y - top) as u32]) {
            Ok(Outcome::ReturnInt(v)) => v as i32,
            _ => { self.keyboard_failed("no atiende las teclas"); return None }
        };
        Some(match code {
            -1 => KeyHit::Shift,
            -2 => KeyHit::Symbols,
            -3 => KeyHit::Hide,
            -4 => KeyHit::Enter,
            -5 => KeyHit::Backspace,
            32 => KeyHit::Space,
            c => KeyHit::Char(char::from_u32(c as u32).filter(|c| *c != '\0')?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spring_is_the_iphone_one() {
        // Resuelto paso a paso con masa 1, rigidez 555,0265 y amortiguación 47,118.
        let (mut at, mut speed, step) = (0.0f64, 0.0f64, 1e-5f64);
        for n in 0..=40_000 {
            if n % 5_000 == 0 {
                let (x, v) = spring(0.0, 0.0, 1.0, (n as f64 * step) as f32);
                assert!((x as f64 - at).abs() < 0.002 && (v as f64 - speed).abs() < 0.05, "{n}: {x} {at}, {v} {speed}");
            }
            speed += (555.0265 * (1.0 - at) - 47.118 * speed) * step;
            at += speed * step;
        }
        assert!(at < 1.0 && 1.0 - at < 0.001, "llega sin pasarse: {at}");
    }
}
