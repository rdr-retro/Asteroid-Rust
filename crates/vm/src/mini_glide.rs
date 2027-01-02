//! Cómo se mueve lo que se desliza solo. El escritorio TouchWiz mide el tiempo
//! en píxeles de la pantalla del Galaxy Mini (2 ms por píxel): en una mayor
//! tardaría más de un segundo. Aquí sigue a la velocidad del dedo.
use super::*;
use std::time::{Duration, Instant};

/// Lo que dura y cómo frena un desplazamiento de `far` píxeles en una pantalla
/// de `wide`, soltado a `speed` píxeles por segundo.
fn page_time(far: i32, wide: i32, speed: f32) -> i32 {
    const SLOW: f32 = 380.0;
    let (far, wide) = (far as f32, wide.max(1) as f32);
    // Despacio o hacia el otro lado: lo que corresponda a lo que queda.
    let calm = 220.0 + (SLOW - 220.0) * (far.abs() / wide).min(1.0);
    // `ease` sale a tres veces la velocidad media: así no hay tirón al soltar.
    let same = if speed * far < 0.0 || speed.abs() < 1.0 { f32::MAX } else { 3000.0 * far.abs() / speed.abs() };
    same.clamp(160.0, calm.max(160.0)) as i32
}

/// Sale deprisa y se posa.
pub(crate) fn ease(t: f64) -> f64 { 1.0 - (1.0 - t).powi(3) }

/// El de `Scroller` en Android 2: arranca suave y frena al llegar.
pub(crate) fn viscous(t: f64) -> f64 {
    let f = |x: f64| { let x = x * 8.0; if x < 1.0 { x - (1.0 - (-x).exp()) } else { let s = 0.367_879_44; s + (1.0 - (1.0 - x).exp()) * (1.0 - s) } };
    f(t) / f(1.0)
}

impl Vm {
    /// La velocidad que una vista acaba de preguntar.
    pub(crate) fn mini_finger(&mut self, x: f32) { if self.mini.on { self.mini.finger = Some((x, Instant::now())); } }

    /// Duración nueva para un cambio de página del escritorio o del menú de
    /// aplicaciones; nada si es otro movimiento.
    pub(crate) fn mini_page_time(&mut self, dx: i32, dy: i32, asked: i32) -> Option<i32> {
        // Las que usa TouchWiz: dos por píxel, y 400 o 600 en el menú.
        if !self.mini_home_on_top() || dx == 0 || dy != 0 || !(asked == dx.abs() * 2 || matches!(asked, 400 | 600)) { return None; }
        let speed = self.mini.finger.take().filter(|f| f.1.elapsed() < Duration::from_millis(80)).map_or(0.0, |f| -f.0);
        Some(page_time(dx, self.display_width, speed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_pagina_sigue_al_dedo() {
        assert_eq!(page_time(540, 540, 0.0), 380, "a pulso");
        assert_eq!(page_time(400, 540, 4000.0), 300, "sale a la velocidad del dedo");
        assert_eq!(page_time(400, 540, 30_000.0), 160, "nunca de golpe");
        assert!(page_time(-100, 540, 2000.0) < 260, "al volver atrás no corre");
        assert!(page_time(20, 540, 0.0) < page_time(500, 540, 0.0));
    }

    #[test]
    fn las_curvas_empiezan_y_acaban_en_su_sitio() {
        for f in [ease, viscous] {
            assert!(f(0.0).abs() < 1e-6 && (f(1.0) - 1.0).abs() < 1e-6);
            assert!((0..50).all(|i| f(i as f64 / 50.0) <= f((i + 1) as f64 / 50.0)));
        }
        assert!(ease(0.5) > 0.8 && viscous(0.02) < 0.02);
    }
}
