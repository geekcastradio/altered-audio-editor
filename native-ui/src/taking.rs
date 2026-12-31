// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Recording in the window: what is asked of the recorder (one take for each armed track, each from
//! the track's own input), and where the takes go when they are done. Takes are written to disk
//! while they run, in the folder the web interface uses, so a crash does not lose them.

use crate::audio::{Audio, MediaSrc};
use crate::recording::{place_take, RecordPlan};
use crate::shell::{FileRow, Scene, Transport, View};
use crate::sound::{TakeAsk, TakeDone};
use crate::waveform::WaveData;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Below this (about -66 dBFS) nothing is arriving.
const SILENT: f32 = 0.0005;

/// A recording that runs, or has ended and is being read back.
#[derive(Clone, Debug)]
pub struct Taking {
    /// The file the Waveform editor was recording into; None on the Multitrack editor.
    pub wave: Option<Arc<WaveData>>,
    pub multitrack: bool,
    /// Where the playhead was when recording began, in seconds.
    pub from: f32,
    /// The highest input so far, 0 to 1.
    pub peak: f32,
    pub seconds: f64,
    /// Only a MIDI keyboard is recorded, no input.
    pub keys_only: bool,
}

/// A finished take with its peaks and its audio at the output's rate.
pub type Landed = (TakeDone, WaveData, Option<Audio>);

/// The app's cache folder: the one chosen in Settings, or the usual place in Documents.
pub(crate) fn cache_root(settings: Option<&Path>) -> Option<PathBuf> {
    let chosen = settings
        .and_then(|d| std::fs::read_to_string(d.join("cache-folder.txt")).ok())
        .map(|t| PathBuf::from(t.trim()))
        .filter(|p| !p.as_os_str().is_empty() && p.is_dir());
    if chosen.is_some() {
        return chosen;
    }
    // Asked of the system, as the web interface does: the folder can be moved (to OneDrive, or
    // another drive).
    match dirs::document_dir() {
        Some(d) => Some(d.join("Altered Audio").join("Cache")),
        // A system without that folder keeps them where programs keep such files.
        None => Some(dirs::cache_dir()?.join("com.thegcrn.alteredaudioeditor")),
    }
}

impl View {
    /// The folder of the saved session. None until it is saved.
    pub(crate) fn session_folder(&self) -> Option<PathBuf> {
        let place = self
            .save_to
            .clone()
            .or_else(|| self.session_source.as_ref().map(|s| s.0.clone()))
            .filter(|_| !(self.unsaved_new && self.save_to.is_none()))?;
        place.parent().map(Path::to_path_buf)
    }

    /// Where takes are written: beside the saved session, or in the cache until it is saved.
    pub fn take_dir(&self) -> Option<PathBuf> {
        // By where it is saved, not where it was made: a new session's own file stays in the
        // temporary folder, which the system empties.
        let saved = self.session_folder();
        match saved.filter(|p| !p.as_os_str().is_empty()) {
            Some(dir) => Some(dir.join("Recordings")),
            None => cache_root(self.settings_dir.as_deref()).map(|d| d.join("recordings")),
        }
    }

    /// What each armed track asks of the recorder; `named` puts the time in the file names.
    pub(crate) fn track_asks(&self, named: bool) -> Vec<TakeAsk> {
        #[cfg(all(feature = "media", not(test)))]
        let chains: Vec<Option<serde_json::Value>> = self
            .tracks
            .iter()
            .any(|t| t.armed && t.row.monitor)
            .then(|| self.session_now().ok())
            .flatten()
            .map(|s| {
                let chain = |t: &crate::session::model::Track| serde_json::to_value(&t.effects);
                s.tracks.iter().map(|t| chain(t).ok()).collect()
            })
            .unwrap_or_default();
        #[cfg(not(all(feature = "media", not(test))))]
        let chains: Vec<Option<serde_json::Value>> = Vec::new();
        let at = stamp();
        let keep = self.record_options().keep_sec as f32;
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.midi.is_none() && (t.armed || (!named && self.meter_all)))
            .map(|(i, t)| TakeAsk {
                key: i.to_string(),
                input: (!t.row.input.is_empty()).then(|| t.row.input.clone()),
                channels: if t.mono { 1 } else { 2 },
                name: match named {
                    true => format!("{} {at}", plain_name(&t.name)),
                    false => t.name.clone(),
                },
                // An input opened only for its meter is never heard.
                monitor: t.armed && t.row.monitor,
                chain: chains
                    .get(i)
                    .cloned()
                    .flatten()
                    .filter(|_| t.armed && t.row.monitor),
                // An input opened only for its meter keeps nothing.
                keep: if t.armed { keep } else { 0.0 },
            })
            .collect()
    }

    /// The Record button changed: starts the recorder, or ends it. The takes arrive a moment
    /// after it ends (`takes_done`).
    pub(crate) fn sync_recorder(&mut self) {
        if !self.recording {
            if let Some(rec) = self.recorder.as_mut() {
                // The keyboard first: keys still down end now, not when the takes are written.
                self.keys_in.took = rec.keys_took();
                self.playing = false;
                if self.taking.as_ref().is_some_and(|t| t.keys_only) {
                    return self.land_keys();
                }
                rec.stop();
            }
            return;
        }
        if let Err(said) = self.start_recorder() {
            self.recording = false;
            self.playing = false;
            self.taking = None;
            self.record_plan = None;
            self.live_takes.clear();
            self.chosen = Some(said);
        }
    }

    fn start_recorder(&mut self) -> Result<(), String> {
        if self.recorder.is_none() {
            return Err("No sound input in this build".into());
        }
        if self.taking.is_some() {
            return Err("The last recording is still being saved.".into());
        }
        let multitrack = self.scene == Scene::Multitrack || self.scene == Scene::Mixer;
        let asks = if multitrack {
            if !self.tracks.iter().any(|t| t.armed) {
                let track = self
                    .selected_track
                    .filter(|i| *i < self.tracks.len())
                    .ok_or("Arm a track first: click R on the track you want to record.")?;
                self.edit(crate::edits::Edit::Toggle { track, which: 2 });
            }
            let asks = self.track_asks(true);
            if asks.is_empty() && !self.keys_armed() {
                return Err("Arm an audio track first: click R on the track you want to record. MIDI tracks record with View > Music Mode on.".into());
            }
            asks
        } else {
            let base = self.wave.name.rsplit_once('.').map_or("", |n| n.0);
            let base = match (self.wave_doc.is_some(), base) {
                (true, base) if !base.is_empty() => plain_name(base),
                _ => "Recording".to_string(),
            };
            vec![TakeAsk {
                key: "wave".into(),
                input: self.wave_input.clone(),
                channels: self.wave.channels.clamp(1, 2) as u16,
                name: format!("{base} take {}", stamp()),
                monitor: self.wave_monitor,
                chain: None,
                // The input is not open before Record here, so there is nothing to keep.
                keep: 0.0,
            }]
        };
        let dir = self
            .take_dir()
            .ok_or("There is no folder to record into.")?;
        let rate = self.sink.as_ref().map_or(48_000, |s| s.rate());
        self.plan_take(rate);
        // What the keyboard plays goes to the tracks as they are now.
        self.sync_keys();
        let keys = multitrack && self.keys_armed();
        let keys_only = asks.is_empty() && keys;
        let rec = self.recorder.as_mut().ok_or("No sound input")?;
        if !keys_only {
            rec.start(asks, Some(&dir))
                .map_err(|e| format!("Could not record: {e}"))?;
        }
        if keys {
            rec.keys_begin();
        }
        self.taking = Some(Taking {
            wave: (!multitrack && self.wave_doc.is_some()).then(|| self.wave.clone()),
            multitrack,
            from: self.playhead,
            peak: 0.0,
            seconds: 0.0,
            keys_only,
        });
        self.record_told = Default::default();
        Ok(())
    }

    /// What there is to say while recording: an input went away or is back, or a track gets no
    /// sound at all. Each is said once in a take.
    pub fn record_note(&mut self, lost: Option<String>, silent: &[String]) -> Option<String> {
        let was = std::mem::replace(&mut self.record_told.0, lost.clone());
        match (was, lost) {
            (was, Some(now)) => return (was.as_ref() != Some(&now)).then_some(now),
            (Some(_), None) => {
                return Some(
                    "The input is back, and the take goes on. What was missed is silence, so the tracks stay in step."
                        .into(),
                )
            }
            (None, None) => {}
        }
        let told = &mut self.record_told.1;
        let fresh: Vec<&String> = silent
            .iter()
            .filter(|k| told.insert((*k).clone()))
            .collect();
        if fresh.is_empty() {
            return None;
        }
        let track = |k: &&String| self.tracks.get(k.parse::<usize>().ok()?);
        let names: Vec<&str> = fresh
            .iter()
            .filter_map(track)
            .map(|t| t.name.as_str())
            .collect();
        let on = match names.is_empty() {
            true => String::new(),
            false => format!(" on {}", names.join(", ")),
        };
        Some(format!(
            "Nothing is coming in{on} yet. Check the input, its cable and its gain. The recording goes on."
        ))
    }

    /// The recorder's news, taken often: levels while it runs, and the takes once they are
    /// written, for the window to read back off its own thread.
    pub fn takes_done(&mut self) -> Option<Vec<TakeDone>> {
        let rec = self.recorder.as_mut()?;
        let now = rec.now();
        if let Some(t) = self.taking.as_mut().filter(|_| self.recording) {
            t.peak = t.peak.max(now.peak);
            t.seconds = match t.keys_only {
                true => f64::from((self.playhead - t.from).max(0.0)),
                false => now.seconds,
            };
        }
        if let Some(note) = now.note.filter(|n| self.monitor_note.as_ref() != Some(n)) {
            self.monitor_note = Some(note.clone());
            self.chosen = Some(note);
        }
        if self.recording {
            if let Some(said) = self.record_note(now.lost.clone(), &now.silent) {
                #[cfg(all(feature = "media", not(test)))]
                self.say_center(said, None);
                #[cfg(not(all(feature = "media", not(test))))]
                {
                    self.chosen = Some(said);
                }
            }
            for (key, channels, blocks) in &now.live {
                self.live_takes
                    .entry(key.clone())
                    .or_default()
                    .push(*channels, now.rate, now.block, blocks);
            }
        }
        self.track_inputs = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.midi.is_none() && (t.armed || self.meter_all))
            .map(|(i, _)| {
                let v = now.peaks.get(&i.to_string()).copied();
                (i, v.unwrap_or(0.0))
            })
            .collect();
        self.kept_before = now.kept;
        let most = self.record_options().keep_sec as f32;
        self.board.kept = self
            .kept_before
            .iter()
            .filter(|_| most > 0.0 && !self.recording)
            .filter_map(|(k, secs)| Some((k.parse::<usize>().ok()?, secs / most)))
            .filter(|(i, _)| self.tracks.get(*i).is_some_and(|t| t.armed))
            .collect();
        self.input_levels = now.peaks;
        let done = self.recorder.as_mut()?.finished()?;
        let takes = match done {
            Ok(takes) => takes,
            Err(e) => {
                self.live_takes.clear();
                self.taking = None;
                self.record_plan = None;
                self.chosen = Some(format!("The recording was not finished: {e}"));
                return None;
            }
        };
        let takes: Vec<TakeDone> = takes.into_iter().filter(|t| t.frames > t.lead).collect();
        if takes.is_empty() && !self.keys_in.took.is_empty() {
            self.live_takes.clear();
            self.land_keys();
            return None;
        }
        if takes.is_empty() {
            self.live_takes.clear();
            if let Some(t) = self.taking.take() {
                self.playhead = t.from;
            }
            self.record_plan = None;
            self.chosen = Some("Nothing was recorded.".into());
            return None;
        }
        Some(takes)
    }

    /// How long the take running now is, and its loudest sound just now (0 to 1).
    pub(crate) fn take_now(&self) -> (f32, f32) {
        let t = self.taking.as_ref();
        let seconds = t.map_or(0.0, |t| t.seconds as f32);
        (
            seconds,
            self.input_levels.values().copied().fold(0.0, f32::max),
        )
    }

    /// The takes in progress for the Multitrack editor: the track, where it starts, and its
    /// waveform so far.
    pub(crate) fn live_now(&self) -> Vec<(usize, f32, &WaveData)> {
        let from = self.taking.as_ref().map_or(0.0, |t| t.from);
        self.live_takes
            .iter()
            .filter_map(|(k, l)| Some((k.parse().ok()?, from, l.wave.as_ref()?)))
            .collect()
    }

    /// Opens the armed tracks' inputs for their meters while not recording, and closes them.
    pub fn sync_meters(&mut self) {
        if self.recording || self.taking.is_some() {
            return self.sync_chains();
        }
        self.chains_told = None;
        let asks = match self.scene {
            Scene::Multitrack | Scene::Mixer => self.track_asks(false),
            _ => Vec::new(),
        };
        let key: String = asks.iter().map(|a| format!("{a:?}|")).collect();
        if key == self.meter_key {
            return;
        }
        if let Some(rec) = self.recorder.as_mut() {
            self.meter_key = key;
            // What cannot be opened shows no level; Record says why.
            let _ = match asks.is_empty() {
                true => {
                    rec.close_meters();
                    Ok(())
                }
                false => rec.start(asks, None),
            };
        }
    }

    /// While recording, a control moved in a monitored track's Voice Chain is heard by the player.
    /// Looked at a few times a second.
    fn sync_chains(&mut self) {
        const EVERY: std::time::Duration = std::time::Duration::from_millis(120);
        let heard = self.tracks.iter().any(|t| t.armed && t.row.monitor);
        let soon = |t: &(std::time::Instant, String)| t.0.elapsed() < EVERY;
        if !heard || self.chains_told.as_ref().is_some_and(soon) {
            return;
        }
        let mut asks = self.track_asks(false);
        asks.retain(|a| a.monitor);
        let now: String = asks.iter().map(|a| format!("{:?}|", a.chain)).collect();
        let was = self.chains_told.replace((std::time::Instant::now(), now));
        let changed = was.is_some_and(|w| Some(&w.1) != self.chains_told.as_ref().map(|t| &t.1));
        if let Some(rec) = self.recorder.as_mut().filter(|_| changed) {
            rec.chains(asks);
        }
    }

    /// The takes read back: each goes on its track, or into the file it was recorded for. One step
    /// to undo, however many tracks there were.
    pub fn land_takes(&mut self, takes: Vec<Landed>, rate: u32) {
        let plan = self.record_plan.take();
        self.live_takes.clear();
        let Some(taking) = self.taking.take() else {
            return;
        };
        // The meters open again.
        self.meter_key.clear();
        let quiet = taking.peak < SILENT
            && takes
                .iter()
                .any(|t| t.0.frames - t.0.lead >= u64::from(t.0.rate.max(1)));
        if taking.multitrack {
            self.land_on_tracks(takes, plan, taking.from);
        } else {
            self.land_in_file(takes, taking, rate);
        }
        if quiet {
            self.chosen = Some(
                "No sound arrived while recording. On Windows, check Settings > Privacy > Microphone. On Mac, check System Settings > Privacy & Security > Microphone. Also check the input choice and its cable or gain."
                    .into(),
            );
        }
    }

    fn land_on_tracks(&mut self, takes: Vec<Landed>, plan: Option<(RecordPlan, f64)>, from: f32) {
        let options = self.record_options();
        let before = self.tracks.clone();
        let mut after = before.clone();
        let played = self.keys_onto(&mut after, plan, from);
        let (plan, plan_rate) = plan.unwrap_or((
            RecordPlan {
                at: f64::from(from) * 48_000.0,
                punch: None,
            },
            48_000.0,
        ));
        let mut locked = false;
        let mut end = 0.0f32;
        let mut names = Vec::new();
        for (take, wave, pcm) in takes {
            let rate = f64::from(take.rate.max(1));
            let Some(i) = take.key.parse::<usize>().ok().filter(|i| *i < after.len()) else {
                continue;
            };
            // What was kept from before Record is behind the clip's left edge, not on the timeline.
            let lead = take.lead as f64;
            let played = take.frames as f64 - lead;
            let placed = place_take(plan, played, rate, plan_rate, options.offset_ms);
            let Some(p) = placed else { continue };
            let start = (p.start / plan_rate) as f32;
            let length = ((p.source_out - p.source_in) / rate) as f32;
            if plan.punch.is_some() && options.replace {
                match crate::punch::cut_out(&after[i].clips, start, start + length) {
                    Some(clips) => after[i].clips = clips,
                    None => locked = true,
                }
            }
            let wave = Arc::new(wave);
            self.media.push(Some(wave.clone()));
            let number = self.media.len() - 1;
            if let Some(pcm) = pcm {
                self.set_pcm(&wave, pcm);
            }
            self.media_src
                .push((number, MediaSrc::File(take.path.clone())));
            let name = wave.name.clone();
            let name = name.strip_suffix(".wav").unwrap_or(&name).to_string();
            let mut clip = crate::shell::plain_clip(name, start, length, number);
            // The whole take stays behind its clip, so its edges can be drawn back out.
            clip.offset = ((lead + p.source_in) / rate) as f32;
            after[i].clips.push(clip);
            end = end.max(start + length);
            names.push(after[i].name.clone());
            self.list_file(wave, Some(take.path));
        }
        if names.is_empty() && !played {
            self.playhead = from;
            self.chosen = Some(
                "The take was shorter than the recording offset, so nothing was added.".into(),
            );
            return;
        }
        let markers = self.master.markers.clone();
        self.edit(crate::edits::Edit::Arrange {
            tracks_before: before.into(),
            tracks_after: after.into(),
            markers_before: markers.clone(),
            markers_after: markers,
            label: match names.len() + usize::from(played) {
                1 => "Record",
                _ => "Record Tracks",
            },
        });
        self.end = self.end.max(end);
        // What was picked stays picked; the new files are the ones picked in the Files panel.
        if plan.punch.is_some() {
            self.selected_clip = None;
        }
        let first = self.files.len() - names.len();
        self.pick_files(&(first..self.files.len()).collect::<Vec<_>>());
        // The playhead rests where the take ends.
        if end > 0.0 {
            self.playhead = end;
        }
        if played {
            self.reach_keys();
        }
        if locked {
            self.chosen = Some(
                "A locked clip is under the punch-in, so the new take was laid on top of it."
                    .into(),
            );
        }
    }

    fn land_in_file(&mut self, takes: Vec<Landed>, taking: Taking, rate: u32) {
        let Some((take, wave, pcm)) = takes.into_iter().next() else {
            return;
        };
        let same = taking
            .wave
            .as_ref()
            .is_some_and(|w| Arc::ptr_eq(w, &self.wave));
        let into = self
            .wave_doc
            .as_mut()
            .filter(|d| same && d.rate == rate)
            .zip(pcm.as_ref());
        if let Some((doc, pcm)) = into {
            let at = (f64::from(taking.from) * f64::from(rate)).round() as u64;
            let at = at.min(doc.length());
            let long = pcm.frames();
            if let Some((before, src_before)) = doc.insert_audio(at, pcm) {
                let (after, src_after) = (doc.doc.clone(), doc.source.clone());
                self.refresh_wave();
                self.record(crate::edits::Edit::Doc {
                    before,
                    after,
                    src_before: Some(src_before),
                    src_after: Some(src_after),
                    label: "Record",
                });
                // The take stays selected and the playhead rests at its end.
                self.selection = Some((at as f64, (at + long) as f64));
                self.playhead = ((at + long) as f64 / f64::from(rate.max(1))) as f32;
                self.chosen = Some("Recorded".into());
                return;
            }
        }
        let name = wave.name.clone();
        self.add_file(wave);
        if let Some(f) = self.selected_file.and_then(|i| self.files.get_mut(i)) {
            f.path = Some(take.path);
        }
        if let Some(pcm) = pcm {
            let open = self.wave.clone();
            self.open_audio(&open, pcm, rate);
        }
        self.playhead = self.end;
        self.chosen = Some(format!("Recorded {name}"));
    }

    /// Lists a file in the Files panel without opening it.
    fn list_file(&mut self, wave: Arc<WaveData>, path: Option<PathBuf>) {
        let rate = self.sink.as_ref().map_or(48_000, |s| s.rate());
        let doc = self
            .pcm_of(&wave)
            .map(|pcm| crate::waveedit::WaveDoc::drawn(&wave, pcm, rate));
        self.files.push(FileRow {
            stream: None,
            history: None,
            live: false,
            own: false,
            error: None,
            name: wave.name.clone(),
            path,
            chain: Default::default(),
            of_session: Some(wave.clone()),
            wave,
            doc,
        });
    }

    /// The count before recording: true when the press belongs to it.
    pub(crate) fn counting(&mut self, button: Transport) -> bool {
        if self.count_in.is_some() {
            // Pressing Record or Stop during the count calls it off.
            self.count_in = None;
            if matches!(button, Transport::Record | Transport::Stop) {
                return true;
            }
        }
        let wait = self.count_secs;
        if button != Transport::Record || self.recording || wait == 0 || self.recorder.is_none() {
            return false;
        }
        self.count_in = Some(wait as f32);
        if self.playing {
            self.playing = false;
            self.sync_sound();
        }
        true
    }
}

/// A name with nothing in it a file name cannot have.
fn plain_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    match kept.trim().trim_end_matches('.') {
        "" => "Take".to_string(),
        name => name.to_string(),
    }
}

/// Now, as takes are named: "2026-12-24 201530".
fn stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H%M%S").to_string()
}
