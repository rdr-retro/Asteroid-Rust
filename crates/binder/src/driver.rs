//! In-process binder driver model.
//!
//! Mirrors the kernel driver: clients `transact` to an exported handle,
//! the driver locates the target local binder object and delivers the
//! transaction synchronously, returning `BR_OKAY` on success or
//! `BR_ERROR`/`BR_DEAD_REPLY` otherwise.

use std::collections::HashMap;

use crate::parcel::FlatBinderObject;
use crate::protocol::{BINDER_TYPE_BINDER, BINDER_TYPE_HANDLE};

/// Error returned by the binder driver or a target binder object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinderError {
    /// The handle does not refer to a known object.
    BadHandle,
    /// The target binder object no longer exists.
    DeadBinder,
    /// The target object rejected the transaction.
    TransactionFailed(String),
}

/// A local binder object (`BBinder`) that receives transactions.
pub trait Binder: Send + Sync {
    /// Handle a transaction. `data` is the marshalled parcel; `reply` is
    /// filled with the outgoing parcel. Returning an error surfaces as
    /// `BR_ERROR` to the caller.
    fn on_transact(
        &self,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError>;
}

/// The in-process binder driver.
pub struct BinderDriver {
    next_id: u32,
    /// cookie -> local binder object
    locals: HashMap<u32, Box<dyn Binder>>,
    /// cookie -> exported strong handle
    cookie_to_handle: HashMap<u32, u32>,
    /// handle -> cookie (a client's proxy handle refers to a remote cookie)
    handle_to_cookie: HashMap<u32, u32>,
    /// cookie -> exported weak handle (does not keep the object alive)
    cookie_to_weak_handle: HashMap<u32, u32>,
    /// weak handle -> cookie
    weak_handle_to_cookie: HashMap<u32, u32>,
}

impl std::fmt::Debug for BinderDriver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BinderDriver")
            .field("next_id", &self.next_id)
            .field("locals", &format!("<{} binder objects>", self.locals.len()))
            .field("cookie_to_handle", &self.cookie_to_handle)
            .field("handle_to_cookie", &self.handle_to_cookie)
            .field("cookie_to_weak_handle", &self.cookie_to_weak_handle)
            .field("weak_handle_to_cookie", &self.weak_handle_to_cookie)
            .finish()
    }
}

impl Default for BinderDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl BinderDriver {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            locals: HashMap::new(),
            cookie_to_handle: HashMap::new(),
            handle_to_cookie: HashMap::new(),
            cookie_to_weak_handle: HashMap::new(),
            weak_handle_to_cookie: HashMap::new(),
        }
    }

    /// Export a local binder object, returning a handle other code can use
    /// to `transact` to it.
    pub fn register_local(&mut self, binder: Box<dyn Binder>) -> u32 {
        let cookie = self.next_id;
        self.next_id += 1;
        let handle = self.next_id;
        self.next_id += 1;
        self.locals.insert(cookie, binder);
        self.cookie_to_handle.insert(cookie, handle);
        self.handle_to_cookie.insert(handle, cookie);
        handle
    }

    /// Deliver a transaction synchronously to the binder object behind
    /// `handle`, filling `reply` with its outgoing parcel.
    pub fn transact(
        &mut self,
        handle: u32,
        code: u32,
        data: &[u8],
        reply: &mut Vec<u8>,
    ) -> Result<(), BinderError> {
        let cookie = *self
            .handle_to_cookie
            .get(&handle)
            .ok_or(BinderError::BadHandle)?;
        let binder = self
            .locals
            .get(&cookie)
            .ok_or(BinderError::DeadBinder)?;
        binder.on_transact(code, data, reply)?;
        Ok(())
    }

    /// Deliver a one-way (asynchronous) transaction to the binder object
    /// behind `handle`. The target's `on_transact` is invoked but no reply
    /// is returned to the caller, mirroring the kernel's one-way transaction
    /// semantics (`BR_TRANSACTION_COMPLETE`). Returns `Ok` once the
    /// transaction has been delivered, or an error if the handle is unknown
    /// or the target object is dead.
    pub fn transact_oneway(
        &mut self,
        handle: u32,
        code: u32,
        data: &[u8],
    ) -> Result<(), BinderError> {
        let cookie = *self
            .handle_to_cookie
            .get(&handle)
            .ok_or(BinderError::BadHandle)?;
        let binder = self
            .locals
            .get(&cookie)
            .ok_or(BinderError::DeadBinder)?;
        let mut _reply = Vec::new();
        binder.on_transact(code, data, &mut _reply)?;
        Ok(())
    }

    /// The handle under which a registered local object (by cookie) is
    /// exported, if any.
    pub fn handle_for_cookie(&self, cookie: u32) -> Option<u32> {
        self.cookie_to_handle.get(&cookie).copied()
    }

    /// Export a weak reference to a local binder object (by cookie),
    /// returning a weak handle. A weak handle does not keep the object alive
    /// and cannot be used to `transact`; it exists so a client can hold a
    /// reference that becomes stale when the object dies.
    pub fn register_weak(&mut self, cookie: u32) -> Option<u32> {
        if !self.locals.contains_key(&cookie) {
            return None;
        }
        if let Some(&h) = self.cookie_to_weak_handle.get(&cookie) {
            return Some(h);
        }
        let handle = self.next_id;
        self.next_id += 1;
        self.cookie_to_weak_handle.insert(cookie, handle);
        self.weak_handle_to_cookie.insert(handle, cookie);
        Some(handle)
    }

    /// The weak handle under which a registered local object (by cookie) is
    /// exported, if any.
    pub fn weak_handle_for_cookie(&self, cookie: u32) -> Option<u32> {
        self.cookie_to_weak_handle.get(&cookie).copied()
    }
}

/// A flat binder object describing a proxy reference to a remote object.
pub fn flat_proxy(handle: u32) -> FlatBinderObject {
    FlatBinderObject {
        type_: BINDER_TYPE_HANDLE,
        flags: 0,
        cookie: 0,
        binder: handle,
    }
}

/// A flat binder object describing a local object.
pub fn flat_local(cookie: u32) -> FlatBinderObject {
    FlatBinderObject {
        type_: BINDER_TYPE_BINDER,
        flags: 0,
        cookie,
        binder: 0,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    type Calls = Arc<Mutex<Vec<(u32, Vec<u8>)>>>;

    struct Recorder {
        calls: Calls,
        write_reply: bool,
    }

    impl Recorder {
        fn make(write_reply: bool) -> (Calls, Box<dyn Binder>) {
            let calls = Arc::new(Mutex::new(Vec::new()));
            (
                calls.clone(),
                Box::new(Self {
                    calls,
                    write_reply,
                }),
            )
        }
    }

    impl Binder for Recorder {
        fn on_transact(
            &self,
            code: u32,
            data: &[u8],
            reply: &mut Vec<u8>,
        ) -> Result<(), BinderError> {
            self.calls.lock().unwrap().push((code, data.to_vec()));
            if self.write_reply {
                reply.extend_from_slice(data);
            }
            Ok(())
        }
    }

    struct Echo;
    impl Binder for Echo {
        fn on_transact(
            &self,
            _code: u32,
            data: &[u8],
            reply: &mut Vec<u8>,
        ) -> Result<(), BinderError> {
            reply.extend_from_slice(data);
            Ok(())
        }
    }

    #[test]
    fn oneway_transaction_is_delivered() {
        let (calls, binder) = Recorder::make(true);
        let mut driver = BinderDriver::new();
        let handle = driver.register_local(binder);
        assert!(driver.transact_oneway(handle, 3, b"ping").is_ok());
        let recorded = calls.lock().unwrap().clone();
        assert_eq!(recorded, vec![(3, b"ping".to_vec())]);
    }

    #[test]
    fn oneway_discards_reply() {
        let (calls, binder) = Recorder::make(true);
        let mut driver = BinderDriver::new();
        let handle = driver.register_local(binder);
        assert!(driver.transact_oneway(handle, 1, b"x").is_ok());
        assert_eq!(calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn oneway_bad_handle() {
        let mut driver = BinderDriver::new();
        assert_eq!(
            driver.transact_oneway(999, 0, b"x"),
            Err(BinderError::BadHandle)
        );
    }

    #[test]
    fn regular_transact_still_works() {
        let mut driver = BinderDriver::new();
        let handle = driver.register_local(Box::new(Echo));
        let mut reply = Vec::new();
        assert!(driver.transact(handle, 7, b"hi", &mut reply).is_ok());
        assert_eq!(reply, b"hi");
    }

    #[test]
    fn weak_handle_for_registered_cookie() {
        let mut driver = BinderDriver::new();
        let _strong = driver.register_local(Box::new(Echo)); // cookie == 1
        let weak = driver.register_weak(1).expect("weak handle for cookie 1");
        assert_eq!(driver.weak_handle_for_cookie(1), Some(weak));
        // transact to a weak handle is not allowed
        let mut reply = Vec::new();
        assert_eq!(
            driver.transact(weak, 0, b"x", &mut reply),
            Err(BinderError::BadHandle)
        );
    }

    #[test]
    fn weak_handle_for_unknown_cookie_is_none() {
        let mut driver = BinderDriver::new();
        assert_eq!(driver.register_weak(999), None);
    }

    #[test]
    fn weak_handle_is_idempotent() {
        let mut driver = BinderDriver::new();
        let _strong = driver.register_local(Box::new(Echo)); // cookie == 1
        let w1 = driver.register_weak(1).unwrap();
        let w2 = driver.register_weak(1).unwrap();
        assert_eq!(w1, w2);
    }
}
