// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Waveform editor's two fills: Fill Single Click and Fill with Room Tone. The sound is made
//! by the app's own code (`dsp::effects::fill_gap`, `dsp::roomtone`); the limits are the web
//! view's.

use crate::dsp::effects::{context_wanted, fill_gap, FillTexture};
use crate::dsp::roomtone;
use crate::shell::{Scene, View};

/// The longest stretch Fill Single Click will fill, in seconds.
const CLICK_LONGEST: f64 = 0.100;
/// Anything louder than this is speech or music, not a room's floor.
const ROOM_TONE_CEILING_DB: f64 = -40.0;
/// Windows read at a time while looking for room tone (30 seconds).
const SCAN_WINDOWS: usize = 600;

/// `frames` of the file as it sounds now, from `from`, stereo interleaved.
fn read(sources: &[crate::sound::Source], from: u64, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; frames * 2];
    crate::sound::mix_into(sources, from, &mut out, &mut Vec::new(), false);
    out
}

impl View {
    /// Whether `label` of the Effects menu works here; None when it is not one of these.
    pub(crate) fn wave_fill_row(&self, label: &str) -> Option<bool> {
        if self.scene != Scene::Waveform {
            return None;
        }
        match label {
            "Fill with Room Tone" | "Fill Single Click" => Some(self.doc_range().is_some()),
            _ => None,
        }
    }

    pub(crate) fn wave_fill_command(&mut self, path: &str) -> bool {
        if self.scene != Scene::Waveform {
            return false;
        }
        match path {
            "Effects > Fill Single Click" => {
                if let Err(e) = self.fill_click() {
                    self.chosen = Some(e);
                }
            }
            "Effects > Fill with Room Tone" => {
                if let Err(e) = self.fill_room_tone() {
                    self.chosen = Some(e);
                }
            }
            _ => return false,
        }
        true
    }

    /// Writes `fill` (stereo, exactly as long as `a..b`) over that range as one undo step.
    fn write_over(&mut self, label: &'static str, a: u64, b: u64, fill: &[f32]) {
        let mut at = 0;
        self.bake_between(label, a, b, false, &mut |piece, _| {
            let out = (0..piece.len())
                .map(|i| fill.get(at + i).copied().unwrap_or(piece[i]))
                .collect();
            at += piece.len();
            out
        });
    }

    fn fill_click(&mut self) -> Result<(), String> {
        const EDGE: &str = "The click is too close to the start or end of the file to fill.";
        let (start, end) = self.doc_range().ok_or("Select the click first.")?;
        let doc = self.wave_doc.as_ref().ok_or("Open a file first.")?;
        let (rate, total) = (doc.rate, doc.length());
        let end = end.min(total);
        if end <= start {
            return Err("Select the click first.".into());
        }
        if (end - start) as f64 > f64::from(rate) * CLICK_LONGEST {
            return Err(
                "Fill Single Click is for one click at a time. Select 100 ms or less around it."
                    .into(),
            );
        }
        let gap = (end - start) as usize;
        let want = context_wanted(rate, gap) as u64;
        let (lead, tail) = (start.min(want), (total - end).min(want));
        if lead < 2 || tail < 2 {
            return Err(EDGE.into());
        }
        let audio = read(
            &doc.clip_sources(),
            start - lead,
            (lead + tail) as usize + gap,
        );
        let saved = self.settings_dir.as_ref().and_then(|d| {
            let all = crate::session::preferences::load_preferences(d);
            Some(
                all.get("app.settings")?["fillClickTexture"]
                    .as_str()?
                    .to_string(),
            )
        });
        let texture = FillTexture::from_name(saved.as_deref());
        let (s, e) = (lead as usize, lead as usize + gap);
        let mut fill = vec![0.0f32; gap * 2];
        for c in 0..2 {
            let mut one: Vec<f32> = audio.iter().skip(c).step_by(2).copied().collect();
            // The same selection always gives the same fill; each channel draws its own noise.
            let seed = start ^ (c as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            if !fill_gap(&mut one, s, e, rate, seed, texture) {
                return Err(EDGE.into());
            }
            for (i, v) in one[s..e].iter().enumerate() {
                fill[i * 2 + c] = *v;
            }
        }
        self.write_over("Fill Single Click", start, end, &fill);
        Ok(())
    }

    /// Finds the quietest second outside the selection, builds room tone of its level and tone,
    /// and writes it over the selection.
    fn fill_room_tone(&mut self) -> Result<(), String> {
        let (start, end) = self.doc_range().ok_or("Select the part to fill first.")?;
        let doc = self.wave_doc.as_ref().ok_or("Open a file first.")?;
        let (rate, total) = (doc.rate, doc.length());
        let end = end.min(total);
        if end <= start {
            return Err("Select the part to fill first.".into());
        }
        let sources = doc.clip_sources();
        let win = ((f64::from(rate) * roomtone::WINDOW_SECONDS) as usize).max(1);
        let windows = total as usize / win;
        // Keep the tone away from the part being replaced and its edges.
        let guard = 2 * win as u64;
        let (lo, hi) = (start.saturating_sub(guard), end + guard);
        let mut powers: Vec<Option<f64>> = Vec::with_capacity(windows);
        for first in (0..windows).step_by(SCAN_WINDOWS) {
            let last = (first + SCAN_WINDOWS).min(windows);
            let audio = read(&sources, (first * win) as u64, (last - first) * win);
            for (k, one) in audio.chunks_exact(win * 2).enumerate() {
                let from = ((first + k) * win) as u64;
                let usable = from >= hi || from + win as u64 <= lo;
                let p = one.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / one.len() as f64;
                powers.push((usable && p >= roomtone::SILENT_POWER).then_some(p));
            }
        }
        let run = roomtone::quietest_run(&powers, roomtone::SOURCE_WINDOWS).ok_or(
            "There is no quiet stretch of room tone to copy. Record a few seconds of the room, then try again.",
        )?;
        let mean = powers[run..run + roomtone::SOURCE_WINDOWS]
            .iter()
            .flatten()
            .sum::<f64>()
            / roomtone::SOURCE_WINDOWS as f64;
        let db = 10.0 * mean.log10();
        if db > ROOM_TONE_CEILING_DB {
            return Err(format!(
                "The quietest second of this file is {db:.0} dBFS, too loud to be room tone. Record a few seconds of the room, then try again."
            ));
        }
        let source = read(&sources, (run * win) as u64, roomtone::SOURCE_WINDOWS * win);
        let frames = (end - start) as usize;
        let seed = start ^ (end << 21) ^ 0x9E37_79B9;
        let tone = roomtone::synthesize(&source, frames, rate, seed)
            .ok_or("The room tone is too short to copy.")?;
        let original = read(&sources, start, frames);
        let edge = (f64::from(rate) * 0.01) as usize;
        let fill = roomtone::blend(&original, &tone, 2, edge);
        self.write_over("Fill with Room Tone", start, end, &fill);
        Ok(())
    }
}
