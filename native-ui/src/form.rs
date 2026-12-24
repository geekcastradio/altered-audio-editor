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
    /// A tick box and its words.
    Tick(bool, String),
    /// One of a row of choices; the chosen one is lit.
    Choice(String, bool),
    /// A line with a handle at a share of it.
    Slide(f32),
    /// Faint words in the middle of the box.
    Centre(String),
    Fill(Color32),
    Line,
    /// A share of the box filled in.
    Bar(f32),
    /// A box's edge, with the corners rounded.
    Edge(Color32),
    /// Points joined by a line.
    Curve(Vec<Pos2>, Color32),
    /// A place to press with nothing drawn.
    Press,
}

#[derive(Clone, Debug)]
struct Item {
    rect: Rect,
    kind: Kind,
    /// What a press on it asks for.
    act: Option<String>,
}

/// A panel being described. `y` is where the next thing goes.
pub struct Form {
    pub body: Rect,
    pub y: f32,
    items: Vec<Item>,
    /// How far it is scrolled.
    scroll: f32,
    /// The field being typed in (by what it asks for) and its text so far.
    typing: Option<(String, String)>,
    /// A dialog's body: bigger type and controls than a side panel has.
    dialog: bool,
}

/// The text's height in a line, and how wide a character is on average, for breaking lines the
/// same way whether or not anything is drawn.
const LINE: f32 = 17.0;

pub(crate) fn lines(text: &str, width: f32) -> Vec<String> {
    broken(text, (width / 5.75).max(8.0) as usize)
}

fn broken(text: &str, most: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split(' ') {
        let last = out.last_mut().expect("a line");
        if !last.is_empty() && last.chars().count() + 1 + word.chars().count() > most {
            out.push(word.to_string());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    out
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
        }
    }

    /// A dialog's paragraph, 10 pixels over what follows.
    pub fn para(&mut self, text: &str, colour: Color32) {
        for l in broken(text, (self.width() / 5.7) as usize) {
            let b = self.at(0.0, self.width(), 18.0);
            self.text(b, &l, FONT_SIZE, colour, Face::Plain);
            self.y += 18.0;
        }
        self.y += 10.0;
    }

    /// A dialog's fine print.
    pub fn fine(&mut self, text: &str) {
        for l in broken(text, (self.width() / 5.25) as usize) {
            let b = self.at(0.0, self.width(), 17.0);
            self.text(b, &l, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            self.y += 17.0;
        }
        self.y += 10.0;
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
                (Kind::Button { label, .. }, Some(a)) => Some((label.clone(), a.clone(), i.rect)),
                _ => None,
            })
            .collect()
    }

    /// The words shown, for the tests.
    pub fn words(&self) -> Vec<String> {
        self.items
            .iter()
            .filter_map(|i| match &i.kind {
                Kind::Text { text, .. } | Kind::Centre(text) | Kind::Pick(text) => {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect()
    }

    pub fn width(&self) -> f32 {
        self.body.width()
    }

    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }

    fn push(&mut self, rect: Rect, kind: Kind, act: Option<&str>) {
        self.items.push(Item {
            rect,
            kind,
            act: act.map(str::to_string),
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
        let pad = 8.0;
        let all = lines(text, (self.width() - 2.0 * pad).max(40.0));
        self.y += pad;
        for l in &all {
            let b = self.at(pad, self.width() - 2.0 * pad, LINE);
            self.push(b, Kind::Centre(l.clone()), None);
            self.y += LINE;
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

    pub fn is_typing(&self, act: &str) -> bool {
        self.typing.as_ref().is_some_and(|t| t.0 == act)
    }

    pub fn tick(&mut self, b: Rect, on: bool, label: &str, act: &str) {
        self.push(b, Kind::Tick(on, label.to_string()), Some(act));
    }

    /// What the field that does `act` shows now.
    pub fn field_text(&self, act: &str) -> String {
        self.items
            .iter()
            .find_map(|i| match &i.kind {
                Kind::Field(t, _) if i.act.as_deref() == Some(act) => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The box of the thing a press at `at` lands on.
    pub fn under(&self, at: Pos2) -> Option<Rect> {
        self.items
            .iter()
            .rev()
            .find(|i| i.act.is_some() && i.rect.contains(at))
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

    pub fn slide(&mut self, b: Rect, share: f32, act: &str) {
        self.push(b, Kind::Slide(share.clamp(0.0, 1.0)), Some(act));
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
            .find(|i| i.act.is_some() && i.rect.contains(at))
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
        let boxed = if self.dialog { SURFACE_1 } else { SURFACE_2 };
        for i in &self.items {
            let b = i.rect;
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
                    cut.text(at, align, text, font, *colour);
                }
                Kind::Button { label, on, main } => {
                    // A greyed dialog button is the same button at half strength.
                    let seen = |c: Color32| {
                        if self.dialog && !*on {
                            c.gamma_multiply(0.5)
                        } else {
                            c
                        }
                    };
                    let (fill, edge, words) = match (self.dialog, *main) {
                        (true, true) => (ACCENT, ACCENT, Color32::WHITE),
                        (true, false) => (SURFACE_3, BORDER_STRONG, TEXT),
                        _ if *on => (SURFACE_2, BORDER_STRONG, TEXT),
                        _ => (SURFACE_2, BORDER, TEXT_FAINT),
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
                    P { p: &cut }.text(b.min.x + pad, b.center().y, shown, size, c);
                    p.chevron(b.max.x - 9.0, b.center().y, c);
                }
                Kind::Field(value, live) => {
                    p.p.rect_filled(b, round, boxed);
                    p.outline_round(b, if *live { ACCENT } else { BORDER_STRONG }, round);
                    let cut = p.p.with_clip_rect(p.p.clip_rect().intersect(b.shrink(2.0)));
                    let p = P { p: &cut };
                    p.text(b.min.x + pad, b.center().y, value, size, TEXT);
                    if *live {
                        let x = b.min.x + pad + 1.0 + p.width(value, size);
                        p.vline(x.min(b.max.x - 4.0), b.min.y + 4.0, b.max.y - 4.0, TEXT);
                    }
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
                        if self.dialog { TEXT } else { TEXT_DIM },
                    );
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
                Kind::Centre(t) => {
                    p.text_center(b.center().x, b.center().y, t, FONT_SIZE_SMALL, TEXT_FAINT);
                }
                Kind::Fill(c) => p.rect(b, *c),
                Kind::Line => p.rect(b, BORDER),
                Kind::Bar(share) => {
                    p.rect(b, SURFACE_0);
                    p.rect(
                        r(b.min.x, b.min.y, b.min.x + b.width() * share, b.max.y),
                        ACCENT,
                    );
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
