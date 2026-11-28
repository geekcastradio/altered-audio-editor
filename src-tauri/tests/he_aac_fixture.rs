// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! An HE-AAC file stores a half-rate core plus a band replication layer the
//! decoder does not apply. The file must still import at the right speed:
//! the core rate, the true length and a label that says the highs are missing.
//! The fixture is a 5 second clip a user sent with issue 321.

use altered_audio_editor_lib::codecs::{probe, AudioReader};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/he-aac-48k.m4a")
}

// Without the `pure-he-aac` feature the file is read at its core rate, the highs missing.
#[cfg(not(feature = "pure-he-aac"))]
#[test]
fn he_aac_imports_at_the_core_rate_with_the_true_length() {
    let info = probe(&fixture()).unwrap();
    assert_eq!(info.sample_rate, 24_000);
    assert!((info.duration_seconds() - 4.99).abs() < 0.05, "{info:?}");
    assert!(info.codec.contains("without high band"), "{}", info.codec);
}

#[cfg(not(feature = "pure-he-aac"))]
#[test]
fn he_aac_reads_the_whole_length_at_that_rate() {
    let mut r = AudioReader::open(&fixture(), 2, None).unwrap();
    assert_eq!(r.source_rate(), 24_000);
    let mut buf = Vec::new();
    let mut frames = 0usize;
    while r.read_into(&mut buf).unwrap() {
        frames += buf.len() / 2;
        buf.clear();
    }
    let seconds = frames as f64 / 24_000.0;
    assert!((seconds - 4.99).abs() < 0.1, "{seconds}");
}

// With the feature, the high band is decoded: the file's real rate, the same true length.
#[cfg(feature = "pure-he-aac")]
#[test]
fn he_aac_with_high_band_imports_at_the_real_rate() {
    let info = probe(&fixture()).unwrap();
    assert_eq!(info.sample_rate, 48_000);
    assert!((info.duration_seconds() - 4.99).abs() < 0.05, "{info:?}");
    assert_eq!(info.codec, "AAC (HE)");
}

#[cfg(feature = "pure-he-aac")]
fn read_all(out_rate: Option<u32>) -> (u32, Vec<f32>) {
    let mut r = AudioReader::open(&fixture(), 2, out_rate).unwrap();
    let rate = r.out_rate();
    let mut all = Vec::new();
    let mut buf = Vec::new();
    while r.read_into(&mut buf).unwrap() {
        all.append(&mut buf);
    }
    (rate, all)
}

#[cfg(feature = "pure-he-aac")]
#[test]
fn he_aac_with_high_band_reads_the_whole_length_at_the_real_rate() {
    let (rate, all) = read_all(None);
    assert_eq!(rate, 48_000);
    let seconds = all.len() as f64 / 2.0 / 48_000.0;
    assert!((seconds - 4.99).abs() < 0.1, "{seconds}");
}

/// Energy above `hz`, as a share of the total, for the left channel (a plain DFT over a few
/// blocks, enough to tell a missing high band from a present one).
#[cfg(feature = "pure-he-aac")]
fn share_above(samples: &[f32], rate: u32, hz: f64) -> f64 {
    let n = 1024usize;
    let (mut high, mut total) = (0.0f64, 0.0f64);
    let mut start = rate as usize; // skip the first second
    while start + n * 2 <= samples.len() / 2 && start < rate as usize * 4 {
        let block: Vec<f64> = (0..n)
            .map(|i| f64::from(samples[(start + i) * 2]))
            .collect();
        for k in 1..n / 2 {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, x) in block.iter().enumerate() {
                let a = std::f64::consts::TAU * (k * i) as f64 / n as f64;
                let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
                re += x * w * a.cos();
                im -= x * w * a.sin();
            }
            let p = re * re + im * im;
            total += p;
            if k as f64 * f64::from(rate) / n as f64 >= hz {
                high += p;
            }
        }
        start += rate as usize / 2;
    }
    if total > 0.0 {
        high / total
    } else {
        0.0
    }
}

#[cfg(feature = "pure-he-aac")]
#[test]
fn he_aac_high_band_has_sound_above_the_core() {
    // The core ends at 12 kHz (half of the 24 kHz core rate). The rebuilt band lives above it.
    let (rate, all) = read_all(None);
    let share = share_above(&all, rate, 12_500.0);
    assert!(share > 1e-5, "no energy above the core: {share}");
}

#[cfg(feature = "pure-he-aac")]
#[test]
fn he_aac_seek_lands_where_asked() {
    let mut r = AudioReader::open(&fixture(), 2, None).unwrap();
    let at = r.seek(2.0).unwrap();
    assert!((at - 2.0).abs() < 0.001, "{at}");
    let mut buf = Vec::new();
    assert!(r.read_into(&mut buf).unwrap());
    assert!(buf.iter().any(|v| v.abs() > 1e-4), "silence after a seek");
}
