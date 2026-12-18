//! GUI milestone tests: measure/layout/draw/hit-test on a synthetic
//! Android 2 style tree (search row + warning + list), no APK needed.

use android2_vm::gui::{hit_test, layout, render, ViewNode, MATCH_PARENT, WRAP_CONTENT};

fn node(class: &str) -> ViewNode {
    ViewNode::new(class)
}

fn search_screen() -> ViewNode {
    let mut root = node("Landroid/widget/LinearLayout;");
    root.orientation_vertical = true;
    root.layout_width = MATCH_PARENT;
    root.layout_height = MATCH_PARENT;

    let mut row = node("Landroid/widget/LinearLayout;");
    row.orientation_vertical = false;
    row.layout_width = MATCH_PARENT;
    row.layout_height = WRAP_CONTENT;
    let mut edit = node("Landroid/widget/AutoCompleteTextView;");
    edit.id = 0x7f0b_000f;
    edit.handle = 10;
    edit.layout_width = 0;
    edit.layout_height = WRAP_CONTENT;
    edit.weight = 1.0;
    let mut button = node("Landroid/widget/ImageButton;");
    button.id = 0x7f0b_0010;
    button.handle = 11;
    button.layout_width = WRAP_CONTENT;
    button.layout_height = MATCH_PARENT;
    button.clickable = true;
    button.on_click_listener = 99;
    row.children = vec![edit, button];

    let mut warning = node("Landroid/widget/LinearLayout;");
    warning.orientation_vertical = true;
    warning.layout_width = MATCH_PARENT;
    warning.layout_height = WRAP_CONTENT;
    warning.margin = [16, 16, 16, 16];
    warning.padding = [16; 4];
    warning.background = Some(0xff33_3333);
    let mut text = node("Landroid/widget/TextView;");
    text.text = "Try searching to get started".into();
    text.bold = true;
    text.gravity = 0x11;
    text.layout_width = MATCH_PARENT;
    text.layout_height = WRAP_CONTENT;
    warning.children = vec![text];

    let mut list = node("Landroid/widget/ListView;");
    list.layout_width = MATCH_PARENT;
    list.layout_height = MATCH_PARENT;

    root.children = vec![row, warning, list];
    root
}

#[test]
fn linear_layout_weights_margins_and_match_parent() {
    let mut root = search_screen();
    layout(&mut root, 0, 25, 320, 455);
    let row = &root.children[0];
    // Row height is the tallest wrap child, not the whole window,
    // even though the button asks match_parent height.
    assert!(row.bounds.3 <= 60, "row height {}", row.bounds.3);
    let edit = &row.children[0];
    let button = &row.children[1];
    // Weight gives the edit field everything except the button.
    assert_eq!(edit.bounds.2 + button.bounds.2, 320);
    assert_eq!(button.bounds.0, edit.bounds.2);
    // Warning box respects its margins.
    let warning = &root.children[1];
    assert_eq!(warning.bounds.0, 16);
    assert_eq!(warning.bounds.2, 288);
    // List fills the remaining height.
    let list = &root.children[2];
    assert_eq!(list.bounds.1 + list.bounds.3, 25 + 455);
}

#[test]
fn render_draws_title_text_and_toast() {
    let mut root = search_screen();
    let fb = render(&mut root, 320, 480, "notPipe", Some("hola"));
    assert_eq!(fb.pixels.len(), 320 * 480);
    // Title bar is not window background.
    assert_ne!(fb.pixels[5 * 320 + 5], 0xff00_0000);
    // Warning box background present.
    let warning = &root.children[1];
    let (x, y, _, _) = warning.bounds;
    assert_eq!(fb.pixels[(y as usize + 2) * 320 + x as usize + 2], 0xff33_3333);
    // Some white text pixels exist in the warning area.
    let white = fb
        .pixels
        .iter()
        .filter(|p| **p == 0xffff_ffff)
        .count();
    assert!(white > 100, "white pixels {white}");
    // PNG encoding has a valid signature and IHDR.
    let png = fb.to_png();
    assert_eq!(&png[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    assert_eq!(&png[12..16], b"IHDR");
}

#[test]
fn hit_test_finds_button_listener() {
    let mut root = search_screen();
    layout(&mut root, 0, 25, 320, 455);
    let button = &root.children[0].children[1];
    let (x, y, w, h) = button.bounds;
    let hit = hit_test(&root, x + w / 2, y + h / 2);
    assert_eq!(hit, Some((11, 99)));
    // Empty list area hits nothing clickable.
    assert_eq!(hit_test(&root, 160, 470), None);
}

#[test]
fn gone_views_take_no_space() {
    let mut root = search_screen();
    root.children[1].visibility = 8;
    layout(&mut root, 0, 25, 320, 455);
    assert_eq!(root.children[1].bounds.3, 0);
    // List starts right after the search row.
    assert_eq!(root.children[2].bounds.1, 25 + root.children[0].bounds.3);
}

#[test]
fn list_rows_layout_and_item_hit() {
    use android2_vm::gui::hit_test_full;
    let mut list = node("Landroid/widget/ListView;");
    list.handle = 20;
    list.layout_width = MATCH_PARENT;
    list.layout_height = MATCH_PARENT;
    list.on_item_click_listener = 77;
    for (i, label) in ["Uno", "Dos", "Tres"].iter().enumerate() {
        let mut row = node("Landroid/widget/TextView;");
        row.handle = 30 + i as u32;
        row.item_position = i as i32;
        row.text = label.to_string();
        row.layout_width = MATCH_PARENT;
        row.layout_height = WRAP_CONTENT;
        row.padding = [8, 12, 8, 12];
        list.children.push(row);
    }
    layout(&mut list, 0, 25, 320, 455);
    assert_eq!(list.children[0].bounds.1, 25);
    assert!(list.children[1].bounds.1 > list.children[0].bounds.1);
    let (x, y, w, h) = list.children[1].bounds;
    let hit = hit_test_full(&list, x + w / 2, y + h / 2).expect("fila");
    assert_eq!(hit.list, 20);
    assert_eq!(hit.item_position, 1);
    assert_eq!(hit.on_item_click_listener, 77);
    assert_eq!(hit.view, 31);
}

#[test]
fn grid_rows_layout_in_columns() {
    let mut grid = node("Landroid/widget/GridView;");
    grid.layout_width = MATCH_PARENT;
    grid.layout_height = MATCH_PARENT;
    grid.num_columns = 2;
    for i in 0..4 {
        let mut cell = node("Landroid/widget/TextView;");
        cell.item_position = i;
        cell.text = format!("Celda {i}");
        cell.layout_width = WRAP_CONTENT;
        cell.layout_height = WRAP_CONTENT;
        cell.padding = [8; 4];
        grid.children.push(cell);
    }
    layout(&mut grid, 0, 25, 320, 455);
    assert_eq!(grid.children[0].bounds.0, 0);
    assert_eq!(grid.children[1].bounds.0, 160);
    assert!(grid.children[2].bounds.1 > grid.children[0].bounds.1);
    assert_eq!(grid.children[2].bounds.0, 0);
}

#[test]
fn framework_strings_resolve() {
    use android2_vm::gui::framework_string;
    assert_eq!(framework_string(0x0104_000c), Some("Search"));
    assert_eq!(framework_string(0x0104_000a), Some("OK"));
    assert_eq!(framework_string(0x0104_0000), Some("Cancel"));
    assert_eq!(framework_string(0x7f04_0000), None);
}

#[test]
fn home_shows_froyo_default_wallpaper() {
    use android2_vm::gui::render_system;
    let mut root = node("Landroid/widget/FrameLayout;");
    root.layout_width = MATCH_PARENT;
    root.layout_height = MATCH_PARENT;
    // HOME: no title, status bar on -> original Froyo wallpaper
    // (blue lake) behind the workspace, not black.
    let fb = render_system(&mut root, 320, 480, "", None, true, &[], false);
    let px = fb.pixels[400 * 320 + 160];
    let (r, _g, b) = ((px >> 16) & 0xff, (px >> 8) & 0xff, px & 0xff);
    assert!(b > 0x60 && b > r + 0x30, "fondo no es el wallpaper Froyo: {px:08x}");
    // A titled app keeps the dark window background.
    let fb = render_system(&mut root, 320, 480, "Music", None, true, &[], false);
    assert_eq!(fb.pixels[400 * 320 + 160], 0xff00_0000);
}

#[test]
fn classic_white_status_bar_and_shade() {
    use android2_vm::gui::{render_system, shade_hit, NotificationItem, ShadeHit};
    let mut root = search_screen();
    let notifs = vec![NotificationItem {
        app_label: "NotifyDemo".into(),
        title: "NotifyDemo".into(),
        text: "Pulsa para abrir".into(),
        ticker: "NotifyDemo: hola".into(),
        when_label: "21:01".into(),
        ongoing: false,
    }];
    let fb = render_system(&mut root, 320, 480, "", None, true, &notifs, false);
    // White classic bar: top-left area is light, not black.
    let px = fb.pixels[2 * 320 + 160];
    let (r, g, b) = ((px >> 16) & 0xff, (px >> 8) & 0xff, px & 0xff);
    assert!(r > 0xc0 && g > 0xc0 && b > 0xc0, "barra no blanca: {px:08x}");
    // Shade open: header dark, first row light.
    let fb = render_system(&mut root, 320, 480, "", None, true, &notifs, true);
    assert_eq!(fb.pixels[52 * 320 + 160], 0xff2b_2b2b);
    let row_px = fb.pixels[100 * 320 + 200];
    assert!((row_px >> 16) & 0xff > 0xe0, "fila no clara: {row_px:08x}");
    // Hit geometry: bar is not shade, row 0, Clear, below = close.
    assert_eq!(shade_hit(160, 12, 320, 1), None);
    assert_eq!(shade_hit(160, 84, 320, 1), Some(ShadeHit::Row(0)));
    assert_eq!(shade_hit(160, 132, 320, 1), Some(ShadeHit::Clear));
    assert_eq!(shade_hit(160, 300, 320, 1), Some(ShadeHit::Close));
    assert_eq!(shade_hit(160, 84, 320, 0), None);
}

#[test]
fn dialog_menu_keyboard_overlays_hit_test() {
    use android2_vm::gui::{
        dialog_hit, keyboard_hit, menu_hit, DialogButton, DialogHit, DialogItem, KeyHit,
        MenuPanel,
    };
    let dialog = DialogItem {
        title: "Titulo".into(),
        message: "Mensaje de prueba".into(),
        items: vec![],
        buttons: vec![
            DialogButton { label: "Aceptar".into(), which: -1 },
            DialogButton { label: "Cancelar".into(), which: -2 },
        ],
        progress: -1,
        progress_max: 100,
        indeterminate: false,
    };
    // Bottom-left button area vs outside.
    assert_eq!(dialog_hit(80, 430, 320, 480, &dialog), DialogHit::Outside);
    let (dx, dy, dw, dh) = android2_vm::gui::dialog_rect(320, 480, &dialog);
    assert_eq!(
        dialog_hit(dx + dw / 4, dy + dh - 20, 320, 480, &dialog),
        DialogHit::Button(0)
    );
    assert_eq!(
        dialog_hit(dx + dw * 3 / 4, dy + dh - 20, 320, 480, &dialog),
        DialogHit::Button(1)
    );
    let menu = MenuPanel {
        title: String::new(),
        items: vec!["Party shuffle".into(), "Shuffle all".into()],
    };
    assert_eq!(menu_hit(80, 455, 320, 480, &menu), Some(0));
    assert_eq!(menu_hit(240, 455, 320, 480, &menu), Some(1));
    assert_eq!(menu_hit(160, 100, 320, 480, &menu), None);
    assert_eq!(keyboard_hit(16, 330, 320, 480), Some(KeyHit::Char('1')));
    assert_eq!(keyboard_hit(304, 430, 320, 480), Some(KeyHit::Backspace));
    assert_eq!(keyboard_hit(160, 465, 320, 480), Some(KeyHit::Space));
}

#[test]
fn table_layout_stretch_span_and_shrink() {
    // 2 columns, stretch all: cells share the full width even
    // though their intrinsic widths are small; a span=2 cell
    // covers both columns.
    let mut table = node("Landroid/widget/TableLayout;");
    table.layout_width = MATCH_PARENT;
    table.layout_height = WRAP_CONTENT;
    table.stretch_columns = vec![-1];
    let mut row1 = node("Landroid/widget/TableRow;");
    for text in ["7", "8"] {
        let mut b = node("Landroid/widget/Button;");
        b.text = text.into();
        b.layout_width = WRAP_CONTENT;
        b.layout_height = WRAP_CONTENT;
        row1.children.push(b);
    }
    let mut row2 = node("Landroid/widget/TableRow;");
    let mut wide = node("Landroid/widget/Button;");
    wide.text = "DEL".into();
    wide.layout_span = 2;
    wide.layout_width = WRAP_CONTENT;
    wide.layout_height = WRAP_CONTENT;
    row2.children.push(wide);
    table.children = vec![row1, row2];
    layout(&mut table, 0, 0, 320, 200);
    let c0 = table.children[0].children[0].bounds;
    let c1 = table.children[0].children[1].bounds;
    assert_eq!(c0.0, 0);
    assert_eq!(c0.2 + c1.2, 320, "stretch reparte todo el ancho");
    assert_eq!(c1.0, c0.2);
    let wide_b = table.children[1].children[0].bounds;
    assert_eq!(wide_b.2, 320, "span=2 cubre las dos columnas");

    // Shrink: intrinsic widths overflow, shrinkable columns give back.
    let mut table2 = node("Landroid/widget/TableLayout;");
    table2.shrink_columns = vec![-1];
    let mut row = node("Landroid/widget/TableRow;");
    for _ in 0..2 {
        let mut t = node("Landroid/widget/TextView;");
        t.text = "una celda muy larga que no cabe".into();
        t.layout_width = WRAP_CONTENT;
        t.layout_height = WRAP_CONTENT;
        row.children.push(t);
    }
    table2.children = vec![row];
    layout(&mut table2, 0, 0, 200, 100);
    let total: i32 = table2.children[0]
        .children
        .iter()
        .map(|c| c.bounds.2)
        .sum();
    assert!(total <= 200, "shrink ajusta al ancho: {total}");
}

#[test]
fn view_animator_shows_only_displayed_child() {
    let mut anim = node("Landroid/widget/ViewFlipper;");
    anim.view_animator = true;
    anim.displayed_child = 1;
    for text in ["uno", "dos"] {
        let mut t = node("Landroid/widget/TextView;");
        t.text = text.into();
        t.layout_width = MATCH_PARENT;
        t.layout_height = MATCH_PARENT;
        anim.children.push(t);
    }
    layout(&mut anim, 0, 0, 320, 200);
    assert_eq!(anim.children[0].bounds.2, 0);
    assert_eq!(anim.children[1].bounds.2, 320);
}

#[test]
fn froyo_status_icons_follow_declared_state() {
    use android2_vm::gui::{render_system_with_state, StatusBarState};
    let mut root = search_screen();
    let full = render_system_with_state(
        &mut root, 320, 480, "", None, true, &[], false,
        &StatusBarState::default(),
    );
    let low = render_system_with_state(
        &mut root, 320, 480, "", None, true, &[], false,
        &StatusBarState { battery_percent: 20, charging: false, signal_level: 1, wifi_level: Some(1) },
    );
    // Icon strip (wifi+signal+battery, right of centre) changes
    // with the declared levels: original Froyo PNGs, not drawing.
    let strip = |fb: &android2_vm::gui::Framebuffer| {
        (0..25).flat_map(|y| (180..280).map(move |x| fb.pixels[y * 320 + x])).collect::<Vec<_>>()
    };
    assert_ne!(strip(&full), strip(&low));
    // Battery 75% maps to Froyo stat_sys_battery_60: green fill
    // pixels exist in the bar.
    let green = strip(&full).iter().filter(|px| {
        let (r, g, b) = ((**px >> 16) & 0xff, (**px >> 8) & 0xff, **px & 0xff);
        g > 0x90 && r < 0xa0 && b < 0x60
    }).count();
    assert!(green > 20, "sin verde de bateria Froyo: {green}");
}

#[test]
fn bitmap_scaling_is_filtered_not_nearest() {
    use android2_vm::gui::GuiImage;
    // 2x1 black|white scaled to 4x1: bilinear gives a grey ramp,
    // nearest would give black,black,white,white.
    let img = GuiImage { width: 2, height: 1, pixels: vec![0xff00_0000, 0xffff_ffff], nine_patch: false };
    let up = img.resized(4, 1);
    let grey: Vec<u32> = up.pixels.iter().map(|p| p & 0xff).collect();
    assert!(grey[1] > 20 && grey[1] < 120, "sin rampa bilineal: {grey:?}");
    assert!(grey[2] > 130 && grey[2] < 235, "sin rampa bilineal: {grey:?}");
    // Downscale 4x1 alternating to 1x1 area-averages to mid grey.
    let img = GuiImage { width: 4, height: 1, pixels: vec![0xff00_0000, 0xffff_ffff, 0xff00_0000, 0xffff_ffff], nine_patch: false };
    let down = img.resized(1, 1);
    let v = down.pixels[0] & 0xff;
    assert!(v > 90 && v < 165, "sin promedio de area: {v}");
    // Semi-transparent white over nothing stays semi-transparent.
    let img = GuiImage { width: 1, height: 1, pixels: vec![0x80ff_ffff], nine_patch: false };
    let same = img.resized(2, 2);
    assert_eq!(same.pixels[0] >> 24, 0x80);
}

#[test]
fn text_shadow_is_blurred_not_hard_offset() {
    use android2_vm::gui::{draw_text_on_image_shadowed, GuiImage, TextShadow};
    // White text with black shadow radius 2 over mid-blue: the
    // shadow must spread as soft dark pixels around the glyphs,
    // with no fully-black hard fringe (the old +1,+1 copy).
    let bg = 0xff40_80c0u32;
    let mut img = GuiImage::new(120, 40, bg);
    draw_text_on_image_shadowed(
        &mut img, 10, 26, "Music", 16.0, false, 0xffff_ffff,
        Some(TextShadow { radius: 2.0, dx: 0.0, dy: 1.0, color: 0xff00_0000 }),
    );
    let lum = |p: u32| ((p >> 16) & 0xff) + ((p >> 8) & 0xff) + (p & 0xff);
    let bg_lum = lum(bg);
    let darkened = img.pixels.iter().filter(|&&p| lum(p) < bg_lum - 30 && lum(p) > 60).count();
    let hard_black = img.pixels.iter().filter(|&&p| lum(p) < 30).count();
    assert!(darkened > 20, "sombra suave apenas visible: {darkened} px");
    assert_eq!(hard_black, 0, "franja negra dura de sombra: {hard_black} px");
}
