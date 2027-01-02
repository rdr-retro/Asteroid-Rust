//! java.util.TimeZone, compartido por los perfiles clásico y moderno.
//! Los registros Dalvik y la API llevan milisegundos. La base TZif usa segundos.
use super::*;
use crate::localtime::{zone, zone_names, Zone};
use std::sync::Arc;

const ZONE: &str = "Ljava/util/TimeZone;";

/// Diferencia fija o ajuste de setRawOffset sobre las transiciones de la zona.
#[derive(PartialEq)]
struct Rules {
    zone: Option<Arc<Zone>>,
    shift_ms: i32,
}

impl Rules {
    fn at(&self, ms: i64) -> (i32, i32) {
        let (offset, summer) = self.zone.as_ref().map_or((0, 0), |z| z.at(ms.div_euclid(1000)));
        ((offset * 1000).wrapping_add(self.shift_ms), summer * 1000)
    }

    fn raw(&self, ms: i64) -> i32 {
        let (all, summer) = self.at(ms);
        all.wrapping_sub(summer)
    }

    fn savings(&self, now: i64) -> i32 {
        self.zone.as_ref().map_or(0, |z| z.saves(now.div_euclid(1000)) * 1000)
    }
}

/// Acepta GMT+2, GMT+0530 y GMT-03:30. Valida antes de convertir a minutos.
fn custom_id(id: &str) -> Option<String> {
    let tail = id.strip_prefix("GMT").or_else(|| id.strip_prefix("UTC"))?;
    let sign = match tail.as_bytes().first()? {
        b'+' => '+',
        b'-' => '-',
        _ => return None,
    };
    let body = &tail[1..];
    if !body.is_ascii() { return None; }
    let (h, m) = match body.split_once(':') {
        Some(parts) => parts,
        None if matches!(body.len(), 3 | 4) => body.split_at(body.len() - 2),
        None => (body, "00"),
    };
    if !(1..=2).contains(&h.len()) || m.len() != 2 || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m) = (h.parse::<u8>().ok()?, m.parse::<u8>().ok()?);
    (h < 24 && m < 60).then(|| format!("GMT{sign}{h:02}:{m:02}"))
}

/// Sin traducción disponible se muestra el desplazamiento GMT en forma numérica.
fn display_name(id: &str, language: &str, summer: bool, long: bool, offset: i32) -> String {
    let names = match (id, summer) {
        ("GMT" | "Etc/GMT", false) => Some(("GMT", "Greenwich Mean Time", "hora del meridiano de Greenwich")),
        ("UTC" | "Etc/UTC", false) => Some(("UTC", "Coordinated Universal Time", "tiempo universal coordinado")),
        ("Europe/Madrid" | "Europe/Paris" | "Europe/Berlin" | "Europe/Rome" | "Africa/Ceuta", false) =>
            Some(("CET", "Central European Standard Time", "hora estándar de Europa central")),
        ("Europe/Madrid" | "Europe/Paris" | "Europe/Berlin" | "Europe/Rome" | "Africa/Ceuta", true) =>
            Some(("CEST", "Central European Summer Time", "hora de verano de Europa central")),
        ("Europe/London", false) => Some(("GMT", "Greenwich Mean Time", "hora del meridiano de Greenwich")),
        ("Europe/London", true) => Some(("BST", "British Summer Time", "hora de verano británica")),
        ("Atlantic/Canary" | "Europe/Lisbon", false) => Some(("WET", "Western European Standard Time", "hora estándar de Europa occidental")),
        ("Atlantic/Canary" | "Europe/Lisbon", true) => Some(("WEST", "Western European Summer Time", "hora de verano de Europa occidental")),
        ("America/New_York", false) => Some(("EST", "Eastern Standard Time", "hora estándar oriental")),
        ("America/New_York", true) => Some(("EDT", "Eastern Daylight Time", "hora de verano oriental")),
        _ => None,
    };
    if let Some((short, en, es)) = names {
        if !long { return short.into(); }
        match language {
            "en" => return en.into(),
            "es" => return es.into(),
            _ => {}
        }
    }
    let minutes = offset.unsigned_abs() / 60_000;
    format!("GMT{}{:02}:{:02}", if offset < 0 { '-' } else { '+' }, minutes / 60, minutes % 60)
}

// getOffset(era, año, mes, día, día de semana, milisegundos de hora local estándar).
fn civil_utc(args: &[u32], raw: i32) -> Result<i64, VmError> {
    let [_, era, year, month, day, weekday, ms] = *args else {
        return Err(VmError::IllegalArgument("TimeZone.getOffset".into()));
    };
    let y = if era == 0 { 1 - year as i32 as i64 } else { year as i32 as i64 };
    if era > 1 || month > 11 || day == 0 || day > civil_days_in_month(y, month + 1)
        || !(1..=7).contains(&weekday) || ms >= 86_400_000
    {
        return Err(VmError::IllegalArgument("TimeZone.getOffset".into()));
    }
    let days = days_from_civil(y, month as i64 + 1, day as i64);
    Ok(days.saturating_mul(86_400_000).saturating_add(ms as i64 - raw as i64))
}

impl Vm {
    fn timezone_rules(&self, handle: u32) -> Option<Rules> {
        let ObjectKind::RustTimeZone { id, offset_min } = &self.object(handle)?.kind else { return None };
        let zone = zone(id);
        let base = if zone.is_none() { *offset_min * 60_000 } else { 0 };
        let delta = self.obj_field(handle, ZONE, "a2:rawDelta", "I") as i32;
        Some(Rules { zone, shift_ms: base.wrapping_add(delta) })
    }

    pub(super) fn timezone_offset(&self, handle: u32, millis: i64) -> Option<i32> {
        Some(self.timezone_rules(handle)?.at(millis).0)
    }

    pub(crate) fn native_timezone_fn(&mut self, args: &[u32], name: &str, pc: usize) -> Result<Outcome, VmError> {
        let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let recv = args.first().copied().unwrap_or(0);
        match name {
            "getDefault" => return Ok(Outcome::ReturnObject(self.new_timezone(crate::localtime::zone_id(), default_offset()))),
            "getAvailableIDs" => {
                let names = zone_names(args.first().map(|n| *n as i32));
                return self.alloc_string_array(&names, pc).map(Outcome::ReturnObject);
            }
            "getTimeZone" => {
                let id = self.receiver_string(recv, pc)?;
                let (id, min) = if let Some(fixed) = custom_id(&id) {
                    let min = tz_parse_offset(&fixed);
                    (fixed, min)
                } else if let Some(z) = zone(&id) {
                    (id, z.at(now().div_euclid(1000)).0 / 60)
                } else if id == "UTC" {
                    (id, 0)
                } else {
                    ("GMT".into(), 0)
                };
                return Ok(Outcome::ReturnObject(self.new_timezone(&id, min)));
            }
            _ => {}
        }
        let arg = || args.get(1).copied().unwrap_or(0);
        let rules = self.timezone_rules(recv).ok_or(VmError::NullPointer { pc })?;
        match name {
            "getID" | "toString" => {
                let (id, _) = self.tz_state(recv).unwrap();
                Ok(Outcome::ReturnObject(self.alloc_string(&id)))
            }
            "getOffset" => {
                let ms = if args.len() == 3 { wide_arg(args, 1) } else { civil_utc(args, rules.raw(now()))? };
                Ok(Outcome::ReturnInt(rules.at(ms).0))
            }
            "getRawOffset" => Ok(Outcome::ReturnInt(rules.raw(now()))),
            "setRawOffset" => {
                let raw = arg() as i32;
                // Una zona fija se almacena en minutos. Para una zona con nombre
                // se desplaza la regla sin perder los cambios de hora.
                let delta = if rules.zone.is_none() {
                    raw % 60_000
                } else {
                    raw.wrapping_sub(rules.raw(now())).wrapping_add(rules.shift_ms)
                };
                self.set_obj_field(recv, ZONE, "a2:rawDelta", "I", delta as u32);
                if let ObjectKind::RustTimeZone { offset_min, .. } = &mut self.heap[recv as usize - 1].kind {
                    *offset_min = raw / 60_000;
                }
                Ok(Outcome::ReturnVoid)
            }
            "inDaylightTime" => {
                let ms = self.date_of(arg(), pc)?;
                Ok(Outcome::ReturnInt((rules.at(ms).1 != 0) as i32))
            }
            "useDaylightTime" | "observesDaylightTime" => Ok(Outcome::ReturnInt((rules.savings(now()) != 0) as i32)),
            "getDSTSavings" => Ok(Outcome::ReturnInt(rules.savings(now()))),
            "hasSameRules" => Ok(Outcome::ReturnInt(self.timezone_rules(arg()).is_some_and(|other| other == rules) as i32)),
            "getDisplayName" => {
                let (daylight, style, locale) = match args {
                    [_] => (false, 1, self.default_locale),
                    [_, locale] => (false, 1, *locale),
                    [_, dst, style] => (*dst != 0, *style, self.default_locale),
                    [_, dst, style, locale] => (*dst != 0, *style, *locale),
                    _ => return Err(VmError::IllegalArgument("TimeZone.getDisplayName".into())),
                };
                if style > 1 { return Err(VmError::IllegalArgument("TimeZone style".into())); }
                if matches!(args.len(), 2 | 4) && locale == 0 { return Err(VmError::NullPointer { pc }); }
                let lang = self.locale_parts(locale).map_or_else(|| "en".into(), |p| p.0);
                let (id, _) = self.tz_state(recv).unwrap();
                let t = now();
                let extra = if daylight { rules.savings(t) } else { 0 };
                let text = display_name(&id, &lang, extra != 0, style == 1, rules.raw(t).wrapping_add(extra));
                Ok(Outcome::ReturnObject(self.alloc_string(&text)))
            }
            _ => Err(VmError::NoSuchMethod(format!("TimeZone.{name}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asteroid_dex::DexFile;

    fn object(outcome: Outcome) -> u32 {
        match outcome {
            Outcome::ReturnObject(h) if h != 0 => h,
            other => panic!("Se esperaba un objeto: {other:?}"),
        }
    }

    fn get_zone(vm: &mut Vm, id: &str) -> u32 {
        let id = vm.alloc_string(id);
        object(vm.call_static_sig(ZONE, "getTimeZone", "(Ljava/lang/String;)Ljava/util/TimeZone;", &[id]).unwrap())
    }

    fn offset(vm: &mut Vm, handle: u32, ms: i64) -> i32 {
        let args = [handle, ms as u32, (ms >> 32) as u32];
        match vm.call_instance(handle, "getOffset", "(J)I", &args).unwrap() {
            Outcome::ReturnInt(n) => n,
            other => panic!("Se esperaba una diferencia: {other:?}"),
        }
    }

    #[test]
    fn cambios_de_hora_a_precision_de_milisegundos() {
        let mut vm = Vm::new(DexFile::empty());
        let madrid = get_zone(&mut vm, "Europe/Madrid");
        let date = vm.alloc_object("Ljava/util/Date;").unwrap();
        // 29 de marzo y 25 de octubre de 2026 a las 01:00 UTC.
        for (ms, summer) in [
            (1_774_745_999_999i64, false), (1_774_746_000_000, true),
            (1_792_889_999_999, true), (1_792_890_000_000, false),
        ] {
            vm.call_instance(date, "<init>", "(J)V", &[date, ms as u32, (ms >> 32) as u32]).unwrap();
            assert_eq!(offset(&mut vm, madrid, ms), if summer { 7_200_000 } else { 3_600_000 });
            assert_eq!(vm.call_instance(madrid, "inDaylightTime", "(Ljava/util/Date;)Z", &[madrid, date]).unwrap(),
                Outcome::ReturnInt(summer as i32));
        }
        assert!(matches!(vm.call_instance(madrid, "inDaylightTime", "(Ljava/util/Date;)Z", &[madrid, 0]),
            Err(VmError::NullPointer { .. })));
        assert_eq!(vm.call_instance(madrid, "getRawOffset", "()I", &[madrid]).unwrap(), Outcome::ReturnInt(3_600_000));
        assert_eq!(vm.call_instance(madrid, "getDSTSavings", "()I", &[madrid]).unwrap(), Outcome::ReturnInt(3_600_000));
        assert_eq!(vm.call_instance(madrid, "useDaylightTime", "()Z", &[madrid]).unwrap(), Outcome::ReturnInt(1));
    }

    #[test]
    fn zonas_fijas_y_nombres() {
        let mut vm = Vm::new(DexFile::empty());
        for (input, id, ms) in [
            ("GMT+02:00", "GMT+02:00", 7_200_000),
            ("GMT-0330", "GMT-03:30", -12_600_000),
            ("GMT+5:45", "GMT+05:45", 20_700_000),
            ("GMT+12:60", "GMT", 0), ("GMT+24", "GMT", 0), ("Sin/Zona", "GMT", 0),
        ] {
            let zone = get_zone(&mut vm, input);
            assert_eq!(offset(&mut vm, zone, -1), ms);
            let name = object(vm.call_instance(zone, "getID", "()Ljava/lang/String;", &[zone]).unwrap());
            assert_eq!(vm.string_value(name), Some(id));
            if ms != 0 {
                let display = object(vm.call_instance(zone, "getDisplayName", "()Ljava/lang/String;", &[zone]).unwrap());
                assert_eq!(vm.string_value(display), Some(id));
            }
        }
        let madrid = get_zone(&mut vm, "Europe/Madrid");
        let short = object(vm.call_instance(madrid, "getDisplayName", "(ZI)Ljava/lang/String;", &[madrid, 1, 0]).unwrap());
        assert_eq!(vm.string_value(short), Some("CEST"));
        assert!(matches!(vm.call_instance(madrid, "getDisplayName", "(ZI)Ljava/lang/String;", &[madrid, 0, 2]),
            Err(VmError::IllegalArgument(_))));
        let es = vm.alloc_string("es");
        let loc = vm.alloc_object("Ljava/util/Locale;").unwrap();
        vm.call_instance(loc, "<init>", "(Ljava/lang/String;)V", &[loc, es]).unwrap();
        let name = object(vm.call_instance(madrid, "getDisplayName", "(ZILjava/util/Locale;)Ljava/lang/String;", &[madrid, 1, 1, loc]).unwrap());
        assert_eq!(vm.string_value(name), Some("hora de verano de Europa central"));
    }

    #[test]
    fn fecha_civil_y_cambio_individual_de_base() {
        let mut vm = Vm::new(DexFile::empty());
        let a = get_zone(&mut vm, "Europe/Madrid");
        let b = get_zone(&mut vm, "Europe/Madrid");
        assert_eq!(vm.call_instance(a, "getOffset", "(IIIIII)I", &[a, 1, 2026, 6, 1, 4, 0]).unwrap(),
            Outcome::ReturnInt(7_200_000));
        assert!(matches!(vm.call_instance(a, "getOffset", "(IIIIII)I", &[a, 1, 2026, 1, 29, 1, 0]),
            Err(VmError::IllegalArgument(_))));
        vm.call_instance(a, "setRawOffset", "(I)V", &[a, 0]).unwrap();
        assert_eq!(offset(&mut vm, a, 1_774_746_000_000), 3_600_000);
        assert_eq!(offset(&mut vm, b, 1_774_746_000_000), 7_200_000);
        assert_eq!(vm.call_instance(a, "hasSameRules", "(Ljava/util/TimeZone;)Z", &[a, b]).unwrap(), Outcome::ReturnInt(0));
        let ids = object(vm.call_static_sig(ZONE, "getAvailableIDs", "(I)[Ljava/lang/String;", &[3_600_000]).unwrap());
        assert!((0..vm.array_len(ids).unwrap()).any(|i| {
            let h = vm.array_get_at(ids, i).unwrap() as u32;
            vm.string_value(h) == Some("Europe/Madrid")
        }));
    }

    #[test]
    fn perfil_moderno_conserva_las_reglas_comunes() {
        let _turn = crate::profile_turn();
        let mut vm = Vm::new(DexFile::empty());
        vm.switch_api_profile(ApiProfile::Android17);
        let zone = get_zone(&mut vm, "America/New_York");
        assert_eq!(offset(&mut vm, zone, 1_768_435_200_000), -18_000_000);
        assert_eq!(offset(&mut vm, zone, 1_784_073_600_000), -14_400_000);
        assert_eq!(vm.call_instance(zone, "observesDaylightTime", "()Z", &[zone]).unwrap(), Outcome::ReturnInt(1));
    }
}
