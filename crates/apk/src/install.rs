//! Host half of ASTEROID package installation: registers APKs in a
//! VM and backs `PackageManager.installPackage` with a persistent
//! per-session app directory (`<data-dir>/app/<package>.apk`).

use crate::layout::ApkResources;
use crate::Apk;
use android2_vm::{ApkSummary, InstalledPackage, PackageActivity, PackageHost, Vm};
use std::path::{Path, PathBuf};

/// Application label, resolving `@0x…` resource references.
pub fn apk_label(apk: &Apk) -> String {
    apk.manifest
        .application_label
        .clone()
        .and_then(|label| {
            label
                .strip_prefix("@0x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .and_then(|id| apk.resolve_string(id))
                .or(Some(label))
        })
        .unwrap_or_else(|| apk.manifest.package.clone())
}

fn components(apk: &Apk, list: &[crate::ActivityInfo]) -> Vec<PackageActivity> {
    list.iter()
        .map(|a| PackageActivity {
            descriptor: format!("L{};", apk.manifest.qualified(a).replace('.', "/")),
            actions: a.intent_actions.clone(),
            categories: a.intent_categories.clone(),
            mime_types: a.intent_mime_types.clone(),
        })
        .collect()
}

/// Register `apk` as an installed package with its runtime (DEX,
/// Application, activities, services, resources) so it can be listed
/// and started from other packages.
pub fn register_apk(vm: &mut Vm, apk: &Apk) {
    vm.install_package_with_display_icon(InstalledPackage {
        package: apk.manifest.package.clone(),
        label: apk_label(apk),
        icon: apk.icon_image_for_density(vm.density()),
        launcher_activity: apk.manifest.launcher_activity().map(|a| apk.manifest.qualified(a)),
        home_activity: apk.manifest.home_activity().map(|a| apk.manifest.qualified(a)),
        widget_providers: apk.widget_providers(),
        min_sdk: apk.manifest.min_sdk,
        target_sdk: apk.manifest.target_sdk,
    });
    let app_descriptor = apk
        .manifest
        .qualified_application()
        .map(|q| format!("L{};", q.replace('.', "/")))
        .unwrap_or_else(|| "Landroid/app/Application;".to_string());
    for extra in &apk.extra_dexes {
        vm.load_dex(extra.clone());
    }
    vm.register_package_runtime_services(
        &apk.manifest.package,
        Some(apk.dex.clone()),
        &app_descriptor,
        components(apk, &apk.manifest.activities),
        components(apk, &apk.manifest.services),
        Some(Box::new(ApkResources::from_apk(apk))),
    );
}

/// Persistent installer: APKs live in `app_dir`, one per package.
pub struct HostPackageInstaller {
    pub app_dir: PathBuf,
}

impl HostPackageInstaller {
    pub fn new(app_dir: PathBuf) -> Self {
        HostPackageInstaller { app_dir }
    }

    /// APKs installed in earlier sessions, sorted by file name.
    pub fn installed_apks(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(&self.app_dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "apk"))
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }

    fn safe_name(package: &str) -> Option<String> {
        let ok = !package.is_empty()
            && package.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            && !package.starts_with('.');
        ok.then(|| format!("{package}.apk"))
    }
}

impl PackageHost for HostPackageInstaller {
    fn inspect(&mut self, host_path: &Path) -> Result<ApkSummary, String> {
        let apk = Apk::open_path(host_path).map_err(|e| format!("{e}"))?;
        let label_res = apk
            .manifest
            .application_label
            .as_deref()
            .and_then(|l| l.strip_prefix("@0x"))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok());
        let icon_res = apk
            .manifest
            .application_icon
            .or_else(|| apk.manifest.launcher_activity().and_then(|a| a.icon));
        Ok(ApkSummary {
            package: apk.manifest.package.clone(),
            label: apk_label(&apk),
            version_code: apk.manifest.version_code.unwrap_or(0),
            version_name: apk.manifest.version_name.clone(),
            permissions: apk.manifest.permissions.clone(),
            label_res,
            icon_res,
            icon: apk.icon_image(),
            min_sdk: apk.manifest.min_sdk,
            target_sdk: apk.manifest.target_sdk,
        })
    }

    fn install(&mut self, vm: &mut Vm, host_path: &Path) -> Result<String, String> {
        let data = std::fs::read(host_path).map_err(|e| format!("{}: {e}", host_path.display()))?;
        // Fully parse (DEX included) before touching the app dir, so
        // a broken archive never replaces a working installation.
        let apk = Apk::open(&data).map_err(|e| format!("{e}"))?;
        let package = apk.manifest.package.clone();
        let name = Self::safe_name(&package).ok_or_else(|| format!("nombre de paquete no válido: {package}"))?;
        std::fs::create_dir_all(&self.app_dir).map_err(|e| e.to_string())?;
        let dest = self.app_dir.join(&name);
        // Atomic replace: write aside, then rename over the old APK.
        let tmp = self.app_dir.join(format!(".{name}.tmp"));
        std::fs::write(&tmp, &data).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })?;
        register_apk(vm, &apk);
        Ok(package)
    }

    fn uninstall(&mut self, vm: &mut Vm, package: &str) -> Result<(), String> {
        let name = Self::safe_name(package).ok_or("nombre de paquete no válido")?;
        let path = self.app_dir.join(name);
        if !path.exists() {
            // System apps of the session (--install) are not removable.
            return Err(format!("{package} no es una app instalada por el usuario"));
        }
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        vm.remove_package(package);
        Ok(())
    }
}
