use std::collections::HashMap;
use std::ops::Add;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use crate::{VmError, Vm};

/// Thread-local monitor state for a Java object.
/// Each object that can be used as a monitor has an associated `MonitorState`.
#[derive(Debug)]
pub struct MonitorState {
    /// The owning thread ID (0 if unlocked).
    owner: u32,
    /// Reentrant lock count.
    count: u32,
    /// Condition variable for wait/notify.
    condvar: Condvar,
    /// Mutex protecting the state.
    mutex: Mutex<()>,
}

impl Default for MonitorState {
    fn default() -> Self {
        Self::new()
    }
}

impl MonitorState {
    pub fn new() -> Self {
        Self {
            owner: 0,
            count: 0,
            condvar: Condvar::new(),
            mutex: Mutex::new(()),
        }
    }

    /// Try to enter the monitor. Returns true if successful.
    pub fn try_enter(&mut self, thread_id: u32) -> bool {
        let mut _guard = self.mutex.lock().unwrap();
        if self.count == 0 || self.owner == thread_id {
            self.owner = thread_id;
            self.count += 1;
            true
        } else {
            false
        }
    }

    /// Enter the monitor, blocking until available.
    pub fn enter(&mut self, thread_id: u32) {
        let mut _guard = self.mutex.lock().unwrap();
        loop {
            if self.count == 0 || self.owner == thread_id {
                break;
            }
            _guard = self.condvar.wait(_guard).unwrap();
        }
        self.owner = thread_id;
        self.count += 1;
    }

    /// Exit the monitor. Returns true if fully released.
    pub fn exit(&mut self, thread_id: u32) -> Result<bool, VmError> {
        let mut _guard = self.mutex.lock().unwrap();
        if self.count == 0 || self.owner != thread_id {
            return Err(VmError::IllegalMonitorState);
        }
        self.count -= 1;
        let released = self.count == 0;
        if released {
            self.owner = 0;
            self.condvar.notify_all();
        }
        Ok(released)
    }

    /// Wait on the monitor with optional timeout.
    /// Returns true if notified, false if timed out.
    pub fn wait(
        &mut self,
        thread_id: u32,
        timeout_ms: Option<u64>,
        timeout_ns: Option<u64>,
    ) -> Result<bool, VmError> {
        let mut _guard = self.mutex.lock().unwrap();
        // Allow waiting on unlocked monitor (for backward compat with stub behavior)
        // In real Java, you must hold the monitor to call wait.
        if self.count != 0 && self.owner != thread_id {
            return Err(VmError::IllegalMonitorState);
        }

        // Release the monitor
        let count = self.count;
        self.count = 0;
        self.owner = 0;
        self.condvar.notify_all();

        // Wait with timeout
        // For backward compatibility: if no timeout specified, return immediately (like old stub)
        // If timeout specified, actually wait with timeout
        if let Some(ms) = timeout_ms {
            let duration = Duration::from_millis(ms).add(Duration::from_nanos(timeout_ns.unwrap_or(0)));
            let (new_guard, result) = self.condvar.wait_timeout(_guard, duration).unwrap();
            _guard = new_guard;
            let notified = !result.timed_out();
            // Re-acquire the monitor
            self.owner = thread_id;
            self.count = count;
            Ok(notified)
        } else {
            // No timeout - block until notified (required by Looper/MessageQueue wait()).
            let wait_guard = self.condvar.wait(_guard);
            self.owner = thread_id;
            self.count = count;
            drop(wait_guard);
            Ok(true)
        }
    }

    /// Notify one waiting thread.
    pub fn notify(&mut self, thread_id: u32) -> Result<(), VmError> {
        let _guard = self.mutex.lock().unwrap();
        if self.count != 0 && self.owner != thread_id {
            return Err(VmError::IllegalMonitorState);
        }
        self.condvar.notify_one();
        Ok(())
    }

    /// Notify all waiting threads.
    pub fn notify_all(&mut self, thread_id: u32) -> Result<(), VmError> {
        let _guard = self.mutex.lock().unwrap();
        if self.count != 0 && self.owner != thread_id {
            return Err(VmError::IllegalMonitorState);
        }
        self.condvar.notify_all();
        Ok(())
    }

    /// Check if the monitor is owned by the given thread.
    pub fn is_owned_by(&self, thread_id: u32) -> bool {
        let _guard = self.mutex.lock().unwrap();
        self.count != 0 && self.owner == thread_id
    }

    /// Get the current lock count.
    pub fn lock_count(&self) -> u32 {
        let _guard = self.mutex.lock().unwrap();
        self.count
    }
}

/// Global monitor registry - maps object handles to their monitor state.
#[derive(Debug, Default, Clone)]
pub struct MonitorRegistry {
    monitors: HashMap<u32, Arc<Mutex<MonitorState>>>,
}

impl MonitorRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Get or create a monitor for the given object handle.
    pub fn get_or_create(&mut self, handle: u32) -> Arc<Mutex<MonitorState>> {
        self.monitors
            .entry(handle)
            .or_insert_with(|| Arc::new(Mutex::new(MonitorState::new())))
            .clone()
    }

    /// Remove a monitor (when object is GC'd).
    pub fn remove(&mut self, handle: u32) {
        self.monitors.remove(&handle);
    }

    /// Get all monitored object handles (for GC roots).
    pub fn keys(&self) -> impl Iterator<Item = &u32> {
        self.monitors.keys()
    }
}

/// A Java thread representation.
#[derive(Debug)]
pub struct JavaThread {
    pub id: u32,
    pub name: String,
    pub handle: u32, // Handle to the java.lang.Thread object
    pub alive: bool,
    pub daemon: bool,
    /// Whether the thread has been interrupted
    pub interrupted: bool,
    /// Join handle for the spawned Rust thread (if started)
    pub join_handle: Option<thread::JoinHandle<Result<crate::Outcome, VmError>>>,
    /// Target method index to run when thread starts
    pub target_method_idx: Option<u32>,
    /// Arguments for the target method
    pub target_args: Vec<u32>,
}

impl Clone for JavaThread {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            name: self.name.clone(),
            handle: self.handle,
            alive: self.alive,
            daemon: self.daemon,
            interrupted: self.interrupted,
            join_handle: None, // Don't clone the join handle
            target_method_idx: self.target_method_idx,
            target_args: self.target_args.clone(),
        }
    }
}

impl JavaThread {
    pub fn new(id: u32, name: String, handle: u32) -> Self {
        Self {
            id,
            name,
            handle,
            alive: false, // Thread is not alive until start() is called
            daemon: false,
            interrupted: false,
            join_handle: None,
            target_method_idx: None,
            target_args: Vec::new(),
        }
    }
}

/// Thread registry for tracking all Java threads.
#[derive(Debug, Default, Clone)]
pub struct ThreadRegistry {
    threads: HashMap<u32, JavaThread>, // Key: Java object handle
    next_id: u32,
}

impl ThreadRegistry {
    pub fn new() -> Self {
        Self {
            threads: HashMap::new(),
            next_id: 1,
        }
    }

    pub fn register(&mut self, name: String, handle: u32) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let thread = JavaThread::new(id, name, handle);
        self.threads.insert(handle, thread);
        id
    }

    pub fn unregister(&mut self, handle: u32) {
        self.threads.remove(&handle);
    }

    pub fn get(&self, handle: u32) -> Option<&JavaThread> {
        self.threads.get(&handle)
    }

    pub fn get_mut(&mut self, handle: u32) -> Option<&mut JavaThread> {
        self.threads.get_mut(&handle)
    }

    pub fn current_thread_id(&self) -> u32 {
        // In a real multi-threaded implementation, this would use thread-local storage
        // For now, return the first thread or 0
        self.threads.values().next().map(|t| t.id).unwrap_or(0)
    }
}

/// Spawn a new VM thread to execute a method.
/// This is the entry point for Thread.start().
#[allow(dead_code)]
pub fn spawn_thread(
    vm: Arc<Mutex<Vm>>,
    thread_id: u32,
    method_idx: u32,
    args: Vec<u32>,
) -> thread::JoinHandle<Result<crate::Outcome, VmError>> {
    thread::spawn(move || {
        let mut vm = vm.lock().unwrap();
        // Set the current thread
        set_current_thread(&mut vm, thread_id);
        // Execute the method
        let dex = vm.dex.clone();
        let mref = dex.methods.get(method_idx as usize);
        if let Some(mref) = mref {
            let proto = dex.protos.get(mref.proto_index);
            if let Some(proto) = proto {
                let sig = crate::signature(&proto.parameters, &proto.return_type);
                let method = vm.find_method(&mref.class_type, &mref.name, &sig);
                if let Some(method) = method {
                    return vm.exec_method(&method, &sig, &args, 0);
                }
            }
        }
        Err(VmError::NoSuchMethod("thread target method not found".into()))
    })
}

/// Set the current thread ID in the VM (for Thread.currentThread()).
/// This would normally use thread-local storage.
#[allow(dead_code)]
pub fn set_current_thread(vm: &mut Vm, thread_id: u32) {
    vm.current_thread = thread_id;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_monitor_enter_exit() {
        let mut monitor = MonitorState::new();
        let thread_id = 1;

        // Enter multiple times (reentrant)
        monitor.enter(thread_id);
        assert_eq!(monitor.lock_count(), 1);
        monitor.enter(thread_id);
        assert_eq!(monitor.lock_count(), 2);
        monitor.enter(thread_id);
        assert_eq!(monitor.lock_count(), 3);

        // Exit multiple times
        assert!(!monitor.exit(thread_id).unwrap());
        assert_eq!(monitor.lock_count(), 2);
        assert!(!monitor.exit(thread_id).unwrap());
        assert_eq!(monitor.lock_count(), 1);
        assert!(monitor.exit(thread_id).unwrap());
        assert_eq!(monitor.lock_count(), 0);
    }

    #[test]
    fn test_monitor_illegal_exit() {
        let mut monitor = MonitorState::new();
        let thread_id = 1;
        let other_thread = 2;

        monitor.enter(thread_id);
        assert_eq!(monitor.lock_count(), 1);

        // Other thread tries to exit - should fail
        assert!(monitor.exit(other_thread).is_err());
    }

    #[test]
    fn test_monitor_notify_unlocked_ok() {
        let mut monitor = MonitorState::new();
        // notify/notify_all on an unlocked monitor must not error (lenient check: count == 0).
        assert!(monitor.notify(1).is_ok());
        assert!(monitor.notify_all(1).is_ok());
        assert_eq!(monitor.lock_count(), 0);
    }

    #[test]
    fn test_monitor_wait_timeout() {
        let mut monitor = MonitorState::new();
        let thread_id = 1;
        monitor.enter(thread_id);
        // wait() with a short timeout returns false (timed out) when nobody notifies.
        let notified = monitor.wait(thread_id, Some(50), None).unwrap();
        assert!(!notified);
        assert_eq!(monitor.lock_count(), 1);
        monitor.exit(thread_id).unwrap();
    }
}