// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Cut, Copy and Paste of clips in the multitrack view, the five clipboards, and the commands
//! that select clips up to the start or end of the session. The rules are the app's own.

use std::sync::Arc;

use crate::multitrack::DemoClip;
use crate::shell::{Scene, View};
use crate::waveform::WaveData;

/// How many clipboards Edit > Set Current Clipboard offers.
pub const BOARDS: usize = 5;

/// Copied clips: the row under the topmost copied track, the clip with its start counted from the
/// first one, and the audio it played.
#[derive(Clone)]
pub struct ClipBoard {
    pub(crate) items: Vec<(usize, DemoClip, Option<Arc<WaveData>>)>,
    base: crate::doc::Base,
}

/// What one clipboard holds: a piece of a Waveform file, and clips.
pub type Slot = (
    Option<(serde_json::Value, crate::audio::Audio)>,
    Option<ClipBoard>,
);

impl ClipBoard {
    /// Whether a copied clip plays this audio.
    pub(crate) fn plays(&self, wave: &Arc<WaveData>) -> bool {
        let same = |i: &(usize, DemoClip, Option<Arc<WaveData>>)| {
            i.2.as_ref().is_some_and(|w| Arc::ptr_eq(w, wave))
        };
        self.items.iter().any(same)
    }
}

fn same_base(a: &crate::doc::Base, b: &crate::doc::Base) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl View {
    /// Copy in the multitrack view. False when no clip is selected.
    pub fn copy_clips(&mut self) -> bool {
        let chosen = self.chosen_clips();
        let Some(top) = chosen.iter().map(|c| c.0).min() else {
            self.chosen = Some("Select a clip to copy".into());
            return false;
        };
        let first = chosen
            .iter()
            .map(|(i, j)| self.tracks[*i].clips[*j].start)
            .fold(f32::INFINITY, f32::min);
        let items = chosen
            .iter()
            .map(|(i, j)| {
                let mut clip = self.tracks[*i].clips[*j].clone();
                clip.start -= first;
                clip.locked = false;
                // A copy is not in the original's group.
                if clip.more.grouped {
                    clip.more.grouped = false;
                    clip.origin = None;
                }
                let data = clip
                    .media
                    .and_then(|m| self.media.get(m).cloned().flatten());
                (i - top, clip, data)
            })
            .collect();
        self.clip_board = Some(ClipBoard {
            items,
            base: self.master.base.clone(),
        });
        self.chosen = Some("Copy".into());
        true
    }

    /// The copied clips on one track, from its start. None when their files are gone.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn copied_track(&self) -> Option<crate::multitrack::DemoTrack> {
        let board = self.clip_board.as_ref()?;
        let mut t = crate::model::new_track(0, "Untitled");
        let kept = same_base(&board.base, &self.master.base);
        for (_, clip, data) in &board.items {
            let now = clip.media.and_then(|m| self.media.get(m)?.as_ref());
            if !matches!((data, now), (Some(a), Some(b)) if Arc::ptr_eq(a, b)) {
                return None;
            }
            let mut clip = clip.clone();
            if !kept {
                clip.origin = None;
            }
            t.clips.push(clip);
        }
        Some(t)
    }

    /// Cut: copies the selected clips and takes them out.
    pub fn cut_clips(&mut self) -> bool {
        if !self.copy_clips() {
            return false;
        }
        self.delete_chosen();
        true
    }

    /// Paste: the copied clips at the playhead, the topmost one on the selected track.
    pub fn paste_clips(&mut self) -> bool {
        let Some(board) = self.clip_board.clone() else {
            return false;
        };
        if self.tracks.is_empty() {
            return false;
        }
        let gone = board.items.iter().any(|(_, clip, data)| {
            clip.media.is_some_and(|m| {
                let now = self.media.get(m).and_then(Option::as_ref);
                match (data, now) {
                    (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                    (Some(_), None) => true,
                    (None, _) => m >= self.media.len(),
                }
            })
        });
        if gone {
            self.chosen = Some("The copied clips' files are no longer in this session".into());
            return false;
        }
        let row = self.selected_track.unwrap_or(0);
        let kept = same_base(&board.base, &self.master.base);
        let mut after = self.tracks.clone();
        let mut new = Vec::new();
        for (down, clip, _) in &board.items {
            let t = (row + down).min(after.len() - 1);
            let mut clip = clip.clone();
            clip.start = (self.playhead + clip.start).max(0.0);
            if !kept {
                clip.origin = None;
            }
            new.push((t, after[t].clips.len()));
            after[t].clips.push(clip);
        }
        let label = if new.len() == 1 {
            "Paste Clip"
        } else {
            "Paste Clips"
        };
        self.arrange(label, after);
        self.choose_clips(&new);
        true
    }

    /// Edit > Set Current Clipboard: Copy, Cut and Paste use clipboard `n` (from 0) from now on.
    pub fn set_board(&mut self, n: usize) {
        if n >= BOARDS || n == self.board_now {
            return;
        }
        self.boards.resize(BOARDS, (None, None));
        self.boards[self.board_now] = (self.clipboard.take(), self.clip_board.take());
        self.board_now = n;
        let (wave, clips) = std::mem::take(&mut self.boards[n]);
        self.clipboard = wave;
        self.clip_board = clips;
        self.chosen = Some(format!("Clipboard {}", n + 1));
    }

    /// Selects the clips that start before (`to_start`) or after the first chosen clip, or the
    /// playhead with none chosen.
    fn pick_to_end(&mut self, to_start: bool) {
        let chosen = self.chosen_clips();
        let anchor = chosen
            .iter()
            .map(|(i, j)| self.tracks[*i].clips[*j].start)
            .fold(f32::INFINITY, f32::min);
        let anchor = if anchor.is_finite() {
            anchor
        } else {
            self.playhead
        };
        let mut picked = Vec::new();
        for (i, t) in self.tracks.iter().enumerate() {
            for (j, c) in t.clips.iter().enumerate() {
                let hit = if to_start {
                    c.start <= anchor
                } else {
                    c.start >= anchor
                };
                if hit {
                    picked.push((i, j));
                }
            }
        }
        self.also = None;
        self.choose_clips(&picked);
    }

    /// Runs one of this module's commands. False when `path` is none of them, or not here.
    pub(crate) fn board_command(&mut self, path: &str) -> bool {
        if let Some(n) = path.strip_prefix("Edit > Set Current Clipboard > Clipboard ") {
            if let Ok(n) = n.parse::<usize>() {
                self.set_board(n.saturating_sub(1));
                return true;
            }
        }
        let many = self.scene == Scene::Multitrack;
        match path {
            "Edit > Cut" if many => {
                self.cut_clips();
            }
            "Edit > Copy" if many => {
                self.copy_clips();
            }
            "Edit > Paste" if many => {
                self.paste_clips();
            }
            "Edit > Select > Clips to Start of Session" if many => self.pick_to_end(true),
            "Edit > Select > Clips to End of Session" if many => self.pick_to_end(false),
            "Help > Copy Bug Report Details" => self.copy_bug_report(),
            // The whole file, as Zoom Out Full shows it.
            "View > Zoom > Zoom to Session" if !many => self.zoom = None,
            _ => return false,
        }
        true
    }

    /// Puts what a bug report needs on the clipboard. Nothing is sent anywhere.
    fn copy_bug_report(&mut self) {
        let state = [
            format!(
                "Editor: {}",
                if self.scene == Scene::Waveform {
                    "Waveform"
                } else {
                    "Multitrack"
                }
            ),
            "Interface: native (experimental)".to_string(),
        ];
        let version = self.version().to_string();
        let text = crate::bug_info::bug_info_text(
            &crate::bug_info::Context {
                app_version: &version,
                system: std::env::consts::OS,
                state: &state,
                plugins: &[],
                audio: &[],
                startup: &[],
            },
            &self.errors,
        );
        self.want_copy = Some(text);
        self.chosen = Some("Details copied. Paste them into your bug report.".into());
    }
}
