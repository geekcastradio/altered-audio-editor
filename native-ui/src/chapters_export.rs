// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Export > Markers and Chapters in the native window: the dialog the web page shows (the
//! frame is its dump, taken with a few markers in the session) with the preview and the warnings
//! made by the app's own chapter code, so the text is the text the web page writes.

use crate::dialogs::{Op, Snapshot};
use crate::markers::{self, ChapterFormat};
use crate::multitrack::{DemoMarker, MarkKind};

/// The menu choice that opens the dialog.
pub const KEY: &str = "File > Export > Markers and Chapters...";

/// The formats the Format list offers, in its order: format, file extension, file type name.
pub const FORMATS: [(ChapterFormat, &str, &str); 3] = [
    (ChapterFormat::Timestamps, "txt", "Text"),
    (ChapterFormat::Csv, "csv", "CSV"),
    (ChapterFormat::PodcastJson, "json", "Chapters JSON"),
];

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

fn template() -> Snapshot {
    let all: std::collections::HashMap<String, Snapshot> =
        serde_json::from_str(include_str!("../data/dialog-markers-chapters.json"))
            .expect("chapter export dialog dump");
    all.get(KEY).cloned().expect("the dump has the dialog")
}

/// The op numbers of the Format list and the two radio buttons (they stay the same whatever the
/// preview holds).
pub fn field_ops() -> (usize, usize, usize) {
    let t = template();
    let arrow = t
        .ops
        .iter()
        .position(|o| matches!(o, Op::Arrow { .. }))
        .unwrap_or(0);
    let mut radios = t
        .ops
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o, Op::Radio { .. }))
        .map(|(i, _)| i);
    (
        arrow,
        radios.next().unwrap_or(0),
        radios.next().unwrap_or(0),
    )
}

/// The dialog for a format and choice of markers: the dump's frame, with the preview as lines of
/// text and one line for each warning, the box and the buttons moved to fit as the page does.
pub fn snapshot(list: &[DemoMarker], format: usize, chapters_only: bool) -> Snapshot {
    let (text, warnings) = content(list, format, chapters_only);
    let mut t = template();
    let none = !has_chapters(list);
    let n = warnings.len() as f32;
    // The page centres the dialog: it is 354 + 28 per warning tall.
    let height = 354.0 + 28.0 * n;
    let top = ((900.0 - height) / 2.0).floor();
    let shift = top - 245.0;
    let footer_from = 614.0;
    let footer_to = 558.0 + 28.0 * n;
    let mut ops = Vec::new();
    let mut preview_done = false;
    for (i, mut o) in t.ops.drain(..).enumerate() {
        // The ops after the warnings (the buttons) move by where the footer lands.
        let after_warnings = matches!(&o, Op::Rect { y, .. } | Op::Stroke { y, .. } | Op::Text { y, .. } | Op::Button { y, .. } if *y >= footer_from - 2.0);
        let dy = if after_warnings {
            footer_to - footer_from + shift
        } else {
            shift
        };
        match &mut o {
            Op::Rect { y, h, .. } | Op::Stroke { y, h, .. } if i == 1 || i == 2 => {
                *y += shift;
                *h = height;
            }
            Op::Rect { y, .. } | Op::Stroke { y, .. } if i == 0 => {
                let _ = y;
            }
            Op::Rect { y, .. } | Op::Stroke { y, .. } => *y += dy,
            Op::Button { y, off, label, .. } => {
                *y += dy;
                if label == "Save..." {
                    *off = text.is_empty();
                }
            }
            Op::Text { text: shown, y, .. } => {
                if shown.contains('\n') || (shown.starts_with("0:") && !preview_done) {
                    // The preview: one line of text each (the box shows ten).
                    preview_done = true;
                    continue;
                }
                if shown.starts_with("Video sites") || shown.contains("video sites ignore") {
                    // The warnings are made below.
                    continue;
                }
                if shown == "Chapter markers only" && none {
                    *shown = "Chapter markers only (none yet: set a marker's type to Chapter in the Markers panel)".into();
                }
                *y += dy;
            }
            Op::Radio { y, .. } | Op::Arrow { y, .. } | Op::Check { y, .. } => *y += dy,
            _ => {}
        }
        // Drop the sample preview and warnings of the dump; the real ones go in after the box.
        ops.push(o);
        if matches!(ops.last(), Some(Op::Stroke { h, w, .. }) if (*h - 144.0).abs() < 0.5 && (*w - 490.0).abs() < 0.5)
        {
            for (k, line) in text.lines().take(10).enumerate() {
                ops.push(Op::Text {
                    text: line.to_string(),
                    x: 562.0,
                    y: 408.0 + shift + 13.0 * k as f32,
                    w: 480.0,
                    h: 13.0,
                    s: 11.0,
                    wt: 400.0,
                    mono: true,
                    c: [222, 222, 226, 255],
                    input: false,
                    boxx: 0.0,
                    boxw: 0.0,
                    empty: false,
                });
            }
            for (k, w) in warnings.iter().enumerate() {
                ops.push(Op::Text {
                    text: w.clone(),
                    x: 555.0,
                    y: 556.0 + shift + 28.0 * k as f32,
                    w: 480.0,
                    h: 18.0,
                    s: 13.0,
                    wt: 400.0,
                    mono: false,
                    c: [229, 83, 75, 255],
                    input: false,
                    boxx: 0.0,
                    boxw: 0.0,
                    empty: false,
                });
            }
        }
    }
    Snapshot {
        title: t.title,
        ops,
    }
}
