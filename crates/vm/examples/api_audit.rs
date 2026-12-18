//! Dump the registered bootstrap/framework API surface as TSV:
//! class <TAB> superclass <TAB> method <TAB> signature
//! Classes with no methods still emit one row with empty method.
//! Used by docs/api-android2.md measurements against the real
//! Froyo framework.jar/core.jar DEX.

use android2_vm::Vm;

fn main() {
    let vm = Vm::empty();
    for (class, superclass, methods) in vm.registered_api() {
        let superclass = superclass.unwrap_or_default();
        if methods.is_empty() {
            println!("{class}\t{superclass}\t\t");
        }
        for (name, signature) in methods {
            println!("{class}\t{superclass}\t{name}\t{signature}");
        }
    }
}
