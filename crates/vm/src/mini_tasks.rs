//! Lo que pregunta el administrador de tareas: apps abiertas, servicios y
//! memoria. Todo sale del sistema de verdad, sean apps de Android 2 o modernas:
//! para él no hay diferencia.
use super::*;

const MANAGER: &str = "Landroid/app/ActivityManager;";
const TASK: &str = "Landroid/app/ActivityManager$RunningTaskInfo;";
const RECENT: &str = "Landroid/app/ActivityManager$RecentTaskInfo;";
const PROCESS: &str = "Landroid/app/ActivityManager$RunningAppProcessInfo;";
const SERVICE: &str = "Landroid/app/ActivityManager$RunningServiceInfo;";
const MEMORY: &str = "Landroid/app/ActivityManager$MemoryInfo;";
const DEBUG: &str = "Landroid/os/Debug$MemoryInfo;";
const INTENT: &str = "Landroid/content/Intent;";
const COMPONENT: &str = "Landroid/content/ComponentName;";
const STR: &str = "Ljava/lang/String;";
/// Todas las apps van dentro de ASTEROID: el número de proceso es un nombre.
const FIRST_PID: u32 = 1000;

pub(crate) const METHODS: [(&str, &str, &str, u32); 9] = [
    (MANAGER, "getRunningTasks", "(I)Ljava/util/List;", 1), (MANAGER, "getRecentTasks", "(II)Ljava/util/List;", 1),
    (MANAGER, "getRunningServices", "(I)Ljava/util/List;", 1), (MANAGER, "getRunningAppProcesses", "()Ljava/util/List;", 1),
    (MANAGER, "getProcessMemoryInfo", "([I)[Landroid/os/Debug$MemoryInfo;", 1), (MANAGER, "getMemoryInfo", "(Landroid/app/ActivityManager$MemoryInfo;)V", 1),
    (MANAGER, "forceStopPackage", "(Ljava/lang/String;)V", 1), (MANAGER, "restartPackage", "(Ljava/lang/String;)V", 1),
    (MANAGER, "killBackgroundProcesses", "(Ljava/lang/String;)V", 1),
];
pub(crate) fn ours(class: &str, name: &str) -> bool { class == MANAGER && METHODS.iter().any(|m| m.1 == name) }

/// Una tarea: sus pantallas, de la primera a la que se ve.
struct Task { package: String, screens: Vec<String> }

/// Un número de `/proc/meminfo` o `/proc/self/status`, en bytes.
fn kernel(file: &str, key: &str) -> u64 {
    std::fs::read_to_string(file).unwrap_or_default().lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024
}

impl Vm {
    /// Tareas abiertas, la de delante primero.
    fn mini_open_tasks(&self) -> Vec<Task> {
        let mut out: Vec<Task> = Vec::new();
        if let Some(top) = self.activity_stack.last() {
            out.push(Task { package: top.package.clone(), screens: self.activity_stack.iter().filter(|r| !r.finishing).map(|r| r.descriptor.clone()).collect() });
        }
        let mut last = None;
        for r in self.parked_tasks.iter().rev().filter(|r| !r.finishing) {
            if last == Some(r.task) { if let Some(t) = out.last_mut() { t.screens.insert(0, r.descriptor.clone()); } continue; }
            last = Some(r.task);
            out.push(Task { package: r.package.clone(), screens: vec![r.descriptor.clone()] });
        }
        out.retain(|t| !t.screens.is_empty());
        out
    }

    /// Servicios en marcha: app y clase.
    fn mini_services(&self) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = self.services.running_services.keys().filter_map(|k| k.split_once('/')).map(|(p, c)| (p.into(), c.into())).collect();
        all.sort();
        all
    }

    /// Apps con algo en marcha, y su número. Siempre el mismo para la misma.
    fn mini_alive(&self) -> Vec<(String, u32)> {
        let mut names: Vec<String> = self.mini_open_tasks().into_iter().map(|t| t.package).chain(self.mini_services().into_iter().map(|s| s.0)).collect();
        names.sort();
        names.dedup();
        names.into_iter().map(|n| { let at = self.installed_packages.iter().position(|p| p.package == n).unwrap_or(self.installed_packages.len()); (n, FIRST_PID + at as u32) }).collect()
    }

    fn mini_task_list(&mut self, all: Vec<u32>) -> Result<Outcome, VmError> {
        let roots = self.local_roots.len();
        self.local_roots.extend(&all);
        let made = (|| {
            let list = self.alloc_object("Ljava/util/ArrayList;")?;
            self.local_roots.push(list);
            self.call_instance(list, "<init>", "()V", &[list])?;
            for v in all { self.call_instance(list, "add", "(Ljava/lang/Object;)Z", &[list, v])?; }
            Ok(Outcome::ReturnObject(list))
        })();
        self.local_roots.truncate(roots);
        made
    }

    pub(crate) fn mini_tasks_call(&mut self, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let most = (a(1) as i32).max(0) as usize;
        // Hasta que estén en su lista, los objetos recién hechos no se recogen.
        let roots = self.local_roots.len();
        let out = (|| match name {
            "getRunningTasks" => {
                let mut all = vec![];
                for (i, t) in self.mini_open_tasks().into_iter().take(most).enumerate() {
                    let o = self.alloc_object(TASK)?;
                    self.local_roots.push(o);
                    for (field, class) in [("baseActivity", &t.screens[0]), ("topActivity", &t.screens[t.screens.len() - 1])] {
                        let c = self.make_component_name(&t.package, class)?;
                        self.set_obj_field(o, TASK, field, COMPONENT, c);
                    }
                    for (field, v) in [("id", i), ("numActivities", t.screens.len()), ("numRunning", t.screens.len())] { self.set_obj_field(o, TASK, field, "I", v as u32); }
                    all.push(o);
                }
                self.mini_task_list(all)
            }
            "getRecentTasks" => {
                let mut all = vec![];
                for (i, t) in self.mini_open_tasks().into_iter().take(most).enumerate() {
                    let o = self.alloc_object(RECENT)?;
                    self.local_roots.push(o);
                    let intent = self.alloc_object(INTENT)?;
                    self.set_obj_field(o, RECENT, "baseIntent", INTENT, intent);
                    let action = self.alloc_string("android.intent.action.MAIN");
                    self.call_instance(intent, "<init>", "(Ljava/lang/String;)V", &[intent, action])?;
                    let c = self.make_component_name(&t.package, &t.screens[0])?;
                    self.call_instance(intent, "setComponent", "(Landroid/content/ComponentName;)Landroid/content/Intent;", &[intent, c])?;
                    self.set_obj_field(o, RECENT, "id", "I", i as u32);
                    all.push(o);
                }
                self.mini_task_list(all)
            }
            "getRunningServices" => {
                let alive = self.mini_alive();
                let mut all = vec![];
                for (package, class) in self.mini_services().into_iter().take(most) {
                    let o = self.alloc_object(SERVICE)?;
                    self.local_roots.push(o);
                    let (c, process) = (self.make_component_name(&package, &class)?, self.alloc_string(&package));
                    self.set_obj_field(o, SERVICE, "service", COMPONENT, c);
                    self.set_obj_field(o, SERVICE, "process", STR, process);
                    self.set_obj_field(o, SERVICE, "started", "Z", 1);
                    let pid = alive.iter().find(|p| p.0 == package).map_or(0, |p| p.1);
                    for (field, v) in [("pid", pid), ("uid", pid + 9000), ("flags", 1)] { self.set_obj_field(o, SERVICE, field, "I", v); }
                    all.push(o);
                }
                self.mini_task_list(all)
            }
            "getRunningAppProcesses" => {
                let front = self.activity_stack.last().map(|r| r.package.clone());
                let open: Vec<String> = self.mini_open_tasks().into_iter().map(|t| t.package).collect();
                let mut all = vec![];
                for (package, pid) in self.mini_alive() {
                    let o = self.alloc_object(PROCESS)?;
                    self.local_roots.push(o);
                    let n = self.alloc_string(&package);
                    self.set_obj_field(o, PROCESS, "processName", STR, n);
                    let list = self.alloc_array("[Ljava/lang/String;", 1)?;
                    self.array_set_at(list, 0, u64::from(n))?;
                    self.set_obj_field(o, PROCESS, "pkgList", "[Ljava/lang/String;", list);
                    // IMPORTANCE_FOREGROUND, _SERVICE y _BACKGROUND.
                    let weight = if front.as_deref() == Some(&package) { 100 } else if open.contains(&package) { 400 } else { 300 };
                    for (field, v) in [("pid", pid), ("uid", pid + 9000), ("importance", weight)] { self.set_obj_field(o, PROCESS, field, "I", v); }
                    all.push(o);
                }
                self.mini_task_list(all)
            }
            "getProcessMemoryInfo" => {
                let n = self.array_len(a(1)).unwrap_or(0);
                let pids: Vec<u32> = (0..n).map(|i| self.array_get_at(a(1), i).unwrap_or(0) as u32).collect();
                let out = self.alloc_array("[Landroid/os/Debug$MemoryInfo;", n)?;
                self.local_roots.push(out);
                let alive = self.mini_alive();
                for (i, pid) in pids.into_iter().enumerate() {
                    let o = self.alloc_object(DEBUG)?;
                    self.array_set_at(out, i, u64::from(o))?;
                    let kb = alive.iter().find(|p| p.1 == pid).map_or(0, |p| self.mini_memory_of(&p.0) / 1024);
                    self.set_obj_field(o, DEBUG, "dalvikPss", "I", kb as u32);
                }
                Ok(Outcome::ReturnObject(out))
            }
            "getMemoryInfo" => {
                let free = match kernel("/proc/meminfo", "MemAvailable:") { 0 => kernel("/proc/meminfo", "MemFree:") + kernel("/proc/meminfo", "Cached:"), n => n };
                let limit = kernel("/proc/meminfo", "MemTotal:") / 16;
                for (field, v) in [("availMem", free), ("threshold", limit)] {
                    self.set_obj_field(a(1), MEMORY, field, "J", v as u32);
                    self.set_obj_field(a(1), MEMORY, &format!("{field}#hi"), "J", (v >> 32) as u32);
                }
                self.set_obj_field(a(1), MEMORY, "lowMemory", "Z", (free < limit) as u32);
                Ok(Outcome::ReturnVoid)
            }
            _ => {
                let package = self.string_value(a(1)).unwrap_or("").to_string();
                self.mini_stop(&package, name == "forceStopPackage" || name == "restartPackage");
                Ok(Outcome::ReturnVoid)
            }
        })();
        self.local_roots.truncate(roots);
        out
    }

    /// Lo que ocupa una app. Comparten proceso: lo que se puede contar de cada
    /// una son sus imágenes y vistas; lo común se reparte por igual.
    fn mini_memory_of(&self, package: &str) -> u64 {
        fn pixels(n: &gui::ViewNode) -> u64 { n.surface_image.as_ref().map_or(0, |i| i.pixels.len() as u64 * 4) + 512 + n.children.iter().map(pixels).sum::<u64>() }
        let views = |r: &ActivityStackRecord| r.content_view.as_ref().map_or(0, pixels);
        let front = self.activity_stack.last().is_some_and(|r| r.package == package);
        let own = self.activity_stack.iter().chain(&self.parked_tasks).filter(|r| r.package == package).map(views).sum::<u64>()
            + if front { self.content_view.as_ref().map_or(0, pixels) } else { 0 };
        own + kernel("/proc/self/status", "VmRSS:") / (self.package_runtimes.len().max(1) as u64 + 1)
    }

    /// Cierra una app: pantallas guardadas, servicios y, si se pide a fondo, sus avisos.
    fn mini_stop(&mut self, package: &str, whole: bool) {
        if self.activity_stack.iter().any(|r| r.package == package) { return; }
        self.drop_app(package);
        let keys: Vec<String> = self.services.running_services.keys().filter(|k| k.split_once('/').is_some_and(|(p, _)| p == package)).cloned().collect();
        for k in keys {
            let Some((service, _)) = self.services.running_services.remove(&k) else { continue };
            let _ = self.as_package(package, |vm| vm.call_instance(service, "onDestroy", "()V", &[service]));
        }
        if whole { self.notifications.retain(|n| n.package != package); }
        self.force_render = true;
        self.log_framework(format!("ActivityManager: {package} cerrada"));
    }
}
