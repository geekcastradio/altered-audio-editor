// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Mixer tab (`src/panels/mixer`): a strip for each track and bus with its output, sends, pan,
//! buttons, fader and meter, and the master's. Fader travel and routing rules are the app's own
//! (`fader.rs`, `mix_routing.rs`).

use crate::dials::Dial;
use crate::fader::{db_to_fader, fader_to_db, format_db};
use crate::meters::Level;
use crate::multitrack::MASTER;
use crate::shell::{layout, r, Scene, View, P};
use crate::theme::*;
use egui::{pos2, Align2, Color32, FontId, Pos2, Rect};

pub const BUS_NAME_PROMPT: &str = "prompt:bus-name";
/// From one strip's left edge to the next.
const STEP: f32 = 94.0;
const WIDE: f32 = 92.0;
/// What a send adds to a strip, with the gap under it.
const SEND_HIGH: f32 = 29.0;

/// Whose strip it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Track(usize),
    Bus(usize),
    Master,
}

/// A send as its strip shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Send {
    pub id: String,
    pub bus: String,
    pub level: f32,
    pub pre: bool,
    pub on: bool,
}

/// What a strip shows that the window's tracks and buses do not hold.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Routing {
    /// Its id in the session.
    pub id: String,
    pub sends: Vec<Send>,
    /// The buses it can go to without a loop: id and name.
    pub choices: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub enum Drag {
    /// A fader or pan: its value when it was picked up and where the pointer was.
    Dial {
        dial: Dial,
        from: f32,
        start: Pos2,
        /// Held by its handle, so it does not jump to the pointer.
        cap: bool,
    },
    Send {
        who: Who,
        n: usize,
        from: f32,
        x: f32,
    },
}

/// What the Mixer remembers while the window is open.
#[derive(Clone, Debug, Default)]
pub struct Mixer {
    pub scroll: f32,
    pub tracks: Vec<Routing>,
    pub buses: Vec<Routing>,
    /// The mix runs ahead of the speakers, so track and bus faders are heard late.
    pub routed: bool,
    pub drag: Option<Drag>,
    /// The fader the wheel is moving in a take, and when it last turned.
    #[cfg_attr(any(test, not(feature = "media")), allow(dead_code))]
    pub(crate) wheel: Option<(Dial, std::time::Instant)>,
    /// The bus being renamed.
    pub(crate) naming: Option<usize>,
    /// What the routing was read from.
    #[cfg_attr(any(test, not(feature = "media")), allow(dead_code))]
    key: String,
}

/// Where a strip's parts are.
#[derive(Clone, Debug)]
pub struct Places {
    pub card: Rect,
    pub name: Rect,
    /// The output list, or the master's MONO button.
    pub out: Rect,
    /// Each send's on light, name, pre-fader and remove buttons, and level.
    pub sends: Vec<[Rect; 5]>,
    pub add: Rect,
    pub pan: Rect,
    /// M, S, MO and R.
    pub buttons: [Rect; 4],
    pub fader: Rect,
    pub meter: Rect,
}

/// Where the parts of a strip at `x` are. `third` is what stands under the sends: a list to add
/// one, a note that there are no buses, or nothing.
fn places(editor: Rect, x: f32, sends: usize, third: Third, master: bool) -> Places {
    let top = editor.min.y + 28.0;
    let bottom = editor.max.y - 8.0;
    let line = |y: f32, h: f32| r(x + 6.0, y, x + 88.0, y + h);
    let mut y = top + 49.0;
    let rows = (0..sends)
        .map(|_| {
            let row = |a: f32, b: f32| r(x + a, y, x + b, y + 14.0);
            let parts = [
                row(6.0, 19.0),
                row(20.0, 60.0),
                row(61.0, 74.0),
                row(75.0, 88.0),
                line(y + 15.0, 12.0),
            ];
            y += SEND_HIGH;
            parts
        })
        .collect();
    let add = line(y, 18.0);
    let pan_top = match third {
        Third::Add => y + 24.0,
        Third::Hint => y + 21.0,
        Third::Nothing => y + 4.0,
    };
    let button = |k: usize| {
        let left = x + [2.0, 24.0, 46.0, 70.0][k];
        let wide = if k == 2 { 22.0 } else { 20.0 };
        r(left, pan_top + 29.0, left + wide, pan_top + 45.0)
    };
    let (from, to) = match master {
        true => (top + 54.0, bottom - 26.0),
        false => (pan_top + 52.0, bottom - 24.0),
    };
    let to = to.max(from + 40.0);
    let left = if master { x + 56.0 } else { x + 59.0 };
    Places {
        card: r(x, top, x + WIDE, bottom),
        name: r(x, top, x + WIDE, top + 28.0),
        out: line(top + 31.0, 16.0),
        sends: rows,
        add,
        pan: r(x + 10.0, pan_top, x + 82.0, pan_top + 22.0),
        buttons: [0, 1, 2, 3].map(button),
        fader: r(x + 30.0, from, x + 53.0, to),
        meter: r(left, from, left + 11.0, to),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Third {
    Add,
    Hint,
    Nothing,
}

pub(crate) const BAR: &str = "mixer";

impl View {
    /// The strips in order: tracks that show, then buses.
    pub fn mixer_strips(&self) -> Vec<Who> {
        let tracks = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.row.hidden)
            .map(|(i, _)| Who::Track(i));
        tracks
            .chain((0..self.master.buses.len()).map(Who::Bus))
            .collect()
    }

    pub(crate) fn mixer_routing(&self, who: Who) -> Option<&Routing> {
        match who {
            Who::Track(i) => self.mixer.tracks.get(i),
            Who::Bus(b) => self.mixer.buses.get(b),
            Who::Master => None,
        }
    }

    /// Where the parts of a strip are, scrolled as the strips are now.
    pub fn mixer_places(&self, editor: Rect, who: Who) -> Option<Places> {
        if who == Who::Master {
            let x = editor.max.x - 102.0;
            return Some(places(editor, x, 0, Third::Nothing, true));
        }
        let n = self.mixer_strips().iter().position(|w| *w == who)?;
        let x = editor.min.x + 4.0 + n as f32 * STEP - self.mixer.scroll;
        let routing = self.mixer_routing(who);
        let third = match routing {
            Some(r) if !r.choices.is_empty() => Third::Add,
            _ if self.master.buses.is_empty() => Third::Hint,
            _ => Third::Nothing,
        };
        let sends = routing.map_or(0, |r| r.sends.len());
        Some(places(editor, x, sends, third, false))
    }

    /// Where the strips that scroll show.
    fn mixer_area(editor: Rect) -> Rect {
        r(
            editor.min.x,
            editor.min.y + 24.0,
            editor.max.x - 106.0,
            editor.max.y,
        )
    }

    /// The scroll bar under the strips, when there are more than fit.
    pub(crate) fn mixer_bar(&self, editor: Rect) -> Option<crate::scroll_bars::Bar> {
        let most = self.mixer_most(editor);
        (most > 0.0).then(|| crate::scroll_bars::Bar {
            id: BAR.into(),
            rect: Self::mixer_area(editor),
            most,
            now: self.mixer.scroll,
            flat: true,
        })
    }

    fn mixer_most(&self, editor: Rect) -> f32 {
        let long = self.mixer_strips().len() as f32 * STEP + 6.0;
        (long - Self::mixer_area(editor).width()).max(0.0)
    }

    /// The strip under `at`.
    pub(crate) fn mixer_under(&self, editor: Rect, at: Pos2) -> Option<(Who, Places)> {
        let master = self.mixer_places(editor, Who::Master)?;
        if master.card.contains(at) {
            return Some((Who::Master, master));
        }
        if !Self::mixer_area(editor).contains(at) {
            return None;
        }
        self.mixer_strips().into_iter().find_map(|who| {
            let p = self.mixer_places(editor, who)?;
            p.card.contains(at).then_some((who, p))
        })
    }

    fn mixer_select(&mut self, who: Who) {
        self.selected_bus = None;
        match who {
            Who::Track(i) => self.selected_track = Some(i),
            Who::Bus(b) => {
                self.selected_track = None;
                self.selected_clip = None;
                self.selected_bus = Some(b);
            }
            Who::Master => {
                self.selected_track = Some(MASTER);
                self.clip_scope = false;
            }
        }
        self.chain_slot = None;
    }

    fn mixer_dials(who: Who) -> (Dial, Option<Dial>) {
        match who {
            Who::Track(i) => (Dial::Volume(i), Some(Dial::Pan(i))),
            Who::Bus(b) => (Dial::BusVolume(b), Some(Dial::BusPan(b))),
            Who::Master => (Dial::Master, None),
        }
    }

    /// A press on the Mixer.
    pub(crate) fn mixer_pressed(&mut self, w: f32, h: f32, at: Pos2) {
        let Some((who, p)) = self.mixer_under(layout(w, h).editor, at) else {
            return;
        };
        let (volume, pan) = Self::mixer_dials(who);
        if p.fader.contains(at) {
            self.mixer_select(who);
            let from = volume.get(&self.tracks, &self.master).unwrap_or(0.0);
            let cap = (cap_y(p.fader, from) - at.y).abs() <= 6.0;
            self.mixer.drag = Some(Drag::Dial {
                dial: volume,
                from,
                start: at,
                cap,
            });
            #[cfg(all(feature = "media", not(test)))]
            self.auto_control(volume, crate::auto_take::Phase::Grab);
            if !cap {
                self.mixer_dragged(w, h, at, false);
            }
            return;
        }
        if who == Who::Master {
            self.mixer_select(who);
            if p.out.contains(at) {
                self.press_master_mono();
            }
            return;
        }
        if let Some(k) = p.buttons.iter().position(|b| b.contains(at)) {
            match (who, k) {
                (Who::Track(i), k) => self.press_toggle(i, [0, 1, 3, 2][k]),
                (Who::Bus(b), k) if k < 3 => self.press_bus(b, k),
                _ => {}
            }
            return;
        }
        let pan = pan.filter(|_| !self.in_room());
        if let (true, Some(dial)) = (p.pan.contains(at), pan) {
            self.mixer_select(who);
            self.mixer.drag = Some(Drag::Dial {
                dial,
                from: dial.get(&self.tracks, &self.master).unwrap_or(0.0),
                start: at,
                cap: true,
            });
            #[cfg(all(feature = "media", not(test)))]
            self.auto_control(dial, crate::auto_take::Phase::Grab);
            return;
        }
        let choices = self
            .mixer_routing(who)
            .map(|r| r.choices.clone())
            .unwrap_or_default();
        let (kind, n) = match who {
            Who::Track(i) => ("", i),
            Who::Bus(b) => ("bus", b),
            Who::Master => return,
        };
        if p.out.contains(at) {
            let mut rows = vec![
                ("To Master".to_string(), format!("{kind}out:{n}:")),
                (
                    "To None (not in the mix)".to_string(),
                    format!("{kind}out:{n}:none"),
                ),
            ];
            let to = |(id, name): &(String, String)| {
                (format!("To {name}"), format!("{kind}out:{n}:{id}"))
            };
            rows.extend(choices.iter().map(to));
            let from = Rect::from_min_size(p.out.min, egui::vec2(172.0, p.out.height()));
            self.small.list = Some((crate::row_press::ID, from, rows));
            return;
        }
        if self.sends_pressed(who, &p.sends, p.add, at) {
            return;
        }
        self.mixer_select(who);
    }

    /// A press on the sends of a strip or a header. False when it is on none of their parts.
    pub(crate) fn sends_pressed(
        &mut self,
        who: Who,
        boxes: &[[Rect; 5]],
        add: Rect,
        at: Pos2,
    ) -> bool {
        for (k, s) in boxes.iter().enumerate() {
            if s[4].contains(at) {
                let level = self
                    .mixer_routing(who)
                    .and_then(|r| r.sends.get(k))
                    .map(|s| s.level);
                self.mixer.drag = Some(Drag::Send {
                    who,
                    n: k,
                    from: level.unwrap_or(0.0),
                    x: at.x,
                });
                return true;
            }
            if let Some(part) = [0, 2, 3].into_iter().find(|i| s[*i].contains(at)) {
                self.press_send(who, k, part);
                return true;
            }
        }
        let (kind, n) = match who {
            Who::Track(i) => ("", i),
            Who::Bus(b) => ("bus", b),
            Who::Master => return false,
        };
        let choices = self.mixer_routing(who).map(|r| r.choices.clone());
        let choices = choices.unwrap_or_default();
        if choices.is_empty() || !add.contains(at) {
            return false;
        }
        let rows = choices
            .iter()
            .map(|(id, name)| (name.clone(), format!("{kind}send:{n}:{id}")))
            .collect();
        let from = Rect::from_min_size(add.min, egui::vec2(150.0, add.height()));
        self.small.list = Some((crate::row_press::ID, from, rows));
        true
    }

    pub(crate) fn send_to_zero(&mut self, who: Who, n: usize) {
        self.mixer.drag = None;
        self.change_send(who, n, "Send Level", serde_json::json!({"level_db": 0}));
    }

    /// The pointer moved while a fader, pan or send level is held. False when none is.
    pub(crate) fn mixer_dragged(&mut self, w: f32, h: f32, at: Pos2, fine: bool) -> bool {
        let editor = layout(w, h).editor;
        match self.mixer.drag.clone() {
            None => return false,
            Some(Drag::Dial {
                dial: dial @ (Dial::Pan(_) | Dial::BusPan(_)),
                from,
                start,
                ..
            }) => {
                let by = (at.x - start.x) * if fine { 0.25 } else { 1.0 };
                self.mixer_set(dial, (from + by).round().clamp(-100.0, 100.0));
            }
            Some(Drag::Dial {
                dial,
                from,
                start,
                cap,
            }) => {
                let who = match dial {
                    Dial::Volume(i) => Who::Track(i),
                    Dial::BusVolume(b) => Who::Bus(b),
                    _ => Who::Master,
                };
                let Some(p) = self.mixer_places(editor, who) else {
                    return true;
                };
                let high = p.fader.height();
                let place = match cap || fine {
                    true => {
                        let by = (at.y - start.y) / high * if fine { 0.2 } else { 1.0 };
                        db_to_fader(f64::from(from)) - f64::from(by)
                    }
                    false => 1.0 - f64::from((at.y - p.fader.min.y) / high),
                };
                self.mixer_set(dial, fader_to_db(place) as f32);
            }
            Some(Drag::Send { who, n, from, x }) => {
                let by = (at.x - x) * if fine { 0.05 } else { 0.25 };
                let to = (((from + by) * 10.0).round() / 10.0).clamp(-60.0, 12.0);
                let list = match who {
                    Who::Track(i) => self.mixer.tracks.get_mut(i),
                    Who::Bus(b) => self.mixer.buses.get_mut(b),
                    Who::Master => None,
                };
                if let Some(s) = list.and_then(|r| r.sends.get_mut(n)) {
                    s.level = to;
                }
            }
        }
        true
    }

    /// Sets a value live: heard at once while playing, and kept as one step when it is let go.
    fn mixer_set(&mut self, dial: Dial, to: f32) {
        if dial.get(&self.tracks, &self.master) == Some(to) {
            return;
        }
        dial.set(&mut self.tracks, &mut self.master, to);
        #[cfg(all(feature = "media", not(test)))]
        self.auto_control(dial, crate::auto_take::Phase::Move);
        if self.playing {
            self.sync_sound();
        }
    }

    pub(crate) fn mixer_released(&mut self) {
        match self.mixer.drag.take() {
            Some(Drag::Dial { dial, from, .. }) => {
                #[cfg(all(feature = "media", not(test)))]
                if self.auto_control(dial, crate::auto_take::Phase::Release) {
                    return;
                }
                let to = dial.get(&self.tracks, &self.master);
                if let Some(to) = to.filter(|v| *v != from) {
                    self.record(crate::edits::Edit::Dial { dial, from, to });
                }
            }
            Some(Drag::Send { who, n, from, .. }) => {
                let level = self
                    .mixer_routing(who)
                    .and_then(|r| r.sends.get(n))
                    .map(|s| s.level)
                    .filter(|l| *l != from);
                if let Some(level) = level {
                    self.change_send(who, n, "Send Level", serde_json::json!({"level_db": level}));
                }
            }
            None => {}
        }
    }

    /// A double press: a fader goes to 0 dB, a pan to the centre, a send to 0 dB; a bus's name is
    /// asked for.
    pub(crate) fn mixer_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.scene != Scene::Mixer {
            return false;
        }
        let Some((who, p)) = self.mixer_under(layout(w, h).editor, at) else {
            return false;
        };
        self.mixer.drag = None;
        let (volume, pan) = Self::mixer_dials(who);
        if p.fader.contains(at) {
            self.set_dial(volume, 0.0);
        } else if let (true, Some(pan), false) = (p.pan.contains(at), pan, self.in_room()) {
            self.set_dial(pan, 0.0);
        } else if let Some(n) = p.sends.iter().position(|s| s[4].contains(at)) {
            self.change_send(who, n, "Send Level", serde_json::json!({"level_db": 0}));
        } else if let (Who::Bus(b), true) = (who, p.name.contains(at)) {
            self.ask_bus_name(b);
        }
        true
    }

    /// The wheel over a fader moves it; elsewhere it scrolls the strips. False when it is not over
    /// the Mixer.
    pub(crate) fn mixer_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) -> bool {
        let editor = layout(w, h).editor;
        if self.scene != Scene::Mixer || !editor.contains(at) {
            return false;
        }
        match self.mixer_under(editor, at) {
            Some((who, p)) if p.fader.contains(at) => {
                let dial = Self::mixer_dials(who).0;
                let step = if self.shift { 0.1 } else { 0.5 };
                let by = if lines > 0.0 { step } else { -step };
                if let Some(v) = dial.get(&self.tracks, &self.master) {
                    self.wheel_dial(dial, ((v + by) * 10.0).round() / 10.0);
                }
            }
            _ => {
                let most = self.mixer_most(editor);
                self.mixer.scroll = (self.mixer.scroll - lines * STEP).clamp(0.0, most);
            }
        }
        true
    }

    /// A turn of the wheel over a fader. While a take records automation it is a short touch: it
    /// takes hold, moves, and lets go a moment after the last notch.
    fn wheel_dial(&mut self, dial: Dial, to: f32) {
        #[cfg(all(feature = "media", not(test)))]
        {
            use crate::auto_take::Phase;
            let held = self.mixer.wheel.is_some_and(|(d, _)| d == dial);
            if !held {
                self.wheel_let_go(true);
            }
            if held || self.auto_control(dial, Phase::Grab) {
                self.mixer.wheel = Some((dial, std::time::Instant::now()));
                self.mixer_set(dial, to.clamp(-60.0, 12.0));
                return;
            }
        }
        self.set_dial(dial, to);
    }

    /// Lets go of a fader the wheel was moving, once it has rested (or `now`).
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn wheel_let_go(&mut self, now: bool) {
        const REST: std::time::Duration = std::time::Duration::from_millis(400);
        if let Some((dial, _)) = self.mixer.wheel.filter(|w| now || w.1.elapsed() > REST) {
            self.mixer.wheel = None;
            self.auto_control(dial, crate::auto_take::Phase::Release);
        }
    }

    /// A right press on a bus's strip: its menu.
    pub(crate) fn mixer_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.scene != Scene::Mixer {
            return false;
        }
        if let Some((Who::Bus(b), _)) = self.mixer_under(layout(w, h).editor, at) {
            let rows = vec![
                ("Rename Bus".to_string(), format!("busname:{b}:")),
                ("Delete Bus".to_string(), format!("busdelete:{b}:")),
            ];
            let from = Rect::from_min_size(at, egui::vec2(130.0, 0.0));
            self.small.list = Some((crate::row_press::ID, from, rows));
        }
        layout(w, h).editor.contains(at)
    }

    pub(crate) fn ask_bus_name(&mut self, b: usize) {
        if self.ask_row_name(crate::rows::What::Bus(b)) {
            return;
        }
        let Some(name) = self.master.buses.get(b).map(|b| b.name.clone()) else {
            return;
        };
        self.mixer.naming = Some(b);
        self.ask_text(BUS_NAME_PROMPT, "Rename Bus", "Bus name", "Rename", name);
    }

    pub(crate) fn bus_named(&mut self, name: &str) {
        let name = name.trim();
        let Some(b) = self.mixer.naming.take() else {
            return;
        };
        let now = self.master.buses.get(b).map(|b| b.name.as_str());
        if !name.is_empty() && now.is_some_and(|n| n != name) {
            self.change_bus("Rename Bus", b, serde_json::json!({ "name": name }));
        }
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    /// Reads the strips' routing from the session when it may have changed.
    pub fn mixer_refresh(&mut self) {
        use crate::mix_routing as rules;
        use std::fmt::Write;
        let headers = self.scene == Scene::Multitrack && self.headers_show_sends();
        if !(headers || self.scene == Scene::Mixer) || self.mixer.drag.is_some() {
            return;
        }
        let base = self.master.base.as_ref().map(std::sync::Arc::as_ptr);
        let mut key = format!("{base:?}");
        for t in &self.tracks {
            let _ = write!(key, "|{}>{}@{:?}", t.name, t.row.output, t.origin);
        }
        for b in &self.master.buses {
            let _ = write!(key, "|{}:{}>{}", b.id, b.name, b.output);
        }
        let on = |chain: &[crate::multitrack::Slot]| chain.iter().filter(|s| s.enabled).count();
        let _ = write!(key, "|{}", on(&self.master.chain));
        if key == self.mixer.key {
            return;
        }
        let doc = match self
            .session_now()
            .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
        {
            Ok(doc) => doc,
            Err(_) => return,
        };
        let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
        let read = |list: &str| -> Vec<Routing> {
            let all = doc[list].as_array().into_iter().flatten();
            all.map(|o| {
                let id = text(&o["id"]);
                let name_of = |bus: &str| {
                    let buses = doc["buses"].as_array().into_iter().flatten();
                    buses
                        .into_iter()
                        .find(|b| b["id"] == bus)
                        .map_or("Missing bus".to_string(), |b| text(&b["name"]))
                };
                let sends = o["sends"].as_array().into_iter().flatten();
                Routing {
                    sends: sends
                        .map(|s| Send {
                            id: text(&s["id"]),
                            bus: name_of(s["bus_id"].as_str().unwrap_or_default()),
                            level: s["level_db"].as_f64().unwrap_or(0.0) as f32,
                            pre: s["pre_fader"].as_bool().unwrap_or(false),
                            on: s["enabled"].as_bool().unwrap_or(true),
                        })
                        .collect(),
                    choices: rules::bus_choices(&doc, &id)
                        .iter()
                        .map(|b| (text(&b["id"]), text(&b["name"])))
                        .collect(),
                    id,
                }
            })
            .collect()
        };
        self.mixer.tracks = read("tracks");
        self.mixer.buses = read("buses");
        self.mixer.routed = rules::is_routed(Some(&doc));
        self.mixer.key = key;
    }

    /// Changes a strip's sends in one step: `make` gives the new list.
    fn change_sends(
        &mut self,
        who: Who,
        label: &'static str,
        make: impl FnOnce(&[serde_json::Value]) -> Vec<serde_json::Value>,
    ) {
        use serde_json::json;
        let (list, n) = match who {
            Who::Track(i) => ("tracks", i),
            Who::Bus(b) => ("buses", b),
            Who::Master => return,
        };
        self.run_ops_said(label, "That send is gone.", |_, doc| {
            let owner = &doc[list][n];
            let now = owner["sends"].as_array().cloned().unwrap_or_default();
            Ok(vec![
                json!({"op": "set_sends", "owner": owner["id"], "sends": make(&now)}),
            ])
        });
        self.mixer.key.clear();
        self.mixer_refresh();
    }

    fn change_send(&mut self, who: Who, n: usize, label: &'static str, patch: serde_json::Value) {
        self.change_sends(who, label, |now| {
            let id = now.get(n).and_then(|s| s["id"].as_str()).unwrap_or("");
            match patch.as_object() {
                Some(patch) => crate::mix_routing::set_send(now, id, patch),
                None => now.to_vec(),
            }
        });
    }

    /// A send's light (0), pre-fader (2) or remove (3) button.
    fn press_send(&mut self, who: Who, n: usize, part: usize) {
        use serde_json::json;
        let Some(s) = self
            .mixer_routing(who)
            .and_then(|r| r.sends.get(n))
            .cloned()
        else {
            return;
        };
        match part {
            0 if s.on => self.change_send(who, n, "Turn Off Send", json!({"enabled": false})),
            0 => self.change_send(who, n, "Turn On Send", json!({"enabled": true})),
            2 => self.change_send(
                who,
                n,
                "Send Pre or Post Fader",
                json!({"pre_fader": !s.pre}),
            ),
            _ => self.change_sends(who, "Remove Send", |now| {
                crate::mix_routing::remove_send(now, &s.id)
            }),
        }
    }

    pub(crate) fn add_send(&mut self, who: Who, bus: &str) {
        let id = crate::session::model::new_id().to_string();
        self.change_sends(who, "Add Send", |now| {
            let mut all = now.to_vec();
            all.push(crate::mix_routing::new_send(bus, &id));
            all
        });
    }

    fn change_bus(&mut self, label: &'static str, b: usize, changes: serde_json::Value) {
        self.set_bus(label, b, &changes);
    }

    pub(crate) fn delete_bus(&mut self, b: usize) {
        let Some(id) = self.master.buses.get(b).map(|b| b.id.clone()) else {
            return;
        };
        self.selected_bus = None;
        self.run_ops_said("Delete Bus", "That bus is gone.", |_, _| {
            Ok(vec![serde_json::json!({"op": "remove_bus", "id": id})])
        });
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    pub(crate) fn in_room(&self) -> bool {
        false
    }
    pub(crate) fn speakers_now(&self) -> Vec<&'static str> {
        Vec::new()
    }
    pub fn mixer_refresh(&mut self) {}
    fn change_send(&mut self, _: Who, _: usize, _: &'static str, _: serde_json::Value) {}
    fn press_send(&mut self, _: Who, _: usize, _: usize) {}
    pub(crate) fn add_send(&mut self, _: Who, _: &str) {}
    fn change_bus(&mut self, _: &'static str, _: usize, _: serde_json::Value) {}
    pub(crate) fn delete_bus(&mut self, _: usize) {}
}

/// Where a fader's handle is for a volume.
fn cap_y(fader: Rect, db: f32) -> f32 {
    fader.max.y - fader.height() * db_to_fader(f64::from(db)) as f32
}

const WELL: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x23);
const HANDLE: Color32 = Color32::from_rgb(0x35, 0x35, 0x3c);
const BUS_CARD: Color32 = Color32::from_rgb(0x33, 0x2d, 0x3d);

/// The Mixer tab of the Editor panel.
pub(crate) fn draw(p: &P, editor: Rect, view: &View) {
    let (x0, x1) = (editor.min.x, editor.max.x);
    p.rect(editor, SURFACE_0);
    // The tabs over it.
    let y = editor.min.y + 12.0;
    let other = format!("Editor - {}", view.name);
    let w1 = p.width(&other, FONT_SIZE);
    p.text(x0 + 5.0, y, &other, FONT_SIZE, TEXT_DIM);
    let mx = x0 + 5.0 + w1 + 10.0;
    let mw = p.width("Mixer", FONT_SIZE);
    p.text(mx, y, "Mixer", FONT_SIZE, TEXT);
    p.dots(mx + mw + 10.0, y, TEXT_DIM);
    p.rect(
        r(mx - 1.0, y + 10.0, mx + mw + 14.0, editor.min.y + 24.0),
        ACCENT,
    );

    let area = View::mixer_area(editor);
    let clipped = p.p.with_clip_rect(p.p.clip_rect().intersect(area));
    let strips = view.mixer_strips();
    {
        let p = &P { p: &clipped };
        for who in &strips {
            if let Some(at) = view.mixer_places(editor, *who) {
                if at.card.intersects(area) {
                    strip(p, view, *who, &at);
                }
            }
        }
        if view.tracks.is_empty() {
            p.text(
                x0 + 14.0,
                editor.min.y + 52.0,
                "Tracks appear here once the session has some.",
                FONT_SIZE_SMALL,
                TEXT_FAINT,
            );
        }
    }
    // A bar along the bottom shows that there are more strips than fit.
    view.draw_bars(p, &view.mixer_bar(editor).into_iter().collect::<Vec<_>>());
    if let Some(at) = view.mixer_places(editor, Who::Master) {
        p.rect(r(area.max.x, area.min.y, x1, editor.max.y), SURFACE_0);
        strip(p, view, Who::Master, &at);
    }
}

fn strip(p: &P, view: &View, who: Who, at: &Places) {
    let x = at.card.min.x;
    let master = who == Who::Master;
    let selected = match who {
        Who::Track(i) => view.selected_track == Some(i) && view.selected_bus.is_none(),
        Who::Bus(b) => view.selected_bus == Some(b),
        Who::Master => view.selected_track == Some(MASTER) && view.selected_bus.is_none(),
    };
    let card = match (selected, who) {
        (true, _) => SURFACE_2,
        (_, Who::Bus(_)) => BUS_CARD,
        _ => SURFACE_1,
    };
    p.rect(at.card, card);
    let edge = if selected {
        ACCENT.gamma_multiply(0.7)
    } else {
        BORDER
    };
    p.outline(at.card, edge);
    let (name, output, volume, pan, on) = match who {
        Who::Track(i) => {
            let t = &view.tracks[i];
            let on = [t.muted, t.solo, t.mono, t.armed];
            (
                t.name.as_str(),
                t.row.output.as_str(),
                t.volume_db,
                t.pan,
                on,
            )
        }
        Who::Bus(b) => {
            let b = &view.master.buses[b];
            let on = [b.muted, b.solo, b.mono, false];
            (b.name.as_str(), b.output.as_str(), b.volume_db, b.pan, on)
        }
        Who::Master => {
            let m = &view.master;
            (
                "Master",
                "",
                m.volume_db,
                0.0,
                [view.listen_mono, false, false, false],
            )
        }
    };
    // The name, cut at the strip's edges.
    let inside = p.p.with_clip_rect(
        p.p.clip_rect()
            .intersect(at.name.shrink2(egui::vec2(4.0, 0.0))),
    );
    let q = &P { p: &inside };
    let long = p.width(name, FONT_SIZE_SMALL);
    let tag = if matches!(who, Who::Bus(_)) {
        24.0
    } else {
        0.0
    };
    let left = (x + (WIDE - long - tag) / 2.0).max(x + 5.0);
    let y = at.card.min.y + 15.0;
    if tag > 0.0 {
        let b = r(left, y - 5.0, left + 20.0, y + 5.0);
        q.p.rect_filled(b, 2.0, SURFACE_3);
        q.text_center(b.center().x, y, "BUS", 8.0, TEXT_DIM);
    }
    q.text(left + tag, y, name, FONT_SIZE_SMALL, TEXT);

    if master {
        p.rect(at.out, if on[0] { ACCENT } else { SURFACE_3 });
        p.outline(at.out, BORDER_STRONG);
        let ink = if on[0] { Color32::WHITE } else { TEXT_DIM };
        p.text_center(at.out.center().x, at.out.center().y, "MONO", 9.0, ink);
    } else {
        routing(p, view, who, at, output);
        if view.in_room() {
            // It plays at a spot in the room instead of a pan.
            let c = at.pan.center();
            p.text_center(c.x, c.y, "3D", 10.0, ACCENT);
        } else {
            let line = at.pan.min.y + 6.0;
            p.hline(line, at.pan.min.x, at.pan.max.x, BORDER_STRONG);
            let dot = at.pan.min.x + 36.0 + 0.36 * pan;
            p.p.circle_filled(pos2(dot, line + 1.0), 3.5, ACCENT);
            let said = crate::dials::pan_text(pan);
            p.text_center(x + 46.0, line + 10.0, &said, 9.0, TEXT_DIM);
        }
        for (k, l) in ["M", "S", "MO", "R"].iter().enumerate() {
            if k == 3 && matches!(who, Who::Bus(_)) {
                continue;
            }
            let b = at.buttons[k];
            let kind = [0, 1, 9, 2][k];
            crate::multitrack::toggle(p, b.min.x, b.min.y, b.width(), 16.0, l, kind, on[k]);
        }
    }

    // The fader's slot, its 0 dB mark and its handle.
    let f = at.fader;
    p.rect(r(x + 39.0, f.min.y, x + 46.0, f.max.y), WELL);
    p.hline(cap_y(f, 0.0), f.min.x + 1.0, f.max.x - 1.0, BORDER_STRONG);
    let y = cap_y(f, volume);
    let cap = r(f.min.x, y - 5.0, f.max.x, y + 5.0);
    p.rect(cap, HANDLE);
    p.outline(cap, BORDER_STRONG);
    p.hline(y, cap.min.x + 6.0, cap.max.x - 6.0, TEXT_DIM);

    let board = &view.board;
    let two = |l: Option<&[Level; 2]>| l.copied().unwrap_or_default().to_vec();
    let levels: Vec<Level> = match who {
        Who::Track(i) => two(board.tracks.get(i)),
        Who::Bus(b) => two(board.buses.get(b)),
        Who::Master if !board.speakers.is_empty() => board.bed.clone(),
        Who::Master => board.master.to_vec(),
    };
    // A bar for each speaker of a 3D Space session is a narrow one, up to the strip's edge.
    let (step, wide, from) = match levels.len() {
        0..=2 => (6.0, 5.0, at.meter.min.x),
        n => (3.0, 2.0, at.meter.min.x.min(x + 90.0 - n as f32 * 3.0)),
    };
    for (k, l) in levels.into_iter().enumerate() {
        let left = from + k as f32 * step;
        let b = r(left, at.meter.min.y, left + wide, at.meter.max.y);
        p.rect(b, WELL);
        // The meters are on the fader's own scale.
        crate::meters::bar(p, b, l, view.board.manner, true, |v| {
            db_to_fader(20.0 * f64::from(v.max(1e-6)).log10()) as f32
        });
    }
    if master {
        for db in [12.0, 6.0, 0.0, -6.0, -12.0, -24.0, -48.0f32] {
            let said = match db > 0.0 {
                true => format!("+{db:.0}"),
                false => format!("{db:.0}"),
            };
            p.text_center(x + 18.0, cap_y(f, db), &said, 8.0, TEXT_FAINT);
        }
        if view.mixer.routed {
            p.text_center(
                x + 46.0,
                at.card.max.y - 4.0,
                "Faders lag ½ s",
                8.0,
                TEXT_FAINT,
            );
        }
    }
    p.p.text(
        pos2(x + 46.0, at.card.max.y - 14.0),
        Align2::CENTER_CENTER,
        format_db(f64::from(volume)),
        FontId::new(10.0, egui::FontFamily::Monospace),
        VALUE,
    );
}

fn list_box(p: &P, b: Rect, text: &str, ink: Color32) {
    p.rect(b, SURFACE_3);
    p.outline(b, BORDER_STRONG);
    let inside =
        p.p.with_clip_rect(
            p.p.clip_rect()
                .intersect(r(b.min.x, b.min.y, b.max.x - 14.0, b.max.y)),
        );
    P { p: &inside }.text(b.min.x + 6.0, b.center().y, text, 9.0, ink);
    p.chevron(b.max.x - 8.0, b.center().y, ink);
}

/// The output list, the sends and what adds one.
fn routing(p: &P, view: &View, who: Who, at: &Places, output: &str) {
    let buses = &view.master.buses;
    let to = match output {
        "none" => "To None".to_string(),
        _ => format!("To {}", crate::multitrack::output_name(buses, output)),
    };
    list_box(p, at.out, &to, TEXT);
    send_rows(p, view, who, &at.sends, at.add);
}

/// The boxes of `n` sends in a header, from its left edge and the height they start at, and of what
/// adds one.
pub(crate) fn header_sends(x0: f32, y: f32, n: usize) -> (Vec<[Rect; 5]>, Rect) {
    let e = crate::multitrack::wider();
    let one = |k: usize| {
        let y = y + k as f32 * SEND_HIGH;
        let part = |a: f32, b: f32| r(x0 + a, y, x0 + b, y + 14.0);
        [
            part(14.0, 28.0),
            part(30.0, 152.0 + e),
            part(154.0 + e, 169.0 + e),
            part(171.0 + e, 186.0 + e),
            r(x0 + 14.0, y + 15.0, x0 + 186.0 + e, y + 27.0),
        ]
    };
    let y = y + n as f32 * SEND_HIGH;
    let add = r(x0 + 14.0, y, x0 + 186.0 + e, y + 17.0);
    ((0..n).map(one).collect(), add)
}

/// Each send with its light, bus, pre-fader and remove buttons and level, and what adds one.
pub(crate) fn send_rows(p: &P, view: &View, who: Who, boxes: &[[Rect; 5]], add: Rect) {
    let buses = &view.master.buses;
    let Some(routing) = view.mixer_routing(who) else {
        if buses.is_empty() {
            p.text(add.min.x, add.min.y + 8.0, "No buses yet", 9.0, TEXT_DIM);
        }
        return;
    };
    for (s, b) in routing.sends.iter().zip(boxes) {
        let dim = if s.on { TEXT } else { TEXT_FAINT };
        let light = |on: bool| if on { ACCENT } else { TEXT_FAINT };
        p.text_center(b[0].center().x, b[0].center().y, "●", 9.0, light(s.on));
        let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(b[1]));
        P { p: &inside }.text(b[1].min.x, b[1].center().y, &s.bus, 9.0, dim);
        p.text_center(b[2].center().x, b[2].center().y, "P", 9.0, light(s.pre));
        p.text_center(b[3].center().x, b[3].center().y, "×", 10.0, TEXT_FAINT);
        p.rect(b[4], WELL);
        let share = db_to_fader(f64::from(s.level)) as f32;
        let fill = r(
            b[4].min.x,
            b[4].min.y,
            b[4].min.x + b[4].width() * share,
            b[4].max.y,
        );
        p.rect(fill, ACCENT.gamma_multiply(if s.on { 0.45 } else { 0.2 }));
        let said = format_db(f64::from(s.level));
        p.text_center(b[4].center().x, b[4].center().y, &said, 9.0, dim);
    }
    if !routing.choices.is_empty() {
        list_box(p, add, "+ Send", TEXT_DIM);
    } else if buses.is_empty() {
        p.text(add.min.x, add.min.y + 8.0, "No buses yet", 9.0, TEXT_DIM);
    }
}
