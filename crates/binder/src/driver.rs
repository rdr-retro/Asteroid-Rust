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
    /// cookie -> exported handle
    cookie_to_handle: HashMap<u32, u32>,
    /// handle -> cookie (a client's proxy handle refers to a remote cookie)
    handle_to_cookie: HashMap<u32, u32>,
}

impl std::fmt::Debug for BinderDriver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BinderDriver")
            .field("next_id", &self.next_id)
            .field("locals", &format!("<{} binder objects>", self.locals.len()))
            .field("cookie_to_handle", &self.cookie_to_handle)
            .field("handle_to_cookie", &self.handle_to_cookie)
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

    /// The handle under which a registered local object (by cookie) is
    /// exported, if any.
    pub fn handle_for_cookie(&self, cookie: u32) -> Option<u32> {
        self.cookie_to_handle.get(&cookie).copied()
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
