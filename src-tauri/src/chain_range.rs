// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Running a Voice Chain over a stretch of audio: warmed up before it, blended at its ends, and
//! a pair of channels at a time. Plain functions, shared by both interfaces.

use crate::dsp::effects::ChainProcessor;
use crate::session::model::EffectChain;

/// Runs a stereo process `f` over `n`-channel audio: mono through both
/// sides and back, stereo as it is, more channels a pair at a time (1-2,
/// 3-4...; an odd last channel with silence beside it). Each pair gets a
/// fresh call. Every result must have the same length.
pub fn by_pairs(
    audio: &[f32],
    n: usize,
    mut f: impl FnMut(&[f32]) -> Result<Vec<f32>, String>,
) -> Result<Vec<f32>, String> {
    match n {
        0 | 1 => {
            let st: Vec<f32> = audio.iter().flat_map(|v| [*v, *v]).collect();
            Ok(f(&st)?
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| (p[0] + p[1]) * 0.5)
                .collect())
        }
        2 => f(audio),
        _ => {
            let frames = audio.len() / n;
            let mut out: Vec<f32> = Vec::new();
            let mut len = 0;
            for p in 0..n.div_ceil(2) {
                let (a, b) = (2 * p, 2 * p + 1);
                let st: Vec<f32> = (0..frames)
                    .flat_map(|i| [audio[i * n + a], if b < n { audio[i * n + b] } else { 0.0 }])
                    .collect();
                let r = f(&st)?;
                if p == 0 {
                    len = r.len() / 2;
                    out = vec![0.0; len * n];
                }
                for (i, fr) in r.as_chunks::<2>().0.iter().take(len).enumerate() {
                    out[i * n + a] = fr[0];
                    if b < n {
                        out[i * n + b] = fr[1];
                    }
                }
            }
            Ok(out)
        }
    }
}

/// Audio before the range the chain hears first, so filters and level
/// detectors have settled when the range starts.
pub const WARM_SECONDS: f64 = 0.25;
/// Blend from the untouched audio into the processed audio, and back,
/// at each end of the range, so a change in level there is not a step.
pub const EDGE_SECONDS: f64 = 0.005;

/// Runs `chain` over timeline samples `start..end` of `audio`, a stereo
/// render that starts `warm` frames before `start` and runs `latency`
/// frames past `end`. Returns the processed range, `end - start` frames.
pub fn process_range(
    chain: &mut ChainProcessor,
    audio: &[f32],
    warm: usize,
    frames: usize,
    edge: usize,
) -> Vec<f32> {
    process_range_with(chain, audio, warm, frames, edge, &mut |_| true).unwrap_or_default()
}

/// [`process_range`], telling `step` how far along it is (0 to 1) after
/// each block. None when `step` answers false, which is how Cancel stops it.
pub fn process_range_with(
    chain: &mut ChainProcessor,
    audio: &[f32],
    warm: usize,
    frames: usize,
    edge: usize,
    step: &mut dyn FnMut(f32) -> bool,
) -> Option<Vec<f32>> {
    let latency = chain.latency();
    let mut wet = audio.to_vec();
    let total = wet.len().max(1) as f32;
    let mut done = 0usize;
    for block in wet.chunks_mut(4096 * 2) {
        chain.process(block);
        done += block.len();
        if !step(done as f32 / total) {
            return None;
        }
    }
    let dry = audio.as_chunks::<2>().0;
    let wet = wet.as_chunks::<2>().0;
    let edge = edge.min(frames / 2);
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let d = dry.get(warm + i).copied().unwrap_or([0.0; 2]);
        let w = wet.get(warm + latency + i).copied().unwrap_or([0.0; 2]);
        let k = if edge == 0 {
            1.0
        } else {
            let from_edge = i.min(frames - 1 - i);
            (from_edge as f32 / edge as f32).min(1.0)
        };
        out.push(d[0] + (w[0] - d[0]) * k);
        out.push(d[1] + (w[1] - d[1]) * k);
    }
    Some(out)
}

/// The chain's look-ahead once its plug-ins have settled. Some plug-ins
/// report a delay at load and a different one after they have started
/// processing (or only then), so a few blocks of silence go through a
/// throwaway copy first, and the answer is read after they are done.
pub fn settled_latency(chain: &EffectChain, rate: u32) -> Option<usize> {
    let mut c = ChainProcessor::new(chain, rate)?;
    if chain
        .slots
        .iter()
        .any(|s| s.enabled && crate::plugins::is_plugin(&s.effect))
    {
        let mut silence = vec![0f32; 4096 * 2];
        for _ in 0..4 {
            silence.fill(0.0);
            c.process(&mut silence);
        }
        // A plug-in tells the host about a changed delay on its own thread.
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    Some(c.latency())
}

/// Runs `chain` over the `frames` frames of `audio` (`n` channels at `rate`)
/// that start `skip` frames in, the way Apply does, and returns just that
/// stretch. The audio before it warms the chain up; a few frames of silence
/// are added after it for the chain's look-ahead. None when the chain is
/// empty or bypassed, so the caller keeps the audio as it is.
pub fn chain_over_range(
    chain: &EffectChain,
    audio: &[f32],
    n: usize,
    rate: u32,
    skip: usize,
    frames: usize,
) -> Result<Option<Vec<f32>>, String> {
    let Some(latency) = settled_latency(chain, rate) else {
        return Ok(None);
    };
    let mut padded = audio.to_vec();
    padded.resize(audio.len() + latency * n.max(1), 0.0);
    let edge = (f64::from(rate) * EDGE_SECONDS) as usize;
    by_pairs(&padded, n, |st| {
        let mut c = ChainProcessor::new(chain, rate)
            .ok_or("The Voice Chain is empty or bypassed, so there is nothing to apply.")?;
        process_range_with(&mut c, st, skip, frames, edge, &mut |_| true)
            .ok_or_else(|| "Cancelled.".to_string())
    })
    .map(Some)
}
