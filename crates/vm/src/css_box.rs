//! Box properties shared by the VM and desktop. Keep relative dimensions
//! separate until the host measures the containing block.
use super::{
    css_values::{color, length, split},
    Align, Display, Element, Float, Style,
};
#[derive(Clone, Debug, Default)]
pub(crate) struct Geometry {
    pub width_pct: Option<f32>,
    pub height_pct: Option<f32>,
    pub min_width: f32,
    pub min_height: f32,
    pub nowrap: bool,
    pub max_width: Option<f32>,
    pub max_pct: Option<f32>,
    pub radius: f32,
    pub line: Option<f32>,
    pub border_box: bool,
    pub auto_margin: [bool; 4],
    pub column: bool,
    pub gap: f32,
    pub justify: u8,
    pub items: u8,
    pub valign: u8,
    pub fill: Option<u32>,
    pub italic: bool,
    pub pre: bool,
}
fn quad<T: Copy>(v: &[T]) -> Option<[T; 4]> {
    match v {
        [a] => Some([*a; 4]),
        [a, b] => Some([*a, *b, *a, *b]),
        [a, b, c] => Some([*a, *b, *c, *b]),
        [a, b, c, d] => Some([*a, *b, *c, *d]),
        _ => None,
    }
}
fn placement(v: &str) -> u8 {
    match v {
        "center" | "middle" => 1,
        "right" | "end" | "flex-end" | "bottom" => 2,
        "space-between" => 3,
        "space-evenly" => 4,
        "space-around" => 5,
        _ => 0,
    }
}
fn pct(v: &str) -> Option<f32> {
    v.strip_suffix('%')?
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)
}
impl Style {
    pub(super) fn initial_box(&mut self, el: &Element, d: f32) {
        let t = el.tag.as_str();
        let g = &mut self.layout;
        match t {
            "center" => self.align = Align::Center,
            "body" => self.margin = [8. * d; 4],
            "p" | "ul" | "ol" | "pre" | "blockquote" => {
                self.margin = [self.size, 0., self.size, 0.];
                if matches!(t, "ol" | "ul" | "blockquote") {
                    self.padding[3] = 40. * d
                }
                g.pre |= t == "pre";
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.margin = [self.size * 0.67, 0., self.size * 0.67, 0.]
            }
            "i" | "em" => g.italic = true,
            "hr" => {
                self.height = Some(d);
                self.background = Some(0xffcbd1d9);
                self.margin = [8. * d, 0., 8. * d, 0.]
            }
            "input" | "button" | "textarea" | "select" => {
                let btn =
                    t == "button" || matches!(el.attr("type"), Some("submit" | "button" | "reset"));
                self.display = Display::InlineBlock;
                self.size = 14. * d;
                self.color = 0xff202732;
                self.background = Some(if btn { 0xfff3f5f8 } else { 0xffffffff });
                self.border_style = true;
                self.border_width = d;
                self.border_color = 0xffc0c8d3;
                // UA fiel: botón 1px 6px, campo 1px 2px, radio pequeño.
                self.padding = if btn {
                    [d, 6. * d, d, 6. * d]
                } else {
                    [d, 2. * d, d, 2. * d]
                };
                g.radius = 2. * d;
                g.border_box = btn || el.attr("type") == Some("search");
                g.line = None;
                if !btn && t != "select" {
                    let cols = el
                        .attr("size")
                        .or_else(|| el.attr("cols"))
                        .and_then(|n| n.parse::<u16>().ok())
                        .unwrap_or(20);
                    self.width = Some(cols as f32 * self.size * 0.55);
                }
            }
            "svg" | "img" => self.display = Display::InlineBlock,
            "table" => self.display = Display::Table,
            "tr" => self.display = Display::Row,
            "th" | "td" => {
                self.display = Display::Cell;
                self.padding = [d; 4];
                if t == "th" {
                    self.bold = true;
                }
            }
            _ => {}
        }
        if let Some(a) = el.attr("align") {
            self.align = match a.to_ascii_lowercase().as_str() {
                "center" => Align::Center,
                "left" => Align::Left,
                "right" => Align::Right,
                _ => self.align,
            };
        }
        g.valign = placement(el.attr("valign").unwrap_or(""));
        if let Some(bg) = el.attr("bgcolor").and_then(color) {
            self.background = Some(bg);
        }
        g.fill = el.attr("fill").and_then(color).or(g.fill);
        for (attr, px, percent) in [
            ("width", &mut self.width, &mut g.width_pct),
            ("height", &mut self.height, &mut g.height_pct),
        ] {
            if let Some(v) = el.attr(attr) {
                if let Ok(n) = v.parse::<u32>() {
                    *px = Some(n as f32 * d);
                } else if let Some(n) = pct(v) {
                    *percent = Some(n);
                    *px = None;
                }
            }
        }
    }

    fn px(&self, v: &str, em: f32, d: f32, relative: f32) -> Option<f32> {
        length(v, em / d, 16., relative / d, self.viewport)
            .map(|p| (p * d).clamp(-100000., 100000.))
    }
    fn line_height(&mut self, v: &str, d: f32) {
        self.layout.line = v
            .parse::<f32>()
            .ok()
            .map(|n| n * self.size)
            .or_else(|| self.px(v, self.size, d, self.size))
            .filter(|n| n.is_finite() && *n >= 0.);
    }
    pub(super) fn property(&mut self, k: &str, v: &str, d: f32, parent: f32) {
        let s = v.to_ascii_lowercase();
        let v = s.as_str();
        let words = || {
            split(v, ' ')
                .into_iter()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };
        let px = |p: &str| self.px(p, self.size, d, self.viewport.0 * d);
        let positive = |p: &str| px(p).filter(|n| *n >= 0.);
        match k {
            "color" => {
                if let Some(c) = color(v) {
                    self.color = c
                }
            }
            "fill" => {
                self.layout.fill = if v == "currentcolor" {
                    Some(self.color)
                } else {
                    color(v)
                }
            }
            "background" | "background-color" => {
                if let Some(c) = words().find_map(color) {
                    self.background = Some(c)
                } else if k == "background" && v.contains("url(") {
                    self.background = None
                }
            }
            "font-size" => {
                if let Some(n) = self.px(v, parent, d, parent).filter(|n| *n >= 0.) {
                    self.size = n
                }
            }
            "font-style" => self.layout.italic = matches!(v, "italic" | "oblique"),
            "line-height" => self.line_height(v, d),
            "font-weight" => {
                self.bold =
                    matches!(v, "bold" | "bolder") || v.parse::<u16>().is_ok_and(|w| w >= 600)
            }
            "font" => {
                let mut bold = false;
                let mut italic = false;
                for part in words() {
                    let (sz, line) = part.split_once('/').unwrap_or((part, "normal"));
                    if let Some(n) = self.px(sz, parent, d, parent).filter(|n| *n >= 0.) {
                        self.size = n;
                        self.bold = bold;
                        self.layout.italic = italic;
                        self.line_height(line, d);
                        break;
                    }
                    bold |= part == "bold" || part.parse::<u16>().is_ok_and(|w| w >= 600);
                    italic |= matches!(part, "italic" | "oblique");
                }
            }
            "white-space" => {
                self.layout.pre = matches!(v, "pre" | "pre-wrap" | "break-spaces");
                self.layout.nowrap = v == "nowrap";
            }
            "text-decoration" | "text-decoration-line" => {
                self.underline = v.contains("underline");
                self.strike = v.contains("line-through");
            }
            "text-align" => {
                self.align = match v {
                    "center" => Align::Center,
                    "right" | "end" => Align::Right,
                    "justify" => Align::Justify,
                    _ => Align::Left,
                }
            }
            "display" => {
                self.display = match v {
                    "none" => Display::None,
                    "block" | "list-item" | "flow-root" | "grid" => Display::Block,
                    "inline-block" | "inline-grid" => Display::InlineBlock,
                    "inline-flex" => Display::InlineFlex,
                    "flex" => Display::Flex,
                    "table" => Display::Table,
                    "table-row" => Display::Row,
                    "table-cell" => Display::Cell,
                    "inline" => Display::Inline,
                    _ => return,
                };
                self.display_none = self.display == Display::None;
            }
            "float" => {
                self.float = match v {
                    "left" => Float::Left,
                    "right" => Float::Right,
                    _ => Float::None,
                }
            }
            "box-sizing" => self.layout.border_box = v == "border-box",
            "align-items" => self.layout.items = placement(v),
            "justify-content" => self.layout.justify = placement(v),
            "vertical-align" => self.layout.valign = placement(v),
            "flex-direction" | "flex-flow" => self.layout.column = v.starts_with("column"),
            "gap" | "column-gap" | "row-gap" => {
                if let Some(n) = words().find_map(positive) {
                    self.layout.gap = n
                }
            }
            "margin" | "padding" | "margin-top" | "margin-left" | "margin-right"
            | "margin-bottom" | "padding-top" | "padding-left" | "padding-right"
            | "padding-bottom" => {
                let margin = k.starts_with("margin");
                let Some(values) = quad(&words().take(5).collect::<Vec<_>>()) else {
                    return;
                };
                let side = k.split_once('-').map(|(_, side)| match side {
                    "top" => 0,
                    "right" => 1,
                    "bottom" => 2,
                    _ => 3,
                });
                let mut sizes = [0.; 4];
                for (i, p) in values.iter().enumerate() {
                    if margin && *p == "auto" {
                        continue;
                    }
                    let Some(n) = px(p).filter(|n| margin || *n >= 0.) else {
                        return;
                    };
                    sizes[i] = n;
                }
                for i in 0..4 {
                    if side.is_some_and(|s| s != i) {
                        continue;
                    }
                    if margin {
                        self.margin[i] = sizes[i];
                        self.layout.auto_margin[i] = values[i] == "auto";
                    } else {
                        self.padding[i] = sizes[i];
                    }
                }
            }
            "border-radius" => {
                if let Some(p) = words().next() {
                    if let Some(n) = pct(p) {
                        self.layout.radius = if n >= 50. {
                            100000.
                        } else {
                            self.size * n / 100.
                        };
                    } else if let Some(n) = positive(p) {
                        self.layout.radius = n;
                    }
                }
            }
            "border" | "border-width" | "border-style" | "border-color" => {
                let w = words().find_map(positive);
                if let Some(c) = words().find_map(color) {
                    self.border_color = c
                } else if k == "border" {
                    self.border_color = self.color
                }
                if let Some(n) = w {
                    self.border_width = n;
                }
                if matches!(k, "border" | "border-style") {
                    self.border_style = words().any(|a| {
                        matches!(
                            a,
                            "solid" | "dashed" | "dotted" | "inset" | "outset" | "double"
                        )
                    });
                    if self.border_style && w.is_none() && self.border_width == 0. {
                        self.border_width = 3. * d;
                    }
                }
            }
            "width" | "height" | "max-width" | "min-width" | "min-height" => {
                let n = positive(v);
                let rel = pct(v);
                if n.is_none()
                    && rel.is_none()
                    && !matches!(v, "auto" | "none" | "fit-content" | "max-content")
                {
                    return;
                }
                let fixed = if rel.is_none() { n } else { None };
                match k {
                    "width" => {
                        self.width = fixed;
                        self.layout.width_pct = rel;
                    }
                    "height" => {
                        self.height = fixed;
                        self.layout.height_pct = rel;
                    }
                    "max-width" => {
                        self.layout.max_width = fixed;
                        self.layout.max_pct = rel;
                    }
                    "min-width" => self.layout.min_width = n.unwrap_or(0.),
                    _ => {
                        self.layout.min_height = if let Some(p) = rel {
                            self.viewport.1 * d * p / 100.
                        } else {
                            n.unwrap_or(0.)
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
