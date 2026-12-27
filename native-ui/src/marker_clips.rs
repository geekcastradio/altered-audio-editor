// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Markers attached to a clip: they move with it, in the same undo step, however it was moved. The
//! same rules as `src/panels/markers/marker-attach.ts` and `marker-follow.ts`.

use std::collections::HashMap;

use crate::edits::{apply, revert, Edit};
use crate::multitrack::{DemoClip, DemoMarker, DemoTrack, Master};
use crate::shell::View;

/// Where each clip starts, by the id the session gives it, and how many have that id (the parts of
/// a cut clip share it until the session is written).
fn starts(tracks: &[DemoTrack]) -> HashMap<&str, (f32, usize)> {
    let mut out: HashMap<&str, (f32, usize)> = HashMap::new();
    for c in tracks.iter().flat_map(|t| &t.clips) {
        if !c.more.id.is_empty() {
            let at = out.entry(&c.more.id).or_insert((c.start, 0));
            *at = (at.0.min(c.start), at.1 + 1);
        }
    }
    out
}

/// The markers with those moved whose clip moved. None when none has to.
fn moved(
    before: (&[DemoTrack], &Master),
    after: (&[DemoTrack], &Master),
) -> Option<Vec<DemoMarker>> {
    let (was, now) = (starts(before.0), starts(after.0));
    let mut out = after.1.markers.clone();
    let mut any = false;
    for m in out.iter_mut().filter(|m| !m.clip.is_empty()) {
        let id = m.clip.as_str();
        let (Some(from), Some(to)) = (was.get(id), now.get(id)) else {
            continue;
        };
        // One the edit moved itself is not moved twice.
        let own = before.1.markers.iter().find(|o| o.id == m.id);
        if from.1 != to.1 || from.0 == to.0 || own.is_none_or(|o| o.position != m.position) {
            continue;
        }
        m.position = (m.position + to.0 - from.0).max(0.0);
        any = true;
    }
    any.then_some(out)
}

impl View {
    /// An edit that has been done, with the markers it takes along.
    pub(crate) fn with_markers(&mut self, e: Edit) -> Edit {
        let attached = self.master.markers.iter().any(|m| !m.clip.is_empty());
        if !attached || matches!(e, Edit::Doc { .. } | Edit::Library { .. }) {
            return e;
        }
        let (mut tracks, mut master) = (self.tracks.clone(), self.master.clone());
        revert(&mut tracks, &mut master, &e);
        let Some(markers) = moved((&tracks, &master), (&self.tracks, &self.master)) else {
            return e;
        };
        let label = e.label();
        let out = match e {
            Edit::Session {
                before,
                after,
                label,
            } => {
                let to = after.marked(&markers);
                Edit::Session {
                    before,
                    after: std::sync::Arc::new(to),
                    label,
                }
            }
            _ => Edit::Arrange {
                tracks_before: tracks.into(),
                tracks_after: self.tracks.clone().into(),
                markers_before: master.markers,
                markers_after: markers,
                label,
            },
        };
        apply(&mut self.tracks, &mut self.master, &out);
        out
    }

    /// The clip a marker can be attached to: the one under it, a picked one first.
    fn clip_over(&self, position: f32) -> Option<(usize, usize)> {
        let over = |c: &DemoClip| position >= c.start && position <= c.start + c.length;
        let mut found = self
            .tracks
            .iter()
            .enumerate()
            .flat_map(|(i, t)| t.clips.iter().enumerate().map(move |(j, c)| ((i, j), c)))
            .filter(|(_, c)| over(c))
            .map(|(at, _)| at);
        let picked = self.chosen_clips();
        let first = found.clone().next();
        found.find(|at| picked.contains(at)).or(first)
    }

    /// Whether a marker can be attached to a clip, and whether it is.
    pub(crate) fn marker_clip(&self, m: &DemoMarker) -> (bool, bool) {
        let there = |c: &DemoClip| c.more.id == m.clip;
        let mut all = self.tracks.iter().flat_map(|t| &t.clips);
        let on = !m.clip.is_empty() && all.any(there);
        (self.clip_over(m.position).is_some(), on)
    }

    /// Attaches a marker to the clip under it, or lets it go.
    pub(crate) fn attach_marker(&mut self, id: &str, on: bool) {
        let tracks_before = self.tracks.clone();
        let markers_before = self.master.markers.clone();
        let mut markers_after = markers_before.clone();
        let mut tracks_after = tracks_before.clone();
        let Some(m) = markers_after.iter_mut().find(|m| m.id == id) else {
            return;
        };
        if on {
            let Some(at) = self.clip_over(m.position) else {
                return;
            };
            m.clip = name_clip(&mut tracks_after[at.0].clips[at.1]);
        } else {
            m.clip.clear();
        }
        self.edit(Edit::Arrange {
            tracks_before: tracks_before.into(),
            tracks_after: tracks_after.into(),
            markers_before,
            markers_after,
            label: if on {
                "Attach Marker to Clip"
            } else {
                "Detach Marker from Clip"
            },
        });
    }

    /// With the setting on, new markers over a clip go with it. The clips keep the ids this gives
    /// them whatever becomes of the marker.
    pub(crate) fn attach_new(&mut self, before: &[DemoMarker], after: &mut [DemoMarker]) {
        if !self.attach_markers {
            return;
        }
        for m in after.iter_mut().filter(|m| m.clip.is_empty()) {
            if before.iter().any(|b| b.id == m.id) {
                continue;
            }
            if let Some((i, j)) = self.clip_over(m.position) {
                m.clip = name_clip(&mut self.tracks[i].clips[j]);
            }
        }
    }
}

/// The clip's id, given to it now when it has none: the session is written with it.
pub(crate) fn name_clip(c: &mut DemoClip) -> String {
    if c.more.id.is_empty() {
        c.more.id = uuid::Uuid::new_v4().to_string();
    }
    c.more.id.clone()
}
