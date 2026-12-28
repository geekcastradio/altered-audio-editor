// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Batch Convert's Output Settings (`src/panels/batch/BatchOutputDialog.svelte`): how new files are
//! named, where they go, the format and sample settings, and what happens to tags and to the list.
//! Nothing changes until OK.

use std::path::Path;

use crate::batch::{context, stem};
use crate::batch_rules::{self as rules, Naming, Settings, TAG_KEYS};
use crate::form::{Face, Form};
use crate::format_fields as fields;
use crate::modal::{foot, Foot, Kind, Modal};
use crate::output_format as of;
use crate::shell::{r, View};
use crate::theme::*;
use egui::Rect;

const SAME: &str = "Same as each file";
const NAMES: f32 = 104.0;
const TOKENS: [&str; 4] = ["{name}", "{number}", "{date}", "{format}"];
const LABELS: [&str; 6] = ["Title", "Artist", "Album", "Year", "Genre", "Comment"];

/// A line of the dialog: its name, set to the right, and the box for what goes beside it.
fn named(f: &mut Form, name: &str, high: f32) -> Rect {
    let b = f.at(0.0, NAMES, high);
    f.text_right(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
    let b = f.at(NAMES + 10.0, f.width() - NAMES - 10.0, high);
    f.y += high + 6.0;
    b
}

/// The line between two parts of the dialog.
fn parted(f: &mut Form) {
    f.y += 4.0;
    let b = f.at(0.0, f.width(), 1.0);
    f.fill(b, BORDER);
    f.y += 11.0;
}

/// Words in a box that cannot be typed in.
fn boxed(f: &mut Form, b: Rect, words: &str, ink: egui::Color32) {
    f.fill(b, SURFACE_1);
    f.edge(b, BORDER);
    f.line(b.shrink2(egui::vec2(7.0, 0.0)), words, FONT_SIZE_SMALL, ink);
}

/// What writes the file, in a few words.
fn encoder(f: &of::OutputFormat) -> String {
    use of::Kind as K;
    match f.kind {
        K::Mp3 if f.mp3_vbr => format!("MP3 variable, quality {} (0 is best)", f.mp3_quality),
        K::Mp3 => format!("MP3 {} kbps constant", f.mp3_bitrate),
        K::M4a => format!("AAC {} kbps", f.aac_bitrate),
        K::Aac => format!("Raw AAC {} kbps", f.aac_bitrate),
        K::Ogg => format!("Ogg Vorbis, quality {}", f.vorbis_quality),
        K::Opus => format!("Opus {} kbps", f.opus_bitrate),
        K::Flac => "FLAC, lossless".into(),
        K::Aiff => "AIFF, uncompressed".into(),
        K::Caf => "CAF, uncompressed".into(),
        K::Wav => "WAV, uncompressed".into(),
    }
}

#[derive(Clone, Debug)]
pub struct Output {
    pub settings: Settings,
    /// The first listed file's name, for the example.
    example: String,
    /// Sample Settings is open over the dialog, with the format as it was before.
    sample: Option<of::OutputFormat>,
    tags: bool,
    /// What is open in Sample Settings.
    open: fields::Unfolded,
}

impl Output {
    pub fn title(&self) -> &'static str {
        match self.sample {
            Some(_) => "Sample Settings",
            None => "Output Settings",
        }
    }

    pub fn width(&self) -> f32 {
        if self.sample.is_some() {
            380.0
        } else {
            520.0
        }
    }

    /// What the first file will be called.
    pub fn example(&self) -> String {
        let s = &self.settings;
        let t = rules::effective_template(s.naming, &s.prefix, &s.suffix, &s.template);
        let name = rules::expand_template(&t, &self.example, s.format.kind, &context(1, 1));
        format!("{name}.{}", s.format.kind.as_str())
    }

    fn sample_text(&self) -> String {
        let f = &self.settings.format;
        let rate = f
            .sample_rate
            .map_or("same rate".into(), |r| format!("{r} Hz"));
        let share = |v: f64| (v * 100.0).round();
        let ch = match f.channels {
            None => "same channels".to_string(),
            Some(1) if f.mix_left != 0.5 || f.mix_right != 0.5 => {
                format!("mono (L {}%, R {}%)", share(f.mix_left), share(f.mix_right))
            }
            Some(1) => "mono".into(),
            Some(_) => "stereo".into(),
        };
        let depth = match f.bit_depth {
            _ if of::depths_for(f.kind).is_empty() => String::new(),
            None => ", same depth".into(),
            Some(32) => ", 32-bit float".into(),
            Some(d) => format!(", {d}-bit"),
        };
        format!("{rate}, {ch}{depth}")
    }

    pub(crate) fn body(&self, f: &mut Form) {
        let s = &self.settings;
        if self.sample.is_some() {
            return fields::sample(&s.format, SAME, self.open, f);
        }
        let affix = s.naming == Naming::Affix;
        let b = named(f, "Naming", 20.0);
        let part = |b: Rect, x: f32, w: f32| r(b.min.x + x, b.min.y, b.min.x + x + w, b.max.y);
        f.radio(
            part(b, 0.0, 128.0),
            affix,
            "Add before and after",
            "naming:affix",
        );
        f.radio(part(b, 138.0, 80.0), !affix, "Template", "naming:template");
        if affix {
            let b = named(f, "Before", 24.0);
            let half = (b.width() - 42.0) / 2.0;
            f.search(part(b, 0.0, half), &s.prefix, "Nothing", "words:prefix");
            let word = part(b, half + 6.0, 30.0);
            f.text(word, "After", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let other = part(b, half + 42.0, half);
            f.search(other, &s.suffix, "Nothing", "words:suffix");
        } else {
            let b = named(f, "Template", 24.0);
            f.search(b, &s.template, "{name}", "words:template");
            f.y -= 2.0;
            let mut x = 0.0;
            for t in TOKENS {
                let wide = crate::form::measure(t, FONT_SIZE_SMALL, false) + 14.0;
                let b = f.at(NAMES + 10.0 + x, wide, 24.0);
                f.small_button(b, t, true, &format!("token:{t}"));
                x += wide + 4.0;
            }
            f.y += 30.0;
        }
        let b = named(f, "Example", 18.0);
        f.text(b, &self.example(), FONT_SIZE_SMALL, TEXT_DIM, Face::Number);
        parted(f);
        let b = named(f, "Save to", 24.0);
        let own = s.folder.is_some();
        let folder = s.folder.as_deref().unwrap_or("Next to each original");
        let ink = if own { TEXT } else { TEXT_FAINT };
        boxed(f, part(b, 0.0, b.width() - 70.0), folder, ink);
        let browse = part(b, b.width() - 64.0, 64.0);
        f.button(browse, "Browse\u{2026}", own, "browse:");
        let b = named(f, "", 17.0);
        f.tick(b, !own, "Next to each original", "beside:");
        let b = named(f, "", 17.0);
        f.tick(b, s.overwrite, "Replace existing files", "overwrite:");
        parted(f);
        let b = named(f, "Format", 24.0);
        f.pick(b, fields::label(s.format.kind).0, true, "list:format");
        let b = named(f, "Sample settings", 24.0);
        let text = part(b, 0.0, b.width() - 70.0);
        boxed(f, text, &self.sample_text(), TEXT_DIM);
        let change = part(b, b.width() - 64.0, 64.0);
        f.button(change, "Change\u{2026}", true, "sample:");
        let b = named(f, "Encoder", 24.0);
        boxed(f, b, &encoder(&s.format), TEXT_DIM);
        // The format's own choices, side by side.
        let own = fields::own(&s.format);
        if !own.is_empty() {
            let b = named(f, "", 24.0);
            let wide = (b.width() + 6.0) / own.len() as f32 - 6.0;
            for (i, (shown, act)) in own.iter().enumerate() {
                f.pick(part(b, i as f32 * (wide + 6.0), wide), shown, true, act);
            }
        }
        parted(f);
        for (on, label, act) in [
            (
                s.remove_done,
                "Take finished files off the list",
                "remove-done:",
            ),
            (
                s.copy_tags,
                "Keep each file's tags and markers",
                "copy-tags:",
            ),
        ] {
            let b = f.at(2.0, f.width() - 2.0, 18.0);
            f.tick(b, on, label, act);
            f.y += 23.0;
        }
        let b = f.at(0.0, f.width(), 24.0);
        let arrow = if self.tags { "▾" } else { "▸" };
        let head = format!("{arrow} Set tags on every file");
        f.text(b, &head, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        f.press(b, "tags:");
        f.y += 29.0;
        if self.tags {
            for (i, name) in LABELS.iter().enumerate() {
                let b = named(f, name, 24.0);
                let hint = if s.copy_tags { "Keep" } else { "" };
                f.search(b, &s.tags[i], hint, &format!("words:tag-{}", TAG_KEYS[i]));
            }
            f.fine("Filled fields replace the file's own and can use the name tokens. Tags go into WAV, FLAC, MP3 and M4A.");
        }
        parted(f);
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        if self.sample.is_some() {
            return vec![
                foot("Cancel", "sample-back:"),
                foot("OK", "sample-ok:").main(),
            ];
        }
        vec![foot("Cancel", "close"), foot("OK", "apply:").main()]
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let all = match self.sample {
            Some(_) => fields::sample_rows(&self.settings.format, SAME, which),
            None => fields::rows(&self.settings.format, SAME, which),
        };
        let row = |(i, n): (usize, String)| (n, format!("{which}:{i}"));
        all.into_iter().enumerate().map(row).collect()
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        let s = &mut self.settings;
        match what.trim_start_matches("words:") {
            "prefix" => s.prefix = text.into(),
            "suffix" => s.suffix = text.into(),
            "template" => s.template = text.into(),
            key => {
                let key = key.trim_start_matches("tag-");
                if let Some(i) = TAG_KEYS.iter().position(|k| *k == key) {
                    s.tags[i] = text.into();
                }
            }
        }
    }

    fn act(&mut self, what: &str, rest: &str) {
        let n = rest.parse::<usize>().unwrap_or(0);
        let s = &mut self.settings;
        match what {
            "naming" => {
                s.naming = match rest {
                    "template" => Naming::Template,
                    _ => Naming::Affix,
                }
            }
            "token" => s.template.push_str(rest),
            "overwrite" => s.overwrite = !s.overwrite,
            "remove-done" => s.remove_done = !s.remove_done,
            "copy-tags" => s.copy_tags = !s.copy_tags,
            "tags" => self.tags = !self.tags,
            "sample" => self.sample = Some(s.format.clone()),
            "unfold" => self.open[n.min(1)] = !self.open[n.min(1)],
            "sample-ok" => self.sample = None,
            "sample-back" => {
                if let Some(was) = self.sample.take() {
                    s.format = was;
                }
            }
            "format" => {
                if let Some(x) = fields::FORMATS.get(n) {
                    s.format.kind = x.0;
                }
            }
            _ => {
                fields::picked(&mut s.format, what, n);
            }
        }
    }
}

impl View {
    pub(crate) fn open_batch_output(&mut self) {
        let first = self.batch.files.first().map(|f| f.source.as_str());
        let name = rules::file_name(first.unwrap_or("Episode 12.wav"));
        let out = Output {
            settings: self.batch.settings.clone(),
            example: stem(name).to_string(),
            sample: None,
            tags: false,
            open: Default::default(),
        };
        self.modal = Some(Modal::of(Kind::Output(Box::new(out))));
    }

    pub fn batch_output(&mut self) -> Option<&mut Output> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Output(o)) => Some(o),
            _ => None,
        }
    }

    pub(crate) fn output_act(&mut self, what: &str, rest: &str) {
        let Some(o) = self.batch_output() else { return };
        match what {
            // Unticking it asks for a folder, as Browse does.
            "beside" if o.settings.folder.is_some() => o.settings.folder = None,
            "beside" | "browse" => self.want_batch_output = true,
            "apply" => {
                self.batch.settings = o.settings.clone();
                self.close_modal();
                self.batch_keep();
            }
            _ => o.act(what, rest),
        }
    }

    /// The folder picked for the new files.
    pub fn batch_into(&mut self, dir: &Path) {
        if let Some(o) = self.batch_output() {
            o.settings.folder = Some(dir.display().to_string());
        }
    }

    /// Enter does what the main button does; Escape goes back one step. False when Output Settings
    /// is not open.
    pub(crate) fn output_key(&mut self, enter: bool) -> bool {
        let Some(o) = self.batch_output() else {
            return false;
        };
        let act = match (enter, o.sample.is_some()) {
            (true, true) => "sample-ok",
            (true, false) => "apply",
            (false, true) => "sample-back",
            (false, false) => return false,
        };
        self.output_act(act, "");
        true
    }
}
