// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reading the input WAV and writing the two results.

use std::path::Path;

use anyhow::{bail, Context, Result};

pub struct Stereo {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub rate: u32,
}

/// Reads a WAV of any common sample format. Mono is copied to both sides.
pub fn read_wav(path: &Path) -> Result<Stereo> {
    let mut reader = hound::WavReader::open(path)
        .with_context(|| format!("Could not open {}", path.display()))?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels);
    if channels == 0 || channels > 2 {
        bail!("The separator takes mono or stereo audio, not {channels} channels.");
    }
    // The two sides are filled as the file is read, with no whole-file list of interleaved
    // samples in between. For a long episode that list was as big as both sides together,
    // so this halves the most memory the program holds while it reads.
    let frames = reader.duration() as usize;
    let mut left: Vec<f32> = Vec::with_capacity(frames);
    let mut right: Vec<f32> = Vec::with_capacity(if channels == 2 { frames } else { 0 });
    let scale = if spec.sample_format == hound::SampleFormat::Int {
        1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32
    } else {
        1.0
    };
    let mut next: Box<dyn Iterator<Item = Result<f32, hound::Error>> + '_> =
        match spec.sample_format {
            hound::SampleFormat::Float => Box::new(reader.samples::<f32>()),
            hound::SampleFormat::Int => Box::new(
                reader
                    .samples::<i32>()
                    .map(move |s| s.map(|v| v as f32 * scale)),
            ),
        };
    let mut side = 0;
    for sample in &mut next {
        let v = sample.context("Could not read the audio")?;
        if channels == 1 || side == 0 {
            left.push(v);
        } else {
            right.push(v);
        }
        side = (side + 1) % channels;
    }
    if channels == 2 {
        // A stray last sample with no partner is dropped.
        left.truncate(right.len());
    }
    if left.is_empty() {
        bail!("The clip has no audio in it.");
    }
    if channels == 1 {
        right = left.clone();
    }
    Ok(Stereo {
        left,
        right,
        rate: spec.sample_rate,
    })
}

/// Writes a stereo 32-bit float WAV.
pub fn write_wav(path: &Path, left: &[f32], right: &[f32], rate: u32) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(path, spec)
        .with_context(|| format!("Could not write {}", path.display()))?;
    for (l, r) in left.iter().zip(right) {
        w.write_sample(*l)?;
        w.write_sample(*r)?;
    }
    w.finalize()
        .with_context(|| format!("Could not finish {}", path.display()))
}

/// Adds `other` into `sum`, sample by sample.
pub fn add_into(sum: &mut [f32], other: &[f32]) {
    for (s, o) in sum.iter_mut().zip(other) {
        *s += o;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("altered-separator-{}-{name}", std::process::id()))
    }

    #[test]
    fn round_trips_stereo_and_widens_mono() {
        let p = temp("rt.wav");
        write_wav(&p, &[0.25, -0.5], &[0.5, 0.125], 48_000).unwrap();
        let s = read_wav(&p).unwrap();
        assert_eq!(
            (s.rate, s.left, s.right),
            (48_000, vec![0.25, -0.5], vec![0.5, 0.125])
        );

        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let m = temp("mono.wav");
        let mut w = hound::WavWriter::create(&m, spec).unwrap();
        w.write_sample(16_384i16).unwrap();
        w.finalize().unwrap();
        let s = read_wav(&m).unwrap();
        assert_eq!(s.left, vec![0.5]);
        assert_eq!(s.right, vec![0.5]);
        let _ = std::fs::remove_file(p);
        let _ = std::fs::remove_file(m);
    }

    #[test]
    fn reads_24_bit_stereo() {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        let p = temp("24.wav");
        let mut w = hound::WavWriter::create(&p, spec).unwrap();
        for v in [4_194_304i32, -4_194_304, 2_097_152, 0] {
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
        let s = read_wav(&p).unwrap();
        assert_eq!(s.left, vec![0.5, 0.25]);
        assert_eq!(s.right, vec![-0.5, 0.0]);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn refuses_more_than_two_channels() {
        let spec = hound::WavSpec {
            channels: 3,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let p = temp("three.wav");
        let mut w = hound::WavWriter::create(&p, spec).unwrap();
        for _ in 0..3 {
            w.write_sample(1i16).unwrap();
        }
        w.finalize().unwrap();
        assert!(read_wav(&p).is_err());
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn adds_stems_together() {
        let mut a = vec![0.5, 0.25];
        add_into(&mut a, &[0.25, -0.25]);
        assert_eq!(a, vec![0.75, 0.0]);
    }
}
