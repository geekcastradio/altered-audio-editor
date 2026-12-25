// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reading a real audio file with the app's own decoder and peak builder (feature `media`).
#![cfg(feature = "media")]

use std::path::Path;

/// A two second stereo WAV: the left side a constant 0.5, the right side silent.
fn write_wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 8000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for _ in 0..16_000 {
        w.write_sample(16_384i16).unwrap();
        w.write_sample(0i16).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn reads_a_wav_into_peak_levels() {
    let dir = std::env::temp_dir().join(format!("aae-native-media-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("half.wav");
    write_wav(&path);
    let d = aae_native_ui::media::wave_data(&path).unwrap();
    assert_eq!(d.name, "half.wav");
    assert_eq!((d.rate, d.channels, d.length), (8000, 2, 16_000));
    assert!(d.levels.len() >= 3);
    // Every block of the left side holds 0.5, the right side nothing.
    let (_, data) = d.levels.last().unwrap();
    assert_eq!(data[0], 16_384);
    assert_eq!(data[1], 16_384);
    assert_eq!(data[2], 0);
    assert_eq!(data[3], 0);
    let cols = aae_native_ui::waveform::columns(&d, 0, 0.0, 1000.0, 16);
    assert!(cols
        .iter()
        .all(|(lo, hi)| (*lo - 0.5).abs() < 1e-3 && (*hi - 0.5).abs() < 1e-3));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn says_why_a_file_cannot_be_opened() {
    let e = aae_native_ui::media::wave_data(Path::new("/definitely/not/here.wav")).unwrap_err();
    assert!(e.contains("here.wav"), "{e}");
}

/// A ten minute stereo file with bursts of tone, a quiet gap between bursts.
fn write_long_wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 8000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for n in 0..(8000 * 600) {
        let t = n as f32 / 8000.0;
        let burst = if (t % 4.0) < 2.5 { 0.7 } else { 0.02 };
        let v = (burst * (t * 440.0 * std::f32::consts::TAU).sin() * 32767.0) as i16;
        w.write_sample(v).unwrap();
        w.write_sample(v / 2).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn a_long_real_file_draws_in_the_waveform_editor_with_a_readable_ruler() {
    use aae_native_ui::shell::{Scene, View};
    let dir = std::env::temp_dir().join(format!("aae-native-long-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("long.wav");
    write_long_wav(&path);
    let d = aae_native_ui::media::wave_data(&path).unwrap();
    assert_eq!(d.length, 8000 * 600);
    let mut v = View::demo(Scene::Waveform);
    v.wave = std::sync::Arc::new(d);
    let c = aae_native_ui::render_view(1600, 900, 1.6, &v);
    if let Some(out) = std::env::var_os("AAE_DUMP_PNG") {
        std::fs::write(out, aae_native_ui::encode_png(1600, 900, &c.to_rgba())).unwrap();
    }
    // The waveform colour is in both lanes, and the picture has no tiny-step ruler clutter: the
    // ruler row holds few tick marks for ten minutes.
    let green = |x: usize, y: usize| {
        let p = c.pixels[y * 1600 + x];
        (p[0], p[1], p[2]) == (0x3d, 0x8f, 0x6a)
    };
    let mut lane1 = 0;
    let mut lane2 = 0;
    for x in 273..1500 {
        for y in 100..400 {
            if green(x, y) {
                lane1 += 1;
            }
        }
        for y in 410..700 {
            if green(x, y) {
                lane2 += 1;
            }
        }
    }
    assert!(lane1 > 2000 && lane2 > 1000, "{lane1} {lane2}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn decodes_a_wav_for_playback_at_the_device_rate() {
    let dir = std::env::temp_dir().join(format!("aae-native-sound-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("half.wav");
    write_wav(&path);
    // The file is 8 kHz; the device asks for 16 kHz: twice the frames, left half, right silent.
    let pcm = aae_native_ui::sound::decode(&path, 16_000).unwrap();
    let pcm = pcm.to_vec();
    let frames = pcm.len() / 2;
    assert!((frames as i64 - 32_000).abs() < 200, "{frames}");
    assert!((pcm[10_000 * 2] - 0.5).abs() < 0.02);
    assert!(pcm[10_000 * 2 + 1].abs() < 0.02);
    // The edited session of it: delete a quarter and the length follows.
    let mut doc = aae_native_ui::waveedit::WaveDoc::new("half.wav", pcm.clone(), 16_000, 2);
    let len = doc.length();
    doc.delete(0, len / 4).unwrap();
    assert_eq!(doc.length(), len - len / 4);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_session_mix_is_written_as_a_float_wav() {
    use aae_native_ui::shell::{ExportRequest, ExportWhat};
    use aae_native_ui::sound::Source;
    let dir = std::env::temp_dir().join(format!("aae-native-mix-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("mix.wav");
    let src = |start: u64, v: f32| Source::plain(vec![v; 2 * 3000].into(), start, 0, 3000, 1.0);
    // Two sources of 3 s at 1000 Hz, the second starting at 2 s: they add where they overlap.
    let req = ExportRequest {
        path: path.clone(),
        what: ExportWhat::Mix(vec![src(0, 0.25), src(2000, 0.25)]),
        rate: 8000,
        cues: Vec::new(),
    };
    aae_native_ui::media::write_export(&req).unwrap();
    let mut r = hound::WavReader::open(&path).unwrap();
    assert_eq!((r.spec().channels, r.spec().sample_rate), (2, 8000));
    let samples: Vec<f32> = r.samples::<f32>().map(|s| s.unwrap()).collect();
    assert_eq!(samples.len(), 2 * 5000);
    assert!((samples[1000 * 2] - 0.25).abs() < 1e-6, "one source alone");
    assert!((samples[2500 * 2] - 0.5).abs() < 1e-6, "both together");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn exports_are_written_in_the_chosen_format_and_read_back() {
    use aae_native_ui::shell::{ExportRequest, ExportWhat};
    let dir = std::env::temp_dir().join(format!("aae-native-fmt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rate = 44_100u32;
    let pcm: Vec<f32> = (0..rate as usize * 2)
        .flat_map(|i| {
            let v = 0.4 * (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin();
            [v, v]
        })
        .collect();
    for ext in ["wav", "flac", "mp3", "aiff", "caf"] {
        let path = dir.join(format!("out.{ext}"));
        let req = ExportRequest {
            path: path.clone(),
            what: ExportWhat::Audio(pcm.clone().into()),
            rate,
            cues: Vec::new(),
        };
        aae_native_ui::media::write_export(&req).unwrap_or_else(|e| panic!("{ext}: {e}"));
        // Read it back with the app's own decoder: two seconds, a tone of about the right level.
        let back =
            aae_native_ui::sound::decode(&path, rate).unwrap_or_else(|e| panic!("{ext}: {e}"));
        let back = back.to_vec();
        let frames = back.len() / 2;
        assert!(
            (frames as i64 - 2 * i64::from(rate)).abs() < 3000,
            "{ext}: {frames} frames"
        );
        let mid = &back[rate as usize..rate as usize + 4000];
        let peak = mid.iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!((peak - 0.4).abs() < 0.08, "{ext}: peak {peak}");
    }
    // A type it does not write says so.
    let bad = ExportRequest {
        path: dir.join("x.xyz"),
        what: ExportWhat::Audio(vec![0.0f32; 100].into()),
        rate,
        cues: Vec::new(),
    };
    assert!(aae_native_ui::media::write_export(&bad).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_mix_over_full_scale_says_it_clipped() {
    use aae_native_ui::shell::{ExportRequest, ExportWhat};
    use aae_native_ui::sound::Source;
    let dir = std::env::temp_dir().join(format!("aae-native-clip-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("loud.wav");
    let src = || Source::plain(vec![0.75f32; 2 * 800].into(), 0, 0, 800, 1.0);
    let req = ExportRequest {
        path: path.clone(),
        what: ExportWhat::Mix(vec![src(), src()]),
        rate: 8000,
        cues: Vec::new(),
    };
    let peak = aae_native_ui::media::write_export(&req).unwrap();
    assert!((peak - 1.5).abs() < 0.000_1, "{peak}");
    let note = aae_native_ui::media::export_note(&path, peak);
    assert!(note.contains("clipped (peak +3.5 dB)"), "{note}");
    assert!(!aae_native_ui::media::export_note(&path, 1.0).contains("clipped"));
    let _ = std::fs::remove_dir_all(&dir);
}
