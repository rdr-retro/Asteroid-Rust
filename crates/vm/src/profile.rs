//! Perfiles de API: la VM que gestiona las apps sabe en qué
//! generación de Android está, y el sistema puede cambiar de
//! perfil en tiempo real sin reiniciar.
//!
//! Objetivo de Raúl: soportar apps de todos los Android por
//! etapas. Hoy: Android 2 (Froyo/Gingerbread, API 10) completo
//! como hasta ahora y Android 3 (Honeycomb, API 13) como base
//! diferenciada. Cambiar a Android 3 añade su API (Fragment,
//! ActionBar, animación de propiedades...); volver a Android 2
//! restaura la identidad Froyo. Las clases ya registradas no se
//! borran al volver: una app Android 2 no las usa y quitarlas
//! rompería objetos vivos; lo que cambia es la identidad
//! (Build.VERSION, propiedades) y qué API nueva se ofrece.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiProfile {
    /// Android 2.3.3 Gingerbread, API 10 (tope de la etapa 2.x).
    Android2,
    /// Android 3.2 Honeycomb, API 13 (tope de la etapa 3.x).
    Android3,
}

impl ApiProfile {
    pub fn sdk_int(self) -> i32 {
        match self {
            ApiProfile::Android2 => 10,
            ApiProfile::Android3 => 13,
        }
    }
    pub fn release(self) -> &'static str {
        match self {
            ApiProfile::Android2 => "2.3.3",
            ApiProfile::Android3 => "3.2",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            ApiProfile::Android2 => "Android 2",
            ApiProfile::Android3 => "Android 3",
        }
    }
    pub fn parse(s: &str) -> Option<ApiProfile> {
        match s.trim().to_ascii_lowercase().as_str() {
            "2" | "android2" | "android-2" | "froyo" | "gingerbread" => {
                Some(ApiProfile::Android2)
            }
            "3" | "android3" | "android-3" | "honeycomb" => Some(ApiProfile::Android3),
            _ => None,
        }
    }
    pub fn other(self) -> ApiProfile {
        match self {
            ApiProfile::Android2 => ApiProfile::Android3,
            ApiProfile::Android3 => ApiProfile::Android2,
        }
    }
    /// API mínima que este perfil ofrece a las apps: una app con
    /// minSdk mayor que esto no debería instalarse en el perfil.
    pub fn supports_min_sdk(self, min_sdk: i32) -> bool {
        min_sdk <= self.sdk_int()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_distinct_and_parse() {
        assert_eq!(ApiProfile::Android2.sdk_int(), 10);
        assert_eq!(ApiProfile::Android3.sdk_int(), 13);
        assert_eq!(ApiProfile::parse("honeycomb"), Some(ApiProfile::Android3));
        assert_eq!(ApiProfile::parse("2"), Some(ApiProfile::Android2));
        assert_eq!(ApiProfile::parse("4"), None);
        assert!(ApiProfile::Android3.supports_min_sdk(11));
        assert!(!ApiProfile::Android2.supports_min_sdk(11));
        assert!(ApiProfile::Android2.supports_min_sdk(8));
    }
}
