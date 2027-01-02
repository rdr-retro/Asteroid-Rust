//! Hora por red (SNTP, RFC 4330): el reloj del teléfono lo ponía Android y
//! aquí nadie más lo corrige.
use std::net::UdpSocket;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SERVERS: [&str; 3] = ["time.cloudflare.com:123", "pool.ntp.org:123", "time.nist.gov:123"];
/// Segundos entre 1900 y 1970.
const EPOCH: u64 = 2_208_988_800;
/// 1 de diciembre de 2026: antes de eso, la respuesta no puede ser verdad.
const EARLIEST: u64 = 1_796_083_200;

/// Hora de una respuesta al paquete marcado con `mark`.
fn parse(reply: &[u8], mark: &[u8]) -> Option<Duration> {
    // Modo servidor, sincronizado, y que conteste a nuestra pregunta.
    if reply.len() < 48 || reply[0] & 7 != 4 || reply[0] >> 6 == 3 || !(1..16).contains(&reply[1]) || &reply[24..32] != mark { return None; }
    let word = |i: usize| u32::from_be_bytes(reply[i..i + 4].try_into().expect("cuatro bytes")) as u64;
    // Desde 2036 la cuenta empieza otra vez en cero.
    let secs = if word(40) < 1 << 31 { word(40) + (1 << 32) } else { word(40) }.checked_sub(EPOCH)?;
    (secs > EARLIEST).then(|| Duration::new(secs, (word(44) * 1_000_000_000 >> 32) as u32))
}

fn ask(server: &str) -> Option<Duration> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect(server).ok()?;
    socket.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut mark = [0u8; 8];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom").ok()?, &mut mark).ok()?;
    let mut packet = [0u8; 48];
    packet[0] = 4 << 3 | 3;
    packet[40..48].copy_from_slice(&mark);
    let sent = std::time::Instant::now();
    socket.send(&packet).ok()?;
    let mut reply = [0u8; 128];
    let n = socket.recv(&mut reply).ok()?;
    Some(parse(&reply[..n], &mark)? + sent.elapsed() / 2)
}

/// Hora de una cabecera `Date` («Tue, 29 Dec 2026 15:41:07 GMT»).
fn parse_date(text: &str) -> Option<Duration> {
    let line = text.lines().find(|l| l.get(..5).is_some_and(|k| k.eq_ignore_ascii_case("date:")))?;
    let mut w = line[5..].split_whitespace().skip(1);
    let day: u64 = w.next()?.parse().ok()?;
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| Some(*m) == w.clone().next())? as u64 + 1;
    let year: u64 = w.nth(1)?.parse().ok()?;
    let mut t = w.next()?.split(':').map(|v| v.parse::<u64>().ok());
    let (h, m, s) = (t.next()??, t.next()??, t.next()??);
    if !(1..=31).contains(&day) || !(2026..2100).contains(&year) || h > 23 || m > 59 || s > 60 { return None; }
    // Días desde 1970 con el año empezando en marzo.
    let (y, mp) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (153 * mp + 2) / 5 + day - 1 - 719_468;
    let secs = days * 86_400 + h * 3600 + m * 60 + s;
    (secs > EARLIEST).then(|| Duration::from_secs(secs))
}

/// Hay redes que no dejan pasar la hora por UDP: la fecha de una respuesta web
/// basta para no equivocarse más que en un segundo.
fn ask_web(host: &str) -> Option<Duration> {
    use std::io::{Read, Write};
    use std::net::ToSocketAddrs;
    let limit = Duration::from_secs(4);
    let at = (host, 80).to_socket_addrs().ok()?.find(|a| a.is_ipv4())?;
    let mut socket = std::net::TcpStream::connect_timeout(&at, limit).ok()?;
    socket.set_read_timeout(Some(limit)).ok()?;
    socket.write_all(format!("HEAD / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let mut reply = [0u8; 2048];
    let mut n = 0;
    while n < reply.len() && !reply[..n].windows(4).any(|w| w == b"\r\n\r\n") {
        match socket.read(&mut reply[n..]) { Ok(0) | Err(_) => break, Ok(k) => n += k }
    }
    parse_date(&String::from_utf8_lossy(&reply[..n]))
}

/// Pone el reloj en hora si va mal, insistiendo hasta conseguirla: justo al
/// conectarse la red puede no estar lista. Solo en el teléfono.
pub(super) fn sync() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ASKING: AtomicBool = AtomicBool::new(false);
    if !crate::on_device() || ASKING.swap(true, Ordering::Relaxed) { return; }
    for wait in [0u64, 3, 10, 30, 60, 120, 300, 600, 1800] {
        std::thread::sleep(Duration::from_secs(wait));
        if try_sync() { break; }
    }
    ASKING.store(false, Ordering::Relaxed);
}

fn try_sync() -> bool {
    let Some(now) = SERVERS.iter().find_map(|s| ask(s)).or_else(|| ["cloudflare.com", "example.com"].iter().find_map(|h| ask_web(h))) else {
        crate::log("reloj: ningún servidor de hora contesta; se volverá a intentar");
        return false;
    };
    let mine = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let off = now.as_secs_f64() - mine.as_secs_f64();
    if off.abs() < 1.0 { return true; }
    let t = libc::timespec { tv_sec: now.as_secs() as _, tv_nsec: now.subsec_nanos() as _ };
    let ok = unsafe { libc::clock_settime(libc::CLOCK_REALTIME, &t) } == 0;
    crate::log(&format!("reloj: iba {off:.1} s mal; {}", if ok { "en hora" } else { "no se deja corregir" }));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_date_is_a_time() {
        let date = |d: &str| parse_date(&format!("HTTP/1.1 301 Moved\r\nServer: x\r\ndate: {d}\r\n\r\n")).map(|t| t.as_secs());
        assert_eq!(date("Tue, 29 Dec 2026 15:41:07 GMT"), Some(1_798_558_867));
        assert_eq!(date("Tue, 29 Feb 2028 00:00:00 GMT"), Some(1_835_395_200));
        assert_eq!(date("Thu, 01 Jan 1970 00:00:00 GMT"), None);
        assert_eq!(date("mañana"), None);
    }

    #[test]
    fn only_a_real_answer_sets_the_clock() {
        let mark = [7u8; 8];
        let mut r = [0u8; 48];
        (r[0], r[1]) = (0x24, 2);
        r[24..32].copy_from_slice(&mark);
        r[40..44].copy_from_slice(&((1_800_000_000 + EPOCH) as u32).to_be_bytes());
        r[44] = 0x80;
        assert_eq!(parse(&r, &mark), Some(Duration::new(1_800_000_000, 500_000_000)));
        assert_eq!(parse(&r, &[1; 8]), None, "respuesta a otra pregunta");
        for (i, v) in [(0, 0xe4), (0, 0x23), (1, 0), (40, 0x80)] {
            let mut bad = r;
            bad[i] = v;
            assert_eq!(parse(&bad, &mark), None, "byte {i}");
        }
        assert_eq!(parse(&r[..40], &mark), None);
    }
}
