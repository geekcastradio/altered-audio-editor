// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Runs one of the app's own built-in effects (the Voice Chain's effects, from its source) over a
//! stretch of audio with the effect's default settings. The effect is picked by the name the
//! Effects menu shows.

use crate::dsp::effects::{build, catalog};
use crate::session::model::EffectSlot;

/// The id of the effect the menu item named `label` stands for.
pub fn effect_id(label: &str) -> Option<&'static str> {
    let all = catalog();
    let label = label.trim_end_matches("...");
    all.iter()
        .find(|e| e.name == label)
        .or_else(|| {
            all.iter()
                .find(|e| label.starts_with(e.name) || e.name.starts_with(label))
        })
        .map(|e| e.id)
}

/// The name of an effect, for the history list.
pub fn effect_name(id: &str) -> Option<&'static str> {
    catalog().iter().find(|e| e.id == id).map(|e| e.name)
}

/// Runs the effect `id` with its default settings over stereo, interleaved `audio` at `rate`, in
/// place. An effect that delays its sound is lined up again, and one that rings on (a reverb)
/// is cut at the end of the stretch.
pub fn apply(id: &str, audio: &mut [f32], rate: u32) -> Result<(), String> {
    let slot: EffectSlot = serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::new_v4().to_string(),
        "effect": id,
        "enabled": true,
        "params": {},
        "preset": null,
    }))
    .map_err(|e| e.to_string())?;
    let mut fx = build(&slot, rate).ok_or("This effect cannot run here")?;
    let delay = fx.latency();
    // Run a little past the end so the delayed sound comes out, then drop the delay at the start.
    let mut work = Vec::with_capacity(audio.len() + delay * 2);
    work.extend_from_slice(audio);
    work.resize(audio.len() + delay * 2, 0.0);
    for block in work.chunks_mut(4096 * 2) {
        fx.process(block);
    }
    audio.copy_from_slice(&work[delay * 2..delay * 2 + audio.len()]);
    Ok(())
}

#[cfg(test)]
mod tests {
    // The effects are built only outside unit tests (see lib.rs); the checks are in tests/chain.rs.
}
