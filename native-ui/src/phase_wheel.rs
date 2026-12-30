// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Phase Wheel: how two signals of what plays line up, frequency by frequency, as
//! `PhaseWheelPanel.svelte` shows it. A dot's distance from the middle is its frequency, its angle
//! the phase of the second signal against the first (up together, down opposite), its size and
//! brightness how loud it is. The numbers are the app's own (`engine::scope`).

use crate::engine::scope::{analyse, latest, Phase, Signal, SIZES};
use crate::shell::{r, Scene, View, P};
use crate::theme::*;
use egui::{pos2, Color32, Pos2, Rect, Stroke};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::time::{Duration, Instant};

pub const ID: &str = "phase-wheel";
const RATES: [u32; 4] = [15, 30, 60, 120];
const SIGNALS: [(&str, &str); 4] = [
    ("left", "Left"),
    ("right", "Right"),
    ("mid", "Mid (L+R)"),
    ("side", "Side (L-R)"),
];
/// The pickers' rows, from the bottom of the panel up.
const FOOT: f32 = 104.0;

fn signal(id: &str) -> Signal {
    match id {
        "right" => Signal::Right,
        "mid" => Signal::Mid,
        "side" => Signal::Side,
        _ => Signal::Left,
    }
}

fn name_of(id: &str) -> &'static str {
    SIGNALS.iter().find(|s| s.0 == id).map_or("Left", |s| s.1)
}

/// What the wheel compares and how often.
pub struct Wheel {
    a: String,
    b: String,
    size: usize,
    fps: u32,
    palette: Vec<Color32>,
    now: RefCell<Option<(Instant, Look, Phase)>>,
    /// The pictures before it while playing, newest first: they fade behind it.
    trail: RefCell<std::collections::VecDeque<Phase>>,
}

/// How much one picture dims the one before it, and how many are still seen.
const FADE: f32 = 0.35;
const TRAIL: usize = 7;

/// What a still picture was made of.
#[derive(Clone, PartialEq)]
struct Look {
    playing: bool,
    at: i64,
    length: u64,
    a: String,
    b: String,
    size: usize,
}

impl Default for Wheel {
    fn default() -> Self {
        Self {
            a: "left".into(),
            b: "right".into(),
            size: 4096,
            fps: 60,
            palette: palette("", ""),
            now: RefCell::new(None),
            trail: Default::default(),
        }
    }
}

fn palette(low: &str, high: &str) -> Vec<Color32> {
    use crate::colors::{hex_to_rgb, ramp, PHASE_HIGH, PHASE_LOW};
    let pick = |own: &str, d: &str| {
        hex_to_rgb(own)
            .or_else(|| hex_to_rgb(d))
            .unwrap_or([255.0; 3])
    };
    let (low, high) = (pick(low, PHASE_LOW), pick(high, PHASE_HIGH));
    (0..64)
        .map(|i| {
            let c = ramp(low, high, f64::from(i) / 63.0);
            Color32::from_rgb(c[0].round() as u8, c[1].round() as u8, c[2].round() as u8)
        })
        .collect()
}

/// The four pickers at the bottom: what each chooses, its words, what it shows and its box.
fn pickers(rect: Rect, w: &Wheel) -> [(&'static str, &'static str, String, Rect); 4] {
    let half = (rect.width() - 18.0) / 2.0;
    let at = |i: usize| {
        let x = rect.min.x + 6.0 + (i % 2) as f32 * (half + 6.0);
        let y = rect.max.y - FOOT + 54.0 + (i / 2) as f32 * 24.0;
        r(x + 62.0, y, x + half, y + 20.0)
    };
    [
        ("a", "Signal", name_of(&w.a).into(), at(0)),
        ("b", "Compare to", name_of(&w.b).into(), at(1)),
        ("size", "Samples", w.size.to_string(), at(2)),
        ("fps", "Refresh", format!("{} fps", w.fps), at(3)),
    ]
}

impl View {
    pub(crate) fn load_phase_wheel(&mut self, app: Option<&Value>) {
        let Some(app) = app else { return };
        let (v, w) = (&app["phaseWheel"], &mut self.wheel);
        let known = |v: &Value, d: &str| {
            let id = v.as_str().unwrap_or(d);
            let ok = SIGNALS.iter().any(|s| s.0 == id);
            if ok { id } else { d }.to_string()
        };
        w.a = known(&v["a"], "left");
        w.b = known(&v["b"], "right");
        let n = v["size"].as_u64().unwrap_or(4096) as usize;
        w.size = if SIZES.contains(&n) { n } else { 4096 };
        let n = v["fps"].as_u64().unwrap_or(60) as u32;
        w.fps = if RATES.contains(&n) { n } else { 60 };
        let c = |k: &str| app["colors"][k].as_str().unwrap_or_default().to_string();
        w.palette = palette(&c("phaseLow"), &c("phaseHigh"));
    }

    /// A press on one of the wheel's pickers opens its list. True when it was in the panel.
    pub(crate) fn wheel_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) || at.y < rect.min.y + 24.0 {
            return false;
        }
        let Some((what, _, _, from)) = pickers(rect, &self.wheel)
            .into_iter()
            .find(|p| p.3.contains(at))
        else {
            return true;
        };
        let rows = match what {
            "a" | "b" => SIGNALS
                .iter()
                .map(|s| (s.1.to_string(), format!("{what}:{}", s.0)))
                .collect(),
            "size" => SIZES
                .iter()
                .map(|n| (n.to_string(), format!("size:{n}")))
                .collect(),
            _ => RATES
                .iter()
                .map(|n| (format!("{n} fps"), format!("fps:{n}")))
                .collect(),
        };
        self.small.list = Some((ID, from, rows));
        true
    }

    /// A right press on the wheel: its two colours.
    pub(crate) fn wheel_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        let on = rect.contains(at) && at.y > rect.min.y + 24.0;
        if on {
            let c = self.saved_value("app.settings")["colors"].clone();
            let own = |k: &str| c[k].as_str().unwrap_or_default().to_string();
            let pair = [own("phaseLow"), own("phaseHigh")];
            self.modal = Some(crate::modal::Modal::of(crate::modal::Kind::Pair(
                crate::color_pair::Pair {
                    own: pair,
                    spectrum: false,
                    side: 0,
                },
            )));
        }
        on
    }

    /// Shows the wheel in these colours and keeps them. Empty is the built-in one.
    pub(crate) fn wheel_colours(&mut self, [low, high]: [String; 2]) {
        self.wheel.palette = palette(&low, &high);
        self.save_preference("app.settings", |v| {
            if !v["colors"].is_object() {
                v["colors"] = json!({});
            }
            v["colors"]["phaseLow"] = json!(low);
            v["colors"]["phaseHigh"] = json!(high);
        });
    }

    pub(crate) fn wheel_act(&mut self, what: &str, rest: &str) {
        let w = &mut self.wheel;
        let n: usize = rest.parse().unwrap_or(0);
        match what {
            "a" => w.a = rest.to_string(),
            "b" => w.b = rest.to_string(),
            "size" => w.size = n,
            "fps" => w.fps = n as u32,
            _ => return,
        }
        let (a, b, size, fps) = (w.a.clone(), w.b.clone(), w.size, w.fps);
        self.save_preference("app.settings", |v| {
            v["phaseWheel"] = json!({ "size": size, "fps": fps, "a": a, "b": b });
        });
    }

    /// The sound compared now: what plays, or what is just before the playhead of a file.
    fn wheel_sound(&self) -> Vec<[f32; 2]> {
        let n = self.wheel.size;
        let file = self
            .wave_doc
            .as_ref()
            .filter(|_| !self.playing && self.scene == Scene::Waveform);
        let (sources, rate) = match file {
            Some(doc) => (doc.clip_sources(), doc.rate),
            None if self.playing => return latest(n),
            None => (self.sources(self.session_rate), self.session_rate),
        };
        let at = (f64::from(self.playhead) * f64::from(rate)) as u64;
        let from = at.saturating_sub(n as u64);
        let mut buf = vec![0.0f32; n * 2];
        let mut scratch = Vec::new();
        crate::sound::mix_into(&sources, from, &mut buf, &mut scratch, false);
        buf.as_chunks::<2>().0.to_vec()
    }

    fn turn_wheel(&self) {
        let w = &self.wheel;
        let look = Look {
            playing: self.playing,
            at: (self.playhead * 1000.0) as i64,
            length: self.wave.length,
            a: w.a.clone(),
            b: w.b.clone(),
            size: w.size,
        };
        let mut now = w.now.borrow_mut();
        let fresh = match now.as_ref() {
            Some((t, of, _)) if self.playing => {
                of.playing && t.elapsed() < Duration::from_secs_f32(1.0 / w.fps as f32 - 0.002)
            }
            Some((_, of, _)) => *of == look,
            None => false,
        };
        if fresh {
            return;
        }
        let rate = match &self.wave_doc {
            Some(d) if self.scene == Scene::Waveform => d.rate,
            _ if !self.playing => self.session_rate,
            _ => crate::engine::scope::rate(),
        };
        let phase = analyse(&self.wheel_sound(), signal(&w.a), signal(&w.b), rate);
        let mut trail = w.trail.borrow_mut();
        match now.take() {
            Some((_, of, was)) if self.playing && of.playing => {
                trail.push_front(was);
                trail.truncate(TRAIL);
            }
            _ => trail.clear(),
        }
        *now = Some((Instant::now(), look, phase));
    }
}

pub(crate) fn draw(p: &P, w: f32, h: f32, view: &View) {
    let rect = view.dock.rect(w, h, ID);
    if rect == crate::dock::HIDDEN {
        return;
    }
    p.rect(rect, SURFACE_1);
    view.turn_wheel();
    let now = view.wheel.now.borrow();
    let Some((_, _, phase)) = now.as_ref() else {
        return;
    };
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(rect));
    let p = &P { p: &inside };
    let space = r(
        rect.min.x + 6.0,
        rect.min.y + 28.0,
        rect.max.x - 6.0,
        rect.max.y - FOOT,
    );
    let side = space.width().min(space.height()).max(60.0);
    let mid = pos2(space.center().x, space.min.y + side / 2.0);
    let ring = side / 2.0 - 14.0;
    p.rect(
        Rect::from_center_size(mid, egui::vec2(side, side)),
        Color32::from_rgb(10, 10, 12),
    );
    let faint = Stroke::new(1.0, Color32::from_white_alpha(26));
    for f in [0.25, 0.5, 0.75] {
        p.p.circle_stroke(mid, ring * f, faint);
    }
    p.p.line_segment(
        [pos2(mid.x - ring, mid.y), pos2(mid.x + ring, mid.y)],
        faint,
    );
    p.p.line_segment(
        [pos2(mid.x, mid.y - ring), pos2(mid.x, mid.y + ring)],
        faint,
    );
    p.p.circle_stroke(mid, ring, Stroke::new(1.5, ACCENT));
    let ink = Color32::from_white_alpha(140);
    p.text_center(mid.x, mid.y - ring - 7.0, "in phase", 10.0, ink);
    p.text_center(mid.x, mid.y + ring + 7.0, "opposite", 10.0, ink);
    p.text_right(mid.x + ring - 4.0, mid.y - 7.0, "+90\u{b0}", 10.0, ink);
    p.text(mid.x - ring + 4.0, mid.y - 7.0, "-90\u{b0}", 10.0, ink);
    let trail = view.wheel.trail.borrow();
    let faded = |n: usize| (1.0 - FADE).powi(n as i32);
    let old = trail.iter().enumerate().rev();
    let all = old.map(|(n, q)| (faded(n + 1), q)).chain([(1.0, phase)]);
    for (seen, b) in all.flat_map(|(s, q)| q.bins.iter().map(move |b| (s, b))) {
        if b.level <= 0.0 {
            continue;
        }
        let far = (0.04 + 0.96 * b.pitch) * ring;
        let at = pos2(mid.x + far * b.phase.sin(), mid.y - far * b.phase.cos());
        let c = view.wheel.palette[((b.pitch * 63.0).round() as usize).min(63)];
        let shine = ((0.15 + 1.1 * b.level) * (0.5 + 0.5 * b.coherence)).min(0.85);
        p.p.circle_filled(at, 1.2 + 2.4 * b.level, c.gamma_multiply(shine * seen));
    }
    if !view.playing {
        let said = "Stopped: the audio at the playhead.";
        // The short form where the long one would run into the wheel's own words.
        let free = mid.x - space.min.x - 30.0;
        let said = if p.width(said, 10.0) > free {
            "Stopped"
        } else {
            said
        };
        p.text(space.min.x + 6.0, space.min.y + 9.0, said, 10.0, TEXT_DIM);
    }
    // The colours by frequency.
    let y = rect.max.y - FOOT + 10.0;
    p.text(rect.min.x + 6.0, y, "20 Hz", 10.5, TEXT_DIM);
    p.text_right(rect.max.x - 6.0, y, "20 kHz", 10.5, TEXT_DIM);
    let (x0, x1) = (rect.min.x + 44.0, rect.max.x - 48.0);
    let step = (x1 - x0) / 64.0;
    for (i, c) in view.wheel.palette.iter().enumerate() {
        let x = x0 + i as f32 * step;
        p.rect(r(x, y - 3.0, x + step + 0.5, y + 3.0), *c);
    }
    // The correlation of the two.
    let y = rect.max.y - FOOT + 32.0;
    let c = phase.correlation.clamp(-1.0, 1.0);
    let ink = if c < 0.0 { DANGER } else { VALUE };
    p.text(rect.min.x + 6.0, y, "-1", 10.5, TEXT_DIM);
    p.text(rect.max.x - 62.0, y, "+1", 10.5, TEXT_DIM);
    p.text_right(rect.max.x - 6.0, y, &format!("{c:+.2}"), 11.0, ink);
    let (x0, x1) = (rect.min.x + 24.0, rect.max.x - 68.0);
    p.rect(r(x0, y - 3.0, x1, y + 3.0), SURFACE_0);
    p.vline((x0 + x1) / 2.0, y - 5.0, y + 5.0, BORDER_STRONG);
    let x = x0 + (c + 1.0) / 2.0 * (x1 - x0);
    p.rect(r(x - 1.5, y - 5.0, x + 1.5, y + 5.0), ink);
    for (_, words, shown, b) in pickers(rect, &view.wheel) {
        p.text(
            b.min.x - 60.0,
            b.center().y,
            words,
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
        p.rect(b, SURFACE_0);
        p.outline(b, BORDER_STRONG);
        p.text(b.min.x + 6.0, b.center().y, &shown, FONT_SIZE_SMALL, TEXT);
        p.chevron(b.max.x - 10.0, b.center().y, TEXT_DIM);
    }
}
