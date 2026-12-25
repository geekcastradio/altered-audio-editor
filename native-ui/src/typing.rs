// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Editing text in a field: where the caret is and what is selected, the keys that move and change
//! it, the clipboard, and undo inside the field. One set of rules for every field in the window,
//! whichever part keeps its text.
//!
//! A field is drawn by many hands, so the drawing leaves behind where each letter went; a press is
//! matched to a letter with that on the next frame.

use std::cell::{Cell, RefCell};

use egui::{pos2, Color32, FontFamily, FontId, Pos2, Rect};

use crate::keys::Press;
use crate::shell::{r, View, P};
use crate::theme::*;

/// The caret, counted in characters. What is between it and `from` is selected.
#[derive(Clone, Debug, Default)]
pub struct Caret {
    at: usize,
    from: usize,
    /// The field and text these are for; another field starts over.
    field: String,
    text: String,
    /// A press waiting to be matched to a letter, and whether it stretches the selection.
    want: Option<(Pos2, Reach)>,
    /// Earlier texts of this field, for undo inside it.
    was: Vec<(String, usize)>,
    /// The pointer went down in the field and is still down.
    held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    Place,
    Stretch,
    Word,
}

/// Where the field being typed in was drawn last.
#[derive(Clone, Debug, Default)]
struct Drawn {
    rect: Option<Rect>,
    /// For each line: its first character, its top and bottom, and the left edge of every
    /// character with the end of the last.
    lines: Vec<(usize, f32, f32, Vec<f32>)>,
}

thread_local! {
    /// The caret and the other end of the selection, for what draws the field in this frame.
    static NOW: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    static DRAWN: RefCell<Drawn> = RefCell::default();
}

/// Said before a frame is drawn.
pub(crate) fn begin(now: (usize, usize)) {
    NOW.set(now);
    DRAWN.with_borrow_mut(|d| *d = Drawn::default());
}

fn slice(text: &str, a: usize, b: usize) -> String {
    text.chars().skip(a).take(b - a).collect()
}

/// The line of text being typed in, from `x` on at the height `cy`: what is selected, the letters
/// and the caret. A long text is moved so that the caret shows inside `b`.
pub(crate) fn line(p: &P, b: Rect, x: f32, cy: f32, text: &str, font: FontId, colour: Color32) {
    let edges = letters(p, text, &font);
    let (at, from) = NOW.get();
    let last = edges.len() - 1;
    let (at, from) = (at.min(last), from.min(last));
    let room = (b.max.x - x - 5.0).max(10.0);
    let x = x - (edges[at] - room).max(0.0);
    let half = font.size * 0.68;
    let clip = P {
        p: &p.p.with_clip_rect(p.p.clip_rect().intersect(b.shrink(1.0))),
    };
    let edges: Vec<f32> = edges.iter().map(|e| x + e).collect();
    let (low, high) = (at.min(from), at.max(from));
    if low < high {
        let marked = r(edges[low], cy - half, edges[high], cy + half);
        clip.rect(marked, ACCENT.gamma_multiply(0.45));
    }
    clip.p
        .text(pos2(x, cy), egui::Align2::LEFT_CENTER, text, font, colour);
    clip.vline(edges[at], cy - half, cy + half, TEXT);
    DRAWN.with_borrow_mut(|d| {
        d.rect = Some(b);
        d.lines = vec![(0, b.min.y, b.max.y, edges)];
    });
}

/// The same with the text in the middle of `b`, as number boxes have it.
pub(crate) fn centred(p: &P, b: Rect, text: &str, font: FontId, colour: Color32) {
    let wide = letters(p, text, &font).last().copied().unwrap_or(0.0);
    let x = (b.center().x - wide / 2.0).max(b.min.x + 3.0);
    line(p, b, x, b.center().y, text, font, colour);
}

/// Several lines in `b`, broken where they are full.
pub(crate) fn area(p: &P, b: Rect, pad: f32, text: &str, size: f32, live: bool) {
    const HIGH: f32 = 18.0;
    let font = FontId::new(size, FontFamily::Proportional);
    let rows = fold(text, |s| {
        letters(p, s, &font).last().copied().unwrap_or(0.0) <= b.width() - 2.0 * pad
    });
    let (at, from) = NOW.get();
    let on = rows.iter().rposition(|w| w.0 <= at).unwrap_or(0);
    let fit = ((b.height() - 8.0) / HIGH).floor().max(1.0) as usize;
    let first = if live {
        (on + 1).saturating_sub(fit)
    } else {
        0
    };
    let clip = P {
        p: &p.p.with_clip_rect(p.p.clip_rect().intersect(b.shrink(1.0))),
    };
    let mut drawn = Vec::new();
    for (n, (a, z)) in rows.iter().enumerate().skip(first).take(fit) {
        let row = slice(text, *a, *z);
        let y = b.min.y + 4.0 + (n - first) as f32 * HIGH;
        let x = b.min.x + pad;
        let edges: Vec<f32> = letters(p, &row, &font).iter().map(|e| x + e).collect();
        if live {
            let (low, high) = (at.min(from).max(*a), at.max(from).min(*z));
            if low < high {
                let marked = r(edges[low - a], y, edges[high - a], y + HIGH);
                clip.rect(marked, ACCENT.gamma_multiply(0.45));
            }
        }
        clip.p.text(
            pos2(x, y + HIGH / 2.0),
            egui::Align2::LEFT_CENTER,
            &row,
            font.clone(),
            TEXT,
        );
        if live && n == on {
            let i = (at - a).min(edges.len() - 1);
            clip.vline(edges[i], y + 1.0, y + HIGH - 1.0, TEXT);
        }
        drawn.push((*a, y, y + HIGH, edges));
    }
    if live {
        DRAWN.with_borrow_mut(|d| {
            d.rect = Some(b);
            d.lines = drawn;
        });
    }
}

/// The left edge of every character from 0, and the end of the last.
fn letters(p: &P, text: &str, font: &FontId) -> Vec<f32> {
    let g =
        p.p.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    let mut out: Vec<f32> = g
        .rows
        .iter()
        .flat_map(|row| row.glyphs.iter().map(|g| g.pos.x))
        .collect();
    out.push(g.rect.width());
    out
}

/// Where the lines of `text` start and end, in characters: at each line break, and after the last
/// space that fits.
fn fold(text: &str, fits: impl Fn(&str) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for par in text.split('\n') {
        let all: Vec<char> = par.chars().collect();
        let mut a = 0;
        loop {
            let rest: String = all[a..].iter().collect();
            if fits(rest.trim_end()) {
                out.push((start + a, start + all.len()));
                break;
            }
            // As many words as fit, or as many letters when one word is wider than the line.
            let mut z = a + 1;
            let mut space = None;
            while z < all.len() {
                let part: String = all[a..=z].iter().collect();
                if !fits(part.trim_end()) {
                    break;
                }
                if all[z] == ' ' {
                    space = Some(z + 1);
                }
                z += 1;
            }
            let z = space.unwrap_or(z).max(a + 1);
            out.push((start + a, start + z));
            a = z;
        }
        start += all.len() + 1;
    }
    out
}

/// The start of the word before `at`, or the end of the one after it.
fn word(text: &str, at: usize, on: bool) -> usize {
    let all: Vec<char> = text.chars().collect();
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let mut i = at.min(all.len());
    if on {
        while i < all.len() && !part(all[i]) {
            i += 1;
        }
        while i < all.len() && part(all[i]) {
            i += 1;
        }
    } else {
        while i > 0 && !part(all[i - 1]) {
            i -= 1;
        }
        while i > 0 && part(all[i - 1]) {
            i -= 1;
        }
    }
    i
}

/// The letter of the field a point is nearest to.
fn letter_at(at: Pos2) -> Option<usize> {
    DRAWN.with_borrow(|d| {
        let near = |l: &&(usize, f32, f32, Vec<f32>)| {
            let mid = (l.1 + l.2) / 2.0;
            ((at.y - mid).abs() * 100.0) as i64
        };
        let (first, _, _, edges) = d.lines.iter().min_by_key(near)?;
        let n = edges
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1 - at.x).abs().total_cmp(&(b.1 - at.x).abs()))?
            .0;
        Some(first + n)
    })
}

impl View {
    /// The field being typed in, by a name of its own; its text; and whether typing takes the
    /// place of all of it.
    fn text_now(&self) -> Option<(String, String, bool)> {
        if let Some((id, what, text, fresh)) = &self.small.typing {
            return Some((format!("{id}/{what}"), text.clone(), *fresh));
        }
        if let Some((id, text, fresh)) = &self.marker_edit {
            return Some((format!("marker/{id}"), text.clone(), *fresh));
        }
        if self.marker_search {
            return Some(("markers".into(), self.marker_query.clone(), false));
        }
        if let Some((input, text, fresh)) = &self.level_edit {
            return Some((format!("level/{input}"), text.clone(), *fresh));
        }
        let (key, i) = (self.dialog.as_ref()?, self.text_focus?);
        let text = self.dialog_texts.get(&i).cloned().unwrap_or_default();
        Some((format!("{key}/{i}"), text, key.starts_with("prompt:")))
    }

    /// Text is being typed somewhere: the keyboard is that field's.
    pub fn editing_text(&self) -> bool {
        self.text_now().is_some()
    }

    fn text_put(&mut self, new: String) {
        if let Some((_, _, text, fresh)) = self.small.typing.as_mut() {
            (*text, *fresh) = (new, false);
            self.small_typed_live();
        } else if let Some((_, text, fresh)) = self.marker_edit.as_mut() {
            (*text, *fresh) = (new, false);
        } else if self.marker_search {
            self.marker_query = new;
        } else if let Some((_, text, fresh)) = self.level_edit.as_mut() {
            (*text, *fresh) = (new, false);
        } else if let (Some(i), true) = (self.text_focus, self.dialog.is_some()) {
            self.dialog_texts.insert(i, new);
        }
    }

    /// The caret and the other end of the selection in the field being typed in.
    pub(crate) fn caret_now(&self) -> (usize, usize) {
        let Some((field, text, fresh)) = self.text_now() else {
            return (0, 0);
        };
        let n = text.chars().count();
        if self.caret.field == field && self.caret.text == text {
            return (self.caret.at.min(n), self.caret.from.min(n));
        }
        (n, if fresh { 0 } else { n })
    }

    /// Takes the caret up in the field that is open now.
    fn caret_here(&mut self) -> Option<String> {
        let (field, text, _) = self.text_now()?;
        let (at, from) = self.caret_now();
        if self.caret.field != field {
            self.caret.was.clear();
        }
        (self.caret.at, self.caret.from) = (at, from);
        (self.caret.field, self.caret.text) = (field, text.clone());
        Some(text)
    }

    /// Puts `new` in place of what is selected, or at the caret.
    fn caret_type(&mut self, new: &str) {
        let Some(text) = self.caret_here() else {
            return;
        };
        let (a, b) = (
            self.caret.at.min(self.caret.from),
            self.caret.at.max(self.caret.from),
        );
        let n = text.chars().count();
        let made = format!("{}{new}{}", slice(&text, 0, a), slice(&text, b, n));
        if made == text {
            return;
        }
        self.caret.was.push((text, self.caret.at));
        let at = a + new.chars().count();
        (self.caret.at, self.caret.from) = (at, at);
        self.caret.text.clone_from(&made);
        self.text_put(made);
    }

    /// Typed or pasted text for the field that is open. False when none is.
    pub(crate) fn text_typed(&mut self, t: &str) -> bool {
        let Some((field, _, _)) = self.text_now() else {
            return false;
        };
        let lines = field.contains("/area:");
        let level = self.small.typing.is_none() && field.starts_with("level/");
        let keep = |c: &char| match level {
            true => c.is_ascii_digit() || matches!(c, '-' | '+' | '.'),
            false => !c.is_control() || (lines && *c == '\n'),
        };
        // A pasted line break becomes a space where there is only one line.
        let t = t.replace("\r\n", "\n");
        let t = match lines || t == "\n" {
            true => t,
            false => t.replace('\n', " "),
        };
        let t: String = t.chars().filter(keep).collect();
        self.caret_type(&t);
        true
    }

    /// What is selected in the field, for the clipboard. `cut` takes it out.
    pub fn text_copied(&mut self, cut: bool) -> Option<String> {
        let text = self.caret_here()?;
        let (a, b) = (
            self.caret.at.min(self.caret.from),
            self.caret.at.max(self.caret.from),
        );
        if a == b {
            return None;
        }
        if cut {
            self.caret_type("");
        }
        Some(slice(&text, a, b))
    }

    /// A key while a field is open. True when the key is the field's.
    pub fn text_key(&mut self, press: &Press) -> bool {
        let Some(text) = self.caret_here() else {
            return false;
        };
        let n = text.chars().count();
        let (at, from) = (self.caret.at, self.caret.from);
        let picked = at != from;
        let (low, high) = (at.min(from), at.max(from));
        let area = self.caret.field.contains("/area:");
        let line = |back: bool| {
            let all: Vec<char> = text.chars().collect();
            let mut i = at;
            while area
                && match back {
                    true => i > 0 && all[i - 1] != '\n',
                    false => i < n && all[i] != '\n',
                }
            {
                i = if back { i - 1 } else { i + 1 };
            }
            match (area, back) {
                (true, _) => i,
                (false, true) => 0,
                (false, false) => n,
            }
        };
        let to = match (press.key.as_str(), press.ctrl) {
            ("ArrowLeft", true) => word(&text, at, false),
            ("ArrowRight", true) => word(&text, at, true),
            ("ArrowLeft", _) if picked && !press.shift => low,
            ("ArrowRight", _) if picked && !press.shift => high,
            ("ArrowLeft", _) => at.saturating_sub(1),
            ("ArrowRight", _) => (at + 1).min(n),
            ("Home", true) => 0,
            ("End", true) => n,
            ("Home", _) => line(true),
            ("End", _) => line(false),
            ("ArrowUp" | "ArrowDown", _) => {
                let up = press.key == "ArrowUp";
                line_over(at, up).unwrap_or(if up { 0 } else { n })
            }
            ("Backspace" | "Delete", ctrl) => {
                if !picked {
                    let back = press.key == "Backspace";
                    self.caret.from = match (back, ctrl) {
                        (true, true) => word(&text, at, false),
                        (true, false) => at.saturating_sub(1),
                        (false, true) => word(&text, at, true),
                        (false, false) => (at + 1).min(n),
                    };
                }
                self.caret_type("");
                return true;
            }
            ("A", true) => {
                (self.caret.at, self.caret.from) = (n, 0);
                return true;
            }
            ("Z", true) => {
                if let Some((text, at)) = self.caret.was.pop() {
                    (self.caret.at, self.caret.from) = (at, at);
                    self.caret.text.clone_from(&text);
                    self.text_put(text);
                }
                return true;
            }
            ("Tab", _) => {
                self.next_field(press.shift);
                return true;
            }
            // Everything else a person can press is the field's too, so a letter is never a
            // shortcut while it is typed. Function keys and Alt go on to the commands.
            (k, _) => return !press.alt && !(k.len() > 1 && k.starts_with('F')),
        };
        self.caret.at = to;
        if !press.shift {
            self.caret.from = to;
        }
        self.text_seen();
        true
    }

    /// The caret was moved by hand: what is typed next goes there, and not over everything.
    fn text_seen(&mut self) {
        if let Some((_, _, _, fresh)) = self.small.typing.as_mut() {
            *fresh = false;
        } else if let Some((_, _, fresh)) = self.marker_edit.as_mut() {
            *fresh = false;
        } else if let Some((_, _, fresh)) = self.level_edit.as_mut() {
            *fresh = false;
        }
    }

    /// The pointer went down at `at`: in the field that is open the caret goes there. `before` is
    /// the field that was open. A number opened by this press stays selected whole.
    pub(crate) fn text_pressed(&mut self, before: Option<&str>, at: Pos2) {
        let Some((field, _, _)) = self.text_now() else {
            self.caret.want = None;
            return;
        };
        let inside = DRAWN.with_borrow(|d| d.rect.is_some_and(|b| b.contains(at)));
        if before == Some(field.as_str()) && !inside {
            // A press elsewhere lets go of the search box; the other fields see to that themselves.
            self.marker_search = false;
            self.caret.want = None;
            return;
        }
        let whole = field.contains("/number:")
            || field.contains("/fx:")
            || field.starts_with("level/")
            || field.starts_with("marker/")
            || field.starts_with("prompt:");
        if !whole || before == Some(field.as_str()) {
            let reach = match self.shift {
                true => Reach::Stretch,
                false => Reach::Place,
            };
            self.caret.want = Some((at, reach));
            self.caret.held = true;
        }
    }

    /// The name of the field that is open.
    pub(crate) fn text_field(&self) -> Option<String> {
        Some(self.text_now()?.0)
    }

    /// The pointer moved with the button down: from a press in the field, it selects. True when it
    /// does.
    pub(crate) fn text_dragged(&mut self, at: Pos2) -> bool {
        if !self.caret.held || self.text_now().is_none() {
            return false;
        }
        if self.caret.want.is_none() {
            self.caret.want = Some((at, Reach::Stretch));
        }
        true
    }

    pub(crate) fn text_released(&mut self) {
        self.caret.held = false;
    }

    /// A double press in the field selects the word there. False when it is not in the field.
    pub(crate) fn text_double(&mut self, at: Pos2) -> bool {
        let inside = DRAWN.with_borrow(|d| d.rect.is_some_and(|b| b.contains(at)));
        if !inside || self.text_now().is_none() {
            return false;
        }
        self.caret.want = Some((at, Reach::Word));
        true
    }

    /// Once a frame, before the keys: a press is matched to the letter that was drawn there.
    pub fn text_settle(&mut self) {
        let Some((at, reach)) = self.caret.want.take() else {
            return;
        };
        let Some(text) = self.caret_here() else {
            return;
        };
        let Some(n) = letter_at(at) else { return };
        let n = n.min(text.chars().count());
        match reach {
            Reach::Place => (self.caret.at, self.caret.from) = (n, n),
            Reach::Stretch => self.caret.at = n,
            Reach::Word => {
                let a = word(&text, (n + 1).min(text.chars().count()), false).min(n);
                (self.caret.from, self.caret.at) = (a, word(&text, a, true));
            }
        }
        self.text_seen();
    }

    /// Tab: the next field of the same dialog, with what it holds selected.
    fn next_field(&mut self, back: bool) {
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            let (w, h) = self.size;
            let Some((_, what, _, _)) = self.small.typing.clone() else {
                return;
            };
            self.small_commit();
            let Some(p) = self.modal_placed(w, h) else {
                return;
            };
            let all = p.body.fields();
            let Some(i) = all.iter().position(|f| *f == what) else {
                return;
            };
            let n = all.len();
            let to = all[(if back { i + n - 1 } else { i + 1 }) % n].clone();
            let now = p.body.field_text(&to);
            self.small.typing = Some((crate::modal::ID, to, now, true));
            return;
        }
        let (Some(key), Some(i)) = (self.dialog.clone(), self.text_focus) else {
            return;
        };
        let Some(d) = crate::dialogs::dialog_for(self.scene, &key) else {
            return;
        };
        let all = crate::dialogs::text_boxes(d);
        let Some(at) = all.iter().position(|b| b.0 == i) else {
            return;
        };
        let n = all.len();
        let (to, now) = &all[(if back { at + n - 1 } else { at + 1 }) % n];
        self.dialog_texts.entry(*to).or_insert_with(|| now.clone());
        self.text_focus = Some(*to);
    }
}

/// The letter over or under the one at `at`, on the line before or after it.
fn line_over(at: usize, up: bool) -> Option<usize> {
    DRAWN.with_borrow(|d| {
        let on = d.lines.iter().rposition(|l| l.0 <= at)?;
        let edges = &d.lines[on].3;
        let x = edges[(at - d.lines[on].0).min(edges.len() - 1)];
        let to = if up { on.checked_sub(1)? } else { on + 1 };
        let l = d.lines.get(to)?;
        letter_at(pos2(x, (l.1 + l.2) / 2.0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_broken_after_a_space_and_at_line_breaks() {
        let ten = |s: &str| s.chars().count() <= 10;
        let text = "one two three four\n\nabcdefghijklmnop";
        let rows: Vec<String> = fold(text, ten)
            .into_iter()
            .map(|(a, b)| slice(text, a, b))
            .collect();
        assert_eq!(rows, ["one two ", "three four", "", "abcdefghij", "klmnop"]);
    }

    #[test]
    fn a_word_is_found_on_either_side() {
        let t = "Ep 12: The Cafe";
        assert_eq!(word(t, 15, false), 11);
        assert_eq!(word(t, 5, false), 3);
        assert_eq!(word(t, 0, true), 2);
        assert_eq!(word(t, 5, true), 10);
    }
}
