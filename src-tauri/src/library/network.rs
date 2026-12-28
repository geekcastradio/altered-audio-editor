// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The network library: a shared folder of bumpers, promos, legal reads and
//! beds that every show can use.
//!
//! The editor only reads and writes a folder. If a sync program (OneDrive,
//! Dropbox, Google Drive) or a network drive carries that folder to other
//! machines, that program does the carrying. Nothing here opens a network
//! connection.
//!
//! Layout:
//!
//! ```text
//! <folder>/network-library.json        name, id, schema version
//! <folder>/items/<id>/item.json        one small file per item
//! <folder>/items/<id>/v1.wav, v2.wav   one audio file per version, never overwritten
//! <folder>/collections/<id>.json       a name and the ids in it
//! ```
//!
//! One small file per item, and versions that are never overwritten, mean
//! two machines can add things at the same time without a sync program
//! making a "conflicted copy" of a shared index. `scan` builds an ordinary
//! `Library` from the folder for the panels; that value is a cache and is
//! never written back as a whole.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{Collection, Library, LibraryItem, LibraryItemKind, LibraryScope, NetworkOrigin};
use crate::session::model::{new_id, Id};

pub const INDEX_FILE: &str = "network-library.json";
pub const ITEMS_DIR: &str = "items";
pub const COLLECTIONS_DIR: &str = "collections";
const ITEM_FILE: &str = "item.json";
const FORMAT: &str = "altaudio.network-library";
const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum NetworkError {
    #[error("This folder is not a network library (no {INDEX_FILE}).")]
    NotANetworkLibrary,
    #[error("This folder already holds a network library.")]
    AlreadyOne,
    #[error("The network library file could not be read: {0}")]
    Unreadable(String),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> NetworkError + '_ {
    move |source| NetworkError::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Index {
    format: String,
    schema_version: u32,
    id: Id,
    name: String,
    created: DateTime<Utc>,
}

/// What `item.json` holds. The audio of the newest version is
/// `items/<id>/v<version>.<ext>`; older versions stay beside it.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ItemFile {
    schema_version: u32,
    id: Id,
    name: String,
    kind: LibraryItemKind,
    /// The newest version number, starting at 1.
    version: u32,
    /// File name of the newest version inside the item's folder.
    file: String,
    /// Content hash of that file, as lower-case hex. Lets a session notice
    /// that the item has changed since it was copied in.
    #[serde(default)]
    hash: String,
    sample_rate: u32,
    channels: u16,
    length: u64,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    color: Option<String>,
    added: DateTime<Utc>,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CollectionFile {
    schema_version: u32,
    id: Id,
    name: String,
    #[serde(default)]
    items: Vec<Id>,
    #[serde(default)]
    color: Option<String>,
}

/// One thing the scan met that it could not use, in words a person can read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub path: PathBuf,
    pub message: String,
}

/// The result of reading the folder.
#[derive(Debug, Serialize)]
pub struct Scan {
    pub library: Library,
    pub problems: Vec<Problem>,
}

fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Writes to a temporary name and renames, so a sync program never uploads half a file.
fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), NetworkError> {
    let text =
        serde_json::to_string_pretty(value).map_err(|e| NetworkError::Unreadable(e.to_string()))?;
    let tmp = path.with_extension("json.part");
    fs::write(&tmp, text).map_err(io(&tmp))?;
    fs::rename(&tmp, path).map_err(io(path))
}

/// Creates an empty network library in `dir`. The folder may exist but must not hold one already.
pub fn create(dir: &Path, name: &str) -> Result<Library, NetworkError> {
    if dir.join(INDEX_FILE).exists() {
        return Err(NetworkError::AlreadyOne);
    }
    for sub in [ITEMS_DIR, COLLECTIONS_DIR] {
        let p = dir.join(sub);
        fs::create_dir_all(&p).map_err(io(&p))?;
    }
    let index = Index {
        format: FORMAT.into(),
        schema_version: SCHEMA_VERSION,
        id: new_id(),
        name: name.trim().to_string(),
        created: Utc::now(),
    };
    write_json(&dir.join(INDEX_FILE), &index)?;
    Ok(Scan::empty(&index).library)
}

impl Scan {
    fn empty(index: &Index) -> Scan {
        let mut library = Library::new(index.name.clone());
        library.id = index.id;
        library.scope = LibraryScope::Network;
        library.created = index.created;
        Scan {
            library,
            problems: Vec::new(),
        }
    }
}

/// True for names a sync program or an interrupted write leaves behind.
fn is_stray(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".part")
        || n.ends_with(".tmp")
        || n.starts_with("~$")
        || n.starts_with(".")
        || n.contains("conflicted copy")
        || n.contains("(conflict")
        || n.contains("-conflict")
}

/// Windows file attribute bits a cloud sync program sets on a file whose bytes
/// are not on the disk yet: offline, recall on open, recall on data access.
#[cfg_attr(not(windows), allow(dead_code))]
const PLACEHOLDER_ATTRS: u32 = 0x0000_1000 | 0x0004_0000 | 0x0040_0000;

/// True when these Windows attribute bits mark a not-yet-downloaded file.
#[cfg_attr(not(windows), allow(dead_code))]
fn attrs_are_placeholder(attrs: u32) -> bool {
    attrs & PLACEHOLDER_ATTRS != 0
}

/// True when the file is listed but its bytes are still in the cloud (OneDrive
/// Files On-Demand and similar). Only Windows reports this; elsewhere it is false.
fn is_placeholder(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        fs::metadata(path).is_ok_and(|m| attrs_are_placeholder(m.file_attributes()))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// Fetches the audio a sync program only lists, by reading it: that is what makes the program
/// bring it. The files fetched, and the names of those that would not come (no connection, or
/// removed). Slow, so not for the interface's thread; `progress` counts the files.
pub fn download(
    dir: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<(usize, Vec<String>), NetworkError> {
    let all = scan(dir)?.library.items;
    let waiting: Vec<&LibraryItem> = all
        .iter()
        .filter(|i| is_placeholder(&dir.join(&i.file)))
        .collect();
    fetch(dir, &waiting, &mut progress)
}

fn fetch(
    dir: &Path,
    waiting: &[&LibraryItem],
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(usize, Vec<String>), NetworkError> {
    let total = waiting.len() as u64;
    let mut failed = Vec::new();
    for (n, item) in waiting.iter().enumerate() {
        progress(n as u64, total);
        let read = fs::File::open(dir.join(&item.file))
            .and_then(|mut f| std::io::copy(&mut f, &mut std::io::sink()));
        if read.is_err() {
            failed.push(item.name.clone());
        }
    }
    progress(total, total);
    Ok((waiting.len() - failed.len(), failed))
}

/// What to say after `download`.
pub fn downloaded_words(got: usize, failed: &[String]) -> String {
    let files = |n: usize| {
        if n == 1 {
            "1 file".into()
        } else {
            format!("{n} files")
        }
    };
    match (got, failed) {
        (0, []) => "Every Network Library file is on this computer already.".into(),
        (n, []) => format!("Downloaded {} from the Network Library.", files(n)),
        (n, [first, ..]) => format!(
            "Downloaded {} from the Network Library. {} could not be fetched, the first is {first}. Check that your sync program is running and online.",
            files(n),
            files(failed.len()),
        ),
    }
}

fn sorted_entries(dir: &Path) -> Vec<fs::DirEntry> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .map(|rd| rd.filter_map(Result::ok).collect())
        .unwrap_or_default();
    v.sort_by_key(|e| e.file_name());
    v
}

/// Reads the whole folder into an ordinary `Library` whose item files are
/// paths relative to `dir` (so `store::item_path` finds them). A bad item is
/// left out and reported; one bad file never hides the rest.
pub fn scan(dir: &Path) -> Result<Scan, NetworkError> {
    let index_path = dir.join(INDEX_FILE);
    if !index_path.is_file() {
        return Err(NetworkError::NotANetworkLibrary);
    }
    let index: Index = read_json(&index_path).map_err(NetworkError::Unreadable)?;
    if index.format != FORMAT {
        return Err(NetworkError::NotANetworkLibrary);
    }
    let mut scan = Scan::empty(&index);

    for entry in sorted_entries(&dir.join(ITEMS_DIR)) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_stray(&name) {
            if !name.starts_with('.') {
                scan.problems.push(Problem {
                    path,
                    message: "A copy made by a sync program or an unfinished write was found and ignored.".into(),
                });
            }
            continue;
        }
        if !path.is_dir() {
            continue;
        }
        let item_path = path.join(ITEM_FILE);
        let item: ItemFile = match read_json(&item_path) {
            Ok(i) => i,
            Err(e) => {
                scan.problems.push(Problem {
                    path: item_path,
                    message: format!("This item could not be read and was left out ({e})."),
                });
                continue;
            }
        };
        if item.id.to_string() != name {
            scan.problems.push(Problem {
                path,
                message: "The folder name does not match the item inside it, so it was left out."
                    .into(),
            });
            continue;
        }
        if !path.join(&item.file).is_file() {
            scan.problems.push(Problem {
                path: path.join(&item.file),
                message: "The audio for this item is not on this computer yet, or was removed."
                    .into(),
            });
            continue;
        }
        if is_placeholder(&path.join(&item.file)) {
            scan.problems.push(Problem {
                path: path.join(&item.file),
                message: "This file has not been downloaded yet. It is listed, and your sync program fetches it the first time it is used.".into(),
            });
        }
        scan.library.items.push(LibraryItem {
            id: item.id,
            name: item.name,
            kind: item.kind,
            file: PathBuf::from(ITEMS_DIR).join(&name).join(&item.file),
            copied: true,
            original_path: None,
            sample_rate: item.sample_rate,
            channels: item.channels,
            length: item.length,
            tags: item.tags,
            notes: item.notes,
            color: item.color,
            added: item.added,
            width: item.width,
            height: item.height,
            origin: Some(NetworkOrigin {
                library: index.id,
                item: item.id,
                version: item.version,
                hash: item.hash.clone(),
            }),
        });
    }
    scan.library.items.sort_by_key(|i| i.name.to_lowercase());

    for entry in sorted_entries(&dir.join(COLLECTIONS_DIR)) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_stray(&name) {
            if !name.starts_with('.') {
                scan.problems.push(Problem {
                    path,
                    message: "A copy made by a sync program or an unfinished write was found and ignored.".into(),
                });
            }
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        match read_json::<CollectionFile>(&path) {
            Ok(c) => {
                let known: Vec<Id> = c
                    .items
                    .into_iter()
                    .filter(|id| scan.library.items.iter().any(|i| i.id == *id))
                    .collect();
                scan.library.collections.push(Collection {
                    id: c.id,
                    name: c.name,
                    items: known,
                    color: c.color,
                });
            }
            Err(e) => scan.problems.push(Problem {
                path,
                message: format!("This collection could not be read and was left out ({e})."),
            }),
        }
    }
    Ok(scan)
}

/// A fingerprint of a file's bytes (FNV-1a, 64 bit), as lower-case hex. It only
/// has to tell "same file" from "changed file"; it is not a security hash.
fn fingerprint(path: &Path) -> Result<String, NetworkError> {
    use std::io::Read;
    let mut f = fs::File::open(path).map_err(io(path))?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(io(path))?;
        if n == 0 {
            break;
        }
        for b in &buf[..n] {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    Ok(format!("{h:016x}"))
}

/// What `add_items` did with each file it was given.
#[derive(Debug, Default, Serialize)]
pub struct Added {
    /// The new items, with paths relative to the folder like `scan` gives.
    pub items: Vec<LibraryItem>,
    /// Items left out, with the reason.
    pub skipped: Vec<Problem>,
}

/// Copies items into the shared folder as new items, version 1. Nothing that
/// is already there is touched. An item whose bytes match one already in the
/// folder is skipped, so adding the same bumper twice does not make two.
/// `sources` pairs each item with the absolute path of its audio file.
pub fn add_items(dir: &Path, sources: &[(PathBuf, LibraryItem)]) -> Result<Added, NetworkError> {
    let index_path = dir.join(INDEX_FILE);
    if !index_path.is_file() {
        return Err(NetworkError::NotANetworkLibrary);
    }
    let index: Index = read_json(&index_path).map_err(NetworkError::Unreadable)?;
    let items_dir = dir.join(ITEMS_DIR);
    fs::create_dir_all(&items_dir).map_err(io(&items_dir))?;
    let mut known: Vec<String> = sorted_entries(&items_dir)
        .into_iter()
        .filter_map(|e| read_json::<ItemFile>(&e.path().join(ITEM_FILE)).ok())
        .map(|i| i.hash)
        .filter(|h| !h.is_empty())
        .collect();
    let mut out = Added::default();
    for (src, item) in sources {
        let hash = match fingerprint(src) {
            Ok(h) => h,
            Err(e) => {
                out.skipped.push(Problem {
                    path: src.clone(),
                    message: format!("{} could not be read ({e}).", item.name),
                });
                continue;
            }
        };
        if known.contains(&hash) {
            out.skipped.push(Problem {
                path: src.clone(),
                message: format!("{} is already in the Network Library.", item.name),
            });
            continue;
        }
        let id = new_id();
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("wav")
            .to_lowercase();
        let file = format!("v1.{ext}");
        let folder = items_dir.join(id.to_string());
        fs::create_dir_all(&folder).map_err(io(&folder))?;
        let tmp = folder.join(format!("{file}.part"));
        fs::copy(src, &tmp).map_err(io(&tmp))?;
        let dest = folder.join(&file);
        fs::rename(&tmp, &dest).map_err(io(&dest))?;
        let added = Utc::now();
        let record = ItemFile {
            schema_version: SCHEMA_VERSION,
            id,
            name: item.name.clone(),
            kind: item.kind,
            version: 1,
            file: file.clone(),
            hash,
            sample_rate: item.sample_rate,
            channels: item.channels,
            length: item.length,
            tags: item.tags.clone(),
            notes: item.notes.clone(),
            color: item.color.clone(),
            added,
            width: item.width,
            height: item.height,
        };
        write_json(&folder.join(ITEM_FILE), &record)?;
        known.push(record.hash.clone());
        out.items.push(LibraryItem {
            id,
            name: record.name,
            kind: record.kind,
            file: PathBuf::from(ITEMS_DIR).join(id.to_string()).join(file),
            copied: true,
            original_path: None,
            sample_rate: record.sample_rate,
            channels: record.channels,
            length: record.length,
            tags: record.tags,
            notes: record.notes,
            color: record.color,
            added,
            width: record.width,
            height: record.height,
            origin: Some(NetworkOrigin {
                library: index.id,
                item: id,
                version: 1,
                hash: record.hash.clone(),
            }),
        });
    }
    Ok(out)
}

/// What an export wrote.
#[derive(Debug, Serialize)]
pub struct Exported {
    pub files: usize,
    pub bytes: u64,
}

#[derive(Serialize)]
struct ExportEntry {
    path: String,
    bytes: u64,
    fingerprint: String,
}

#[derive(Serialize)]
struct ExportManifest {
    format: &'static str,
    schema_version: u32,
    id: Id,
    name: String,
    created: DateTime<Utc>,
    files: Vec<ExportEntry>,
}

fn export_files(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = vec![(dir.join(INDEX_FILE), INDEX_FILE.to_string())];
    for sub in [ITEMS_DIR, COLLECTIONS_DIR] {
        for entry in sorted_entries(&dir.join(sub)) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if is_stray(&name) {
                continue;
            }
            if path.is_dir() {
                for inner in sorted_entries(&path) {
                    let n = inner.file_name().to_string_lossy().into_owned();
                    if !is_stray(&n) && inner.path().is_file() {
                        out.push((inner.path(), format!("{sub}/{name}/{n}")));
                    }
                }
            } else if path.is_file() {
                out.push((path, format!("{sub}/{name}")));
            }
        }
    }
    out
}

/// Writes the whole shared folder, every version of every item, into one zip
/// file at `dest`, with a manifest that lists each file and its size and
/// fingerprint. `progress` is told (bytes done, bytes total) as it goes.
/// Nothing in the shared folder changes.
pub fn export(
    dir: &Path,
    dest: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<Exported, NetworkError> {
    use std::io::{Read, Write};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    let index: Index = {
        let p = dir.join(INDEX_FILE);
        if !p.is_file() {
            return Err(NetworkError::NotANetworkLibrary);
        }
        read_json(&p).map_err(NetworkError::Unreadable)?
    };
    let files = export_files(dir);
    let total: u64 = files
        .iter()
        .map(|(p, _)| fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .sum();
    let tmp = dest.with_extension("zip.part");
    let out = fs::File::create(&tmp).map_err(io(&tmp))?;
    let mut zip = ZipWriter::new(std::io::BufWriter::new(out));
    // Audio is already compressed or close to it; storing keeps export fast and the zip simple to read anywhere.
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut entries = Vec::new();
    let mut done = 0u64;
    let mut buf = vec![0u8; 256 * 1024];
    for (path, name) in &files {
        zip.start_file(name.as_str(), opts)
            .map_err(|e| NetworkError::Unreadable(e.to_string()))?;
        let mut f = fs::File::open(path).map_err(io(path))?;
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut bytes = 0u64;
        loop {
            let n = f.read(&mut buf).map_err(io(path))?;
            if n == 0 {
                break;
            }
            for b in &buf[..n] {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            zip.write_all(&buf[..n]).map_err(io(&tmp))?;
            bytes += n as u64;
            done += n as u64;
            progress(done, total);
        }
        entries.push(ExportEntry {
            path: name.clone(),
            bytes,
            fingerprint: format!("{h:016x}"),
        });
    }
    let manifest = ExportManifest {
        format: "altaudio.network-library-export",
        schema_version: 1,
        id: index.id,
        name: index.name,
        created: Utc::now(),
        files: entries,
    };
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|e| NetworkError::Unreadable(e.to_string()))?;
    zip.start_file("export-manifest.json", opts)
        .map_err(|e| NetworkError::Unreadable(e.to_string()))?;
    zip.write_all(text.as_bytes()).map_err(io(&tmp))?;
    let mut w = zip
        .finish()
        .map_err(|e| NetworkError::Unreadable(e.to_string()))?;
    w.flush().map_err(io(&tmp))?;
    drop(w);
    fs::rename(&tmp, dest).map_err(io(dest))?;
    Ok(Exported {
        files: files.len(),
        bytes: done,
    })
}

/// What an import did.
#[derive(Debug, Serialize)]
pub struct Imported {
    /// Files written to the folder.
    pub written: usize,
    /// Files left alone because the folder already had them.
    pub kept: usize,
}

#[derive(Deserialize)]
struct ImportEntry {
    path: String,
    bytes: u64,
    fingerprint: String,
}

#[derive(Deserialize)]
struct ImportManifest {
    format: String,
    id: Id,
    files: Vec<ImportEntry>,
}

/// A path from inside an export, or None when it is not a plain relative path
/// under `items/` or `collections/` (or the index file). Stops a crafted file
/// from writing outside the folder.
fn safe_entry(name: &str) -> Option<PathBuf> {
    if name == INDEX_FILE {
        return Some(PathBuf::from(name));
    }
    let parts: Vec<&str> = name.split('/').collect();
    let ok_root = matches!(parts.first(), Some(&ITEMS_DIR) | Some(&COLLECTIONS_DIR));
    if !ok_root
        || parts.len() < 2
        || parts
            .iter()
            .any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains('\\') || p.contains(':'))
    {
        return None;
    }
    Some(parts.iter().collect())
}

/// Restores an `.aaelib` export into `dest`. The folder may be empty (a new
/// copy of the library) or may already hold the same library (a merge). Files
/// the folder already has are never overwritten. Every file's size and
/// fingerprint are checked against the manifest as it is written; a mismatch
/// stops the import and removes the half-written file.
pub fn import(
    file: &Path,
    dest: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<Imported, NetworkError> {
    use std::io::{Read, Write};
    let reader = fs::File::open(file).map_err(io(file))?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(reader))
        .map_err(|_| NetworkError::Unreadable("This is not a Network Library export.".into()))?;
    let manifest: ImportManifest = {
        let mut m = zip.by_name("export-manifest.json").map_err(|_| {
            NetworkError::Unreadable(
                "This file has no export manifest, so it is not a Network Library export.".into(),
            )
        })?;
        let mut text = String::new();
        m.read_to_string(&mut text)
            .map_err(|e| NetworkError::Unreadable(e.to_string()))?;
        serde_json::from_str(&text).map_err(|e| NetworkError::Unreadable(e.to_string()))?
    };
    if manifest.format != "altaudio.network-library-export" {
        return Err(NetworkError::Unreadable(
            "This file is not a Network Library export.".into(),
        ));
    }
    if dest.join(INDEX_FILE).is_file() {
        let have: Index = read_json(&dest.join(INDEX_FILE)).map_err(NetworkError::Unreadable)?;
        if have.id != manifest.id {
            return Err(NetworkError::Unreadable(
                "That folder holds a different Network Library. Choose an empty folder, or the folder of the same library.".into(),
            ));
        }
    } else if dest.is_dir()
        && sorted_entries(dest)
            .iter()
            .any(|e| !is_stray(&e.file_name().to_string_lossy()))
    {
        return Err(NetworkError::Unreadable(
            "Choose an empty folder to restore into.".into(),
        ));
    }
    let total: u64 = manifest.files.iter().map(|f| f.bytes).sum();
    let mut done = 0u64;
    let mut out = Imported {
        written: 0,
        kept: 0,
    };
    let mut buf = vec![0u8; 256 * 1024];
    // Index last, so a folder with an index is always a complete one.
    let mut order: Vec<&ImportEntry> = manifest
        .files
        .iter()
        .filter(|f| f.path != INDEX_FILE)
        .collect();
    order.extend(manifest.files.iter().filter(|f| f.path == INDEX_FILE));
    for entry in order {
        let rel = safe_entry(&entry.path).ok_or_else(|| {
            NetworkError::Unreadable(format!(
                "The export holds an unsafe path ({}), so nothing was restored.",
                entry.path
            ))
        })?;
        let target = dest.join(&rel);
        if target.exists() {
            out.kept += 1;
            done += entry.bytes;
            progress(done, total);
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(io(parent))?;
        }
        let tmp = target.with_extension("part");
        let mut src = zip.by_name(&entry.path).map_err(|_| {
            NetworkError::Unreadable(format!("{} is missing from the export.", entry.path))
        })?;
        let mut w = fs::File::create(&tmp).map_err(io(&tmp))?;
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut bytes = 0u64;
        loop {
            let n = src.read(&mut buf).map_err(io(&tmp))?;
            if n == 0 {
                break;
            }
            for b in &buf[..n] {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            w.write_all(&buf[..n]).map_err(io(&tmp))?;
            bytes += n as u64;
            done += n as u64;
            progress(done, total);
        }
        drop(w);
        if bytes != entry.bytes || format!("{h:016x}") != entry.fingerprint {
            let _ = fs::remove_file(&tmp);
            return Err(NetworkError::Unreadable(format!(
                "{} did not match the export's checksum, so the import stopped. Nothing was overwritten.",
                entry.path
            )));
        }
        fs::rename(&tmp, &target).map_err(io(&target))?;
        out.written += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn placeholder_attribute_bits() {
        assert!(super::attrs_are_placeholder(0x0040_0000));
        assert!(super::attrs_are_placeholder(0x0000_1000 | 0x20));
        assert!(super::attrs_are_placeholder(0x0004_0000));
        assert!(!super::attrs_are_placeholder(0x20));
        assert!(!super::attrs_are_placeholder(0));
    }

    #[test]
    fn normal_file_is_not_a_placeholder() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.wav");
        std::fs::write(&f, b"x").unwrap();
        assert!(!super::is_placeholder(&f));
        assert!(!super::is_placeholder(&dir.path().join("missing.wav")));
    }

    use super::*;

    #[test]
    fn a_download_reads_each_file_and_names_what_did_not_come() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "Net").unwrap();
        add_item(dir.path(), "Bumper", 1);
        add_item(dir.path(), "Promo", 1);
        let all = scan(dir.path()).unwrap().library.items;
        fs::remove_file(dir.path().join(&all[1].file)).unwrap();
        let mut told = Vec::new();
        let list: Vec<&LibraryItem> = all.iter().collect();
        let (got, failed) = fetch(dir.path(), &list, &mut |a, b| told.push((a, b))).unwrap();
        assert_eq!((got, failed.as_slice()), (1, &["Promo".to_string()][..]));
        assert_eq!(told, [(0, 2), (1, 2), (2, 2)]);
        assert!(downloaded_words(got, &failed)
            .contains("1 file could not be fetched, the first is Promo"));
        // Nothing here is waiting in the cloud.
        let (got, failed) = download(dir.path(), |_, _| {}).unwrap();
        assert_eq!((got, failed.len()), (0, 0));
        assert!(downloaded_words(0, &[]).starts_with("Every"));
    }

    fn add_item(dir: &Path, name: &str, version: u32) -> Id {
        let id = new_id();
        let folder = dir.join(ITEMS_DIR).join(id.to_string());
        fs::create_dir_all(&folder).unwrap();
        let file = format!("v{version}.wav");
        fs::write(folder.join(&file), b"RIFF").unwrap();
        let item = ItemFile {
            schema_version: 1,
            id,
            name: name.into(),
            kind: LibraryItemKind::Audio,
            version,
            file,
            hash: "00".into(),
            sample_rate: 48_000,
            channels: 2,
            length: 96_000,
            tags: vec!["bumper".into()],
            notes: String::new(),
            color: None,
            added: Utc::now(),
            width: 0,
            height: 0,
        };
        write_json(&folder.join(ITEM_FILE), &item).unwrap();
        id
    }

    #[test]
    fn a_new_folder_is_an_empty_network_library() {
        let dir = tempfile::tempdir().unwrap();
        let lib = create(dir.path(), "  GCRN Shared  ").unwrap();
        assert_eq!(lib.scope, LibraryScope::Network);
        assert_eq!(lib.name, "GCRN Shared");
        let scan = scan(dir.path()).unwrap();
        assert!(scan.library.items.is_empty() && scan.problems.is_empty());
        assert_eq!(scan.library.id, lib.id);
        assert!(matches!(
            create(dir.path(), "again"),
            Err(NetworkError::AlreadyOne)
        ));
    }

    #[test]
    fn a_plain_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            scan(dir.path()),
            Err(NetworkError::NotANetworkLibrary)
        ));
    }

    #[test]
    fn items_come_back_as_a_library_with_paths_the_store_can_find() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "Shared").unwrap();
        let b = add_item(dir.path(), "bumper b", 2);
        let a = add_item(dir.path(), "Bumper A", 1);
        let scan = scan(dir.path()).unwrap();
        let names: Vec<_> = scan.library.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            ["bumper b", "Bumper A"]
                .iter()
                .rev()
                .cloned()
                .collect::<Vec<_>>()
        );
        let item = scan.library.items.iter().find(|i| i.id == b).unwrap();
        assert_eq!(
            item.file,
            PathBuf::from("items").join(b.to_string()).join("v2.wav")
        );
        assert!(super::super::store::item_path(dir.path(), item).is_file());
        assert!(scan.library.items.iter().any(|i| i.id == a));
        let origin = item.origin.as_ref().unwrap();
        assert_eq!((origin.version, origin.item), (2, b));
        assert_eq!(origin.library, scan.library.id);
        assert!(scan.problems.is_empty());
    }

    #[test]
    fn a_bad_item_is_reported_and_the_rest_still_load() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "Shared").unwrap();
        add_item(dir.path(), "Good", 1);
        // Half-written item.json.
        let broken = new_id();
        let bf = dir.path().join(ITEMS_DIR).join(broken.to_string());
        fs::create_dir_all(&bf).unwrap();
        fs::write(bf.join(ITEM_FILE), b"{ \"schema_ver").unwrap();
        // An item whose audio has not been downloaded.
        let missing = add_item(dir.path(), "Not here yet", 1);
        fs::remove_file(
            dir.path()
                .join(ITEMS_DIR)
                .join(missing.to_string())
                .join("v1.wav"),
        )
        .unwrap();
        // A folder whose name does not match its item.
        let other = add_item(dir.path(), "Renamed", 1);
        fs::rename(
            dir.path().join(ITEMS_DIR).join(other.to_string()),
            dir.path().join(ITEMS_DIR).join("renamed-by-hand"),
        )
        .unwrap();

        let scan = scan(dir.path()).unwrap();
        assert_eq!(scan.library.items.len(), 1);
        assert_eq!(scan.library.items[0].name, "Good");
        assert_eq!(scan.problems.len(), 3, "{:?}", scan.problems);
        assert!(scan
            .problems
            .iter()
            .any(|p| p.message.contains("not on this computer yet")));
    }

    #[test]
    fn sync_leftovers_are_ignored_and_mentioned() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "Shared").unwrap();
        let id = add_item(dir.path(), "Good", 1);
        let folder = dir.path().join(ITEMS_DIR).join(id.to_string());
        fs::write(folder.join("item (conflicted copy 2026-12-15).json"), b"{}").unwrap();
        fs::write(folder.join("v2.wav.part"), b"RI").unwrap();
        // A conflicted copy of a whole item folder, and a hidden sync file.
        fs::create_dir_all(dir.path().join(ITEMS_DIR).join("abc (conflicted copy)")).unwrap();
        fs::write(dir.path().join(ITEMS_DIR).join(".DS_Store"), b"").unwrap();
        let scan = scan(dir.path()).unwrap();
        assert_eq!(scan.library.items.len(), 1);
        assert_eq!(scan.problems.len(), 1, "{:?}", scan.problems);
        assert!(scan.problems[0].message.contains("sync program"));
    }

    #[test]
    fn collections_keep_only_items_that_exist() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "Shared").unwrap();
        let a = add_item(dir.path(), "A", 1);
        let gone = new_id();
        let c = CollectionFile {
            schema_version: 1,
            id: new_id(),
            name: "Standard bumpers".into(),
            items: vec![a, gone],
            color: None,
        };
        write_json(
            &dir.path()
                .join(COLLECTIONS_DIR)
                .join(format!("{}.json", c.id)),
            &c,
        )
        .unwrap();
        fs::write(dir.path().join(COLLECTIONS_DIR).join("bad.json"), b"nope").unwrap();
        let scan = scan(dir.path()).unwrap();
        assert_eq!(scan.library.collections.len(), 1);
        assert_eq!(scan.library.collections[0].items, vec![a]);
        assert_eq!(scan.problems.len(), 1);
    }

    #[test]
    fn added_items_show_up_in_a_scan_and_the_same_audio_is_not_added_twice() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "Shared").unwrap();
        let src_dir = tempfile::tempdir().unwrap();
        let a = src_dir.path().join("a.wav");
        let b = src_dir.path().join("b.wav");
        fs::write(&a, b"RIFF one").unwrap();
        fs::write(&b, b"RIFF two").unwrap();
        let item = |name: &str| LibraryItem {
            id: new_id(),
            name: name.into(),
            kind: LibraryItemKind::Audio,
            file: PathBuf::from("x.wav"),
            copied: true,
            original_path: None,
            sample_rate: 48_000,
            channels: 2,
            length: 10,
            tags: vec!["promo".into()],
            notes: String::new(),
            color: None,
            added: Utc::now(),
            width: 0,
            height: 0,
            origin: None,
        };
        let first = add_items(
            dir.path(),
            &[(a.clone(), item("Promo A")), (b.clone(), item("Promo B"))],
        )
        .unwrap();
        assert_eq!(first.items.len(), 2);
        assert!(super::super::store::item_path(dir.path(), &first.items[0]).is_file());
        let again = add_items(dir.path(), &[(a, item("Promo A copy"))]).unwrap();
        assert!(again.items.is_empty());
        assert_eq!(again.skipped.len(), 1);
        let scanned = scan(dir.path()).unwrap();
        assert_eq!(scanned.library.items.len(), 2);
        assert!(scanned.problems.is_empty());
        assert_eq!(scanned.library.items[0].tags, ["promo"]);
    }

    #[test]
    fn export_writes_every_file_and_a_manifest_and_leaves_the_folder_alone() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "Shared").unwrap();
        add_item(dir.path(), "Bumper", 1);
        let id = add_item(dir.path(), "Promo", 2);
        // a second version beside the newest, and a sync leftover that must not travel
        let folder = dir.path().join(ITEMS_DIR).join(id.to_string());
        fs::write(folder.join("v1.wav"), b"RIFF old").unwrap();
        fs::write(folder.join("v2 (conflicted copy).wav"), b"x").unwrap();
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("Shared Network Library.zip");
        let mut last = (0, 0);
        let r = export(dir.path(), &dest, |d, t| last = (d, t)).unwrap();
        assert_eq!(last.0, last.1);
        // index + 2 item.json + 3 audio files
        assert_eq!(r.files, 6);
        let mut zip = zip::ZipArchive::new(fs::File::open(&dest).unwrap()).unwrap();
        let names: Vec<String> = (0..zip.len())
            .map(|i| {
                zip.by_index(i)
                    .unwrap()
                    .name_raw()
                    .iter()
                    .map(|b| *b as char)
                    .collect::<String>()
            })
            .collect();
        assert!(names.iter().any(|n| n == "export-manifest.json"));
        assert!(names.iter().any(|n| n.ends_with("/v1.wav")));
        assert!(!names.iter().any(|n| n.contains("conflicted")));
        assert!(!out.path().join("Shared Network Library.zip.part").exists());
        assert_eq!(scan(dir.path()).unwrap().library.items.len(), 2);
    }

    #[test]
    fn an_export_restores_into_an_empty_folder_and_a_merge_overwrites_nothing() {
        let src = tempfile::tempdir().unwrap();
        create(src.path(), "Shared").unwrap();
        add_item(src.path(), "Bumper", 1);
        let zip_dir = tempfile::tempdir().unwrap();
        let file = zip_dir.path().join("Shared.aaelib");
        export(src.path(), &file, |_, _| {}).unwrap();

        let dest = tempfile::tempdir().unwrap();
        let r = import(&file, dest.path(), |_, _| {}).unwrap();
        assert_eq!((r.written, r.kept), (3, 0));
        let a = scan(src.path()).unwrap().library;
        let b = scan(dest.path()).unwrap().library;
        assert_eq!(a.id, b.id);
        assert_eq!(b.items.len(), 1);
        assert!(super::super::store::item_path(dest.path(), &b.items[0]).is_file());

        // Merge into the same library: everything is already there.
        let again = import(&file, dest.path(), |_, _| {}).unwrap();
        assert_eq!((again.written, again.kept), (0, 3));

        // A different library, or a folder with other things in it, is refused.
        let other = tempfile::tempdir().unwrap();
        create(other.path(), "Other").unwrap();
        assert!(import(&file, other.path(), |_, _| {}).is_err());
        let busy = tempfile::tempdir().unwrap();
        fs::write(busy.path().join("notes.txt"), b"x").unwrap();
        assert!(import(&file, busy.path(), |_, _| {}).is_err());
    }

    #[test]
    fn unsafe_paths_in_an_export_are_refused() {
        assert!(safe_entry("items/abc/v1.wav").is_some());
        assert!(safe_entry("network-library.json").is_some());
        for bad in [
            "../x",
            "items/../../x",
            "/etc/passwd",
            "items//x",
            "other/x.wav",
            "items/a\\b",
            "C:/x",
        ] {
            assert!(safe_entry(bad).is_none(), "{bad}");
        }
    }
}
