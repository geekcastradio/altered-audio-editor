// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the interchange writers (EDL, OTIO) need from a session, as plain values. The command
//! that calls them builds these from the session model, so the writers stay easy to test.

/// The program's version, for the files that say what wrote them. The Rust interface is a package
/// of its own with another number, and is told the program's when it is built.
pub const PROGRAM_VERSION: &str = match option_env!("AAE_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

/// One clip on one track, positions in session samples.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InClip {
    /// Zero-based index of the audio track the clip sits on.
    pub track: usize,
    pub name: String,
    /// Path of the media file, as the session stores it.
    pub path: String,
    /// Where the clip starts on the timeline.
    pub start: u64,
    /// Where in the media file the clip starts.
    pub source_start: u64,
    /// How long the clip plays on the timeline.
    pub length: u64,
    /// Length of the whole media file, when known.
    pub media_length: Option<u64>,
    /// 1.0 for an unstretched clip. Anything else is reported, not carried.
    pub stretch: f64,
    /// Channels in the media file (1 or 2 in practice).
    pub channels: u16,
    /// Clip gain in dB (0.0 for none).
    pub gain_db: f64,
    /// When the level changes over the clip (fades): offset from the clip's start in session
    /// samples, and the level in dB, which already includes `gain_db`. Empty when the level is
    /// steady.
    pub level_points: Vec<(u64, f64)>,
    /// The media file's own sample rate.
    pub media_rate: u32,
    /// Lengths of the fade in and the fade out, in session samples.
    pub fades: (u64, u64),
}

/// The level in dB for a linear gain, floored at -96 dB (silence).
pub fn to_db(gain: f64) -> f64 {
    if gain <= 1e-5 {
        -96.0
    } else {
        20.0 * gain.log10()
    }
}

/// Puts one track's clips on as few lanes as it takes for none to overlap: most formats hold one
/// clip at a time on a track. Clips keep their order in time.
pub fn lanes(clips: &[InClip], track: usize) -> Vec<Vec<&InClip>> {
    let mut mine: Vec<&InClip> = clips
        .iter()
        .filter(|c| c.track == track && c.length > 0)
        .collect();
    mine.sort_by_key(|c| c.start);
    let mut out: Vec<Vec<&InClip>> = Vec::new();
    for c in mine {
        let free = out
            .iter_mut()
            .find(|l| l.last().is_none_or(|p| p.start + p.length <= c.start));
        match free {
            Some(lane) => lane.push(c),
            None => out.push(vec![c]),
        }
    }
    out
}

/// The name of lane `n` (from zero) of a track.
pub fn lane_name(track: &str, n: usize) -> String {
    if n == 0 {
        track.to_string()
    } else {
        format!("{track} {}", n + 1)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InMarker {
    pub name: String,
    pub start: u64,
    /// Zero for a point marker.
    pub length: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InSession {
    pub title: String,
    pub sample_rate: u32,
    pub track_names: Vec<String>,
    pub clips: Vec<InClip>,
    pub markers: Vec<InMarker>,
}

/// What a run of level points says about a clip: the steady level (linear, 1.0 is no change) and
/// the length of a fade in and a fade out, in seconds. Points are `(seconds from the clip's start,
/// linear level)`. Returns `None` when they are not just fades: more than a fade up at the start
/// and a fade down at the end.
pub fn fades_from_points(points: &[(f64, f64)], length: f64) -> Option<(f64, f64, f64)> {
    let mut p: Vec<(f64, f64)> = points.to_vec();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    let top = p.iter().map(|x| x.1).fold(0.0f64, f64::max);
    if top <= 0.0 || p.len() < 2 {
        return None;
    }
    let near = |v: f64| v >= top * 0.98;
    let low = |v: f64| v <= top * 0.03;
    let mut fade_in = 0.0;
    let mut fade_out = 0.0;
    let first_full = p.iter().position(|x| near(x.1))?;
    if first_full > 0 {
        if !low(p[0].1) {
            return None;
        }
        fade_in = p[first_full].0 - p[0].0;
    }
    let last_full = p.iter().rposition(|x| near(x.1))?;
    if last_full + 1 < p.len() {
        let end = p[p.len() - 1];
        if !low(end.1) {
            return None;
        }
        fade_out = end.0 - p[last_full].0;
    }
    // Anything between the two full-level ends must stay at full level.
    if p[first_full..=last_full].iter().any(|x| !near(x.1)) {
        return None;
    }
    Some((top, fade_in.clamp(0.0, length), fade_out.clamp(0.0, length)))
}
