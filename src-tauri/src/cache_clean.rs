// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clearing the cache of results nothing uses. Plain functions, shared by both interfaces.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::session::model::Session;

/// Result folders whose files a session can point at. Untitled files and recordings are
/// never touched here: they can be work that was not saved anywhere else.
pub const RESULT_FOLDERS: [&str; 3] = ["spectral", "wave-fx", "streams"];

/// Files younger than this stay, so a result made a moment ago is never taken.
pub const KEEP_NEWER_THAN_SECS: u64 = 24 * 60 * 60;

pub fn key(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

pub fn add_session_files(keep: &mut HashSet<PathBuf>, s: &Session, base: Option<&Path>) {
    for m in &s.media {
        keep.insert(key(&m.path));
        if let (Some(rel), Some(b)) = (&m.relative_path, base) {
            keep.insert(key(&b.join(rel)));
        }
    }
}

/// The files a saved session file lists, read from its JSON without loading it as a session.
pub fn saved_session_files(path: &Path, keep: &mut HashSet<PathBuf>) {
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
pub fn clear_unused_in(dir: &Path, keep: &HashSet<PathBuf>, min_age: std::time::Duration) -> u64 {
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

/// Deletes the WAVs in `dir` that have a FLAC of the same name beside them, that no
/// session in `keep` uses, and that are older than `min_age`. Returns the bytes freed.
pub fn clear_replaced_in(dir: &Path, keep: &HashSet<PathBuf>, min_age: std::time::Duration) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut freed = 0;
    for e in entries.flatten() {
        let p = e.path();
        let Ok(meta) = e.metadata() else { continue };
        let is_wav = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav"));
        if meta.is_dir() {
            freed += clear_replaced_in(&p, keep, min_age);
            continue;
        }
        let old = meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|a| a >= min_age);
        let flac = p.with_extension("flac");
        let has_flac = std::fs::metadata(&flac).is_ok_and(|m| m.len() > 0);
        if is_wav && old && has_flac && !keep.contains(&key(&p)) && std::fs::remove_file(&p).is_ok()
        {
            freed += meta.len();
        }
    }
    freed
}

/// Clears results that nothing in `keep`, and no recent saved session, uses. `fresh` drops the
/// day's grace (when the app closes, and Edit > Clear Cache). Returns the bytes freed.
pub fn clear_results(
    root: &Path,
    keep: &mut HashSet<PathBuf>,
    recent: &[String],
    fresh: bool,
) -> u64 {
    for r in recent.iter().map(PathBuf::from).filter(|p| {
        p.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("altaudio"))
    }) {
        saved_session_files(&r, keep);
    }
    // On close, nothing is about to be used again, so the day's grace is dropped (a few
    // seconds stay, for a file still being written). Recent sessions still keep their files.
    let age = Duration::from_secs(if fresh { 5 } else { KEEP_NEWER_THAN_SECS });
    let results: u64 = RESULT_FOLDERS
        .iter()
        .map(|f| clear_unused_in(&root.join(f), keep, age))
        .sum();
    // Working WAVs that were saved again as FLAC.
    let replaced: u64 = ["untitled", "recordings"]
        .iter()
        .map(|f| clear_replaced_in(&root.join(f), keep, age))
        .sum();
    results + replaced
}
