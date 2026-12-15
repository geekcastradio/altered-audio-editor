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

use super::{Collection, Library, LibraryItem, LibraryItemKind, LibraryScope};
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
        });
    }
    scan.library
        .items
        .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
