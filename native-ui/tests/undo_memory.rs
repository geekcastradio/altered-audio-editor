// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the undo history takes in memory in a large session: a step keeps what it changed, not the
//! whole session twice.
#![cfg(all(feature = "media", target_os = "linux"))]

use aae_native_ui::shell::{Scene, View};

fn now_mb() -> u64 {
    let all = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = all.lines().find(|l| l.starts_with("RssAnon")).unwrap();
    line.split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<u64>()
        .unwrap()
        / 1024
}

/// Two tracks of 1500 clips, with audio behind them.
fn large() -> View {
    use aae_native_ui::audio::{Audio, MediaSrc};
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let tone = vec![0.1f32; 96_000 * 2];
    let wave = aae_native_ui::waveedit::wave_data("a", &tone, 48_000, 2);
    let audio = Audio::from(tone);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "a".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    let t = v.tracks.iter().position(|t| !t.clips.is_empty()).unwrap();
    let one = v.tracks[t].clips[0].clone();
    let two = v.tracks[t].clone();
    v.tracks = vec![two.clone(), two];
    for t in &mut v.tracks {
        let nth = |i: usize| {
            let mut c = one.clone();
            c.start = i as f32 * 3.0;
            c
        };
        t.clips = (0..1500).map(nth).collect();
    }
    v.end = 4600.0;
    v
}

#[test]
fn three_hundred_edits_of_a_large_session_stay_small_and_undo() {
    let mut v = large();
    v.choose_clips(&[(0, 5)]);
    v.choose("Edit > Ripple Delete > Selected Clips", 1600.0, 900.0);
    let start: Vec<_> = v.tracks.clone();
    let base = now_mb();
    let t = std::time::Instant::now();
    for i in 0..300usize {
        let at = (i % 2, (i * 7) % 1200);
        v.selected_track = Some(at.0);
        v.choose_clips(&[at]);
        // A ripple edit moves every clip after it.
        let row = match i % 3 {
            0 => "Clip > Mute Clip",
            1 => "Clip > Invert Polarity",
            _ => "Edit > Ripple Delete > Selected Clips",
        };
        v.choose(row, 1600.0, 900.0);
    }
    let grew = now_mb().saturating_sub(base);
    let steps = v.history.snapshot().entries.len();
    eprintln!("{steps} steps: {grew} MB, {:?} each", t.elapsed() / 300);
    assert!(v.tracks != start);
    assert!(grew < 160, "{grew} MB");
    let t = std::time::Instant::now();
    let mut n = 0;
    while n < 300 && v.undo().is_some() {
        n += 1;
    }
    eprintln!("{n} undone, {:?} each", t.elapsed() / n.max(1));
    assert_eq!(n, 300);
    assert!(v.tracks == start);
}
