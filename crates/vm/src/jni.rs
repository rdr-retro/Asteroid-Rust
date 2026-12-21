//! JNI in Rust (HLE): app `native` methods are answered by Rust code,
//! never by running the ARM .so the APK ships. A library "loads" when
//! the port has a Rust implementation for it; its native methods then
//! resolve through `jni_hle`.
//!
//! Android semantics are kept for everything else: loading an unknown
//! library throws UnsatisfiedLinkError, and so does calling a native
//! method without implementation ("No implementation found for ...").
//! Apps that fall back to Java code on that error keep working.
//!
//! `A2_JNI_LENIENT=1` (exploration only) accepts every library and
//! answers unimplemented natives with the type's default value, logging
//! each one once, to map what an app needs.

use super::*;
use std::collections::HashSet;
use std::sync::Mutex;

static LOGGED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn log_once(key: &str) -> bool {
    let mut g = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashSet::new).insert(key.to_string())
}

pub(crate) fn lenient() -> bool {
    std::env::var("A2_JNI_LENIENT").map(|v| v != "0").unwrap_or(false)
}

/// Libraries with a Rust implementation of their JNI surface.
/// "Loading" one of them succeeds; the natives it registers resolve in
/// `jni_hle`.
const HLE_LIBRARIES: &[&str] = &[];

/// Library name from `System.loadLibrary` ("foo") or a path given to
/// `System.load` ("/data/app/x/lib/arm64/libfoo.so").
pub(crate) fn library_name(arg: &str) -> String {
    let file = arg.rsplit('/').next().unwrap_or(arg);
    let file = file.strip_suffix(".so").unwrap_or(file);
    file.strip_prefix("lib").filter(|_| arg.contains('/') || arg.ends_with(".so")).unwrap_or(file).to_string()
}

fn nm(name: &str, sig: &str) -> MethodInfo {
    MethodInfo {
        name: name.to_string(),
        access_flags: 0x0009,
        signature: sig.to_string(),
        kind: MethodKind::Native(NativeFn::AndroidFrameworkFn),
    }
}

impl Vm {
    pub(crate) fn register_jni(&mut self) {
        if let Some(c) = self.classes.get_mut("Ljava/lang/System;") {
            for m in [nm("load", "(Ljava/lang/String;)V"), nm("mapLibraryName", "(Ljava/lang/String;)Ljava/lang/String;")] {
                c.methods.retain(|e| !(e.name == m.name && e.signature == m.signature));
                c.methods.push(m);
            }
        }
        if let Some(c) = self.classes.get_mut("Ljava/lang/Runtime;") {
            for m in [nm("load", "(Ljava/lang/String;)V"), nm("loadLibrary", "(Ljava/lang/String;)V")] {
                let m = MethodInfo { access_flags: 0x0001, ..m };
                c.methods.retain(|e| !(e.name == m.name && e.signature == m.signature));
                c.methods.push(m);
            }
        }
    }

    pub(crate) fn jni_dispatch(&mut self, declaring: &str, name: &str, args: &[u32]) -> Option<Result<Outcome, VmError>> {
        let arg_at = match declaring {
            "Ljava/lang/System;" => 0,
            "Ljava/lang/Runtime;" => 1,
            _ => return None,
        };
        if !matches!(name, "load" | "loadLibrary" | "mapLibraryName") {
            return None;
        }
        let h = args.get(arg_at).copied().unwrap_or(0);
        let Some(s) = self.string_value(h).map(str::to_string) else {
            return Some(Err(VmError::NullPointer { pc: 0 }));
        };
        Some(if name == "mapLibraryName" {
            Ok(Outcome::ReturnObject(self.alloc_string(&format!("lib{s}.so"))))
        } else {
            self.jni_load_library(&s)
        })
    }

    /// `System.loadLibrary` / `System.load` / `Runtime.load*`.
    pub(crate) fn jni_load_library(&mut self, arg: &str) -> Result<Outcome, VmError> {
        let name = library_name(arg);
        if HLE_LIBRARIES.contains(&name.as_str()) {
            self.log_framework(format!("JNI: lib{name}.so cargada (implementación Rust)"));
            return Ok(Outcome::ReturnVoid);
        }
        if lenient() {
            if log_once(&format!("lib:{name}")) {
                self.log_framework(format!("JNI (A2_JNI_LENIENT): lib{name}.so aceptada sin implementación"));
            }
            return Ok(Outcome::ReturnVoid);
        }
        let message = format!("dlopen failed: library \"lib{name}.so\" not found (JNI de Rust no disponible)");
        self.log_framework(format!("JNI no disponible para la biblioteca {name}"));
        Err(VmError::UnsatisfiedLink(message))
    }

    /// A `native` method declared in the app's DEX.
    pub(crate) fn jni_call(&mut self, class: &str, name: &str, sig: &str, args: &[u32]) -> Result<Outcome, VmError> {
        if let Some(r) = self.jni_hle(class, name, sig, args) {
            return r;
        }
        let key = format!("{class}->{name}{sig}");
        if lenient() {
            if log_once(&key) {
                self.log_framework(format!("JNI (A2_JNI_LENIENT): sin implementar {key}, valor por defecto"));
            }
            return Ok(default_return(sig));
        }
        Err(VmError::UnsatisfiedLink(format!("No implementation found for {key}")))
    }

    /// Rust implementations of app natives, by class/name/signature.
    fn jni_hle(&mut self, class: &str, name: &str, sig: &str, _args: &[u32]) -> Option<Result<Outcome, VmError>> {
        let _ = (class, name, sig);
        None
    }
}

/// Default value of a method's return type (0 / null / false / void).
pub(crate) fn default_return(sig: &str) -> Outcome {
    match sig.rsplit(')').next().unwrap_or("V") {
        "V" => Outcome::ReturnVoid,
        "J" | "D" => Outcome::ReturnWide(0),
        r if r.starts_with('L') || r.starts_with('[') => Outcome::ReturnObject(0),
        _ => Outcome::ReturnInt(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(library_name("superpack"), "superpack");
        assert_eq!(library_name("/data/app/p/lib/arm64/libfoo.so"), "foo");
        assert_eq!(library_name("libbar.so"), "bar");
        assert_eq!(library_name("library"), "library");
    }

    #[test]
    fn defaults() {
        assert!(matches!(default_return("()V"), Outcome::ReturnVoid));
        assert!(matches!(default_return("(I)J"), Outcome::ReturnWide(0)));
        assert!(matches!(default_return("()Ljava/lang/String;"), Outcome::ReturnObject(0)));
        assert!(matches!(default_return("([B)Z"), Outcome::ReturnInt(0)));
    }
}
