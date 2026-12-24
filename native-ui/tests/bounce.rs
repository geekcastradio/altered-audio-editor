// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Bounce to New Track and Mix Down to New File.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};

/// A session with clips of 2 s at 0 and 10 s.
fn setup() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    for at in [0.0f32, 10.0] {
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
fn a_time_selection_bounces_to_a_new_track() {
    let mut v = setup();
    let tracks = v.tracks.len();
    v.mt_selection = Some((10.0, 11.0));
    v.choose(
        "Multitrack > Bounce to New Track > Time Selection",
        1600.0,
        900.0,
    );
    v.wait_bounce();
    assert_eq!(v.tracks.len(), tracks + 1, "{:?}", v.chosen);
    let clip = &v.tracks[tracks].clips[0];
    assert!((clip.start - 10.0).abs() < 0.001);
    assert!((clip.length - 1.0).abs() < 0.001);
    v.choose("Edit > Undo", 1600.0, 900.0);
    assert_eq!(v.tracks.len(), tracks);
}

#[test]
fn the_session_mixes_down_to_a_new_file() {
    let mut v = setup();
    v.choose(
        "Multitrack > Mix Down to New File > Entire Session",
        1600.0,
        900.0,
    );
    v.wait_bounce();
    assert!(v.scene == Scene::Waveform, "{:?}", v.chosen);
    let seconds = v.wave.length as f32 / v.wave.rate as f32;
    assert!((seconds - 12.0).abs() < 0.001, "{seconds}");
}
