// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack > Find Music, from the search to what is done with the result.

#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};

const W: f32 = 1400.0;
const H: f32 = 900.0;
const RATE: usize = 48_000;

/// Ten seconds of near silence, fifteen of chords, ten of near silence.
fn recording() -> Vec<f32> {
    let note = |t: f32, f: f32| (std::f32::consts::TAU * f * t).sin() * 0.1;
    let mut dice = 7u32;
    (0..35 * RATE)
        .flat_map(|i| {
            dice ^= dice << 13;
            dice ^= dice >> 17;
            dice ^= dice << 5;
            let t = i as f32 / RATE as f32;
            let on = (10.0..25.0).contains(&t);
            let up = if ((t / 2.0) as u32).is_multiple_of(2) {
                1.0
            } else {
                1.122
            };
            let v: f32 = [220.0, 277.2, 329.6, 440.0]
                .iter()
                .map(|f| note(t, f * up))
                .sum();
            let v = if on { v } else { 0.0 } + (dice >> 16) as f32 * 1e-8;
            [v, v]
        })
        .collect()
}

fn wait(v: &mut View) {
    let from = std::time::Instant::now();
    while v.modal_tick() {
        assert!(from.elapsed().as_secs() < 60, "it takes too long");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn found() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.tracks.clear();
    let pcm = recording();
    let wave = aae_native_ui::waveedit::wave_data("show.wav", &pcm, RATE as u32, 2);
    v.playhead = 0.0;
    assert!(v.insert_audio(true, wave, Some((pcm.into(), RATE as u32))));
    v.choose("Multitrack > Find Music...", W, H);
    v.modal_act("run");
    wait(&mut v);
    v.modal_act("one:0");
    v
}

#[test]
fn a_marker_goes_over_the_music() {
    let mut v = found();
    let before = v.master.markers.len();
    v.modal_act("mark");
    assert_eq!(v.master.markers.len(), before + 1);
    let m = v
        .master
        .markers
        .iter()
        .find(|m| m.name.starts_with("Music"))
        .unwrap();
    assert!((m.position - 10.0).abs() < 3.0, "{m:?}");
    assert!((m.position + m.duration - 25.0).abs() < 3.0, "{m:?}");
    v.undo();
    assert_eq!(v.master.markers.len(), before);
}

#[test]
fn mute_cuts_out_only_the_music_and_one_undo_puts_it_back() {
    let mut v = found();
    v.modal_act("mute");
    let clips = &v.tracks[0].clips;
    assert_eq!(clips.len(), 3);
    assert_eq!(
        [clips[0].muted, clips[1].muted, clips[2].muted],
        [false, true, false]
    );
    assert_eq!(v.chosen_clips(), vec![(0, 1)]);
    let end = clips[2].start + clips[2].length;
    assert!((end - 35.0).abs() < 0.01);
    v.undo();
    assert_eq!(v.tracks[0].clips.len(), 1);
}

#[test]
fn remove_music_opens_with_the_pieces_and_a_locked_clip_stays_whole() {
    let mut v = found();
    v.modal_act("remove");
    assert_eq!(v.chosen_clips(), vec![(0, 1)]);
    assert!(matches!(
        v.modal.as_ref().map(|m| &m.kind),
        Some(aae_native_ui::modal::Kind::Split(_))
    ));
    let mut v = found();
    v.tracks[0].clips[0].locked = true;
    v.modal_act("mute");
    assert_eq!(v.tracks[0].clips.len(), 1);
    assert!(!v.tracks[0].clips[0].muted);
}
