// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Normalize: the gain that brings audio to a peak, average (RMS) or loudness (LUFS) target,
//! for both sides together or each side alone. The Rust copy of
//! `src/panels/editor/normalize.ts`, tested against `shared-fixtures/normalize.json`.
//! Levels are in dB (LUFS for loudness); `None` means silence.

use crate::js_compat::{js_round, js_to_fixed1};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizeKind {
    Peak,
    Rms,
    Lufs,
}

impl NormalizeKind {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "peak" => Some(Self::Peak),
            "rms" => Some(Self::Rms),
            "lufs" => Some(Self::Lufs),
            _ => None,
        }
    }
}

pub struct KindInfo {
    pub label: &'static str,
    pub unit: &'static str,
    /// What the person types first.
    pub initial: f64,
    pub min: f64,
    pub max: f64,
    pub hint: &'static str,
}

pub fn kind_info(kind: NormalizeKind) -> KindInfo {
    match kind {
        NormalizeKind::Peak => KindInfo {
            label: "Peak level",
            unit: "dB",
            initial: -1.0,
            min: -60.0,
            max: 0.0,
            hint: "The loudest single sample. Good for keeping headroom.",
        },
        NormalizeKind::Rms => KindInfo {
            label: "Average level (RMS)",
            unit: "dB",
            initial: -20.0,
            min: -60.0,
            max: 0.0,
            hint: "The average level of the whole selection. Quiet gaps count, so it is not the same as how loud it sounds.",
        },
        NormalizeKind::Lufs => KindInfo {
            label: "Loudness (LUFS)",
            unit: "LUFS",
            initial: -16.0,
            min: -60.0,
            max: 0.0,
            hint: "How loud it sounds, the number podcast platforms use. -16 is the usual stereo podcast target.",
        },
    }
}

/// What the editor measures about a selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelLevels {
    pub peak: [Option<f64>; 2],
    pub rms: [Option<f64>; 2],
    pub lufs: [Option<f64>; 2],
    pub peak_both: Option<f64>,
    pub rms_both: Option<f64>,
    pub lufs_both: Option<f64>,
}

/// Which part of the audio a level belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Both,
}

/// The level of `kind` for `side`, or `None` when that part is silent.
pub fn level_of(l: &ChannelLevels, kind: NormalizeKind, side: Side) -> Option<f64> {
    let pair = |p: &[Option<f64>; 2], both: Option<f64>| match side {
        Side::Both => both,
        Side::Left => p[0],
        Side::Right => p[1],
    };
    match kind {
        NormalizeKind::Peak => pair(&l.peak, l.peak_both),
        NormalizeKind::Rms => pair(&l.rms, l.rms_both),
        NormalizeKind::Lufs => pair(&l.lufs, l.lufs_both),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizePlan {
    /// Gain for the left and right side, dB. The same number twice when raised together.
    pub gains: [f64; 2],
    pub per_channel: bool,
    /// The highest sample peak after the change, dBFS.
    pub peak_after: Option<f64>,
}

/// The plan, or the reason there is nothing to do.
pub type PlanResult = Result<NormalizePlan, String>;

fn rnd(x: f64) -> f64 {
    js_round(x * 100.0) / 100.0
}

/// The gain that brings the audio to `target`. With `per_channel` each side is measured and
/// raised on its own; a silent side is left alone. Without it both sides share one gain.
pub fn plan_normalize(
    l: &ChannelLevels,
    kind: NormalizeKind,
    target: f64,
    per_channel: bool,
) -> PlanResult {
    let info = kind_info(kind);
    if !target.is_finite() || target < info.min || target > info.max {
        return Err(format!(
            "Enter a target between {} and {} {}.",
            info.min as i64, info.max as i64, info.unit
        ));
    }
    if per_channel {
        let own = [
            level_of(l, kind, Side::Left),
            level_of(l, kind, Side::Right),
        ];
        if own.iter().all(Option::is_none) {
            return Err("The selection is silent, so there is nothing to normalize.".into());
        }
        let gains = own.map(|v| v.map_or(0.0, |v| rnd(target - v)));
        if gains.iter().all(|g| g.abs() < 0.01) {
            return Err("Each side is already at that level.".into());
        }
        if let Some(over) = too_much(gains[0].max(gains[1])) {
            return Err(over);
        }
        let peaks = [0, 1].map(|s| l.peak[s].map(|p| p + gains[s]));
        return Ok(NormalizePlan {
            gains,
            per_channel: true,
            peak_after: highest(&peaks),
        });
    }
    let Some(level) = level_of(l, kind, Side::Both) else {
        return Err("The selection is silent, so there is nothing to normalize.".into());
    };
    let g = rnd(target - level);
    if g.abs() < 0.01 {
        return Err(format!(
            "Already at {} {}.",
            js_to_fixed1(target),
            info.unit
        ));
    }
    if let Some(over) = too_much(g) {
        return Err(over);
    }
    Ok(NormalizePlan {
        gains: [g, g],
        per_channel: false,
        peak_after: l.peak_both.map(|p| p + g),
    })
}

/// One change can add up to 24 dB or take away 96 dB.
fn too_much(g: f64) -> Option<String> {
    if g > 24.0 {
        return Some(format!(
            "That needs {} dB more, and one change can add at most 24 dB. Raise the level in steps, or aim lower.",
            js_to_fixed1(g)
        ));
    }
    if g < -96.0 {
        return Some(format!(
            "That needs {} dB less, and one change can take away at most 96 dB.",
            js_to_fixed1(g)
        ));
    }
    None
}

fn highest(v: &[Option<f64>]) -> Option<f64> {
    v.iter().flatten().copied().reduce(f64::max)
}

/// "-12.3" for a level, "silent" when there is none.
pub fn show(v: Option<f64>) -> String {
    v.map_or_else(|| "silent".to_string(), js_to_fixed1)
}

/// The label for the History panel.
pub fn normalize_label(kind: NormalizeKind, target: f64, per_channel: bool) -> String {
    let info = kind_info(kind);
    format!(
        "Normalize {}to {} {}{}",
        if per_channel { "each side " } else { "" },
        js_to_fixed1(target),
        info.unit,
        if kind == NormalizeKind::Rms {
            " RMS"
        } else {
            ""
        }
    )
}
