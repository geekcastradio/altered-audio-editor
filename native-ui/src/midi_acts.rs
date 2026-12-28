// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the MIDI lanes do: choose, move, copy, stretch and level clips, the menus of a clip, a lane
//! and an instrument, adding MIDI tracks, and MIDI files in and out. Each change is one undo step
//! of the app's own operations.

use std::collections::BTreeSet;
use std::path::Path;

use egui::{vec2, Pos2, Rect};
use serde_json::{json, Value};

use crate::midi_edit::{self as rules, Clip};
use crate::midi_lane::{level_handle, x_of, Grab, Held};
use crate::multitrack::{Hit, Slot};
use crate::music_midi_rules::{clip_length_for, track_notes, Note};
use crate::session::model::{new_id, TrackKind};
use crate::shell::{layout, r, View};
use crate::tempo_map::{seconds_to_beats, segments};

pub const ID: &str = "midi-lane";
pub const NAME_PROMPT: &str = "prompt:midi-clip-name";
/// How near a clip's right edge takes hold of it.
const EDGE: f32 = 6.0;

/// What the lanes remember for the menus.
#[derive(Default)]
pub struct Acts {
    /// The track, clip and beat the open menu is for.
    menu: Option<(usize, Option<String>, f64)>,
    naming: Option<(usize, String)>,
    /// Copied notes, and the key height last used, while the window is open.
    pub copied: Vec<rules::Note>,
    pub row: Option<f32>,
    pub want_import: bool,
    pub want_export: bool,
    /// A note to be heard: the instrument, pitch, velocity (0 to 1) and seconds.
    pub want_note: Option<(Slot, u8, f32, f64)>,
}

impl Acts {
    /// The open list is for track `i`.
    pub(crate) fn of(&mut self, i: usize) {
        self.menu = Some((i, None, 0.0));
    }
}

fn new_name() -> String {
    new_id().to_string()
}

impl View {
    fn midi_clips(&self, i: usize) -> Vec<Clip> {
        let midi = self.tracks.get(i).and_then(|t| t.midi.as_ref());
        midi.map(|m| m.clips.clone()).unwrap_or_default()
    }

    /// Puts `clips` on track `i` in place of its own, as one step.
    pub(crate) fn set_midi_clips(&mut self, i: usize, clips: &[Clip], label: &'static str) {
        let picked = self.selected_track;
        self.run_ops_said(label, "Nothing changed.", |s, _| {
            let t = s.tracks.get(i).ok_or("The track is gone.")?;
            Ok(vec![
                json!({ "op": "set_midi_clips", "track_id": t.id, "clips": clips }),
            ])
        });
        self.selected_track = picked;
        self.reach_midi();
    }

    /// The session is at least as long as its MIDI clips.
    pub(crate) fn reach_midi(&mut self) {
        let t = self.tempo_now();
        let midi = self.tracks.iter().filter_map(|t| t.midi.as_ref());
        let ends = midi.flat_map(|m| m.clips.iter().map(|c| c.start + c.length));
        let end = crate::tempo_map::beats_to_seconds(&t, ends.fold(0.0, f64::max));
        self.end = self.end.max(end as f32);
    }

    fn lane_beat(&self, w: f32, h: f32, x: f32) -> f64 {
        let s = crate::multitrack::time_at(layout(w, h).editor, self.timeline(), x);
        seconds_to_beats(&self.tempo_now(), f64::from(s))
    }

    /// The clip under `at` on track `i`, with its box.
    fn midi_clip_at(&self, w: f32, h: f32, i: usize, at: Pos2) -> Option<(Clip, Rect)> {
        let editor = layout(w, h).editor;
        let tl = self.timeline();
        let clips = &self.tracks.get(i)?.midi.as_ref()?.clips;
        let c = rules::clip_at_beat(clips, self.lane_beat(w, h, at.x))?;
        let places = crate::rows::places(&self.tracks, &self.master.buses);
        let place = places
            .iter()
            .find(|p| p.what == crate::rows::What::Track(i))?;
        let end = crate::rows::length(&self.tracks, &self.master.buses);
        let top = editor.min.y + 96.0 + tl.head + place.top
            - crate::multitrack::scrolled(editor, end, tl);
        let lane_x = editor.max.x - 14.0 - crate::multitrack::lane_width(editor);
        let t = self.tempo_now();
        let a = x_of(tl, lane_x, &t, c.start);
        let b = x_of(tl, lane_x, &t, c.start + c.length);
        let low = top + place.high - crate::rows::GAP - 1.0;
        Some((c.clone(), r(a, top + 1.0, b, low)))
    }

    fn pixels_a_beat(&self) -> f64 {
        let first = segments(&self.tempo_now());
        let bpm = first.first().map_or(120.0, |s| s.bpm);
        (60.0 / bpm * f64::from(self.mt_view.pps)).max(1e-9)
    }

    /// A press on a MIDI track's own parts. False when it is not on one.
    pub(crate) fn midi_pressed(&mut self, w: f32, h: f32, at: Pos2, hit: Hit) -> bool {
        let is = |i: usize| self.tracks.get(i).is_some_and(|t| t.midi.is_some());
        match hit {
            // These have no place on a MIDI track.
            Hit::Button(i, 4) if is(i) => true,
            Hit::Pick(i, 0) if is(i) => {
                self.selected_track = Some(i);
                let x = at.x - layout(w, h).editor.min.x;
                if x >= 167.0 + crate::multitrack::wider() {
                    self.open_instrument(i);
                } else {
                    self.instrument_list(i, at);
                }
                true
            }
            Hit::Lane(i) if is(i) => {
                let Some((c, b)) = self.midi_clip_at(w, h, i, at) else {
                    // The playhead stays, as it does with a press on a MIDI clip.
                    self.lanes.picked.clear();
                    self.selected_track = Some(i);
                    self.selected_clip = None;
                    self.selected_bus = None;
                    return true;
                };
                self.selected_track = Some(i);
                self.selected_clip = None;
                self.selected_bus = None;
                let grab = if b.width() > 40.0 && level_handle(b).contains(at) {
                    Grab::Level {
                        id: c.id.clone(),
                        db: c.gain_db.unwrap_or(0.0),
                    }
                } else if b.max.x - at.x <= EDGE {
                    Grab::Size {
                        id: c.id.clone(),
                        length: c.length,
                        free: self.alt,
                    }
                } else {
                    let had = self.lanes.picked.contains(&c.id);
                    if !had && !(self.shift || self.ctrl) {
                        self.lanes.picked.clear();
                    }
                    if !had {
                        self.lanes.picked.push(c.id.clone());
                    }
                    let here = self.midi_clips(i);
                    let on = |id: &&String| here.iter().any(|c| c.id == **id);
                    Grab::Move {
                        ids: self.lanes.picked.iter().filter(on).cloned().collect(),
                        by: 0.0,
                    }
                };
                self.lanes.held = Some(Held {
                    track: i,
                    from: at,
                    grab,
                    was: c,
                    over: None,
                });
                true
            }
            _ => false,
        }
    }

    pub(crate) fn midi_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let beats = |from: Pos2| f64::from(at.x - from.x) / self.pixels_a_beat();
        let Some(mut held) = self.lanes.held.clone() else {
            return false;
        };
        let by_now = beats(held.from);
        match &mut held.grab {
            Grab::Size { length, free, .. } => {
                let want = held.was.length + by_now;
                let snapped = rules::snap(want, 1.0);
                *length = match (*free, snapped) {
                    (true, _) => want,
                    (false, 0.0) => 1.0,
                    (false, s) => s,
                }
                .max(0.25);
            }
            Grab::Level { db, .. } => {
                let d = at - held.from;
                let was = held.was.gain_db.unwrap_or(0.0);
                *db = crate::clip_gain::drag_gain(was, f64::from(d.x), f64::from(d.y), self.shift);
            }
            Grab::Move { by, .. } => {
                *by = rules::snap(by_now, 1.0);
                let editor = layout(w, h).editor;
                let (tracks, buses) = (&self.tracks, &self.master.buses);
                held.over = crate::multitrack::row_at(editor, tracks, buses, self.timeline(), at.y)
                    .filter(|k| *k != held.track && tracks[*k].midi.is_some());
            }
        }
        self.lanes.held = Some(held);
        true
    }

    pub(crate) fn midi_released(&mut self) {
        let Some(held) = self.lanes.held.take() else {
            return;
        };
        let i = held.track;
        let clips = self.midi_clips(i);
        match held.grab {
            Grab::Size { id, length, free } if length != held.was.length => {
                if free {
                    let next = rules::stretch_clip(&clips, &id, length, 0.25);
                    self.set_midi_clips(i, &next, "Stretch Clip");
                } else {
                    let next = rules::resize_clip(&clips, &id, length, 0.25);
                    self.set_midi_clips(i, &next, "Clip Length");
                }
            }
            Grab::Level { id, db } if db != held.was.gain_db.unwrap_or(0.0) => {
                let mut next = clips;
                for c in next.iter_mut().filter(|c| c.id == id) {
                    c.gain_db = Some(db);
                }
                self.set_midi_clips(i, &next, "Clip Level");
            }
            Grab::Move { ids, by } => match held.over {
                Some(to) => self.transfer(i, to, &ids, by, self.alt),
                None if by != 0.0 => {
                    let next = rules::move_clips(&clips, &set(&ids), by);
                    let label = if ids.len() > 1 {
                        "Move Clips"
                    } else {
                        "Move Clip"
                    };
                    self.set_midi_clips(i, &next, label);
                }
                None => {}
            },
            _ => {}
        }
    }

    /// Moves (or copies) clips from one MIDI track to another.
    fn transfer(&mut self, from: usize, to: usize, ids: &[String], by: f64, copy: bool) {
        let old = self.midi_clips(to);
        let (left, there) = rules::transfer_clips(
            &self.midi_clips(from),
            &old,
            &set(ids),
            by,
            copy,
            &mut new_name,
        );
        let label = if copy {
            "Copy MIDI Clips to Track"
        } else {
            "Move MIDI Clips to Track"
        };
        let done = self.run_ops_said(label, "Nothing moved.", |s, _| {
            let id = |i: usize| s.tracks.get(i).map(|t| t.id).ok_or("The track is gone.");
            let set = |id, clips: &[Clip]| json!({ "op": "set_midi_clips", "track_id": id, "clips": clips });
            let mut ops = Vec::new();
            if !copy {
                ops.push(set(id(from)?, &left));
            }
            ops.push(set(id(to)?, &there));
            Ok(ops)
        });
        if done {
            self.reach_midi();
            self.selected_track = Some(to);
            if copy {
                let new = there.iter().filter(|c| !old.iter().any(|o| o.id == c.id));
                self.lanes.picked = new.map(|c| c.id.clone()).collect();
            }
        }
    }

    /// A double press: a clip's notes open, empty space gets a new clip of one bar.
    pub(crate) fn midi_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(i) = self.midi_lane_at(w, h, at) else {
            return false;
        };
        self.lanes.held = None;
        if let Some((c, b)) = self.midi_clip_at(w, h, i, at) {
            if !level_handle(b).contains(at) {
                self.open_roll(i, &c.id);
            }
            return true;
        }
        self.new_midi_clip(i, self.lane_beat(w, h, at.x));
        true
    }

    fn midi_lane_at(&self, w: f32, h: f32, at: Pos2) -> Option<usize> {
        if self.scene != crate::shell::Scene::Multitrack {
            return None;
        }
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let hit = crate::multitrack::hit(layout(w, h).editor, tracks, buses, self.timeline(), at);
        match hit {
            Hit::Lane(i) if tracks[i].midi.is_some() => Some(i),
            _ => None,
        }
    }

    fn new_midi_clip(&mut self, i: usize, beat: f64) {
        let c = rules::new_clip(&new_name(), beat, &self.tempo_now(), "MIDI");
        let mut clips = self.midi_clips(i);
        clips.push(c.clone());
        self.set_midi_clips(i, &rules::sorted(&clips), "New MIDI Clip");
        self.selected_track = Some(i);
        self.lanes.picked = vec![c.id];
    }

    pub(crate) fn midi_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(i) = self.midi_lane_at(w, h, at) else {
            return false;
        };
        self.selected_track = Some(i);
        self.selected_clip = None;
        let beat = self.lane_beat(w, h, at.x);
        let hit = self.midi_clip_at(w, h, i, at).map(|c| c.0);
        let row = |l: &str, a: &str| (l.to_string(), a.to_string());
        let rows = match &hit {
            None => vec![row("New MIDI Clip Here", "new")],
            Some(c) => {
                if !self.lanes.picked.contains(&c.id) {
                    self.lanes.picked = vec![c.id.clone()];
                }
                let n = self.picked_here(i).len();
                let count = |one: &str, verb: &str| {
                    if n > 1 {
                        format!("{verb} {n} Clips")
                    } else {
                        one.to_string()
                    }
                };
                let muted = c.muted == Some(true);
                vec![
                    row("Edit Notes...", "edit"),
                    (count("Duplicate Clip", "Duplicate"), "double".into()),
                    row(if muted { "Unmute Clip" } else { "Mute Clip" }, "mute"),
                    row("Rename Clip...", "name"),
                    (count("Delete Clip", "Delete"), "delete".into()),
                ]
            }
        };
        self.midi.menu = Some((i, hit.map(|c| c.id), beat));
        self.small.list = Some((ID, Rect::from_min_size(at, vec2(190.0, 1.0)), rows));
        true
    }

    /// The chosen clips that are on track `i`.
    fn picked_here(&self, i: usize) -> Vec<String> {
        let clips = self.midi_clips(i);
        let on = clips.iter().filter(|c| self.lanes.picked.contains(&c.id));
        on.map(|c| c.id.clone()).collect()
    }

    /// Delete with MIDI clips chosen. False when there are none.
    pub(crate) fn delete_midi(&mut self) -> bool {
        let gone = set(&self.lanes.picked);
        let on = |i: &usize| self.midi_clips(*i).iter().any(|c| gone.contains(&c.id));
        let rows: Vec<usize> = (0..self.tracks.len()).filter(on).collect();
        if self.scene != crate::shell::Scene::Multitrack || rows.is_empty() {
            return false;
        }
        let left: Vec<_> = rows
            .iter()
            .map(|i| (*i, rules::remove_clips(&self.midi_clips(*i), &gone)))
            .collect();
        let track = self.selected_track;
        self.run_ops_said("Delete Clips", "Nothing to delete.", |s, _| {
            let op = |(i, c): &(usize, Vec<Clip>)| {
                json!({ "op": "set_midi_clips", "track_id": s.tracks[*i].id, "clips": c })
            };
            Ok(left.iter().map(op).collect())
        });
        self.selected_track = track;
        self.lanes.picked.clear();
        true
    }

    /// Every MIDI clip is chosen too.
    pub(crate) fn pick_all_midi(&mut self) {
        let all = self.tracks.iter().filter_map(|t| t.midi.as_ref());
        self.lanes.picked = all
            .flat_map(|m| m.clips.iter().map(|c| c.id.clone()))
            .collect();
    }

    pub(crate) fn midi_act(&mut self, act: &str) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let Some((i, clip, beat)) = self.midi.menu.clone() else {
            return;
        };
        if what == "keys" {
            return self.set_keyboard(i, rest);
        }
        if what == "play" {
            return self.set_instrument(i, rest);
        }
        let clips = self.midi_clips(i);
        let mut ids = self.picked_here(i);
        match (what, &clip) {
            ("new", _) => self.new_midi_clip(i, beat),
            ("edit", Some(id)) => self.open_roll(i, id),
            ("double", Some(_)) => {
                let (next, added) = rules::duplicate_clips(&clips, &set(&ids), &mut new_name);
                self.set_midi_clips(i, &next, "Duplicate Clip");
                self.lanes.picked = added;
            }
            ("mute", Some(id)) => {
                if ids.is_empty() {
                    ids.push(id.clone());
                }
                let was = clips.iter().any(|c| c.id == *id && c.muted == Some(true));
                let mut next = clips;
                for c in next.iter_mut().filter(|c| ids.contains(&c.id)) {
                    c.muted = Some(!was);
                }
                self.set_midi_clips(i, &next, if was { "Unmute Clip" } else { "Mute Clip" });
            }
            ("name", Some(id)) => {
                let now = clips.iter().find(|c| c.id == *id).map(|c| c.name.clone());
                self.midi.naming = Some((i, id.clone()));
                self.ask_text(
                    NAME_PROMPT,
                    "Rename Clip",
                    "Name",
                    "Rename",
                    now.unwrap_or_default(),
                );
            }
            ("delete", Some(_)) => {
                self.delete_midi();
            }
            _ => {}
        }
    }

    pub(crate) fn midi_clip_named(&mut self, text: &str) {
        let Some((i, id)) = self.midi.naming.take() else {
            return;
        };
        let name = text.trim();
        let mut clips = self.midi_clips(i);
        let Some(c) = clips.iter_mut().find(|c| c.id == id) else {
            return;
        };
        if !name.is_empty() && c.name != name {
            c.name = name.to_string();
            self.set_midi_clips(i, &clips, "Rename Clip");
        }
    }

    fn instrument_list(&mut self, i: usize, at: Pos2) {
        let mut found: Vec<(String, String, String)> = Vec::new();
        let reg = crate::plugins::snapshot();
        for p in reg.plugins.iter().filter(|p| p.info.instrument) {
            let effect = p.effect();
            if found.iter().any(|f| f.2.eq_ignore_ascii_case(&effect)) {
                continue;
            }
            let name = match p.info.vendor.trim() {
                "" => p.info.name.clone(),
                v => format!("{} ({v})", p.info.name),
            };
            found.push((name.to_lowercase(), name, effect));
        }
        found.sort();
        let mut rows: Vec<(String, String)> = found
            .into_iter()
            .map(|(_, name, effect)| (name, format!("play:{effect}")))
            .collect();
        let has = self.tracks[i]
            .midi
            .as_ref()
            .is_some_and(|m| !m.instrument.is_empty());
        if rows.is_empty() {
            self.chosen = Some("No instruments found. Scan in Effects > Plug-in Manager.".into());
        }
        if has {
            rows.push(("No Instrument".into(), "play:".into()));
        }
        self.midi.menu = Some((i, None, 0.0));
        if !rows.is_empty() {
            let from = Rect::from_min_size(at, vec2(260.0, 8.0));
            self.small.list = Some((ID, from, rows));
        }
    }

    pub fn set_instrument(&mut self, i: usize, effect: &str) {
        let (label, changes) = if effect.is_empty() {
            ("Remove Instrument", json!({ "clear_instrument": true }))
        } else {
            let slot = json!({ "id": new_id(), "effect": effect, "enabled": true, "params": {}, "preset": null });
            ("Set Instrument", json!({ "instrument": slot }))
        };
        self.run_ops_said(label, "Nothing changed.", |s, _| {
            let t = s.tracks.get(i).ok_or("The track is gone.")?;
            Ok(vec![
                json!({ "op": "set_track", "id": t.id, "changes": changes }),
            ])
        });
        self.selected_track = Some(i);
        self.warm_plugins();
    }

    fn open_instrument(&mut self, i: usize) {
        let slot = self.tracks[i]
            .midi
            .as_ref()
            .and_then(|m| m.instrument.first());
        match slot.cloned() {
            Some(s) => {
                self.open_plugin_slot(&s);
            }
            None => self.chosen = Some("Pick an instrument first.".into()),
        }
    }

    /// Plays a note through track `i`'s instrument while nothing else plays.
    pub(crate) fn hear_note(&mut self, i: usize, pitch: f64, velocity: f64, seconds: f64) {
        let slot = self
            .tracks
            .get(i)
            .and_then(|t| t.midi.as_ref()?.instrument.first());
        if let Some(s) = slot.filter(|s| s.enabled && !self.playing) {
            let hard = (velocity / 127.0).clamp(0.0, 1.0) as f32;
            self.midi.want_note = Some((s.clone(), pitch as u8, hard, seconds));
        }
    }

    /// The menu items here. False when `path` is none of them.
    pub(crate) fn midi_command(&mut self, path: &str) -> bool {
        match path {
            "File > Import > MIDI File..." => {
                if self.scene == crate::shell::Scene::Empty {
                    self.chosen = Some("Open a session first.".into());
                } else {
                    self.midi.want_import = true;
                }
            }
            "File > Export > MIDI File..." => {
                let any = |t: &crate::multitrack::DemoTrack| {
                    t.midi.as_ref().is_some_and(|m| !m.clips.is_empty())
                };
                if self.tracks.iter().any(any) {
                    self.midi.want_export = true;
                } else {
                    self.chosen = Some("There are no MIDI notes to export.".into());
                }
            }
            _ if path.ends_with("> MIDI Track") => self.add_midi_track(),
            _ => return false,
        }
        true
    }

    fn add_midi_track(&mut self) {
        if !self.app_switch("musicMode") {
            self.chosen =
                Some("MIDI tracks are part of View > Music Mode. Turn it on first.".into());
            return;
        }
        let at = self.selected_track.map_or(self.tracks.len(), |i| i + 1);
        let names: Vec<String> = self.tracks.iter().map(|t| t.name.clone()).collect();
        let name = crate::track_names::new_track_names(&names, 1, "MIDI").remove(0);
        let made = self.run_ops_said("Add MIDI Track", "Nothing was added.", |_, _| {
            Ok(vec![json!({
                "op": "add_track", "id": new_id(), "name": name, "stereo": true, "index": at, "midi": true
            })])
        });
        if made {
            self.selected_track = Some(at);
            self.chosen = Some("Added a MIDI track. Pick its instrument in the track header, then double-click the lane to make a clip.".into());
        }
    }

    /// Each track of the file becomes a new MIDI track with one clip.
    pub fn import_midi(&mut self, path: &Path) {
        let read = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|b| crate::midi_file::parse(&b).map_err(|e| e.to_string()));
        let file = match read {
            Ok(f) => f,
            Err(e) => return self.went_wrong(&e),
        };
        let used: Vec<_> = file.tracks.iter().filter(|t| !t.notes.is_empty()).collect();
        if used.is_empty() {
            self.chosen = Some("That MIDI file has no notes, so nothing was added.".into());
            return;
        }
        let names: Vec<String> = self.tracks.iter().map(|t| t.name.clone()).collect();
        let labels = crate::track_names::new_track_names(&names, used.len(), "MIDI");
        let only = file.tracks.len() == 1;
        let first = self.tracks.len();
        let mut ops: Vec<Value> = Vec::new();
        for (k, t) in used.iter().enumerate() {
            let id = new_id();
            let name = if only && !t.name.is_empty() {
                &t.name
            } else {
                &labels[k]
            };
            let notes: Vec<Note> = t
                .notes
                .iter()
                .map(|n| Note {
                    pitch: n.pitch,
                    velocity: n.velocity,
                    start: n.start,
                    length: n.length,
                })
                .collect();
            ops.push(json!({
                "op": "add_track", "id": id, "name": name, "stereo": true, "index": first + k, "midi": true
            }));
            ops.push(json!({ "op": "set_midi_clips", "track_id": id, "clips": [{
                "id": new_id(), "name": t.name, "start": 0, "length": clip_length_for(&notes), "notes": t.notes
            }] }));
        }
        let own = self.tempo_now().bpm;
        if self.run_ops_said("Import MIDI File", "Nothing was added.", |_, _| Ok(ops)) {
            self.reach_midi();
            let n = used.len();
            let mut said = format!(
                "Added {n} MIDI {} from {}. Pick an instrument for each in its track header.",
                if n == 1 { "track" } else { "tracks" },
                path.file_name().unwrap_or_default().to_string_lossy()
            );
            if let Some((_, t)) = file.tempos.first().filter(|t| (t.1 - own).abs() > 0.01) {
                let t = (t * 100.0).round() / 100.0;
                said += &format!(" The file's tempo is {t} BPM; the session keeps its own.");
            }
            self.chosen = Some(said);
        }
    }

    /// The session's MIDI tracks and tempo as a MIDI file.
    pub fn export_midi(&mut self, path: &Path) {
        let s = match self.session_now() {
            Ok(s) => s,
            Err(e) => return self.went_wrong(&e),
        };
        let mut tracks = Vec::new();
        for t in s.tracks.iter().filter(|t| t.kind == TrackKind::Midi) {
            let clips: Vec<_> = t
                .midi_clips
                .iter()
                .map(|c| crate::music_midi_rules::MidiClip {
                    start: c.start,
                    length: c.length,
                    muted: c.muted,
                    notes: c
                        .notes
                        .iter()
                        .map(|n| Note {
                            pitch: n.pitch,
                            velocity: n.velocity,
                            start: n.start,
                            length: n.length,
                        })
                        .collect(),
                })
                .collect();
            let notes: Vec<_> = track_notes(&clips)
                .into_iter()
                .map(|n| crate::session::model::Note {
                    pitch: n.pitch,
                    velocity: n.velocity,
                    start: n.start,
                    length: n.length,
                })
                .collect();
            if !notes.is_empty() {
                tracks.push(crate::midi_file::MidiTrack {
                    name: t.name.clone(),
                    channel: (tracks.len() % 16) as u8 + 1,
                    notes,
                });
            }
        }
        if tracks.is_empty() {
            self.chosen = Some("There are no MIDI notes to export.".into());
            return;
        }
        let segs = segments(&self.tempo_now());
        let n = tracks.len();
        let file = crate::midi_file::MidiFile {
            tempos: segs.iter().map(|s| (s.beat, s.bpm)).collect(),
            time_signature: segs
                .first()
                .map(|s| (s.beats_per_bar as u8, s.beat_unit as u8)),
            tracks,
        };
        match std::fs::write(path, crate::midi_file::write(&file)) {
            Ok(()) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let what = if n == 1 { "track" } else { "tracks" };
                self.chosen = Some(format!("Exported {name}: {n} {what}."));
            }
            Err(e) => self.went_wrong(&e.to_string()),
        }
    }
}

fn set(ids: &[String]) -> BTreeSet<String> {
    ids.iter().cloned().collect()
}
