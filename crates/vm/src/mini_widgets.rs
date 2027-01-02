//! Métodos de las vistas que el sistema del teléfono hace en sus campos y el
//! motor no vería: aquí cambian también lo que se dibuja.
use super::*;

const LIST: &str = "Landroid/widget/ListView;";
const ADAPTER_VIEW: &str = "Landroid/widget/AdapterView;";
const TEXT: &str = "Landroid/widget/TextView;";
const IMAGE: &str = "Landroid/widget/ImageView;";
const VIEW: &str = "Landroid/view/View;";
const CURSORS: &str = "Landroid/widget/CursorAdapter;";
const CURSOR: &str = "Landroid/database/Cursor;";
const BIND: &str = "(Landroid/view/View;Landroid/content/Context;Landroid/database/Cursor;)V";

const METHODS: [(&str, &str, &str); 12] = [
    (CURSORS, "<init>", "(Landroid/content/Context;Landroid/database/Cursor;)V"), (CURSORS, "<init>", "(Landroid/content/Context;Landroid/database/Cursor;Z)V"),
    (IMAGE, "setAlpha", "(I)V"), (TEXT, "setWidth", "(I)V"), (TEXT, "setHeight", "(I)V"),
    (LIST, "setDivider", "(Landroid/graphics/drawable/Drawable;)V"), (LIST, "setSelectionFromTop", "(II)V"), (LIST, "setSelection", "(I)V"),
    (LIST, "setEmptyView", "(Landroid/view/View;)V"), ("Landroid/widget/GridView;", "setEmptyView", "(Landroid/view/View;)V"),
    (ADAPTER_VIEW, "setEmptyView", "(Landroid/view/View;)V"), ("Landroid/widget/AbsListView;", "setEmptyView", "(Landroid/view/View;)V"),
];

pub(crate) fn ours(declaring: &str, name: &str, sig: &str) -> bool { METHODS.iter().any(|m| *m == (declaring, name, sig)) }

impl Vm {
    pub(crate) fn register_mini_widgets(&mut self) { for (c, n, s) in METHODS { self.mini_add(c, n, s, 1); } }

    pub(crate) fn mini_widgets_call(&mut self, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let me = a(0);
        match name {
            "<init>" => {
                self.set_obj_field(me, CURSORS, "mContext", "Landroid/content/Context;", a(1));
                self.set_obj_field(me, CURSORS, "mCursor", CURSOR, a(2));
                return Ok(Outcome::ReturnVoid);
            }
            "setAlpha" => { self.call_instance(me, "setAlpha", "(F)V", &[me, ((a(1) & 255) as f32 / 255.0).to_bits()])?; }
            "setWidth" | "setHeight" => {
                self.set_obj_field(me, TEXT, if name == "setWidth" { "mini:width" } else { "mini:height" }, "I", a(1).wrapping_add(1));
                self.services.layout_requested = true;
            }
            "setDivider" => {
                if a(1) == 0 { if let Some(n) = self.find_view_node_mut(me) { n.divider_height = 0; } }
                self.services.layout_requested = true;
            }
            "setSelection" | "setSelectionFromTop" => {
                self.set_obj_field(me, LIST, "mini:goto", "I", a(1).wrapping_add(1));
                self.set_obj_field(me, LIST, "mini:gotoTop", "I", a(2));
                self.services.layout_requested = true;
            }
            _ => {
                self.set_obj_field(me, ADAPTER_VIEW, "mini:empty", VIEW, a(1));
                let adapter = self.find_view_node_mut(me).map_or(0, |n| n.adapter_handle);
                let count = if adapter == 0 { 0 } else { match self.call_instance(adapter, "getCount", "()I", &[adapter])? { Outcome::ReturnInt(n) => n, _ => 0 } };
                self.mini_empty_view(me, count)?;
            }
        }
        self.force_render = true;
        Ok(Outcome::ReturnVoid)
    }

    /// `AdapterView.updateEmptyStatus`: sin filas se ve la otra vista.
    pub(crate) fn mini_empty_view(&mut self, list: u32, count: i32) -> Result<(), VmError> {
        let empty = self.obj_field(list, ADAPTER_VIEW, "mini:empty", VIEW);
        if empty == 0 { return Ok(()); }
        for (v, shown) in [(empty, count == 0), (list, count != 0)] {
            self.call_instance(v, "setVisibility", "(I)V", &[v, if shown { 0 } else { 8 }])?;
        }
        Ok(())
    }

    /// `TextView.setWidth` y `setHeight` mandan si el padre deja elegir.
    pub(crate) fn mini_fixed_size(&self, view: u32, ws: u32, hs: u32) -> Option<(i32, i32)> {
        let want = ["mini:width", "mini:height"].map(|f| self.obj_field(view, TEXT, f, "I"));
        if want == [0, 0] { return None; }
        let (w, h) = self.mini_measured(view);
        let one = |want: u32, spec: u32, now: i32| match spec >> 30 { _ if want == 0 => now, 1 => now, 2 => (want as i32 - 1).min((spec & 0x3fff_ffff) as i32), _ => want as i32 - 1 };
        Some((one(want[0], ws, w), one(want[1], hs, h)))
    }

    /// Una fila pedida con `setSelection`: cuánto hay que bajar para verla.
    pub(crate) fn mini_list_goto(&mut self, list: u32, heights: &[i32], room: i32) -> Option<i32> {
        let at = self.obj_field(list, LIST, "mini:goto", "I");
        if at == 0 || heights.is_empty() || room <= 0 { return None; }
        self.set_obj_field(list, LIST, "mini:goto", "I", 0);
        let top = self.obj_field(list, LIST, "mini:gotoTop", "I") as i32;
        let above: i32 = heights.iter().take((at as usize - 1).min(heights.len() - 1)).sum();
        Some((above - top).max(0))
    }

    /// ¿Hace sus filas con `newView` y `bindView`, y tiene de dónde?
    pub(crate) fn mini_binds_cursor(&self, adapter: u32) -> bool {
        if !self.mini.on { return false; }
        let class = self.object_class(adapter).unwrap_or("");
        self.class_is(class, CURSORS) && self.obj_field(adapter, CURSORS, "mCursor", CURSOR) != 0
            && self.find_method_declaring(class, "bindView", BIND).is_some_and(|(_, m)| matches!(m.kind, MethodKind::Code { .. }))
    }

    /// `CursorAdapter.getView(posición, vista, padre)`.
    pub(crate) fn mini_cursor_row(&mut self, args: &[u32]) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let (me, parent) = (a(0), a(3));
        let cursor = self.obj_field(me, CURSORS, "mCursor", CURSOR);
        if !matches!(self.call_instance(cursor, "moveToPosition", "(I)Z", &[cursor, a(1)])?, Outcome::ReturnInt(v) if v != 0) {
            return Err(VmError::Throw("Ljava/lang/IllegalStateException;".into(), format!("couldn't move cursor to position {}", a(1) as i32)));
        }
        let context = match self.obj_field(me, CURSORS, "mContext", "Landroid/content/Context;") {
            0 => self.activity_stack.last().map_or(0, |r| r.handle),
            c => c,
        };
        let row = if a(2) != 0 { a(2) } else {
            match self.call_instance(me, "newView", "(Landroid/content/Context;Landroid/database/Cursor;Landroid/view/ViewGroup;)Landroid/view/View;", &[me, context, cursor, parent])? {
                Outcome::ReturnObject(h) if h != 0 => h,
                _ => return Ok(Outcome::ReturnObject(0)),
            }
        };
        let roots = self.extra_gc_roots.len();
        self.extra_gc_roots.push(row);
        let r = self.call_instance(me, "bindView", BIND, &[me, row, context, cursor]);
        self.extra_gc_roots.truncate(roots);
        r.map(|_| Outcome::ReturnObject(row))
    }

    /// Un cursor recuerda su consulta, para poder repetirla.
    pub(crate) fn mini_keep_query(&mut self, cursor: u32, args: &[u32]) {
        let Some(class) = self.object_class(cursor).map(str::to_string) else { return };
        for (i, v) in args.iter().take(6).enumerate() { self.set_obj_field(cursor, &class, &format!("mini:q{i}"), "Ljava/lang/Object;", *v); }
    }

    /// `Cursor.requery`: la misma consulta otra vez, en el mismo cursor.
    pub(crate) fn mini_requery(&mut self, cursor: u32) -> Result<bool, VmError> {
        const QUERY: &str = "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;";
        let Some(class) = self.object_class(cursor).map(str::to_string) else { return Ok(false) };
        let q: [u32; 6] = std::array::from_fn(|i| self.obj_field(cursor, &class, &format!("mini:q{i}"), "Ljava/lang/Object;"));
        if q[0] == 0 || q[1] == 0 || !self.cursors.contains_key(&cursor) { return Ok(false); }
        let Outcome::ReturnObject(new) = self.call_instance(q[0], "query", QUERY, &q)? else { return Ok(false) };
        let Some(rows) = self.cursors.remove(&new) else { return Ok(false) };
        self.cursors.insert(cursor, rows);
        Ok(true)
    }

    /// `CursorAdapter.onContentChanged`: las listas que se ven vuelven a pedir
    /// sus datos cuando alguien avisa de que han cambiado.
    pub(crate) fn mini_requery_tick(&mut self) {
        let now = (self.mini.changes, self.activity_stack.last().map_or(0, |r| r.handle));
        if now.0 == 0 || now == self.mini.changes_seen { return; }
        fn lists(n: &gui::ViewNode, out: &mut Vec<(u32, u32)>) {
            if n.adapter_handle != 0 { out.push((n.handle, n.adapter_handle)); }
            for c in &n.children { lists(c, out); }
        }
        let mut found = Vec::new();
        let Some(root) = self.content_view.as_ref() else { return };
        lists(root, &mut found);
        self.mini.changes_seen = now;
        for (list, adapter) in found {
            if !self.class_is(self.object_class(adapter).unwrap_or(""), CURSORS) { continue; }
            let cursor = self.obj_field(adapter, CURSORS, "mCursor", CURSOR);
            let r = self.mini_requery(cursor).and_then(|again| if again { self.refresh_adapter_rows(list) } else { Ok(()) });
            if let Err(e) = r { let why = self.describe_error(&e); self.log_framework(format!("lista sin actualizar: {why}")); }
        }
        self.force_render = true;
    }

    /// La cara de un botón (icono y letras en una imagen) hecha del mismo tamaño
    /// que su fondo: si este se estira a lo ancho, ella crece igual.
    pub(crate) fn mini_button_face(&mut self, view: u32, back: (i32, i32), wide: i32) {
        fn faces(n: &mut gui::ViewNode, back: (i32, i32), wide: i32, depth: u32) {
            for c in &mut n.children {
                let same = c.layout_width == gui::WRAP_CONTENT && c.src_image.as_ref().is_some_and(|i| (i.width as i32, i.height as i32) == back && !i.nine_patch);
                if same { (c.layout_width, c.layout_height) = (wide, (back.1 * wide / back.0).max(1)); }
                if depth > 0 { faces(c, back, wide, depth - 1); }
            }
        }
        if wide <= back.0 || wide > back.0 * 2 { return; }
        if let Some(n) = self.find_view_node_mut(view) { if !n.children.is_empty() { faces(n, back, wide, 1); } }
    }
}
