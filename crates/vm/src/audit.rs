//! Consulta de enlaces para apk-audit. No invoca código de la aplicación.
//! La VM que se consulta solo contiene el sistema, antes del registro
//! automático de firmas solicitado por cada APK.
use crate::{
    object::{MethodKind, NativeFn},
    ApiProfile, Vm,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    Registered,
    SystemDex,
    DefaultValue,
    AutomaticCandidate,
    ReceiverRequired,
    Abstract,
    SignatureMismatch,
    MissingClass,
    MissingMethod,
    MissingField,
}

/// En el perfil moderno el registro de la VM descarta las clases que
/// algunas aplicaciones empaquetan como sustitutas de las API del sistema.
pub fn system_type(profile: ApiProfile, class: &str) -> bool {
    profile == ApiProfile::Android17
        && (class.starts_with("Landroid/") || class.starts_with("Ljava/"))
        && crate::api37::api_type(class).is_some()
}

impl Vm {
    pub fn audit_method(&self, class: &str, name: &str, sig: &str, interface: bool) -> Binding {
        use Binding::*;
        let found = self
            .find_method_declaring_uncached(class, name, sig)
            .or_else(|| self.mini_borrowed(class, name, sig));
        let Some((owner, m)) = found else {
            if interface
                && (self.classes.contains_key(class)
                    || (self.api_profile == ApiProfile::Android17
                        && crate::api37::api_type(class).is_some()))
            {
                return ReceiverRequired;
            }
            if self.api_profile == ApiProfile::Android17 && self.auto_framework_owner(class) {
                return AutomaticCandidate;
            }
            return if !self.classes.contains_key(class) {
                MissingClass
            } else {
                MissingMethod
            };
        };
        // El resolutor permite retornos covariantes. Una coincidencia de
        // parámetros o un constructor heredado merecen revisión separada.
        if m.signature != sig || (name == "<init>" && owner != class) {
            return SignatureMismatch;
        }
        if self
            .modern_auto_methods
            .contains(&(owner, m.name, m.signature))
        {
            return if interface {
                ReceiverRequired
            } else {
                AutomaticCandidate
            };
        }
        match m.kind {
            MethodKind::Native(NativeFn::MiniDefault) => DefaultValue,
            MethodKind::Abstract if interface => ReceiverRequired,
            MethodKind::Abstract => Abstract,
            MethodKind::Native(_) => Registered,
            MethodKind::Code { .. } => SystemDex,
        }
    }

    /// Solo comprueba la declaración y los valores estáticos registrados.
    /// Los campos sintéticos o escritos dinámicamente requieren otra prueba.
    pub fn audit_field(&self, class: &str, name: &str, ty: &str, is_static: bool) -> Binding {
        use Binding::*;
        if is_static {
            let owner = self.resolve_static_field_class(class, name, ty);
            let key = (owner, name.to_owned(), ty.to_owned());
            if self.statics.contains_key(&key)
                || self.statics_wide.contains_key(&key)
                || self.classes.get(&key.0).is_some_and(|c| {
                    c.static_fields
                        .iter()
                        .any(|f| f.name == name && f.type_desc == ty)
                })
            {
                return Registered;
            }
        } else {
            let mut cur = Some(class);
            while let Some(c) = cur.and_then(|s| self.classes.get(s)) {
                if c.instance_fields
                    .iter()
                    .any(|f| f.name == name && f.type_desc == ty)
                {
                    return Registered;
                }
                cur = c.superclass.as_deref();
            }
        }
        if self.api_profile == ApiProfile::Android17 && self.auto_framework_owner(class) {
            AutomaticCandidate
        } else if !self.classes.contains_key(class) {
            MissingClass
        } else {
            MissingField
        }
    }
}
