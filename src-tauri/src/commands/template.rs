// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Session templates: a saved session (tracks, levels, clips such as a
//! show's intro and outro, markers, libraries) that new sessions start
//! from. Stored as `.altemplate` files in the app's config folder.

use std::path::PathBuf;

use tauri::async_runtime::spawn_blocking;
use tauri::State;

use crate::app_core::AppCore;

use super::session::OpenSession;

pub use crate::session_start::{list_in, save_in, session_from, TemplateEntry, TEMPLATE_EXTENSION};

#[tauri::command]
pub async fn template_list(core: State<'_, AppCore>) -> Result<Vec<TemplateEntry>, String> {
    let dir = core.templates_dir()?;
    spawn_blocking(move || {
        super::template_starters::seed_in(&dir);
        list_in(&dir)
    })
    .await
    .map_err(|e| e.to_string())
}

/// File > Save as Session Template: the open session as a template.
#[tauri::command]
pub async fn template_save(
    core: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    name: String,
    description: Option<String>,
) -> Result<TemplateEntry, String> {
    if name.trim().is_empty() {
        return Err("Give the template a name.".into());
    }
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let dir = core.templates_dir()?;
    spawn_blocking(move || save_in(&dir, &name, description.as_deref().unwrap_or(""), &session))
        .await
        .map_err(|e| e.to_string())?
}

/// Deletes a template. Only files in the templates folder.
#[tauri::command]
pub async fn template_delete(core: State<'_, AppCore>, path: PathBuf) -> Result<(), String> {
    let dir = core.templates_dir()?;
    if path.parent() != Some(dir.as_path())
        || path.extension().is_none_or(|x| x != TEMPLATE_EXTENSION)
    {
        return Err("That is not a saved template.".into());
    }
    spawn_blocking(move || std::fs::remove_file(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Template;
    use crate::session::document;
    use crate::session::model::Session;
    use crate::session::model::{ChannelLayout, Track};

    #[test]
    fn save_list_and_start_a_session_from_a_template() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new("Show", 44_100);
        s.tracks.push(Track::new("Host", ChannelLayout::Mono));
        s.tracks.push(Track::new("Guest", ChannelLayout::Mono));
        s.view.playhead = 9_999;
        let e = save_in(dir.path(), "Weekly Show", "Two mics", &s).unwrap();
        assert_eq!(e.tracks, 2);
        let again = save_in(dir.path(), "Weekly Show", "", &s).unwrap();
        assert_ne!(e.path, again.path, "never overwrites");

        let list = list_in(dir.path());
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Weekly Show");
        assert_eq!(list[0].sample_rate, 44_100);

        let fresh = session_from(&e.path, "Episode 12").unwrap();
        assert_eq!(fresh.name, "Episode 12");
        assert_ne!(fresh.id, s.id);
        assert_eq!(fresh.tracks.len(), 2);
        assert_eq!(fresh.view.playhead, 0);
        assert!(fresh.template_id.is_some());
    }
}
