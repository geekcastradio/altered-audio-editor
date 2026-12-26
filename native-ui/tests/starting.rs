// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! New Session, New Audio File, Save as Session Template and Recording Options.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// A folder of this test's own, emptied first.
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aae-start-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn view(dir: &std::path::Path) -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.to_path_buf());
    v
}

#[test]
fn a_new_session_has_six_tracks_on_disk_and_is_loaded_by_the_window() {
    let dir = folder("new");
    let mut v = view(&dir);
    v.choose("File > New Session...", W, H);
    v.new_session_folder(&dir);
    v.modal_act("apply");
    let (path, temporary) = v.want_session.take().expect("asked to load it");
    assert!(!temporary && path.starts_with(&dir));
    let loaded = aae_native_ui::model::load(&path).unwrap();
    assert_eq!(loaded.tracks.len(), 6);
}

#[test]
fn a_session_saved_as_a_template_is_offered_to_new_sessions() {
    let dir = folder("template");
    let mut v = view(&dir);
    v.choose("File > New Session...", W, H);
    v.new_session_folder(&dir);
    v.modal_act("apply");
    v.tracks.truncate(2);
    v.name = "My Show".into();
    v.master.base = None;
    v.session_source = None;
    v.media.clear();
    for t in &mut v.tracks {
        t.clips.clear();
    }
    v.choose("File > Save as Session Template...", W, H);
    v.modal_act("apply");
    let said = v.chosen.clone().unwrap_or_default();
    assert!(said.starts_with("Saved the template \"My Show\""), "{said}");
    let list = aae_native_ui::session_start::list_in(&dir.join("templates"));
    assert!(list.iter().any(|t| t.name == "My Show" && t.tracks == 2));
    // Delete asks for a second press, and takes the template's file away.
    let at = list.iter().position(|t| t.name == "My Show").unwrap();
    v.choose("File > New Session...", W, H);
    v.modal_act(&format!("template:{at}"));
    v.modal_act("untemplate");
    assert!(list[at].path.is_file(), "the first press only asks");
    v.modal_act("untemplate");
    assert!(!list[at].path.exists());
    v.modal_act("close");
}

#[test]
fn recording_options_are_kept() {
    let dir = folder("record");
    let mut v = view(&dir);
    assert!(v.record_options().punch);
    v.choose(
        "Multitrack > Playback and Recording > Recording Options...",
        W,
        H,
    );
    v.modal_act("punch");
    v.modal_act("apply");
    assert!(!v.record_options().punch);
}

#[test]
fn a_new_audio_file_is_empty_and_still_draws_and_edits() {
    let dir = folder("audio");
    let mut v = view(&dir);
    v.choose("File > New Audio File...", W, H);
    v.modal_act("channels:1");
    v.modal_act("apply");
    assert_eq!(v.scene, Scene::Waveform);
    assert_eq!(v.wave.length, 0);
    let _ = aae_native_ui::render_view(1600, 900, 1.6, &v);
    v.choose("Edit > Select > Select All", W, H);
    v.choose("Edit > Delete", W, H);
    v.double_click(W, H, egui::pos2(700.0, 400.0));
    let _ = aae_native_ui::render_view(1600, 900, 1.6, &v);
}
