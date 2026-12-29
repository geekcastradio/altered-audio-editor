// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The QuickPass panel (`src/panels/quickpass/QuickPassPanel.svelte`): finds silences, noises,
//! clicks, clipping or sound in the clips, or in the open file while the Waveform editor is in
//! front, lists them, and fixes the picked ones or all of them. The rules, settings and presets are
//! the app's own (`quickpass_scan.rs`, `quickpass_edit.rs`); the scanning and fixing is in
//! `quickpass_run.rs`.

use std::collections::{HashMap, HashSet};

use egui::Pos2;
use serde_json::{json, Value};

use crate::choices::readout;
use crate::context::Item;
use crate::form::{Face, Form};
use crate::quickpass_scan::{data, sanitize_settings, scan_actions, Finding, Settings};
use crate::shell::{Scene, View};
use crate::theme::*;

pub const ID: &str = "quickpass";
pub const KEY: &str = "quickpass.settings";
pub const PRESETS_KEY: &str = "quickpass.presets";
pub const PRESET_KEY: &str = "quickpass.preset";
pub(crate) const PRESET_PROMPT: &str = "prompt:quickpass-preset";
const ROWS: &str = "quickpass:rows";
const ROW: f32 = 23.0;
/// The height of the line of headings.
const HEADS: f32 = 21.0;

/// What the list looked like before a fix, so an Undo puts the findings back as they were.
#[derive(Clone, Debug)]
pub struct Step {
    /// Where the history was after the fix.
    pub at: usize,
    pub found: Vec<Finding>,
    pub done: HashMap<String, &'static str>,
}

#[derive(Default)]
pub struct Panel {
    pub settings: Set,
    pub preset: String,
    /// Presets saved here: name and settings.
    pub mine: Vec<(String, Settings)>,
    /// The Settings view is in front of the Findings list.
    pub settings_view: bool,
    pub found: Vec<Finding>,
    /// What was done to each finding that is fixed.
    pub done: HashMap<String, &'static str>,
    pub picked: HashSet<String>,
    pub scanned: bool,
    /// Tracks the scan leaves alone, by name and which of that name, so moving tracks about does
    /// not leave out another one.
    pub skipped: HashSet<(String, usize)>,
    /// The list has the keyboard.
    pub focus: bool,
    pub steps: Vec<Step>,
    /// The samples in a second of the times in the list.
    pub rate: f64,
    /// The list is of the open file, not of the session.
    pub of_file: bool,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) running: Option<crate::quickpass_run::Running>,
}

/// The settings, starting as the app's own.
#[derive(Clone, Debug)]
pub struct Set(pub Settings);

impl Default for Set {
    fn default() -> Self {
        Self(crate::quickpass_scan::defaults())
    }
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

fn list(key: &str) -> &'static [Value] {
    data()[key].as_array().map_or(&[], Vec::as_slice)
}

/// "click" and "clicks" for a scan.
pub(crate) fn nouns(scan: &str) -> [&'static str; 2] {
    let of = list("scanTypes").iter().find(|t| t["id"] == scan);
    let noun = |i: usize| of.and_then(|t| t["noun"][i].as_str()).unwrap_or("");
    [noun(0), noun(1)]
}

/// Each word with a capital.
pub fn capitals(text: &str) -> String {
    let word = |w: &str| {
        let mut c = w.chars();
        c.next()
            .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    };
    text.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

pub(crate) fn verb(action: &str) -> &'static str {
    match action {
        "repair" => "Repair",
        "duck" => "Turn Down",
        "split" => "Split",
        "mark" => "Mark",
        _ => "Strip",
    }
}

fn fix_by(action: &str) -> &'static str {
    match action {
        "remove" => "Strip (leave a gap)",
        a => verb(a),
    }
}

fn action_text(action: &str) -> &'static str {
    match action {
        "repair" => "Repairing it (the clip gets a repaired copy of its audio)",
        "remove" => "Stripping it (the audio goes, the gap stays so tracks stay in step)",
        "duck" => "Turning it down (clips stay whole)",
        "split" => "Splitting at it",
        _ => "Marking it",
    }
}

const GAPS: [(&str, &str, &str); 3] = [
    ("none", "Leave them open", "no, leave them open"),
    ("track", "Close on that track", "this track only"),
    ("all", "Close on all tracks", "all tracks"),
];

/// A number of the Settings view: its setting, the words before it, its unit, and what the setting
/// is multiplied by to be shown.
type Number = (&'static str, &'static str, &'static str, f64);

/// The groups of the Settings view for a scan, and what stands under them.
fn groups(scan: &str) -> (Vec<(&'static str, Vec<Number>)>, &'static str) {
    match scan {
        "clicks" => (
            vec![(
                "Define a click as",
                vec![
                    ("clickSensitivity", "Sensitivity", "%", 1.0),
                    ("clickWidthMs", "No longer than", "ms", 1.0),
                    ("clickFloorDb", "Smallest click", "dB", 1.0),
                ],
            )],
            "Each click is filled from the sound on either side. Repair writes a copy of the clip's audio with the chosen clicks fixed; the original file is never changed, and undo puts the clip back.",
        ),
        "clipping" => (
            vec![(
                "Define clipping as",
                vec![
                    ("clipDb", "Samples at or above", "dBFS", 1.0),
                    ("clipLongestMs", "Flat for no more than", "ms", 1.0),
                ],
            )],
            "Repair rebuilds each flattened peak from the shape on either side, in a copy of the clip's audio. Rebuilt peaks can go above full scale, so lower the clip gain a little or add a Limiter afterward.",
        ),
        "noise" => (
            vec![(
                "Define a short noise as",
                vec![
                    ("quietDb", "Louder than", "dB", 1.0),
                    ("maxBurstSec", "Lasting no more than", "ms", 1000.0),
                    ("guardSec", "With quiet either side of", "ms", 1000.0),
                ],
            )],
            "",
        ),
        _ => (
            vec![
                (
                    "Define silence as",
                    vec![
                        ("quietDb", "Level below", "dB", 1.0),
                        ("minQuietSec", "For more than", "ms", 1000.0),
                    ],
                ),
                (
                    "Define sound as",
                    vec![
                        ("contentDb", "Level above", "dB", 1.0),
                        ("minContentSec", "For more than", "ms", 1000.0),
                    ],
                ),
            ],
            "",
        ),
    }
}

/// How many times a setting is shown bigger than it is kept.
fn times(key: &str) -> f64 {
    if key.ends_with("Sec") {
        1000.0
    } else {
        1.0
    }
}

impl Panel {
    pub fn busy(&self) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        return self.running.is_some();
        #[cfg(not(all(feature = "media", not(test))))]
        false
    }

    pub fn s(&self) -> &Settings {
        &self.settings.0
    }

    /// Every preset for the scan: the app's own, then the ones saved here.
    fn presets(&self) -> Vec<(String, Settings)> {
        let own = list("presets").iter().map(|p| {
            (
                text(p, "name").to_string(),
                sanitize_settings(&p["settings"]),
            )
        });
        own.chain(self.mine.iter().cloned())
            .filter(|p| p.1.scan == self.s().scan)
            .collect()
    }

    fn built_in(&self) -> bool {
        list("presets").iter().any(|p| p["name"] == self.name())
    }

    fn name(&self) -> &str {
        match self.preset.as_str() {
            "" => "Default",
            n => n,
        }
    }

    fn known(&self) -> bool {
        self.presets().iter().any(|p| p.0 == self.name())
    }

    fn take_preset(&mut self, name: &str) {
        if let Some((name, s)) = self.presets().into_iter().find(|p| p.0 == name) {
            (self.preset, self.settings) = (name, Set(s));
        }
    }

    fn set(&mut self, key: &str, v: Value) {
        let mut all = self.s().to_json();
        all[key] = v;
        self.settings = Set(sanitize_settings(&all));
    }

    /// Another kind of scan starts from its own first preset, so the settings make sense for it.
    fn choose_scan(&mut self, scan: &str) {
        if scan == self.s().scan {
            return;
        }
        self.set("scan", json!(scan));
        let first = list("presets")
            .iter()
            .find(|p| p["settings"]["scan"] == scan);
        if let Some(p) = first {
            self.take_preset(text(p, "name"));
        }
        self.clear();
        #[cfg(all(feature = "media", not(test)))]
        {
            self.running = None;
        }
    }

    pub(crate) fn clear(&mut self) {
        self.found.clear();
        self.done.clear();
        self.picked.clear();
        self.steps.clear();
        self.scanned = false;
    }

    /// The findings not fixed yet.
    pub(crate) fn waiting(&self) -> impl Iterator<Item = &Finding> {
        self.found.iter().filter(|f| !self.done.contains_key(&f.id))
    }

    /// The picked ones that are not fixed yet.
    pub(crate) fn target(&self) -> Vec<Finding> {
        let picked = |f: &&Finding| self.picked.contains(&f.id);
        self.waiting().filter(picked).cloned().collect()
    }

    fn can_strip(&self) -> bool {
        scan_actions(&self.s().scan).iter().any(|a| a == "remove")
    }

    /// The settings, the saved presets and the one that is chosen, as both interfaces keep them.
    pub fn saved(&self) -> [(&'static str, Value); 3] {
        let one = |(n, s): &(String, Settings)| json!({ "name": n, "settings": s.to_json() });
        [
            (KEY, self.s().to_json()),
            (PRESETS_KEY, self.mine.iter().map(one).collect()),
            (PRESET_KEY, json!(self.name())),
        ]
    }

    pub fn load(&mut self, get: impl Fn(&str) -> Value) {
        self.settings = Set(sanitize_settings(&get(KEY)));
        let own = get(PRESETS_KEY);
        let all = own.as_array().map_or(&[][..], Vec::as_slice);
        self.mine = all
            .iter()
            .filter(|p| !text(p, "name").trim().is_empty())
            .map(|p| {
                (
                    text(p, "name").to_string(),
                    sanitize_settings(&p["settings"]),
                )
            })
            .collect();
        if let Some(n) = get(PRESET_KEY).as_str() {
            self.preset = n.to_string();
        }
    }
}

impl View {
    /// The Waveform editor is in front with a file: that is what is scanned.
    pub(crate) fn quickpass_of_file(&self) -> bool {
        self.scene == Scene::Waveform && self.wave_doc.is_some()
    }

    /// How a track is known to the list of those left out.
    pub fn called(&self, i: usize) -> (String, usize) {
        let name = self.tracks.get(i).map_or("", |t| t.name.as_str());
        let same = self.tracks.iter().take(i).filter(|t| t.name == name);
        (name.to_string(), same.count())
    }

    /// The tracks that hold audio, by number.
    fn scannable(&self) -> Vec<usize> {
        let with =
            |(i, t): (usize, &crate::multitrack::DemoTrack)| (!t.clips.is_empty()).then_some(i);
        self.tracks.iter().enumerate().filter_map(with).collect()
    }

    /// The clips a scan goes over: the picked ones, or all that play. Locked clips and the tracks
    /// that were left out are never in it.
    pub fn quickpass_clips(&self) -> Vec<(usize, usize)> {
        let chosen = self.chosen_clips();
        let mut out = Vec::new();
        for (i, t) in self.tracks.iter().enumerate() {
            for (j, c) in t.clips.iter().enumerate() {
                let wanted = match chosen.is_empty() {
                    true => !t.muted && !c.muted,
                    false => chosen.contains(&(i, j)),
                };
                if wanted && !c.locked && !self.quickpass.skipped.contains(&self.called(i)) {
                    out.push((i, j));
                }
            }
        }
        out
    }

    pub(crate) fn quickpass_form(&self, f: &mut Form) {
        let q = &self.quickpass;
        let s = q.s();
        let w = f.width();
        let left = 72.0;
        let name = |f: &mut Form, text: &str| {
            let b = f.at(0.0, left - 8.0, 22.0);
            f.text(b, text, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        };
        name(f, "Scan for");
        let label = list("scanTypes")
            .iter()
            .find(|t| t["id"] == s.scan.as_str())
            .map_or("", |t| text(t, "label"));
        let b = f.at(left, w - left, 22.0);
        f.pick(b, label, true, "list:qp-scan");
        f.gap(27.0);
        name(f, "Preset");
        let known = q.known();
        let b = f.at(left, w - left - 48.0, 22.0);
        f.pick(
            b,
            if known { q.name() } else { "Custom" },
            true,
            "list:qp-presets",
        );
        let own = known && !q.built_in();
        let b = f.at(w - 46.0, 22.0, 22.0);
        f.icon(b, "qp-save", TEXT_DIM, "save:");
        let b = f.at(w - 22.0, 22.0, 22.0);
        let ink = if own { TEXT_DIM } else { BORDER_STRONG };
        f.icon(b, "qp-forget", ink, if own { "forget:" } else { "" });
        f.gap(30.0);
        let on = usize::from(q.settings_view);
        for (i, words) in ["Findings", "Settings"].iter().enumerate() {
            let b = f.at(i as f32 * w * 0.5, w * 0.5, 20.0);
            let (fill, ink) = match i == on {
                true => (ACCENT, egui::Color32::WHITE),
                false => (SURFACE_0, TEXT_DIM),
            };
            f.fill(b, fill);
            crate::chain_panel::centred(f, b, words, ink);
            f.press(b, &format!("view:{i}"));
        }
        let b = f.at(0.0, w, 20.0);
        f.edge(b, BORDER_STRONG);
        f.gap(26.0);
        let b = f.at(-8.0, w + 16.0, 1.0);
        f.fill(b, BORDER);
        f.gap(7.0);
        match q.settings_view {
            true => self.quickpass_settings(f),
            false => self.quickpass_findings(f, left),
        }
    }

    fn quickpass_settings(&self, f: &mut Form) {
        let q = &self.quickpass;
        let s = q.s();
        let values = s.to_json();
        let number = |f: &mut Form, (key, words, unit, by): Number| {
            let b = f.at(0.0, 134.0, 22.0);
            f.text(b, words, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let v = values[key].as_f64().unwrap_or(0.0) * by;
            let shown = format!("{}", (v * 100.0).round() / 100.0);
            let b = f.at(138.0, 56.0, 22.0);
            f.field(b, &shown, &format!("number:{key}"));
            let b = f.at(198.0, 40.0, 22.0);
            f.text(b, unit, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            f.gap(27.0);
        };
        let (groups, hint) = groups(&s.scan);
        for (title, numbers) in groups {
            f.section(title, |f| {
                for n in numbers {
                    number(f, n);
                }
            });
        }
        if hint.is_empty() {
            let b = f.at(0.0, 100.0, 22.0);
            f.button(b, "Find Levels", !q.busy(), "levels:");
            f.gap(32.0);
        } else {
            f.note(hint);
            f.gap(10.0);
        }
        f.section("Fix by", |f| {
            let b = f.at(0.0, f.width(), 22.0);
            f.pick(b, action_text(&s.action), true, "list:qp-does");
            f.gap(27.0);
            if s.action == "remove" {
                number(f, ("keepMs", "Keep a pause of", "ms", 1.0));
                let b = f.at(0.0, 134.0, 22.0);
                f.text(
                    b,
                    "Close gaps after fixing",
                    FONT_SIZE_SMALL,
                    TEXT_DIM,
                    Face::Plain,
                );
                f.gap(22.0);
                let gap = GAPS.iter().find(|g| g.0 == s.ripple).unwrap_or(&GAPS[0]);
                let b = f.at(0.0, f.width(), 22.0);
                f.pick(b, gap.2, true, "list:qp-closes");
                f.gap(27.0);
            }
            if s.action == "duck" {
                number(f, ("duckDb", "Lower by", "dB", 1.0));
            }
        });
    }

    fn quickpass_findings(&self, f: &mut Form, left: f32) {
        let q = &self.quickpass;
        let s = q.s();
        let w = f.width();
        let row = |f: &mut Form, words: &str, shown: &str, act: &str| {
            let b = f.at(0.0, left - 8.0, 22.0);
            f.text(b, words, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let b = f.at(left, w - left, 22.0);
            f.pick(b, shown, true, act);
            f.gap(27.0);
        };
        row(f, "Fix by", fix_by(&s.action), "list:qp-fixes");
        let tracks = self.scannable();
        if tracks.len() > 1 && !self.quickpass_of_file() {
            let left_out = tracks
                .iter()
                .filter(|t| q.skipped.contains(&self.called(**t)))
                .count();
            let shown = match left_out {
                0 => "All tracks".to_string(),
                n => format!("{} of {} tracks", tracks.len() - n, tracks.len()),
            };
            let b = f.at(0.0, left - 8.0, 22.0);
            f.text(b, "Tracks", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let b = f.at(left, w - left, 22.0);
            f.fill(b, SURFACE_0);
            f.edge(b, BORDER_STRONG);
            let words = f.at(left + 7.0, w - left - 14.0, 22.0);
            f.text(words, &shown, FONT_SIZE_SMALL, TEXT, Face::Plain);
            let wide = crate::form::measure(&shown, FONT_SIZE_SMALL, false);
            let tip = f.at(left + 9.0 + wide, 12.0, 22.0);
            f.text(tip, "▾", FONT_SIZE_SMALL, TEXT, Face::Plain);
            f.press(b, "list:qp-tracks");
            f.gap(27.0);
        }
        if s.action == "remove" {
            let gap = GAPS.iter().find(|g| g.0 == s.ripple).unwrap_or(&GAPS[0]);
            row(f, "Gaps", gap.1, "list:qp-gaps");
        }
        let waiting = q.waiting().count();
        let does = verb(&s.action);
        let b = f.at(-8.0, w + 16.0, 1.0);
        f.fill(b, BORDER);
        f.gap(4.0);
        // What scans is at the left, what fixes at the right.
        let all = format!("{does} All");
        let wide = |l: &str| crate::form::measure(l, 11.0, false) + 18.0;
        let right: f32 = [does, &all, "Clear Fixed"]
            .iter()
            .map(|l| wide(l) + 3.0)
            .sum();
        let mut x = -2.0;
        let mut put = |f: &mut Form, label: &str, on: bool, act: &str, main: bool| {
            let wide = match main {
                true => wide(label).max(64.0),
                false => wide(label),
            };
            if label == does && x + right <= w + 5.0 {
                x = w + 5.0 - right;
            }
            if x > 0.0 && x + wide > w + 3.0 {
                x = -2.0;
                f.gap(25.0);
            }
            let b = f.at(x, wide, 22.0);
            match main {
                true => f.main_button(b, label, on, act),
                false => {
                    f.fill(b, SURFACE_0);
                    f.edge(b, if on { BORDER_STRONG } else { BORDER });
                    let ink = if on { TEXT } else { TEXT_FAINT };
                    f.text(
                        b.translate(egui::vec2(9.0, 0.0)),
                        label,
                        11.0,
                        ink,
                        Face::Plain,
                    );
                    if on {
                        f.press(b, act);
                    }
                }
            }
            x += wide + 3.0;
        };
        if q.busy() {
            let share = (self.quickpass_share() * 100.0) as u32;
            put(f, &format!("Scanning {share}%"), false, "", true);
            put(f, "Cancel", true, "cancel:", false);
        } else {
            put(f, "Scan", true, "scan:", true);
        }
        put(f, does, !q.target().is_empty(), "fix:", false);
        put(f, &all, waiting > 0, "fix-all:", false);
        put(f, "Clear Fixed", !q.done.is_empty(), "clear:", false);
        f.gap(27.0);
        let (x0, x1) = (f.body.min.x - 8.0, f.body.max.x + 8.0);
        let edge = |a: f32, b: f32| crate::shell::r(x0, a, x1, b);
        f.fill(edge(f.y, f.y + 1.0), BORDER);
        f.gap(1.0);
        let part = (w - 18.0) / 4.0;
        let cells = [
            (0.0, part * 0.8),
            (part * 0.8 + 6.0, part),
            (part * 1.8 + 12.0, part),
            (part * 2.8 + 18.0, part * 1.2),
        ];
        let heads = ["Fixed", "Start", "Length", "Clip"];
        f.fill(edge(f.y, f.y + HEADS), SURFACE_1);
        for (k, (x, wide)) in cells.iter().enumerate() {
            let b = f.at(*x, *wide, HEADS);
            f.text(b, heads[k], FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        }
        f.gap(HEADS);
        f.fill(edge(f.y, f.y + 1.0), BORDER);
        f.gap(1.0);
        let foot = f.body.max.y - 22.0;
        let rows = edge(f.y, foot.max(f.y));
        let scroll = self.small.scroll.get(ROWS).copied().unwrap_or(0.0);
        let many = nouns(&s.scan);
        f.fill(rows, SURFACE_0);
        let say = |f: &mut Form, words: &str| {
            f.gap(8.0);
            f.body.min.x += 8.0;
            f.body.max.x -= 8.0;
            for l in crate::form::lines(words, f.width()) {
                let b = f.at(0.0, f.width(), 18.0);
                f.text(b, &l, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
                f.gap(18.0);
            }
            f.body.min.x -= 8.0;
            f.body.max.x += 8.0;
        };
        f.pane(ROWS, rows, 0.0, scroll, |f| {
            if !q.scanned {
                let chosen = self.chosen_clips().len();
                let over = match (self.quickpass_of_file(), chosen) {
                    (true, _) => "the open file".to_string(),
                    (_, 0) => "all clips on tracks that play".into(),
                    (_, 1) => "1 selected clip".into(),
                    (_, n) => format!("{n} selected clips"),
                };
                say(
                    f,
                    &format!(
                    "Scans {over}. Press Scan to list the {}. Nothing changes until you fix them.",
                    many[1]
                ),
                );
            } else if q.found.is_empty() {
                say(
                    f,
                    &format!(
                        "No {} found. Try adjusting the levels or times in Settings.",
                        many[1]
                    ),
                );
            }
            for d in &q.found {
                let line = f.at(0.0, f.width(), ROW);
                let done = q.done.get(&d.id);
                if q.picked.contains(&d.id) {
                    f.fill(line, ACCENT);
                }
                if done.is_none() {
                    f.press(line, &format!("row:{}", d.id));
                }
                let ink = match (done.is_some(), q.picked.contains(&d.id)) {
                    (true, _) => TEXT_FAINT,
                    (_, true) => egui::Color32::WHITE,
                    _ => TEXT,
                };
                let time = |v: f64| readout(v / q.rate.max(1.0));
                let shown = [
                    done.map_or(String::new(), |d| d.to_string()),
                    time(d.start),
                    time(d.end - d.start),
                    d.clip_name.clone(),
                ];
                for (k, (x, wide)) in cells.iter().enumerate() {
                    // What was done may run into the gap beside it.
                    let wide = if k == 0 { wide + 6.0 } else { *wide };
                    let b = f.at(x + 8.0, wide, ROW);
                    f.line(b, &shown[k], FONT_SIZE_SMALL, ink);
                }
                f.gap(ROW);
            }
        });
        f.fill(edge(foot, foot + 1.0), BORDER);
        if q.busy() {
            let share = self.quickpass_share();
            f.bar(edge(foot - 6.0, foot), share);
        }
        let fixed = q.done.len();
        let said = match q.scanned {
            _ if q.busy() => format!("{}...", self.quickpass_progress()),
            false => "Ready.".to_string(),
            true => format!(
                "{waiting} {} to fix{}.",
                many[usize::from(waiting != 1)],
                if fixed > 0 {
                    format!(", {fixed} fixed")
                } else {
                    String::new()
                }
            ),
        };
        f.text(
            edge(foot + 1.0, foot + 22.0).shrink2(egui::vec2(8.0, 0.0)),
            &said,
            FONT_SIZE_SMALL,
            TEXT_DIM,
            Face::Plain,
        );
    }

    /// The rows of one of the panel's lists.
    pub(crate) fn quickpass_lists(&self, which: &str) -> Vec<(String, String)> {
        let q = &self.quickpass;
        let actions = scan_actions(&q.s().scan);
        let named = |name: &dyn Fn(&str) -> &'static str| {
            let row = |a: &String| (name(a).to_string(), format!("action:{a}"));
            actions.iter().map(row).collect()
        };
        match which {
            "scan" => list("scanTypes")
                .iter()
                .map(|t| {
                    (
                        text(t, "label").into(),
                        format!("scan-for:{}", text(t, "id")),
                    )
                })
                .collect(),
            "presets" => {
                let all = q.presets().into_iter();
                all.map(|p| (p.0.clone(), format!("preset:{}", p.0)))
                    .collect()
            }
            "fixes" => named(&|a| fix_by(a)),
            "does" => named(&|a| action_text(a)),
            "gaps" => GAPS
                .iter()
                .map(|g| (g.1.into(), format!("ripple:{}", g.0)))
                .collect(),
            "closes" => GAPS
                .iter()
                .map(|g| (g.2.into(), format!("ripple:{}", g.0)))
                .collect(),
            _ => {
                let row = |i: &usize| {
                    let on = if q.skipped.contains(&self.called(*i)) {
                        "\u{2003}"
                    } else {
                        "✓"
                    };
                    (
                        format!("{on} {}", self.tracks[*i].name),
                        format!("track:{i}"),
                    )
                };
                let mut out: Vec<_> = self.scannable().iter().map(row).collect();
                out.push(("Scan All Tracks".into(), "track:all".into()));
                out
            }
        }
    }

    /// What a press in the panel asks for.
    pub(crate) fn quickpass_act(&mut self, act: &str, w: f32, h: f32) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let who = rest.parse::<usize>().map(|i| self.called(i));
        let q = &mut self.quickpass;
        match what {
            "view" => q.settings_view = rest == "1",
            "scan-for" => q.choose_scan(rest),
            "preset" => q.take_preset(rest),
            "action" => q.set("action", json!(rest)),
            "ripple" => q.set("ripple", json!(rest)),
            "track" => match who {
                Ok(who) => {
                    if !q.skipped.remove(&who) {
                        q.skipped.insert(who);
                    }
                }
                Err(_) => q.skipped.clear(),
            },
            "save" => {
                let now = match q.known() && !q.built_in() {
                    true => q.name().to_string(),
                    false => String::new(),
                };
                return self.ask_text(PRESET_PROMPT, "Save Preset", "Preset name", "Save", now);
            }
            "forget" => {
                let gone = q.name().to_string();
                q.mine.retain(|p| p.0 != gone);
                q.preset = "Default".into();
                q.settings = Set::default();
            }
            "clear" => {
                let done = std::mem::take(&mut q.done);
                q.found.retain(|f| !done.contains_key(&f.id));
                q.steps.clear();
            }
            "row" => return self.quickpass_pick(rest, w, h),
            "scan" => return self.quickpass_scan(false),
            "levels" => return self.quickpass_scan(true),
            "cancel" => return self.quickpass_stop(),
            "fix" | "strip" => {
                let list = q.target();
                let action = self.quickpass_action(what == "strip");
                return self.quickpass_fix(list, &action);
            }
            "fix-all" | "strip-all" => {
                let list = q.waiting().cloned().collect();
                let action = self.quickpass_action(what == "strip-all");
                return self.quickpass_fix(list, &action);
            }
            "all" => {
                let all = q.waiting().map(|f| f.id.clone()).collect();
                q.picked = all;
                return;
            }
            _ => return,
        }
        self.quickpass_keep();
    }

    fn quickpass_action(&self, strip: bool) -> String {
        match strip {
            true => "remove".into(),
            false => self.quickpass.s().action.clone(),
        }
    }

    /// What was kept from before.
    pub fn quickpass_kept(&mut self) {
        let mut kept = std::mem::take(&mut self.quickpass);
        kept.load(|key| self.saved_value(key));
        self.quickpass = kept;
    }

    /// Keeps the settings for the next start.
    fn quickpass_keep(&mut self) {
        for (key, v) in self.quickpass.saved() {
            self.save_value(key, v);
        }
    }

    /// A number typed on the Settings view.
    pub(crate) fn quickpass_typed(&mut self, key: &str, text: &str) {
        if let Some(v) = crate::dial_input::parse_number(text) {
            self.quickpass.set(key, json!(v / times(key)));
            self.quickpass_keep();
        }
    }

    /// The name typed for a preset.
    pub fn quickpass_named(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if list("presets").iter().any(|p| p["name"] == name) {
            self.chosen = Some("That name is used by a built-in preset. Pick another.".into());
            return;
        }
        let q = &mut self.quickpass;
        q.mine.retain(|p| p.0 != name);
        q.mine.push((name.to_string(), q.settings.0.clone()));
        q.preset = name.to_string();
        self.quickpass_keep();
    }

    /// A press on a finding picks it and goes there. Ctrl adds it or takes it out.
    fn quickpass_pick(&mut self, id: &str, w: f32, h: f32) {
        let q = &mut self.quickpass;
        q.focus = true;
        if !self.ctrl {
            q.picked.clear();
        }
        if !q.picked.remove(id) {
            q.picked.insert(id.to_string());
        }
        let Some(at) = q.found.iter().find(|f| f.id == id).map(|f| f.start) else {
            return;
        };
        let at = (at / q.rate.max(1.0)) as f32;
        match self.quickpass_of_file() {
            true => self.seek_sound(at),
            false => self.go_to(w, h, at),
        }
    }

    /// Delete strips the picked findings, whatever Fix by is set to, and Ctrl+A picks them all. The
    /// list has to have been pressed last.
    pub(crate) fn quickpass_key(&mut self, press: &crate::keys::Press) -> bool {
        let q = &self.quickpass;
        if !q.focus || q.settings_view || press.alt {
            return false;
        }
        let act = match (press.key.as_str(), press.ctrl) {
            ("Delete" | "Backspace", false) if q.can_strip() && !q.target().is_empty() => "strip:",
            ("a" | "A", true) if q.scanned => "all:",
            _ => return false,
        };
        let (w, h) = self.size;
        self.quickpass_act(act, w, h);
        true
    }

    /// The finding under the pointer is picked for its menu. False when there is none.
    pub(crate) fn quickpass_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) || at.y < rect.min.y + 24.0 {
            return false;
        }
        let act = self.small_form(ID, rect).hit(at).unwrap_or_default();
        let Some(id) = act.strip_prefix("row:") else {
            return true;
        };
        let q = &mut self.quickpass;
        q.focus = true;
        if !q.picked.contains(id) {
            q.picked = HashSet::from([id.to_string()]);
        }
        self.open_context("quickpass", at);
        true
    }

    pub(crate) fn quickpass_rows(&self) -> Vec<Item> {
        let q = &self.quickpass;
        let (n, all) = (q.target().len(), q.waiting().count());
        let (strip, does) = (q.can_strip(), verb(&q.s().action));
        let some = match n {
            0 | 1 => "Strip Selected".to_string(),
            n => format!("Strip {n} Selected"),
        };
        let with = |i: Item, keys: &str| Item {
            shortcut: keys.into(),
            ..i
        };
        vec![
            with(Item::new(&some, "qp:strip:").on(strip && n > 0), "Delete"),
            Item::new("Strip All", "qp:strip-all:").on(strip && all > 0),
            Item::sep(),
            Item::new(&format!("{does} Selected"), "qp:fix:").on(n > 0),
            Item::new(&format!("{does} All"), "qp:fix-all:").on(all > 0),
            Item::sep(),
            with(Item::new("Select All", "qp:all:"), "Ctrl+A"),
        ]
    }

    /// After an Undo of a fix the findings are what they were before it.
    pub fn quickpass_follow(&mut self) {
        if self.quickpass.steps.is_empty() || self.quickpass_of_file() != self.quickpass.of_file {
            return;
        }
        let now = self.history.snapshot().position;
        let q = &mut self.quickpass;
        let mut back = None;
        while q.steps.last().is_some_and(|s| s.at > now) {
            back = q.steps.pop();
        }
        if let Some(s) = back {
            (q.found, q.done) = (s.found, s.done);
            q.picked.clear();
        }
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    fn quickpass_progress(&self) -> String {
        String::new()
    }
    fn quickpass_share(&self) -> f32 {
        0.0
    }
    pub fn quickpass_scan(&mut self, _: bool) {}
    fn quickpass_stop(&mut self) {}
    fn quickpass_fix(&mut self, _: Vec<Finding>, _: &str) {}
}
