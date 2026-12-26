// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Jumping in the sound of a video in an MKV lands where it was asked to (issue 493). The fixture is
//! noise, so every stretch of it is found in one place only, with key frames 9.4 seconds apart and
//! clusters of 5: jumps used to land up to 5 seconds late. Made with ffmpeg from random numbers.

use altered_audio_editor_lib::codecs::AudioReader;
use std::path::PathBuf;

const RATE: f64 = 24_000.0;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seek.mkv")
}

fn open() -> AudioReader {
    AudioReader::open(&fixture(), 1, None).unwrap()
}

fn read(r: &mut AudioReader, frames: usize) -> Vec<f32> {
    let mut out = Vec::new();
    while out.len() < frames && r.read_into(&mut out).unwrap() {}
    out.truncate(frames);
    out
}

/// Where in `all` the sound of `part` is, in frames.
fn found(all: &[f32], part: &[f32]) -> usize {
    let score = |at: usize| -> f32 {
        let here = &all[at..at + part.len()];
        here.iter().zip(part).map(|(a, b)| a * b).sum()
    };
    (0..all.len() - part.len())
        .max_by(|a, b| score(*a).total_cmp(&score(*b)))
        .unwrap()
}

#[test]
fn a_jump_lands_on_the_sound_of_that_time() {
    let all = read(&mut open(), usize::MAX);
    let check = |r: &mut AudioReader, seconds: f64, how: &str| {
        let at = r.seek(seconds).unwrap();
        assert!((at - seconds).abs() < 0.001, "{how} {seconds}: said {at}");
        // A little in, past where a decoder that starts in the middle settles.
        let part = read(r, 1_600)[800..].to_vec();
        let off = found(&all, &part) as f64 - 800.0 - seconds * RATE;
        let ms = off / RATE * 1_000.0;
        assert!(ms.abs() < 1.5, "{how} {seconds}: {ms:.1} ms away");
    };
    let times = [0.0, 0.5, 4.9, 9.3, 9.5, 11.2, 14.0, 18.7, 19.1, 22.0];
    for t in times {
        check(&mut open(), t, "from the start to");
    }
    // One reader, going back and forth, and after it has read to the end of the file.
    let mut r = open();
    for t in [11.2, 3.0, 21.0, 9.5, 9.0, 0.0] {
        check(&mut r, t, "back and forth to");
        read(&mut r, 12_000);
    }
    read(&mut r, usize::MAX);
    check(&mut r, 11.2, "after the end to");
}
