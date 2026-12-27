// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A long WAV is played from the file itself: the same samples as decoding it gives, without a copy
//! in memory or on the drive.
#![cfg(feature = "media")]

use aae_native_ui::audio::{direct, let_go, Audio};
use aae_native_ui::codecs::AudioReader;
use std::path::{Path, PathBuf};

const RATE: u32 = 8_000;
const FRAMES: u32 = RATE * 130;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aae-direct-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, channels: u16, bits: u16, float: bool, frames: u32) {
    let spec = hound::WavSpec {
        channels,
        sample_rate: RATE,
        bits_per_sample: bits,
        sample_format: match float {
            true => hound::SampleFormat::Float,
            false => hound::SampleFormat::Int,
        },
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..frames {
        for c in 0..u32::from(channels) {
            let v = ((i * 7 + c * 1013) % 2000) as f32 / 1000.0 - 1.0;
            match float {
                true => w.write_sample(v * 1.5).unwrap(),
                false => {
                    let top = f64::from(1u32 << (bits - 1)) - 1.0;
                    w.write_sample((f64::from(v) * top) as i32).unwrap();
                }
            }
        }
    }
    w.finalize().unwrap();
}

fn decoded(path: &Path) -> Vec<f32> {
    let mut r = AudioReader::open_stream(path, 2, Some(RATE), None).unwrap();
    let (mut all, mut block) = (Vec::new(), Vec::new());
    while r.read_into(&mut block).unwrap() {
        all.append(&mut block);
    }
    all
}

#[test]
fn every_kind_of_wav_gives_the_samples_the_decoder_does() {
    let dir = folder("kinds");
    let path = dir.join("a.wav");
    for (channels, bits, float) in [
        (1, 16, false),
        (2, 16, false),
        (2, 24, false),
        (1, 32, false),
        (2, 32, true),
        (6, 24, false),
    ] {
        write(&path, channels, bits, float, FRAMES);
        let a = direct(&path, RATE).expect("read from the file");
        assert!(matches!(a, Audio::File(_)));
        assert_eq!(a.frames(), u64::from(FRAMES));
        let (mine, theirs) = (a.to_vec(), decoded(&path));
        assert_eq!(mine.len(), theirs.len());
        let off = mine.iter().zip(&theirs).map(|(a, b)| (a - b).abs());
        let off = off.fold(0.0, f32::max);
        assert!(off < 1e-6, "{channels} {bits} {float}: {off}");
        // Past the end is silence.
        let mut tail = [9.0; 4];
        a.read(u64::from(FRAMES) - 1, &mut tail);
        assert_eq!(tail[2..], [0.0, 0.0]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_has_to_be_decoded_is() {
    let dir = folder("not");
    let path = dir.join("a.wav");
    write(&path, 2, 16, false, FRAMES);
    assert!(direct(&path, 48_000).is_none(), "another rate");
    write(&path, 2, 16, false, RATE);
    assert!(direct(&path, RATE).is_none(), "short");
    std::fs::write(&path, vec![7u8; 500_000]).unwrap();
    assert!(direct(&path, RATE).is_none(), "not a WAV");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Saving over a file that is open: what is on screen and in the undo history stays as it was.
#[test]
fn a_file_written_over_still_sounds_as_it_did() {
    let dir = folder("over");
    let (path, new) = (dir.join("a.wav"), dir.join("new.wav"));
    write(&path, 2, 16, false, FRAMES);
    write(&new, 2, 32, true, FRAMES);
    let a = direct(&path, RATE).unwrap();
    let before = a.to_vec();
    // The usual way: another file takes its name.
    std::fs::rename(&new, &path).unwrap();
    assert!(a.to_vec() == before);

    // Where the system does not allow that while it is open.
    write(&path, 2, 16, false, FRAMES);
    let a = direct(&path, RATE).unwrap();
    let before = a.to_vec();
    assert!(let_go(&path).unwrap());
    write(&path, 1, 24, false, FRAMES / 2);
    assert!(a.to_vec() == before);
    assert!(!let_go(&dir.join("other.wav")).unwrap());
    // The person's file is not taken away with the audio.
    drop(a);
    assert!(path.exists());
    std::fs::remove_dir_all(dir).unwrap();
}
