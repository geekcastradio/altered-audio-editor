// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Markers that follow their clip. A marker with a clip moves by the same amount as that clip
//! whenever an edit changes the clip's start, so the two stay in sync through drags, nudges,
//! ripple deletes and pastes. The Rust copy of `followMarkers` in
//! `src/panels/markers/marker-follow.ts`, tested against `shared-fixtures/marker-follow.json`.
//!
//! It works on the few facts the rule needs. The caller wraps the moves it returns into the
//! edit as one extra `set_markers` step inside a batch, as the TypeScript does.

use std::collections::{HashMap, HashSet};

/// The parts of an edit this rule reads, with batches opened up.
#[derive(Debug, Clone, PartialEq)]
pub enum FollowOp {
    /// Clip changes: clip id and the new start, if the change has one.
    SetClips(Vec<(String, Option<f64>)>),
    /// Marker changes: marker id and the new position, if the change has one.
    SetMarkers(Vec<(String, Option<f64>)>),
    Batch(Vec<FollowOp>),
    /// Any other edit.
    Other,
}

/// A marker as the rule sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct FollowMarker {
    pub id: String,
    /// The clip the marker follows; empty or `None` for none.
    pub clip_id: Option<String>,
    pub position: f64,
}

/// A marker move to add to the edit.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerMove {
    pub id: String,
    pub position: f64,
}

fn clip_moves(op: &FollowOp, into: &mut HashMap<String, f64>) {
    match op {
        FollowOp::SetClips(changes) => {
            for (id, start) in changes {
                if let Some(s) = start {
                    into.insert(id.clone(), *s);
                }
            }
        }
        FollowOp::Batch(ops) => ops.iter().for_each(|o| clip_moves(o, into)),
        _ => {}
    }
}

/// Marker ids an edit already moves itself, so a marker is never moved twice.
fn moved_by(op: &FollowOp, into: &mut HashSet<String>) {
    match op {
        FollowOp::SetMarkers(changes) => {
            for (id, position) in changes {
                if position.is_some() {
                    into.insert(id.clone());
                }
            }
        }
        FollowOp::Batch(ops) => ops.iter().for_each(|o| moved_by(o, into)),
        _ => {}
    }
}

/// The marker moves an edit calls for, or `None` when it needs none. `clip_starts` is every
/// clip's start in the session, by clip id.
pub fn follow_markers(
    clip_starts: &HashMap<String, f64>,
    markers: &[FollowMarker],
    op: &FollowOp,
) -> Option<Vec<MarkerMove>> {
    let has_follower = |m: &FollowMarker| m.clip_id.as_deref().is_some_and(|c| !c.is_empty());
    if !markers.iter().any(has_follower) {
        return None;
    }
    let mut moves = HashMap::new();
    clip_moves(op, &mut moves);
    if moves.is_empty() {
        return None;
    }
    let mut already = HashSet::new();
    moved_by(op, &mut already);
    let mut changes = Vec::new();
    for m in markers {
        let Some(clip) = m.clip_id.as_deref().filter(|c| !c.is_empty()) else {
            continue;
        };
        if already.contains(&m.id) {
            continue;
        }
        let (Some(to), Some(from)) = (moves.get(clip), clip_starts.get(clip)) else {
            continue;
        };
        if to == from {
            continue;
        }
        changes.push(MarkerMove {
            id: m.id.clone(),
            position: (m.position + (to - from)).max(0.0),
        });
    }
    (!changes.is_empty()).then_some(changes)
}
