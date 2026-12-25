// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the Metronome track and the tempo strip do. The metronome's settings are the app's, kept
//! between runs; the tempo is the session's, and each change to it is one undo step.

use egui::{vec2, Pos2, Rect};
use serde_json::json;

use crate::form::Form;
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::{layout, r, Scene, View};
use crate::tempo_map::{self as map, Tempo, Values, BPM_MAX, BPM_MIN};
use crate::tempo_rows::{flags, head_boxes, text_of, Held, BETWEEN, ID, METRONOME, SOUNDS, STRIP};
use crate::theme::*;

const APP: &str = "app.settings";

/// The box that gives a change its tempo and time signature.
pub struct TempoBox {
    /// The change, by id.
    id: String,
    bpm: String,
    meter: String,
}

impl TempoBox {
    pub(crate) fn body(&self, f: &mut Form) {
        for (name, value, act) in [
            ("Beats per minute", &self.bpm, "words:bpm"),
            ("Time signature", &self.meter, "words:meter"),
        ] {
            let b = f.row(name, 130.0);
            f.field(
                r(b.min.x, b.min.y, b.min.x + 90.0, b.min.y + 22.0),
                value,
                act,
            );
        }
        f.para(
            "A time signature is written like 4/4, 3/4 or 6/8.",
            TEXT_DIM,
        );
    }

    pub(crate) fn feet() -> Vec<Foot> {
        vec![foot("Cancel", "close"), foot("OK", "apply").main()]
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        match what {
            "bpm" => self.bpm = text.to_string(),
            _ => self.meter = text.to_string(),
        }
    }
}

fn bpm_typed(text: &str) -> Option<f64> {
    let v: f64 = text.trim().replace(',', ".").parse().ok()?;
    let v = Some(v).filter(|v| v.is_finite() && *v > 0.0)?;
    Some(((v * 100.0).round() / 100.0).clamp(BPM_MIN, BPM_MAX))
}

impl View {
    pub(crate) fn load_beat(&mut self, app: Option<&serde_json::Value>) {
        let Some(app) = app else { return };
        let m = &app["metronome"];
        let yes = |k: &str, d: bool| m[k].as_bool().unwrap_or(d);
        let one = |k: &str, all: &[(&str, &str)]| {
            let v = m[k].as_str().unwrap_or_default();
            let known = all.iter().find(|a| a.0 == v).unwrap_or(&all[0]);
            known.0.to_string()
        };
        let b = &mut self.beat;
        b.music = app["musicMode"] == true;
        b.on = yes("on", false);
        b.muted = yes("muted", false);
        b.recording_only = m["when"] == "recording";
        b.level = m["levelDb"].as_f64().unwrap_or(-6.0).clamp(-40.0, 6.0) as f32;
        b.sound = one("sound", &SOUNDS);
        b.accent = yes("accent", true);
        b.between = one("subdivide", &BETWEEN);
    }

    fn save_beat(&mut self) {
        let b = self.beat.clone();
        self.save_preference(APP, |v| {
            v["metronome"] = json!({
                "on": b.on, "muted": b.muted, "levelDb": b.level, "sound": b.sound,
                "accent": b.accent, "subdivide": b.between,
                "when": if b.recording_only { "recording" } else { "always" },
            });
        });
    }

    /// Tells the engine what the metronome plays now. Done once a frame, so a recording that
    /// starts is heard with it.
    pub(crate) fn push_metronome(&self) {
        let b = &self.beat;
        let on = b.shows() && !b.muted && (!b.recording_only || self.recording);
        let made = json!({
            "on": on, "levelDb": b.level, "sound": b.sound, "accent": b.accent,
            "subdivide": b.between,
        });
        if let Ok(s) = serde_json::from_value(made) {
            crate::engine::metronome::set(s);
        }
    }

    pub(crate) fn toggle_metronome(&mut self) {
        self.beat.on = !self.beat.on;
        self.save_beat();
    }

    fn set_tempo(&mut self, t: &Tempo, label: &'static str) {
        if *t == self.tempo_now() {
            return;
        }
        let picked = (self.selected_track, self.selected_bus);
        self.run_ops_said(label, "The tempo did not change.", |_, _| {
            Ok(vec![json!({ "op": "set_tempo", "tempo": {
                "bpm": t.bpm, "beats_per_bar": t.beats_per_bar,
                "beat_unit": t.beat_unit.unwrap_or(4.0),
                "changes": t.changes.clone().unwrap_or_default(),
            } })])
        });
        (self.selected_track, self.selected_bus) = picked;
    }

    /// Where the strip's lane is.
    fn strip_lane(&self, w: f32, h: f32) -> Rect {
        let e = layout(w, h).editor;
        let y = e.min.y + 96.0 + self.timeline().met;
        let x1 = e.max.x - 14.0;
        r(x1 - crate::multitrack::lane_width(e), y, x1, y + STRIP)
    }

    /// The bar (from 1) nearest pixel column `x`, counted as if the change `id` were not there.
    fn bar_near(&self, w: f32, h: f32, x: f32, id: Option<&str>) -> f64 {
        let t = self.tempo_now();
        let t = id.map_or_else(|| t.clone(), |id| map::remove_change(&t, id));
        let s = self
            .timeline()
            .time(self.strip_lane(w, h).min.x, x)
            .max(0.0);
        map::nearest_bar(&t, map::seconds_to_beats(&t, f64::from(s))).max(1.0)
    }

    /// Adds a change at a bar, and opens its box when asked to.
    fn add_tempo(&mut self, bar: f64, edit: bool) {
        let id = crate::session::model::new_id().to_string();
        let (t, id) = map::add_change(&self.tempo_now(), bar, &id);
        self.set_tempo(&t, "Add Tempo Change");
        if edit {
            self.edit_tempo(&id);
        }
    }

    /// Edit > ... at the time `s` in seconds, from the ruler's menu.
    pub(crate) fn add_tempo_at(&mut self, s: f32) {
        let t = self.tempo_now();
        let beats = map::seconds_to_beats(&t, f64::from(s.max(0.0)));
        self.add_tempo(map::nearest_bar(&t, beats).max(1.0), false);
    }

    fn edit_tempo(&mut self, id: &str) {
        let segs = map::segments(&self.tempo_now());
        let Some(s) = segs.iter().find(|s| s.id.as_deref() == Some(id)) else {
            return;
        };
        let made = TempoBox {
            id: id.to_string(),
            bpm: text_of("words:bpm", s),
            meter: text_of("words:meter", s),
        };
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::Tempo(made)));
    }

    /// OK in that box. What is not a tempo or a time signature changes nothing.
    pub(crate) fn tempo_applied(&mut self) {
        let Some(Kind::Tempo(b)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        let (bpm, meter) = (bpm_typed(&b.bpm), map::parse_meter(&b.meter));
        let id = b.id.clone();
        let (Some(bpm), Some((top, unit))) = (bpm, meter) else {
            self.chosen = Some("Type a tempo from 20 to 400 and a time signature like 4/4.".into());
            return;
        };
        self.close_modal();
        let v = Values {
            bpm: Some(bpm),
            beats_per_bar: Some(top),
            beat_unit: Some(unit),
        };
        let t = map::edit_segment(&self.tempo_now(), Some(&id), &v);
        self.set_tempo(&t, "Tempo Change");
    }

    /// A field of the Metronome's header was typed in.
    pub(crate) fn tempo_typed(&mut self, what: &str, text: &str) {
        let t = self.tempo_now();
        let seg = map::segment_at_seconds(&t, f64::from(self.playhead.max(0.0)));
        let id = seg.id.as_deref();
        if what == "words:bpm" {
            if let Some(bpm) = bpm_typed(text) {
                let v = Values {
                    bpm: Some(bpm),
                    ..Default::default()
                };
                self.set_tempo(&map::edit_segment(&t, id, &v), "Tempo");
            }
        } else if let Some((top, unit)) = map::parse_meter(text) {
            let v = Values {
                beats_per_bar: Some(top),
                beat_unit: Some(unit),
                ..Default::default()
            };
            self.set_tempo(&map::edit_segment(&t, id, &v), "Time Signature");
        }
    }

    pub(crate) fn tempo_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        let e = layout(w, h).editor;
        let tl = self.timeline();
        let top = e.min.y + 96.0;
        if at.x < e.min.x || at.x > e.max.x || at.y < top || at.y >= top + tl.met + tl.strip {
            return false;
        }
        if at.y >= top + tl.met {
            let lane = self.strip_lane(w, h);
            let all = flags(None, lane, tl, &self.tempo_now());
            if let Some((s, _)) = all.into_iter().rev().find(|(_, b)| b.contains(at)) {
                let id = s.id.unwrap_or_default();
                self.beat.held = Some(Held::Flag(id, at, None));
            }
            return true;
        }
        let [mute, more, level, sound, bpm, meter] = head_boxes(e.min.x, top);
        if mute.contains(at) {
            self.beat.muted = !self.beat.muted;
            self.save_beat();
        } else if more.contains(at) {
            self.metronome_menu(at);
        } else if level.contains(at) {
            self.beat.held = Some(Held::Level(at, self.beat.level));
        } else if sound.contains(at) {
            let rows = SOUNDS.map(|(id, name)| (name.to_string(), format!("sound:{id}")));
            self.small.list = Some((ID, sound, rows.to_vec()));
        } else {
            let seg = map::segment_at_seconds(&self.tempo_now(), f64::from(self.playhead));
            for (b, what) in [(bpm, "words:bpm"), (meter, "words:meter")] {
                if b.contains(at) {
                    let now = text_of(what, &seg);
                    self.small.typing = Some((ID, what.into(), now, true));
                }
            }
        }
        true
    }

    fn metronome_menu(&mut self, at: Pos2) {
        let b = &self.beat;
        let row = |on: bool, label: &str, act: &str| {
            let mark = if on { "\u{2713} " } else { "" };
            (format!("{mark}{label}"), act.to_string())
        };
        let mut rows = vec![
            row(
                !b.recording_only,
                "Click: Playback and Recording",
                "when:always",
            ),
            row(b.recording_only, "Click: Recording Only", "when:recording"),
        ];
        for (id, name) in BETWEEN {
            let label = format!("Between Beats: {name}");
            rows.push(row(b.between == id, &label, &format!("between:{id}")));
        }
        rows.push(row(b.accent, "Higher Click on the First Beat", "accent"));
        rows.push(row(false, "Add Tempo Change at Nearest Bar", "here"));
        rows.push(row(false, "Turn Off Metronome", "off"));
        self.small.list = Some((ID, Rect::from_min_size(at, vec2(220.0, 1.0)), rows));
    }

    pub(crate) fn tempo_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        let e = layout(w, h).editor;
        let tl = self.timeline();
        let top = e.min.y + 96.0;
        if !e.contains(at) || at.y < top || at.y >= top + tl.met + tl.strip {
            return false;
        }
        if at.y < top + tl.met {
            self.metronome_menu(at);
            return true;
        }
        let lane = self.strip_lane(w, h);
        let all = flags(None, lane, tl, &self.tempo_now());
        let any = !all.is_empty();
        let hit = all.into_iter().rev().find(|(_, b)| b.contains(at));
        let id = hit.and_then(|(s, _)| s.id);
        let row = |l: &str, a: &str| (l.to_string(), a.to_string());
        let rows = if id.is_some() {
            vec![
                row("Edit Tempo and Time Signature...", "edit"),
                row("Delete Tempo Change", "remove"),
            ]
        } else {
            let mut rows = vec![row("Add Tempo Change Here", "add")];
            if any {
                rows.push(row("Delete All Tempo Changes", "clear"));
            }
            rows
        };
        self.beat.menu = Some((id, self.bar_near(w, h, at.x, None)));
        self.small.list = Some((ID, Rect::from_min_size(at, vec2(210.0, 1.0)), rows));
        true
    }

    pub(crate) fn tempo_act(&mut self, act: &str) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let menu = self.beat.menu.clone();
        match what {
            "sound" => self.beat.sound = rest.into(),
            "when" => self.beat.recording_only = rest == "recording",
            "between" => self.beat.between = rest.into(),
            "accent" => self.beat.accent = !self.beat.accent,
            "off" => self.beat.on = false,
            "here" => return self.add_tempo_at(self.playhead),
            "clear" => {
                let mut t = self.tempo_now();
                t.changes = Some(Vec::new());
                return self.set_tempo(&t, "Delete Tempo Changes");
            }
            _ => {
                match (what, menu) {
                    ("add", Some((_, bar))) => self.add_tempo(bar, true),
                    ("edit", Some((Some(id), _))) => self.edit_tempo(&id),
                    ("remove", Some((Some(id), _))) => {
                        let t = map::remove_change(&self.tempo_now(), &id);
                        self.set_tempo(&t, "Delete Tempo Change");
                    }
                    _ => {}
                }
                return;
            }
        }
        self.save_beat();
    }

    pub(crate) fn tempo_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        match self.beat.held.clone() {
            None => return false,
            Some(Held::Level(from, was)) => {
                let step = if self.shift { 0.04 } else { 0.2 };
                let by = (at.x - from.x) - (at.y - from.y);
                let to = ((was + by * step) * 10.0).round() / 10.0;
                self.beat.level = to.clamp(-40.0, 6.0);
            }
            Some(Held::Flag(id, from, bar)) => {
                if bar.is_some() || (at.x - from.x).abs() >= 3.0 {
                    let near = self.bar_near(w, h, at.x, Some(&id));
                    self.beat.held = Some(Held::Flag(id, from, Some(near)));
                }
            }
        }
        true
    }

    pub(crate) fn tempo_released(&mut self) {
        match self.beat.held.take() {
            Some(Held::Level(_, was)) if was != self.beat.level => self.save_beat(),
            Some(Held::Flag(id, _, Some(bar))) => {
                let t = map::move_change(&self.tempo_now(), &id, bar);
                self.set_tempo(&t, "Move Tempo Change");
            }
            _ => {}
        }
    }

    /// A double press: a flag's box opens, an empty spot of the strip gets a change, and the
    /// click's level goes back.
    pub(crate) fn tempo_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        let tl = self.timeline();
        let e = layout(w, h).editor;
        if tl.met > 0.0 && head_boxes(e.min.x, e.min.y + 96.0)[2].contains(at) {
            self.beat.held = None;
            self.beat.level = -6.0;
            self.save_beat();
            return true;
        }
        let lane = self.strip_lane(w, h);
        if tl.strip == 0.0 || !lane.contains(at) {
            return at.y >= e.min.y + 96.0
                && at.y < e.min.y + 96.0 + tl.met.min(METRONOME)
                && e.contains(at);
        }
        self.beat.held = None;
        let all = flags(None, lane, tl, &self.tempo_now());
        match all.into_iter().rev().find(|(_, b)| b.contains(at)) {
            Some((s, _)) => self.edit_tempo(&s.id.unwrap_or_default()),
            None => self.add_tempo(self.bar_near(w, h, at.x, None), true),
        }
        true
    }
}
