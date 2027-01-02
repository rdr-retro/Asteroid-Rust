//! Ajustes → Wi-Fi del Galaxy Mini sobre la tarjeta de verdad
//! (`crate::wifi`): `WifiManager` de Android 2.2 y sus avisos. Los objetos
//! (`WifiInfo`, `ScanResult`, `WifiConfiguration`) son los del teléfono.
use super::*;
use crate::wifi::{Command, Link};

const MANAGER: &str = "Landroid/net/wifi/WifiManager;";
const INFO: &str = "Landroid/net/wifi/WifiInfo;";
const SCAN: &str = "Landroid/net/wifi/ScanResult;";
const CONFIG: &str = "Landroid/net/wifi/WifiConfiguration;";
const SUPPLICANT: &str = "Landroid/net/wifi/SupplicantState;";
const DETAILED: &str = "Landroid/net/NetworkInfo$DetailedState;";
const NETWORK: &str = "Landroid/net/NetworkInfo;";
const INTENT: &str = "Landroid/content/Intent;";
const STR: &str = "Ljava/lang/String;";

/// Clases del motor que aquí deja paso a las del teléfono: sus listas de
/// estados tienen que ser las completas.
pub(crate) const REAL: [&str; 4] = [INFO, SUPPLICANT, DETAILED, CONFIG];

pub(crate) const METHODS: [(&str, &str, &str, u32); 26] = [
    (MANAGER, "getConnectionInfo", "()Landroid/net/wifi/WifiInfo;", 1), (MANAGER, "isWifiEnabled", "()Z", 1), (MANAGER, "getWifiState", "()I", 1),
    (MANAGER, "setWifiEnabled", "(Z)Z", 1), (MANAGER, "startScan", "()Z", 1), (MANAGER, "startScanActive", "()Z", 1),
    (MANAGER, "getScanResults", "()Ljava/util/List;", 1), (MANAGER, "getConfiguredNetworks", "()Ljava/util/List;", 1),
    (MANAGER, "addNetwork", "(Landroid/net/wifi/WifiConfiguration;)I", 1), (MANAGER, "updateNetwork", "(Landroid/net/wifi/WifiConfiguration;)I", 1),
    (MANAGER, "enableNetwork", "(IZ)Z", 1), (MANAGER, "disableNetwork", "(I)Z", 1), (MANAGER, "removeNetwork", "(I)Z", 1), (MANAGER, "saveConfiguration", "()Z", 1),
    (MANAGER, "reconnect", "()Z", 1), (MANAGER, "reassociate", "()Z", 1), (MANAGER, "disconnect", "()Z", 1), (MANAGER, "pingSupplicant", "()Z", 1),
    (MANAGER, "calculateSignalLevel", "(II)I", 9), (MANAGER, "compareSignalLevel", "(II)I", 9),
    (MANAGER, "getWifiApState", "()I", 1), (MANAGER, "getWifiApConfiguration", "()Landroid/net/wifi/WifiConfiguration;", 1),
    (MANAGER, "setWifiApEnabled", "(Landroid/net/wifi/WifiConfiguration;Z)Z", 1), (MANAGER, "getNumAllowedChannels", "()I", 1),
    (MANAGER, "setNumAllowedChannels", "(IZ)Z", 1), (NETWORK, "getDetailedState", "()Landroid/net/NetworkInfo$DetailedState;", 1),
];

/// Lo último que se contó a las apps.
#[derive(Clone, PartialEq)]
pub(crate) struct Told { link: Link, networks: Vec<(String, i32, bool)> }

fn now() -> Told {
    let s = crate::wifi::state();
    Told { link: s.link, networks: s.networks.iter().map(|n| (n.ssid.clone(), n.signal / 8, n.saved)).collect() }
}

impl Vm {
    /// Un valor de una lista de estados de Java.
    fn wifi_enum(&mut self, class: &str, name: &str) -> Result<u32, VmError> {
        let text = self.alloc_string(name);
        Ok(match self.call_static_sig(class, "valueOf", &format!("({STR}){class}"), &[text])? { Outcome::ReturnObject(h) => h, _ => 0 })
    }

    fn wifi_supplicant(&mut self) -> Result<u32, VmError> {
        let name = match crate::wifi::state().link {
            Link::Off => "INTERFACE_DISABLED",
            Link::Idle | Link::WrongPassword(_) => "DISCONNECTED",
            Link::Connecting(_) => "ASSOCIATING",
            Link::Up { .. } => "COMPLETED",
        };
        // Android 2.2 no tiene INTERFACE_DISABLED.
        self.wifi_enum(SUPPLICANT, if name == "INTERFACE_DISABLED" { "DISCONNECTED" } else { name })
    }

    fn wifi_put(&mut self, h: u32, class: &str, field: &str, text: &str) {
        let t = self.alloc_string(text);
        self.set_obj_field(h, class, field, STR, t);
    }

    fn wifi_info(&mut self) -> Result<u32, VmError> {
        let h = self.alloc_object(INFO)?;
        self.local_roots.push(h);
        let r = self.wifi_fill(h);
        self.local_roots.pop();
        r.map(|_| h)
    }

    fn wifi_fill(&mut self, h: u32) -> Result<(), VmError> {
        self.call_instance(h, "<init>", "()V", &[h])?;
        let state = self.wifi_supplicant()?;
        self.set_obj_field(h, INFO, "mSupplicantState", SUPPLICANT, state);
        let (ssid, address, signal) = match crate::wifi::state().link {
            Link::Up { ssid, address, signal } => (ssid, i32::from_le_bytes(address), signal),
            Link::Connecting(ssid) | Link::WrongPassword(ssid) => (ssid, 0, -200),
            _ => return Ok(()),
        };
        self.wifi_put(h, INFO, "mSSID", &ssid);
        self.set_obj_field(h, INFO, "mNetworkId", "I", crate::wifi17::number(&ssid) as u32);
        self.set_obj_field(h, INFO, "mIpAddress", "I", address as u32);
        self.set_obj_field(h, INFO, "mRssi", "I", signal as u32);
        Ok(())
    }

    fn wifi_list(&mut self, make: impl Fn(&mut Vm) -> Result<Vec<u32>, VmError>) -> Result<Outcome, VmError> {
        let kept = self.extra_gc_roots.len();
        let list = make(self).and_then(|items| self.new_list(&items));
        self.extra_gc_roots.truncate(kept);
        list.map(Outcome::ReturnObject)
    }

    pub(crate) fn mini_wifi_call(&mut self, declaring: &str, args: &[u32], name: &str) -> Result<Outcome, VmError> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let yes = |v: bool| Ok(Outcome::ReturnInt(v as i32));
        let int = |v: i32| Ok(Outcome::ReturnInt(v));
        let link = || crate::wifi::state().link;
        if declaring == NETWORK {
            let state = match link() { Link::Up { .. } => "CONNECTED", Link::Connecting(_) => "CONNECTING", Link::WrongPassword(_) => "FAILED", _ => "DISCONNECTED" };
            return self.wifi_enum(DETAILED, state).map(Outcome::ReturnObject);
        }
        match name {
            "isWifiEnabled" => yes(link() != Link::Off),
            // WIFI_STATE_UNKNOWN sin tarjeta; si no, encendido o apagado.
            "getWifiState" => int(if !crate::wifi::state().available { 4 } else if link() == Link::Off { 1 } else { 3 }),
            "setWifiEnabled" => yes(crate::wifi::send(Command::Enable(a(1) != 0))),
            "startScan" | "startScanActive" => yes(crate::wifi::send(Command::Scan)),
            "getConnectionInfo" => self.wifi_info().map(Outcome::ReturnObject),
            "getScanResults" => self.wifi_list(|vm| {
                let mut out = vec![];
                for n in crate::wifi::state().networks {
                    let h = vm.alloc_object(SCAN)?;
                    vm.extra_gc_roots.push(h);
                    vm.wifi_put(h, SCAN, "SSID", &n.ssid);
                    vm.wifi_put(h, SCAN, "BSSID", "");
                    vm.wifi_put(h, SCAN, "capabilities", if n.secured { "[WPA2-PSK-CCMP]" } else { "" });
                    vm.set_obj_field(h, SCAN, "level", "I", n.signal as u32);
                    out.push(h);
                }
                Ok(out)
            }),
            "getConfiguredNetworks" => self.wifi_list(|vm| {
                let state = crate::wifi::state();
                let (up, wrong) = match &state.link { Link::Up { ssid, .. } => (ssid.as_str(), ""), Link::WrongPassword(s) => ("", s.as_str()), _ => ("", "") };
                let mut out = vec![];
                for n in state.networks.iter().filter(|n| n.saved || n.ssid == up || n.ssid == wrong) {
                    let h = vm.alloc_object(CONFIG)?;
                    vm.extra_gc_roots.push(h);
                    vm.call_instance(h, "<init>", "()V", &[h])?;
                    vm.wifi_put(h, CONFIG, "SSID", &format!("\"{}\"", n.ssid));
                    vm.set_obj_field(h, CONFIG, "networkId", "I", crate::wifi17::number(&n.ssid) as u32);
                    // 0 en uso, 1 desactivada, 2 disponible.
                    vm.set_obj_field(h, CONFIG, "status", "I", if n.ssid == up { 0 } else if n.ssid == wrong { 1 } else { 2 });
                    let keys = vm.obj_field(h, CONFIG, "allowedKeyManagement", "Ljava/util/BitSet;");
                    // KeyMgmt: 0 abierta, 1 WPA_PSK.
                    if keys != 0 { vm.call_instance(keys, "set", "(I)V", &[keys, u32::from(n.secured)])?; }
                    out.push(h);
                }
                Ok(out)
            }),
            "addNetwork" | "updateNetwork" => {
                let c = a(1);
                if c == 0 { return int(-1); }
                let text = |vm: &Vm, f: &str| vm.string_value(vm.obj_field(c, CONFIG, f, STR)).map(|t| crate::wifi17::unquoted(t).to_string()).filter(|t| !t.is_empty());
                let (ssid, password) = (text(self, "SSID"), text(self, "preSharedKey"));
                let id = match ssid { Some(s) => crate::wifi17::number(&s) as u32, None => self.obj_field(c, CONFIG, "networkId", "I") };
                // Sin clave es solo un cambio de orden: la que hubiera sigue.
                let known = crate::wifi17::numbered(id, |n| if password.is_some() { n.password = password });
                int(if known.is_some() { id as i32 } else { -1 })
            }
            "enableNetwork" => {
                // Sin «las demás no», solo la deja disponible.
                if a(2) == 0 { return yes(true); }
                let Some((ssid, password)) = crate::wifi17::numbered(a(1), |n| (n.ssid.clone(), n.password.take())) else { return yes(false) };
                yes(crate::wifi::send(Command::Connect { ssid, password }))
            }
            "removeNetwork" => {
                let Some(ssid) = crate::wifi17::numbered(a(1), |n| n.ssid.clone()) else { return yes(false) };
                yes(crate::wifi::send(Command::Forget(ssid)))
            }
            "calculateSignalLevel" => int(((a(0) as i32).clamp(-100, -55) + 100) * (a(1) as i32 - 1).max(0) / 45),
            "compareSignalLevel" => int(a(0) as i32 - a(1) as i32),
            // La zona Wi-Fi, apagada: esta tarjeta no la da.
            "getWifiApState" => int(1),
            "getWifiApConfiguration" => Ok(Outcome::ReturnObject(0)),
            "setWifiApEnabled" => yes(false),
            "getNumAllowedChannels" => int(13),
            _ => yes(true),
        }
    }

    /// Una app acaba de ponerse a escuchar: hay que contárselo todo.
    pub(crate) fn mini_wifi_listen(&mut self) { self.mini.wifi_told = None; }

    /// Cuenta los cambios como los difunde Android 2.2.
    pub(crate) fn mini_wifi_tick(&mut self) {
        // El botón de la cortina cambia en cuanto la radio lo hace.
        static RADIO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let radio = crate::wifi::state().link != Link::Off;
        if RADIO.swap(radio, std::sync::atomic::Ordering::Relaxed) != radio { self.force_render |= self.shade_fraction > 0.0; }
        if !self.services.receivers.iter().any(|(_, actions)| actions.iter().any(|a| a.starts_with("android.net.wifi."))) { return; }
        let new = now();
        let old = self.mini.wifi_told.replace(new.clone());
        if old.as_ref() == Some(&new) { return; }
        let first = old.is_none();
        let (was, seen) = old.map_or((Link::Off, vec![]), |o| (o.link, o.networks));
        let saved = |v: &[(String, i32, bool)]| v.iter().filter(|n| n.2).map(|n| n.0.clone()).collect::<Vec<_>>();
        let r = (|| -> Result<(), VmError> {
            if first || (was == Link::Off) != (new.link == Link::Off) {
                let on = if !crate::wifi::state().available { 4 } else if new.link == Link::Off { 1 } else { 3 };
                self.wifi_tell("android.net.wifi.WIFI_STATE_CHANGED", &[("wifi_state", on)], None)?;
            }
            if first || saved(&seen) != saved(&new.networks) { self.wifi_tell("android.net.wifi.NETWORK_IDS_CHANGED", &[], None)?; }
            if first || seen != new.networks { self.wifi_tell("android.net.wifi.SCAN_RESULTS", &[], None)?; }
            if first || was != new.link {
                let state = self.wifi_supplicant()?;
                self.local_roots.push(state);
                // WifiManager.ERROR_AUTHENTICATING
                let wrong: &[(&str, i32)] = if matches!(new.link, Link::WrongPassword(_)) { &[("supplicantError", 1)] } else { &[] };
                let told = self.wifi_tell("android.net.wifi.supplicant.STATE_CHANGE", wrong, Some(("newState", state)));
                self.local_roots.pop();
                told?;
                let network = self.alloc_object(NETWORK)?;
                self.local_roots.push(network);
                let told = self.wifi_tell("android.net.wifi.STATE_CHANGE", &[], Some(("networkInfo", network)));
                self.local_roots.pop();
                told?;
            }
            Ok(())
        })();
        if let Err(e) = r {
            let why = self.describe_error(&e);
            self.log_framework(format!("Wi-Fi: aviso sin entregar: {why}"));
        }
        self.force_render = true;
    }

    fn wifi_tell(&mut self, action: &str, numbers: &[(&str, i32)], object: Option<(&str, u32)>) -> Result<(), VmError> {
        let targets: Vec<u32> = self.services.receivers.iter().filter(|(_, actions)| actions.iter().any(|a| a == action)).map(|(r, _)| *r).collect();
        if targets.is_empty() { return Ok(()); }
        let intent = self.alloc_object(INTENT)?;
        self.local_roots.push(intent);
        let r = (|| {
            let h = self.alloc_string(action);
            self.call_instance(intent, "<init>", "(Ljava/lang/String;)V", &[intent, h])?;
            for (k, v) in numbers {
                let key = self.alloc_string(k);
                self.call_instance(intent, "putExtra", "(Ljava/lang/String;I)Landroid/content/Intent;", &[intent, key, *v as u32])?;
            }
            if let Some((k, v)) = object {
                let key = self.alloc_string(k);
                self.call_instance(intent, "putExtra", "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;", &[intent, key, v])?;
            }
            let context = self.top_activity();
            for t in targets { self.call_instance(t, "onReceive", "(Landroid/content/Context;Landroid/content/Intent;)V", &[t, context, intent])?; }
            Ok(())
        })();
        self.local_roots.pop();
        r
    }
}
