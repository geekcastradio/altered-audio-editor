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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::model::EffectSlot;

    fn gain_chain(db: f64) -> EffectChain {
        let mut c = EffectChain::default();
        c.slots.push(EffectSlot {
            id: crate::session::model::new_id(),
            effect: "altaudio.gain".into(),
            enabled: true,
            params: [("gain".to_string(), db)].into_iter().collect(),
            preset: None,
            sidechain: None,
            plugin_state: None,
            data: None,
            position: None,
        });
        c
    }

    #[test]
    fn a_range_runs_through_the_chain_and_an_empty_chain_leaves_it_alone() {
        let rate = 48_000u32;
        let tone: Vec<f32> = (0..rate as usize * 2)
            .flat_map(|i| {
                let v = (i as f32 * 0.05).sin() * 0.1;
                [v, v]
            })
            .collect();
        let (skip, frames) = (12_000usize, 48_000usize);
        // +6 dB roughly doubles the stretch, and only that stretch comes back.
        let out = chain_over_range(&gain_chain(6.0), &tone, 2, rate, skip, frames)
            .unwrap()
            .expect("an active chain");
        assert_eq!(out.len(), frames * 2);
        let mid = frames / 2;
        let (a, b) = (tone[(skip + mid) * 2], out[mid * 2]);
        assert!((b / a - 1.995).abs() < 0.02, "{a} became {b}");
        // Mono runs through both sides and back.
        let mono: Vec<f32> = tone.iter().step_by(2).copied().collect();
        let m = chain_over_range(&gain_chain(6.0), &mono, 1, rate, skip, frames)
            .unwrap()
            .unwrap();
        assert_eq!(m.len(), frames);
        // No slots, or a bypassed chain, changes nothing.
        let empty = EffectChain::default();
        assert!(chain_over_range(&empty, &tone, 2, rate, skip, frames)
            .unwrap()
            .is_none());
        let mut off = gain_chain(6.0);
        off.enabled = false;
        assert!(chain_over_range(&off, &tone, 2, rate, skip, frames)
            .unwrap()
            .is_none());
    }

    #[test]
    fn multichannel_audio_runs_a_pair_at_a_time() {
        // Three channels, two frames: pairs 1-2 and 3 (with silence beside it).
        let audio = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut calls = 0;
        let out = by_pairs(&audio, 3, |st| {
            calls += 1;
            Ok(st.iter().map(|v| v * 10.0).collect())
        })
        .unwrap();
        assert_eq!(calls, 2, "a fresh run for each pair");
        assert_eq!(out, vec![10.0, 20.0, 30.0, 40.0, 50.0, 60.0]);
        // Mono goes through both sides and back.
        let mono = by_pairs(&[0.5, 0.25], 1, |st| Ok(st.to_vec())).unwrap();
        assert_eq!(mono, vec![0.5, 0.25]);
    }

    #[test]
    fn processes_the_range_and_blends_at_the_edges() {
        let mut c = ChainProcessor::new(&gain_chain(-6.0206), 48_000).unwrap();
        let audio = vec![1.0f32; 300 * 2];
        let out = process_range(&mut c, &audio, 100, 100, 10);
        assert_eq!(out.len(), 200);
        assert!((out[0] - 1.0).abs() < 1e-6, "starts as it was");
        assert!((out[100] - 0.5).abs() < 1e-3, "middle is processed");
        assert!((out[199] - 1.0).abs() < 0.06, "ends close to as it was");
    }

    #[test]
    fn look_ahead_is_trimmed_so_audio_stays_in_place() {
        let mut lim = EffectChain::default();
        lim.slots.push(EffectSlot {
            id: crate::session::model::new_id(),
            effect: "altaudio.limiter".into(),
            enabled: true,
            params: [("ceiling".to_string(), 0.0), ("lookahead".to_string(), 5.0)]
                .into_iter()
                .collect(),
            preset: None,
            sidechain: None,
            plugin_state: None,
            data: None,
            position: None,
        });
        let mut c = ChainProcessor::new(&lim, 48_000).unwrap();
        let lat = c.latency();
        assert!(lat > 0);
        // A click 50 frames into the range.
        let warm = 1_000;
        let frames = 2_000;
        let mut audio = vec![0f32; (warm + frames + lat) * 2];
        audio[(warm + 50) * 2] = 0.5;
        let out = process_range(&mut c, &audio, warm, frames, 0);
        let at = out.iter().step_by(2).position(|v| v.abs() > 0.4);
        assert_eq!(at, Some(50));
    }
}
