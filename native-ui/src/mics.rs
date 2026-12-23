// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack > Speaker Balance and Sync Tracks in the native window. The arithmetic is the app's
//! own (`speaker_balance.rs` and `dsp/sync.rs`); this renders each track by itself for them and
//! makes the result one undoable edit. The work runs on its own thread.

use std::sync::mpsc::{Receiver, TryRecvError};

use crate::edits::Edit;
use crate::multitrack::DemoTrack;
use crate::shell::{Scene, View};
use crate::sound::Source;

/// The rate a session is measured at when there is no sound output to set it.
const RATE: u32 = 48_000;
/// Speech lives well below 8 kHz, and a lower rate keeps long tracks small.
const SYNC_RATE: u32 = 16_000;
const SYNC_MAX_SECONDS: u64 = 1_800;

pub const BALANCE: &str = "Multitrack > Speaker Balance";
pub const SYNC: &str = "Multitrack > Sync Tracks...";

#[cfg_attr(any(test, not(feature = "media")), allow(dead_code))]
enum Found {
    /// Track index and gain change in dB, with the line to show.
    Balance(Vec<(usize, f32)>, String),
    /// The track to move, how far (seconds, positive is earlier) and the line to show.
    Sync(usize, f64, String),
    Failed(String),
}

/// A measurement under way.
pub struct Job {
    rx: Receiver<Found>,
    /// The clips as they were when it started: a result for changed clips is thrown away.
    seen: String,
}

fn seen(tracks: &[DemoTrack]) -> String {
    tracks
        .iter()
        .map(|t| format!("{:?}", t.clips))
        .collect::<Vec<_>>()
        .join("|")
}

impl View {
    /// The clips of a saved session marked as music, sound effects or ambience: not voices.
    fn non_voice(&self) -> Vec<(usize, usize)> {
        #[cfg(all(feature = "media", not(test)))]
        if let Some((path, ..)) = self.session_source.as_ref() {
            return crate::session_save::non_voice_clips(path);
        }
        Vec::new()
    }

    /// Track `i` by itself: its clips with their gain and fades, no Voice Chain and no fader.
    fn alone(&mut self, i: usize, skip: &[(usize, usize)], rate: u32) -> Vec<Source> {
        let mut only = self.tracks[i].clone();
        only.muted = false;
        only.solo = false;
        only.volume_db = 0.0;
        only.chain.clear();
        only.clips
            .retain(|c| !c.origin.is_some_and(|o| skip.contains(&o)));
        for c in &mut only.clips {
            c.chain.clear();
        }
        let all = std::mem::replace(&mut self.tracks, vec![only]);
        let preview = self.chain_preview.take();
        let out = self.sources(rate);
        self.chain_preview = preview;
        self.tracks = all;
        out
    }

    fn can_measure(&mut self) -> bool {
        if self.mic_job.is_some() {
            self.chosen = Some("Still measuring. Wait for it to finish.".into());
            return false;
        }
        if self.scene != Scene::Multitrack {
            self.chosen = Some("Switch to the Multitrack editor first".into());
            return false;
        }
        true
    }

    fn rate_now(&self) -> u32 {
        self.sink.as_ref().map_or(RATE, |s| s.rate())
    }

    /// Speaker Balance: measures each voice track and brings them down to the quietest one.
    pub fn speaker_balance(&mut self) {
        if !self.can_measure() {
            return;
        }
        let skip = self.non_voice();
        let rate = self.rate_now();
        let mut voices = Vec::new();
        for i in 0..self.tracks.len() {
            if self.tracks[i].muted || self.tracks[i].clips.is_empty() {
                continue;
            }
            let sources = self.alone(i, &skip, rate);
            if !sources.is_empty() {
                voices.push((i, self.tracks[i].name.clone(), sources));
            }
        }
        if voices.len() < 2 {
            self.chosen =
                Some("Speaker Balance needs at least two voice tracks with audio.".into());
            return;
        }
        self.chosen = Some(format!("Measuring {} voice tracks...", voices.len()));
        let (tx, rx) = std::sync::mpsc::channel();
        self.mic_job = Some(Job {
            rx,
            seen: seen(&self.tracks),
        });
        std::thread::spawn(move || {
            let _ = tx.send(measure_balance(voices, rate));
        });
    }

    /// Sync Tracks: moves the selected track into line with the first other voice track.
    pub fn sync_tracks(&mut self) {
        if !self.can_measure() {
            return;
        }
        let skip = self.non_voice();
        let rate = self.rate_now();
        let Some(other) = self.selected_track.filter(|i| *i < self.tracks.len()) else {
            self.chosen = Some("Select the track to move, then run Sync Tracks.".into());
            return;
        };
        let moving = self.alone(other, &skip, rate);
        let mut reference = None;
        for i in 0..self.tracks.len() {
            if i != other && !self.tracks[i].muted {
                let sources = self.alone(i, &skip, rate);
                if !sources.is_empty() {
                    reference = Some((self.tracks[i].name.clone(), sources));
                    break;
                }
            }
        }
        let Some((ref_name, fixed)) = reference.filter(|_| !moving.is_empty()) else {
            self.chosen = Some("Sync Tracks needs two voice tracks with audio.".into());
            return;
        };
        let name = self.tracks[other].name.clone();
        self.chosen = Some(format!("Comparing {name} with {ref_name}..."));
        let (tx, rx) = std::sync::mpsc::channel();
        self.mic_job = Some(Job {
            rx,
            seen: seen(&self.tracks),
        });
        std::thread::spawn(move || {
            let _ = tx.send(measure_sync(other, &name, &ref_name, &fixed, &moving, rate));
        });
    }

    /// Takes a finished measurement. True while one is still running.
    pub fn mics_poll(&mut self) -> bool {
        let Some(job) = self.mic_job.as_ref() else {
            return false;
        };
        match job.rx.try_recv() {
            Ok(found) => self.mics_take(found),
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {
                self.mic_job = None;
                self.chosen = Some("The measurement stopped unexpectedly.".into());
            }
        }
        false
    }

    /// Waits for the running measurement (tests).
    pub fn mics_wait(&mut self) {
        if let Some(found) = self.mic_job.as_ref().and_then(|j| j.rx.recv().ok()) {
            self.mics_take(found);
        }
    }

    fn mics_take(&mut self, found: Found) {
        let Some(job) = self.mic_job.take() else {
            return;
        };
        if job.seen != seen(&self.tracks) {
            self.chosen = Some("The session changed while measuring. Run it again.".into());
            return;
        }
        let (label, after, line): (&'static str, Vec<DemoTrack>, String) = match found {
            Found::Balance(changes, line) => {
                let skip = self.non_voice();
                let mut after = self.tracks.clone();
                for (track, db) in &changes {
                    for c in &mut after[*track].clips {
                        if !c.origin.is_some_and(|o| skip.contains(&o)) {
                            c.look.gain_db += db;
                        }
                    }
                }
                ("Speaker Balance", after, line)
            }
            Found::Sync(track, earlier, line) => {
                let shift = earlier as f32;
                let mut after = self.tracks.clone();
                if after[track].clips.iter().any(|c| c.start - shift < 0.0) {
                    self.chosen = Some(format!(
                        "{line} That would move a clip before the start, so nothing moved."
                    ));
                    return;
                }
                for c in &mut after[track].clips {
                    c.start -= shift;
                }
                ("Sync Tracks", after, line)
            }
            Found::Failed(why) => {
                self.chosen = Some(why);
                return;
            }
        };
        if seen(&after) != job.seen {
            self.edit(Edit::Arrange {
                tracks_before: self.tracks.clone(),
                tracks_after: after,
                markers_before: self.master.markers.clone(),
                markers_after: self.master.markers.clone(),
                label,
            });
        }
        self.chosen = Some(line);
    }
}

#[cfg(all(feature = "media", not(test)))]
fn measure_balance(voices: Vec<(usize, String, Vec<Source>)>, rate: u32) -> Found {
    use crate::loudness_match::MatchItem;
    use crate::speaker_balance::{balance, describe_balance, BalanceReading};
    let mut items = Vec::new();
    let mut reports = Vec::new();
    for (track, name, sources) in &voices {
        items.push(MatchItem {
            key: track.to_string(),
            label: name.clone(),
            clip_ids: Vec::new(),
        });
        reports.push(
            crate::loudness::check_mix(sources, rate).map(|r| BalanceReading {
                integrated: r.integrated,
                true_peak: r.true_peak,
            }),
        );
    }
    let result = balance(&items, &reports);
    let changes = result
        .rows
        .iter()
        .filter(|r| r.measurable && r.change != 0.0)
        .filter_map(|r| Some((r.item.key.parse().ok()?, r.change as f32)))
        .collect();
    Found::Balance(changes, describe_balance(&result))
}

#[cfg(not(all(feature = "media", not(test))))]
fn measure_balance(_voices: Vec<(usize, String, Vec<Source>)>, _rate: u32) -> Found {
    Found::Failed("This build cannot measure audio.".into())
}

/// `sources` from the start of the session to `end`, mono and `factor` times slower.
#[cfg(all(feature = "media", not(test)))]
fn mono(sources: &[Source], end: u64, factor: usize) -> Vec<f32> {
    let step = 48_000 / factor as u64 * factor as u64;
    let mut buf = vec![0.0f32; step as usize * 2];
    let mut read = Vec::new();
    let mut out = Vec::with_capacity(end as usize / factor);
    let mut at = 0;
    while at < end {
        let n = step.min(end - at) as usize;
        let piece = &mut buf[..n * 2];
        piece.fill(0.0);
        crate::sound::mix_into(sources, at, piece, &mut read, false);
        let scale = 1.0 / (2 * factor) as f32;
        out.extend(
            piece
                .chunks_exact(2 * factor)
                .map(|c| c.iter().sum::<f32>() * scale),
        );
        at += n as u64;
    }
    out
}

#[cfg(all(feature = "media", not(test)))]
fn measure_sync(
    track: usize,
    name: &str,
    ref_name: &str,
    fixed: &[Source],
    moving: &[Source],
    rate: u32,
) -> Found {
    let end = crate::sound::end_frame(fixed)
        .max(crate::sound::end_frame(moving))
        .min(SYNC_MAX_SECONDS * u64::from(rate));
    let factor = (rate / SYNC_RATE).max(1) as usize;
    let a = mono(fixed, end, factor);
    let b = mono(moving, end, factor);
    let found = match crate::dsp::sync::sync(&a, &b, rate / factor as u32) {
        Ok(f) => f,
        Err(e) => return Found::Failed(e.to_string()),
    };
    let secs = (found.offset * factor as i64) as f64 / f64::from(rate);
    let mut line = if found.offset == 0 {
        format!("{name} already lines up with {ref_name}.")
    } else {
        let way = if secs > 0.0 { "earlier" } else { "later" };
        format!(
            "Moved {name} {:.3} s {way} to match {ref_name}.",
            secs.abs()
        )
    };
    if found.drift_ppm.abs() >= 5.0 {
        line.push_str(&format!(
            " The two drift {:.0} ms an hour.",
            found.drift_ppm.abs() * 3.6
        ));
    }
    if found.confidence < 0.25 {
        line.push_str(" Weak match: check it by ear.");
    }
    Found::Sync(track, secs, line)
}

#[cfg(not(all(feature = "media", not(test))))]
fn measure_sync(
    _track: usize,
    _name: &str,
    _ref_name: &str,
    _fixed: &[Source],
    _moving: &[Source],
    _rate: u32,
) -> Found {
    let _ = (SYNC_RATE, SYNC_MAX_SECONDS);
    Found::Failed("This build cannot measure audio.".into())
}
