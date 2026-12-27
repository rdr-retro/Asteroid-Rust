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
            "encodeURIComponent",
            "isNaN",
            "Object",
            "Array",
        ] {
            heap[0].props.insert(key.into(), Native(key));
        }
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
        for key in [
            "random", "abs", "floor", "ceil", "round", "min", "max", "pow", "sqrt",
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
            },
            steps: 0,
            bytes: 0,
            initial_bytes: 0,
            depth: 0,
            dynamic_depth: 0,
            owner: 0,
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
        if self.state.heap.len() >= 49152 {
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
        if *base == Obj(DOC) && k == "readyState" {
            return Ok(text(self.state.phase));
        }
        if matches!(base, U | Null) {
            return Err(Error("property of null or undefined"));
        }
        if let Native(name) = base {
            if k == "prototype" {
                return Ok(self.state.prototypes.get(name).copied().map_or(U, Obj));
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
        if matches!(base, Native("Object")) {
            for key in ["create", "defineProperty", "getPrototypeOf", "keys"] {
                if k == key {
                    return Ok(Native(key));
                }
            }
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
            if obj.dom.is_some() {
                for name in [
                    "setAttribute",
                    "appendChild",
                    "removeChild",
                    "getAttribute",
                    "addEventListener",
                    "removeEventListener",
                ] {
                    if k == name {
                        return Ok(Native(name));
                    }
                }
            }
            if obj.array {
                for name in [
                    "splice", "shift", "unshift", "reverse", "forEach", "map", "filter", "some",
                    "every", "indexOf", "slice",
                ] {
                    if k == name {
                        return Ok(Native(if name == "indexOf" {
                            "array.indexOf"
                        } else if name == "slice" {
                            "array.slice"
                        } else {
                            name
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
                "indexOf",
                "split",
                "trim",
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
        if items.len() <= 8 {
            items.iter().map(|x| self.operand(x, env)).collect()
        } else {
            items.iter().map(|x| self.eval(x, env)).collect()
        }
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
            _ => Err(Error("value is not callable")),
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
                let Obj(i) = first else {
                    return Err(Error("expected object"));
                };
                Ok(self.state.heap[i].prototype.map_or(Null, Obj))
            }
            "defineProperty" => {
                let Obj(i) = first else {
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
            "keys" => {
                let Obj(i) = first else {
                    return Err(Error("expected object"));
                };
                let keys = self.state.heap[i].props.keys().map(text).collect();
                self.array(keys)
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
                if !matches!(
                    k.as_str(),
                    "style" | "class" | "title" | "value" | "hidden" | "aria-label" | "href" | "id"
                ) {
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
            "abs" | "floor" | "ceil" | "round" | "min" | "max" | "sqrt" | "pow" => {
                let n = first.number();
                Ok(Num(match name {
                    "abs" => n.abs(),
                    "floor" => n.floor(),
                    "ceil" => n.ceil(),
                    "round" => (n + 0.5).floor(),
                    "min" => args.iter().map(V::number).fold(f64::INFINITY, f64::min),
                    "max" => args.iter().map(V::number).fold(f64::NEG_INFINITY, f64::max),
                    "sqrt" => n.sqrt(),
                    _ => n.powf(second.number()),
                }))
            }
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
            "toUpperCase" | "toLowerCase" | "trim" | "charAt" | "indexOf" | "slice" | "split" => {
                let s = receiver.string();
                self.charge(s.len())?;
                Ok(match name {
                    "toUpperCase" => text(s.to_uppercase()),
                    "toLowerCase" => text(s.to_lowercase()),
                    "trim" => text(s.trim()),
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
                "class" | "style" | "title" | "value" | "hidden" | "aria-label" | "href" | "id" => {
                    el.attrs.retain(|(k, _)| !k.eq_ignore_ascii_case(&key));
                    el.attrs.push((key, value));
                }
                _ => {}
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
                log.push(format!("#{number} syntax at byte {at}"));
                continue;
            }
        };
        vm.owner = number;
        vm.steps = 60000;
        vm.bytes = 1_048_576;
        vm.initial_bytes = vm.bytes;
        let saved = vm.state.clone();
        match vm.eval(&tree, GLOBAL).and_then(|_| vm.flush(title)) {
            Ok(()) => {
                completed.insert(number);
            }
            Err(err) => {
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
