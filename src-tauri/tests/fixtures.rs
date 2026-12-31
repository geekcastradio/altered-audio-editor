// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Frozen sample files for every format version ever shipped.
//!
//! Files in `tests/fixtures/v<N>/` are never edited after they are
//! committed. Every future build must still open them. This is how
//! "never break an old file" is enforced.
//!
//! When a format gets a new version, create the new fixture folder with:
//!
//! ```text
//! WRITE_FIXTURES=1 cargo test --test fixtures
//! ```
//!
//! That only writes files that do not exist yet. It never overwrites.

mod common;

use std::fmt::Debug;
use std::path::PathBuf;

use altered_audio_editor_lib::library::{Library, Template};
use altered_audio_editor_lib::session::document::{load, to_json};
use altered_audio_editor_lib::session::validate::validate;
use altered_audio_editor_lib::session::{
    Document, HostProfile, Keymap, Preferences, Session, Workspace,
};

fn fixture_path(version: u32, name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(format!("v{version}"))
        .join(name)
}

/// Writes the current sample as a fixture if asked and it is missing.
fn write_if_missing<T: Document>(name: &str, doc: &T) {
    if std::env::var_os("WRITE_FIXTURES").is_none() {
        return;
    }
    let path = fixture_path(T::CURRENT_VERSION, name);
    if !path.exists() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, to_json(doc).unwrap()).unwrap();
    }
}

/// Loads every fixture version of a format up to the current one.
fn load_all<T: Document + PartialEq + Debug>(name: &str, current: &T) -> Vec<T> {
    write_if_missing(name, current);
    let mut docs = Vec::new();
    for version in 1..=T::CURRENT_VERSION {
        let path = fixture_path(version, name);
        assert!(path.exists(), "missing fixture {}", path.display());
        let doc: T =
            load(&path).unwrap_or_else(|e| panic!("failed to open {}: {e}", path.display()));
        docs.push(doc);
    }
    docs
}

#[test]
fn session_fixtures_open() {
    let docs = load_all("session.altaudio", &common::session());
    for doc in &docs {
        assert_eq!(validate(doc), vec![]);
    }
    // The current-version fixture matches the model exactly.
    // It was written before sessions said how they count AAC files.
    let mut expected = common::session();
    expected.sound_starts = None;
    assert_eq!(docs.last().unwrap(), &expected);
}

/// What `was` has that `now` does not have, or has another way.
fn lost(at: &str, was: &serde_json::Value, now: &serde_json::Value, out: &mut Vec<String>) {
    use serde_json::Value;
    match (was, now) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                let at = format!("{at}/{k}");
                match b.get(k) {
                    Some(n) => lost(&at, v, n, out),
                    // Off, empty and none may be left out.
                    None if is_nothing(v) => {}
                    None => out.push(format!("{at} is gone (was {v})")),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(format!("{at} had {} and has {}", a.len(), b.len()));
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                lost(&format!("{at}[{i}]"), x, y, out);
            }
        }
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-6 {
                out.push(format!("{at} was {a} and is {b}"));
            }
        }
        (a, b) if a != b => out.push(format!("{at} was {a} and is {b}")),
        _ => {}
    }
}

fn is_nothing(v: &serde_json::Value) -> bool {
    // Nor are the usual choices of a few settings written.
    let usual = ["audio", "normal", "balance"];
    v.is_null()
        || v.as_str().is_some_and(|s| usual.contains(&s))
        || *v == serde_json::json!(false)
        || v.as_f64() == Some(0.0)
        || v.as_array().is_some_and(Vec::is_empty)
}

/// Every layout a release has written: a file with every field of that release's schema filled in.
/// The version number stayed 1 while fields were added, so these stand for the versions between.
#[test]
fn files_of_every_release_keep_all_that_is_in_them() {
    let dir = fixture_path(1, "releases");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    assert!(names.len() >= 24, "{}", names.len());
    for path in names {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let was: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let text = if name.starts_with("library") {
            to_json(&load::<Library>(&path).unwrap_or_else(|e| panic!("{name}: {e}")))
        } else {
            to_json(&load::<Session>(&path).unwrap_or_else(|e| panic!("{name}: {e}")))
        };
        let now = serde_json::from_str(&text.unwrap()).unwrap();
        let mut out = Vec::new();
        lost("", &was, &now, &mut out);
        // Four is what a session that does not say has.
        out.retain(|l| l != "/tempo/beat_unit is gone (was 4)");
        assert!(out.is_empty(), "{name}:\n{}", out.join("\n"));
    }
}

#[test]
fn library_fixtures_open() {
    let docs = load_all("library.json", &common::library());
    assert_eq!(docs.last().unwrap(), &common::library());
}

#[test]
fn template_fixtures_open() {
    let docs = load_all("template.altemplate", &common::template());
    let mut expected = common::template();
    expected.session.sound_starts = None;
    assert_eq!(docs.last().unwrap(), &expected);
}

#[test]
fn workspace_fixtures_open() {
    let docs = load_all("default.alworkspace", &common::workspace());
    assert_eq!(docs.last().unwrap(), &common::workspace());
}

#[test]
fn host_profile_fixtures_open() {
    let docs = load_all("host.alhost", &common::host_profile());
    assert_eq!(docs.last().unwrap(), &common::host_profile());
}

#[test]
fn keymap_fixtures_open() {
    let docs = load_all("keymap.alkeys", &common::keymap());
    assert_eq!(docs.last().unwrap(), &common::keymap());
}

#[test]
fn preferences_fixtures_open() {
    let docs = load_all("preferences.alprefs", &common::preferences());
    assert_eq!(docs.last().unwrap(), &common::preferences());
}

#[test]
fn format_ids_are_stable() {
    // Guard against an accidental rename of the session format id,
    // which would orphan every saved session.
    assert_eq!(Session::FORMAT, "altaudio.session");
    assert_eq!(Library::FORMAT, "altaudio.library");
    assert_eq!(Template::FORMAT, "altaudio.template");
    assert_eq!(Workspace::FORMAT, "altaudio.workspace");
    assert_eq!(HostProfile::FORMAT, "altaudio.host_profile");
    assert_eq!(Keymap::FORMAT, "altaudio.keymap");
    assert_eq!(Preferences::FORMAT, "altaudio.preferences");
}
