//! Un `curl` propio para los aparatos que no lo traen: Toby nav pide sus
//! páginas con ese programa. Solo entiende las opciones que Toby usa y va por
//! las conexiones de ASTEROID (`http.rs`), con sus certificados.
//!
//! El programa del teléfono hace de `curl` cuando lo llaman por ese nombre.
use crate::http;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
struct Url { https: bool, host: String, port: u16, path: String }

impl Url {
    fn parse(text: &str) -> Option<Url> {
        let (scheme, rest) = text.split_once("://")?;
        let https = match scheme.to_ascii_lowercase().as_str() { "https" => true, "http" => false, _ => return None };
        let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (place, path) = rest.split_at(cut);
        let place = place.rsplit_once('@').map_or(place, |p| p.1);
        let (host, port) = match place.rsplit_once(':') { Some((h, p)) => (h, p.parse().ok()?), None => (place, if https { 443 } else { 80 }) };
        if host.is_empty() || host.contains(|c: char| c.is_whitespace() || c.is_control()) { return None; }
        let path = path.split('#').next().unwrap_or("");
        let mut clean = String::new();
        if !path.starts_with('/') { clean.push('/'); }
        // Un espacio o una letra con tilde no puede ir tal cual en la petición.
        for b in path.bytes() { if b <= b' ' || b >= 0x7f { clean.push_str(&format!("%{b:02X}")) } else { clean.push(b as char) } }
        Some(Url { https, host: host.to_ascii_lowercase(), port, path: clean })
    }

    fn text(&self) -> String { format!("{}://{}{}", if self.https { "https" } else { "http" }, self.place(), self.path) }

    fn place(&self) -> String { if self.port == if self.https { 443 } else { 80 } { self.host.clone() } else { format!("{}:{}", self.host, self.port) } }

    /// A dónde lleva `to` desde aquí.
    fn join(&self, to: &str) -> Option<Url> {
        let to = to.trim();
        if to.split(['/', '?', '#']).next().is_some_and(|s| s.contains(':')) { return Url::parse(to); }
        let scheme = if self.https { "https" } else { "http" };
        if let Some(rest) = to.strip_prefix("//") { return Url::parse(&format!("{scheme}://{rest}")); }
        let base = self.path.split('?').next().unwrap_or("/");
        let path = if to.is_empty() || to.starts_with('#') { self.path.clone() } else if to.starts_with('/') { to.to_string() } else if to.starts_with('?') { format!("{base}{to}") } else {
            let (way, query) = to.split_once('?').map_or((to, None), |(a, b)| (a, Some(b)));
            let mut parts: Vec<&str> = base.rsplit_once('/').map_or("", |p| p.0).split('/').collect();
            for p in way.split('/') { match p { "." => {} ".." => { if parts.len() > 1 { parts.pop(); } } p => parts.push(p) } }
            if way.ends_with("..") || way.ends_with("/.") || way == "." { parts.push(""); }
            parts.join("/") + &query.map_or(String::new(), |q| format!("?{q}"))
        };
        Url::parse(&format!("{scheme}://{}{path}", self.place()))
    }
}

/// Una cookie, en el formato de archivo de Netscape que usa `curl`.
#[derive(Clone, Debug)]
struct Cookie { domain: String, all: bool, path: String, secure: bool, expires: u64, name: String, value: String, hidden: bool }

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

fn read_jar(text: &str) -> Vec<Cookie> {
    text.lines().filter_map(|l| {
        let (l, hidden) = l.strip_prefix("#HttpOnly_").map_or((l, false), |r| (r, true));
        if l.starts_with('#') { return None; }
        let f: Vec<&str> = l.splitn(7, '\t').collect();
        let [domain, all, path, secure, expires, name, value] = f[..] else { return None };
        Some(Cookie { domain: domain.trim_start_matches('.').to_ascii_lowercase(), all: all == "TRUE", path: path.into(), secure: secure == "TRUE", expires: expires.parse().ok()?, name: name.into(), value: value.into(), hidden })
    }).collect()
}

fn write_jar(jar: &[Cookie]) -> String {
    let mut out = "# Netscape HTTP Cookie File\n\n".to_string();
    let yes = |b: bool| if b { "TRUE" } else { "FALSE" };
    for c in jar {
        out.push_str(&format!("{}{}{}\t{}\t{}\t{}\t{}\t{}\t{}\n", if c.hidden { "#HttpOnly_" } else { "" }, if c.all { "." } else { "" }, c.domain, yes(c.all), c.path, yes(c.secure), c.expires, c.name, c.value));
    }
    out
}

fn within(host: &str, domain: &str) -> bool { host == domain || host.strip_suffix(domain).is_some_and(|h| h.ends_with('.')) && !host.bytes().all(|b| b.is_ascii_digit() || b == b'.') }

impl Cookie {
    fn fits(&self, u: &Url) -> bool {
        let way = u.path.split('?').next().unwrap_or("/");
        let below = way == self.path || way.starts_with(&self.path) && (self.path.ends_with('/') || way.as_bytes().get(self.path.len()) == Some(&b'/'));
        (if self.all { within(&u.host, &self.domain) } else { u.host == self.domain }) && below && (u.https || !self.secure) && (self.expires == 0 || self.expires > now())
    }

    /// De una cabecera `Set-Cookie`. `None`: no vale para quien la manda.
    fn parse(line: &str, from: &Url) -> Option<Cookie> {
        let mut parts = line.split(';');
        let (name, value) = parts.next()?.split_once('=')?;
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() || line.contains(['\t', '\r', '\n']) { return None; }
        let way = from.path.split('?').next().unwrap_or("/");
        let near = way.rsplit_once('/').map_or("/", |p| if p.0.is_empty() { "/" } else { p.0 });
        let mut c = Cookie { domain: from.host.clone(), all: false, path: near.into(), secure: false, expires: 0, name: name.into(), value: value.into(), hidden: false };
        let mut age = None;
        for p in parts {
            let (k, v) = p.split_once('=').map_or((p.trim(), ""), |(k, v)| (k.trim(), v.trim()));
            match k.to_ascii_lowercase().as_str() {
                "domain" if !v.trim_start_matches('.').is_empty() => {
                    let d = v.trim_start_matches('.').to_ascii_lowercase();
                    // Nadie deja cookies para otros, ni para todo un «.com».
                    if !within(&from.host, &d) || !d.contains('.') && d != from.host { return None; }
                    (c.domain, c.all) = (d, true);
                }
                "path" if v.starts_with('/') => c.path = v.into(),
                "secure" => c.secure = true,
                "httponly" => c.hidden = true,
                "max-age" => age = v.parse::<i64>().ok(),
                "expires" => c.expires = date(v).unwrap_or(0),
                _ => {}
            }
        }
        // Ya caducada: 1 la borra.
        if let Some(a) = age { c.expires = if a <= 0 { 1 } else { now() + a as u64 }; }
        if c.secure && !from.https { return None; }
        if c.name.starts_with("__Secure-") && !c.secure || c.name.starts_with("__Host-") && (!c.secure || c.all || c.path != "/") { return None; }
        Some(c)
    }
}

fn keep(jar: &mut Vec<Cookie>, new: Cookie) {
    jar.retain(|c| !(c.name == new.name && c.domain == new.domain && c.path == new.path));
    if new.expires == 0 || new.expires > now() { jar.push(new); }
}

/// `Wed, 21 Oct 2026 07:28:00 GMT`, con guiones o sin ellos, en segundos.
fn date(text: &str) -> Option<u64> {
    let (mut day, mut month, mut year, mut time) = (None, None, None, None);
    for w in text.split([' ', ',', '-']).filter(|w| !w.is_empty()) {
        if w.contains(':') {
            let t: Vec<i64> = w.split(':').filter_map(|n| n.parse().ok()).collect();
            if let [h, m, s] = t[..] { time = Some(h * 3600 + m * 60 + s); }
        } else if let Ok(n) = w.parse::<i64>() {
            if day.is_none() && n <= 31 { day = Some(n) } else if year.is_none() { year = Some(if n < 70 { n + 2000 } else if n < 100 { n + 1900 } else { n }) }
        } else if month.is_none() {
            month = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|m| w.to_ascii_lowercase().starts_with(m)).map(|m| m as i64 + 1);
        }
    }
    let (d, m, y) = (day?, month?, year?);
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * m + 2) / 5 + d - 1 - 719_468;
    u64::try_from(days * 86_400 + time?).ok()
}

#[derive(Clone, Default)]
struct Ask {
    follow: bool, head: bool, batch: bool,
    redirects: usize, seconds: u64, most: usize,
    safe_redirects: bool,
    headers: Vec<(String, String)>,
    dump: Option<String>, jar_in: Option<String>, jar_out: Option<String>,
    body: Option<Vec<u8>>, method: Option<String>, write: String, url: String, config: bool, stdin_headers: bool,
}

fn options(args: &[String]) -> Result<Ask, String> {
    let mut a = Ask { redirects: 50, seconds: 60, most: usize::MAX, ..Ask::default() };
    let mut it = args.iter();
    let set = |a: &mut Ask, k: &str, v: &str| { a.headers.retain(|h| !h.0.eq_ignore_ascii_case(k)); a.headers.push((k.into(), v.into())); };
    while let Some(o) = it.next() {
        let mut next = || it.next().cloned().ok_or_else(|| format!("option {o}: requires parameter"));
        match o.as_str() {
            "-q" | "--compressed" => {}
            "-A" => { let v = next()?; set(&mut a, "User-Agent", &v) }
            "-e" => { let v = next()?; set(&mut a, "Referer", &v) }
            "-H" => { let v = next()?; if v == "@-" { a.stdin_headers = true } else if let Some((k, v)) = v.split_once(':') { set(&mut a, k.trim(), v.trim()) } }
            "-D" => a.dump = Some(next()?),
            "-b" => a.jar_in = Some(next()?),
            "-c" => a.jar_out = Some(next()?),
            "-X" => a.method = Some(next()?),
            "-w" => a.write = next()?,
            "-K" => { next()?; a.config = true }
            "--data-binary" => { let v = next()?; a.body = Some(match v.strip_prefix('@') { Some(f) => std::fs::read(f).map_err(|e| format!("{f}: {e}"))?, None => v.into_bytes() }) }
            "--proto" => { next()?; }
            "--proto-redir" => a.safe_redirects = next()? == "=https",
            "--max-redirs" => a.redirects = next()?.parse().map_err(|_| "max-redirs")?,
            "--max-time" => a.seconds = next()?.parse().map_err(|_| "max-time")?,
            "--max-filesize" => a.most = next()?.parse().map_err(|_| "max-filesize")?,
            "--" => a.url = next()?,
            f if f.starts_with('-') && !f.starts_with("--") => for c in f[1..].chars() { match c { 'g' | 's' | 'S' => {} 'L' => a.follow = true, 'I' => a.head = true, 'Z' => a.batch = true, c => return Err(format!("option -{c}: is unknown")) } },
            u if !u.starts_with('-') => a.url = u.into(),
            o => return Err(format!("option {o}: is unknown")),
        }
    }
    Ok(a)
}

struct Done { status: i32, url: Url, head: String, body: Vec<u8>, redirect: String }

impl Done {
    fn header(&self, name: &str) -> &str { header(&self.head, name) }
}
fn header<'a>(head: &'a str, name: &str) -> &'a str { head.lines().skip(1).filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map_or("", |(_, v)| v.trim()) }

fn fetch(a: &Ask, jar: &mut Vec<Cookie>, dump: &mut String) -> Result<Done, String> {
    let end = Instant::now() + Duration::from_secs(a.seconds);
    let mut url = Url::parse(&a.url).ok_or("URL rejected")?;
    let (mut method, mut body) = (a.method.clone().unwrap_or_else(|| if a.head { "HEAD" } else if a.body.is_some() { "POST" } else { "GET" }.into()), a.body.clone());
    let mut headers = a.headers.clone();
    let mut hops = 0;
    loop {
        let left = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()).ok_or("Operation timed out")?.as_millis() as i32;
        let cookies = jar.iter().filter(|c| c.fits(&url)).map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; ");
        let request = |proxied: bool, close: bool| {
            let mut r = format!("{method} {} HTTP/1.1\r\nHost: {}\r\n", if proxied && !url.https { url.text() } else { url.path.clone() }, url.place());
            let mut add = |k: &str, v: &str| if !v.is_empty() && !k.contains(['\r', '\n', ':']) && !v.contains(['\r', '\n']) { r.push_str(&format!("{k}: {v}\r\n")) };
            let given = |k: &str| headers.iter().any(|h| h.0.eq_ignore_ascii_case(k));
            if !given("Accept") { add("Accept", "*/*"); }
            for (k, v) in &headers { if !k.eq_ignore_ascii_case("Host") && !k.eq_ignore_ascii_case("Content-Length") { add(k, v); } }
            if !given("Cookie") { add("Cookie", &cookies); }
            if let Some(b) = &body {
                if !given("Content-Type") { add("Content-Type", "application/x-www-form-urlencoded"); }
                add("Content-Length", &b.len().to_string());
            }
            if close { add("Connection", "close"); }
            let mut out = (r + "\r\n").into_bytes();
            out.extend(body.iter().flatten());
            out
        };
        let got = http::exchange(&url.text(), url.https, &url.host, url.port, &method, left.min(10_000), left, request)?;
        if got.body.len() > a.most { return Err("Maximum file size exceeded".into()); }
        dump.push_str(&got.head);
        dump.push_str("\r\n\r\n");
        for l in got.head.lines().skip(1) {
            let Some((k, v)) = l.split_once(':') else { continue };
            if k.trim().eq_ignore_ascii_case("set-cookie") { if let Some(c) = Cookie::parse(v.trim(), &url) { keep(jar, c); } }
        }
        let status = http::status(&got.head);
        let to = if matches!(status, 301 | 302 | 303 | 307 | 308) { url.join(header(&got.head, "location")).filter(|_| !header(&got.head, "location").is_empty()) } else { None };
        let Some(to) = to.filter(|_| a.follow) else {
            let redirect = if matches!(status, 301 | 302 | 303 | 307 | 308) && !header(&got.head, "location").is_empty() { url.join(header(&got.head, "location")).map_or(String::new(), |u| u.text()) } else { String::new() };
            return Ok(Done { status, url, head: got.head, body: got.body, redirect });
        };
        hops += 1;
        if hops > a.redirects { return Err(format!("Maximum ({}) redirects followed", a.redirects)); }
        if a.safe_redirects && !to.https { return Err("Protocol \"http\" disabled in redirect".into()); }
        if a.method.is_none() && (status == 303 || matches!(status, 301 | 302) && method == "POST") && method != "HEAD" { (method, body) = ("GET".into(), None); headers.retain(|h| !h.0.eq_ignore_ascii_case("Content-Type")); }
        // Lo que era para un equipo no se le cuenta a otro.
        if (to.https, &to.host, to.port) != (url.https, &url.host, url.port) { headers.retain(|h| !h.0.eq_ignore_ascii_case("Authorization") && !h.0.eq_ignore_ascii_case("Cookie")); }
        url = to;
    }
}

/// Lo de `-w`: `(por la salida normal, por la de errores)`.
fn report(format: &str, d: &Done, number: usize) -> (String, String) {
    let (mut out, mut err, mut to_err) = (String::new(), String::new(), false);
    let mut rest = format;
    while let Some(c) = rest.chars().next() {
        let mut text = c.to_string();
        let mut used = c.len_utf8();
        if let Some(r) = rest.strip_prefix("%{").or_else(|| rest.strip_prefix("%header{")) {
            if let Some((name, after)) = r.split_once('}') {
                let one_header = rest.starts_with("%header");
                used = rest.len() - after.len();
                text = if one_header { d.header(name).to_string() } else { match name {
                    "http_code" => format!("{:03}", d.status),
                    "url_effective" => d.url.text(),
                    "content_type" => d.header("content-type").to_string(),
                    "redirect_url" => d.redirect.clone(),
                    "urlnum" => number.to_string(),
                    "stderr" => { to_err = true; String::new() }
                    "stdout" => { to_err = false; String::new() }
                    _ => String::new(),
                } };
            }
        } else if let Some(e) = rest.strip_prefix('\\').and_then(|r| r.chars().next()) {
            used = 1 + e.len_utf8();
            text = match e { 'n' => "\n".into(), 't' => "\t".into(), 'r' => "\r".into(), e => e.to_string() };
        }
        if to_err { err.push_str(&text) } else { out.push_str(&text) }
        rest = &rest[used..];
    }
    (out, err)
}

/// `url="…"` y `output="…"`, por parejas.
fn pairs(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for l in text.lines() {
        let Some((k, v)) = l.split_once('=') else { continue };
        let v = v.trim().trim_start_matches('"').strip_suffix('"').unwrap_or(v);
        let mut plain = String::new();
        let mut it = v.chars();
        while let Some(c) = it.next() { if c == '\\' { plain.extend(it.next()) } else { plain.push(c) } }
        match k.trim() { "url" => out.push((plain, String::new())), "output" => if let Some(l) = out.last_mut() { l.1 = plain }, _ => {} }
    }
    out
}

/// Hace de `curl`. Devuelve el código de salida.
pub fn main(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--version") { println!("curl 8.0.0 (ASTEROID) rustls"); return 0; }
    match run(args) { Ok(()) => 0, Err(e) => { eprintln!("curl: {e}"); 7 } }
}

fn run(args: &[String]) -> Result<(), String> {
    let mut a = options(args)?;
    let mut input = String::new();
    if a.stdin_headers || a.config { std::io::stdin().read_to_string(&mut input).map_err(|e| e.to_string())?; }
    if a.stdin_headers {
        for l in input.lines() {
            let Some((k, v)) = l.split_once(':') else { continue };
            a.headers.retain(|h| !h.0.eq_ignore_ascii_case(k.trim()));
            a.headers.push((k.trim().into(), v.trim().into()));
        }
    }
    if a.batch && a.config {
        let list = pairs(&input);
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| for _ in 0..6.min(list.len()) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((url, file)) = list.get(i) else { return };
                let one = Ask { url: url.clone(), ..a.clone() };
                let d = fetch(&one, &mut Vec::new(), &mut String::new()).unwrap_or_else(|_| Done { status: 0, url: Url { https: true, host: String::new(), port: 443, path: String::new() }, head: String::new(), body: Vec::new(), redirect: String::new() });
                if d.status != 0 && std::fs::write(file, &d.body).is_err() { return; }
                let (out, err) = report(&a.write, &d, i);
                let _ = std::io::stderr().lock().write_all(err.as_bytes());
                let _ = std::io::stdout().lock().write_all(out.as_bytes());
            });
        });
        return Ok(());
    }
    let mut jar = a.jar_in.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map_or(vec![], |t| read_jar(&t));
    let mut dump = String::new();
    let done = fetch(&a, &mut jar, &mut dump);
    if let Some(f) = &a.dump { std::fs::write(f, &dump).map_err(|e| format!("{f}: {e}"))?; }
    if let Some(f) = &a.jar_out { std::fs::write(f, write_jar(&jar)).map_err(|e| format!("{f}: {e}"))?; }
    let done = done?;
    let (out, err) = report(&a.write, &done, 0);
    let mut o = std::io::stdout().lock();
    let body = if a.head { done.head.as_bytes() } else { &done.body };
    o.write_all(body).and_then(|_| o.write_all(out.as_bytes())).and_then(|_| o.flush()).map_err(|e| e.to_string())?;
    eprint!("{err}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(t: &str) -> Url { Url::parse(t).unwrap() }

    #[test]
    fn direcciones() {
        assert_eq!(u("https://Ejemplo.es").text(), "https://ejemplo.es/");
        assert_eq!(u("http://a.es:8080/x y?q=ñ#z").text(), "http://a.es:8080/x%20y?q=%C3%B1");
        assert!(Url::parse("file:///etc/passwd").is_none());
        let b = u("https://a.es/uno/dos?x=1");
        for (to, is) in [("tres", "https://a.es/uno/tres"), ("../t?y=2", "https://a.es/t?y=2"), ("/r", "https://a.es/r"), ("//b.es/c", "https://b.es/c"), ("?z", "https://a.es/uno/dos?z"), ("http://c.es/", "http://c.es/"), ("a?u=http://x", "https://a.es/uno/a?u=http://x")] {
            assert_eq!(b.join(to).unwrap().text(), is, "{to}");
        }
    }

    #[test]
    fn cookies_solo_para_quien_toca() {
        let from = u("https://www.a.es/cuenta/ver");
        let c = Cookie::parse("s=1; Domain=.a.es; Path=/; Secure; HttpOnly; Max-Age=60", &from).unwrap();
        assert!(c.fits(&u("https://x.a.es/")) && !c.fits(&u("http://x.a.es/")) && !c.fits(&u("https://noa.es/")));
        assert!(Cookie::parse("s=1; Domain=b.es", &from).is_none() && Cookie::parse("s=1; Domain=es", &from).is_none());
        let own = Cookie::parse("t=2", &from).unwrap();
        assert!(own.fits(&u("https://www.a.es/cuenta/x")) && !own.fits(&u("https://www.a.es/cuentas")) && !own.fits(&u("https://a.es/cuenta/")));
        let again = read_jar(&write_jar(&[c.clone(), own]));
        assert_eq!((again.len(), again[0].hidden, again[0].all, again[0].value.as_str()), (2, true, true, "1"));
        let mut jar = vec![c];
        keep(&mut jar, Cookie::parse("s=; Domain=a.es; Path=/; Max-Age=0", &from).unwrap());
        assert!(jar.is_empty(), "caducada, se borra");
        assert_eq!(date("Thu, 01 Jan 1970 00:01:00 GMT"), Some(60));
        assert_eq!(date("Wed, 21-Oct-2026 07:28:00 GMT"), Some(1_792_567_680));
    }

    #[test]
    fn informe_y_lista() {
        let d = Done { status: 200, url: u("https://a.es/"), head: "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store".into(), body: vec![], redirect: String::new() };
        assert_eq!(report("\n%{http_code}\n%{content_type}\n%{redirect_url}\n%header{cache-control}", &d, 0).0, "\n200\ntext/html\n\nno-store");
        assert_eq!(report("%{stderr}%{urlnum}\\t%{http_code}\\n", &d, 3), (String::new(), "3\t200\n".into()));
        assert_eq!(pairs("url=\"https://a.es/?a=\\\"b\"\noutput=\"/tmp/1\"\n"), [("https://a.es/?a=\"b".to_string(), "/tmp/1".to_string())]);
    }
}
