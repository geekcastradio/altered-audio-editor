// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Export Mixdown dialog, and the same one for Save Audio As and Save Selection As: the name
//! and folder, the format with its sample type and settings, what to mix, chapters, a loudness
//! target with a scan before it, and a check of the finished file. The writing is the app's own
//! (`export_run.rs`), beside the window.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::export::loudness::LoudnessReport;
use crate::export::mixdown::{MixdownRequest, Normalize};
use crate::export_run::{self, MixJob, WaveJob};
use crate::form::{Face, Form};
use crate::format_fields::{self as fields, Parts};
use crate::loudness_check::{predict_export, targets_for, Grade, Report, Target, DEFAULT_REGION};
use crate::modal::{foot, working, Foot, Kind, Modal};
use crate::modal_analysis::WARNING;
use crate::output_format::{self as of, Kind as Format, Memory, OutputFormat, Src};
use crate::shell::{Scene, View};
use crate::space_ui::{layout_name, LAYOUTS};
use crate::theme::*;

/// Where both interfaces keep the last choices.
const KEPT: &str = "export.mixdown";
const SAME: &str = "Same as the session";
const NAMES: f32 = 92.0;
/// How wide the box is, and the one that says it is done.
pub(crate) const WIDTH: f32 = 680.0;
const WIDE: f32 = 110.0;

/// What is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Mix,
    /// The file in the Waveform editor.
    File,
    /// These frames of it.
    Part(u64, u64),
}

/// The small window over the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sub {
    Type,
    Settings,
    Mix,
}

/// One thing that can be mixed, under the name the mix commands know it by.
#[derive(Clone, Debug)]
struct Scope {
    id: &'static str,
    label: &'static str,
    /// How long it is; None when it cannot be picked now.
    seconds: Option<f64>,
    reason: &'static str,
}

#[derive(Clone, Debug)]
pub struct ExportBox {
    what: What,
    scopes: Vec<Scope>,
    scope: usize,
    pub name: String,
    pub folder: String,
    pub format: OutputFormat,
    memory: Memory,
    add: bool,
    chapters: bool,
    markers: bool,
    verify: bool,
    /// A loudness target's id, or nothing.
    normalize: String,
    targets: Vec<Target>,
    /// A 3D Space session's layout, and the one to write ("binaural" for headphones).
    space: Option<String>,
    speakers: Option<String>,
    chapter_count: usize,
    marker_count: usize,
    src: Src,
    /// Settings > Loudness: "ask", "always", "quick" or "never".
    scan: String,
    report: Option<LoudnessReport>,
    /// What the last scan that started by itself was of.
    scanned: String,
    sub: Option<Sub>,
    about: bool,
    /// Which of the two parts under the choices are unfolded.
    more: bool,
    loud: bool,
    replace: Option<PathBuf>,
    failed: Option<String>,
    doing: &'static str,
    /// Save writes over this file, in this format, instead of making another.
    over: Option<(PathBuf, crate::export::encode::OutputFormat)>,
}

/// A name a file can have.
pub fn file_safe(name: &str) -> String {
    let bad = |c: char| c < ' ' || "<>:\"/\\|?*".contains(c);
    let plain: String = name.chars().map(|c| if bad(c) { ' ' } else { c }).collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.is_empty() {
        "Track".into()
    } else {
        plain
    }
}

/// The name without the ending of a format it can be written in.
fn bare(name: &str) -> &str {
    match name.trim().rsplit_once('.') {
        Some((b, ext)) if of::kind_of_path(ext).is_some() => b,
        _ => name.trim(),
    }
}

fn clock(seconds: f64) -> String {
    let t = seconds.round() as u64;
    let (h, m, s) = (t / 3600, (t % 3600) / 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl ExportBox {
    pub fn title(&self) -> &'static str {
        match self.sub {
            Some(Sub::Type) => "Sample type",
            Some(Sub::Settings) => "Format settings",
            Some(Sub::Mix) => "Mixdown options",
            None => "Export Mixdown",
        }
    }

    pub fn width(&self) -> f32 {
        if self.sub.is_some() {
            440.0
        } else {
            WIDTH
        }
    }

    fn simple(&self) -> bool {
        self.what != What::Mix
    }

    /// A layout with more than two speakers is a WAV with a channel for each.
    fn multi(&self) -> bool {
        let two = |s: &str| matches!(s, "binaural" | "2.0");
        self.space.is_some() && self.speakers.as_deref().is_some_and(|s| !two(s))
    }

    fn mono(&self) -> bool {
        match self.format.channels {
            Some(c) => c == 1,
            None => self.src.channels == 1.0,
        }
    }

    fn goal(&self) -> Option<&Target> {
        self.targets
            .iter()
            .find(|t| t.id == self.normalize && !self.multi())
    }

    fn ready(&self) -> bool {
        !bare(&self.name).is_empty()
            && !self.folder.trim().is_empty()
            && self.scopes[self.scope].seconds.is_some()
    }

    fn path(&self) -> PathBuf {
        Path::new(self.folder.trim()).join(format!(
            "{}.{}",
            file_safe(bare(&self.name)),
            self.format.kind.as_str()
        ))
    }

    /// What makes an old scan stale when it changes.
    fn stamp(&self) -> String {
        let ch = self.format.channels;
        format!("{}|{ch:?}|{}|{}", self.scope, self.normalize, self.scan)
    }

    fn size(&self) -> String {
        let Some(seconds) = self.scopes[self.scope].seconds else {
            return String::new();
        };
        let b = of::estimate_bytes(&self.format, seconds, self.src);
        if b >= 1e9 {
            format!("{:.2} GB", b / 1e9)
        } else if b >= 1e6 {
            format!("{:.1} MB", b / 1e6)
        } else {
            format!("{} KB", (b / 1e3).round().max(1.0))
        }
    }

    fn mix_text(&self) -> String {
        let s = &self.scopes[self.scope];
        let mut parts = vec![s.label.to_string()];
        parts.extend(s.seconds.map(clock));
        if let (Some(_), Some(sp)) = (&self.space, &self.speakers) {
            parts.push(match sp.as_str() {
                "binaural" => "headphones".into(),
                sp => layout_name(sp).unwrap_or(sp).to_string(),
            });
        }
        parts.join(", ")
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        match self.sub {
            Some(Sub::Type) => return self.type_body(f),
            Some(Sub::Settings) => {
                return fields::body(&self.format, SAME, Parts::Settings, true, f)
            }
            Some(Sub::Mix) => return self.mix_body(f),
            None => {}
        }
        if let Some(path) = &self.replace {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            return f.para(&format!("{name} already exists in that folder."), TEXT);
        }
        // Names as bright as what they name, so they read well on the box.
        let row = |f: &mut Form, name: &str| {
            let b = f.at(0.0, NAMES, 26.0);
            f.text(b, name, FONT_SIZE, TEXT, Face::Plain);
            let b = f.at(NAMES + 8.0, f.width() - NAMES - 8.0, 26.0);
            f.y += 36.0;
            b
        };
        // While it is written there is nothing to choose, only how far it is.
        if let Some(share) = share.filter(|_| self.doing != "Scanning") {
            let name = format!("{}.{}", self.name, self.format.kind.as_str());
            let b = row(f, "File");
            f.line(b, &name, FONT_SIZE, TEXT);
            let b = row(f, "Location");
            f.line(b, &self.folder, FONT_SIZE, TEXT);
            f.y += 4.0;
            return working(f, share, self.doing);
        }
        let free = share.is_none();
        let on = |act: &'static str| if free { act } else { "none" };
        let b = row(f, "File name");
        let ext = format!(".{}", self.format.kind.as_str());
        let mut field = b;
        field.max.x -= 44.0;
        f.field(field, &self.name, on("words:name"));
        let mut e = b;
        e.min.x = field.max.x + 6.0;
        f.text(e, &ext, FONT_SIZE, TEXT, Face::Number);
        let b = row(f, "Location");
        let mut field = b;
        field.max.x -= 86.0;
        f.search(field, &self.folder, "Choose a folder", on("words:folder"));
        let mut e = b;
        e.min.x = field.max.x + 6.0;
        f.button(e, "Browse\u{2026}", free, "browse");
        let b = row(f, "Format");
        let (label, about) = fields::label(self.format.kind);
        let mut field = b;
        field.max.x -= 32.0;
        f.pick(field, label, free && !self.multi(), "list:format");
        let mut e = b;
        e.min.x = field.max.x + 6.0;
        f.button(e, "i", true, "about");
        if self.about {
            f.fine(about);
        }
        if self.multi() {
            f.fine("Surround layouts are written as a WAV with one channel per speaker.");
        }
        let settings = of::describe_settings(&self.format);
        let rows: [(&str, String, &'static str, bool); 3] = [
            (
                "Sample type",
                of::describe_sample_type(&self.format, self.src),
                "sub:type",
                true,
            ),
            (
                "Settings",
                settings.clone().unwrap_or("No extra options".into()),
                "sub:settings",
                settings.is_some(),
            ),
            ("Mixdown", self.mix_text(), "sub:mix", true),
        ];
        for (name, text, act, able) in rows {
            let b = row(f, name);
            let mut line = b;
            line.max.x -= 88.0;
            let ink = if able { TEXT } else { TEXT_DIM };
            f.line(line, &text, FONT_SIZE, ink);
            let mut but = b;
            but.min.x = b.max.x - 80.0;
            if able {
                f.button(but, "Change\u{2026}", free, act);
            }
        }
        let size = self.size();
        if !size.is_empty() {
            let b = row(f, "File size");
            f.line(b, &format!("About {size}"), FONT_SIZE, TEXT);
        }
        // The rest is folded away, with what is chosen in it beside its name.
        let fold = |f: &mut Form, open: bool, name: &str, said: &str, act: &'static str| {
            let b = f.at(0.0, f.width(), 1.0);
            f.fill(b, BORDER);
            f.y += 8.0;
            let b = f.at(0.0, f.width(), 24.0);
            f.press(b, act);
            let icon = f.at(-2.0, 16.0, 24.0);
            f.icon(icon, if open { "lib-down" } else { "lib-right" }, TEXT, "");
            let b = f.at(18.0, NAMES + 60.0, 24.0);
            f.text(b, name, FONT_SIZE, TEXT, Face::Strong);
            let b = f.at(NAMES + 78.0, f.width() - NAMES - 78.0, 24.0);
            f.text_right(b, said, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            f.y += 32.0;
        };
        let line = |f: &mut Form, ticked: bool, label: &str, act: &'static str| {
            let b = f.at(18.0, f.width() - 18.0, 20.0);
            f.tick(b, ticked, label, if free { act } else { "none" });
            f.y += 26.0;
        };
        // What is left to choose besides the file itself.
        let lossless = matches!(self.format.kind, Format::Wav | Format::Flac);
        let mut ticks: Vec<(bool, String, &'static str)> = Vec::new();
        if !self.simple() {
            ticks.push((self.add, "Add the file to the Files panel".into(), "add"));
            if self.chapter_count > 0 {
                let can = !matches!(self.format.kind, Format::Aiff | Format::Caf);
                let n = plural(self.chapter_count, "chapter marker");
                let act = if can { "chapters" } else { "none" };
                ticks.push((
                    self.chapters && can,
                    format!("Add the {n} to the file"),
                    act,
                ));
            }
        }
        if self.marker_count > 0 && lossless {
            let n = plural(self.marker_count, "marker");
            let kind = match self.format.kind {
                Format::Wav => "as cue points",
                _ => "as a cue sheet",
            };
            ticks.push((self.markers, format!("Add all {n} {kind}"), "markers"));
        }
        ticks.push((self.verify, "Check the file after saving".into(), "verify"));
        let on = ticks.iter().filter(|t| t.0).count();
        let said = match on {
            0 => "None on".to_string(),
            n => format!("{n} on"),
        };
        fold(f, self.more, "More options", &said, "more");
        if self.more {
            for (ticked, label, act) in &ticks {
                line(f, *ticked, label, act);
            }
            f.y += 6.0;
        }
        if !self.simple() {
            let said = match (self.goal(), &self.report) {
                (Some(t), _) => t.name.clone(),
                (None, Some(_)) => "Scanned".into(),
                _ => "Not changed".into(),
            };
            let open = self.loud || self.report.is_some();
            fold(f, open, "Loudness", &said, "loud");
            if open {
                let act = if self.multi() { "none" } else { "normalize" };
                let label = "Bring the file to a loudness target";
                line(f, self.goal().is_some(), label, act);
                if let Some(t) = self.goal() {
                    let b = f.at(40.0, 300.0, 24.0);
                    f.pick(b, &t.name, free, "list:target");
                    f.y += 34.0;
                }
                if self.scan != "never" && !self.multi() {
                    scan_rows(
                        self.report.as_ref(),
                        self.goal(),
                        self.mono(),
                        &self.scan,
                        free,
                        18.0,
                        f,
                    );
                }
            }
        }
        if let Some(why) = &self.failed {
            f.para(why, DANGER);
        }
        if let Some(share) = share {
            working(f, share, self.doing);
        }
    }

    fn type_body(&self, f: &mut Form) {
        fields::body(&self.format, SAME, Parts::Type, true, f);
        let lossy = match of::depths_for(self.format.kind).is_empty() {
            true => " This format is lossy, so it has no bit depth to choose.",
            false => "",
        };
        f.fine(&format!("\"{SAME}\" keeps what the mix already is.{lossy}"));
    }

    fn mix_body(&self, f: &mut Form) {
        for (i, s) in self.scopes.iter().enumerate() {
            let label = match s.seconds {
                Some(t) => format!("{} ({})", s.label, clock(t)),
                None => s.label.to_string(),
            };
            let b = f.at(0.0, f.width(), 20.0);
            let act = match s.seconds {
                Some(_) => format!("scope:{i}"),
                None => "none".into(),
            };
            f.tick(b, i == self.scope, &label, &act);
            f.y += 26.0;
            if s.seconds.is_none() && !s.reason.is_empty() {
                f.fine(s.reason);
            }
        }
        if self.space.is_some() {
            f.y += 4.0;
            let b = f.row("Speaker layout", WIDE);
            let shown = self.speakers.as_deref().unwrap_or("2.0");
            f.pick(b, &self.layout_label(shown), true, "list:speakers");
            f.fine("The same session plays in any layout: pick one for this file. Layouts with more than two speakers are written as WAV with one channel per speaker, labeled for other software. Headphones writes a stereo binaural mix.");
        }
    }

    fn layout_label(&self, layout: &str) -> String {
        let own = self.space.as_deref() == Some(layout);
        let name = match layout {
            "binaural" => "Headphones (binaural stereo)",
            l => layout_name(l).unwrap_or(l),
        };
        format!("{name}{}", if own { " (the session's)" } else { "" })
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        if self.sub.is_some() {
            return vec![foot("OK", "sub").main()];
        }
        if self.replace.is_some() {
            return vec![foot("Cancel", "keep"), foot("Replace", "replace").main()];
        }
        let done = if self.simple() { "Save" } else { "Export" };
        vec![
            foot("Cancel", "close"),
            foot(done, "write").main().when(self.ready()),
        ]
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let names = match which {
            "target" => self.targets.iter().map(|t| t.name.clone()).collect(),
            "speakers" => LAYOUTS
                .iter()
                .chain(["binaural"].iter())
                .map(|l| self.layout_label(l))
                .collect(),
            _ => fields::rows(&self.format, SAME, which),
        };
        let row = |(i, n): (usize, String)| (n, format!("{which}:{i}"));
        names.into_iter().enumerate().map(row).collect()
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        match what {
            "words:name" => self.name = text.trim().to_string(),
            _ => self.folder = text.trim().to_string(),
        }
        self.failed = None;
    }

    fn change_kind(&mut self, to: Format) {
        if to != self.format.kind {
            (self.memory, self.format) = of::switch_format(&self.memory, &self.format, to);
        }
    }

    /// Row `n` of the list `what` was picked. False when `what` is no list of this dialog.
    fn picked(&mut self, what: &str, n: usize) -> bool {
        match what {
            "format" => {
                if let Some(x) = fields::FORMATS.get(n) {
                    self.change_kind(x.0);
                }
            }
            "target" => self.normalize = self.targets.get(n).map_or("".into(), |t| t.id.clone()),
            "speakers" => {
                let l = LAYOUTS.get(n).copied().unwrap_or("binaural");
                self.speakers = Some(l.to_string());
                if self.multi() {
                    self.change_kind(Format::Wav);
                }
            }
            "scope" => self.scope = n.min(self.scopes.len() - 1),
            _ => return fields::picked(&mut self.format, what, n),
        }
        true
    }

    fn kept(&self, was: serde_json::Value) -> serde_json::Value {
        let mut out = match was.is_object() {
            true => was,
            false => json!({}),
        };
        let mut memory = self.memory.clone();
        let at = of::KINDS.iter().position(|k| *k == self.format.kind);
        memory[at.unwrap_or(0)] = Some(self.format.clone());
        out["format"] = of::to_json(&self.format);
        out["formats"] = of::memory_to_json(&memory);
        out["folder"] = json!(self.folder.trim());
        if !self.simple() {
            out["addToFiles"] = json!(self.add);
            out["chapters"] = json!(self.chapters);
            out["markers"] = json!(self.markers);
            out["verify"] = json!(self.verify);
            out["normalize"] = json!(self.normalize);
        }
        out
    }
}

/// The scan before an export: its button, what it measured, and what the file will come out as.
pub(crate) fn scan_rows(
    report: Option<&LoudnessReport>,
    goal: Option<&Target>,
    mono: bool,
    mode: &str,
    free: bool,
    x: f32,
    f: &mut Form,
) {
    let label = match (report, mode) {
        (Some(_), _) => "Scan again",
        (None, "quick") => "Quick scan",
        _ => "Scan loudness",
    };
    let b = f.at(x, 116.0, 24.0);
    f.button(b, label, free, "scan");
    f.y += 32.0;
    let Some(r) = report else { return };
    let loud = if mono {
        r.integrated_mono
    } else {
        r.integrated
    };
    let mut said = format!(
        "Loudness {loud:.1} LUFS   Peak {:.1} dBTP   Range {:.1} LU",
        r.true_peak, r.range
    );
    if let Some(floor) = r.noise_floor {
        said.push_str(&format!("   Room tone {floor:.0} dBFS"));
    }
    if !r.sampled {
        said.push_str(&format!("   Length {}", clock(r.seconds)));
    }
    f.fine(&said);
    let short = Report {
        integrated: r.integrated,
        integrated_mono: r.integrated_mono,
        true_peak: r.true_peak,
    };
    let p = predict_export(short, goal, mono);
    let (lead, colour) = match p.grade {
        Grade::Pass => ("", TEXT),
        Grade::Close => ("Close, but not on target. ", WARNING),
        Grade::Fail => ("Worth a look before you publish. ", WARNING),
    };
    f.para(&format!("{lead}{}", p.summary), colour);
    if r.sampled {
        f.fine("Quick scan: an estimate from short slices, so a peak between them can be missed.");
    }
}

impl View {
    /// The loudness targets, with the custom one from Settings.
    pub(crate) fn loudness_targets(&self) -> Vec<Target> {
        let app = self.saved_value("app.settings");
        let num = |k: &str, lo: f64, hi: f64, or: f64| {
            let v = app[k].as_f64().filter(|v| v.is_finite()).unwrap_or(or);
            (v.clamp(lo, hi) * 10.0).round() / 10.0
        };
        let lufs = num("customLufs", -40.0, -5.0, -18.0);
        targets_for(DEFAULT_REGION, lufs, num("customPeak", -9.0, 0.0, -1.0))
    }

    /// Opens the dialog for the commands that write a file. False when `path` is none of them.
    pub(crate) fn export_command(&mut self, path: &str) -> bool {
        let what = match path {
            "File > Export > Session Mixdown..." => Ok("Entire Session"),
            "File > Export > Time Selection..." => Ok("Time Selection"),
            "File > Export > Selected Clips..." => Ok("Selected Clips"),
            "File > Save Audio As..." => Err(false),
            "File > Save Selection As..." | "File > Export > Save Selection As..." => Err(true),
            _ => return false,
        };
        let opened = match what {
            Ok(scope) => self.mix_box(scope),
            Err(part) => self.save_box(part),
        };
        match opened {
            Ok(b) => {
                self.close_modal();
                self.dialog = None;
                self.modal = Some(Modal::of(Kind::Export(Box::new(b))));
                self.scan_by_itself();
            }
            Err(why) => self.chosen = Some(why),
        }
        true
    }

    /// The dialog with what was chosen last time.
    fn kept_box(
        &self,
        what: What,
        scopes: Vec<Scope>,
        name: String,
        own: Option<String>,
    ) -> ExportBox {
        let kept = self.saved_value(KEPT);
        let on = |k: &str, or: bool| kept[k].as_bool().unwrap_or(or);
        let folder = kept["folder"].as_str().filter(|f| !f.is_empty());
        let near = self.last_dir.as_ref().map(|d| d.display().to_string());
        // An export goes where the last one went; a file is saved beside itself.
        let folder = match what {
            What::Mix => folder.map(str::to_string).or(own),
            _ => own.or(folder.map(str::to_string)),
        };
        let targets = self.loudness_targets();
        let wanted = kept["normalize"].as_str().unwrap_or("");
        let scan = self.saved_value("app.settings")["exportScan"]
            .as_str()
            .unwrap_or("ask")
            .to_string();
        let mix = what == What::Mix;
        ExportBox {
            what,
            scopes,
            scope: 0,
            name,
            folder: folder.or(near).unwrap_or_default(),
            format: of::sanitize_format(&kept["format"]),
            memory: of::sanitize_memory(&kept["formats"]),
            add: on("addToFiles", false),
            chapters: on("chapters", true),
            markers: mix && on("markers", false),
            verify: mix && on("verify", true),
            normalize: match targets.iter().find(|t| mix && t.id == wanted) {
                Some(t) => t.id.clone(),
                None => String::new(),
            },
            targets,
            space: None,
            speakers: None,
            chapter_count: 0,
            marker_count: 0,
            src: Src {
                sample_rate: 48_000.0,
                channels: 2.0,
                bit_depth: 32.0,
            },
            scan,
            report: None,
            scanned: String::new(),
            sub: None,
            about: false,
            more: false,
            loud: false,
            replace: None,
            failed: None,
            doing: "Exporting",
            over: None,
        }
    }

    fn mix_box(&mut self, scope: &str) -> Result<ExportBox, String> {
        if self.scene != Scene::Multitrack {
            return Err("Open a session in the Multitrack editor first".into());
        }
        let s = self.session_now()?;
        let end = |c: &crate::multitrack::DemoClip| f64::from(c.start + c.length);
        let all = crate::export::mixdown::session_end(&s) as f64 / f64::from(s.sample_rate.max(1));
        let time = self.mt_selection.map(|(a, b)| f64::from(b - a));
        let chosen: Vec<_> = self
            .chosen_clips()
            .iter()
            .map(|(i, j)| &self.tracks[*i].clips[*j])
            .collect();
        let from = chosen.iter().map(|c| f64::from(c.start));
        let from = from.fold(f64::INFINITY, f64::min);
        let to = chosen.iter().map(|c| end(c)).fold(0.0, f64::max);
        let longer = |t: f64| (t > 0.0 && t.is_finite()).then_some(t);
        let scopes = vec![
            Scope {
                id: "Entire Session",
                label: "Whole session",
                seconds: longer(all),
                reason: "The session has no clips yet.",
            },
            Scope {
                id: "Time Selection",
                label: "Time selection",
                seconds: time.and_then(longer),
                reason: "Drag across empty space or the ruler to select a time range.",
            },
            Scope {
                id: "Selected Clips",
                label: "Selected clips",
                seconds: longer(to - from),
                reason: "Select clips first.",
            },
        ];
        let at = scopes.iter().position(|x| x.id == scope).unwrap_or(0);
        if scopes[at].seconds.is_none() {
            return Err(scopes[at].reason.into());
        }
        let own = self.session_folder().map(|d| d.display().to_string());
        let suffix = ["", " Selection", " Clips"][at];
        let name = format!("{}{suffix}", file_safe(&self.name));
        let mut b = self.kept_box(What::Mix, scopes, name, own);
        b.scope = at;
        b.marker_count = s.markers.len();
        let chapter = |m: &&crate::session::model::Marker| {
            m.kind == crate::session::model::MarkerKind::Chapter
        };
        b.chapter_count = s.markers.iter().filter(chapter).count();
        let mono = s.master.channels == crate::session::model::ChannelLayout::Mono;
        b.src = Src {
            sample_rate: f64::from(s.sample_rate),
            channels: if mono { 1.0 } else { 2.0 },
            bit_depth: f64::from(s.bit_depth),
        };
        let layout = s.space.and_then(|sp| serde_json::to_value(sp.layout).ok());
        b.space = layout.and_then(|l| l.as_str().map(str::to_string));
        b.speakers.clone_from(&b.space);
        if b.multi() {
            b.change_kind(Format::Wav);
        }
        Ok(b)
    }

    fn save_box(&mut self, part: bool) -> Result<ExportBox, String> {
        let doc = match &self.wave_doc {
            Some(d) if self.scene == Scene::Waveform => d,
            _ => return Err("Nothing to save: open an audio file first".into()),
        };
        let range = if part {
            Some(self.doc_range().ok_or("Make a selection first")?)
        } else {
            None
        };
        let (a, b) = range.unwrap_or((0, doc.length()));
        let rate = f64::from(doc.rate.max(1));
        let inside = |m: &crate::waveedit::Mark| m.0 >= a && m.0 < b;
        let marks = doc.cues().iter().filter(|m| inside(m)).count();
        let depth = doc.doc["bit_depth"].as_f64().unwrap_or(32.0);
        let src = Src {
            sample_rate: rate,
            channels: doc.channels.clamp(1, 2) as f64,
            bit_depth: depth,
        };
        let scope = Scope {
            id: "",
            label: if part { "Selection" } else { "Whole file" },
            seconds: Some((b - a) as f64 / rate),
            reason: "",
        };
        let front = self.files.iter().find(|f| f.live);
        let own = front
            .and_then(|f| f.path.as_ref())
            .and_then(|p| Some(p.parent()?.display().to_string()));
        let name = file_safe(bare(&self.wave.name));
        let (what, name) = match range {
            Some((a, b)) => (What::Part(a, b), format!("{name} Selection")),
            None => (What::File, name),
        };
        let mut out = self.kept_box(what, vec![scope], name, own);
        out.src = src;
        // A whole file keeps its markers without being asked.
        out.marker_count = if part { marks } else { 0 };
        out.doing = "Saving";
        Ok(out)
    }

    pub fn export_box(&mut self) -> Option<&mut ExportBox> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Export(e)) => Some(e),
            _ => None,
        }
    }

    pub(crate) fn export_act(&mut self, what: &str, rest: &str) {
        match what {
            "browse" => return self.want_export_folder = true,
            "scan" => {
                let quick = self.export_box().is_some_and(|e| e.scan == "quick");
                return self.scan_export(quick);
            }
            "write" => return self.write_export_box(false),
            "replace" => return self.write_export_box(true),
            _ => {}
        }
        let n = rest.parse::<usize>().unwrap_or(0);
        let Some(e) = self.export_box() else { return };
        let was = e.stamp();
        e.failed = None;
        if !e.picked(what, n) {
            match what {
                "sub" => {
                    e.sub = match rest {
                        "type" => Some(Sub::Type),
                        "settings" => Some(Sub::Settings),
                        "mix" => Some(Sub::Mix),
                        _ => None,
                    }
                }
                "about" => e.about = !e.about,
                "more" => e.more = !e.more,
                "loud" => e.loud = !e.loud,
                "keep" => e.replace = None,
                "add" => e.add = !e.add,
                "chapters" => e.chapters = !e.chapters,
                "markers" => e.markers = !e.markers,
                "verify" => e.verify = !e.verify,
                "normalize" => {
                    e.normalize = match (e.normalize.is_empty(), e.targets.first()) {
                        (true, Some(t)) => t.id.clone(),
                        _ => String::new(),
                    }
                }
                _ => {}
            }
        }
        if e.stamp() != was {
            e.report = None;
        }
        self.scan_by_itself();
    }

    /// Enter does what the main button does. Escape closes the small window over the dialog first.
    pub(crate) fn export_key(&mut self, enter: bool) -> bool {
        if self.output_key(enter) {
            return true;
        }
        let main = match self.modal.as_ref().map(|m| &m.kind) {
            Some(Kind::Export(e)) => e.feet(),
            Some(Kind::Publish(p)) => p.feet(),
            // Enter is its main button, as in the web page. It measures only when asked.
            Some(Kind::Quick(q)) if enter && q.what != crate::quick_box::What::Sync => {
                q.feet(self, false)
            }
            _ => return false,
        };
        if enter {
            if let Some(f) = main.into_iter().find(|f| f.main && f.on) {
                self.modal_act(&f.act);
            }
            return true;
        }
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Export(e)) if e.sub.is_some() || e.replace.is_some() => {
                (e.sub, e.replace) = (None, None);
                true
            }
            Some(Kind::Publish(p)) => p.back(),
            _ => false,
        }
    }

    /// Settings > Loudness can have the mix scanned without being asked.
    fn scan_by_itself(&mut self) {
        let Some(e) = self.export_box() else { return };
        let auto = matches!(e.scan.as_str(), "always" | "quick");
        if !auto || e.simple() || e.multi() || e.sub.is_some() || e.scanned == e.stamp() {
            return;
        }
        e.scanned = e.stamp();
        let quick = e.scan == "quick";
        self.scan_export(quick);
    }

    /// The session and what the dialog wants of it.
    fn export_ask(&mut self) -> Result<(crate::session::model::Session, MixdownRequest), String> {
        let e = self.export_box().ok_or("The dialog is closed")?;
        let id = e.scopes[e.scope].id;
        let rate = self.session_now()?.sample_rate;
        let s = self.session_on_disk(rate)?;
        let (range, clips) = self.mix_part(&s, id)?;
        let realtime = self.saved_value("app.settings")["realtimePlugins"] == true
            && crate::export_run::has_plugins(&s);
        let req = MixdownRequest {
            range,
            clips,
            realtime,
            ..Default::default()
        };
        Ok((s, req))
    }

    fn scan_export(&mut self, quick: bool) {
        let ask = self.export_ask();
        let Some(e) = self.export_box() else { return };
        let (s, mut req) = match ask {
            Ok(a) => a,
            Err(why) => return e.failed = Some(why),
        };
        req.quick = quick;
        req.realtime = false;
        e.doing = "Scanning";
        self.modal_work(move |told| {
            let step = |d: u64, all: u64| told.share(d as f32 / all.max(1) as f32);
            let out = crate::export::loudness::measure(&s, &req, &told.stop, step);
            Box::new(move |v| {
                let Some(e) = v.export_box() else { return };
                match out {
                    Ok(r) if !r.cancelled => e.report = Some(r),
                    Ok(_) => {}
                    Err(why) => e.failed = Some(why.to_string()),
                }
            })
        });
    }

    /// Writes the file. Without `replace`, one that is there is asked about first.
    fn write_export_box(&mut self, replace: bool) {
        let open = self.files.iter().find(|f| f.live);
        let open = open.and_then(|f| f.path.clone());
        let Some(e) = self.export_box() else { return };
        if !e.ready() {
            return;
        }
        let path = e.path();
        (e.failed, e.replace) = (None, None);
        if e.simple() && open.is_some_and(|p| export_run::same_file(&p, &path)) {
            let why = "That is the open file. Pick another name so the original is not replaced.";
            return e.failed = Some(why.into());
        }
        if !replace && path.exists() {
            return e.replace = Some(path);
        }
        let own = e.clone();
        let kept = own.kept(self.saved_value(KEPT));
        self.save_value(KEPT, kept);
        match own.what {
            What::Mix => self.write_mix(own, path),
            What::File if self.chain_into_file(&own) => {}
            _ => self.write_wave(own, path),
        }
    }

    fn write_mix(&mut self, own: ExportBox, path: PathBuf) {
        let ask = self.export_ask();
        let Some(e) = self.export_box() else { return };
        let (session, mut req) = match ask {
            Ok(a) => a,
            Err(why) => return e.failed = Some(why),
        };
        let goal = own.goal().cloned();
        req.normalize = goal.as_ref().map(|t| Normalize {
            lufs: t.lufs,
            peak: t.peak,
        });
        req.binaural = own.speakers.as_deref() == Some("binaural");
        if !req.binaural {
            let layout = own.speakers.as_ref().map(|s| json!(s));
            req.space_layout = layout.and_then(|l| serde_json::from_value(l).ok());
        }
        req.format = match export_run::encoder_format(&own.format) {
            Ok(f) => Some(f),
            Err(why) => return e.failed = Some(why),
        };
        e.doing = "Exporting";
        let job = MixJob {
            session,
            req,
            path: path.clone(),
            chapters: own.chapters,
            markers: own.markers,
            verify: own.verify,
        };
        let add = own.add;
        self.modal_work(move |told| {
            let out = export_run::write_mix(&job, told);
            Box::new(move |v| match out {
                Ok(Some(wrote)) => {
                    let said = wrote.said();
                    v.close_modal();
                    v.last_dir = path.parent().map(Path::to_path_buf);
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let said = match add {
                        true => {
                            format!("Mixed down to {name} and added it to the Files panel.{said}")
                        }
                        false => format!("Exported {name}.{said}"),
                    };
                    v.say_center(said, (!add).then_some(path.as_path()));
                    if add {
                        v.want_added.push(path);
                    }
                }
                Ok(None) => v.say_center("Export cancelled. Nothing was saved.".into(), None),
                Err(why) => match v.export_box() {
                    Some(e) => e.failed = Some(why),
                    None => v.went_wrong(&why),
                },
            })
        });
    }

    /// The open file's Voice Chain goes into it before it is saved, as the web page has it. True
    /// when the save waits for that.
    fn chain_into_file(&mut self, own: &ExportBox) -> bool {
        let chain = self.wave_chain_now().clone();
        if !chain.0.iter().any(|s| s.enabled) {
            return false;
        }
        let picked = self.selection.take();
        let was = self.wave_doc.as_ref().map(|d| d.doc.clone());
        self.apply_wave_chain();
        self.selection = picked;
        let waits = matches!(self.modal.as_ref().map(|m| &m.kind), Some(Kind::Work(_)));
        if !waits {
            return false;
        }
        self.save_next = was.map(|doc| (Box::new(own.clone()), doc, chain));
        true
    }

    /// Once a frame: a save that waited for the Voice Chain goes on when that is done.
    pub(crate) fn save_next_tick(&mut self) {
        if self.save_next.is_none() || self.modal.is_some() {
            return;
        }
        let Some((own, was, chain)) = self.save_next.take() else {
            return;
        };
        let doc = self.wave_doc.as_ref().map(|d| d.doc.clone());
        if doc.is_none_or(|d| std::sync::Arc::ptr_eq(&d, &was)) {
            // It was stopped: the chain is still to be put in.
            *self.wave_chain_mut() = chain;
            return;
        }
        let path = match &own.over {
            Some((p, _)) => p.clone(),
            None => own.path(),
        };
        self.modal = Some(Modal::of(Kind::Export(own.clone())));
        self.write_wave(*own, path);
    }

    /// Writes the open file, its Voice Chain in it, over the one at `path`.
    pub(crate) fn save_wave_over(
        &mut self,
        path: PathBuf,
        format: crate::export::encode::OutputFormat,
    ) {
        let mut own = match self.save_box(false) {
            Ok(b) => b,
            Err(why) => return self.chosen = Some(why),
        };
        own.verify = false;
        own.over = Some((path.clone(), format));
        if !self.chain_into_file(&own) {
            self.modal = Some(Modal::of(Kind::Export(Box::new(own.clone()))));
            self.write_wave(own, path);
        }
    }

    fn write_wave(&mut self, own: ExportBox, path: PathBuf) {
        let Some(doc) = &self.wave_doc else { return };
        let (whole, range) = match own.what {
            What::Part(a, b) => (false, (a, b)),
            _ => (true, (0, doc.length())),
        };
        let job = WaveJob {
            path: path.clone(),
            sources: doc.clip_sources(),
            range,
            rate: doc.rate,
            channels: doc.channels.clamp(1, 2) as u16,
            depth: own.src.bit_depth as u16,
            marks: export_run::file_marks(doc),
            // A WAV keeps its markers; a part of one keeps them when asked.
            markers: whole || own.markers,
            chapters: whole,
            verify: own.verify,
            from: self
                .shown_file()
                .filter(|_| whole)
                .and_then(|i| self.files.get(i)?.path.clone()),
        };
        let format = match &own.over {
            Some((_, f)) => Ok(f.clone()),
            None => export_run::encoder_format(&own.format),
        };
        let (over, rate, shown) = (own.over.is_some(), doc.rate, self.wave.clone());
        let was = doc.doc.clone();
        let Some(e) = self.export_box() else { return };
        let format = match format {
            Ok(f) => f,
            Err(why) => return e.failed = Some(why),
        };
        self.modal_work(move |told| {
            let out = export_run::write_wave(&job, &format, told);
            // Clips that play a file that was written over play what is in it now.
            let mut again = None;
            if over && matches!(out, Ok(Some(_))) {
                let wave = crate::media::wave_data(&job.path);
                again = wave
                    .and_then(|w| Ok((w, crate::sound::decode(&job.path, rate)?)))
                    .ok();
            }
            Box::new(move |v| match out {
                Ok(Some(said)) => {
                    v.close_modal();
                    if over {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        v.chosen = Some(format!("Saved {name}.{said}"));
                        if let Some((wave, audio)) = again {
                            v.part_saved(&path, &shown, wave, audio);
                        }
                        return;
                    }
                    v.last_dir = path.parent().map(Path::to_path_buf);
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    v.chosen = Some(match whole {
                        true => format!("Saved {name}.{said}"),
                        false => format!("Saved {name}. The open file is unchanged.{said}"),
                    });
                    let same = |d: &crate::waveedit::WaveDoc| std::sync::Arc::ptr_eq(&d.doc, &was);
                    if whole && v.wave_doc.as_ref().is_some_and(same) {
                        v.file_written(&path);
                    }
                }
                Ok(None) => {
                    v.chosen = Some("Cancelled. Nothing was saved.".into());
                    if over {
                        v.close_modal();
                        v.leaving = None;
                    }
                }
                Err(why) if over => {
                    v.close_modal();
                    v.leaving = None;
                    v.went_wrong(&why);
                }
                Err(why) => match v.export_box() {
                    Some(e) => e.failed = Some(why),
                    None => v.went_wrong(&why),
                },
            })
        });
    }

    /// The folder picked with Browse.
    pub fn export_folder(&mut self, dir: &Path) {
        let at = dir.display().to_string();
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Export(e)) => (e.folder, e.failed) = (at, None),
            Some(Kind::Publish(p)) => p.typed("words:folder", &at),
            _ => {}
        }
    }

    /// The folder Browse starts in.
    pub fn export_from(&self) -> Option<PathBuf> {
        let folder = match self.modal.as_ref().map(|m| &m.kind) {
            Some(Kind::Export(e)) => &e.folder,
            Some(Kind::Publish(p)) => &p.folder,
            _ => return None,
        };
        Some(PathBuf::from(folder.trim())).filter(|p| p.is_dir())
    }
}
