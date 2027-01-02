//! Apps hechas para una pantalla de 240x320 y nada más: traen `layout-small`
//! y cuentan en píxeles también en su código (la radio). Como el modo de
//! compatibilidad de Android, trabajan en una pantalla de ese ancho y lo que
//! pintan se amplía; el dedo hace el camino contrario.
use super::*;

/// Densidad de esa pantalla (120 ppp).
const SMALL: f32 = 0.75;
/// Lo que mide sin la barra de estado: 240x301, o 320x221 tumbada.
const TALL: (f32, f32) = (240.0, 301.0);
const WIDE: (f32, f32) = (320.0, 221.0);

/// Cuánto se amplía y dónde empieza, en la pantalla de verdad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit { pub scale: f32, pub top: i32 }

impl Fit {
    pub(crate) fn of(w: i32, h: i32, top: i32) -> Fit {
        let need = if w > h { WIDE } else { TALL };
        Fit { scale: (w as f32 / need.0).min((h - top) as f32 / need.1).max(0.1), top }
    }
    /// Un punto de la pantalla en la de la app.
    pub(crate) fn inside(&self, (x, y): (i32, i32)) -> (i32, i32) {
        ((x as f32 / self.scale).floor() as i32, ((y - self.top) as f32 / self.scale).floor() as i32)
    }
    pub(crate) fn size(&self, w: i32, h: i32) -> (i32, i32) {
        ((w as f32 / self.scale).round() as i32, ((h - self.top) as f32 / self.scale).round() as i32)
    }
}

impl Vm {
    fn mini_is_small(&self) -> bool {
        !self.mini.small.is_empty() && self.activity_stack.last().is_some_and(|r| self.mini.small.contains(&r.handle))
    }

    /// La pantalla pequeña de la actividad de delante, si usa una.
    pub(crate) fn mini_fit(&self) -> Option<Fit> {
        if !self.mini.on || !self.mini_is_small() { return None; }
        let (w, h) = if self.mini.size.0 > 0 { (self.mini.size.0 as i32, self.mini.size.1 as i32) } else { (self.display_width, self.display_height) };
        Some(Fit::of(w, h, self.mini_top()))
    }

    /// La densidad con la que mide la app de delante.
    pub(crate) fn app_density(&self) -> f32 { if self.mini.on && self.mini_is_small() { SMALL } else { self.density } }

    /// Antes de montar el diseño `layout` de `activity`: decide su pantalla.
    pub(crate) fn mini_choose_screen(&mut self, activity: u32, layout: u32) {
        if !self.mini.on { return; }
        let small = self.own_resources().is_some_and(|p| p.layout_is_small(layout));
        self.mini.small.retain(|h| *h != activity && self.activity_stack.iter().any(|r| r.handle == *h));
        if small { self.mini.small.push(activity); }
        self.mini_app_density();
    }

    /// Los recursos de la app de delante, a la densidad de su pantalla.
    pub(crate) fn mini_app_density(&mut self) {
        if !self.mini.on { return; }
        let d = self.app_density();
        let Some(package) = self.package_name.clone() else { return };
        let p = match self.package_runtimes.get_mut(&package).and_then(|r| r.resources.as_mut()) { Some(p) => p, None => match self.resource_provider.as_mut() { Some(p) => p, None => return } };
        p.set_density(d);
    }

    pub(crate) fn mini_to_app(&self, at: (i32, i32)) -> (i32, i32) { self.mini_fit().map_or(at, |f| f.inside(at)) }

    /// Lo que sobra debajo de un diseño de esa pantalla en una más alta es para
    /// su franja más alta: la fila y los píxeles que gana.
    pub(crate) fn mini_spare(&mut self, view: u32, room: i32) -> Option<(u32, i32, i32)> {
        if view != self.mini.root || !self.mini_is_small() { return None; }
        let rows: Vec<(u32, i32, i32)> = self.find_view_node_mut(view)?.children.iter()
            .filter(|c| c.visibility == 0 && c.layout_width == gui::MATCH_PARENT && c.layout_height > 0).map(|c| (c.handle, 0, c.layout_height)).collect();
        let rows: Vec<_> = rows.into_iter().map(|(v, _, h)| { let at = self.mini_absolute(v); (v, at, h) }).filter(|r| r.1.0 == 0).map(|(v, at, h)| (v, at.1, h)).collect();
        let (view, y, h) = *rows.iter().max_by_key(|r| r.2)?;
        let extra = room - rows.iter().map(|r| r.1 + r.2).max()?;
        // Un píxel de solape entre franjas es normal en estos diseños.
        (extra > 1).then_some((view, y + h - 2, extra))
    }

    /// ¿Pide la actividad de delante el fondo de pantalla detrás
    /// (`windowShowWallpaper`, el tema `Theme.Wallpaper`)?
    pub(crate) fn mini_over_wallpaper(&mut self) -> bool {
        let Some(top) = self.activity_stack.last().map(|r| (r.handle, r.descriptor.clone())) else { return false };
        if let Some((h, yes)) = self.mini.over_wall { if h == top.0 { return yes; } }
        let yes = self.own_resources().is_some_and(|p| p.activity_theme(&top.1)
            .and_then(|theme| p.style_value(theme, 0x0101_0292)).is_some_and(|(_, v, _)| v != 0));
        self.mini.over_wall = Some((top.0, yes));
        yes
    }

    /// Las clases del framework del teléfono de las que se acaba de tomar un
    /// método preparan sus tablas (`Time.DAYS_PER_MONTH`) antes de usarlo.
    /// Lo que el motor ya tenía en esos campos se respeta.
    pub(crate) fn mini_init_borrowed(&mut self) {
        loop {
            let Some(class) = self.mini.to_init.borrow_mut().pop() else { return };
            let Some(info) = self.mini.borrowed.borrow().get(&class).cloned() else { continue };
            let Some(MethodKind::Code { code, dex }) = info.methods.iter().find(|m| m.name == "<clinit>").map(|m| m.kind.clone()) else { continue };
            let ours: Vec<_> = self.statics.iter().filter(|(k, v)| k.0 == class && **v != 0).map(|(k, v)| (k.clone(), *v)).collect();
            if let Err(e) = self.run_item(&code, &[], dex) {
                let why = self.describe_error(&e);
                self.log_framework(format!("{class}: sus tablas no se han podido preparar: {why}"));
            }
            for (k, v) in ours { self.statics.insert(k, v); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_screen_fills_the_width_and_gives_the_finger_back() {
        // HTC One M7: 540x960 con 38 de barra.
        let m7 = Fit::of(540, 960, 38);
        assert_eq!(m7, Fit { scale: 2.25, top: 38 });
        assert_eq!(m7.size(540, 960), (240, 410));
        assert_eq!((m7.inside((0, 38)), m7.inside((539, 959))), ((0, 0), (239, 409)));
        // La ventana del PC es justo el doble de la del teléfono.
        assert_eq!(Fit::of(480, 640, 38).scale, 2.0);
        // Tumbado manda el alto.
        let wide = Fit::of(960, 540, 38);
        assert!(wide.scale < 2.28 && wide.size(960, 540).0 > 320);
    }
}
