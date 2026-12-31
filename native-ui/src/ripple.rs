// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Edit > Ripple Delete and the Select commands that work from clips. The ripple rules are the
//! app's own (`clip_edit.rs` and `wave_edit.rs`), so both interfaces cut the same.

use std::collections::HashSet;

use crate::clip_edit::{self, GapClose};
use crate::session::model::Session;
use crate::shell::{Scene, View};

const LOCKED: &str = "A clip that would change is locked. Unlock it first.";

fn new_id() -> String {
    crate::session::model::new_id().to_string()
}

fn all_ids(s: &Session, at: &[(usize, usize)]) -> Vec<String> {
    at.iter().filter_map(|c| View::clip_id(s, *c)).collect()
}

fn ops(
    made: Result<Option<serde_json::Value>, clip_edit::LockedError>,
) -> Result<Vec<serde_json::Value>, String> {
    made.map(|op| op.into_iter().collect())
        .map_err(|_| LOCKED.to_string())
}

impl View {
    /// Whether this Ripple Delete or Select row can be used now. None when it is not one of them.
    pub(crate) fn ripple_row(&self, parent: &str, label: &str) -> Option<bool> {
        if self.scene != Scene::Multitrack {
            return None;
        }
        let time = self.mt_selection.is_some();
        let clips = !self.chosen_clips().is_empty();
        let track = self.selected_track.and_then(|i| self.tracks.get(i));
        let in_track = track.is_some_and(|t| !t.clips.is_empty());
        Some(match (parent, label) {
            ("Ripple Delete", "Selected Clips") => clips,
            ("Ripple Delete", "Time Selection in Selected Clips") => time && clips,
            ("Ripple Delete", "Time Selection in All Tracks") => time,
            ("Ripple Delete", "Time Selection in Selected Track") => time && track.is_some(),
            ("Ripple Delete", "Gap Between Clips") => track.is_some(),
            ("Select", "All Clips in Track" | "Clips to End of Track") => in_track,
            ("Select", "Next Clip in Selected Track") => in_track,
            ("Select", "Select Time Around Selected Clips") => clips,
            ("Select", "Clear In Point" | "Clear Out Point") => time,
            _ => return None,
        })
    }

    /// Runs one of these commands. False when `path` is none of them, or not here.
    pub(crate) fn ripple_command(&mut self, path: &str) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        match path {
            "Edit > Ripple Delete > Selected Clips" => self.ripple_clips(),
            "Edit > Ripple Delete > Time Selection in Selected Clips"
            | "Edit > Ripple Delete > Time Selection in All Tracks"
            | "Edit > Ripple Delete > Time Selection in Selected Track" => {
                self.ripple_time(path);
            }
            "Edit > Ripple Delete > Gap Between Clips" => self.close_gap(),
            "Edit > Select > All Clips in Track" => self.select_in_track(f32::NEG_INFINITY),
            "Edit > Select > Clips to End of Track" => {
                let from = self.first_start().unwrap_or(self.playhead);
                self.select_in_track(from);
            }
            "Edit > Select > Next Clip in Selected Track" => self.select_next(),
            "Edit > Select > Select Time Around Selected Clips" => self.time_around(),
            "Edit > Select > Clear In Point" | "Edit > Select > Clear Out Point" => {
                if let Some((a, b)) = self.mt_selection {
                    // Without its In point the selection runs from the start; without its Out
                    // point, to the end. Covering everything leaves none.
                    self.mt_selection = if path.ends_with("In Point") {
                        (b < self.end).then_some((0.0, b))
                    } else {
                        (a > 0.0).then_some((a, self.end))
                    };
                }
            }
            _ => return false,
        }
        true
    }

    fn first_start(&self) -> Option<f32> {
        self.chosen_clips()
            .iter()
            .map(|(i, j)| self.tracks[*i].clips[*j].start)
            .reduce(f32::min)
    }

    fn select_in_track(&mut self, from: f32) {
        let Some(i) = self.selected_track.filter(|i| *i < self.tracks.len()) else {
            return;
        };
        let picked: Vec<_> = (0..self.tracks[i].clips.len())
            .filter(|j| self.tracks[i].clips[*j].start >= from)
            .map(|j| (i, j))
            .collect();
        self.choose_clips(&picked);
    }

    fn select_next(&mut self) {
        let Some(i) = self.selected_track.filter(|i| *i < self.tracks.len()) else {
            return;
        };
        let clips = &self.tracks[i].clips;
        let mut sorted: Vec<usize> = (0..clips.len()).collect();
        sorted.sort_by(|a, b| clips[*a].start.total_cmp(&clips[*b].start));
        let chosen = self.chosen_clips();
        let last = sorted
            .iter()
            .rev()
            .find(|j| chosen.contains(&(i, **j)))
            .map(|j| clips[*j].start);
        let next = sorted.iter().copied().find(|j| match last {
            Some(last) => clips[*j].start > last,
            None => clips[*j].start >= self.playhead,
        });
        match next {
            Some(j) => self.choose_clips(&[(i, j)]),
            None => self.chosen = Some("There is no next clip in this track.".into()),
        }
    }

    fn time_around(&mut self) {
        let span = self
            .chosen_clips()
            .iter()
            .map(|(i, j)| &self.tracks[*i].clips[*j])
            .map(|c| (c.start, c.start + c.length))
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        if let Some(span) = span {
            self.mt_selection = Some(span);
        }
    }

    fn after_cut(&mut self) {
        self.selected_clip = None;
        self.also = None;
    }

    fn ripple_clips(&mut self) {
        let chosen = self.chosen_clips();
        if chosen.is_empty() {
            self.chosen = Some("Select clips first.".into());
            return;
        }
        self.video_goes = true;
        let done = self.run_ops_said("Ripple Delete", "Select clips first.", |s, doc| {
            ops(clip_edit::ripple_delete_clips(doc, &all_ids(s, &chosen)))
        });
        self.video_goes = false;
        if done {
            self.after_cut();
        }
    }

    fn ripple_time(&mut self, path: &str) {
        let Some((from, to)) = self.mt_selection else {
            self.chosen = Some("Drag across empty space to select a time range.".into());
            return;
        };
        let every = path.ends_with("All Tracks");
        let only = path.ends_with("Selected Clips");
        let chosen = self.chosen_clips();
        let track = self.selected_track;
        if only && chosen.is_empty() {
            self.chosen = Some("Select clips first.".into());
            return;
        }
        let label = if only {
            "Ripple Delete in Selected Clips"
        } else {
            "Ripple Delete"
        };
        let done = self.run_ops_said(label, "Nothing to delete in that range.", |s, doc| {
            let rate = f64::from(s.sample_rate);
            let a = (f64::from(from) * rate).round();
            let b = (f64::from(to) * rate).round();
            if every {
                return ops(crate::wave_edit::delete_range(doc, a, b, &mut new_id));
            }
            let tracks: Vec<String> = s
                .tracks
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    if only {
                        chosen.iter().any(|c| c.0 == *i)
                    } else {
                        Some(*i) == track
                    }
                })
                .map(|(_, t)| t.id.to_string())
                .collect();
            if tracks.is_empty() {
                return Err("Select a track first".into());
            }
            let picked: HashSet<String> = all_ids(s, &chosen).into_iter().collect();
            ops(clip_edit::ripple_delete_range(
                doc,
                &tracks,
                a,
                b,
                &mut new_id,
                only.then_some(&picked),
            ))
        });
        if done {
            self.after_cut();
            if every {
                self.mt_selection = None;
                self.playhead = from;
            }
        }
    }

    /// Closes the empty space at the playhead on the selected track.
    fn close_gap(&mut self) {
        let Some(track) = self.selected_track else {
            self.chosen = Some("Select a track first.".into());
            return;
        };
        self.close_gap_at(track, self.playhead);
    }

    /// Closes the empty space around `at` on a track.
    pub(crate) fn close_gap_at(&mut self, track: usize, at: f32) {
        let nothing = "Put the playhead in an empty space between two clips on the track.";
        if self.run_ops_said("Close Gap", nothing, |s, doc| {
            let Some(t) = s.tracks.get(track) else {
                return Ok(Vec::new());
            };
            let at = (f64::from(at) * f64::from(s.sample_rate)).round();
            match clip_edit::gap_to_close(doc, &t.id.to_string(), at) {
                None => Ok(Vec::new()),
                Some(GapClose::Blocked) => Err("A synced track has audio or MIDI in that space, \
                    so closing it would cut or misalign that track. Turn Sync Lock off to close \
                    the gap on one track."
                    .into()),
                Some(GapClose::Range { start, end, tracks }) => ops(
                    clip_edit::ripple_delete_range(doc, &tracks, start, end, &mut new_id, None),
                ),
            }
        }) {
            self.after_cut();
        }
    }
}
