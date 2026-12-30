// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Small controls of the window that act where they stand: the row that adds tracks, the level box
//! over the waveform, the Files panel's search, and the switches of the View menu that go with
//! them (HUD, Average Level, the modes).

use crate::shell::{layout, r, Scene, View};
use egui::{Pos2, Rect};
#[cfg(all(feature = "media", not(test)))]
use serde_json::json;

/// What typing in the Files search is kept under.
pub const FILES: &str = "files";
const FIND: &str = "number:query";
/// The add-track row: where each starts and ends from the panel's left edge, and what it adds.
const ADDS: [(f32, f32, &str); 4] = [
    (5.0, 52.0, "Mono Track"),
    (54.0, 106.0, "Stereo Track"),
    (107.0, 149.0, "MIDI Track"),
    (150.0, 190.0, "Bus Track"),
];
/// Frames in each block the average level is worked out over.
const RMS_BLOCK: usize = 1024;

/// The average level of a file: a value from 0 to 1 for each side of each block.
#[derive(Clone, Debug, Default)]
pub struct Averages {
    of: Option<crate::audio::Audio>,
    doc: Option<std::sync::Arc<serde_json::Value>>,
    pub blocks: std::sync::Arc<Vec<[f32; 2]>>,
}

#[derive(Default)]
pub struct Quick {
    /// The Average Level (RMS) shows inside the waveform.
    pub rms: bool,
    /// The level box is hidden.
    pub no_hud: bool,
    /// The Voice Chain's result is not drawn over the waveform.
    pub no_chain: bool,
    /// Selections settle on the nearest zero crossings.
    pub zero: bool,
    pub query: String,
    /// How far the list is scrolled.
    pub down: f32,
    /// The level box being dragged: from where, and the decibels it is at.
    pub level: Option<(Pos2, f32)>,
    averages: Averages,
    coming: Option<std::sync::mpsc::Receiver<Averages>>,
}

impl Quick {
    /// The file is closed: what was measured of it goes.
    pub(crate) fn let_go(&mut self) {
        self.averages = Averages::default();
        self.coming = None;
    }
}

/// The level box over the first lane, in the middle of the editor.
pub fn level_box(editor: Rect) -> Rect {
    let (_, _, top, _) = crate::waveform::lane_box(editor);
    let x = editor.center().x.round();
    r(x - 48.0, top + 10.0, x + 48.0, top + 34.0)
}

fn search_box(files: Rect) -> Rect {
    r(
        files.min.x + 128.0,
        files.min.y + 29.0,
        files.max.x - 4.0,
        files.min.y + 47.0,
    )
}

impl View {
    /// The files listed now: the ones the search finds.
    pub fn shown_files(&self) -> Vec<usize> {
        let q = self.files_query().to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        let found = |name: &str| {
            let name = name.to_lowercase();
            words.iter().all(|w| name.contains(w))
        };
        let mut all: Vec<usize> = (0..self.files.len())
            .filter(|i| found(&self.files[*i].name))
            .collect();
        self.sort_files(&mut all);
        // The ones that were never saved come first, as they were made.
        let new = |f: &crate::shell::FileRow| f.path.is_none() && f.stream.is_none();
        all.sort_by_key(|i| !new(&self.files[*i]));
        // A file's other audio streams come right under it.
        let (streams, mut all): (Vec<_>, Vec<_>) = all
            .into_iter()
            .partition(|i| self.files[*i].stream.is_some());
        for i in streams {
            let of = |j: usize| self.files[j].stream.as_ref().map(|s| &s.path);
            let path = of(i);
            let its = |j: &usize| self.files[*j].path.as_ref() == path || of(*j) == path;
            match all.iter().rposition(its) {
                Some(at) => all.insert(at + 1, i),
                None => all.push(i),
            }
        }
        all
    }

    pub(crate) fn files_query(&self) -> &str {
        match &self.small.typing {
            Some((id, _, text, fresh)) if *id == FILES && !fresh => text,
            _ => &self.quick.query,
        }
    }

    pub(crate) fn finding_files(&self) -> bool {
        self.small.typing.as_ref().is_some_and(|t| t.0 == FILES)
    }

    /// Edit > Find: the Files panel's search takes the keyboard.
    pub(crate) fn find_files(&mut self) {
        self.show_panel(FILES);
        self.small.typing = Some((FILES, FIND.into(), self.quick.query.clone(), false));
    }

    pub(crate) fn files_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) -> bool {
        let l = layout(w, h).files;
        if !l.contains(at) || at.y < l.min.y + 50.0 {
            return false;
        }
        let most = self.files_most(l);
        self.quick.down = (self.quick.down.min(most) - lines.signum() * 60.0).clamp(0.0, most);
        true
    }

    /// A press on one of these. True when it was.
    pub(crate) fn quick_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let l = layout(w, h);
        if search_box(l.files).contains(at) {
            self.find_files();
            return true;
        }
        if self.scene == Scene::Multitrack && (24.0..50.0).contains(&(at.y - l.editor.min.y)) {
            let x = at.x - l.editor.min.x;
            if let Some((_, _, name)) = ADDS.iter().find(|a| (a.0..a.1).contains(&x)) {
                let path = format!("Multitrack > Tracks > Add Track > {name}");
                self.choose(&path, w, h);
                return true;
            }
        }
        if self.scene == Scene::Waveform
            && !self.quick.no_hud
            && self.wave_doc.is_some()
            && level_box(l.editor).contains(at)
        {
            self.quick.level = Some((at, 0.0));
            return true;
        }
        false
    }

    /// Whether the level box is under `at`.
    pub(crate) fn over_hud(&self, w: f32, h: f32, at: Pos2) -> bool {
        !self.quick.no_hud && level_box(layout(w, h).editor).contains(at)
    }

    /// The level box follows the pointer: right or up is louder.
    pub(crate) fn quick_dragged(&mut self, at: Pos2) -> bool {
        let Some((from, db)) = self.quick.level.as_mut() else {
            return false;
        };
        let step = if self.shift { 0.02 } else { 0.1 };
        let d = (at.x - from.x) - (at.y - from.y);
        *db = ((d * step).clamp(-30.0, 20.0) * 10.0).round() / 10.0;
        true
    }

    /// Letting go of the level box applies it to the selection, or the whole file.
    pub(crate) fn quick_released(&mut self) {
        if let Some((_, db)) = self.quick.level.take() {
            if db != 0.0 {
                let kept = self.selection;
                self.amplify_range(f64::from(db));
                self.selection = kept;
                self.chosen = Some(format!("Amplify {db:+.1} dB"));
            }
        }
        // A new selection settles on zero crossings when that is switched on.
        #[cfg(all(feature = "media", not(test)))]
        if self.quick.zero && self.anchor.is_some() && self.selection.is_some() {
            let said = self.chosen.clone();
            self.choose(
                "Edit > Zero Crossings > Snap Selection to Zero Crossings",
                self.size.0,
                self.size.1,
            );
            self.chosen = said;
        }
    }

    /// Whether one of these menu rows works and is ticked; None when it is not one.
    pub(crate) fn quick_row(&self, label: &str) -> Option<(bool, bool)> {
        let wave = self.scene == Scene::Waveform && self.wave_doc.is_some();
        Some(match label {
            "Show Average Level (RMS)" => (wave, self.quick.rms),
            "Show HUD" | "Hide HUD" => (wave, !self.quick.no_hud),
            "Show Voice Chain in Waveform" | "Hide Voice Chain in Waveform" => {
                (wave, !self.quick.no_chain)
            }
            "Snap Selections to Zero Crossings (Always)" => (true, self.quick.zero),
            "Music Mode" => (true, self.app_switch("musicMode")),
            "Podcast Mode" => (
                true,
                self.dock.workspace == "default" && !self.app_switch("musicMode"),
            ),
            "Voiceover Mode" => (
                true,
                self.dock.workspace == "voiceover" && !self.app_switch("musicMode"),
            ),
            _ => return None,
        })
    }

    pub(crate) fn app_switch(&self, _key: &str) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        return self.saved_value("app.settings")[_key] == true;
        #[cfg(not(all(feature = "media", not(test))))]
        false
    }

    /// Runs one of these commands. False when `path` is none of them.
    pub(crate) fn quick_command(&mut self, path: &str) -> bool {
        let name = path.rsplit(" > ").next().unwrap_or(path);
        if path == "Edit > Find..." {
            self.find_files();
            return true;
        }
        if self.quick_row(name).is_none() {
            return false;
        }
        match name {
            "Show Average Level (RMS)" => self.quick.rms = !self.quick.rms,
            "Snap Selections to Zero Crossings (Always)" => self.quick.zero = !self.quick.zero,
            "Music Mode" => self.set_music(!self.app_switch("musicMode")),
            "Podcast Mode" | "Voiceover Mode" => {
                self.set_music(false);
                let to = if name == "Podcast Mode" {
                    "default"
                } else {
                    "voiceover"
                };
                self.go_to_workspace(to);
            }
            "Show Voice Chain in Waveform" | "Hide Voice Chain in Waveform" => {
                self.quick.no_chain = !self.quick.no_chain;
            }
            _ => self.quick.no_hud = !self.quick.no_hud,
        }
        #[cfg(all(feature = "media", not(test)))]
        {
            let (rms, hud, zero) = (self.quick.rms, !self.quick.no_hud, self.quick.zero);
            let chain = !self.quick.no_chain;
            self.save_preference(crate::choices::KEY, |v| {
                v["showRms"] = json!(rms);
                v["showHud"] = json!(hud);
                v["showChainWave"] = json!(chain);
                v["snapZero"] = json!(zero);
            });
        }
        true
    }

    /// Music Mode, which is off unless asked for. Turning it off stops the metronome too.
    pub(crate) fn set_music(&mut self, _on: bool) {
        #[cfg(all(feature = "media", not(test)))]
        {
            self.beat.music = _on;
            self.beat.on &= _on;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.app_switch("musicMode") != _on {
            self.save_preference("app.settings", |v| {
                v["musicMode"] = json!(_on);
                if !_on && v["metronome"].is_object() {
                    v["metronome"]["on"] = json!(false);
                }
            });
        }
    }

    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn load_quick(&mut self, editor: Option<&serde_json::Value>) {
        if let Some(v) = editor {
            self.quick.rms = v["showRms"].as_bool().unwrap_or(false);
            self.quick.no_hud = !v["showHud"].as_bool().unwrap_or(true);
            self.quick.no_chain = !v["showChainWave"].as_bool().unwrap_or(true);
            self.quick.zero = v["snapZero"].as_bool().unwrap_or(false);
        }
    }

    /// The average level of the open file while it shows, worked out beside the window. True while
    /// it is being made.
    pub fn poll_averages(&mut self) -> bool {
        if let Some(rx) = &self.quick.coming {
            match rx.try_recv() {
                Ok(a) => {
                    self.quick.averages = a;
                    self.quick.coming = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(_) => self.quick.coming = None,
            }
        }
        let Some(doc) = self.wave_doc.as_ref().filter(|_| self.quick.rms) else {
            return false;
        };
        let now = &self.quick.averages;
        let same = now.of.as_ref().is_some_and(|a| a.same(&doc.source))
            && now
                .doc
                .as_ref()
                .is_some_and(|d| std::sync::Arc::ptr_eq(d, &doc.doc));
        if same {
            return false;
        }
        let (sources, length) = (doc.clip_sources(), doc.length());
        let (of, was) = (doc.source.clone(), doc.doc.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut blocks = Vec::with_capacity(length as usize / RMS_BLOCK + 1);
            let mut buf = vec![0.0f32; RMS_BLOCK * 2];
            let mut scratch = Vec::new();
            for at in (0..length).step_by(RMS_BLOCK) {
                buf.fill(0.0);
                crate::sound::mix_into(&sources, at, &mut buf, &mut scratch, false);
                let mut sum = [0.0f32; 2];
                for f in buf.as_chunks::<2>().0 {
                    sum[0] += f[0] * f[0];
                    sum[1] += f[1] * f[1];
                }
                blocks.push(sum.map(|s| (s / RMS_BLOCK as f32).sqrt()));
            }
            let _ = tx.send(Averages {
                of: Some(of),
                doc: Some(was),
                blocks: std::sync::Arc::new(blocks),
            });
        });
        self.quick.coming = Some(rx);
        true
    }

    /// The average level to draw, when it is switched on.
    pub(crate) fn averages(&self) -> Option<&[[f32; 2]]> {
        (self.quick.rms && !self.quick.averages.blocks.is_empty())
            .then(|| self.quick.averages.blocks.as_slice())
    }
}

/// The average level under a pixel from frame `a` to `b`.
pub(crate) fn average(blocks: &[[f32; 2]], a: f64, b: f64, side: usize) -> f32 {
    let from = (a.max(0.0) / RMS_BLOCK as f64) as usize;
    let to = ((b.max(0.0) / RMS_BLOCK as f64).ceil() as usize)
        .max(from + 1)
        .min(blocks.len());
    let Some(part) = blocks.get(from..to).filter(|p| !p.is_empty()) else {
        return 0.0;
    };
    let sum: f32 = part.iter().map(|v| v[side.min(1)] * v[side.min(1)]).sum();
    (sum / part.len() as f32).sqrt()
}
