// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Clip menu: groups, Loop Clip, Make Unique Copy and Merge Clips.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};

/// A session with one track of two clips of 2 s, at 0 and 3 s, both selected.
fn setup() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    for at in [0.0f32, 3.0] {
        let tone = vec![0.1f32; 96_000 * 2];
        let wave = aae_native_ui::waveedit::wave_data("a", &tone, 48_000, 2);
        let audio = Audio::from(tone);
        v.pending_src = Some(MediaSrc::Audio(audio.clone(), "a".into()));
        v.playhead = at;
        v.insert_audio(false, wave, Some((audio, 48_000)));
    }
    let t = v.selected_track.expect("a track");
    v.choose_clips(&[(t, 0), (t, 1)]);
    v
}

fn run(v: &mut View, path: &str) {
    v.choose(path, 1600.0, 900.0);
}

#[test]
fn clips_group_ungroup_and_a_click_takes_the_group() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    run(&mut v, "Clip > Group > Group Clips");
    assert!(
        v.tracks[t].clips.iter().all(|c| c.more.grouped),
        "{:?}",
        v.chosen
    );
    run(&mut v, "Clip > Group > Ungroup Selected Clips");
    assert!(v.tracks[t].clips.iter().all(|c| !c.more.grouped));
    run(&mut v, "Edit > Undo");
    assert!(v.tracks[t].clips.iter().all(|c| c.more.grouped));
}

#[test]
fn a_clip_loops_and_stops() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    run(&mut v, "Clip > Loop Clip");
    assert!(
        v.tracks[t].clips.iter().all(|c| c.looped.is_some()),
        "{:?}",
        v.chosen
    );
    run(&mut v, "Clip > Loop Clip");
    assert!(v.tracks[t].clips.iter().all(|c| c.looped.is_none()));
}

#[test]
fn two_clips_merge_into_one() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    run(&mut v, "Clip > Merge Clips");
    v.wait_bounce();
    assert_eq!(v.tracks[t].clips.len(), 1, "{:?}", v.chosen);
    let c = &v.tracks[t].clips[0];
    assert!(c.start.abs() < 0.001 && (c.length - 5.0).abs() < 0.001);
    run(&mut v, "Edit > Undo");
    assert_eq!(v.tracks[t].clips.len(), 2);
}

#[test]
fn a_unique_copy_needs_a_saved_session_and_writes_its_own_file() {
    let mut v = setup();
    let t = v.selected_track.unwrap();
    v.session_source = None;
    v.save_to = None;
    run(&mut v, "Clip > Make Unique Copy");
    assert!(v
        .chosen
        .as_deref()
        .unwrap_or("")
        .starts_with("Save the session"));
    let dir = std::env::temp_dir().join(format!("aae-unique-{}", std::process::id()));
    v.save_to = Some(dir.join("show.altaudio"));
    let before = v.tracks[t].clips[0].media;
    run(&mut v, "Clip > Make Unique Copy");
    assert_ne!(v.tracks[t].clips[0].media, before, "{:?}", v.chosen);
    assert_eq!(
        std::fs::read_dir(dir.join("Clip Copies")).unwrap().count(),
        2
    );
    std::fs::remove_dir_all(dir).ok();
}
