// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Session files that were read. Reading one looks for each of its audio files on disk, which takes
//! long on a slow or missing drive, so that is done once for what a file says, on the thread that
//! opens it, and not each time the window needs the session.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::session::file::{self, Opened};

/// How many are kept: the session in front and those behind it.
const KEPT: usize = 6;

struct Kept {
    path: PathBuf,
    text: String,
    opened: Arc<Opened>,
}

static ALL: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

/// The session in the file at `path`, as it was read when the file last said what it says now.
pub fn open(path: &Path) -> Result<Arc<Opened>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Ok(all) = ALL.lock() {
        if let Some(k) = all.iter().find(|k| k.path == path && k.text == text) {
            return Ok(k.opened.clone());
        }
    }
    read(path, text)
}

/// The same, with its audio files looked for again.
pub fn fresh(path: &Path) -> Result<Arc<Opened>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    read(path, text)
}

fn read(path: &Path, text: String) -> Result<Arc<Opened>, String> {
    let opened = Arc::new(file::open(path).map_err(|e| e.to_string())?);
    if let Ok(mut all) = ALL.lock() {
        all.retain(|k| k.path != path);
        all.insert(
            0,
            Kept {
                path: path.to_path_buf(),
                text,
                opened: opened.clone(),
            },
        );
        all.truncate(KEPT);
    }
    Ok(opened)
}
