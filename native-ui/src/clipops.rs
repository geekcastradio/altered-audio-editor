// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The clip and track commands of the Multitrack editor, from the Clip menu, the Multitrack menu
//! and the right-click menus. Each one is a single undo step. They work on the selected clip, as
//! the web interface's do on its selection.

use crate::edits::Edit;
use crate::multitrack::{ClipKind, DemoClip, DemoFade, DemoTrack, FadeShape};
use crate::shell::{Scene, View};

/// A new fade is one second long (less on a shorter clip), as in the web interface.
const FADE_SECONDS: f32 = 1.0;
pub const GAIN_PROMPT: &str = "prompt:clip-gain";
pub const NAME_PROMPT: &str = "prompt:track-name";

/// The command a menu path or a right-click choice names, without the menu it sits in.
fn command(path: &str) -> Option<&str> {
    [
        "clip > Audio Type > ",
        "clip > ",
        "Clip > Trim > ",
        "Clip > Fades > ",
        "Clip > Nudge > ",
        "Clip > Audio Type > ",
        "Clip > ",
        "Multitrack > Tracks > Add Track > ",
        "Multitrack > Tracks > ",
        "track-header > ",
    ]
    .iter()
    .find_map(|p| path.strip_prefix(p))
}

fn kind_named(name: &str) -> Option<ClipKind> {
    Some(match name {
        "Dialogue" => ClipKind::Dialogue,
        "Music" => ClipKind::Music,
        "Sound Effects" => ClipKind::Sfx,
        "Ambience" => ClipKind::Ambience,
        "None" => ClipKind::None,
        _ => return None,
    })
}

fn shape_named(name: &str) -> Option<FadeShape> {
    Some(match name {
        "Shape: Linear" => FadeShape::Linear,
        "Shape: Logarithmic" => FadeShape::Logarithmic,
        "Shape: S Curve" => FadeShape::Cosine,
        "Shape: Exponential" => FadeShape::Exponential,
        "Shape: Equal Power" => FadeShape::EqualPower,
        _ => return None,
    })
}

impl View {
    fn chosen_clip(&self) -> Option<(usize, usize, DemoClip)> {
        let (i, j) = self.selected_clip?;
        Some((i, j, self.tracks.get(i)?.clips.get(j)?.clone()))
    }

    pub(crate) fn arrange(&mut self, label: &'static str, after: Vec<DemoTrack>) {
        self.edit(Edit::Arrange {
            tracks_before: self.tracks.clone().into(),
            tracks_after: after.into(),
            markers_before: self.master.markers.clone(),
            markers_after: self.master.markers.clone(),
            label,
        });
    }

    /// Changes every selected clip, as one step.
    pub(crate) fn change_clip(&mut self, label: &'static str, mut f: impl FnMut(&mut DemoClip)) {
        let mut after = self.tracks.clone();
        for (i, j) in self.chosen_clips() {
            f(&mut after[i].clips[j]);
        }
        if after == self.tracks {
            return;
        }
        self.arrange(label, after);
    }

    /// Runs a clip or track command. False when `path` is not one of them.
    pub fn clip_command(&mut self, path: &str) -> bool {
        let Some(name) = command(path) else {
            return false;
        };
        if self.scene != Scene::Multitrack {
            return false;
        }
        match name {
            "Delete Empty Tracks" => {
                let mut after = self.tracks.clone();
                after.retain(|t| !t.clips.is_empty());
                let gone = self.tracks.len() - after.len();
                if gone == 0 {
                    self.chosen = Some("There are no empty tracks".into());
                } else {
                    self.arrange("Delete Empty Tracks", after);
                    self.selected_clip = None;
                    self.selected_track = None;
                    self.chosen = Some(format!("Deleted {gone} empty tracks"));
                }
                return true;
            }
            "Duplicate Track" => {
                let Some(i) = self.selected_track.filter(|i| *i < self.tracks.len()) else {
                    self.chosen = Some("Select a track first".into());
                    return true;
                };
                let mut after = self.tracks.clone();
                let mut copy = after[i].clone();
                copy.name = format!("{} copy", copy.name);
                after.insert(i + 1, copy);
                self.arrange("Duplicate Track", after);
                self.selected_track = Some(i + 1);
                return true;
            }
            "Delete Track" => {
                self.delete_track();
                return true;
            }
            "Add Mono Track" | "Add Stereo Track" => {
                self.add_track();
                return true;
            }
            "Rename Track" => {
                let i = self.selected_track.unwrap_or(usize::MAX);
                if self.ask_row_name(crate::rows::What::Track(i)) {
                    return true;
                }
                if let Some(t) = self.tracks.get(i) {
                    let now = t.name.clone();
                    self.ask_text(NAME_PROMPT, "Rename Track", "Track name", "Rename", now);
                }
                return true;
            }
            _ => {}
        }
        let Some((i, j, clip)) = self.chosen_clip() else {
            return false;
        };
        let at = self.playhead;
        let end = clip.start + clip.length;
        let moves = name.starts_with("Trim")
            || name.starts_with("Start to")
            || name.starts_with("End to")
            || name == "To Time Selection"
            || name.starts_with("Nudge")
            || name.starts_with("Move to");
        if moves && clip.locked {
            self.chosen = Some("The clip is locked. Unlock Position first.".into());
            return true;
        }
        match name {
            "Trim Start to Playhead" | "Start to Playhead" => {
                self.trim_clip(at, end, "Trim Start to Playhead");
            }
            "Trim End to Playhead" | "End to Playhead" => {
                self.trim_clip(clip.start, at, "Trim End to Playhead");
            }
            "To Time Selection" => match self.mt_selection {
                Some((a, b)) => self.trim_clip(a.max(clip.start), b.min(end), "Trim Clip"),
                None => self.chosen = Some("Make a time selection first".into()),
            },
            "Mute Clip" => self.change_clip("Mute Clip", |c| c.muted = !clip.muted),
            "Lock Position" => self.change_clip("Lock Position", |c| c.locked = !clip.locked),
            "Invert Polarity" => {
                self.change_clip("Invert Polarity", |c| c.inverted = !clip.inverted)
            }
            "Fade In" | "Fade Out" => {
                let length = FADE_SECONDS.min(clip.length);
                let shape = crate::multitrack::FadeShape::from_file(&self.new_fade);
                let toggle = |f: &mut DemoFade| {
                    f.length = if f.length > 0.0 {
                        0.0
                    } else {
                        f.shape = shape;
                        length
                    };
                };
                if name == "Fade In" {
                    self.change_clip("Fade In", |c| toggle(&mut c.look.fade_in));
                } else {
                    self.change_clip("Fade Out", |c| toggle(&mut c.look.fade_out));
                }
            }
            "Nudge Left" | "Nudge Right" | "Nudge Left 5 Steps" | "Nudge Right 5 Steps" => {
                // One step is one pixel of the timeline.
                let steps = if name.ends_with("Steps") { 5.0 } else { 1.0 };
                let by = steps / self.mt_view.pps;
                let by = if name.contains("Left") { -by } else { by };
                self.change_clip("Nudge Clip", |c| c.start = (c.start + by).max(0.0));
            }
            "Move to Track Above" | "Move to Track Below" => {
                let to = if name.ends_with("Above") {
                    i.checked_sub(1)
                } else {
                    Some(i + 1).filter(|n| *n < self.tracks.len())
                };
                let Some(to) = to else {
                    self.chosen = Some("There is no track that way".into());
                    return true;
                };
                let mut after = self.tracks.clone();
                let moved = after[i].clips.remove(j);
                after[to].clips.push(moved);
                let k = after[to].clips.len() - 1;
                self.arrange("Move Clip to Track", after);
                self.selected_clip = Some((to, k));
                self.selected_track = Some(to);
            }
            "Bring Clip to Front" | "Send Clip to Back" => {
                let mut after = self.tracks.clone();
                let moved = after[i].clips.remove(j);
                let k = if name.starts_with("Bring") {
                    after[i].clips.push(moved);
                    after[i].clips.len() - 1
                } else {
                    after[i].clips.insert(0, moved);
                    0
                };
                if k == j {
                    self.chosen = Some("It is already there".into());
                } else {
                    self.arrange("Reorder Clip", after);
                    self.selected_clip = Some((i, k));
                }
            }
            "Ripple Delete" => {
                let mut after = self.tracks.clone();
                after[i].clips.remove(j);
                for c in &mut after[i].clips {
                    if !c.locked && c.start >= end - 0.001 {
                        c.start = (c.start - clip.length).max(0.0);
                    }
                }
                self.arrange("Ripple Delete", after);
                self.selected_clip = None;
            }
            "Clip Gain..." => {
                let now = format!("{:.1}", clip.look.gain_db);
                self.ask_text(
                    GAIN_PROMPT,
                    "Clip Gain",
                    "Gain in dB (-96 to +24)",
                    "Apply",
                    now,
                );
            }
            _ => {
                if let Some(kind) = kind_named(name) {
                    self.change_clip("Audio Type", |c| c.kind = kind);
                } else if let Some(shape) = shape_named(name) {
                    self.change_clip("Fade Shape", |c| {
                        c.look.fade_in.shape = shape;
                        c.look.fade_out.shape = shape;
                    });
                } else {
                    return false;
                }
            }
        }
        true
    }

    /// Cuts the selected clip to the part from `a` to `b` seconds on the timeline.
    fn trim_clip(&mut self, a: f32, b: f32, label: &'static str) {
        let Some((_, _, clip)) = self.chosen_clip() else {
            return;
        };
        let end = clip.start + clip.length;
        let inside = a >= clip.start - 0.0005 && b <= end + 0.0005 && b - a > 0.01;
        if !inside || (a - clip.start < 0.0005 && end - b < 0.0005) {
            self.chosen = Some("Put the playhead or selection inside the clip first".into());
            return;
        }
        self.change_clip(label, |c| {
            let cut = a - c.start;
            c.start = a;
            c.move_in(cut);
            c.length = b - a;
            c.look.fade_in.length = c.look.fade_in.length.min(c.length);
            c.look.fade_out.length = c.look.fade_out.length.min(c.length);
            if cut > 0.0005 {
                c.look.fade_in.length = 0.0;
            }
            if end - b > 0.0005 {
                c.look.fade_out.length = 0.0;
            }
        });
    }

    /// The OK of the Clip Gain or Rename Track box.
    pub(crate) fn clip_prompt(&mut self, key: &str, text: &str) {
        if key == GAIN_PROMPT {
            match text.trim().replace(',', ".").parse::<f32>() {
                Ok(db) if db.is_finite() => {
                    let db = db.clamp(-96.0, 24.0);
                    self.change_clip("Clip Gain", |c| c.look.gain_db = db);
                }
                _ => {
                    self.chosen = Some("Clip gain must be a number of dB, like -3 or 2.5.".into());
                }
            }
        } else if let Some(i) = self.selected_track.filter(|i| *i < self.tracks.len()) {
            let name = text.trim();
            if !name.is_empty() && name != self.tracks[i].name {
                let mut after = self.tracks.clone();
                after[i].name = name.to_string();
                self.arrange("Rename Track", after);
            }
        }
    }
}

/// Turns on the menu rows that `clip_command` runs, given what is selected.
pub(crate) fn enable(menu: &mut crate::menus::Menu, clip: bool, track: bool) {
    let title = menu.label.clone();
    let subs: Vec<(String, String)> = menu
        .subs
        .keys()
        .map(|k| (k.clone(), menu.sub_path(k)))
        .collect();
    let on = |path: String| -> bool {
        const CLIP: [&str; 6] = [
            "Mute Clip",
            "Lock Position",
            "Clip Gain...",
            "Move to Track Above",
            "Move to Track Below",
            "Bring Clip to Front",
        ];
        const TRACK: [&str; 2] = ["Delete Track", "Duplicate Track"];
        match title.as_str() {
            "Clip" => {
                clip && command(&path).is_some_and(|n| {
                    CLIP.contains(&n)
                        || n == "Send Clip to Back"
                        || n.starts_with("Nudge")
                        || n.starts_with("Start to")
                        || n.starts_with("End to")
                        || n == "To Time Selection"
                        || kind_named(n).is_some()
                        || shape_named(n).is_some()
                        || n == "Fade In"
                        || n == "Fade Out"
                })
            }
            "Multitrack" => {
                (track && path.starts_with("Multitrack > Host Profile > "))
                    || command(&path).is_some_and(|n| {
                        n == "Delete Empty Tracks" || (track && TRACK.contains(&n))
                    })
            }
            _ => false,
        }
    };
    for row in &mut menu.dropdown.rows {
        if on(format!("{title} > {}", row.label)) {
            row.disabled = false;
        }
        if title == "Multitrack" && track && row.label == "Host Profile" {
            row.disabled = false;
        }
        // A submenu with something to run in it opens.
        if title == "Clip" && clip && ["Audio Type", "Trim", "Nudge"].contains(&row.label.as_str())
        {
            row.disabled = false;
        }
    }
    for (k, parent) in subs {
        let under = if title == "Clip" {
            format!("Clip > {parent}")
        } else {
            format!("{title} > {parent}")
        };
        if let Some(sub) = menu.subs.get_mut(&k) {
            for row in &mut sub.rows {
                if on(format!("{under} > {}", row.label)) {
                    row.disabled = false;
                }
            }
        }
    }
}
