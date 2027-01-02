//! Lo que gasta el teclado al abrirse y cerrarse sobre el cajón de apps, por el
//! camino corto y volviendo a dibujarlo todo. En el teléfono: `asteroid-ctl run`.
//! Argumentos: ancho alto densidad [gpu].
use asteroid_apk::{install, layout::ApkResources, Apk};
use asteroid_vm::{FrameState, InstalledPackage, Vm, HOME_PACKAGE};
use std::time::{Duration, Instant};

fn cpu() -> f64 {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    // SAFETY: `t` es memoria nuestra.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 * 1000.0 + t.tv_nsec as f64 / 1e6
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = |i: usize, or: f32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let (w, h, density) = (at(0, 720.0) as usize, at(1, 1560.0) as usize, at(2, 2.0));
    let apk = Apk::open(include_bytes!("../assets/inicio.apk")).expect("inicio");
    let resources = ApkResources::from_apk(&apk);
    let mut vm = Vm::new(apk.dex);
    vm.set_display(w as i32, h as i32, density);
    vm.switch_api_profile(asteroid_vm::ApiProfile::Android17);
    vm.set_status_bar(true);
    vm.set_nav_bar(true);
    vm.set_package_name(HOME_PACKAGE);
    vm.set_resource_provider(Box::new(resources));
    vm.register_package_runtime_services(HOME_PACKAGE, Vec::new(), "Landroid/app/Application;", Vec::new(), Vec::new(), None);
    for n in 0..24 {
        let package = if n == 0 { HOME_PACKAGE.to_string() } else { format!("prueba.app{n}") };
        vm.install_package(InstalledPackage {
            package: package.clone(), label: format!("App {n}"), icon: None, launcher_activity: Some(format!("{package}.Main")),
            home_activity: None, widget_providers: Vec::new(), min_sdk: Some(37), target_sdk: Some(37),
        });
    }
    install::register_keyboard(&mut vm);
    let class = "Les/raul/asteroid/inicio/HomeActivity;";
    let act = vm.alloc_object(class).unwrap();
    vm.call_instance(act, "<init>", "()V", &[act]).unwrap();
    vm.push_root_activity(act, HOME_PACKAGE, class);
    for step in ["onCreate", "onStart", "onResume"] { if let Err(e) = vm.perform_activity_lifecycle(act, step, 0) { panic!("{step}: {}", vm.describe_error(&e)) } }
    let run = |vm: &mut Vm, ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end { let _ = vm.render_gui_if_needed(w, h); std::thread::sleep(Duration::from_millis(2)); }
    };
    run(&mut vm, 500);
    let (x, from, to) = (w as i32 / 2, h as i32 * 7 / 10, h as i32 / 5);
    vm.home_touch(0, x, from);
    for i in 1..=10 { vm.home_touch(1, x, from + (to - from) * i / 10); run(&mut vm, 12); }
    vm.home_touch(2, x, to);
    run(&mut vm, 900);
    asteroid_vm::record::set_recording(args.last().is_some_and(|a| a == "gpu"));
    let field = (78.0 * density) as i32;
    for whole in [true, false] {
        let (mut spent, mut worst, mut frames, mut wall) = (0.0, 0.0f64, 0, 0.0);
        for _ in 0..8 {
            for open in [true, false] {
                if open { vm.click_at(x, field).unwrap(); } else { vm.press_back().unwrap(); }
                assert_eq!(vm.keyboard_open(), open, "el teclado no responde");
                vm.render_gui(w, h);
                let end = Instant::now() + Duration::from_millis(400);
                while Instant::now() < end {
                    let (c, t) = (cpu(), Instant::now());
                    let drawn = if whole { vm.redraw(); vm.render_gui(w, h).is_some() } else { matches!(vm.render_gui_if_needed(w, h), FrameState::Drawn(_)) };
                    if drawn {
                        let ms = t.elapsed().as_secs_f64() * 1000.0;
                        (spent, wall, worst, frames) = (spent + cpu() - c, wall + ms, worst.max(ms), frames + 1);
                    }
                    std::thread::sleep(Duration::from_millis(16).saturating_sub(t.elapsed()));
                }
                run(&mut vm, 100);
            }
        }
        let n = frames.max(1) as f64;
        println!("{}: {frames} fotogramas, {:.2} ms cada uno (peor {worst:.1}), {:.2} ms de procesador",
            if whole { "todo cada vez" } else { "camino corto " }, wall / n, spent / n);
    }
}
