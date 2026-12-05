// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Rate conversion for one channel, so a model that wants 44.1 kHz can take a recording at any
//! rate and give the result back at the recording's own rate.

use anyhow::{anyhow, Result};
use audioadapter_buffers::owned::InterleavedOwned;
use rubato::{Async, FixedAsync, Resampler, SincInterpolationParameters, WindowFunction};

const CHUNK: usize = 4096;
const SINC_LEN: usize = 128;

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// `x` at `from` Hz, converted to `to` Hz. The length comes out as `len * to / from`, rounded,
/// and the sound stays lined up with the input to the sample: the filter's delay is a whole
/// number of output samples because the start is padded to make it one.
pub fn convert(x: &[f32], from: u32, to: u32) -> Result<Vec<f32>> {
    if from == to || x.is_empty() {
        return Ok(x.to_vec());
    }
    let ratio = f64::from(to) / f64::from(from);
    let params = SincInterpolationParameters::new(SINC_LEN, WindowFunction::BlackmanHarris2);
    let mut r = Async::<f32>::new_sinc(ratio, 1.0, &params, CHUNK, 1, FixedAsync::Input)
        .map_err(|e| anyhow!("Could not set up the rate conversion: {e}"))?;
    // The filter delays the sound by half its length in input samples. Padding the front until
    // that is a multiple of the rate fraction's denominator makes the delay a whole number of
    // output samples, which can then be cut off exactly.
    let g = gcd(u64::from(from), u64::from(to));
    let (num, den) = (u64::from(to) / g, u64::from(from) / g);
    let half = (SINC_LEN / 2) as u64;
    let pad = ((den - half % den) % den) as usize;
    // The filter's real delay is one output sample less than half its length scaled by the ratio
    // (found by measuring the phase of a converted tone; the test below keeps it honest).
    let skip = (((half + pad as u64) * num / den) as usize).saturating_sub(1);
    let target = (x.len() as f64 * ratio).round() as usize;
    let mut out: Vec<f32> = Vec::with_capacity(skip + target + CHUNK);
    let mut pos = 0usize;
    let mut padded = pad;
    while out.len() < skip + target {
        let need = r.input_frames_next();
        let mut chunk = vec![0.0f32; need];
        let mut at = 0;
        let zeros = padded.min(need);
        padded -= zeros;
        at += zeros;
        let have = x.len().saturating_sub(pos).min(need - at);
        chunk[at..at + have].copy_from_slice(&x[pos..pos + have]);
        pos += have;
        let input = InterleavedOwned::new_from(chunk, 1, need)
            .map_err(|e| anyhow!("Rate conversion failed: {e}"))?;
        let data = r
            .process(&input, None)
            .map_err(|e| anyhow!("Rate conversion failed: {e}"))?
            .take_data();
        out.extend_from_slice(&data);
    }
    Ok(out[skip..skip + target].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, rate: u32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    #[test]
    fn the_length_follows_the_rate_ratio() {
        let y = convert(&sine(440.0, 48_000, 48_000), 48_000, 44_100).unwrap();
        assert_eq!(y.len(), 44_100);
    }

    #[test]
    fn a_tone_keeps_its_pitch_and_level_there_and_back() {
        let x = sine(1000.0, 48_000, 48_000);
        let y = convert(&convert(&x, 48_000, 44_100).unwrap(), 44_100, 48_000).unwrap();
        assert_eq!(y.len(), x.len());
        let err: f32 = x[4000..44_000]
            .iter()
            .zip(&y[4000..44_000])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(err < 0.005, "round trip differs by {err}");
    }

    #[test]
    fn other_rate_pairs_stay_lined_up_too() {
        for (a, b) in [
            (44_100, 48_000),
            (96_000, 44_100),
            (22_050, 44_100),
            (32_000, 44_100),
        ] {
            let x = sine(500.0, a, a as usize);
            let y = convert(&convert(&x, a, b).unwrap(), b, a).unwrap();
            let err: f32 = x[3000..a as usize - 3000]
                .iter()
                .zip(&y[3000..a as usize - 3000])
                .map(|(p, q)| (p - q).abs())
                .fold(0.0, f32::max);
            assert!(err < 0.005, "{a} to {b} and back differs by {err}");
        }
    }

    #[test]
    fn the_same_rate_is_a_copy() {
        let x = sine(300.0, 44_100, 1000);
        assert_eq!(convert(&x, 44_100, 44_100).unwrap(), x);
    }
}
