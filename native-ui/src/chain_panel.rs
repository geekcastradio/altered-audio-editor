// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Voice Chain panel (`src/panels/voice-chain/VoiceChainPanel.svelte`): whose chain it is, the
//! presets, the sixteen numbered slots, the levels around the chain and its power. The rules of
//! the chain and its presets are the app's own (`voice_chain.rs`, `preset_menu.rs`,
//! `preset_pack.rs`, `rack_import.rs`); what they do to a chain is in `chain_edit.rs`.

use egui::{Pos2, Rect};

use crate::context::Item;
use crate::form::{measure, Face, Form};
use crate::multitrack::{bus_number, Levels, Slot, BUS, MASTER, WAVE};
use crate::shell::{r, Scene, View, P};
use crate::theme::*;

pub const ID: &str = "voice-chain";
pub const TAB_KEY: &str = "voiceChain.tab";
pub const IO_KEY: &str = "voiceChain.showIO";
pub const STARS_KEY: &str = "voicechain.favoritePresets";
pub const SLOTS: usize = 16;
const ROWS: &str = "vc:rows";
const ROW: f32 = 24.0;
/// How far a gain can be turned, in dB either way.
const GAIN: f32 = 24.0;
/// The Pre-render button while the effects still run live.
const PENDING: egui::Color32 = egui::Color32::from_rgb(0xe0, 0xa0, 0x30);

/// What the panel remembers besides the chains.
#[derive(Clone, Debug, Default)]
pub struct Panel {
    /// The Input, Output and Mix controls are hidden.
    pub hide_io: bool,
    /// The starred presets, by name.
    pub stars: Vec<String>,
    /// The preset picked last, for the star.
    pub last: Option<String>,
    /// Which side of the fader the effects are being moved to.
    pub(crate) moving: Option<bool>,
    /// The level that is held: which, where it was pressed and what it was there.
    pub(crate) held: Option<(Level, Pos2, Levels)>,
    /// How the pre-rendered file of the shown track is coming along: made or not, and in words.
    pub baked: Option<(bool, String)>,
    /// The track that is about, and when it was last asked.
    pub(crate) bake_asked: Option<(usize, std::time::Instant)>,
    /// A file is to be picked for presets.
    pub want: Option<Want>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Input,
    Output,
    Mix,
}

/// What a file of presets is wanted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    Save,
    Load,
    Racks,
}

/// Which of the sixteen numbered slots each effect of a chain sits in: the one it asked for, or the
/// one after the effect before it (`layout_slots` in `voice_chain.rs`).
pub fn places(chain: &[Slot]) -> Vec<usize> {
    let (mut next, n) = (0, chain.len().min(SLOTS));
    let mut out = Vec::with_capacity(n);
    for (k, s) in chain.iter().take(SLOTS).enumerate() {
        // Room is left for the effects still to come.
        let at = (SLOTS - (n - k)).min(next.max(s.at.map_or(next, |a| a as usize)));
        out.push(at);
        next = at + 1;
    }
    out
}

/// Where the parts under the list are, from the bottom of the panel up.
#[derive(Clone, Copy, Debug)]
struct Below {
    top: f32,
    input: f32,
    output: f32,
    scale: f32,
    mix: f32,
    apply: f32,
    tools: f32,
}

impl Below {
    fn of(body: Rect, io: bool, wave: bool, least: f32) -> Self {
        let io_high = if io { 90.0 } else { 0.0 };
        let wave_high = if wave { 82.0 } else { 0.0 };
        let high = 8.0 + io_high + wave_high + 28.0;
        let top = (body.max.y - high).max(least);
        let input = top + 10.0;
        let after = top + 8.0 + io_high;
        Self {
            top,
            input,
            output: input + 22.0,
            scale: input + 45.0,
            mix: input + 63.0,
            apply: after,
            tools: after + wave_high,
        }
    }
}

pub(crate) fn centred(f: &mut Form, b: Rect, text: &str, ink: egui::Color32) {
    let wide = measure(text, FONT_SIZE_SMALL, false);
    let x = b.center().x - wide * 0.5;
    f.text(
        r(x, b.min.y, x + wide + 2.0, b.max.y),
        text,
        FONT_SIZE_SMALL,
        ink,
        Face::Plain,
    );
}

/// A name in a box: cut off where the box ends.
fn boxed_icon(f: &mut Form, b: Rect, icon: &'static str, on: bool, act: &str) {
    f.fill(b, SURFACE_0);
    let dead = act.is_empty();
    f.edge(
        b,
        BORDER_STRONG.gamma_multiply(if dead { 0.45 } else { 1.0 }),
    );
    let ink = match (dead, on) {
        (true, _) => TEXT_FAINT.gamma_multiply(0.45),
        (_, true) => ACCENT,
        _ => TEXT_FAINT,
    };
    f.icon(b, icon, ink, act);
}

/// The tooltip of Pre-render Track while it is off.
const BAKE: &str = "Pre-render Track: play this track's clips and effects from a file, to take load off the processor. Your clips and effects stay as they are, and exports always use them.";

impl View {
    /// Pre-render Track, on or off.
    pub(crate) fn toggle_pre_render(&mut self, track: usize) {
        let Some(on) = self.tracks.get(track).map(|t| t.row.pre_render) else {
            return;
        };
        let label = if on {
            "Turn Pre-render Off"
        } else {
            "Pre-render Track"
        };
        self.vc.baked = None;
        self.vc.bake_asked = None;
        self.edit_rows(label, |k, r| {
            if k == track {
                r.pre_render = !on;
            }
        });
    }

    /// The effects can sit on either side of a fader: a track's or a bus's, not a clip's, the
    /// master's or the open file's.
    fn can_move(&self, track: usize) -> bool {
        let own = track != MASTER && track != WAVE;
        own && !self.clip_scope && self.scene != Scene::Waveform
    }

    /// What the button for that says.
    pub(crate) fn fader_hint(&self) -> &'static str {
        let levels = self.chain_target().and_then(|t| self.chain_of(t));
        if levels.is_some_and(|c| c.1.after) {
            "Effects after the fader: they hear the sound at the level and pan you set. Click to put them before it."
        } else {
            "Effects before the fader, as usual: moving the fader does not change what they hear. Click to put them after it."
        }
    }

    /// What the Pre-render button says when the pointer rests on it.
    pub(crate) fn bake_hint(&self) -> String {
        let track = self.chain_target().and_then(|t| self.tracks.get(t));
        match (track, &self.vc.baked) {
            (Some(t), Some((_, words))) if t.row.pre_render => words.clone(),
            (Some(t), None) if t.row.pre_render => "Pre-render is on".into(),
            _ => BAKE.into(),
        }
    }

    /// Now and then, while a track has Pre-render on: has a missing file made, and asks how it
    /// is coming along.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn bake_tick(&mut self) {
        if !self.tracks.iter().any(|t| t.row.pre_render) {
            if self.vc.bake_asked.take().is_some() {
                self.vc.baked = None;
                if let Ok(s) = self.session_on_disk(self.rate_now()) {
                    crate::prerender::look(&s);
                }
            }
            return;
        }
        let shown = self.chain_target().unwrap_or(MASTER);
        let again = std::time::Duration::from_millis(700);
        let asked = self.vc.bake_asked;
        if asked.is_some_and(|(t, at)| t == shown && at.elapsed() < again) {
            return;
        }
        self.vc.bake_asked = Some((shown, std::time::Instant::now()));
        let Ok(s) = self.session_on_disk(self.rate_now()) else {
            return;
        };
        crate::prerender::look(&s);
        let state = s.tracks.get(shown).map(|t| t.id);
        let state = state.and_then(|id| crate::prerender::state(&s, id));
        self.vc.baked = state.map(|s| s.said()).map(|s| (s.ready, s.words));
    }

    /// The panel is about the open file, whose chain is tried and then applied.
    fn chain_of_file(&self) -> bool {
        self.scene == Scene::Waveform
    }

    /// Why there is no chain to show.
    fn chain_why(&self) -> &'static str {
        match (self.chain_of_file(), self.clip_scope) {
            (true, _) => "Open a file in the Waveform editor to try a Voice Chain on it.",
            (_, true) if self.chosen_clips().len() > 1 => "Select one clip to see its effects.",
            (_, true) => "Select a clip to give it effects.",
            _ => "Add a track to the session to give it effects.",
        }
    }

    /// Whose chain it is, in words.
    fn chain_label(&self, track: usize) -> String {
        if track == WAVE {
            return "Preview on the open file".into();
        }
        let clip = self.selected_clip.filter(|_| self.clip_scope);
        if let Some(c) = clip.and_then(|(i, j)| self.tracks.get(i)?.clips.get(j)) {
            return format!("Clip: {}", c.name);
        }
        match bus_number(track) {
            _ if track == MASTER => "Master".into(),
            Some(b) => format!("Bus: {}", self.master.buses[b].name),
            None => format!("Track: {}", self.tracks[track].name),
        }
    }

    /// The row the Editor marks as the one whose effects the panel shows.
    pub(crate) fn marked_row(&self) -> Option<usize> {
        let shows = !self.clip_scope && self.scene == Scene::Multitrack && self.dock.is_front(ID);
        self.chain_target().filter(|_| shows)
    }

    pub(crate) fn chain_form(&self, f: &mut Form) {
        let wave = self.chain_of_file();
        let w = f.width();
        if !wave {
            let x = (w - 192.0) * 0.5;
            for (k, name) in ["Clip Effects", "Track Effects"].iter().enumerate() {
                let on = (k == 0) == self.clip_scope;
                let b = f.at(x + 96.0 * k as f32, 96.0, 23.0);
                let (fill, ink) = match (on, crate::skin::is_light()) {
                    (true, true) => (crate::skin::PICKED, crate::skin::ON_DARK),
                    (true, false) => (SURFACE_3, ACCENT),
                    _ => (SURFACE_0, TEXT_DIM),
                };
                f.fill(b, fill);
                f.edge(b, BORDER_STRONG);
                centred(f, b, name, ink);
                f.press(b, ["tab:clip", "tab:track"][k]);
            }
            f.gap(31.0);
        }
        let shown = self
            .chain_target()
            .and_then(|t| Some((t, self.chain_of(t)?)));
        let Some((track, (chain, levels, clip))) = shown else {
            f.gap(10.0);
            return f.note(self.chain_why());
        };
        let b = f.at(0.0, 46.0, 22.0);
        f.text(b, "Presets:", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let b = f.at(44.0, w - 44.0 - 85.0, 22.0);
        let name = self.preset_of.get(&track).filter(|_| clip.is_none());
        let shown = name.map_or("(Choose a preset)", String::as_str);
        f.fill(b, SURFACE_0);
        f.edge(b, BORDER_STRONG);
        let words = r(b.min.x + 9.0, b.min.y, b.max.x - 20.0, b.max.y);
        f.text(words, shown, FONT_SIZE_SMALL, TEXT, Face::Plain);
        let tip = r(b.max.x - 16.0, b.min.y, b.max.x - 4.0, b.max.y);
        f.text(tip, "\u{25be}", FONT_SIZE_SMALL, TEXT, Face::Plain);
        f.press(b, "presets:");
        let starred = |p: &String| self.vc.stars.contains(p);
        let gold = egui::Color32::from_rgb(0xd9, 0x9a, 0x1a);
        let icons = [
            ("vc0", "save:", !chain.is_empty(), TEXT_DIM),
            ("vc1", "delete:", self.has_own_presets(), TEXT_DIM),
            (
                "vc2",
                "star:",
                self.vc.last.is_some(),
                match self.vc.last.as_ref().is_some_and(starred) {
                    true => gold,
                    false => TEXT_DIM,
                },
            ),
        ];
        for (k, (icon, act, on, ink)) in icons.into_iter().enumerate() {
            let b = f.at(w - 80.0 + 28.0 * k as f32, 24.0, 22.0);
            let (ink, act) = if on { (ink, act) } else { (BORDER_STRONG, "") };
            f.icon(b, icon, ink, act);
        }
        f.gap(27.0);
        let several = self.tracks.len() > 1 || !self.master.buses.is_empty() || track == MASTER;
        if !wave && !self.clip_scope && several {
            let kind = match track {
                MASTER => "Master",
                t if t >= BUS => "Bus",
                _ => "Track",
            };
            let wide = measure(kind, FONT_SIZE_SMALL, false) + 6.0;
            let b = f.at(0.0, wide, 22.0);
            f.text(b, kind, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let b = f.at(wide, w - wide, 22.0);
            f.pick(b, self.chain_owner(), true, "list:vc-owners");
            f.gap(27.0);
        } else {
            let b = f.at(0.0, w, 18.0);
            let said = self.chain_label(track);
            f.text(b, &said, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            f.gap(22.0);
        }
        let (x0, x1) = (f.body.min.x - 8.0, f.body.max.x + 8.0);
        f.fill(r(x0, f.y, x1, f.y + 1.0), BORDER);
        f.gap(5.0);
        let below = Below::of(f.body, !self.vc.hide_io, wave, f.y + 80.0);
        let list = r(f.body.min.x, f.y, f.body.max.x, below.top);
        self.chain_rows(f, list, &chain, levels.on);
        f.edge(list, BORDER_STRONG);
        f.fill(r(x0, below.top + 5.0, x1, below.top + 6.0), BORDER);
        if !self.vc.hide_io {
            self.chain_levels(f, &below, levels);
        }
        if wave {
            f.y = below.apply;
            f.note("You hear this chain when you play the file. The file changes only when you apply it, and Undo takes it back.");
            f.y = below.apply + 54.0;
            let label = match self.selection {
                Some(_) => "Apply to Selection",
                None => "Apply to Whole File",
            };
            let b = f.at(0.0, 122.0, 22.0);
            f.main_button(b, label, levels.on && !chain.is_empty(), "apply:");
            let b = f.at(126.0, 92.0, 22.0);
            f.button(b, "Clear Preview", !chain.is_empty(), "clear:");
        }
        f.y = below.tools;
        let tools = [
            ("vc8", levels.on, "power:"),
            ("vc9", !self.vc.hide_io, "io:"),
            (
                "vc10",
                levels.after && self.can_move(track),
                if self.can_move(track) { "fader:" } else { "" },
            ),
        ];
        for (k, (icon, on, act)) in tools.into_iter().enumerate() {
            let b = f.at(28.0 * k as f32, 24.0, 22.0);
            boxed_icon(f, b, icon, on, act);
        }
        let b = f.at(84.0, 24.0, 22.0);
        match self.tracks.get(track) {
            Some(t) if t.row.pre_render => {
                f.fill(b, SURFACE_0);
                f.edge(b, BORDER_STRONG);
                let made = self.vc.baked.as_ref().is_some_and(|b| b.0);
                let ink = if made { ACCENT } else { PENDING };
                f.icon(b, "vc11", ink, "bake:");
            }
            Some(_) => boxed_icon(f, b, "vc11", false, "bake:"),
            None => boxed_icon(f, b, "vc11", false, ""),
        }
        f.gap(24.0);
    }

    fn chain_rows(&self, f: &mut Form, list: Rect, chain: &[Slot], on: bool) {
        f.fill(list, SURFACE_0);
        let at = places(chain);
        let scroll = self.small.scroll.get(ROWS).copied().unwrap_or(0.0);
        let after = f.y;
        // Where a held effect would go, and the row under the pointer.
        let over = self.small.over.filter(|o| list.contains(*o));
        let shift = scroll.min((SLOTS as f32 * ROW - list.height()).max(0.0));
        f.pane(ROWS, list, 0.0, scroll, |f| {
            let w = f.width();
            for i in 0..SLOTS {
                let line = f.at(0.0, w, ROW);
                let seen = line.translate(egui::vec2(0.0, -shift));
                // With its menu open a slot stays lit; else the one under the pointer is.
                let under = match &self.context {
                    Some(c) => c.target == "voice-slot" && self.chain_free == Some(i),
                    None => over.is_some_and(|o| (seen.min.y..seen.max.y).contains(&o.y)),
                };
                let n = at.iter().position(|p| *p == i);
                let slot = n.map(|n| &chain[n]);
                let picked = n.is_some() && n == self.chain_slot;
                if picked {
                    f.fill(line, SURFACE_3);
                }
                let number = r(line.min.x, line.min.y, line.min.x + 22.0, line.max.y);
                f.fill(number, SURFACE_1);
                let ink = if picked { TEXT } else { TEXT_FAINT };
                centred(f, number, &(i + 1).to_string(), ink);
                f.press(line, &format!("slot:{i}"));
                let arrow = f.at(w - 22.0, 22.0, ROW);
                if let (Some(n), Some(s)) = (n, slot) {
                    let mut power = f.at(24.0, 20.0, 20.0);
                    power = power.translate(egui::vec2(0.0, 1.5));
                    let green = egui::Color32::from_rgb(0x5f, 0xd3, 0x8d);
                    f.fill(power, SURFACE_3);
                    f.edge(power, if s.enabled { green } else { BORDER_STRONG });
                    let ink = if s.enabled { green } else { TEXT_FAINT };
                    f.icon(power, "vc3", ink, &format!("on:{n}"));
                    let tools = under || picked;
                    let end = if tools { w - 70.0 } else { w - 26.0 };
                    let name = slot_label(&s.effect);
                    let b = f.at(50.0, end - 50.0, ROW);
                    let ink = match (s.enabled, on) {
                        (true, true) => TEXT,
                        _ => TEXT_FAINT,
                    };
                    f.text(b, &name, FONT_SIZE_SMALL, ink, Face::Plain);
                    if !s.enabled {
                        let wide = measure(&name, FONT_SIZE_SMALL, false).min(end - 50.0);
                        let y = b.center().y;
                        f.fill(r(b.min.x, y, b.min.x + wide, y + 1.0), TEXT_FAINT);
                    }
                    if tools {
                        let acts = [("vc-gear", "edit"), ("bc-remove", "remove")];
                        for (k, (icon, act)) in acts.into_iter().enumerate() {
                            let b = f.at(w - 68.0 + 22.0 * k as f32, 20.0, 18.0);
                            let b = b.translate(egui::vec2(0.0, 2.5));
                            f.fill(b, SURFACE_0);
                            f.edge(b, BORDER_STRONG);
                            f.icon(b, icon, TEXT, &format!("{act}:{n}"));
                        }
                    }
                } else if under {
                    let b = f.at(30.0, w - 60.0, ROW);
                    let words = "Add effect\u{2026}";
                    f.text(b, words, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
                }
                f.press(arrow, &format!("menu:{i}"));
                let c = arrow.center();
                let tip = r(c.x - 4.0, arrow.min.y, c.x + 8.0, arrow.max.y);
                f.text(tip, "\u{25b8}", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
                let edge = f.at(0.0, w, ROW);
                f.fill(
                    r(edge.min.x, edge.max.y - 1.0, edge.max.x, edge.max.y),
                    BORDER,
                );
                let x = edge.min.x + 22.0;
                f.fill(r(x, edge.min.y, x + 1.0, edge.max.y), BORDER);
                let x = edge.max.x - 22.0;
                f.fill(r(x, edge.min.y, x + 1.0, edge.max.y), BORDER);
                if self.slot_drag.is_some_and(|d| d.1 == i && Some(d.0) != n) {
                    let top = r(edge.min.x, edge.min.y, edge.max.x, edge.min.y + 2.0);
                    f.fill(top, ACCENT);
                }
                f.gap(ROW);
            }
        });
        f.y = after;
    }

    fn chain_levels(&self, f: &mut Form, at: &Below, l: Levels) {
        let w = f.width();
        let rows = [
            (at.input, "Input:", l.input_db, "input"),
            (at.output, "Output:", l.output_db, "output"),
        ];
        for (y, name, db, key) in rows {
            f.y = y;
            let b = f.at(0.0, 46.0, 20.0);
            f.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            // The knob is drawn over the panel; here it only takes the press.
            f.press(f.at(50.0, 20.0, 20.0), &format!("knob:{key}"));
            let b = f.at(74.0, 56.0, 20.0);
            f.number(b, &format!("{db:.1} dB"), &format!("number:{key}"));
        }
        f.y = at.scale;
        let b = f.at(74.0, 56.0, 14.0);
        f.text(b, "dB", FONT_SIZE_SMALL, TEXT, Face::Plain);
        let range = self.board.manner.range;
        let ticks: &[f32] = match range {
            v if v >= 96.0 => &[-96.0, -72.0, -48.0, -24.0, 0.0],
            v if v <= 24.0 => &[-24.0, -18.0, -12.0, -6.0, 0.0],
            _ => &[-48.0, -36.0, -24.0, -12.0, 0.0],
        };
        let (a, b) = (134.0, w - 2.0);
        for t in ticks.iter().filter(|t| **t >= -range) {
            let x = a + (b - a) * (1.0 + t / range);
            let text = format!("{t}");
            // Each number ends where its level is.
            let wide = measure(&text, 10.0, false);
            let at = f.at(x - wide, wide + 2.0, 16.0);
            f.text(at, &text, 10.0, TEXT_FAINT, Face::Plain);
        }
        f.y = at.mix;
        let words = [
            (0.0, 26.0, "Mix:", TEXT_DIM),
            (50.0, 22.0, "Dry", TEXT_FAINT),
        ];
        for (x, wide, text, ink) in words {
            let b = f.at(x, wide, 20.0);
            f.text(b, text, FONT_SIZE_SMALL, ink, Face::Plain);
        }
        let b = f.at(74.0, w - 74.0 - 82.0, 20.0);
        f.thin_slide(b, l.mix, "knob:mix");
        let b = f.at(w - 78.0, 24.0, 20.0);
        f.text(b, "Wet", FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
        let b = f.at(w - 52.0, 52.0, 20.0);
        f.number(b, &format!("{:.0} %", l.mix * 100.0), "number:mix");
    }

    /// The knobs and the level bars, which go over what the form describes.
    pub(crate) fn chain_over(&self, p: &P, rect: Rect) {
        let form = self.small_form(ID, rect);
        let levels = self.chain_target().and_then(|t| self.chain_of(t));
        let Some((_, levels, _)) = levels else { return };
        let bars = self.chain_bars();
        for (k, (key, db)) in [("input", levels.input_db), ("output", levels.output_db)]
            .into_iter()
            .enumerate()
        {
            let Some(b) = form.hits_of(&format!("knob:{key}")) else {
                return;
            };
            let c = b.center();
            let hot = self.small.over.is_some_and(|o| b.contains(o));
            let edge = egui::Stroke::new(1.1, if hot { ACCENT } else { BORDER_STRONG });
            p.p.circle(c, 7.9, SURFACE_3, edge);
            let a = (db / GAIN * 135.0).to_radians();
            let tip = c + egui::vec2(a.sin(), -a.cos()) * 6.4;
            p.p.line_segment([c, tip], egui::Stroke::new(1.5, TEXT));
            let area = r(
                b.min.x + 84.0,
                b.min.y + 2.0,
                form.body.max.x - 2.0,
                b.max.y - 2.0,
            );
            let m = self.board.manner;
            for n in 0..2 {
                let y = area.min.y + 1.0 + n as f32 * 8.0;
                let b = r(area.min.x, y, area.max.x, y + 6.0);
                p.rect(b, SURFACE_0);
                let Some(bars) = bars else { continue };
                let share = |v| crate::meters::share(v, -m.range);
                crate::meters::bar(p, b, bars[k * 2 + n], m, false, share);
            }
        }
    }

    /// The levels going into and coming out of the chain that is shown. Clips are not metered.
    fn chain_bars(&self) -> Option<[crate::meters::Level; 4]> {
        let t = self.chain_target()?;
        match bus_number(t) {
            _ if t == WAVE => Some(self.board.wave_chain),
            _ if t == MASTER => Some(self.board.master_chain),
            Some(n) => self.board.bus_chains.get(n).copied(),
            None if self.clip_scope => None,
            None => self.board.track_chains.get(t).copied(),
        }
    }

    pub(crate) fn chain_owners(&self) -> Vec<(String, String)> {
        let many = |c: &[Slot]| match c.len() {
            0 => String::new(),
            n => format!(" ({n})"),
        };
        let head = |t: &str| (t.to_string(), String::new());
        let mut out = vec![head("Tracks")];
        for (i, t) in self.tracks.iter().enumerate() {
            out.push((
                format!("{}{}", t.name, many(&t.chain)),
                format!("owner:{i}"),
            ));
        }
        if !self.master.buses.is_empty() {
            out.push(head("Buses"));
        }
        for (b, bus) in self.master.buses.iter().enumerate() {
            let name = format!("{}{}", bus.name, many(&bus.chain));
            out.push((name, format!("owner:{}", BUS + b)));
        }
        let name = format!("Master{}", many(&self.master.chain));
        out.push((name, format!("owner:{MASTER}")));
        out
    }

    pub(crate) fn chain_act(&mut self, act: &str, at: Pos2) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let n = rest.parse::<usize>().ok();
        let Some(track) = self.chain_target() else {
            if what == "tab" {
                self.chain_tab(rest == "clip");
            }
            return;
        };
        let now = self.chain_of(track);
        match (what, n) {
            ("tab", _) => self.chain_tab(rest == "clip"),
            ("owner", Some(t)) => self.pick_owner(t),
            ("presets", _) => self.open_context("vc-presets", self.under_act(act)),
            ("save", _) => {
                let key = "prompt:preset-name";
                let title = "Save Voice Chain Preset";
                self.ask_text(key, title, "Preset name", "Save", String::new());
            }
            ("delete", _) => self.open_context("vc-delete", self.under_act(act)),
            ("star", _) => {
                if let Some(p) = self.vc.last.clone() {
                    self.vc.stars = crate::effect_ui::toggle_favorite(&self.vc.stars, &p);
                    let v = serde_json::json!(self.vc.stars);
                    self.save_value(STARS_KEY, v);
                }
            }
            ("on", Some(n)) => {
                let mut chain = now.map(|c| c.0).unwrap_or_default();
                if let Some(s) = chain.get_mut(n) {
                    s.enabled = !s.enabled;
                    self.set_chain(track, chain);
                }
            }
            ("remove", Some(n)) => {
                let mut chain = now.map(|c| c.0).unwrap_or_default();
                if n < chain.len() {
                    chain.remove(n);
                    self.chain_slot = None;
                    self.set_chain(track, chain);
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            ("edit", Some(n)) => {
                self.chain_slot = Some(n);
                self.open_slot_settings(track, n);
            }
            ("slot", Some(i)) => {
                let chain = now.map(|c| c.0).unwrap_or_default();
                match places(&chain).iter().position(|p| *p == i) {
                    // A press picks the slot; letting go on the same row opens its settings, on
                    // another row moves it there.
                    Some(n) => {
                        self.chain_slot = Some(n);
                        self.slot_drag = Some((n, i));
                    }
                    None => {
                        self.chain_free = Some(i);
                        self.chain_slot = None;
                        self.open_context("voice-slot", at);
                    }
                }
            }
            ("menu", Some(i)) => {
                self.chain_menu(i, self.under_act(act));
            }
            ("knob", _) => {
                let which = match rest {
                    "input" => Level::Input,
                    "output" => Level::Output,
                    _ => Level::Mix,
                };
                let levels = now.map_or_else(Default::default, |c| c.1);
                self.vc.held = Some((which, at, levels));
                self.levels_drag = Some((track, levels));
                if which == Level::Mix {
                    self.chain_held(at);
                }
            }
            ("apply", _) => self.apply_wave_chain(),
            ("clear", _) => self.set_chain(WAVE, Vec::new()),
            ("power", _) => {
                let mut l = now.map_or_else(Default::default, |c| c.1);
                l.on = !l.on;
                self.set_levels(track, l);
            }
            ("fader", _) if self.can_move(track) => {
                let after = now.is_some_and(|c| c.1.after);
                self.effects_after(track, !after);
            }
            ("bake", _) => self.toggle_pre_render(track),
            ("io", _) => {
                self.vc.hide_io = !self.vc.hide_io;
                let v = serde_json::json!(!self.vc.hide_io);
                self.save_value(IO_KEY, v);
            }
            _ => {}
        }
    }

    pub(crate) fn chain_tab(&mut self, clip: bool) {
        self.clip_scope = clip;
        self.chain_slot = None;
        let v = serde_json::json!(if clip { "clip" } else { "track" });
        self.save_value(TAB_KEY, v);
    }

    /// The corner a menu of the control that does `act` hangs from.
    fn under_act(&self, act: &str) -> Pos2 {
        let (w, h) = self.size;
        let form = self.small_form(ID, self.dock.rect(w, h, ID));
        let b = form.hits_of(act).unwrap_or(form.body);
        egui::pos2(b.min.x, b.max.y)
    }

    /// The menu of numbered slot `i`, with an effect in it or not.
    fn chain_menu(&mut self, i: usize, at: Pos2) {
        let chain = self.chain_target().and_then(|t| self.chain_of(t));
        let chain = chain.map(|c| c.0).unwrap_or_default();
        self.chain_free = Some(i);
        self.chain_slot = places(&chain).iter().position(|p| *p == i);
        self.open_context("voice-slot", at);
    }

    /// A right press on a slot opens its menu there.
    pub(crate) fn chain_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) || at.y < rect.min.y + 24.0 {
            return false;
        }
        if let Some(i) = self.chain_row_at(at) {
            self.chain_menu(i, at);
        }
        true
    }

    /// The numbered slot under `at`.
    pub(crate) fn chain_row_at(&self, at: Pos2) -> Option<usize> {
        let (w, h) = self.size;
        let form = self.small_form(ID, self.dock.rect(w, h, ID));
        let list = form.panes.iter().find(|p| p.id == ROWS)?.rect;
        let on = |i: &usize| {
            let row = form.hits_of(&format!("slot:{i}"));
            row.is_some_and(|b| b.contains(at))
        };
        list.contains(at).then(|| (0..SLOTS).find(on)).flatten()
    }

    /// The held level follows the pointer.
    pub(crate) fn chain_held(&mut self, at: Pos2) -> bool {
        let (Some((track, _)), Some((which, from, was))) = (self.levels_drag, self.vc.held) else {
            return false;
        };
        if which == Level::Mix {
            let (w, h) = self.size;
            let form = self.small_form(ID, self.dock.rect(w, h, ID));
            let Some(b) = form.hits_of("knob:mix") else {
                return true;
            };
            let share = ((at.x - b.min.x - 6.0) / (b.width() - 12.0)).clamp(0.0, 1.0);
            self.levels_live(track, |l| l.mix = (share * 100.0).round() / 100.0);
        } else {
            let step = match (self.ctrl, self.shift) {
                (true, _) => 0.04,
                (_, true) => 0.8,
                _ => 0.2,
            };
            let by = ((from.y - at.y) + (at.x - from.x)) * step;
            let turned = |v: f32| ((v + by) * 10.0).round() / 10.0;
            self.levels_live(track, |l| match which {
                Level::Input => l.input_db = turned(was.input_db).clamp(-GAIN, GAIN),
                _ => l.output_db = turned(was.output_db).clamp(-GAIN, GAIN),
            });
        }
        self.preset_of.remove(&track);
        self.push_chain(track);
        true
    }

    /// A double press on a knob is 0 dB, and on the Mix slider all of the effect.
    pub(crate) fn chain_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) {
            return false;
        }
        let act = self.small_form(ID, rect).hit(at).unwrap_or_default();
        let Some(key) = act.strip_prefix("knob:") else {
            return false;
        };
        let home = if key == "mix" { "100" } else { "0" };
        self.chain_typed(key, home);
        true
    }

    /// The wheel over a gain turns it by half a dB. False anywhere else.
    pub(crate) fn chain_wheel(&mut self, rect: Rect, at: Pos2, up: bool) -> bool {
        let act = self.small_form(ID, rect).hit(at).unwrap_or_default();
        let key = act.split_once(':').map_or("", |a| a.1);
        let now = self.chain_target().and_then(|t| self.chain_of(t));
        let Some((_, l, _)) = now else { return false };
        let step = if up { 0.5 } else { -0.5 };
        let to = match key {
            "input" => l.input_db + step,
            "output" => l.output_db + step,
            _ => return false,
        };
        self.chain_typed(key, &to.to_string());
        true
    }

    /// A level that was typed.
    pub(crate) fn chain_typed(&mut self, key: &str, text: &str) {
        let (Some(track), Some(v)) = (
            self.chain_target(),
            crate::dial_input::parse_number(text).map(|v| v as f32),
        ) else {
            return;
        };
        let Some((_, mut l, _)) = self.chain_of(track) else {
            return;
        };
        match key {
            "input" => l.input_db = v.clamp(-GAIN, GAIN),
            "output" => l.output_db = v.clamp(-GAIN, GAIN),
            _ => l.mix = (v / 100.0).clamp(0.0, 1.0),
        }
        self.set_levels(track, l);
    }

    /// The held effect is over another slot.
    pub(crate) fn chain_dragged(&mut self, at: Pos2) -> bool {
        let Some((n, was)) = self.slot_drag else {
            return false;
        };
        let to = self.chain_row_at(at).unwrap_or(was);
        self.slot_drag = Some((n, to));
        true
    }

    /// The held effect is let go: on its own row its settings open, on another it moves there, and
    /// on a header's effects a copy goes to that track.
    pub(crate) fn chain_dropped(&mut self, w: f32, h: f32, at: Pos2) {
        let (Some((n, to)), Some(track)) = (self.slot_drag.take(), self.chain_target()) else {
            return;
        };
        let chain = self.chain_of(track).map(|c| c.0).unwrap_or_default();
        let Some(slot) = chain.get(n).cloned() else {
            return;
        };
        if self.chain_onto_header(w, h, at, &slot) {
            return;
        }
        let moved = places(&chain).get(n) != Some(&to);
        if moved {
            self.move_effect(track, n, to);
        }
        #[cfg(all(feature = "media", not(test)))]
        if !moved && self.chain_row_at(at) == Some(to) {
            self.open_slot_settings(track, n);
        }
    }

    /// Alt+Up and Alt+Down move the picked effect along the chain.
    pub(crate) fn chain_key(&mut self, press: &crate::keys::Press) -> bool {
        let up = match press.key.as_str() {
            "ArrowUp" => true,
            "ArrowDown" => false,
            _ => return false,
        };
        let (Some(n), Some(track)) = (self.chain_slot, self.chain_target()) else {
            return false;
        };
        if !press.alt || press.ctrl || !self.chain_focus || !self.dock.is_front(ID) {
            return false;
        }
        let mut chain = self.chain_of(track).map(|c| c.0).unwrap_or_default();
        let to = if up { n.checked_sub(1) } else { Some(n + 1) };
        if let Some(to) = to.filter(|t| *t < chain.len()) {
            let slot = chain.remove(n);
            chain.insert(to, slot);
            self.chain_slot = Some(to);
            self.set_chain(track, chain);
        }
        true
    }

    fn has_own_presets(&self) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        return !self.user_presets.is_empty();
        #[cfg(not(all(feature = "media", not(test))))]
        false
    }

    /// What was kept from before: the tab, the levels shown or not, and the starred presets.
    pub fn chain_kept(&mut self) {
        self.clip_scope = self.saved_value(TAB_KEY) == "clip";
        self.vc.hide_io = self.saved_value(IO_KEY) == false;
        let stars = self.saved_value(STARS_KEY);
        let all = stars.as_array().into_iter().flatten();
        self.vc.stars = all.filter_map(|s| s.as_str().map(str::to_string)).collect();
    }

    pub(crate) fn chain_delete_rows(&self) -> Vec<Item> {
        #[cfg(all(feature = "media", not(test)))]
        {
            let row = |p: &crate::presets::Preset| {
                let label = format!("Delete \"{}\"", p.name);
                Item::new(&label, &format!("vc:gone:{}", p.name))
            };
            self.user_presets.iter().map(row).collect()
        }
        #[cfg(not(all(feature = "media", not(test))))]
        Vec::new()
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    fn move_effect(&mut self, _: usize, _: usize, _: usize) {}
    fn chain_onto_header(&mut self, _: f32, _: f32, _: Pos2, _: &Slot) -> bool {
        false
    }
}

/// The name an effect is shown by in a slot: the app's own name for it, or its id when the build
/// has no effect list.
pub(crate) fn slot_label(effect: &str) -> String {
    #[cfg(all(feature = "media", not(test)))]
    if let Some(n) = crate::chain::effect_name(effect) {
        return n.to_string();
    }
    #[cfg(all(feature = "media", not(test)))]
    if crate::plugins::is_plugin(effect) {
        return "Plug-in not installed".into();
    }
    effect.trim_start_matches("altaudio.").replace('_', " ")
}
