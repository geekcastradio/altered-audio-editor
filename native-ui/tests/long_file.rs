// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A long episode opens, plays, edits and exports without holding the whole file in memory.
//! Slow (it writes a 25 minute file), so it runs only on request:
//! `cargo test --release --features media --test long_file -- --ignored --nocapture`.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};
use std::sync::Arc;

/// The most memory the program has used so far, in MB (Linux only; elsewhere 0).
fn peak_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|k| k.parse::<u64>().ok())
        })
        .map_or(0, |k| k / 1024)
}

fn now_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|k| k.parse::<u64>().ok())
        })
        .map_or(0, |k| k / 1024)
}

#[test]
#[ignore]
fn a_25_minute_episode_stays_small() {
    let dir = std::env::temp_dir().join(format!("aae-long-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("episode.wav");
    let rate = 48_000u32;
    let seconds = 25 * 60;
    {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..(rate as u64 * seconds) {
            let v =
                ((i as f32 * 220.0 * std::f32::consts::TAU / rate as f32).sin() * 12_000.0) as i16;
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
    }
    // As on a computer with no memory to spare.
    aae_native_ui::ram::set_room(Some(0));
    let base = now_mb();
    let t = std::time::Instant::now();
    let wave = aae_native_ui::media::wave_data(&path).unwrap();
    let audio = aae_native_ui::sound::decode(&path, rate).unwrap();
    eprintln!(
        "opened in {:?}; memory {} MB (was {base}), peak {}",
        t.elapsed(),
        now_mb(),
        peak_mb()
    );
    assert!(
        matches!(audio, aae_native_ui::audio::Audio::File(_)),
        "a long file goes to disk"
    );

    let mut v = View::demo(Scene::Waveform);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, audio, rate);
    let r = f64::from(v.wave.rate);
    // Delete a minute from the middle, run an effect over the whole file, and export it.
    let t = std::time::Instant::now();
    v.selection = Some((600.0 * r, 660.0 * r));
    assert!(v.delete_range());
    eprintln!(
        "delete {:?}; memory {} MB, peak {}",
        t.elapsed(),
        now_mb(),
        peak_mb()
    );
    let t = std::time::Instant::now();
    v.choose("Effects > Invert", 1600.0, 900.0);
    eprintln!(
        "invert (writes a new file) {:?}; memory {} MB, peak {}",
        t.elapsed(),
        now_mb(),
        peak_mb()
    );
    assert!(v.wave.length as f64 > 23.0 * 60.0 * f64::from(rate) * 0.99);
    let sources = v.wave_doc.as_ref().unwrap().clip_sources();
    let out = dir.join("out.flac");
    let t = std::time::Instant::now();
    aae_native_ui::media::write_export(&aae_native_ui::shell::ExportRequest {
        cues: Vec::new(),
        path: out.clone(),
        what: aae_native_ui::shell::ExportWhat::Mix(sources),
        rate,
    })
    .unwrap();
    eprintln!(
        "export {:?}; memory {} MB, peak {}",
        t.elapsed(),
        now_mb(),
        peak_mb()
    );
    assert!(out.exists());
    // Playing reads from the window the helper thread fills.
    let src = v.wave_doc.as_ref().unwrap().clip_sources();
    let mut buf = vec![0.0f32; 1024];
    let mut scratch = vec![0.0f32; 1024];
    let mut ok = 0;
    for k in 0..200u64 {
        buf.fill(0.0);
        let at = 300 * u64::from(rate) + k * 512;
        aae_native_ui::sound::mix_into(&src, at, &mut buf, &mut scratch, true);
        if buf.iter().any(|x| x.abs() > 0.1) {
            ok += 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    eprintln!(
        "played {ok} of 200 blocks from the window; peak memory {} MB",
        peak_mb()
    );
    assert!(ok > 150);
    let _ = Arc::strong_count(&open);
    std::fs::remove_dir_all(&dir).ok();
}
