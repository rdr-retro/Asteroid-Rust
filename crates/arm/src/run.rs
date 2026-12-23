//! Motor: caché de código, despachador y puentes entre ARM64 y el sistema.
//!
//! Los dos mundos comparten memoria y direcciones. AAPCS64 y SysV reparten los
//! argumentos casi igual (enteros por un lado, coma flotante por otro y el
//! resto en la pila), así que un solo puente genérico sirve para cualquier
//! función, también las variádicas; solo un `va_list` necesita conversión.

use crate::cpu::Cpu;
use crate::x86::{Asm, Rm::*, RAX, RBP, RBX, RCX, RDI, RDX, RSI};
use crate::{interp, jit};
use std::cell::Cell;
use std::collections::HashMap;
use std::mem::offset_of;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

const CODE: usize = 1 << 30;
const TABLE_BITS: u32 = 15;
const GATES: usize = 1 << 16;
const STACK: usize = 8 << 20;

/// Función del sistema con algún argumento que hay que adaptar.
#[derive(Clone, Copy, Default)]
pub struct Adapt {
    pub f: usize,
    /// Bit k: el argumento k es un puntero a función ARM.
    pub functions: u8,
    /// Bit k: el argumento k es opcional y se quita (puntero nulo).
    pub null: u8,
    /// Argumento que es un `va_list`.
    pub va: Option<u8>,
    /// Argumento de 8 o 16 bits: el código ARM no limpia los bits altos.
    pub narrow: Option<(u8, Narrow)>,
}
#[derive(Clone, Copy)]
pub enum Narrow { U8, I8, U16, I16 }

/// Función del sistema que quiere el estado ARM entero (setjmp, va_list…).
pub type Special = unsafe fn(&mut Cpu);

/// Puerta: su dirección es la que ve el código ARM como función.
#[repr(C, align(16))]
struct Gate {
    kind: usize,
    f: usize,
}

struct Cache {
    map: HashMap<u64, usize>,
    at: *mut u8,
}
unsafe impl Send for Cache {}

struct Engine {
    cache: Mutex<Cache>,
    gates: usize,
    /// Entrada pública de cada puerta: código ARM que salta a ella.
    thunks: usize,
    next_gate: AtomicUsize,
    named: Mutex<HashMap<(usize, usize), u64>>,
    stubs: Mutex<HashMap<u64, usize>>,
    exit: usize,
    enter: unsafe extern "C" fn(*mut Cpu, usize),
    host: unsafe extern "C" fn(usize, *mut Cpu),
    common: usize,
    stop: u64,
    fma: bool,
    /// Diagnóstico: sin JIT, instrucción a instrucción.
    interpret: bool,
}

/// Generación de la caché: al cambiar, cada hilo vacía su tabla.
static EPOCH: AtomicU32 = AtomicU32::new(1);

unsafe fn map(len: usize, prot: i32) -> *mut u8 {
    let p = libc::mmap(std::ptr::null_mut(), len, prot, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE, -1, 0);
    assert!(p != libc::MAP_FAILED, "sin memoria para el traductor ARM");
    p as *mut u8
}

fn engine() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| unsafe { Engine::new() })
}

impl Engine {
    unsafe fn new() -> Engine {
        let base = map(CODE, libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC);
        let mut a = Asm { at: base };
        const SAVED: [u8; 6] = [RBX, RBP, 12, 13, 14, 15];
        let push = |a: &mut Asm, r: u8| { if r > 7 { a.b(0x41); } a.b(0x50 | r & 7) };
        let pop = |a: &mut Asm, r: u8| { if r > 7 { a.b(0x41); } a.b(0x58 | r & 7) };
        const RSP: u8 = 4;

        let enter = a.at as usize;
        for r in SAVED { push(&mut a, r); }
        a.alui(true, 5, R(RSP), 8);
        a.mov(true, RBP, RDI);
        a.ins(0, false, &[0xff], 4, R(RSI), false); // jmp rsi
        let exit = a.at as usize;
        a.alui(true, 0, R(RSP), 8);
        for r in SAVED.iter().rev() { pop(&mut a, *r); }
        a.b(0xc3);

        // host(f, cpu): llama a `f` con los argumentos ARM.
        let host = a.at as usize;
        push(&mut a, RBP);
        push(&mut a, RBX);
        a.alui(true, 5, R(RSP), 136);
        a.mov(true, RBX, RSI);
        a.mov(true, 11, RDI);
        a.load(true, RCX, M(RBX, 31 * 8));
        for k in 0..16 {
            if k < 2 { a.load(true, RAX, M(RBX, (6 + k) * 8)) } else { a.load(true, RAX, M(RCX, (k - 2) * 8)) }
            a.store(true, M(RSP, k * 8), RAX);
        }
        let v = offset_of!(Cpu, v) as i32;
        for k in 0..8 { a.ins(0, false, &[0x0f, 0x10], k as u8, M(RBX, v + k * 16), false); }
        for (k, r) in [RDI, RSI, RDX, RCX, 8, 9].into_iter().enumerate() { a.load(true, r, M(RBX, k as i32 * 8)); }
        a.imm(RAX, 8);
        a.ins(0, false, &[0xff], 2, R(11), false); // call r11
        a.store(true, M(RBX, 0), RAX);
        a.store(true, M(RBX, 8), RDX);
        a.ins(0, false, &[0x0f, 0x11], 0, M(RBX, v), false);
        a.ins(0, false, &[0x0f, 0x11], 1, M(RBX, v + 16), false);
        a.alui(true, 0, R(RSP), 136);
        pop(&mut a, RBX);
        pop(&mut a, RBP);
        a.b(0xc3);

        // Entrada común de los punteros a función que recibe el sistema.
        let common = a.at as usize;
        push(&mut a, RBP);
        a.mov(true, RBP, RSP);
        a.alui(true, 5, R(RSP), 192);
        for (k, r) in [RDI, RSI, RDX, RCX, 8, 9].into_iter().enumerate() { a.store(true, M(RSP, k as i32 * 8), r); }
        for k in 0..8 { a.ins(0, false, &[0x0f, 0x11], k as u8, M(RSP, 64 + k * 16), false); }
        a.mov(true, RDI, 11);
        a.mov(true, RSI, RSP);
        a.lea(true, RDX, M(RSP, 64));
        a.lea(true, RCX, M(RBP, 16));
        a.call_abs(from_host as *const () as usize);
        a.load(true, RAX, M(RSP, 0));
        a.ins(0, false, &[0x0f, 0x10], 0, M(RSP, 64), false);
        a.b(0xc9);
        a.b(0xc3);

        let gates = map(GATES * 16, libc::PROT_READ | libc::PROT_WRITE) as usize;
        let thunks = map(GATES * 16, libc::PROT_READ | libc::PROT_WRITE) as usize;
        Engine {
            cache: Mutex::new(Cache { map: HashMap::new(), at: a.at }),
            gates,
            thunks,
            next_gate: AtomicUsize::new(1),
            named: Mutex::default(),
            stubs: Mutex::default(),
            exit,
            enter: std::mem::transmute(enter),
            host: std::mem::transmute(host),
            common,
            stop: gates as u64,
            interpret: std::env::var_os("ASTEROID_ARM_INTERP").is_some(),
            fma: is_x86_feature_detected!("fma") && is_x86_feature_detected!("lzcnt") && is_x86_feature_detected!("sse4.2"),
        }
    }

    unsafe fn code(&self, pc: u64) -> usize {
        // Un salto a memoria inválida falla aquí, sin el cerrojo cogido: el
        // gestor de señales de la app puede ser código ARM y necesitarlo.
        std::ptr::read_volatile(pc as *const u32);
        let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(h) = c.map.get(&pc) { return *h; }
        let at = c.at;
        assert!((at as usize) < self.exit + CODE - (1 << 20), "caché de código ARM llena");
        let end = {
            let find = |p: u64| if p == pc { Some(at as usize) } else { c.map.get(&p).copied() };
            let env = jit::Env { exit: self.exit, step: step as *const () as usize, lookup: &find, mask: (1 << TABLE_BITS) - 1, fma: self.fma };
            jit::translate(pc, at, &env)
        };
        c.at = ((end as usize + 15) & !15) as *mut u8;
        c.map.insert(pc, at as usize);
        at as usize
    }
}

unsafe extern "C" fn step(c: &mut Cpu, i: u32) -> u64 {
    interp::step(c, i).is_err() as u64
}

/// Para el informe de fallos: bloque ARM que contiene la dirección x86 `at`
/// (si es código traducido) y último estado guardado de este hilo.
pub fn crash_state(at: usize) -> Option<(u64, [u64; 32])> {
    let t = THREAD.get();
    if t.is_null() { return None; }
    let e = engine();
    let block = if (e.exit..e.exit + CODE).contains(&at) {
        e.cache.try_lock().ok().and_then(|c| c.map.iter().filter(|(_, h)| **h <= at).max_by_key(|(_, h)| **h).map(|(pc, _)| *pc))
    } else { None };
    Some((block.unwrap_or(0), unsafe { (*t).cpu.x }))
}

/// Para el perfil de rendimiento: último `pc` ARM guardado por este hilo.
pub fn saved_pc() -> u64 {
    let t = THREAD.get();
    if t.is_null() { 0 } else { unsafe { (*t).cpu.pc } }
}
/// ¿Es `at` código generado por el traductor?
pub fn is_code(at: usize) -> bool {
    let e = engine();
    (e.exit - 4096..e.exit + CODE).contains(&at)
}
/// Bloques traducidos, por dirección: (código x86, `pc` ARM).
pub fn blocks() -> Vec<(usize, u64)> {
    let c = engine().cache.lock().unwrap_or_else(|e| e.into_inner());
    let mut v: Vec<_> = c.map.iter().map(|(pc, h)| (*h, *pc)).collect();
    v.sort_unstable();
    v
}

/// Olvida el código traducido: el programa ha cambiado el suyo.
pub fn invalidate() {
    let mut c = engine().cache.lock().unwrap_or_else(|e| e.into_inner());
    if c.map.is_empty() { return; }
    c.map.clear();
    EPOCH.fetch_add(1, Ordering::SeqCst);
}

// ---- hilos ----

struct Thread {
    cpu: Cpu,
    table: *mut [u64; 2],
    stack: *mut u8,
    epoch: u32,
    tls: Box<[u64; 64]>,
    ending: u32,
}

impl Drop for Thread {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.stack as *mut _, STACK);
            libc::munmap(self.table as *mut _, 16 << TABLE_BITS);
        }
    }
}

thread_local! {
    // Sin destructor: los de las claves de pthread del código ARM se
    // ejecutan cuando los de Rust ya han pasado.
    static THREAD: Cell<*mut Thread> = const { Cell::new(std::ptr::null_mut()) };
}

unsafe extern "C" fn thread_end(p: *mut libc::c_void) {
    let t = p as *mut Thread;
    (*t).ending += 1;
    if (*t).ending < 4 {
        // Puede quedar algún destructor ARM: se libera en la última vuelta.
        libc::pthread_setspecific(key(), p);
    } else {
        THREAD.set(std::ptr::null_mut());
        drop(Box::from_raw(t));
    }
}

fn key() -> libc::pthread_key_t {
    static KEY: OnceLock<libc::pthread_key_t> = OnceLock::new();
    *KEY.get_or_init(|| unsafe {
        let mut k = 0;
        assert_eq!(libc::pthread_key_create(&mut k, Some(thread_end)), 0, "sin claves de pthread");
        k
    })
}

unsafe fn thread() -> *mut Thread {
    let t = THREAD.get();
    if !t.is_null() { return t; }
    let rw = libc::PROT_READ | libc::PROT_WRITE;
    let stack = map(STACK, rw);
    libc::mprotect(stack as *mut _, 4096, libc::PROT_NONE);
    let mut th = Box::new(Thread { cpu: Cpu::default(), table: map(16 << TABLE_BITS, rw) as *mut _, stack, epoch: 0, tls: Box::new([0; 64]), ending: 0 });
    th.cpu.x[31] = stack as u64 + STACK as u64 - 1024;
    th.cpu.table = th.table as u64;
    // Bionic guarda el canario de pila en TPIDR + 0x28.
    th.tls[16 + 5] = 0x5bd1_e995_9e37_7900;
    th.cpu.tpidr = &th.tls[16] as *const u64 as u64;
    let t = Box::into_raw(th);
    THREAD.set(t);
    libc::pthread_setspecific(key(), t as *const libc::c_void);
    t
}

/// Pila ARM del hilo actual: principio y tamaño.
pub fn stack() -> (usize, usize) {
    unsafe { ((*thread()).stack as usize, STACK) }
}

/// Lo que detiene al código ARM: instrucción sin traducir, SVC o BRK.
type Fault = unsafe fn(&mut Cpu, u32) -> bool;
static FAULT: AtomicUsize = AtomicUsize::new(0);

/// `f` recibe las instrucciones que el procesador no ejecuta por sí solo.
/// Devuelve si se puede seguir (con `pc` ya donde toque).
pub fn on_fault(f: Fault) {
    FAULT.store(f as usize, Ordering::Release);
}

unsafe fn fault(c: &mut Cpu, i: u32) {
    let f = FAULT.load(Ordering::Acquire);
    if f == 0 || !std::mem::transmute::<usize, Fault>(f)(c, i) {
        eprintln!("ASTEROID: instrucción ARM64 {i:#010x} en {:#x} sin traducir", c.pc);
        std::process::abort();
    }
}

unsafe fn run(t: *mut Thread) {
    let e = engine();
    let c = &mut *std::ptr::addr_of_mut!((*t).cpu);
    c.link = 0;
    loop {
        let pc = c.pc;
        if pc.wrapping_sub(e.gates as u64) < (GATES * 16) as u64 {
            c.link = 0;
            if pc == e.stop { return; }
            let g = &*(pc as *const Gate);
            c.pc = c.x[30];
            match g.kind {
                1 => (e.host)(g.f, c),
                2 => std::mem::transmute::<usize, Special>(g.f)(c),
                3 => adapted(c, &*(g.f as *const Adapt)),
                _ => panic!("salto ARM a una puerta vacía"),
            }
            continue;
        }
        if e.interpret {
            let i = (pc as *const u32).read_unaligned();
            if interp::step(c, i).is_err() { fault(c, i); }
            continue;
        }
        let epoch = EPOCH.load(Ordering::Acquire);
        if (*t).epoch != epoch {
            std::ptr::write_bytes((*t).table, 0, 1 << TABLE_BITS);
            (*t).epoch = epoch;
            c.link = 0;
        }
        // Lo normal al volver del sistema: el bloque ya está en la tabla del
        // hilo y no hace falta el cerrojo de la caché.
        let entry = (*t).table.add((pc >> 2) as usize & ((1 << TABLE_BITS) - 1));
        if (*entry)[0] != pc || pc == 0 { *entry = [pc, e.code(pc) as u64]; }
        let code = (*entry)[1] as usize;
        let link = std::mem::take(&mut c.link);
        if link != 0 {
            (*(link as *const AtomicU32)).store((code as i64 - link as i64 - 4) as u32, Ordering::Release);
        }
        c.scratch = 0;
        (e.enter)(c, code);
        if c.scratch != 0 {
            c.link = 0;
            let i = (c.pc as *const u32).read_unaligned();
            #[cfg(test)]
            if i == 0 { return; }
            fault(c, i);
        }
    }
}

/// Llama a la función ARM `pc`; `prepare` pone los argumentos.
///
/// # Safety
/// `pc` debe ser código ARM64 válido.
pub unsafe fn call_with(pc: u64, prepare: impl FnOnce(&mut Cpu)) -> (u64, u128) {
    let t = thread();
    let c = std::ptr::addr_of_mut!((*t).cpu);
    let old = std::ptr::read(c);
    (*c).x[31] = ((*c).x[31] - 256) & !15;
    (*c).x[29] = 0;
    prepare(&mut *c);
    (*c).x[30] = engine().stop;
    (*c).pc = pc;
    run(t);
    let r = ((*c).x[0], (*c).v[0]);
    let fpsr = (*c).fpsr;
    std::ptr::write(c, old);
    (*c).fpsr = fpsr;
    (*c).ex_addr = 0;
    (*c).link = 0;
    (*c).scratch = 0;
    r
}

/// # Safety
/// Como `call_with`.
pub unsafe fn call(pc: u64, args: &[u64]) -> u64 {
    call_with(pc, |c| c.x[..args.len()].copy_from_slice(args)).0
}

unsafe extern "C" fn from_host(pc: u64, gp: *mut u64, fp: *mut u128, stk: *const u64) {
    let (x, v) = call_with(pc, |c| {
        for k in 0..6 { c.x[k] = *gp.add(k); }
        for k in 0..8 { c.v[k] = *fp.add(k); }
        c.x[6] = *stk;
        c.x[7] = *stk.add(1);
        c.x[31] -= 128;
        for k in 0..16 { *(c.x[31] as *mut u64).add(k) = *stk.add(k + 2); }
        for (from, to) in POINTERS.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            if c.x[0] == *from { c.x[0] = *to; }
        }
    });
    *gp = x;
    *fp = v;
}

/// Primeros argumentos que cambian al cruzar (JNIEnv, JavaVM): sistema → ARM.
static POINTERS: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

/// El primer argumento `host` se entrega al código ARM como `guest`.
pub fn swap_pointer(host: usize, guest: usize) {
    let mut p = POINTERS.lock().unwrap_or_else(|e| e.into_inner());
    if !p.contains(&(host as u64, guest as u64)) { p.push((host as u64, guest as u64)); }
}

// ---- puentes ----

fn gate(kind: usize, f: usize) -> u64 {
    let e = engine();
    *e.named.lock().unwrap_or_else(|e| e.into_inner()).entry((kind, f)).or_insert_with(|| {
        let n = e.next_gate.fetch_add(1, Ordering::Relaxed);
        assert!(n < GATES, "demasiadas funciones del sistema");
        let g = e.gates + n * 16;
        unsafe { *(g as *mut Gate) = Gate { kind, f } };
        let t = e.thunks + n * 16;
        if n == 1 || t % 4096 == 0 { unsafe { fill_thunks(e, n) }; }
        t as u64
    })
}

/// `movz/movk x16, puerta; br x16`: no depende de su posición, así que una
/// app puede copiarla y escribir un salto encima (inline hook), como hace
/// con las funciones de bionic en un móvil.
fn thunk(gate: usize) -> [u32; 4] {
    let part = |k: usize| ((gate >> (16 * k) & 0xffff) as u32) << 5 | 16;
    [0xd280_0000 | part(0), 0xf2a0_0000 | part(1), 0xf2c0_0000 | part(2), 0xd61f_0200]
}

/// Escribe las entradas desde la puerta `n` hasta el final de su página. Va
/// por páginas porque la app puede dejar las que usa en solo lectura.
unsafe fn fill_thunks(e: &Engine, n: usize) {
    let page = (e.thunks + n * 16) & !4095;
    libc::mprotect(page as *mut libc::c_void, 4096, libc::PROT_READ | libc::PROT_WRITE);
    let end = (page + 4096 - e.thunks) / 16;
    for k in n..end { *((e.thunks + k * 16) as *mut [u32; 4]) = thunk(e.gates + k * 16); }
}

/// Dirección con la que el código ARM llama a la función del sistema `f`.
pub fn gate_host(f: usize) -> u64 { gate(1, f) }
pub fn gate_special(f: Special) -> u64 { gate(2, f as usize) }

pub fn gate_adapted(a: Adapt) -> u64 {
    static KNOWN: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);
    let mut k = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    *k.get_or_insert_with(HashMap::new).entry(a.f).or_insert_with(|| gate(3, Box::leak(Box::new(a)) as *const Adapt as usize))
}

unsafe fn adapted(c: &mut Cpu, a: &Adapt) {
    for k in 0..8 {
        if a.null >> k & 1 != 0 { c.x[k] = 0; }
        // Los valores pequeños son constantes (SIG_IGN), no funciones.
        if a.functions >> k & 1 != 0 && c.x[k] > 4096 { c.x[k] = host_fn(c.x[k]) as u64; }
    }
    if let Some((k, n)) = a.narrow {
        let v = c.x[k as usize];
        c.x[k as usize] = match n {
            Narrow::U8 => v as u8 as u64,
            Narrow::I8 => v as i8 as i32 as u32 as u64,
            Narrow::U16 => v as u16 as u64,
            Narrow::I16 => v as i16 as i32 as u32 as u64,
        };
    }
    let va = a.va.map(|k| {
        let l = va_list(c.x[k as usize]);
        c.x[k as usize] = &*l as *const VaList as u64;
        l
    });
    call_host(c, a.f);
    drop(va);
}

/// Acaba la función ARM que llamó el sistema, con `value` como resultado,
/// sin volver por las intermedias (pthread_exit).
pub fn unwind(c: &mut Cpu, value: u64) {
    c.x[0] = value;
    c.pc = engine().stop;
}

/// La función del sistema detrás de una puerta, si `p` lo es.
pub fn gate_target(p: u64) -> Option<usize> {
    let e = engine();
    let at = p.wrapping_sub(e.thunks as u64) as usize;
    if at >= GATES * 16 || at % 16 != 0 { return None; }
    let g = e.gates + at;
    // Con un salto de la app encima, es una función ARM más.
    if unsafe { *(p as *const [u32; 4]) } != thunk(g) { return None; }
    let g = unsafe { &*(g as *const Gate) };
    match g.kind {
        1 => Some(g.f),
        3 => Some(unsafe { (*(g.f as *const Adapt)).f }),
        _ => None,
    }
}

/// Llama a la función del sistema `f` con los argumentos que hay en `c`.
///
/// # Safety
/// `f` debe aceptar esos argumentos.
pub unsafe fn call_host(c: &mut Cpu, f: usize) {
    (engine().host)(f, c)
}

/// Puntero x86-64 que ejecuta la función ARM `pc`.
pub fn host_fn(pc: u64) -> usize {
    if pc == 0 { return 0; }
    if let Some(f) = gate_target(pc) { return f; }
    let e = engine();
    *e.stubs.lock().unwrap_or_else(|e| e.into_inner()).entry(pc).or_insert_with(|| {
        let mut c = e.cache.lock().unwrap_or_else(|e| e.into_inner());
        let mut a = Asm { at: c.at };
        a.imm(11, pc);
        a.jmp_to(e.common as *const u8);
        let r = c.at as usize;
        c.at = ((a.at as usize + 15) & !15) as *mut u8;
        r
    })
}

/// `va_list` de x86-64 hecho a partir de uno de ARM64.
#[repr(C)]
pub struct VaList {
    gp: u32,
    fp: u32,
    overflow: *const u64,
    save: *const u64,
    regs: [u64; 22],
    stack: [u64; 66],
}

/// # Safety
/// `va` apunta a un `va_list` de AAPCS64.
pub unsafe fn va_list(va: u64) -> Box<VaList> {
    let (stack, gr, vr) = (*(va as *const u64), *((va + 8) as *const u64), *((va + 16) as *const u64));
    let (go, vo) = (*((va + 24) as *const i32), *((va + 28) as *const i32));
    let mut r = Box::new(VaList { gp: 48, fp: 176, overflow: stack as *const u64, save: std::ptr::null(), regs: [0; 22], stack: [0; 66] });
    let n = if go < 0 { (-go / 8) as usize } else { 0 };
    let ints = std::slice::from_raw_parts((gr as i64 + go.min(0) as i64) as *const u64, n);
    let fit = n.min(6);
    r.gp = 48 - fit as u32 * 8;
    r.regs[6 - fit..6].copy_from_slice(&ints[..fit]);
    if vo < 0 {
        let k = (-vo / 16) as usize;
        r.fp = 176 - k as u32 * 16;
        std::ptr::copy_nonoverlapping((vr as i64 + vo as i64) as *const u64, r.regs.as_mut_ptr().add(22 - k * 2), k * 2);
    }
    if n > 6 {
        r.stack[..n - 6].copy_from_slice(&ints[6..]);
        for k in 0..64 { r.stack[n - 6 + k] = *(stack as *const u64).add(k); }
        r.overflow = r.stack.as_ptr();
    }
    r.save = r.regs.as_ptr();
    r
}

/// `setjmp`: x0 es el `jmp_buf` (256 bytes en bionic).
///
/// # Safety
/// x0 debe apuntar a un `jmp_buf`.
pub unsafe fn setjmp(c: &mut Cpu) {
    let b = c.x[0] as *mut u64;
    for k in 0..13 { *b.add(k) = c.x[19 + k]; }
    for k in 0..8 { *b.add(13 + k) = c.v[8 + k] as u64; }
    c.x[0] = 0;
}
/// # Safety
/// x0 debe venir de `setjmp`, en la misma llamada desde el sistema.
pub unsafe fn longjmp(c: &mut Cpu) {
    let b = c.x[0] as *const u64;
    let v = c.x[1] as u32;
    for k in 0..13 { c.x[19 + k] = *b.add(k); }
    for k in 0..8 { c.v[8 + k] = *b.add(13 + k) as u128; }
    c.x[0] = v.max(1) as u64;
    c.pc = c.x[30];
}

/// Ejecuta desde `start` hasta una instrucción 0 y devuelve el estado final.
#[cfg(test)]
pub unsafe fn state(start: &Cpu, pc: u64) -> Cpu {
    let t = thread();
    let c = std::ptr::addr_of_mut!((*t).cpu);
    let old = std::ptr::read(c);
    std::ptr::write(c, std::ptr::read(start));
    (*c).table = old.table;
    (*c).pc = pc;
    run(t);
    let r = std::ptr::read(c);
    std::ptr::write(c, old);
    r
}
