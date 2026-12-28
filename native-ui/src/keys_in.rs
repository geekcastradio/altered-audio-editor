// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Playing and recording MIDI tracks from a keyboard: which tracks are armed and what they sound
//! like, which keyboard each listens to, and where the notes go when recording ends.

#![cfg_attr(any(test, not(feature = "media")), allow(dead_code, unused_imports))]

use std::collections::HashMap;
use std::time::{Duration, Instant};

use egui::{vec2, Pos2, Rect};
use serde_json::Value;

use crate::midi_take::{place, Played};
use crate::multitrack::DemoTrack;
use crate::recording::RecordPlan;
use crate::shell::View;

/// How often the armed tracks are looked at.
const EVERY: Duration = Duration::from_millis(200);

pub const ARM: &str = "Arm for recording: play the instrument from a MIDI keyboard, and Record keeps the notes. MIDI Input in the track's right-click menu picks the keyboard.";

/// What is known of the keyboards.
#[derive(Default)]
pub struct KeysIn {
    /// When the armed tracks were last looked at, and what the recorder was told.
    told: Option<(Instant, String)>,
    /// What was played, by track, until the takes are in.
    pub(crate) took: Vec<(usize, Vec<Played>)>,
    /// The track whose list of keyboards opens once they are found.
    ask: Option<usize>,
    /// Where the last right press was.
    pub(crate) at: Pos2,
}

impl View {
    /// Whether a MIDI track is armed and MIDI is in use.
    pub(crate) fn keys_armed(&self) -> bool {
        self.beat.music && self.tracks.iter().any(|t| t.armed && t.midi.is_some())
    }

    #[cfg(all(feature = "media", not(test)))]
    /// The armed MIDI tracks are played from a keyboard: tells the recorder which they are and
    /// what they sound like, when that changed.
    pub(crate) fn sync_keys(&mut self) {
        let soon = |t: &(Instant, String)| t.0.elapsed() < EVERY;
        let armed = self.keys_armed();
        let was = self.keys_in.told.as_ref();
        if (!armed && was.is_none_or(|t| t.1.is_empty())) || was.is_some_and(soon) {
            return;
        }
        let (tracks, tempo) = if armed {
            self.armed_midi()
        } else {
            (Vec::new(), Value::Null)
        };
        let bound = self.surface.bound_notes();
        let now = match tracks.is_empty() {
            true => String::new(),
            false => format!("{tracks:?}{tempo:?}{bound:?}"),
        };
        let was = self.keys_in.told.replace((Instant::now(), now.clone()));
        if was.is_some_and(|w| w.1 == now) {
            return;
        }
        let ports: Option<Vec<String>> = tracks
            .iter()
            .map(|(i, _)| Some(self.tracks[*i].row.input.clone()).filter(|p| !p.is_empty()))
            .collect();
        self.surface.say.push(crate::surface::Say::Keys(ports));
        if let Some(rec) = self.recorder.as_mut() {
            rec.keys(tracks, tempo, bound);
        }
    }

    /// The armed MIDI tracks as the session file has them, without their clips, and the tempo.
    #[cfg(all(feature = "media", not(test)))]
    fn armed_midi(&self) -> (Vec<(usize, Value)>, Value) {
        let Ok(s) = self.session_now() else {
            return (Vec::new(), Value::Null);
        };
        let tracks = s.tracks.iter().enumerate();
        let mine = tracks.filter(|(i, _)| {
            let t = self.tracks.get(*i);
            t.is_some_and(|t| t.armed && t.midi.is_some())
        });
        let all = mine.filter_map(|(i, t)| {
            let mut t = t.clone();
            t.clips.clear();
            t.midi_clips.clear();
            Some((i, serde_json::to_value(t).ok()?))
        });
        let tempo = serde_json::to_value(&s.tempo).unwrap_or_default();
        (all.collect(), tempo)
    }

    #[cfg(not(all(feature = "media", not(test))))]
    pub(crate) fn sync_keys(&mut self) {}

    #[cfg(not(all(feature = "media", not(test))))]
    pub(crate) fn ask_keyboards(&mut self, _: usize) {}

    /// The session is at least as long as what was played.
    pub(crate) fn reach_keys(&mut self) {
        #[cfg(all(feature = "media", not(test)))]
        self.reach_midi();
    }

    /// Puts what was played on its tracks in `after`. True when there was anything.
    pub(crate) fn keys_onto(
        &mut self,
        after: &mut [DemoTrack],
        plan: Option<(RecordPlan, f64)>,
        from: f32,
    ) -> bool {
        let took = std::mem::take(&mut self.keys_in.took);
        let range = match plan {
            Some((p, rate)) => {
                let punch = p.punch.map_or((p.at, f64::INFINITY), |b| b);
                (punch.0 / rate, punch.1 / rate)
            }
            None => (f64::from(from), f64::INFINITY),
        };
        let tempo = self.tempo_now();
        let mut any = false;
        for (i, played) in took {
            let Some(t) = after.get_mut(i) else { continue };
            let name = t.name.clone();
            let Some(midi) = &mut t.midi else { continue };
            let id = uuid::Uuid::new_v4().to_string();
            if let Some(clips) = place(&midi.clips, &played, range, &tempo, &id, &name) {
                midi.clips = clips;
                any = true;
            }
        }
        any
    }

    /// Only a keyboard was recorded: there are no takes to wait for.
    pub(crate) fn land_keys(&mut self) {
        let plan = self.record_plan.take();
        let Some(taking) = self.taking.take() else {
            return;
        };
        self.meter_key.clear();
        let mut after = self.tracks.clone();
        if self.keys_onto(&mut after, plan, taking.from) {
            self.arrange("Record", after);
            self.reach_keys();
        } else {
            self.playhead = taking.from;
            self.chosen = Some("Nothing was recorded.".into());
        }
    }

    #[cfg(all(feature = "media", not(test)))]
    /// Asks which keyboards there are, to choose the one track `i` listens to.
    pub(crate) fn ask_keyboards(&mut self, i: usize) {
        self.keys_in.ask = Some(i);
        self.surface.say.push(crate::surface::Say::Look);
    }

    #[cfg(all(feature = "media", not(test)))]
    /// The keyboards were found.
    pub fn keyboards_found(&mut self, names: &[String]) {
        let Some(i) = self.keys_in.ask.take() else {
            return;
        };
        let Some(t) = self.tracks.get(i).filter(|t| t.midi.is_some()) else {
            return;
        };
        let now = &t.row.input;
        let row = |name: &str, label: String| {
            let mark = if name == now { "\u{2713} " } else { "" };
            (format!("{mark}{label}"), format!("keys:{name}"))
        };
        let mut rows = vec![row("", "All MIDI Inputs".into())];
        rows.extend(names.iter().map(|n| row(n, n.clone())));
        if !now.is_empty() && !names.contains(now) {
            rows.push(row(now, format!("{now} (not connected)")));
        }
        if names.is_empty() {
            self.chosen = Some("No MIDI inputs found.".into());
        }
        self.midi.of(i);
        let at = self.keys_in.at;
        let from = Rect::from_min_size(at, vec2(260.0, 1.0));
        self.small.list = Some((crate::midi_acts::ID, from, rows));
        self.list_as_menu(at);
    }

    /// The keyboard track `i` listens to; empty is all of them.
    pub(crate) fn set_keyboard(&mut self, i: usize, name: &str) {
        self.edit_rows("Track Input", |k, r| {
            if k == i {
                r.input = name.to_string();
            }
        });
    }
}

/// By track, what each armed one heard, from the keys the recorder was given.
pub fn by_track(got: Vec<(String, Vec<Played>)>) -> Vec<(usize, Vec<Played>)> {
    let mut all: HashMap<usize, Vec<Played>> = HashMap::new();
    for (key, played) in got {
        if let Ok(i) = key.parse() {
            all.entry(i).or_default().extend(played);
        }
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|a| a.0);
    all
}
