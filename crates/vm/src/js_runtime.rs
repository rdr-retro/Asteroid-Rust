//! Bounded, per-document JS evaluator. No host eval or native handles.
#[path = "js_pattern.rs"]
mod pattern;
use super::syntax::{Node as N, Tree};
use super::{find, Element, Node};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use V::*;

#[derive(Clone, Debug, PartialEq)]
enum V {
    U,
    Null,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    Obj(usize),
    Symbol(u64),
    Native(&'static str),
}
fn text(s: impl AsRef<str>) -> V {
    Str(s.as_ref().into())
}
impl V {
    fn string(&self) -> String {
        match self {
            U => "undefined".into(),
            Null => "null".into(),
            Bool(b) => b.to_string(),
            Num(n) if n.is_infinite() => if *n > 0. { "Infinity" } else { "-Infinity" }.into(),
            Num(n) => n.to_string(),
            Str(s) => s.to_string(),
            Obj(_) => "[object Object]".into(),
            Symbol(id) => format!("Symbol({id})"),
            Native(n) => format!("function {n}() {{ [native code] }}"),
        }
    }
    fn truth(&self) -> bool {
        match self {
            U | Null => false,
            Bool(b) => *b,
            Num(n) => *n != 0. && !n.is_nan(),
            Str(s) => !s.is_empty(),
            _ => true,
        }
    }
    fn number(&self) -> f64 {
        match self {
            Num(n) => *n,
            Null => 0.,
            Bool(b) => u8::from(*b) as f64,
            Str(s) if s.trim().is_empty() => 0.,
            Str(s) => s.trim().parse().unwrap_or(f64::NAN),
            _ => f64::NAN,
        }
    }
    fn int(&self) -> i32 {
        let n = self.number();
        // Within the exact integer range a narrowing cast already wraps
        // modulo 2^32. Larger magnitudes need the remainder before casting.
        if n.abs() <= 9_007_199_254_740_991. {
            n as i64 as i32
        } else {
            (n.trunc() % 4294967296.) as i64 as i32
        }
    }
}

#[derive(Clone, Default)]
struct Object {
    props: BTreeMap<String, V>,
    constant: HashSet<String>,
    accessors: BTreeMap<String, (V, V)>,
    parent: Option<usize>,
    captured: bool,
    lazy_args: Option<Vec<V>>,
    catch_scope:bool,
    prototype: Option<usize>,
    function: Option<(Tree, usize)>,
    bound: Option<(V, V, Vec<V>)>,
    array: bool,
    date: Option<f64>,
    dom: Option<String>,
    collection: Option<(&'static str, Rc<str>, u64)>,
    style: Option<String>,
}
#[derive(Debug)]
enum Flow {
    Return(V),
    Break(String),
    Continue,
    Throw(V),
    Error(&'static str),
}
use Flow::Error;
type Res<T = V> = Result<T, Flow>;
impl Flow {
    fn message(&self) -> &'static str {
        match self {
            Error(s) => s,
            Self::Throw(_) => "uncaught exception",
            _ => "invalid control flow",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Task {
    Timer(u32),
    Ready(usize),
    Load,
    OnLoad,
}
#[derive(Clone)]
struct Job {
    kind: Task,
    owner: usize,
    at: u64,
    callback: V,
    args: Vec<V>,
}
#[derive(Clone)]
struct State {
    heap: Vec<Object>,
    free: Vec<usize>,
    prototypes: BTreeMap<&'static str, usize>,
    pending: Vec<Job>,
    next_timer: u32,
    phase: &'static str,
    elements: BTreeMap<String, usize>,
    writes: Vec<(String, String, String)>,
    dom_version: u64,
    detached: BTreeMap<String, Node>,
    now: u64,
    effects: super::super::ScriptEffects,
    native_props: BTreeMap<&'static str, BTreeMap<String, V>>,
}
struct Vm<'a> {
    state: State,
    random: std::collections::hash_map::RandomState,
    sequence: u64,
    next_symbol: u64,
    allocations: usize,
    started: std::time::Instant,
    last_string: Option<(Rc<str>, Vec<u16>)>,
    root: &'a mut Node,
    steps: usize,
    bytes: usize,
    initial_bytes: usize,
    depth: usize,
    dynamic_depth: usize,
    owner: usize,
    trace: Vec<String>,
}
const GLOBAL: usize = 0;
const DOC: usize = 1;
const LOCATION: usize = 5;
fn array_index(k: &str) -> Option<u32> {
    if k.starts_with('+') || (k.starts_with('0') && k.len() > 1) {
        return None;
    }
    k.parse::<u32>().ok().filter(|n| *n < u32::MAX)
}
fn arg(args: &[V], i: usize) -> V {
    args.get(i).cloned().unwrap_or(U)
}
impl<'a> Vm<'a> {
    fn new(root: &'a mut Node, title: &str, base: &str, viewport: (f32, f32)) -> Self {
        let mut heap = vec![Object::default(); 6];
        for name in ["this", "window", "globalThis", "self", "parent", "top"] {
            heap[0].props.insert(name.into(), Obj(GLOBAL));
        }
        for (i, key) in ["document", "navigator", "Math", "performance"]
            .iter()
            .enumerate()
        {
            heap[0].props.insert(key.to_string(), Obj(i + 1));
        }
        for key in [
            "Error",
            "TypeError",
            "RangeError",
            "ReferenceError",
            "SyntaxError",
            "Date",
            "RegExp",
            "Symbol",
            "atob",
            "btoa",
            "eval",
            "setTimeout",
            "clearTimeout",
            "Number",
            "String",
            "Boolean",
            "parseInt",
            "parseFloat",
            "encodeURIComponent",
            "isNaN",
            "Object",
            "Array",
            "Promise",
            "Set",
            "Map",
            "WeakSet",
            "WeakMap",
            "XMLHttpRequest",
            "fetch",
            "requestAnimationFrame",
            "cancelAnimationFrame",
            "MutationObserver",
            "IntersectionObserver",
            "ResizeObserver",
            "URL",
            "TextEncoder",
            "TextDecoder",
            "queueMicrotask",
            "getComputedStyle",
            "matchMedia",
            "addEventListener",
            "removeEventListener",
            "dispatchEvent",
            "Event",
            "CustomEvent",
            "HTMLElement",
            "Element",
            "Node",
            "__super",
            "BigInt",
            "Int8Array",
            "Uint8Array",
            "Uint8ClampedArray",
            "Int16Array",
            "Uint16Array",
            "Int32Array",
            "Uint32Array",
            "Float32Array",
            "Float64Array",
            "BigInt64Array",
            "BigUint64Array",
            "ArrayBuffer",
            "DataView",
            "AbortController",
            "AbortSignal",
            "Request",
            "Response",
            "Headers",
            "FormData",
            "Blob",
            "File",
            "Worker",
            "WebSocket",
            "EventSource",
            "BroadcastChannel",
            "MessageChannel",
            "Image",
            "Audio",
            "Option",
            "DOMParser",
            "XMLSerializer",
            "Range",
            "Selection",
            "CSSStyleSheet",
            "FontFace",
            "Path2D",
            "OffscreenCanvas",
            "ImageData",
            "VideoFrame",
            "ReadableStream",
            "WritableStream",
            "TransformStream",
            "CompressionStream",
            "DecompressionStream",
            "TextEncoderStream",
            "TextDecoderStream",
            "Intl",
            "Reflect",
            "Proxy",
            "WeakRef",
            "FinalizationRegistry",
            "SharedArrayBuffer",
            "Atomics",
            "WebAssembly",
            "structuredClone",
            "decodeURIComponent",
            "encodeURI",
            "decodeURI",
            "postMessage",
            "alert",
            "confirm",
            "prompt",
            "open",
            "close",
            "focus",
            "blur",
            "scrollTo",
            "scrollBy",
            "getSelection",
            "print",
            "find",
        ] {
            heap[0].props.insert(key.into(), Native(key));
        }
        heap[0].props.insert("innerWidth".into(), Num(viewport.0 as f64));
        heap[0].props.insert("innerHeight".into(), Num(viewport.1 as f64));
        heap[0].props.insert(
            "devicePixelRatio".into(),
            Num(if viewport.0 <= 600. { 2. } else { 1. }),
        );
        let (scheme, rest) = base.split_once("://").unwrap_or(("", base));
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let path = rest[host.len()..].split(['?', '#']).next().unwrap_or("");
        let search = base
            .split('#')
            .next()
            .unwrap_or("")
            .split_once('?')
            .map_or(String::new(), |(_, q)| format!("?{q}"));
        let hash = base
            .split_once('#')
            .map_or(String::new(), |(_, h)| format!("#{h}"));
        for i in [GLOBAL, DOC] {
            heap[i].props.insert("location".into(), Obj(LOCATION));
        }
        heap[DOC].props.insert("URL".into(), text(base));
        heap[GLOBAL].props.insert("onload".into(), Null);
        for id in [GLOBAL, DOC] {
            for event in ["addEventListener", "removeEventListener"] {
                heap[id].props.insert(event.into(), Native(event));
            }
        }
        heap[DOC].props.insert("cookie".into(), text(""));
        let mobile = viewport.0 <= 600.;
        heap[2].props.extend([
            ("userAgent".into(), text(super::super::user_agent(viewport))),
            ("language".into(), text("es-ES")),
            ("languages".into(), text("es-ES")),
            (
                "platform".into(),
                text(if mobile { "Linux armv8l" } else { "Linux x86_64" }),
            ),
            ("maxTouchPoints".into(), Num(if mobile { 5. } else { 0. })),
        ]);
        heap[LOCATION].props.extend([
            ("href".into(), text(base)),
            ("search".into(), text(search)),
            ("hash".into(), text(hash)),
            ("protocol".into(), text(format!("{scheme}:"))),
            ("host".into(), text(host)),
            (
                "hostname".into(),
                text(host.split(':').next().unwrap_or("")),
            ),
            ("origin".into(), text(format!("{scheme}://{host}"))),
            (
                "pathname".into(),
                text(if path.is_empty() { "/" } else { path }),
            ),
            ("replace".into(), Native("location.replace")),
            ("assign".into(), Native("location.assign")),
            ("reload".into(), Native("location.reload")),
            ("toString".into(), Native("location.toString")),
        ]);
        let mut prototypes = BTreeMap::new();
        for key in [
            "Object",
            "Array",
            "Number",
            "String",
            "Boolean",
            "Error",
            "TypeError",
            "RangeError",
            "ReferenceError",
            "SyntaxError",
            "Date",
            "RegExp",
            "Symbol",
            "Promise",
            "Set",
            "Map",
            "XMLHttpRequest",
            "URL",
            "TextEncoder",
            "TextDecoder",
            "MutationObserver",
            "IntersectionObserver",
            "ResizeObserver",
            "Event",
            "CustomEvent",
            "HTMLElement",
            "Element",
            "Node",
        ] {
            let parent = match key {
                "Object" => None,
                "TypeError" | "RangeError" | "ReferenceError" | "SyntaxError" => {
                    prototypes.get("Error").copied()
                }
                _ => prototypes.get("Object").copied(),
            };
            let mut proto = Object {
                prototype: parent,
                ..Default::default()
            };
            proto.props.insert("constructor".into(), Native(key));
            prototypes.insert(key, heap.len());
            heap.push(proto);
        }
        let a = prototypes["Array"];
        heap[a].array = true;
        heap[a].props.insert("length".into(), Num(0.));
        heap[prototypes["Object"]]
            .props
            .insert("hasOwnProperty".into(), Native("hasOwnProperty"));
        let json = heap.len();
        heap.push(Object {
            props: BTreeMap::from([("parse".into(), Native("JSON.parse"))]),
            ..Default::default()
        });
        heap[GLOBAL].props.insert("JSON".into(), Obj(json));
        let crypto = heap.len();
        heap.push(Object {
            props: BTreeMap::from([
                ("getRandomValues".into(), Native("crypto.getRandomValues")),
                ("randomUUID".into(), Native("crypto.randomUUID")),
            ]),
            ..Default::default()
        });
        heap[GLOBAL].props.insert("crypto".into(), Obj(crypto));
        let storage = heap.len();
        heap.push(Object {
            props: BTreeMap::from([
                ("getItem".into(), Native("storage.getItem")),
                ("setItem".into(), Native("storage.setItem")),
                ("removeItem".into(), Native("storage.removeItem")),
                ("clear".into(), Native("storage.clear")),
                ("length".into(), Num(0.)),
            ]),
            ..Default::default()
        });
        heap[GLOBAL].props.insert("localStorage".into(), Obj(storage));
        heap[GLOBAL].props.insert("sessionStorage".into(), Obj(storage));
        heap[0].props.insert("NaN".into(), Num(f64::NAN));
        heap[0].props.insert("Infinity".into(), Num(f64::INFINITY));
        heap[4]
            .props
            .insert("now".into(), Native("performance.now"));
        let origin = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
            * 1000.;
        heap[4].props.insert("timeOrigin".into(), Num(origin));
        heap[DOC].props.insert("title".into(), text(title));
        for key in [
            "getElementById",
            "querySelector",
            "querySelectorAll",
            "getElementsByTagName",
            "getElementsByName",
            "getElementsByClassName",
            "createElement",
            "createTextNode",
        ] {
            heap[DOC].props.insert(key.into(), Native(key));
        }
        heap[2]
            .props
            .insert("sendBeacon".into(), Native("sendBeacon"));
        heap[2].props.extend([
            ("onLine".into(), Bool(true)),
            ("cookieEnabled".into(), Bool(true)),
            ("hardwareConcurrency".into(), Num(4.)),
            ("vendor".into(), text("Google Inc.")),
            ("product".into(), text("Gecko")),
            ("appName".into(), text("Netscape")),
            ("appVersion".into(), text("5.0")),
            ("webdriver".into(), Bool(false)),
        ]);
        let screen = heap.len();
        heap.push(Object {
            props: BTreeMap::from([
                ("width".into(), Num(viewport.0 as f64)),
                ("height".into(), Num(viewport.1 as f64)),
                ("availWidth".into(), Num(viewport.0 as f64)),
                ("availHeight".into(), Num(viewport.1 as f64)),
                ("colorDepth".into(), Num(24.)),
                ("pixelDepth".into(), Num(24.)),
            ]),
            ..Default::default()
        });
        heap[GLOBAL].props.insert("screen".into(), Obj(screen));
        let history = heap.len();
        heap.push(Object {
            props: BTreeMap::from([
                ("length".into(), Num(1.)),
                ("state".into(), Null),
                ("pushState".into(), Native("observer.noop")),
                ("replaceState".into(), Native("observer.noop")),
                ("back".into(), Native("observer.noop")),
                ("forward".into(), Native("observer.noop")),
                ("go".into(), Native("observer.noop")),
            ]),
            ..Default::default()
        });
        heap[GLOBAL].props.insert("history".into(), Obj(history));
        heap[GLOBAL].props.extend([
            ("outerWidth".into(), Num(viewport.0 as f64)),
            ("outerHeight".into(), Num(viewport.1 as f64)),
            ("scrollX".into(), Num(0.)),
            ("scrollY".into(), Num(0.)),
            ("pageXOffset".into(), Num(0.)),
            ("pageYOffset".into(), Num(0.)),
            ("isSecureContext".into(), Bool(true)),
            ("crossOriginIsolated".into(), Bool(false)),
            ("name".into(), text("")),
            ("closed".into(), Bool(false)),
            ("opener".into(), Null),
            ("length".into(), Num(0.)),
            ("frames".into(), Obj(GLOBAL)),
            ("origin".into(), text(format!("{scheme}://{host}"))),
        ]);
        heap[DOC].props.extend([
            ("referrer".into(), text("")),
            ("domain".into(), text(host.split(':').next().unwrap_or(""))),
            ("characterSet".into(), text("UTF-8")),
            ("charset".into(), text("UTF-8")),
            ("compatMode".into(), text("CSS1Compat")),
            ("visibilityState".into(), text("visible")),
            ("hidden".into(), Bool(false)),
            ("designMode".into(), text("off")),
            ("dir".into(), text("ltr")),
        ]);
        for key in [
            "createElementNS",
            "createDocumentFragment",
            "createRange",
            "createTreeWalker",
            "createNodeIterator",
            "execCommand",
            "hasFocus",
            "getSelection",
            "elementFromPoint",
            "elementsFromPoint",
        ] {
            heap[DOC].props.insert(key.into(), Native(key));
        }
        for key in [
            "random", "abs", "floor", "ceil", "round", "min", "max", "pow", "sqrt",
            "trunc", "sign", "log", "log2", "log10", "exp", "hypot", "imul", "clz32",
            "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "cbrt",
        ] {
            heap[3].props.insert(key.into(), Native(key));
        }
        let mut vm = Self {
            root,
            random: Default::default(),
            sequence: 0,
            next_symbol: 8,
            allocations: 0,
            started: std::time::Instant::now(),
            last_string: None,
            state: State {
                heap,
                free: Vec::new(),
                prototypes,
                pending: vec![],
                next_timer: 1,
                phase: "loading",
                elements: BTreeMap::new(),
                writes: vec![],
                dom_version: 0,
                detached: BTreeMap::new(),
                now: 0,
                effects: Default::default(),
                native_props: BTreeMap::new(),
            },
            steps: 0,
            bytes: 0,
            initial_bytes: 0,
            depth: 0,
            dynamic_depth: 0,
            owner: 0,
            trace: vec![],
        };
        vm.bytes = 1_048_576;
        for (prop, tag) in [
            ("body", "body"),
            ("head", "head"),
            ("documentElement", "html"),
        ] {
            let key = format!("\0tag:{tag}");
            let key = if find(vm.root, &key).is_some() {
                key
            } else if tag == "head" {
                continue;
            } else {
                "\0tag:#document".into()
            };
            if let Ok(value) = vm.element(key) {
                vm.state.heap[DOC].props.insert(prop.into(), value);
            }
        }
        vm
    }
    fn charge(&mut self, n: usize) -> Res<()> {
        self.bytes = self.bytes.checked_sub(n).ok_or(Error("memory budget"))?;
        Ok(())
    }
    fn alloc(&mut self, object: Object) -> Res<usize> {
        if let Some(i) = self.state.free.pop() {
            self.state.heap[i] = object;
            return Ok(i);
        }
        if self.state.heap.len() >= 262144 {
            return Err(Error("object budget"));
        }
        self.charge(96)?;
        self.allocations += 1;
        let id = self.state.heap.len();
        self.state.heap.push(object);
        Ok(id)
    }
    fn array(&mut self, values: Vec<V>) -> Res {
        let id = self.alloc(Object {
            array: true,
            prototype: self.state.prototypes.get("Array").copied(),
            ..Default::default()
        })?;
        self.state.heap[id]
            .props
            .insert("length".into(), Num(values.len() as f64));
        for (i, v) in values.into_iter().enumerate() {
            self.put(id, i.to_string(), v)?;
        }
        Ok(Obj(id))
    }
    fn scope(&self, mut env: usize, k: &str) -> Option<usize> {
        loop {
            let obj = &self.state.heap[env];
            if obj.props.contains_key(k) || (k == "arguments" && obj.lazy_args.is_some()) {
                return Some(env);
            }
            env = obj.parent?;
        }
    }
    fn accessor(&self, id: usize, k: &str) -> Option<(V, V)> {
        let mut current = Some(id);
        while let Some(i) = current {
            let obj = &self.state.heap[i];
            if let Some(pair) = obj.accessors.get(k) {
                return Some(pair.clone());
            }
            if obj.props.contains_key(k) {
                break;
            }
            current = obj.prototype;
        }
        None
    }
    fn get(&mut self, base: &V, k: &str) -> Res {
        if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
            self.trace.push(format!("{base:?}.{k}"));
            if self.trace.len() > 40 {
                self.trace.remove(0);
            }
            if matches!(base, U | Null) {
                eprintln!("JS trace: {}", self.trace.join(" -> "));
            }
        }
        if *base == Obj(DOC) && k == "readyState" {
            return Ok(text(self.state.phase));
        }
        if matches!(base, U | Null) {
            if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
                eprintln!("JS property of {base:?}: .{k}");
            }
            return Err(Error("property of null or undefined"));
        }
        if let Native(name) = base {
            if let Some(v) = self
                .state
                .native_props
                .get(name)
                .and_then(|props| props.get(k))
            {
                return Ok(v.clone());
            }
            if k == "prototype" {
                return Ok(self.state.prototypes.get(name).copied().map_or(U, Obj));
            }
        }
        if matches!(base, Native("__super")) {
            return Ok(Native("__super.method"));
        }
        if matches!(base, Native("BigInt")) {
            return Ok(match k {
                "asIntN" => Native("BigInt.asIntN"),
                "asUintN" => Native("BigInt.asUintN"),
                _ => U,
            });
        }
        if let Native(name) = base {
            if name.ends_with("Array") && *name != "Array" {
                return Ok(match k {
                    "from" => Native("Array.from"),
                    "of" => Native("Array.of"),
                    "BYTES_PER_ELEMENT" => Num(1.),
                    _ => U,
                });
            }
            if *name == "Reflect" {
                return Ok(match k {
                    "get" => Native("Reflect.get"),
                    "set" => Native("Reflect.set"),
                    "has" => Native("Reflect.has"),
                    "apply" => Native("Reflect.apply"),
                    "construct" => Native("Reflect.construct"),
                    "ownKeys" => Native("Object.getOwnPropertyNames"),
                    "getPrototypeOf" => Native("getPrototypeOf"),
                    "setPrototypeOf" => Native("Object.setPrototypeOf"),
                    "defineProperty" => Native("defineProperty"),
                    "deleteProperty" => Native("Reflect.deleteProperty"),
                    "getOwnPropertyDescriptor" => {
                        Native("Object.getOwnPropertyDescriptor")
                    }
                    "isExtensible" => Native("Reflect.isExtensible"),
                    "preventExtensions" => Native("Object.freeze"),
                    _ => U,
                });
            }
            if *name == "Intl" {
                return Ok(Native("Intl.format"));
            }
            if *name == "Atomics" {
                return Ok(Native("Atomics.op"));
            }
            if *name == "WebAssembly" {
                return Ok(match k {
                    "compile" | "instantiate" => Native("Promise.reject"),
                    "validate" => Native("WebAssembly.validate"),
                    _ => Native("WebAssembly.ctor"),
                });
            }
        }
        if matches!(base, Native("String")) && k == "fromCharCode" {
            return Ok(Native("fromCharCode"));
        }
        if matches!(base, Native("Date")) && k == "now" {
            return Ok(Native("Date.now"));
        }
        if matches!(base, Native("Symbol")) {
            return Ok(match k {
                "iterator" => Symbol(1),
                "dispose" => Symbol(2),
                "asyncIterator" => Symbol(3),
                "toStringTag" => Symbol(4),
                _ => U,
            });
        }
        if matches!(base, Native("Promise")) {
            return Ok(match k {
                "resolve" => Native("Promise.resolve"),
                "reject" => Native("Promise.reject"),
                "all" => Native("Promise.all"),
                "race" => Native("Promise.race"),
                _ => U,
            });
        }
        if let Obj(i) = base {
            if self.state.heap[*i].props.contains_key("__promise_state")
                && matches!(k, "then" | "catch" | "finally")
            {
                return Ok(Native(match k {
                    "then" => "Promise.then",
                    "catch" => "Promise.catch",
                    _ => "Promise.finally",
                }));
            }
        }
        if let Obj(i) = base {
            let kind = self.state.heap[*i]
                .props
                .get("__collection_kind")
                .map(|v| v.string())
                .unwrap_or_default();
            if kind == "set" || kind == "map" {
                if k == "size" {
                    let items = self.state.heap[*i]
                        .props
                        .get("__items")
                        .cloned()
                        .unwrap_or(U);
                    return self.get(&items, "length");
                }
                let native = match (kind.as_str(), k) {
                    ("set", "add") => Some("Set.add"),
                    ("set", "has") => Some("Set.has"),
                    ("set", "delete") => Some("Set.delete"),
                    ("set", "clear") => Some("Set.clear"),
                    ("set", "forEach") => Some("Set.forEach"),
                    ("map", "set") => Some("Map.set"),
                    ("map", "get") => Some("Map.get"),
                    ("map", "has") => Some("Map.has"),
                    ("map", "delete") => Some("Map.delete"),
                    ("map", "clear") => Some("Map.clear"),
                    ("map", "forEach") => Some("Map.forEach"),
                    ("map", "entries") => Some("Map.entries"),
                    ("map", "keys") => Some("Map.keys"),
                    ("map", "values") => Some("Map.values"),
                    _ => None,
                };
                if let Some(native) = native {
                    return Ok(Native(native));
                }
            }
        }
        if matches!(base, Native("Object")) {
            for key in [
                "create", "defineProperty", "getPrototypeOf", "keys", "entries", "values",
                "assign", "fromEntries", "freeze", "seal", "is", "getOwnPropertyNames",
                "getOwnPropertyDescriptor", "defineProperties", "setPrototypeOf",
            ] {
                if k == key {
                    return Ok(Native(match key {
                        "freeze" => "Object.freeze",
                        "seal" => "Object.freeze",
                        "is" => "Object.is",
                        "getOwnPropertyNames" => "Object.getOwnPropertyNames",
                        "getOwnPropertyDescriptor" => "Object.getOwnPropertyDescriptor",
                        "defineProperties" => "Object.defineProperties",
                        "setPrototypeOf" => "Object.setPrototypeOf",
                        other => other,
                    }));
                }
            }
        }
        if matches!(base, Native("Array")) {
            return Ok(match k {
                "from" => Native("Array.from"),
                "of" => Native("Array.of"),
                "isArray" => Native("Array.isArray"),
                _ => U,
            });
        }
        if matches!(base, Native("Number")) {
            return Ok(match k {
                "isInteger" => Native("Number.isInteger"),
                "isSafeInteger" => Native("Number.isSafeInteger"),
                "isNaN" => Native("Number.isNaN"),
                "isFinite" => Native("Number.isFinite"),
                "parseFloat" => Native("parseFloat"),
                "parseInt" => Native("parseInt"),
                "MAX_SAFE_INTEGER" => Num(9007199254740991.),
                "MIN_SAFE_INTEGER" => Num(-9007199254740991.),
                "MAX_VALUE" => Num(f64::MAX),
                "MIN_VALUE" => Num(f64::MIN_POSITIVE),
                "EPSILON" => Num(f64::EPSILON),
                "POSITIVE_INFINITY" => Num(f64::INFINITY),
                "NEGATIVE_INFINITY" => Num(f64::NEG_INFINITY),
                "NaN" => Num(f64::NAN),
                _ => U,
            });
        }
        if let Obj(i) = base {
            // HTMLCollection reads reflect pending DOM changes. Static
            // querySelectorAll lists never carry a refresh descriptor.
            if let Some((method, input, version)) = &self.state.heap[*i].collection {
                if *version != self.state.dom_version {
                    let method = *method;
                    let input = input.clone();
                    let Obj(new) = self.query(method, &input)? else {
                        return Err(Error("invalid collection"));
                    };
                    let replacement = std::mem::take(&mut self.state.heap[new]);
                    self.state.heap[*i] = replacement;
                    self.state.free.push(new);
                }
            }
            if let Some((getter, _)) = self.accessor(*i, k) {
                return if getter == U {
                    Ok(U)
                } else {
                    self.invoke(getter, base.clone(), vec![])
                };
            }
            let obj = &self.state.heap[*i];
            if let Some(v) = obj.props.get(k) {
                return Ok(v.clone());
            }
            let mut cursor = obj.prototype;
            while let Some(index) = cursor {
                let parent = &self.state.heap[index];
                if let Some(value) = parent.props.get(k) {
                    return Ok(value.clone());
                }
                cursor = parent.prototype;
            }
            if obj.date.is_some() {
                for name in [
                    "getTime",
                    "valueOf",
                    "toUTCString",
                    "toGMTString",
                    "toISOString",
                    "setTime",
                    "toString",
                    "setSeconds",
                    "getSeconds",
                    "setUTCSeconds",
                    "getUTCSeconds",
                ] {
                    if k == name {
                        return Ok(Native(name));
                    }
                }
            }
            if obj.dom.is_some()
                && matches!(
                    k,
                    "id" | "tagName" | "nodeName" | "nodeType" | "ownerDocument"
                        | "children" | "childNodes" | "firstChild" | "lastChild"
                        | "firstElementChild" | "lastElementChild" | "childElementCount"
                        | "parentNode" | "parentElement" | "innerHTML" | "outerHTML"
                        | "value" | "href" | "src" | "title" | "name" | "type" | "lang"
                        | "dir" | "hidden" | "disabled" | "checked" | "selected"
                        | "attributes" | "namespaceURI" | "localName" | "prefix"
                        | "isConnected" | "shadowRoot" | "assignedSlot" | "offsetWidth"
                        | "offsetHeight" | "offsetTop" | "offsetLeft" | "clientWidth"
                        | "clientHeight" | "scrollWidth" | "scrollHeight" | "scrollTop"
                        | "scrollLeft" | "nodeValue" | "baseURI" | "textContent"
                )
            {
                let dom = obj.dom.clone().unwrap_or_default();
                let snapshot = find(self.root, &dom).map(|el| {
                    (
                        el.tag.clone(),
                        el.attrs.clone(),
                        el.children
                            .iter()
                            .filter_map(|child| match child {
                                Node::Element(e) => e.handle.clone(),
                                _ => None,
                            })
                            .collect::<Vec<_>>(),
                        el.text(),
                    )
                });
                let (tag, attrs, child_handles, text_content) =
                    snapshot.unwrap_or_default();
                let attr = |name: &str| {
                    attrs
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(name))
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default()
                };
                return Ok(match k {
                    "id" => text(attr("id")),
                    "tagName" | "nodeName" => text(tag.to_ascii_uppercase()),
                    "localName" => text(tag.clone()),
                    "nodeType" => Num(1.),
                    "ownerDocument" => Obj(DOC),
                    "children" | "childNodes" | "attributes" => {
                        let mut values = vec![];
                        if k == "attributes" {
                            for (name, value) in &attrs {
                                let id = self.alloc(Object::default())?;
                                self.put(id, "name".into(), text(name.clone()))?;
                                self.put(id, "value".into(), text(value.clone()))?;
                                values.push(Obj(id));
                            }
                        } else {
                            for handle in child_handles {
                                values.push(self.element(handle)?);
                            }
                        }
                        self.array(values)?
                    }
                    "firstChild" | "firstElementChild" => match child_handles.first() {
                        Some(handle) => self.element(handle.clone())?,
                        None => Null,
                    },
                    "lastChild" | "lastElementChild" => match child_handles.last() {
                        Some(handle) => self.element(handle.clone())?,
                        None => Null,
                    },
                    "childElementCount" => Num(child_handles.len() as f64),
                    "parentNode" | "parentElement" => {
                        fn parent(node: &Node, id: &str) -> Option<String> {
                            let Node::Element(el) = node else { return None };
                            for child in &el.children {
                                if let Node::Element(e) = child {
                                    if e.handle.as_deref() == Some(id)
                                        || (!id.starts_with('\0')
                                            && e.attr("id") == Some(id))
                                    {
                                        return el.handle.clone();
                                    }
                                }
                                if let Some(found) = parent(child, id) {
                                    return Some(found);
                                }
                            }
                            None
                        }
                        match parent(self.root, &dom) {
                            Some(handle) => self.element(handle)?,
                            None => Null,
                        }
                    }
                    "innerHTML" | "outerHTML" | "textContent" => text(text_content),
                    "value" => text(attr("value")),
                    "href" => text(attr("href")),
                    "src" => text(attr("src")),
                    "title" => text(attr("title")),
                    "name" => text(attr("name")),
                    "type" => text(attr("type")),
                    "lang" => text(attr("lang")),
                    "dir" => text(attr("dir")),
                    "hidden" => Bool(attrs.iter().any(|(k, _)| k == "hidden")),
                    "disabled" => Bool(attrs.iter().any(|(k, _)| k == "disabled")),
                    "checked" => Bool(attrs.iter().any(|(k, _)| k == "checked")),
                    "selected" => Bool(attrs.iter().any(|(k, _)| k == "selected")),
                    "namespaceURI" => text("http://www.w3.org/1999/xhtml"),
                    "prefix" | "shadowRoot" | "assignedSlot" | "nodeValue" => Null,
                    "isConnected" => Bool(true),
                    "baseURI" => text(
                        self.state.heap[DOC]
                            .props
                            .get("URL")
                            .map(|v| v.string())
                            .unwrap_or_default(),
                    ),
                    _ => Num(0.),
                });
            }
            if obj.dom.is_some() && k == "classList" {
                let id = self.alloc(Object::default())?;
                for (method, native) in [
                    ("add", "classList.add"),
                    ("remove", "classList.remove"),
                    ("toggle", "classList.toggle"),
                    ("contains", "classList.contains"),
                ] {
                    self.put(id, method.into(), Native(native))?;
                }
                self.put(id, "__element".into(), base.clone())?;
                return Ok(Obj(id));
            }
            if obj.dom.is_some() && k == "dataset" {
                let dom = obj.dom.clone().unwrap_or_default();
                let attrs: Vec<(String, String)> = find(self.root, &dom)
                    .map(|el| el.attrs.clone())
                    .unwrap_or_default();
                let id = self.alloc(Object::default())?;
                {
                    for (attr, value) in &attrs {
                        if let Some(rest) = attr.strip_prefix("data-") {
                            let mut key = String::new();
                            let mut upper = false;
                            for c in rest.chars() {
                                if c == '-' {
                                    upper = true;
                                } else if upper {
                                    key.extend(c.to_uppercase());
                                    upper = false;
                                } else {
                                    key.push(c);
                                }
                            }
                            self.put(id, key, text(value))?;
                        }
                    }
                }
                return Ok(Obj(id));
            }
            if obj.dom.is_some() {
                for name in [
                    "setAttribute",
                    "appendChild",
                    "removeChild",
                    "getAttribute",
                    "addEventListener",
                    "removeEventListener",
                    "append",
                    "prepend",
                    "remove",
                    "removeAttribute",
                    "hasAttribute",
                    "toggleAttribute",
                    "querySelector",
                    "querySelectorAll",
                    "getElementsByTagName",
                    "getElementsByClassName",
                    "closest",
                    "matches",
                    "focus",
                    "blur",
                    "click",
                    "scrollIntoView",
                    "getBoundingClientRect",
                    "cloneNode",
                    "insertBefore",
                    "replaceChild",
                    "insertAdjacentElement",
                    "insertAdjacentHTML",
                ] {
                    if k == name {
                        return Ok(Native(name));
                    }
                }
            }
            if obj.array {
                for name in [
                    "splice", "shift", "unshift", "reverse", "forEach", "map", "filter", "some",
                    "every", "indexOf", "slice", "includes", "find", "findIndex", "flat",
                    "flatMap", "entries", "keys", "values", "at", "fill", "reduce",
                ] {
                    if k == name {
                        return Ok(Native(match name {
                            "indexOf" => "array.indexOf",
                            "slice" => "array.slice",
                            "includes" => "array.includes",
                            "find" => "array.find",
                            "findIndex" => "array.findIndex",
                            "flat" => "array.flat",
                            "flatMap" => "array.flatMap",
                            "entries" => "array.entries",
                            "keys" => "array.keys",
                            "values" => "array.values",
                            "at" => "array.at",
                            "fill" => "array.fill",
                            "reduce" => "array.reduce",
                            other => other,
                        }));
                    }
                }
            }
            if obj.array && k == "concat" {
                return Ok(Native("concat"));
            }
            if obj.array && matches!(k, "join" | "push" | "pop") {
                return Ok(Native(match k {
                    "join" => "join",
                    "push" => "push",
                    _ => "pop",
                }));
            }
        }
        if let Str(s) = base {
            if k == "length" {
                return Ok(Num(s.encode_utf16().count() as f64));
            }
            if let Ok(i) = k.parse::<usize>() {
                return Ok(s.chars().nth(i).map_or(U, |c| text(c.to_string())));
            }
            for m in [
                "replace",
                "match",
                "toUpperCase",
                "toLowerCase",
                "slice",
                "charAt",
                "charCodeAt",
                "substring",
                "substr",
                "indexOf",
                "split",
                "trim",
                "includes",
                "startsWith",
                "endsWith",
                "repeat",
                "padStart",
                "padEnd",
                "trimStart",
                "trimEnd",
                "replaceAll",
                "at",
                "codePointAt",
                "normalize",
                "lastIndexOf",
            ] {
                if k == m {
                    return Ok(Native(m));
                }
            }
        }
        if self.callable(base) && k == "bind" {
            return Ok(Native("bind"));
        }
        if self.callable(base) && k == "apply" {
            return Ok(Native("apply"));
        }
        if k == "call" && self.callable(base) {
            return Ok(Native("call"));
        }
        if k == "hasOwnProperty" {
            return Ok(Native("hasOwnProperty"));
        }
        if k == "toString" {
            return Ok(Native("toString"));
        }
        Ok(U)
    }
    fn callable(&self, v: &V) -> bool {
        matches!(v, Native(_))
            || matches!(v,Obj(i) if (self.state.heap[*i].function.is_some() || self.state.heap[*i].bound.is_some()))
    }
    fn queue(&mut self, kind: Task, at: u64, callback: V, args: Vec<V>) -> Res<()> {
        if self.state.pending.len() >= 128 {
            return Err(Error("callback budget"));
        }
        self.state.pending.push(Job {
            kind,
            owner: self.owner,
            at,
            callback,
            args,
        });
        Ok(())
    }
    fn run_job(&mut self, job: Job) -> Res {
        let (kind, target) = match job.kind {
            Task::Timer(_) => return self.invoke(job.callback, Obj(GLOBAL), job.args),
            Task::Ready(id) => ("DOMContentLoaded", id),
            Task::Load | Task::OnLoad => ("load", GLOBAL),
        };
        let event = self.alloc(Object {
            props: BTreeMap::from([
                ("type".into(), text(kind)),
                ("target".into(), Obj(DOC)),
                ("currentTarget".into(), Obj(target)),
            ]),
            ..Default::default()
        })?;
        self.invoke(job.callback, Obj(target), vec![Obj(event)])
    }
    fn url_encode(&mut self, input: &str, part: &str) -> Res<String> {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let escape = |c: u8| match part {
            "search" => !(0x21..=0x7e).contains(&c) || b"\"#'<>".contains(&c),
            "pathname" => !(0x21..=0x7e).contains(&c) || b"\"#<>?^`{}".contains(&c),
            "hash" => !(0x21..=0x7e).contains(&c) || b"\"<>`".contains(&c),
            _ => !c.is_ascii_alphanumeric() && !b"-_.!~*'()".contains(&c),
        };
        let len = input.len() + 2 * input.bytes().filter(|&b| escape(b)).count();
        self.charge(len)?;
        let mut encoded = String::with_capacity(len);
        for b in input.bytes() {
            if escape(b) {
                encoded.push('%');
                encoded.push(HEX[(b >> 4) as usize] as char);
                encoded.push(HEX[(b & 15) as usize] as char);
            } else {
                encoded.push(b as char);
            }
        }
        Ok(encoded)
    }
    fn location_part(&mut self, k: &str, v: V) -> Res {
        let raw = self.primitive(v.clone(), true)?.string();
        let loc = &self.state.heap[LOCATION].props;
        let part = |name: &str| {
            loc.get(name)
                .map(V::string)
                .ok_or(Error("invalid location"))
        };
        let mut url = part("origin")?;
        let path = part("pathname")?;
        let search = part("search")?;
        if k == "pathname" {
            if !raw.starts_with('/') {
                url.push('/');
            }
            url.push_str(&self.url_encode(&raw, k)?);
        } else {
            url.push_str(&path);
        }
        if k == "search" {
            if !raw.is_empty() {
                url.push('?');
                url.push_str(&self.url_encode(raw.strip_prefix('?').unwrap_or(&raw), k)?);
            }
        } else {
            url.push_str(&search);
        }
        if k == "hash" {
            let mut hash = String::new();
            if !raw.is_empty() {
                hash.push('#');
                hash.push_str(&self.url_encode(raw.strip_prefix('#').unwrap_or(&raw), k)?);
            }
            url.push_str(&hash);
            self.state.heap[LOCATION]
                .props
                .insert("hash".into(), text(hash));
            self.state.heap[LOCATION]
                .props
                .insert("href".into(), text(&url));
            self.state.heap[DOC].props.insert("URL".into(), text(url));
        } else {
            self.state.effects.navigation = Some(url);
        }
        Ok(v)
    }
    fn put(&mut self, id: usize, k: String, v: V) -> Res {
        if (id == LOCATION && k == "origin") || (id == DOC && k == "readyState") {
            return Ok(v);
        }
        if id == LOCATION && matches!(k.as_str(), "pathname" | "search" | "hash") {
            return self.location_part(&k, v);
        }
        if id == GLOBAL && k == "onload" {
            self.state.pending.retain(|job| job.kind != Task::OnLoad);
            if self.callable(&v) && self.state.phase != "complete" {
                self.queue(Task::OnLoad, 0, v.clone(), vec![])?;
            }
        }
        if (id == LOCATION && k == "href") || ((id == DOC || id == GLOBAL) && k == "location") {
            self.state.effects.navigation = Some(self.primitive(v.clone(), true)?.string());
            return Ok(v);
        }
        if id == DOC && k == "cookie" {
            let value = v.string();
            if value.len() <= 4096
                && self.state.effects.cookies.len() < 32
                && !value.chars().any(char::is_control)
            {
                if let Some((name, _)) = value.split(';').next().unwrap_or("").split_once('=') {
                    let old = self.state.heap[DOC].props["cookie"].string();
                    let mut visible: Vec<_> = old
                        .split("; ")
                        .filter(|pair| !pair.is_empty() && pair.split('=').next() != Some(name))
                        .collect();
                    visible.push(value.split(';').next().unwrap_or(""));
                    self.state.heap[DOC]
                        .props
                        .insert(k, text(visible.join("; ")));
                    self.state.effects.cookies.push(value);
                }
            }
            return Ok(v);
        }
        if k.len() > 8192 {
            return Err(Error("property length"));
        }
        if let Some((_, setter)) = self.accessor(id, &k) {
            if setter != U {
                self.invoke(setter, Obj(id), vec![v.clone()])?;
            }
            return Ok(v);
        }
        if !self.state.heap[id].props.contains_key(&k) {
            self.charge(32 + k.len())?;
        }
        let obj = &mut self.state.heap[id];
        if k == "arguments" {
            obj.lazy_args = None;
        }
        if obj.constant.contains(&k) {
            return Err(Error("assignment to constant"));
        }
        if obj.array {
            if k == "length" {
                let n = v.number();
                if n.fract() != 0. || !(0.0..=u32::MAX as f64).contains(&n) {
                    return Err(Error("array length"));
                }
                if obj.props.get("length").is_some_and(|len| len.number() > n) {
                    obj.props
                        .retain(|key, _| !array_index(key).is_some_and(|i| i as f64 >= n));
                }
            } else if let Some(i) = array_index(&k) {
                if obj
                    .props
                    .get("length")
                    .is_none_or(|v| v.number() <= i as f64)
                {
                    obj.props.insert("length".into(), Num((i + 1) as f64));
                }
            }
        }
        if let Some(target) = obj.dom.as_ref().or(obj.style.as_ref()) {
            if self.state.writes.len() >= 128 {
                return Err(Error("DOM budget"));
            }
            let prop = match k.as_str() {
                "fontWeight" => "font-weight",
                "className" => "class",
                x => x,
            };
            self.state.dom_version += 1;
            self.state
                .writes
                .push((target.clone(), prop.into(), v.string()));
        }
        obj.props.insert(k, v.clone());
        Ok(v)
    }
    fn primitive(&mut self, value: V, prefer_string: bool) -> Res {
        let Obj(i) = value else { return Ok(value) };
        let keys = if prefer_string {
            ["toString", "valueOf"]
        } else {
            ["valueOf", "toString"]
        };
        for k in keys {
            let method = self.get(&value, k)?;
            if self.callable(&method) {
                let converted = if method == Native("toString") && self.state.heap[i].array {
                    self.invoke(Native("join"), value.clone(), vec![])?
                } else {
                    self.invoke(method, value.clone(), vec![])?
                };
                if !matches!(converted, Obj(_) | Native(_)) {
                    return Ok(converted);
                }
            }
        }
        Err(Error("cannot convert object to primitive"))
    }
    #[inline]
    fn name(&mut self, k: &str, env: usize) -> Res {
        match k {
            "true" => return Ok(Bool(true)),
            "false" => return Ok(Bool(false)),
            "null" => return Ok(Null),
            "undefined" => return Ok(U),
            "arguments" => {
                let i = self.scope(env, k).ok_or(Error("unbound identifier"))?;
                if let Some(args) = self.state.heap[i].lazy_args.take() {
                    let array = self.array(args)?;
                    self.put(i, "arguments".into(), array)?;
                }
                return Ok(self.state.heap[i].props[k].clone());
            }
            _ => {}
        }
        let mut current = Some(env);
        while let Some(id) = current {
            let obj = &self.state.heap[id];
            if let Some(value) = obj.props.get(k) {
                return Ok(value.clone());
            }
            current = obj.parent;
        }
        if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
            eprintln!("JS unbound identifier: {k}");
        }
        Err(Error("unbound identifier"))
    }
    // Read immediate operands in the instruction that uses them. Nested
    // expressions and loop bodies still require a separate guarded dispatch.
    #[inline]
    fn operand(&mut self, t: &Tree, env: usize) -> Res {
        match t.as_ref() {
            N::Num(n) => Ok(Num(*n)),
            N::Name(k) => self.name(k, env),
            _ => self.eval(t, env),
        }
    }
    fn property_key(&mut self, node: &Tree, env: usize) -> Res<String> {
        if let N::Text(name) = node.as_ref() {
            self.charge(name.len())?;
            return Ok(name.clone());
        }
        let value = self.operand(node, env)?;
        Ok(self.primitive(value, true)?.string())
    }
    fn reference(&mut self, t: &Tree, env: usize) -> Res<(usize, String)> {
        match t.as_ref() {
            N::Name(k) => Ok((self.scope(env, k).unwrap_or(GLOBAL), k.clone())),
            N::Get(base, key) => {
                let obj = self.operand(base, env)?;
                let k = self.property_key(key, env)?;
                if let Obj(id) = obj {
                    Ok((id, k))
                } else {
                    Err(Error("invalid property assignment"))
                }
            }
            _ => Err(Error("invalid assignment")),
        }
    }
    #[inline]
    fn tick(&mut self) -> Res<()> {
        self.steps = self.steps.checked_sub(1).ok_or(Error("step budget"))?;
        if self.steps % 4096 == 0 && self.started.elapsed().as_secs() >= 6 {
            return Err(Error("time budget"));
        }
        Ok(())
    }
    fn eval(&mut self, t: &Tree, env: usize) -> Res {
        self.tick()?;
        if self.depth >= 384 {
            return Err(Error("call depth"));
        }
        self.depth += 1;
        let result = self.node(t, env);
        self.depth -= 1;
        result
    }
    fn statements(&mut self, body: &[Tree], env: usize) -> Res {
        for stmt in body {
            if matches!(stmt.as_ref(),N::Decl(k,_) if k=="function") {
                self.eval(stmt, env)?;
            }
        }
        let mut v = U;
        for stmt in body {
            if !matches!(stmt.as_ref(),N::Decl(k,_) if k=="function") {
                v = self.eval(stmt, env)?;
            }
        }
        Ok(v)
    }
    fn node(&mut self, t: &Tree, env: usize) -> Res {
        match t.as_ref() {
            N::Empty => Ok(U),
            N::Spread(x) => self.eval(x, env),
            N::Num(n) => Ok(Num(*n)),
            N::Text(s) => {
                self.charge(s.len())?;
                Ok(text(s))
            }
            N::Pattern(raw) => {
                let (pattern, flags) = raw[1..].rsplit_once('/').ok_or(Error("invalid pattern"))?;
                self.regexp(pattern, flags)
            }
            N::Name(k) => self.name(k, env),
            N::Array(items) => {
                let vals = self.values(items, env)?;
                self.array(vals)
            }
            N::Object(items) => {
                let i = self.alloc(Object {
                    prototype: self.state.prototypes.get("Object").copied(),
                    ..Default::default()
                })?;
                for (k, x) in items {
                    if k.is_empty() {
                        if let N::Spread(inner) = x.as_ref() {
                            if let Obj(source) = self.eval(inner, env)? {
                                let props: Vec<(String, V)> = self.state.heap[source]
                                    .props
                                    .iter()
                                    .map(|(k, v)| (k.clone(), v.clone()))
                                    .collect();
                                for (key, value) in props {
                                    self.put(i, key, value)?;
                                }
                            }
                            continue;
                        }
                    }
                    if k == "\0computed" {
                        if let N::Array(pair) = x.as_ref() {
                            let key = self.eval(&pair[0], env)?.string();
                            let v = self.eval(&pair[1], env)?;
                            self.put(i, key, v)?;
                            continue;
                        }
                    }
                    let v = self.eval(x, env)?;
                    self.put(i, k.clone(), v)?;
                }
                Ok(Obj(i))
            }
            N::Fn(_, params, _, arrow, ..) => {
                let mut scope = Some(env);
                while let Some(i) = scope {
                    if self.state.heap[i].captured {
                        break;
                    }
                    self.state.heap[i].captured = true;
                    scope = self.state.heap[i].parent;
                }
                let id = self.alloc(Object {
                    function: Some((t.clone(), env)),
                    ..Default::default()
                })?;
                if !arrow {
                    let proto = self.alloc(Object {
                        prototype: self.state.prototypes.get("Object").copied(),
                        ..Default::default()
                    })?;
                    self.put(proto, "constructor".into(), Obj(id))?;
                    self.put(id, "prototype".into(), Obj(proto))?;
                }
                self.put(id, "length".into(), Num(params.len() as f64))?;
                Ok(Obj(id))
            }
            N::Get(base, key) => {
                let obj = self.operand(base, env)?;
                let k = self.property_key(key, env)?;
                self.get(&obj, &k)
            }
            N::Call(callee, args) => {
                let (f, receiver) = if let N::Get(base, key) = callee.as_ref() {
                    let obj = self.operand(base, env)?;
                    let k = self.property_key(key, env)?;
                    (self.get(&obj, &k)?, obj)
                } else {
                    (self.operand(callee, env)?, Obj(GLOBAL))
                };
                if std::env::var_os("ASTEROID_JS_DEBUG").is_some()
                    && !self.callable(&f)
                {
                    let what = match callee.as_ref() {
                        N::Get(_, key) => match key.as_ref() {
                            N::Text(k) => format!(".{k}"),
                            _ => ".[expr]".into(),
                        },
                        N::Name(k) => k.clone(),
                        _ => "expr".into(),
                    };
                    eprintln!("JS not callable: {what} = {f:?}");
                }
                let a = self.values(args, env)?;
                if f == Native("eval") && matches!(callee.as_ref(),N::Name(k) if k=="eval") {
                    return self.dynamic(arg(&a, 0), env);
                }
                self.invoke(f, receiver, a)
            }
            N::Unary(op, x) => self.unary(op, x, env),
            N::Binary(op, l, r) => self.binary(op, l, r, env),
            N::Cond(..) => self.conditional(t, env),
            N::Block(b) => self.statements(b, env),
            N::Decl(kind, entries) => {
                let mut scope=env;
                if kind=="var"{
                    while self.state.heap[scope].catch_scope{scope=self.state.heap[scope].parent.unwrap_or(GLOBAL);}
                }
                for (key, x) in entries {
                    if kind == "var"
                        && matches!(x.as_ref(), N::Empty)
                        && self.state.heap[scope].props.contains_key(key)
                    {
                        continue;
                    }
                    let v = self.eval(x, env)?;
                    self.put(scope, key.clone(), v)?;
                    if kind == "const" {
                        self.state.heap[env].constant.insert(key.clone());
                    }
                }
                Ok(U)
            }
            N::Return(x) => Err(Flow::Return(self.operand(x, env)?)),
            N::Throw(x) => Err(Flow::Throw(self.eval(x, env)?)),
            N::Break(s) => Err(Flow::Break(s.clone())),
            N::Continue => Err(Flow::Continue),
            N::Label(k, body) => match self.eval(body, env) {
                Err(Flow::Break(label)) if label == *k => Ok(U),
                result => result,
            },
            N::Loop(init, c, next, body) => {
                self.eval(init, env)?;
                let boundary=self.state.heap.len();
                while self.eval(c, env)?.truth() {
                    if self.loop_body(body, env,boundary)? {
                        break;
                    }
                    self.eval(next, env)?;
                }
                Ok(U)
            }
            N::Do(body, c) => {
                let boundary=self.state.heap.len();
                loop {
                    if self.loop_body(body, env,boundary)? || !self.eval(c, env)?.truth() {
                        break;
                    }
                }
                Ok(U)
            }
            N::ForIn(k, x, body) => {
                let keys: Vec<String> = match self.eval(x, env)? {
                    Obj(i) => {
                        let obj = &self.state.heap[i];
                        obj.props
                            .keys()
                            .filter(|k| {
                                !((obj.array || obj.function.is_some()) && *k == "length"
                                    || obj.function.is_some() && *k == "prototype")
                            })
                            .cloned()
                            .collect()
                    }
                    Str(s) => {
                        if s.len() > 16384 {
                            return Err(Error("enumeration budget"));
                        }
                        (0..s.encode_utf16().count())
                            .map(|i| i.to_string())
                            .collect()
                    }
                    _ => vec![],
                };
                let boundary=self.state.heap.len();
                for name in keys {
                    self.put(env, k.clone(), text(name))?;
                    if self.loop_body(body, env,boundary)? {
                        break;
                    }
                }
                Ok(U)
            }
            N::ForOf(names, x, body) => {
                let value = self.eval(x, env)?;
                let mut items: Vec<V> = Vec::new();
                match &value {
                    Str(text) => {
                        if text.len() > 16384 {
                            return Err(Error("enumeration budget"));
                        }
                        items = text.chars().map(|c| V::Str(c.to_string().into())).collect();
                    }
                    Obj(i) => {
                        // Array, NodeList/HTMLCollection y array-like:
                        // length numérico e índices 0..length.
                        let len = match self.get(&value, "length")? {
                            Num(n) if n >= 0. => (n as usize).min(16384),
                            _ => 0,
                        };
                        if len > 0 || self.state.heap[*i].array {
                            for index in 0..len {
                                items.push(self.get(&value, &index.to_string())?);
                            }
                        } else if let Ok(iter_fn) = self.get(&value, "Symbol.iterator") {
                            let _ = iter_fn;
                        }
                    }
                    _ => return Err(Error("value is not iterable")),
                }
                let boundary = self.state.heap.len();
                for item in items {
                    for (key, name) in names {
                        let part = if key.is_empty() {
                            item.clone()
                        } else {
                            self.get(&item, key)?
                        };
                        self.put(env, name.clone(), part)?;
                    }
                    if self.loop_body(body, env, boundary)? {
                        break;
                    }
                }
                Ok(U)
            }
            N::Switch(x, cases) => {
                let v = self.eval(x, env)?;
                let mut index = None;
                for (i, (key, _)) in cases.iter().enumerate() {
                    if let Some(key) = key {
                        if self.eval(key, env)? == v {
                            index = Some(i);
                            break;
                        }
                    } else {
                        index = Some(i)
                    }
                }
                for (_, st) in cases.iter().skip(index.unwrap_or(cases.len())) {
                    match self.statements(st, env) {
                        Err(Flow::Break(k)) if k.is_empty() => break,
                        other => {
                            other?;
                        }
                    }
                }
                Ok(U)
            }
            N::Try(body, k, catch, finally) => {
                let outcome = self.eval(body, env);
                let outcome = match outcome {
                    Err(Error(
                        msg @ ("property of null or undefined"
                        | "invalid property assignment"
                        | "invalid event target"
                        | "value is not callable"
                        | "assignment to constant"
                        | "not a function"),
                    )) => {
                        let exception = self.native("TypeError", U, vec![text(msg)])?;
                        Err(Flow::Throw(exception))
                    }
                    Err(Error("unbound identifier" | "invalid assignment")) => Err(Flow::Throw(
                        self.native("ReferenceError", U, vec![text("unbound identifier")])?,
                    )),
                    other => other,
                };
                let result = match outcome {
                    Err(Flow::Throw(v)) if !k.is_empty() => {
                        let child = self.alloc(Object {
                            catch_scope:true,
                            parent: Some(env),
                            ..Default::default()
                        })?;
                        self.put(child, k.clone(), v)?;
                        self.eval(catch, child)
                    }
                    r => r,
                };
                self.eval(finally, env)?;
                result
            }
        }
    }
    // A chain comparing an unchanged number to literals has no getters,
    // conversions or calls between branches. Resolve its binding only once.
    fn numeric_test<'t>(
        &mut self,
        test: &'t Tree,
        env: usize,
        cached: &mut Option<(&'t str, f64)>,
    ) -> Option<bool> {
        let N::Binary(op, l, r) = test.as_ref() else {
            return None;
        };
        let (N::Name(key), N::Num(rhs)) = (l.as_ref(), r.as_ref()) else {
            return None;
        };
        let lhs = match *cached {
            Some((k, x)) if k == key => x,
            _ if key == "arguments" => return None,
            _ => match self.name(key, env) {
                Ok(Num(x)) => x,
                _ => return None,
            },
        };
        *cached = Some((key, lhs));
        Some(match op.as_str() {
            "==" | "===" => lhs == *rhs,
            "!=" | "!==" => lhs != *rhs,
            "<" => lhs < *rhs,
            ">" => lhs > *rhs,
            "<=" => lhs <= *rhs,
            ">=" => lhs >= *rhs,
            _ => return None,
        })
    }
    fn conditional(&mut self, tree: &Tree, env: usize) -> Res {
        let mut current = tree;
        let mut cached = None;
        while let N::Cond(test, yes, no) = current.as_ref() {
            let select = match self.numeric_test(test, env, &mut cached) {
                Some(value) => value,
                None => {
                    cached = None;
                    self.eval(test, env)?.truth()
                }
            };
            if select {
                return self.operand(yes, env);
            }
            current = no;
            if matches!(current.as_ref(), N::Cond(..)) {
                self.tick()?;
            }
        }
        self.operand(current, env)
    }
    fn loop_body(&mut self, body: &Tree, env: usize,boundary:usize) -> Res<bool> {
        let outcome=self.eval(body,env);
        self.reclaim(boundary,&outcome);
        match outcome {
            Ok(_) | Err(Flow::Continue) => Ok(false),
            Err(Flow::Break(k)) if k.is_empty() => Ok(true),
            Err(e) => Err(e),
        }
    }
    // Fuse only bounded lists of immediate operands into a call or array.
    fn values(&mut self, items: &[Tree], env: usize) -> Res<Vec<V>> {
        let mut out = Vec::new();
        for x in items {
            if let N::Spread(inner) = x.as_ref() {
                let value = self.eval(inner, env)?;
                match &value {
                    Str(text) => {
                        out.extend(text.chars().map(|c| V::Str(c.to_string().into())));
                    }
                    Obj(_) => {
                        let len = match self.get(&value, "length")? {
                            Num(n) if n >= 0. => (n as usize).min(16384),
                            _ => 0,
                        };
                        for index in 0..len {
                            out.push(self.get(&value, &index.to_string())?);
                        }
                    }
                    _ => return Err(Error("value is not iterable")),
                }
            } else if items.len() <= 8 {
                out.push(self.operand(x, env)?);
            } else {
                out.push(self.eval(x, env)?);
            }
        }
        Ok(out)
    }
    fn unary(&mut self, op: &str, x: &Tree, env: usize) -> Res {
        if matches!(op, "++" | "--" | "post++" | "post--") {
            let (id, k) = self.reference(x, env)?;
            let n = self.get(&Obj(id), &k)?.number();
            let new = self.put(id, k, Num(n + if op.ends_with("++") { 1. } else { -1. }))?;
            return Ok(if op.starts_with("post") { Num(n) } else { new });
        }
        if op == "typeof"
            && matches!(x.as_ref(),N::Name(k) if self.scope(env,k).is_none()&&!matches!(k.as_str(),"true"|"false"|"null"))
        {
            return Ok(text("undefined"));
        }
        if op == "new" {
            let (f, params) = match x.as_ref() {
                N::Call(callee, args) => (self.eval(callee, env)?, self.values(args, env)?),
                _ => (self.eval(x, env)?, vec![]),
            };
            let prototype = match self.get(&f, "prototype")? {
                Obj(i) => Some(i),
                _ => None,
            };
            let object = Obj(self.alloc(Object {
                prototype,
                ..Default::default()
            })?);
            let result = self.invoke(f, object.clone(), params)?;
            return Ok(if matches!(result, Obj(_) | Native(_)) {
                result
            } else {
                object
            });
        }
        if op == "await" || op == "yield" {
            let v = self.operand(x, env)?;
            if let Obj(i) = &v {
                if let Some(state) = self.state.heap[*i].props.get("__promise_state") {
                    let value = self.state.heap[*i]
                        .props
                        .get("__promise_value")
                        .cloned()
                        .unwrap_or(U);
                    return if state.string() == "rejected" {
                        Err(Flow::Throw(value))
                    } else {
                        Ok(value)
                    };
                }
            }
            return Ok(v);
        }
        if op == "delete" {
            let (i, k) = self.reference(x, env)?;
            self.state.heap[i].accessors.remove(&k);
            self.state.heap[i].props.remove(&k);
            return Ok(Bool(true));
        }
        let v = self.operand(x, env)?;
        Ok(match op {
            "!" => Bool(!v.truth()),
            "~" => Num((!v.int()) as f64),
            "-" => Num(-v.number()),
            "+" => Num(v.number()),
            "void" => U,
            "typeof" => text(if self.callable(&v) {
                "function"
            } else {
                match v {
                    Symbol(_) => "symbol",
                    Str(_) => "string",
                    U => "undefined",
                    Bool(_) => "boolean",
                    Num(_) => "number",
                    _ => "object",
                }
            }),
            _ => return Err(Error("unknown unary operator")),
        })
    }
    fn binary(&mut self, op: &str, l: &Tree, r: &Tree, env: usize) -> Res {
        // Evaluate sequences iteratively. Each expression is independently
        // budgeted, without adding one interpreter frame per comma.
        if op == "," {
            let mut cursor = l;
            let mut rest = Vec::new();
            while let N::Binary(next, a, b) = cursor.as_ref() {
                if next != "," {
                    break;
                }
                rest.push(b);
                cursor = a;
            }
            self.eval(cursor, env)?;
            for item in rest.into_iter().rev() {
                self.eval(item, env)?;
            }
            return self.eval(r, env);
        }
        if op.ends_with('=') && !matches!(op, "===" | "!==" | "==" | "!=" | "<=" | ">=") {
            let (id, key) = self.reference(l, env)?;
            let old = if op == "=" {
                U
            } else {
                self.get(&Obj(id), &key)?
            };
            let v = self.operand(r, env)?;
            let v = if op == "=" {
                v
            } else {
                self.compute(&op[..op.len() - 1], old, v)?
            };
            return self.put(id, key, v);
        }
        let a = self.operand(l, env)?;
        match op {
            "&&" if !a.truth() => return Ok(a),
            "||" if a.truth() => return Ok(a),
            "??" if !matches!(a, Null | U) => return Ok(a),
            "&&" | "||" | "??" => return self.operand(r, env),
            _ => {}
        }
        let b = self.operand(r, env)?;
        self.compute(op, a, b)
    }
    fn compute(&mut self, op: &str, a: V, b: V) -> Res {
        let (a, b) = if (!matches!(a, Obj(_)) && !matches!(b, Obj(_)))
            || matches!(op, "===" | "!==" | "instanceof" | "in")
            || matches!(op, "==" | "!=")
                && (matches!(a, Obj(_) | Null | U) && matches!(b, Obj(_) | Null | U))
        {
            (a, b)
        } else {
            (self.primitive(a, false)?, self.primitive(b, false)?)
        };
        let (x, y) = (a.number(), b.number());
        Ok(match op {
            "+" if matches!(a, Str(_)) || matches!(b, Str(_)) => {
                let mut s = a.string();
                let t = b.string();
                self.charge(s.len() + t.len())?;
                s.push_str(&t);
                text(s)
            }
            "+" => Num(x + y),
            "-" => Num(x - y),
            "*" => Num(x * y),
            "/" => Num(x / y),
            "%" => Num(x % y),
            "**" => Num(x.powf(y)),
            "&" => Num((a.int() & b.int()) as f64),
            "|" => Num((a.int() | b.int()) as f64),
            "^" => Num((a.int() ^ b.int()) as f64),
            "<<" => Num(a.int().wrapping_shl(b.int() as u32) as f64),
            ">>" => Num(a.int().wrapping_shr(b.int() as u32) as f64),
            ">>>" => Num((a.int() as u32).wrapping_shr(b.int() as u32) as f64),
            "===" => Bool(a == b),
            "!==" => Bool(a != b),
            "==" | "!=" => {
                let same = match (&a, &b) {
                    (Null | U, Null | U) => true,
                    (Null | U, _) | (_, Null | U) => false,
                    (Num(_), Str(_)) | (Str(_), Num(_)) | (Bool(_), _) | (_, Bool(_)) => x == y,
                    _ => a == b,
                };
                Bool(same == (op == "=="))
            }
            "<" | "<=" | ">" | ">=" => {
                let cmp = if let (Str(l), Str(r)) = (&a, &b) {
                    l.partial_cmp(r)
                } else {
                    x.partial_cmp(&y)
                };
                Bool(cmp.is_some_and(|c| match op {
                    "<" => c.is_lt(),
                    "<=" => c.is_le(),
                    ">" => c.is_gt(),
                    _ => c.is_ge(),
                }))
            }
            "instanceof" => {
                let Obj(target) = self.get(&b, "prototype")? else {
                    return Err(Error("invalid prototype"));
                };
                let mut cursor = match a {
                    Obj(i) => self.state.heap[i].prototype,
                    _ => None,
                };
                while let Some(id) = cursor {
                    if id == target {
                        return Ok(Bool(true));
                    }
                    cursor = self.state.heap[id].prototype;
                }
                Bool(false)
            }
            "in" => Bool(!matches!(self.get(&b, &a.string())?, U)),
            _ => return Err(Error("unsupported binary operator")),
        })
    }
    fn invoke(&mut self, callee: V, receiver: V, args: Vec<V>) -> Res {
        if self.steps % 4096 == 0 && self.started.elapsed().as_secs() >= 6 {
            return Err(Error("time budget"));
        }
        if self.depth >= 384 {
            return Err(Error("call depth"));
        }
        self.depth += 1;
        let result = match callee {
            Obj(i) => self.user_call(i, receiver, args),
            Native(name) => self.native(name, receiver, args),
            other => {
                if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
                    eprintln!("JS value is not callable: {other:?}");
                }
                Err(Error("value is not callable"))
            }
        };
        self.depth -= 1;
        result
    }
    // At a function or loop boundary, caller temporaries can only point into the
    // older region. Trace outgoing references before recycling new slots.
    fn reclaim(&mut self, boundary: usize, outcome: &Res) {
        if self.allocations < 2048 || self.state.heap.len().saturating_sub(boundary) < 512 {
            return;
        }
        self.allocations = 0;
        let mut live = vec![false; self.state.heap.len()];
        let mut work: Vec<usize> = (0..boundary).collect();
        fn record(work: &mut Vec<usize>, v: &V) {
            if let Obj(i) = v {
                work.push(*i)
            }
        }
        if let Ok(v) | Err(Flow::Return(v) | Flow::Throw(v)) = outcome {
            record(&mut work, v);
        }
        work.extend(self.state.elements.values().copied());
        for job in &self.state.pending {
            record(&mut work, &job.callback);
            for item in &job.args {
                record(&mut work, item);
            }
        }
        while let Some(i) = work.pop() {
            if live[i] {
                continue;
            }
            live[i] = true;
            let o = &self.state.heap[i];
            work.extend(o.parent);
            work.extend(o.prototype);
            if let Some((_, scope)) = &o.function {
                work.push(*scope);
            }
            if let Some((f, receiver, args)) = &o.bound {
                record(&mut work, f);
                record(&mut work, receiver);
                for arg in args {
                    record(&mut work, arg);
                }
            }
            for (get, set) in o.accessors.values() {
                record(&mut work, get);
                record(&mut work, set);
            }
            if let Some(args) = &o.lazy_args {
                for value in args {
                    record(&mut work, value)
                }
            }
            for item in o.props.values() {
                record(&mut work, item);
            }
        }
        let end = live.iter().rposition(|v| *v).map_or(boundary, |i| i + 1);
        self.state.free.retain(|i| *i < boundary);
        self.state.heap.truncate(end);
        for (i, &marked) in live[..end].iter().enumerate().skip(boundary) {
            if !marked {
                self.state.heap[i] = Object::default();
                self.state.free.push(i);
            }
        }
    }
    fn user_call(&mut self, id: usize, receiver: V, args: Vec<V>) -> Res {
        if let Some((f, receiver, mut initial)) = self.state.heap[id].bound.clone() {
            initial.extend(args);
            return self.invoke(f, receiver, initial);
        }
        let (tree, parent) = self.state.heap[id]
            .function
            .clone()
            .ok_or(Error("not a function"))?;
        let N::Fn(name, params, body, arrow, ..) = tree.as_ref() else {
            return Err(Error("invalid function"));
        };
        let boundary = self.state.heap.len();
        let env = self.alloc(Object {
            parent: Some(parent),
            ..Default::default()
        })?;
        if !arrow {
            self.put(
                env,
                "this".into(),
                if matches!(receiver, Null | U) {
                    Obj(GLOBAL)
                } else {
                    receiver
                },
            )?;
            self.state.heap[env].lazy_args = Some(args.clone());
        }
        if !name.is_empty() {
            self.put(env, name.clone(), Obj(id))?;
        }
        for (i, key) in params.iter().enumerate() {
            self.put(env, key.clone(), arg(&args, i))?;
        }
        let outcome = self.eval(body, env);
        // Return short-lived local slots to the pool. Closure environments
        // remain live and are traced at later function boundaries.
        if !self.state.heap[env].captured {
            let released = self.state.heap[env]
                .props
                .keys()
                .map(|k| 32 + k.len())
                .sum::<usize>();
            self.bytes = self.bytes.saturating_add(released).min(self.initial_bytes);
            self.state.heap[env] = Object::default();
            self.state.free.push(env);
        }
        self.reclaim(boundary, &outcome);
        match outcome {
            Ok(_) => Ok(U),
            Err(Flow::Return(v)) => Ok(v),
            e => e,
        }
    }
    fn element(&mut self, key: String) -> Res {
        if let Some(i) = self.state.elements.get(&key) {
            return Ok(Obj(*i));
        }
        let Some(el) = find(self.root, &key) else {
            return Ok(Null);
        };
        let lookup = el.handle.clone().unwrap_or_else(|| key.clone());
        if let Some(&id) = self.state.elements.get(&lookup) {
            return Ok(Obj(id));
        }
        let class = el.attr("class").unwrap_or("").to_string();
        let id = el.attr("id").unwrap_or("").to_string();
        let tag = el.tag.to_ascii_uppercase();
        let content = if key.starts_with("\0tag:") {
            String::new()
        } else {
            el.text()
        };
        self.charge(id.len() + tag.len())?;
        let value = self.wrap_element(lookup, class, content)?;
        if let Obj(index) = value {
            self.state.heap[index].props.extend([
                ("tagName".into(), text(&tag)),
                ("nodeName".into(), text(tag)),
                ("id".into(), text(id)),
            ]);
        }
        Ok(value)
    }
    fn query(&mut self, method: &'static str, input: &str) -> Res {
        use super::Query;
        self.charge(input.len())?;
        let single = matches!(method, "querySelector" | "getElementById");
        let query = match method {
            "getElementById" => Query::Id(input),
            "getElementsByTagName" => Query::Tag(input),
            "getElementsByName" => Query::Name(input),
            "getElementsByClassName" => Query::Classes(input.split_ascii_whitespace().collect()),
            _ => match super::super::css_selectors::selectors(input) {
                Some(selectors) => Query::Css(selectors),
                None => {
                    let exception =
                        self.native("SyntaxError", U, vec![text("Invalid selector")])?;
                    return Err(Flow::Throw(exception));
                }
            },
        };
        let mut keys = vec![];
        // Preview the current script's mutations without committing them.
        // On an exception the embedding renderer rolls the script back.
        let snapshot = if self.state.writes.is_empty() {
            None
        } else {
            let mut root = self.root.clone();
            Self::apply_writes(
                &mut root,
                &mut self.state.detached.clone(),
                self.state.writes.clone(),
            )?;
            Some(root)
        };
        query
            .visit(
                snapshot.as_ref().unwrap_or(self.root),
                &mut vec![],
                single,
                &mut keys,
                &mut self.steps,
            )
            .map_err(Error)?;
        if self.started.elapsed().as_secs() >= 6 {
            return Err(Error("time budget"));
        }
        if single {
            return keys.pop().map_or(Ok(Null), |key| self.element(key));
        }
        let values = keys
            .into_iter()
            .map(|key| self.element(key))
            .collect::<Res<Vec<_>>>()?;
        let result = self.array(values)?;
        if let Obj(i) = result {
            self.state.heap[i]
                .props
                .insert("item".into(), Native("item"));
            if method != "querySelectorAll" {
                self.state.heap[i].collection =
                    Some((method, Rc::from(input), self.state.dom_version));
            }
        }
        Ok(result)
    }
    fn wrap_element(&mut self, key: String, class: String, content: String) -> Res {
        self.charge(content.len() + key.len() + class.len())?;
        let style = self.alloc(Object {
            style: Some(key.clone()),
            ..Default::default()
        })?;
        let el = self.alloc(Object {
            dom: Some(key.clone()),
            ..Default::default()
        })?;
        self.state.heap[el].props.extend([
            ("style".into(), Obj(style)),
            ("className".into(), text(class)),
            ("textContent".into(), text(content)),
        ]);
        self.state.elements.insert(key, el);
        Ok(Obj(el))
    }
    // Dynamic source remains inside this interpreter, sharing its resource limits.
    fn dynamic(&mut self, value: V, scope: usize) -> Res {
        let Str(source) = value else { return Ok(value) };
        if source.len() > 131072 || self.dynamic_depth >= 4 {
            return Err(Error("dynamic source limit"));
        }
        self.charge(source.len() * 3 + 64)?;
        let program = match super::syntax::parse(&source) {
            Ok(program) => program,
            Err(at) => {
                let error = self.native(
                    "SyntaxError",
                    U,
                    vec![text(format!("Invalid script at byte {at}"))],
                )?;
                return Err(Flow::Throw(error));
            }
        };
        self.dynamic_depth += 1;
        let result = self.eval(&program, scope);
        self.dynamic_depth -= 1;
        result
    }
    fn regexp(&mut self, pattern: &str, flags: &str) -> Res {
        let id = self.alloc(Object {
            prototype: self.state.prototypes.get("RegExp").copied(),
            ..Default::default()
        })?;
        self.put(id, "source".into(), text(pattern))?;
        self.put(id, "flags".into(), text(flags))?;
        self.put(id, "lastIndex".into(), Num(0.))?;
        for key in ["test", "exec"] {
            self.put(id, key.into(), Native(key))?;
        }
        Ok(Obj(id))
    }
    fn strings(&mut self, name: &str, receiver: V, first: V, replacement: V) -> Res {
        let (input, pattern) = if matches!(name, "test" | "exec") {
            (first.string(), receiver)
        } else {
            (receiver.string(), first)
        };
        self.charge(input.len())?;
        let (hits, global) = if let Obj(_) = pattern {
            let src = self.get(&pattern, "source")?.string();
            let flags = self.get(&pattern, "flags")?.string();
            (
                pattern::find(&input, &src, &flags).map_err(Error)?,
                flags.contains('g'),
            )
        } else if name == "match" {
            (
                pattern::find(&input, &pattern.string(), "").map_err(Error)?,
                false,
            )
        } else {
            let literal = pattern.string();
            (
                input
                    .find(&literal)
                    .map(|i| pattern::Hit {
                        start: i,
                        end: i + literal.len(),
                        groups: [None; 9],
                    })
                    .into_iter()
                    .collect(),
                false,
            )
        };
        if name == "test" {
            return Ok(Bool(!hits.is_empty()));
        }
        if name == "exec" || name == "match" {
            let Some(first) = hits.first() else {
                return Ok(Null);
            };
            if global && name == "match" {
                return self.array(hits.iter().map(|h| text(&input[h.start..h.end])).collect());
            }
            let mut parts = vec![text(&input[first.start..first.end])];
            for g in first.groups.iter().flatten() {
                parts.push(text(&input[g.0..g.1]))
            }
            let array = self.array(parts)?;
            if let Obj(id) = array {
                self.put(id, "index".into(), Num(first.start as f64))?;
            }
            return Ok(array);
        }
        let mut result = String::new();
        let mut offset = 0;
        for hit in hits {
            result.push_str(&input[offset..hit.start]);
            let found = &input[hit.start..hit.end];
            if self.callable(&replacement) {
                let mut args = vec![text(found)];
                for g in hit.groups.iter().flatten() {
                    args.push(text(&input[g.0..g.1]))
                }
                args.push(Num(hit.start as f64));
                args.push(text(&input));
                let inserted = self.invoke(replacement.clone(), U, args)?.string();
                self.charge(inserted.len())?;
                result.push_str(&inserted);
            } else {
                let template = replacement.string();
                self.charge(template.len())?;
                let mut chars = template.chars().peekable();
                while let Some(c) = chars.next() {
                    if c == '$' {
                        match chars.peek().copied() {
                            Some('$') => {
                                chars.next();
                                result.push('$');
                                continue;
                            }
                            Some('&') => {
                                chars.next();
                                self.charge(found.len())?;
                                result.push_str(found);
                                continue;
                            }
                            Some(n @ '1'..='9') => {
                                if let Some((a, b)) = hit.groups[n as usize - '1' as usize] {
                                    chars.next();
                                    self.charge(b - a)?;
                                    result.push_str(&input[a..b]);
                                    continue;
                                }
                            }
                            _ => {}
                        }
                    }
                    result.push(c);
                }
            }
            offset = hit.end;
        }
        result.push_str(&input[offset..]);
        Ok(text(result))
    }
    fn native(&mut self, name: &'static str, receiver: V, args: Vec<V>) -> Res {
        let first = arg(&args, 0);
        let second = arg(&args, 1);
        match name {
            "JSON.parse" => {
                let input = self.primitive(first, true)?.string();
                if self.callable(&second) {
                    return Err(Error("unsupported JSON reviver"));
                }
                self.charge(input.len())?;
                let mut parser = Json(&input);
                match parser.value(self, 0) {
                    Ok(value) if parser.ws().is_empty() => Ok(value),
                    Ok(_) | Err(Error("invalid JSON")) => {
                        let ex = self.native("SyntaxError", U, vec![text("Invalid JSON")])?;
                        Err(Flow::Throw(ex))
                    }
                    Err(e) => Err(e),
                }
            }
            "encodeURIComponent" => {
                let value = self.primitive(first, true)?.string();
                Ok(text(self.url_encode(&value, "component")?))
            }
            "location.toString" => self.get(&Obj(LOCATION), "href"),
            "location.replace" | "location.assign" | "location.reload" => {
                let url = if name == "location.reload" {
                    self.get(&Obj(LOCATION), "href")?.string()
                } else {
                    self.primitive(first, true)?.string()
                };
                self.state.effects.navigation = Some(url);
                Ok(U)
            }
            "RegExp" => self.regexp(
                &if first == U {
                    String::new()
                } else {
                    first.string()
                },
                &if second == U {
                    String::new()
                } else {
                    second.string()
                },
            ),
            "test" | "exec" | "replace" | "match" => self.strings(name, receiver, first, second),
            "performance.now" => Ok(Num(self.started.elapsed().as_secs_f64() * 1000.0)),
            "getSeconds" | "setSeconds" | "getUTCSeconds" | "setUTCSeconds" => {
                let Obj(i) = receiver else {
                    return Err(Error("invalid date receiver"));
                };
                let n = self.state.heap[i].date.ok_or(Error("invalid date"))?;
                if name.starts_with("get") {
                    return Ok(Num(n.div_euclid(1000.).rem_euclid(60.)));
                }
                let ms = if second == U {
                    n.rem_euclid(1000.)
                } else {
                    second.number().trunc()
                };
                let next = n.div_euclid(60000.) * 60000. + first.number().trunc() * 1000. + ms;
                self.state.heap[i].date = Some(next);
                Ok(Num(next))
            }
            "Date" => {
                let n = if first == U {
                    self.native("Date.now", U, vec![])?.number()
                } else {
                    first.number()
                };
                let Obj(i) = receiver else {
                    return Err(Error("invalid date receiver"));
                };
                if i == GLOBAL {
                    return Ok(text(date_string(n, false)));
                }
                self.state.heap[i].date = Some(n);
                Ok(receiver)
            }
            "getTime" | "valueOf" | "toUTCString" | "toGMTString" | "toISOString" | "setTime" => {
                let Obj(i) = receiver else {
                    return Err(Error("invalid date receiver"));
                };
                let n = self.state.heap[i].date.ok_or(Error("invalid date"))?;
                if name == "setTime" {
                    self.state.heap[i].date = Some(first.number());
                    return Ok(Num(first.number()));
                }
                if name == "getTime" || name == "valueOf" {
                    return Ok(Num(n));
                }
                Ok(text(date_string(n, name == "toISOString")))
            }
            "Date.now" => Ok(Num(std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as f64)),
            "Error" | "TypeError" | "RangeError" | "ReferenceError" | "SyntaxError" => {
                let id = self.alloc(Object {
                    prototype: self.state.prototypes.get(name).copied(),
                    ..Default::default()
                })?;
                self.put(id, "name".into(), text(name))?;
                self.put(
                    id,
                    "message".into(),
                    if matches!(first, U) {
                        text("")
                    } else {
                        text(first.string())
                    },
                )?;
                Ok(Obj(id))
            }
            "Symbol" => {
                self.next_symbol += 1;
                Ok(Symbol(self.next_symbol))
            }
            "Promise" | "Promise.resolve" | "Promise.reject" | "Promise.all"
            | "Promise.race" => {
                // Promise síncrona mínima: estado y valor en props.
                // Suficiente para async/await y .then/.catch de las
                // páginas; no hay cola de microtareas real.
                let make = |vm: &mut Self, state: &str, value: V| -> Res {
                    let id = vm.alloc(Object {
                        prototype: vm.state.prototypes.get("Promise").copied(),
                        ..Default::default()
                    })?;
                    vm.put(id, "__promise_state".into(), text(state))?;
                    vm.put(id, "__promise_value".into(), value)?;
                    Ok(Obj(id))
                };
                match name {
                    "Promise.resolve" => {
                        if let Obj(i) = &first {
                            if self.state.heap[*i].props.contains_key("__promise_state") {
                                return Ok(first);
                            }
                        }
                        make(self, "fulfilled", first)
                    }
                    "Promise.reject" => make(self, "rejected", first),
                    "Promise.all" | "Promise.race" => {
                        let len = self.get(&first, "length")?.number() as usize;
                        let mut values = vec![];
                        for index in 0..len.min(16384) {
                            let item = self.get(&first, &index.to_string())?;
                            if let Obj(i) = &item {
                                let state = self
                                    .state
                                    .heap[*i]
                                    .props
                                    .get("__promise_state")
                                    .map(|v| v.string())
                                    .unwrap_or_default();
                                let value = self
                                    .state
                                    .heap[*i]
                                    .props
                                    .get("__promise_value")
                                    .cloned()
                                    .unwrap_or(U);
                                if state == "rejected" {
                                    return make(self, "rejected", value);
                                }
                                values.push(value);
                                if name == "Promise.race" {
                                    break;
                                }
                            } else {
                                values.push(item);
                                if name == "Promise.race" {
                                    break;
                                }
                            }
                        }
                        if name == "Promise.race" {
                            make(self, "fulfilled", values.into_iter().next().unwrap_or(U))
                        } else {
                            let array = self.array(values)?;
                            make(self, "fulfilled", array)
                        }
                    }
                    _ => {
                        // new Promise(executor)
                        let promise = make(self, "pending", U)?;
                        let Obj(id) = promise else { unreachable!() };
                        let resolve = self.native(
                            "Promise.resolve",
                            U,
                            vec![U],
                        );
                        let _ = resolve;
                        // resolve/reject como funciones ligadas vía
                        // objetos con bound no basta: se usa un truco
                        // de props y natives dedicados por id en el
                        // nombre no es posible; en su lugar el executor
                        // recibe funciones que escriben en la promesa
                        // mediante closure sobre un objeto marcador.
                        let marker = self.alloc(Object::default())?;
                        self.put(marker, "__promise_id".into(), Num(id as f64))?;
                        let resolver = self.alloc(Object {
                            bound: Some((Native("Promise.settle"), Obj(marker), vec![])),
                            ..Default::default()
                        })?;
                        let rejecter = self.alloc(Object {
                            bound: Some((Native("Promise.settleReject"), Obj(marker), vec![])),
                            ..Default::default()
                        })?;
                        match self.invoke(first, U, vec![Obj(resolver), Obj(rejecter)]) {
                            Ok(_) => Ok(Obj(id)),
                            Err(Flow::Throw(v)) => {
                                self.put(id, "__promise_state".into(), text("rejected"))?;
                                self.put(id, "__promise_value".into(), v)?;
                                Ok(Obj(id))
                            }
                            Err(e) => Err(e),
                        }
                    }
                }
            }
            "Set" | "Map" | "WeakSet" | "WeakMap" => {
                let kind = if name.contains("Set") { "set" } else { "map" };
                let id = self.alloc(Object {
                    prototype: self
                        .state
                        .prototypes
                        .get(if kind == "set" { "Set" } else { "Map" })
                        .copied(),
                    ..Default::default()
                })?;
                let items = self.array(vec![])?;
                self.put(id, "__collection_kind".into(), text(kind))?;
                self.put(id, "__items".into(), items)?;
                if !matches!(first, U | Null) {
                    let len = self.get(&first, "length")?.number() as usize;
                    for index in 0..len.min(16384) {
                        let item = self.get(&first, &index.to_string())?;
                        if kind == "set" {
                            self.native("Set.add", Obj(id), vec![item])?;
                        } else {
                            let key = self.get(&item, "0")?;
                            let value = self.get(&item, "1")?;
                            self.native("Map.set", Obj(id), vec![key, value])?;
                        }
                    }
                }
                Ok(Obj(id))
            }
            "Set.add" | "Set.has" | "Set.delete" | "Set.clear" | "Set.forEach"
            | "Map.set" | "Map.get" | "Map.has" | "Map.delete" | "Map.clear"
            | "Map.forEach" | "Map.entries" | "Map.keys" | "Map.values" => {
                let Obj(id) = receiver else {
                    return Err(Error("invalid collection receiver"));
                };
                let items = self.state.heap[id]
                    .props
                    .get("__items")
                    .cloned()
                    .unwrap_or(U);
                let Obj(items_id) = items else {
                    return Err(Error("invalid collection receiver"));
                };
                let len = self.get(&items, "length")?.number() as usize;
                let mut values = vec![];
                for index in 0..len.min(16384) {
                    values.push(self.get(&items, &index.to_string())?);
                }
                let rebuild = |vm: &mut Self, values: Vec<V>| -> Res<()> {
                    let array = vm.array(values)?;
                    vm.put(id, "__items".into(), array)?;
                    Ok(())
                };
                match name {
                    "Set.add" => {
                        if !values.contains(&first) {
                            values.push(first);
                            rebuild(self, values)?;
                        }
                        Ok(Obj(id))
                    }
                    "Set.has" => Ok(Bool(values.contains(&first))),
                    "Set.delete" => {
                        let before = values.len();
                        values.retain(|v| v != &first);
                        let removed = values.len() != before;
                        rebuild(self, values)?;
                        Ok(Bool(removed))
                    }
                    "Set.clear" | "Map.clear" => {
                        rebuild(self, vec![])?;
                        Ok(U)
                    }
                    "Set.forEach" => {
                        for value in values {
                            self.invoke(first.clone(), second.clone(), vec![value.clone(), value])?;
                        }
                        Ok(U)
                    }
                    "Map.set" => {
                        let mut found = false;
                        for pair in &mut values {
                            if self.get(pair, "0")? == first {
                                if let Obj(pair_id) = pair {
                                    self.put(*pair_id, "1".into(), second.clone())?;
                                }
                                found = true;
                                break;
                            }
                        }
                        if !found {
                            values.push(self.array(vec![first, second])?);
                            rebuild(self, values)?;
                        }
                        Ok(Obj(id))
                    }
                    "Map.get" | "Map.has" => {
                        for pair in &values {
                            if self.get(pair, "0")? == first {
                                return if name == "Map.has" {
                                    Ok(Bool(true))
                                } else {
                                    self.get(pair, "1")
                                };
                            }
                        }
                        Ok(if name == "Map.has" { Bool(false) } else { U })
                    }
                    "Map.delete" => {
                        let mut kept = vec![];
                        let mut removed = false;
                        for pair in values {
                            if self.get(&pair, "0")? == first {
                                removed = true;
                            } else {
                                kept.push(pair);
                            }
                        }
                        rebuild(self, kept)?;
                        Ok(Bool(removed))
                    }
                    "Map.forEach" => {
                        for pair in &values {
                            let key = self.get(pair, "0")?;
                            let value = self.get(pair, "1")?;
                            self.invoke(first.clone(), second.clone(), vec![value, key])?;
                        }
                        Ok(U)
                    }
                    "Map.entries" => self.array(values),
                    "Map.keys" | "Map.values" => {
                        let key = if name == "Map.keys" { "0" } else { "1" };
                        let mut out = vec![];
                        for pair in &values {
                            out.push(self.get(pair, key)?);
                        }
                        self.array(out)
                    }
                    _ => unreachable!(),
                }
            }
            "Promise.settle" | "Promise.settleReject" => {
                let Obj(marker) = receiver else {
                    return Err(Error("invalid promise resolver"));
                };
                let id = self
                    .state
                    .heap[marker]
                    .props
                    .get("__promise_id")
                    .map(|v| v.number() as usize)
                    .ok_or(Error("invalid promise resolver"))?;
                let state = self
                    .state
                    .heap[id]
                    .props
                    .get("__promise_state")
                    .map(|v| v.string())
                    .unwrap_or_default();
                if state == "pending" {
                    self.put(
                        id,
                        "__promise_state".into(),
                        text(if name == "Promise.settle" {
                            "fulfilled"
                        } else {
                            "rejected"
                        }),
                    )?;
                    self.put(id, "__promise_value".into(), first)?;
                }
                Ok(U)
            }
            "Promise.then" | "Promise.catch" | "Promise.finally" => {
                let Obj(id) = receiver else {
                    return Err(Error("invalid promise receiver"));
                };
                let state = self
                    .state
                    .heap[id]
                    .props
                    .get("__promise_state")
                    .map(|v| v.string())
                    .unwrap_or_default();
                let value = self
                    .state
                    .heap[id]
                    .props
                    .get("__promise_value")
                    .cloned()
                    .unwrap_or(U);
                let make = |vm: &mut Self, state: &str, value: V| -> Res {
                    let id = vm.alloc(Object {
                        prototype: vm.state.prototypes.get("Promise").copied(),
                        ..Default::default()
                    })?;
                    vm.put(id, "__promise_state".into(), text(state))?;
                    vm.put(id, "__promise_value".into(), value)?;
                    Ok(Obj(id))
                };
                if name == "Promise.finally" {
                    if self.callable(&first) {
                        let _ = self.invoke(first, U, vec![]);
                    }
                    return make(self, &state, value);
                }
                let handler = if name == "Promise.then" {
                    if state == "fulfilled" {
                        first
                    } else {
                        second
                    }
                } else if state == "rejected" {
                    first
                } else {
                    U
                };
                if !self.callable(&handler) {
                    return make(self, &state, value);
                }
                match self.invoke(handler, U, vec![value]) {
                    Ok(result) => {
                        if let Obj(i) = &result {
                            if self.state.heap[*i].props.contains_key("__promise_state") {
                                return Ok(result);
                            }
                        }
                        make(self, "fulfilled", result)
                    }
                    Err(Flow::Throw(v)) => make(self, "rejected", v),
                    Err(e) => Err(e),
                }
            }
            "atob" | "btoa" => {
                let input = first.string();
                self.charge(input.len() * 2)?;
                base64(&input, name == "btoa")
                    .map(text)
                    .ok_or_else(|| Flow::Throw(text("InvalidCharacterError")))
            }
            "eval" => self.dynamic(first, GLOBAL),
            "create" => {
                let prototype = match first {
                    Obj(i) => Some(i),
                    Null => None,
                    _ => return Err(Error("invalid prototype")),
                };
                let result = Obj(self.alloc(Object {
                    prototype,
                    ..Default::default()
                })?);
                if let Obj(desc) = second {
                    let fields = self.state.heap[desc].props.clone();
                    for (key, spec) in fields {
                        self.native("defineProperty", U, vec![result.clone(), text(key), spec])?;
                    }
                }
                Ok(result)
            }
            "getPrototypeOf" => {
                if matches!(first, Native(_)) {
                    return Ok(self
                        .state
                        .prototypes
                        .get("Object")
                        .copied()
                        .map_or(Null, Obj));
                }
                let Obj(i) = first else {
                    if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
                        eprintln!("JS expected object in {name}: {first:?}");
                    }
                    return Err(Error("expected object"));
                };
                Ok(self.state.heap[i].prototype.map_or(Null, Obj))
            }
            "defineProperty" => {
                if let Native(native_name) = first {
                    let descriptor = arg(&args, 2);
                    let key = second.string();
                    let value = self.get(&descriptor, "value")?;
                    self.state
                        .native_props
                        .entry(native_name)
                        .or_default()
                        .insert(key, value);
                    return Ok(first);
                }
                let Obj(i) = first else {
                    if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
                        eprintln!("JS expected object in {name}: {first:?}");
                    }
                    return Err(Error("expected object"));
                };
                let descriptor = arg(&args, 2);
                let key = second.string();
                let getter = self.get(&descriptor, "get")?;
                let setter = self.get(&descriptor, "set")?;
                if getter != U || setter != U {
                    if getter != U && !self.callable(&getter)
                        || setter != U && !self.callable(&setter)
                    {
                        return Err(Error("invalid accessor"));
                    }
                    self.state.heap[i].accessors.insert(key, (getter, setter));
                    return Ok(first);
                }
                let value = self.get(&descriptor, "value")?;
                self.put(i, key.clone(), value)?;
                if !self.get(&descriptor, "writable")?.truth() {
                    self.state.heap[i].constant.insert(key);
                }
                Ok(first)
            }
            "keys" | "values" | "entries" => {
                let Obj(i) = first else {
                    if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
                        eprintln!("JS expected object in {name}: {first:?}");
                    }
                    return Err(Error("expected object"));
                };
                let props: Vec<(String, V)> = self.state.heap[i]
                    .props
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                match name {
                    "keys" => self.array(props.into_iter().map(|(k, _)| text(k)).collect()),
                    "values" => self.array(props.into_iter().map(|(_, v)| v).collect()),
                    _ => {
                        let mut pairs = vec![];
                        for (k, v) in props {
                            pairs.push(self.array(vec![text(k), v])?);
                        }
                        self.array(pairs)
                    }
                }
            }
            "assign" => {
                let Obj(target) = first.clone() else {
                    if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
                        eprintln!("JS expected object in {name}: {first:?}");
                    }
                    return Err(Error("expected object"));
                };
                for source in args.iter().skip(1) {
                    if let Obj(i) = source {
                        let props: Vec<(String, V)> = self.state.heap[*i]
                            .props
                            .iter()
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect();
                        for (k, v) in props {
                            self.put(target, k, v)?;
                        }
                    }
                }
                Ok(first)
            }
            "fromEntries" => {
                let id = self.alloc(Object {
                    prototype: self.state.prototypes.get("Object").copied(),
                    ..Default::default()
                })?;
                let len = self.get(&first, "length")?.number() as usize;
                for index in 0..len.min(16384) {
                    let pair = self.get(&first, &index.to_string())?;
                    let key = self.get(&pair, "0")?.string();
                    let value = self.get(&pair, "1")?;
                    self.put(id, key, value)?;
                }
                Ok(Obj(id))
            }
            "bind" => {
                let bound = Some((receiver, first, args.into_iter().skip(1).collect()));
                Ok(Obj(self.alloc(Object {
                    bound,
                    ..Default::default()
                })?))
            }
            "apply" => {
                let mut values = vec![];
                if !matches!(second, U | Null) {
                    let len = self.get(&second, "length")?.number() as usize;
                    if len > 16384 {
                        return Err(Error("array length"));
                    }
                    for i in 0..len {
                        values.push(self.get(&second, &i.to_string())?)
                    }
                }
                self.invoke(receiver, first, values)
            }
            "call" => self.invoke(receiver, first, args.into_iter().skip(1).collect()),
            "createElement" | "createTextNode" => {
                let tag = if name == "createTextNode" {
                    "span".to_string()
                } else {
                    first.string().to_ascii_lowercase()
                };
                if tag.is_empty() || !tag.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
                    return Err(Error("invalid tag"));
                }
                if self.state.elements.len() > 512 {
                    return Err(Error("DOM budget"));
                }
                let key = format!("\0node:{}", self.state.elements.len());
                let content = if name == "createTextNode" {
                    first.string()
                } else {
                    String::new()
                };
                let node = Node::Element(Element {
                    tag: tag.clone(),
                    handle: Some(key.clone()),
                    attrs: vec![],
                    children: vec![Node::Text(content.clone())],
                });
                self.state.detached.insert(key.clone(), node);
                let tag_name = tag.to_ascii_uppercase();
                let el = self.wrap_element(key, String::new(), content)?;
                if let Obj(i) = el {
                    self.state.heap[i]
                        .props
                        .insert("tagName".into(), text(tag_name));
                }
                Ok(el)
            }
            "appendChild" | "removeChild" => {
                let (Obj(parent), Obj(child)) = (receiver, first.clone()) else {
                    return Err(Error("expected DOM node"));
                };
                let id = self.state.heap[parent]
                    .dom
                    .clone()
                    .ok_or(Error("missing parent"))?;
                let key = self.state.heap[child]
                    .dom
                    .clone()
                    .ok_or(Error("missing child"))?;
                if id == key
                    || self.state.writes.len() >= 128
                    || name == "appendChild" && !key.starts_with("\0node:")
                {
                    return Err(Error("unsupported DOM move"));
                }
                self.state.dom_version += 1;
                self.state.writes.push((id, name.into(), key));
                self.state.heap[child].props.insert(
                    "parentNode".into(),
                    if name == "appendChild" {
                        Obj(parent)
                    } else {
                        Null
                    },
                );
                Ok(first)
            }
            "getAttribute" => {
                let Obj(i) = receiver else {
                    return Err(Error("expected element"));
                };
                let id = self.state.heap[i]
                    .dom
                    .as_ref()
                    .ok_or(Error("expected element"))?;
                let attr = first.string();
                if let Some((_, _, v)) = self
                    .state
                    .writes
                    .iter()
                    .rev()
                    .find(|(target, k, _)| target == id && k == &attr)
                {
                    return Ok(text(v));
                }
                Ok(find(self.root, id)
                    .and_then(|el| el.attr(&attr))
                    .map_or(Null, text))
            }
            "getElementById"
            | "querySelector"
            | "querySelectorAll"
            | "getElementsByTagName"
            | "getElementsByName"
            | "getElementsByClassName" => self.query(name, &first.string()),
            "item" => {
                let v = self.get(&receiver, &(first.int() as u32).to_string())?;
                Ok(if v == U { Null } else { v })
            }
            "setAttribute" => {
                let Obj(i) = receiver else {
                    return Err(Error("invalid DOM receiver"));
                };
                let k = first.string().to_ascii_lowercase();
                if k.is_empty()
                    || !k.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b':'))
                {
                    return Err(Error("unsupported attribute"));
                }
                let id = self.state.heap[i]
                    .dom
                    .clone()
                    .ok_or(Error("invalid element"))?;
                if self.state.writes.len() >= 128 {
                    return Err(Error("DOM budget"));
                }
                self.state.dom_version += 1;
                self.state.writes.push((id, k, second.string()));
                Ok(U)
            }
            "append" | "prepend" | "insertBefore" | "replaceChild"
            | "insertAdjacentElement" => {
                for arg in &args {
                    if let Obj(_) = arg {
                        let _ = self.native("appendChild", receiver.clone(), vec![arg.clone()]);
                    }
                }
                Ok(U)
            }
            "insertAdjacentHTML" => Ok(U),
            "remove" => {
                let Obj(i) = receiver else {
                    return Err(Error("expected element"));
                };
                if let Some(id) = self.state.heap[i].dom.clone() {
                    if self.state.writes.len() < 128 {
                        self.state.dom_version += 1;
                        self.state.writes.push((id, "__remove".into(), String::new()));
                    }
                }
                Ok(U)
            }
            "removeAttribute" | "hasAttribute" | "toggleAttribute" => {
                let Obj(i) = receiver else {
                    return Err(Error("expected element"));
                };
                let id = self.state.heap[i]
                    .dom
                    .clone()
                    .ok_or(Error("expected element"))?;
                let attr = first.string().to_ascii_lowercase();
                let present = find(self.root, &id)
                    .is_some_and(|el| el.attr(&attr).is_some());
                if name == "hasAttribute" {
                    return Ok(Bool(present));
                }
                if self.state.writes.len() >= 128 {
                    return Err(Error("DOM budget"));
                }
                self.state.dom_version += 1;
                if name == "removeAttribute" || present {
                    self.state
                        .writes
                        .push((id, format!("__remove_attr:{attr}"), String::new()));
                    Ok(Bool(false))
                } else {
                    self.state.writes.push((id, attr, String::new()));
                    Ok(Bool(true))
                }
            }
            "closest" | "matches" => {
                let Obj(i) = receiver else {
                    return Err(Error("expected element"));
                };
                let selector = first.string();
                let id = self.state.heap[i].dom.clone().unwrap_or_default();
                let matched = find(self.root, &id).is_some_and(|el| {
                    let sel = selector.trim();
                    if let Some(class) = sel.strip_prefix('.') {
                        el.class(class)
                    } else if let Some(want) = sel.strip_prefix('#') {
                        el.attr("id") == Some(want)
                    } else if sel.starts_with('[') && sel.ends_with(']') {
                        let inner = &sel[1..sel.len() - 1];
                        match inner.split_once('=') {
                            Some((attr, value)) => {
                                el.attr(attr.trim())
                                    == Some(value.trim().trim_matches(['"', '\'']))
                            }
                            None => el.attr(inner.trim()).is_some(),
                        }
                    } else {
                        el.tag.eq_ignore_ascii_case(sel)
                    }
                });
                if name == "matches" {
                    Ok(Bool(matched))
                } else if matched {
                    Ok(receiver)
                } else {
                    Ok(Null)
                }
            }
            "focus" | "blur" | "click" | "scrollIntoView" => Ok(U),
            "getBoundingClientRect" => {
                let id = self.alloc(Object::default())?;
                for key in ["x", "y", "top", "left", "right", "bottom", "width", "height"] {
                    self.put(id, key.into(), Num(0.))?;
                }
                Ok(Obj(id))
            }
            "cloneNode" => Ok(receiver),
            "classList.add" | "classList.remove" | "classList.toggle"
            | "classList.contains" => {
                let Obj(i) = receiver else {
                    return Err(Error("expected classList"));
                };
                let element = self
                    .state
                    .heap[i]
                    .props
                    .get("__element")
                    .cloned()
                    .unwrap_or(U);
                let Obj(el_id) = element else {
                    return Err(Error("expected classList"));
                };
                let dom = self.state.heap[el_id].dom.clone().unwrap_or_default();
                let current = find(self.root, &dom)
                    .and_then(|el| el.attr("class"))
                    .unwrap_or("")
                    .to_string();
                let mut classes: Vec<String> =
                    current.split_whitespace().map(str::to_string).collect();
                // Escrituras previas de class en esta sesión
                for (target, key, value) in &self.state.writes {
                    if target == &dom && key == "class" {
                        classes = value.split_whitespace().map(str::to_string).collect();
                    }
                }
                let wanted: Vec<String> = args.iter().map(|a| a.string()).collect();
                if name == "classList.contains" {
                    return Ok(Bool(
                        wanted.first().is_some_and(|w| classes.contains(w)),
                    ));
                }
                for class in &wanted {
                    match name {
                        "classList.add" => {
                            if !classes.contains(class) {
                                classes.push(class.clone());
                            }
                        }
                        "classList.remove" => classes.retain(|c| c != class),
                        _ => {
                            if classes.contains(class) {
                                classes.retain(|c| c != class);
                            } else {
                                classes.push(class.clone());
                            }
                        }
                    }
                }
                if self.state.writes.len() >= 128 {
                    return Err(Error("DOM budget"));
                }
                self.state.dom_version += 1;
                self.state
                    .writes
                    .push((dom, "class".into(), classes.join(" ")));
                Ok(Bool(
                    wanted.first().is_some_and(|w| classes.contains(w)),
                ))
            }
            "XMLHttpRequest" => {
                let id = self.alloc(Object::default())?;
                for (key, native) in [
                    ("open", "xhr.open"),
                    ("send", "xhr.send"),
                    ("setRequestHeader", "xhr.setRequestHeader"),
                    ("getResponseHeader", "xhr.getResponseHeader"),
                    ("getAllResponseHeaders", "xhr.getAllResponseHeaders"),
                    ("abort", "xhr.abort"),
                    ("addEventListener", "xhr.addEventListener"),
                    ("removeEventListener", "xhr.addEventListener"),
                ] {
                    self.put(id, key.into(), Native(native))?;
                }
                self.put(id, "readyState".into(), Num(0.))?;
                self.put(id, "status".into(), Num(0.))?;
                self.put(id, "responseText".into(), text(""))?;
                self.put(id, "response".into(), text(""))?;
                Ok(Obj(id))
            }
            "xhr.open" => {
                if let Obj(i) = receiver {
                    self.put(i, "readyState".into(), Num(1.))?;
                }
                Ok(U)
            }
            "xhr.send" => {
                // Snapshot rendering has no network queue; report the
                // request as finished with status 0 instead of inventing data.
                if let Obj(i) = receiver {
                    self.put(i, "readyState".into(), Num(4.))?;
                    self.put(i, "status".into(), Num(0.))?;
                }
                Ok(U)
            }
            "xhr.setRequestHeader" | "xhr.abort" | "xhr.addEventListener" => Ok(U),
            "xhr.getResponseHeader" => Ok(Null),
            "xhr.getAllResponseHeaders" => Ok(text("")),
            "fetch" => {
                // No network queue in the snapshot renderer: reject honestly.
                let id = self.alloc(Object::default())?;
                self.put(id, "message".into(), text("network unavailable"))?;
                self.native("Promise.reject", Native("Promise"), vec![Obj(id)])
            }
            "requestAnimationFrame" | "queueMicrotask" => {
                if !self.callable(&first) {
                    return Err(Error("invalid callback"));
                }
                let id = self.state.next_timer;
                self.state.next_timer += 1;
                let delay = if name == "queueMicrotask" { 0 } else { 16 };
                self.queue(
                    Task::Timer(id),
                    self.state.now + delay + 1,
                    first,
                    vec![Num(self.state.now as f64)],
                )?;
                Ok(Num(id as f64))
            }
            "cancelAnimationFrame" => {
                let id = first.int() as u32;
                self.state.pending.retain(|j| j.kind != Task::Timer(id));
                Ok(U)
            }
            "MutationObserver" | "IntersectionObserver" | "ResizeObserver" => {
                let id = self.alloc(Object::default())?;
                for key in ["observe", "unobserve", "disconnect"] {
                    self.put(id, key.into(), Native("observer.noop"))?;
                }
                self.put(id, "takeRecords".into(), Native("observer.records"))?;
                Ok(Obj(id))
            }
            "observer.noop" => Ok(U),
            "observer.records" => self.array(vec![]),
            "URL" => {
                let href = first.string();
                let base = second.string();
                let full = if href.contains("://") {
                    href.clone()
                } else if href.starts_with("//") {
                    format!("https:{href}")
                } else if href.starts_with('/') {
                    let origin = base
                        .split_once("://")
                        .map(|(scheme, rest)| {
                            format!("{scheme}://{}", rest.split('/').next().unwrap_or(""))
                        })
                        .unwrap_or_default();
                    format!("{origin}{href}")
                } else if base.contains("://") {
                    format!("{}/{}", base.trim_end_matches('/'), href)
                } else {
                    href.clone()
                };
                let (scheme, rest) = full.split_once("://").unwrap_or(("", &full));
                let host = rest.split(['/', '?', '#']).next().unwrap_or("");
                let path = rest[host.len()..].split(['?', '#']).next().unwrap_or("");
                let search = full
                    .split('#')
                    .next()
                    .unwrap_or("")
                    .split_once('?')
                    .map_or(String::new(), |(_, q)| format!("?{q}"));
                let hash = full
                    .split_once('#')
                    .map_or(String::new(), |(_, h)| format!("#{h}"));
                let id = self.alloc(Object::default())?;
                for (key, value) in [
                    ("href", full.clone()),
                    ("protocol", format!("{scheme}:")),
                    ("host", host.to_string()),
                    ("hostname", host.split(':').next().unwrap_or("").to_string()),
                    ("origin", format!("{scheme}://{host}")),
                    (
                        "pathname",
                        if path.is_empty() { "/".into() } else { path.into() },
                    ),
                    ("search", search),
                    ("hash", hash),
                ] {
                    self.put(id, key.into(), text(value))?;
                }
                Ok(Obj(id))
            }
            "TextEncoder" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "encode".into(), Native("TextEncoder.encode"))?;
                self.put(id, "encoding".into(), text("utf-8"))?;
                Ok(Obj(id))
            }
            "TextEncoder.encode" => {
                let bytes: Vec<V> = first
                    .string()
                    .bytes()
                    .map(|b| Num(b as f64))
                    .collect();
                self.array(bytes)
            }
            "TextDecoder" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "decode".into(), Native("TextDecoder.decode"))?;
                self.put(id, "encoding".into(), text("utf-8"))?;
                Ok(Obj(id))
            }
            "TextDecoder.decode" => {
                let len = self.get(&first, "length")?.number() as usize;
                let mut bytes = vec![];
                for index in 0..len.min(65536) {
                    bytes.push(self.get(&first, &index.to_string())?.number() as u8);
                }
                Ok(text(String::from_utf8_lossy(&bytes).into_owned()))
            }
            "getComputedStyle" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "getPropertyValue".into(), Native("style.getPropertyValue"))?;
                Ok(Obj(id))
            }
            "style.getPropertyValue" => Ok(text("")),
            "matchMedia" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "matches".into(), Bool(false))?;
                self.put(id, "media".into(), first)?;
                for key in ["addEventListener", "removeEventListener", "addListener", "removeListener"] {
                    self.put(id, key.into(), Native("observer.noop"))?;
                }
                Ok(Obj(id))
            }
            "dispatchEvent" => Ok(Bool(true)),
            "Event" | "CustomEvent" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "type".into(), first)?;
                self.put(id, "detail".into(), second)?;
                Ok(Obj(id))
            }
            "BigInt" => Ok(Num(first.number())),
            "BigInt.asIntN" | "BigInt.asUintN" => Ok(Num(second.number())),
            "Int8Array" | "Uint8Array" | "Uint8ClampedArray" | "Int16Array"
            | "Uint16Array" | "Int32Array" | "Uint32Array" | "Float32Array"
            | "Float64Array" | "BigInt64Array" | "BigUint64Array" => {
                if let Num(n) = first {
                    let len = (n as usize).min(65536);
                    self.array(vec![Num(0.); len])
                } else {
                    let len = self.get(&first, "length")?.number() as usize;
                    let mut values = vec![];
                    for index in 0..len.min(65536) {
                        values.push(self.get(&first, &index.to_string())?);
                    }
                    self.array(values)
                }
            }
            "ArrayBuffer" | "SharedArrayBuffer" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "byteLength".into(), first.clone())?;
                self.put(id, "slice".into(), Native("ArrayBuffer.slice"))?;
                Ok(Obj(id))
            }
            "ArrayBuffer.slice" => Ok(receiver),
            "DataView" => {
                let id = self.alloc(Object::default())?;
                for key in [
                    "getInt8", "getUint8", "getInt16", "getUint16", "getInt32",
                    "getUint32", "getFloat32", "getFloat64", "setInt8", "setUint8",
                    "setInt16", "setUint16", "setInt32", "setUint32", "setFloat32",
                    "setFloat64",
                ] {
                    self.put(id, key.into(), Native("DataView.op"))?;
                }
                Ok(Obj(id))
            }
            "DataView.op" => Ok(Num(0.)),
            "AbortController" => {
                let id = self.alloc(Object::default())?;
                let signal = self.alloc(Object::default())?;
                self.put(signal, "aborted".into(), Bool(false))?;
                self.put(signal, "addEventListener".into(), Native("observer.noop"))?;
                self.put(signal, "removeEventListener".into(), Native("observer.noop"))?;
                self.put(id, "signal".into(), Obj(signal))?;
                self.put(id, "abort".into(), Native("observer.noop"))?;
                Ok(Obj(id))
            }
            "Reflect.get" => self.get(&first, &second.string()),
            "Reflect.set" => {
                if let Obj(i) = first {
                    self.put(i, second.string(), arg(&args, 2))?;
                }
                Ok(Bool(true))
            }
            "Reflect.has" => Ok(Bool(!matches!(
                self.get(&first, &second.string())?,
                U
            ))),
            "Reflect.apply" => {
                let len = self.get(&arg(&args, 2), "length")?.number() as usize;
                let mut values = vec![];
                for index in 0..len.min(1024) {
                    values.push(self.get(&arg(&args, 2), &index.to_string())?);
                }
                self.invoke(first, second, values)
            }
            "Reflect.construct" => {
                let len = self.get(&second, "length")?.number() as usize;
                let mut values = vec![];
                for index in 0..len.min(1024) {
                    values.push(self.get(&second, &index.to_string())?);
                }
                let proto = self.get(&first, "prototype")?;
                let object = Obj(self.alloc(Object {
                    prototype: match proto {
                        Obj(i) => Some(i),
                        _ => self.state.prototypes.get("Object").copied(),
                    },
                    ..Default::default()
                })?);
                let result = self.invoke(first, object.clone(), values)?;
                Ok(if matches!(result, Obj(_) | Native(_)) {
                    result
                } else {
                    object
                })
            }
            "Reflect.deleteProperty" => Ok(Bool(true)),
            "Reflect.isExtensible" => Ok(Bool(true)),
            "Intl.format" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "format".into(), Native("Intl.formatValue"))?;
                self.put(id, "resolvedOptions".into(), Native("Intl.options"))?;
                Ok(Obj(id))
            }
            "Intl.formatValue" => Ok(text(first.string())),
            "Intl.options" => Ok(Obj(self.alloc(Object::default())?)),
            "Atomics.op" => Ok(Num(0.)),
            "WebAssembly.validate" => Ok(Bool(false)),
            "WebAssembly.ctor" => Ok(Obj(self.alloc(Object::default())?)),
            "Proxy" => Ok(first),
            "WeakRef" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "__target".into(), first)?;
                self.put(id, "deref".into(), Native("WeakRef.deref"))?;
                Ok(Obj(id))
            }
            "WeakRef.deref" => {
                if let Obj(i) = receiver {
                    Ok(self
                        .state
                        .heap[i]
                        .props
                        .get("__target")
                        .cloned()
                        .unwrap_or(U))
                } else {
                    Ok(U)
                }
            }
            "structuredClone" => Ok(first),
            "Request" | "Response" | "Headers" | "FormData" | "Blob" | "File"
            | "Worker" | "WebSocket" | "EventSource" | "BroadcastChannel"
            | "MessageChannel" | "Image" | "Audio" | "Option" | "DOMParser"
            | "XMLSerializer" | "Range" | "Selection" | "CSSStyleSheet"
            | "FontFace" | "Path2D" | "OffscreenCanvas" | "ImageData"
            | "VideoFrame" | "ReadableStream" | "WritableStream"
            | "TransformStream" | "CompressionStream" | "DecompressionStream"
            | "TextEncoderStream" | "TextDecoderStream" | "FinalizationRegistry"
            | "AbortSignal" => {
                let id = self.alloc(Object::default())?;
                for key in [
                    "addEventListener", "removeEventListener", "postMessage",
                    "close", "terminate", "append", "set", "get", "has", "delete",
                    "parseFromString", "serializeToString", "selectNode",
                    "getReader", "getWriter", "register", "unregister",
                ] {
                    self.put(id, key.into(), Native("observer.noop"))?;
                }
                self.put(id, "url".into(), first.clone())?;
                self.put(id, "status".into(), Num(0.))?;
                self.put(id, "ok".into(), Bool(false))?;
                let headers = self.alloc(Object::default())?;
                self.put(id, "headers".into(), Obj(headers))?;
                Ok(Obj(id))
            }
            "HTMLElement" | "Element" | "Node" | "__super" => {
                Ok(Obj(self.alloc(Object::default())?))
            }
            "__super.method" => Ok(U),
            "crypto.getRandomValues" => {
                let len = self.get(&first, "length")?.number() as usize;
                if let Obj(id) = first.clone() {
                    for index in 0..len.min(65536) {
                        self.sequence += 1;
                        let value = (self.sequence.wrapping_mul(2654435761) >> 8) & 0xff;
                        self.put(id, index.to_string(), Num(value as f64))?;
                    }
                }
                Ok(first)
            }
            "crypto.randomUUID" => {
                self.sequence += 1;
                Ok(text(format!(
                    "00000000-0000-4000-8000-{:012x}",
                    self.sequence
                )))
            }
            "storage.getItem" => Ok(Null),
            "storage.setItem" | "storage.removeItem" | "storage.clear" => Ok(U),
            "decodeURIComponent" | "decodeURI" => {
                let input = first.string();
                let mut bytes = vec![];
                let raw = input.as_bytes();
                let mut i = 0;
                while i < raw.len() {
                    if raw[i] == b'%'
                        && i + 2 < raw.len()
                        && raw[i + 1].is_ascii_hexdigit()
                        && raw[i + 2].is_ascii_hexdigit()
                    {
                        let hex = &input[i + 1..i + 3];
                        bytes.push(u8::from_str_radix(hex, 16).unwrap_or(b'%'));
                        i += 3;
                    } else {
                        bytes.push(raw[i]);
                        i += 1;
                    }
                }
                Ok(text(String::from_utf8_lossy(&bytes).into_owned()))
            }
            "encodeURI" => self.native("encodeURIComponent", receiver, args),
            "postMessage" | "alert" | "print" | "scrollTo" | "scrollBy" | "close" => Ok(U),
            "confirm" => Ok(Bool(false)),
            "prompt" => Ok(Null),
            "open" => Ok(Null),
            "find" => Ok(Bool(false)),
            "getSelection" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "toString".into(), Native("selection.toString"))?;
                self.put(id, "rangeCount".into(), Num(0.))?;
                Ok(Obj(id))
            }
            "selection.toString" => Ok(text("")),
            "createElementNS" => self.native("createElement", receiver, vec![second]),
            "createDocumentFragment" => {
                self.native("createElement", receiver, vec![text("#document-fragment")])
            }
            "createRange" => {
                let id = self.alloc(Object::default())?;
                for key in [
                    "setStart", "setEnd", "selectNode", "selectNodeContents",
                    "collapse", "cloneRange", "detach", "getBoundingClientRect",
                    "getClientRects", "toString",
                ] {
                    self.put(id, key.into(), Native("observer.noop"))?;
                }
                Ok(Obj(id))
            }
            "createTreeWalker" | "createNodeIterator" => {
                let id = self.alloc(Object::default())?;
                self.put(id, "nextNode".into(), Native("walker.next"))?;
                self.put(id, "previousNode".into(), Native("walker.next"))?;
                Ok(Obj(id))
            }
            "walker.next" => Ok(Null),
            "execCommand" => Ok(Bool(false)),
            "hasFocus" => Ok(Bool(true)),
            "elementFromPoint" => Ok(Null),
            "elementsFromPoint" => self.array(vec![]),
            "setTimeout" => {
                if !self.callable(&first) {
                    return Err(Error("invalid callback"));
                }
                let delay = (second.number() as u64).min(2147483647);
                let id = self.state.next_timer;
                self.state.next_timer += 1;
                self.queue(
                    Task::Timer(id),
                    self.state.now + delay + 1,
                    first,
                    args.into_iter().skip(2).collect(),
                )?;
                Ok(Num(id as f64))
            }
            "clearTimeout" => {
                let id = first.int() as u32;
                self.state.pending.retain(|j| j.kind != Task::Timer(id));
                Ok(U)
            }
            "addEventListener" | "removeEventListener" => {
                let target = match receiver {
                    Obj(target @ (GLOBAL | DOC)) => target,
                    Obj(i) if self.state.heap[i].dom.is_some() => return Ok(U),
                    _ => return Err(Error("invalid event target")),
                };
                let kind = match first.string().as_str() {
                    "DOMContentLoaded" => Task::Ready(target),
                    "load" if target == GLOBAL => Task::Load,
                    // Snapshot rendering doesn't produce input or network events.
                    _ => return Ok(U),
                };
                if name == "removeEventListener" {
                    self.state
                        .pending
                        .retain(|j| j.kind != kind || j.callback != second);
                    return Ok(U);
                }
                if matches!(second, Null | U) {
                    return Ok(U);
                }
                if !self.callable(&second) {
                    return Err(Error("invalid callback"));
                }
                let phase = self.state.phase;
                if phase != "complete"
                    && (kind == Task::Load || phase == "loading")
                    && !self
                        .state
                        .pending
                        .iter()
                        .any(|j| j.kind == kind && j.callback == second)
                {
                    self.queue(kind, 0, second, vec![])?;
                }
                Ok(U)
            }
            // No background network queue is provided by this embedder.
            "sendBeacon" => Ok(Bool(false)),
            "Number" => Ok(Num(first.number())),
            "String" => Ok(text(self.primitive(first, true)?.string())),
            "Boolean" => Ok(Bool(first.truth())),
            "Object" => Ok(Obj(self.alloc(Object::default())?)),
            "random" => {
                use std::hash::BuildHasher;
                self.sequence += 1;
                let bits = self.random.hash_one(self.sequence) >> 11;
                Ok(Num((bits as f64) / 9007199254740992.))
            }
            "Array" => {
                if let [Num(n)] = args.as_slice() {
                    if n.fract() != 0. || !(0.0..=u32::MAX as f64).contains(n) {
                        return Err(Error("array length"));
                    }
                    let array = self.array(vec![])?;
                    if let Obj(i) = array {
                        self.put(i, "length".into(), Num(*n))?;
                    }
                    Ok(array)
                } else {
                    self.array(args)
                }
            }
            "isNaN" => Ok(Bool(first.number().is_nan())),
            "parseFloat" => Ok(Num(first
                .string()
                .trim_start()
                .parse::<f64>()
                .unwrap_or(f64::NAN))),
            "parseInt" => {
                let radix = if matches!(second, U) {
                    10
                } else {
                    second.int()
                };
                if !(2..=36).contains(&radix) {
                    return Ok(Num(f64::NAN));
                }
                Ok(Num(i64::from_str_radix(
                    first.string().trim(),
                    radix as u32,
                )
                .map_or(f64::NAN, |n| n as f64)))
            }
            "abs" | "floor" | "ceil" | "round" | "min" | "max" | "sqrt" | "pow"
            | "trunc" | "sign" | "log" | "log2" | "log10" | "exp" | "hypot" | "imul"
            | "clz32" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "atan2"
            | "cbrt" => {
                let n = first.number();
                Ok(Num(match name {
                    "abs" => n.abs(),
                    "floor" => n.floor(),
                    "ceil" => n.ceil(),
                    "round" => (n + 0.5).floor(),
                    "min" => args.iter().map(V::number).fold(f64::INFINITY, f64::min),
                    "max" => args.iter().map(V::number).fold(f64::NEG_INFINITY, f64::max),
                    "sqrt" => n.sqrt(),
                    "pow" => n.powf(second.number()),
                    "trunc" => n.trunc(),
                    "sign" => {
                        if n > 0. {
                            1.
                        } else if n < 0. {
                            -1.
                        } else {
                            n
                        }
                    }
                    "log" => n.ln(),
                    "log2" => n.log2(),
                    "log10" => n.log10(),
                    "exp" => n.exp(),
                    "hypot" => args
                        .iter()
                        .map(|v| v.number().powi(2))
                        .sum::<f64>()
                        .sqrt(),
                    "imul" => ((n as i32).wrapping_mul(second.number() as i32)) as f64,
                    "clz32" => (n as u32).leading_zeros() as f64,
                    "sin" => n.sin(),
                    "cos" => n.cos(),
                    "tan" => n.tan(),
                    "asin" => n.asin(),
                    "acos" => n.acos(),
                    "atan" => n.atan(),
                    "atan2" => n.atan2(second.number()),
                    _ => n.cbrt(),
                }))
            }
            "Array.from" => {
                if let Str(text_value) = &first {
                    let values: Vec<V> = text_value
                        .chars()
                        .take(16384)
                        .map(|c| text(c.to_string()))
                        .collect();
                    return self.array(values);
                }
                let len = self.get(&first, "length")?.number() as usize;
                let mut values = vec![];
                for index in 0..len.min(16384) {
                    let value = self.get(&first, &index.to_string())?;
                    if self.callable(&second) {
                        values.push(self.invoke(
                            second.clone(),
                            arg(&args, 2),
                            vec![value, Num(index as f64)],
                        )?);
                    } else {
                        values.push(value);
                    }
                }
                self.array(values)
            }
            "Array.of" => self.array(args),
            "Array.isArray" => Ok(Bool(matches!(&first, Obj(i) if self.state.heap[*i].array))),
            "Object.freeze" => Ok(first),
            "Object.is" => Ok(Bool(first == second)),
            "Object.getOwnPropertyNames" => {
                let names = match &first {
                    Obj(i) => self.state.heap[*i]
                        .props
                        .keys()
                        .filter(|k| !k.starts_with("__"))
                        .map(|k| text(k.clone()))
                        .collect(),
                    _ => vec![],
                };
                self.array(names)
            }
            "Object.getOwnPropertyDescriptor" => {
                let value = self.get(&first, &second.string())?;
                if matches!(value, U) {
                    return Ok(U);
                }
                let id = self.alloc(Object::default())?;
                self.put(id, "value".into(), value)?;
                self.put(id, "writable".into(), Bool(true))?;
                self.put(id, "enumerable".into(), Bool(true))?;
                self.put(id, "configurable".into(), Bool(true))?;
                Ok(Obj(id))
            }
            "Object.defineProperties" => {
                if let Obj(i) = second.clone() {
                    let keys: Vec<String> =
                        self.state.heap[i].props.keys().cloned().collect();
                    for key in keys {
                        let descriptor = self.get(&second, &key)?;
                        self.native(
                            "defineProperty",
                            Native("Object"),
                            vec![first.clone(), text(key), descriptor],
                        )?;
                    }
                }
                Ok(first)
            }
            "Object.setPrototypeOf" => {
                if let (Obj(i), Obj(proto)) = (first.clone(), second.clone()) {
                    self.state.heap[i].prototype = Some(proto);
                }
                Ok(first)
            }
            "Number.isInteger" => Ok(Bool(
                matches!(&first, Num(n) if n.is_finite() && n.fract() == 0.),
            )),
            "Number.isSafeInteger" => Ok(Bool(matches!(
                &first,
                Num(n) if n.is_finite() && n.fract() == 0. && n.abs() <= 9007199254740991.
            ))),
            "Number.isNaN" => Ok(Bool(matches!(&first, Num(n) if n.is_nan()))),
            "Number.isFinite" => Ok(Bool(matches!(&first, Num(n) if n.is_finite()))),
            "hasOwnProperty" => {
                let key = first.string();
                Ok(Bool(match receiver {
                    Obj(i) => self.state.heap[i].props.contains_key(&key),
                    Str(s) => {
                        key == "length"
                            || key
                                .parse::<usize>()
                                .is_ok_and(|i| i < s.encode_utf16().count())
                    }
                    Native(_) => !matches!(self.get(&receiver, &key)?, U),
                    _ => false,
                }))
            }
            "fromCharCode" => {
                let units: Vec<u16> = args.iter().map(|n| n.int() as u16).collect();
                Ok(text(String::from_utf16_lossy(&units)))
            }
            "substr" => {
                let s = receiver.string();
                let units: Vec<_> = s.encode_utf16().collect();
                let start = if first.number() < 0. {
                    (units.len() as i64 + first.number() as i64).max(0) as usize
                } else {
                    (first.number() as usize).min(units.len())
                };
                let len = if matches!(second, U) {
                    units.len() - start
                } else {
                    (second.number() as usize).min(units.len() - start)
                };
                Ok(text(String::from_utf16_lossy(&units[start..start + len])))
            }
            "substring" => {
                let Str(s) = receiver else {
                    return Err(Error("substring receiver"));
                };
                self.charge(s.len())?;
                let units: Vec<_> = s.encode_utf16().collect();
                let a = (first.number() as usize).min(units.len());
                let b = if second == U {
                    units.len()
                } else {
                    (second.number() as usize).min(units.len())
                };
                Ok(text(String::from_utf16_lossy(&units[a.min(b)..a.max(b)])))
            }
            "charCodeAt" => {
                let Str(s) = receiver else {
                    return Err(Error("invalid string"));
                };
                if !self
                    .last_string
                    .as_ref()
                    .is_some_and(|(key, _)| Rc::ptr_eq(key, &s))
                {
                    self.charge(s.len() * 2)?;
                    let units = s.encode_utf16().collect();
                    self.last_string = Some((s, units));
                }
                let index = first.number() as i64 as usize;
                let unit = self.last_string.as_ref().and_then(|(_, u)| u.get(index));
                Ok(Num(unit.map_or(f64::NAN, |n| *n as f64)))
            }
            "forEach" | "map" | "filter" | "some" | "every" | "array.indexOf" | "array.slice" => {
                let len = self.get(&receiver, "length")?.number() as usize;
                let mut out = vec![];
                let pos = |n: i64| {
                    if n < 0 {
                        (len as i64 + n).max(0) as usize
                    } else {
                        (n as usize).min(len)
                    }
                };
                let start = if name.starts_with("array.") {
                    pos(if name == "array.slice" {
                        first.number()
                    } else {
                        second.number()
                    } as i64)
                } else {
                    0
                };
                let stop = if name == "array.slice" && second != U {
                    pos(second.number() as i64)
                } else {
                    len
                };
                let mut indices: Vec<_> = if let Obj(index) = receiver {
                    self.state.heap[index]
                        .props
                        .keys()
                        .filter_map(|s| array_index(s).map(|i| i as usize))
                        .filter(|i| *i >= start && *i < stop)
                        .collect()
                } else if stop.saturating_sub(start) <= 65536 {
                    (start..stop).collect()
                } else {
                    return Err(Error("enumeration budget"));
                };
                self.charge(indices.len() * 8)?;
                indices.sort_unstable();
                let indexed = if matches!(name, "array.slice" | "map") {
                    let Obj(id) = self.array(vec![])? else {
                        unreachable!()
                    };
                    self.put(id, "length".into(), Num(stop.saturating_sub(start) as f64))?;
                    Some(id)
                } else {
                    None
                };
                for i in indices {
                    let item = self.get(&receiver, &i.to_string())?;
                    if name == "array.indexOf" {
                        if item == first {
                            return Ok(Num(i as f64));
                        }
                        continue;
                    }
                    if name == "array.slice" {
                        self.put(indexed.unwrap(), (i - start).to_string(), item)?;
                        continue;
                    }
                    let v = self.invoke(
                        first.clone(),
                        second.clone(),
                        vec![item.clone(), Num(i as f64), receiver.clone()],
                    )?;
                    match name {
                        "map" => {
                            self.put(indexed.unwrap(), i.to_string(), v)?;
                        }
                        "filter" if v.truth() => out.push(item),
                        "some" if v.truth() => return Ok(Bool(true)),
                        "every" if !v.truth() => return Ok(Bool(false)),
                        _ => {}
                    }
                }
                match name {
                    "map" | "array.slice" => Ok(Obj(indexed.unwrap())),
                    "forEach" => Ok(U),
                    "array.indexOf" => Ok(Num(-1.)),
                    "some" => Ok(Bool(false)),
                    "every" => Ok(Bool(true)),
                    _ => self.array(out),
                }
            }
            "splice" | "shift" | "unshift" | "reverse" => {
                let Obj(id) = receiver else {
                    return Err(Error("array receiver"));
                };
                let len = self.get(&receiver, "length")?.number() as usize;
                if len > 16384 {
                    return Err(Error("array length"));
                }
                self.charge(len * 12)?;
                let mut vals = Vec::with_capacity(len);
                for i in 0..len {
                    vals.push(self.get(&receiver, &i.to_string())?)
                }
                let result = match name {
                    "reverse" => {
                        vals.reverse();
                        receiver
                    }
                    "shift" => {
                        if len > 0 {
                            vals.remove(0)
                        } else {
                            U
                        }
                    }
                    "unshift" => {
                        vals.splice(0..0, args);
                        Num(vals.len() as f64)
                    }
                    _ => {
                        let start = first.number() as i64;
                        let start = if start < 0 {
                            (len as i64 + start).max(0) as usize
                        } else {
                            (start as usize).min(len)
                        };
                        let count = if args.len() == 1 {
                            len - start
                        } else {
                            (second.number() as usize).min(len - start)
                        };
                        let removed = vals
                            .splice(start..start + count, args.into_iter().skip(2))
                            .collect();
                        self.array(removed)?
                    }
                };
                if vals.len() > 16384 {
                    return Err(Error("array length"));
                }
                let props = &mut self.state.heap[id].props;
                for i in vals.len()..len {
                    props.remove(&i.to_string());
                }
                props.insert("length".into(), Num(vals.len() as f64));
                for (i, v) in vals.into_iter().enumerate() {
                    props.insert(i.to_string(), v);
                }
                Ok(result)
            }
            "concat" => {
                let mut values = vec![];
                for item in std::iter::once(receiver).chain(args) {
                    if let Obj(index) = item {
                        if self.state.heap[index].array {
                            let len = self.get(&item, "length")?.number() as usize;
                            if len > 16384 - values.len() {
                                return Err(Error("array length"));
                            }
                            for i in 0..len {
                                values.push(self.get(&item, &i.to_string())?)
                            }
                            continue;
                        }
                    }
                    if values.len() >= 16384 {
                        return Err(Error("array length"));
                    }
                    values.push(item);
                }
                self.array(values)
            }
            "push" | "pop" | "join" => {
                let Obj(i) = receiver else {
                    return Err(Error("expected array"));
                };
                let len = self.state.heap[i]
                    .props
                    .get("length")
                    .ok_or(Error("array length"))?
                    .number() as usize;
                if name == "join" && len > 65536 {
                    return Err(Error("join length"));
                }
                if name == "push" {
                    for (n, item) in args.into_iter().enumerate() {
                        self.put(i, (len + n).to_string(), item)?;
                    }
                    return self.get(&Obj(i), "length");
                }
                if name == "pop" {
                    if len == 0 {
                        return Ok(U);
                    }
                    let item = self.state.heap[i]
                        .props
                        .remove(&(len - 1).to_string())
                        .unwrap_or(U);
                    self.state.heap[i]
                        .props
                        .insert("length".into(), Num((len - 1) as f64));
                    return Ok(item);
                }
                let sep = if matches!(first, U) {
                    ",".to_string()
                } else {
                    first.string()
                };
                let mut s = String::new();
                for n in 0..len {
                    if n > 0 {
                        self.charge(sep.len())?;
                        s.push_str(&sep);
                    }
                    let v = self.get(&Obj(i), &n.to_string())?;
                    if !matches!(v, U | Null) {
                        let item = self.primitive(v, true)?.string();
                        self.charge(item.len())?;
                        s.push_str(&item);
                    }
                }
                Ok(text(s))
            }
            "array.includes" | "array.find" | "array.findIndex" | "array.flat"
            | "array.flatMap" | "array.entries" | "array.keys" | "array.values"
            | "array.at" | "array.fill" | "array.reduce" => {
                let len = self.get(&receiver, "length")?.number() as usize;
                let mut values = vec![];
                for index in 0..len.min(16384) {
                    values.push(self.get(&receiver, &index.to_string())?);
                }
                match name {
                    "array.includes" => Ok(Bool(values.contains(&first))),
                    "array.find" | "array.findIndex" => {
                        for (index, value) in values.into_iter().enumerate() {
                            let hit = self.invoke(
                                first.clone(),
                                second.clone(),
                                vec![value.clone(), Num(index as f64), receiver.clone()],
                            )?;
                            if hit.truth() {
                                return Ok(if name == "array.find" {
                                    value
                                } else {
                                    Num(index as f64)
                                });
                            }
                        }
                        Ok(if name == "array.find" { U } else { Num(-1.) })
                    }
                    "array.flat" => {
                        let depth = if matches!(first, U) {
                            1
                        } else {
                            first.number() as i64
                        };
                        let mut out = vec![];
                        for value in values {
                            let inner_len = self.get(&value, "length")?.number();
                            if depth > 0 && inner_len > 0. {
                                for index in 0..(inner_len as usize).min(16384) {
                                    out.push(self.get(&value, &index.to_string())?);
                                }
                            } else {
                                out.push(value);
                            }
                        }
                        self.array(out)
                    }
                    "array.flatMap" => {
                        let mut out = vec![];
                        for (index, value) in values.into_iter().enumerate() {
                            let mapped = self.invoke(
                                first.clone(),
                                second.clone(),
                                vec![value, Num(index as f64), receiver.clone()],
                            )?;
                            let inner_len = self.get(&mapped, "length")?.number();
                            if inner_len > 0. {
                                for inner in 0..(inner_len as usize).min(16384) {
                                    out.push(self.get(&mapped, &inner.to_string())?);
                                }
                            } else {
                                out.push(mapped);
                            }
                        }
                        self.array(out)
                    }
                    "array.entries" => {
                        let mut out = vec![];
                        for (index, value) in values.into_iter().enumerate() {
                            out.push(self.array(vec![Num(index as f64), value])?);
                        }
                        self.array(out)
                    }
                    "array.keys" => self
                        .array((0..values.len()).map(|i| Num(i as f64)).collect()),
                    "array.values" => self.array(values),
                    "array.at" => {
                        let index = first.number() as i64;
                        let index = if index < 0 {
                            values.len() as i64 + index
                        } else {
                            index
                        };
                        Ok(values.get(index as usize).cloned().unwrap_or(U))
                    }
                    "array.fill" => {
                        if let Obj(id) = receiver.clone() {
                            for index in 0..values.len() {
                                self.put(id, index.to_string(), first.clone())?;
                            }
                        }
                        Ok(receiver)
                    }
                    _ => {
                        let mut acc = if matches!(second, U) {
                            values.first().cloned().unwrap_or(U)
                        } else {
                            second.clone()
                        };
                        let start = if matches!(second, U) { 1 } else { 0 };
                        for (index, value) in values.into_iter().enumerate().skip(start) {
                            acc = self.invoke(
                                first.clone(),
                                U,
                                vec![acc, value, Num(index as f64), receiver.clone()],
                            )?;
                        }
                        Ok(acc)
                    }
                }
            }
            "toString" => {
                if let Obj(i) = receiver {
                    if let Some((tree, _)) = &self.state.heap[i].function {
                        if let N::Fn(_, _, _, _, source, range) = tree.as_ref() {
                            return Ok(text(&source[range.clone()]));
                        }
                    }
                    if let Some(n) = self.state.heap[i].date {
                        return Ok(text(date_string(n, false)));
                    }
                }
                Ok(text(receiver.string()))
            }
            "toUpperCase" | "toLowerCase" | "trim" | "charAt" | "indexOf" | "slice" | "split"
            | "includes" | "startsWith" | "endsWith" | "repeat" | "padStart" | "padEnd"
            | "trimStart" | "trimEnd" | "replaceAll" | "at" | "codePointAt" | "normalize"
            | "lastIndexOf" => {
                let s = receiver.string();
                self.charge(s.len())?;
                Ok(match name {
                    "toUpperCase" => text(s.to_uppercase()),
                    "toLowerCase" => text(s.to_lowercase()),
                    "trim" => text(s.trim()),
                    "trimStart" => text(s.trim_start()),
                    "trimEnd" => text(s.trim_end()),
                    "includes" => Bool(s.contains(&first.string())),
                    "startsWith" => Bool(s.starts_with(&first.string())),
                    "endsWith" => Bool(s.ends_with(&first.string())),
                    "repeat" => {
                        let count = (first.number() as usize).min(1024);
                        text(s.repeat(count))
                    }
                    "padStart" | "padEnd" => {
                        let target = (first.number() as usize).min(65536);
                        let pad = if matches!(second, U) {
                            " ".to_string()
                        } else {
                            second.string()
                        };
                        let mut out = s.clone();
                        while out.encode_utf16().count() < target && !pad.is_empty() {
                            if name == "padStart" {
                                out = format!("{pad}{out}");
                            } else {
                                out.push_str(&pad);
                            }
                        }
                        text(out)
                    }
                    "replaceAll" => text(s.replace(&first.string(), &second.string())),
                    "at" => {
                        let chars: Vec<char> = s.chars().collect();
                        let index = first.number() as i64;
                        let index = if index < 0 {
                            chars.len() as i64 + index
                        } else {
                            index
                        };
                        chars
                            .get(index as usize)
                            .map_or(U, |c| text(c.to_string()))
                    }
                    "codePointAt" => s
                        .chars()
                        .nth(first.number() as usize)
                        .map_or(U, |c| Num(c as u32 as f64)),
                    "normalize" => text(s.clone()),
                    "lastIndexOf" => Num(s
                        .rfind(&first.string())
                        .map_or(-1., |i| s[..i].encode_utf16().count() as f64)),
                    "charAt" => text(
                        s.chars()
                            .nth(first.number() as usize)
                            .map_or(String::new(), |c| c.to_string()),
                    ),
                    "indexOf" => Num(s
                        .find(&first.string())
                        .map_or(-1., |i| s[..i].encode_utf16().count() as f64)),
                    "split" => {
                        let sep = first.string();
                        let vals = if sep.is_empty() {
                            s.chars().take(16385).map(|c| text(c.to_string())).collect()
                        } else {
                            s.split(&sep).take(16385).map(text).collect()
                        };
                        self.array(vals)?
                    }
                    _ => {
                        let words: Vec<_> = s.encode_utf16().collect();
                        let len = words.len() as i64;
                        let pos = |n: i64| {
                            if n < 0 {
                                (len + n).max(0) as usize
                            } else {
                                n.min(len) as usize
                            }
                        };
                        let start = pos(first.number() as i64);
                        let end = if matches!(second, U) {
                            len as usize
                        } else {
                            pos(second.number() as i64)
                        };
                        text(String::from_utf16_lossy(&words[start..end.max(start)]))
                    }
                })
            }
            _ => Err(Error("unsupported host API")),
        }
    }
    fn apply_writes(
        root: &mut Node,
        detached: &mut BTreeMap<String, Node>,
        writes: Vec<(String, String, String)>,
    ) -> Res<()> {
        for (id, key, value) in writes {
            if key == "__remove" {
                fn remove_by_handle(node: &mut Node, id: &str) -> bool {
                    let Node::Element(el) = node else { return false };
                    if let Some(pos) = el.children.iter().position(|child| {
                        matches!(child, Node::Element(e) if e.handle.as_deref() == Some(id)
                            || (!id.starts_with('\0') && e.attr("id") == Some(id)))
                    }) {
                        el.children.remove(pos);
                        return true;
                    }
                    el.children.iter_mut().any(|child| remove_by_handle(child, id))
                }
                remove_by_handle(root, &id);
                continue;
            }
            let child = if key == "appendChild" {
                detached.remove(&value)
            } else {
                None
            };
            let el = find(root, &id)
                .or_else(|| detached.values_mut().find_map(|node| find(node, &id)))
                .ok_or(Error("missing DOM target"))?;
            if key == "appendChild" {
                el.children.push(child.ok_or(Error("missing child"))?);
                continue;
            }
            if key == "removeChild" {
                let pos = el
                    .children
                    .iter()
                    .position(
                        |node| matches!(node,Node::Element(e) if e.handle.as_ref()==Some(&value)),
                    )
                    .ok_or(Error("missing child"))?;
                let removed = el.children.remove(pos);
                detached.insert(value, removed);
                continue;
            }
            match key.as_str() {
                "innerText" | "textContent" => el.children = vec![Node::Text(value)],
                "color" | "display" | "font-weight" if !value.contains(';') => {
                    let style = format!("{};{}:{}", el.attr("style").unwrap_or(""), key, value);
                    el.attrs.retain(|(k, _)| !k.eq_ignore_ascii_case("style"));
                    el.attrs.push(("style".into(), style));
                }
                _ if key.starts_with("__remove_attr:") => {
                    let attr = &key["__remove_attr:".len()..];
                    el.attrs.retain(|(k, _)| !k.eq_ignore_ascii_case(attr));
                }
                _ => {
                    el.attrs.retain(|(k, _)| !k.eq_ignore_ascii_case(&key));
                    el.attrs.push((key, value));
                }
            }
        }
        Ok(())
    }
    fn flush(&mut self, title: &mut String) -> Res<()> {
        let mut copy = if self.state.writes.is_empty() {
            None
        } else {
            Some(self.root.clone())
        };
        if let Some(root) = copy.as_mut() {
            Self::apply_writes(
                root,
                &mut self.state.detached,
                std::mem::take(&mut self.state.writes),
            )?;
        }
        if let Some(root) = copy {
            *self.root = root;
        }
        *title = self.state.heap[DOC]
            .props
            .get("title")
            .map_or(String::new(), V::string);
        Ok(())
    }
}

// JSON is data. Parse its restricted grammar directly, without calling eval.
struct Json<'a>(&'a str);
impl<'a> Json<'a> {
    fn ws(&mut self) -> &'a str {
        self.0 = self.0.trim_start_matches([' ', '\n', '\r', '\t']);
        self.0
    }
    fn eat(&mut self, pattern: &str) -> bool {
        if let Some(rest) = self.0.strip_prefix(pattern) {
            self.0 = rest;
            true
        } else {
            false
        }
    }
    fn string(&mut self) -> Res<String> {
        if !self.eat("\"") {
            return Err(Error("invalid JSON"));
        }
        let mut units = Vec::new();
        loop {
            let c = self.0.chars().next().ok_or(Error("invalid JSON"))?;
            self.0 = &self.0[c.len_utf8()..];
            match c {
                '"' => return Ok(String::from_utf16_lossy(&units)),
                '\\' => {
                    let escape = self.0.chars().next().ok_or(Error("invalid JSON"))?;
                    self.0 = &self.0[escape.len_utf8()..];
                    units.push(match escape {
                        'n' => 10,
                        'r' => 13,
                        't' => 9,
                        'f' => 12,
                        'b' => 8,
                        '/' | '\\' | '"' => escape as u16,
                        'u' => {
                            let digits = self
                                .0
                                .get(..4)
                                .filter(|s| s.bytes().all(|c| c.is_ascii_hexdigit()))
                                .ok_or(Error("invalid JSON"))?;
                            self.0 = &self.0[4..];
                            u16::from_str_radix(digits, 16).map_err(|_| Error("invalid JSON"))?
                        }
                        _ => return Err(Error("invalid JSON")),
                    })
                }
                c if c < ' ' => return Err(Error("invalid JSON")),
                _ => units.extend_from_slice(c.encode_utf16(&mut [0; 2])),
            }
        }
    }
    fn digits(&mut self) -> Res<()> {
        let len = self.0.bytes().take_while(u8::is_ascii_digit).count();
        if len == 0 {
            return Err(Error("invalid JSON"));
        }
        self.0 = &self.0[len..];
        Ok(())
    }
    fn value(&mut self, vm: &mut Vm<'_>, depth: usize) -> Res {
        if depth >= 96 {
            return Err(Error("JSON depth"));
        }
        vm.tick()?;
        self.ws();
        if self.eat("null") {
            return Ok(Null);
        }
        if self.eat("false") {
            return Ok(Bool(false));
        }
        if self.eat("true") {
            return Ok(Bool(true));
        }
        if self.0.starts_with('"') {
            return Ok(text(self.string()?));
        }
        if self.eat("[") {
            let mut list = vec![];
            self.ws();
            if !self.eat("]") {
                loop {
                    list.push(self.value(vm, depth + 1)?);
                    self.ws();
                    if self.eat("]") {
                        break;
                    }
                    if !self.eat(",") {
                        return Err(Error("invalid JSON"));
                    }
                }
            }
            return vm.array(list);
        }
        if self.eat("{") {
            let mut props = BTreeMap::new();
            self.ws();
            if !self.eat("}") {
                loop {
                    self.ws();
                    let key = self.string()?;
                    self.ws();
                    if !self.eat(":") {
                        return Err(Error("invalid JSON"));
                    }
                    vm.charge(key.len() + 32)?;
                    props.insert(key, self.value(vm, depth + 1)?);
                    self.ws();
                    if self.eat("}") {
                        break;
                    }
                    if !self.eat(",") {
                        return Err(Error("invalid JSON"));
                    }
                }
            }
            return Ok(Obj(vm.alloc(Object {
                props,
                prototype: vm.state.prototypes.get("Object").copied(),
                ..Default::default()
            })?));
        }
        let start = self.0;
        self.eat("-");
        if !self.eat("0") {
            self.digits()?;
        }
        if self.eat(".") {
            self.digits()?;
        }
        if self.eat("e") || self.eat("E") {
            if !self.eat("+") {
                self.eat("-");
            }
            self.digits()?;
        }
        start[..start.len() - self.0.len()]
            .parse()
            .map(Num)
            .map_err(|_| Error("invalid JSON"))
    }
}

pub(super) fn execute(
    root: &mut Node,
    title: &mut String,
    scripts: Vec<(usize, String)>,
    log: &mut Vec<String>,
    base: &str,
    effects: &mut super::super::ScriptEffects,
    viewport: (f32, f32),
) -> usize {
    let mut vm = Vm::new(root, title, base, viewport);
    let mut completed = HashSet::new();
    for (number, source) in scripts {
        let tree = match super::syntax::parse(&source) {
            Ok(t) => t,
            Err(at) => {
                if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
                    let from = at.saturating_sub(80);
                    let to = (at + 80).min(source.len());
                    let mut from = from;
                    while from > 0 && !source.is_char_boundary(from) {
                        from -= 1;
                    }
                    let mut to = to;
                    while to < source.len() && !source.is_char_boundary(to) {
                        to += 1;
                    }
                    eprintln!("JS syntax #{number} at {at}: {:?}", &source[from..to]);
                }
                log.push(format!("#{number} syntax at byte {at}"));
                continue;
            }
        };
        vm.owner = number;
        // Budgets scale with program size so real external bundles can run,
        // while small inline scripts keep the original tight limits.
        vm.steps = (60_000 + source.len() * 4).min(8_000_000);
        vm.bytes = (1_048_576 + source.len() * 64).min(268_435_456);
        vm.initial_bytes = vm.bytes;
        let saved = vm.state.clone();
        match vm.eval(&tree, GLOBAL).and_then(|_| vm.flush(title)) {
            Ok(()) => {
                completed.insert(number);
            }
            Err(err) => {
                if std::env::var_os("ASTEROID_JS_DEBUG").is_some() {
                    if let Flow::Throw(value) = &err {
                        let message = vm
                            .get(value, "message")
                            .map(|v| v.string())
                            .unwrap_or_default();
                        eprintln!("JS throw #{number}: {value:?} {message}");
                    }
                }
                vm.state = saved;
                log.push(format!("#{number} {}", err.message()));
            }
        }
    }
    // A snapshot renderer advances a virtual clock instead of sleeping the VM.
    let mut event_budget = 16_000_000usize;
    // The limit counts cumulative allocation, including temporary frames.
    let mut event_memory = 48_000_000usize;
    for _ in 0..128 {
        let Some((index, _)) = vm
            .state
            .pending
            .iter()
            .enumerate()
            .min_by_key(|(_, job)| match job.kind {
                Task::Ready(DOC) => (0, 0),
                Task::Ready(_) => (1, 0),
                Task::Load | Task::OnLoad => (2, 0),
                Task::Timer(_) => (3, job.at),
            })
        else {
            break;
        };
        let job = vm.state.pending.remove(index);
        vm.owner = job.owner;
        let reserved = vm.state.pending.len().min(128);
        vm.steps = event_budget.saturating_sub(reserved * 1024);
        vm.bytes = event_memory.saturating_sub(reserved * 4096);
        vm.initial_bytes = vm.bytes;
        let before_bytes = vm.bytes;
        vm.state.now = job.at;
        vm.state.phase = if matches!(job.kind, Task::Ready(_)) {
            "interactive"
        } else {
            "complete"
        };
        let saved = vm.state.clone();
        let before = vm.steps;
        if let Err(e) = vm.run_job(job).and_then(|_| vm.flush(title)) {
            vm.state = saved;
            completed.remove(&vm.owner);
            log.push(format!("#{} callback: {}", vm.owner, e.message()));
        }
        event_budget -= before - vm.steps;
        event_memory -= before_bytes - vm.bytes;
    }
    for job in vm.state.pending {
        if completed.remove(&job.owner) {
            log.push(format!("#{} callback budget", job.owner));
        }
    }
    let mut indices: Vec<_> = completed.into_iter().collect();
    indices.sort_unstable();
    for n in &indices {
        log.push(format!("#{n} completed"))
    }
    *effects = vm.state.effects;
    effects.navigation = effects
        .navigation
        .as_deref()
        .and_then(|href| super::super::same_origin_url(base, href));
    indices.len()
}

// Web APIs carry binary strings as Unicode code points in the range 0..=255.
fn base64(source: &str, encode: bool) -> Option<String> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::new();
    let mut buf = 0u32;
    let mut bits = 0;
    if encode {
        for c in source.chars() {
            buf = (buf << 8) | u8::try_from(c as u32).ok()? as u32;
            bits += 8;
            while bits >= 6 {
                bits -= 6;
                result.push(ALPHABET[((buf >> bits) & 63) as usize] as char);
            }
        }
        if bits > 0 {
            result.push(ALPHABET[((buf << (6 - bits)) & 63) as usize] as char);
        }
        while result.len() % 4 != 0 {
            result.push('=')
        }
    } else {
        let mut bytes = source
            .bytes()
            .filter(|b| !b.is_ascii_whitespace())
            .collect::<Vec<_>>();
        if bytes.len() % 4 == 0 {
            for _ in 0..2 {
                if bytes.last() == Some(&b'=') {
                    bytes.pop();
                }
            }
        }
        if bytes.len() % 4 == 1 {
            return None;
        }
        for c in bytes {
            let value = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            buf = (buf << 6) | value as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                result.push(((buf >> bits) & 255) as u8 as char);
            }
        }
    }
    Some(result)
}

#[test]
fn binary_strings() {
    assert_eq!(base64("ab", true).unwrap(), "YWI=");
    assert_eq!(base64(" Y\nWI ", false).unwrap(), "ab");
    assert_eq!(base64("YWI==", false), None);
    assert_eq!(base64("?", false), None);
    assert_eq!(base64("\u{100}", true), None);
    let bytes = (0..=255u8).map(char::from).collect::<String>();
    assert_eq!(
        base64(&base64(&bytes, true).unwrap(), false).unwrap(),
        bytes
    );
}

fn date_string(ms: f64, iso: bool) -> String {
    if !ms.is_finite() || ms.abs() > 8.64e15 {
        return "Invalid Date".into();
    }
    let t = ms as i64;
    let days = t.div_euclid(86400000);
    let secs = t.div_euclid(1000).rem_euclid(86400);
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
    let mut year = 1970 + days.div_euclid(146097) * 400;
    let mut day = days.rem_euclid(146097);
    let leap = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    loop {
        let n = if leap(year) { 366 } else { 365 };
        if day < n {
            break;
        }
        day -= n;
        year += 1;
    }
    let mut month = 1;
    for len in [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if day < len {
            break;
        }
        day -= len;
        month += 1;
    }
    day += 1;
    if iso {
        return format!(
            "{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{:03}Z",
            t.rem_euclid(1000)
        );
    }
    let name = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][month - 1];
    format!("{weekday}, {day:02} {name} {year:04} {h:02}:{m:02}:{s:02} GMT")
}
