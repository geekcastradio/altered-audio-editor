// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A small way to build the side panels: a panel is described once, top to bottom, and the same
//! description is what is drawn and what a press is looked up in, so the two cannot differ.
//! Sizes and colours are those of the web page's panels.

use crate::shell::{r, P};
use crate::theme::*;
use egui::{pos2, Align2, Color32, FontFamily, FontId, Pos2, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Plain,
    Strong,
    Number,
}

#[derive(Clone, Debug)]
enum Kind {
    Text {
        text: String,
        size: f32,
        colour: Color32,
        face: Face,
        right: bool,
        /// Broken into lines at the box's width.
        wrap: bool,
    },
    Button {
        label: String,
        on: bool,
        /// The dialog's main button, in the accent colour.
        main: bool,
    },
    Pick(String),
    /// A number that can be typed.
    Field(String, bool),
    /// A number in the middle of a darker box.
    Number(String),
    /// Several lines that can be typed.
    Area(String, bool),
    /// A tick box and its words.
    Tick(bool, String),
    /// One of a few answers and its words.
    Radio(bool, String),
    /// One of a row of choices; the chosen one is lit.
    Choice(String, bool),
    /// A line with a handle at a share of it.
    Slide(f32),
    /// The same without the accent.
    Thin(f32),
    /// Faint words in the middle of the box.
    Centre(String, f32),
    Fill(Color32),
    Line,
    /// A share of the box filled in.
    Bar(f32),
    /// A box's edge, with the corners rounded.
    Edge(Color32),
    /// Points joined by a line.
    Curve(Vec<Pos2>, Color32),
    /// A shortcut's keys.
    Key(String),
    /// A picture of the guide, by name.
    Art(String),
    Logo,
    /// One of the interface's icons, by name.
    Icon(&'static str, Color32),
    /// A picture file.
    Picture(std::path::PathBuf),
    /// An audio file's waveform.
    Wave(std::path::PathBuf, Color32),
    Round(f32, Color32),
    Ring(f32, Color32),
    Mark(&'static str, f32, Color32),
    /// A smaller button.
    Small {
        label: String,
        on: bool,
    },
    /// A place to press with nothing drawn.
    Press,
}

#[derive(Clone, Debug)]
struct Item {
    rect: Rect,
    kind: Kind,
    /// What a press on it asks for.
    act: Option<String>,
    /// The pane it is in: nothing of it shows or is pressed outside.
    within: Option<Rect>,
}

/// A panel being described. `y` is where the next thing goes.
pub struct Form {
    pub body: Rect,
    pub y: f32,
    items: Vec<Item>,
    /// How far it is scrolled.
    pub(crate) scroll: f32,
    /// The field being typed in (by what it asks for) and its text so far.
    typing: Option<(String, String)>,
    /// A dialog's body: bigger type and controls than a side panel has.
    dialog: bool,
    within: Option<Rect>,
    pub panes: Vec<Pane>,
    /// The fields that show a box only while they are typed in.
    pub bare: Vec<String>,
    /// The words beside a tick are as bright as the rest, as in a dialog.
    pub bright: bool,
}

/// The text's height in a line, and how wide a character is on average, for breaking lines the
/// same way whether or not anything is drawn.
const LINE: f32 = 17.0;

/// How wide each letter from space to `~` is, in thousandths of the type size, in the interface
/// font: lines are broken at the same words whether or not anything is drawn.
const PLAIN_WIDTHS: [u16; 95] = [
    200, 289, 426, 497, 497, 824, 609, 249, 303, 303, 418, 497, 249, 311, 249, 350, 497, 497, 497,
    497, 497, 497, 497, 497, 497, 497, 249, 249, 497, 497, 497, 425, 847, 544, 588, 571, 615, 527,
    494, 617, 652, 263, 480, 579, 486, 727, 647, 664, 566, 664, 569, 534, 536, 645, 515, 786, 513,
    476, 539, 303, 350, 303, 497, 500, 542, 504, 553, 456, 555, 496, 292, 504, 544, 246, 247, 495,
    255, 829, 547, 542, 555, 555, 347, 419, 338, 544, 467, 719, 446, 467, 425, 303, 241, 303, 497,
];
const STRONG_WIDTHS: [u16; 95] = [
    200, 315, 482, 513, 513, 841, 639, 275, 324, 324, 438, 513, 275, 322, 275, 344, 513, 513, 513,
    513, 513, 513, 513, 513, 513, 513, 275, 275, 513, 513, 513, 444, 875, 558, 597, 576, 625, 538,
    510, 628, 663, 282, 494, 597, 502, 745, 657, 674, 582, 674, 592, 545, 546, 655, 536, 800, 541,
    501, 540, 324, 344, 324, 513, 500, 549, 516, 563, 462, 564, 507, 317, 520, 558, 262, 263, 522,
    271, 843, 560, 549, 564, 564, 373, 431, 361, 556, 495, 748, 481, 495, 443, 324, 255, 324, 513,
];

/// How wide `text` is at `size`, semibold or not.
pub(crate) fn measure(text: &str, size: f32, strong: bool) -> f32 {
    let text = &*crate::lang::tr(text);
    let table = if strong {
        &STRONG_WIDTHS
    } else {
        &PLAIN_WIDTHS
    };
    let wide = |c: char| match (c as usize).checked_sub(32) {
        Some(n) if n < 95 => f32::from(table[n]),
        _ => 550.0,
    };
    text.chars().map(wide).sum::<f32>() * size / 1000.0
}

/// `text` broken between words into lines no wider than `width`.
pub(crate) fn wrap(text: &str, size: f32, strong: bool, width: f32) -> Vec<String> {
    let text = &*crate::lang::tr(text);
    let mut out = vec![String::new()];
    for word in text.split([' ', '\n']).filter(|w| !w.is_empty()) {
        let last = out.last_mut().expect("a line");
        let with = format!("{last} {word}");
        if last.is_empty() {
            last.push_str(word);
        } else if measure(&with, size, strong) > width {
            out.push(word.to_string());
        } else {
            *last = with;
        }
    }
    out
}

pub(crate) fn lines(text: &str, width: f32) -> Vec<String> {
    wrap(text, FONT_SIZE_SMALL, false, width)
}

/// The text, ending in three dots when it is longer than `width`.
pub(crate) fn short(text: &str, size: f32, strong: bool, width: f32) -> String {
    let text = &*crate::lang::tr(text);
    let mut shown = text.to_string();
    if measure(text, size, strong) > width {
        while !shown.is_empty() && measure(&shown, size, strong) > width - 9.0 {
            shown.pop();
        }
        shown.push('…');
    }
    shown
}

/// Part of a paragraph in one face.
#[derive(Clone, Debug)]
pub struct Run {
    pub text: String,
    pub strong: bool,
    /// Something to type or a file's name: on a darker ground.
    pub code: bool,
}

/// A box in a dialog that scrolls by itself, and how far it can.
#[derive(Clone, Debug)]
pub struct Pane {
    pub id: String,
    pub rect: Rect,
    pub most: f32,
}

impl Form {
    /// A panel in the group box `rect`: its body starts under the tabs, 8 pixels in.
    pub fn new(rect: Rect, scroll: f32, typing: Option<(String, String)>) -> Self {
        let body = r(
            rect.min.x + 8.0,
            rect.min.y + 24.0,
            rect.max.x - 8.0,
            rect.max.y,
        );
        Self {
            body,
            y: body.min.y + 8.0 - scroll,
            items: Vec::new(),
            scroll,
            typing,
            dialog: false,
            within: None,
            panes: Vec::new(),
            bare: Vec::new(),
            bright: false,
        }
    }

    /// The body of a dialog, exactly the box `body`.
    pub fn dialog(body: Rect, scroll: f32, typing: Option<(String, String)>) -> Self {
        Self {
            body,
            y: body.min.y - scroll,
            items: Vec::new(),
            scroll,
            typing,
            dialog: true,
            within: None,
            panes: Vec::new(),
            bare: Vec::new(),
            bright: false,
        }
    }

    /// A dialog's paragraph, 10 pixels over what follows.
    pub fn para(&mut self, text: &str, colour: Color32) {
        for l in wrap(text, FONT_SIZE, false, self.width()) {
            let b = self.at(0.0, self.width(), 18.0);
            self.text(b, &l, FONT_SIZE, colour, Face::Plain);
            self.y += 18.0;
        }
        self.y += 10.0;
    }

    /// A dialog's fine print.
    pub fn fine(&mut self, text: &str) {
        for l in wrap(text, FONT_SIZE_SMALL, false, self.width()) {
            let b = self.at(0.0, self.width(), 17.0);
            self.text(b, &l, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            self.y += 17.0;
        }
        self.y += 10.0;
    }

    /// Small print of a dialog that is as dark as its labels.
    /// One line, ending in three dots when it is longer than its box.
    pub fn line(&mut self, b: Rect, text: &str, size: f32, colour: Color32) {
        self.text(
            b,
            &short(text, size, false, b.width()),
            size,
            colour,
            Face::Plain,
        );
    }

    pub fn small(&mut self, text: &str) {
        for l in wrap(text, FONT_SIZE_SMALL, false, self.width()) {
            let b = self.at(0.0, self.width(), 17.0);
            self.text(b, &l, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            self.y += 17.0;
        }
        self.y += 10.0;
    }

    /// One of a few answers, with its words; the chosen one has a dot.
    pub fn radio(&mut self, b: Rect, on: bool, label: &str, act: &str) {
        self.push(b, Kind::Radio(on, label.to_string()), Some(act));
    }

    /// A box that scrolls by itself, by `scroll`. What `fill` describes starts `pad` inside it.
    pub fn pane(&mut self, id: &str, rect: Rect, pad: f32, scroll: f32, fill: impl Fn(&mut Form)) {
        let (body, y, within) = (self.body, self.y, self.within);
        self.body = r(rect.min.x + pad, body.min.y, rect.max.x - pad, body.max.y);
        self.within = Some(rect);
        self.y = rect.min.y + pad;
        // How long it is does not depend on how far it is scrolled, so it is described once and
        // moved up by no more than there is.
        let (first, marks) = (self.items.len(), (self.panes.len(), self.bare.len()));
        fill(self);
        let mut most = (self.y + pad - rect.max.y).max(0.0);
        // The scroll bar takes its room from what scrolls, so it covers nothing.
        let room = crate::scroll_bars::ROOM - pad;
        if most > 0.0 && room > 0.0 {
            self.items.truncate(first);
            self.panes.truncate(marks.0);
            self.bare.truncate(marks.1);
            self.body.max.x -= room;
            self.y = rect.min.y + pad;
            fill(self);
            most = (self.y + pad - rect.max.y).max(0.0);
        }
        let by = egui::vec2(0.0, -scroll.min(most));
        for i in &mut self.items[first..] {
            i.rect = i.rect.translate(by);
            if let Kind::Curve(points, _) = &mut i.kind {
                points.iter_mut().for_each(|p| *p += by);
            }
        }
        self.panes.push(Pane {
            id: id.to_string(),
            rect,
            most,
        });
        (self.body, self.y, self.within) = (body, y, within);
    }

    /// Runs of text in more than one face, broken at the width: `x` in from the left, each line
    /// `high`.
    pub fn flow(&mut self, runs: &[Run], x: f32, high: f32) {
        let wide = self.width() - x;
        let mut at = 0.0;
        for run in runs {
            let mut piece = String::new();
            let mut from = at;
            // Pieces keep their spaces, so a run that starts or ends with one is set apart by it.
            for word in run.text.split_inclusive(' ') {
                let bare = measure(word.trim_end(), FONT_SIZE, run.strong);
                if at > 0.0 && at + bare > wide {
                    self.run(&piece, x + from, high, run);
                    piece.clear();
                    self.y += high;
                    (at, from) = (0.0, 0.0);
                    if word.trim().is_empty() {
                        continue;
                    }
                }
                piece.push_str(word);
                at += measure(word, FONT_SIZE, run.strong);
            }
            self.run(&piece, x + from, high, run);
        }
        self.y += high;
    }

    fn run(&mut self, text: &str, x: f32, high: f32, run: &Run) {
        if text.is_empty() {
            return;
        }
        let w = measure(text, FONT_SIZE, run.strong);
        if run.code {
            let b = self.at(x - 2.0, w + 4.0, high);
            self.fill(b.shrink2(egui::vec2(0.0, 1.5)), SURFACE_0);
        }
        let b = self.at(x, w + 2.0, high);
        let face = if run.strong {
            Face::Strong
        } else {
            Face::Plain
        };
        self.text(b, text, FONT_SIZE, TEXT, face);
    }

    /// A shortcut in its box. Gives how wide it is.
    pub fn key(&mut self, x: f32, high: f32, text: &str) -> f32 {
        let w = text.chars().count() as f32 * 7.2 + 14.0;
        let b = self
            .at(x, w, high)
            .shrink2(egui::vec2(0.0, (high - 18.0) / 2.0));
        self.push(b, Kind::Key(text.to_string()), None);
        w
    }

    /// One of the guide's pictures, as wide as the box.
    /// An icon in the middle of a box that takes a press (none when `act` is empty).
    pub fn icon(&mut self, b: Rect, name: &'static str, colour: Color32, act: &str) {
        let act = Some(act).filter(|a| !a.is_empty());
        self.push(b, Kind::Icon(name, colour), act);
    }

    pub fn picture(&mut self, b: Rect, path: std::path::PathBuf) {
        self.push(b, Kind::Picture(path), None);
    }

    pub fn wave(&mut self, b: Rect, path: std::path::PathBuf, colour: Color32) {
        self.push(b, Kind::Wave(path, colour), None);
    }

    /// A box with round corners.
    pub fn round(&mut self, b: Rect, corner: f32, colour: Color32) {
        self.push(b, Kind::Round(corner, colour), None);
    }

    /// The outline of a box with round corners.
    pub fn ring(&mut self, b: Rect, corner: f32, colour: Color32) {
        self.push(b, Kind::Ring(corner, colour), None);
    }

    /// A smaller icon than the panels' tools have.
    pub fn mark(&mut self, b: Rect, name: &'static str, size: f32, colour: Color32, act: &str) {
        self.push(b, Kind::Mark(name, size, colour), Some(act));
    }

    /// A round mark, `wide` across.
    pub fn dot(&mut self, at: egui::Pos2, wide: f32, colour: Color32) {
        let b = Rect::from_center_size(at, egui::vec2(wide, wide));
        self.round(b, wide / 2.0, colour);
    }

    pub fn art(&mut self, b: Rect, name: &str) {
        self.push(b, Kind::Art(name.to_string()), None);
    }

    /// A button of the smaller kind, in a dialog's table.
    pub fn small_button(&mut self, b: Rect, label: &str, on: bool, act: &str) {
        let label = label.to_string();
        self.push(b, Kind::Small { label, on }, on.then_some(act));
    }

    /// A field that shows `hint` faintly while it is empty.
    pub fn search(&mut self, b: Rect, value: &str, hint: &str, act: &str) {
        self.field(b, value, act);
        if self.field_text(act).is_empty() {
            let b = r(b.min.x + 9.0, b.min.y, b.max.x - 6.0, b.max.y);
            let hint = match measure(hint, FONT_SIZE, false) <= b.width() {
                true => hint.to_string(),
                false => short("Search", FONT_SIZE, false, b.width()),
            };
            self.text(b, &hint, FONT_SIZE, TEXT.gamma_multiply(0.47), Face::Plain);
        }
    }

    /// A dialog's line: its name, and the box for what goes beside it.
    pub fn row(&mut self, name: &str, name_w: f32) -> Rect {
        let b = self.at(0.0, name_w, 26.0);
        self.text(b, name, FONT_SIZE, TEXT_DIM, Face::Plain);
        let x = name_w + 8.0;
        let b = self.at(x, self.width() - x, 26.0);
        self.y += 36.0;
        b
    }

    /// A field with its name over it: the field's box. The line stays, so that others can go beside
    /// it; `gap(58.0)` goes past them.
    pub fn stack(&mut self, name: &str, x: f32, w: f32) -> Rect {
        let b = self.at(x, w, LINE);
        self.text(b, name, FONT_SIZE, TEXT_DIM, Face::Plain);
        self.at(x, w, 26.0).translate(egui::vec2(0.0, 22.0))
    }

    pub fn edge(&mut self, b: Rect, colour: Color32) {
        self.push(b, Kind::Edge(colour), None);
    }

    pub fn curve(&mut self, within: Rect, points: Vec<Pos2>, colour: Color32) {
        self.push(within, Kind::Curve(points, colour), None);
    }

    /// A dialog's main button.
    pub fn main_button(&mut self, b: Rect, label: &str, on: bool, act: &str) {
        self.push(
            b,
            Kind::Button {
                label: label.to_string(),
                on,
                main: true,
            },
            on.then_some(act),
        );
    }

    /// Every button that can be pressed and what it asks for, for the tests.
    pub fn buttons(&self) -> Vec<(String, String, Rect)> {
        self.items
            .iter()
            .filter_map(|i| match (&i.kind, &i.act) {
                (Kind::Button { label, .. } | Kind::Small { label, .. }, Some(a)) => {
                    Some((label.clone(), a.clone(), i.rect))
                }
                _ => None,
            })
            .collect()
    }

    /// Where what asks for `act` is, for the tests.
    pub fn hits_of(&self, act: &str) -> Option<Rect> {
        let asks = |i: &&Item| i.act.as_deref() == Some(act);
        self.items.iter().find(asks).map(|i| i.rect)
    }

    /// Everything that can be pressed or read, for the keyboard and a screen reader. `inside` is the
    /// part that shows, and `of` names what has only a picture.
    pub(crate) fn reach(
        &self,
        inside: Rect,
        of: &dyn Fn(&str) -> Option<String>,
    ) -> Vec<crate::reach::Reach> {
        use crate::reach::{beside, Reach, Role};
        let words: Vec<(String, Rect)> = self
            .items
            .iter()
            .filter_map(|i| match &i.kind {
                Kind::Text { text, .. } | Kind::Centre(text, _) => Some((text.clone(), i.rect)),
                _ => None,
            })
            .collect();
        let mut out = Vec::new();
        for i in &self.items {
            let act = i.act.clone().filter(|a| a != "none");
            let near = |right: bool| {
                let name = beside(i.rect, &words, right);
                match name.is_empty() {
                    true => act.as_deref().and_then(of).unwrap_or_default(),
                    false => name,
                }
            };
            let (name, value, role) = match &i.kind {
                Kind::Text { text, .. } | Kind::Centre(text, _) => {
                    (text.clone(), String::new(), Role::Words)
                }
                Kind::Button { label, .. } | Kind::Small { label, .. } => {
                    (label.clone(), String::new(), Role::Button)
                }
                Kind::Tick(on, label) if label.is_empty() => {
                    (near(true), String::new(), Role::Check(*on))
                }
                Kind::Tick(on, label) => (label.clone(), String::new(), Role::Check(*on)),
                Kind::Radio(on, label) | Kind::Choice(label, on) => {
                    (label.clone(), String::new(), Role::Radio(*on))
                }
                Kind::Pick(shown) => (near(false), shown.clone(), Role::Pick),
                Kind::Field(text, _) | Kind::Area(text, _) | Kind::Number(text) => {
                    (near(false), text.clone(), Role::Field)
                }
                Kind::Slide(share) | Kind::Thin(share) => {
                    (near(false), String::new(), Role::Slide(*share))
                }
                Kind::Press | Kind::Icon(..) | Kind::Mark(..) => {
                    let Some(a) = &act else { continue };
                    // The small squares of a color picker: the color can be typed beside them.
                    if i.rect.area() < 100.0 {
                        continue;
                    }
                    let on_it = words.iter().filter(|t| i.rect.contains(t.1.center()));
                    let on_it: Vec<&str> = on_it.map(|t| t.0.as_str()).collect();
                    let name = match (of(a), on_it.is_empty()) {
                        (Some(n), true) => n,
                        (_, false) => on_it.join(" "),
                        _ => match &i.kind {
                            Kind::Icon(name, _) | Kind::Mark(name, ..) => name.replace('-', " "),
                            _ => continue,
                        },
                    };
                    (name, String::new(), Role::Button)
                }
                _ => continue,
            };
            let name = match name.trim().is_empty() {
                true => crate::reach::plain(act.as_deref().unwrap_or_default(), &value),
                false => name,
            };
            let mut one = Reach::new(name, i.rect, role);
            one.value = value;
            one.on = act.is_some() || role == Role::Words;
            let part = i.within.map_or(inside, |b| b.intersect(inside));
            one.seen = part.expand(1.0).contains_rect(i.rect);
            one.act = act.unwrap_or_default();
            out.push(one);
        }
        out
    }

    /// The words shown, each with where it is.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn placed_words(&self) -> Vec<(String, Rect)> {
        let word = |i: &Item| match &i.kind {
            Kind::Text { text, .. }
            | Kind::Centre(text, _)
            | Kind::Button { label: text, .. }
            | Kind::Pick(text)
            | Kind::Tick(_, text)
            | Kind::Radio(_, text)
            | Kind::Choice(text, _) => Some((text.clone(), i.rect)),
            _ => None,
        };
        self.items.iter().filter_map(word).collect()
    }

    /// The words shown, for the tests.
    pub fn words(&self) -> Vec<String> {
        self.items
            .iter()
            .filter_map(|i| match &i.kind {
                Kind::Text { text, .. }
                | Kind::Centre(text, _)
                | Kind::Pick(text)
                | Kind::Key(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn width(&self) -> f32 {
        self.body.width()
    }

    /// A panel's line of buttons, as the web panels have it: 4 pixels under the tabs, 6 from the
    /// sides, with a line under it. Its buttons go in what this gives; the rest follows under it.
    pub fn toolbar(&mut self) -> Rect {
        let top = self.y - 4.0;
        let (a, b) = (self.body.min.x - 8.0, self.body.max.x + 8.0);
        self.fill(r(a, top + 24.0, b, top + 25.0), BORDER);
        self.y = top + 25.0;
        r(a + 6.0, top, b - 6.0, top + 20.0)
    }

    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }

    fn push(&mut self, rect: Rect, kind: Kind, act: Option<&str>) {
        self.items.push(Item {
            rect,
            kind,
            act: act.map(str::to_string),
            within: self.within,
        });
    }

    /// A box from the body's left edge, on the current line.
    pub fn at(&self, x: f32, w: f32, h: f32) -> Rect {
        let l = self.body.min.x + x;
        r(l, self.y, l + w, self.y + h)
    }

    /// Small text that breaks across lines, in the faint colour notes have.
    pub fn note(&mut self, text: &str) {
        let n = lines(text, self.width()).len() as f32;
        let b = self.at(0.0, self.width(), n * LINE);
        self.push(
            b,
            Kind::Text {
                text: text.to_string(),
                size: FONT_SIZE_SMALL,
                colour: TEXT_FAINT,
                face: Face::Plain,
                right: false,
                wrap: true,
            },
            None,
        );
        self.y += n * LINE;
    }

    /// What an empty panel says, in the middle of it.
    pub fn empty(&mut self, text: &str) {
        self.empty_of(text, FONT_SIZE, 18.0);
    }

    /// The same in small print.
    pub fn empty_small(&mut self, text: &str) {
        self.empty_of(text, FONT_SIZE_SMALL, LINE);
    }

    fn empty_of(&mut self, text: &str, size: f32, line: f32) {
        let pad = 8.0;
        let all = wrap(text, size, false, (self.width() - 2.0 * pad).max(40.0));
        self.y += pad;
        for l in &all {
            let b = self.at(pad, self.width() - 2.0 * pad, line);
            self.push(b, Kind::Centre(l.clone(), size), None);
            self.y += line;
        }
        self.y += pad;
    }

    pub fn text(&mut self, b: Rect, text: &str, size: f32, colour: Color32, face: Face) {
        self.put(b, text, size, colour, face, false);
    }

    pub fn text_right(&mut self, b: Rect, text: &str, size: f32, colour: Color32, face: Face) {
        self.put(b, text, size, colour, face, true);
    }

    fn put(&mut self, b: Rect, text: &str, size: f32, colour: Color32, face: Face, right: bool) {
        self.push(
            b,
            Kind::Text {
                text: text.to_string(),
                size,
                colour,
                face,
                right,
                wrap: false,
            },
            None,
        );
    }

    /// A button at `b`; greyed and dead when not `on`.
    pub fn button(&mut self, b: Rect, label: &str, on: bool, act: &str) {
        self.push(
            b,
            Kind::Button {
                label: label.to_string(),
                on,
                main: false,
            },
            on.then_some(act),
        );
    }

    /// The list box a press steps through or opens.
    pub fn pick(&mut self, b: Rect, shown: &str, on: bool, act: &str) {
        self.push(b, Kind::Pick(shown.to_string()), on.then_some(act));
    }

    pub fn field(&mut self, b: Rect, value: &str, act: &str) {
        let live = self.typing.as_ref().filter(|t| t.0 == act);
        let shown = live.map_or(value, |t| t.1.as_str()).to_string();
        let live = live.is_some();
        self.push(b, Kind::Field(shown, live), Some(act));
    }

    /// A number that can be dragged or typed: in the middle of a darker box, in the accent.
    pub fn number(&mut self, b: Rect, value: &str, act: &str) {
        if self.typing.as_ref().is_some_and(|t| t.0 == act) {
            return self.field(b, value, act);
        }
        self.push(b, Kind::Number(value.to_string()), Some(act));
    }

    /// A field of several lines; Enter starts a new one.
    pub fn area(&mut self, b: Rect, value: &str, act: &str) {
        let live = self.typing.as_ref().filter(|t| t.0 == act);
        let shown = live.map_or(value, |t| t.1.as_str()).to_string();
        let live = live.is_some();
        self.push(b, Kind::Area(shown, live), Some(act));
    }

    /// A group of rows with its name over it and a line around it.
    pub fn section(&mut self, name: &str, fill: impl FnOnce(&mut Form)) {
        let (body, top) = (self.body, self.y);
        self.body = r(body.min.x + 11.0, body.min.y, body.max.x - 11.0, body.max.y);
        self.y += 11.0;
        let b = self.at(0.0, self.width(), 15.0);
        self.text(b, name, FONT_SIZE_SMALL, TEXT_FAINT, Face::Strong);
        self.y += 23.0;
        fill(self);
        self.y += 1.0;
        self.body = body;
        self.edge(r(body.min.x, top, body.max.x, self.y), BORDER);
        self.y += 10.0;
    }

    /// What a dialog says about its work: a box with a line in the accent colour at its left.
    pub fn advice(&mut self, text: &str) {
        let lines = wrap(text, FONT_SIZE_SMALL, false, self.width() - 18.0);
        let b = self.at(0.0, self.width(), lines.len() as f32 * 17.0 + 12.0);
        self.fill(b, SURFACE_1);
        self.fill(r(b.min.x, b.min.y, b.min.x + 2.0, b.max.y), ACCENT);
        self.y += 6.0;
        for l in lines {
            let b = self.at(10.0, self.width() - 18.0, 17.0);
            self.text(b, &l, FONT_SIZE_SMALL, TEXT, Face::Plain);
            self.y += 17.0;
        }
        self.y += 16.0;
    }

    /// The question of a box that asks one thing, over its field.
    pub fn ask(&mut self, question: &str, value: &str, act: &str) {
        for l in wrap(question, FONT_SIZE, false, self.width()) {
            let b = self.at(0.0, self.width(), 18.0);
            self.text(b, &l, FONT_SIZE, TEXT_DIM, Face::Plain);
            self.y += 18.0;
        }
        self.y += 4.0;
        let b = self.at(0.0, self.width(), 26.0);
        self.field(b, value, act);
        self.y += 36.0;
    }

    /// A few answers that belong together, with a line around them that leaves room for `name`.
    pub fn boxed(&mut self, name: &str, fill: impl FnOnce(&mut Form)) {
        let body = self.body;
        let wide = match name.is_empty() {
            true => 0.0,
            false => crate::form::measure(name, FONT_SIZE, false) + 8.0,
        };
        let top = match name.is_empty() {
            true => self.y,
            false => {
                let b = self.at(12.0, wide, 18.0);
                self.text(b, name, FONT_SIZE, TEXT_DIM, Face::Plain);
                self.y += 9.0;
                self.y
            }
        };
        self.y += if name.is_empty() { 7.0 } else { 15.0 };
        self.body = r(body.min.x + 9.0, body.min.y, body.max.x - 9.0, body.max.y);
        fill(self);
        self.body = body;
        self.y += 3.0;
        let (left, right, low) = (body.min.x, body.max.x, self.y);
        for e in [
            r(
                left,
                top,
                left + if wide > 0.0 { 8.0 } else { 0.0 },
                top + 1.0,
            ),
            r(
                left + if wide > 0.0 { 8.0 + wide } else { 0.0 },
                top,
                right,
                top + 1.0,
            ),
            r(left, low - 1.0, right, low),
            r(left, top, left + 1.0, low),
            r(right - 1.0, top, right, low),
        ] {
            self.fill(e, BORDER);
        }
        self.y += 10.0;
    }

    /// One answer of a box, on a line of its own.
    pub fn answer(&mut self, on: bool, label: &str, act: &str) {
        let b = self.at(0.0, self.width(), 18.0);
        self.radio(b, on, label, act);
        self.y += 22.0;
    }

    /// An answer that cannot be picked now.
    pub fn no_answer(&mut self, label: &str) {
        let b = self.at(0.0, 13.0, 18.0);
        self.push(b, Kind::Radio(false, String::new()), None);
        let b = self.at(18.0, self.width() - 18.0, 18.0);
        self.text(b, label, FONT_SIZE, TEXT_FAINT, Face::Plain);
        self.y += 22.0;
    }

    /// What is being typed in the field that does `act`.
    pub fn typed(&self, act: &str) -> Option<&str> {
        let t = self.typing.as_ref().filter(|t| t.0 == act)?;
        Some(&t.1)
    }

    /// The program's logo.
    pub fn logo(&mut self, b: Rect) {
        self.push(b, Kind::Logo, None);
    }

    pub fn is_typing(&self, act: &str) -> bool {
        self.typing.as_ref().is_some_and(|t| t.0 == act)
    }

    pub fn tick(&mut self, b: Rect, on: bool, label: &str, act: &str) {
        self.push(b, Kind::Tick(on, label.to_string()), Some(act));
    }

    /// What the first thing to type in, pick from or tick does.
    pub fn first_control(&self) -> Option<String> {
        let control = |i: &&Item| {
            let kind = matches!(
                i.kind,
                Kind::Field(..)
                    | Kind::Area(..)
                    | Kind::Pick(_)
                    | Kind::Tick(..)
                    | Kind::Radio(..)
                    | Kind::Slide(_)
                    | Kind::Number(_)
                    | Kind::Thin(_)
            );
            kind && i.act.as_deref().is_some_and(|a| a != "none")
        };
        self.items.iter().find(control)?.act.clone()
    }

    /// The fields that can be typed in, in order.
    pub fn fields(&self) -> Vec<String> {
        let field =
            |i: &&Item| matches!(i.kind, Kind::Field(..) | Kind::Area(..) | Kind::Number(_));
        let act = |i: &Item| i.act.clone().filter(|a| a != "none");
        self.items.iter().filter(field).filter_map(act).collect()
    }

    /// What the field that does `act` shows now.
    pub fn field_text(&self, act: &str) -> String {
        self.items
            .iter()
            .find_map(|i| match &i.kind {
                Kind::Field(t, _) | Kind::Area(t, _) | Kind::Number(t)
                    if i.act.as_deref() == Some(act) =>
                {
                    Some(t.clone())
                }
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The box of the thing a press at `at` lands on.
    pub fn under(&self, at: Pos2) -> Option<Rect> {
        self.items
            .iter()
            .rev()
            .find(|i| {
                i.act.is_some() && i.rect.contains(at) && i.within.is_none_or(|w| w.contains(at))
            })
            .map(|i| i.rect)
    }

    /// A row of choices of equal width at the current line, `h` high.
    pub fn choices(&mut self, names: &[&str], on: usize, h: f32, act: impl Fn(usize) -> String) {
        let w = self.width() / names.len().max(1) as f32;
        for (i, n) in names.iter().enumerate() {
            let b = self.at(i as f32 * w, w, h);
            self.push(b, Kind::Choice(n.to_string(), i == on), Some(&act(i)));
        }
    }

    /// A slider that cannot be moved now.
    pub fn quiet_slide(&mut self, b: Rect, share: f32) {
        let (y, x) = (b.center().y, b.min.x + b.width() * share);
        let dim = ACCENT.gamma_multiply(0.5);
        self.fill(r(b.min.x, y - 2.0, b.max.x, y + 2.0), SURFACE_0);
        self.fill(r(b.min.x, y - 2.0, x, y + 2.0), dim);
        self.fill(r(x - 4.0, y - 5.0, x + 4.0, y + 5.0), dim);
    }

    pub fn slide(&mut self, b: Rect, share: f32, act: &str) {
        self.push(b, Kind::Slide(share.clamp(0.0, 1.0)), Some(act));
    }

    /// A slider with a grey line and a grey handle.
    pub fn thin_slide(&mut self, b: Rect, share: f32, act: &str) {
        self.push(b, Kind::Thin(share.clamp(0.0, 1.0)), Some(act));
    }

    /// Colors to pick from, 192 wide and 100 high: hues across, from light to dark, and a row of
    /// grays. `act` gets the color as `#rrggbb`. The one that is `now` has a ring.
    pub fn colours(&mut self, x: f32, act: &str, now: Option<Color32>) {
        const ACROSS: usize = 24;
        const DOWN: usize = 10;
        let mut ring = None;
        for row in 0..DOWN {
            for col in 0..ACROSS {
                let c: Color32 = if row == DOWN - 1 {
                    Color32::from_gray((col as f32 / (ACROSS - 1) as f32 * 255.0).round() as u8)
                } else {
                    // Pale at the top, full in the middle, dark at the bottom.
                    let t = row as f32 / (DOWN - 2) as f32;
                    let (s, v) = match t < 0.5 {
                        true => (0.25 + t * 1.4, 1.0),
                        false => (0.95 - (t - 0.5) * 0.3, 1.0 - (t - 0.5) * 1.5),
                    };
                    let h = col as f32 / ACROSS as f32;
                    egui::ecolor::HsvaGamma { h, s, v, a: 1.0 }.into()
                };
                let b = self.at(x + col as f32 * 8.0, 8.0, 10.0);
                let b = b.translate(egui::vec2(0.0, row as f32 * 10.0));
                // A little over the next one, so no line shows between them.
                self.fill(b.with_max_y(b.max.y + 0.6), c);
                let hex = format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
                self.press(b, &format!("{act}{hex}"));
                if now == Some(c) {
                    ring = Some(b);
                }
            }
        }
        if let Some(b) = ring {
            self.edge(b, Color32::WHITE);
        }
    }

    pub fn fill(&mut self, b: Rect, colour: Color32) {
        self.push(b, Kind::Fill(colour), None);
    }

    pub fn bar(&mut self, b: Rect, share: f32) {
        self.push(b, Kind::Bar(share.clamp(0.0, 1.0)), None);
    }

    pub fn press(&mut self, b: Rect, act: &str) {
        self.push(b, Kind::Press, Some(act));
    }

    /// A name and its value on one line.
    pub fn fact(&mut self, name: &str, value: &str, name_w: f32) {
        let b = self.at(0.0, name_w, LINE);
        self.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let b = self.at(name_w + 10.0, self.width() - name_w - 10.0, LINE);
        self.text(b, value, FONT_SIZE_SMALL, TEXT, Face::Number);
        self.y += LINE + 2.0;
    }

    /// A dialog's facts: a line over them, names left and values right.
    pub fn facts(&mut self, rows: &[(&str, String)]) {
        let b = self.at(0.0, self.width(), 1.0);
        self.push(b, Kind::Line, None);
        self.y += 9.0;
        for (name, value) in rows {
            let b = self.at(0.0, 110.0, 17.0);
            self.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let b = self.at(110.0, self.width() - 110.0, 17.0);
            self.text_right(b, value, FONT_SIZE_SMALL, VALUE, Face::Number);
            self.y += 19.0;
        }
    }

    /// A section's head: a line over it, its arrow, name and state. A press opens or closes it.
    pub fn head(&mut self, name: &str, state: &str, open: bool, act: &str) {
        self.y += 4.0;
        let b = self.at(0.0, self.width(), 1.0);
        self.push(b, Kind::Line, None);
        let b = self.at(0.0, self.width(), 26.0);
        self.press(b, act);
        self.y += 7.0;
        let b = self.at(0.0, 12.0, LINE);
        self.text(
            b,
            if open { "▾" } else { "▸" },
            FONT_SIZE_SMALL,
            TEXT_DIM,
            Face::Plain,
        );
        let b = self.at(16.0, self.width() - 16.0, LINE);
        self.text(b, name, FONT_SIZE_SMALL, TEXT, Face::Strong);
        self.text_right(b, state, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        self.y += LINE + 10.0;
    }

    /// The whole of a text at `at` that its box cuts off.
    pub fn hint(&self, at: Pos2) -> Option<String> {
        let inside = (self.body.min.y..self.body.max.y).contains(&at.y);
        let here =
            |i: &&Item| inside && i.rect.contains(at) && i.within.is_none_or(|w| w.contains(at));
        self.items.iter().rev().filter(here).find_map(|i| {
            let (text, size, strong, room) = match &i.kind {
                Kind::Text {
                    text,
                    size,
                    face,
                    wrap: false,
                    ..
                } => (text, *size, *face == Face::Strong, 0.0),
                Kind::Pick(text) => (text, FONT_SIZE, false, 26.0),
                _ => return None,
            };
            (measure(text, size, strong) > i.rect.width() - room).then(|| text.clone())
        })
    }

    /// How far down it can scroll.
    pub fn most(&self) -> f32 {
        (self.y + self.scroll + 8.0 - self.body.max.y).max(0.0)
    }

    /// What a press at `at` asks for: the last thing described wins, as it is drawn on top.
    pub fn hit(&self, at: Pos2) -> Option<String> {
        if at.y < self.body.min.y || at.y >= self.body.max.y {
            return None;
        }
        self.items
            .iter()
            .rev()
            .find(|i| {
                i.act.is_some() && i.rect.contains(at) && i.within.is_none_or(|w| w.contains(at))
            })
            .and_then(|i| i.act.clone())
    }

    pub(crate) fn draw(&self, p: &P, group: Rect) {
        p.rect(group, SURFACE_1);
        let inside = r(group.min.x, group.min.y + 24.0, group.max.x, group.max.y);
        self.draw_in(p, inside);
    }

    /// Draws what is described, cut at the box `inside`.
    pub(crate) fn draw_in(&self, p: &P, inside: Rect) {
        let clipped = p.p.with_clip_rect(p.p.clip_rect().intersect(inside));
        let p = &P { p: &clipped };
        let (size, pad, round) = if self.dialog {
            (FONT_SIZE, 9.0, 3.0)
        } else {
            (FONT_SIZE_SMALL, 5.0, 2.0)
        };
        // What is typed in sits in a box darker than what is around it.
        let boxed = if self.dialog { SURFACE_1 } else { SURFACE_0 };
        for i in &self.items {
            let b = i.rect;
            let held = i
                .within
                .map(|w| p.p.with_clip_rect(p.p.clip_rect().intersect(w)));
            let p = &P {
                p: held.as_ref().unwrap_or(p.p),
            };
            if i.within.is_some_and(|w| !w.intersects(b)) {
                continue;
            }
            // Far outside what shows (wrapped text can be taller than its box).
            if b.min.y > inside.max.y || b.max.y < inside.min.y - 400.0 {
                continue;
            }
            match &i.kind {
                Kind::Text {
                    text,
                    size,
                    colour,
                    face,
                    right,
                    wrap,
                } => {
                    let font = FontId::new(
                        *size,
                        match face {
                            Face::Plain => FontFamily::Proportional,
                            Face::Strong => semibold(),
                            Face::Number => FontFamily::Monospace,
                        },
                    );
                    if *wrap {
                        for (n, l) in lines(text, b.width()).iter().enumerate() {
                            p.p.text(
                                pos2(b.min.x, b.min.y + LINE / 2.0 + n as f32 * LINE),
                                Align2::LEFT_CENTER,
                                l,
                                font.clone(),
                                *colour,
                            );
                        }
                        continue;
                    }
                    let cut = p
                        .p
                        .with_clip_rect(p.p.clip_rect().intersect(b.expand2(egui::vec2(0.0, 4.0))));
                    let (at, align) = if *right {
                        (pos2(b.max.x, b.center().y), Align2::RIGHT_CENTER)
                    } else {
                        (pos2(b.min.x, b.center().y), Align2::LEFT_CENTER)
                    };
                    // The arrow of something that opens is drawn: the font's own is tiny.
                    let arrow = text.strip_prefix('▾').map(|t| (true, t));
                    let arrow = arrow.or_else(|| text.strip_prefix('▸').map(|t| (false, t)));
                    if let Some((down, rest)) = arrow {
                        let c = pos2(at.x + 4.0, at.y);
                        crate::menus::wedge(p, c, down, 0.75, *colour);
                        let at = pos2(at.x + 12.0, at.y);
                        let rest = crate::lang::tr(rest.trim_start());
                        cut.text(at, align, rest, font, *colour);
                        continue;
                    }
                    let said = crate::lang::tr(text);
                    let mut font = font;
                    if let std::borrow::Cow::Owned(t) = &said {
                        // Longer than the English it stands for: smaller, rather than cut off.
                        let long = measure(t, *size, *face == Face::Strong);
                        font.size *= (b.width() / long.max(1.0)).clamp(0.7, 1.0);
                    }
                    cut.text(at, align, said, font, *colour);
                }
                Kind::Button { label, on, main } => {
                    // A greyed dialog button is the same button at half strength.
                    let seen = |c: Color32| {
                        if (self.dialog || *main) && !*on {
                            c.gamma_multiply(0.5)
                        } else {
                            c
                        }
                    };
                    let (fill, edge, words) = match (self.dialog, *main) {
                        (_, true) => (ACCENT, ACCENT, Color32::WHITE),
                        (true, false) => (SURFACE_3, BORDER_STRONG, TEXT),
                        _ if *on => (SURFACE_3, BORDER_STRONG, TEXT),
                        _ => (SURFACE_3, BORDER_STRONG, TEXT_FAINT),
                    };
                    p.p.rect_filled(b, round, seen(fill));
                    p.outline_round(b, seen(edge), round);
                    p.text_center(b.center().x, b.center().y, label, size, seen(words));
                }
                Kind::Pick(shown) => {
                    p.p.rect_filled(b, round, boxed);
                    p.outline_round(b, BORDER_STRONG, round);
                    let c = if i.act.is_some() { TEXT } else { TEXT_FAINT };
                    let cut = p.p.with_clip_rect(p.p.clip_rect().intersect(r(
                        b.min.x,
                        b.min.y,
                        b.max.x - 16.0,
                        b.max.y,
                    )));
                    // The browser puts a list's words a little further in than a field's.
                    P { p: &cut }.text(b.min.x + pad + 4.0, b.center().y, shown, size, c);
                    p.chevron_wide(b.max.x - 9.0, b.center().y, 1.8, c);
                }
                Kind::Field(value, false)
                    if i.act.as_ref().is_some_and(|a| self.bare.contains(a)) =>
                {
                    p.text(b.min.x + 5.0, b.center().y, value, size, TEXT_DIM);
                }
                Kind::Field(value, live) => {
                    p.p.rect_filled(b, round, boxed);
                    p.outline_round(b, if *live { ACCENT } else { BORDER_STRONG }, round);
                    if *live {
                        let font = FontId::new(size, FontFamily::Proportional);
                        crate::typing::line(p, b, b.min.x + pad, b.center().y, value, font, TEXT);
                    } else {
                        let cut = p.p.with_clip_rect(p.p.clip_rect().intersect(b.shrink(2.0)));
                        P { p: &cut }.text(b.min.x + pad, b.center().y, value, size, TEXT);
                    }
                }
                Kind::Area(value, live) => {
                    p.p.rect_filled(b, round, boxed);
                    p.outline_round(b, if *live { ACCENT } else { BORDER_STRONG }, round);
                    crate::typing::area(p, b, pad, value, size, *live);
                }
                Kind::Tick(on, label) => {
                    let top = b.center().y - 6.5;
                    let t = r(b.min.x, top, b.min.x + 13.0, top + 13.0);
                    p.p.rect_filled(t, 2.0, if *on { ACCENT } else { SURFACE_2 });
                    p.outline_round(t, if *on { ACCENT } else { BORDER_STRONG }, 2.0);
                    if *on {
                        p.p.add(egui::Shape::line(
                            vec![
                                pos2(t.min.x + 3.0, t.min.y + 6.5),
                                pos2(t.min.x + 5.5, t.min.y + 9.0),
                                pos2(t.min.x + 10.0, t.min.y + 4.0),
                            ],
                            egui::Stroke::new(1.6, SURFACE_1),
                        ));
                    }
                    p.text(
                        t.max.x + 5.0,
                        b.center().y,
                        label,
                        size,
                        if self.dialog || self.bright {
                            TEXT
                        } else {
                            TEXT_DIM
                        },
                    );
                }
                Kind::Radio(on, label) => {
                    let c = pos2(b.min.x + 6.5, b.center().y);
                    p.p.circle_filled(c, 6.5, if *on { ACCENT } else { SURFACE_2 });
                    let edge = if *on { ACCENT } else { BORDER_STRONG };
                    p.p.circle_stroke(c, 6.0, egui::Stroke::new(1.0, edge));
                    if *on {
                        p.p.circle_filled(c, 2.5, SURFACE_1);
                    }
                    p.text(b.min.x + 18.0, b.center().y, label, size, TEXT);
                }
                Kind::Choice(name, on) => {
                    p.rect(b, if *on { ACCENT } else { SURFACE_2 });
                    p.outline(b, BORDER);
                    let c = if *on { Color32::WHITE } else { TEXT };
                    p.text_center(b.center().x, b.center().y, name, FONT_SIZE, c);
                }
                Kind::Slide(share) => {
                    let y = b.center().y;
                    p.rect(r(b.min.x, y - 2.0, b.max.x, y + 2.0), SURFACE_0);
                    let x = b.min.x + 6.0 + (b.width() - 12.0) * share;
                    p.rect(r(b.min.x, y - 2.0, x, y + 2.0), ACCENT);
                    p.p.circle_filled(pos2(x, y), 6.0, ACCENT);
                }
                Kind::Thin(share) => {
                    let y = b.center().y;
                    let line = r(b.min.x, y - 2.0, b.max.x, y + 2.0);
                    p.p.rect_filled(line, 2.0, SURFACE_3);
                    let x = b.min.x + 6.0 + (b.width() - 12.0) * share;
                    let edge = egui::Stroke::new(1.0, BORDER_STRONG);
                    p.p.circle(pos2(x, y), 5.5, TEXT_DIM, edge);
                }
                Kind::Number(value) => {
                    let (fill, ink) = crate::skin::number_box();
                    p.p.rect_filled(b, 2.0, fill);
                    p.outline_round(b, BORDER_STRONG, 2.0);
                    p.text_center(b.center().x, b.center().y, value, 11.0, ink);
                }
                Kind::Centre(t, size) => {
                    p.text_center(b.center().x, b.center().y, t, *size, TEXT_FAINT);
                }
                Kind::Fill(c) => p.rect(b, *c),
                Kind::Line => p.rect(b, BORDER),
                Kind::Bar(share) => {
                    p.p.rect_filled(b, 2.0, SURFACE_2);
                    let on = r(b.min.x, b.min.y, b.min.x + b.width() * share, b.max.y);
                    p.p.rect_filled(on, 2.0, ACCENT);
                    p.outline_round(b, BORDER_STRONG, 2.0);
                }
                Kind::Edge(c) => {
                    p.outline_round(b, *c, round);
                }
                Kind::Curve(points, c) => {
                    p.p.add(egui::Shape::line(
                        points.clone(),
                        egui::Stroke::new(1.2, *c),
                    ));
                }
                Kind::Key(text) => {
                    p.p.rect_filled(b, 3.0, SURFACE_1);
                    p.outline_round(b, BORDER_STRONG, 3.0);
                    p.p.text(
                        b.center(),
                        Align2::CENTER_CENTER,
                        text,
                        FontId::monospace(FONT_SIZE_SMALL),
                        VALUE,
                    );
                }
                Kind::Icon(name, c) => {
                    crate::icons::draw(p, name, b.center().x, b.center().y, 13.0, *c);
                }
                Kind::Picture(path) => crate::libs_art::picture(p, b, path),
                Kind::Wave(path, c) => crate::libs_art::wave(p, b, path, *c),
                Kind::Ring(corner, c) => p.outline_round(b, *c, *corner),
                Kind::Mark(name, size, c) => {
                    crate::icons::draw(p, name, b.center().x, b.center().y, *size, *c);
                }
                Kind::Round(corner, c) => {
                    p.p.rect_filled(b, *corner, *c);
                }
                Kind::Art(name) => crate::guide_art::draw(p, b, name),
                Kind::Logo => crate::dialogs::draw_logo(p, b),
                Kind::Small { label, on } => {
                    p.p.rect_filled(b, 2.0, SURFACE_3);
                    p.outline_round(b, BORDER_STRONG, 2.0);
                    let c = if *on { TEXT } else { TEXT_FAINT };
                    p.text_center(b.center().x, b.center().y, label, size, c);
                }
                Kind::Press => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_finds_what_is_on_top_and_nothing_outside_the_body() {
        let mut f = Form::new(r(0.0, 0.0, 200.0, 100.0), 0.0, None);
        let row = f.at(0.0, 180.0, 20.0);
        f.press(row, "row");
        let b = f.at(100.0, 40.0, 20.0);
        f.button(b, "Go", true, "go");
        assert_eq!(f.hit(row.left_center()).as_deref(), Some("row"));
        assert_eq!(f.hit(b.center()).as_deref(), Some("go"));
        assert_eq!(f.hit(pos2(20.0, 5.0)), None, "the tabs are not the body");
        f.gap(200.0);
        assert!(f.most() > 0.0);
        let dead = f.at(0.0, 50.0, 20.0);
        f.button(dead, "Off", false, "off");
        assert_eq!(f.hit(dead.center()), None);
    }

    #[test]
    fn long_notes_break_between_words() {
        let l = lines("one two three four five six seven", 80.0);
        assert!(l.len() > 1);
        assert_eq!(l.join(" "), "one two three four five six seven");
    }
}
