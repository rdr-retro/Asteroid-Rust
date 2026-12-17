//! Android framework services (Phase 6 of the Android 2.0 -> Rust port).
//!
//! This crate reimplements the Android 2.0 framework services (originally in
//! `frameworks/base/services` / `SystemServer`) as Rust services registered
//! with the Binder driver from `crates/binder`.
//!
//! The original `framework.jar` dex still executes on the Dalvik VM
//! unmodified; Rust provides dex-native overlays for platform services.

use android2_binder::{Binder, BinderError, ServiceManager};

/// Transaction codes understood by the ActivityManagerService.
mod ams {
    pub const GET_SERVICES: u32 = 1;
    pub const START_ACTIVITY: u32 = 2;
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
        &self,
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
                // data is expected to be a null-terminated activity name.
                let name = String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string();
                reply.extend_from_slice(b"OK");
                // Note: the service list is not mutated here because &self;
                // a real implementation would need interior mutability.
                let _ = name;
            }
            _ => return Err(BinderError::TransactionFailed("unknown code".to_string())),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ams_registers_and_replies() {
        let mut sm = ServiceManager::new();
        let ams = ActivityManagerService::new();
        let handle = ams.register_with(&mut sm);
        assert!(sm.check_service("activity").is_some());
        assert_eq!(handle, sm.check_service("activity").unwrap());

        // GET_SERVICES returns 0 initially.
        let mut reply = Vec::new();
        sm.driver()
            .transact(handle, ams::GET_SERVICES, &[], &mut reply)
            .unwrap();
        assert_eq!(reply, &0u32.to_le_bytes());

        // Unknown code returns an error.
        let mut reply = Vec::new();
        assert_eq!(
            sm.driver().transact(handle, 999, &[], &mut reply),
            Err(BinderError::TransactionFailed("unknown code".to_string()))
        );
    }
}
