//! Hora local. La VM cuenta en UTC; los relojes que se ven, `Calendar` y
//! `TimeZone` por defecto le suman la diferencia de la zona del sistema.
//! Apagado (UTC) hasta que el programa llama a [`use_local_time`].

use std::sync::OnceLock;

static ZONE: OnceLock<String> = OnceLock::new();

/// Zonas con su regla POSIX, para sistemas sin base de datos de zonas.
const RULES: &[(&str, &str)] = &[
    ("Europe/Madrid", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Africa/Ceuta", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Atlantic/Canary", "WET0WEST,M3.5.0/1,M10.5.0"),
    ("Europe/Lisbon", "WET0WEST,M3.5.0/1,M10.5.0"),
    ("Europe/London", "GMT0BST,M3.5.0/1,M10.5.0"),
    ("Europe/Paris", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Europe/Berlin", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Europe/Rome", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("America/New_York", "EST5EDT,M3.2.0,M11.1.0"),
    ("America/Mexico_City", "CST6"),
    ("America/Bogota", "<-05>5"),
    ("America/Lima", "<-05>5"),
    ("America/Caracas", "<-04>4"),
    ("America/Argentina/Buenos_Aires", "<-03>3"),
    ("America/Sao_Paulo", "<-03>3"),
];

/// Activa la hora local. Con `zone`, usa la regla de esa zona (`false` si
/// no se conoce); sin ella, la zona del sistema anfitrión. Hay que llamarla
/// al arrancar, antes de crear hilos (cambia la variable `TZ`).
pub fn use_local_time(zone: Option<&str>) -> bool {
    unsafe extern "C" {
        fn tzset();
    }
    let name = match zone {
        Some(z) => {
            let Some((_, rule)) = RULES.iter().find(|(n, _)| *n == z) else { return false };
            unsafe { std::env::set_var("TZ", rule) };
            z.to_string()
        }
        None => std::fs::read_link("/etc/localtime")
            .ok()
            .and_then(|p| Some(p.to_str()?.split_once("zoneinfo/")?.1.to_string()))
            .unwrap_or_else(|| "GMT".into()),
    };
    unsafe { tzset() };
    ZONE.set(name).is_ok()
}

/// Identificador de la zona por defecto (`TimeZone.getDefault().getID()`).
pub(crate) fn zone_id() -> &'static str {
    ZONE.get().map_or("GMT", |z| z.as_str())
}

/// Minutos que hay que sumar a UTC en ese instante (segundos Unix).
pub(crate) fn offset_min(utc: i64) -> i32 {
    if ZONE.get().is_none() {
        return 0;
    }
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let t = utc as libc::time_t;
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() { 0 } else { (tm.tm_gmtoff / 60) as i32 }
}

/// Segundos Unix desplazados a la hora local, para sacar hora y fecha.
pub(crate) fn local_secs(utc: u64) -> u64 {
    utc.saturating_add_signed(offset_min(utc as i64) as i64 * 60)
}
