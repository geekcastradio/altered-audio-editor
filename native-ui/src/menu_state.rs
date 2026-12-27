// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! When a row of the menu bar is greyed, by the web view's rules (the `enabled` of each action in
//! `App.svelte`), and what Delete, Select All and Deselect All mean in the panel in use.
//! `tests/menus_live.rs` holds every row to the web view's in eight states.

use std::collections::HashSet;
use std::sync::OnceLock;

use crate::menus::{Kind, Menu, Row};
use crate::multitrack::ClipKind;
use crate::shell::{Scene, View};

/// The part of the window the Edit menu works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Files,
    Libraries,
    Batch,
    Editor,
}

impl View {
    /// The panel pressed last. A press on the menu bar does not change it.
    pub fn area(&self) -> Area {
        if self.list.focus {
            Area::Files
        } else if self.libs.focus {
            Area::Libraries
        } else if self.batch.focus {
            Area::Batch
        } else {
            Area::Editor
        }
    }

    /// Whether an effect from the menu has a Voice Chain to go to: the open file's, the one picked
    /// clip's, or the picked track's.
    pub(crate) fn effect_has_target(&self) -> bool {
        match self.scene {
            Scene::Waveform => self.wave_is_open(),
            Scene::Multitrack | Scene::Mixer => {
                self.selected_track.is_some()
                    || self.selected_bus.is_some()
                    || self.chosen_clips().len() == 1
            }
            _ => false,
        }
    }

    /// Music to turn down, and a voice on another track to turn it down for.
    fn duck_has_pair(&self) -> bool {
        let voice = |i: &usize| {
            let t = &self.tracks[*i];
            t.midi.is_none() && t.clips.iter().any(|c| c.kind != ClipKind::Music)
        };
        let under = self.selected_track.filter(|t| *t < self.tracks.len());
        let ducked = |i: &usize| self.mix_role(*i) == "ducked";
        let all = 0..self.tracks.len();
        let targets: Vec<usize> = match under {
            Some(t) => vec![t],
            None => all.clone().filter(ducked).collect(),
        };
        !targets.is_empty() && all.filter(|i| !targets.contains(i)).any(|i| voice(&i))
    }

    /// Whether the row at `path` works now, for those the menus' own data does not settle.
    fn row_works(&self, path: &str) -> Option<bool> {
        let wave = self.scene == Scene::Waveform && self.wave_is_open();
        let many = matches!(self.scene, Scene::Multitrack | Scene::Mixer);
        let session = self.scene != Scene::Empty && !self.untouched();
        let picked = self.chosen_clips();
        let clips = || picked.iter().map(|(i, j)| &self.tracks[*i].clips[*j]);
        let time = if many {
            self.mt_selection.is_some()
        } else {
            self.selection.is_some()
        };
        let (menu, row) = path.rsplit_once(" > ")?;
        Some(match (menu, row) {
            ("Multitrack > Playback and Recording", "Loop Playback") => wave || (many && session),
            // The Effects menu has the one for the open file.
            ("Edit", "Silence Time Selection in Selected Clips") if !many => false,
            ("Edit > Tool", r) if r.ends_with("(Spectrum)") => wave,
            // The list says itself when there is nothing in it.
            ("File", "Open Recent") => true,
            ("File", "Close Unused Media") => self.files.iter().any(|f| f.path.is_some()),
            // These start a session when there is none.
            ("Multitrack > Tracks > Add Track", "Mono Track" | "Stereo Track") => true,
            ("Multitrack > Tracks", "Delete Empty Tracks") => {
                self.tracks.iter().any(|t| t.clips.is_empty()) && session
            }
            ("Multitrack > Playback and Recording > Go To", r) => match r {
                "Previous Marker, Clip or Selection Edge"
                | "Next Marker, Clip or Selection Edge"
                | "Previous Marker"
                | "Next Marker" => session,
                _ => wave || (many && session),
            },
            ("Multitrack > Host Profile", "Clear Profile") => {
                many && {
                    let t = self.selected_track.and_then(|t| self.tracks.get(t));
                    t.is_some_and(|t| !t.profile.is_empty())
                }
            }
            ("Multitrack", "Duck Music Under Voice...") => many && self.duck_has_pair(),
            ("Clip", "Move to Track Above" | "Move to Track Below") => {
                many && {
                    let shown: Vec<usize> = (0..self.tracks.len())
                        .filter(|i| !self.tracks[*i].row.hidden)
                        .collect();
                    let place = |i: usize| shown.iter().position(|s| *s == i);
                    let free = |i: usize| match (place(i), row.ends_with("Above")) {
                        (Some(p), true) => p > 0,
                        (Some(p), false) => p + 1 < shown.len(),
                        _ => false,
                    };
                    !picked.is_empty()
                        && clips().all(|c| !c.locked)
                        && picked.iter().all(|c| free(c.0))
                }
            }
            ("Clip > Audio Type", "None") => many && clips().any(|c| c.kind != ClipKind::None),
            ("Clip > Trim", "To Time Selection") => many && time && !picked.is_empty(),
            ("Edit > Markers", "Delete All Markers")
            | ("File > Export", "Markers and Chapters...")
                if many =>
            {
                !self.master.markers.is_empty()
            }
            ("Effects", "Capture Noise Print") => time && (wave || self.effect_has_target()),
            (m, _) if m.starts_with("Effects") && self.fx_of_menu(row) => self.effect_has_target(),
            _ => return self.area_works(path),
        })
    }

    fn fx_of_menu(&self, _row: &str) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        return self.fx_row(_row).is_some();
        #[cfg(not(all(feature = "media", not(test))))]
        false
    }

    /// Delete, Select All and Deselect All in the panel in use.
    fn area_works(&self, path: &str) -> Option<bool> {
        let what = ["Edit > Delete", SELECT_ALL, DESELECT_ALL]
            .iter()
            .position(|p| *p == path)?;
        let (picked, all) = match self.area() {
            Area::Files => (self.picked_files().len(), self.files.len()),
            Area::Libraries => (self.libs.selected.len(), self.library_ids().len()),
            Area::Batch => (self.batch.selected.len(), self.batch.files.len()),
            Area::Editor if self.scene == Scene::Waveform => return None,
            Area::Editor => {
                let gap = usize::from(self.lane.gap.is_some());
                let of = |t: &crate::multitrack::DemoTrack| {
                    t.clips.len() + t.midi.as_ref().map_or(0, |m| m.clips.len())
                };
                (
                    self.chosen_clips().len() + gap,
                    self.tracks.iter().map(of).sum(),
                )
            }
        };
        Some(if what == 1 { all > 0 } else { picked > 0 })
    }

    /// What the Delete row says.
    fn delete_says(&self) -> &'static str {
        match self.area() {
            Area::Files => "Remove from Session",
            Area::Libraries => "Remove from Library",
            Area::Batch => "Remove from List",
            Area::Editor if self.scene == Scene::Waveform => "Delete Selection",
            Area::Editor if self.lane.gap.is_some() && self.chosen_clips().is_empty() => {
                "Close Gap"
            }
            Area::Editor if self.scene == Scene::Empty || self.untouched() => "Delete",
            Area::Editor => "Delete Clips",
        }
    }

    /// Runs Delete, Select All or Deselect All where another panel than the editor is in use.
    pub(crate) fn area_command(&mut self, path: &str) -> bool {
        if self.area() == Area::Editor {
            return false;
        }
        match (path, self.area()) {
            ("Edit > Delete", Area::Files) => self.close_picked_files(),
            ("Edit > Delete", Area::Libraries) => self.remove_library_items(),
            ("Edit > Delete", Area::Batch) => self.batch_act("remove:"),
            (SELECT_ALL, Area::Files) => {
                let all = self.shown_files();
                self.pick_files(&all);
            }
            (SELECT_ALL, Area::Libraries) => self.libs.selected = self.library_ids(),
            (SELECT_ALL, Area::Batch) => {
                self.batch.selected = self.batch.files.iter().map(|f| f.id.clone()).collect();
            }
            (DESELECT_ALL, Area::Files) => self.pick_files(&[]),
            (DESELECT_ALL, Area::Libraries) => self.libs.selected.clear(),
            (DESELECT_ALL, Area::Batch) => self.batch.selected.clear(),
            _ => return false,
        }
        true
    }

    /// Greys and turns on the rows, ticks the tool, and names Delete. After everything else.
    pub(crate) fn settle_rows(&self, menu: &mut Menu) {
        let paths: Vec<(String, String)> = menu
            .subs
            .keys()
            .map(|k| (k.clone(), format!("{} > {}", menu.label, menu.sub_path(k))))
            .collect();
        let says = self.delete_says();
        let starting = self.starting();
        let settle = |above: &str, row: &mut Row| {
            if !matches!(row.kind, Kind::Item | Kind::Submenu) {
                return;
            }
            if above == "Edit" && row.label.starts_with("Delete") {
                row.label = "Delete".into();
            }
            let path = format!("{above} > {}", row.label);
            if let Some(on) = self.row_works(&path) {
                row.disabled = !on;
            }
            if starting && needs_session().contains(&path) {
                row.disabled = true;
            }
            if above == "Edit > Tool" {
                let n = TOOLS.iter().position(|t| *t == row.label);
                let on = n.is_some_and(|n| self.tool == n + 2);
                row.check = if on { "\u{2713}".into() } else { String::new() };
            }
            if path == "Edit > Delete" {
                row.label = says.into();
            }
        };
        for row in &mut menu.dropdown.rows {
            settle(&menu.label, row);
        }
        for (k, path) in &paths {
            for row in menu.subs.get_mut(k).into_iter().flat_map(|s| &mut s.rows) {
                settle(path, row);
            }
        }
    }
}

/// The rows that are on in the Multitrack editor and off with nothing open.
fn needs_session() -> &'static HashSet<String> {
    static ALL: OnceLock<HashSet<String>> = OnceLock::new();
    ALL.get_or_init(|| {
        let on = |scene| -> HashSet<String> {
            let mut all = HashSet::new();
            for m in crate::menus::menus_for(scene) {
                let mut keep = |above: String, rows: &[Row]| {
                    let items = rows.iter().filter(|r| r.kind == Kind::Item && !r.disabled);
                    all.extend(items.map(|r| format!("{above} > {}", r.label)));
                };
                keep(m.label.clone(), &m.dropdown.rows);
                for (k, sub) in &m.subs {
                    keep(format!("{} > {}", m.label, m.sub_path(k)), &sub.rows);
                }
            }
            all
        };
        let none = on(Scene::Empty);
        on(Scene::Multitrack)
            .into_iter()
            .filter(|p| !none.contains(p))
            .collect()
    })
}

const SELECT_ALL: &str = "Edit > Select > Select All";
const DESELECT_ALL: &str = "Edit > Select > Deselect All";
/// The tools in the order of the tool strip, which starts them at 2.
const TOOLS: [&str; 8] = [
    "Move",
    "Razor",
    "Slip",
    "Time Selection",
    "Box Select (Spectrum)",
    "Lasso Select (Spectrum)",
    "Brush Select (Spectrum)",
    "Spot Repair (Spectrum)",
];
