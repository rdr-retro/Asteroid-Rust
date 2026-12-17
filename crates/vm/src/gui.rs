//! Minimal real GUI for the Android 2.x port (milestone 3): a View
//! tree inflated from a binary layout, measure/layout passes, and a
//! software Canvas over an RGBA framebuffer. Generic Android 2
//! semantics (LinearLayout weights, gravity, padding/margin,
//! visibility), not per-app patches. What is not implemented
//! (RelativeLayout rules beyond parent alignment, nine-patch
//! stretching, animations) is recorded in node warnings / framework
//! log, never faked as drawn.


pub const MATCH_PARENT: i32 = -1;
pub const WRAP_CONTENT: i32 = -2;

#[derive(Debug, Clone, PartialEq)]
pub struct GuiImage {
    pub width: usize,
    pub height: usize,
    /// ARGB pixels, row-major.
    pub pixels: Vec<u32>,
    /// True for `.9.png`: the 1px border holds stretch marks and is
    /// not drawn; content stretches in the marked segments.
    pub nine_patch: bool,
}

impl GuiImage {
    pub fn new(width: usize, height: usize, fill: u32) -> GuiImage {
        GuiImage { width, height, pixels: vec![fill; width * height], nine_patch: false }
    }
    pub fn pixel(&self, x: usize, y: usize) -> u32 {
        if x >= self.width || y >= self.height { 0 } else { self.pixels[y * self.width + x] }
    }
    /// Blit scaled into rect (x,y,w,h) of a framebuffer, alpha-blended,
    /// clipped. Nine-patch borders are honoured segment by segment.
    pub fn blit(&self, fb: &mut Framebuffer, clip: (i32,i32,i32,i32), x: i32, y: i32, w: i32, h: i32) {
        if self.width == 0 || self.height == 0 || w <= 0 || h <= 0 { return; }
        let axis_map = |dst_len: i32, src_len: usize, marks: &[bool]| -> Vec<usize> {
            let mut out = Vec::with_capacity(dst_len.max(0) as usize);
            if marks.is_empty() {
                for d in 0..dst_len.max(0) {
                    out.push(((d as usize) * src_len / dst_len.max(1) as usize).min(src_len - 1));
                }
                return out;
            }
            let fixed = marks.iter().filter(|m| !**m).count() as i32;
            let stretch_src = marks.iter().filter(|m| **m).count() as i32;
            let stretch_dst = (dst_len - fixed).max(0);
            let mut sizes: Vec<i32> = marks.iter().map(|m| {
                if *m { if stretch_src > 0 { stretch_dst / stretch_src } else { 0 } } else { 1 }
            }).collect();
            // Remainder goes to the last stretch segment (or last fixed).
            let total: i32 = sizes.iter().sum();
            if total != dst_len {
                if let Some(i) = marks.iter().rposition(|m| *m).or_else(|| marks.len().checked_sub(1)) {
                    sizes[i] = (sizes[i] + (dst_len - total)).max(0);
                }
            }
            for (i, sz) in sizes.iter().enumerate() {
                for _ in 0..*sz { out.push(i); }
            }
            out.truncate(dst_len.max(0) as usize);
            while (out.len() as i32) < dst_len { out.push(src_len - 1); }
            out
        };
        let (x_marks, y_marks): (Vec<bool>, Vec<bool>) = if self.nine_patch && self.width > 2 && self.height > 2 {
            ((1..self.width-1).map(|i| self.pixel(i,0) >> 24 != 0).collect(),
             (1..self.height-1).map(|i| self.pixel(0,i) >> 24 != 0).collect())
        } else { (Vec::new(), Vec::new()) };
        let (src_w, src_h, off) = if x_marks.is_empty() { (self.width, self.height, 0usize) } else { (self.width-2, self.height-2, 1usize) };
        let x_map = axis_map(w, src_w, &x_marks);
        let y_map = axis_map(h, src_h, &y_marks);
        for py in 0..h {
            let sy = off + y_map[py as usize].min(src_h-1);
            for px in 0..w {
                let sx = off + x_map[px as usize].min(src_w-1);
                let (fx, fy) = (x+px, y+py);
                if fx >= clip.0 && fy >= clip.1 && fx < clip.0+clip.2 && fy < clip.1+clip.3 {
                    fb.blend_pixel(fx, fy, self.pixel(sx, sy));
                }
            }
        }
    }
}

/// One posted notification as the SystemUI of the port draws it.
/// Strings come from the app's Notification object (tickerText and
/// the setLatestEventInfo title/text); nothing is invented here.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationItem {
    pub app_label: String,
    pub title: String,
    pub text: String,
    pub ticker: String,
    /// Short time label (HH:MM UTC) from Notification.when, "" if 0.
    pub when_label: String,
    pub ongoing: bool,
}

/// Classic Android 2 status bar height (25dp at density 1).
pub const STATUS_BAR_H: i32 = 25;
pub const SHADE_HEADER_H: i32 = 30;
pub const SHADE_ROW_H: i32 = 58;
pub const SHADE_CLEAR_H: i32 = 38;

/// Height of the notification shade panel below the status bar.
pub fn shade_height(count: usize) -> i32 {
    let rows = (count.max(1)) as i32 * SHADE_ROW_H;
    let clear = if count > 0 { SHADE_CLEAR_H } else { 0 };
    SHADE_HEADER_H + rows + clear
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShadeHit {
    Row(usize),
    Clear,
    /// Tap on the dimmed area below the panel: close the shade.
    Close,
}

/// Hit-test the open shade at framebuffer coordinates.
pub fn shade_hit(x: i32, y: i32, width: i32, count: usize) -> Option<ShadeHit> {
    if y < STATUS_BAR_H {
        return None;
    }
    let panel_h = shade_height(count);
    if y >= STATUS_BAR_H + panel_h {
        return Some(ShadeHit::Close);
    }
    let rows_y = STATUS_BAR_H + SHADE_HEADER_H;
    if y < rows_y {
        return None; // header: date/carrier area, not clickable
    }
    let rel = y - rows_y;
    let row = (rel / SHADE_ROW_H) as usize;
    if row < count {
        return Some(ShadeHit::Row(row));
    }
    // Clear button, centred, below the rows.
    let clear_y = rows_y + count as i32 * SHADE_ROW_H;
    if count > 0 && y >= clear_y && y < clear_y + SHADE_CLEAR_H {
        let bw = 130;
        let bx = (width - bw) / 2;
        if x >= bx && x < bx + bw {
            return Some(ShadeHit::Clear);
        }
        return None;
    }
    None
}

#[derive(Debug, Clone)]
pub struct ViewNode {
    /// Java descriptor, e.g. `Landroid/widget/TextView;`.
    pub class: String,
    pub id: i32,
    pub text: String,
    pub hint: String,
    pub text_size_sp: f32,
    pub text_color: Option<u32>,
    pub bold: bool,
    pub orientation_vertical: bool,
    pub layout_width: i32,
    pub layout_height: i32,
    pub weight: f32,
    pub gravity: i32,
    pub layout_gravity: i32,
    pub padding: [i32; 4], // left, top, right, bottom (px, density 1)
    pub margin: [i32; 4],
    pub background: Option<u32>,
    pub background_image: Option<GuiImage>,
    pub src_image: Option<GuiImage>,
    /// View visibility constants: 0 visible, 4 invisible, 8 gone.
    pub visibility: i32,
    pub enabled: bool,
    pub clickable: bool,
    pub children: Vec<ViewNode>,
    pub warnings: Vec<String>,
    /// VM object handle mirroring this node (0 = not yet created).
    pub handle: u32,
    /// VM handle of the OnClickListener, if the app set one.
    pub on_click_listener: u32,
    /// VM handle of the adapter set on a ListView/GridView (0 = none).
    pub adapter_handle: u32,
    /// VM handle of AdapterView.OnItemClickListener (0 = none).
    pub on_item_click_listener: u32,
    /// Adapter position when this node is a list/grid row (-1 = not a row).
    pub item_position: i32,
    /// ExpandableListView group position (-1 = not expandable row).
    pub group_position: i32,
    /// ExpandableListView child position (-1 = group row).
    pub child_position: i32,
    /// EditText focus (cursor drawn, host typing goes here).
    pub focused: bool,
    /// GridView columns (0 = auto, we use 2).
    pub num_columns: i32,
    /// RelativeLayout rules: (rule name, anchor id or bool as 0/1).
    pub relative_rules: Vec<(String, i32)>,
    pub tag: String,
    /// True when the view class extends RelativeLayout (custom
    /// subclasses included, set by the VM at handle assignment).
    pub relative_layout: bool,
    /// Computed bounds (x, y, w, h) after layout.
    pub bounds: (i32, i32, i32, i32),
    /// Vertical scroll offset px (ListView/GridView/ScrollView).
    pub scroll_offset: i32,
    /// Total content height px after layout (for scroll clamping).
    pub content_height: i32,
    /// CellLayout cell coordinates (-1 = unset).
    pub cell_x: i32,
    pub cell_y: i32,
    pub cell_span_x: i32,
    pub cell_span_y: i32,
}

impl ViewNode {
    pub fn new(class: &str) -> ViewNode {
        ViewNode {
            class: class.to_string(),
            id: -1,
            text: String::new(),
            hint: String::new(),
            text_size_sp: 14.0,
            text_color: None,
            bold: false,
            orientation_vertical: true,
            layout_width: WRAP_CONTENT,
            layout_height: WRAP_CONTENT,
            weight: 0.0,
            gravity: 0,
            layout_gravity: -1,
            padding: [0; 4],
            margin: [0; 4],
            background: None,
            background_image: None,
            src_image: None,
            visibility: 0,
            enabled: true,
            clickable: false,
            children: Vec::new(),
            warnings: Vec::new(),
            handle: 0,
            on_click_listener: 0,
            adapter_handle: 0,
            on_item_click_listener: 0,
            item_position: -1,
            group_position: -1,
            child_position: -1,
            focused: false,
            num_columns: 0,
            relative_rules: Vec::new(),
            tag: String::new(),
            relative_layout: false,
            bounds: (0, 0, 0, 0),
            scroll_offset: 0,
            content_height: 0,
            cell_x: -1,
            cell_y: -1,
            cell_span_x: 1,
            cell_span_y: 1,
        }
    }

    pub fn simple_name(&self) -> &str {
        let inner = self.class.trim_start_matches('L').trim_end_matches(';');
        inner.rsplit('/').next().unwrap_or(inner)
    }

    pub fn find_by_id(&mut self, id: i32) -> Option<&mut ViewNode> {
        if self.id == id && id != -1 {
            return Some(self);
        }
        for child in &mut self.children {
            if let Some(found) = child.find_by_id(id) {
                return Some(found);
            }
        }
        None
    }

    pub fn find_by_handle(&mut self, handle: u32) -> Option<&mut ViewNode> {
        if self.handle == handle && handle != 0 {
            return Some(self);
        }
        for child in &mut self.children {
            if let Some(found) = child.find_by_handle(handle) {
                return Some(found);
            }
        }
        None
    }

    pub fn find_by_handle_ref(&self, handle: u32) -> Option<&ViewNode> {
        if self.handle == handle && handle != 0 {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find_by_handle_ref(handle))
    }

    pub fn parent_handle_of(&self, handle: u32) -> Option<u32> {
        for child in &self.children {
            if child.handle == handle && handle != 0 {
                return Some(self.handle);
            }
            if let Some(found) = child.parent_handle_of(handle) {
                return Some(found);
            }
        }
        None
    }

    pub fn bring_child_to_front(&mut self, handle: u32) -> bool {
        if let Some(pos) = self.children.iter().position(|c| c.handle == handle && handle != 0) {
            let child = self.children.remove(pos);
            self.children.push(child);
            return true;
        }
        self.children.iter_mut().any(|c| c.bring_child_to_front(handle))
    }

    pub fn collect_warnings(&self, out: &mut Vec<String>) {
        for w in &self.warnings {
            out.push(format!("{}: {w}", self.simple_name()));
        }
        for child in &self.children {
            child.collect_warnings(out);
        }
    }

    pub fn count_nodes(&self) -> usize {
        1 + self.children.iter().map(|c| c.count_nodes()).sum::<usize>()
    }
}

/// One XmlPullParser event from a binary XML resource.
/// event_type: 2=START_TAG, 3=END_TAG (XmlPullParser constants).
/// Attribute tuple: (namespace, name, value, data_type, data, resource_id).
#[derive(Debug, Clone)]
pub struct XmlEvent {
    pub event_type: i32,
    pub name: String,
    pub depth: i32,
    pub attributes: Vec<(String, String, String, u8, u32, u32)>,
}

/// Host-provided APK resources for the VM: layout inflation and
/// string resolution. Implemented by the apk crate; the VM itself
/// knows nothing about ZIP/AXML.
pub trait ResourceProvider: Send {
    fn inflate_layout(&self, res_id: u32) -> Result<ViewNode, String>;
    fn string(&self, res_id: u32) -> Option<String>;
    /// Raw bytes of an APK asset (`assets/<name>`), if present.
    fn asset(&self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    /// Names directly under `assets/<dir>` (empty for root).
    fn asset_list(&self, _dir: &str) -> Vec<String> {
        Vec::new()
    }
    /// Resolve an implicit intent against the APK manifest
    /// intent-filters. Returns the activity class descriptor.
    fn resolve_activity(&self, _action: &str, _mime_type: &str) -> Option<String> {
        None
    }
    /// Resources.getIdentifier against the APK resource table.
    fn identifier(&self, _name: &str, _def_type: &str, _def_package: &str) -> Option<u32> {
        None
    }
    /// XmlPullParser events for a binary XML resource (layout/xml/anim).
    fn xml_events(&self, _res_id: u32) -> Vec<XmlEvent> {
        Vec::new()
    }
    /// Bag/array resource values: (data_type, data, string).
    fn array_values(&self, _res_id: u32) -> Vec<(u8, u32, Option<String>)> {
        Vec::new()
    }
    /// Decoded drawable image for a resource id (PNG/nine-patch/XML
    /// selector resolved), for Resources.getDrawable / BitmapFactory.
    fn drawable_image(&self, _res_id: u32) -> Option<GuiImage> {
        None
    }
    /// Raw typed value (data_type, data) from resources.arsc for
    /// dimension/color/integer/bool/float resources.
    fn typed_value(&self, _res_id: u32) -> Option<(u8, u32)> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct Framebuffer {
    pub width: usize,
    pub height: usize,
    /// ARGB pixels, row-major.
    pub pixels: Vec<u32>,
}

impl Framebuffer {
    pub fn new(width: usize, height: usize, fill: u32) -> Framebuffer {
        Framebuffer {
            width,
            height,
            pixels: vec![fill; width * height],
        }
    }

    pub fn blend_pixel(&mut self, x: i32, y: i32, argb: u32) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let a = (argb >> 24) & 0xff;
        if a == 0 {
            return;
        }
        let idx = y as usize * self.width + x as usize;
        if a == 0xff {
            self.pixels[idx] = argb;
            return;
        }
        let dst = self.pixels[idx];
        let mix = |s: u32, d: u32| (s * a + d * (255 - a)) / 255;
        let r = mix((argb >> 16) & 0xff, (dst >> 16) & 0xff);
        let g = mix((argb >> 8) & 0xff, (dst >> 8) & 0xff);
        let b = mix(argb & 0xff, dst & 0xff);
        self.pixels[idx] = 0xff00_0000 | (r << 16) | (g << 8) | b;
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, argb: u32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.blend_pixel(xx, yy, argb);
            }
        }
    }

    /// Encode as PNG (stored zlib blocks; no compression library).
    pub fn to_png(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity((self.width * 4 + 1) * self.height);
        for y in 0..self.height {
            raw.push(0u8); // filter: none
            for x in 0..self.width {
                let p = self.pixels[y * self.width + x];
                raw.extend_from_slice(&[
                    (p >> 16) as u8,
                    (p >> 8) as u8,
                    p as u8,
                    (p >> 24) as u8,
                ]);
            }
        }
        let mut idat = vec![0x78, 0x01]; // zlib header, stored blocks
        for chunk in raw.chunks(65_535) {
            let last = chunk.len() < 65_535 || chunk.as_ptr() as usize + chunk.len() >= raw.as_ptr() as usize + raw.len();
            idat.push(if last { 1 } else { 0 });
            let len = chunk.len() as u16;
            idat.extend_from_slice(&len.to_le_bytes());
            idat.extend_from_slice(&(!len).to_le_bytes());
            idat.extend_from_slice(chunk);
        }
        idat.extend_from_slice(&adler32(&raw).to_be_bytes());
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(self.width as u32).to_be_bytes());
        ihdr.extend_from_slice(&(self.height as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
        push_chunk(&mut png, b"IHDR", &ihdr);
        push_chunk(&mut png, b"IDAT", &idat);
        push_chunk(&mut png, b"IEND", &[]);
        png
    }
}

fn push_chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(&(data.len() as u32).to_be_bytes());
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let mut crc_data = Vec::with_capacity(4 + data.len());
    crc_data.extend_from_slice(kind);
    crc_data.extend_from_slice(data);
    png.extend_from_slice(&crc32(&crc_data).to_be_bytes());
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

// ---- Text (Droid Sans, the original Android 2 font) ----
//
// DroidSans.ttf / DroidSans-Bold.ttf / DroidSansMono.ttf come from
// AOSP frameworks/base data/fonts at tag android-2.3.7_r1 (the same
// Droid family shipped since Android 2.0), Apache License 2.0; see
// crates/vm/assets/fonts/NOTICE. Rasterised with ab_glyph (pure
// Rust, no native deps) at the exact px size the framework asks
// for: textSize in sp == px at density 1, like Android 2 mdpi.

use ab_glyph::{point, Font, FontArc, Glyph, PxScale, ScaleFont};
use std::sync::OnceLock;

fn font(bold: bool) -> &'static FontArc {
    static REGULAR: OnceLock<FontArc> = OnceLock::new();
    static BOLD: OnceLock<FontArc> = OnceLock::new();
    let cell = if bold { &BOLD } else { &REGULAR };
    cell.get_or_init(|| {
        let bytes: &[u8] = if bold {
            include_bytes!("../assets/fonts/DroidSans-Bold.ttf")
        } else {
            include_bytes!("../assets/fonts/DroidSans.ttf")
        };
        FontArc::try_from_slice(bytes).expect("bundled Droid Sans parses")
    })
}

/// Monospace face (Droid Sans Mono), for completeness with the
/// Android 2 font set; the GUI text paths use sans/bold.
#[allow(dead_code)]
fn font_mono() -> &'static FontArc {
    static MONO: OnceLock<FontArc> = OnceLock::new();
    MONO.get_or_init(|| {
        FontArc::try_from_slice(include_bytes!("../assets/fonts/DroidSansMono.ttf"))
            .expect("bundled Droid Sans Mono parses")
    })
}

fn px_scale(text_size_sp: f32) -> PxScale {
    // Android textSize is the em size in px at density 1. Guard
    // against unset/zero sizes from layouts without textSize.
    let px = if text_size_sp > 1.0 { text_size_sp } else { 14.0 };
    PxScale::from(px)
}

pub fn measure_text(text: &str, text_size_sp: f32, bold: bool) -> i32 {
    let scaled = font(bold).as_scaled(px_scale(text_size_sp));
    let mut width = 0.0f32;
    let mut prev: Option<ab_glyph::GlyphId> = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev {
            width += scaled.kern(p, id);
        }
        width += scaled.h_advance(id);
        prev = Some(id);
    }
    width.ceil() as i32
}

pub fn line_height(text_size_sp: f32) -> i32 {
    let scaled = font(false).as_scaled(px_scale(text_size_sp));
    (scaled.ascent() - scaled.descent() + scaled.line_gap()).ceil() as i32
}

/// Wrap text to `max_width` px on word boundaries (hard-break long
/// words). Returns lines; empty text yields one empty line.
pub fn wrap_text(text: &str, max_width: i32, text_size_sp: f32, bold: bool) -> Vec<String> {
    if max_width <= 0 {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split(' ') {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if measure_text(&candidate, text_size_sp, bold) <= max_width || current.is_empty() {
                current = candidate;
            } else {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
            }
            // Hard-break a single word wider than the line.
            while measure_text(&current, text_size_sp, bold) > max_width
                && current.chars().count() > 1
            {
                let mut cut = current.len();
                while cut > 1 && measure_text(&current[..cut], text_size_sp, bold) > max_width {
                    cut -= 1;
                    while !current.is_char_boundary(cut) {
                        cut -= 1;
                    }
                }
                lines.push(current[..cut].to_string());
                current = current[cut..].to_string();
            }
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Draw text with its top at `y` (callers position by line box, as
/// before); the baseline sits at y + ascent.
fn draw_text(
    fb: &mut Framebuffer,
    clip: (i32, i32, i32, i32),
    x: i32,
    y: i32,
    text: &str,
    text_size_sp: f32,
    bold: bool,
    color: u32,
) {
    let f = font(bold);
    let scale = px_scale(text_size_sp);
    let scaled = f.as_scaled(scale);
    let baseline = y as f32 + scaled.ascent();
    let mut caret = x as f32;
    let mut prev: Option<ab_glyph::GlyphId> = None;
    let base_alpha = (color >> 24) & 0xff;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev {
            caret += scaled.kern(p, id);
        }
        let glyph: Glyph = id.with_scale_and_position(scale, point(caret, baseline));
        caret += scaled.h_advance(id);
        prev = Some(id);
        if let Some(outlined) = f.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, coverage| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px >= clip.0 && py >= clip.1 && px < clip.0 + clip.2 && py < clip.1 + clip.3 {
                    let a = (coverage * base_alpha as f32) as u32;
                    if a > 0 {
                        fb.blend_pixel(px, py, (a << 24) | (color & 0x00ff_ffff));
                    }
                }
            });
        }
    }
}

/// Draw text into a GuiImage (Canvas.drawText on a Bitmap).
/// `y` is the baseline, as in Android Canvas.
pub fn draw_text_on_image(img: &mut GuiImage, x: i32, baseline_y: i32, text: &str, size: f32, bold: bool, color: u32) {
    let mut fb = Framebuffer { width: img.width, height: img.height, pixels: std::mem::take(&mut img.pixels) };
    let clip = (0, 0, img.width as i32, img.height as i32);
    // draw_text positions by line-box top; convert baseline -> top.
    let top = baseline_y - (line_height(size) as f32 * 0.8) as i32;
    draw_text(&mut fb, clip, x, top, text, size, bold, color);
    img.pixels = fb.pixels;
}

/// Fill a rect of a GuiImage (Canvas.drawRect/drawColor).
pub fn fill_image_rect(img: &mut GuiImage, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let mut fb = Framebuffer { width: img.width, height: img.height, pixels: std::mem::take(&mut img.pixels) };
    fb.fill_rect(x, y, w, h, color);
    img.pixels = fb.pixels;
}

// ---- Measure / layout ----

fn is_container(node: &ViewNode) -> bool {
    !node.children.is_empty()
        || matches!(
            node.simple_name(),
            "LinearLayout"
                | "RelativeLayout"
                | "FrameLayout"
                | "ScrollView"
                | "ListView"
                | "GridView"
                | "ViewGroup"
        )
}

/// Intrinsic (wrap-content) size of a node given available space.
fn measure(node: &ViewNode, avail_w: i32, avail_h: i32) -> (i32, i32) {
    let pad_w = node.padding[0] + node.padding[2];
    let pad_h = node.padding[1] + node.padding[3];
    let inner_w = (avail_w - pad_w).max(0);
    let name = node.simple_name();
    let (mut w, mut h) = match name {
        "TextView" | "Button" | "CheckBox" | "RadioButton" | "ToggleButton" | "BubbleTextView" => {
            let text = if node.text.is_empty() { &node.hint } else { &node.text };
            let lines = wrap_text(text, inner_w.max(1), node.text_size_sp, node.bold);
            let tw = lines
                .iter()
                .map(|l| measure_text(l, node.text_size_sp, node.bold))
                .max()
                .unwrap_or(0);
            let th = lines.len() as i32 * line_height(node.text_size_sp);
            let min_h = if name == "TextView" { 0 } else { 40 };
            (tw + pad_w, (th + pad_h).max(min_h))
        }
        "EditText" | "AutoCompleteTextView" => {
            let text = if node.text.is_empty() { &node.hint } else { &node.text };
            let tw = measure_text(text, node.text_size_sp, node.bold);
            (tw + pad_w + 12, (line_height(node.text_size_sp) + pad_h).max(44))
        }
        "ImageView" | "ImageButton" => match &node.src_image {
            Some(img) => (
                img.width as i32 + pad_w,
                img.height as i32 + pad_h,
            ),
            None => (48, 48),
        },
        "ProgressBar" => (48, 48),
        "ListView" | "ExpandableListView" | "GridView" => (avail_w, avail_h),
        _ if is_container(node) => {
            if (name == "LinearLayout" && !node.orientation_vertical) || name == "TabWidget" {
                let mut tw = pad_w;
                let mut th = 0;
                for child in node.children.iter().filter(|c| c.visibility != 8) {
                    let (cw, mut ch) = child_size(child, inner_w, avail_h - pad_h);
                    if child.layout_height == MATCH_PARENT {
                        ch = measure(child, inner_w, avail_h - pad_h).1;
                    }
                    tw += cw + child.margin[0] + child.margin[2];
                    th = th.max(ch + child.margin[1] + child.margin[3]);
                }
                (tw, th + pad_h)
            } else if name == "LinearLayout" {
                let mut tw = 0;
                let mut th = pad_h;
                for child in node.children.iter().filter(|c| c.visibility != 8) {
                    let (cw, ch) = child_size(child, inner_w, avail_h - pad_h);
                    tw = tw.max(cw + child.margin[0] + child.margin[2]);
                    th += ch + child.margin[1] + child.margin[3];
                }
                (tw + pad_w, th)
            } else {
                // Frame/Relative/Scroll: stack, size = largest child.
                let mut tw = 0;
                let mut th = 0;
                for child in node.children.iter().filter(|c| c.visibility != 8) {
                    let (cw, ch) = child_size(child, inner_w, avail_h - pad_h);
                    tw = tw.max(cw + child.margin[0] + child.margin[2]);
                    th = th.max(ch + child.margin[1] + child.margin[3]);
                }
                (tw + pad_w, th + pad_h)
            }
        }
        _ => match (&node.src_image, &node.background_image) {
            (Some(img), _) | (_, Some(img)) => {
                (img.width as i32 + pad_w, img.height as i32 + pad_h)
            }
            _ => (pad_w, pad_h),
        },
    };
    if node.layout_width >= 0 {
        w = node.layout_width;
    }
    if node.layout_height >= 0 {
        h = node.layout_height;
    }
    (w.min(avail_w.max(w)), h)
}

/// Size a child will get inside a parent with `avail` space.
fn child_size(node: &ViewNode, avail_w: i32, avail_h: i32) -> (i32, i32) {
    if node.visibility == 8 {
        return (0, 0);
    }
    let (mw, mh) = measure(node, avail_w, avail_h);
    let w = match node.layout_width {
        MATCH_PARENT => (avail_w - node.margin[0] - node.margin[2]).max(0),
        WRAP_CONTENT => mw.min(avail_w),
        px => px,
    };
    let h = match node.layout_height {
        MATCH_PARENT => (avail_h - node.margin[1] - node.margin[3]).max(0),
        WRAP_CONTENT => mh.min(avail_h),
        px => px,
    };
    (w.max(0), h.max(0))
}

/// Lay out `node` into rect (x, y, w, h), recursing into children.
pub fn layout(node: &mut ViewNode, x: i32, y: i32, w: i32, h: i32) {
    node.bounds = (x, y, w, h);
    if node.children.is_empty() {
        return;
    }
    let ix = x + node.padding[0];
    let iy = y + node.padding[1];
    let iw = (w - node.padding[0] - node.padding[2]).max(0);
    let ih = (h - node.padding[1] - node.padding[3]).max(0);
    let raw_name = node.simple_name().to_string();
    let name = if raw_name == "TabWidget" {
        "LinearLayout".to_string()
    } else {
        raw_name
    };
    let orientation_vertical = node.orientation_vertical && node.simple_name() != "TabWidget";
    if name == "Workspace" {
        // Home screens side by side; the middle screen is current
        // by default (Launcher2 default), others off-screen.
        let count = node.children.len() as i32;
        let current = if count > 0 { count / 2 } else { 0 };
        for (i, child) in node.children.iter_mut().enumerate() {
            if child.visibility == 8 { child.bounds = (ix, iy, 0, 0); continue; }
            layout(child, ix + (i as i32 - current) * iw, iy, iw, ih);
        }
    } else if name == "CellLayout" {
        // 4x4 home-screen grid (Android 2 phone default).
        let cols = 4; let rows = 4;
        let cell_w = (iw / cols).max(1);
        let cell_h = (ih / rows).max(1);
        let mut auto = 0i32;
        for child in &mut node.children {
            if child.visibility == 8 { child.bounds = (ix, iy, 0, 0); continue; }
            let (cx, cy) = if child.cell_x >= 0 && child.cell_y >= 0 {
                (child.cell_x, child.cell_y)
            } else {
                let v = (auto % cols, auto / cols); auto += 1; v
            };
            let span_x = child.cell_span_x.max(1);
            let span_y = child.cell_span_y.max(1);
            layout(child, ix + cx * cell_w, iy + cy * cell_h, cell_w * span_x, cell_h * span_y);
        }
    } else if name == "ListView" || name == "ExpandableListView" {
        // Rows stack vertically, full width, shifted by the scroll
        // offset; clipped at draw to the list bounds.
        let mut cy = iy - node.scroll_offset;
        for child in &mut node.children {
            if child.visibility == 8 {
                child.bounds = (ix, cy, 0, 0);
                continue;
            }
            let (_, ch) = child_size(child, iw, ih);
            let ch = ch.max(1);
            layout(child, ix + child.margin[0], cy + child.margin[1], iw - child.margin[0] - child.margin[2], ch);
            cy += ch + child.margin[1] + child.margin[3] + 1; // divider
        }
        node.content_height = cy - (iy - node.scroll_offset);
    } else if name == "GridView" {
        let cols = if node.num_columns > 0 { node.num_columns } else { 2 };
        let cell_w = (iw / cols).max(1);
        let mut cy = iy - node.scroll_offset;
        let mut idx = 0i32;
        let mut row_h = 0;
        for child in &mut node.children {
            if child.visibility == 8 {
                child.bounds = (ix, cy, 0, 0);
                continue;
            }
            if idx > 0 && idx % cols == 0 {
                cy += row_h + 1;
                row_h = 0;
            }
            let (_, ch) = child_size(child, cell_w, ih);
            let ch = ch.max(1);
            row_h = row_h.max(ch);
            layout(child, ix + (idx % cols) * cell_w, cy, cell_w, ch);
            idx += 1;
        }
        node.content_height = cy + row_h - (iy - node.scroll_offset);
    } else if name == "LinearLayout" && orientation_vertical {
        // First pass: non-weighted heights; leftover goes to weights.
        let total_weight: f32 = node
            .children
            .iter()
            .filter(|c| c.visibility != 8 && c.weight > 0.0)
            .map(|c| c.weight)
            .sum();
        let mut fixed = 0;
        for child in node.children.iter().filter(|c| c.visibility != 8) {
            if child.weight > 0.0 {
                // Weighted: sized from leftover below.
            } else if child.layout_height == MATCH_PARENT && total_weight == 0.0 {
                // Fills what the fixed siblings leave (ListView case).
                fixed += child.margin[1] + child.margin[3];
            } else if child.layout_height == MATCH_PARENT {
                // With weighted siblings, a match_parent child keeps
                // its intrinsic height (e.g. Music's SD-error area
                // whose children are gone) and weights take the rest.
                fixed += measure(child, iw, ih).1.min(ih) + child.margin[1] + child.margin[3];
            } else {
                let (_, ch) = child_size(child, iw, ih);
                fixed += ch + child.margin[1] + child.margin[3];
            }
        }
        let leftover = (ih - fixed).max(0);
        let match_count = node
            .children
            .iter()
            .filter(|c| {
                c.visibility != 8
                    && c.weight == 0.0
                    && c.layout_height == MATCH_PARENT
            })
            .count() as i32;
        let mut match_seen = 0i32;
        let mut cy = iy;
        // Gravity of the container itself (e.g. center_vertical).
        if total_weight == 0.0 && node.gravity & 0x70 == 0x10 && fixed < ih {
            cy += (ih - fixed) / 2;
        }
        for child in &mut node.children {
            if child.visibility == 8 {
                child.bounds = (ix, cy, 0, 0);
                continue;
            }
            let (mut cw, mut ch) = child_size(child, iw, ih);
            if child.layout_height == MATCH_PARENT && child.weight == 0.0 {
                ch = if total_weight > 0.0 {
                    measure(child, iw, ih).1.min(ih)
                } else if match_count > 0 {
                    // Several match_parent siblings share the leftover
                    // instead of each taking all of it (Music layout:
                    // message area + ExpandableListView).
                    match_seen += 1;
                    let base = leftover / match_count;
                    if match_seen == match_count {
                        leftover - base * (match_count - 1)
                    } else {
                        base
                    }
                } else {
                    leftover
                };
            }
            if child.weight > 0.0 && total_weight > 0.0 {
                ch = ((leftover as f32) * child.weight / total_weight) as i32;
                if child.layout_width == MATCH_PARENT {
                    cw = iw;
                }
            }
            let mut cx = ix + child.margin[0];
            let grav = if child.layout_gravity >= 0 {
                child.layout_gravity
            } else {
                node.gravity
            };
            if grav & 0x07 == 0x01 {
                cx = ix + (iw - cw) / 2;
            } else if grav & 0x07 == 0x05 {
                cx = ix + iw - cw - child.margin[2];
            }
            layout(child, cx, cy + child.margin[1], cw, ch);
            cy += ch + child.margin[1] + child.margin[3];
        }
    } else if name == "LinearLayout" {
        // Wrap-height row: match_parent children get the height of
        // the tallest non-match child, not the whole window.
        let ih = if node.layout_height == WRAP_CONTENT {
            node.children
                .iter()
                .filter(|c| c.visibility != 8 && c.layout_height != MATCH_PARENT)
                .map(|c| {
                    let (_, ch) = child_size(c, iw, ih);
                    ch + c.margin[1] + c.margin[3]
                })
                .max()
                .unwrap_or(ih)
                .min(ih)
        } else {
            ih
        };
        let total_weight: f32 = node
            .children
            .iter()
            .filter(|c| c.visibility != 8 && c.weight > 0.0)
            .map(|c| c.weight)
            .sum();
        let mut fixed = 0;
        let mut match_count = 0i32;
        for child in node.children.iter().filter(|c| c.visibility != 8) {
            if child.weight > 0.0 {
                // Weighted: sized from leftover below.
            } else if child.layout_width == MATCH_PARENT && total_weight == 0.0 {
                match_count += 1;
                fixed += child.margin[0] + child.margin[2];
            } else if child.layout_width == MATCH_PARENT {
                fixed += measure(child, iw, ih).0.min(iw) + child.margin[0] + child.margin[2];
            } else {
                let (cw, _) = child_size(child, iw, ih);
                fixed += cw + child.margin[0] + child.margin[2];
            }
        }
        let leftover = (iw - fixed).max(0);
        let mut match_seen = 0i32;
        let mut cx = ix;
        for child in &mut node.children {
            if child.visibility == 8 {
                child.bounds = (cx, iy, 0, 0);
                continue;
            }
            let (mut cw, ch) = child_size(child, iw, ih);
            if child.weight == 0.0
                && child.layout_width == MATCH_PARENT
                && total_weight > 0.0
            {
                cw = measure(child, iw, ih).0.min(iw);
            }
            if child.weight == 0.0
                && child.layout_width == MATCH_PARENT
                && match_count > 0
            {
                match_seen += 1;
                let base = leftover / match_count;
                cw = if match_seen == match_count {
                    leftover - base * (match_count - 1)
                } else {
                    base
                };
            }
            if child.weight > 0.0 && total_weight > 0.0 {
                cw = (((leftover - child.margin[0] - child.margin[2]) as f32)
                    * child.weight
                    / total_weight) as i32;
            }
            let mut cy = iy + child.margin[1];
            let grav = if child.layout_gravity >= 0 {
                child.layout_gravity
            } else {
                node.gravity
            };
            if grav & 0x70 == 0x10 {
                cy = iy + (ih - ch) / 2;
            } else if grav & 0x70 == 0x50 {
                cy = iy + ih - ch - child.margin[3];
            }
            layout(child, cx + child.margin[0], cy, cw, ch);
            cx += cw + child.margin[0] + child.margin[2];
        }
    } else if name == "RelativeLayout" || node.relative_layout {
        // Parent rules + sibling anchors by id (two passes so
        // forward references resolve once anchors are placed).
        let sizes: Vec<(i32, i32)> = node.children.iter().map(|c| {
            if c.visibility == 8 { (0, 0) } else { child_size(c, iw, ih) }
        }).collect();
        let mut placed: Vec<Option<(i32, i32)>> = vec![None; node.children.len()];
        for _pass in 0..3 {
            for i in 0..node.children.len() {
                if placed[i].is_some() || node.children[i].visibility == 8 {
                    continue;
                }
                let child = &node.children[i];
                let (cw, ch) = sizes[i];
                let mut cx = ix + child.margin[0];
                let mut cy = iy + child.margin[1];
                let mut ready = true;
                for (rule, anchor) in &child.relative_rules {
                    let anchor_bounds = node.children.iter().enumerate()
                        .find(|(_, c)| c.id == *anchor && c.id != -1)
                        .and_then(|(j, _)| placed[j].map(|(ax, ay)| (ax, ay, sizes[j].0, sizes[j].1)));
                    match rule.as_str() {
                        "layout_alignParentBottom" if *anchor != 0 => cy = iy + ih - ch - child.margin[3],
                        "layout_alignParentTop" if *anchor != 0 => cy = iy + child.margin[1],
                        "layout_alignParentLeft" if *anchor != 0 => cx = ix + child.margin[0],
                        "layout_alignParentRight" if *anchor != 0 => cx = ix + iw - cw - child.margin[2],
                        "layout_centerHorizontal" if *anchor != 0 => cx = ix + (iw - cw) / 2,
                        "layout_centerVertical" if *anchor != 0 => cy = iy + (ih - ch) / 2,
                        "layout_centerInParent" if *anchor != 0 => {
                            cx = ix + (iw - cw) / 2;
                            cy = iy + (ih - ch) / 2;
                        }
                        "layout_toLeftOf" => match anchor_bounds {
                            Some((ax, _, _, _)) => cx = ax - cw - child.margin[2],
                            None => ready = false,
                        },
                        "layout_toRightOf" => match anchor_bounds {
                            Some((ax, _, aw, _)) => cx = ax + aw + child.margin[0],
                            None => ready = false,
                        },
                        "layout_above" => match anchor_bounds {
                            Some((_, ay, _, _)) => cy = ay - ch - child.margin[3],
                            None => ready = false,
                        },
                        "layout_below" => match anchor_bounds {
                            Some((_, ay, _, ah)) => cy = ay + ah + child.margin[1],
                            None => ready = false,
                        },
                        "layout_alignLeft" => match anchor_bounds {
                            Some((ax, _, _, _)) => cx = ax + child.margin[0],
                            None => ready = false,
                        },
                        "layout_alignRight" => match anchor_bounds {
                            Some((ax, _, aw, _)) => cx = ax + aw - cw - child.margin[2],
                            None => ready = false,
                        },
                        "layout_alignTop" => match anchor_bounds {
                            Some((_, ay, _, _)) => cy = ay + child.margin[1],
                            None => ready = false,
                        },
                        "layout_alignBottom" => match anchor_bounds {
                            Some((_, ay, _, ah)) => cy = ay + ah - ch - child.margin[3],
                            None => ready = false,
                        },
                        _ => {}
                    }
                }
                if ready {
                    placed[i] = Some((cx, cy));
                }
            }
        }
        for i in 0..node.children.len() {
            let (cw, ch) = sizes[i];
            if node.children[i].visibility == 8 {
                node.children[i].bounds = (ix, iy, 0, 0);
                continue;
            }
            let (cx, cy) = placed[i].unwrap_or((ix + node.children[i].margin[0], iy + node.children[i].margin[1]));
            layout(&mut node.children[i], cx, cy, cw, ch);
        }
    } else {
        // Frame/Scroll/List: stack at top-left with gravity.
        let scroll_off = node.scroll_offset;
        let mut content_h = 0;
        for child in &mut node.children {
            if child.visibility == 8 {
                child.bounds = (ix, iy, 0, 0);
                continue;
            }
            let (cw, ch) = child_size(child, iw, ih);
            let mut cx = ix + child.margin[0];
            let mut cy = iy + child.margin[1];
            if name == "ScrollView" || name == "HorizontalScrollView" {
                cy -= scroll_off;
                content_h = ch + child.margin[1] + child.margin[3];
            }
            // FrameLayout semantics: child layout_gravity only,
            // default top-left (container gravity does not center).
            let grav = child.layout_gravity;
            if grav & 0x07 == 0x01 {
                cx = ix + (iw - cw) / 2;
            } else if grav & 0x07 == 0x05 {
                cx = ix + iw - cw - child.margin[2];
            }
            if grav & 0x70 == 0x10 {
                cy = iy + (ih - ch) / 2;
            } else if grav & 0x70 == 0x50 {
                cy = iy + ih - ch - child.margin[3];
            }
            layout(child, cx, cy, cw, ch);
        }
        if content_h > 0 { node.content_height = content_h; }
    }
}

// ---- Draw (Android 2 dark theme defaults) ----

const COLOR_WINDOW_BG: u32 = 0xff00_0000;
const COLOR_TEXT: u32 = 0xffff_ffff;
const COLOR_HINT: u32 = 0xff80_8080;
const COLOR_BUTTON_BG: u32 = 0xff3a_3a3a;
const COLOR_BUTTON_BORDER: u32 = 0xff6e_6e6e;
const COLOR_EDIT_BG: u32 = 0xffff_ffff;
const COLOR_EDIT_TEXT: u32 = 0xff00_0000;
const COLOR_DIVIDER: u32 = 0xff33_3333;

fn draw_image(fb: &mut Framebuffer, clip: (i32, i32, i32, i32), img: &GuiImage, x: i32, y: i32, w: i32, h: i32, stretch: bool) {
    if img.width == 0 || img.height == 0 || w <= 0 || h <= 0 {
        return;
    }
    let (dw, dh, dx, dy) = if stretch {
        (w, h, x, y)
    } else {
        let scale = (w as f32 / img.width as f32).min(h as f32 / img.height as f32).min(2.0);
        let dw = ((img.width as f32 * scale) as i32).max(1);
        let dh = ((img.height as f32 * scale) as i32).max(1);
        (dw, dh, x + (w - dw) / 2, y + (h - dh) / 2)
    };
    img.blit(fb, clip, dx, dy, dw, dh);
}

fn border(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, color: u32) {
    fb.fill_rect(x, y, w, 1, color);
    fb.fill_rect(x, y + h - 1, w, 1, color);
    fb.fill_rect(x, y, 1, h, color);
    fb.fill_rect(x + w - 1, y, 1, h, color);
}

fn draw_node(fb: &mut Framebuffer, node: &ViewNode, clip: (i32, i32, i32, i32)) {
    if node.visibility != 0 {
        return;
    }
    let (x, y, w, h) = node.bounds;
    if w <= 0 || h <= 0 {
        return;
    }
    let name = node.simple_name();
    // Background.
    if let Some(bg) = node.background {
        fb.fill_rect(x, y, w, h, bg);
    }
    if let Some(img) = &node.background_image {
        draw_image(fb, clip, img, x, y, w, h, true);
    }
    if name != "ImageView" && name != "ImageButton" && name != "BubbleTextView" {
        if let Some(img) = &node.src_image {
            draw_image(fb, clip, img, x, y, w, h, false);
        }
    }
    let inner_clip = (
        clip.0.max(x),
        clip.1.max(y),
        (clip.0 + clip.2).min(x + w) - clip.0.max(x),
        (clip.1 + clip.3).min(y + h) - clip.1.max(y),
    );
    match name {
        "TextView" | "Button" | "CheckBox" | "RadioButton" | "ToggleButton" | "BubbleTextView" => {
            if name != "TextView" && name != "BubbleTextView" && node.background.is_none() && node.background_image.is_none() {
                fb.fill_rect(x, y, w, h, COLOR_BUTTON_BG);
                border(fb, x, y, w, h, COLOR_BUTTON_BORDER);
            }
            if let Some(img) = &node.src_image {
                // Compound drawable on top (home-screen icon + label).
                let icon_h = (h - 22).max(24).min(64);
                draw_image(fb, inner_clip, img, x, y + 2, w, icon_h, false);
            }
            let showing_hint = node.text.is_empty() && !node.hint.is_empty();
            let text = if showing_hint { &node.hint } else { &node.text };
            let color = node.text_color.unwrap_or(if showing_hint {
                COLOR_HINT
            } else {
                COLOR_TEXT
            });
            let avail_w = (w - node.padding[0] - node.padding[2]).max(1);
            let lines = wrap_text(text, avail_w, node.text_size_sp, node.bold);
            let total_h = lines.len() as i32 * line_height(node.text_size_sp);
            let mut ty = y + node.padding[1];
            if node.src_image.is_some() {
                ty = y + h - total_h - 2;
            } else if node.gravity & 0x70 == 0x10 || name != "TextView" {
                ty = y + ((h - total_h) / 2).max(0);
            }
            for line in &lines {
                let tw = measure_text(line, node.text_size_sp, node.bold);
                let mut tx = x + node.padding[0];
                if node.gravity & 0x07 == 0x01 || name != "TextView" {
                    tx = x + ((w - tw) / 2).max(0);
                } else if node.gravity & 0x07 == 0x05 {
                    tx = x + w - node.padding[2] - tw;
                }
                draw_text(fb, inner_clip, tx, ty, line, node.text_size_sp, node.bold, color);
                ty += line_height(node.text_size_sp);
            }
        }
        "EditText" | "AutoCompleteTextView" => {
            if node.background.is_none() {
                fb.fill_rect(x, y, w, h, COLOR_EDIT_BG);
                border(fb, x, y, w, h, COLOR_BUTTON_BORDER);
            }
            let showing_hint = node.text.is_empty();
            let text = if showing_hint { &node.hint } else { &node.text };
            let color = if showing_hint { COLOR_HINT } else { COLOR_EDIT_TEXT };
            let ty = y + ((h - line_height(node.text_size_sp)) / 2).max(0);
            draw_text(
                fb,
                inner_clip,
                x + node.padding[0] + 6,
                ty,
                text,
                node.text_size_sp,
                node.bold,
                color,
            );
            if node.focused {
                border(fb, x, y, w, h, 0xffff_8800);
                let cx = x + node.padding[0] + 6
                    + measure_text(&node.text, node.text_size_sp, node.bold);
                fb.fill_rect(cx.min(x + w - 3), ty, 2, line_height(node.text_size_sp), COLOR_EDIT_TEXT);
            }
        }
        "ImageView" | "ImageButton" => {
            if name == "ImageButton" && node.background.is_none() {
                fb.fill_rect(x, y, w, h, COLOR_BUTTON_BG);
                border(fb, x, y, w, h, COLOR_BUTTON_BORDER);
            }
            if let Some(img) = &node.src_image {
                draw_image(fb, inner_clip, img, x, y, w, h, false);
            }
        }
        "ProgressBar" => {
            // Indeterminate spinner: ring of dots, static frame.
            let cx = x + w / 2;
            let cy = y + h / 2;
            let r = (w.min(h) / 2 - 6).max(4);
            for i in 0..12 {
                let angle = (i as f32) * std::f32::consts::TAU / 12.0;
                let dx = (angle.cos() * r as f32) as i32;
                let dy = (angle.sin() * r as f32) as i32;
                let alpha = 60 + (i as u32 * 195 / 11);
                fb.fill_rect(cx + dx - 2, cy + dy - 2, 4, 4, (alpha << 24) | 0x00ff_ffff);
            }
        }
        "ListView" | "GridView" => {
            // Empty adapter: background only, plus top divider.
            fb.fill_rect(x, y, w, 1, COLOR_DIVIDER);
        }
        _ => {}
    }
    for child in &node.children {
        draw_node(fb, child, inner_clip);
    }
    if name == "ListView" || name == "GridView" {
        for child in &node.children {
            if child.visibility == 0 && child.bounds.3 > 0 {
                let dy = child.bounds.1 + child.bounds.3;
                if dy >= clip.1 && dy < clip.1 + clip.3 {
                    fb.fill_rect(x, dy, w, 1, COLOR_DIVIDER);
                }
            }
        }
    }
}

/// Render the content tree into a fresh framebuffer with an Android 2
/// style title bar (when `title` is non-empty) and an optional Toast
/// overlay at the bottom. Layout is recomputed for the given size.
pub fn render(
    root: &mut ViewNode,
    width: usize,
    height: usize,
    title: &str,
    toast: Option<&str>,
) -> Framebuffer {
    render_ex(root, width, height, title, toast, false)
}

/// Clock/date from the host clock (UTC; declared, not local time).
fn host_clock() -> (String, String) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let clock = format!("{:02}:{:02}", (secs / 3600) % 24, (secs / 60) % 60);
    // Civil date from days since epoch (Howard Hinnant's algorithm).
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    let dow = DAYS[(days.rem_euclid(7)) as usize];
    let date = format!("{dow}, {} {d}, {y}", MONTHS[(m - 1) as usize]);
    (clock, date)
}


/// Truncate to fit `max_w` px, ending with ".." when cut.
fn truncate_text(text: &str, max_w: i32, size: f32, bold: bool) -> String {
    if measure_text(text, size, bold) <= max_w {
        return text.to_string();
    }
    let mut out = text.to_string();
    while !out.is_empty() && measure_text(&format!("{out}.."), size, bold) > max_w {
        out.pop();
    }
    format!("{out}..")
}

/// Small square notification icon drawn by the port (own glyph: dark
/// tile with the app initial). The app's real icon resource is not
/// rasterised yet, so we never fake its artwork.
fn draw_notification_icon(fb: &mut Framebuffer, x: i32, y: i32, size: i32, label: &str) {
    fb.fill_rect(x, y, size, size, 0xff44_4444);
    border(fb, x, y, size, size, 0xff22_2222);
    let initial = label
        .chars()
        .find(|c| c.is_alphanumeric())
        .unwrap_or('!')
        .to_uppercase()
        .next()
        .unwrap_or('!');
    let s = initial.to_string();
    let tw = measure_text(&s, 14.0, true);
    draw_text(
        fb,
        (x, y, size, size),
        x + (size - tw) / 2,
        y + (size - 16) / 2,
        &s,
        14.0,
        true,
        0xffff_ffff,
    );
}

/// Classic white Android 2 status bar (Froyo/Eclair style, as Raúl
/// asked: "la blanca clásica"; Gingerbread 2.3 turned it black, so
/// this is a deliberate Froyo-style choice, own drawing, no copied
/// artwork). Light grey-white gradient, dark glyphs/text, green
/// battery. Signal/wifi/battery are fixed values declared by the
/// port (no radio/battery hardware behind them yet); the clock is
/// the host clock in UTC. Notification icons sit on the left with
/// the latest ticker text, like the original ticker.
fn draw_status_bar(fb: &mut Framebuffer, width: i32, notifications: &[NotificationItem]) {
    // White/grey vertical gradient.
    for y in 0..STATUS_BAR_H {
        let v = 0xf8 - (y as u32 * 0x38 / STATUS_BAR_H as u32);
        fb.fill_rect(0, y, width, 1, 0xff00_0000 | (v << 16) | (v << 8) | v);
    }
    fb.fill_rect(0, STATUS_BAR_H - 1, width, 1, 0xff88_8888);
    let dark = 0xff33_3333;
    // Notification icons, left side.
    let mut x = 4;
    for n in notifications.iter().take(6) {
        draw_notification_icon(fb, x, 3, 19, &n.app_label);
        x += 23;
    }
    // Ticker text of the newest notification, after its icons.
    if let Some(last) = notifications.iter().rev().find(|n| !n.ticker.is_empty()) {
        if !last.ticker.is_empty() {
            let max_w = width - x - 142;
            if max_w > 30 {
                let ticker = truncate_text(&last.ticker, max_w, 13.0, false);
                draw_text(fb, (x, 0, max_w, STATUS_BAR_H), x + 2, 4, &ticker, 13.0, false, dark);
            }
        }
    }
    // Right side: wifi arcs, signal bars, battery, clock.
    let (clock, _) = host_clock();
    let tw = measure_text(&clock, 14.0, true);
    let clock_x = width - tw - 8;
    draw_text(fb, (0, 0, width, STATUS_BAR_H), clock_x, 4, &clock, 14.0, true, dark);
    // Battery: outline + green fill at the port's fixed 75%.
    let bx = clock_x - 28;
    border(fb, bx, 7, 20, 11, dark);
    fb.fill_rect(bx + 20, 10, 2, 5, dark);
    fb.fill_rect(bx + 2, 9, 12, 7, 0xff66_9933);
    // Signal bars (fixed full signal, declared).
    let sx = bx - 26;
    for i in 0..4 {
        let bh = 4 + i * 3;
        fb.fill_rect(sx + i * 5, 20 - bh, 3, bh, dark);
    }
    // Wifi fan (fixed, declared): three arcs as stacked bars.
    let wx = sx - 24;
    for (i, w) in [16, 11, 6].iter().enumerate() {
        fb.fill_rect(wx + (16 - w) / 2, 6 + i as i32 * 4, *w, 2, dark);
    }
    fb.fill_rect(wx + 7, 18, 3, 3, dark);
}

/// Notification shade (cortina) in classic Android 2 style: date
/// header, light rows with icon/title/text/time, Clear button, and
/// the dimmed desktop below. Own drawing, Froyo-style colours.
fn draw_shade(fb: &mut Framebuffer, width: i32, height: i32, notifications: &[NotificationItem]) {
    let panel_h = shade_height(notifications.len());
    // Dim everything below the panel.
    fb.fill_rect(0, STATUS_BAR_H + panel_h, width, height - STATUS_BAR_H - panel_h, 0xaa00_0000);
    // Header: dark band with date, like the original shade.
    fb.fill_rect(0, STATUS_BAR_H, width, SHADE_HEADER_H, 0xff2b_2b2b);
    let (_, date) = host_clock();
    draw_text(
        fb,
        (0, STATUS_BAR_H, width, SHADE_HEADER_H),
        10,
        STATUS_BAR_H + 6,
        &date,
        14.0,
        true,
        0xffff_ffff,
    );
    let count_label = if notifications.is_empty() {
        "No notifications".to_string()
    } else {
        format!("Notifications ({})", notifications.len())
    };
    let cw = measure_text(&count_label, 13.0, false);
    draw_text(
        fb,
        (0, STATUS_BAR_H, width, SHADE_HEADER_H),
        width - cw - 10,
        STATUS_BAR_H + 7,
        &count_label,
        13.0,
        false,
        0xffcc_cccc,
    );
    let rows_y = STATUS_BAR_H + SHADE_HEADER_H;
    if notifications.is_empty() {
        fb.fill_rect(0, rows_y, width, SHADE_ROW_H, 0xfff2_f2f2);
        let msg = "No notifications";
        let mw = measure_text(msg, 14.0, false);
        draw_text(
            fb,
            (0, rows_y, width, SHADE_ROW_H),
            (width - mw) / 2,
            rows_y + 20,
            msg,
            14.0,
            false,
            0xff77_7777,
        );
    }
    for (i, n) in notifications.iter().enumerate() {
        let y = rows_y + i as i32 * SHADE_ROW_H;
        fb.fill_rect(0, y, width, SHADE_ROW_H, 0xfff7_f7f7);
        fb.fill_rect(0, y + SHADE_ROW_H - 1, width, 1, 0xffcc_cccc);
        draw_notification_icon(fb, 8, y + 8, 42, &n.app_label);
        let tx = 60;
        let title_raw = if n.title.is_empty() { &n.app_label } else { &n.title };
        let title = truncate_text(title_raw, width - tx - 64, 15.0, true);
        draw_text(fb, (tx, y, width - tx - 60, 24), tx, y + 6, &title, 15.0, true, 0xff11_1111);
        if !n.text.is_empty() {
            let reserve = if n.ongoing { 64 } else { 16 };
            let text = truncate_text(&n.text, width - tx - reserve, 13.0, false);
            draw_text(fb, (tx, y + 26, width - tx - 16, 22), tx, y + 28, &text, 13.0, false, 0xff55_5555);
        }
        if !n.when_label.is_empty() {
            let ww = measure_text(&n.when_label, 12.0, false);
            draw_text(
                fb,
                (0, y, width, 20),
                width - ww - 10,
                y + 7,
                &n.when_label,
                12.0,
                false,
                0xff88_8888,
            );
        }
        if n.ongoing {
            let label = "Ongoing";
            let lw = measure_text(label, 11.0, false);
            draw_text(fb, (0, y + 24, width, 16), width - lw - 10, y + 26, label, 11.0, false, 0xff99_9999);
        }
    }
    if !notifications.is_empty() {
        let clear_y = rows_y + notifications.len() as i32 * SHADE_ROW_H;
        fb.fill_rect(0, clear_y, width, SHADE_CLEAR_H, 0xffdd_dddd);
        let bw = 130;
        let bx = (width - bw) / 2;
        fb.fill_rect(bx, clear_y + 5, bw, SHADE_CLEAR_H - 10, 0xff44_4444);
        border(fb, bx, clear_y + 5, bw, SHADE_CLEAR_H - 10, 0xff22_2222);
        let label = "Clear";
        let lw = measure_text(label, 14.0, true);
        draw_text(
            fb,
            (bx, clear_y, bw, SHADE_CLEAR_H),
            bx + (bw - lw) / 2,
            clear_y + 10,
            label,
            14.0,
            true,
            0xffff_ffff,
        );
    }
    // Bottom edge of the panel (the drag handle strip).
    fb.fill_rect(0, STATUS_BAR_H + panel_h - 3, width, 3, 0xff99_9999);
}

/// `status_bar`: draw the classic white Android 2 status bar
/// (SystemUI of the port) above the app, with its notifications;
/// `shade_open` draws the notification shade over the content.
#[allow(clippy::too_many_arguments)]
pub fn render_system(
    root: &mut ViewNode,
    width: usize,
    height: usize,
    title: &str,
    toast: Option<&str>,
    status_bar: bool,
    notifications: &[NotificationItem],
    shade_open: bool,
) -> Framebuffer {
    let mut fb = Framebuffer::new(width, height, COLOR_WINDOW_BG);
    let status_h = if status_bar { STATUS_BAR_H } else { 0 };
    let title_h = if title.is_empty() { 0 } else { 25 };
    let top = status_h + title_h;
    if title_h > 0 {
        fb.fill_rect(0, status_h, width as i32, title_h, 0xff2a_2a2a);
        fb.fill_rect(0, top - 1, width as i32, 1, 0xff55_5555);
        draw_text(
            &mut fb,
            (0, status_h, width as i32, title_h),
            8,
            status_h + 4,
            title,
            16.0,
            true,
            COLOR_TEXT,
        );
    }
    layout(root, 0, top, width as i32, height as i32 - top);
    draw_node(&mut fb, root, (0, top, width as i32, height as i32 - top));
    if let Some(text) = toast {
        let bw = (width as i32 - 32).min(measure_text(text, 14.0, false) + 32);
        let lines = wrap_text(text, bw - 24, 14.0, false);
        let bh = lines.len() as i32 * line_height(14.0) + 20;
        let bx = (width as i32 - bw) / 2;
        let by = height as i32 - bh - 24;
        fb.fill_rect(bx, by, bw, bh, 0xdd33_3333);
        border(&mut fb, bx, by, bw, bh, 0xff66_6666);
        let mut ty = by + 10;
        for line in &lines {
            let tw = measure_text(line, 14.0, false);
            draw_text(
                &mut fb,
                (bx, by, bw, bh),
                bx + (bw - tw) / 2,
                ty,
                line,
                14.0,
                false,
                COLOR_TEXT,
            );
            ty += line_height(14.0);
        }
    }
    if status_bar {
        draw_status_bar(&mut fb, width as i32, notifications);
        if shade_open {
            draw_shade(&mut fb, width as i32, height as i32, notifications);
        }
    }
    fb
}

pub fn render_ex(
    root: &mut ViewNode,
    width: usize,
    height: usize,
    title: &str,
    toast: Option<&str>,
    status_bar: bool,
) -> Framebuffer {
    render_system(root, width, height, title, toast, status_bar, &[], false)
}

/// Full hit result: the view hit, its OnClickListener, and when the
/// hit is inside an adapter row, the list handle + item position +
/// OnItemClickListener for AdapterView dispatch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub view: u32,
    pub on_click_listener: u32,
    pub list: u32,
    pub item_position: i32,
    pub on_item_click_listener: u32,
    pub group_position: i32,
    pub child_position: i32,
}

pub fn hit_test_full(node: &ViewNode, x: i32, y: i32) -> Option<Hit> {
    fn walk(node: &ViewNode, x: i32, y: i32, list: u32, item: i32, item_listener: u32, row_view: u32, grp: i32, ch: i32) -> Option<Hit> {
        if node.visibility != 0 {
            return None;
        }
        let (bx, by, bw, bh) = node.bounds;
        if x < bx || y < by || x >= bx + bw || y >= by + bh {
            return None;
        }
        let (list, item, item_listener, row_view, grp, ch) = if node.item_position >= 0 {
            (list, node.item_position, item_listener, node.handle, node.group_position, node.child_position)
        } else if matches!(node.simple_name(), "ListView" | "GridView" | "ExpandableListView") {
            (node.handle, item, node.on_item_click_listener, row_view, grp, ch)
        } else {
            (list, item, item_listener, row_view, grp, ch)
        };
        for child in node.children.iter().rev() {
            if let Some(hit) = walk(child, x, y, list, item, item_listener, row_view, grp, ch) {
                return Some(hit);
            }
        }
        let clickable_class = matches!(
            node.simple_name(),
            "Button" | "ImageButton" | "CheckBox" | "RadioButton" | "ToggleButton"
                | "EditText" | "AutoCompleteTextView"
        );
        if node.handle != 0
            && (node.on_click_listener != 0 || node.clickable || clickable_class || item >= 0)
        {
            return Some(Hit {
                // AdapterView dispatch wants the row view, not the
                // deepest child inside it (unless that child has its
                // own click listener).
                view: if item >= 0 && node.on_click_listener == 0 && row_view != 0 {
                    row_view
                } else {
                    node.handle
                },
                on_click_listener: node.on_click_listener,
                list,
                item_position: item,
                on_item_click_listener: item_listener,
                group_position: grp,
                child_position: ch,
            });
        }
        None
    }
    walk(node, x, y, 0, -1, 0, 0, -1, -1)
}

/// Deepest visible node at (x, y) that can receive a click (has a
/// listener, is clickable, or is a button/edit/list row class).
/// Returns (node handle, listener handle).
pub fn hit_test(node: &ViewNode, x: i32, y: i32) -> Option<(u32, u32)> {
    if node.visibility != 0 {
        return None;
    }
    let (bx, by, bw, bh) = node.bounds;
    if x < bx || y < by || x >= bx + bw || y >= by + bh {
        return None;
    }
    for child in node.children.iter().rev() {
        if let Some(hit) = hit_test(child, x, y) {
            return Some(hit);
        }
    }
    let clickable_class = matches!(
        node.simple_name(),
        "Button" | "ImageButton" | "CheckBox" | "RadioButton" | "ToggleButton"
    );
    if node.handle != 0 && (node.on_click_listener != 0 || node.clickable || clickable_class) {
        return Some((node.handle, node.on_click_listener));
    }
    None
}

/// Handle of the descendant of `root_handle`'s subtree with view id
/// `id` (View.findViewById semantics), if present.
pub fn find_id_below(root: &ViewNode, root_handle: u32, id: i32) -> Option<u32> {
    fn search(node: &ViewNode, id: i32) -> Option<u32> {
        if node.id == id && id != -1 {
            return Some(node.handle);
        }
        node.children.iter().find_map(|c| search(c, id))
    }
    fn find(node: &ViewNode, handle: u32) -> Option<&ViewNode> {
        if node.handle == handle && handle != 0 {
            return Some(node);
        }
        node.children.iter().find_map(|c| find(c, handle))
    }
    let subtree = find(root, root_handle)?;
    search(subtree, id)
}

/// android.R.string values (package 0x01, type 0x04) for the basic
/// framework strings Android 2 apps reference from layouts/code.
/// English defaults from AOSP; unknown ids return None and stay
/// unresolved warnings, never invented text.
pub fn framework_string(res_id: u32) -> Option<&'static str> {
    Some(match res_id {
        0x0104_0000 => "Cancel",
        0x0104_0001 => "Copy",
        0x0104_0002 => "Copy URL",
        0x0104_0003 => "Cut",
        0x0104_0004 => "Delete",
        0x0104_0005 => "Attention",
        0x0104_0006 => "No number",
        0x0104_0007 => "The URL is not valid.",
        0x0104_0008 => "The protocol is not supported.",
        0x0104_0009 => "No",
        0x0104_000a => "OK",
        0x0104_000b => "Paste",
        0x0104_000c => "Search",
        0x0104_000d => "Select all",
        0x0104_000e => "Select text",
        0x0104_000f => "(Unknown)",
        0x0104_0010 => "<Untitled>",
        0x0104_0024 => "Yes",
        _ => return None,
    })
}

/// android.R.layout ids we can synthesize (simple list rows).
pub const FRAMEWORK_LAYOUT_SIMPLE_LIST_ITEM_1: u32 = 0x0109_0003;
pub const FRAMEWORK_LAYOUT_SIMPLE_LIST_ITEM_2: u32 = 0x0109_0004;
pub const FRAMEWORK_LAYOUT_SIMPLE_SPINNER_ITEM: u32 = 0x0109_0008;
/// android.R.id.text1 / text2 inside those layouts.
pub const FRAMEWORK_ID_TEXT1: i32 = 0x0102_0014;
pub const FRAMEWORK_ID_TEXT2: i32 = 0x0102_0015;
