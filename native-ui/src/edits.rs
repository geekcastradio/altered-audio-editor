// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The edits the native window can make to the tracks it shows, each with its undo. They are
//! recorded in the app's own history bookkeeping (`undo_history`), so undo, redo and the
//! merging of quick edits follow the same rules as the web interface. The edits act on the
//! window's copy of the session only: nothing is written to a file.

use std::sync::Arc;

use crate::kept::{Base, Kept};
use crate::multitrack::{DemoClip, DemoTrack};

/// What the window shows at a point in the history.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub name: String,
    pub rate: u32,
    tracks: Kept,
    /// Without its session file, which is in `base`.
    master: crate::multitrack::Master,
    base: Base,
}

impl Snapshot {
    /// The same without its video.
    pub fn drop_video(&mut self) {
        self.master.video = None;
    }

    pub fn new(
        name: String,
        rate: u32,
        tracks: Vec<DemoTrack>,
        mut master: crate::multitrack::Master,
    ) -> Self {
        let base = master.base.take().into();
        Self {
            name,
            rate,
            tracks: tracks.into(),
            master,
            base,
        }
    }

    pub fn tracks(&self) -> Vec<DemoTrack> {
        self.tracks.tracks()
    }

    pub fn master(&self) -> crate::multitrack::Master {
        crate::multitrack::Master {
            base: self.base.session(),
            ..self.master.clone()
        }
    }

    /// The same with other markers.
    pub fn marked(&self, markers: &[crate::multitrack::DemoMarker]) -> Self {
        let mut to = self.clone();
        to.master.markers = markers.to_vec();
        to
    }

    fn bytes(&self) -> usize {
        self.tracks.bytes() + self.base.bytes()
    }
}

/// One recorded edit, with what it needs to be undone and done again.
#[derive(Clone, Debug)]
// What is large in one is shared with the step before it (`Edit::share`).
#[allow(clippy::large_enum_variant)]
pub enum Edit {
    /// A header or Mixer button: the track and 0 for M, 1 for S, 2 for R.
    Toggle { track: usize, which: usize },
    /// A fader or knob: from and to, in dB.
    Volume { track: usize, from: f32, to: f32 },
    /// A knob: from and to.
    Dial {
        dial: crate::dials::Dial,
        from: f32,
        to: f32,
    },
    /// An edit made by the app's own session operations: everything the window shows, before and
    /// after.
    Session {
        before: std::sync::Arc<Snapshot>,
        after: std::sync::Arc<Snapshot>,
        label: &'static str,
    },
    /// How the tracks' rows show, and what else their headers set.
    Rows {
        before: Vec<crate::rows::RowLook>,
        after: Vec<crate::rows::RowLook>,
        label: &'static str,
    },
    /// A library changed. It is not of the session: what an undo or a redo puts back waits in
    /// `Master::libraries` for the window to write.
    Library {
        dir: std::path::PathBuf,
        before: std::sync::Arc<serde_json::Value>,
        after: std::sync::Arc<serde_json::Value>,
        label: &'static str,
    },
    /// The order of the playlist's range markers, by marker id.
    Playlist {
        before: Vec<String>,
        after: Vec<String>,
        label: &'static str,
    },
    /// A clip removed from a track.
    DeleteClip {
        track: usize,
        index: usize,
        clip: DemoClip,
    },
    /// A clip cut in two at a time (seconds on the timeline); `orig` is the clip before.
    SplitClip {
        track: usize,
        index: usize,
        orig: DemoClip,
        at: f32,
    },
    /// A clip moved along its track: its start from and to, in seconds.
    MoveClip {
        track: usize,
        index: usize,
        from: f32,
        to: f32,
    },
    /// A clip put on a track (an audio file dropped on it).
    AddClip {
        track: usize,
        index: usize,
        clip: DemoClip,
    },
    /// A track's Voice Chain changed: the slots before and after.
    Chain {
        track: usize,
        /// A clip's chain (its place on the track) instead of the track's.
        clip: Option<usize>,
        before: Vec<crate::multitrack::Slot>,
        after: Vec<crate::multitrack::Slot>,
        levels_before: crate::multitrack::Levels,
        levels_after: crate::multitrack::Levels,
        label: &'static str,
    },
    /// Another step that takes the session's video with it, or brings one.
    WithVideo {
        edit: Box<Edit>,
        before: Option<crate::multitrack::SessionVideo>,
        after: Option<crate::multitrack::SessionVideo>,
    },
    /// The session's video opened, moved or removed.
    Video {
        before: Option<crate::multitrack::SessionVideo>,
        after: Option<crate::multitrack::SessionVideo>,
        label: &'static str,
    },
    /// The markers changed: the whole list before and after.
    Markers {
        before: Vec<crate::multitrack::DemoMarker>,
        after: Vec<crate::multitrack::DemoMarker>,
        label: &'static str,
    },
    /// Several clips and markers changed at once (a QuickPass fix): everything before and after.
    Arrange {
        tracks_before: Kept,
        tracks_after: Kept,
        markers_before: Vec<crate::multitrack::DemoMarker>,
        markers_after: Vec<crate::multitrack::DemoMarker>,
        label: &'static str,
    },
    /// A track added at a place in the list.
    AddTrack { index: usize, track: DemoTrack },
    /// A track taken out of the list (with its clips).
    DeleteTrack { index: usize, track: DemoTrack },
    /// A clip replaced by another that plays processed audio (an effect run on the clip).
    SwapClip {
        track: usize,
        index: usize,
        before: DemoClip,
        after: DemoClip,
        label: &'static str,
    },
    /// An edit of the open file in the Waveform editor: the file's session before and after.
    Doc {
        before: std::sync::Arc<serde_json::Value>,
        after: std::sync::Arc<serde_json::Value>,
        /// The audio under the clips before and after, when the edit changed the audio itself
        /// (Invert, Reverse): it then starts the file over as one clip.
        src_before: Option<crate::audio::Audio>,
        src_after: Option<crate::audio::Audio>,
        label: &'static str,
    },
}

impl Edit {
    /// Makes this step hold only what it changed: its two sides share what is the same in both, and
    /// the first shares with `last`, what the step before it left. Gives what this one leaves.
    pub fn share(&mut self, last: Option<&(Kept, Base)>) -> Option<(Kept, Base)> {
        match self {
            Edit::WithVideo { edit, .. } => edit.share(last),
            Edit::Arrange {
                tracks_before,
                tracks_after,
                ..
            } => {
                if let Some((l, _)) = last {
                    tracks_before.share(l);
                }
                tracks_after.share(tracks_before);
                let base = last.map(|l| l.1.clone()).unwrap_or_default();
                Some((tracks_after.clone(), base))
            }
            Edit::Session { before, after, .. } => {
                let (b, a) = (Arc::make_mut(before), Arc::make_mut(after));
                if let Some((tracks, base)) = last {
                    b.tracks.share(tracks);
                    b.base.share(base);
                }
                a.tracks.share(&b.tracks);
                a.base.share(&b.base);
                Some((a.tracks.clone(), a.base.clone()))
            }
            _ => None,
        }
    }

    /// Packs what is seldom looked at again, once the step is not one of the newest.
    pub fn pack(&self) {
        if let Edit::Session { before, after, .. } = self {
            before.base.pack();
            after.base.pack();
        }
    }

    /// About how much memory only this step takes, and how much of the drive (long audio an effect
    /// made).
    pub fn weight(&self) -> (usize, usize) {
        match self {
            Edit::WithVideo { edit, .. } => edit.weight(),
            Edit::Arrange {
                tracks_before,
                tracks_after,
                ..
            } => (tracks_before.bytes() + tracks_after.bytes(), 0),
            // What a step begins with is what the one before it left.
            Edit::Session { before, after, .. } => (before.tracks.bytes() + after.bytes(), 0),
            Edit::Doc {
                src_before: Some(b),
                src_after: Some(a),
                ..
            } if !a.same(b) => a.weight(),
            _ => (256, 0),
        }
    }

    /// The name the History list and the Edit menu show.
    pub fn label(&self) -> &'static str {
        match self {
            Edit::Toggle { which: 0, .. } => "Mute Track",
            Edit::Toggle { which: 1, .. } => "Solo Track",
            Edit::Toggle { which: 3, .. } => "Track Mono",
            Edit::Toggle { .. } => "Arm Track",
            Edit::Dial { dial, .. } => dial.label(),
            Edit::Playlist { label, .. }
            | Edit::Rows { label, .. }
            | Edit::Library { label, .. } => label,
            Edit::Session { label, .. } => label,
            Edit::Volume { .. } => "Track Volume",
            Edit::WithVideo { edit, .. } => edit.label(),
            Edit::DeleteClip { .. } => "Delete Clip",
            Edit::SplitClip { .. } => "Split Clip",
            Edit::MoveClip { .. } => "Move Clip",
            Edit::AddClip { .. } => "Add Clip",
            Edit::Chain { label, .. } => label,
            Edit::Markers { label, .. }
            | Edit::Arrange { label, .. }
            | Edit::Video { label, .. } => label,
            Edit::AddTrack { .. } => "Add Track",
            Edit::DeleteTrack { .. } => "Delete Track",
            Edit::SwapClip { label, .. } => label,
            Edit::Doc { label, .. } => label,
        }
    }
}

fn toggle(t: &mut DemoTrack, which: usize) {
    match which {
        0 => t.muted = !t.muted,
        1 => t.solo = !t.solo,
        3 => t.mono = !t.mono,
        _ => t.armed = !t.armed,
    }
}

/// Runs `change` on the tracks. A track shown with its layers unfolded stays so: how it shows is no
/// part of an edit. It is found again by its name, or by its place when that is what changed.
fn keeping_layers(tracks: &mut Vec<DemoTrack>, change: impl FnOnce(&mut Vec<DemoTrack>)) {
    let nth = |all: &[DemoTrack], i: usize| {
        let same = all[..i].iter().filter(|t| t.name == all[i].name);
        (all[i].name.clone(), same.count())
    };
    let open: Vec<_> = (0..tracks.len())
        .filter(|i| tracks[*i].row.unfolded)
        .map(|i| (i, nth(tracks, i)))
        .collect();
    change(tracks);
    let now: Vec<_> = (0..tracks.len()).map(|i| nth(tracks, i)).collect();
    for t in tracks.iter_mut() {
        t.row.unfolded = false;
    }
    for (i, who) in open {
        let at = now.iter().position(|n| *n == who).unwrap_or(i);
        if let Some(t) = tracks.get_mut(at) {
            t.row.unfolded = true;
        }
    }
}

/// Does the edit.
pub fn apply(tracks: &mut Vec<DemoTrack>, master: &mut crate::multitrack::Master, e: &Edit) {
    keeping_layers(tracks, |tracks| apply_to(tracks, master, e));
}

/// Takes the edit back.
pub fn revert(tracks: &mut Vec<DemoTrack>, master: &mut crate::multitrack::Master, e: &Edit) {
    keeping_layers(tracks, |tracks| revert_to(tracks, master, e));
}

fn apply_to(tracks: &mut Vec<DemoTrack>, master: &mut crate::multitrack::Master, e: &Edit) {
    match e {
        Edit::Toggle { track, which } => {
            if let Some(t) = tracks.get_mut(*track) {
                toggle(t, *which);
            }
        }
        Edit::Dial { dial, to, .. } => dial.set(tracks, master, *to),
        Edit::Session { after, .. } => {
            *tracks = after.tracks();
            *master = after.master();
        }
        Edit::Rows { after, .. } => put_rows(tracks, after),
        Edit::Playlist { after, .. } => master.playlist.clone_from(after),
        Edit::Library { dir, after, .. } => master.libraries.push((dir.clone(), after.clone())),
        Edit::Volume { track, to, .. } => {
            if let Some(t) = tracks.get_mut(*track) {
                t.volume_db = *to;
            }
        }
        Edit::DeleteClip { track, index, .. } => {
            if let Some(t) = tracks.get_mut(*track) {
                if *index < t.clips.len() {
                    t.clips.remove(*index);
                }
            }
        }
        Edit::SplitClip {
            track,
            index,
            orig,
            at,
        } => {
            if let Some(t) = tracks.get_mut(*track) {
                if *index < t.clips.len() {
                    let (a, b) = split(orig, *at);
                    t.clips[*index] = a;
                    t.clips.insert(*index + 1, b);
                }
            }
        }
        Edit::MoveClip {
            track, index, to, ..
        } => {
            if let Some(c) = tracks.get_mut(*track).and_then(|t| t.clips.get_mut(*index)) {
                c.start = *to;
            }
        }
        Edit::AddClip { track, index, clip } => {
            if let Some(t) = tracks.get_mut(*track) {
                t.clips.insert((*index).min(t.clips.len()), clip.clone());
            }
        }
        Edit::SwapClip {
            track,
            index,
            after,
            ..
        } => {
            if let Some(c) = tracks.get_mut(*track).and_then(|t| t.clips.get_mut(*index)) {
                *c = after.clone();
            }
        }
        Edit::Chain {
            track,
            clip,
            after,
            levels_after,
            ..
        } => {
            let found = crate::multitrack::chain_mut(tracks, master, *track, *clip);
            if let Some((chain, levels)) = found {
                *chain = after.clone();
                *levels = *levels_after;
            }
        }
        Edit::Markers { after, .. } => master.markers = after.clone(),
        Edit::WithVideo { edit, after, .. } => {
            apply(tracks, master, edit);
            master.video = after.clone();
        }
        Edit::Video { after, .. } => master.video = after.clone(),
        Edit::Arrange {
            tracks_after,
            markers_after,
            ..
        } => {
            *tracks = tracks_after.tracks();
            master.markers.clone_from(markers_after);
        }
        Edit::AddTrack { index, track } => {
            tracks.insert((*index).min(tracks.len()), track.clone());
        }
        Edit::DeleteTrack { index, .. } => {
            if *index < tracks.len() {
                tracks.remove(*index);
            }
        }
        // The Waveform editor's file is changed by the view, which owns its session.
        Edit::Doc { .. } => {}
    }
}

fn revert_to(tracks: &mut Vec<DemoTrack>, master: &mut crate::multitrack::Master, e: &Edit) {
    match e {
        Edit::Toggle { track, which } => {
            if let Some(t) = tracks.get_mut(*track) {
                toggle(t, *which);
            }
        }
        Edit::Dial { dial, from, .. } => dial.set(tracks, master, *from),
        Edit::Session { before, .. } => {
            *tracks = before.tracks();
            *master = before.master();
        }
        Edit::Rows { before, .. } => put_rows(tracks, before),
        Edit::Playlist { before, .. } => master.playlist.clone_from(before),
        Edit::Library { dir, before, .. } => master.libraries.push((dir.clone(), before.clone())),
        Edit::Volume { track, from, .. } => {
            if let Some(t) = tracks.get_mut(*track) {
                t.volume_db = *from;
            }
        }
        Edit::DeleteClip { track, index, clip } => {
            if let Some(t) = tracks.get_mut(*track) {
                t.clips.insert((*index).min(t.clips.len()), clip.clone());
            }
        }
        Edit::SplitClip {
            track, index, orig, ..
        } => {
            if let Some(t) = tracks.get_mut(*track) {
                if *index + 1 < t.clips.len() {
                    t.clips.remove(*index + 1);
                    t.clips[*index] = orig.clone();
                }
            }
        }
        Edit::MoveClip {
            track, index, from, ..
        } => {
            if let Some(c) = tracks.get_mut(*track).and_then(|t| t.clips.get_mut(*index)) {
                c.start = *from;
            }
        }
        Edit::AddClip { track, index, .. } => {
            if let Some(t) = tracks.get_mut(*track) {
                if *index < t.clips.len() {
                    t.clips.remove(*index);
                }
            }
        }
        Edit::SwapClip {
            track,
            index,
            before,
            ..
        } => {
            if let Some(c) = tracks.get_mut(*track).and_then(|t| t.clips.get_mut(*index)) {
                *c = before.clone();
            }
        }
        Edit::Chain {
            track,
            clip,
            before,
            levels_before,
            ..
        } => {
            let found = crate::multitrack::chain_mut(tracks, master, *track, *clip);
            if let Some((chain, levels)) = found {
                *chain = before.clone();
                *levels = *levels_before;
            }
        }
        Edit::Markers { before, .. } => master.markers = before.clone(),
        Edit::WithVideo { edit, before, .. } => {
            revert(tracks, master, edit);
            master.video = before.clone();
        }
        Edit::Video { before, .. } => master.video = before.clone(),
        Edit::Arrange {
            tracks_before,
            markers_before,
            ..
        } => {
            *tracks = tracks_before.tracks();
            master.markers.clone_from(markers_before);
        }
        Edit::AddTrack { index, .. } => {
            if *index < tracks.len() {
                tracks.remove(*index);
            }
        }
        Edit::DeleteTrack { index, track } => {
            tracks.insert((*index).min(tracks.len()), track.clone());
        }
        Edit::Doc { .. } => {}
    }
}

fn put_rows(tracks: &mut [DemoTrack], rows: &[crate::rows::RowLook]) {
    for (t, row) in tracks.iter_mut().zip(rows) {
        t.row.clone_from(row);
    }
}

/// The two clips a cut at `at` (seconds on the timeline) makes: the second keeps playing the same
/// part of the file, so the sound is the same.
pub fn split(c: &DemoClip, at: f32) -> (DemoClip, DemoClip) {
    // The cut keeps the fade in with the first half and the fade out with the second.
    let first = DemoClip {
        length: at - c.start,
        look: crate::multitrack::ClipLook {
            fade_out: Default::default(),
            ..c.look
        },
        ..c.clone()
    };
    let mut second = DemoClip {
        start: at,
        length: c.start + c.length - at,
        look: crate::multitrack::ClipLook {
            fade_in: Default::default(),
            ..c.look
        },
        ..c.clone()
    };
    second.move_in(at - c.start);
    let cut = at - c.start;
    let mut first = first;
    let mut all = c.more.clone();
    let ends = first.more.lines_mut().zip(second.more.lines_mut());
    for (line, (a, b)) in all.lines_mut().zip(ends) {
        *a = crate::multitrack::cut_line(line, 0.0, cut);
        *b = crate::multitrack::cut_line(line, cut, c.length);
    }
    (first, second)
}

/// Whether a cut at `at` falls inside the clip, with a little room at each end.
pub fn can_split(c: &DemoClip, at: f32) -> bool {
    at > c.start + 0.01 && at < c.start + c.length - 0.01
}

/// Edits of the same kind in a row on the same thing become one history entry: a fader dragged
/// through several values is one "Track Volume", and so is a clip moved in several steps.
pub fn merge(top: &mut Edit, next: &Edit) -> bool {
    match (top, next) {
        (Edit::Dial { dial: a, to, .. }, Edit::Dial { dial: b, to: n, .. }) if a == b => {
            *to = *n;
            true
        }
        (
            Edit::Volume { track: a, to, .. },
            Edit::Volume {
                track: b, to: n, ..
            },
        ) if a == b => {
            *to = *n;
            true
        }
        (
            Edit::MoveClip {
                track: a,
                index: i,
                to,
                ..
            },
            Edit::MoveClip {
                track: b,
                index: j,
                to: n,
                ..
            },
        ) if a == b && i == j => {
            *to = *n;
            true
        }
        // A few quick choices in Audio FX or Sound Types.
        (
            Edit::Chain {
                track: a,
                clip: i,
                after,
                label: x,
                ..
            },
            Edit::Chain {
                track: b,
                clip: j,
                after: n,
                label: y,
                ..
            },
        ) if a == b && i == j && x == y && (*x == "Audio FX" || x.starts_with("Sound Types: ")) => {
            after.clone_from(n);
            true
        }
        _ => false,
    }
}
