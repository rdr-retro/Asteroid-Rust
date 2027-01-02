//! El teclado del Galaxy Mini (Samsung Keypad, `AxT9IME.apk`): sus dibujos y
//! las medidas de `kbd_qwerty`, sobre una rejilla de 240 x 150 puntos.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const GRID: (i32, i32) = (240, 150);
/// Alto de las teclas, y lo que hay hasta la fila siguiente.
const TALL: i32 = 31;
const STEP: i32 = 37;

/// Letras, mayúsculas y las dos páginas de símbolos. La ñ, que en el teléfono
/// sale al mantener la n, tiene su tecla.
const PAGES: [[&str; 3]; 4] = [
    ["qwertyuiop", "asdfghjklñ", "zxcvbnm"],
    ["QWERTYUIOP", "ASDFGHJKLÑ", "ZXCVBNM"],
    ["1234567890", "@#%&*/-+()", "?!\"':;,"],
    ["~=_<>{}[]|", "$€£¥¢áéíóú", "¿¡\\«»ü°"],
];

/// El dedo sobre el teclado: x e y en 32 bits cada uno; `NONE`, levantado.
static FINGER: AtomicU64 = AtomicU64::new(NONE);
const NONE: u64 = u64::MAX;
/// Dice si ha cambiado.
pub(crate) fn finger(at: Option<(i32, i32)>) -> bool {
    let v = at.map_or(NONE, |(x, y)| (x as u32 as u64) << 32 | y as u32 as u64);
    FINGER.swap(v, Relaxed) != v
}

pub(crate) fn height() -> i32 { dp(GRID.1 as f32 * 320.0 / GRID.0 as f32) }

pub(crate) struct Key { pub hit: KeyHit, label: String, icon: &'static str, area: (i32, i32, i32, i32) }

pub(crate) fn keys(page: usize, width: i32, bottom: i32) -> Vec<Key> {
    let (top, tall) = (bottom - height(), height());
    let mut out = Vec::new();
    let mut add = |x: i32, row: i32, w: i32, hit: KeyHit, label: &str, icon: &'static str| {
        let y = 5 + row * STEP;
        let (x0, x1) = (width * x / GRID.0, width * (x + w) / GRID.0);
        let (y0, y1) = (tall * y / GRID.1, tall * (y + TALL) / GRID.1);
        out.push(Key { hit, label: label.into(), icon, area: (x0, top + y0, x1 - x0, y1 - y0) });
    };
    for (row, (chars, left)) in PAGES[page].iter().zip([1, 1, 37]).enumerate() {
        for (i, c) in chars.chars().enumerate() { add(left + i as i32 * 24, row as i32, 22, KeyHit::Char(c), &c.to_string(), ""); }
    }
    let (text, shift) = [("", "qwerty_icon_shift_nonshift"), ("", "qwerty_icon_shift_shift"), ("1/2", ""), ("2/2", "")][page];
    add(1, 2, 31, KeyHit::Shift, text, shift);
    add(208, 2, 31, KeyHit::Backspace, "", "qwerty_icon_del");
    add(1, 3, 38, KeyHit::Symbols, if page < 2 { "?123" } else { "abc" }, "");
    add(41, 3, 110, KeyHit::Space, "", "qwerty_icon_space");
    add(153, 3, 22, KeyHit::Char('.'), ".", "");
    add(177, 3, 22, KeyHit::Hide, "", "qwerty_icon_setting");
    add(201, 3, 38, KeyHit::Enter, "", "qwerty_icon_enter");
    out
}

/// La tecla más cercana al dedo: entre dos teclas no hay hueco.
pub(crate) fn hit(page: usize, x: i32, y: i32, width: i32, bottom: i32) -> Option<KeyHit> {
    if y < bottom - height() { return None; }
    nearest(&keys(page, width, bottom), x, y).map(|k| k.hit)
}

fn nearest(keys: &[Key], x: i32, y: i32) -> Option<&Key> {
    keys.iter().min_by_key(|k| {
        let (a, b, w, h) = k.area;
        let (dx, dy) = ((a - x).max(x - a - w + 1).max(0) as i64, (b - y).max(y - b - h + 1).max(0) as i64);
        dx * dx + dy * dy
    })
}

/// Falso si faltan los dibujos.
pub(crate) fn draw(fb: &mut Framebuffer, page: usize, width: i32, bottom: i32) -> bool {
    let top = bottom - height();
    if !super::mini::put(fb, "teclado/sip_bg_keyboard", (0, top, width, fb.height as i32 - top), true) { return false; }
    let list = keys(page, width, bottom);
    let at = FINGER.load(Relaxed);
    let at = (at != NONE).then_some(((at >> 32) as u32 as i32, at as u32 as i32)).filter(|p| p.1 >= top);
    let down = at.and_then(|(x, y)| nearest(&list, x, y)).map(|k| k.area);
    for k in &list {
        let (x, y, w, h) = k.area;
        let pressed = down == Some(k.area);
        let light = matches!(k.hit, KeyHit::Char(_) | KeyHit::Space);
        super::mini::put(fb, if pressed { "teclado/sip_key_bg_press.9" } else if light { "teclado/sip_key_bg_normal.9" } else { "teclado/sip_key_bg_option.9" }, k.area, true);
        if !k.icon.is_empty() {
            let name = if pressed && !k.icon.contains("shift") { format!("teclado/{}_press", k.icon) } else { format!("teclado/{}", k.icon) };
            super::mini::put(fb, &name, k.area, false);
        }
        let ink = if light && !pressed { 0xff1c_1c1c } else { 0xffff_ffff };
        super::mini::ink_label(fb, (x, y, w, h), &k.label, dp(if light { 22.0 } else { 16.0 }) as f32, false, true, ink);
    }
    // La letra pulsada, en grande por encima del dedo.
    if let Some(k) = list.iter().find(|k| down == Some(k.area) && matches!(k.hit, KeyHit::Char(_))) {
        let (x, y, w, h) = k.area;
        let (bw, bh) = (w * 5 / 3, h * 3 / 2);
        let bubble = ((x + (w - bw) / 2).clamp(0, (width - bw).max(0)), y - bh, bw, bh);
        super::mini::put(fb, "teclado/sip_bubble_bg.9", bubble, true);
        super::mini::ink_label(fb, bubble, &k.label, dp(32.0) as f32, false, true, 0xffff_ffff);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_teclas_caben_y_no_se_pisan() {
        for page in 0..4 {
            let list = keys(page, 540, 960);
            for (i, k) in list.iter().enumerate() {
                let (x, y, w, h) = k.area;
                assert!(x >= 0 && x + w <= 540 && y >= 960 - height() && y + h <= 960, "{} fuera", k.label);
                for o in &list[..i] {
                    let (a, b, c, d) = o.area;
                    assert!(x >= a + c || a >= x + w || y >= b + d || b >= y + h, "{} pisa {}", k.label, o.label);
                }
                assert_eq!(hit(page, x + w / 2, y + h / 2, 540, 960), Some(k.hit));
            }
        }
    }

    #[test]
    fn el_hueco_entre_teclas_es_de_la_mas_cercana() {
        assert_eq!(hit(0, 0, 959, 540, 960), Some(KeyHit::Symbols));
        assert_eq!(hit(0, 100, 960 - height() - 1, 540, 960), None, "encima del teclado");
    }
}
