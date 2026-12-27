// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Edit menu commands that work from clips are on in the Multitrack editor and do their work.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};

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
    v.selected_clip = None;
    v
}

/// Whether the row of `menu` called `label` is on.
fn on(v: &View, menu: &str, label: &str) -> bool {
    let menus = v.live_menus();
    let m = menus.iter().find(|m| m.label == menu).expect("the menu");
    m.dropdown
        .rows
        .iter()
        .chain(m.subs.values().flat_map(|s| s.rows.iter()))
        .find(|r| r.label == label)
        .map(|r| !r.disabled)
        .expect("the row")
}

#[test]
fn select_all_delete_and_silence_work_on_clips() {
    let mut v = setup();
    let t = v.selected_track.expect("a track");
    assert!(on(&v, "Edit", "Select All"));
    assert!(!on(&v, "Edit", "Delete Clips"));
    v.choose("Edit > Select > Select All", 1600.0, 900.0);
    assert_eq!(v.chosen_clips().len(), 2);
    assert!(on(&v, "Edit", "Delete Clips"));
    assert!(on(&v, "Clip", "Make Takes from Selected Clips"));
    v.mt_selection = Some((0.5, 1.0));
    assert!(on(&v, "Edit", "Silence Time Selection in Selected Clips"));
    v.choose(
        "Edit > Silence Time Selection in Selected Clips",
        1600.0,
        900.0,
    );
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Silence Time Selection"),
        "{:?}",
        v.chosen
    );
    assert_eq!(v.tracks[t].clips.len(), 2);
    v.choose("Edit > Delete", 1600.0, 900.0);
    assert!(v.tracks[t].clips.is_empty());
}

#[test]
fn a_time_selection_marks_a_social_clip_and_exports_and_a_clip_opens_its_file() {
    let mut v = setup();
    let t = v.selected_track.expect("a track");
    assert!(!on(&v, "File", "Time Selection..."));
    v.mt_selection = Some((0.5, 1.0));
    assert!(on(&v, "File", "Time Selection..."));
    assert!(on(&v, "Edit", "Add Social Clip"));
    v.choose("Edit > Markers > Add Social Clip", 1600.0, 900.0);
    assert!(v
        .master
        .markers
        .iter()
        .any(|m| m.name.starts_with("Social Clip") && (m.duration - 0.5).abs() < 1e-3));
    v.choose_clips(&[(t, 0)]);
    assert!(on(&v, "Clip", "Open in Waveform Editor"));
    v.choose("Clip > Open in Waveform Editor", 1600.0, 900.0);
    assert!(
        v.want_converted.as_ref().is_some_and(|p| p.is_file()),
        "{:?}",
        v.chosen
    );
}
