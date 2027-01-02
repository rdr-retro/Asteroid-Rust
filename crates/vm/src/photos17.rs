//! Fotos y vídeos de MediaStore para apps de Android 17: los archivos de
//! verdad de DCIM, Pictures, Movies y Download, con números que no cambian.
//! El índice se guarda en `<data>/system/fotos.txt`.
use super::*;
use std::path::{Path, PathBuf};

const FOLDERS: [&str; 4] = ["DCIM", "Pictures", "Movies", "Download"];
const COLUMNS: [&str; 25] = ["_id", "_data", "_display_name", "title", "mime_type", "media_type", "datetaken", "date_added", "date_modified", "_size", "width", "height",
    "orientation", "duration", "bucket_id", "bucket_display_name", "relative_path", "is_pending", "is_trashed", "is_favorite", "owner_package_name", "latitude", "longitude",
    "mini_thumb_magic", "resolution"];
/// Quien maneja las fotos de todos.
const GALLERY: &str = "com.android.gallery3d";
const URI: &str = "Landroid/net/Uri;";

#[derive(Debug, Clone, Default, PartialEq)]
struct Item { id: i64, video: bool, pending: bool, path: PathBuf, owner: String, mime: String, taken: i64, added: i64, size: i64, width: i32, height: i32, turn: i32 }

impl Item {
    fn line(&self) -> String {
        format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", self.id, self.video as u8, self.pending as u8, self.path.display(), self.owner, self.mime,
            self.taken, self.added, self.size, self.width, self.height, self.turn)
    }
    fn parse(l: &str) -> Option<Item> {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() != 12 { return None; }
        let n = |i: usize| f[i].parse::<i64>().ok();
        Some(Item { id: n(0)?, video: f[1] == "1", pending: f[2] == "1", path: f[3].into(), owner: f[4].into(), mime: f[5].into(), taken: n(6)?, added: n(7)?, size: n(8)?,
            width: n(9)? as i32, height: n(10)? as i32, turn: n(11)? as i32 })
    }
}

fn mime_of(path: &Path) -> Option<(&'static str, bool)> {
    Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => ("image/jpeg", false),
        "png" => ("image/png", false),
        "gif" => ("image/gif", false),
        "webp" => ("image/webp", false),
        "bmp" => ("image/x-ms-bmp", false),
        "mp4" => ("video/mp4", true),
        "3gp" => ("video/3gpp", true),
        "webm" => ("video/webm", true),
        _ => return None,
    })
}

/// Ancho, alto y giro (del EXIF) de un JPEG o PNG, sin descodificarlo.
fn measure(b: &[u8]) -> Option<(i32, i32, i32)> {
    let be = |i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize);
    if b.starts_with(b"\x89PNG") { return Some((((be(16)? << 16) | be(18)?) as i32, ((be(20)? << 16) | be(22)?) as i32, 0)); }
    if !b.starts_with(&[0xff, 0xd8]) { return None; }
    let (mut i, mut turn) = (2, 0);
    loop {
        if *b.get(i)? != 0xff { return None; }
        let (kind, len) = (*b.get(i + 1)?, be(i + 2)?);
        if kind == 0xe1 && b.get(i + 4..i + 10) == Some(b"Exif\0\0") { turn = exif_turn(b.get(i + 10..i + 2 + len)?).unwrap_or(0); }
        if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) { return Some((be(i + 7)? as i32, be(i + 5)? as i32, turn)); }
        i += 2 + len.max(2);
    }
}

fn exif_turn(t: &[u8]) -> Option<i32> {
    let little = t.starts_with(b"II");
    let word = |i: usize, n: usize| t.get(i..i + n).map(|b| b.iter().enumerate().fold(0usize, |a, (k, v)| a | (*v as usize) << (8 * if little { k } else { n - 1 - k })));
    let dir = word(4, 4)?;
    (0..word(dir, 2)?).map(|k| dir + 2 + 12 * k).find(|e| word(*e, 2) == Some(0x112)).and_then(|e| word(e + 8, 2)).map(|v| match v { 3 => 180, 6 => 90, 8 => 270, _ => 0 })
}

/// Nombre que no se sale de su carpeta.
fn plain(name: &str) -> String {
    let n: String = name.chars().map(|c| if c == '/' || c == '\0' || c.is_control() { '_' } else { c }).collect();
    let n = n.trim_start_matches('.').trim();
    if n.is_empty() { "imagen".into() } else { n.into() }
}

fn seconds(t: std::io::Result<std::time::SystemTime>) -> i64 { t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64) }

/// Qué pide un URI de MediaStore: (vídeo o imagen; None: todo) y el número.
fn wanted(uri: &str) -> Option<(Option<bool>, Option<i64>)> {
    let rest = uri.split(['?', '#']).next()?.strip_prefix("content://media/")?;
    let p: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    let kind = match *p.get(1)? { "images" => Some(false), "video" => Some(true), "file" => None, _ => return None };
    if p.contains(&"thumbnails") { return None; }
    Some((kind, p.last().and_then(|v| v.parse().ok())))
}

/// La consulta tal cual en SQLite: el MediaStore de Android 2.2 pega los trozos
/// que le dan, y las apps cuelan ahí `GROUP BY` y funciones.
#[cfg(feature = "sqlite")]
fn sql_rows(rows: Vec<Vec<CursorCell>>, projection: &[String], selection: &str, args: &[String], sort: &str) -> rusqlite::Result<(Vec<String>, Vec<Vec<CursorCell>>)> {
    use rusqlite::types::{Value, ValueRef};
    let db = rusqlite::Connection::open_in_memory()?;
    db.execute(&format!("CREATE TABLE media ({})", COLUMNS.join(",")), [])?;
    {
        let mut add = db.prepare(&format!("INSERT INTO media VALUES ({})", vec!["?"; COLUMNS.len()].join(",")))?;
        for r in rows {
            add.execute(rusqlite::params_from_iter(r.into_iter().map(|c| match c { CursorCell::Int(n) => Value::Integer(n), CursorCell::Text(t) => Value::Text(t), CursorCell::Real(v) => Value::Real(v), _ => Value::Null })))?;
        }
    }
    let mut sql = format!("SELECT {} FROM media", if projection.is_empty() { "*".into() } else { projection.join(",") });
    if !selection.is_empty() { sql.push_str(&format!(" WHERE ({selection})")); }
    if !sort.is_empty() { sql.push_str(&format!(" ORDER BY {sort}")); }
    let mut q = db.prepare(&sql)?;
    let names: Vec<String> = q.column_names().into_iter().map(String::from).collect();
    let n = names.len();
    let rows = q.query_map(rusqlite::params_from_iter(args), |r| (0..n).map(|i| Ok(match r.get_ref(i)? {
        ValueRef::Integer(v) => CursorCell::Int(v),
        ValueRef::Text(t) => CursorCell::Text(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Real(v) => CursorCell::Real(v),
        _ => CursorCell::Null,
    })).collect())?.collect::<rusqlite::Result<_>>()?;
    Ok((names, rows))
}

impl Vm {
    fn photos_file(&self) -> PathBuf { self.data_root().join("system").join("fotos.txt") }

    fn photos_save(&mut self, all: &[Item]) {
        let text: String = all.iter().map(Item::line).collect();
        if let Err(e) = crate::accounts17::write_private(&self.photos_file(), text.as_bytes()) { self.log_framework(format!("fotos: índice sin guardar: {e}")); }
    }

    /// El índice al día con lo que hay en las carpetas.
    fn photos(&mut self) -> Vec<Item> {
        let mut all: Vec<Item> = std::fs::read_to_string(self.photos_file()).unwrap_or_default().lines().filter_map(Item::parse).collect();
        let before = all.clone();
        let root = self.storage_root();
        fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if e.file_name().to_string_lossy().starts_with('.') { continue; }
                let Ok(kind) = e.file_type() else { continue };
                if kind.is_dir() && depth < 6 { walk(&e.path(), depth + 1, out); } else if kind.is_file() { out.push(e.path()); }
            }
        }
        let mut files = Vec::new();
        for f in FOLDERS { walk(&root.join(f), 0, &mut files); }
        files.sort();
        let there: std::collections::HashSet<&PathBuf> = files.iter().collect();
        all.retain(|i| i.pending || there.contains(&i.path));
        let known: std::collections::HashSet<PathBuf> = all.iter().map(|i| i.path.clone()).collect();
        let mut next = before.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        for f in &files {
            let Some((mime, video)) = mime_of(f) else { continue };
            // Con tabuladores en el nombre no cabe en el índice.
            if known.contains(f) || f.to_string_lossy().contains(['\t', '\n']) { continue; }
            let when = seconds(std::fs::metadata(f).and_then(|m| m.modified()));
            all.push(Item { id: next, video, path: f.clone(), mime: mime.into(), taken: when * 1000, added: when, ..Default::default() });
            next += 1;
        }
        // En Android 2.2 no hay «a medias»: en cuanto está escrito, se ve.
        if self.mini() { for i in all.iter_mut().filter(|i| i.pending && std::fs::metadata(&i.path).is_ok_and(|m| m.len() > 0)) { i.pending = false; } }
        for i in all.iter_mut().filter(|i| !i.pending) {
            let size = std::fs::metadata(&i.path).map_or(0, |m| m.len() as i64);
            if size == i.size { continue; }
            i.size = size;
            if !i.video { if let Some((w, h, turn)) = std::fs::read(&i.path).ok().and_then(|b| measure(&b)) { (i.width, i.height, i.turn) = (w, h, turn); } }
        }
        if all != before { self.photos_save(&all); }
        all
    }

    fn may_change(&self, i: &Item) -> bool { // En Android 2.2 las fotos son de todos.
        self.mini() || self.package_name.as_deref().is_some_and(|p| p == i.owner || p == GALLERY) }

    pub(crate) fn photos_query(&mut self, uri: &str, projection: &[String], selection: &str, sel_args: &[String], sort: &str) -> Option<Result<u32, VmError>> {
        if self.api_profile != ApiProfile::Android17 && !self.mini() { return None; }
        let (kind, id) = wanted(uri)?;
        let me = self.package_name.clone().unwrap_or_default();
        let root = self.storage_root();
        let rows: Vec<Vec<CursorCell>> = self.photos().into_iter()
            .filter(|i| kind.is_none_or(|v| v == i.video) && id.is_none_or(|n| n == i.id) && (!i.pending || (id.is_some() && i.owner == me)))
            .map(|i| {
                let text = |s: &str| CursorCell::Text(s.to_string());
                let name = i.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let folder = i.path.parent().unwrap_or(&root);
                // Las apps del Mini calculan ellas mismas el número de la carpeta de la cámara.
                let seen = |p: &Path| match p.strip_prefix(&root) { Ok(rest) if self.mini() => format!("/mnt/sdcard/{}", rest.display()), _ => p.to_string_lossy().into_owned() };
                let int = |v: i64| CursorCell::Int(v);
                COLUMNS.iter().map(|c| match *c {
                    "_id" => int(i.id),
                    "_data" => text(&seen(&i.path)),
                    "_display_name" => text(&name),
                    "title" => text(name.rsplit_once('.').map_or(name.as_str(), |n| n.0)),
                    "mime_type" => text(&i.mime),
                    "media_type" => int(if i.video { 3 } else { 1 }),
                    "datetaken" => int(i.taken),
                    "date_added" => int(i.added),
                    "date_modified" => int(seconds(std::fs::metadata(&i.path).and_then(|m| m.modified()))),
                    "_size" => int(i.size),
                    "width" => int(i.width as i64),
                    "height" => int(i.height as i64),
                    "orientation" => int(i.turn as i64),
                    "bucket_id" => int(seen(folder).to_lowercase().encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32)) as i64),
                    "bucket_display_name" => text(&folder.file_name().unwrap_or_default().to_string_lossy()),
                    "relative_path" => text(&format!("{}/", folder.strip_prefix(&root).unwrap_or(folder).display())),
                    "is_pending" => int(i.pending as i64),
                    "owner_package_name" if !i.owner.is_empty() => text(&i.owner),
                    "resolution" if i.width > 0 => text(&format!("{}×{}", i.width, i.height)),
                    "duration" if i.video && self.mini() => int(crate::film::Reader::open(&i.path).map_or(0, |r| r.length as i64)),
                    "is_trashed" | "is_favorite" | "duration" | "mini_thumb_magic" => int(0),
                    _ => CursorCell::Null,
                }).collect()
            }).collect();
        #[cfg(feature = "sqlite")]
        if self.mini() {
            return Some(match sql_rows(rows, projection, selection, sel_args, sort) {
                Ok((names, rows)) => {
                    self.log_framework(format!("MediaStore: {uri}: {} filas", rows.len()));
                    self.make_cursor(names, rows)
                }
                Err(e) => Err(VmError::Throw("Landroid/database/sqlite/SQLiteException;".into(), e.to_string())),
            });
        }
        let columns: Vec<String> = COLUMNS.iter().map(|c| c.to_string()).collect();
        let rows = Self::filter_sort_rows(&columns, rows, selection, sel_args, sort);
        self.log_framework(format!("MediaStore: {uri}: {} archivos", rows.len()));
        Some(self.project_cursor(columns, rows, projection))
    }

    /// Archivo de un elemento, si quien pregunta puede verlo (o escribirlo).
    pub(crate) fn photo_path(&mut self, uri: &str, write: bool) -> Option<Result<PathBuf, VmError>> {
        if self.api_profile != ApiProfile::Android17 && !self.mini() { return None; }
        let (_, Some(id)) = wanted(uri)? else { return None };
        let item = self.photos().into_iter().find(|i| i.id == id)?;
        if (write || item.pending) && !self.may_change(&item) { return Some(Err(self.photo_denied(uri))); }
        Some(Ok(item.path))
    }

    fn photo_denied(&self, uri: &str) -> VmError {
        VmError::Throw("Ljava/lang/SecurityException;".into(), format!("{} has no access to {uri}", self.package_name.as_deref().unwrap_or("?")))
    }

    /// insert, update y delete de ContentResolver sobre fotos y vídeos.
    pub(crate) fn photos_change(&mut self, name: &str, uri: u32, values: u32, selection: u32, sel_args: u32) -> Option<Result<Outcome, VmError>> {
        let text = self.string_value(self.obj_field(uri, URI, "mUri", "Ljava/lang/String;"))?.to_string();
        let (kind, id) = wanted(&text)?;
        let sets = self.content_values.get(&values).cloned().unwrap_or_default();
        let get = |k: &str| sets.iter().find(|(c, _)| c == k).map(|(_, v)| v.clone());
        let word = |k: &str| match get(k) { Some(CursorCell::Text(t)) => Some(t), _ => None };
        let number = |k: &str| match get(k) { Some(CursorCell::Int(n)) => Some(n), Some(CursorCell::Text(t)) => t.parse().ok(), _ => None };
        let mut all = self.photos();
        let changed = match name {
            "insert" => {
                // En Android 2.2 quien inserta ya ha hecho el archivo y dice cuál es.
                let made = word("_data").filter(|_| self.mini()).map(|p| self.host_path_for(&p));
                if let Some(i) = made.and_then(|p| all.iter_mut().find(|i| i.path == p)) {
                    if let Some(t) = number("datetaken") { i.taken = t; }
                    let base = format!("content://media/external/{}/media/{}", if i.video { "video" } else { "images" }, i.id);
                    self.photos_save(&all);
                    let s = self.alloc_string(&base);
                    return Some(self.call_static_sig(URI, "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[s]));
                }
                let video = kind.unwrap_or_else(|| word("mime_type").is_some_and(|m| m.starts_with("video/")));
                let mime = word("mime_type").filter(|m| !m.contains(['\t', '\n'])).unwrap_or_else(|| if video { "video/mp4" } else { "image/jpeg" }.into());
                let now = seconds(Ok(std::time::SystemTime::now()));
                let mut title = plain(&word("_display_name").or_else(|| word("title")).unwrap_or_else(|| now.to_string()));
                if mime_of(Path::new(&title)).is_none() { title.push_str(match mime.as_str() { "image/png" => ".png", "image/gif" => ".gif", "image/webp" => ".webp", "video/3gpp" => ".3gp", m if m.starts_with("video/") => ".mp4", _ => ".jpg" }); }
                let wish: Vec<String> = word("relative_path").unwrap_or_default().split('/').filter(|s| !s.is_empty() && *s != "." && *s != "..").map(plain).collect();
                if wish.first().is_some_and(|f| !FOLDERS.contains(&f.as_str())) {
                    return Some(Err(VmError::IllegalArgument(format!("Primary directory {} not allowed for {text}; allowed directories are [DCIM, Pictures]", wish[0]))));
                }
                let folder = if wish.is_empty() { self.storage_root().join(if video { "Movies" } else { "Pictures" }) } else { wish.iter().fold(self.storage_root(), |d, s| d.join(s)) };
                if let Err(e) = std::fs::create_dir_all(&folder) { return Some(Err(VmError::Io(e.to_string()))); }
                let (stem, ext) = title.rsplit_once('.').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((title.clone(), "jpg".into()));
                let taken_name = |p: &Path| p.exists() || all.iter().any(|i| i.path == p);
                let path = std::iter::once(folder.join(&title)).chain((1..).map(|n| folder.join(format!("{stem} ({n}).{ext}")))).find(|p| !taken_name(p))?;
                let new = all.iter().map(|i| i.id).max().unwrap_or(0) + 1;
                // Aún sin archivo: hasta que se escriba solo lo ve quien lo crea.
                all.push(Item { id: new, video, pending: true, path, owner: self.package_name.clone().unwrap_or_default(), mime, taken: number("datetaken").unwrap_or(now * 1000), added: now,
                    width: number("width").unwrap_or(0) as i32, height: number("height").unwrap_or(0) as i32, ..Default::default() });
                self.photos_save(&all);
                let base = format!("content://media/external/{}/media/{new}", if video { "video" } else { "images" });
                self.log_framework(format!("MediaStore: {base} nuevo"));
                let s = self.alloc_string(&base);
                let made = self.call_static_sig(URI, "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[s]);
                let Ok(Outcome::ReturnObject(made)) = made else { return Some(made) };
                self.local_roots.push(made);
                let told = self.notify_change(made, 0, 0);
                self.local_roots.pop();
                return Some(told.map(|_| Outcome::ReturnObject(made)));
            }
            "update" | "delete" => {
                let ids: Vec<i64> = match id {
                    Some(id) => vec![id],
                    None => {
                        let (sel, given) = (self.string_value(selection).unwrap_or("").to_string(), self.string_array(sel_args));
                        // Borrarlo todo de golpe, solo la galería.
                        if sel.is_empty() && self.package_name.as_deref() != Some(GALLERY) { return Some(Err(self.photo_denied(&text))); }
                        let cursor = match self.photos_query(&text, &["_id".into()], &sel, &given, "")? { Ok(c) => c, Err(e) => return Some(Err(e)) };
                        self.cursors.remove(&cursor).map(|c| c.rows.iter().filter_map(|r| match r.first() { Some(CursorCell::Int(n)) => Some(*n), _ => None }).collect()).unwrap_or_default()
                    }
                };
                let hit: Vec<usize> = (0..all.len()).filter(|k| ids.contains(&all[*k].id)).collect();
                if hit.iter().any(|k| !self.may_change(&all[*k])) { return Some(Err(self.photo_denied(&text))); }
                for k in hit.iter().rev() {
                    if name == "delete" {
                        let gone = all.remove(*k);
                        if let Err(e) = std::fs::remove_file(&gone.path) { if e.kind() != std::io::ErrorKind::NotFound { return Some(Err(VmError::Io(e.to_string()))); } }
                        continue;
                    }
                    let i = &mut all[*k];
                    if let Some(p) = number("is_pending") { i.pending = p != 0 || !i.path.exists(); i.size = -1; }
                    if let Some(t) = number("datetaken") { i.taken = t; }
                }
                self.photos_save(&all);
                self.photos();
                hit.len()
            }
            _ => return None,
        };
        if changed > 0 { if let Err(e) = self.notify_change(uri, 0, 0) { return Some(Err(e)); } }
        Some(Ok(Outcome::ReturnInt(changed as i32)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "sqlite")]
    #[test]
    fn agrupa_por_carpeta_como_la_galeria_de_froyo() {
        let row = |id: i64, bucket: i64, taken: i64| COLUMNS.iter().map(|c| match *c { "_id" => CursorCell::Int(id), "bucket_id" => CursorCell::Int(bucket), "datetaken" => CursorCell::Int(taken), _ => CursorCell::Null }).collect();
        let (_, rows) = sql_rows(vec![row(1, 7, 10), row(2, 7, 30), row(3, 9, 20)], &["bucket_id".into(), "MAX(datetaken), COUNT(*)".into()], "bucket_id!=0) GROUP BY (bucket_id ", &[], "bucket_id ASC").unwrap();
        assert_eq!(rows.len(), 2);
        assert!(matches!(rows[0][..], [CursorCell::Int(7), CursorCell::Int(30), CursorCell::Int(2)]));
    }

    #[test]
    fn lee_el_tamano_y_el_giro_de_un_jpeg() {
        let mut j = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
        j.extend(b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
        j.extend([0xff, 0xc0, 0, 17, 8, 0x0c, 0x30, 0x10, 0x70, 3]);
        assert_eq!(measure(&j), Some((4208, 3120, 90)));
        assert_eq!(measure(&j[..20]), None);
    }

    #[test]
    fn el_indice_y_los_nombres() {
        let i = Item { id: 3, path: "/sdcard/DCIM/a b.jpg".into(), owner: "x".into(), mime: "image/jpeg".into(), taken: 5, ..Default::default() };
        assert_eq!(Item::parse(i.line().trim_end()), Some(i));
        assert_eq!(plain("../../x.jpg"), "_.._x.jpg");
        assert_eq!(wanted("content://media/external/images/media/12"), Some((Some(false), Some(12))));
        assert_eq!(wanted("content://media/external/video/media?limit=3"), Some((Some(true), None)));
        assert_eq!(wanted("content://media/external/audio/media/1"), None);
    }
}
