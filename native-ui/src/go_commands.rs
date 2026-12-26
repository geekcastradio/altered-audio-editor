// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The commands of the menus' third level and those near them: Go To, Adjust Selection, Clips of
//! Audio Type, Add Track, Track Visibility, Playback Speed, Timecode Rate and vertical zoom. The
//! rules are the app's own.

use crate::playhead_keys::{adjust_selection, head_target, EdgeMove, HeadContext, HeadMove};
use crate::shell::{layout, Scene, View};

/// The box of Go To > Time.
pub const TIME_PROMPT: &str = "prompt:go-to-time";
/// The boxes of Track Visibility's presets.
pub const VIS_SAVE: &str = "prompt:visibility-save";
pub const VIS_LOAD: &str = "ask:visibility-load";
pub(crate) const VIS_KEY: &str = "multitrack.visibility.presets";
/// The speeds offered, in percent.
pub const SPEEDS: [u32; 6] = [50, 75, 100, 125, 150, 200];

pub fn speed_label(percent: u32) -> &'static str {
    match percent {
        50 => "0.5x (sounds smeared)",
        75 => "0.75x",
        125 => "1.25x",
        150 => "1.5x",
        200 => "2x (sounds smeared)",
        _ => "Normal (1x)",
    }
}

impl View {
    /// Runs one of these. False when `path` is none of them.
    pub(crate) fn go_command(&mut self, path: &str, w: f32, h: f32) -> bool {
        let Some((above, name)) = path.rsplit_once(" > ") else {
            return false;
        };
        match above {
            "Multitrack > Playback and Recording > Go To" => self.go_somewhere(name, w, h),
            "Multitrack > Playback and Recording > Playback Speed" => {
                match SPEEDS.into_iter().find(|p| speed_label(*p) == name) {
                    Some(p) => self.choose_speed(p),
                    None => return false,
                }
            }
            "Edit > Select > Adjust Selection" => self.adjust(name, w, h),
            "Edit > Select > Clips of Audio Type" => self.pick_type(name),
            "Multitrack > Tracks > Add Track" => return self.add_kind(name),
            "Multitrack > Tracks > Track Visibility" => return self.visibility(name),
            "View > Zoom" => match name {
                "Zoom In Vertically" if self.scene == Scene::Multitrack => {
                    self.resize_rows(|v| v * 1.25);
                }
                "Zoom Out Vertically" if self.scene == Scene::Multitrack => {
                    self.resize_rows(|v| v / 1.25);
                }
                _ => return false,
            },
            _ => {
                let Some(fps) = name.strip_suffix(" frames a second") else {
                    return false;
                };
                let Ok(fps) = fps.parse::<f64>() else {
                    return false;
                };
                self.set_timecode_rate(fps);
            }
        }
        true
    }

    /// The enabled state and check mark of these rows, which the recorded menus hold only as they
    /// were when they were recorded. None when `parent > label` is not one of them.
    pub(crate) fn go_row(&self, parent: &str, label: &str) -> Option<(bool, bool)> {
        let many = self.scene == Scene::Multitrack;
        let some = many && !self.tracks.is_empty();
        let hidden = self.tracks.iter().any(|t| t.row.hidden);
        let on = |v: bool| Some((v, false));
        match parent {
            "Go To" => on(true),
            "Adjust Selection" => on(self.time_span().is_some()),
            "Clips of Audio Type" => {
                let kind = crate::multitrack::ClipKind::from_label(label)?;
                let mut all = self.tracks.iter().flat_map(|t| &t.clips);
                on(many && all.any(|c| c.kind == kind))
            }
            "Add Track" => on(many),
            "Playback Speed" => {
                let p = SPEEDS.into_iter().find(|p| speed_label(*p) == label)?;
                Some((self.speed_allowed, self.speed == p))
            }
            "Track Visibility" => match label {
                "Hide Selected Track" => on(some && self.selected_track.is_some()),
                "Show All Tracks" | "Show Only Audio Tracks" => on(some && hidden),
                "Show Only Bus Tracks" => {
                    let shown = self.tracks.iter().any(|t| !t.row.hidden);
                    on(some && shown && !self.master.buses.is_empty())
                }
                "Show Only Tracks with Clips within Time Selection" => {
                    on(some && self.mt_selection.is_some())
                }
                "Load Visibility Preset..." => on(some && !self.vis_presets().is_empty()),
                _ => on(some),
            },
            _ => None,
        }
    }

    /// The selected time in seconds, in either editor.
    fn time_span(&self) -> Option<(f64, f64)> {
        let (a, b) = if self.scene == Scene::Waveform {
            let rate = f64::from(self.wave.rate.max(1));
            self.selection.map(|(a, b)| (a / rate, b / rate))?
        } else {
            let (a, b) = self.mt_selection?;
            (f64::from(a), f64::from(b))
        };
        (a != b).then_some((a.min(b), a.max(b)))
    }

    fn go_somewhere(&mut self, name: &str, w: f32, h: f32) {
        let end = f64::from(self.end);
        let go = match name {
            "Start" => return self.go_to(w, h, 0.0),
            "End" => return self.go_to(w, h, self.end),
            "Previous Marker, Clip or Selection Edge" => {
                return self.jump_edge(w, h, -1.0, false);
            }
            "Next Marker, Clip or Selection Edge" => return self.jump_edge(w, h, 1.0, false),
            "Previous Marker" => return self.jump_edge(w, h, -1.0, true),
            "Next Marker" => return self.jump_edge(w, h, 1.0, true),
            "Step Left" => HeadMove::StepLeft,
            "Step Right" => HeadMove::StepRight,
            "Page Left" => HeadMove::PageLeft,
            "Page Right" => HeadMove::PageRight,
            "Selection Start (In Point)" => HeadMove::ToIn,
            "Selection End (Out Point)" => HeadMove::ToOut,
            _ => {
                let ask = "Move the playhead to (for example 1:05.250)";
                let now = "0:00.000".to_string();
                return self.ask_text(TIME_PROMPT, "Jump to Time", ask, "OK", now);
            }
        };
        // The rules count in samples.
        let rate = f64::from(self.rate_now());
        let (width, spp) = if self.scene == Scene::Waveform {
            let (_, width, _, _) = self.wave_box(w, h);
            let (_, spp) = self.wave_view().resolved(self.wave.length, width);
            let scale = rate / f64::from(self.wave.rate.max(1));
            (width as f64, spp * scale)
        } else {
            let width = crate::multitrack::lane_width(layout(w, h).editor);
            (f64::from(width), rate / f64::from(self.mt_view.pps))
        };
        // Steps soon after one another mean the key is held: each covers more.
        let pixels = if matches!(go, HeadMove::StepLeft | HeadMove::StepRight) {
            let now = std::time::Instant::now();
            let row = match self.steps {
                Some((n, at)) if now.duration_since(at).as_millis() < 220 => n + 1,
                _ => 0,
            };
            self.steps = Some((row, now));
            match row {
                25.. => 48.0,
                13..=24 => 24.0,
                6..=12 => 12.0,
                _ => 4.0,
            }
        } else {
            1.0
        };
        let to = head_target(
            go,
            &HeadContext {
                pos: f64::from(self.playhead) * rate,
                end: end * rate,
                spp: spp * pixels,
                width: width / pixels,
                sel: self.time_span().map(|(a, b)| (a * rate, b * rate)),
            },
        );
        if let Some(to) = to {
            self.go_to(w, h, (to / rate) as f32);
        }
    }

    /// The time typed in the Jump to Time box.
    pub(crate) fn go_typed(&mut self, text: &str, w: f32, h: f32) {
        let rate = f64::from(self.rate_now());
        let end = f64::from(self.end) * rate;
        let (format, fps) = self.time_reading();
        let bars = self.bars_typed(text, rate).map(|t| t.clamp(0.0, end));
        let to = bars.or_else(|| crate::playhead_keys::jump_target(text, rate, format, fps, end));
        match to {
            Some(to) => self.go_to(w, h, (to / rate) as f32),
            None => {
                self.chosen = Some("That is not a time. Try 1:05.250 or 65.25.".into());
            }
        }
    }

    fn adjust(&mut self, name: &str, w: f32, h: f32) {
        let mv = match name {
            "Move Start Left" => EdgeMove::StartLeft,
            "Move Start Right" => EdgeMove::StartRight,
            "Move End Left" => EdgeMove::EndLeft,
            _ => EdgeMove::EndRight,
        };
        let Some((a, b)) = self.time_span() else {
            self.chosen = Some("There is no time selection.".into());
            return;
        };
        if self.scene == Scene::Waveform {
            let rate = f64::from(self.wave.rate.max(1));
            let end = (self.wave.length as f64).max(b * rate);
            let (_, width, _, _) = self.wave_box(w, h);
            let (_, per) = self.wave_view().resolved(self.wave.length, width);
            let step = per.max(1.0);
            if let Some(next) = adjust_selection(Some((a * rate, b * rate)), mv, step, end) {
                self.selection = Some(next);
            }
            return;
        }
        let rate = f64::from(self.rate_now());
        let step = (rate / f64::from(self.mt_view.pps)).round().max(1.0);
        let end = (f64::from(self.end) * rate).max(b * rate + step);
        if let Some((a, b)) = adjust_selection(Some((a * rate, b * rate)), mv, step, end) {
            self.mt_selection = Some(((a / rate) as f32, (b / rate) as f32));
        }
    }

    fn pick_type(&mut self, name: &str) {
        let Some(kind) = crate::multitrack::ClipKind::from_label(name) else {
            return;
        };
        let mut all = Vec::new();
        for (i, t) in self.tracks.iter().enumerate() {
            let of = t.clips.iter().enumerate().filter(|(_, c)| c.kind == kind);
            all.extend(of.map(|(j, _)| (i, j)));
        }
        if all.is_empty() {
            self.chosen = Some(format!(
                "No clips are marked {name}. Set a clip's type with Clip > Audio Type."
            ));
        }
        self.choose_clips(&all);
    }

    pub fn choose_speed(&mut self, percent: u32) {
        self.speed = percent;
        self.set_engine_speed();
        self.chosen = Some(if percent == 100 {
            "Playback speed is back to normal.".into()
        } else {
            let smeared = if percent == 50 || percent == 200 {
                " At this speed the sound is smeared."
            } else {
                ""
            };
            format!(
                "Playback speed {}x.{smeared} The metronome is silent until you are back at Normal.",
                f64::from(percent) / 100.0
            )
        });
    }

    fn set_timecode_rate(&mut self, fps: f64) {
        self.choices.fps = fps;
        self.choices.format = crate::choices::TimeFormat::Timecode;
        #[cfg(all(feature = "media", not(test)))]
        self.keep_number("timecodeFps", fps);
        self.chosen = Some(format!("Timecode at {fps} frames a second"));
    }

    fn visibility(&mut self, name: &str) -> bool {
        let spans: Vec<Vec<(f64, f64)>> = self
            .tracks
            .iter()
            .map(|t| {
                let span =
                    |c: &crate::multitrack::DemoClip| (f64::from(c.start), f64::from(c.length));
                t.clips.iter().map(span).collect()
            })
            .collect();
        let has = |i: usize, a: f64, b: f64| crate::visibility::has_clip_in(&spans[i], a, b);
        let sel = self.time_span();
        let head = f64::from(self.playhead);
        let picked = self.selected_track;
        let was: Vec<bool> = self.tracks.iter().map(|t| t.row.hidden).collect();
        let (label, keep): (&'static str, Box<dyn Fn(usize) -> bool>) = match name {
            "Hide Selected Track" => (
                "Hide Track",
                Box::new(move |i| Some(i) != picked && !was[i]),
            ),
            "Show All Tracks" => ("Show All Tracks", Box::new(|_| true)),
            "Show Only Audio Tracks" => ("Show Only Audio Tracks", Box::new(|_| true)),
            "Show Only Bus Tracks" => ("Show Only Bus Tracks", Box::new(|_| false)),
            "Show Only Tracks with Clips" => (
                "Show Only Tracks with Clips",
                Box::new(|i| !spans[i].is_empty()),
            ),
            "Show Only Tracks with Clips within Time Selection" => (
                "Show Only Tracks with Clips in Selection",
                Box::new(move |i| sel.is_some_and(|(a, b)| has(i, a, b))),
            ),
            "Show Only Tracks with Clips at Playhead" => (
                "Show Only Tracks with Clips at Playhead",
                Box::new(move |i| has(i, head, head)),
            ),
            "Save Visibility Preset..." => {
                self.ask_text(
                    VIS_SAVE,
                    "Save Visibility Preset",
                    "Name for the tracks showing now",
                    "OK",
                    String::new(),
                );
                return true;
            }
            "Load Visibility Preset..." => {
                self.ask_presets();
                return true;
            }
            _ => return false,
        };
        self.show_only(label, &*keep);
        true
    }

    fn show_only(&mut self, label: &'static str, keep: &dyn Fn(usize) -> bool) {
        self.edit_rows(label, |i, r| r.hidden = !keep(i));
        if self
            .selected_track
            .and_then(|i| self.tracks.get(i))
            .is_some_and(|t| t.row.hidden)
        {
            self.selected_track = None;
            self.selected_clip = None;
        }
    }

    /// The names of the presets, with the tracks each hides.
    pub(crate) fn vis_presets(&self) -> Vec<crate::visibility::VisPreset> {
        crate::visibility::sanitize_presets(&self.saved_value(VIS_KEY))
    }

    /// The name typed for a preset of the tracks showing now.
    pub(crate) fn vis_named(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let tracks: Vec<(String, bool)> = self
            .tracks
            .iter()
            .map(|t| (t.name.clone(), t.row.hidden))
            .collect();
        let preset = crate::visibility::VisPreset {
            name: name.to_string(),
            hidden: crate::visibility::hidden_names(&tracks),
        };
        let all = crate::visibility::with_preset(&self.vis_presets(), preset);
        let all: Vec<serde_json::Value> = all
            .iter()
            .map(|p| serde_json::json!({"name": p.name, "hidden": p.hidden}))
            .collect();
        self.save_value(VIS_KEY, all.into());
        self.chosen = Some(format!("Saved the preset \"{name}\"."));
    }

    /// The list of presets to load, hanging in the middle of the window.
    fn ask_presets(&mut self) {
        let rows = self.vis_presets().into_iter();
        let rows: Vec<(String, String)> = rows
            .enumerate()
            .map(|(n, p)| (p.name, format!("vis:{n}:")))
            .collect();
        let (w, h) = self.size;
        let at = crate::shell::r(w / 2.0 - 120.0, h / 3.0, w / 2.0 + 120.0, h / 3.0 + 1.0);
        self.small.list = Some((crate::row_press::ID, at, rows));
    }

    pub(crate) fn vis_load(&mut self, n: usize) {
        let all = self.vis_presets();
        let Some(p) = all.get(n) else { return };
        let names: Vec<String> = self.tracks.iter().map(|t| t.name.clone()).collect();
        self.show_only("Visibility Preset", &|i| {
            crate::visibility::kept_by_preset(&p.hidden, &names[i])
        });
    }

    fn add_kind(&mut self, name: &str) -> bool {
        match name {
            "Stereo Track" if self.scene == Scene::Multitrack => self.add_track(),
            _ => self.add_with_ops(name),
        }
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    fn set_engine_speed(&mut self) {
        #[cfg(feature = "sound")]
        crate::engine::speed::set_speed(self.speed as f32 / 100.0);
        // The new speed is taken up where the playhead is.
        if self.playing {
            self.sync_sound();
        }
    }

    /// A value the page keeps by its key.
    pub(crate) fn saved_value(&self, key: &str) -> serde_json::Value {
        self.settings_dir
            .as_deref()
            .map(crate::session::preferences::load_preferences)
            .and_then(|mut p| p.remove(key))
            .unwrap_or_default()
    }

    pub fn save_value(&mut self, key: &str, v: serde_json::Value) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        let mut all = crate::session::preferences::load_preferences(&dir);
        all.insert(key.to_string(), v);
        if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
            self.went_wrong(&e.to_string());
        }
    }

    /// False when `name` is none of these; what went wrong is said in the status line.
    fn add_with_ops(&mut self, name: &str) -> bool {
        match name {
            "Mono Track" => self.add_tracks("Add Mono Track", 1, false, false, ""),
            "Stereo Track" => self.add_tracks("Add Stereo Track", 1, true, false, ""),
            "Guest Track" => self.add_guest(),
            "Bus Track" => self.add_tracks("Add Bus Track", 1, true, true, ""),
            "Mono Bus Track" => self.add_tracks("Add Mono Bus Track", 1, false, true, ""),
            "Add Tracks..." => self.open_modal(crate::modal_add::PATH),
            _ => return false,
        };
        true
    }

    /// Adds tracks after the selected one, or buses under them all, as one undo step.
    pub(crate) fn add_tracks(
        &mut self,
        label: &'static str,
        count: usize,
        stereo: bool,
        bus: bool,
        base: &str,
    ) -> bool {
        use serde_json::json;
        let at = self.selected_track.map_or(self.tracks.len(), |i| i + 1);
        let at = at.min(self.tracks.len());
        let mut names = Vec::new();
        let done = self.run_ops_said(label, "Nothing was added.", |s, _| {
            let taken = |b: bool| -> Vec<String> {
                let buses = s.buses.iter().filter(|_| b).map(|b| b.name.clone());
                s.tracks
                    .iter()
                    .map(|t| t.name.clone())
                    .chain(buses)
                    .collect()
            };
            names = if bus && base.is_empty() {
                // One bus from the menu is Bus and the first free number.
                let have = taken(true);
                let mut n = s.buses.len() + 1;
                while have.contains(&format!("Bus {n}")) {
                    n += 1;
                }
                vec![format!("Bus {n}")]
            } else {
                crate::track_names::new_track_names(&taken(bus), count, base)
            };
            let id = || crate::session::model::new_id().to_string();
            let one = |(k, n): (usize, &String)| {
                let (op, index) = if bus {
                    ("add_bus", s.buses.len() + k)
                } else {
                    ("add_track", at + k)
                };
                json!({"op": op, "id": id(), "name": n, "stereo": stereo, "index": index})
            };
            Ok(names.iter().enumerate().map(one).collect())
        });
        if done && bus {
            self.selected_track = None;
            self.selected_clip = None;
            self.selected_bus = Some(self.master.buses.len() - count);
            self.chosen = Some(format!("Added {}. Route a track to it with the track's output or a send (the track header, made taller, the right-click menu, or the Mixer).", names.join(", ")));
        } else if done {
            self.selected_track = Some(at);
            self.selected_clip = None;
            self.chosen = Some(format!("Added {}", names.join(", ")));
        }
        done
    }

    /// A mono track named Guest with the Remote Guest profile on.
    fn add_guest(&mut self) -> bool {
        if !self.add_tracks("Add Guest Track", 1, false, false, "Guest") {
            return false;
        }
        self.use_profile("remote-guest");
        true
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    fn set_engine_speed(&mut self) {}
    pub(crate) fn saved_value(&self, _: &str) -> serde_json::Value {
        serde_json::Value::Null
    }
    pub fn save_value(&mut self, _: &str, _: serde_json::Value) {}
    fn add_with_ops(&mut self, _: &str) -> bool {
        false
    }
}
