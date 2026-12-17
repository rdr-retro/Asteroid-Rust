use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::exit;
use std::time::{Duration, Instant};

use android2_init::{ExecError, Init, InitRc};

const BOOT_TRIGGERS: [&str; 4] = ["early-boot", "init", "boot", "late-init"];

fn usage() -> ! {
    eprintln!("usage: android2-init [--rc <init.rc>] [--root <dir>] [--timeout <secs>]");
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

fn main() {
    let mut rc_path = PathBuf::from("/etc/init.rc");
    let mut root = PathBuf::from("/");
    let mut timeout: u64 = 10;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--rc" => rc_path = PathBuf::from(args.next().unwrap_or_else(|| usage())),
            "--root" => root = PathBuf::from(args.next().unwrap_or_else(|| usage())),
            "--timeout" => {
                timeout = args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| usage())
            }
            "--help" | "-h" => {
                println!("usage: android2-init [--rc <init.rc>] [--root <dir>] [--timeout <secs>]");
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

    let deadline = Instant::now() + Duration::from_secs(timeout);
    while Instant::now() < deadline {
        let names: Vec<String> = init.running.keys().cloned().collect();
        let mut all_gone = true;
        for name in names {
            let Some(child) = init.running.get_mut(&name) else {
                continue;
            };
            match child.try_wait() {
                Ok(Some(status)) => {
                    println!("init: service {} exited: {}", name, status);
                    init.running.remove(&name);
                }
                Ok(None) => all_gone = false,
                Err(e) => {
                    eprintln!("init: wait {}: {}", name, e);
                    all_gone = false;
                }
            }
        }
        if all_gone {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    for name in init.running.keys() {
        println!("init: service {} still running, stopping", name);
    }
    println!("init: done ({} log lines)", init.log.len());
}