//! The backup file: settings, the library and everything learnt, with the
//! pictures, sounds and explanations kept beside the vocabulary book, in
//! one zip file. Bringing it in merges it with what is already here (see
//! [crate::learning_sync]), so nothing on either device is lost.
//!
//! Inside: `lumtub-backup.json` (what the file is), `settings.json` (what
//! 导出设置 wrote before), `learning/<store>.json`, `learning/media.json`
//! (when each file was last written) and `media/<folder>/<file>`.
//!
//! The reader takes only what this writer makes: names it knows, sizes
//! within budget, stored or deflated entries with matching checksums.

use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::ffi::c_char;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::learning_sync::{self, KINDS, MAX_DOCUMENT};
use crate::taste::{give, text};

/// The folders beside the vocabulary book whose files travel along.
pub const FOLDERS: [&str; 3] = ["vocabulary-frames", "vocabulary-sounds", "explanations"];

/// The most one picture, sound or explanation may be.
pub const MAX_MEDIA: u64 = 32 << 20;

/// The most entries a backup may hold.
const MAX_ENTRIES: usize = 200_000;

const MANIFEST: &str = "lumtub-backup.json";

/// Whether [name] is a plain file name a folder of [FOLDERS] holds.
pub fn plain_name(name: &str) -> bool {
    (1..=120).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Milliseconds since 1970 of [time].
pub fn epoch_ms(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

pub fn time_of_ms(ms: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(u64::try_from(ms).unwrap_or(0))
}

/// The files of [folders] by `folder/name`, with size and modification
/// time; folders that are missing hold nothing.
pub fn local_media(folders: &HashMap<String, PathBuf>) -> Vec<(String, PathBuf, u64, i64)> {
    let mut out = Vec::new();
    for folder in FOLDERS {
        let Some(dir) = folders.get(folder) else {
            continue;
        };
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|n| plain_name(n)) else {
                continue;
            };
            // Files being written end in .part or .tmp and are left alone.
            if name.ends_with(".part") || name.ends_with(".tmp") {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() || meta.len() > MAX_MEDIA {
                continue;
            }
            let modified = meta.modified().map_or(0, epoch_ms);
            out.push((
                format!("{folder}/{name}"),
                entry.path(),
                meta.len(),
                modified,
            ));
        }
    }
    out.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Where `folder/name` goes on this device; None for a name not allowed.
pub fn media_path(folders: &HashMap<String, PathBuf>, relative: &str) -> Option<PathBuf> {
    let (folder, name) = relative.split_once('/')?;
    if !FOLDERS.contains(&folder) || !plain_name(name) {
        return None;
    }
    Some(folders.get(folder)?.join(name))
}

/// Writes [data] to [path] through a file beside it, so a reader never
/// sees half of it, and dates it [modified].
pub fn write_atomic(path: &Path, data: &[u8], modified: Option<i64>) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    let partial = PathBuf::from(partial);
    let result = (|| {
        let mut file = File::create(&partial)?;
        file.write_all(data)?;
        if let Some(ms) = modified {
            file.set_modified(time_of_ms(ms))?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&partial, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

struct Entry {
    name: String,
    crc: u32,
    size: u64,
    packed: u64,
    deflated: bool,
    offset: u64,
}

/// A zip writer for files under 4 GiB: entries stored or deflated.
struct ZipOut<W: Write> {
    out: W,
    at: u64,
    entries: Vec<Entry>,
}

impl<W: Write> ZipOut<W> {
    fn new(out: W) -> Self {
        ZipOut {
            out,
            at: 0,
            entries: Vec::new(),
        }
    }

    fn put(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.out.write_all(bytes).map_err(|e| e.to_string())?;
        self.at = self.at.saturating_add(bytes.len() as u64);
        if self.at > u64::from(u32::MAX) - (64 << 20) {
            return Err("the backup would be larger than 4 GB".into());
        }
        Ok(())
    }

    fn add(&mut self, name: &str, data: &[u8], deflate: bool) -> Result<(), String> {
        let crc = crc32fast::hash(data);
        let packed = if deflate {
            let mut encoder =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(data).map_err(|e| e.to_string())?;
            Some(encoder.finish().map_err(|e| e.to_string())?)
        } else {
            None
        };
        let body = packed.as_deref().unwrap_or(data);
        let entry = Entry {
            name: name.to_string(),
            crc,
            size: data.len() as u64,
            packed: body.len() as u64,
            deflated: packed.is_some(),
            offset: self.at,
        };
        let mut head = Vec::with_capacity(30 + name.len());
        head.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        head.extend_from_slice(&20u16.to_le_bytes());
        head.extend_from_slice(&0x0800u16.to_le_bytes()); // names are UTF-8
        head.extend_from_slice(&(if entry.deflated { 8u16 } else { 0 }).to_le_bytes());
        head.extend_from_slice(&0u32.to_le_bytes()); // time and date
        head.extend_from_slice(&crc.to_le_bytes());
        head.extend_from_slice(&(entry.packed as u32).to_le_bytes());
        head.extend_from_slice(&(entry.size as u32).to_le_bytes());
        head.extend_from_slice(&(name.len() as u16).to_le_bytes());
        head.extend_from_slice(&0u16.to_le_bytes());
        head.extend_from_slice(name.as_bytes());
        self.put(&head)?;
        self.put(body)?;
        self.entries.push(entry);
        Ok(())
    }

    fn finish(mut self) -> Result<W, String> {
        let start = self.at;
        let entries = std::mem::take(&mut self.entries);
        for e in &entries {
            let mut row = Vec::with_capacity(46 + e.name.len());
            row.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            row.extend_from_slice(&20u16.to_le_bytes());
            row.extend_from_slice(&20u16.to_le_bytes());
            row.extend_from_slice(&0x0800u16.to_le_bytes());
            row.extend_from_slice(&(if e.deflated { 8u16 } else { 0 }).to_le_bytes());
            row.extend_from_slice(&0u32.to_le_bytes());
            row.extend_from_slice(&e.crc.to_le_bytes());
            row.extend_from_slice(&(e.packed as u32).to_le_bytes());
            row.extend_from_slice(&(e.size as u32).to_le_bytes());
            row.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
            row.extend_from_slice(&[0; 12]); // extra, comment, disk, attributes
            row.extend_from_slice(&(e.offset as u32).to_le_bytes());
            row.extend_from_slice(e.name.as_bytes());
            self.put(&row)?;
        }
        let count = u16::try_from(entries.len()).map_err(|_| "too many files for one backup")?;
        let mut end = Vec::with_capacity(22);
        end.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        end.extend_from_slice(&[0; 4]);
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&((self.at - start) as u32).to_le_bytes());
        end.extend_from_slice(&(start as u32).to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        self.put(&end)?;
        self.out.flush().map_err(|e| e.to_string())?;
        Ok(self.out)
    }
}

/// A zip file opened for reading the entries it lists.
pub struct ZipIn<R: Read + Seek> {
    input: R,
    entries: Vec<Entry>,
    /// Where each name's first entry is in [entries], so a restore that
    /// reads every entry by name stays linear in their number.
    by_name: HashMap<String, usize>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl<R: Read + Seek> ZipIn<R> {
    /// Reads the central directory; an error for anything that is not a
    /// zip file within the limits.
    pub fn new(mut input: R) -> Result<ZipIn<R>, String> {
        let not_zip = || "not a Lumtub backup".to_string();
        let length = input.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
        let tail = length.min(22 + 0xffff);
        input
            .seek(SeekFrom::Start(length - tail))
            .map_err(|e| e.to_string())?;
        let mut end = vec![0; tail as usize];
        input.read_exact(&mut end).map_err(|e| e.to_string())?;
        let at = (0..end.len().saturating_sub(21))
            .rev()
            .find(|&i| u32_at(&end, i) == Some(0x0605_4b50))
            .ok_or_else(not_zip)?;
        let count = usize::from(u16_at(&end, at + 10).ok_or_else(not_zip)?);
        let size = u64::from(u32_at(&end, at + 12).ok_or_else(not_zip)?);
        let start = u64::from(u32_at(&end, at + 16).ok_or_else(not_zip)?);
        if count > MAX_ENTRIES || start.saturating_add(size) > length || size > 64 << 20 {
            return Err(not_zip());
        }
        input
            .seek(SeekFrom::Start(start))
            .map_err(|e| e.to_string())?;
        let mut directory = vec![0; size as usize];
        input
            .read_exact(&mut directory)
            .map_err(|e| e.to_string())?;
        let mut entries = Vec::with_capacity(count);
        let mut i = 0;
        for _ in 0..count {
            if u32_at(&directory, i) != Some(0x0201_4b50) {
                return Err(not_zip());
            }
            let field = |o| u16_at(&directory, i + o).ok_or_else(not_zip);
            let long = |o| u32_at(&directory, i + o).ok_or_else(not_zip);
            let method = field(10)?;
            let (name_len, extra, comment) = (
                usize::from(field(28)?),
                usize::from(field(30)?),
                usize::from(field(32)?),
            );
            let name = directory
                .get(i + 46..i + 46 + name_len)
                .and_then(|n| std::str::from_utf8(n).ok())
                .ok_or_else(not_zip)?
                .to_string();
            if field(8)? & 1 != 0 || !matches!(method, 0 | 8) {
                return Err(format!("{name} is encrypted or packed in a way not known"));
            }
            entries.push(Entry {
                crc: long(16)?,
                packed: u64::from(long(20)?),
                size: u64::from(long(24)?),
                deflated: method == 8,
                offset: u64::from(long(42)?),
                name,
            });
            i += 46 + name_len + extra + comment;
        }
        let mut by_name = HashMap::with_capacity(entries.len());
        for (at, entry) in entries.iter().enumerate() {
            by_name.entry(entry.name.clone()).or_insert(at);
        }
        Ok(ZipIn {
            input,
            entries,
            by_name,
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.name.as_str())
    }

    /// The bytes of [name], when it is there and at most [limit] long.
    pub fn read(&mut self, name: &str, limit: u64) -> Result<Option<Vec<u8>>, String> {
        let Some(entry) = self.by_name.get(name).map(|&at| &self.entries[at]) else {
            return Ok(None);
        };
        if entry.size > limit || (!entry.deflated && entry.packed != entry.size) {
            return Err(format!("{name} is too big"));
        }
        let (offset, packed, size, crc, deflated) = (
            entry.offset,
            entry.packed,
            entry.size,
            entry.crc,
            entry.deflated,
        );
        self.input
            .seek(SeekFrom::Start(offset))
            .map_err(|e| e.to_string())?;
        let mut head = [0u8; 30];
        self.input
            .read_exact(&mut head)
            .map_err(|e| e.to_string())?;
        if u32_at(&head, 0) != Some(0x0403_4b50) {
            return Err(format!("{name} is damaged"));
        }
        let skip =
            i64::from(u16_at(&head, 26).unwrap_or(0)) + i64::from(u16_at(&head, 28).unwrap_or(0));
        self.input
            .seek(SeekFrom::Current(skip))
            .map_err(|e| e.to_string())?;
        let body = (&mut self.input).take(packed);
        let mut data = Vec::with_capacity(size.min(limit) as usize);
        if deflated {
            flate2::read::DeflateDecoder::new(body)
                .take(size + 1)
                .read_to_end(&mut data)
        } else {
            body.take(size + 1).read_to_end(&mut data)
        }
        .map_err(|e| format!("{name} is damaged: {e}"))?;
        if data.len() as u64 != size || crc32fast::hash(&data) != crc {
            return Err(format!("{name} is damaged"));
        }
        Ok(Some(data))
    }
}

/// What an export is asked to write.
pub struct Export<'a> {
    pub out: &'a Path,
    pub settings: Option<&'a Value>,
    pub stores: &'a Map<String, Value>,
    pub folders: &'a HashMap<String, PathBuf>,
}

/// Writes the backup; how many media files went in.
pub fn export(request: &Export) -> Result<usize, String> {
    let mut partial = request.out.as_os_str().to_owned();
    partial.push(".part");
    let partial = PathBuf::from(partial);
    let result = (|| {
        let file = File::create(&partial).map_err(|e| e.to_string())?;
        let mut zip = ZipOut::new(BufWriter::new(file));
        let manifest = json!({
            "app": "Lumtub",
            "kind": "backup",
            "version": 3,
            "exported": epoch_ms(SystemTime::now()),
        });
        zip.add(MANIFEST, manifest.to_string().as_bytes(), true)?;
        if let Some(settings) = request.settings {
            let text = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
            zip.add("settings.json", &text, true)?;
        }
        for kind in KINDS {
            if let Some(doc) = request.stores.get(kind) {
                let text = serde_json::to_vec(doc).map_err(|e| e.to_string())?;
                zip.add(&format!("learning/{kind}.json"), &text, true)?;
            }
        }
        let media = local_media(request.folders);
        let times = media
            .iter()
            .map(|(name, _, _, t)| (name.clone(), json!({ "t": t })))
            .collect::<Map<_, _>>();
        zip.add(
            "learning/media.json",
            Value::Object(times).to_string().as_bytes(),
            true,
        )?;
        let mut added = 0;
        for (name, path, _, _) in &media {
            // A file deleted since the folder was listed is left out.
            let Ok(data) = fs::read(path) else { continue };
            if data.len() as u64 > MAX_MEDIA {
                continue;
            }
            zip.add(
                &format!("media/{name}"),
                &data,
                name.starts_with("explanations/"),
            )?;
            added += 1;
        }
        let file = zip.finish()?.into_inner().map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        fs::rename(&partial, request.out).map_err(|e| e.to_string())?;
        Ok(added)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

/// What a backup brought: its settings document, each store merged with
/// this device's, and how many media files were written.
pub struct Imported {
    pub settings: Option<Value>,
    pub stores: Map<String, Value>,
    pub media: usize,
}

/// Reads the backup at [path] and merges it with [local]; media files the
/// backup has newer are written into [folders].
pub fn import(
    path: &Path,
    local: &Map<String, Value>,
    folders: &HashMap<String, PathBuf>,
) -> Result<Imported, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut zip = ZipIn::new(io::BufReader::new(file))?;
    let manifest = zip
        .read(MANIFEST, 64 << 10)?
        .and_then(|m| serde_json::from_slice::<Value>(&m).ok())
        .ok_or("not a Lumtub backup")?;
    if manifest.get("app").and_then(Value::as_str) != Some("Lumtub")
        || manifest.get("kind").and_then(Value::as_str) != Some("backup")
    {
        return Err("not a Lumtub backup".into());
    }
    let json_of =
        |data: Option<Vec<u8>>| data.and_then(|d| serde_json::from_slice::<Value>(&d).ok());
    let settings = json_of(zip.read("settings.json", MAX_DOCUMENT as u64)?);
    let mut stores = Map::new();
    let null = Value::Null;
    for kind in KINDS {
        let Some(theirs) =
            json_of(zip.read(&format!("learning/{kind}.json"), MAX_DOCUMENT as u64)?)
        else {
            continue;
        };
        let ours = local.get(kind).unwrap_or(&null);
        if let Some(merged) = learning_sync::merge(kind, ours, &theirs) {
            stores.insert(
                kind.to_string(),
                json!({ "doc": merged.doc, "changed": merged.changed }),
            );
        }
    }
    let times = json_of(zip.read("learning/media.json", 64 << 20)?).unwrap_or(Value::Null);
    let here = local_media(folders)
        .into_iter()
        .map(|(name, _, _, t)| (name, t))
        .collect::<HashMap<_, _>>();
    let live = live_media(stores.get("vocabulary").and_then(|v| v.get("doc")), local);
    let names = zip
        .names()
        .filter_map(|n| n.strip_prefix("media/"))
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut media = 0;
    for name in names {
        let Some(target) = media_path(folders, &name) else {
            continue;
        };
        if !live.as_ref().is_none_or(|live| live.allows(&name)) {
            continue;
        }
        let theirs = times
            .get(&name)
            .and_then(|t| t.get("t"))
            .and_then(Value::as_i64);
        let newer = match (here.get(&name), theirs) {
            (None, _) => true,
            (Some(ours), Some(theirs)) => theirs > *ours,
            (Some(_), None) => false,
        };
        if !newer {
            continue;
        }
        if let Some(data) = zip.read(&format!("media/{name}"), MAX_MEDIA)? {
            write_atomic(&target, &data, theirs).map_err(|e| e.to_string())?;
            media += 1;
        }
    }
    Ok(Imported {
        settings,
        stores,
        media,
    })
}

/// The pictures and sounds that belong to the words a book holds: named
/// by the first 16 hex digits of the SHA-1 of the word's key, as
/// vocabulary.dart names them. Explanations belong to no word.
pub struct LiveMedia {
    stems: std::collections::HashSet<String>,
}

impl LiveMedia {
    pub fn from_book(book: &Value) -> LiveMedia {
        use sha1::{Digest, Sha1};
        let stems = book
            .get("words")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(learning_sync::vocabulary_key)
            .map(|key| crate::sync_crypto::hex(&Sha1::digest(key.as_bytes())[..8]))
            .collect();
        LiveMedia { stems }
    }

    pub fn allows(&self, relative: &str) -> bool {
        let Some((folder, name)) = relative.split_once('/') else {
            return false;
        };
        if folder == "explanations" {
            return true;
        }
        let stem = name.split('.').next().unwrap_or("");
        self.stems.contains(stem)
    }
}

fn live_media(merged: Option<&Value>, local: &Map<String, Value>) -> Option<LiveMedia> {
    merged
        .or_else(|| local.get("vocabulary"))
        .map(LiveMedia::from_book)
}

/// Writes or reads a backup:
/// `{op: "export", out, settings, stores, folders}` answers `{media}`;
/// `{op: "import", path, stores, folders}` answers `{settings, stores:
/// {kind: {doc, changed}}, media}`; either may answer `{error}`. It reads
/// and writes files, so call it away from the UI.
///
/// # Safety
/// [json] points at [length] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_learning_backup(json: *const u8, length: usize) -> *mut c_char {
    if length > MAX_DOCUMENT * 4 {
        return give(json!({ "error": "too big" }).to_string());
    }
    // SAFETY: the caller passes [length] readable bytes at [json].
    let request = unsafe { text(json, length) };
    let answer = serde_json::from_str::<Value>(request)
        .map_err(|e| e.to_string())
        .and_then(|r| backup(&r));
    give(match answer {
        Ok(answer) => answer.to_string(),
        Err(error) => json!({ "error": error }).to_string(),
    })
}

/// The folders of a request: `{folder: path}` for the names of [FOLDERS].
pub fn folders_of(request: &Value) -> HashMap<String, PathBuf> {
    request
        .get("folders")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(k, _)| FOLDERS.contains(&k.as_str()))
        .filter_map(|(k, v)| Some((k.clone(), PathBuf::from(v.as_str()?))))
        .collect()
}

fn backup(request: &Value) -> Result<Value, String> {
    let empty = Map::new();
    let stores = request
        .get("stores")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let folders = folders_of(request);
    let path = |name| -> Result<&Path, String> {
        Ok(Path::new(
            request
                .get(name)
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
                .ok_or(format!("no {name}"))?,
        ))
    };
    match request.get("op").and_then(Value::as_str) {
        Some("export") => {
            let media = export(&Export {
                out: path("out")?,
                settings: request.get("settings").filter(|s| s.is_object()),
                stores,
                folders: &folders,
            })?;
            Ok(json!({ "media": media }))
        }
        Some("import") => {
            let imported = import(path("path")?, stores, &folders)?;
            Ok(json!({
                "settings": imported.settings,
                "stores": imported.stores,
                "media": imported.media,
            }))
        }
        _ => Err("no such backup step".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn folders(root: &Path) -> HashMap<String, PathBuf> {
        FOLDERS
            .iter()
            .map(|f| (f.to_string(), root.join(f)))
            .collect()
    }

    fn stem(key: &str) -> String {
        use sha1::{Digest, Sha1};
        crate::sync_crypto::hex(&Sha1::digest(key.as_bytes())[..8])
    }

    #[test]
    fn a_backup_comes_back_merged() {
        let root = std::env::temp_dir().join(format!("lumtub-backup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (pc, phone) = (root.join("pc"), root.join("phone"));
        let (pc_folders, phone_folders) = (folders(&pc), folders(&phone));
        let cat = format!("vocabulary-frames/{}.jpg", stem("zh:猫"));
        write_atomic(&media_path(&pc_folders, &cat).unwrap(), b"jpeg", Some(1000)).unwrap();
        write_atomic(
            &media_path(&pc_folders, "explanations/abc.json").unwrap(),
            b"{}",
            Some(1000),
        )
        .unwrap();
        // A picture whose word is gone stays behind.
        let gone = format!("vocabulary-frames/{}.jpg", stem("zh:狗"));
        write_atomic(&media_path(&pc_folders, &gone).unwrap(), b"old", Some(1000)).unwrap();
        let pc_stores = json!({
            "vocabulary": {"words": [{"word": "猫", "language": "zh", "added": 5}]},
            "known": {"words": {"zh:猫": 5}},
        });
        let out = root.join("backup.zip");
        let settings = json!({"app": "Lumtub", "version": 2});
        let media = export(&Export {
            out: &out,
            settings: Some(&settings),
            stores: pc_stores.as_object().unwrap(),
            folders: &pc_folders,
        })
        .unwrap();
        assert_eq!(media, 3);
        let phone_stores = json!({
            "vocabulary": {"words": [{"word": "chat", "language": "fr", "added": 9}]},
        });
        let got = import(&out, phone_stores.as_object().unwrap(), &phone_folders).unwrap();
        assert_eq!(got.settings.unwrap(), settings);
        let words = got.stores["vocabulary"]["doc"]["words"].as_array().unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(got.stores["known"]["doc"]["words"], json!({"zh:猫": 5}));
        assert_eq!(got.media, 2);
        assert_eq!(
            fs::read(media_path(&phone_folders, &cat).unwrap()).unwrap(),
            b"jpeg"
        );
        assert!(!media_path(&phone_folders, &gone).unwrap().exists());
        // Bringing it in again writes nothing new.
        let again = import(&out, phone_stores.as_object().unwrap(), &phone_folders).unwrap();
        assert_eq!(again.media, 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn refuses_what_it_did_not_write() {
        assert!(ZipIn::new(Cursor::new(b"not a zip".to_vec())).is_err());
        let mut zip = ZipOut::new(Vec::new());
        zip.add("a.txt", b"hello hello hello", true).unwrap();
        zip.add("b.txt", b"plain", false).unwrap();
        let bytes = zip.finish().unwrap();
        let mut back = ZipIn::new(Cursor::new(bytes.clone())).unwrap();
        assert_eq!(
            back.read("a.txt", 100).unwrap().unwrap(),
            b"hello hello hello"
        );
        assert_eq!(back.read("b.txt", 100).unwrap().unwrap(), b"plain");
        assert!(back.read("a.txt", 3).is_err(), "over the limit");
        assert!(back.read("c.txt", 100).unwrap().is_none());
        let mut broken = bytes;
        broken[40] ^= 0xff;
        let mut back = ZipIn::new(Cursor::new(broken)).unwrap();
        assert!(back.read("a.txt", 100).is_err() || back.read("b.txt", 100).is_err());
    }

    #[test]
    fn names_stay_in_their_folders() {
        let f = folders(Path::new("/x"));
        assert!(media_path(&f, "vocabulary-frames/abc.jpg").is_some());
        for bad in [
            "../a",
            "vocabulary-frames/../a",
            "vocabulary-frames/.a",
            "other/a.jpg",
            "vocabulary-frames/a/b",
            "vocabulary-frames/",
            "explanations/a\\b",
        ] {
            assert!(media_path(&f, bad).is_none(), "{bad}");
        }
    }
}
