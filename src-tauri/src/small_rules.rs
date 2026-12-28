// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Small interface rules, copied to Rust and tested against `shared-fixtures/small-rules.json`:
//! level meter scales and direction (`src/panels/levels/scale.ts`, `orientation.ts`), Open Recent
//! order (`src/app/recent-order.ts`), session length text (`src/panels/files/session-row.ts`),
//! backup size and restore wording (`src/app/session-backups.ts`) and where imported audio lands
//! (`src/app/place-track.ts`). Paths in Open Recent are matched on ASCII extensions.

use crate::clip_math::clip_end;
use crate::isolated_clips::ClipIn;
use crate::js_compat::{js_number_to_string, js_round, js_to_fixed};

/// The scale marks under or beside a level meter that reaches `range` dB below full scale.
pub fn meter_ticks(range: f64) -> Vec<f64> {
    let v: &[f64] = if range == 24.0 {
        &[-24.0, -18.0, -12.0, -9.0, -6.0, -3.0, 0.0]
    } else if range == 48.0 {
        &[-48.0, -36.0, -24.0, -18.0, -12.0, -6.0, -3.0, 0.0]
    } else if range == 72.0 {
        &[-72.0, -60.0, -48.0, -36.0, -24.0, -12.0, -6.0, 0.0]
    } else if range == 96.0 {
        &[-96.0, -84.0, -72.0, -60.0, -48.0, -36.0, -24.0, -12.0, 0.0]
    } else if range == 120.0 {
        &[-120.0, -96.0, -72.0, -48.0, -24.0, -12.0, 0.0]
    } else {
        &[
            -60.0, -48.0, -36.0, -24.0, -18.0, -12.0, -9.0, -6.0, -3.0, 0.0,
        ]
    };
    v.to_vec()
}

/// Where a level sits along a meter that reaches `range` dB down, as a percentage.
pub fn meter_pos(db: f64, range: f64) -> f64 {
    (((db + range) / range) * 100.0).clamp(0.0, 100.0)
}

/// The menu text for a meter depth.
pub fn range_label(range: f64) -> String {
    format!("-{} dB", js_number_to_string(range))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

const TURN: f64 = 1.2;

/// Which way the Levels meters run. A panel close to square keeps its current direction.
pub fn levels_orientation(width: f64, height: f64, previous: Orientation) -> Orientation {
    // Zero, negative and not-a-number sizes keep the previous direction.
    if width.is_nan() || height.is_nan() || width <= 0.0 || height <= 0.0 {
        return previous;
    }
    if height > width * TURN {
        Orientation::Vertical
    } else if width > height * TURN {
        Orientation::Horizontal
    } else {
        previous
    }
}

fn is_session(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [
        ".altaudio",
        ".ses",
        ".sesx",
        ".ptx",
        ".rpp",
        ".aup3",
        ".aup4",
        ".otio",
        ".fcpxml",
        ".dawproject",
        ".aaf",
    ]
    .iter()
    .any(|e| lower.ends_with(e))
}

/// Open Recent with the sessions first and the audio files after them, each group keeping its order.
pub fn order_recent(paths: &[String]) -> Vec<String> {
    let mut out: Vec<String> = paths.iter().filter(|p| is_session(p)).cloned().collect();
    out.extend(paths.iter().filter(|p| !is_session(p)).cloned());
    out
}

/// How many entries come before the divider, or 0 when there is nothing to divide.
pub fn recent_break_after(ordered: &[String]) -> usize {
    let sessions = ordered.iter().filter(|p| is_session(p)).count();
    if sessions > 0 && sessions < ordered.len() {
        sessions
    } else {
        0
    }
}

/// Seconds as m:ss.mmm (or h:mm:ss.mmm).
pub fn session_duration(seconds: f64) -> String {
    let ms = js_round(seconds * 1000.0).max(0.0) as u64;
    let h = ms / 3_600_000;
    let m = (ms % 3_600_000) / 60_000;
    let sec = (ms % 60_000) / 1000;
    let frac = ms % 1000;
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}.{frac:03}")
    } else {
        format!("{m}:{sec:02}.{frac:03}")
    }
}

/// A backup file's size in plain words.
pub fn backup_size(bytes: f64) -> String {
    if bytes >= 1024.0 * 1024.0 {
        let mb: f64 = js_to_fixed(bytes / (1024.0 * 1024.0), 1)
            .parse()
            .unwrap_or(0.0);
        format!("{} MB", js_number_to_string(mb))
    } else {
        format!(
            "{} KB",
            js_number_to_string(js_round(bytes / 1024.0).max(1.0))
        )
    }
}

/// The note shown before a restore goes ahead.
pub fn restore_warning(name: &str, unsaved: bool) -> String {
    let keep = format!(
        "The file \"{name}\" is kept in the Backups folder as a \"before restore\" copy first, so nothing is lost."
    );
    if unsaved {
        format!("{keep} Changes you have not saved are not part of that copy and will be lost.")
    } else {
        keep
    }
}

/// A track as far as placing audio is concerned.
#[derive(Debug, Clone)]
pub struct PlaceTrack {
    pub id: String,
    pub midi: bool,
    pub clips: Vec<ClipIn>,
}

/// The audio tracks, top to bottom, with nothing playing between `start` and `start + length`.
pub fn tracks_with_room(
    tracks: &[PlaceTrack],
    session_rate: f64,
    start: f64,
    length: f64,
) -> Vec<String> {
    let end = start + length.max(1.0);
    tracks
        .iter()
        .filter(|t| {
            !t.midi
                && !t.clips.iter().any(|c| {
                    c.span.start < end && clip_end(&c.span, c.media_rate, session_rate) > start
                })
        })
        .map(|t| t.id.clone())
        .collect()
}

/// Side by side: where each of several files starting at `start` goes. None means a new track.
pub fn side_by_side_targets(
    tracks: &[PlaceTrack],
    session_rate: f64,
    first: Option<&str>,
    start: f64,
    lengths: &[f64],
) -> Vec<Option<String>> {
    let audio: Vec<&str> = tracks
        .iter()
        .filter(|t| !t.midi)
        .map(|t| t.id.as_str())
        .collect();
    let mut out: Vec<Option<String>> = Vec::new();
    let mut after: i64 = -1;
    for (k, len) in lengths.iter().enumerate() {
        let room = tracks_with_room(tracks, session_rate, start, *len);
        let used: Vec<&String> = out.iter().flatten().collect();
        let mut pick: Option<String> = None;
        match first {
            Some(f) if k == 0 && audio.contains(&f) => pick = Some(f.to_string()),
            _ => {
                let mut i = after + 1;
                while (i as usize) < audio.len() {
                    let id = audio[i as usize];
                    if room.iter().any(|r| r == id) && !used.iter().any(|u| u.as_str() == id) {
                        pick = Some(id.to_string());
                        break;
                    }
                    i += 1;
                }
            }
        }
        if let Some(p) = &pick {
            after = audio
                .iter()
                .position(|a| a == p)
                .map_or(after, |x| x as i64);
        }
        out.push(pick);
    }
    out
}
