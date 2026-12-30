// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The window of a Voice Chain effect: it floats over the editor, what is set in it is heard at
//! once, and each change is one undo step. Most effects show a dial and a number for each setting,
//! one column per band; some have a graph or a face of their own (`fx_graphs.rs`, `fx_faces.rs`).
//! The rules for the settings are the app's own (`voice_chain.rs`, `effect_ui.rs`, `knob.rs`,
//! `effect_presets.rs`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Stroke};
use serde_json::{json, Value};

use crate::effect_presets::{self as presets, Bank, EffectPreset};
use crate::multitrack::{Levels, Slot, SlotId, BUS, MASTER, WAVE};
use crate::shell::{r, View, P};
use crate::theme::*;
use crate::voice_chain::{self as rules, ParamInfo};

pub const ID: &str = "fx";
/// The key of the box that asks for a preset's name.
pub const SAVE: &str = "prompt:fx-preset-name";
/// Where a person's own presets for single effects are kept, for both interfaces.
pub(crate) const BANK: &str = "voiceChain.effectPresets";
pub(crate) const FAVS: &str = "effects.favorites";
/// What is starred until a person stars something themselves.
const STARTERS: [&str; 9] = [
    "altaudio.hum_cut",
    "altaudio.noise_reducer",
    "altaudio.dc_offset",
    "altaudio.deesser",
    "altaudio.dynamics",
    "altaudio.speech_leveler",
    "altaudio.parametric_eq",
    "altaudio.limiter",
    "altaudio.pitch_shift",
];
/// How often what is being dragged is sent to what plays.
pub(crate) const LIVE: Duration = Duration::from_millis(90);
const HEAD: f32 = 33.0;
const FOOT: f32 = 24.0;
const PAD: f32 = 9.0;
pub const SMALL: f32 = 11.0;
const TITLE: Color32 = Color32::from_rgb(26, 26, 30);
const BAR: Color32 = Color32::from_rgb(198, 199, 206);

/// One setting of an effect.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub group: Option<String>,
    pub hidden: bool,
    /// Changing it changes the effect's delay, so it is only heard once it is let go.
    pub retimes: bool,
    pub rule: ParamInfo,
}

impl Param {
    pub fn shown(&self, v: f64) -> String {
        rules::format_param(&self.rule, v)
    }
}

/// What is known about an effect.
#[derive(Clone, Debug)]
pub struct Info {
    pub id: String,
    pub name: String,
    pub help: String,
    pub plugin: bool,
    pub sidechain: bool,
    pub params: Vec<Param>,
}

impl Info {
    fn read(v: &Value) -> Self {
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        let id = text(v, "id");
        let on = |v: &Value, k: &str| v[k] == true;
        Self {
            name: text(v, "name"),
            help: crate::app_text::effect_help(&id, v["description"].as_str()),
            plugin: crate::multitrack::is_plugin(&id),
            sidechain: crate::plugins::hears_key(&id),
            params: v["params"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| Param {
                    name: text(p, "name"),
                    group: p["group"].as_str().map(str::to_string),
                    hidden: on(p, "hidden"),
                    retimes: on(p, "retimes"),
                    rule: ParamInfo::from_json(p),
                })
                .collect(),
            id,
        }
    }

    /// The effect `id`. The app's own never change, so they are read once.
    pub fn of(id: &str) -> Option<Arc<Info>> {
        static KEPT: Mutex<BTreeMap<String, Arc<Info>>> = Mutex::new(BTreeMap::new());
        if let Some(i) = KEPT.lock().ok()?.get(id) {
            return Some(i.clone());
        }
        let all = crate::auto_rows::catalog();
        let info = Arc::new(Self::read(all.iter().find(|e| e["id"] == id)?));
        if !info.plugin {
            KEPT.lock().ok()?.insert(id.into(), info.clone());
        }
        Some(info)
    }

    pub fn param(&self, key: &str) -> Option<&Param> {
        self.params.iter().find(|p| p.rule.key == key)
    }

    pub fn plain(&self) -> Vec<crate::effect_ui::Param> {
        self.params
            .iter()
            .map(|p| crate::effect_ui::Param {
                key: p.rule.key.clone(),
                name: p.name.clone(),
                unit: p.rule.unit.clone().unwrap_or_default(),
                min: p.rule.min,
                max: p.rule.max,
                default: p.rule.default,
                step: p.rule.step,
                toggle: p.rule.toggle,
                group: p.group.clone(),
                hidden: p.hidden,
            })
            .collect()
    }
}

/// What a press in the window took hold of.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// The title bar.
    Bar,
    Dial(String),
    Field(String),
    Flip(String),
    /// A setting's choices, in a list.
    List(String),
    /// A slider lying in this rectangle, or standing in it.
    Slide(String, Rect, bool),
    Do(String),
    /// Something on a graph whose plot is this rectangle.
    Graph(Grip, Rect),
    /// Nothing, but not what lies under the window either.
    Still,
}

impl Act {
    /// The pointer over it.
    pub(crate) fn pointer(&self) -> Option<egui::CursorIcon> {
        use egui::CursorIcon as C;
        match self {
            Act::Bar => Some(C::Move),
            Act::Dial(_) | Act::Slide(_, _, true) => Some(C::ResizeVertical),
            Act::Field(_) => Some(C::Text),
            Act::Flip(_) => Some(C::PointingHand),
            Act::Graph(Grip::Wide(_), _) => Some(C::ResizeHorizontal),
            Act::Graph(Grip::Ground, _) => Some(C::Crosshair),
            Act::Graph(..) => Some(C::Move),
            _ => None,
        }
    }
}

/// A thing on a graph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    Node(usize),
    /// A band's width.
    Wide(usize),
    Threshold,
    Ratio,
    /// The empty graph.
    Ground,
}

#[derive(Clone, Debug)]
pub(crate) enum Hold {
    Window(egui::Vec2),
    /// A dial or a number: the setting, where it was (0 to 1) and where the pointer went down.
    Turn {
        key: String,
        from: f64,
        y: f32,
        typed: bool,
        moved: bool,
    },
    Slide(String, Rect, bool),
    Graph(Grip, Rect, bool),
}

/// A change waiting for its undo step.
pub(crate) type Change = (Vec<(String, f64)>, String);

pub struct FxWindow {
    pub slot: SlotId,
    pub(crate) at: Option<Pos2>,
    pub(crate) hold: Option<Hold>,
    /// What is being changed, as the window shows it before it is an edit.
    pub(crate) draft: BTreeMap<String, f64>,
    pub(crate) last: Option<Change>,
    pub(crate) pushed: Option<Instant>,
    pub(crate) due: bool,
    /// The wheel turned: the step is made once it rests.
    pub(crate) rest: Option<(Instant, Change)>,
    /// A part that opens and closes (the Speech Leveler's Advanced).
    pub folded: bool,
    /// The band a face shows the settings of.
    pub band: usize,
    pub graph: crate::fx_graphs::Kept,
    /// Where a node that is dragged started from.
    pub from: Option<(f64, f64)>,
    pub extra: crate::fx_files::Extra,
    /// The name of what the effect listens to.
    pub(crate) key_name: Option<String>,
    pub(crate) key_rows: Vec<(String, String)>,
    pub(crate) favs: Vec<String>,
    pub(crate) bank: Bank,
}

/// Something painted.
#[derive(Clone, Debug)]
pub enum Draw {
    Box(Rect, Color32, Color32, f32),
    Line(Pos2, Pos2, Color32, f32),
    Path(Vec<Pos2>, Color32, f32),
    /// The space between a line of points and this height.
    Area(Vec<Pos2>, f32, Color32),
    /// A box that goes from one color at its top to another.
    Fade(Rect, Color32, Color32),
    Circle(Pos2, f32, Color32, Stroke),
    Text(Pos2, Align2, String, f32, Color32, bool),
    Icon(&'static str, Pos2, f32, Color32),
    /// Text being typed, in the middle of its box.
    Typed(Rect, String, f32, Color32),
}

/// The window as it is now: what is painted, and what a press finds, the last on top.
pub struct Page {
    pub win: Rect,
    pub draw: Vec<Draw>,
    pub hits: Vec<(Rect, Act)>,
    pub dim: f32,
}

/// `s`, cut off with dots when it is wider than `w`.
pub fn fit(s: &str, w: f32, size: f32) -> String {
    let s = &*crate::lang::tr(s);
    if crate::form::measure(s, size, false) <= w {
        return s.to_string();
    }
    let mut out: Vec<char> = s.chars().collect();
    while out.pop().is_some() {
        let t: String = out.iter().collect::<String>().trim_end().to_string() + "\u{2026}";
        if crate::form::measure(&t, size, false) <= w {
            return t;
        }
    }
    String::new()
}

impl Page {
    fn c(&self, c: Color32) -> Color32 {
        c.gamma_multiply(self.dim)
    }
    pub fn boxed(&mut self, b: Rect, fill: Color32, line: Color32, round: f32) {
        self.draw
            .push(Draw::Box(b, self.c(fill), self.c(line), round));
    }
    pub fn line(&mut self, a: Pos2, b: Pos2, c: Color32, w: f32) {
        self.draw.push(Draw::Line(a, b, self.c(c), w));
    }
    pub fn dashes(&mut self, a: Pos2, b: Pos2, c: Color32, on: f32, off: f32) {
        let long = (b - a).length();
        let step = (b - a) / long.max(0.001);
        let mut at = 0.0;
        while at < long {
            self.line(a + step * at, a + step * (at + on).min(long), c, 1.0);
            at += on + off;
        }
    }
    pub fn path(&mut self, pts: Vec<Pos2>, c: Color32, w: f32) {
        self.draw.push(Draw::Path(pts, self.c(c), w));
    }
    pub fn area(&mut self, pts: Vec<Pos2>, base: f32, c: Color32) {
        self.draw.push(Draw::Area(pts, base, self.c(c)));
    }
    pub fn fade(&mut self, b: Rect, top: Color32, foot: Color32) {
        self.draw.push(Draw::Fade(b, self.c(top), self.c(foot)));
    }
    pub fn circle(&mut self, at: Pos2, radius: f32, fill: Color32, line: Color32, w: f32) {
        let s = Stroke::new(w, self.c(line));
        self.draw.push(Draw::Circle(at, radius, self.c(fill), s));
    }
    pub fn text(&mut self, at: Pos2, align: Align2, s: &str, size: f32, c: Color32) {
        self.draw
            .push(Draw::Text(at, align, s.into(), size, self.c(c), false));
    }
    pub fn strong(&mut self, at: Pos2, align: Align2, s: &str, size: f32, c: Color32) {
        self.draw
            .push(Draw::Text(at, align, s.into(), size, self.c(c), true));
    }
    pub fn mid(&mut self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        self.text(pos2(x, y), Align2::CENTER_CENTER, s, size, c);
    }
    pub fn hit(&mut self, b: Rect, act: Act) {
        self.hits.push((b, act));
    }
    /// A plain button.
    pub fn button(&mut self, b: Rect, label: &str, on: bool, act: &str) {
        let c = if on { TEXT } else { TEXT_FAINT };
        self.boxed(b, SURFACE_3, BORDER_STRONG, 2.0);
        self.mid(b.center().x, b.center().y, label, SMALL, c);
        self.hit(b, if on { Act::Do(act.into()) } else { Act::Still });
    }
    /// A box with a list behind it.
    pub fn pick(&mut self, b: Rect, shown: &str, act: Act) {
        self.boxed(b, SURFACE_3, BORDER_STRONG, 2.0);
        let s = fit(shown, b.width() - 18.0, SMALL);
        self.text(
            pos2(b.min.x + 5.0, b.center().y),
            Align2::LEFT_CENTER,
            &s,
            SMALL,
            TEXT,
        );
        let at = pos2(b.max.x - 8.0, b.center().y);
        let c = TEXT_DIM;
        self.path(
            vec![
                at + vec2(-3.5, -1.5),
                at + vec2(0.0, 2.0),
                at + vec2(3.5, -1.5),
            ],
            c,
            1.3,
        );
        self.hit(b, act);
    }

    /// The act under `at`.
    pub fn find(&self, at: Pos2) -> Option<&Act> {
        let on = |h: &&(Rect, Act)| h.0.contains(at);
        self.hits.iter().rev().find(on).map(|h| &h.1)
    }
}

/// What a face or a graph needs to know.
pub struct Ctx<'a> {
    pub info: &'a Info,
    params: &'a BTreeMap<String, f64>,
    pub win: &'a FxWindow,
    pub typing: Option<(String, String)>,
    pub pointer: Option<Pos2>,
    pub held: Option<Grip>,
    pub sound: bool,
}

impl<'a> Ctx<'a> {
    /// What is known when nothing is drawn.
    pub fn plain(info: &'a Info, params: &'a BTreeMap<String, f64>, win: &'a FxWindow) -> Self {
        Self {
            info,
            params,
            win,
            typing: None,
            pointer: None,
            held: None,
            sound: false,
        }
    }

    pub fn value(&self, key: &str) -> f64 {
        let Some(p) = self.info.param(key) else {
            return 0.0;
        };
        match self.params.get(key).filter(|v| v.is_finite()) {
            Some(v) => rules::clamp_param(&p.rule, *v),
            None => p.rule.default,
        }
    }
    /// The settings as they are kept, without a rule for each.
    pub fn slot(&self) -> Value {
        json!({ "params": self.params })
    }
    pub fn turn(&self, key: &str) -> f64 {
        let p = self.info.param(key);
        p.map_or(0.0, |p| rules::to_slider(&p.rule, self.value(key)))
    }

    /// The number of a setting in a box: a press types one, a drag changes it.
    pub fn field(&self, g: &mut Page, b: Rect, key: &str) {
        let Some(p) = self.info.param(key) else {
            return;
        };
        let (dark, ink) = crate::skin::number_box();
        let typed = self.typing.as_ref().filter(|t| t.0 == format!("fx:{key}"));
        let (s, line, c) = match typed {
            Some(t) => (t.1.clone(), ACCENT, TEXT),
            None => (p.shown(self.value(key)), BORDER_STRONG, ink),
        };
        g.boxed(b, dark, line, 2.0);
        match typed {
            Some(_) => g.draw.push(Draw::Typed(b, s, SMALL, c)),
            None => g.mid(b.center().x, b.center().y, &s, SMALL, c),
        }
        g.hit(b, Act::Field(key.into()));
    }

    /// The small dial.
    pub fn knob(&self, g: &mut Page, at: Pos2, key: &str) {
        let hot = self.pointer.is_some_and(|p| (p - at).length() < 14.0);
        let line = if hot { ACCENT } else { BORDER_STRONG };
        g.circle(at, 11.0, SURFACE_3, line, 1.5);
        let a = crate::knob::pointer_angle(self.turn(key)).to_radians() as f32;
        g.line(at, at + vec2(a.sin(), -a.cos()) * 9.0, TEXT, 2.0);
        let b = Rect::from_center_size(at, vec2(28.0, 28.0));
        g.hit(b, Act::Dial(key.into()));
    }

    /// One setting: its name, and a dial over its number, a switch or a list. Its height.
    fn cell(&self, g: &mut Page, x: f32, y: f32, w: f32, key: &str) -> f32 {
        let Some(p) = self.info.param(key) else {
            return 0.0;
        };
        let mid = x + w / 2.0;
        g.mid(mid, y + 7.0, &fit(&p.name, w, SMALL), SMALL, TEXT_DIM);
        let v = self.value(key);
        if p.rule.toggle {
            let on = v >= 0.5;
            let b = r(mid - 20.0, y + 21.0, mid + 20.0, y + 41.0);
            self.switch(g, b, if on { "On" } else { "Off" }, on, key);
            return 41.0;
        }
        if !p.rule.choices.is_empty() {
            let b = r(x, y + 17.0, x + w, y + 39.0);
            g.pick(b, &p.shown(v), Act::List(key.into()));
            return 39.0;
        }
        self.knob(g, pos2(mid, y + 31.0), key);
        self.field(g, r(x, y + 47.0, x + w, y + 67.0), key);
        67.0
    }

    pub fn switch(&self, g: &mut Page, b: Rect, label: &str, on: bool, key: &str) {
        let (line, c) = if on {
            (ACCENT, ACCENT)
        } else {
            (BORDER_STRONG, TEXT_DIM)
        };
        g.boxed(b, SURFACE_3, line, 2.0);
        g.mid(b.center().x, b.center().y, label, SMALL, c);
        g.hit(b, Act::Flip(key.into()));
    }

    /// A tick box with its words.
    pub fn check(&self, g: &mut Page, at: Pos2, label: &str, key: &str) {
        let on = self.value(key) >= 0.5;
        let b = Rect::from_center_size(at, vec2(13.0, 13.0));
        let (fill, line) = if on {
            (ACCENT, ACCENT)
        } else {
            (SURFACE_0, BORDER_STRONG)
        };
        g.boxed(b, fill, line, 2.0);
        if on {
            let tick = [(-3.0, 0.0), (-1.0, 2.5), (3.5, -2.5)];
            let pts = tick.map(|(x, y)| at + vec2(x, y)).to_vec();
            g.path(pts, SURFACE_0, 1.8);
        }
        g.text(
            at + vec2(15.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            FONT_SIZE - 1.0,
            TEXT,
        );
        let w = crate::form::measure(label, FONT_SIZE - 1.0, false);
        g.hit(
            r(at.x - 8.0, at.y - 9.0, at.x + 18.0 + w, at.y + 9.0),
            Act::Flip(key.into()),
        );
    }

    /// A slider lying from `b`'s left to its right.
    pub fn slider(&self, g: &mut Page, b: Rect, key: &str) {
        let y = b.center().y;
        let track = r(b.min.x, y - 3.0, b.max.x, y + 3.0);
        g.boxed(track, SURFACE_0, BORDER_STRONG, 3.0);
        let x = b.min.x + 7.0 + (b.width() - 14.0) * self.turn(key).clamp(0.0, 1.0) as f32;
        g.boxed(r(b.min.x, y - 3.0, x, y + 3.0), ACCENT, ACCENT, 3.0);
        g.circle(pos2(x, y), 7.0, ACCENT, ACCENT, 1.0);
        g.hit(b.expand2(vec2(0.0, 2.0)), Act::Slide(key.into(), b, false));
    }

    /// Dials for every setting: the loose ones in rows, the rest in a column for each band.
    fn controls(&self, g: &mut Page, x: f32, top: f32, w: f32) -> f32 {
        let slot = self.slot();
        let shows = |name: &str| {
            crate::phase_curve_ui::group_shown(&self.info.id, &slot, name)
                && crate::fx_graphs::curve_group_shown(&self.info.id, self, name)
        };
        let columns = crate::effect_ui::control_columns(&self.info.plain());
        let mut y = top;
        for c in columns.iter().filter(|c| c.name.is_empty()) {
            let (mut at, mut high) = (x, 0.0f32);
            for key in &c.params {
                let wide = self
                    .info
                    .param(key)
                    .is_some_and(|p| !p.rule.toggle && !p.rule.choices.is_empty());
                let cw = if wide { 120.0 } else { 66.0 };
                if at > x && at + cw > x + w {
                    at = x;
                    y += high + 4.0;
                    high = 0.0;
                }
                high = high.max(self.cell(g, at, y, cw, key));
                at += cw + 6.0;
            }
            y += high + 6.0;
        }
        let banded: Vec<_> = columns
            .iter()
            .filter(|c| !c.name.is_empty() && shows(&c.name))
            .collect();
        if banded.is_empty() {
            return y;
        }
        let across = ((w + 4.0) / 74.0).floor().max(1.0);
        let cw = (w - 4.0 * (across - 1.0)) / across;
        for row in banded.chunks(across as usize) {
            let deep = row.iter().map(|c| c.params.len()).max().unwrap_or(0);
            let high = 24.0 + 71.0 * deep as f32 + 2.0;
            for (n, c) in row.iter().enumerate() {
                let bx = x + n as f32 * (cw + 4.0);
                let b = r(bx, y, bx + cw, y + high);
                g.boxed(b, Color32::from_black_alpha(46), BORDER, 3.0);
                let off = c.power.as_deref().is_some_and(|k| self.value(k) < 0.5);
                let room = cw - 8.0 - if c.power.is_some() { 14.0 } else { 0.0 };
                let name = fit(&c.name, room, SMALL);
                let long = crate::form::measure(&name, SMALL, true);
                let left = b.center().x - (long + if c.power.is_some() { 14.0 } else { 0.0 }) / 2.0;
                g.strong(
                    pos2(left, y + 12.0),
                    Align2::LEFT_CENTER,
                    &name,
                    SMALL,
                    TEXT,
                );
                if let Some(k) = &c.power {
                    let at = pos2(left + long + 9.0, y + 12.0);
                    let (fill, line) = if off {
                        (SURFACE_3, BORDER_STRONG)
                    } else {
                        (ACCENT, ACCENT)
                    };
                    g.circle(at, 4.5, fill, line, 1.0);
                    g.hit(
                        Rect::from_center_size(at, vec2(14.0, 14.0)),
                        Act::Flip(k.clone()),
                    );
                }
                if off {
                    g.dim *= 0.45;
                }
                for (k, key) in c.params.iter().enumerate() {
                    let wide = self
                        .info
                        .param(key)
                        .is_some_and(|p| !p.rule.choices.is_empty());
                    let w = if wide { cw - 6.0 } else { (cw - 6.0).min(66.0) };
                    let cx = b.center().x - w / 2.0;
                    self.cell(g, cx, y + 24.0 + 71.0 * k as f32, w, key);
                }
                if off {
                    g.dim /= 0.45;
                }
            }
            y += high + 4.0;
        }
        y + 2.0
    }
}

/// How wide an effect's window is.
fn width_of(effect: &str) -> f32 {
    match effect.trim_start_matches("altaudio.") {
        "parametric_eq" | "phase_curve" | "dynamics" => 560.0,
        "convolution_reverb" => 600.0,
        "shaped_noise" => 660.0,
        "vox_strip" => 860.0,
        "opto_leveler" | "tube_preamp" | "amp_model" => 620.0,
        _ => 380.0,
    }
}

const LEARNS: [&str; 3] = [
    "altaudio.noise_print",
    "altaudio.sound_eraser",
    "altaudio.shaped_noise",
];

/// The presets the app has for an effect.
pub(crate) fn builtin(effect: &str) -> Vec<EffectPreset> {
    let all = &crate::batch_recipes::builtin_effect_presets()[effect];
    let bank = json!({ effect: all });
    presets::sanitize_bank(&bank)
        .remove(effect)
        .map_or_else(Vec::new, |mut list| {
            // In the order the app has them, not by name.
            let place = |p: &EffectPreset| {
                all.as_array()
                    .and_then(|a| a.iter().position(|q| q["name"] == p.name.as_str()))
            };
            list.sort_by_key(place);
            list
        })
}

impl FxWindow {
    pub fn on(slot: SlotId) -> Self {
        Self {
            slot,
            at: None,
            hold: None,
            draft: BTreeMap::new(),
            last: None,
            pushed: None,
            due: false,
            rest: None,
            folded: false,
            band: 2,
            graph: Default::default(),
            from: None,
            extra: Default::default(),
            key_name: None,
            key_rows: Vec::new(),
            favs: Vec::new(),
            bank: Bank::new(),
        }
    }
}

/// Where a slot is: whose chain (`chain_of`'s numbers), the clip when it is one's, and its row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub track: usize,
    pub clip: Option<usize>,
    pub row: usize,
}

impl View {
    /// Where the slot `id` is now.
    pub(crate) fn fx_spot(&self, id: SlotId) -> Option<Spot> {
        let row = |chain: &[Slot]| chain.iter().position(|s| s.id == id);
        let spot = |track, clip, row| Some(Spot { track, clip, row });
        if let Some(n) = row(&self.wave_chain_now().0) {
            if self.scene == crate::shell::Scene::Waveform {
                return spot(WAVE, None, n);
            }
        }
        if let Some(n) = row(&self.master.chain) {
            return spot(MASTER, None, n);
        }
        for (b, bus) in self.master.buses.iter().enumerate() {
            if let Some(n) = row(&bus.chain) {
                return spot(BUS + b, None, n);
            }
        }
        for (i, t) in self.tracks.iter().enumerate() {
            if let Some(n) = row(&t.chain) {
                return spot(i, None, n);
            }
            for (j, c) in t.clips.iter().enumerate() {
                if let Some(n) = row(&c.chain) {
                    return spot(i, Some(j), n);
                }
            }
        }
        None
    }

    /// A chain as it is kept.
    pub(crate) fn fx_chain(&self, at: Spot) -> (Vec<Slot>, Levels) {
        if at.track == WAVE {
            let (slots, levels) = self.wave_chain_now();
            return (slots.clone(), *levels);
        }
        if at.track == MASTER {
            return (self.master.chain.clone(), self.master.levels);
        }
        if let Some(b) = crate::multitrack::bus_number(at.track) {
            let b = &self.master.buses[b];
            return (b.chain.clone(), b.levels);
        }
        let t = &self.tracks[at.track];
        match at.clip {
            Some(j) => (t.clips[j].chain.clone(), t.clips[j].levels),
            None => (t.chain.clone(), t.levels),
        }
    }

    /// Opens the window on a slot, in the middle of the screen.
    pub fn open_fx(&mut self, slot: SlotId) {
        self.close_fx();
        let mut win = FxWindow::on(slot);
        win.bank = presets::sanitize_bank(&self.saved_value(BANK));
        win.favs = match self.saved_value(FAVS) {
            Value::Null => STARTERS.map(String::from).to_vec(),
            v => crate::effect_ui::sanitize_favorites(&v),
        };
        self.fx = Some(win);
        self.fx_keys();
    }

    pub fn close_fx(&mut self) {
        self.fx_flush();
        if self.fx.take().is_some() {
            if self.small.typing.as_ref().is_some_and(|t| t.0 == ID) {
                self.small.typing = None;
            }
            if self.small.list.as_ref().is_some_and(|l| l.0 == ID) {
                self.small.list = None;
            }
        }
    }

    /// The window as it is now. None when none is open or its effect is gone.
    pub fn fx_page(&self, w: f32, h: f32, pointer: Option<Pos2>) -> Option<Page> {
        let win = self.fx.as_ref()?;
        let at = self.fx_spot(win.slot)?;
        let (chain, _) = self.fx_chain(at);
        let slot = &chain[at.row];
        let wide = width_of(&slot.effect).min(w - 16.0);
        // Laid out at the top left first, to know how tall it is.
        let page = self.fx_laid(win, slot, at, pos2(0.0, 0.0), wide, None);
        let high = page.win.height();
        let place = win
            .at
            .unwrap_or_else(|| pos2(((w - wide) / 2.0).round(), ((h - high) / 2.0).round()));
        let place = pos2(
            place.x.clamp(0.0, (w - wide).max(0.0)),
            place.y.clamp(0.0, (h - HEAD).max(0.0)),
        );
        Some(self.fx_laid(win, slot, at, place, wide, pointer))
    }

    fn fx_laid(
        &self,
        win: &FxWindow,
        slot: &Slot,
        spot: Spot,
        o: Pos2,
        w: f32,
        pointer: Option<Pos2>,
    ) -> Page {
        let info = Info::of(&slot.effect);
        let mut params = slot.params.clone();
        params.extend(win.draft.iter().map(|(k, v)| (k.clone(), *v)));
        let mut g = Page {
            win: Rect::from_min_size(o, vec2(w, 10.0)),
            draw: Vec::new(),
            hits: Vec::new(),
            dim: 1.0,
        };
        let head = r(o.x, o.y, o.x + w, o.y + HEAD);
        g.hit(head, Act::Bar);
        g.boxed(head, BAR, BAR, 6.0);
        g.boxed(
            r(o.x, o.y + 10.0, o.x + w, o.y + HEAD),
            BAR,
            Color32::TRANSPARENT,
            0.0,
        );
        let name = info.as_ref().map_or(slot.effect.as_str(), |i| &i.name);
        let title = match &slot.preset {
            Some(p) if !p.is_empty() => format!("{name} \u{b7} {p}"),
            _ => name.to_string(),
        };
        let cy = o.y + 16.5;
        g.strong(
            pos2(o.x + 17.0, cy),
            Align2::LEFT_CENTER,
            &fit(&title, w - 140.0, FONT_SIZE - 1.0),
            FONT_SIZE - 1.0,
            TITLE,
        );
        let x = |from_right: f32| o.x + w - from_right;
        let b = r(x(30.0), cy - 10.0, x(10.0), cy + 10.0);
        g.boxed(b, SURFACE_3, BORDER_STRONG, 3.0);
        let at = b.center();
        for up in [-3.5, 3.5] {
            g.line(at + vec2(-3.5, up), at + vec2(3.5, -up), TEXT, 1.4);
        }
        g.hit(b, Act::Do("close".into()));
        let b = r(x(58.0), cy - 10.5, x(37.0), cy + 10.5);
        let (line, c) = if slot.enabled {
            (
                Color32::from_rgb(44, 154, 92),
                Color32::from_rgb(63, 207, 128),
            )
        } else {
            (BORDER_STRONG, TEXT_DIM)
        };
        g.boxed(b, SURFACE_3, line, 4.0);
        power(&mut g, b.center(), c);
        g.hit(b, Act::Do("power".into()));
        let Some(info) = info else {
            let y = o.y + HEAD + 18.0;
            g.text(
                pos2(o.x + PAD, y),
                Align2::LEFT_CENTER,
                "This effect is not built in. It stays in the file and is",
                SMALL,
                TEXT_FAINT,
            );
            g.text(
                pos2(o.x + PAD, y + 16.0),
                Align2::LEFT_CENTER,
                "skipped on playback.",
                SMALL,
                TEXT_FAINT,
            );
            self.fx_foot(&mut g, o, w, y + 28.0, spot);
            return g;
        };
        if !info.help.is_empty() {
            let at = pos2(x(73.0), cy);
            g.circle(at, 7.5, Color32::TRANSPARENT, TITLE, 1.0);
            g.strong(at, Align2::CENTER_CENTER, "i", SMALL, TITLE);
            g.hit(
                Rect::from_center_size(at, vec2(18.0, 18.0)),
                Act::Do("help".into()),
            );
        }
        let ctx = Ctx {
            info: &info,
            params: &params,
            win,
            typing: self
                .small
                .typing
                .as_ref()
                .filter(|t| t.0 == ID)
                .map(|t| (t.1.clone(), t.2.clone())),
            pointer,
            held: match &win.hold {
                Some(Hold::Graph(grip, ..)) => Some(*grip),
                _ => None,
            },
            sound: self.playing,
        };
        let mut y = o.y + HEAD;
        if !info.plugin {
            let on = win.favs.contains(&slot.effect);
            let c = if on {
                Color32::from_rgb(217, 154, 26)
            } else {
                Color32::from_rgb(120, 120, 128)
            };
            star(&mut g, pos2(x(97.0), cy), on, c);
            g.hit(
                Rect::from_center_size(pos2(x(97.0), cy), vec2(20.0, 20.0)),
                Act::Do("star".into()),
            );
            y = self.fx_preset_row(&mut g, slot, o, w);
        }
        y += 6.0;
        let (left, room) = (o.x + PAD, w - 2.0 * PAD);
        let faced = crate::fx_faces::draw(&mut g, &ctx, slot, left, y, room);
        if let Some(below) = faced {
            y = below;
        } else {
            y = crate::fx_graphs::draw(&mut g, &ctx, left, y, room);
        }
        if info.sidechain && spot.track != WAVE && spot.track != MASTER && spot.clip.is_none() {
            g.text(
                pos2(left, y + 11.0),
                Align2::LEFT_CENTER,
                "Listen to",
                SMALL,
                TEXT_DIM,
            );
            let shown = win.key_name.as_deref().unwrap_or("Its own input");
            g.pick(
                r(left + 64.0, y, left + room, y + 22.0),
                shown,
                Act::Do("key-list".into()),
            );
            y += 28.0;
        }
        if LEARNS.contains(&slot.effect.as_str()) {
            y = self.fx_learn_row(&mut g, slot, spot, left, y, room);
        }
        if faced.is_none() {
            y = ctx.controls(&mut g, left, y, room);
        }
        self.fx_foot(&mut g, o, w, y, spot);
        // The hints of a graph lie over everything else.
        crate::fx_graphs::tips(&mut g, &ctx);
        if let (Some(p), false) = (pointer, info.help.is_empty()) {
            if (p - pos2(x(73.0), cy)).length() < 9.0 && win.hold.is_none() {
                note(&mut g, pos2(o.x + w - 20.0, cy + 14.0), &info.help);
            }
        }
        g
    }

    fn fx_foot(&self, g: &mut Page, o: Pos2, w: f32, y: f32, at: Spot) {
        let name = match (at.track, at.clip) {
            (WAVE, _) => "Preview on the open file".to_string(),
            (MASTER, _) => "Master".into(),
            (t, Some(j)) => format!("Clip: {}", self.tracks[t].clips[j].name),
            (t, None) => match crate::multitrack::bus_number(t) {
                Some(b) => format!("Bus: {}", self.master.buses[b].name),
                None => format!("Track: {}", self.tracks[t].name),
            },
        };
        g.line(pos2(o.x, y), pos2(o.x + w, y), BORDER, 1.0);
        g.text(
            pos2(o.x + 11.0, y + 12.0),
            Align2::LEFT_CENTER,
            &format!("{name} \u{b7} Slot {}", at.row + 1),
            SMALL,
            TEXT_DIM,
        );
        g.win.max.y = y + FOOT;
    }

    fn fx_preset_row(&self, g: &mut Page, slot: &Slot, o: Pos2, w: f32) -> f32 {
        let y = o.y + HEAD;
        g.text(
            pos2(o.x + PAD, y + 17.0),
            Align2::LEFT_CENTER,
            "Presets:",
            FONT_SIZE - 1.0,
            TEXT_DIM,
        );
        let bank = self.fx.as_ref().map(|f| &f.bank);
        let mine = bank.is_some_and(|b| b.contains_key(&slot.effect));
        let any = mine || !builtin(&slot.effect).is_empty();
        let words = match crate::lang::is_on() {
            true => PAD + 6.0 + crate::form::measure("Presets:", FONT_SIZE - 1.0, false),
            false => 0.0,
        };
        let b = r(o.x + words.max(53.0), y + 6.0, o.x + w - 65.0, y + 28.0);
        let (s, c) = match (&slot.preset, any) {
            (Some(p), _) if !p.is_empty() => (p.as_str(), TEXT),
            (_, true) => ("(Choose a preset)", TEXT),
            _ => ("(No saved presets yet)", TEXT_FAINT),
        };
        g.boxed(b, SURFACE_0, BORDER_STRONG, 2.0);
        g.text(
            pos2(b.min.x + 10.0, b.center().y),
            Align2::LEFT_CENTER,
            &fit(s, b.width() - 34.0, FONT_SIZE - 1.0),
            FONT_SIZE - 1.0,
            c,
        );
        let at = pos2(b.max.x - 10.0, b.center().y);
        g.path(
            vec![
                at + vec2(-3.0, -2.0),
                at + vec2(3.0, -2.0),
                at + vec2(0.0, 2.5),
                at + vec2(-3.0, -2.0),
            ],
            TEXT_DIM,
            1.4,
        );
        g.hit(
            b,
            if any {
                Act::Do("presets".into())
            } else {
                Act::Still
            },
        );
        let at = pos2(o.x + w - 48.0, b.center().y);
        let c = TEXT_DIM;
        g.line(at + vec2(0.0, -6.0), at + vec2(0.0, 1.0), c, 1.5);
        g.path(
            vec![
                at + vec2(-3.0, -1.5),
                at + vec2(0.0, 1.5),
                at + vec2(3.0, -1.5),
            ],
            c,
            1.5,
        );
        g.path(
            vec![
                at + vec2(-5.5, 2.0),
                at + vec2(-5.5, 5.5),
                at + vec2(5.5, 5.5),
                at + vec2(5.5, 2.0),
            ],
            c,
            1.5,
        );
        g.hit(
            Rect::from_center_size(at, vec2(22.0, 22.0)),
            Act::Do("save".into()),
        );
        let at = pos2(o.x + w - 20.0, b.center().y);
        let c = if mine {
            TEXT_DIM
        } else {
            TEXT_FAINT.gamma_multiply(0.6)
        };
        g.line(at + vec2(-5.0, -3.5), at + vec2(5.0, -3.5), c, 1.4);
        g.path(
            vec![
                at + vec2(-1.8, -3.5),
                at + vec2(-1.8, -5.0),
                at + vec2(1.8, -5.0),
                at + vec2(1.8, -3.5),
            ],
            c,
            1.4,
        );
        g.path(
            vec![
                at + vec2(-3.5, -3.5),
                at + vec2(-3.0, 5.0),
                at + vec2(3.0, 5.0),
                at + vec2(3.5, -3.5),
            ],
            c,
            1.4,
        );
        let act = if mine {
            Act::Do("delete-list".into())
        } else {
            Act::Still
        };
        g.hit(Rect::from_center_size(at, vec2(22.0, 22.0)), act);
        g.line(pos2(o.x, y + 34.0), pos2(o.x + w, y + 34.0), BORDER, 1.0);
        y + 34.0
    }

    fn fx_learn_row(&self, g: &mut Page, slot: &Slot, at: Spot, x: f32, y: f32, w: f32) -> f32 {
        let what = if slot.effect == "altaudio.sound_eraser" {
            "Sound"
        } else {
            "Noise"
        };
        let on = !matches!(at.track, MASTER) && at.track < BUS || at.track == WAVE;
        let on = on && self.fx_learn_range(at.track).is_some();
        g.button(
            r(x, y, x + 114.0, y + 20.0),
            "Learn from Selection",
            on,
            "learn",
        );
        let long = slot.params.get("printlen").copied().unwrap_or(0.0);
        let hint = if long > 0.0 {
            format!("{what} learned from {long:.2} s.")
        } else if what == "Sound" {
            "Nothing learned yet: select the sound to remove, as clean as you can find it, then Learn. Until then it changes nothing.".into()
        } else {
            "Nothing learned yet: select a pause with only the noise, then Learn. Until then it changes nothing.".into()
        };
        let mut y = y + 24.0;
        for l in crate::form::wrap(&hint, SMALL, false, w) {
            g.text(pos2(x, y + 8.0), Align2::LEFT_CENTER, &l, SMALL, TEXT_FAINT);
            y += 16.0;
        }
        y + 6.0
    }

    /// The selection a noise can be learned from, in seconds.
    pub(crate) fn fx_learn_range(&self, track: usize) -> Option<(f64, f64)> {
        let (a, b) = if track == WAVE {
            let (a, b) = self.doc_range()?;
            let rate = f64::from(self.wave_doc.as_ref()?.rate);
            (a as f64 / rate, b as f64 / rate)
        } else {
            let (a, b) = self.mt_selection?;
            (f64::from(a.min(b)), f64::from(a.max(b)))
        };
        (b > a).then_some((a, b))
    }

    pub(crate) fn fx_keep(&self, key: &str, v: Value) {
        let Some(dir) = &self.settings_dir else {
            return;
        };
        let mut all = crate::session::preferences::load_preferences(dir);
        all.insert(key.into(), v);
        let _ = crate::session::preferences::save_preferences(dir, all);
    }
}

fn power(g: &mut Page, at: Pos2, c: Color32) {
    g.line(at + vec2(0.0, -5.5), at + vec2(0.0, 0.0), c, 1.6);
    let arc: Vec<Pos2> = (0..=16)
        .map(|n| {
            let a = (40.0 + 280.0 * n as f32 / 16.0f32).to_radians();
            at + vec2(a.sin(), -a.cos()) * 4.8
        })
        .collect();
    g.path(arc, c, 1.5);
}

fn star(g: &mut Page, at: Pos2, on: bool, c: Color32) {
    let pts: Vec<Pos2> = (0..=10)
        .map(|n| {
            let a = (36.0 * n as f32).to_radians();
            let far = if n % 2 == 0 { 6.6 } else { 2.9 };
            at + vec2(a.sin(), -a.cos()) * far
        })
        .collect();
    if on {
        // A star is not convex: its middle and its five points are filled each on their own.
        for n in (0..10).step_by(2) {
            let (l, r) = (pts[(n + 9) % 10], pts[n + 1]);
            g.path(vec![l, pts[n], r, at, l], c, 1.6);
        }
        g.circle(at, 2.9, c, c, 1.0);
    }
    g.path(pts, c, 1.2);
}

/// Words in a box whose top right corner is at `at`.
fn note(g: &mut Page, at: Pos2, text: &str) {
    let mut lines = Vec::new();
    for part in text.split("\n\n") {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.extend(crate::form::wrap(part, SMALL, false, 280.0));
    }
    let b = r(
        at.x - 296.0,
        at.y,
        at.x,
        at.y + 12.0 + 15.0 * lines.len() as f32,
    );
    g.boxed(b, SURFACE_2, BORDER_STRONG, 3.0);
    for (n, l) in lines.iter().enumerate() {
        let y = b.min.y + 13.5 + 15.0 * n as f32;
        g.text(pos2(b.min.x + 8.0, y), Align2::LEFT_CENTER, l, SMALL, TEXT);
    }
}

pub(crate) fn draw(p: &P, w: f32, h: f32, view: &View, pointer: Option<Pos2>) {
    let Some(g) = view.fx_page(w, h, pointer) else {
        return;
    };
    p.p.rect_filled(
        g.win.translate(vec2(0.0, 5.0)).expand(6.0),
        10.0,
        Color32::from_black_alpha(60),
    );
    p.p.rect_filled(g.win, 6.0, SURFACE_2);
    paint(p, &g.draw);
    p.outline_round(g.win, BORDER, 6.0);
}

fn paint(p: &P, all: &[Draw]) {
    for d in all {
        match d {
            Draw::Box(b, fill, line, round) => {
                p.p.rect_filled(*b, *round, *fill);
                if *line != Color32::TRANSPARENT && line != fill {
                    p.outline_round(*b, *line, *round);
                }
            }
            Draw::Typed(b, s, size, c) => {
                let font = egui::FontId::proportional(*size);
                crate::typing::centred(p, *b, s, font, *c);
            }
            Draw::Line(a, b, c, w) => {
                p.p.line_segment([*a, *b], Stroke::new(*w, *c));
            }
            Draw::Path(pts, c, w) => {
                p.p.add(egui::Shape::line(pts.clone(), Stroke::new(*w, *c)));
            }
            Draw::Area(pts, base, c) => {
                let mut m = egui::epaint::Mesh::default();
                for (n, q) in pts.iter().enumerate() {
                    m.colored_vertex(*q, *c);
                    m.colored_vertex(pos2(q.x, *base), *c);
                    if n > 0 {
                        let i = n as u32 * 2;
                        m.add_triangle(i - 2, i - 1, i);
                        m.add_triangle(i - 1, i, i + 1);
                    }
                }
                p.p.add(egui::Shape::mesh(m));
            }
            Draw::Fade(b, top, foot) => {
                let mut m = egui::epaint::Mesh::default();
                m.colored_vertex(b.left_top(), *top);
                m.colored_vertex(b.right_top(), *top);
                m.colored_vertex(b.left_bottom(), *foot);
                m.colored_vertex(b.right_bottom(), *foot);
                m.add_triangle(0, 1, 2);
                m.add_triangle(1, 2, 3);
                p.p.add(egui::Shape::mesh(m));
            }
            Draw::Circle(at, radius, fill, line) => {
                p.p.circle(*at, *radius, *fill, *line);
            }
            Draw::Text(at, align, s, size, c, bold) => {
                let family = if *bold {
                    crate::theme::semibold()
                } else {
                    egui::FontFamily::Proportional
                };
                p.p.text(
                    *at,
                    *align,
                    crate::lang::tr(s),
                    FontId::new(*size, family),
                    *c,
                );
            }
            Draw::Icon(name, at, size, c) => crate::icons::draw(p, name, at.x, at.y, *size, *c),
        }
    }
}
