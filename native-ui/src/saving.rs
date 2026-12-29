// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What a save knows of the file it writes over, and what it says when it is done. The saving is
//! in `session_save.rs`.

/// A session that was written.
#[derive(Debug)]
pub struct Saved {
    /// What the app's own checks find in it (nothing when it is sound).
    pub problems: Vec<String>,
    /// The copy of the opened session later saves start from, when the opened file itself was
    /// written over.
    pub opened: Option<std::path::PathBuf>,
    /// The file was not as this window last knew it, so that version was put with the backups.
    pub had_changed: bool,
}

/// What is known about the file a save writes over.
#[derive(Clone, Copy, Debug, Default)]
pub struct Over {
    /// How many older copies to keep (Settings). 0 keeps none but the first.
    pub keep: usize,
    /// The mark of the file's text as this window read or wrote it last.
    pub known: Option<u64>,
}

/// Tells one text from another.
pub fn mark(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}
