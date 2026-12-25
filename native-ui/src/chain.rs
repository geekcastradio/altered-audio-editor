// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Runs one of the app's own built-in effects (the Voice Chain's effects, from its source) over a
//! stretch of audio with the effect's default settings. The effect is picked by the name the
//! Effects menu shows.

use crate::dsp::effects::{build, catalog};
use crate::session::model::EffectSlot;

/// The name of an effect, for the history list.
pub fn effect_name(id: &str) -> Option<&'static str> {
    catalog().iter().find(|e| e.id == id).map(|e| e.name)
}

/// An effect running over audio that arrives a piece at a time, with its delay lined up again (the
/// first frames it gives back are its delay, and are dropped; at the end it is fed silence to let
/// the delayed sound out). One that rings on (a reverb) is cut at the end of the stretch.
pub struct Run {
    fx: Box<dyn crate::dsp::effects::Processor>,
    delay: usize,
    skip: usize,
}

impl Run {
    pub fn new(
        id: &str,
        params: &std::collections::BTreeMap<String, f64>,
        rate: u32,
    ) -> Result<Self, String> {
        Self::of(
            &crate::multitrack::Slot {
                effect: id.to_string(),
                params: params.clone(),
                ..Default::default()
            },
            rate,
        )
    }

    /// The effect of a Voice Chain slot. A plug-in is the one that runs for that slot, so what is
    /// set in its window is heard.
    pub fn of(slot: &crate::multitrack::Slot, rate: u32) -> Result<Self, String> {
        let fx = build(&effect_slot(slot)?, rate).ok_or("This effect cannot run here")?;
        let delay = fx.latency();
        Ok(Self {
            fx,
            delay,
            skip: delay * 2,
        })
    }

    /// Feeds a piece (stereo, interleaved) and gives back what comes out of it; `last` ends the run.
    pub fn feed(&mut self, piece: &[f32], last: bool) -> Vec<f32> {
        let mut work = piece.to_vec();
        if last {
            work.resize(work.len() + self.delay * 2, 0.0);
        }
        for block in work.chunks_mut(4096 * 2) {
            self.fx.process(block);
        }
        let drop = self.skip.min(work.len());
        self.skip -= drop;
        work.drain(..drop);
        work
    }
}

/// A slot as the app's own code takes it.
pub fn effect_slot(slot: &crate::multitrack::Slot) -> Result<EffectSlot, String> {
    serde_json::from_value(serde_json::json!({
        "id": slot.id.0,
        "effect": slot.effect,
        "enabled": slot.enabled,
        "params": slot.params,
        "preset": slot.preset,
        "plugin_state": slot.state,
        "data": slot.data.as_deref(),
    }))
    .map_err(|e| e.to_string())
}

/// The effect as the piece-by-piece changer `WaveDoc::bake` takes.
pub fn running(
    id: &str,
    params: &std::collections::BTreeMap<String, f64>,
    rate: u32,
) -> Result<impl FnMut(&[f32], bool) -> Vec<f32>, String> {
    let mut run = Run::new(id, params, rate)?;
    Ok(move |piece: &[f32], last: bool| run.feed(piece, last))
}

/// Runs the effect `id` with its default settings over stereo, interleaved `audio` at `rate`, in
/// place.
pub fn apply(id: &str, audio: &mut [f32], rate: u32) -> Result<(), String> {
    apply_with(id, &Default::default(), audio, rate)
}

/// The same with settings: values by parameter key (a key left out keeps its default).
pub fn apply_with(
    id: &str,
    params: &std::collections::BTreeMap<String, f64>,
    audio: &mut [f32],
    rate: u32,
) -> Result<(), String> {
    let mut run = Run::new(id, params, rate)?;
    let mut out = run.feed(audio, false);
    out.extend(run.feed(&[], true));
    out.resize(audio.len(), 0.0);
    audio.copy_from_slice(&out);
    Ok(())
}

/// A Voice Chain as the piece-by-piece changer `WaveDoc::bake` takes: each piece goes through the
/// slots that are on and known, first to last. A slot that cannot run (a plug-in that is not
/// installed) is skipped. Plug-ins run in copies of their own, so this can go on while they play.
pub fn chain_running(
    slots: &[crate::multitrack::Slot],
    rate: u32,
) -> impl FnMut(&[f32], bool) -> Vec<f32> {
    let mut runs: Vec<Run> = slots
        .iter()
        .filter(|s| s.enabled)
        .filter_map(|s| crate::plugins::instance::fresh(|| Run::of(s, rate)).ok())
        .collect();
    move |piece: &[f32], last: bool| {
        let mut out = piece.to_vec();
        for r in &mut runs {
            out = r.feed(&out, last);
        }
        out
    }
}
