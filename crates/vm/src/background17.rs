//! El fondo puesto por el XML visto desde Java: `View.getBackground()` da un
//! objeto y `Drawable.getPadding()` el relleno que declara el dibujo.
use super::*;

const D: &str = "Landroid/graphics/drawable/Drawable;";
const STATES: &str = "Landroid/graphics/drawable/StateListDrawable;";
const COLOR: &str = "Landroid/graphics/drawable/ColorDrawable;";
const VIEW: &str = "Landroid/view/View;";

impl Vm {
    pub(crate) fn background17_call(&mut self, args: &[u32], sig: &str, name: &str) -> Option<Result<Outcome, VmError>> {
        let recv = *args.first()?;
        match (name, sig) {
            // Drawable.setLevel avisa al dibujo de la app: así se llena una barra.
            ("getLevel", "()I") | ("setLevel", "(I)Z") => {
                let class = self.object_class(recv)?.to_string();
                if !self.class_is(&class, D) { return None; }
                let was = self.obj_field(recv, D, "a2:level", "I");
                if name == "getLevel" { return Some(Ok(Outcome::ReturnInt(was as i32))); }
                let level = *args.get(1)?;
                if level == was { return Some(Ok(Outcome::ReturnInt(0))); }
                self.set_obj_field(recv, D, "a2:level", "I", level);
                Some(self.call_instance(recv, "onLevelChange", "(I)Z", &[recv, level]))
            }
            ("getBackground", "()Landroid/graphics/drawable/Drawable;") => {
                let class = self.object_class(recv)?.to_string();
                if !self.class_is(&class, VIEW) || self.obj_field(recv, &class, "mBackground", D) != 0 { return None; }
                let node = self.find_view_node_mut(recv)?;
                if node.java_bg_size != (0, 0) { return None; }
                let (states, image, color) = (node.background_states.clone(), node.background_image.clone(), node.background);
                if self.obj_field(recv, VIEW, "a2:noBg", "I") != 0 { return None; }
                Some(self.keep_xml_background(recv, states, image, color).map(Outcome::ReturnObject))
            }
            ("setBackground" | "setBackgroundDrawable" | "setBackgroundColor", _) => {
                // setBackground(null) no es un color transparente.
                let class = self.object_class(recv)?.to_string();
                if self.class_is(&class, VIEW) {
                    let none = name != "setBackgroundColor" && args.get(1) == Some(&0);
                    self.set_obj_field(recv, VIEW, "a2:noBg", "I", none as u32);
                    if name == "setBackgroundColor" { self.set_obj_field(recv, &class, "mBackground", D, 0); }
                }
                None
            }
            // Un color por referencia o literal es un ColorDrawable (Resources.loadDrawable).
            ("getDrawable", "(I)Landroid/graphics/drawable/Drawable;") => {
                const TA: &str = "Landroid/content/res/TypedArray;";
                let (id, class) = (*args.get(1)?, self.object_class(recv)?.to_string());
                let (ty, value) = if class == TA {
                    (self.obj_field(recv, TA, &format!("typedarray:type:{id}"), "I"), self.obj_field(recv, TA, &format!("typedarray:value:{id}"), "I"))
                } else { (1, id) };
                let color = match ty {
                    0x1c..=0x1f => value,
                    1 => match self.own_resources()?.typed_value(value)? { (0x1c..=0x1f, c) => c, _ => return None },
                    _ => return None,
                };
                Some(self.color_drawable(color).map(Outcome::ReturnObject))
            }
            ("getColor", "()I") if self.object_class(recv) == Some(COLOR) => Some(Ok(Outcome::ReturnInt(self.obj_field(recv, COLOR, "mColor", "I") as i32))),
            ("setMinimumHeight" | "setMinimumWidth", "(I)V") | ("getMinimumHeight" | "getMinimumWidth", "()I") => {
                let class = self.object_class(recv)?.to_string();
                if !self.class_is(&class, VIEW) { return None; }
                let node = self.ensure_view_node(recv)?;
                let side = if name.ends_with("Height") { &mut node.min_height } else { &mut node.min_width };
                Some(Ok(if name.starts_with("get") { Outcome::ReturnInt(*side) } else {
                    *side = *args.get(1)? as i32;
                    Outcome::ReturnVoid
                }))
            }
            ("setBackgroundResource", "(I)V") => {
                // El objeto anterior ya no vale: getBackground() hace otro.
                let class = self.object_class(recv)?.to_string();
                if self.class_is(&class, VIEW) { for (c, f, t) in [(class.as_str(), "mBackground", D), (VIEW, "a2:noBg", "I")] { self.set_obj_field(recv, c, f, t, 0); } }
                None
            }
            ("getPadding", "(Landroid/graphics/Rect;)Z") => {
                let class = self.object_class(recv)?.to_string();
                if !crate::spaces::system_class(&class) || !self.class_is(&class, D) { return None; }
                let pad = self.drawable_padding(recv, 0);
                let [l, t, r, b] = pad.unwrap_or_default().map(|v| v as u32);
                let rect = *args.get(1)?;
                Some(self.call_instance(rect, "set", "(IIII)V", &[rect, l, t, r, b]).map(|_| Outcome::ReturnInt(pad.is_some_and(|p| p != [0; 4]) as i32)))
            }
            _ => None,
        }
    }

    /// Objeto del fondo que el XML dio a la vista; 0 si no tiene.
    pub(crate) fn keep_xml_background(&mut self, view: u32, states: Vec<(Vec<(String, bool)>, Option<u32>, Option<gui::GuiImage>)>, image: Option<gui::GuiImage>, color: Option<u32>) -> Result<u32, VmError> {
        let h = match color {
            _ if !states.is_empty() || image.is_some() => self.xml_background(states, image)?,
            Some(c) => self.color_drawable(c)?,
            None => return Ok(0),
        };
        let class = self.object_class(view).unwrap_or(VIEW).to_string();
        self.set_obj_field(view, &class, "mBackground", D, h);
        Ok(h)
    }

    fn color_drawable(&mut self, color: u32) -> Result<u32, VmError> {
        let h = self.alloc_object(COLOR)?;
        self.set_obj_field(h, COLOR, "mColor", "I", color);
        Ok(h)
    }

    fn xml_background(&mut self, states: Vec<(Vec<(String, bool)>, Option<u32>, Option<gui::GuiImage>)>, image: Option<gui::GuiImage>) -> Result<u32, VmError> {
        if states.is_empty() { return self.make_bitmap_drawable(image.unwrap_or_else(|| gui::GuiImage::new(1, 1, 0))); }
        let list = self.alloc_object(STATES)?;
        let roots = self.extra_gc_roots.len();
        self.extra_gc_roots.push(list);
        let r = (|| {
            for (names, color, image) in states {
                let ids: Vec<i32> = names.iter().filter_map(|(n, on)| Self::state_attr_id(n).map(|i| if *on { i } else { -i })).collect();
                let image = image.unwrap_or_else(|| crate::shape::ShapeSpec { solid: Some(color.unwrap_or(0)), ..Default::default() }.into_image());
                let child = self.make_bitmap_drawable(image)?;
                self.extra_gc_roots.push(child);
                let set = self.alloc_array("[I", ids.len())?;
                for (i, v) in ids.into_iter().enumerate() { self.array_set_at(set, i, v as u32 as u64)?; }
                self.call_instance(list, "addState", "([ILandroid/graphics/drawable/Drawable;)V", &[list, set, child])?;
            }
            Ok(list)
        })();
        self.extra_gc_roots.truncate(roots);
        r
    }

    fn state_attr_id(name: &str) -> Option<i32> {
        (0x0101_009c..=0x0101_00a8).find(|i| Self::state_attr_name(*i) == Some(name))
    }

    pub(crate) fn store_padding(&mut self, drawable: u32, pad: [i32; 4]) {
        self.set_obj_field(drawable, D, "a2:hasPad", "I", 1);
        for (i, v) in pad.iter().enumerate() { self.set_obj_field(drawable, D, &format!("a2:pad{i}"), "I", *v as u32); }
    }

    /// Relleno de un dibujo; un selector da el mayor de sus estados
    /// (DrawableContainerState.getConstantPadding).
    fn drawable_padding(&self, d: u32, depth: usize) -> Option<[i32; 4]> {
        if d == 0 || depth > 8 { return None; }
        if self.obj_field(d, D, "a2:hasPad", "I") != 0 {
            return Some([0, 1, 2, 3].map(|i| self.obj_field(d, D, &format!("a2:pad{i}"), "I") as i32));
        }
        match self.framework_drawable_class(d).as_str() {
            STATES => self.state_list_items(d).into_iter().filter_map(|(_, c)| self.drawable_padding(c, depth + 1))
                .reduce(|a, b| [0, 1, 2, 3].map(|i| a[i].max(b[i]))),
            _ => {
                let img = self.drawable_image_of(d)?;
                img.nine_patch_padding().map(|p| p.map(|v| (v as f32 * gui::density()).round() as i32)).or_else(|| img.shape_padding())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_fondo_del_xml_tiene_objeto_y_relleno() {
        let mut vm = Vm::empty();
        vm.switch_api_profile(ApiProfile::Android17);
        let shape = |pad| crate::shape::ShapeSpec { solid: Some(0xffff_ffff), padding: Some(pad), ..Default::default() }.into_image();
        let states = vec![(vec![("state_first".to_string(), true)], None, Some(shape([32, 0, 8, 0]))), (vec![], None, Some(shape([4, 2, 30, 0])))];
        let d = vm.xml_background(states, None).unwrap();
        assert_eq!(vm.state_list_items(d)[0].0, [0x0101_00a4]);
        let rect = vm.alloc_object("Landroid/graphics/Rect;").unwrap();
        assert!(matches!(vm.background17_call(&[d, rect], "(Landroid/graphics/Rect;)Z", "getPadding"), Some(Ok(Outcome::ReturnInt(1)))));
        let side = |f| vm.obj_field(rect, "Landroid/graphics/Rect;", f, "I");
        assert_eq!([side("left"), side("top"), side("right"), side("bottom")], [32, 2, 30, 0]);
    }
}
