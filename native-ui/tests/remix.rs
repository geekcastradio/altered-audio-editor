// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Stretch > Fit Music to Length: joins are found, shown and put on the track.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// 32 seconds at 120 beats a minute: a click on each beat over a chord that changes every bar
/// and comes round every four.
fn song() -> Vec<f32> {
    let chords = [220.0f32, 293.7, 261.6, 329.6];
    (0..48_000 * 32)
        .flat_map(|i| {
            let t = i as f32 / 48_000.0;
            let bar = (t / 2.0) as usize % 4;
            let tone = (t * chords[bar] * std::f32::consts::TAU).sin() * 0.2;
            let hit = (t % 0.5) / 0.03;
            let click = if hit < 1.0 {
                (1.0 - hit) * (i as f32 * 0.9).sin() * 0.7
            } else {
                0.0
            };
            [tone + click; 2]
        })
        .collect()
}

#[test]
fn a_song_is_made_shorter_on_its_beats() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm = song();
    let wave = wave_data("song", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "song".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    let t = v.selected_track.unwrap();
    v.choose("Edit > Select > Select All", W, H);
    v.choose("Clip > Stretch > Fit Music to Length...", W, H);
    assert!(v.small.closed.iter().any(|c| c == "remix"));
    v.remix_press("for:20");
    v.remix_press("find");
    while v.poll_remix() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    v.remix_press("apply");
    let clips = &v.tracks[t].clips;
    assert!(clips.len() > 1, "{:?}", v.remix_error());
    let end = clips.iter().map(|c| c.start + c.length).fold(0.0, f32::max);
    assert!((end - 20.0).abs() < 0.3, "{end}");
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.tracks[t].clips.len(), 1);
}
