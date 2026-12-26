// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Effects > Pitch and Time > Pitch Tune and Pitch Curve: pulls a voice toward the notes of a key,
//! or bends its pitch along a line. The choices, the edit and what is said afterwards are the app's
//! own (`pitch_edit.rs`), and so is the work (`dsp/pitchedit.rs`).

use crate::dsp::pitchedit;
use crate::form::{Face, Form};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::pitch_edit::{
    describe_report, edit_for, is_no_change, sanitize_choices, Choices, Edit, MAX_CENTS, SCALES,
};
use crate::shell::{r, View};
use crate::theme::*;
use serde_json::json;
use std::sync::{Arc, Mutex};

const PREF: &str = "pitch.edit.choices";
const NOTES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const SCALE_NAMES: [&str; 5] = [
    "Chromatic (every note)",
    "Major",
    "Minor",
    "Major pentatonic",
    "Minor pentatonic",
];

pub struct Pitch {
    pub choices: Choices,
    scope: &'static str,
}

/// A setting on a slider: its lowest, its highest and its step.
fn span(what: &str) -> (f64, f64, f64) {
    match what {
        "strength" => (0.0, 100.0, 1.0),
        "speed" => (0.0, 300.0, 5.0),
        "most" => (10.0, MAX_CENTS, 10.0),
        _ => (-MAX_CENTS, MAX_CENTS, 5.0),
    }
}

impl Pitch {
    fn slider(f: &mut Form, label: &str, what: &str, v: f64, said: &str) {
        let b = f.row(label, 120.0);
        let (lo, hi, _) = span(what);
        let mut bar = b;
        bar.max.x -= 78.0;
        f.slide(bar, ((v - lo) / (hi - lo)) as f32, &format!("slide:{what}"));
        let mut right = b;
        right.min.x = right.max.x - 70.0;
        f.text_right(right, said, FONT_SIZE, TEXT, Face::Plain);
    }

    pub(crate) fn body(&self, f: &mut Form) {
        let (c, scope) = (&self.choices, self.scope);
        f.para(&format!("Works on {scope}. Made for one voice or instrument at a time and for small moves. Breaths, consonants and silence are left as they are."), TEXT_DIM);
        f.choices(
            &["Tune to a key", "Bend (pitch curve)"],
            usize::from(c.bend),
            26.0,
            |n| format!("pitch-mode:{n}"),
        );
        f.gap(34.0);
        let cents = |v: f64| format!("{v:.0} cents");
        if !c.bend {
            let b = f.row("Key", 120.0);
            f.pick(b, NOTES[c.key as usize % 12], true, "list:key");
            let b = f.row("Scale", 120.0);
            let at = SCALES.iter().position(|s| *s == c.scale).unwrap_or(0);
            f.pick(b, SCALE_NAMES[at], true, "list:scale");
            let speed = match c.speed_ms {
                0.0 => "instant".into(),
                v => format!("{v:.0} ms"),
            };
            Self::slider(
                f,
                "Strength",
                "strength",
                c.strength,
                &format!("{:.0}%", c.strength),
            );
            Self::slider(f, "Speed", "speed", c.speed_ms, &speed);
            Self::slider(
                f,
                "Leave alone past",
                "most",
                c.max_cents,
                &cents(c.max_cents),
            );
            f.gap(4.0);
            f.fine("Strength is how much of the way to the note it goes. A low speed number follows the correction quickly (the effect people hear as robotic); a higher one keeps the natural slides. Notes further off than the last setting are left alone, since they are probably meant.");
        } else {
            Self::slider(
                f,
                "At the start",
                "start",
                c.bend_start,
                &cents(c.bend_start),
            );
            let b = f.at(0.0, 120.0, 26.0);
            f.tick(b, c.bend_middle.is_some(), "In the middle", "pitch-middle:");
            match c.bend_middle {
                Some(v) => Self::slider(f, "", "middle", v, &cents(v)),
                None => {
                    let mut b = f.row("", 120.0);
                    f.quiet_slide(r(b.min.x, b.min.y, b.max.x - 78.0, b.max.y), 0.5);
                    b.min.x = b.max.x - 70.0;
                    f.text_right(b, "-", FONT_SIZE, TEXT, Face::Plain);
                }
            }
            Self::slider(f, "At the end", "end", c.bend_end, &cents(c.bend_end));
            f.gap(4.0);
            f.fine(&format!("100 cents is one semitone. The pitch moves in straight lines between these points, across {scope}."));
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        vec![
            foot("Cancel", "close"),
            foot("Apply", "pitch-apply")
                .main()
                .when(!is_no_change(&self.choices)),
        ]
    }

    pub(crate) fn list(which: &str) -> Vec<(String, String)> {
        let names: &[&str] = if which == "key" { &NOTES } else { &SCALE_NAMES };
        let row = |(n, name): (usize, &&str)| (name.to_string(), format!("pitch-{which}:{n}"));
        names.iter().enumerate().map(row).collect()
    }

    /// A slider was put `share` of the way along.
    pub(crate) fn slid(&mut self, what: &str, share: f32) {
        let (lo, hi, step) = span(what);
        let v = lo + f64::from(share.clamp(0.0, 1.0)) * (hi - lo);
        let v = ((v / step).round() * step).clamp(lo, hi);
        let c = &mut self.choices;
        match what {
            "strength" => c.strength = v,
            "speed" => c.speed_ms = v,
            "most" => c.max_cents = v,
            "start" => c.bend_start = v,
            "middle" => c.bend_middle = Some(v),
            _ => c.bend_end = v,
        }
    }
}

/// The same edit as the pitch engine takes it.
fn for_engine(e: Edit) -> Result<pitchedit::Edit, String> {
    let v = match e {
        Edit::Tune {
            key,
            scale,
            strength,
            speed_ms,
            max_cents,
        } => json!({
            "kind": "tune", "key": key as i64, "scale": scale, "strength": strength,
            "speedMs": speed_ms, "maxCents": max_cents,
        }),
        Edit::Bend { points } => json!({ "kind": "bend", "points": points }),
    };
    serde_json::from_value(v).map_err(|e| e.to_string())
}

impl View {
    /// Opens the dialog on the selection or the whole file. False when `path` is not one of the two.
    pub(crate) fn open_pitch(&mut self, path: &str) -> bool {
        let bend = path.contains("> Pitch Curve");
        if !bend && !path.contains("> Pitch Tune") {
            return false;
        }
        if self.work_range().is_none_or(|(a, b)| b <= a) {
            self.chosen = Some("Open an audio file in the Waveform editor first.".into());
            return true;
        }
        let saved = self.settings_dir.as_deref().and_then(|d| {
            crate::session::preferences::load_preferences(d)
                .get(PREF)
                .cloned()
        });
        let mut choices = sanitize_choices(&saved.unwrap_or_default());
        choices.bend = bend;
        let scope = match self.doc_range() {
            Some(_) => "the selection",
            None => "the whole file",
        };
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::Pitch(Pitch { choices, scope })));
        true
    }

    pub(crate) fn pitch_act(&mut self, what: &str, rest: &str) {
        let Some(Kind::Pitch(p)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        let c = &mut p.choices;
        let n: usize = rest.parse().unwrap_or(0);
        match what {
            "pitch-mode" => c.bend = n == 1,
            "pitch-key" => c.key = n as f64,
            "pitch-scale" => c.scale = SCALES[n.min(4)].into(),
            "pitch-middle" => {
                c.bend_middle = match c.bend_middle {
                    Some(_) => None,
                    None => Some(0.0),
                }
            }
            "pitch-apply" => {
                let c = c.clone();
                self.apply_pitch(c);
            }
            _ => {}
        }
    }

    fn apply_pitch(&mut self, c: Choices) {
        self.save_preference(PREF, |v| {
            *v = json!({
                "mode": if c.bend { "bend" } else { "tune" },
                "key": c.key, "scale": c.scale, "strength": c.strength, "speedMs": c.speed_ms,
                "maxCents": c.max_cents, "bendStart": c.bend_start, "bendEnd": c.bend_end,
                "bendMiddle": c.bend_middle,
            });
        });
        let (Some((a, b)), Some(doc)) = (self.work_range(), self.wave_doc.as_ref()) else {
            return;
        };
        let (sources, rate) = (doc.clip_sources(), doc.rate);
        let label = if c.bend { "Pitch Curve" } else { "Pitch Tune" };
        let told = Arc::new(Mutex::new(None));
        let tell = told.clone();
        let said = Box::new(move || told.lock().ok().and_then(|mut t| t.take()));
        self.bake_beside(label, (a, b), false, said, move || {
            // The pitch is read over all of it before any of it is moved.
            let mut audio = vec![0.0; (b - a) as usize * 2];
            crate::sound::mix_into(&sources, a, &mut audio, &mut Vec::new(), false);
            let (out, r) = pitchedit::apply(&audio, 2, rate, &for_engine(edit_for(&c))?);
            if r.voiced == 0 {
                return Err("No clear pitch was found in this audio. Select a stretch of a single voice or instrument.".into());
            }
            if let Ok(mut t) = tell.lock() {
                *t = Some(describe_report(
                    r.frames as f64,
                    r.voiced as f64,
                    r.moved as f64,
                ));
            }
            let mut at = 0;
            Ok(Box::new(move |piece: &[f32], _| {
                let to = (at + piece.len()).min(out.len());
                let part = out[at..to].to_vec();
                at = to;
                part
            }))
        });
    }
}
