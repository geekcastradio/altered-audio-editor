// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack > Bounce to New Track and Mix Down to New File. The mix is rendered by the app's
//! own mixdown, off the window's thread, and kept in memory: a bounce is saved with the session,
//! and a new file is saved with Save Audio As.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use crate::export::mixdown::{render_mix, MixdownRequest};
use crate::session::model::{Id, Session};
use crate::shell::{Scene, View};

const MIX: &str = "Multitrack > Mix Down to New File > ";
const BOUNCE: &str = "Multitrack > Bounce to New Track > ";

/// A render at work.
pub struct Bounce {
    name: String,
    goes: Goes,
    share: Arc<AtomicU32>,
    done: Receiver<Result<Vec<f32>, String>>,
    rate: u32,
}

/// Where a finished mix goes.
enum Goes {
    /// A new file in the Waveform editor.
    File,
    /// A new track, its clip starting here in seconds.
    Track(f32),
    /// One clip in place of these (Merge Clips), on their track, starting here in seconds.
    Merge {
        track: usize,
        /// The track's clips as they were, and which of them are merged.
        was: Vec<crate::multitrack::DemoClip>,
        picked: Vec<usize>,
        start: f32,
    },
}

/// What to mix: which clips (all of them without), which part (in session samples), and the
/// name's ending.
struct Ask {
    clips: Option<Vec<Id>>,
    range: Option<(u64, u64)>,
    start: u64,
    suffix: &'static str,
}

fn render(s: &Session, req: &MixdownRequest, share: &AtomicU32) -> Result<Vec<f32>, String> {
    let mut out = Vec::new();
    let done = render_mix(
        s,
        req,
        &AtomicBool::new(false),
        |d, t| share.store((d * 100 / t.max(1)) as u32, Ordering::Relaxed),
        |block| {
            out.extend_from_slice(block);
            Ok(())
        },
    )
    .map_err(|e| e.to_string())?;
    if done.frames == 0 || out.len() as u64 != done.frames * 2 {
        return Err("This mix cannot be made into a stereo file yet.".into());
    }
    Ok(out)
}

impl View {
    /// What the command `which` mixes, or why it cannot.
    fn mix_ask(&self, s: &Session, which: &str) -> Result<Ask, String> {
        let rate = f64::from(s.sample_rate);
        let time = self.mt_selection.map(|(a, b)| {
            (
                (f64::from(a) * rate).round() as u64,
                (f64::from(b) * rate).round() as u64,
            )
        });
        let chosen = self.chosen_clips();
        // The span of these clips, for a mix that holds only them.
        let only = |at: &[(usize, usize)], suffix: &'static str| {
            let ids: Vec<Id> = at
                .iter()
                .filter_map(|c| Some(s.tracks.get(c.0)?.clips.get(c.1)?.id))
                .collect();
            if ids.is_empty() {
                return Err("Select a track with clips, or clips, first".to_string());
            }
            let mut alone = s.clone();
            for t in &mut alone.tracks {
                t.clips.retain(|c| ids.contains(&c.id));
                t.midi_clips.clear();
            }
            let start = alone
                .tracks
                .iter()
                .flat_map(|t| t.clips.iter().map(|c| c.start))
                .min()
                .unwrap_or(0);
            let end = crate::export::mixdown::session_end(&alone);
            Ok(Ask {
                clips: Some(ids),
                range: Some((start, end)),
                start,
                suffix,
            })
        };
        match which {
            "Entire Session" => Ok(Ask {
                clips: None,
                range: None,
                start: 0,
                suffix: "Mixdown",
            }),
            "Time Selection" => {
                let (a, b) = time.ok_or("Drag across empty space to select a time range.")?;
                Ok(Ask {
                    clips: None,
                    range: Some((a, b)),
                    start: a,
                    suffix: "Selection",
                })
            }
            "Selected Clips" => only(&chosen, "Clips"),
            "Selected Track" => {
                let t = self.selected_track.ok_or("Select a track first.")?;
                let n = self.tracks.get(t).map_or(0, |t| t.clips.len());
                let all: Vec<_> = (0..n).map(|j| (t, j)).collect();
                only(&all, "Track")
            }
            "Selected Clips in Time Selection" => {
                let (a, b) = time.ok_or("Drag across empty space to select a time range.")?;
                let (from, to) = self.mt_selection.unwrap_or_default();
                let inside: Vec<_> = chosen
                    .iter()
                    .copied()
                    .filter(|(i, j)| {
                        let c = &self.tracks[*i].clips[*j];
                        c.start < to && c.start + c.length > from
                    })
                    .collect();
                let mut ask = only(&inside, "Clips")?;
                ask.range = Some((a, b));
                ask.start = a;
                Ok(ask)
            }
            _ => Err("Not one of the mixes".into()),
        }
    }

    /// The part of the session the mix `which` is of, for the export dialog.
    #[allow(clippy::type_complexity)]
    pub(crate) fn mix_part(
        &self,
        s: &Session,
        which: &str,
    ) -> Result<(Option<(u64, u64)>, Option<Vec<Id>>), String> {
        let ask = self.mix_ask(s, which)?;
        Ok((ask.range, ask.clips))
    }

    /// Whether this Mix Down or Bounce row can be used now. None when it is not one of them.
    pub(crate) fn bounce_row(&self, parent: &str, label: &str) -> Option<bool> {
        if self.scene != Scene::Multitrack
            || !matches!(parent, "Mix Down to New File" | "Bounce to New Track")
        {
            return None;
        }
        let any = self.tracks.iter().any(|t| !t.clips.is_empty());
        let time = self.mt_selection.is_some();
        let clips = !self.chosen_clips().is_empty();
        let track = self.selected_track.and_then(|i| self.tracks.get(i));
        Some(match label {
            "Entire Session" => any,
            "Time Selection" => any && time,
            "Selected Clips" => clips,
            "Selected Track" => track.is_some_and(|t| !t.clips.is_empty()),
            "Selected Clips in Time Selection" => clips && time,
            _ => return None,
        })
    }

    /// Runs one of these commands. False when `path` is none of them, or not here.
    pub(crate) fn bounce_command(&mut self, path: &str) -> bool {
        let (which, new_track) = match (path.strip_prefix(MIX), path.strip_prefix(BOUNCE)) {
            (Some(w), _) => (w, false),
            (_, Some(w)) => (w, true),
            _ => return false,
        };
        if self.scene != Scene::Multitrack {
            return false;
        }
        if let Err(e) = self.start_bounce(which, new_track) {
            self.chosen = Some(e);
        }
        true
    }

    fn start_bounce(&mut self, which: &str, new_track: bool) -> Result<(), String> {
        if self.bouncing.is_some() {
            return Err("A mix is already being made".into());
        }
        let rate = self.session_now()?.sample_rate;
        let s = self.session_on_disk(rate)?;
        let ask = self.mix_ask(&s, which)?;
        let req = MixdownRequest {
            range: ask.range,
            clips: ask.clips,
            ..Default::default()
        };
        let name = format!("{} {}", self.name, ask.suffix);
        let goes = if new_track {
            Goes::Track((ask.start as f64 / f64::from(rate)) as f32)
        } else {
            Goes::File
        };
        self.render_on_a_thread(s, req, name, goes, rate);
        Ok(())
    }

    fn render_on_a_thread(
        &mut self,
        s: Session,
        req: MixdownRequest,
        name: String,
        goes: Goes,
        rate: u32,
    ) {
        let share = Arc::new(AtomicU32::new(0));
        let told = share.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        // Audio the window holds is at the output's rate, which may not be the session's.
        let play = self.rate_now();
        std::thread::spawn(move || {
            let made = render(&s, &req, &told);
            let _ = tx.send(made.and_then(|m| crate::clip_parts::at_rate(m, rate, play)));
        });
        self.bouncing = Some(Bounce {
            name,
            goes,
            share,
            done: rx,
            rate: play,
        });
        self.chosen = Some("Mixing\u{2026}".into());
    }

    /// Clip > Merge Clips: the selected clips with their gain, fades and envelopes, not the
    /// track's settings, as one clip.
    pub(crate) fn start_merge(&mut self) -> Result<(), String> {
        if self.bouncing.is_some() {
            return Err("A mix is already being made".into());
        }
        let chosen = self.chosen_clips();
        let track = chosen
            .first()
            .map(|c| c.0)
            .filter(|t| chosen.len() > 1 && chosen.iter().all(|c| c.0 == *t))
            .ok_or("Select two or more clips on one track.")?;
        if chosen.iter().any(|(i, j)| self.tracks[*i].clips[*j].locked) {
            return Err("One of the selected clips is locked.".into());
        }
        let first = chosen
            .iter()
            .map(|(i, j)| &self.tracks[*i].clips[*j])
            .min_by(|a, b| a.start.total_cmp(&b.start))
            .ok_or("Select two or more clips on one track.")?;
        let (name, at) = (format!("{} Merged", first.name), first.start);
        let rate = self.session_now()?.sample_rate;
        let s = self.session_on_disk(rate)?;
        let t = s.tracks.get(track).ok_or("The track is not there")?;
        let ids: Vec<Id> = chosen
            .iter()
            .filter_map(|c| Some(t.clips.get(c.1)?.id))
            .collect();
        let mut alone = s.clone();
        for other in &mut alone.tracks {
            other.clips.retain(|c| ids.contains(&c.id));
            other.midi_clips.clear();
        }
        let start = alone
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter().map(|c| c.start))
            .min()
            .unwrap_or(0);
        let req = MixdownRequest {
            range: Some((start, crate::export::mixdown::session_end(&alone))),
            clips: Some(ids),
            track: Some(t.id),
            clip_only: true,
            ..Default::default()
        };
        let goes = Goes::Merge {
            track,
            was: self.tracks[track].clips.clone(),
            picked: chosen.iter().map(|c| c.1).collect(),
            start: at,
        };
        self.render_on_a_thread(s, req, name, goes, rate);
        Ok(())
    }

    /// Paste to New File: the copied clips with their own settings, as a file in the Waveform editor.
    pub(crate) fn start_clips_file(&mut self) -> Result<(), String> {
        if self.bouncing.is_some() {
            return Err("A mix is already being made".into());
        }
        let track = self
            .copied_track()
            .ok_or("The copied clips' files are no longer in this session")?;
        let rate = self.session_now()?.sample_rate;
        let own = std::mem::replace(&mut self.tracks, vec![track]);
        let made = self.session_on_disk(rate);
        self.tracks = own;
        let mut s = made?;
        s.markers.clear();
        let req = MixdownRequest {
            clip_only: true,
            ..Default::default()
        };
        self.render_on_a_thread(s, req, "Untitled".into(), Goes::File, rate);
        Ok(())
    }

    /// Takes the finished mix. True while it is still at work.
    pub fn poll_bounce(&mut self) -> bool {
        let Some(b) = self.bouncing.as_ref() else {
            return false;
        };
        let done = match b.done.try_recv() {
            Err(TryRecvError::Empty) => {
                let said = format!("Mixing\u{2026} {}%", b.share.load(Ordering::Relaxed));
                self.chosen = Some(said);
                return true;
            }
            Ok(done) => done,
            Err(TryRecvError::Disconnected) => Err("The mix stopped.".into()),
        };
        let Some(b) = self.bouncing.take() else {
            return false;
        };
        match done {
            Ok(samples) => self.place_mix(b.name, b.goes, b.rate, samples),
            Err(e) => self.went_wrong(&format!("The mix could not be made: {e}")),
        }
        false
    }

    /// Waits for the mix (tests).
    pub fn wait_bounce(&mut self) {
        while self.poll_bounce() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn place_mix(&mut self, name: String, goes: Goes, rate: u32, samples: Vec<f32>) {
        let wave = crate::waveedit::wave_data(&name, &samples, rate, 2);
        let audio = crate::audio::Audio::from(samples);
        let multitrack = self.scene == Scene::Multitrack;
        match goes {
            Goes::Track(start) if multitrack => {
                self.bounced_track(&name, start, wave, audio);
                self.say_center(format!("Bounced to \"{name}\" on a new track."), None);
            }
            Goes::Merge {
                track,
                was,
                picked,
                start,
            } => {
                let same = self.scene == Scene::Multitrack
                    && self.tracks.get(track).is_some_and(|t| t.clips == was);
                if !same {
                    self.went_wrong(
                        "The clips changed while they were being merged. Nothing was changed.",
                    );
                } else {
                    self.merged(&name, &picked, track, start, wave, audio);
                }
            }
            // A new file was asked for, or the session is no longer in front: keep the mix as
            // a file.
            _ => {
                self.add_file(wave);
                let open = self.wave.clone();
                self.open_audio(&open, audio, rate);
                self.say_center(
                    "Mixed down to a new file in the Waveform editor. Save Audio As keeps it."
                        .into(),
                    None,
                );
            }
        }
    }

    /// Puts the merged clip in place of the clips it was made from, as one undo step.
    fn merged(
        &mut self,
        name: &str,
        picked: &[usize],
        i: usize,
        start: f32,
        wave: crate::waveform::WaveData,
        audio: crate::audio::Audio,
    ) {
        let mut tracks = self.tracks.clone();
        let mut n = 0;
        tracks[i].clips.retain(|_| {
            n += 1;
            !picked.contains(&(n - 1))
        });
        let clip = self.clip_of_audio(name, start, wave, audio);
        tracks[i].clips.push(clip);
        let last = tracks[i].clips.len() - 1;
        self.replace_tracks("Merge Clips", tracks);
        self.choose_clips(&[(i, last)]);
        self.chosen = Some(format!("Merged {} clips into \"{name}\".", picked.len()));
    }
}
