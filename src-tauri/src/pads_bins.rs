// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Soundboard pads and library bins: the pure rules. The Rust copy of
//! `src/panels/soundboard/soundboard.ts` (pad labels, reading saved pads back,
//! putting a file on a pad) and the pure parts of
//! `src/panels/libraries/bins.ts` (starter bins, badge letters, the default
//! color). Tested against `shared-fixtures/panel-lists.json`.

use crate::js_compat::{is_js_space, js_slice_units, js_trim};
use serde_json::Value;

pub const PAD_COUNT: usize = 9;
const MAX_LABEL: usize = 40;
const MAX_PATH: usize = 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Pad {
    pub path: Option<String>,
    pub label: String,
}

pub fn empty_pad() -> Pad {
    Pad {
        path: None,
        label: String::new(),
    }
}

/// The file name without its folder or extension.
pub fn pad_label(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    };
    js_slice_units(stem, MAX_LABEL)
}

/// Saved pads checked: always nine, each with a path or empty.
pub fn sanitize_pads(raw: &Value) -> Vec<Pad> {
    let list: &[Value] = raw.as_array().map(Vec::as_slice).unwrap_or(&[]);
    (0..PAD_COUNT)
        .map(|i| {
            let Some(p) = list.get(i) else {
                return empty_pad();
            };
            let path = match p.get("path").and_then(Value::as_str) {
                Some(s) if !s.is_empty() && s.encode_utf16().count() <= MAX_PATH => s,
                _ => return empty_pad(),
            };
            let label = match p.get("label").and_then(Value::as_str) {
                Some(l) if !js_trim(l).is_empty() => js_slice_units(js_trim(l), MAX_LABEL),
                _ => pad_label(path),
            };
            Pad {
                path: Some(path.to_string()),
                label,
            }
        })
        .collect()
}

/// The pads with slot `i` holding `path`.
pub fn with_pad(pads: &[Pad], i: usize, path: Option<&str>) -> Vec<Pad> {
    pads.iter()
        .enumerate()
        .map(|(k, p)| match (k == i, path) {
            (true, Some(path)) if !path.is_empty() => Pad {
                path: Some(path.to_string()),
                label: pad_label(path),
            },
            (true, _) => empty_pad(),
            _ => p.clone(),
        })
        .collect()
}

/// A pad played while the session ran: which, when it began, and when the same pad cut it off.
/// In seconds of the session.
#[derive(Debug, Clone, PartialEq)]
pub struct PadHit {
    pub pad: usize,
    pub path: String,
    pub at: f64,
    pub until: Option<f64>,
}

/// Adds a hit. A pad pressed again ends its own earlier sound there.
pub fn add_hit(hits: &mut Vec<PadHit>, pad: usize, path: &str, at: f64) {
    for h in hits.iter_mut() {
        if h.pad == pad && h.until.is_none() && at > h.at {
            h.until = Some(at);
        }
    }
    hits.push(PadHit {
        pad,
        path: path.to_string(),
        at,
        until: None,
    });
}

/// The track names live pads land on: "Soundboard", then "Soundboard 2" when it has no room.
pub fn is_pad_track(name: &str) -> bool {
    name.strip_prefix("Soundboard").is_some_and(|r| {
        r.is_empty()
            || r.strip_prefix(' ')
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

pub fn pad_track_name(have: usize) -> String {
    if have == 0 {
        "Soundboard".into()
    } else {
        format!("Soundboard {}", have + 1)
    }
}

/// Which lane each sound goes on: the first where nothing overlaps it. `lanes` holds what is
/// already on each Soundboard track; a number past its end is a new track.
pub fn pad_lanes(mut lanes: Vec<Vec<(f64, f64)>>, sounds: &[(f64, f64)]) -> Vec<usize> {
    sounds
        .iter()
        .map(|&(from, to)| {
            let free = |l: &Vec<(f64, f64)>| l.iter().all(|&(a, b)| b <= from || a >= to);
            let k = lanes.iter().position(free).unwrap_or_else(|| {
                lanes.push(Vec::new());
                lanes.len() - 1
            });
            lanes[k].push((from, to));
            k
        })
        .collect()
}

/// Palette tokens used for bins and show badges.
pub const PALETTE: [&str; 6] = [
    "--clip-1", "--clip-2", "--clip-3", "--clip-4", "--clip-5", "--clip-6",
];

/// The bins a new show library starts with.
pub const STARTER_BINS: [(&str, Option<&str>); 7] = [
    ("Intro / Outro", Some("--clip-2")),
    ("Ads", Some("--clip-4")),
    ("Promos", Some("--clip-5")),
    ("Clips", Some("--clip-1")),
    ("Music Beds", Some("--clip-3")),
    ("Sound Effects", Some("--clip-6")),
    ("Legal Reads", None),
];

/// Starter bins the library does not have yet, matched by name ignoring case.
pub fn missing_starter_bins(have: &[String]) -> Vec<(&'static str, Option<&'static str>)> {
    let have: std::collections::HashSet<String> =
        have.iter().map(|n| js_trim(n).to_lowercase()).collect();
    STARTER_BINS
        .iter()
        .filter(|(n, _)| !have.contains(&n.to_lowercase()))
        .copied()
        .collect()
}

/// Up to two letters for a show badge: "Morning Show" gives "MS", "SHOWCAST"
/// gives "SH".
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = js_trim(name)
        .split(|c: char| is_js_space(c) || c == '_' || c == '-')
        .filter(|w| !w.is_empty())
        .collect();
    match words.as_slice() {
        [] => "?".to_string(),
        [one] => js_slice_units(one, 2).to_uppercase(),
        [a, b, ..] => {
            let first = |w: &str| w.chars().next().map(String::from).unwrap_or_default();
            (first(a) + &first(b)).to_uppercase()
        }
    }
}

/// A stable palette color for a library that has none set.
pub fn default_color(name: &str) -> &'static str {
    let mut h: u32 = 0;
    for c in name.chars() {
        let mut buf = [0u16; 2];
        let unit = c.encode_utf16(&mut buf)[0] as u32;
        h = h.wrapping_mul(31).wrapping_add(unit);
    }
    PALETTE[(h as usize) % PALETTE.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_played_live_keep_apart() {
        let mut hits = Vec::new();
        add_hit(&mut hits, 0, "a.wav", 1.0);
        add_hit(&mut hits, 1, "b.wav", 2.0);
        add_hit(&mut hits, 0, "a.wav", 3.0);
        let ends: Vec<_> = hits.iter().map(|h| (h.pad, h.at, h.until)).collect();
        assert_eq!(ends, [(0, 1.0, Some(3.0)), (1, 2.0, None), (0, 3.0, None)]);
        let on = pad_lanes(
            vec![vec![(0.0, 100.0)]],
            &[
                (50.0, 150.0),
                (100.0, 120.0),
                (140.0, 160.0),
                (150.0, 200.0),
            ],
        );
        assert_eq!(on, [1, 0, 0, 1]);
        assert!(is_pad_track(&pad_track_name(0)) && is_pad_track(&pad_track_name(1)));
        assert!(!is_pad_track("Soundboard notes") && !is_pad_track("Soundboard "));
    }
}
