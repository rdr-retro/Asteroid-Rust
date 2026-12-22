//! Parser for Android `init.rc` files (Phase 5 of the Android 2.0 -> Rust
//! port).
//!
//! Mirrors `system/core/init`'s `init_parser.cpp`: an `init.rc` file is a
//! sequence of `on <trigger>` / `service <name> <path> [args...]` sections,
//! each followed by indented commands (`export`, `setprop`, `symlink`,
//! `mkdir`, `mount`, `write`, `chown`, `chmod`, `copy`, …).

use std::collections::HashMap;
use std::collections::HashSet;
use std::ffi::CString;
use std::fs;
use std::path::{Path, PathBuf};

/// A parsed `init.rc` file.
#[derive(Debug, Clone, Default)]
pub struct InitRc {
    /// Actions keyed by trigger, in file order.
    pub actions: Vec<Action>,
    /// Services, in file order.
    pub services: Vec<Service>,
}

/// An `on <trigger>` action: a list of commands run when the trigger fires.
#[derive(Debug, Clone, Default)]
pub struct Action {
    pub trigger: String,
    pub commands: Vec<Command>,
}

/// A `service <name> <path> [args...]` definition plus its commands.
#[derive(Debug, Clone, Default)]
pub struct Service {
    pub name: String,
    pub path: String,
    pub args: Vec<String>,
    pub class: Option<String>,
    pub disabled: bool,
    pub oneshot: bool,
    pub commands: Vec<Command>,
}

/// A single init command.
#[derive(Debug, Clone)]
pub enum Command {
    Export { var: String, value: String },
    SetProp { key: String, value: String },
    Symlink { target: String, link: String },
    Mkdir { path: String, mode: Option<u32>, uid: Option<String>, gid: Option<String> },
    Mount { fs_type: String, device: String, mount_point: String, options: Vec<String> },
    Write { path: String, content: String },
    Chown { path: String, uid: String, gid: String },
    Chmod { path: String, mode: u32 },
    Copy { src: String, dst: String },
    /// Start a previously defined service (`start <name>`).
    Start { name: String },
    /// Restart a running service (`restart <name>`).
    Restart { name: String },
    /// Start all services of a class (`class_start <class>`).
    ClassStart { class: String },
    /// Fire an init action (`trigger <trigger>`).
    Trigger { trigger: String },
    /// Any command not (yet) modelled explicitly.
    Other { verb: String, args: Vec<String> },
}

/// Error while parsing an `init.rc` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// A command appeared outside of any `on`/`service` section.
    CommandOutsideSection { line: usize, text: String },
    /// Unknown or malformed command.
    MalformedCommand { line: usize, text: String, reason: String },
}

impl InitRc {
    /// Parse an `init.rc` file from a string.
    pub fn parse(input: &str) -> Result<Self, ParseError> {
        let mut rc = InitRc::default();
        let mut current_action: Option<&mut Action> = None;
        let mut current_service: Option<&mut Service> = None;

        for (line_no, raw) in input.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if let Some(trigger) = line.strip_prefix("on ") {
                current_service = None;
                current_action = Some(rc.push_action(trigger.trim().to_string()));
                continue;
            }

            if let Some(rest) = line.strip_prefix("service ") {
                current_action = None;
                let mut parts = rest.split_whitespace();
                let name = parts.next().ok_or_else(|| ParseError::MalformedCommand {
                    line: line_no + 1,
                    text: line.to_string(),
                    reason: "missing service name".to_string(),
                })?;
                let path = parts.next().ok_or_else(|| ParseError::MalformedCommand {
                    line: line_no + 1,
                    text: line.to_string(),
                    reason: "missing service path".to_string(),
                })?;
                let args: Vec<String> = parts.map(|s| s.to_string()).collect();
                current_service = Some(rc.push_service(
                    name.to_string(),
                    path.to_string(),
                    args,
                ));
                continue;
            }

            // A command: belongs to the innermost open section (service wins
            // over action, mirroring init's scoping).
            if let Some(service) = current_service.as_mut() {
                // Service attributes are not commands.
                if let Some(class) = line.strip_prefix("class ") {
                    service.class = Some(class.trim().to_string());
                    continue;
                }
                if line == "disabled" {
                    service.disabled = true;
                    continue;
                }
                if line == "oneshot" {
                    service.oneshot = true;
                    continue;
                }
                service.commands.push(parse_command(line_no + 1, line)?);
                continue;
            }
            if let Some(action) = current_action.as_mut() {
                action.commands.push(parse_command(line_no + 1, line)?);
                continue;
            }

            return Err(ParseError::CommandOutsideSection {
                line: line_no + 1,
                text: line.to_string(),
            });
        }

        Ok(rc)
    }

    fn push_action(&mut self, trigger: String) -> &mut Action {
        self.actions.push(Action {
            trigger,
            commands: Vec::new(),
        });
        self.actions.last_mut().unwrap()
    }

    fn push_service(&mut self, name: String, path: String, args: Vec<String>) -> &mut Service {
        self.services.push(Service {
            name,
            path,
            args,
            class: None,
            disabled: false,
            oneshot: false,
            commands: Vec::new(),
        });
        self.services.last_mut().unwrap()
    }
}

fn parse_command(line_no: usize, line: &str) -> Result<Command, ParseError> {
    let mut parts = line.split_whitespace();
    let verb = parts.next().ok_or_else(|| ParseError::MalformedCommand {
        line: line_no,
        text: line.to_string(),
        reason: "empty command".to_string(),
    })?;

    let args: Vec<&str> = parts.collect();

    macro_rules! need {
        ($n:expr, $what:expr) => {{
            if args.len() < $n {
                return Err(ParseError::MalformedCommand {
                    line: line_no,
                    text: line.to_string(),
                    reason: format!("expected at least {} args, got {}", $n, args.len()),
                });
            }
        }};
    }

    Ok(match verb {
        "export" => {
            need!(2, "export");
            Command::Export {
                var: args[0].to_string(),
                value: args[1].to_string(),
            }
        }
        "setprop" => {
            need!(2, "setprop");
            Command::SetProp {
                key: args[0].to_string(),
                value: args[1].to_string(),
            }
        }
        "symlink" => {
            need!(2, "symlink");
            Command::Symlink {
                target: args[0].to_string(),
                link: args[1].to_string(),
            }
        }
        "mkdir" => {
            need!(1, "mkdir");
            // mkdir <path> [mode] [uid] [gid]  (mode is octal in init.rc)
            let path = args[0].to_string();
            let mode = args
                .get(1)
                .and_then(|s| u32::from_str_radix(s, 8).ok());
            let uid = args.get(2).map(|s| s.to_string());
            let gid = args.get(3).map(|s| s.to_string());
            Command::Mkdir {
                path,
                mode,
                uid,
                gid,
            }
        }
        "mount" => {
            need!(3, "mount");
            Command::Mount {
                fs_type: args[0].to_string(),
                device: args[1].to_string(),
                mount_point: args[2].to_string(),
                options: args[3..].iter().map(|s| s.to_string()).collect(),
            }
        }
        "write" => {
            need!(2, "write");
            Command::Write {
                path: args[0].to_string(),
                content: args[1..].join(" "),
            }
        }
        "chown" => {
            need!(3, "chown");
            // chown <owner> <group> <path>
            Command::Chown {
                path: args[2].to_string(),
                uid: args[0].to_string(),
                gid: args[1].to_string(),
            }
        }
        "chmod" => {
            need!(2, "chmod");
            // chmod <mode> <path>  (mode is octal in init.rc)
            let mode = u32::from_str_radix(args[0], 8)
                .map_err(|_| ParseError::MalformedCommand {
                    line: line_no,
                    text: line.to_string(),
                    reason: "invalid mode".to_string(),
                })?;
            Command::Chmod {
                path: args[1].to_string(),
                mode,
            }
        }
        "copy" => {
            need!(2, "copy");
            Command::Copy {
                src: args[0].to_string(),
                dst: args[1].to_string(),
            }
        }
        "start" => {
            need!(1, "start");
            Command::Start {
                name: args[0].to_string(),
            }
        }
        "restart" => {
            need!(1, "restart");
            Command::Restart {
                name: args[0].to_string(),
            }
        }
        "trigger" => {
            need!(1, "trigger");
            Command::Trigger {
                trigger: args[0].to_string(),
            }
        }
        "class_start" => {
            need!(1, "class_start");
            Command::ClassStart {
                class: args[0].to_string(),
            }
        }
        _ => Command::Other {
            verb: verb.to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
        },
    })
}

/// Error while executing an init command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecError {
    Io(String),
    TriggerNotFound(String),
    ServiceNotFound(String),
}

/// The init executor: runs parsed `init.rc` actions and services against a
/// root directory (so it is testable without touching the real filesystem).
/// Services started via `start <name>` are spawned as child processes whose
/// paths are resolved under `root`.
#[derive(Debug)]
pub struct Init {
    pub rc: InitRc,
    /// All file paths are resolved under this root.
    pub root: PathBuf,
    pub env: std::collections::HashMap<String, String>,
    pub props: std::collections::HashMap<String, String>,
    /// Services started via `start <name>`.
    pub started: HashSet<String>,
    /// Services currently running as child processes.
    pub running: HashMap<String, std::process::Child>,
    /// Log of executed commands (for testing).
    pub log: Vec<String>,
    property_depth: usize,
}

impl Init {
    pub fn new(rc: InitRc, root: impl Into<PathBuf>) -> Self {
        Self {
            rc,
            root: root.into(),
            env: std::collections::HashMap::new(),
            props: std::collections::HashMap::new(),
            started: HashSet::new(),
            running: HashMap::new(),
            log: Vec::new(),
            property_depth: 0,
        }
    }

    /// Names of services that are not disabled and therefore eligible to be
    /// started automatically (e.g. via `class_start` or at boot).
    pub fn startable_services(&self) -> Vec<String> {
        self.rc
            .services
            .iter()
            .filter(|s| !s.disabled)
            .map(|s| s.name.clone())
            .collect()
    }

    /// Resolve a path under the init root.
    fn resolve(&self, p: &str) -> PathBuf {
        let path = Path::new(p);
        if path.is_absolute() {
            self.root.join(p.trim_start_matches('/'))
        } else {
            self.root.join(p)
        }
    }

    fn property_trigger_matches(trigger: &str, key: &str, value: &str) -> bool {
    let Some(rest) = trigger.strip_prefix("property:") else {
        return false;
    };
    match rest.split_once('=') {
        Some((trigger_key, trigger_value)) => trigger_key == key && trigger_value == value,
        None => rest == key,
    }
}

    /// Get the current value of a property, if set.
    pub fn get_prop(&self, key: &str) -> Option<&str> {
        self.props.get(key).map(String::as_str)
    }

    /// Set a property and fire matching property triggers.
    pub fn set_prop(&mut self, key: &str, value: &str) -> Result<(), ExecError> {
        self.props.insert(key.to_string(), value.to_string());
        self.log.push(format!("setprop {}={}", key, value));
        if self.property_depth >= 32 {
            return Ok(());
        }
        self.property_depth += 1;
        let matching: Vec<String> = self
            .rc
            .actions
            .iter()
            .filter(|action| Self::property_trigger_matches(&action.trigger, key, value))
            .map(|action| action.trigger.clone())
            .collect();
        let mut result = Ok(());
        for trigger in matching {
            if let Err(e) = self.run_action(&trigger) {
                result = Err(e);
                break;
            }
        }
        self.property_depth -= 1;
        result
    }

    /// Run every command of the action with the given trigger.
    pub fn run_action(&mut self, trigger: &str) -> Result<(), ExecError> {
        let commands = self
            .rc
            .actions
            .iter()
            .find(|a| a.trigger == trigger)
            .map(|a| a.commands.clone())
            .ok_or_else(|| ExecError::TriggerNotFound(trigger.to_string()))?;
        for cmd in commands {
            self.run_command(&cmd)?;
        }
        Ok(())
    }

    /// Run every command of the named service.
    pub fn run_service(&mut self, name: &str) -> Result<(), ExecError> {
        let commands = self
            .rc
            .services
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.commands.clone())
            .ok_or_else(|| ExecError::ServiceNotFound(name.to_string()))?;
        for cmd in commands {
            self.run_command(&cmd)?;
        }
        Ok(())
    }

    /// Spawn the service's binary as a child process and mark it started.
    fn spawn_service(&mut self, name: &str) -> Result<(), ExecError> {
        let service = self
            .rc
            .services
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| ExecError::ServiceNotFound(name.to_string()))?;
        if self.running.contains_key(name) {
            return Ok(());
        }
        let mut cmd = std::process::Command::new(self.resolve(&service.path));
        cmd.args(&service.args)
            .current_dir(&self.root)
            .envs(self.env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let child = cmd
            .spawn()
            .map_err(|e| ExecError::Io(format!("spawn {}: {}", name, e)))?;
        self.running.insert(name.to_string(), child);
        self.started.insert(name.to_string());
        self.log.push(format!("start {}", name));
        Ok(())
    }

    /// Stop a running service by killing its child process.
    pub fn stop_service(&mut self, name: &str) -> Result<(), ExecError> {
        if let Some(mut child) = self.running.remove(name) {
            let _ = child.kill();
            let _ = child.wait();
        }
        if self.started.remove(name) {
            self.log.push(format!("stop {}", name));
            return Ok(());
        }
        Err(ExecError::ServiceNotFound(name.to_string()))
    }

    /// Restart any started, non-oneshot, non-disabled service whose child has
    /// exited. Returns the names of services that were restarted.
    pub fn restart_dead_services(&mut self) -> Vec<String> {
        let mut restarted: Vec<String> = Vec::new();
        let to_restart: Vec<String> = self
            .rc
            .services
            .iter()
            .filter(|s| !s.disabled && !s.oneshot)
            .filter(|s| self.started.contains(&s.name) && !self.running.contains_key(&s.name))
            .map(|s| s.name.clone())
            .collect();
        for name in to_restart {
            if self.spawn_service(&name).is_ok() {
                restarted.push(name.clone());
                self.log.push(format!("restart {name}"));
            }
        }
        restarted
    }

    /// Reap any exited child processes. Returns (name, exit_status) for each
    /// service that exited.
    pub fn reap_children(&mut self) -> Vec<(String, std::process::ExitStatus)> {
        let mut exited: Vec<(String, std::process::ExitStatus)> = Vec::new();
        let names: Vec<String> = self.running.keys().cloned().collect();
        for name in names {
            let Some(child) = self.running.get_mut(&name) else {
                continue;
            };
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.log.push(format!("service {} exited: {}", name, status));
                    self.running.remove(&name);
                    exited.push((name, status));
                }
                Ok(None) => {}
                Err(_) => {
                    self.running.remove(&name);
                }
            }
        }
        exited
    }

    pub fn run_command(&mut self, cmd: &Command) -> Result<(), ExecError> {
        match cmd {
            Command::Export { var, value } => {
                self.env.insert(var.clone(), value.clone());
                self.log.push(format!("export {}={}", var, value));
            }
            Command::SetProp { key, value } => {
                self.set_prop(key, value)?;
            }
            Command::Symlink { target, link } => {
                let dst = self.resolve(link);
                if let Some(parent) = dst.parent() {
                    fs::create_dir_all(parent).map_err(|e| ExecError::Io(e.to_string()))?;
                }
                if dst.exists() {
                    fs::remove_file(&dst).ok();
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::symlink;
                    symlink(target, &dst).map_err(|e| ExecError::Io(e.to_string()))?;
                }
                #[cfg(not(unix))]
                {
                    let _ = target;
                }
                self.log.push(format!("symlink {} -> {}", target, link));
            }
            Command::Mkdir { path, mode, .. } => {
                let dst = self.resolve(path);
                fs::create_dir_all(&dst).map_err(|e| ExecError::Io(e.to_string()))?;
                if let Some(mode) = mode {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let perms = fs::Permissions::from_mode(*mode);
                        fs::set_permissions(&dst, perms)
                            .map_err(|e| ExecError::Io(e.to_string()))?;
                    }
                }
                self.log.push(format!("mkdir {}", path));
            }
            Command::Mount { fs_type, device, mount_point, options } => {
            let target = self.resolve(mount_point);
            mount_device(fs_type, device, &target, options)?;
            self.log.push(format!(
                "mount {} {} {} {}",
                fs_type,
                device,
                mount_point,
                options.join(",")
            ));
        }
            Command::Write { path, content } => {
                let dst = self.resolve(path);
                if let Some(parent) = dst.parent() {
                    fs::create_dir_all(parent).map_err(|e| ExecError::Io(e.to_string()))?;
                }
                fs::write(&dst, content).map_err(|e| ExecError::Io(e.to_string()))?;
                self.log.push(format!("write {}", path));
            }
            Command::Chown { path, uid, gid } => {
            #[cfg(unix)]
            {
                let uid_id = resolve_uid(uid)?;
                let gid_id = resolve_gid(gid)?;
                let dst = self.resolve(path);
                chown_path(&dst, uid_id, gid_id)?;
                self.log.push(format!("chown {} {} {}", uid, gid, path));
            }
            #[cfg(not(unix))]
            {
                let _ = (path, uid, gid);
                self.log.push(format!("chown {} {} {}", uid, gid, path));
            }
        }
            Command::Chmod { path, mode } => {
                let dst = self.resolve(path);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let perms = fs::Permissions::from_mode(*mode);
                    fs::set_permissions(&dst, perms)
                        .map_err(|e| ExecError::Io(e.to_string()))?;
                }
                #[cfg(not(unix))]
                {
                    let _ = (&dst, mode);
                }
                self.log.push(format!("chmod {} {:o}", path, mode));
            }
            Command::Copy { src, dst } => {
                let s = self.resolve(src);
                let d = self.resolve(dst);
                if let Some(parent) = d.parent() {
                    fs::create_dir_all(parent).map_err(|e| ExecError::Io(e.to_string()))?;
                }
                fs::copy(&s, &d).map_err(|e| ExecError::Io(e.to_string()))?;
                self.log.push(format!("copy {} -> {}", src, dst));
            }
            Command::Start { name } => {
                self.spawn_service(name)?;
            }
            Command::Restart { name } => {
                let _ = self.stop_service(name);
                self.spawn_service(name)?;
            }
            Command::Trigger { trigger } => {
                self.run_action(trigger)?;
                self.log.push(format!("trigger {}", trigger));
            }
            Command::ClassStart { class } => {
                let names: Vec<String> = self
                    .rc
                    .services
                    .iter()
                    .filter(|s| s.class.as_deref() == Some(class) && !s.disabled)
                    .map(|s| s.name.clone())
                    .collect();
                for name in names {
                    self.spawn_service(&name)?;
                }
                self.log.push(format!("class_start {}", class));
            }
            Command::Other { verb, args } => {
                self.log.push(format!("{} {}", verb, args.join(" ")));
            }
        }
        Ok(())
    }
}

impl Drop for Init {
    fn drop(&mut self) {
        for (_name, mut child) in self.running.drain() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(unix)]
extern "C" {
    fn getgrnam(name: *const libc::c_char) -> *mut libc::group;
}

#[cfg(unix)]
fn cstring_path(path: &Path) -> Result<CString, ExecError> {
    CString::new(path.to_string_lossy().as_bytes()).map_err(|e| ExecError::Io(e.to_string()))
}

#[cfg(unix)]
fn resolve_id(spec: &str, is_group: bool) -> Result<u32, ExecError> {
    if spec == "-1" {
        return Ok(u32::MAX);
    }
    if let Ok(id) = spec.parse::<u32>() {
        return Ok(id);
    }
    let c_name = CString::new(spec).map_err(|e| ExecError::Io(e.to_string()))?;
    let id: u32 = unsafe {
        if is_group {
            let entry = getgrnam(c_name.as_ptr());
            if entry.is_null() {
                return Err(ExecError::Io(format!("unknown group {}", spec)));
            }
            (*entry).gr_gid
        } else {
            let entry = libc::getpwnam(c_name.as_ptr());
            if entry.is_null() {
                return Err(ExecError::Io(format!("unknown user {}", spec)));
            }
            (*entry).pw_uid
        }
    };
    Ok(id)
}

#[cfg(unix)]
fn resolve_uid(spec: &str) -> Result<libc::uid_t, ExecError> {
    Ok(resolve_id(spec, false)? as libc::uid_t)
}

#[cfg(unix)]
fn resolve_gid(spec: &str) -> Result<libc::gid_t, ExecError> {
    Ok(resolve_id(spec, true)? as libc::gid_t)
}

#[cfg(unix)]
fn chown_path(path: &Path, uid: u32, gid: u32) -> Result<(), ExecError> {
    let c_path = cstring_path(path)?;
    let rc = unsafe { libc::chown(c_path.as_ptr(), uid as libc::uid_t, gid as libc::gid_t) };
    if rc != 0 {
        return Err(ExecError::Io(format!(
            "chown {}: {}",
            path.display(),
            std::io::Error::last_os_error()
        )));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn mount_device(
    fs_type: &str,
    device: &str,
    mount_point: &Path,
    options: &[String],
) -> Result<(), ExecError> {
    let mut flags: libc::c_ulong = 0;
    let mut data: Vec<String> = Vec::new();
    for option in options {
        match option.as_str() {
            "ro" => flags |= libc::MS_RDONLY,
            "nosuid" => flags |= libc::MS_NOSUID,
            "nodev" => flags |= libc::MS_NODEV,
            "noexec" => flags |= libc::MS_NOEXEC,
            "noatime" => flags |= libc::MS_NOATIME,
            "remount" => flags |= libc::MS_REMOUNT,
            "bind" => flags |= libc::MS_BIND,
            "recursive" => flags |= libc::MS_REC,
            _ => data.push(option.clone()),
        }
    }
    let data = if data.is_empty() {
        String::new()
    } else {
        data.join(",")
    };
    let c_fs = CString::new(fs_type).map_err(|e| ExecError::Io(e.to_string()))?;
    let c_device = CString::new(device).map_err(|e| ExecError::Io(e.to_string()))?;
    let c_target = cstring_path(mount_point)?;
    let c_data = CString::new(data).map_err(|e| ExecError::Io(e.to_string()))?;
    let rc = unsafe {
        libc::mount(
            c_device.as_ptr(),
            c_target.as_ptr(),
            c_fs.as_ptr(),
            flags,
            c_data.as_ptr() as *const libc::c_void,
        )
    };
    if rc != 0 {
        return Err(ExecError::Io(format!(
            "mount {} on {}: {}",
            device,
            mount_point.display(),
            std::io::Error::last_os_error()
        )));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn mount_device(
    _fs_type: &str,
    _device: &str,
    _mount_point: &Path,
    _options: &[String],
) -> Result<(), ExecError> {
    Err(ExecError::Io(
        "mount is only implemented on Linux".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
# comment
on init
    sysclktz 0
    loglevel 3
    export PATH /sbin:/system/bin

service adbd /sbin/adbd
    socket adbd stream 660 system system

on boot
    mkdir /data 0771 system system
    mount tmpfs tmpfs /data size=4m
    write /proc/sys/kernel/panic_on_oops 1
    chown system system /data
    chmod 0771 /data
    copy /src /dst
    unknowncmd foo bar
"#;

    #[test]
    fn parses_actions_and_commands() {
        let rc = InitRc::parse(SAMPLE).unwrap();
        assert_eq!(rc.actions.len(), 2);
        assert_eq!(rc.actions[0].trigger, "init");
        assert_eq!(rc.actions[0].commands.len(), 3);
        assert_eq!(rc.actions[1].trigger, "boot");
        assert_eq!(rc.actions[1].commands.len(), 7);
    }

    #[test]
    fn parses_services_and_args() {
        let rc = InitRc::parse(SAMPLE).unwrap();
        assert_eq!(rc.services.len(), 1);
        let s = &rc.services[0];
        assert_eq!(s.name, "adbd");
        assert_eq!(s.path, "/sbin/adbd");
        assert_eq!(s.commands.len(), 1);
    }

    #[test]
    fn command_variants() {
        let rc = InitRc::parse(SAMPLE).unwrap();
        let init_cmds = &rc.actions[0].commands;
        assert!(matches!(
            init_cmds[0].clone(),
            Command::Other { verb, .. } if verb == "sysclktz"
        ));
        assert!(matches!(
            init_cmds[1].clone(),
            Command::Other { verb, .. } if verb == "loglevel"
        ));
        assert!(matches!(
            init_cmds[2].clone(),
            Command::Export { var, value } if var == "PATH" && value == "/sbin:/system/bin"
        ));

        let boot_cmds = &rc.actions[1].commands;
        assert!(matches!(
            boot_cmds[0].clone(),
            Command::Mkdir { path, mode: Some(0o771), .. } if path == "/data"
        ));
        assert!(matches!(
            boot_cmds[1].clone(),
            Command::Mount { ref fs_type, ref device, ref mount_point, .. }
                if fs_type == "tmpfs" && device == "tmpfs" && mount_point == "/data"
        ));
        assert!(matches!(
            boot_cmds[2].clone(),
            Command::Write { ref path, ref content } if path == "/proc/sys/kernel/panic_on_oops" && content == "1"
        ));
        assert!(matches!(
            boot_cmds[3].clone(),
            Command::Chown { ref path, ref uid, ref gid } if path == "/data" && uid == "system" && gid == "system"
        ));
        assert!(matches!(
            boot_cmds[4].clone(),
            Command::Chmod { ref path, mode } if path == "/data" && mode == 0o771
        ));
        assert!(matches!(
            boot_cmds[5].clone(),
            Command::Copy { ref src, ref dst } if src == "/src" && dst == "/dst"
        ));
        assert!(matches!(
            boot_cmds[6].clone(),
            Command::Other { ref verb, ref args } if verb == "unknowncmd" && *args == ["foo".to_string(), "bar".to_string()]
        ));
    }

    #[test]
    fn service_command() {
        let rc = InitRc::parse(SAMPLE).unwrap();
        assert!(matches!(
            rc.services[0].commands[0].clone(),
            Command::Other { ref verb, .. } if verb == "socket"
        ));
    }

    #[test]
    fn rejects_command_outside_section() {
        let bad = "export FOO bar\n";
        assert!(matches!(
            InitRc::parse(bad),
            Err(ParseError::CommandOutsideSection { .. })
        ));
    }

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("init-test-{}", name));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn executor_run_action_export_and_setprop() {
        let rc = InitRc::parse(
            "on boot\nexport FOO bar\nsetprop ro.build.version 2.0\n",
        )
        .unwrap();
        let root = temp_root("export");
        let mut init = Init::new(rc, &root);
        assert!(init.run_action("boot").is_ok());
        assert_eq!(init.env.get("FOO"), Some(&"bar".to_string()));
        assert_eq!(init.props.get("ro.build.version"), Some(&"2.0".to_string()));
    }

    #[test]
    fn executor_run_action_write_mkdir_chmod_copy() {
        let rc = InitRc::parse(
            "on boot\nmkdir /data 0771\nwrite /data/foo.txt hello\nchmod 0644 /data/foo.txt\ncopy /data/foo.txt /data/foo.bak\n",
        )
        .unwrap();
        let root = temp_root("write");
        let mut init = Init::new(rc, &root);
        assert!(init.run_action("boot").is_ok());
        let data = init.root.join("data");
        assert!(data.is_dir());
        let foo = data.join("foo.txt");
        assert!(foo.is_file());
        assert_eq!(fs::read_to_string(&foo).unwrap(), "hello");
        let bak = data.join("foo.bak");
        assert!(bak.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = foo.metadata().unwrap().permissions();
            assert_eq!(perms.mode() & 0o777, 0o644);
        }
    }

    #[test]
    fn executor_run_action_symlink() {
        let rc = InitRc::parse("on boot\nsymlink system/etc etc\n").unwrap();
        let root = temp_root("symlink");
        let mut init = Init::new(rc, &root);
        assert!(init.run_action("boot").is_ok());
        #[cfg(unix)]
        {
            let etc = init.root.join("etc");
            assert!(etc.is_symlink());
            assert_eq!(etc.read_link().unwrap(), Path::new("system/etc"));
        }
    }

    #[test]
    fn executor_run_service() {
        let rc = InitRc::parse(
            "service adbd /sbin/adbd\nexport ADBD_STARTED 1\n",
        )
        .unwrap();
        let root = temp_root("service");
        let mut init = Init::new(rc, &root);
        assert!(init.run_service("adbd").is_ok());
        assert_eq!(init.env.get("ADBD_STARTED"), Some(&"1".to_string()));
    }

    #[test]
    fn executor_trigger_not_found() {
        let rc = InitRc::parse("on boot\nexport A 1\n").unwrap();
        let root = temp_root("notfound");
        let mut init = Init::new(rc, &root);
        assert_eq!(
            init.run_action("nosuch"),
            Err(ExecError::TriggerNotFound("nosuch".to_string()))
        );
    }

    #[test]
    fn executor_service_not_found() {
        let rc = InitRc::parse("service a /bin/a\n").unwrap();
        let root = temp_root("svcnotfound");
        let mut init = Init::new(rc, &root);
        assert_eq!(
            init.run_service("nosuch"),
            Err(ExecError::ServiceNotFound("nosuch".to_string()))
        );
    }

    #[test]
    fn executor_start_service() {
        let root = temp_root("start");
        let _script = sleep_script(&root, "adbd");
        let rc = InitRc::parse(
            "service adbd /bin/adbd\n",
        )
        .unwrap();
        let mut init = Init::new(rc, &root);
        assert!(init.run_command(&Command::Start {
            name: "adbd".to_string(),
        }).is_ok());
        assert!(init.started.contains("adbd"));
    }

    #[test]
    fn executor_start_unknown_service() {
        let rc = InitRc::parse("").unwrap();
        let root = temp_root("startunk");
        let mut init = Init::new(rc, &root);
        assert_eq!(
            init.run_command(&Command::Start {
                name: "nosuch".to_string(),
            }),
            Err(ExecError::ServiceNotFound("nosuch".to_string()))
        );
    }

    #[test]
    fn executor_trigger_runs_action() {
        let rc = InitRc::parse(
            "on boot\nexport A 1\nsetprop ro.test 2\n",
        )
        .unwrap();
        let root = temp_root("trigger");
        let mut init = Init::new(rc, &root);
        assert!(init.run_command(&Command::Trigger {
            trigger: "boot".to_string(),
        }).is_ok());
        assert_eq!(init.env.get("A"), Some(&"1".to_string()));
        assert_eq!(init.props.get("ro.test"), Some(&"2".to_string()));
    }

    #[test]
    fn executor_command_trigger_not_found() {
        let rc = InitRc::parse("").unwrap();
        let root = temp_root("trigunk");
        let mut init = Init::new(rc, &root);
        assert_eq!(
            init.run_command(&Command::Trigger {
                trigger: "nosuch".to_string(),
            }),
            Err(ExecError::TriggerNotFound("nosuch".to_string()))
        );
    }

    #[test]
    fn parse_service_class_attribute() {
        let rc = InitRc::parse(
            "service adbd /sbin/adbd\n    class main\n    disabled\n",
        )
        .unwrap();
        assert_eq!(rc.services[0].class, Some("main".to_string()));
    }

    #[test]
    fn executor_class_start_starts_services_of_class() {
        let root = temp_root("classstart");
        let _a = sleep_script(&root, "a");
        let _b = sleep_script(&root, "b");
        let rc = InitRc::parse(
            "service a /bin/a\n    class main\nservice b /bin/b\n    class main\nservice c /bin/c\n    class other\n",
        )
        .unwrap();
        let mut init = Init::new(rc, &root);
        assert!(init.run_command(&Command::ClassStart {
            class: "main".to_string(),
        }).is_ok());
        assert!(init.started.contains("a"));
        assert!(init.started.contains("b"));
        assert!(!init.started.contains("c"));
    }

    #[test]
    fn executor_class_start_unknown_class() {
        let rc = InitRc::parse("service a /bin/a\n    class main\n").unwrap();
        let root = temp_root("classunk");
        let mut init = Init::new(rc, &root);
        // class_start with no matching services is a no-op, not an error
        assert!(init.run_command(&Command::ClassStart {
            class: "nosuch".to_string(),
        }).is_ok());
        assert!(!init.started.contains("a"));
    }

    #[test]
    fn parse_service_disabled_oneshot() {
        let rc = InitRc::parse(
            "service adbd /sbin/adbd\n    class main\n    disabled\n    oneshot\n",
        )
        .unwrap();
        assert_eq!(rc.services[0].class, Some("main".to_string()));
        assert!(rc.services[0].disabled);
        assert!(rc.services[0].oneshot);
    }

    #[test]
    fn startable_services_excludes_disabled() {
        let rc = InitRc::parse(
            "service a /bin/a\nservice b /bin/b\n    disabled\nservice c /bin/c\n    class main\n",
        )
        .unwrap();
        let init = Init::new(rc, temp_root("startable"));
        let mut startable = init.startable_services();
        startable.sort();
        assert_eq!(startable, vec!["a".to_string(), "c".to_string()]);
    }

    #[test]
    fn class_start_skips_disabled_services() {
        let root = temp_root("classskip");
        let _a = sleep_script(&root, "a");
        let _b = sleep_script(&root, "b");
        let _c = sleep_script(&root, "c");
        let rc = InitRc::parse(
            "service a /bin/a\n    class main\nservice b /bin/b\n    class main\n    disabled\n",
        )
        .unwrap();
        let mut init = Init::new(rc, &root);
        assert!(init.run_command(&Command::ClassStart {
            class: "main".to_string(),
        }).is_ok());
        assert!(init.started.contains("a"));
        assert!(!init.started.contains("b"));
        // start explicitly can still start a disabled service
        assert!(init.run_command(&Command::Start {
            name: "b".to_string(),
        }).is_ok());
        assert!(init.started.contains("b"));
    }

    #[test]
    fn executor_restart_service() {
        let root = temp_root("restart");
        let _script = sleep_script(&root, "adbd");
        let rc = InitRc::parse("service adbd /bin/adbd\n").unwrap();
        let mut init = Init::new(rc, &root);
        assert!(init.run_command(&Command::Start {
            name: "adbd".to_string(),
        }).is_ok());
        assert!(init.run_command(&Command::Restart {
            name: "adbd".to_string(),
        }).is_ok());
        assert!(init.started.contains("adbd"));
    }

    #[test]
    fn executor_restart_unknown_service() {
        let rc = InitRc::parse("").unwrap();
        let root = temp_root("restartunk");
        let mut init = Init::new(rc, &root);
        assert_eq!(
            init.run_command(&Command::Restart {
                name: "nosuch".to_string(),
            }),
            Err(ExecError::ServiceNotFound("nosuch".to_string()))
        );
    }

    fn sleep_script(root: &Path, name: &str) -> PathBuf {
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let script = bin.join(name);
        // Lo escribe otro proceso: si lo escribiera este, un `fork` de otra
        // prueba heredaría el descriptor abierto y `exec` daría ETXTBSY.
        let ok = std::process::Command::new("/bin/sh")
            .args(["-c", "printf '#!/bin/sh\\nsleep 30\\n' > \"$0\" && chmod 755 \"$0\""])
            .arg(&script)
            .status()
            .unwrap();
        assert!(ok.success());
        script
    }

    #[test]
    fn executor_starts_and_stops_service() {
        let root = temp_root("spawn");
        let _script = sleep_script(&root, "sleepy");
        let rc = InitRc::parse("service sleepy /bin/sleepy\n").unwrap();
        let mut init = Init::new(rc, &root);
        assert!(init
            .run_command(&Command::Start {
                name: "sleepy".to_string(),
            })
            .is_ok());
        assert!(init.running.contains_key("sleepy"));
        assert!(init.started.contains("sleepy"));
        assert!(init.log.iter().any(|l| l == "start sleepy"));
        assert!(init.stop_service("sleepy").is_ok());
        assert!(!init.running.contains_key("sleepy"));
        assert!(!init.started.contains("sleepy"));
        assert!(init.log.iter().any(|l| l == "stop sleepy"));
    }

    #[test]
    fn executor_start_missing_binary_errors() {
        let rc = InitRc::parse("service ghost /bin/ghost\n").unwrap();
        let mut init = Init::new(rc, temp_root("ghost"));
        assert!(matches!(
            init.run_command(&Command::Start {
                name: "ghost".to_string(),
            }),
            Err(ExecError::Io(_))
        ));
    }

    #[test]
    fn executor_restart_spawns_again() {
        let root = temp_root("restartspawn");
        let _script = sleep_script(&root, "tick");
        let rc = InitRc::parse("service tick /bin/tick\n").unwrap();
        let mut init = Init::new(rc, &root);
        assert!(init
            .run_command(&Command::Start {
                name: "tick".to_string(),
            })
            .is_ok());
        assert!(init.running.contains_key("tick"));
        assert!(init
            .run_command(&Command::Restart {
                name: "tick".to_string(),
            })
            .is_ok());
        assert!(init.running.contains_key("tick"));
    }
}
