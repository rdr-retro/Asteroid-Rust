//! `SeekBar` del Galaxy Mini: su medida, su dibujo y el dedo. Con ella, las
//! dos puertas del sistema que usa Ajustes → Pantalla: la luz del panel
//! (`IPowerManager`) y las animaciones (`IWindowManager`).
use super::*;
use crate::gui::{Framebuffer, GuiImage, ViewNode};

pub(crate) const SEEK: &str = "Landroid/widget/SeekBar;";
pub(crate) const PROGRESS: &str = "Landroid/widget/ProgressBar;";
const VIEW: &str = "Landroid/view/View;";
const LISTENER: &str = "Landroid/widget/SeekBar$OnSeekBarChangeListener;";
const POWER: &str = "Landroid/os/IPowerManager$Stub;";
const POWER_PROXY: &str = "Landroid/os/IPowerManager$Stub$Proxy;";
const WINDOWS: &str = "Landroid/view/IWindowManager$Stub;";
const WINDOWS_PROXY: &str = "Landroid/view/IWindowManager$Stub$Proxy;";
const TONE: &str = "Landroid/media/Ringtone;";
const MAX_ATTR: u32 = 0x0101_0136;
const PROGRESS_ATTR: u32 = 0x0101_0137;

pub(crate) const METHODS: [(&str, &str, &str, u32); 24] = [
    (TONE, "play", "()V", 1), (TONE, "stop", "()V", 1), (TONE, "isPlaying", "()Z", 1), (TONE, "setStreamType", "(I)V", 1),
    ("Landroid/media/RingtoneManager;", "getRingtoneFromResource", "(Landroid/content/Context;I)Landroid/media/Ringtone;", 9),
    (PROGRESS, "setSecondaryProgress", "(I)V", 1), (PROGRESS, "getSecondaryProgress", "()I", 1), (SEEK, "setSecondaryProgress", "(I)V", 1), (SEEK, "getSecondaryProgress", "()I", 1),
    (PROGRESS, "setProgress", "(I)V", 1), (PROGRESS, "getProgress", "()I", 1), (PROGRESS, "setMax", "(I)V", 1), (PROGRESS, "getMax", "()I", 1),
    (SEEK, "setProgress", "(I)V", 1), (SEEK, "getProgress", "()I", 1), (SEEK, "setMax", "(I)V", 1), (SEEK, "getMax", "()I", 1),
    (SEEK, "setOnSeekBarChangeListener", "(Landroid/widget/SeekBar$OnSeekBarChangeListener;)V", 1),
    (POWER, "asInterface", "(Landroid/os/IBinder;)Landroid/os/IPowerManager;", 9), (POWER_PROXY, "setBacklightBrightness", "(I)V", 1),
    (WINDOWS, "asInterface", "(Landroid/os/IBinder;)Landroid/view/IWindowManager;", 9), (WINDOWS_PROXY, "getAnimationScales", "()[F", 1),
    (WINDOWS_PROXY, "setAnimationScales", "([F)V", 1), (WINDOWS_PROXY, "getAnimationScale", "(I)F", 1),
];

pub(crate) fn ours(class: &str) -> bool { METHODS.iter().any(|m| m.0 == class) && !class.ends_with("/RingtoneManager;") }

const STYLE_BAR: u32 = 0x0103_001f;
const STYLE_SEEK: u32 = 0x0103_0020;
const INDETERMINATE_ONLY: u32 = 0x0101_013a;

/// Cómo es una barra según su estilo: el carril, lo que se llena y el botón.
#[derive(Clone)]
pub(crate) struct Look {
    pub(crate) rail: gui::mini::Rail,
    /// En reposo y pulsado.
    pub(crate) thumb: Option<[GuiImage; 2]>,
    /// Lo que el botón se sale del carril por cada lado.
    pub(crate) offset: i32,
    /// `minHeight` y `maxHeight`, del carril.
    pub(crate) tall: (i32, i32),
    wide: i32,
}

impl Look {
    fn thumb_size(&self) -> (i32, i32) { self.thumb.as_ref().map_or((0, 0), |t| (t[0].width as i32, t[0].height as i32)) }
    /// `onMeasure`, sin los márgenes de dentro.
    pub(crate) fn height(&self) -> i32 { self.rail.height().clamp(self.tall.0, self.tall.1.max(self.tall.0)).max(self.thumb_size().1) }
    pub(crate) fn width(&self) -> i32 { self.wide }
}

/// El valor bajo el dedo, con `x` dentro de la vista (`trackTouchEvent`).
fn value_at(x: i32, width: i32, pad: [i32; 4], max: i32) -> i32 {
    let (from, to) = (pad[0], width - pad[2]);
    if to <= from { return 0; }
    ((x.clamp(from, to) - from) as i64 * max as i64 / (to - from) as i64) as i32
}

impl Vm {
    /// Constantes de `Settings.System` que usa el diálogo de volumen.
    pub(crate) fn mini_sound_constants(&mut self) {
        const SYSTEM: &str = "Landroid/provider/Settings$System;";
        if let Ok(list) = self.alloc_array("[Ljava/lang/String;", 8) {
            for (i, name) in ["volume_voice", "volume_system", "volume_ring", "volume_music", "volume_alarm", "volume_notification", "volume_bluetooth_sco"].iter().enumerate() {
                let s = self.alloc_string(name);
                let _ = self.array_set_at(list, i, s as u64);
            }
            self.statics.insert((SYSTEM.into(), "VOLUME_SETTINGS".into(), "[Ljava/lang/String;".into()), list);
        }
        for (name, key) in [("DEFAULT_RINGTONE_URI", "ringtone"), ("DEFAULT_NOTIFICATION_URI", "notification_sound"), ("DEFAULT_ALARM_ALERT_URI", "alarm_alert")] {
            let Ok(uri) = self.alloc_object("Landroid/net/Uri;") else { continue };
            let s = self.alloc_string(&format!("content://settings/system/{key}"));
            self.set_obj_field(uri, "Landroid/net/Uri;", "mUri", "Ljava/lang/String;", s);
            self.statics.insert((SYSTEM.into(), name.into(), "Landroid/net/Uri;".into()), uri);
        }
    }

    pub(crate) fn mini_bars_call(&mut self, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let me = a(0);
        let void = Ok(Outcome::ReturnVoid);
        match name {
            "getMax" => Ok(Outcome::ReturnInt(self.seek_values(me).1)),
            "getProgress" => Ok(Outcome::ReturnInt(self.seek_values(me).0)),
            "setMax" => {
                let max = (a(1) as i32).max(0);
                let at = self.seek_values(me).0;
                self.set_obj_field(me, VIEW, "mini:max", "I", max as u32 + 1);
                if at > max { self.seek_to(me, max, false)?; }
                self.force_render = true;
                void
            }
            "setProgress" => { self.seek_to(me, a(1) as i32, false)?; void }
            "getSecondaryProgress" => Ok(Outcome::ReturnInt(self.obj_field(me, VIEW, "mini:second", "I") as i32)),
            "setSecondaryProgress" => {
                let value = (a(1) as i32).clamp(0, self.seek_values(me).1);
                self.set_obj_field(me, VIEW, "mini:second", "I", value as u32);
                self.force_render = true;
                void
            }
            "setOnSeekBarChangeListener" => { self.set_obj_field(me, VIEW, "mini:seek", LISTENER, a(1)); void }
            // Al mover un volumen se oye el toque a ese nivel.
            "play" => { self.touch_sound(); void }
            "isPlaying" => Ok(Outcome::ReturnInt(0)),
            "asInterface" => unreachable!("lo atiende mini_service"),
            "setBacklightBrightness" => { self.show_brightness(a(1) as i32); void }
            "getAnimationScales" => {
                let list = self.alloc_array("[F", 2)?;
                for i in 0..2 { self.array_set_at(list, i, 1.0f32.to_bits() as u64)?; }
                Ok(Outcome::ReturnObject(list))
            }
            "getAnimationScale" => Ok(Outcome::ReturnInt(1.0f32.to_bits() as i32)),
            _ => void,
        }
    }

    /// `Stub.asInterface`: el servicio, aunque aquí no haya otro proceso.
    pub(crate) fn mini_service(&mut self, stub: &str) -> Result<Outcome, VmError> {
        self.alloc_object(if stub == POWER { POWER_PROXY } else { WINDOWS_PROXY }).map(Outcome::ReturnObject)
    }

    /// Valor y máximo. `mini:max` y `mini:progress` guardan uno más: cero es
    /// que aún manda el layout.
    fn seek_values(&mut self, view: u32) -> (i32, i32) {
        let kept = ["mini:progress", "mini:max"].map(|k| self.obj_field(view, VIEW, k, "I") as i32);
        let drawn = self.find_view_node_mut(view).map_or([None; 2], |n| [PROGRESS_ATTR, MAX_ATTR].map(|k| n.raw_attrs.iter().find(|r| r.0 == k).map(|r| r.1)));
        let max = if kept[1] > 0 { kept[1] - 1 } else { drawn[1].unwrap_or(100).max(0) };
        (if kept[0] > 0 { kept[0] - 1 } else { drawn[0].unwrap_or(0) }.clamp(0, max), max)
    }

    fn seek_to(&mut self, view: u32, value: i32, by_hand: bool) -> Result<(), VmError> {
        let (old, max) = self.seek_values(view);
        let value = value.clamp(0, max);
        self.set_obj_field(view, VIEW, "mini:progress", "I", value as u32 + 1);
        if value == old { return Ok(()); }
        self.force_render = true;
        let l = self.obj_field(view, VIEW, "mini:seek", LISTENER);
        if l != 0 { self.call_instance(l, "onProgressChanged", "(Landroid/widget/SeekBar;IZ)V", &[l, view, value as u32, by_hand as u32])?; }
        Ok(())
    }

    /// Un atributo de la barra: el del layout, el de su estilo o el del sistema.
    fn bar_value(&mut self, view: u32, seek: bool, key: u32) -> Option<(u8, u32)> {
        let n = self.find_view_node_mut(view)?;
        let (own, style) = (n.raw_attrs.iter().find(|r| r.0 == key).map(|r| (r.2, r.1 as u32)), n.style_res);
        if own.is_some_and(|o| o.0 != 2) { return own; }
        let res = self.own_resources()?;
        let style = if style != 0 { style } else if seek { STYLE_SEEK } else { return None };
        res.style_value(style, key).map(|v| (v.0, v.1))
    }

    /// El aspecto de la barra. Se lee una vez por cada pareja de dibujos.
    pub(crate) fn mini_bar_look(&mut self, view: u32) -> std::sync::Arc<Look> {
        let seek = self.mini_is(view, SEEK);
        let [rail, thumb, offset, least, most, wide] = [0x0101_013c, 0x0101_0142, 0x0101_0143, 0x0101_0140, 0x0101_0120, 0x0101_013f]
            .map(|k| self.bar_value(view, seek, k));
        let key = [rail, if seek { thumb } else { None }, offset, least, most, wide].map(|v| v.map_or(0, |v| v.1));
        if let Some(l) = self.bar_looks.get(&key) { return l.clone(); }
        // Medida: la del recurso o escrita; sin ella, la del sistema.
        let size = |vm: &Vm, v: Option<(u8, u32)>, other: f32| {
            let v = match v { Some((1, id)) => vm.own_resources().and_then(|r| r.typed_value(id)), v => v };
            match v {
                Some((5, d)) => android::complex_to_dimension(d, gui::density()).round() as i32,
                _ => gui::dp(other),
            }
        };
        let id = |v: Option<(u8, u32)>| v.filter(|v| v.0 == 1).map_or(0, |v| v.1);
        let images = if seek { self.bar_thumb(id(thumb)) } else { None };
        let look = Look {
            rail: self.own_resources().and_then(|r| gui::mini::Rail::of(r.drawable_layers(id(rail)))).unwrap_or_else(gui::mini::Rail::system),
            offset: if images.is_none() { 0 } else { match offset { Some(o) => size(self, Some(o), 8.0), None => images.as_ref().map_or(0, |t| t[0].width as i32 / 2) } },
            thumb: images,
            tall: (size(self, least, 24.0), size(self, most, 48.0)),
            wide: size(self, wide, 24.0),
        };
        let look = std::sync::Arc::new(look);
        self.bar_looks.insert(key, look.clone());
        look
    }

    /// El botón, en reposo y pulsado.
    fn bar_thumb(&self, id: u32) -> Option<[GuiImage; 2]> {
        let res = self.own_resources()?;
        let states = res.drawable_states(id);
        let pick = |down: bool| states.iter().find(|s| s.0.iter().all(|(k, on)| match k.as_str() {
            "state_pressed" => *on == down,
            "state_window_focused" | "state_enabled" => *on,
            _ => !*on,
        })).and_then(|s| s.2.clone());
        let still = pick(false).or_else(|| res.drawable_image(id))?;
        Some([still.clone(), pick(true).unwrap_or(still)])
    }

    /// Una `ProgressBar` de las que se llenan, no de las que dan vueltas.
    pub(crate) fn mini_fills(&mut self, view: u32) -> bool {
        self.find_view_node_mut(view).is_some_and(|n| n.raw_attrs.iter().any(|r| r.0 == MAX_ATTR || r.0 == PROGRESS_ATTR))
            || self.bar_value(view, false, INDETERMINATE_ONLY).is_some_and(|v| v.1 == 0)
    }

    /// La barra pintada a su tamaño: `ProgressBar.onDraw` y, si tiene botón,
    /// `AbsSeekBar.onDraw`.
    pub(crate) fn mini_bar_picture(&mut self, view: u32) -> Option<GuiImage> {
        let (value, max) = self.seek_values(view);
        let look = self.mini_bar_look(view);
        let n: &ViewNode = self.find_view_node_mut(view)?;
        let (w, h, pad, pressed) = (n.bounds.2, n.bounds.3, n.padding, n.pressed);
        if w <= 0 || h <= 0 || w > 4096 || h > 4096 { return None; }
        let second = self.obj_field(view, VIEW, "mini:second", "I") as i32;
        let mut fb = Framebuffer::new(w as usize, h as usize, 0);
        let part = |v: i32| v as f32 / max.max(1) as f32;
        let (x, y, room, tall) = (pad[0], pad[1], w - pad[0] - pad[2], h - pad[1] - pad[3]);
        // `updateThumbPos`: manda el más alto de los dos y el otro se centra.
        let (tw, th) = look.thumb_size();
        let track = tall.min(look.tall.1);
        let gap = if th > track { (th - track) / 2 } else { 0 };
        look.rail.draw(&mut fb, (x, y + gap, room, tall - gap * 2), part(value), part(second));
        if let Some(t) = &look.thumb {
            let at = (part(value) * (room - tw + look.offset * 2) as f32) as i32;
            let down = if th > track { 0 } else { (track - th) / 2 };
            t[pressed as usize].blit(&mut fb, (0, 0, w, h), x - look.offset + at, y + down, tw, th);
        }
        Some(GuiImage { width: fb.width, height: fb.height, pixels: fb.pixels, nine_patch: false, shape: None })
    }

    /// `AbsSeekBar.onTouchEvent`. `x`, dentro de la vista.
    pub(crate) fn mini_seek_touch(&mut self, view: u32, action: u32, x: i32) -> Result<bool, VmError> {
        let Some((width, pad, enabled)) = self.find_view_node_mut(view).map(|n| (n.bounds.2, n.padding, n.enabled)) else { return Ok(false) };
        if !enabled { return Ok(false); }
        let l = self.obj_field(view, VIEW, "mini:seek", LISTENER);
        if action == 0 && l != 0 { self.call_instance(l, "onStartTrackingTouch", "(Landroid/widget/SeekBar;)V", &[l, view])?; }
        if action != 3 {
            let max = self.seek_values(view).1;
            self.seek_to(view, value_at(x, width, pad, max), true)?;
        }
        if let Some(n) = self.find_view_node_mut(view) { n.pressed = matches!(action, 0 | 2); }
        self.force_render = true;
        if matches!(action, 1 | 3) && l != 0 { self.call_instance(l, "onStopTrackingTouch", "(Landroid/widget/SeekBar;)V", &[l, view])?; }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_dedo_recorre_la_barra_entera() {
        gui::set_density(1.5);
        let pad = [30, 0, 30, 0];
        assert_eq!(value_at(-50, 400, pad, 225), 0);
        assert_eq!(value_at(30, 400, pad, 225), 0);
        assert_eq!(value_at(370, 400, pad, 225), 225);
        assert_eq!(value_at(999, 400, pad, 225), 225);
        assert!((value_at(200, 400, pad, 100) - 50).abs() <= 1);
        assert_eq!(value_at(10, 40, pad, 100), 0, "sin sitio no hay valor");
    }

    /// `progress_horizontal`: lleno hasta donde toca y de alto entero.
    #[test]
    fn la_barra_se_llena_hasta_su_valor() {
        gui::set_density(1.5);
        let mut fb = Framebuffer::new(300, 30, 0);
        gui::mini::Rail::system().draw(&mut fb, (0, 0, 300, 30), 0.5, 0.0);
        let green = |x: usize, y: usize| { let p = fb.pixels[y * 300 + x]; (p >> 8 & 0xff) > (p >> 16 & 0xff) + 40 };
        assert!(green(140, 15) && !green(160, 15));
        assert!([2, 15, 27].iter().all(|y| fb.pixels[y * 300 + 150] >> 24 == 0xff), "ocupa todo el alto");
    }

    #[test]
    fn la_letra_mide_como_droid_sans() {
        assert_eq!(gui::font_metrics_int(20.0, false), [-21, -19, 5, 6]);
    }

    #[test]
    fn cada_app_escribe_con_su_fuente() {
        let bytes = include_bytes!("../assets/fonts/DroidSansMono.ttf").to_vec();
        let id = gui::own_font(bytes.clone()).unwrap();
        assert_eq!(gui::own_font(bytes), Some(id), "el mismo archivo se lee una vez");
        assert_eq!(gui::own_font(b"esto no es una fuente".to_vec()), None);
        let wide = |t: &str| gui::measure_text_width(t, 40.0, false);
        let before = wide("iiii");
        {
            let _family = gui::FamilyScope::new(id);
            assert_eq!(wide("iiii"), wide("MMMM"), "esta es de ancho fijo");
        }
        assert_eq!(wide("iiii"), before, "fuera de la app, la de siempre");
    }
}
