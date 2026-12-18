//! Layout inflation: binary layout XML (AXML) from the APK ->
//! generic `android2_vm::gui::ViewNode` tree, resolving strings,
//! colors, dimensions and PNG drawables through resources.arsc.
//! Unknown elements/attributes become warnings on the node, never
//! silently faked; android: framework resources that are not in the
//! APK are reported unresolved.

use crate::png::decode_png;
use crate::res::{self, Attribute, Element, StringPool, TypedValue};
use crate::{zip_extract, Apk, ZipEntry};
use android2_vm::gui::{framework_string, GuiImage, ResourceProvider, ViewNode, XmlEvent};

/// Host resources handed to the VM (owns a copy of the APK bytes).
pub struct ApkResources {
    data: Vec<u8>,
    entries: Vec<ZipEntry>,
    arsc_bytes: Option<Vec<u8>>,
    manifest: crate::Manifest,
}

impl ApkResources {
    pub fn from_apk(apk: &Apk) -> ApkResources {
        ApkResources {
            data: apk.data.clone(),
            entries: apk.entries.clone(),
            arsc_bytes: apk.arsc_bytes.clone(),
            manifest: apk.manifest.clone(),
        }
    }

    fn entry_bytes(&self, name: &str) -> Option<Vec<u8>> {
        let entry = self.entries.iter().find(|e| e.name == name)?;
        zip_extract(&self.data, entry).ok()
    }

    /// Decoded drawable image for a resource id, if it is an image.
    pub fn drawable_image(&self, res_id: u32) -> Option<GuiImage> {
        match self.drawable(res_id) {
            Ok(Drawable::Image(img)) => Some(img),
            Ok(Drawable::Color(color)) => {
                let mut img = GuiImage::new(48, 48, color);
                img.nine_patch = false;
                Some(img)
            }
            Err(_) => None,
        }
    }

    fn resolve_value(&self, res_id: u32) -> Option<TypedValue> {
        self.arsc_bytes
            .as_deref()
            .and_then(|bytes| res::resolve_value_in(bytes, res_id))
    }

    fn resolve_string(&self, res_id: u32) -> Option<String> {
        self.resolve_value(res_id)
            .and_then(|v| v.string)
            .or_else(|| framework_string(res_id).map(|s| s.to_string()))
    }

    /// Drawable resource -> decoded image or solid color.
    fn drawable(&self, res_id: u32) -> Result<Drawable, String> {
        if res_id >> 24 == 0x01 {
            return framework_drawable(res_id).ok_or_else(|| {
                format!("drawable del framework android: 0x{res_id:08x} no implementado todavía")
            });
        }
        let value = self
            .resolve_value(res_id)
            .ok_or_else(|| format!("recurso 0x{res_id:08x} no resuelto en resources.arsc"))?;
        if let Some(color) = typed_color(&value) {
            return Ok(Drawable::Color(color));
        }
        let path = value
            .string
            .ok_or_else(|| format!("recurso 0x{res_id:08x} sin ruta de archivo"))?;
        let bytes = self
            .entry_bytes(&path)
            .ok_or_else(|| format!("drawable {path} no está en el APK"))?;
        if path.ends_with(".png") {
            let img = decode_png(&bytes)?;
            return Ok(Drawable::Image(GuiImage {
                width: img.width,
                height: img.height,
                pixels: img.pixels,
                nine_patch: path.ends_with(".9.png"),
            }));
        }
        if path.ends_with(".xml") {
            // Drawable XML: shape/selector/layer-list. We honor a
            // plain <shape><solid android:color=.../></shape>; the
            // rest is reported, not faked.
            let (root, pool) = res::parse_axml(&bytes)
                .map_err(|e| format!("drawable xml {path}: {e}"))?;
            if let Some(color) = shape_solid_color(&root, &pool, self) {
                return Ok(Drawable::Color(color));
            }
            if root.name == "layer-list" {
                // Composite every item in order onto one canvas.
                let mut layers: Vec<GuiImage> = Vec::new();
                for item in &root.children {
                    if let Some(reference) = item.attr("drawable").and_then(|a| a.as_reference()) {
                        if let Ok(Drawable::Image(img)) = self.drawable(reference) {
                            layers.push(img);
                        }
                    }
                }
                if !layers.is_empty() {
                    let w = layers.iter().map(|i| i.width).max().unwrap_or(0);
                    let h = layers.iter().map(|i| i.height).max().unwrap_or(0);
                    let mut canvas = GuiImage::new(w, h, 0);
                    let mut fb = android2_vm::gui::Framebuffer {
                        width: w, height: h,
                        pixels: std::mem::take(&mut canvas.pixels),
                    };
                    for img in &layers {
                        img.blit(&mut fb, (0, 0, w as i32, h as i32), 0, 0, w as i32, h as i32);
                    }
                    canvas.pixels = fb.pixels;
                    return Ok(Drawable::Image(canvas));
                }
            }
            // selector/level-list/transition/layer-list/inset: the
            // default item (no state_* attrs) or the first item,
            // resolved recursively through its drawable reference.
            if matches!(root.name.as_str(), "selector" | "level-list" | "transition" | "layer-list" | "inset" | "bitmap") {
                let items: Vec<&Element> = if root.name == "inset" || root.name == "bitmap" {
                    vec![&root]
                } else {
                    root.children.iter().collect()
                };
                let chosen = items.iter()
                    .find(|item| !item.attributes.iter().any(|a| a.name.starts_with("state_")))
                    .or_else(|| items.first());
                if let Some(item) = chosen {
                    if let Some(reference) = item.attr("drawable").and_then(|a| a.as_reference())
                        .or_else(|| item.attr("src").and_then(|a| a.as_reference()))
                    {
                        return self.drawable(reference);
                    }
                    if let Some(color) = shape_solid_color(item, &pool, self) {
                        return Ok(Drawable::Color(color));
                    }
                }
            }
            return Err(format!(
                "drawable xml {path} (<{}>) sin color sólido simple; no dibujado",
                root.name
            ));
        }
        Err(format!("drawable {path}: formato no soportado"))
    }
}

enum Drawable {
    Color(u32),
    Image(GuiImage),
}

fn typed_color(value: &TypedValue) -> Option<u32> {
    let attr = Attribute {
        namespace: None,
        name: String::new(),
        resource_id: None,
        raw_value: None,
        data_type: value.data_type,
        data: value.data,
    };
    attr.as_color()
}

fn shape_solid_color(root: &Element, pool: &StringPool, res: &ApkResources) -> Option<u32> {
    fn walk(el: &Element, pool: &StringPool, res: &ApkResources) -> Option<u32> {
        if el.name == "solid" {
            if let Some(attr) = el.attr("color") {
                if let Some(c) = attr.as_color() {
                    return Some(c);
                }
                if let Some(reference) = attr.as_reference() {
                    if let Some(value) = res.resolve_value(reference) {
                        return typed_color(&value);
                    }
                }
                let _ = pool;
            }
        }
        el.children.iter().find_map(|c| walk(c, pool, res))
    }
    walk(root, pool, res)
}

impl ResourceProvider for ApkResources {
    fn inflate_layout(&self, res_id: u32) -> Result<ViewNode, String> {
        let value = self
            .resolve_value(res_id)
            .ok_or_else(|| format!("layout 0x{res_id:08x} no resuelto en resources.arsc"))?;
        let path = value
            .string
            .ok_or_else(|| format!("layout 0x{res_id:08x} sin ruta de archivo"))?;
        let bytes = self
            .entry_bytes(&path)
            .ok_or_else(|| format!("layout {path} no está en el APK"))?;
        let (root, pool) =
            res::parse_axml(&bytes).map_err(|e| format!("layout {path}: {e}"))?;
        Ok(self.convert(&root, &pool))
    }

    fn string(&self, res_id: u32) -> Option<String> {
        self.resolve_string(res_id)
    }

    fn asset(&self, name: &str) -> Option<Vec<u8>> {
        self.entry_bytes(&format!("assets/{name}"))
    }

    fn resolve_activity(&self, action: &str, mime_type: &str) -> Option<String> {
        self.manifest
            .activities
            .iter()
            .find(|a| {
                (action.is_empty() || a.intent_actions.iter().any(|x| x == action))
                    && (mime_type.is_empty()
                        || a.intent_mime_types.iter().any(|x| x == mime_type))
                    && (!action.is_empty() || !mime_type.is_empty())
            })
            .map(|a| format!("L{};", self.manifest.qualified(a).replace('.', "/")))
    }

    fn identifier(&self, name: &str, def_type: &str, def_package: &str) -> Option<u32> {
        self.arsc_bytes
            .as_ref()
            .and_then(|data| res::identifier_in(data, name, def_type, def_package))
    }

    fn array_values(&self, res_id: u32) -> Vec<(u8, u32, Option<String>)> {
        self.arsc_bytes
            .as_deref()
            .and_then(|bytes| res::resolve_bag_in(bytes, res_id))
            .map(|vals| vals.into_iter().map(|v| (v.data_type, v.data, v.string)).collect())
            .unwrap_or_default()
    }

    fn drawable_image(&self, res_id: u32) -> Option<GuiImage> {
        ApkResources::drawable_image(self, res_id)
    }

    fn typed_value(&self, res_id: u32) -> Option<(u8, u32)> {
        self.resolve_value(res_id).map(|v| (v.data_type, v.data))
    }

    fn xml_events(&self, res_id: u32) -> Vec<XmlEvent> {
        let Some(value) = self.resolve_value(res_id) else {
            return Vec::new();
        };
        let Some(path) = value.string else {
            return Vec::new();
        };
        let Some(bytes) = self.entry_bytes(&path) else {
            return Vec::new();
        };
        let Ok((root, pool)) = res::parse_axml(&bytes) else {
            return Vec::new();
        };
        fn walk(el: &Element, pool: &StringPool, depth: i32, out: &mut Vec<XmlEvent>) {
            let attributes = el
                .attributes
                .iter()
                .map(|a| {
                    let value = a
                        .as_string(pool)
                        .or_else(|| a.as_reference().map(|r| format!("@{r:08x}")))
                        .or_else(|| a.as_bool().map(|b| b.to_string()))
                        .or_else(|| a.as_int().map(|i| i.to_string()))
                        .or_else(|| a.as_dimension_px().map(|d| format!("{d}")))
                        .or_else(|| a.as_color().map(|c| format!("#{c:08x}")))
                        .unwrap_or_default();
                    (
                        a.namespace.clone().unwrap_or_default(),
                        a.name.clone(),
                        value,
                        a.data_type,
                        a.data,
                        a.resource_id.unwrap_or(0),
                    )
                })
                .collect();
            out.push(XmlEvent {
                event_type: 2,
                name: el.name.clone(),
                depth,
                attributes,
            });
            for child in &el.children {
                walk(child, pool, depth + 1, out);
            }
            out.push(XmlEvent {
                event_type: 3,
                name: el.name.clone(),
                depth,
                attributes: Vec::new(),
            });
        }
        let mut out = Vec::new();
        walk(&root, &pool, 1, &mut out);
        out
    }

    fn asset_list(&self, dir: &str) -> Vec<String> {
        let prefix = if dir.is_empty() {
            "assets/".to_string()
        } else {
            format!("assets/{dir}/")
        };
        let mut names: Vec<String> = self
            .entries
            .iter()
            .filter_map(|e| e.name.strip_prefix(&prefix))
            .filter_map(|rest| rest.split('/').next())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }
}

fn class_descriptor(element_name: &str) -> (String, Option<String>) {
    if element_name.contains('.') {
        return (format!("L{};", element_name.replace('.', "/")), None);
    }
    let desc = match element_name {
        "View" | "ViewGroup" | "SurfaceView" | "TextureView" => {
            format!("Landroid/view/{element_name};")
        }
        "WebView" => "Landroid/webkit/WebView;".to_string(),
        _ => format!("Landroid/widget/{element_name};"),
    };
    (desc, None)
}

impl ApkResources {
    fn theme_id(&self) -> Option<u32> {
        self.manifest
            .entry_activity()
            .and_then(|a| a.theme)
            .or(self.manifest.application_theme)
    }

    fn bag(&self, res_id: u32) -> Option<(u32, Vec<(u32, res::TypedValue)>)> {
        self.arsc_bytes
            .as_deref()
            .and_then(|bytes| res::resolve_bag_entries_in(bytes, res_id))
    }

    /// Style/theme bag as attributes, parent first (explicit
    /// attributes in the layout override these, as in Android).
    /// Framework (android:) parents contribute no attributes here:
    /// the port's Android 2 widget defaults already cover them.
    fn style_attributes(&self, style_id: u32, depth: usize) -> Vec<Attribute> {
        if depth > 8 || style_id >> 24 == 0x01 {
            return Vec::new();
        }
        let Some((parent, items)) = self.bag(style_id) else {
            return Vec::new();
        };
        let mut out = if parent != 0 {
            self.style_attributes(parent, depth + 1)
        } else {
            Vec::new()
        };
        for (key, value) in items {
            let Some(name) = android_attr_name(key) else {
                continue; // app-private attr (AppCompat etc.): no generic meaning yet
            };
            out.push(Attribute {
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                name: name.to_string(),
                resource_id: Some(key),
                raw_value: value.string.clone(),
                data_type: value.data_type,
                data: value.data,
            });
        }
        out
    }

    /// Resolve ?attr/... against the manifest theme bag (and its
    /// parents). Returns the typed value the theme assigns.
    fn theme_attribute(&self, attr_id: u32) -> Option<res::TypedValue> {
        fn lookup(
            res: &ApkResources,
            style_id: u32,
            attr_id: u32,
            depth: usize,
        ) -> Option<res::TypedValue> {
            if depth > 8 || style_id >> 24 == 0x01 {
                return None;
            }
            let (parent, items) = res.bag(style_id)?;
            for (key, value) in &items {
                if *key == attr_id {
                    if value.data_type == 0x02 {
                        return lookup(res, style_id, value.data, depth + 1);
                    }
                    return Some(value.clone());
                }
            }
            if parent != 0 {
                return lookup(res, parent, attr_id, depth + 1);
            }
            None
        }
        self.theme_id()
            .and_then(|theme| lookup(self, theme, attr_id, 0))
    }

    /// Effective attribute: ?attr resolved through the theme.
    fn deref_attr(&self, attr: &Attribute) -> Attribute {
        if let Some(attr_id) = attr.as_attribute() {
            if let Some(value) = self.theme_attribute(attr_id) {
                return Attribute {
                    namespace: attr.namespace.clone(),
                    name: attr.name.clone(),
                    resource_id: attr.resource_id,
                    raw_value: value.string.clone(),
                    data_type: value.data_type,
                    data: value.data,
                };
            }
        }
        attr.clone()
    }

    fn dimension(&self, attr: &Attribute) -> Option<i32> {
        if let Some(px) = attr.as_dimension_px() {
            return Some(px.round() as i32);
        }
        if let Some(reference) = attr.as_reference() {
            if let Some(value) = self.resolve_value(reference) {
                if value.data_type == 0x05 {
                    let unit_scale = match value.data & 0x0f {
                        3 => 160.0 / 72.0,
                        4 => 160.0,
                        5 => 160.0 / 25.4,
                        _ => 1.0,
                    };
                    return Some((res::complex_to_float(value.data) * unit_scale).round() as i32);
                }
            }
        }
        attr.as_int()
    }

    fn text_value(&self, attr: &Attribute, pool: &StringPool, node: &mut ViewNode) -> String {
        if let Some(s) = attr.as_string(pool) {
            return s;
        }
        if let Some(reference) = attr.as_reference() {
            if let Some(s) = self.resolve_string(reference) {
                return s;
            }
            node.warnings.push(format!(
                "string 0x{reference:08x} no resuelto (¿recurso del framework?)"
            ));
        }
        String::new()
    }

    fn convert(&self, el: &Element, pool: &StringPool) -> ViewNode {
        if el.name == "include" {
            // <include layout="@layout/..."/>: inflate the referenced
            // layout for real; id/visibility overrides honored.
            if let Some(reference) = el.attr("layout").and_then(|a| a.as_reference()) {
                match self.inflate_layout(reference) {
                    Ok(mut included) => {
                        if let Some(id) = el.attr("id").and_then(|a| a.as_reference()) {
                            included.id = id as i32;
                        }
                        if let Some(v) = el.attr("visibility").and_then(|a| a.as_int()) {
                            included.visibility = match v {
                                1 => 4,
                                2 => 8,
                                _ => 0,
                            };
                        }
                        // <include> layout params override the included
                        // root's own params (Android semantics).
                        if let Some(attr) = el.attr("layout_width") {
                            if let Some(v) = attr.as_int().or_else(|| self.dimension(attr)) {
                                included.layout_width = v;
                            }
                        }
                        if let Some(attr) = el.attr("layout_height") {
                            if let Some(v) = attr.as_int().or_else(|| self.dimension(attr)) {
                                included.layout_height = v;
                            }
                        }
                        if let Some(w) = el.attr("layout_weight").and_then(|a| a.as_float()) {
                            included.weight = w;
                        }
                        if let Some(g) = el.attr("layout_gravity").and_then(|a| a.as_int()) {
                            included.layout_gravity = g;
                        }
                        if let Some(attr) = el.attr("layout_margin") {
                            if let Some(v) = self.dimension(attr) {
                                included.margin = [v; 4];
                            }
                        }
                        return included;
                    }
                    Err(e) => {
                        let mut node = ViewNode::new("Landroid/view/View;");
                        node.warnings.push(format!("include 0x{reference:08x}: {e}"));
                        return node;
                    }
                }
            }
            let mut node = ViewNode::new("Landroid/view/View;");
            node.warnings.push("include sin layout= resuelto".into());
            return node;
        }
        if el.name == "merge" {
            // <merge> root: children in a vertical container.
            let mut node = ViewNode::new("Landroid/widget/LinearLayout;");
            node.layout_width = android2_vm::gui::MATCH_PARENT;
            node.layout_height = android2_vm::gui::MATCH_PARENT;
            node.children = el.children.iter().map(|c| self.convert(c, pool)).collect();
            return node;
        }
        // <view class="android.widget.ImageButton" .../> form.
        let element_class = if el.name == "view" {
            el.attr("class")
                .and_then(|a| a.as_string(pool))
                .unwrap_or_else(|| el.name.clone())
        } else {
            el.name.clone()
        };
        let (descriptor, _) = class_descriptor(&element_class);
        let mut node = ViewNode::new(&descriptor);
        node.raw_attrs = el
            .attributes
            .iter()
            .filter_map(|a| a.resource_id.map(|id| (id, a.data as i32, a.data_type)))
            .collect();
        // Android 2 defaults: buttons/edit texts are clickable.
        if matches!(
            el.name.as_str(),
            "Button" | "ImageButton" | "CheckBox" | "RadioButton" | "ToggleButton" | "EditText"
                | "AutoCompleteTextView"
        ) {
            node.clickable = true;
        }
        // Style first, explicit layout attributes override it.
        let mut effective: Vec<Attribute> = Vec::new();
        if let Some(style_id) = el.attr("style").and_then(|a| a.as_reference()) {
            effective.extend(self.style_attributes(style_id, 0));
        }
        // textAppearance is a style applied to text attributes.
        if let Some(style_id) = el.attr("textAppearance").and_then(|a| a.as_reference()) {
            effective.extend(self.style_attributes(style_id, 0));
        }
        effective.extend(
            el.attributes
                .iter()
                .filter(|a| a.name != "style" && a.name != "textAppearance")
                .cloned(),
        );
        let effective: Vec<Attribute> =
            effective.iter().map(|a| self.deref_attr(a)).collect();
        for attr in &effective {
            match attr.name.as_str() {
                "id" => {
                    if let Some(reference) = attr.as_reference() {
                        node.id = reference as i32;
                    }
                }
                "layout_width" => {
                    if let Some(v) = attr.as_int().or_else(|| self.dimension(attr)) {
                        node.layout_width = v;
                    }
                }
                "layout_height" => {
                    if let Some(v) = attr.as_int().or_else(|| self.dimension(attr)) {
                        node.layout_height = v;
                    }
                }
                "layout_weight" => {
                    if let Some(w) = attr.as_float() {
                        node.weight = w;
                    }
                }
                "orientation" => {
                    node.orientation_vertical = attr.as_int().unwrap_or(1) == 1;
                }
                "gravity" => node.gravity = attr.as_int().unwrap_or(0),
                "layout_gravity" => node.layout_gravity = attr.as_int().unwrap_or(-1),
                "padding" => {
                    if let Some(v) = self.dimension(attr) {
                        node.padding = [v; 4];
                    }
                }
                "paddingLeft" => node.padding[0] = self.dimension(attr).unwrap_or(0),
                "paddingTop" => node.padding[1] = self.dimension(attr).unwrap_or(0),
                "paddingRight" => node.padding[2] = self.dimension(attr).unwrap_or(0),
                "paddingBottom" => node.padding[3] = self.dimension(attr).unwrap_or(0),
                "layout_margin" => {
                    if let Some(v) = self.dimension(attr) {
                        node.margin = [v; 4];
                    }
                }
                "layout_marginLeft" => node.margin[0] = self.dimension(attr).unwrap_or(0),
                "layout_marginTop" => node.margin[1] = self.dimension(attr).unwrap_or(0),
                "layout_marginRight" => node.margin[2] = self.dimension(attr).unwrap_or(0),
                "layout_marginBottom" => node.margin[3] = self.dimension(attr).unwrap_or(0),
                "text" => node.text = self.text_value(attr, pool, &mut node),
                "tag" => node.tag = self.text_value(attr, pool, &mut node),
                "numColumns" => node.num_columns = attr.as_int().unwrap_or(0),
                "hint" => node.hint = self.text_value(attr, pool, &mut node),
                "textSize" => {
                    if let Some(px) = attr.as_dimension_px() {
                        node.text_size_sp = px;
                    } else if let Some(px) = self.dimension(attr) {
                        node.text_size_sp = px as f32;
                    }
                }
                "textColor" => {
                    if let Some(c) = attr.as_color() {
                        node.text_color = Some(c);
                    } else if let Some(reference) = attr.as_reference() {
                        if let Some(value) = self.resolve_value(reference) {
                            node.text_color = typed_color(&value);
                        }
                    }
                }
                "textStyle" => {
                    node.bold = attr.as_int().unwrap_or(0) & 1 != 0;
                }
                "visibility" => {
                    // Attr enum: 0 visible, 1 invisible, 2 gone.
                    node.visibility = match attr.as_int().unwrap_or(0) {
                        1 => 4,
                        2 => 8,
                        _ => 0,
                    };
                }
                "enabled" => node.enabled = attr.as_bool().unwrap_or(true),
                "layout" => {
                    if let Some(r) = attr.as_reference() {
                        node.stub_layout = r;
                    }
                }
                "inflatedId" => {
                    if let Some(r) = attr.as_reference() {
                        node.stub_inflated_id = r as i32;
                    }
                }
                "clickable" => node.clickable = attr.as_bool().unwrap_or(false),
                "background" => {
                    if let Some(c) = attr.as_color() {
                        node.background = Some(c);
                    } else if let Some(reference) = attr.as_reference() {
                        match self.drawable(reference) {
                            Ok(Drawable::Color(c)) => node.background = Some(c),
                            Ok(Drawable::Image(img)) => node.background_image = Some(img),
                            Err(e) => node.warnings.push(format!("background: {e}")),
                        }
                    }
                }
                "src" => {
                    if let Some(reference) = attr.as_reference() {
                        match self.drawable(reference) {
                            Ok(Drawable::Image(img)) => node.src_image = Some(img),
                            Ok(Drawable::Color(c)) => node.background = Some(c),
                            Err(e) => node.warnings.push(format!("src: {e}")),
                        }
                    }
                }
                "stretchColumns" => {
                    node.stretch_columns = parse_column_list(attr, pool);
                }
                "shrinkColumns" => {
                    node.shrink_columns = parse_column_list(attr, pool);
                }
                "layout_span" => {
                    node.layout_span = attr.as_int().unwrap_or(1).max(1);
                }
                "minWidth" => node.min_width = self.dimension(attr).unwrap_or(0),
                "minHeight" => node.min_height = self.dimension(attr).unwrap_or(0),
                "singleLine" | "maxLines" | "lines" | "ellipsize" | "scrollbars"
                | "focusable" | "focusableInTouchMode" | "inputType" | "ems"
                | "maxLength" | "cursorVisible" | "selectAllOnFocus" => {}
                name if name.starts_with("layout_") && name != "layout_width" => {
                    // RelativeLayout rules: bool parent rules and
                    // sibling anchors by id reference.
                    let value = attr.as_reference().map(|r| r as i32)
                        .or_else(|| attr.as_bool().map(|b| b as i32))
                        .or_else(|| attr.as_int());
                    match value {
                        Some(v) => node.relative_rules.push((name.to_string(), v)),
                        None => node.warnings.push(format!(
                            "{name}= regla de layout no aplicada todavía"
                        )),
                    }
                }
                _ => {}
            }
        }
        if el.name == "WebView" {
            node.warnings
                .push("WebView sin motor web: se dibuja vacío".into());
        }
        node.children = el.children.iter().map(|c| self.convert(c, pool)).collect();
        node
    }
}

/// android.R.drawable icons drawn with our own pixels (generic
/// Android 2 glyphs, not copied assets). Unknown ids stay errors.
fn framework_drawable(res_id: u32) -> Option<Drawable> {
    // ic_menu_search (0x0108004f): magnifying glass.
    if res_id != 0x0108_004f {
        return None;
    }
    let size = 32usize;
    let mut pixels = vec![0u32; size * size];
    let ink = 0xffff_ffffu32;
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            // Ring centered (13,13) r=8..11, handle to (27,27).
            let dx = x - 13;
            let dy = y - 13;
            let dist2 = dx * dx + dy * dy;
            let ring = (64..=121).contains(&dist2);
            let handle = x >= 19 && y >= 19 && (x - y).abs() <= 2 && x <= 28;
            if ring || handle {
                pixels[y as usize * size + x as usize] = ink;
            }
        }
    }
    Some(Drawable::Image(GuiImage { nine_patch: false,
        width: size,
        height: size,
        pixels,
    }))
}

/// android.R.attr id -> attribute name for the attributes the
/// generic inflater understands (ids from AOSP R.attr, stable
/// since Android 2). Unknown ids return None.
fn android_attr_name(id: u32) -> Option<&'static str> {
    Some(match id {
        0x0101_0034 => "textAppearance",
        0x0101_0095 => "textSize",
        0x0101_0096 => "typeface",
        0x0101_0097 => "textStyle",
        0x0101_0098 => "textColor",
        0x0101_00ab => "ellipsize",
        0x0101_00af => "gravity",
        0x0101_00b3 => "layout_gravity",
        0x0101_00c4 => "orientation",
        0x0101_00d0 => "id",
        0x0101_00d1 => "tag",
        0x0101_00d4 => "background",
        0x0101_00d5 => "padding",
        0x0101_00d6 => "paddingLeft",
        0x0101_00d7 => "paddingTop",
        0x0101_00d8 => "paddingRight",
        0x0101_00d9 => "paddingBottom",
        0x0101_00da => "focusable",
        0x0101_00dc => "visibility",
        0x0101_00e5 => "clickable",
        0x0101_00f2 => "layout",
        0x0101_00f3 => "inflatedId",
        0x0101_00f4 => "layout_width",
        0x0101_00f5 => "layout_height",
        0x0101_00f6 => "layout_margin",
        0x0101_00f7 => "layout_marginLeft",
        0x0101_00f8 => "layout_marginTop",
        0x0101_00f9 => "layout_marginRight",
        0x0101_00fa => "layout_marginBottom",
        0x0101_0106 => "checked",
        0x0101_0118 => "numColumns",
        0x0101_0119 => "src",
        0x0101_013f => "minWidth",
        0x0101_0140 => "minHeight",
        0x0101_0149 => "stretchColumns",
        0x0101_014a => "shrinkColumns",
        0x0101_014d => "layout_span",
        0x0101_014f => "text",
        0x0101_0150 => "hint",
        0x0101_0153 => "maxLines",
        0x0101_015d => "singleLine",
        0x0101_017f => "layout_x",
        0x0101_0180 => "layout_y",
        0x0101_0181 => "layout_weight",
        0x0101_0182 => "layout_toLeftOf",
        0x0101_0183 => "layout_toRightOf",
        0x0101_0184 => "layout_above",
        0x0101_0185 => "layout_below",
        0x0101_0187 => "layout_alignLeft",
        0x0101_0188 => "layout_alignTop",
        0x0101_0189 => "layout_alignRight",
        0x0101_018a => "layout_alignBottom",
        0x0101_018b => "layout_alignParentLeft",
        0x0101_018c => "layout_alignParentTop",
        0x0101_018d => "layout_alignParentRight",
        0x0101_018e => "layout_alignParentBottom",
        0x0101_018f => "layout_centerInParent",
        0x0101_0190 => "layout_centerHorizontal",
        0x0101_0191 => "layout_centerVertical",
        _ => return None,
    })
}

/// stretchColumns/shrinkColumns: "*" (all, stored as -1) or a
/// comma-separated list of column indexes.
fn parse_column_list(attr: &Attribute, pool: &StringPool) -> Vec<i32> {
    let Some(text) = attr.as_string(pool) else {
        return Vec::new();
    };
    if text.trim() == "*" {
        return vec![-1];
    }
    text.split(',')
        .filter_map(|t| t.trim().parse::<i32>().ok())
        .collect()
}
