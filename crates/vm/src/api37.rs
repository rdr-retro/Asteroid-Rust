//! Jerarquía pública de tipos de Android 17 (API 37): superclase,
//! interfaces y constantes enum. Solo son hechos de la API; el
//! comportamiento lo implementa la VM. Se regenera con tools/api_types.py.
use std::collections::HashMap;
use std::sync::OnceLock;

pub(crate) struct ApiType {
    pub superclass: &'static str,
    pub interfaces: Vec<&'static str>,
    pub enums: Vec<&'static str>,
}

/// Tipo del framework por nombre interno o descriptor.
pub(crate) fn api_type(desc: &str) -> Option<&'static ApiType> {
    static TABLE: OnceLock<HashMap<&'static str, ApiType>> = OnceLock::new();
    let name = desc.strip_prefix('L').and_then(|d| d.strip_suffix(';')).unwrap_or(desc);
    TABLE
        .get_or_init(|| {
            include_str!("api37_types.txt")
                .lines()
                .filter_map(|line| {
                    let mut it = line.split(' ');
                    let name = it.next()?;
                    let superclass = match it.next()? { "-" => "java/lang/Object", s => s };
                    let (mut interfaces, mut enums) = (Vec::new(), Vec::new());
                    for w in it {
                        match w.strip_prefix('=') {
                            Some(list) => enums = list.split(',').collect(),
                            None => interfaces.push(w),
                        }
                    }
                    Some((name, ApiType { superclass, interfaces, enums }))
                })
                .collect()
        })
        .get(name)
}
