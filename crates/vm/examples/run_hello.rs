use std::process::exit;

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| {
        eprintln!("usage: run_hello <file.dex>");
        exit(2);
    });
    let data = std::fs::read(&path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        exit(1);
    });
    let dex = android2_dex::DexFile::parse(&data).unwrap_or_else(|e| {
        eprintln!("parse error: {e}");
        exit(1);
    });
    let mut vm = android2_vm::Vm::new(dex);
    match vm.call_static("LdalvikExecTest/HelloWorld;", "main", &[0]) {
        Ok(outcome) => {
            print!("{}", vm.output());
            eprintln!("[vm outcome: {outcome:?}]");
        }
        Err(e) => {
            eprintln!("vm error: {e}");
            exit(1);
        }
    }
}
