//! Android framework services (Phase 6 of the Android 2.0 -> Rust port).
//!
//! This crate reimplements the Android 2.0 framework services (originally in
//! `frameworks/base/services` / `SystemServer`) as Rust services registered
//! with the Binder driver from `crates/binder`.
//!
//! The original `framework.jar` dex still executes on the Dalvik VM
//! unmodified; Rust provides dex-native overlays for platform services.

use asteroid_binder::{Binder, BinderDriver, BinderError, ServiceManager};

/// Transaction codes understood by the ActivityManagerService.
mod ams {
    pub const GET_SERVICES: u32 = 1;
    pub const START_ACTIVITY: u32 = 2;
}

/// Transaction codes understood by the PackageManagerService.
mod pms {
    pub const GET_PACKAGES: u32 = 1;
    pub const HAS_FEATURE: u32 = 2;
}

/// Transaction codes understood by the WindowManagerService.
mod wms {
    pub const ADD_WINDOW: u32 = 1;
    pub const REMOVE_WINDOW: u32 = 2;
    pub const GET_WINDOW_COUNT: u32 = 3;
}

/// Transaction codes understood by the PowerManagerService.
mod powerms {
    pub const GO_TO_SLEEP: u32 = 1;
    pub const WAKE_UP: u32 = 2;
    pub const IS_SCREEN_ON: u32 = 3;
}

/// Transaction codes understood by the TelephonyManagerService.
mod telephony {
    pub const GET_LINE1_NUMBER: u32 = 1;
    pub const GET_DEVICE_ID: u32 = 2;
    pub const GET_NETWORK_TYPE: u32 = 3;
}

/// Transaction codes understood by the LocationManagerService.
mod location {
    pub const GET_LAST_LOCATION: u32 = 1;
    pub const REQUEST_LOCATION_UPDATES: u32 = 2;
    pub const REMOVE_UPDATES: u32 = 3;
}

/// Transaction codes understood by the AlarmManagerService.
mod alarm {
    pub const SET: u32 = 1;
    pub const CANCEL: u32 = 2;
    pub const GET_PENDING: u32 = 3;
}

/// Transaction codes understood by the BluetoothManagerService.
mod bluetooth {
    pub const ENABLE: u32 = 1;
    pub const DISABLE: u32 = 2;
    pub const IS_ENABLED: u32 = 3;
}

/// Transaction codes understood by the SensorService.
mod sensor {
    pub const GET_SENSOR_LIST: u32 = 1;
    pub const REGISTER_LISTENER: u32 = 2;
    pub const UNREGISTER_LISTENER: u32 = 3;
}

/// Transaction codes understood by the VibratorService.
mod vibrator {
    pub const VIBRATE: u32 = 1;
    pub const CANCEL: u32 = 2;
    pub const HAS_VIBRATOR: u32 = 3;
}

/// Transaction codes understood by the StatusBarService.
mod statusbar {
    pub const EXPAND: u32 = 1;
    pub const COLLAPSE: u32 = 2;
    pub const SHOW_NOTIFICATION: u32 = 3;
}

/// Transaction codes understood by the InputManagerService.
mod input {
    pub const GET_INPUT_DEVICE_LIST: u32 = 1;
    pub const SET_INPUT_DEVICE_ENABLED: u32 = 2;
}

/// Transaction codes understood by the DropBoxManagerService.
mod dropbox {
    pub const ADD: u32 = 1;
    pub const GET: u32 = 2;
    pub const LIST: u32 = 3;
}

/// Transaction codes understood by the CommonTimeManagementService.
mod common_time {
    pub const GET_CURRENT_TIME: u32 = 1;
    pub const SET_CURRENT_TIME: u32 = 2;
    pub const GET_TIME_ZONE: u32 = 3;
}

/// Transaction codes understood by the MountService.
mod mount {
    pub const MOUNT: u32 = 1;
    pub const UNMOUNT: u32 = 2;
    pub const GET_VOLUME_LIST: u32 = 3;
}

/// Transaction codes understood by the NetworkManagementService.
mod network {
    pub const START_INTERFACE: u32 = 1;
    pub const STOP_INTERFACE: u32 = 2;
    pub const GET_INTERFACE_STATE: u32 = 3;
}

/// Transaction codes understood by the UsbService.
mod usb {
    pub const GET_USB_STATE: u32 = 1;
    pub const CONNECT: u32 = 2;
    pub const DISCONNECT: u32 = 3;
}

/// Transaction codes understood by the CameraService.
mod camera {
    pub const GET_NUMBER_OF_CAMERAS: u32 = 1;
    pub const CONNECT: u32 = 2;
    pub const DISCONNECT: u32 = 3;
}

/// The Android ActivityManagerService, a Binder-bound service that tracks
/// running services and activities.
#[derive(Debug, Default)]
pub struct ActivityManagerService {
    services: Vec<String>,
}

impl ActivityManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("activity", Box::new(self))
    }
}

impl Binder for ActivityManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            ams::GET_SERVICES => {
                let count = self.services.len() as u32;
                reply.extend_from_slice(&count.to_le_bytes());
            }
            ams::START_ACTIVITY => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.services.push(name.clone());
                reply.extend_from_slice(b"OK");
                let _ = name;
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android PackageManagerService, a Binder-bound service that tracks
/// installed packages and system features.
#[derive(Debug, Default)]
pub struct PackageManagerService {
    packages: Vec<String>,
    features: Vec<String>,
}

impl PackageManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("package", Box::new(self))
    }
}

impl Binder for PackageManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            pms::GET_PACKAGES => {
                let count = self.packages.len() as u32;
                reply.extend_from_slice(&count.to_le_bytes());
            }
            pms::HAS_FEATURE => {
                let feature = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                let has = self.features.contains(&feature);
                reply.extend_from_slice(if has { b"1" } else { b"0" });
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android WindowManagerService, a Binder-bound service that tracks
/// windows created by applications.
#[derive(Debug, Default)]
pub struct WindowManagerService {
    windows: Vec<String>,
}

impl WindowManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("window", Box::new(self))
    }
}

impl Binder for WindowManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            wms::ADD_WINDOW => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.windows.push(name.clone());
                reply.extend_from_slice(b"OK");
                let _ = name;
            }
            wms::REMOVE_WINDOW => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.windows.retain(|w| w != &name);
                reply.extend_from_slice(b"OK");
            }
            wms::GET_WINDOW_COUNT => {
                let count = self.windows.len() as u32;
                reply.extend_from_slice(&count.to_le_bytes());
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android PowerManagerService, a Binder-bound service that tracks
/// device power state (screen on/off, sleep/wake).
#[derive(Debug, Default)]
pub struct PowerManagerService {
    screen_on: bool,
}

impl PowerManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("power", Box::new(self))
    }
}

impl Binder for PowerManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            powerms::GO_TO_SLEEP => {
                let _ = data;
                self.screen_on = false;
                reply.extend_from_slice(b"OK");
            }
            powerms::WAKE_UP => {
                let _ = data;
                self.screen_on = true;
                reply.extend_from_slice(b"OK");
            }
            powerms::IS_SCREEN_ON => {
                reply.extend_from_slice(if self.screen_on { b"1" } else { b"0" });
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android TelephonyManagerService, a Binder-bound service that provides
/// telephony information (line1 number, device id, network type).
#[derive(Debug, Default)]
pub struct TelephonyManagerService {
    line1_number: String,
    device_id: String,
    network_type: u32,
}

impl TelephonyManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("phone", Box::new(self))
    }
}

impl Binder for TelephonyManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            telephony::GET_LINE1_NUMBER => {
                let _ = data;
                reply.extend_from_slice(self.line1_number.as_bytes());
            }
            telephony::GET_DEVICE_ID => {
                let _ = data;
                reply.extend_from_slice(self.device_id.as_bytes());
            }
            telephony::GET_NETWORK_TYPE => {
                let _ = data;
                reply.extend_from_slice(&self.network_type.to_le_bytes());
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android LocationManagerService, a Binder-bound service that provides
/// location information (last known location, location updates).
#[derive(Debug, Default)]
pub struct LocationManagerService {
    last_location: String,
}

impl LocationManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("location", Box::new(self))
    }
}

impl Binder for LocationManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            location::GET_LAST_LOCATION => {
                let _ = data;
                reply.extend_from_slice(self.last_location.as_bytes());
            }
            location::REQUEST_LOCATION_UPDATES => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.last_location = name;
                reply.extend_from_slice(b"OK");
            }
            location::REMOVE_UPDATES => {
                let _ = data;
                self.last_location.clear();
                reply.extend_from_slice(b"OK");
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android AlarmManagerService, a Binder-bound service that tracks
/// pending alarms (set/cancel). Each transaction carries a little-endian
/// u32 alarm ID in its first four bytes (the full payload when shorter)
/// followed by the opaque alarm payload; SET upserts by ID and CANCEL
/// removes by ID.
#[derive(Debug, Default)]
pub struct AlarmManagerService {
    alarms: Vec<(u32, Vec<u8>)>,
}

impl AlarmManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pending_count(&self) -> usize {
        self.alarms.len()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("alarm", Box::new(self))
    }
}

fn alarm_parts(data: &[u8]) -> (u32, &[u8]) {
    if data.len() >= 4 {
        let id = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        (id, &data[4..])
    } else {
        (0, data)
    }
}

impl Binder for AlarmManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            alarm::SET => {
                let (id, payload) = alarm_parts(data);
                if let Some(existing) = self.alarms.iter_mut().find(|(a, _)| *a == id) {
                    existing.1 = payload.to_vec();
                } else {
                    self.alarms.push((id, payload.to_vec()));
                }
                reply.extend_from_slice(b"OK");
            }
            alarm::CANCEL => {
                let (id, _) = alarm_parts(data);
                self.alarms.retain(|(a, _)| *a != id);
                reply.extend_from_slice(b"OK");
            }
            alarm::GET_PENDING => {
                reply.extend_from_slice(&(self.alarms.len() as u32).to_le_bytes());
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android BluetoothManagerService, a Binder-bound service that tracks
/// Bluetooth adapter state (enabled/disabled).
#[derive(Debug, Default)]
pub struct BluetoothManagerService {
    enabled: bool,
}

impl BluetoothManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("bluetooth", Box::new(self))
    }
}

impl Binder for BluetoothManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            bluetooth::ENABLE => {
                let _ = data;
                self.enabled = true;
                reply.extend_from_slice(b"OK");
            }
            bluetooth::DISABLE => {
                let _ = data;
                self.enabled = false;
                reply.extend_from_slice(b"OK");
            }
            bluetooth::IS_ENABLED => {
                reply.extend_from_slice(if self.enabled { b"1" } else { b"0" });
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android SensorService, a Binder-bound service that tracks
/// hardware sensors (accelerometer, compass, light, etc.).
#[derive(Debug, Default)]
pub struct SensorService {
    sensors: Vec<String>,
}

impl SensorService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("sensor", Box::new(self))
    }
}

impl Binder for SensorService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            sensor::GET_SENSOR_LIST => {
                let _ = data;
                let count = self.sensors.len() as u32;
                reply.extend_from_slice(&count.to_le_bytes());
            }
            sensor::REGISTER_LISTENER => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.sensors.push(name.clone());
                reply.extend_from_slice(b"OK");
                let _ = name;
            }
            sensor::UNREGISTER_LISTENER => {
                let _ = data;
                reply.extend_from_slice(b"OK");
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android VibratorService, a Binder-bound service that controls
/// the device vibrator.
#[derive(Debug, Default)]
pub struct VibratorService {
    vibrating: bool,
}

impl VibratorService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("vibrator", Box::new(self))
    }
}

impl Binder for VibratorService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            vibrator::VIBRATE => {
                let _ = data;
                self.vibrating = true;
                reply.extend_from_slice(b"OK");
            }
            vibrator::CANCEL => {
                let _ = data;
                self.vibrating = false;
                reply.extend_from_slice(b"OK");
            }
            vibrator::HAS_VIBRATOR => {
                reply.extend_from_slice(b"1");
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android StatusBarService, a Binder-bound service that controls
/// the status bar (expand/collapse, show notifications).
#[derive(Debug, Default)]
pub struct StatusBarService {
    expanded: bool,
    notifications: Vec<String>,
}

impl StatusBarService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("statusbar", Box::new(self))
    }
}

impl Binder for StatusBarService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            statusbar::EXPAND => {
                let _ = data;
                self.expanded = true;
                reply.extend_from_slice(b"OK");
            }
            statusbar::COLLAPSE => {
                let _ = data;
                self.expanded = false;
                reply.extend_from_slice(b"OK");
            }
            statusbar::SHOW_NOTIFICATION => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.notifications.push(name.clone());
                reply.extend_from_slice(b"OK");
                let _ = name;
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android InputManagerService, a Binder-bound service that tracks
/// input devices (touchscreen, keyboard, etc.).
#[derive(Debug, Default)]
pub struct InputManagerService {
    devices: Vec<String>,
}

impl InputManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("input", Box::new(self))
    }
}

impl Binder for InputManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            input::GET_INPUT_DEVICE_LIST => {
                let _ = data;
                let count = self.devices.len() as u32;
                reply.extend_from_slice(&count.to_le_bytes());
            }
            input::SET_INPUT_DEVICE_ENABLED => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                if !self.devices.iter().any(|d| d == &name) {
                    self.devices.push(name.clone());
                }
                reply.extend_from_slice(b"OK");
                let _ = name;
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android DropBoxManagerService, a Binder-bound service that records
/// system and application crash dumps.
#[derive(Debug, Default)]
pub struct DropBoxManagerService {
    entries: Vec<String>,
}

impl DropBoxManagerService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("dropbox", Box::new(self))
    }
}

impl Binder for DropBoxManagerService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            dropbox::ADD => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.entries.push(name.clone());
                reply.extend_from_slice(b"OK");
                let _ = name;
            }
            dropbox::GET => {
                let _ = data;
                reply.extend_from_slice(b"");
            }
            dropbox::LIST => {
                let count = self.entries.len() as u32;
                reply.extend_from_slice(&count.to_le_bytes());
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android CommonTimeManagementService, a Binder-bound service that
/// provides current time and timezone information.
#[derive(Debug, Default)]
pub struct CommonTimeManagementService {
    current_time: i64,
    time_zone: String,
}

impl CommonTimeManagementService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("common_time", Box::new(self))
    }
}

impl Binder for CommonTimeManagementService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            common_time::GET_CURRENT_TIME => {
                let _ = data;
                reply.extend_from_slice(&self.current_time.to_le_bytes());
            }
            common_time::SET_CURRENT_TIME => {
                let mut buf = [0u8; 8];
                let n = data.len().min(8);
                buf[..n].copy_from_slice(&data[..n]);
                self.current_time = i64::from_le_bytes(buf);
                reply.extend_from_slice(b"OK");
            }
            common_time::GET_TIME_ZONE => {
                let _ = data;
                reply.extend_from_slice(self.time_zone.as_bytes());
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android MountService, a Binder-bound service that manages
/// filesystem mounts.
#[derive(Debug, Default)]
pub struct MountService {
    mounts: Vec<String>,
}

impl MountService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("mount", Box::new(self))
    }
}

impl Binder for MountService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            mount::MOUNT => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.mounts.push(name.clone());
                reply.extend_from_slice(b"OK");
                let _ = name;
            }
            mount::UNMOUNT => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.mounts.retain(|m| m != &name);
                reply.extend_from_slice(b"OK");
            }
            mount::GET_VOLUME_LIST => {
                let _ = data;
                let count = self.mounts.len() as u32;
                reply.extend_from_slice(&count.to_le_bytes());
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android NetworkManagementService, a Binder-bound service that controls
/// network interfaces.
#[derive(Debug, Default)]
pub struct NetworkManagementService {
    interfaces: Vec<String>,
}

impl NetworkManagementService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("netmgr", Box::new(self))
    }
}

impl Binder for NetworkManagementService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            network::START_INTERFACE => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.interfaces.push(name.clone());
                reply.extend_from_slice(b"OK");
                let _ = name;
            }
            network::STOP_INTERFACE => {
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                self.interfaces.retain(|i| i != &name);
                reply.extend_from_slice(b"OK");
            }
            network::GET_INTERFACE_STATE => {
                let _ = data;
                let count = self.interfaces.len() as u32;
                reply.extend_from_slice(&count.to_le_bytes());
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android UsbService, a Binder-bound service that manages USB state.
#[derive(Debug, Default)]
pub struct UsbService {
    connected: bool,
}

impl UsbService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("usb", Box::new(self))
    }
}

impl Binder for UsbService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            usb::GET_USB_STATE => {
                let _ = data;
                let state: &[u8] = if self.connected { b"connected" } else { b"disconnected" };
                reply.extend_from_slice(state);
            }
            usb::CONNECT => {
                let _ = data;
                self.connected = true;
                reply.extend_from_slice(b"OK");
            }
            usb::DISCONNECT => {
                let _ = data;
                self.connected = false;
                reply.extend_from_slice(b"OK");
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android CameraService, a Binder-bound service that manages cameras.
#[derive(Debug, Default)]
pub struct CameraService {
    camera_count: u32,
}

impl CameraService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_with(self, sm: &mut ServiceManager) -> u32 {
        sm.add_service("camera", Box::new(self))
    }
}

impl Binder for CameraService {
    fn on_transact(
        &mut self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        match code {
            camera::GET_NUMBER_OF_CAMERAS => {
                let _ = data;
                reply.extend_from_slice(&self.camera_count.to_le_bytes());
            }
            camera::CONNECT => {
                let _ = data;
                self.camera_count = self.camera_count.saturating_add(1);
                reply.extend_from_slice(b"OK");
            }
            camera::DISCONNECT => {
                let _ = data;
                self.camera_count = self.camera_count.saturating_sub(1);
                reply.extend_from_slice(b"OK");
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

/// The Android system server: instantiates and registers every framework
/// service with the Binder service manager, mirroring `system_server` in
/// `frameworks/base/services/java/com/android/server/SystemServer`.
#[derive(Debug, Default)]
pub struct SystemServer {
    sm: ServiceManager,
}

impl SystemServer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register all platform services with the service manager.
    pub fn register_all_services(&mut self) {
        self.sm.add_service("activity", Box::new(ActivityManagerService::new()));
        self.sm.add_service("package", Box::new(PackageManagerService::new()));
        self.sm.add_service("window", Box::new(WindowManagerService::new()));
        self.sm.add_service("power", Box::new(PowerManagerService::new()));
        self.sm.add_service("phone", Box::new(TelephonyManagerService::new()));
        self.sm.add_service("location", Box::new(LocationManagerService::new()));
        self.sm.add_service("alarm", Box::new(AlarmManagerService::new()));
        self.sm.add_service("bluetooth", Box::new(BluetoothManagerService::new()));
        self.sm.add_service("sensor", Box::new(SensorService::new()));
        self.sm.add_service("vibrator", Box::new(VibratorService::new()));
        self.sm.add_service("statusbar", Box::new(StatusBarService::new()));
        self.sm.add_service("input", Box::new(InputManagerService::new()));
        self.sm.add_service("dropbox", Box::new(DropBoxManagerService::new()));
        self.sm.add_service("common_time", Box::new(CommonTimeManagementService::new()));
        self.sm.add_service("mount", Box::new(MountService::new()));
        self.sm.add_service("netmgr", Box::new(NetworkManagementService::new()));
        self.sm.add_service("usb", Box::new(UsbService::new()));
        self.sm.add_service("camera", Box::new(CameraService::new()));
    }

    /// The binder driver backing the service manager.
    pub fn driver(&mut self) -> &mut BinderDriver {
        self.sm.driver()
    }

    pub fn driver_ref(&self) -> &BinderDriver {
        self.sm.driver_ref()
    }

    /// List every registered service name.
    pub fn list_services(&self) -> Vec<String> {
        self.sm.list_service()
    }

    /// Look up a registered service's exported handle.
    pub fn check_service(&self, name: &str) -> Option<u32> {
        self.sm.check_service(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_server_registers_all_services() {
        let mut server = SystemServer::new();
        server.register_all_services();

        let expected = [
            "activity", "package", "window", "power", "phone", "location",
            "alarm", "bluetooth", "sensor", "vibrator", "statusbar", "input",
            "dropbox", "common_time", "mount", "netmgr", "usb", "camera",
        ];
        let mut actual = server.list_services();
        actual.sort();
        let mut expected: Vec<&str> = expected.to_vec();
        expected.sort();
        assert_eq!(actual, expected);

        for name in &expected {
            assert!(
                server.check_service(name).is_some(),
                "service {name} not registered"
            );
        }
    }

    #[test]
    fn system_server_alarm_pending_roundtrip() {
        let mut server = SystemServer::new();
        server.register_all_services();
        let handle = server.check_service("alarm").expect("alarm registered");

        let mut reply = Vec::new();
        server
            .driver()
            .transact(handle, alarm::SET, &1u32.to_le_bytes(), &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        server
            .driver()
            .transact(handle, alarm::GET_PENDING, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, 1u32.to_le_bytes());

        let mut reply = Vec::new();
        server
            .driver()
            .transact(handle, alarm::CANCEL, &1u32.to_le_bytes(), &mut reply)
            .unwrap();
        let mut reply = Vec::new();
        server
            .driver()
            .transact(handle, alarm::GET_PENDING, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, 0u32.to_le_bytes());
    }

    #[test]
    fn ams_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let ams = ActivityManagerService::new();
        let handle = ams.register_with(&mut sm);
        assert!(sm.check_service("activity").is_some());
        assert_eq!(handle, sm.check_service("activity").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, ams::GET_SERVICES, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn ams_start_activity_registers_and_counts() {
        let mut sm = ServiceManager::new();
        let ams = ActivityManagerService::new();
        let handle = ams.register_with(&mut sm);

        // Initially no services.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, ams::GET_SERVICES, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        // Start activities; each START_ACTIVITY appends to the service list.
        for name in ["com.android.app.A", "com.android.app.B", "com.android.app.C"] {
            let mut reply = Vec::new();
            sm.driver()
                .transact(
                    handle,
                    ams::START_ACTIVITY,
                    name.as_bytes(),
                    &mut reply,
                )
                .unwrap();
            assert_eq!(reply, b"OK");
        }

        // GET_SERVICES now returns the real count.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, ams::GET_SERVICES, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &3u32.to_le_bytes());
    }

    #[test]
    fn pms_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let pms = PackageManagerService::new();
        let handle = pms.register_with(&mut sm);
        assert!(sm.check_service("package").is_some());
        assert_eq!(handle, sm.check_service("package").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, pms::GET_PACKAGES, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, pms::HAS_FEATURE, b"android.hardware.wifi\0", &mut reply)
            .unwrap();
        assert_eq!(reply, b"0");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn wms_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let wms = WindowManagerService::new();
        let handle = wms.register_with(&mut sm);
        assert!(sm.check_service("window").is_some());
        assert_eq!(handle, sm.check_service("window").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, wms::ADD_WINDOW, b"Window1\0", &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        // Window count is now 1.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, wms::GET_WINDOW_COUNT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &1u32.to_le_bytes());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, wms::ADD_WINDOW, b"Window2\0", &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        // Window count is now 2.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, wms::GET_WINDOW_COUNT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &2u32.to_le_bytes());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, wms::REMOVE_WINDOW, b"Window1\0", &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        // Window count is now 1.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, wms::GET_WINDOW_COUNT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &1u32.to_le_bytes());

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn powerms_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let powerms = PowerManagerService::new();
        let handle = powerms.register_with(&mut sm);
        assert!(sm.check_service("power").is_some());
        assert_eq!(handle, sm.check_service("power").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, powerms::GO_TO_SLEEP, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, powerms::IS_SCREEN_ON, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"0");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, powerms::WAKE_UP, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, powerms::IS_SCREEN_ON, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"1");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn telephony_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let telephony = TelephonyManagerService::new();
        let handle = telephony.register_with(&mut sm);
        assert!(sm.check_service("phone").is_some());
        assert_eq!(handle, sm.check_service("phone").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, telephony::GET_LINE1_NUMBER, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, telephony::GET_DEVICE_ID, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, telephony::GET_NETWORK_TYPE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn location_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let location = LocationManagerService::new();
        let handle = location.register_with(&mut sm);
        assert!(sm.check_service("location").is_some());
        assert_eq!(handle, sm.check_service("location").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, location::GET_LAST_LOCATION, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, location::REQUEST_LOCATION_UPDATES, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, location::REMOVE_UPDATES, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn alarm_registers_and_tracks_pending_alarms() {
        let mut sm = ServiceManager::new();
        let alarm = AlarmManagerService::new();
        let handle = alarm.register_with(&mut sm);
        assert!(sm.check_service("alarm").is_some());
        assert_eq!(handle, sm.check_service("alarm").unwrap());

        let set = |id: u32, payload: &[u8]| {
            let mut data = Vec::with_capacity(4 + payload.len());
            data.extend_from_slice(&id.to_le_bytes());
            data.extend_from_slice(payload);
            data
        };

        {
            let mut call = |code: u32, data: &[u8]| {
                let mut reply = Vec::new();
                sm.driver().transact(handle, code, data, &mut reply).unwrap();
                reply
            };

            assert_eq!(call(alarm::SET, &set(1, b"a")), b"OK");
            assert_eq!(call(alarm::SET, &set(2, b"b")), b"OK");
            assert_eq!(call(alarm::SET, &set(1, b"a2")), b"OK");
            assert_eq!(call(alarm::GET_PENDING, &[]), 2u32.to_le_bytes());

            assert_eq!(call(alarm::CANCEL, &set(2, b"b")), b"OK");
            assert_eq!(call(alarm::GET_PENDING, &[]), 1u32.to_le_bytes());

            // Cancelling by ID ignores the payload of the same ID.
            assert_eq!(call(alarm::CANCEL, &set(2, b"ignored")), b"OK");
            assert_eq!(call(alarm::GET_PENDING, &[]), 1u32.to_le_bytes());

            assert_eq!(call(alarm::CANCEL, &set(1, b"a2")), b"OK");
            assert_eq!(call(alarm::GET_PENDING, &[]), 0u32.to_le_bytes());
        }

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn bluetooth_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let bluetooth = BluetoothManagerService::new();
        let handle = bluetooth.register_with(&mut sm);
        assert!(sm.check_service("bluetooth").is_some());
        assert_eq!(handle, sm.check_service("bluetooth").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, bluetooth::ENABLE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        // After ENABLE, IS_ENABLED reports 1.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, bluetooth::IS_ENABLED, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"1");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, bluetooth::DISABLE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        // After DISABLE, IS_ENABLED reports 0.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, bluetooth::IS_ENABLED, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"0");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn sensor_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let sensor = SensorService::new();
        let handle = sensor.register_with(&mut sm);
        assert!(sm.check_service("sensor").is_some());
        assert_eq!(handle, sm.check_service("sensor").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, sensor::GET_SENSOR_LIST, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        // Register two listeners; each REGISTER_LISTENER appends a sensor.
        for name in ["accelerometer", "compass"] {
            let mut reply = Vec::new();
            sm.driver()
                .transact(handle, sensor::REGISTER_LISTENER, name.as_bytes(), &mut reply)
                .unwrap();
            assert_eq!(reply, b"OK");
        }

        // Sensor count is now 2.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, sensor::GET_SENSOR_LIST, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &2u32.to_le_bytes());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, sensor::UNREGISTER_LISTENER, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn vibrator_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let vibrator = VibratorService::new();
        let handle = vibrator.register_with(&mut sm);
        assert!(sm.check_service("vibrator").is_some());
        assert_eq!(handle, sm.check_service("vibrator").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, vibrator::VIBRATE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, vibrator::CANCEL, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, vibrator::HAS_VIBRATOR, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"1");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn statusbar_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let statusbar = StatusBarService::new();
        let handle = statusbar.register_with(&mut sm);
        assert!(sm.check_service("statusbar").is_some());
        assert_eq!(handle, sm.check_service("statusbar").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, statusbar::EXPAND, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, statusbar::COLLAPSE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, statusbar::SHOW_NOTIFICATION, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn input_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let input = InputManagerService::new();
        let handle = input.register_with(&mut sm);
        assert!(sm.check_service("input").is_some());
        assert_eq!(handle, sm.check_service("input").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, input::GET_INPUT_DEVICE_LIST, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, input::SET_INPUT_DEVICE_ENABLED, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn dropbox_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let dropbox = DropBoxManagerService::new();
        let handle = dropbox.register_with(&mut sm);
        assert!(sm.check_service("dropbox").is_some());
        assert_eq!(handle, sm.check_service("dropbox").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, dropbox::ADD, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        // After ADD, LIST returns 1.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, dropbox::LIST, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &1u32.to_le_bytes());

        // ADD another entry; LIST returns 2.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, dropbox::ADD, b"crash-2026-12-17\0", &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, dropbox::LIST, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &2u32.to_le_bytes());

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn common_time_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let common_time = CommonTimeManagementService::new();
        let handle = common_time.register_with(&mut sm);
        assert!(sm.check_service("common_time").is_some());
        assert_eq!(handle, sm.check_service("common_time").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, common_time::GET_CURRENT_TIME, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0i64.to_le_bytes());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, common_time::SET_CURRENT_TIME, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, common_time::GET_TIME_ZONE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn mount_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let mount = MountService::new();
        let handle = mount.register_with(&mut sm);
        assert!(sm.check_service("mount").is_some());
        assert_eq!(handle, sm.check_service("mount").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, mount::MOUNT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, mount::UNMOUNT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, mount::GET_VOLUME_LIST, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn network_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let netmgr = NetworkManagementService::new();
        let handle = netmgr.register_with(&mut sm);
        assert!(sm.check_service("netmgr").is_some());
        assert_eq!(handle, sm.check_service("netmgr").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, network::START_INTERFACE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, network::STOP_INTERFACE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, network::GET_INTERFACE_STATE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn usb_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let usb = UsbService::new();
        let handle = usb.register_with(&mut sm);
        assert!(sm.check_service("usb").is_some());
        assert_eq!(handle, sm.check_service("usb").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, usb::GET_USB_STATE, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"disconnected");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, usb::CONNECT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, usb::DISCONNECT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }

    #[test]
    fn camera_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let camera = CameraService::new();
        let handle = camera.register_with(&mut sm);
        assert!(sm.check_service("camera").is_some());
        assert_eq!(handle, sm.check_service("camera").unwrap());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, camera::GET_NUMBER_OF_CAMERAS, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, camera::CONNECT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, camera::DISCONNECT, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, b"OK");

        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }
}
