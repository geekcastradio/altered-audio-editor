// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The QuickPass panel of the native window: scans the selected clip (or every clip on the tracks
//! that are not muted) and marks, splits or strips what it finds. The scanning rules, settings and
//! presets are the app's own `quickpass_scan.rs`; where the list moves after a strip is its
//! `quickpass_edit.rs`. A scan measures the clips with their gain and fades (not their Voice
//! Chains yet) on its own thread, so the window never waits for it.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Pos2, Rect};

use crate::multitrack::{DemoClip, DemoMarker, DemoTrack, MarkKind};
use crate::quickpass_edit::{cut_range, shift_findings};
use crate::quickpass_scan::{
    data, find_all, sanitize_settings, scan_actions, suggest_levels, window_db, window_peak,
    ClipInfo, ClipLevels, Finding, Settings,
};
use crate::shell::{r, Scene, View, P};
use crate::theme::*;

/// The scans this window can run. Click and clip repair need the repair effects and come later.
const SCANS: [&str; 3] = ["silence", "noise", "audio"];
/// The fixes this window can do. Turn Down needs volume envelopes and comes later.
const ACTIONS: [&str; 3] = ["remove", "split", "mark"];
const WINDOW_MS: u32 = 10;
const ROW: f32 = 20.0;
const FIRST_ROW: f32 = 256.0;

/// Where each clip stood when the list was made: if that changes, the list is out of date.
type Fingerprint = Vec<Vec<(u32, u32, u32)>>;

pub struct Panel {
    pub settings: Settings,
    pub preset: String,
    /// The Settings view is in front of the Findings list.
    pub settings_view: bool,
    pub found: Vec<Finding>,
    pub done: HashSet<String>,
    pub picked: HashSet<String>,
    pub scanned: bool,
    pub scroll: usize,
    pub status: String,
    rate: f64,
    print: Fingerprint,
    running: Option<Receiver<Vec<ClipLevels>>>,
    info: ClipInfo,
    /// The scan that is running only suggests the two levels.
    for_levels: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Panel {
            settings: crate::quickpass_scan::defaults(),
            preset: "Default".to_string(),
            settings_view: false,
            found: Vec::new(),
            done: HashSet::new(),
            picked: HashSet::new(),
            scanned: false,
            scroll: 0,
            status: String::new(),
            rate: 48000.0,
            print: Vec::new(),
            running: None,
            info: HashMap::new(),
            for_levels: false,
        }
    }
}

impl Panel {
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// Takes a preset by name. A fix this window cannot do becomes Mark, which changes no audio.
    fn take_preset(&mut self, p: &serde_json::Value) {
        self.preset = p["name"].as_str().unwrap_or("Default").to_string();
        self.settings = sanitize_settings(&p["settings"]);
        self.status.clear();
        if !ACTIONS.contains(&self.settings.action.as_str()) {
            self.status = "This preset's fix is not in the native window yet. Set to Mark.".into();
            self.settings.action = "mark".into();
        }
    }

    fn presets_for(scan: &str) -> Vec<&'static serde_json::Value> {
        data()["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["settings"]["scan"] == scan)
            .collect()
    }

    fn next_scan(&mut self) {
        let at = SCANS.iter().position(|s| *s == self.settings.scan);
        let scan = SCANS[at.map_or(0, |i| (i + 1) % SCANS.len())];
        if let Some(p) = Self::presets_for(scan).first() {
            self.take_preset(p);
        }
        self.settings.scan = scan.to_string();
        self.clear();
    }

    fn next_preset(&mut self) {
        let list = Self::presets_for(&self.settings.scan);
        let at = list.iter().position(|p| p["name"] == self.preset.as_str());
        if let Some(p) = list.get(at.map_or(0, |i| (i + 1) % list.len().max(1))) {
            self.take_preset(p);
        }
    }

    fn next_action(&mut self) {
        let offered: Vec<String> = scan_actions(&self.settings.scan)
            .into_iter()
            .filter(|a| ACTIONS.contains(&a.as_str()))
            .collect();
        let at = offered.iter().position(|a| *a == self.settings.action);
        if let Some(a) = offered.get(at.map_or(0, |i| (i + 1) % offered.len().max(1))) {
            self.settings.action = a.clone();
        }
    }

    fn next_ripple(&mut self) {
        self.settings.ripple = match self.settings.ripple.as_str() {
            "none" => "track",
            "track" => "all",
            _ => "none",
        }
        .to_string();
    }

    fn clear(&mut self) {
        self.found.clear();
        self.done.clear();
        self.picked.clear();
        self.scanned = false;
        self.scroll = 0;
        self.running = None;
    }

    /// The findings not fixed yet.
    fn waiting(&self) -> impl Iterator<Item = &Finding> {
        self.found.iter().filter(|f| !self.done.contains(&f.id))
    }

    /// One step of a number on the Settings view.
    fn step(&mut self, row: usize, up: bool) {
        let d = if up { 1.0 } else { -1.0 };
        let Some((key, _, step, _)) = rows(&self.settings.scan).get(row).copied() else {
            return;
        };
        let mut v = self.settings.to_json();
        let now = v[key].as_f64().unwrap_or(0.0);
        let next = ((now + d * step) * 1000.0).round() / 1000.0;
        v[key] = serde_json::json!(next.max(if key.ends_with("Db") { -100.0 } else { 0.0 }));
        self.settings = sanitize_settings(&v);
    }
}

/// The numbers the Settings view shows: key, label, step and unit.
fn rows(scan: &str) -> Vec<(&'static str, &'static str, f64, &'static str)> {
    let mut v = vec![
        ("quietDb", "Quiet below", 2.0, "dB"),
        ("contentDb", "Sound above", 2.0, "dB"),
    ];
    match scan {
        "noise" => v.push(("maxBurstSec", "Longest noise", 0.05, "s")),
        "audio" => v.push(("minContentSec", "Shortest sound", 0.025, "s")),
        _ => v.extend([
            ("minQuietSec", "Shortest silence", 0.1, "s"),
            ("minContentSec", "Shortest sound", 0.025, "s"),
            ("keepMs", "Keep a pause of", 25.0, "ms"),
        ]),
    }
    v
}

fn fingerprint(tracks: &[DemoTrack]) -> Fingerprint {
    tracks
        .iter()
        .map(|t| {
            t.clips
                .iter()
                .map(|c| (c.start.to_bits(), c.length.to_bits(), c.offset.to_bits()))
                .collect()
        })
        .collect()
}

/// Takes the stretch from `a` to `b` (seconds) out of a track, leaving the gap.
fn clear_stretch(track: &mut DemoTrack, a: f32, b: f32) {
    let mut out: Vec<DemoClip> = Vec::with_capacity(track.clips.len() + 1);
    for c in track.clips.drain(..) {
        let end = c.start + c.length;
        if end <= a || c.start >= b {
            out.push(c);
            continue;
        }
        if c.start < a - 0.001 {
            out.push(crate::edits::split(&c, a).0);
        }
        if end > b + 0.001 {
            out.push(crate::edits::split(&c, b).1);
        }
    }
    track.clips = out;
}

/// Cuts every clip of a track at `at`.
fn split_track(track: &mut DemoTrack, at: f32) {
    let mut i = 0;
    while i < track.clips.len() {
        if crate::edits::can_split(&track.clips[i], at) {
            let (first, second) = crate::edits::split(&track.clips[i], at);
            track.clips[i] = first;
            track.clips.insert(i + 1, second);
            i += 1;
        }
        i += 1;
    }
}

/// The parts of the panel that take a press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Scan,
    Preset,
    FindingsView,
    SettingsView,
    FixBy,
    Gaps,
    Run,
    Fix,
    FixAll,
    ClearFixed,
    FindLevels,
    Down(usize),
    Up(usize),
    Row(usize),
}

fn boxed(rect: Rect, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    r(
        rect.min.x + x0,
        rect.min.y + y0,
        rect.min.x + x1,
        rect.min.y + y1,
    )
}

/// Where a part of the panel is.
pub fn place(rect: Rect, hit: Hit) -> Rect {
    let b = |x0, y0, x1, y1| boxed(rect, x0, y0, x1, y1);
    match hit {
        Hit::Scan => b(80.0, 30.0, 258.0, 52.0),
        Hit::Preset => b(80.0, 57.0, 210.0, 79.0),
        Hit::FindingsView => b(8.0, 88.0, 133.0, 107.0),
        Hit::SettingsView => b(133.0, 88.0, 258.0, 107.0),
        Hit::FixBy => b(80.0, 120.0, 258.0, 142.0),
        Hit::Gaps => b(80.0, 174.0, 258.0, 196.0),
        Hit::Run => b(6.0, 206.0, 70.0, 227.0),
        Hit::Fix => b(92.0, 206.0, 132.0, 227.0),
        Hit::FixAll => b(135.0, 206.0, 188.0, 227.0),
        Hit::ClearFixed => b(192.0, 206.0, 262.0, 227.0),
        Hit::FindLevels => b(8.0, 262.0, 100.0, 283.0),
        Hit::Down(i) => {
            let y = 118.0 + 24.0 * i as f32;
            b(150.0, y, 170.0, y + 20.0)
        }
        Hit::Up(i) => {
            let y = 118.0 + 24.0 * i as f32;
            b(236.0, y, 256.0, y + 20.0)
        }
        Hit::Row(i) => {
            let y = FIRST_ROW + ROW * i as f32;
            b(0.0, y, rect.width(), y + ROW)
        }
    }
}

/// How many list rows fit above the status line.
fn visible_rows(rect: Rect) -> usize {
    ((rect.height() - FIRST_ROW - 24.0) / ROW).max(0.0) as usize
}

/// What is under `at`.
pub fn hit(rect: Rect, panel: &Panel, at: Pos2) -> Option<Hit> {
    let mut parts = vec![Hit::Scan, Hit::Preset, Hit::FindingsView, Hit::SettingsView];
    if panel.settings_view {
        for i in 0..rows(&panel.settings.scan).len() {
            parts.extend([Hit::Down(i), Hit::Up(i)]);
        }
        parts.push(Hit::FindLevels);
    } else {
        parts.extend([
            Hit::FixBy,
            Hit::Gaps,
            Hit::Run,
            Hit::Fix,
            Hit::FixAll,
            Hit::ClearFixed,
        ]);
        parts.extend((0..visible_rows(rect)).map(Hit::Row));
    }
    parts.into_iter().find(|h| place(rect, *h).contains(at))
}

pub(crate) fn button(p: &P, rect: Rect, label: &str, on: bool, strong: bool) {
    p.rect(rect, if strong && on { ACCENT } else { SURFACE_2 });
    p.outline(rect, BORDER);
    let colour = match (on, strong) {
        (false, _) => TEXT_FAINT,
        (true, true) => GUTTER,
        _ => TEXT,
    };
    p.text_center(
        rect.center().x,
        rect.center().y,
        label,
        FONT_SIZE_SMALL,
        colour,
    );
}

pub(crate) fn picker(p: &P, rect: Rect, value: &str) {
    p.rect(rect, SURFACE_1);
    p.outline(rect, BORDER);
    let clipped = P {
        p: &p.p.with_clip_rect(rect.shrink2(egui::vec2(2.0, 0.0))),
    };
    clipped.text(
        rect.min.x + 6.0,
        rect.center().y,
        value,
        FONT_SIZE_SMALL,
        TEXT,
    );
    p.chevron(rect.max.x - 10.0, rect.center().y, TEXT_DIM);
}

fn verb(action: &str) -> &'static str {
    match action {
        "split" => "Split",
        "mark" => "Mark",
        _ => "Strip",
    }
}

fn clock(seconds: f64) -> String {
    let m = (seconds / 60.0).floor();
    format!("{}:{:06.3}", m as u64, seconds - m * 60.0)
}

pub(crate) fn draw(p: &P, rect: Rect, panel: &Panel) {
    let s = &panel.settings;
    let label = |y: f32, text: &str| {
        p.text(
            rect.min.x + 8.0,
            rect.min.y + y,
            text,
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
    };
    label(41.0, "Scan for");
    let name = data()["scanTypes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|t| t["id"] == s.scan.as_str())
        .and_then(|t| t["label"].as_str())
        .unwrap_or("");
    picker(p, place(rect, Hit::Scan), name);
    label(68.0, "Preset");
    picker(p, place(rect, Hit::Preset), &panel.preset);
    for (h, text, on) in [
        (Hit::FindingsView, "Findings", !panel.settings_view),
        (Hit::SettingsView, "Settings", panel.settings_view),
    ] {
        button(p, place(rect, h), text, true, on);
    }
    p.hline(rect.min.y + 113.0, rect.min.x, rect.max.x, BORDER);
    if panel.settings_view {
        for (i, (key, text, _, unit)) in rows(&s.scan).into_iter().enumerate() {
            let y = 128.0 + 24.0 * i as f32;
            label(y, text);
            button(p, place(rect, Hit::Down(i)), "-", true, false);
            button(p, place(rect, Hit::Up(i)), "+", true, false);
            let v = s.to_json()[key].as_f64().unwrap_or(0.0);
            p.text_center(
                rect.min.x + 203.0,
                rect.min.y + y,
                &format!("{} {unit}", (v * 1000.0).round() / 1000.0),
                FONT_SIZE_SMALL,
                VALUE,
            );
        }
        button(
            p,
            place(rect, Hit::FindLevels),
            "Find Levels",
            !panel.busy(),
            false,
        );
    } else {
        let fix = verb(&s.action);
        label(131.0, "Fix by");
        let by = match s.action.as_str() {
            "remove" => "Strip",
            "split" => "Split",
            _ => "Mark",
        };
        picker(p, place(rect, Hit::FixBy), by);
        label(158.0, "Tracks");
        label(185.0, "Gaps");
        p.text(
            rect.min.x + 86.0,
            rect.min.y + 158.0,
            "All that are not muted",
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
        let gaps = match s.ripple.as_str() {
            "track" => "Close on that track",
            "all" => "Close on all tracks",
            _ => "Leave them open",
        };
        picker(p, place(rect, Hit::Gaps), gaps);
        p.hline(rect.min.y + 202.0, rect.min.x, rect.max.x, BORDER);
        let waiting = panel.waiting().count();
        let scan = if panel.busy() { "Stop" } else { "Scan" };
        button(p, place(rect, Hit::Run), scan, true, true);
        button(
            p,
            place(rect, Hit::Fix),
            fix,
            !panel.picked.is_empty(),
            false,
        );
        button(
            p,
            place(rect, Hit::FixAll),
            &format!("{fix} All"),
            waiting > 0,
            false,
        );
        button(
            p,
            place(rect, Hit::ClearFixed),
            "Clear Fixed",
            !panel.done.is_empty(),
            false,
        );
        p.hline(rect.min.y + 232.0, rect.min.x, rect.max.x, BORDER);
        for (x, text) in [
            (8.0, "Fixed"),
            (58.0, "Start"),
            (126.0, "Length"),
            (186.0, "Clip"),
        ] {
            p.text(
                rect.min.x + x,
                rect.min.y + 243.0,
                text,
                FONT_SIZE_SMALL,
                TEXT_DIM,
            );
        }
        p.hline(rect.min.y + 254.0, rect.min.x, rect.max.x, BORDER);
        for (i, f) in panel
            .found
            .iter()
            .skip(panel.scroll)
            .take(visible_rows(rect))
            .enumerate()
        {
            let row = place(rect, Hit::Row(i));
            if panel.picked.contains(&f.id) {
                p.rect(row, ACCENT_DIM);
            }
            let y = row.center().y;
            if panel.done.contains(&f.id) {
                p.text(rect.min.x + 14.0, y, "yes", FONT_SIZE_SMALL, TEXT_DIM);
            }
            let cells = [
                (58.0, clock(f.start / panel.rate)),
                (126.0, format!("{:.2} s", (f.end - f.start) / panel.rate)),
            ];
            for (x, text) in cells {
                p.text(rect.min.x + x, y, &text, FONT_SIZE_SMALL, TEXT);
            }
            let clipped = P {
                p: &p.p.with_clip_rect(row),
            };
            clipped.text(rect.min.x + 186.0, y, &f.clip_name, FONT_SIZE_SMALL, TEXT);
        }
    }
    let foot = rect.max.y - 24.0;
    p.hline(foot, rect.min.x, rect.max.x, BORDER);
    let text = if panel.busy() {
        "Scanning...".to_string()
    } else if !panel.status.is_empty() {
        panel.status.clone()
    } else if panel.scanned {
        format!("{} left to fix", panel.waiting().count())
    } else {
        "Press Scan. Nothing changes until you fix.".to_string()
    };
    let clipped = P {
        p: &p.p.with_clip_rect(rect),
    };
    clipped.text(
        rect.min.x + 8.0,
        foot + 12.0,
        &text,
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
}

impl View {
    /// A press on the panel.
    pub(crate) fn quickpass_click(&mut self, rect: Rect, at: Pos2) {
        let Some(hit) = hit(rect, &self.quickpass, at) else {
            return;
        };
        let q = &mut self.quickpass;
        match hit {
            Hit::Scan => q.next_scan(),
            Hit::Preset => q.next_preset(),
            Hit::FindingsView => q.settings_view = false,
            Hit::SettingsView => q.settings_view = true,
            Hit::FixBy => q.next_action(),
            Hit::Gaps => q.next_ripple(),
            Hit::Down(i) => q.step(i, false),
            Hit::Up(i) => q.step(i, true),
            Hit::ClearFixed => {
                let done = std::mem::take(&mut q.done);
                q.found.retain(|f| !done.contains(&f.id));
                q.scroll = 0;
            }
            Hit::Run if q.busy() => {
                q.running = None;
                q.status = "Scan stopped.".into();
            }
            Hit::Run => self.quickpass_scan(false),
            Hit::FindLevels => self.quickpass_scan(true),
            Hit::Fix => {
                let list: Vec<Finding> = q
                    .waiting()
                    .filter(|f| q.picked.contains(&f.id))
                    .cloned()
                    .collect();
                self.quickpass_fix(list);
            }
            Hit::FixAll => {
                let list: Vec<Finding> = q.waiting().cloned().collect();
                self.quickpass_fix(list);
            }
            Hit::Row(i) => {
                let Some(f) = q.found.get(q.scroll + i) else {
                    return;
                };
                let (id, seconds) = (f.id.clone(), (f.start / q.rate) as f32);
                q.picked.clear();
                q.picked.insert(id);
                self.playhead = seconds;
            }
        }
    }

    /// The wheel over the list.
    pub(crate) fn quickpass_wheel(&mut self, lines: f32) {
        let q = &mut self.quickpass;
        let step = if lines > 0.0 { -1 } else { 1 };
        q.scroll = q
            .scroll
            .saturating_add_signed(step)
            .min(q.found.len().saturating_sub(1));
    }

    /// Starts measuring the clips on a thread of its own.
    pub fn quickpass_scan(&mut self, for_levels: bool) {
        if self.scene != Scene::Multitrack {
            self.quickpass.status =
                "Scanning the open file is not in the native window yet.".into();
            return;
        }
        let device = self.sink.as_ref().map(|s| s.rate());
        let mut jobs: Vec<(String, f32, crate::sound::Source)> = Vec::new();
        let mut info = ClipInfo::new();
        let mut rate = device.unwrap_or(0);
        for (ti, t) in self.tracks.iter().enumerate() {
            for (ci, c) in t.clips.iter().enumerate() {
                let chosen = match self.selected_clip {
                    Some(sel) => sel == (ti, ci),
                    None => !t.muted,
                };
                let wave = c
                    .media
                    .and_then(|i| self.media.get(i))
                    .and_then(|m| m.as_ref());
                let Some((wave, pcm)) = wave.and_then(|w| Some((w, self.pcm_of(w)?))) else {
                    continue;
                };
                if !chosen {
                    continue;
                }
                if rate == 0 {
                    rate = wave.rate.max(1);
                }
                let r64 = f64::from(rate);
                let offset = (f64::from(c.offset) * r64) as u64;
                let frames =
                    ((f64::from(c.length) * r64) as u64).min(pcm.frames().saturating_sub(offset));
                let gain = 10f32.powf(c.look.gain_db / 20.0);
                let mut source = crate::sound::Source::plain(pcm, 0, offset, frames, gain);
                source.env = c.look.curve(c.length, rate).map(std::sync::Arc::new);
                let id = format!("{ti}:{ci}");
                info.insert(id.clone(), (ti.to_string(), c.name.clone()));
                jobs.push((id, c.start, source));
            }
        }
        if jobs.is_empty() {
            self.quickpass.status = "There are no clips to scan.".into();
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let window = (u64::from(rate) * u64::from(WINDOW_MS) / 1000).max(1) as usize;
            let mut scratch = Vec::new();
            let levels = jobs
                .into_iter()
                .map(|(clip_id, start, source)| {
                    let mut audio = vec![0.0f32; source.frames as usize * 2];
                    for (i, block) in audio.chunks_mut(8192).enumerate() {
                        let from = (i * 4096) as u64;
                        let one = std::slice::from_ref(&source);
                        crate::sound::mix_into(one, from, block, &mut scratch, false);
                    }
                    ClipLevels {
                        clip_id,
                        start: (f64::from(start) * f64::from(rate)).round(),
                        window: window as f64,
                        db: window_db(&audio, window)
                            .into_iter()
                            .map(f64::from)
                            .collect(),
                        peak: window_peak(&audio, window)
                            .into_iter()
                            .map(f64::from)
                            .collect(),
                    }
                })
                .collect();
            let _ = tx.send(levels);
        });
        let print = fingerprint(&self.tracks);
        let q = &mut self.quickpass;
        q.clear();
        q.status.clear();
        q.rate = f64::from(rate);
        q.info = info;
        q.print = print;
        q.for_levels = for_levels;
        q.running = Some(rx);
    }

    /// Takes a finished scan, if one is there. True while one is still running.
    pub fn quickpass_poll(&mut self) -> bool {
        let Some(rx) = self.quickpass.running.as_ref() else {
            return false;
        };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => {
                self.quickpass.running = None;
                self.quickpass.status = "The scan failed.".into();
                false
            }
            Ok(levels) => {
                self.quickpass_finish(levels);
                false
            }
        }
    }

    /// Waits for the running scan (tests and picture rendering).
    pub fn quickpass_wait(&mut self) {
        if let Some(Ok(levels)) = self.quickpass.running.as_ref().map(|rx| rx.recv()) {
            self.quickpass_finish(levels);
        }
    }

    fn quickpass_finish(&mut self, levels: Vec<ClipLevels>) {
        let q = &mut self.quickpass;
        q.running = None;
        if q.for_levels {
            let all: Vec<f64> = levels.iter().flat_map(|l| l.db.iter().copied()).collect();
            match suggest_levels(&all) {
                Some((quiet, content)) => {
                    let mut v = q.settings.to_json();
                    v["quietDb"] = serde_json::json!(quiet);
                    v["contentDb"] = serde_json::json!(content);
                    q.settings = sanitize_settings(&v);
                    q.status = "Levels set from the sound.".into();
                }
                None => q.status = "Not enough sound to suggest levels.".into(),
            }
            return;
        }
        q.found = find_all(&levels, &q.info, &q.settings, q.rate);
        q.scanned = true;
        q.settings_view = false;
    }

    /// Marks, splits or strips `list`, as one undo step.
    pub(crate) fn quickpass_fix(&mut self, list: Vec<Finding>) {
        if list.is_empty() {
            return;
        }
        if fingerprint(&self.tracks) != self.quickpass.print {
            self.quickpass.status = "The session changed. Press Scan again.".into();
            return;
        }
        let q = &self.quickpass;
        let (rate, keep) = (q.rate, q.settings.keep_ms);
        let (action, ripple) = (q.settings.action.clone(), q.settings.ripple.clone());
        let secs = |v: f64| (v / rate) as f32;
        let mut tracks = self.tracks.clone();
        let mut markers = self.master.markers.clone();
        let mut fixed: Vec<Finding> = Vec::new();
        // Last first, so a closed gap never moves one still to be done.
        let mut order = list;
        order.sort_by(|a, b| b.start.total_cmp(&a.start));
        for f in order {
            let Ok(ti) = f.track_id.parse::<usize>() else {
                continue;
            };
            if ti >= tracks.len() {
                continue;
            }
            match action.as_str() {
                "mark" => {
                    self.marker_serial += 1;
                    markers.push(DemoMarker {
                        id: format!("new-{}", self.marker_serial),
                        name: format!("QuickPass: {}", q_kind(&f.kind)),
                        kind: MarkKind::Cue,
                        position: secs(f.start),
                        duration: secs(f.end - f.start),
                        colour: None,
                        clip: String::new(),
                    });
                }
                "split" => {
                    split_track(&mut tracks[ti], secs(f.end));
                    split_track(&mut tracks[ti], secs(f.start));
                }
                _ => {
                    let Some((a, b)) = cut_range(f.start, f.end, keep, rate) else {
                        continue;
                    };
                    let (a, b) = (secs(a), secs(b));
                    let which: Vec<usize> = match ripple.as_str() {
                        "all" => (0..tracks.len()).collect(),
                        _ => vec![ti],
                    };
                    for t in which {
                        clear_stretch(&mut tracks[t], a, b);
                        if ripple != "none" {
                            for c in &mut tracks[t].clips {
                                if c.start >= b - 0.001 {
                                    c.start -= b - a;
                                }
                            }
                        }
                    }
                    if ripple == "all" {
                        for m in &mut markers {
                            if m.position >= b {
                                m.position -= b - a;
                            } else if m.position > a {
                                m.position = a;
                            }
                        }
                    }
                }
            }
            fixed.push(f);
        }
        if fixed.is_empty() {
            self.quickpass.status = "Nothing to strip: shorter than the pause you keep.".into();
            return;
        }
        markers.sort_by(|a, b| a.position.total_cmp(&b.position));
        let label = match action.as_str() {
            "mark" => "QuickPass Mark",
            "split" => "QuickPass Split",
            _ => "QuickPass Strip",
        };
        self.edit(crate::edits::Edit::Arrange {
            tracks_before: self.tracks.clone(),
            tracks_after: tracks,
            markers_before: self.master.markers.clone(),
            markers_after: markers,
            label,
        });
        self.selected_clip = None;
        let print = fingerprint(&self.tracks);
        let q = &mut self.quickpass;
        if action == "remove" {
            // `fixed` runs last to first, so each shift uses positions that have not moved yet.
            let mut rest: Vec<Finding> = q.found.clone();
            for gone in &fixed {
                rest = shift_findings(&rest, gone, &ripple, keep, rate);
            }
            let gone: HashSet<&str> = fixed.iter().map(|f| f.id.as_str()).collect();
            rest.retain(|f| !gone.contains(f.id.as_str()));
            rest.extend(fixed.iter().cloned());
            rest.sort_by(|a, b| a.start.total_cmp(&b.start));
            q.found = rest;
        }
        q.done.extend(fixed.into_iter().map(|f| f.id));
        q.picked.clear();
        q.status.clear();
        q.print = print;
    }
}

fn q_kind(kind: &str) -> &'static str {
    match kind {
        "noise" => "noise",
        "audio" => "sound",
        _ => "silence",
    }
}
