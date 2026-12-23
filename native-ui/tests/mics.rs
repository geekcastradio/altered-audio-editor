// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Speaker Balance and Sync Tracks in the native window, run on real audio.
#![cfg(feature = "media")]

use std::path::Path;

use aae_native_ui::shell::{Scene, View};

fn noise(path: &Path, level: f32, late: usize) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    let mut seed = 7u32;
    // Bursts of noise at uneven times, so there is something to line up.
    for i in 0..late {
        let _ = i;
        w.write_sample(0i16).unwrap();
    }
    for i in 0..48000 * 150 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        let n = ((seed >> 16) as f32 / 32768.0) - 1.0;
        let s = (i / 12000) as u32;
        let on = s.wrapping_mul(2_654_435_761) >> 29 < 3;
        let v = if on { n * level } else { 0.0 };
        w.write_sample((v * 32000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn voices_balance_to_the_quietest_and_line_up() {
    let dir = std::env::temp_dir().join(format!("aae-mics-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.wav"), dir.join("b.wav"));
    noise(&a, 0.5, 0);
    noise(&b, 0.125, 24_000);
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.tracks.truncate(2);
    for (i, path) in [&a, &b].into_iter().enumerate() {
        v.tracks[i].clips.clear();
        v.tracks[i].muted = false;
        let wave = aae_native_ui::media::wave_data(path).unwrap();
        let pcm = aae_native_ui::sound::decode(path, 48_000).unwrap();
        v.selected_track = Some(i);
        let outside = egui::Pos2::ZERO;
        assert!(v.drop_audio(w, h, outside, wave, Some((pcm, 48_000))));
    }
    v.choose(aae_native_ui::mics::BALANCE, w, h);
    v.mics_wait();
    let gain = v.tracks[0].clips[0].look.gain_db;
    assert!((gain + 12.0).abs() < 0.3, "{gain}: {:?}", v.chosen);
    assert_eq!(v.tracks[1].clips[0].look.gain_db, 0.0);
    // The second track is half a second late.
    v.selected_track = Some(1);
    v.tracks[0].clips[0].start = 1.0;
    v.tracks[1].clips[0].start = 1.0;
    v.choose(aae_native_ui::mics::SYNC, w, h);
    v.mics_wait();
    let start = v.tracks[1].clips[0].start;
    assert!((start - 0.5).abs() < 0.01, "{start}: {:?}", v.chosen);
    std::fs::remove_dir_all(&dir).unwrap();
}
