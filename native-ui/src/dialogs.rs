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
        /// A text box: the web page let the user type in it (`boxx` and `boxw` are its box).
        #[serde(default)]
        input: bool,
        #[serde(default)]
        boxx: f32,
        #[serde(default)]
        boxw: f32,
        /// The box held nothing; the text is its placeholder.
        #[serde(default)]
        empty: bool,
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
        #[serde(default)]
        options: Vec<String>,
        #[serde(default)]
        sel: usize,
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
    /// The warning triangle of a question, `s` high.
    Mark {
        x: f32,
        y: f32,
        s: f32,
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
    let mut all: HashMap<String, Snapshot> = serde_json::from_str(text).expect("dialog dump");
    all.values_mut().for_each(roomy);
    all
}

/// Gives the boxes on the Settings pages room: the name of one stood against its top edge, with
/// the first line right under it. What is below a box moves down with it.
fn roomy(d: &mut Snapshot) {
    /// Above the name, and between the name and the first line besides.
    const ABOVE: f32 = 9.0;
    const UNDER: f32 = 5.0;
    let Some(steps) = pane_of(d).map(|p| p.steps) else {
        return;
    };
    let name_of = |d: &Snapshot, i: usize| {
        let Op::Rect { y, h, .. } = d.ops[i] else {
            return None;
        };
        let edge = matches!(d.ops.get(i + 1)?, Op::Stroke { y: e, .. } if *e == y);
        let named = matches!(d.ops.get(i + 2)?, Op::Text { y: t, input: false, .. } if *t == y);
        (h > 40.0 && edge && named).then_some((y, h))
    };
    for i in steps.clone() {
        let Some((top, high)) = name_of(d, i) else {
            continue;
        };
        for (n, op) in d.ops.iter_mut().enumerate() {
            if !steps.contains(&n) || n == i || n == i + 1 {
                continue;
            }
            let y = op.spot().1;
            // The name's line has the name and its (i).
            if y >= top + 12.0 {
                op.shift(0.0, ABOVE + UNDER);
            } else if y >= top - 0.5 {
                op.shift(0.0, ABOVE);
            }
        }
        for op in &mut d.ops[i..=i + 1] {
            if let Op::Rect { h, .. } | Op::Stroke { h, .. } = op {
                *h = high + ABOVE + UNDER;
            }
        }
    }
}

fn table(scene: Scene) -> &'static HashMap<String, Snapshot> {
    match scene {
        Scene::Waveform => {
            WAVEFORM.get_or_init(|| parse(include_str!("../data/dialogs-waveform.json")))
        }
        _ => MULTITRACK.get_or_init(|| parse(include_str!("../data/dialogs-multitrack.json"))),
    }
}

static DYNAMIC: OnceLock<std::sync::Mutex<HashMap<String, &'static Snapshot>>> = OnceLock::new();

/// Keeps a dialog made at run time (an effect's settings) under `key`, for `dialog_for`. A dialog is
/// kept for the rest of the run, so one is made once per effect.
pub fn register(key: &str, snapshot: Snapshot) -> &'static Snapshot {
    let map = DYNAMIC.get_or_init(Default::default);
    let mut map = map.lock().expect("dialog registry");
    map.entry(key.to_string())
        .or_insert_with(|| Box::leak(Box::new(snapshot)))
}

/// A small dialog with one text box (a name), Cancel and an OK button, in the look of the page's
/// dialogs. The text box is the first (and only) text input. Kept under `key` (start it `prompt:`).
pub fn prompt(key: &str, title: &str, label: &str, ok: &str) -> &'static Snapshot {
    // Its button is OK, unless it keeps something under the name.
    let ok = if ok == "Save" { ok } else { "OK" };
    let lines = crate::form::wrap(label, 13.0, false, 350.0);
    let more = 18.0 * lines.len().saturating_sub(1) as f32;
    let (w, h) = (380.0f32, 150.0f32 + more);
    let (x0, y0) = ((1600.0 - w) / 2.0, (900.0 - h) / 2.0);
    let text = |t: &str, x: f32, y: f32, c: [u8; 4], s: f32, bold: bool| Op::Text {
        text: t.to_string(),
        x,
        y,
        w: 350.0,
        h: 20.0,
        s,
        wt: if bold { 600.0 } else { 400.0 },
        mono: false,
        c,
        input: false,
        boxx: 0.0,
        boxw: 0.0,
        empty: false,
    };
    let (bx, by, bw) = (x0 + 15.0, y0 + 74.0 + more, w - 30.0);
    let mut ops = vec![
        Op::Rect {
            x: 0.0,
            y: 0.0,
            w: 1600.0,
            h: 900.0,
            c: [0, 0, 0, 128],
            r: 0.0,
        },
        Op::Rect {
            x: x0,
            y: y0,
            w,
            h,
            c: [49, 49, 55, 255],
            r: 5.0,
        },
        Op::Stroke {
            x: x0,
            y: y0,
            w,
            h,
            c: [88, 88, 97, 255],
            r: 5.0,
            t: 1.0,
        },
        Op::Rect {
            x: x0 + 1.0,
            y: y0 + 1.0,
            w: w - 2.0,
            h: 40.0,
            c: [198, 199, 206, 255],
            r: 6.0,
        },
        text(title, x0 + 15.0, y0 + 11.0, [26, 26, 30, 255], 14.0, true),
        Op::Rect {
            x: bx,
            y: by,
            w: bw,
            h: 26.0,
            c: [41, 41, 46, 255],
            r: 3.0,
        },
        Op::Stroke {
            x: bx,
            y: by,
            w: bw,
            h: 26.0,
            c: [88, 88, 97, 255],
            r: 3.0,
            t: 1.0,
        },
        Op::Text {
            text: String::new(),
            x: bx + 9.0,
            y: by,
            w: bw,
            h: 26.0,
            s: 13.0,
            wt: 400.0,
            mono: false,
            c: [222, 222, 226, 255],
            input: true,
            boxx: bx,
            boxw: bw,
            empty: true,
        },
    ];
    for (n, line) in lines.iter().enumerate() {
        let y = y0 + 50.0 + 18.0 * n as f32;
        ops.push(text(line, x0 + 15.0, y, [166, 166, 174, 255], 13.0, false));
    }
    let mut right = x0 + w - 15.0;
    for (i, name) in ["Cancel", ok].iter().enumerate().rev() {
        let main = i == 1;
        let bw2 = 84.0f32.max(name.len() as f32 * 8.0 + 26.0);
        let bx2 = right - bw2;
        let by2 = y0 + h - 40.0;
        ops.push(Op::Rect {
            x: bx2,
            y: by2,
            w: bw2,
            h: 26.0,
            c: if main {
                [63, 169, 245, 255]
            } else {
                [59, 59, 66, 255]
            },
            r: 3.0,
        });
        ops.push(Op::Stroke {
            x: bx2,
            y: by2,
            w: bw2,
            h: 26.0,
            c: if main {
                [63, 169, 245, 255]
            } else {
                [88, 88, 97, 255]
            },
            r: 3.0,
            t: 1.0,
        });
        ops.push(Op::Button {
            x: bx2,
            y: by2,
            w: bw2,
            h: 26.0,
            label: name.to_string(),
            primary: main,
            off: false,
        });
        ops.push(text(
            name,
            bx2 + (bw2 - name.len() as f32 * 7.0) / 2.0,
            by2 + 4.0,
            if main {
                [255, 255, 255, 255]
            } else {
                [222, 222, 226, 255]
            },
            13.0,
            false,
        ));
        right = bx2 - 8.0;
    }
    register(
        key,
        Snapshot {
            title: title.to_string(),
            ops,
        },
    )
}

/// Keeps a dialog made at run time under `key`, replacing one kept before (a list that changes).
pub fn replace(key: &str, snapshot: Snapshot) -> &'static Snapshot {
    let map = DYNAMIC.get_or_init(Default::default);
    let kept: &'static Snapshot = Box::leak(Box::new(snapshot));
    map.lock()
        .expect("dialog registry")
        .insert(key.to_string(), kept);
    kept
}

/// The room for the mark at the left of a question.
const MARK: f32 = 62.0;

/// The warning triangle, `s` high.
pub(crate) fn warning(p: &P, x: f32, y: f32, s: f32) {
    let tip = pos2(x + s * 0.55, y);
    let points = vec![tip, pos2(x + s * 1.1, y + s), pos2(x, y + s)];
    // A stroke of its own colour rounds the corners.
    let round = Stroke::new(2.5, PLAYHEAD);
    p.p.add(egui::Shape::convex_polygon(points, PLAYHEAD, round));
    let ink = Color32::from_rgb(0x2a, 0x22, 0x0c);
    let line = Rect::from_min_size(pos2(tip.x - 1.5, y + s * 0.34), egui::vec2(3.0, s * 0.34));
    p.p.rect_filled(line, 1.5, ink);
    p.p.circle_filled(pos2(tip.x, y + s * 0.82), 1.9, ink);
}

/// A small question with buttons: a mark, the message beside it and the buttons at the bottom right,
/// the main one first and Cancel last. `buttons` has them the other way round. Kept under `key`,
/// which must start with `ask:` and name the question, so one question is built once.
pub fn ask(key: &str, title: &str, message: &str, buttons: &[&str]) -> &'static Snapshot {
    let long = |t: &str, strong: bool| {
        crate::form::measure(
            &crate::lang::tr(t),
            if strong { 14.0 } else { 13.0 },
            strong,
        )
    };
    // As wide as the buttons need, and as high as the message does.
    let wide = |label: &str| 88.0f32.max(long(label, false).ceil() + 30.0);
    let row: f32 = buttons.iter().map(|b| wide(b) + 8.0).sum();
    let w = 520.0f32.max(row + 32.0).max(long(title, true) + 40.0);
    let lines = crate::form::wrap(message, 13.0, false, w - MARK - 24.0);
    let tall = 20.0 * lines.len().max(2) as f32;
    let h = 41.0 + 18.0 + tall + 16.0 + 28.0 + 16.0;
    let (x0, y0) = (((1600.0 - w) / 2.0).round(), ((900.0 - h) / 2.0).round());
    let text = |t: &str, x: f32, y: f32, c: [u8; 4], s: f32, bold: bool| Op::Text {
        text: t.to_string(),
        x,
        y,
        w: 400.0,
        h: 20.0,
        s,
        wt: if bold { 600.0 } else { 400.0 },
        mono: false,
        c,
        input: false,
        boxx: 0.0,
        boxw: 0.0,
        empty: false,
    };
    let mut ops = vec![
        Op::Rect {
            x: 0.0,
            y: 0.0,
            w: 1600.0,
            h: 900.0,
            c: [0, 0, 0, 128],
            r: 0.0,
        },
        Op::Rect {
            x: x0,
            y: y0,
            w,
            h,
            c: [49, 49, 55, 255],
            r: 5.0,
        },
        Op::Stroke {
            x: x0,
            y: y0,
            w,
            h,
            c: [88, 88, 97, 255],
            r: 5.0,
            t: 1.0,
        },
        Op::Rect {
            x: x0 + 1.0,
            y: y0 + 1.0,
            w: w - 2.0,
            h: 40.0,
            c: [198, 199, 206, 255],
            r: 4.0,
        },
        text(title, x0 + 16.0, y0 + 11.0, [26, 26, 30, 255], 14.0, true),
        Op::Mark {
            x: x0 + 18.0,
            y: y0 + 57.0,
            s: 30.0,
        },
    ];
    // Beside the middle of the mark when there is only one line.
    let first = y0 + 59.0 + if lines.len() < 2 { 4.0 } else { 0.0 };
    for (i, l) in lines.iter().enumerate() {
        ops.push(text(
            l,
            x0 + MARK,
            first + 20.0 * i as f32,
            [222, 222, 226, 255],
            13.0,
            false,
        ));
    }
    let mut right = x0 + w - 16.0;
    for (i, label) in buttons.iter().enumerate() {
        let main = i + 1 == buttons.len();
        let bw = wide(label);
        let bx = right - bw;
        let by = y0 + h - 44.0;
        ops.push(Op::Rect {
            x: bx,
            y: by,
            w: bw,
            h: 28.0,
            c: if main {
                [63, 169, 245, 255]
            } else {
                [59, 59, 66, 255]
            },
            r: 4.0,
        });
        ops.push(Op::Stroke {
            x: bx,
            y: by,
            w: bw,
            h: 28.0,
            c: if main {
                [63, 169, 245, 255]
            } else {
                [88, 88, 97, 255]
            },
            r: 4.0,
            t: 1.0,
        });
        ops.push(Op::Button {
            x: bx,
            y: by,
            w: bw,
            h: 28.0,
            label: label.to_string(),
            primary: main,
            off: false,
        });
        ops.push(text(
            label,
            bx + (bw - long(label, false)) / 2.0,
            by + 5.0,
            if main {
                [255, 255, 255, 255]
            } else {
                [222, 222, 226, 255]
            },
            13.0,
            false,
        ));
        right = bx - 8.0;
    }
    register(
        key,
        Snapshot {
            title: title.to_string(),
            ops,
        },
    )
}

const AUDIO_PAGE: &str = "Edit > Settings > Audio Devices";

/// Puts the devices in the Audio Devices page's first two lists, after "System default".
pub fn set_device_choices(scene: Scene, outputs: &[String], inputs: &[String]) {
    let Some(base) = table(scene)
        .get(AUDIO_PAGE)
        .or_else(|| table(Scene::Multitrack).get(AUDIO_PAGE))
    else {
        return;
    };
    let mut page = base.clone();
    let mut lists = [outputs, inputs].into_iter();
    let mut first_of = ["System default", "System default input"].into_iter();
    for op in &mut page.ops {
        let Op::Arrow { options, sel, .. } = op else {
            continue;
        };
        let (Some(found), Some(first)) = (lists.next(), first_of.next()) else {
            break;
        };
        *options = std::iter::once(first.to_string())
            .chain(found.iter().cloned())
            .collect();
        *sel = 0;
    }
    let map = DYNAMIC.get_or_init(Default::default);
    let mut map = map.lock().expect("dialog registry");
    // A page is leaked to be shared, so one that has not changed is not made again.
    let same = map
        .get(AUDIO_PAGE)
        .is_some_and(|old| format!("{:?}", old.ops) == format!("{:?}", page.ops));
    if !same {
        map.insert(AUDIO_PAGE.to_string(), Box::leak(Box::new(page)));
    }
}

/// The dialog a menu choice (such as `Effects > Amplitude > Normalize...`) opens in a scene.
pub fn dialog_for(scene: Scene, choice: &str) -> Option<&'static Snapshot> {
    if choice.starts_with("ask:") || choice.starts_with("prompt:") {
        return DYNAMIC.get()?.lock().ok()?.get(choice).copied();
    }
    if choice == "preset-picker" {
        return DYNAMIC.get()?.lock().ok()?.get(choice).copied();
    }
    // The Audio Devices page with the machine's devices in its lists, once they are found.
    if choice == AUDIO_PAGE {
        let kept = DYNAMIC
            .get()
            .and_then(|m| m.lock().ok()?.get(choice).copied());
        if kept.is_some() {
            return kept;
        }
    }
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

static PANELS: OnceLock<HashMap<String, Snapshot>> = OnceLock::new();

/// The body of a tab of the left bottom group (Batch Convert, QuickPass) as the web page drew it.
pub fn panel_for(name: &str) -> Option<&'static Snapshot> {
    PANELS
        .get_or_init(|| parse(include_str!("../data/panels-multitrack.json")))
        .get(name)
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

impl Op {
    /// Its left, top and height.
    pub(crate) fn spot(&self) -> (f32, f32, f32) {
        match self {
            Op::Rect { x, y, h, .. }
            | Op::Stroke { x, y, h, .. }
            | Op::Text { x, y, h, .. }
            | Op::Check { x, y, h, .. }
            | Op::Radio { x, y, h, .. }
            | Op::Range { x, y, h, .. }
            | Op::Arrow { x, y, h, .. }
            | Op::Button { x, y, h, .. }
            | Op::Placeholder { x, y, h, .. } => (*x, *y, *h),
            Op::Mark { x, y, s } => (*x, *y, *s),
        }
    }

    pub(crate) fn shift(&mut self, dx: f32, dy: f32) {
        if let Op::Text { boxx, .. } = self {
            *boxx += dx;
        }
        match self {
            Op::Rect { x, y, .. }
            | Op::Stroke { x, y, .. }
            | Op::Text { x, y, .. }
            | Op::Check { x, y, .. }
            | Op::Radio { x, y, .. }
            | Op::Range { x, y, .. }
            | Op::Arrow { x, y, .. }
            | Op::Button { x, y, .. }
            | Op::Mark { x, y, .. }
            | Op::Placeholder { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
        }
    }
}

/// The part of a dialog that scrolls under its title and over its buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    /// The steps in it.
    pub steps: std::ops::Range<usize>,
    /// Where it shows.
    pub at: Rect,
    /// How far it can be scrolled, and how far it is.
    pub most: f32,
    pub now: f32,
}

/// The size every dialog was recorded or made at.
const MADE: (f32, f32) = (1600.0, 900.0);

/// What scrolls in the Settings dialog: the page beside the list of pages. Other dialogs fit.
fn pane_of(d: &Snapshot) -> Option<Pane> {
    let box_ = panel(d)?;
    let foot = d
        .ops
        .iter()
        .rposition(|o| matches!(o, Op::Text { text, .. } if text == "Reset This Page"));
    let cancel = || {
        d.ops
            .iter()
            .rposition(|o| matches!(o, Op::Text { text, .. } if text == "Cancel"))
    };
    let is_settings = d
        .ops
        .iter()
        .any(|o| matches!(o, Op::Text { text, .. } if text == "Search settings"));
    if !is_settings {
        return None;
    }
    // Each button is its box, its edge, itself and its words.
    let end = foot.or_else(cancel)?.checked_sub(3)?;
    // The line down the side of the list of pages, and those under the title and over the buttons.
    let side = d.ops.iter().find_map(|o| match o {
        Op::Rect { x, w, h, .. } if *w <= 1.0 && *h > 300.0 => Some(*x),
        _ => None,
    })?;
    let mut lines = d.ops.iter().filter_map(|o| match o {
        Op::Rect { y, w, h, .. } if *h <= 1.0 && *w > 800.0 => Some(*y),
        _ => None,
    });
    let (top, bottom) = (lines.next()? + 1.0, lines.next()?);
    let start = d.ops.iter().take(end).position(|o| {
        let (x, y, _) = o.spot();
        x > side + 1.0 && y > top
    })?;
    let low = d.ops[start..end]
        .iter()
        .map(|o| o.spot())
        .fold(bottom, |m, (_, y, h)| m.max(y + h));
    let most = if low > bottom {
        low + 14.0 - bottom
    } else {
        0.0
    };
    Some(Pane {
        steps: start..end,
        at: r(side + 1.0, top, box_.max.x - 1.0, bottom),
        most,
        now: 0.0,
    })
}

/// How far down a step goes that is scrolled out of its page.
pub(crate) const AWAY: f32 = 100_000.0;

/// The dialog as it stands in a window `w` by `h`: in the middle, the backdrop over everything, and
/// the page of a long one scrolled by `scroll`. Steps keep their places in the list. What is
/// scrolled out of sight is put where no press can reach it.
pub fn arranged(d: &Snapshot, w: f32, h: f32, scroll: f32) -> (Snapshot, Option<Pane>) {
    let mut out = d.clone();
    let mut pane = pane_of(d);
    let mut dx = ((w - MADE.0) / 2.0).round();
    let mut dy = ((h - MADE.1) / 2.0).round();
    if let Some(b) = panel(d) {
        // In a window smaller than the dialog its top left corner stays in view.
        dx = dx.max(4.0 - b.min.x);
        dy = dy.max(4.0 - b.min.y);
    }
    if let Some(p) = pane.as_mut() {
        p.at = p.at.translate(egui::vec2(dx, dy));
        // A short window cuts the page, not the buttons: they are drawn over it.
        p.now = scroll.clamp(0.0, p.most);
    }
    for (i, op) in out.ops.iter_mut().enumerate() {
        if let Op::Rect {
            x: 0.0,
            y: 0.0,
            w: bw,
            h: bh,
            ..
        } = op
        {
            if *bw >= 1500.0 {
                (*bw, *bh) = (w, h);
                continue;
            }
        }
        op.shift(dx, dy);
        if let Some(p) = pane.as_ref().filter(|p| p.steps.contains(&i)) {
            op.shift(0.0, -p.now);
            let (_, y, high) = op.spot();
            if y + high <= p.at.min.y || y >= p.at.max.y {
                op.shift(0.0, AWAY);
            }
        }
    }
    (out, pane)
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

/// Text typed into the text boxes of an open dialog: op index to text.
pub type Texts = HashMap<usize, String>;

/// The text box under `at`: (op index, the text it holds now).
pub fn text_at(d: &Snapshot, texts: &Texts, at: Pos2) -> Option<(usize, String)> {
    d.ops.iter().enumerate().find_map(|(i, o)| match o {
        Op::Text {
            text,
            input: true,
            boxx,
            boxw,
            y,
            h,
            empty,
            ..
        } if rect_of(*boxx, *y, *boxw, *h).contains(at) => {
            let now = texts.get(&i).cloned().unwrap_or_else(|| {
                if *empty {
                    String::new()
                } else {
                    text.clone()
                }
            });
            Some((i, now))
        }
        _ => None,
    })
}

/// The text boxes, in order, with what each starts as.
pub fn text_boxes(d: &Snapshot) -> Vec<(usize, String)> {
    let boxes = d.ops.iter().enumerate().filter_map(|(i, o)| match o {
        Op::Text {
            text,
            input: true,
            empty,
            ..
        } => Some((i, if *empty { String::new() } else { text.clone() })),
        _ => None,
    });
    boxes.collect()
}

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

/// The dialog as it stands with what was typed: the Session Mixdown dialog's Export button turns
/// on once a folder has been typed in its Location box (as in the web dialog).
pub fn live<'a>(key: &str, d: &'a Snapshot, texts: &Texts) -> std::borrow::Cow<'a, Snapshot> {
    // The box whose text turns the dialog's button on: the Location of a mixdown, the Folder of a
    // package.
    let (box_at, button) = match key {
        "File > Export > Session Mixdown..." => (1, "Export"),
        "File > Publish Package..." => (4, "Make Package"),
        _ => return std::borrow::Cow::Borrowed(d),
    };
    let typed = d
        .ops
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o, Op::Text { input: true, .. }))
        .nth(box_at)
        .and_then(|(i, _)| texts.get(&i))
        .is_some_and(|t| !t.trim().is_empty());
    if !typed {
        return std::borrow::Cow::Borrowed(d);
    }
    let mut d = d.clone();
    for o in &mut d.ops {
        if let Op::Button { label, off, .. } = o {
            if label == button {
                *off = false;
            }
        }
    }
    std::borrow::Cow::Owned(d)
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

/// The option a select shows once the user picked one: the text drawn just before its arrow.
fn chosen_text(d: &Snapshot, fields: &Fields, i: usize) -> Option<String> {
    match d.ops.get(i + 1) {
        Some(Op::Arrow { options, .. }) => {
            let v = *fields.get(&(i + 1))? as usize;
            options.get(v).cloned()
        }
        _ => None,
    }
}

/// The select whose arrow or text box holds `at`: (op index, its box, its options, the shown one).
pub fn select_at(
    d: &Snapshot,
    fields: &Fields,
    at: Pos2,
) -> Option<(usize, Rect, Vec<String>, usize)> {
    d.ops.iter().enumerate().find_map(|(i, o)| match o {
        Op::Arrow {
            x,
            y,
            w,
            h,
            options,
            sel,
        } if !options.is_empty() && rect_of(*x, *y, *w, *h).contains(at) => {
            let cur = fields.get(&i).map_or(*sel, |v| *v as usize);
            Some((i, rect_of(*x, *y, *w, *h), options.clone(), cur))
        }
        _ => None,
    })
}

/// Everything of the dialog that can be pressed or read. `pane` is the page that scrolls.
pub(crate) fn reach(
    d: &Snapshot,
    pane: Option<&Pane>,
    fields: &Fields,
    texts: &Texts,
) -> Vec<crate::reach::Reach> {
    use crate::reach::{beside, Reach, Role};
    let words: Vec<(String, Rect)> = d
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::Text {
                text,
                x,
                y,
                w,
                h,
                input: false,
                ..
            } => Some((text.clone(), rect_of(*x, *y, *w, *h))),
            _ => None,
        })
        .collect();
    let is = |i: usize, on: bool| fields.get(&i).map_or(on, |v| *v > 0.5);
    let mut out = vec![Reach::new(d.title.clone(), Rect::ZERO, Role::Words)];
    for (i, o) in d.ops.iter().enumerate() {
        let one = match o {
            Op::Text {
                text,
                x,
                y,
                w,
                h,
                input: false,
                ..
            } => Reach::new(text.clone(), rect_of(*x, *y, *w, *h), Role::Words),
            Op::Text {
                text,
                y,
                h,
                boxx,
                boxw,
                empty,
                ..
            } => {
                let b = rect_of(*boxx, *y, *boxw, *h);
                let mut one = Reach::new(beside(b, &words, false), b, Role::Field);
                let first = if *empty { "" } else { text };
                one.value = texts.get(&i).cloned().unwrap_or_else(|| first.into());
                one.act = format!("text:{i}");
                one
            }
            Op::Check { x, y, w, h, on } => {
                let b = rect_of(*x, *y, *w, *h);
                Reach::new(beside(b, &words, true), b, Role::Check(is(i, *on)))
            }
            Op::Radio { x, y, w, h, on } => {
                let b = rect_of(*x, *y, *w, *h);
                Reach::new(beside(b, &words, true), b, Role::Radio(is(i, *on)))
            }
            Op::Range { x, y, w, h, v } => {
                let b = rect_of(*x, *y, *w, *h);
                let share = fields.get(&i).copied().unwrap_or(*v);
                Reach::new(beside(b, &words, false), b, Role::Slide(share))
            }
            Op::Arrow {
                x,
                y,
                w,
                h,
                options,
                sel,
            } if !options.is_empty() => {
                let b = rect_of(*x, *y, *w, *h);
                let n = fields.get(&i).map_or(*sel, |v| *v as usize);
                let mut one = Reach::new(beside(b, &words, false), b, Role::Pick);
                one.value = options.get(n).cloned().unwrap_or_default();
                one
            }
            Op::Button {
                x,
                y,
                w,
                h,
                label,
                off,
                ..
            } => {
                let name = if label == "\u{d7}" { "Close" } else { label };
                let mut one = Reach::new(name, rect_of(*x, *y, *w, *h), Role::Button);
                one.on = !off;
                one
            }
            _ => continue,
        };
        let mut one = one;
        if one.name.trim().is_empty() {
            one.name.clone_from(&one.value);
        }
        if let Some(p) = pane.filter(|p| p.steps.contains(&i)) {
            one.seen = p.at.expand(1.0).contains_rect(one.rect);
        }
        out.push(one);
    }
    crate::reach::tidy(out)
}

/// Row height of an open select list.
pub const OPTION_H: f32 = 22.0;

/// The list of an open select drawn below its box (or above when there is no room below).
pub fn list_rect(boxr: Rect, count: usize, window_h: f32) -> Rect {
    let h = (count as f32 * OPTION_H + 4.0).min(window_h - 8.0);
    if boxr.max.y + h <= window_h {
        r(boxr.min.x, boxr.max.y, boxr.max.x, boxr.max.y + h)
    } else {
        r(boxr.min.x, boxr.min.y - h, boxr.max.x, boxr.min.y)
    }
}

/// Draws an open select's list.
pub(crate) fn draw_list(p: &P, boxr: Rect, options: &[String], cur: usize, window_h: f32) {
    let l = list_rect(boxr, options.len(), window_h);
    p.p.rect_filled(l, 3.0, SURFACE_0);
    p.p.rect_stroke(
        l,
        3.0,
        Stroke::new(1.0, BORDER_STRONG),
        egui::StrokeKind::Inside,
    );
    for (n, o) in options.iter().enumerate() {
        let row = r(
            l.min.x + 2.0,
            l.min.y + 2.0 + n as f32 * OPTION_H,
            l.max.x - 2.0,
            l.min.y + 2.0 + (n + 1) as f32 * OPTION_H,
        );
        if n == cur {
            p.p.rect_filled(row, 2.0, Color32::from_rgb(0x2a, 0x3a, 0x50));
        }
        p.text_family(row.min.x + 6.0, row.center().y - 0.5, o, 12.0, TEXT, false);
    }
}

/// The option row under `at` in an open select's list.
pub fn list_pick(boxr: Rect, count: usize, window_h: f32, at: Pos2) -> Option<usize> {
    let l = list_rect(boxr, count, window_h);
    if !l.contains(at) {
        return None;
    }
    let n = ((at.y - l.min.y - 2.0) / OPTION_H).floor();
    (n >= 0.0 && (n as usize) < count).then_some(n as usize)
}

/// Runs of white space that hold a line break become one space.
pub fn squeeze(text: &str) -> String {
    if !text.contains('\n') {
        return text.to_string();
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(feature = "window")]
fn is_about(d: &Snapshot) -> bool {
    d.ops
        .iter()
        .any(|o| matches!(o, Op::Text { text, .. } if text == "About Altered Audio Editor"))
}

/// Draws the app's logo, or a plain box where pictures cannot be shown.
pub(crate) fn draw_logo(p: &P, at: Rect) {
    #[cfg(feature = "window")]
    if logo(p, at) {
        return;
    }
    p.p.rect_filled(at, 4.0, crate::theme::SURFACE_1);
}

/// Draws the app's logo in `at`. False when the picture cannot be read.
#[cfg(feature = "window")]
fn logo(p: &P, at: Rect) -> bool {
    let ctx = p.p.ctx();
    let id = egui::Id::unique("about-logo");
    let texture = ctx
        .data(|d| d.get_temp::<egui::TextureHandle>(id))
        .or_else(|| {
            let png = include_bytes!("../assets/logo-dark.png");
            let i = eframe::icon_data::from_png_bytes(png).ok()?;
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [i.width as usize, i.height as usize],
                &i.rgba,
            );
            let t = ctx.load_texture("about-logo", image, egui::TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(id, t.clone()));
            Some(t)
        });
    let Some(t) = texture else {
        return false;
    };
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.p.image(t.id(), at, uv, Color32::WHITE);
    true
}

/// Draws the dialog over the window. What is in `pane` is cut off at its edge.
pub(crate) fn draw(
    whole: &P,
    d: &Snapshot,
    pane: Option<&Pane>,
    fields: &Fields,
    texts: &Texts,
    focus: Option<usize>,
) {
    let d = &*crate::dialog_lang::in_language(d);
    let cut = pane.map(|b| whole.p.with_clip_rect(whole.p.clip_rect().intersect(b.at)));
    let inside = cut.as_ref().map(|c| P { p: c });
    for (i, op) in d.ops.iter().enumerate() {
        let p = match (&inside, pane) {
            (Some(q), Some(b)) if b.steps.contains(&i) => q,
            _ => whole,
        };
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
                input,
                empty,
                ..
            } => {
                let typed = texts.get(&i);
                let text = &typed
                    .cloned()
                    .or_else(|| chosen_text(d, fields, i))
                    .unwrap_or_else(|| text.clone());
                // Text read from the web page keeps the line breaks of its source, which the
                // page itself shows as one space.
                let text = &if *input {
                    text.clone()
                } else if text == "Version 0.75.12" {
                    concat!("Version ", env!("AAE_VERSION")).to_string()
                } else {
                    squeeze(text)
                };
                let c = &if *input && typed.is_some_and(|t| !t.is_empty()) && *empty {
                    [c[0], c[1], c[2], 255]
                } else {
                    *c
                };
                if let (true, Op::Text { boxx, boxw, .. }) = (focus == Some(i), op) {
                    let b = rect_of(*boxx, *y, *boxw, *h);
                    let font = if *mono {
                        egui::FontId::monospace(*s)
                    } else {
                        egui::FontId::proportional(*s)
                    };
                    crate::typing::line(p, b, *x, b.center().y, text, font, TEXT);
                    continue;
                }
                let cy = y + h / 2.0;
                // A box several lines tall (a description) shows its text from the top.
                if *input && *h > 50.0 {
                    let top = y + 6.0;
                    if *mono {
                        p.p.text(
                            pos2(*x, top),
                            egui::Align2::LEFT_TOP,
                            text,
                            egui::FontId::new(*s, egui::FontFamily::Monospace),
                            colour(*c),
                        );
                    } else {
                        p.p.text(
                            pos2(*x, top),
                            egui::Align2::LEFT_TOP,
                            text,
                            egui::FontId::proportional(*s),
                            colour(*c),
                        );
                    }
                } else if *mono {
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
            Op::Arrow { x, y, w, h, .. } => {
                p.chevron(x + w - 11.0, y + h / 2.0, TEXT);
            }
            Op::Mark { x, y, s } => warning(p, *x, *y, *s),
            Op::Placeholder { x, y, w, h } => {
                // The About dialog's one wide picture is the logo.
                #[cfg(feature = "window")]
                if *w > 300.0 && is_about(d) && logo(p, rect_of(*x, *y, *w, *h)) {
                    continue;
                }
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
    if let Some(b) = pane.filter(|b| b.most > 0.0) {
        let high = b.at.height();
        let long = (high * high / (high + b.most)).max(24.0);
        let y = b.at.min.y + (high - long) * b.now / b.most;
        let bar = r(b.at.max.x - 9.0, y, b.at.max.x - 3.0, y + long);
        whole.p.rect_filled(bar, 3.0, BORDER_STRONG);
    }
}
