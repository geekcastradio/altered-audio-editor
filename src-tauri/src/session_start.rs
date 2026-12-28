// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What a session starts from: an empty one, or a template (a saved session kept as an
//! `.altemplate` file in the app's config folder). Both interfaces use this.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::export::mixdown::unique_path;
use crate::library::Template;
use crate::session::document;
use crate::session::model::{new_id, Session};

/// Empty tracks a new session starts with, so files can go straight onto a track.
pub const NEW_SESSION_TRACKS: usize = 6;

/// A new, empty session with `NEW_SESSION_TRACKS` stereo tracks named Track 1, Track 2, and so on.
pub fn fresh_session(name: String, sample_rate: u32) -> Session {
    use crate::session::model::{ChannelLayout, Track};
    let mut s = Session::new(name, sample_rate);
    // New sessions pan with the constant power law; older files keep the balance law they were mixed with.
    s.pan_law = crate::session::model::PanLaw::ConstantPower;
    for i in 1..=NEW_SESSION_TRACKS {
        let mut t = Track::new(format!("Track {i}"), ChannelLayout::Stereo);
        // New sessions keep their tracks in step when a gap is closed; older files are left as they were.
        t.sync_lock = true;
        s.tracks.push(t);
    }
    s
}

pub const TEMPLATE_EXTENSION: &str = "altemplate";

#[derive(Debug, Clone, Serialize)]
pub struct TemplateEntry {
    pub path: PathBuf,
    pub name: String,
    pub description: String,
    pub tracks: usize,
    pub clips: usize,
    pub sample_rate: u32,
}

fn entry(path: &Path, t: &Template) -> TemplateEntry {
    TemplateEntry {
        path: path.to_path_buf(),
        name: t.name.clone(),
        description: t.description.clone(),
        tracks: t.session.tracks.len(),
        clips: t.session.tracks.iter().map(|t| t.clips.len()).sum(),
        sample_rate: t.session.sample_rate,
    }
}

/// Every template in `dir`, sorted by name. Unreadable files are skipped.
pub fn list_in(dir: &Path) -> Vec<TemplateEntry> {
    let mut out: Vec<TemplateEntry> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == TEMPLATE_EXTENSION))
        .filter_map(|p| document::load::<Template>(&p).ok().map(|t| entry(&p, &t)))
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

/// Saves `session` as a template named `name` in `dir`.
pub fn save_in(
    dir: &Path,
    name: &str,
    description: &str,
    session: &Session,
) -> Result<TemplateEntry, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut s = session.clone();
    // A template starts at the beginning with nothing selected.
    s.view.playhead = 0;
    s.view.scroll = 0;
    s.view.selection = None;
    s.template_id = None;
    let mut t = Template::from_session(name.trim(), s);
    t.description = description.trim().to_string();
    let path = unique_path(dir, name.trim(), TEMPLATE_EXTENSION);
    document::save(&t, &path).map_err(|e| e.to_string())?;
    Ok(entry(&path, &t))
}

/// A new session from the template at `path`: its own id, the given
/// name, and a note of which template it came from.
pub fn session_from(path: &Path, name: &str) -> Result<Session, String> {
    let t: Template =
        document::load(path).map_err(|e| format!("Could not read the template: {e}"))?;
    let mut s = t.session;
    s.id = new_id();
    s.name = name.to_string();
    s.template_id = Some(t.id);
    let now = chrono::Utc::now();
    s.created = now;
    s.modified = now;
    crate::session::late_starts::settle(&mut s);
    Ok(s)
}
