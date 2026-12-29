// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Why a menu command is greyed out, and so what to do first. The words are the web page's.

use crate::shell::{Scene, View};

const TIME: &str = "Drag across empty space in the Editor to select a time range.";
const WAVE: &str =
    "Works in the Waveform editor. Double-click a file in the Files panel to open it there.";
const WAVE_PICK: &str = "Drag across the waveform to select audio first.";
const NO_CLIPS: &str = "The session has no clips yet.";

/// Commands that say something of their own, by the end of the command's name in the menus.
const OWN: &[(&str, &str)] = &[
    ("Undo", "Nothing to undo."),
    ("Redo", "Nothing to redo."),
    ("Paste", "Copy or cut something first."),
    (
        "Mix Paste...",
        "Copy or cut audio in the Waveform editor first.",
    ),
    (
        "Paste to New File",
        "Copy audio in the Waveform editor, or clips in the Multitrack, first.",
    ),
    ("Repeat Last Command", "Run an edit or an effect first."),
    (
        "Repeat Last Command Dialog",
        "Run an edit or an effect first.",
    ),
    (
        "Group Clips",
        "Select two or more clips (Ctrl+click) first.",
    ),
    ("Ungroup Clips", "Click a grouped clip first."),
    ("Suspend Groups", "Select a grouped clip first."),
    (
        "Make Takes from Selected Clips",
        "Select two or more clips on one track first.",
    ),
    (
        "Flatten Takes",
        "Select a clip that is one of a set of takes first.",
    ),
    (
        "Split Channels to Tracks",
        "Select a clip from a file with two or more channels.",
    ),
    ("Delete Empty Tracks", "No empty tracks."),
    (
        "Swap Stereo Channels",
        "Select a track that has stereo clips.",
    ),
    (
        "Split Stereo to Center Mono",
        "Select a track that has stereo clips.",
    ),
    ("Remove Stretch", "Select a clip that is stretched first."),
    (
        "Time Stretch...",
        "Select one clip that is not locked or looped.",
    ),
    (
        "Fit Music to Length...",
        "Select one clip that is not locked or looped.",
    ),
    ("Delete All Markers", "There are no markers."),
    (
        "Markers and Chapters...",
        "Add markers first (Edit > Markers).",
    ),
    (
        "Mixdown with Video...",
        "Open a video first, so the session has a picture.",
    ),
    (
        "Phase Align",
        "Select two clips that overlap on two tracks.",
    ),
    (
        "Save Workspace",
        "Built-in workspaces keep their own starting layout. Use Save as New Workspace.",
    ),
    (
        "Delete Workspace...",
        "Built-in workspaces cannot be deleted.",
    ),
    ("Find Music...", "Needs a track with audio on it."),
    ("Sync Tracks...", "Needs two tracks with audio on them."),
    ("Reduce Bleed...", "Needs two tracks with audio on them."),
    ("Match EQ...", "Needs two tracks with audio on them."),
    (
        "Auto Mic Mix and Talk Time...",
        "Needs two or more tracks with audio on them, one per mic.",
    ),
    ("Clear Favorites...", "Nothing is pinned yet."),
];

impl View {
    pub fn why_off(&self, path: &str) -> String {
        let (menu, _) = path.split_once(" > ").unwrap_or((path, ""));
        let name = path.rsplit(" > ").next().unwrap_or(path);
        let has = |words: &[&str]| words.iter().any(|w| path.contains(w));
        let wave = self.scene == Scene::Waveform;
        let clips = self.tracks.iter().any(|t| !t.clips.is_empty());
        let of_wave = has(&["Spectr", "Spectral"]);
        let said = match () {
            () if self.scene == Scene::Empty => match menu {
                "Clip" | "Multitrack" => "Open or create a session first.",
                _ => "Open a session or a file first.",
            },
            () if wave && matches!(menu, "Clip" | "Multitrack") => {
                "Works in the Multitrack editor. Switch to it with the button at the top left."
            }
            () if !wave && of_wave => {
                "Open a file in the Waveform editor to use the spectral tools."
            }
            () => match OWN
                .iter()
                .find(|o| name == o.0 || name.starts_with(&format!("{} ", o.0)))
            {
                Some(o) => o.1,
                None if wave && self.wave_doc.is_none() => WAVE,
                None if wave && self.selection.is_none() => WAVE_PICK,
                None if !wave && menu != "Multitrack" && !clips => NO_CLIPS,
                None if !wave
                    && has(&["Time Selection", "Range", "Social Clip"])
                    && self.mt_selection.is_none() =>
                {
                    TIME
                }
                None if !wave && has(&["Track", "Bus"]) && self.selected_track.is_none() => {
                    "Select a track first."
                }
                None if !wave && self.selected_clip.is_none() && menu != "Multitrack" => {
                    "Select clips first."
                }
                None if !wave && !clips => NO_CLIPS,
                None if !wave && menu == "Clip" => "Select a clip that is not locked first.",
                None => "That command is not available right now.",
            },
        };
        said.into()
    }
}
