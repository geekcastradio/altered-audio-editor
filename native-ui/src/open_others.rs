// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Opening sessions and projects other programs made: the app's own readers for each kind, and
//! what to tell the person came across. The result opens as a new session that is not saved yet.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::open_rules as say;
use crate::session::model::Session;

/// Every kind that is read, with the name its files go by in the system's window.
pub const KINDS: [(&str, &[&str]); 9] = [
    ("Multitrack session (.sesx)", &["sesx"]),
    ("Older multitrack session (.ses)", &["ses"]),
    ("Session (.ptx)", &["ptx"]),
    ("Project (.rpp)", &["rpp"]),
    ("Project (.aup3, .aup4)", &["aup3", "aup4"]),
    ("OpenTimelineIO (.otio)", &["otio"]),
    (
        "Final Cut Pro 7 / Premiere XML (.xml, .fcpxml)",
        &["xml", "fcpxml"],
    ),
    ("DAWproject (.dawproject)", &["dawproject"]),
    ("AAF (.aaf)", &["aaf"]),
];

fn kind(path: &Path) -> String {
    path.extension()
        .map_or_else(String::new, |e| e.to_string_lossy().to_ascii_lowercase())
}

/// Whether the file is a session or project of another program.
pub fn is_project(path: &Path) -> bool {
    let k = kind(path);
    KINDS.iter().any(|(_, all)| all.contains(&k.as_str()))
}

fn report(r: impl Serialize) -> serde_json::Value {
    serde_json::to_value(r).unwrap_or_default()
}

/// Reads such a file: the session it makes, and what came across in words.
pub fn import(path: &Path) -> Result<(Session, String), String> {
    let no = |e: &dyn std::fmt::Display| e.to_string();
    Ok(match kind(path).as_str() {
        "sesx" | "ses" => {
            let i = crate::sesx::import(path).map_err(|e| no(&e))?;
            (i.session, say::sesx_summary(&report(i.report)))
        }
        "ptx" => {
            let i = crate::ptx_import::import(path).map_err(|e| no(&e))?;
            (i.session, say::rpp_summary(&report(i.report)))
        }
        "rpp" => {
            let i = crate::rpp_import::import(path).map_err(|e| no(&e))?;
            (i.session, say::rpp_summary(&report(i.report)))
        }
        "aup3" | "aup4" => {
            let i = crate::aup_import::import(path).map_err(|e| no(&e))?;
            (i.session, say::aup_summary(&report(i.report)))
        }
        k => {
            let i = match k {
                "aaf" => crate::aaf_import::import(path),
                "dawproject" => crate::dawproject_import::import(path),
                "fcpxml" => crate::fcpxml_import::import(path),
                "xml" => crate::xmeml_import::import(path),
                _ => crate::otio_import::import(path),
            };
            let i = i.map_err(|e| no(&e))?;
            (i.session, say::otio_summary(&report(i.report)))
        }
    })
}

/// Reads such a file and keeps the session it makes where new sessions wait to be saved.
pub fn import_to_file(path: &Path) -> Result<(PathBuf, String), String> {
    let (mut s, said) = import(path)?;
    if s.name.trim().is_empty() {
        s.name = path
            .file_stem()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    }
    let dir = std::env::temp_dir().join(format!("aae-new-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let to = dir.join(format!("{}.altaudio", s.id));
    crate::session::file::save(&s, &to, &[]).map_err(|e| e.to_string())?;
    Ok((to, said))
}
