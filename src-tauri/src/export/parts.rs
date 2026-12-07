// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A short list of export temporary files (`.part`) that are open right now.
//! If the app dies mid export, the next launch removes what the list still names.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static FILE: OnceLock<PathBuf> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());

/// Sets where the list is kept. Call once at launch, before `sweep`.
pub fn set_folder(config: &Path) {
    let _ = FILE.set(config.join("export-parts.txt"));
}

fn read_all(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .map(|t| {
            t.lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn write_all(file: &Path, lines: &[String]) {
    if lines.is_empty() {
        let _ = std::fs::remove_file(file);
    } else {
        let _ = std::fs::write(file, lines.join("\n"));
    }
}

/// Notes a temporary file that is about to be written.
pub fn note(temp: &Path) {
    let Some(file) = FILE.get() else { return };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut lines = read_all(file);
    lines.push(temp.to_string_lossy().into_owned());
    write_all(file, &lines);
}

/// Drops a temporary file from the list once it is moved into place or removed.
pub fn forget(temp: &Path) {
    let Some(file) = FILE.get() else { return };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let key = temp.to_string_lossy();
    let mut lines = read_all(file);
    lines.retain(|l| l.as_str() != key);
    write_all(file, &lines);
}

/// Removes the files the list still names, then clears the list. Returns how many were removed.
/// Only names ending in `.part` are ever touched.
pub fn sweep_list(file: &Path) -> usize {
    let mut n = 0;
    for l in read_all(file) {
        let p = Path::new(&l);
        if p.extension().is_some_and(|e| e == "part") && std::fs::remove_file(p).is_ok() {
            n += 1;
        }
    }
    let _ = std::fs::remove_file(file);
    n
}

/// Launch cleanup.
pub fn sweep() -> usize {
    match FILE.get() {
        Some(f) => sweep_list(f),
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_removes_listed_part_files_only() {
        let d = std::env::temp_dir().join(format!("aa-parts-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a.mp3.part"), d.join("keep.mp3"));
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"y").unwrap();
        let list = d.join("list.txt");
        std::fs::write(&list, format!("{}\n{}\n", a.display(), b.display())).unwrap();
        assert_eq!(sweep_list(&list), 1);
        assert!(!a.exists() && b.exists() && !list.exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
