use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::exit;
use std::time::{Duration, Instant};

use android2_init::{ExecError, Init, InitRc};

const BOOT_TRIGGERS: [&str; 4] = ["early-boot", "init", "boot", "late-init"];
const PROP_SOCKET: &str = "property_service";

fn usage() -> ! {
    eprintln!("usage: android2-init [--rc <init.rc>] [--root <dir>] [--timeout <secs>] [--once]");
    exit(2);
}

fn run_boot_sequence(init: &mut Init) -> Result<(), ExecError> {
    for trigger in BOOT_TRIGGERS {
        println!("init: trigger {trigger}");
        match init.run_action(trigger) {
            Ok(()) => {}
            Err(ExecError::TriggerNotFound(_)) if trigger != "boot" => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn run_once(init: &mut Init, timeout: Option<u64>) -> ! {
    let deadline = timeout.map(|t| Instant::now() + Duration::from_secs(t));
    loop {
        let exited = init.reap_children();
        for (name, status) in &exited {
            println!("init: service {name} exited: {status}");
        }
        if init.running.is_empty() {
            break;
        }
        if let Some(deadline) = deadline {
            if Instant::now() >= deadline {
                eprintln!("init: timeout waiting for services");
                exit(1);
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("init: done ({} log lines)", init.log.len());
    exit(0);
}

fn handle_property_connection(stream: &mut UnixStream, init: &mut Init) -> std::io::Result<()> {
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf)?;
    if n == 0 {
        return Ok(());
    }
    let line = std::str::from_utf8(&buf[..n]).unwrap_or("").trim_end();
    let parts: Vec<&str> = line.split_whitespace().collect();
    let response = match parts.first() {
        Some(&"getprop") if parts.len() >= 2 => init.get_prop(parts[1]).unwrap_or("").to_string(),
        Some(&"setprop") if parts.len() >= 3 => {
            let _ = init.set_prop(parts[1], parts[2]);
            "OK".to_string()
        }
        Some(&"waitforprop") if parts.len() >= 3 => {
            if init.get_prop(parts[1]) == Some(parts[2]) {
                "OK".to_string()
            } else {
                "PENDING".to_string()
            }
        }
        _ => "UNKNOWN".to_string(),
    };
    let _ = stream.write_all(format!("{response}\n").as_bytes());
    Ok(())
}

fn run_daemon(init: &mut Init) {
    let socket_path = init.root.join(PROP_SOCKET);
    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);
    let listener = UnixListener::bind(&socket_path).expect("init: bind property_service");
    listener.set_nonblocking(true).expect("init: nonblock");
    println!("init: property service on {}", socket_path.display());
    println!("init: daemon mode (PID 1)");
    loop {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = handle_property_connection(&mut stream, init);
        }
        let exited = init.reap_children();
        for (name, status) in &exited {
            println!("init: service {name} exited: {status}");
        }
        let restarted = init.restart_dead_services();
        for name in &restarted {
            println!("init: restarted {name}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn main() {
    let mut rc_path = PathBuf::from("/etc/init.rc");
    let mut root = PathBuf::from("/");
    let mut timeout: Option<u64> = None;
    let mut once = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--rc" => rc_path = PathBuf::from(args.next().unwrap_or_else(|| usage())),
            "--root" => root = PathBuf::from(args.next().unwrap_or_else(|| usage())),
            "--timeout" => {
                timeout = args.next().and_then(|v| v.parse().ok());
            }
            "--once" => once = true,
            "--help" | "-h" => {
                println!("usage: android2-init [--rc <init.rc>] [--root <dir>] [--timeout <secs>] [--once]");
                return;
            }
            other => {
                eprintln!("unknown argument: {}", other);
                usage();
            }
        }
    }

    let data = fs::read_to_string(&rc_path).unwrap_or_else(|e| {
        eprintln!("init: cannot read {}: {}", rc_path.display(), e);
        exit(1);
    });
    let rc = InitRc::parse(&data).unwrap_or_else(|e| {
        eprintln!("init: parse error: {:?}", e);
        exit(1);
    });

    let mut init = Init::new(rc, &root);
    if let Err(e) = run_boot_sequence(&mut init) {
        eprintln!("init: boot failed: {:?}", e);
        exit(1);
    }

    if once {
        run_once(&mut init, timeout);
    } else {
        run_daemon(&mut init);
    }
}
