//! La app de teclado (asteroid-apps/teclado) puesta por el sistema al escribir.
use asteroid_apk::{install, Apk};
use asteroid_vm::{gui, Vm};

const W: usize = 720;
const H: usize = 1560;

/// Una pantalla con un campo de texto tocado; `own`, con la app registrada.
fn writing(own: bool) -> (Vm, u32) {
    let apk = Apk::open(include_bytes!("../assets/bloqueo.apk")).expect("apk");
    let mut vm = Vm::new(apk.dex);
    vm.set_display(W as i32, H as i32, 2.0);
    vm.set_status_bar(true);
    vm.set_nav_bar(true);
    vm.set_package_name("prueba.inicio");
    if own { install::register_keyboard(&mut vm); }
    let act = vm.alloc_object("Landroid/app/Activity;").unwrap();
    vm.call_instance(act, "<init>", "()V", &[act]).unwrap();
    vm.push_root_activity(act, "prueba.inicio", "Landroid/app/Activity;");
    let edit = vm.alloc_object("Landroid/widget/EditText;").unwrap();
    vm.call_instance(edit, "<init>", "(Landroid/content/Context;)V", &[edit, act]).unwrap();
    vm.call_instance(act, "setContentView", "(Landroid/view/View;)V", &[act, edit]).unwrap();
    vm.render_gui(W, H).expect("pantalla");
    vm.click_at(300, 200).unwrap();
    assert!(vm.keyboard_open());
    (vm, edit)
}

/// Cómo queda, acabada la animación.
fn still(vm: &mut Vm) -> gui::Framebuffer {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(450);
    while std::time::Instant::now() < end { vm.render_gui(W, H); }
    vm.render_gui(W, H).unwrap()
}

fn text(vm: &Vm) -> String { vm.content_view().unwrap().text.clone() }

#[test]
fn the_app_draws_the_keys_and_the_system_writes() {
    let (mut vm, _) = writing(true);
    gui::set_density(2.0);
    vm.set_lock_dark(false);
    let light = still(&mut vm);
    if let Ok(dir) = std::env::var("CALL_PNG") { std::fs::write(format!("{dir}/teclado-claro.png"), light.to_png()).unwrap(); }
    let top = H as i32 - gui::nav_bar_h() - gui::keyboard_h();
    let row = (gui::keyboard_h() - gui::dp(24.0) - gui::dp(14.0)) / 5;
    let at = |fb: &gui::Framebuffer, x: i32, y: i32| fb.pixels[y as usize * W + x as usize];
    let said: Vec<String> = vm.framework_log_tail(400).into_iter().filter(|l| l.contains("teclado")).collect();
    assert!(!said.iter().any(|l| l.contains("se usa el del sistema")), "{said:?}");
    // El fondo de la app, no el gris del teclado antiguo; y llega al borde.
    assert_eq!(at(&light, W as i32 / 2, top + 2), 0xffe1_e7f1);
    // La «q» y Enter, del mismo gris.
    let key = |x: i32, r: i32| at(&light, x, top + gui::dp(24.0) + r * row + gui::dp(8.0));
    assert_eq!((key(36, 1), key(620, 4)), (0xff5b_6067, 0xff5b_6067));
    // Las esquinas de arriba dejan ver la app.
    assert_eq!(at(&light, 0, top), at(&light, 0, top - 1));
    assert_eq!(at(&light, W as i32 - 1, top), at(&light, W as i32 - 1, top - 1));
    assert_eq!(at(&light, 5, H as i32 - 1), 0xffe1_e7f1);
    let tap = |vm: &mut Vm, x: i32, r: i32| {
        vm.render_gui(W, H);
        vm.click_at(x, top + gui::dp(24.0) + r * row + row / 2).unwrap();
    };
    // La tecla tocada, y solo ella, se pone gris claro; al soltar se apaga.
    let q = top + gui::dp(24.0) + row + gui::dp(8.0);
    vm.keyboard_touch(0, 50, q);
    let held = vm.render_gui(W, H).unwrap();
    if let Ok(dir) = std::env::var("CALL_PNG") { std::fs::write(format!("{dir}/teclado-tocado.png"), held.to_png()).unwrap(); }
    assert_eq!((at(&held, 50, q), at(&held, 120, q)), (0xffa3_a9b1, 0xff5b_6067));
    vm.keyboard_touch(2, 50, q);
    assert_eq!(at(&vm.render_gui(W, H).unwrap(), 50, q), 0xffa3_a9b1, "un toque rápido también se ve");
    assert!(still(&mut vm).pixels == light.pixels);
    // Si el dedo se va a otra, no se queda encendida.
    vm.keyboard_touch(0, 50, q);
    vm.keyboard_touch(1, 120, q);
    assert!(still(&mut vm).pixels == light.pixels);
    vm.keyboard_touch(2, 120, q);
    assert_eq!(text(&vm), "", "encender no escribe");
    tap(&mut vm, 36, 3); // mayúscula, para una sola letra
    let upper = still(&mut vm);
    assert!(upper.pixels != light.pixels, "se ven las mayúsculas");
    tap(&mut vm, 36, 1);
    tap(&mut vm, 36, 1);
    tap(&mut vm, 684, 2);
    assert_eq!(text(&vm), "Qqñ");
    tap(&mut vm, 684, 3); // borrar
    tap(&mut vm, 360, 4); // espacio
    tap(&mut vm, 110, 4); // símbolos
    tap(&mut vm, 180, 1);
    tap(&mut vm, 110, 4);
    tap(&mut vm, 108, 1);
    // El margen de debajo vale como la última fila.
    vm.render_gui(W, H);
    vm.click_at(360, H as i32 - gui::nav_bar_h() - 4).unwrap();
    assert_eq!(text(&vm), "Qq €w ");
    // Y el de arriba, como la primera.
    vm.click_at(36, top + 3).unwrap();
    assert_eq!(text(&vm), "Qq €w 1");
    // Los de los lados, como la tecla más cercana.
    tap(&mut vm, 2, 1);
    tap(&mut vm, W as i32 - 2, 1);
    assert_eq!(text(&vm), "Qq €w 1qp");
    vm.set_lock_dark(true);
    let dark = still(&mut vm);
    if let Ok(dir) = std::env::var("CALL_PNG") { std::fs::write(format!("{dir}/teclado-oscuro.png"), dark.to_png()).unwrap(); }
    assert_eq!(at(&dark, W as i32 / 2, top + 2), 0xff11_1417);
    vm.set_lock_dark(false);
    tap(&mut vm, 36, 4); // esconder
    assert!(!vm.keyboard_open());
}

#[test]
fn without_the_app_the_system_keyboard_still_writes() {
    let (mut vm, _) = writing(false);
    gui::set_density(2.0);
    let top = H as i32 - gui::nav_bar_h() - gui::keyboard_h();
    let fb = still(&mut vm);
    assert_eq!(fb.pixels[top as usize * W], 0xff1c_1c1c);
    vm.click_at(36, top + 10).unwrap();
    assert_eq!(text(&vm), "1");
}

/// Por dónde va el borde de arriba, mientras se mueve y hasta que para.
fn glide(vm: &mut Vm) -> Vec<usize> {
    let mut tops = Vec::new();
    let end = std::time::Instant::now() + std::time::Duration::from_millis(600);
    while std::time::Instant::now() < end {
        // Solo lo que el sistema pide pintar, como en el teléfono.
        if let asteroid_vm::FrameState::Drawn(fb) = vm.render_gui_if_needed(W, H) {
            tops.push((0..H).find(|y| fb.pixels[y * W + W / 2] == 0xffe1_e7f1).unwrap_or(H));
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    tops
}

#[test]
fn it_slides_up_to_open_and_down_to_close() {
    let (mut vm, _) = writing(true);
    vm.set_lock_dark(false);
    gui::set_density(2.0);
    let place = H - (gui::nav_bar_h() + gui::keyboard_h()) as usize;
    let up = glide(&mut vm);
    assert!(up.len() > 8 && up[0] > H - 200, "empieza abajo: {up:?}");
    assert!(up.windows(2).all(|w| w[1] <= w[0]) && *up.last().unwrap() == place, "{up:?}");
    let steps = |v: &[usize]| v.iter().filter(|t| **t > place && **t < H).count();
    assert!(steps(&up) > 5, "{up:?}");
    assert!(!vm.has_system_animation(), "parado no gasta");
    vm.click_at(40, place as i32 + gui::keyboard_h() - gui::dp(30.0)).unwrap(); // esconder
    assert!(!vm.keyboard_open());
    let down = glide(&mut vm);
    assert!(down.windows(2).all(|w| w[1] >= w[0]) && steps(&down) > 5, "{down:?}");
    assert_eq!(*down.last().unwrap(), H);
    assert!(!vm.has_system_animation());
    // Cerrado a medio abrir, baja desde donde estaba.
    vm.click_at(300, 200).unwrap();
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < 60 { vm.render_gui(W, H); }
    vm.press_back().unwrap();
    let back = glide(&mut vm);
    // Primero frena lo que subía y luego baja, sin saltos ni volver a subir.
    let turn = back.iter().position(|t| t == back.iter().min().unwrap()).unwrap();
    assert!(back[0] > place && back[turn..].windows(2).all(|w| w[1] >= w[0]) && *back.last().unwrap() == H, "{back:?}");
}

/// Lo que se ahorra no puede cambiar lo que se ve: ni pintando ni anotando
/// órdenes para la GPU.
#[test]
fn the_short_way_shows_the_same() {
    for gpu in [false, true] {
        asteroid_vm::record::set_recording(gpu);
        let (mut vm, _) = writing(true);
        vm.set_lock_dark(false);
        gui::set_density(2.0);
        let mut last = None;
        let end = std::time::Instant::now() + std::time::Duration::from_millis(600);
        while std::time::Instant::now() < end {
            if let asteroid_vm::FrameState::Drawn(fb) = vm.render_gui_if_needed(W, H) { last = Some(fb); }
        }
        let whole = vm.render_gui(W, H).unwrap();
        assert!(last.unwrap().argb() == whole.argb(), "abierto, gpu={gpu}");
        let q = H as i32 - gui::nav_bar_h() - gui::keyboard_h() + gui::dp(24.0 + 46.0 + 8.0);
        vm.keyboard_touch(0, 50, q);
        let asteroid_vm::FrameState::Drawn(lit) = vm.render_gui_if_needed(W, H) else { panic!("no se enciende") };
        let whole = vm.render_gui(W, H).unwrap();
        assert!(lit.argb() == whole.argb(), "encendida, gpu={gpu}");
        assert_eq!(lit.argb()[q as usize * W + 50], 0xffa3_a9b1);
        asteroid_vm::record::set_recording(false);
    }
}
