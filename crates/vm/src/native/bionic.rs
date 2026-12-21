//! Bionic (Android's libc) on the host libc, in the spirit of
//! libhybris: an app's libraries link against libc.so / libm.so /
//! libdl.so / liblog.so... Symbols whose ABI is the same resolve to the
//! host C library; the ones that differ, or that are Android-specific
//! (liblog, system properties, the dynamic linker itself, fdsan...),
//! are implemented here in Rust.

use super::call::{Regs, RegsReader};
use super::registry;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::Mutex;

/// System properties visible to native code (__system_property_get).
pub static PROPERTIES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

pub fn set_property(k: &str, v: &str) {
    let mut p = PROPERTIES.lock().unwrap_or_else(|e| e.into_inner());
    p.retain(|(a, _)| a != k);
    p.push((k.to_string(), v.to_string()));
}

fn prop(k: &str) -> Option<String> {
    PROPERTIES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(a, _)| a == k).map(|(_, v)| v.clone())
}

extern "C" {
    fn snprintf(buf: *mut c_char, n: usize, fmt: *const c_char, ...) -> c_int;
    fn vsnprintf(buf: *mut c_char, n: usize, fmt: *const c_char, ap: *mut c_void) -> c_int;
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn level(prio: c_int) -> char {
    match prio {
        2 => 'V',
        3 => 'D',
        4 => 'I',
        5 => 'W',
        6 => 'E',
        7 => 'F',
        _ => 'I',
    }
}

pub fn emit_log(prio: c_int, tag: &str, msg: &str) {
    println!("framework: Log.{} [{}] {} (nativo)", level(prio).to_ascii_lowercase(), tag, msg.trim_end());
}

/// Re-issue a variadic call to the host `snprintf` with the same
/// register image: `fmt` sits at integer slot `fmt_slot`.
fn format_regs(r: &Regs, fmt_slot: usize) -> String {
    let mut buf = vec![0u8; 4096];
    let fmt = r.ints[fmt_slot] as *const c_char;
    if fmt.is_null() {
        return String::new();
    }
    // Shift the integer registers so that fmt lands in the 3rd slot of
    // snprintf(buf, n, fmt, ...) and the variadic ones follow.
    let mut reader = RegsReader::new(r, fmt_slot + 1);
    let mut ints = [0u64; 32];
    for v in ints.iter_mut() {
        *v = reader.int();
    }
    let f = r.fps;
    unsafe {
        snprintf(
            buf.as_mut_ptr() as *mut c_char,
            buf.len(),
            fmt,
            ints[0], ints[1], ints[2], ints[3], ints[4], ints[5], ints[6], ints[7],
            ints[8], ints[9], ints[10], ints[11], ints[12], ints[13], ints[14], ints[15],
            ints[16], ints[17], ints[18], ints[19], ints[20], ints[21], ints[22], ints[23],
            f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7],
        );
    }
    // NB: integers are passed before the doubles: the classification of
    // each C argument is independent, so the int args fill the integer
    // registers then stack slots, and the doubles fill the vector
    // registers, as in the original call (stack doubles beyond the 8
    // vector registers are not supported).
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

crate::a2_regs_fn!(fn android_log_print -> c_int, |r| {
    let prio = r.ints[0] as c_int;
    let tag = cstr(r.ints[1] as *const c_char);
    let msg = format_regs(r, 2);
    emit_log(prio, &tag, &msg);
    1
});

crate::a2_regs_fn!(fn android_log_assert -> (), |r| {
    let cond = cstr(r.ints[0] as *const c_char);
    let tag = cstr(r.ints[1] as *const c_char);
    let msg = format_regs(r, 2);
    emit_log(7, &tag, &format!("{msg} ({cond})"));
    std::process::abort();
});

unsafe extern "C" fn android_log_vprint(prio: c_int, tag: *const c_char, fmt: *const c_char, ap: *mut c_void) -> c_int {
    let mut buf = vec![0u8; 4096];
    unsafe { vsnprintf(buf.as_mut_ptr() as *mut c_char, buf.len(), fmt, ap) };
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    emit_log(prio, &cstr(tag), &String::from_utf8_lossy(&buf[..end]));
    1
}

unsafe extern "C" fn android_log_write(prio: c_int, tag: *const c_char, msg: *const c_char) -> c_int {
    emit_log(prio, &cstr(tag), &cstr(msg));
    1
}

unsafe extern "C" fn android_log_buf_write(_buf: c_int, prio: c_int, tag: *const c_char, msg: *const c_char) -> c_int {
    emit_log(prio, &cstr(tag), &cstr(msg));
    1
}

extern "C" fn android_log_is_loggable(_prio: c_int, _tag: *const c_char, _default: c_int) -> c_int {
    1
}

unsafe extern "C" fn android_set_abort_message(msg: *const c_char) {
    emit_log(7, "libc", &cstr(msg));
}

unsafe extern "C" fn assert2(file: *const c_char, line: c_int, func: *const c_char, msg: *const c_char) {
    emit_log(7, "libc", &format!("{}:{} {}: assertion \"{}\" failed", cstr(file), line, cstr(func), cstr(msg)));
    std::process::abort();
}

unsafe extern "C" fn system_property_get(name: *const c_char, value: *mut c_char) -> c_int {
    let v = prop(&cstr(name)).unwrap_or_default();
    let n = v.len().min(91);
    unsafe {
        std::ptr::copy_nonoverlapping(v.as_ptr(), value as *mut u8, n);
        *value.add(n) = 0;
    }
    n as c_int
}

extern "C" fn system_property_find(_name: *const c_char) -> *const c_void {
    std::ptr::null()
}

extern "C" fn device_api_level() -> c_int {
    prop("ro.build.version.sdk").and_then(|v| v.parse().ok()).unwrap_or(34)
}

unsafe extern "C" fn errno_loc() -> *mut c_int {
    unsafe { libc::__errno_location() }
}

unsafe extern "C" fn strlen_chk(s: *const c_char, _n: usize) -> usize {
    unsafe { libc::strlen(s) }
}

unsafe extern "C" fn strchr_chk(s: *const c_char, c: c_int, _n: usize) -> *mut c_char {
    unsafe { libc::strchr(s, c) }
}

unsafe extern "C" fn strrchr_chk(s: *const c_char, c: c_int, _n: usize) -> *mut c_char {
    unsafe { libc::strrchr(s, c) }
}

unsafe extern "C" fn memchr_chk(s: *const c_void, c: c_int, n: usize, _b: usize) -> *mut c_void {
    unsafe { libc::memchr(s, c, n) }
}

unsafe extern "C" fn strlcpy(dst: *mut c_char, src: *const c_char, size: usize) -> usize {
    let len = unsafe { libc::strlen(src) };
    if size > 0 {
        let n = len.min(size - 1);
        unsafe {
            std::ptr::copy_nonoverlapping(src, dst, n);
            *dst.add(n) = 0;
        }
    }
    len
}

unsafe extern "C" fn strlcat(dst: *mut c_char, src: *const c_char, size: usize) -> usize {
    let dlen = unsafe { libc::strlen(dst) }.min(size);
    if dlen == size {
        return size + unsafe { libc::strlen(src) };
    }
    dlen + unsafe { strlcpy(dst.add(dlen), src, size - dlen) }
}

unsafe extern "C" fn strlcpy_chk(dst: *mut c_char, src: *const c_char, size: usize, _b: usize) -> usize {
    unsafe { strlcpy(dst, src, size) }
}

unsafe extern "C" fn strlcat_chk(dst: *mut c_char, src: *const c_char, size: usize, _b: usize) -> usize {
    unsafe { strlcat(dst, src, size) }
}

unsafe extern "C" fn fd_set_chk(fd: c_int, set: *mut libc::fd_set, _sz: usize) {
    unsafe { libc::FD_SET(fd, set) }
}

unsafe extern "C" fn fd_clr_chk(fd: c_int, set: *mut libc::fd_set, _sz: usize) {
    unsafe { libc::FD_CLR(fd, set) }
}

unsafe extern "C" fn fd_isset_chk(fd: c_int, set: *const libc::fd_set, _sz: usize) -> c_int {
    unsafe { libc::FD_ISSET(fd, set) as c_int }
}

extern "C" fn fdsan_exchange(_fd: c_int, _expected: u64, _new: u64) {}

unsafe extern "C" fn fdsan_close(fd: c_int, _tag: u64) -> c_int {
    unsafe { libc::close(fd) }
}

extern "C" fn fdsan_get_tag(_fd: c_int) -> u64 {
    0
}

extern "C" fn fdsan_create_tag(_ty: c_int, owner: u64) -> u64 {
    owner
}

// ---- dynamic linker (libdl) ----

/// Handles returned by dlopen for libraries of this linker: a tagged
/// index; RTLD_DEFAULT-like handle for system libraries.
const HANDLE_TAG: usize = 0xa2_0000;
const SYSTEM_HANDLE: usize = 0xa1_0000;

static DLERROR: Mutex<Option<std::ffi::CString>> = Mutex::new(None);

fn set_dlerror(msg: String) {
    *DLERROR.lock().unwrap_or_else(|e| e.into_inner()) = std::ffi::CString::new(msg).ok();
}

unsafe extern "C" fn dl_open(filename: *const c_char, _flags: c_int) -> *mut c_void {
    if filename.is_null() {
        return SYSTEM_HANDLE as *mut c_void;
    }
    let name = cstr(filename);
    match registry::dlopen_hook(&name) {
        Ok(Some(idx)) => (HANDLE_TAG + idx) as *mut c_void,
        Ok(None) => SYSTEM_HANDLE as *mut c_void,
        Err(e) => {
            set_dlerror(e);
            std::ptr::null_mut()
        }
    }
}

unsafe extern "C" fn dl_open_ext(filename: *const c_char, flags: c_int, _info: *const c_void) -> *mut c_void {
    unsafe { dl_open(filename, flags) }
}

unsafe extern "C" fn dl_sym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void {
    let name = cstr(symbol);
    let h = handle as usize;
    let found = if (HANDLE_TAG..HANDLE_TAG + 0x10000).contains(&h) {
        registry::lookup_in(h - HANDLE_TAG, &name)
    } else {
        resolve(&name)
    };
    match found {
        Some(a) => a as *mut c_void,
        None => {
            set_dlerror(format!("undefined symbol: {name}"));
            std::ptr::null_mut()
        }
    }
}

extern "C" fn dl_close(_h: *mut c_void) -> c_int {
    0
}

extern "C" fn dl_error() -> *const c_char {
    let mut g = DLERROR.lock().unwrap_or_else(|e| e.into_inner());
    // The pointer stays valid until the next dl* error (leaked copy).
    match g.take() {
        Some(s) => s.into_raw(),
        None => std::ptr::null(),
    }
}

#[repr(C)]
struct DlInfo {
    fname: *const c_char,
    fbase: *mut c_void,
    sname: *const c_char,
    saddr: *mut c_void,
}

unsafe extern "C" fn dl_addr(addr: *const c_void, info: *mut DlInfo) -> c_int {
    if let Some((name, base)) = registry::lib_for_addr(addr as usize) {
        unsafe {
            (*info).fname = name;
            (*info).fbase = base as *mut c_void;
            (*info).sname = std::ptr::null();
            (*info).saddr = std::ptr::null_mut();
        }
        return 1;
    }
    unsafe { libc::dladdr(addr, info as *mut libc::Dl_info) }
}

type PhdrCallback = unsafe extern "C" fn(*mut libc::dl_phdr_info, usize, *mut c_void) -> c_int;

unsafe extern "C" fn dl_iterate_phdr(cb: Option<PhdrCallback>, data: *mut c_void) -> c_int {
    let Some(cb) = cb else { return 0 };
    // Libraries of this linker first (the app's code unwinds through
    // them), then the host's.
    for (name, bias, phdr, phnum) in registry::phdr_list() {
        let mut info: libc::dl_phdr_info = unsafe { std::mem::zeroed() };
        info.dlpi_addr = bias as u64;
        info.dlpi_name = name;
        info.dlpi_phdr = phdr as *const _;
        info.dlpi_phnum = phnum;
        let r = unsafe { cb(&mut info, std::mem::size_of::<libc::dl_phdr_info>(), data) };
        if r != 0 {
            return r;
        }
    }
    unsafe { libc::dl_iterate_phdr(Some(cb), data) }
}

/// Bionic symbol table: names implemented here.
fn shim(name: &str) -> Option<usize> {
    Some(match name {
        "__errno" => errno_loc as usize,
        "__android_log_print" => android_log_print as usize,
        "__android_log_vprint" => android_log_vprint as usize,
        "__android_log_write" => android_log_write as usize,
        "__android_log_buf_write" => android_log_buf_write as usize,
        "__android_log_assert" => android_log_assert as usize,
        "__android_log_is_loggable" => android_log_is_loggable as usize,
        "android_set_abort_message" => android_set_abort_message as usize,
        "__assert2" => assert2 as usize,
        "__system_property_get" => system_property_get as usize,
        "__system_property_find" => system_property_find as usize,
        "android_get_device_api_level" => device_api_level as usize,
        "__strlen_chk" => strlen_chk as usize,
        "__strchr_chk" => strchr_chk as usize,
        "__strrchr_chk" => strrchr_chk as usize,
        "__memchr_chk" => memchr_chk as usize,
        "strlcpy" => strlcpy as usize,
        "strlcat" => strlcat as usize,
        "__strlcpy_chk" => strlcpy_chk as usize,
        "__strlcat_chk" => strlcat_chk as usize,
        "__FD_SET_chk" => fd_set_chk as usize,
        "__FD_CLR_chk" => fd_clr_chk as usize,
        "__FD_ISSET_chk" => fd_isset_chk as usize,
        "android_fdsan_exchange_owner_tag" => fdsan_exchange as usize,
        "android_fdsan_close_with_tag" => fdsan_close as usize,
        "android_fdsan_get_owner_tag" => fdsan_get_tag as usize,
        "android_fdsan_create_owner_tag" => fdsan_create_tag as usize,
        "dlopen" => dl_open as usize,
        "android_dlopen_ext" => dl_open_ext as usize,
        "dlsym" => dl_sym as usize,
        "dlclose" => dl_close as usize,
        "dlerror" => dl_error as usize,
        "dladdr" => dl_addr as usize,
        "dl_iterate_phdr" => dl_iterate_phdr as usize,
        _ => return None,
    })
}

/// Address for an undefined symbol of an app library: bionic shims,
/// then the libraries this linker loaded, then the host C library.
pub fn resolve(name: &str) -> Option<usize> {
    if let Some(a) = shim(name) {
        return Some(a);
    }
    if let Some(a) = registry::lookup_global(name) {
        return Some(a);
    }
    host_symbol(name)
}

fn host_symbol(name: &str) -> Option<usize> {
    let c = std::ffi::CString::new(name).ok()?;
    let p = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c.as_ptr()) };
    (!p.is_null()).then_some(p as usize)
}
