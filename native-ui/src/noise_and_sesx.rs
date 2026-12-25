// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Effects > Capture Noise Print, and File > Export > Multitrack Session (.sesx). Learning the
//! noise and writing the file are the app's own code.

use crate::dsp::effects::print::{learn, print_params, SILENT_DB};
use crate::multitrack::Slot;
use crate::sesx::export::{export, SesxExportReport};
use crate::shell::{Scene, View};
use std::path::{Path, PathBuf};

const PRINT: &str = "altaudio.noise_print";
/// As many effects as a Voice Chain holds.
const FULL: usize = 16;
const PICK_NOISE: &str = "Select a stretch of only the noise (a pause or the room before anyone speaks), and a track or clip to put the print on.";

/// "3 clips", "1 clip".
fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn said(path: &Path, r: &SesxExportReport) -> String {
    let mut left = Vec::new();
    if r.chains_left_out > 0 {
        let n = count(r.chains_left_out, "Voice Chain");
        left.push(format!("built-in effects in {n} (plug-ins are kept)"));
    }
    if r.envelopes_left_out > 0 {
        left.push(format!(
            "envelopes on {}",
            count(r.envelopes_left_out, "clip")
        ));
    }
    if r.clips_simplified > 0 {
        let n = count(r.clips_simplified, "looped clip");
        left.push(format!("the loops of {n}"));
    }
    if r.routing_left_out > 0 {
        left.push("bus routing (every track goes straight to the mix)".into());
    }
    if r.markers_left_out > 0 {
        left.push(count(r.markers_left_out, "marker"));
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let left = if left.is_empty() {
        String::new()
    } else {
        format!(" Left out: {}.", left.join(", "))
    };
    format!(
        "Exported {name}: {}, {}.{left} Keep saving your work as .altaudio.",
        count(r.tracks, "track"),
        count(r.clips, "clip"),
    )
}

/// The noise in `sound` as an effect's settings keep it, and how long it was in seconds.
pub(crate) fn print_of(
    sound: &[f32],
    rate: u32,
) -> Result<(std::collections::BTreeMap<String, f64>, f64), String> {
    let bands = learn(sound, rate).ok_or(
        "That selection is too short to learn from. Select at least half a second of the noise.",
    )?;
    if bands.iter().all(|v| *v <= SILENT_DB + 1.0) {
        return Err("That selection is silent, so there is no noise to learn.".into());
    }
    let seconds = sound.len() as f64 / 2.0 / f64::from(rate);
    let print = print_params(&bands, (seconds * 100.0).round() / 100.0)
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    Ok((print, seconds))
}

impl View {
    /// Runs one of these. False when `path` is neither.
    pub(crate) fn noise_command(&mut self, path: &str) -> bool {
        match path {
            "Effects > Capture Noise Print" => {
                if let Err(e) = self.capture_noise() {
                    self.chosen = Some(e);
                }
            }
            "File > Export > Multitrack Session (.sesx)..." => {
                if self.tracks.is_empty() || self.scene == Scene::Empty {
                    self.chosen = Some("The session has no tracks.".into());
                } else {
                    self.want_sesx = true;
                }
            }
            _ => return false,
        }
        true
    }

    /// The selected stretch: of the open file, or of the selected track without its Voice Chain.
    fn noise_sound(&self) -> Result<(Vec<f32>, u32), String> {
        if self.scene == Scene::Waveform {
            let (Some((a, b)), Some(doc)) = (self.doc_range(), self.wave_doc.as_ref()) else {
                return Err(PICK_NOISE.into());
            };
            let mut out = vec![0.0f32; (b - a) as usize * 2];
            let mut scratch = Vec::new();
            crate::sound::mix_into(&doc.clip_sources(), a, &mut out, &mut scratch, false);
            return Ok((out, doc.rate));
        }
        self.noise_sound_of(self.selected_track.map(|t| (t, None)))
    }

    /// The selected stretch of a track, or of one of its clips; of the open file for none.
    pub(crate) fn noise_sound_of(
        &self,
        of: Option<(usize, Option<usize>)>,
    ) -> Result<(Vec<f32>, u32), String> {
        if self.scene == Scene::Waveform {
            return self.noise_sound();
        }
        let (track, clip) = of.ok_or(PICK_NOISE)?;
        let mut track = self.tracks.get(track).ok_or(PICK_NOISE)?.clone();
        if let Some(j) = clip.filter(|j| *j < track.clips.len()) {
            track.clips = vec![track.clips.swap_remove(j)];
        }
        let (a, b) = self.mt_selection.ok_or(PICK_NOISE)?;
        let rate = self.sink.as_ref().map_or(48_000, |s| s.rate());
        let at = |t: f32| (f64::from(t.max(0.0)) * f64::from(rate)) as u64;
        let (a, b) = (at(a.min(b)), at(a.max(b)));
        let sources = self.plain_sources(&track, rate);
        let mut out = vec![0.0f32; (b - a) as usize * 2];
        crate::sound::mix_into(&sources, a, &mut out, &mut Vec::new(), false);
        Ok((out, rate))
    }

    /// A track's clips as they are in their files, placed in time.
    fn plain_sources(
        &self,
        track: &crate::multitrack::DemoTrack,
        rate: u32,
    ) -> Vec<crate::sound::Source> {
        let frames = |s: f32| (f64::from(s.max(0.0)) * f64::from(rate)).round() as u64;
        track
            .clips
            .iter()
            .filter(|c| !c.muted && !c.waiting())
            .filter_map(|c| {
                let wave = self.media.get(c.media?)?.as_ref()?;
                let pcm = self.pcm_of(wave)?;
                Some(crate::sound::Source::plain(
                    pcm,
                    frames(c.start),
                    frames(c.offset),
                    frames(c.length),
                    1.0,
                ))
            })
            .collect()
    }

    fn capture_noise(&mut self) -> Result<(), String> {
        let target = self.chain_target().ok_or(PICK_NOISE)?;
        let (sound, rate) = self.noise_sound()?;
        let (print, seconds) = print_of(&sound, rate)?;
        let mut chain = self.chain_of(target).map(|c| c.0).unwrap_or_default();
        match chain.iter().position(|s| s.effect == PRINT) {
            Some(i) => {
                let s = &mut chain[i];
                s.params.extend(print);
                s.preset = None;
            }
            None if chain.len() >= FULL => {
                return Err(format!(
                    "That Voice Chain is full: it holds {FULL} effects."
                ));
            }
            None => chain.push(Slot {
                effect: PRINT.into(),
                params: print,
                ..Default::default()
            }),
        }
        self.set_chain(target, chain);
        self.chosen = Some(format!(
            "Learned the noise from {seconds:.1} seconds and put it in the Noise Print Reducer."
        ));
        Ok(())
    }

    /// Writes the session as a .sesx file. Audio that is only in memory has no file to name yet.
    pub fn export_sesx(&mut self, path: &Path) {
        self.capture_plugins();
        let done = self.session_now().and_then(|s| {
            if s.media.iter().any(|m| !m.path.is_file()) {
                return Err("Some audio in this session is not in a file yet. Save the session first, then export it.".into());
            }
            export(&s, path).map_err(|e| format!("Could not write the file: {e}"))
        });
        match done {
            Ok(r) => self.chosen = Some(said(path, &r)),
            Err(e) => self.went_wrong(&e),
        }
    }

    /// The file name offered for it.
    pub fn sesx_name(&self) -> PathBuf {
        let name = if self.name.is_empty() {
            "Untitled Session"
        } else {
            &self.name
        };
        PathBuf::from(format!("{name}.sesx"))
    }
}
