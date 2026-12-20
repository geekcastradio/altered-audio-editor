// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Finding the clip a marker attaches to, and whether it is still there. The Rust copy of
//! `src/panels/markers/marker-attach.ts`, tested against `shared-fixtures/marker-attach.json`.
//! The caller gives each clip's end on the timeline (the interface already works that out),
//! with the clips in track order, then clip order. The rule for ops inside batches stays with
//! the command stack; this holds the clip choice itself.

use std::collections::HashSet;

/// One clip as the attach rule sees it, in session samples.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachClip {
    pub id: String,
    pub start: f64,
    pub end: f64,
}

/// The clip a marker at `position` can attach to: the one under it, a preferred (selected)
/// clip first, otherwise the first clip found in track order. Both edges count as under.
pub fn clip_for_marker(
    clips: &[AttachClip],
    position: f64,
    preferred: &HashSet<String>,
) -> Option<String> {
    let mut found: Option<&AttachClip> = None;
    for c in clips {
        if position < c.start || position > c.end {
            continue;
        }
        if preferred.contains(&c.id) {
            return Some(c.id.clone());
        }
        found.get_or_insert(c);
    }
    found.map(|c| c.id.clone())
}

/// Whether the marker's clip is still in the session.
pub fn attached_clip(clips: &[AttachClip], clip_id: Option<&str>) -> bool {
    match clip_id {
        Some(id) if !id.is_empty() => clips.iter().any(|c| c.id == id),
        _ => false,
    }
}

/// For new markers `(position, existing clip id)`, the clip each one ends up with. With the
/// setting off, nothing changes. A marker that already carries a clip, or sits over none, is
/// left as it is.
pub fn attach_new_markers(
    clips: &[AttachClip],
    markers: &[(f64, Option<String>)],
    on: bool,
    preferred: &HashSet<String>,
) -> Vec<Option<String>> {
    markers
        .iter()
        .map(|(position, existing)| {
            if !on || existing.as_deref().is_some_and(|s| !s.is_empty()) {
                return existing.clone();
            }
            clip_for_marker(clips, *position, preferred).or_else(|| existing.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(id: &str, start: f64, end: f64) -> AttachClip {
        AttachClip {
            id: id.into(),
            start,
            end,
        }
    }

    #[test]
    fn first_clip_wins_unless_one_is_preferred() {
        let clips = [clip("a", 0.0, 100.0), clip("b", 50.0, 150.0)];
        let none = HashSet::new();
        assert_eq!(clip_for_marker(&clips, 75.0, &none).as_deref(), Some("a"));
        let pref: HashSet<String> = ["b".to_string()].into();
        assert_eq!(clip_for_marker(&clips, 75.0, &pref).as_deref(), Some("b"));
        assert_eq!(clip_for_marker(&clips, 150.0, &none).as_deref(), Some("b"));
        assert_eq!(clip_for_marker(&clips, 151.0, &none), None);
    }
}
