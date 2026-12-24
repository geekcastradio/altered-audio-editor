// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Ripple Delete and the clip Select commands.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};

/// Three tracks, the first with two clips of 4 s starting at 0 and 10 s.
fn setup() -> View {
    let mut v = View::demo(Scene::Multitrack);
    let mut clip = v.tracks[0].clips[0].clone();
    clip.origin = None;
    clip.start = 0.0;
    clip.length = 4.0;
    let mut second = clip.clone();
    second.start = 10.0;
    for t in &mut v.tracks {
        t.clips.clear();
    }
    v.tracks[0].clips = vec![clip, second];
    v.selected_track = Some(0);
    v.selected_clip = None;
    v
}

fn run(v: &mut View, path: &str) {
    v.choose(path, 1600.0, 900.0);
}

#[test]
fn selection_commands_pick_clips_and_time() {
    let mut v = setup();
    run(&mut v, "Edit > Select > All Clips in Track");
    assert_eq!(v.chosen_clips().len(), 2, "{:?}", v.chosen);
    run(&mut v, "Edit > Select > Select Time Around Selected Clips");
    assert_eq!(v.mt_selection, Some((0.0, 14.0)));
    v.choose_clips(&[(0, 0)]);
    run(&mut v, "Edit > Select > Next Clip in Selected Track");
    assert_eq!(v.chosen_clips(), vec![(0, 1)]);
}

/// A session with three clips of 2 s at 0, 10 and 20 s, with audio behind them.
fn with_audio() -> View {
    use aae_native_ui::audio::{Audio, MediaSrc};
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    for at in [0.0f32, 10.0, 20.0] {
        let tone = vec![0.1f32; 96_000 * 2];
        let wave = aae_native_ui::waveedit::wave_data("a", &tone, 48_000, 2);
        let audio = Audio::from(tone);
        v.pending_src = Some(MediaSrc::Audio(audio.clone(), "a".into()));
        v.playhead = at;
        v.insert_audio(false, wave, Some((audio, 48_000)));
    }
    v
}

#[test]
fn ripple_delete_closes_the_gap() {
    let mut v = with_audio();
    let track = v
        .tracks
        .iter()
        .position(|t| t.clips.len() == 3)
        .expect("one track holds them");
    let at = |v: &View| -> Vec<i32> {
        v.tracks[track]
            .clips
            .iter()
            .map(|c| c.start.round() as i32)
            .collect()
    };
    v.selected_track = Some(track);
    v.choose_clips(&[(track, 0)]);
    run(&mut v, "Edit > Ripple Delete > Selected Clips");
    assert_eq!(at(&v), vec![8, 18], "{:?}", v.chosen);
    run(&mut v, "Edit > Undo");
    assert_eq!(at(&v), vec![0, 10, 20]);
    v.mt_selection = Some((4.0, 8.0));
    run(
        &mut v,
        "Edit > Ripple Delete > Time Selection in All Tracks",
    );
    assert_eq!(at(&v), vec![0, 6, 16], "{:?}", v.chosen);
    assert_eq!(v.mt_selection, None);
    v.playhead = 4.0;
    v.selected_track = Some(track);
    run(&mut v, "Edit > Ripple Delete > Gap Between Clips");
    assert_eq!(at(&v), vec![0, 2, 12], "{:?}", v.chosen);
}
