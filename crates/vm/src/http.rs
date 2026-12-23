//! Conexiones HTTP/1.1 de `URLConnection`: apertura (con proxy y TLS), lectura
//! de una respuesta por sus propios límites y reutilización, como en Android.
use super::android::{base64_decode, proxy_for_url, tcp_connect};
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

trait Channel: Read + Write + Send {}
impl<T: Read + Write + Send> Channel for T {}

struct Conn {
    stream: Box<dyn Channel>,
    tcp: TcpStream,
}

/// Conexiones libres: (https, equipo, puerto), desde cuándo.
type Idle = Vec<((bool, String, u16), Instant, Conn)>;
static IDLE: Mutex<Idle> = Mutex::new(Vec::new());
const MAX_IDLE: usize = 32;
const IDLE_TIME: Duration = Duration::from_secs(30);

#[cfg(feature = "tls")]
fn tls_config() -> std::sync::Arc<rustls::ClientConfig> {
    static CONFIG: std::sync::OnceLock<std::sync::Arc<rustls::ClientConfig>> = std::sync::OnceLock::new();
    CONFIG.get_or_init(|| {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        // System CA bundle too (SSL_CERT_FILE): hosts behind a
        // TLS-intercepting egress proxy present certs signed by a local
        // CA installed there, exactly like curl/openssl.
        if let Some(pem) = std::env::var("SSL_CERT_FILE").ok().and_then(|p| std::fs::read_to_string(p).ok()) {
            for block in pem.split("-----BEGIN CERTIFICATE-----").skip(1) {
                let b64: String = block.split("-----END CERTIFICATE-----").next().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect();
                if let Some(der) = base64_decode(b64.as_bytes()) {
                    let _ = roots.add(rustls::pki_types::CertificateDer::from(der));
                }
            }
        }
        std::sync::Arc::new(rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth())
    }).clone()
}

fn open(https: bool, host: &str, port: u16, proxy: &Option<(String, u16)>, connect_ms: i32, read: Duration) -> Result<Conn, String> {
    let mut tcp = match proxy {
        Some((ph, pp)) => tcp_connect(ph, *pp, connect_ms)?,
        None => tcp_connect(host, port, connect_ms)?,
    };
    tcp.set_read_timeout(Some(read)).ok();
    tcp.set_nodelay(true).ok();
    if https && proxy.is_some() {
        // CONNECT tunnel, then TLS end-to-end inside it.
        let req = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\nProxy-Connection: close\r\n\r\n");
        tcp.write_all(req.as_bytes()).map_err(|e| format!("proxy write: {e}"))?;
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if tcp.read(&mut byte).map_err(|e| format!("proxy read: {e}"))? == 0 { return Err("proxy cerró el túnel CONNECT".into()); }
            head.push(byte[0]);
            if head.len() > 16384 { return Err("respuesta CONNECT demasiado larga".into()); }
        }
        let code: i32 = String::from_utf8_lossy(&head).split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        if code != 200 { return Err(format!("proxy CONNECT {host}:{port} -> {code}")); }
    }
    let copy = tcp.try_clone().map_err(|e| e.to_string())?;
    if !https { return Ok(Conn { stream: Box::new(tcp), tcp: copy }); }
    #[cfg(feature = "tls")]
    {
        let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|_| format!("nombre TLS inválido: {host}"))?;
        let conn = rustls::ClientConnection::new(tls_config(), name).map_err(|e| format!("TLS {host}: {e}"))?;
        Ok(Conn { stream: Box::new(rustls::StreamOwned::new(conn, tcp)), tcp: copy })
    }
    #[cfg(not(feature = "tls"))]
    Err("HTTPS no implementado en esta build (sin feature tls)".into())
}

pub(crate) struct Response {
    pub head: String,
    pub body: Vec<u8>,
}

/// Dónde termina una respuesta.
enum End { Length(usize), Chunked, Close }

/// Lee una respuesta. Err((mensaje, true)) si no llegó ni un byte.
/// El segundo valor dice si la conexión sirve para otra petición.
fn read_response(stream: &mut dyn Channel, head_only: bool) -> Result<(Response, bool), (String, bool)> {
    let mut raw: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    // Ok(false) = el otro lado cerró.
    let mut more = |raw: &mut Vec<u8>| -> Result<bool, (String, bool)> {
        loop {
            match stream.read(&mut buf) {
                Ok(0) => return Ok(false),
                Ok(n) => { raw.extend_from_slice(&buf[..n]); return Ok(true); }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                // Some servers drop TLS without close_notify.
                Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(false),
                Err(e) => return Err((format!("read: {e}"), raw.is_empty())),
            }
        }
    };
    let (head, start) = loop {
        let mut from = 0;
        let end = loop {
            if let Some(p) = raw[from..].windows(4).position(|w| w == b"\r\n\r\n") { break from + p; }
            from = raw.len().saturating_sub(3);
            if !more(&mut raw)? { return Err(("respuesta HTTP sin cabeceras".into(), raw.is_empty())); }
        };
        let head = String::from_utf8_lossy(&raw[..end]).into_owned();
        // 100 Continue y similares: la respuesta de verdad va detrás.
        if status(&head) / 100 == 1 && status(&head) != 101 { raw.drain(..end + 4); continue; }
        break (head, end + 4);
    };
    let header = |name: &str| head.lines().skip(1).filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_ascii_lowercase());
    let end = if head_only || matches!(status(&head), 204 | 304) { End::Length(0) }
        else if header("transfer-encoding").is_some_and(|v| v.contains("chunked")) { End::Chunked }
        else if let Some(n) = header("content-length").and_then(|v| v.parse().ok()) { End::Length(n) }
        else { End::Close };
    let keep = head.starts_with("HTTP/1.1") && !header("connection").is_some_and(|v| v.contains("close"));
    let short = || ("unexpected end of stream".to_string(), false);
    let (body, rest) = match end {
        End::Close => {
            while more(&mut raw)? {}
            return Ok((Response { body: raw.split_off(start), head }, false));
        }
        End::Length(n) => {
            while raw.len() < start + n { if !more(&mut raw)? { return Err(short()); } }
            let mut body = raw.split_off(start);
            let rest = body.len() - n;
            body.truncate(n);
            (body, rest)
        }
        End::Chunked => {
            let mut body = Vec::new();
            let mut pos = start;
            loop {
                let line = loop {
                    if let Some(p) = raw[pos..].iter().position(|b| *b == b'\n') { break pos + p; }
                    if !more(&mut raw)? { return Err(short()); }
                };
                let text = String::from_utf8_lossy(&raw[pos..line]).into_owned();
                let size = usize::from_str_radix(text.split(';').next().unwrap_or("").trim(), 16).map_err(|_| (format!("tamaño de trozo no válido: {text:?}"), false))?;
                pos = line + 1;
                if size == 0 { break; }
                while raw.len() < pos + size + 2 { if !more(&mut raw)? { return Err(short()); } }
                body.extend_from_slice(&raw[pos..pos + size]);
                pos += size + 2;
                // No acumular lo ya copiado.
                raw.drain(..pos);
                pos = 0;
            }
            // Cabeceras finales hasta la línea vacía.
            let mut clean = true;
            loop {
                match raw[pos..].iter().position(|b| *b == b'\n') {
                    Some(p) => { let blank = raw[pos..pos + p].iter().all(|b| *b == b'\r'); pos += p + 1; if blank { break; } }
                    None => if !more(&mut raw)? { clean = false; break; }
                }
            }
            let rest = if clean { raw.len() - pos } else { 1 };
            (body, rest)
        }
    };
    Ok((Response { head, body }, keep && rest == 0))
}

fn status(head: &str) -> i32 {
    head.lines().next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// Envía una petición ya montada y lee su respuesta.
/// `request` recibe true si debe pedir que se cierre la conexión.
pub(crate) fn exchange(url: &str, https: bool, host: &str, port: u16, method: &str, connect_ms: i32, read_ms: i32, request: impl Fn(bool, bool) -> Vec<u8>) -> Result<Response, String> {
    let proxy = proxy_for_url(url);
    let read = if read_ms > 0 { Duration::from_millis(read_ms as u64) } else { Duration::from_secs(10) };
    let key = (https, host.to_string(), port);
    let req = request(proxy.is_some(), proxy.is_some());
    loop {
        let old = if proxy.is_some() { None } else {
            let mut idle = IDLE.lock().unwrap_or_else(|e| e.into_inner());
            idle.retain(|(_, since, _)| since.elapsed() < IDLE_TIME);
            idle.iter().rposition(|(k, _, _)| *k == key).map(|i| idle.remove(i).2)
        };
        let reused = old.is_some();
        let mut conn = match old { Some(c) => { c.tcp.set_read_timeout(Some(read)).ok(); c } None => open(https, host, port, &proxy, connect_ms, read)? };
        let sent = conn.stream.write_all(&req).and_then(|_| conn.stream.flush());
        let got = match sent { Ok(()) => read_response(&mut *conn.stream, method == "HEAD"), Err(e) => Err((format!("write: {e}"), true)) };
        match got {
            Ok((r, again)) => {
                if again && proxy.is_none() {
                    let mut idle = IDLE.lock().unwrap_or_else(|e| e.into_inner());
                    if idle.len() >= MAX_IDLE { idle.remove(0); }
                    idle.push((key, Instant::now(), conn));
                }
                return Ok(r);
            }
            // El servidor había cerrado la conexión guardada: con otra nueva.
            Err((_, true)) if reused => continue,
            Err((e, _)) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// Cada elemento: respuestas que da una conexión antes de cerrarse.
    fn server(conns: Vec<Vec<&'static [u8]>>) -> (u16, std::thread::JoinHandle<usize>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        (port, std::thread::spawn(move || {
            let mut used = 0;
            for answers in conns {
                let (mut s, _) = l.accept().unwrap();
                used += 1;
                for a in answers {
                    let mut b = [0u8; 2048];
                    assert!(s.read(&mut b).unwrap() > 0);
                    // A trozos: los límites no coinciden con las lecturas.
                    for part in a.chunks(7) { s.write_all(part).unwrap(); s.flush().unwrap(); std::thread::sleep(Duration::from_micros(200)); }
                }
            }
            used
        }))
    }

    fn get(port: u16, method: &str) -> Result<Response, String> {
        exchange(&format!("http://127.0.0.1:{port}/"), false, "127.0.0.1", port, method, 0, 2000, |_, _| format!("{method} / HTTP/1.1\r\n\r\n").into_bytes())
    }

    #[test]
    fn one_connection_serves_several_requests() {
        let (port, t) = server(vec![vec![
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello",
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5;x=1\r\nhello\r\n6\r\n world\r\n0\r\nX: y\r\n\r\n",
            b"HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\n",
            b"HTTP/1.1 204 No Content\r\n\r\n",
        ]]);
        assert_eq!(get(port, "GET").unwrap().body, b"hello");
        assert_eq!(get(port, "GET").unwrap().body, b"hello world");
        assert_eq!(get(port, "HEAD").unwrap().body, b"");
        assert!(get(port, "GET").unwrap().head.contains("204"));
        assert_eq!(t.join().unwrap(), 1);
    }

    #[test]
    fn a_closed_idle_connection_is_replaced() {
        let ok: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
        let (port, t) = server(vec![vec![ok], vec![ok]]);
        assert_eq!(get(port, "GET").unwrap().body, b"ok");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(get(port, "GET").unwrap().body, b"ok");
        assert_eq!(t.join().unwrap(), 2);
    }

    #[test]
    fn bodies_without_length_end_at_close_and_short_ones_fail() {
        let (port, t) = server(vec![vec![b"HTTP/1.0 200 OK\r\n\r\nhasta el final"], vec![b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\ncorto"]]);
        assert_eq!(get(port, "GET").unwrap().body, b"hasta el final");
        assert!(get(port, "GET").is_err());
        t.join().unwrap();
    }
}
