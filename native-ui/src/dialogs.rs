// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Dialogs. `reference/dialog-dump.cjs` opens every dialog the web interface's menus can open, in
//! the Waveform editor and in the Multitrack editor, and writes each as a list of drawing steps:
//! boxes, borders, text lines, check boxes, sliders and buttons, with their places and colours.
//! This draws those lists, so a dialog looks as the web one does, over a dimmed window. A dialog
//! is opened by choosing the menu item that opens it, and closed by one of its buttons, by a press
//! outside it, or Escape. Its fields show what the web one showed; nothing can be typed or changed
//! in them yet and its buttons do not do the work.

use crate::shell::{r, Scene, P};
use crate::theme::*;
use egui::{pos2, Color32, Pos2, Rect, Stroke};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// One drawing step of a dialog.
#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum Op {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        c: [u8; 4],
        #[serde(default)]
        r: f32,
    },
    Stroke {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        c: [u8; 4],
        #[serde(default)]
        r: f32,
        #[serde(default = "one")]
        t: f32,
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        s: f32,
        #[serde(default)]
        wt: f32,
        #[serde(default)]
        mono: bool,
        c: [u8; 4],
    },
    Check {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        on: bool,
    },
    Radio {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        on: bool,
    },
    Range {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        v: f32,
    },
    Arrow {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Button {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: String,
        #[serde(default)]
        primary: bool,
        #[serde(default)]
        off: bool,
    },
    Placeholder {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
}

fn one() -> f32 {
    1.0
}

/// A dialog as the web interface showed it.
#[derive(Deserialize, Debug, Clone)]
pub struct Snapshot {
    pub title: String,
    pub ops: Vec<Op>,
}

static WAVEFORM: OnceLock<HashMap<String, Snapshot>> = OnceLock::new();
static MULTITRACK: OnceLock<HashMap<String, Snapshot>> = OnceLock::new();

fn parse(text: &str) -> HashMap<String, Snapshot> {
    serde_json::from_str(text).expect("dialog dump")
}

fn table(scene: Scene) -> &'static HashMap<String, Snapshot> {
    match scene {
        Scene::Waveform => {
            WAVEFORM.get_or_init(|| parse(include_str!("../data/dialogs-waveform.json")))
        }
        _ => MULTITRACK.get_or_init(|| parse(include_str!("../data/dialogs-multitrack.json"))),
    }
}

/// The dialog a menu choice (such as `Effects > Amplitude > Normalize...`) opens in a scene.
pub fn dialog_for(scene: Scene, choice: &str) -> Option<&'static Snapshot> {
    // Edit > Keyboard Shortcuts and Help > Keyboard Shortcuts open the same dialog (kept once).
    let choice = if choice == "Edit > Keyboard Shortcuts..." {
        "Help > Keyboard Shortcuts"
    } else {
        choice
    };
    // A dialog the dump found in one editor only (the other had no way to open it) is shown in both.
    table(scene).get(choice).or_else(|| {
        let other = if scene == Scene::Waveform {
            Scene::Multitrack
        } else {
            Scene::Waveform
        };
        table(other).get(choice)
    })
}

/// The choices that open a dialog in a scene.
pub fn choices(scene: Scene) -> Vec<&'static str> {
    let mut v: Vec<&str> = table(scene).keys().map(String::as_str).collect();
    v.sort_unstable();
    v
}

fn colour(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn rect_of(x: f32, y: f32, w: f32, h: f32) -> Rect {
    r(x, y, x + w, y + h)
}

/// What a press at `at` did to an open dialog.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A button was pressed (its label); the dialog closes.
    Button(String),
    /// A press on a part of the dialog that does nothing.
    Kept,
    /// A press outside the dialog: it closes.
    Outside,
}

/// The box of the dialog panel itself: the largest rectangle drawn that is not the backdrop.
fn panel(d: &Snapshot) -> Option<Rect> {
    d.ops
        .iter()
        .filter_map(|op| match op {
            Op::Rect { x, y, w, h, .. } if *w < 1500.0 => Some(rect_of(*x, *y, *w, *h)),
            _ => None,
        })
        .max_by(|a, b| a.area().total_cmp(&b.area()))
}

/// Values the user changed in an open dialog: op index to value (1 or 0 for a check or radio, 0 to 1 for a range).
pub type Fields = HashMap<usize, f32>;

/// A press or drag at `at` on a check box, radio button or range of the dialog: changes `fields`.
/// Returns true when a field took the press.
pub fn edit_field(d: &Snapshot, fields: &mut Fields, at: Pos2) -> bool {
    let cur = |i: usize, on: bool| fields.get(&i).map_or(on, |v| *v > 0.5);
    for (i, op) in d.ops.iter().enumerate() {
        match op {
            Op::Check { x, y, w, h, on } if rect_of(*x, *y, *w, *h).expand(3.0).contains(at) => {
                let now = cur(i, *on);
                fields.insert(i, if now { 0.0 } else { 1.0 });
                return true;
            }
            Op::Radio { x, y, w, h, .. } if rect_of(*x, *y, *w, *h).expand(3.0).contains(at) => {
                // A group is the run of radios in one column, each within 40 px of the one before.
                let radios: Vec<(usize, f32, f32)> = d
                    .ops
                    .iter()
                    .enumerate()
                    .filter_map(|(j, o)| match o {
                        Op::Radio { x, y, .. } => Some((j, *x, *y)),
                        _ => None,
                    })
                    .collect();
                let pos = radios.iter().position(|r| r.0 == i).unwrap_or(0);
                let near = |a: (usize, f32, f32), b: (usize, f32, f32)| {
                    (a.1 - b.1).abs() < 1.0 && (a.2 - b.2).abs() <= 40.0
                };
                let (mut lo, mut hi) = (pos, pos);
                while lo > 0 && near(radios[lo - 1], radios[lo]) {
                    lo -= 1;
                }
                while hi + 1 < radios.len() && near(radios[hi + 1], radios[hi]) {
                    hi += 1;
                }
                for r in &radios[lo..=hi] {
                    fields.insert(r.0, if r.0 == i { 1.0 } else { 0.0 });
                }
                return true;
            }
            Op::Range { x, y, w, h, .. } if rect_of(*x, *y, *w, *h).expand(4.0).contains(at) => {
                fields.insert(i, ((at.x - x - 6.0) / (w - 12.0)).clamp(0.0, 1.0));
                return true;
            }
            _ => {}
        }
    }
    false
}

/// A drag at `at`: moves a range the press started on (only ranges, so a drag never flips a check box).
pub fn drag_range(d: &Snapshot, fields: &mut Fields, at: Pos2) {
    for (i, op) in d.ops.iter().enumerate() {
        if let Op::Range { x, y, w, h, .. } = op {
            if rect_of(*x, *y, *w, *h).expand(4.0).contains(at) {
                fields.insert(i, ((at.x - x - 6.0) / (w - 12.0)).clamp(0.0, 1.0));
            }
        }
    }
}

/// A press at `at`.
pub fn pressed(d: &Snapshot, at: Pos2) -> Outcome {
    for op in &d.ops {
        if let Op::Button {
            x,
            y,
            w,
            h,
            label,
            off,
            ..
        } = op
        {
            if !off && rect_of(*x, *y, *w, *h).contains(at) {
                return Outcome::Button(label.clone());
            }
        }
    }
    match panel(d) {
        Some(p) if p.contains(at) => Outcome::Kept,
        _ => Outcome::Outside,
    }
}

/// Draws the dialog over the window.
pub(crate) fn draw(p: &P, d: &Snapshot, fields: &Fields) {
    for (i, op) in d.ops.iter().enumerate() {
        match op {
            Op::Rect {
                x,
                y,
                w,
                h,
                c,
                r: rad,
            } => {
                p.p.rect_filled(rect_of(*x, *y, *w, *h), *rad, colour(*c));
            }
            Op::Stroke {
                x,
                y,
                w,
                h,
                c,
                r: rad,
                t,
            } => {
                p.p.rect_stroke(
                    rect_of(*x, *y, *w, *h),
                    *rad,
                    Stroke::new(*t, colour(*c)),
                    egui::StrokeKind::Inside,
                );
            }
            Op::Text {
                text,
                x,
                y,
                h,
                s,
                wt,
                mono,
                c,
                ..
            } => {
                let cy = y + h / 2.0;
                if *mono {
                    p.p.text(
                        pos2(*x, cy),
                        egui::Align2::LEFT_CENTER,
                        text,
                        egui::FontId::new(*s, egui::FontFamily::Monospace),
                        colour(*c),
                    );
                } else {
                    p.text_family(*x, cy - 0.5, text, *s, colour(*c), *wt >= 600.0);
                }
            }
            Op::Check { x, y, w, h, on } => {
                let on = &(fields.get(&i).map_or(*on, |v| *v > 0.5));
                let b = rect_of(*x, *y, *w, *h);
                p.p.rect_filled(
                    b,
                    2.0,
                    if *on {
                        Color32::from_rgb(0x99, 0xc8, 0xff)
                    } else {
                        SURFACE_0
                    },
                );
                p.p.rect_stroke(
                    b,
                    2.0,
                    Stroke::new(1.0, BORDER_STRONG),
                    egui::StrokeKind::Inside,
                );
                if *on {
                    let s = Stroke::new(1.8, Color32::from_rgb(0x1a, 0x1a, 0x1e));
                    p.p.line_segment(
                        [
                            pos2(b.min.x + w * 0.22, b.center().y),
                            pos2(b.min.x + w * 0.42, b.max.y - h * 0.25),
                        ],
                        s,
                    );
                    p.p.line_segment(
                        [
                            pos2(b.min.x + w * 0.42, b.max.y - h * 0.25),
                            pos2(b.max.x - w * 0.2, b.min.y + h * 0.27),
                        ],
                        s,
                    );
                }
            }
            Op::Radio { x, y, w, h, on } => {
                let on = &(fields.get(&i).map_or(*on, |v| *v > 0.5));
                let c = pos2(x + w / 2.0, y + h / 2.0);
                p.p.circle_filled(
                    c,
                    w / 2.0,
                    if *on {
                        Color32::from_rgb(0x99, 0xc8, 0xff)
                    } else {
                        SURFACE_0
                    },
                );
                p.p.circle_stroke(c, w / 2.0 - 0.5, Stroke::new(1.0, BORDER_STRONG));
                if *on {
                    p.p.circle_filled(c, w / 5.0, Color32::from_rgb(0x1a, 0x1a, 0x1e));
                }
            }
            Op::Range { x, y, w, h, v } => {
                let v = &fields.get(&i).copied().unwrap_or(*v);
                let cy = y + h / 2.0;
                p.p.line_segment(
                    [pos2(*x + 4.0, cy), pos2(x + w - 4.0, cy)],
                    Stroke::new(3.0, BORDER_STRONG),
                );
                p.p.circle_filled(
                    pos2(x + 6.0 + (w - 12.0) * v, cy),
                    6.0,
                    Color32::from_rgb(0xb4, 0xb4, 0xbc),
                );
            }
            Op::Arrow { x, y, w, h } => {
                p.chevron(x + w - 11.0, y + h / 2.0, TEXT);
            }
            Op::Placeholder { x, y, w, h } => {
                p.p.rect_stroke(
                    rect_of(*x, *y, *w, *h),
                    0.0,
                    Stroke::new(1.0, BORDER),
                    egui::StrokeKind::Inside,
                );
            }
            Op::Button { .. } => {}
        }
    }
}
