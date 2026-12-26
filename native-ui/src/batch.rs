// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Batch Convert panel (`src/panels/batch/BatchConvertPanel.svelte`): a list of files, the
//! steps that run on each, and where they go. Naming, saved chains and what stops a file are the
//! app's own rules (`batch_rules.rs`); the converting is in `batch_run.rs` and the Output Settings
//! dialog in `batch_output.rs`.

use std::collections::HashSet;
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::batch_rules as rules;
use crate::batch_rules::{Chain, Level, NameContext, Naming, Settings, TAG_KEYS};
use crate::form::{Face, Form};
use crate::output_format::{self as of, Kind as Format};
use crate::shell::View;
use crate::theme::*;

pub const ID: &str = "batch-convert";
pub const KEY: &str = "batch.settings";
pub const CHAINS_KEY: &str = "batch.chains";
pub const OPEN_KEY: &str = "batch.stepsOpen";
const ROWS: &str = "batch:rows";
const STEPS: &str = "batch:steps";
const ROW: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Ready,
    Waiting,
    Running,
    Done,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, Default)]
pub struct Item {
    pub id: String,
    pub source: String,
    pub status: Status,
    /// 0 to 1 while running.
    pub share: f64,
    pub stage: &'static str,
    /// Why it failed, or a note on a file that is done.
    pub note: Option<String>,
}

pub struct Panel {
    pub settings: Settings,
    pub chains: Vec<Chain>,
    /// The chain that was picked last.
    pub picked: String,
    pub name: String,
    pub with_format: bool,
    pub steps: bool,
    pub files: Vec<Item>,
    pub selected: HashSet<String>,
    anchor: Option<String>,
    /// The list has the keyboard.
    pub focus: bool,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) running: Option<crate::batch_run::Running>,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            settings: rules::sanitize_batch(&Value::Null),
            chains: Vec::new(),
            picked: String::new(),
            name: String::new(),
            with_format: false,
            steps: false,
            files: Vec::new(),
            selected: HashSet::new(),
            anchor: None,
            focus: false,
            #[cfg(all(feature = "media", not(test)))]
            running: None,
        }
    }
}

pub fn level_json(l: &Level) -> Value {
    json!({
        "normalize": l.normalize, "normalizeDb": l.normalize_db,
        "fadeInMs": l.fade_in_ms, "fadeOutMs": l.fade_out_ms,
        "loudness": l.loudness, "loudnessLufs": l.loudness_lufs, "ceilingDb": l.ceiling_db,
        "trim": l.trim, "trimDb": l.trim_db, "trimKeepMs": l.trim_keep_ms,
    })
}

/// The settings as both interfaces keep them.
pub fn settings_json(s: &Settings) -> Value {
    let tags = TAG_KEYS.iter().zip(&s.tags);
    let tags: serde_json::Map<_, _> = tags.map(|(k, v)| (k.to_string(), json!(v))).collect();
    json!({
        "format": of::to_json(&s.format),
        "naming": if s.naming == Naming::Template { "template" } else { "affix" },
        "prefix": s.prefix, "suffix": s.suffix, "template": s.template,
        "process": s.process, "level": level_json(&s.level), "folder": s.folder,
        "overwrite": s.overwrite, "removeDone": s.remove_done, "copyTags": s.copy_tags,
        "tags": tags,
    })
}

fn chain_json(c: &Chain) -> Value {
    json!({
        "name": c.name, "process": c.process, "level": level_json(&c.level),
        "format": c.format.as_ref().map(of::to_json),
    })
}

/// Today, for the name tokens.
pub(crate) fn context(number: usize, count: usize) -> NameContext {
    use chrono::Datelike;
    let now = chrono::Local::now();
    NameContext {
        number: number as i64,
        count: count as i64,
        year: i64::from(now.year()),
        month: i64::from(now.month()),
        day: i64::from(now.day()),
    }
}

pub fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

fn number(v: f64) -> String {
    crate::js_compat::js_number_to_string((v * 100.0).round() / 100.0)
}

impl Panel {
    pub fn busy(&self) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        return self.running.is_some();
        #[cfg(not(all(feature = "media", not(test))))]
        false
    }

    /// Puts files on the list. How many of them were there already.
    pub fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> usize {
        let paths: Vec<String> = paths.into_iter().map(|p| p.display().to_string()).collect();
        let new_id = || uuid::Uuid::new_v4().to_string();
        let (rows, added) = rules::add_rows(&self.rows(), &paths, new_id);
        for r in rows.into_iter().skip(self.files.len()) {
            self.files.push(Item {
                id: r.id,
                source: r.source,
                ..Default::default()
            });
        }
        paths.len() - added
    }

    fn rows(&self) -> Vec<rules::Row> {
        let row = |f: &Item| rules::Row {
            id: f.id.clone(),
            source: f.source.clone(),
        };
        self.files.iter().map(row).collect()
    }

    /// Each file's id and where it converts to.
    pub fn dests(&self) -> Vec<(String, String)> {
        let s = &self.settings;
        let template = rules::effective_template(s.naming, &s.prefix, &s.suffix, &s.template);
        let one = |(i, f): (usize, &Item)| {
            let about = context(i + 1, self.files.len());
            let folder = s.folder.as_deref();
            let to = rules::dest_for(&f.source, &template, folder, s.format.kind, &about);
            (f.id.clone(), to)
        };
        self.files.iter().enumerate().map(one).collect()
    }

    /// What stops a file: its id and why.
    pub fn problems(&self) -> Vec<(String, String)> {
        rules::conflicts(&self.rows(), &self.dests(), self.settings.overwrite)
    }

    /// The files Convert would take.
    pub fn waiting(&self) -> Vec<String> {
        let bad = self.problems();
        let free = |f: &&Item| f.status != Status::Done && !bad.iter().any(|b| b.0 == f.id);
        self.files
            .iter()
            .filter(free)
            .map(|f| f.id.clone())
            .collect()
    }

    fn remove(&mut self, gone: impl Fn(&Item) -> bool) {
        self.files.retain(|f| !gone(f));
        self.selected.clear();
    }

    fn all_chains(&self) -> Vec<Chain> {
        let own = self.chains.iter().cloned();
        rules::builtin_chains().into_iter().chain(own).collect()
    }

    fn own_picked(&self) -> bool {
        self.chains.iter().any(|c| c.name == self.picked)
    }

    /// What runs on each file, in plain words.
    pub fn summary(&self) -> String {
        let l = &self.settings.level;
        let mut parts: Vec<String> = self.settings.process.iter().cloned().collect();
        if l.trim {
            parts.push(format!("trim below {} dB", number(l.trim_db)));
        }
        if l.loudness {
            let (lufs, top) = (number(l.loudness_lufs), number(l.ceiling_db));
            parts.push(format!("{lufs} LUFS, peaks under {top} dB"));
        }
        if l.normalize {
            parts.push(format!("normalize to {} dB", number(l.normalize_db)));
        }
        if l.fade_in_ms > 0.0 || l.fade_out_ms > 0.0 {
            let (a, b) = (number(l.fade_in_ms), number(l.fade_out_ms));
            parts.push(format!("fades {a}/{b} ms"));
        }
        match parts.is_empty() {
            true => {
                "No processing. Files are converted as they are. Pick a chain or open the steps."
                    .into()
            }
            false => format!("Runs: {}.", parts.join(", ")),
        }
    }

    /// The format and folder, for the foot of the panel.
    pub fn output(&self) -> String {
        let f = &self.settings.format;
        let kind = match f.kind {
            Format::Mp3 if f.mp3_vbr => format!("MP3 VBR q{}", f.mp3_quality),
            Format::Mp3 => format!("MP3 {} kbps", f.mp3_bitrate),
            Format::M4a => format!("AAC {} kbps", f.aac_bitrate),
            Format::Aac => format!("Raw AAC {} kbps", f.aac_bitrate),
            k => k.as_str().to_uppercase(),
        };
        match &self.settings.folder {
            None => format!("{kind}, next to each original"),
            Some(at) => {
                let name = rules::file_name(at);
                format!("{kind}, into {}", if name.is_empty() { at } else { name })
            }
        }
    }

    #[cfg(all(feature = "media", not(test)))]
    /// The Voice Chain presets offered, by group. The person's own come first.
    pub fn presets(own: Vec<Value>) -> Vec<(&'static str, Vec<Value>)> {
        const FIRST: [&str; 5] = ["Voice chains", "Processing", "Breath gates", "Repair", "EQ"];
        let mut all = crate::voice_chain::batch_presets(&crate::voice_chain::builtin_presets());
        all.extend(crate::batch_recipes::batch_recipes());
        let only = crate::batch_recipes::RECIPE_ONLY_GROUPS.iter().copied();
        let of = |g: &'static str| {
            let mine = all.iter().filter(|p| p["group"] == g).cloned().collect();
            (g, mine)
        };
        let mut out = vec![("Yours", own)];
        out.extend(FIRST.into_iter().chain(only).map(of));
        out.retain(|g| !g.1.is_empty());
        out
    }

    pub fn load(&mut self, get: impl Fn(&str) -> Value) {
        self.settings = rules::sanitize_batch(&get(KEY));
        self.chains = rules::sanitize_chains(&get(CHAINS_KEY));
        self.steps = get(OPEN_KEY) == true;
    }

    fn state(&self, f: &Item, problem: Option<&String>) -> String {
        if let (Some(p), true) = (problem, f.status != Status::Done) {
            return p.clone();
        }
        let note = f.note.as_deref();
        match f.status {
            Status::Running => format!("{:.0}%", f.share * 100.0),
            Status::Done => note.map_or("Done".into(), |n| format!("Done. {n}")),
            Status::Failed => note.unwrap_or("Failed").to_string(),
            Status::Stopped => "Stopped".into(),
            _ if self.busy() => "Waiting".into(),
            _ => "Ready".into(),
        }
    }
}

/// Words and number fields that stand on one line, broken where they no longer fit.
enum Part {
    Say(&'static str),
    /// The setting, its value.
    Num(&'static str, f64),
}

fn parts(f: &mut Form, x0: f32, on: bool, all: &[Part]) {
    let mut x = x0;
    for p in all {
        let wide = match p {
            Part::Say(t) => crate::form::measure(t, FONT_SIZE_SMALL, false) + 5.0,
            Part::Num(..) => 50.0,
        };
        if x > x0 && x + wide > f.width() {
            (x, f.y) = (x0, f.y + 24.0);
        }
        let b = f.at(x, wide - 5.0, 21.0);
        match p {
            Part::Say(t) => f.text(b, t, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain),
            Part::Num(key, v) => {
                let act = format!("number:{key}");
                f.field(b, &number(*v), if on { &act } else { "none" });
            }
        }
        x += wide;
    }
    f.gap(27.0);
}

impl View {
    #[cfg(all(feature = "media", not(test)))]
    fn own_presets(&self) -> Vec<Value> {
        crate::voice_chain::sanitize_presets(&self.saved_value(crate::presets::USER_KEY))
    }

    /// A preset by its name, the person's own first.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn batch_preset(&self, name: &str) -> Option<Value> {
        let all = Panel::presets(self.own_presets());
        let mut all = all.into_iter().flat_map(|g| g.1);
        all.find(|p| p["name"] == name)
    }

    pub(crate) fn batch_form(&self, f: &mut Form) {
        let b = &self.batch;
        let free = !b.busy();
        let w = f.width();
        let (x0, x1) = (f.body.min.x - 8.0, f.body.max.x + 8.0);
        let edge = |a: f32, b: f32| crate::shell::r(x0, a, x1, b);
        let listed = !self.picked_files().is_empty();
        let done = b.files.iter().any(|i| i.status == Status::Done);
        let tools = [
            (0.0, "files2", "add-files:", free),
            (26.0, "files3", "add-folder:", free),
            (52.0, "bc-files", "add-listed:", free && listed),
            (
                w - 50.0,
                "bc-remove",
                "remove:",
                free && !b.selected.is_empty(),
            ),
            (w - 24.0, "bc-done", "clear:", free && done),
        ];
        for (x, icon, act, on) in tools {
            let at = f.at(x, 24.0, 22.0);
            let ink = if on { TEXT_DIM } else { BORDER_STRONG };
            f.icon(at, icon, ink, if on { act } else { "" });
        }
        f.gap(23.0);
        f.fill(edge(f.y, f.y + 1.0), BORDER);
        f.gap(5.0);
        let at = f.at(0.0, 40.0, 22.0);
        f.text(at, "Chain", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let shown = match b.picked.as_str() {
            "" => "Pick a chain",
            n => n,
        };
        let at = f.at(44.0, w - 44.0 - 76.0, 22.0);
        f.pick(at, shown, free, "list:bc-chains");
        let at = f.at(w - 72.0, 72.0, 22.0);
        f.button(
            at,
            if b.steps { "Hide steps" } else { "Edit steps" },
            true,
            "steps:",
        );
        f.gap(25.0);
        f.fill(edge(f.y, f.y + 1.0), BORDER);
        f.gap(2.0);
        let at = f.at(0.0, w, 16.0);
        f.line(at, &b.summary(), 11.0, TEXT_FAINT);
        f.gap(18.0);
        let foot = f.body.max.y - 30.0;
        if b.steps {
            // The steps take what they need, but never all of the list's room.
            let room = ((foot - f.y) * 0.62).clamp(60.0, 252.0);
            let at = edge(f.y, f.y + room);
            f.fill(edge(f.y, f.y + 1.0), BORDER);
            let scroll = self.small.scroll.get(STEPS).copied().unwrap_or(0.0);
            f.pane(STEPS, at, 8.0, scroll, |f| self.batch_steps(f));
            f.y = at.max.y;
        }
        f.fill(edge(f.y, f.y + 1.0), BORDER);
        f.gap(1.0);
        let rows = edge(f.y, foot.max(f.y));
        self.batch_list(f, rows);
        f.fill(edge(foot, foot + 1.0), BORDER);
        f.y = foot + 3.0;
        let bad = b.problems().len();
        let files = b.files.len();
        let mut said = format!("{files} {}", if files == 1 { "file" } else { "files" });
        if bad > 0 {
            said.push_str(&format!(", {bad} need attention"));
        }
        said.push_str(&format!(" \u{00b7} {}", b.output()));
        let at = f.at(-2.0, 120.0, 24.0);
        f.button(at, "Output Settings\u{2026}", free, "output:");
        let at = f.at(126.0, w - 126.0 - 74.0, 24.0);
        f.line(at, &said, FONT_SIZE_SMALL, TEXT_DIM);
        let at = f.at(w - 66.0, 68.0, 24.0);
        match (free, b.waiting().len()) {
            (false, _) => f.button(at, "Stop", true, "stop:"),
            (_, 0) => f.main_button(at, "Convert", false, ""),
            (_, n) => f.main_button(at, &format!("Convert {n}"), true, "run:"),
        }
    }

    fn batch_steps(&self, f: &mut Form) {
        let b = &self.batch;
        let (s, l) = (&b.settings, &b.settings.level);
        let free = !b.busy();
        let w = f.width();
        let on = |act: &'static str| if free { act } else { "none" };
        let at = f.at(0.0, 76.0, 22.0);
        f.text(at, "Process with", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let at = f.at(80.0, w - 80.0, 22.0);
        let shown = s.process.as_deref().unwrap_or("Nothing (convert only)");
        f.pick(at, shown, free, "list:bc-process");
        f.gap(27.0);
        let tick = |f: &mut Form, ticked: bool, label: &str, act: &'static str| {
            let at = f.at(0.0, w, 20.0);
            f.tick(at, ticked, label, on(act));
            f.gap(23.0);
        };
        use Part::{Num, Say};
        tick(f, l.trim, "Trim silence", "trim:");
        let trim = [
            Say("below"),
            Num("trimDb", l.trim_db),
            Say("dB, keep"),
            Num("trimKeepMs", l.trim_keep_ms),
            Say("ms"),
        ];
        parts(f, 22.0, free && l.trim, &trim);
        tick(f, l.loudness, "Loudness", "loudness:");
        let loud = [
            Num("loudnessLufs", l.loudness_lufs),
            Say("LUFS, peaks under"),
            Num("ceilingDb", l.ceiling_db),
            Say("dB"),
        ];
        parts(f, 22.0, free && l.loudness, &loud);
        tick(f, l.normalize, "Normalize", "normalize:");
        let peak = [Say("to"), Num("normalizeDb", l.normalize_db), Say("dB")];
        parts(f, 22.0, free && l.normalize, &peak);
        let at = f.at(0.0, w, 20.0);
        f.text(at, "Fades", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        f.gap(20.0);
        let fades = [
            Say("in"),
            Num("fadeInMs", l.fade_in_ms),
            Say("out"),
            Num("fadeOutMs", l.fade_out_ms),
            Say("ms"),
        ];
        parts(f, 22.0, free, &fades);
        #[cfg(all(feature = "media", not(test)))]
        {
            let at = f.at(0.0, w, 22.0);
            f.search(at, &b.name, "Save these steps as a chain", on("words:name"));
        }
        f.gap(27.0);
        let at = f.at(0.0, 80.0, 22.0);
        f.tick(at, b.with_format, "Format", on("with-format:"));
        let named = !b.name.trim().is_empty() || f.is_typing("words:name");
        let at = f.at(w - 116.0, 50.0, 22.0);
        f.button(at, "Save", free && named, "save:");
        let at = f.at(w - 62.0, 62.0, 22.0);
        f.button(at, "Delete", free && b.own_picked(), "delete:");
        f.gap(24.0);
    }

    fn batch_list(&self, f: &mut Form, rect: egui::Rect) {
        let b = &self.batch;
        let bad = b.problems();
        let scroll = self.small.scroll.get(ROWS).copied().unwrap_or(0.0);
        f.fill(rect, SURFACE_0);
        f.pane(ROWS, rect, 0.0, scroll, |f| {
            let w = f.width();
            if b.files.is_empty() {
                f.gap(12.0);
                f.body.min.x += 12.0;
                f.body.max.x -= 12.0;
                f.para("Drop audio files, folders or zips here, or use the buttons above. A call recorder's per-speaker files convert in one go.", TEXT_FAINT);
                f.body.min.x -= 12.0;
                f.body.max.x += 12.0;
                return;
            }
            // Name, Status and Stage at 1.2, 1 and 0.9.
            let part = (w - 32.0) / 3.1;
            let cells = [
                (8.0, part * 1.2),
                (16.0 + part * 1.2, part),
                (24.0 + part * 2.2, part * 0.9),
            ];
            let head = f.at(0.0, w, ROW);
            f.fill(head, SURFACE_2);
            for ((x, wide), name) in cells.iter().zip(["Name", "Status", "Stage"]) {
                let at = f.at(*x, *wide, ROW);
                f.text(at, name, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            }
            f.gap(ROW);
            for i in &b.files {
                let problem = bad.iter().find(|p| p.0 == i.id).map(|p| &p.1);
                let at = f.at(0.0, w, ROW);
                if b.selected.contains(&i.id) {
                    f.fill(at, ACCENT_DIM);
                }
                f.press(at, &format!("row:{}", i.id));
                let stuck = problem.is_some() && i.status != Status::Done;
                let state = match i.status {
                    _ if stuck => DANGER,
                    Status::Failed => DANGER,
                    Status::Done => egui::Color32::from_rgb(0x5f, 0xbf, 0x8f),
                    _ => TEXT_DIM,
                };
                let inks = [TEXT, state, TEXT_DIM];
                let stage = match (i.stage, problem) {
                    ("", Some(_)) => "Needs a fix",
                    (s, _) => s,
                };
                let shown = [
                    rules::file_name(&i.source).to_string(),
                    b.state(i, problem),
                    stage.to_string(),
                ];
                if i.status == Status::Running {
                    let (x, wide) = cells[1];
                    let mut line = f.at(x, wide * i.share as f32, 2.0);
                    line = line.translate(egui::vec2(0.0, ROW - 3.0));
                    f.fill(line, ACCENT);
                }
                for (((x, wide), text), ink) in cells.iter().zip(&shown).zip(inks) {
                    let at = f.at(*x, *wide, ROW);
                    f.line(at, text, FONT_SIZE_SMALL, ink);
                }
                f.gap(ROW);
            }
        });
    }

    /// The rows of one of the panel's lists. A row that does nothing is a heading.
    pub(crate) fn batch_lists(&self, which: &str) -> Vec<(String, String)> {
        let head = |t: &str| (t.to_string(), String::new());
        let mut out = Vec::new();
        if which == "chains" {
            let row = |c: &Chain| (c.name.clone(), format!("chain:{}", c.name));
            out.push(head("Starters"));
            out.extend(rules::builtin_chains().iter().map(row));
            if !self.batch.chains.is_empty() {
                out.push(head("Yours"));
                out.extend(self.batch.chains.iter().map(row));
            }
            return out;
        }
        out.push(("Nothing (convert only)".into(), "process:".into()));
        #[cfg(all(feature = "media", not(test)))]
        for (group, all) in Panel::presets(self.own_presets()) {
            out.push(head(group));
            for p in all {
                let name = p["name"].as_str().unwrap_or("");
                out.push((name.into(), format!("process:{name}")));
            }
        }
        out
    }

    pub(crate) fn batch_act(&mut self, act: &str) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let b = &mut self.batch;
        let l = &mut b.settings.level;
        match what {
            "add-files" => return self.want_batch_files = true,
            "add-folder" => return self.want_batch_folder = true,
            "add-listed" => {
                let all = self.picked_files();
                let path = |i: usize| self.files[i].path.clone();
                let paths: Vec<_> = all.into_iter().filter_map(path).collect();
                return self.batch_add(paths);
            }
            "remove" => {
                let gone = b.selected.clone();
                return b.remove(|f| gone.contains(&f.id));
            }
            "clear" => return b.remove(|f| f.status == Status::Done),
            "row" => return self.batch_pick(rest),
            "steps" => {
                b.steps = !b.steps;
                let on = json!(b.steps);
                return self.save_value(OPEN_KEY, on);
            }
            "chain" => {
                let Some(c) = b.all_chains().into_iter().find(|c| c.name == rest) else {
                    return;
                };
                b.settings = rules::apply_chain(&b.settings, &c);
                b.picked = c.name;
                b.name = match b.own_picked() {
                    true => b.picked.clone(),
                    false => String::new(),
                };
            }
            "process" => b.settings.process = (!rest.is_empty()).then(|| rest.to_string()),
            "trim" => l.trim = !l.trim,
            "loudness" => l.loudness = !l.loudness,
            "normalize" => l.normalize = !l.normalize,
            "with-format" => return b.with_format = !b.with_format,
            "save" => {
                let c = rules::chain_from(&b.name, &b.settings, b.with_format);
                let Some(next) = rules::save_chain(&b.chains, &c) else {
                    self.chosen = Some("Name the chain first.".into());
                    return;
                };
                b.picked = next.last().map_or(String::new(), |c| c.name.clone());
                b.chains = next;
                self.chosen = Some(format!("Saved the chain \"{}\".", b.picked));
                return self.batch_keep_chains();
            }
            "delete" => {
                b.chains = rules::remove_chain(&b.chains, &b.picked);
                self.chosen = Some(format!("Deleted the chain \"{}\".", b.picked));
                b.picked.clear();
                return self.batch_keep_chains();
            }
            "output" => return self.open_batch_output(),
            "run" => return self.batch_start(),
            "stop" => return self.batch_stop(),
            _ => return,
        }
        self.batch_keep();
    }

    pub(crate) fn batch_keep(&mut self) {
        let v = settings_json(&self.batch.settings);
        self.save_value(KEY, v);
    }

    fn batch_keep_chains(&mut self) {
        let v = self.batch.chains.iter().map(chain_json).collect();
        self.save_value(CHAINS_KEY, v);
    }

    /// What was kept from before.
    pub fn batch_kept(&mut self) {
        let mut kept = std::mem::take(&mut self.batch);
        kept.load(|key| self.saved_value(key));
        self.batch = kept;
    }

    pub(crate) fn batch_typed(&mut self, key: &str, text: &str) {
        if key == "words:name" {
            self.batch.name = text.to_string();
            return;
        }
        let Some(v) = crate::dial_input::parse_number(text) else {
            return;
        };
        let mut all = level_json(&self.batch.settings.level);
        all[key] = json!(v);
        self.batch.settings.level = rules::sanitize_level(&all);
        self.batch_keep();
    }

    fn batch_pick(&mut self, id: &str) {
        let (ctrl, shift) = (self.ctrl, self.shift);
        let b = &mut self.batch;
        b.focus = true;
        let all: Vec<String> = b.files.iter().map(|f| f.id.clone()).collect();
        let now: Vec<String> = b.selected.iter().cloned().collect();
        let anchor = b.anchor.as_deref();
        let next = crate::panel_nav::click_selection(&now, anchor, id, &all, ctrl, shift);
        b.selected = next.0.into_iter().collect();
        b.anchor = Some(next.1);
        // The Status column is narrow: what is wrong with a file is said in full when it is picked.
        let wrong = b.problems().into_iter().find(|p| p.0 == id);
        let file = b.files.iter().find(|f| f.id == id);
        let note = file.and_then(|f| f.note.clone());
        if let Some(said) = wrong.map(|p| p.1).or(note) {
            self.chosen = Some(said);
        }
    }

    /// Delete takes the picked files off the list and Ctrl+A picks them all. The list has to have
    /// been pressed last.
    pub(crate) fn batch_key(&mut self, press: &crate::keys::Press) -> bool {
        let b = &mut self.batch;
        if !b.focus || press.alt || press.shift {
            return false;
        }
        match (press.key.as_str(), press.ctrl) {
            ("Delete" | "Backspace", false) if !b.busy() && !b.selected.is_empty() => {
                self.batch_act("remove:");
            }
            ("a" | "A", true) => b.selected = b.files.iter().map(|f| f.id.clone()).collect(),
            _ => return false,
        }
        true
    }

    /// Files dropped on the panel go on its list. False when they fell elsewhere.
    pub fn batch_drop(&mut self, paths: &[PathBuf], at: egui::Pos2) -> bool {
        let (w, h) = self.size;
        if !self.dock.rect(w, h, ID).contains(at) || self.batch.busy() {
            return false;
        }
        self.batch_add(paths.to_vec());
        true
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    pub fn batch_add(&mut self, paths: Vec<PathBuf>) {
        self.batch.add(paths);
    }
    fn open_batch_output(&mut self) {}
    fn batch_start(&mut self) {}
    fn batch_stop(&mut self) {}
}
