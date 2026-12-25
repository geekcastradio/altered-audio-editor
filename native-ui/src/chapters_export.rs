// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Export > Markers and Chapters: the markers of the session, or of the open file, as text.
//! The preview and the warnings are made by the app's own chapter code, so the text is the text
//! the web page writes.

use crate::form::{Face, Form};
use crate::markers::{self, ChapterFormat};
use crate::modal::{foot, Foot, Kind};
use crate::modal_analysis::WARNING;
use crate::multitrack::{DemoMarker, MarkKind};
use crate::shell::{SaveText, View};
use crate::theme::*;

/// The menu choice that opens the dialog.
pub const KEY: &str = "File > Export > Markers and Chapters...";

/// The formats the Format list offers, in its order: format, file extension, file type name.
pub const FORMATS: [(ChapterFormat, &str, &str); 3] = [
    (ChapterFormat::Timestamps, "txt", "Text"),
    (ChapterFormat::Csv, "csv", "CSV"),
    (ChapterFormat::PodcastJson, "json", "Chapters JSON"),
];
/// What the list calls them, and what the settings do.
const NAMES: [(&str, &str); 3] = [
    ("timestamps", "Timestamp list (video descriptions)"),
    ("csv", "Spreadsheet (CSV)"),
    ("podcast-json", "Podcast chapters (JSON)"),
];
/// Where both interfaces keep the format that was picked last.
const FORMAT_KEY: &str = "export.chapters-format";
const PREVIEW: &str = "modal:markers";

/// The rate the markers are counted in for the chapter code (any would do; times come back out in
/// seconds).
const RATE: f64 = 48_000.0;

/// What the dialog shows for a format and a choice of markers: the preview text and the warnings.
pub fn content(list: &[DemoMarker], format: usize, chapters_only: bool) -> (String, Vec<String>) {
    let marks = crate::package::marks_of(list, RATE);
    let chapters = markers::chapters_of(&marks, RATE, chapters_only);
    let fmt = FORMATS
        .get(format)
        .map_or(ChapterFormat::Timestamps, |f| f.0);
    (
        markers::render(&chapters, fmt),
        markers::warnings(&chapters, fmt),
    )
}

/// Are there chapter markers (the first choice is off without them)?
pub fn has_chapters(list: &[DemoMarker]) -> bool {
    list.iter().any(|m| m.kind == MarkKind::Chapter)
}

/// The open dialog.
#[derive(Clone, Debug)]
pub struct Markers {
    list: Vec<DemoMarker>,
    /// What the file is named after.
    of: String,
    format: usize,
    chapters: bool,
}

impl Markers {
    fn made(&self) -> (String, Vec<String>) {
        content(&self.list, self.format, self.chapters)
    }

    pub(crate) fn body(&self, view: &View, f: &mut Form) {
        const HIGH: f32 = 15.0;
        let b = f.row("Format", 60.0);
        f.pick(b, NAMES[self.format].1, true, "list:format");
        let b = f.at(0.0, f.width(), 20.0);
        if has_chapters(&self.list) {
            f.tick(b, self.chapters, "Chapter markers only", "which:chapters");
        } else {
            let words = "Chapter markers only (none yet: set a marker's type to Chapter in the Markers panel)";
            f.text(b, words, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
        }
        f.y += 25.0;
        let b = f.at(0.0, f.width(), 20.0);
        f.tick(b, !self.chapters, "Every marker", "which:all");
        f.y += 28.0;
        let (text, warnings) = self.made();
        let b = f.at(0.0, f.width(), 160.0);
        f.fill(b, SURFACE_0);
        let scroll = view.small.scroll.get(PREVIEW).copied().unwrap_or(0.0);
        f.pane(PREVIEW, b, 6.0, scroll, |f| {
            for line in text.lines() {
                let b = f.at(0.0, f.width(), HIGH);
                f.text(b, line, 11.0, TEXT, Face::Number);
                f.y += HIGH;
            }
        });
        f.y += 170.0;
        for w in warnings {
            f.para(&w, WARNING);
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let any = !self.made().0.is_empty();
        vec![
            foot("Copy", "copy").when(any),
            foot("Close", "close"),
            foot("Save...", "save").main().when(any),
        ]
    }

    pub(crate) fn list() -> Vec<(String, String)> {
        let row = |(n, f): (usize, &(&str, &str))| (f.1.to_string(), format!("format:{n}"));
        NAMES.iter().enumerate().map(row).collect()
    }
}

impl View {
    /// The dialog for the markers there are now, or why there is none.
    pub(crate) fn markers_box(&mut self) -> Option<Kind> {
        let list = self.markers_here();
        if list.is_empty() {
            self.chosen = Some("There are no markers to export".into());
            return None;
        }
        let kept = self.saved_value(FORMAT_KEY);
        let of = match self.scene == crate::shell::Scene::Waveform {
            true => std::path::Path::new(&self.wave.name)
                .file_stem()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            false => self.name.clone(),
        };
        Some(Kind::Markers(Markers {
            chapters: has_chapters(&list),
            list,
            of,
            format: NAMES.iter().position(|n| kept == n.0).unwrap_or(0),
        }))
    }

    pub(crate) fn chapters_act(&mut self, what: &str, rest: &str) {
        let Some(Kind::Markers(m)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        match what {
            "format" => {
                m.format = rest.parse().unwrap_or(0).min(NAMES.len() - 1);
                let id = NAMES[m.format].0;
                self.small.scroll.remove(PREVIEW);
                self.save_value(FORMAT_KEY, serde_json::json!(id));
            }
            "which" => m.chapters = rest == "chapters",
            "copy" => {
                self.want_copy = Some(m.made().0);
                self.chosen = Some("Copied.".into());
            }
            "save" => {
                let (kind, ext, filter) = FORMATS[m.format];
                let word = match kind {
                    ChapterFormat::PodcastJson => "chapters",
                    _ => "markers",
                };
                let bad = |c: char| "\\/:*?\"<>|".contains(c);
                let name = m.of.replace(bad, " ");
                let name = match name.trim() {
                    "" => "Session",
                    n => n,
                };
                self.want_save_text = Some(SaveText {
                    name: format!("{name} {word}"),
                    ext,
                    filter,
                    content: m.made().0,
                });
            }
            _ => {}
        }
    }
}
