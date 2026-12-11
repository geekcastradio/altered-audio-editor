// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Settings > Media and Cache: where the app keeps its working files
//! and how much room they take. Only the waveform drawings are cleared
//! from here: they are rebuilt on demand. Edit results, untitled files
//! and recordings stay, since an open file or session may still use them.

use std::path::{Path, PathBuf};

use crate::app_core::AppCore;
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager, State};

use super::session::{OpenSession, ParkedSessions};
use super::wave::{OpenWave, ParkedWaves};
use crate::session::model::Session;

#[derive(Debug, Clone, Serialize)]
pub struct CacheFolder {
    pub name: String,
    pub bytes: u64,
    /// Safe to clear from Settings.
    pub clearable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheInfo {
    pub path: PathBuf,
    pub folders: Vec<CacheFolder>,
}

fn size(p: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(p) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Folders the app writes, with what each one holds.
const FOLDERS: [(&str, bool); 5] = [
    ("peaks", true),
    ("spectral", false),
    ("wave-fx", false),
    ("untitled", false),
    ("recordings", false),
];

/// File in the app config folder that holds a folder the user picked.
use crate::app_core::CACHE_FOLDER_SETTING as FOLDER_SETTING;

/// Where working files go (see [`crate::app_core::AppCore::cache_root`]).
pub fn cache_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.state::<crate::app_core::AppCore>().cache_root()
}

/// Uses `path` for working files from now on (None goes back to the
/// default). Files already made stay where they are; drawings are rebuilt.
#[tauri::command]
pub fn cache_set_folder(app: State<'_, AppCore>, path: Option<String>) -> Result<(), String> {
    let cfg = app.config_dir()?;
    std::fs::create_dir_all(&cfg).map_err(|e| e.to_string())?;
    let file = cfg.join(FOLDER_SETTING);
    match path.filter(|p| !p.trim().is_empty()) {
        Some(p) => {
            let dir = PathBuf::from(&p);
            std::fs::create_dir_all(&dir).map_err(|e| format!("Can't use that folder: {e}"))?;
            let probe = dir.join(".write-test");
            std::fs::write(&probe, b"x").map_err(|e| format!("That folder isn't writable: {e}"))?;
            let _ = std::fs::remove_file(probe);
            std::fs::write(file, p).map_err(|e| e.to_string())
        }
        None => match std::fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        },
    }
}

#[tauri::command]
pub async fn cache_info(app: State<'_, AppCore>) -> Result<CacheInfo, String> {
    let dir = app.cache_root()?;
    spawn_blocking(move || CacheInfo {
        folders: FOLDERS
            .iter()
            .map(|(n, c)| CacheFolder {
                name: (*n).to_string(),
                bytes: size(&dir.join(n)),
                clearable: *c,
            })
            .collect(),
        path: dir,
    })
    .await
    .map_err(|e| e.to_string())
}

/// Deletes the waveform drawings. Returns the bytes freed.
#[tauri::command]
pub async fn cache_clear_peaks(app: State<'_, AppCore>) -> Result<u64, String> {
    let dir = app.cache_root()?.join("peaks");
    spawn_blocking(move || {
        let freed = size(&dir);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        }
        Ok(freed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Result folders whose files a session can point at. Untitled files and recordings are
/// never touched here: they can be work that was not saved anywhere else.
const RESULT_FOLDERS: [&str; 2] = ["spectral", "wave-fx"];

/// Files younger than this stay, so a result made a moment ago is never taken.
const KEEP_NEWER_THAN_SECS: u64 = 24 * 60 * 60;

fn key(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn add_session_files(
    keep: &mut std::collections::HashSet<PathBuf>,
    s: &Session,
    base: Option<&Path>,
) {
    for m in &s.media {
        keep.insert(key(&m.path));
        if let (Some(rel), Some(b)) = (&m.relative_path, base) {
            keep.insert(key(&b.join(rel)));
        }
    }
}

/// The files a saved session file lists, read from its JSON without loading it as a session.
fn saved_session_files(path: &Path, keep: &mut std::collections::HashSet<PathBuf>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    let base = path.parent();
    for m in v
        .get("media")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
    {
        if let Some(p) = m.get("path").and_then(|p| p.as_str()) {
            keep.insert(key(Path::new(p)));
        }
        if let (Some(r), Some(b)) = (m.get("relative_path").and_then(|p| p.as_str()), base) {
            keep.insert(key(&b.join(r)));
        }
    }
}

/// Deletes files in `dir` that are not in `keep` and are older than `min_age`. Returns the
/// bytes freed.
fn clear_unused_in(
    dir: &Path,
    keep: &std::collections::HashSet<PathBuf>,
    min_age: std::time::Duration,
) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut freed = 0;
    for e in entries.flatten() {
        let p = e.path();
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            freed += clear_unused_in(&p, keep, min_age);
            let _ = std::fs::remove_dir(&p);
            continue;
        }
        let old = meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|a| a >= min_age);
        if old && !keep.contains(&key(&p)) && std::fs::remove_file(&p).is_ok() {
            freed += meta.len();
        }
    }
    freed
}

/// Deletes Spectrum and Voice Chain results that no open session, open or set-aside Waveform
/// file, or recent saved session uses, and that are over a day old. Returns the bytes freed.
#[tauri::command]
pub async fn cache_clear_unused(
    app: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    parked_sessions: State<'_, ParkedSessions>,
    wave: State<'_, OpenWave>,
    parked_waves: State<'_, ParkedWaves>,
    recent: Vec<String>,
) -> Result<u64, String> {
    let root = app.cache_root()?;
    let mut keep = std::collections::HashSet::new();
    {
        let o = open.0.lock().map_err(|e| e.to_string())?;
        add_session_files(
            &mut keep,
            &o.session,
            o.path.as_deref().and_then(|p| p.parent()),
        );
    }
    for o in parked_sessions.0.lock().map_err(|e| e.to_string())?.iter() {
        add_session_files(
            &mut keep,
            &o.session,
            o.path.as_deref().and_then(|p| p.parent()),
        );
    }
    if let Some(w) = wave.0.lock().map_err(|e| e.to_string())?.as_ref() {
        keep.insert(key(&w.path));
        add_session_files(&mut keep, &w.session, None);
    }
    for w in parked_waves.0.lock().map_err(|e| e.to_string())?.iter() {
        keep.insert(key(&w.path));
        add_session_files(&mut keep, &w.session, None);
    }
    spawn_blocking(move || {
        for r in recent.iter().map(PathBuf::from).filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("altaudio"))
        }) {
            saved_session_files(&r, &mut keep);
        }
        let age = std::time::Duration::from_secs(KEEP_NEWER_THAN_SECS);
        RESULT_FOLDERS
            .iter()
            .map(|f| clear_unused_in(&root.join(f), &keep, age))
            .sum()
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_add_up_through_folders() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("a/b")).unwrap();
        std::fs::write(d.path().join("a/x"), [0u8; 10]).unwrap();
        std::fs::write(d.path().join("a/b/y"), [0u8; 5]).unwrap();
        assert_eq!(size(&d.path().join("a")), 15);
        assert_eq!(size(&d.path().join("missing")), 0);
    }

    #[test]
    fn unused_files_go_and_used_or_new_ones_stay() {
        let d = tempfile::tempdir().unwrap();
        let used = d.path().join("used.wav");
        let spare = d.path().join("spare.wav");
        std::fs::write(&used, [0u8; 8]).unwrap();
        std::fs::write(&spare, [0u8; 8]).unwrap();
        let mut keep = std::collections::HashSet::new();
        keep.insert(key(&used));
        // Nothing is old enough yet: everything stays.
        assert_eq!(
            clear_unused_in(d.path(), &keep, std::time::Duration::from_secs(3600)),
            0
        );
        assert!(spare.exists());
        // With no age limit, only the file nobody uses is taken.
        assert_eq!(
            clear_unused_in(d.path(), &keep, std::time::Duration::ZERO),
            8
        );
        assert!(used.exists() && !spare.exists());
    }

    #[test]
    fn a_saved_session_keeps_the_files_it_lists() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("edit.wav");
        std::fs::write(&f, [0u8; 4]).unwrap();
        let s = d.path().join("a.altaudio");
        std::fs::write(
            &s,
            format!(
                r#"{{"media":[{{"path":{:?},"relative_path":null}}]}}"#,
                f.to_string_lossy()
            ),
        )
        .unwrap();
        let mut keep = std::collections::HashSet::new();
        saved_session_files(&s, &mut keep);
        assert!(keep.contains(&key(&f)));
    }
}
