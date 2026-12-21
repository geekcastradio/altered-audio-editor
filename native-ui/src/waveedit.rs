// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Waveform editor's edits in the native window, made with the app's own `wave_edit` (the
//! rules that decide what delete, crop, silence, amplify and fades do to a file). A file is a
//! one-track session whose clips are the edit list; an edit is an operation built by `wave_edit`
//! and applied here to that session. The audio is never changed: `render` plays the clips over the
//! decoded source, so every edit is undone by going back to the session before it.

use crate::waveform::WaveData;
use serde_json::{json, Value};
use std::sync::Arc;

/// An open file as a session of clips over its decoded audio.
#[derive(Clone, Debug)]
pub struct WaveDoc {
    pub doc: Arc<Value>,
    /// The decoded audio: stereo, interleaved, at `rate`.
    pub source: Arc<Vec<f32>>,
    pub rate: u32,
    /// How many channels the file has (the pictures show one or two lanes).
    pub channels: usize,
    pub name: String,
    ids: u32,
}

fn clip(id: &str, start: u64, from: u64, to: u64) -> Value {
    json!({
        "id": id, "name": id, "media_id": "m1", "start": start, "source_in": from,
        "source_out": to, "gain_db": 0, "muted": false, "locked": false, "looped": null,
        "stretch": null, "group": null,
        "fade_in": {"length": 0, "shape": "linear", "curve": 0},
        "fade_out": {"length": 0, "shape": "linear", "curve": 0},
        "envelopes": []
    })
}

impl WaveDoc {
    pub fn new(name: &str, source: Arc<Vec<f32>>, rate: u32, channels: usize) -> Self {
        let frames = (source.len() / 2) as u64;
        let doc = json!({
            "sample_rate": rate,
            "media": [{"id": "m1", "sample_rate": rate, "length": frames}],
            "markers": [],
            "tracks": [{"id": "w1", "clips": [clip("c1", 0, 0, frames)]}],
        });
        Self {
            doc: Arc::new(doc),
            source,
            rate,
            channels,
            name: name.to_string(),
            ids: 0,
        }
    }

    /// Length of the edited file in frames.
    pub fn length(&self) -> u64 {
        crate::wave_edit::session_end(&self.doc).max(0.0) as u64
    }

    /// Builds an edit with `make` (one of `wave_edit`'s functions), applies it and returns the
    /// session before it, or None when the edit does nothing.
    pub fn edit(
        &mut self,
        make: impl FnOnce(&Value, &mut dyn FnMut() -> String) -> Option<Value>,
    ) -> Option<Arc<Value>> {
        let mut next = self.ids;
        let op = make(&self.doc, &mut || {
            next += 1;
            format!("n{next}")
        })?;
        let mut doc = (*self.doc).clone();
        apply(&mut doc, &op).ok()?;
        self.ids = next;
        let before = std::mem::replace(&mut self.doc, Arc::new(doc));
        Some(before)
    }

    pub fn delete(&mut self, a: u64, b: u64) -> Option<Arc<Value>> {
        self.edit(|d, id| crate::wave_edit::delete_range(d, a as f64, b as f64, id).ok()?)
    }

    pub fn crop(&mut self, a: u64, b: u64) -> Option<Arc<Value>> {
        self.edit(|d, id| crate::wave_edit::crop_to(d, a as f64, b as f64, id).ok()?)
    }

    pub fn silence(&mut self, a: u64, b: u64) -> Option<Arc<Value>> {
        self.edit(|d, id| crate::wave_edit::silence_range(d, a as f64, b as f64, id).ok()?)
    }

    pub fn amplify(&mut self, a: u64, b: u64, db: f64) -> Option<Arc<Value>> {
        self.edit(|d, id| crate::wave_edit::amplify_range(d, a as f64, b as f64, db, id).ok()?)
    }

    /// Copies a range: what Paste puts back.
    pub fn copy(&self, a: u64, b: u64) -> Option<Value> {
        crate::wave_edit::copy_range(&self.doc, a as f64, b as f64)
    }

    /// Paste: opens a gap at `at` as long as the copied audio and puts it there. Only audio of
    /// this same file can be pasted (the copied clips name this file's audio).
    pub fn paste(&mut self, board: &Value, at: u64) -> Option<Arc<Value>> {
        self.edit(|d, id| {
            crate::wave_edit::paste_at(d, board, at as f64, id)
                .ok()
                .flatten()
                .map(|(op, _)| op)
        })
    }

    /// Changes the audio itself over a range (Invert, Reverse): the file is rendered as it is
    /// now, `f` changes the part, and the result becomes the audio under a fresh single clip.
    /// Returns the session and audio from before.
    pub fn bake(
        &mut self,
        a: u64,
        b: u64,
        f: impl FnOnce(&mut [f32]),
    ) -> Option<(Arc<Value>, Arc<Vec<f32>>)> {
        let mut pcm = self.render();
        let (lo, hi) = (
            (a as usize * 2).min(pcm.len()),
            (b as usize * 2).min(pcm.len()),
        );
        if hi <= lo {
            return None;
        }
        f(&mut pcm[lo..hi]);
        let fresh = WaveDoc::new(&self.name, Arc::new(pcm), self.rate, self.channels);
        let before = (self.doc.clone(), self.source.clone());
        self.doc = fresh.doc;
        self.source = fresh.source;
        Some(before)
    }

    /// Replaces the whole file's audio with what `f` makes of the rendered file (stretch): the
    /// result starts again as one clip. Returns the session and audio from before.
    pub fn replace_all(
        &mut self,
        f: impl FnOnce(&[f32]) -> Vec<f32>,
    ) -> Option<(Arc<Value>, Arc<Vec<f32>>)> {
        let pcm = f(&self.render());
        if pcm.len() < 2 {
            return None;
        }
        let fresh = WaveDoc::new(&self.name, Arc::new(pcm), self.rate, self.channels);
        let before = (self.doc.clone(), self.source.clone());
        self.doc = fresh.doc;
        self.source = fresh.source;
        Some(before)
    }

    /// A fade over the range: "in" or "out", with the equal-power shape.
    pub fn fade(&mut self, a: u64, b: u64, dir: &str, linear: bool) -> Option<Arc<Value>> {
        let shape = if linear { "linear" } else { "power" };
        self.edit(|d, id| {
            crate::wave_edit::fade_range(d, a as f64, b as f64, dir, id, shape).ok()?
        })
    }

    /// The audio of the edited file: stereo, interleaved, at `rate`.
    pub fn render(&self) -> Vec<f32> {
        render(&self.doc, &self.source)
    }

    /// What the Waveform editor draws for the edited file.
    pub fn wave_data(&self, pcm: &[f32]) -> WaveData {
        wave_data(&self.name, pcm, self.rate, self.channels)
    }
}

fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Does an operation to a session. Only the operations `wave_edit` builds are known.
pub fn apply(doc: &mut Value, op: &Value) -> Result<(), String> {
    let kind = op.get("op").and_then(Value::as_str).unwrap_or("");
    match kind {
        "batch" => {
            for o in op
                .get("ops")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                apply(doc, o)?;
            }
        }
        "remove_clips" => {
            let ids: Vec<&str> = op
                .get("ids")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            for t in tracks_mut(doc) {
                if let Some(cs) = t.get_mut("clips").and_then(Value::as_array_mut) {
                    cs.retain(|c| {
                        !c.get("id")
                            .and_then(Value::as_str)
                            .is_some_and(|i| ids.contains(&i))
                    });
                }
            }
        }
        "restore_clips" => {
            for pair in op
                .get("clips")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let (Some(track), Some(clip)) = (pair.get(0).and_then(Value::as_str), pair.get(1))
                else {
                    return Err("restore_clips".into());
                };
                let t = tracks_mut(doc)
                    .into_iter()
                    .find(|t| t.get("id").and_then(Value::as_str) == Some(track))
                    .ok_or("no such track")?;
                let cs = t
                    .get_mut("clips")
                    .and_then(Value::as_array_mut)
                    .ok_or("no clips")?;
                cs.push(clip.clone());
                cs.sort_by(|a, b| num(a, "start").total_cmp(&num(b, "start")));
            }
        }
        "set_clips" => {
            for ch in op
                .get("changes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let id = ch.get("id").and_then(Value::as_str).unwrap_or("");
                for t in tracks_mut(doc) {
                    for c in t
                        .get_mut("clips")
                        .and_then(Value::as_array_mut)
                        .into_iter()
                        .flatten()
                    {
                        if c.get("id").and_then(Value::as_str) == Some(id) {
                            if let (Some(c), Some(ch)) = (c.as_object_mut(), ch.as_object()) {
                                for (k, v) in ch {
                                    c.insert(k.clone(), v.clone());
                                }
                            }
                        }
                    }
                }
            }
            if let Some(cs) = doc.get_mut("tracks").and_then(Value::as_array_mut) {
                for t in cs {
                    if let Some(cs) = t.get_mut("clips").and_then(Value::as_array_mut) {
                        cs.sort_by(|a, b| num(a, "start").total_cmp(&num(b, "start")));
                    }
                }
            }
        }
        "set_markers" | "remove_markers" | "add_media" => {
            // Markers and media do not change what is heard.
        }
        other => return Err(format!("unknown operation {other}")),
    }
    Ok(())
}

fn tracks_mut(doc: &mut Value) -> Vec<&mut Value> {
    doc.get_mut("tracks")
        .and_then(Value::as_array_mut)
        .map(|t| t.iter_mut().collect())
        .unwrap_or_default()
}

/// The gain of a volume envelope level in dB; the bottom of the range is silence.
fn db_gain(db: f64) -> f32 {
    if db <= crate::envelope::DB_MIN {
        0.0
    } else {
        10f64.powf(db / 20.0) as f32
    }
}

/// Plays the session's clips over the source audio: stereo, interleaved.
pub fn render(doc: &Value, source: &[f32]) -> Vec<f32> {
    let end = crate::wave_edit::session_end(doc).max(0.0) as usize;
    let mut out = vec![0.0f32; end * 2];
    let have = source.len() / 2;
    for t in doc
        .get("tracks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        for c in t
            .get("clips")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if c.get("muted").and_then(Value::as_bool).unwrap_or(false) {
                continue;
            }
            let start = num(c, "start") as usize;
            let from = num(c, "source_in") as usize;
            let to = num(c, "source_out") as usize;
            let gain = 10f32.powf(num(c, "gain_db") as f32 / 20.0);
            let len = to.saturating_sub(from);
            // Fades and drawn volume are one envelope of dB points, in frames from the clip start.
            let points: Vec<crate::envelope::Point> = c
                .get("volume")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let (first, last) = points
                .first()
                .zip(points.last())
                .map_or((f64::MAX, f64::MIN), |(f, l)| (f.position, l.position));
            for i in 0..len {
                let (s, d) = (from + i, start + i);
                if s >= have || d >= end {
                    break;
                }
                let mut g = gain;
                if !points.is_empty() {
                    let p = i as f64;
                    let level = if p <= first {
                        points[0].value
                    } else if p >= last {
                        points[points.len() - 1].value
                    } else {
                        crate::envelope::level_at(&points, p)
                    };
                    g *= db_gain(level);
                }
                out[d * 2] += source[s * 2] * g;
                out[d * 2 + 1] += source[s * 2 + 1] * g;
            }
        }
    }
    out
}

/// Frames per block at each level, finest first (the same sizes the app's peak cache uses).
fn block_sizes(length: u64, rate: u32) -> Vec<u32> {
    let minutes = length as f64 / f64::from(rate.max(1)) / 60.0;
    let mut v = Vec::with_capacity(4);
    if length > 0 && minutes <= 10.0 {
        v.push(32);
    } else if length > 0 && minutes <= 60.0 {
        v.push(64);
    }
    v.extend_from_slice(&[256, 4096, 65536]);
    v
}

fn to_i16(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

fn merge(prev: &[i16], channels: usize, factor: usize) -> Vec<i16> {
    let stride = channels * 2;
    let mut out = Vec::with_capacity((prev.len() / stride / factor + 1) * stride);
    for group in prev.chunks(stride * factor) {
        for c in 0..channels {
            let (mut lo, mut hi) = (i16::MAX, i16::MIN);
            for b in group.chunks_exact(stride) {
                lo = lo.min(b[c * 2]);
                hi = hi.max(b[c * 2 + 1]);
            }
            out.push(lo);
            out.push(hi);
        }
    }
    out
}

/// Peak levels of stereo audio, in the form the Waveform editor draws from (per block, per
/// channel, min then max). A mono file shows its left channel.
pub fn wave_data(name: &str, pcm: &[f32], rate: u32, channels: usize) -> WaveData {
    let channels = channels.clamp(1, 2);
    let frames = (pcm.len() / 2) as u64;
    let sizes = block_sizes(frames, rate);
    let b0 = sizes[0] as usize;
    let mut level0 = Vec::new();
    for block in pcm.chunks(b0 * 2) {
        for c in 0..channels {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for f in block.as_chunks::<2>().0 {
                lo = lo.min(f[c]);
                hi = hi.max(f[c]);
            }
            level0.push(to_i16(lo));
            level0.push(to_i16(hi));
        }
    }
    let mut levels = vec![(sizes[0], level0)];
    for w in sizes.windows(2) {
        let prev = &levels.last().expect("level 0").1;
        let next = merge(prev, channels, (w[1] / w[0]) as usize);
        levels.push((w[1], next));
    }
    WaveData {
        name: name.to_string(),
        rate,
        channels,
        length: frames,
        levels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(frames: usize) -> Arc<Vec<f32>> {
        Arc::new(
            (0..frames)
                .flat_map(|i| [i as f32 / frames as f32; 2])
                .collect(),
        )
    }

    #[test]
    fn delete_removes_the_range_and_undo_is_the_session_before() {
        let mut d = WaveDoc::new("t", ramp(1000), 100, 2);
        assert_eq!(d.length(), 1000);
        let before = d.delete(200, 400).expect("a delete");
        assert_eq!(d.length(), 800);
        let pcm = d.render();
        // Frame 200 now holds what was frame 400.
        assert!((pcm[200 * 2] - 0.4).abs() < 1e-6);
        d.doc = before;
        assert_eq!(d.length(), 1000);
    }

    #[test]
    fn crop_silence_and_amplify_change_what_is_heard() {
        let mut d = WaveDoc::new("t", ramp(1000), 100, 2);
        d.crop(100, 300).unwrap();
        assert_eq!(d.length(), 200);
        let mut d = WaveDoc::new("t", ramp(1000), 100, 2);
        d.silence(500, 600).unwrap();
        let pcm = d.render();
        assert_eq!(pcm[550 * 2], 0.0);
        assert!(pcm[450 * 2] > 0.0);
        let mut d = WaveDoc::new("t", ramp(1000), 100, 2);
        d.amplify(0, 1000, 6.0).unwrap();
        let pcm = d.render();
        assert!((pcm[500 * 2] / 0.5 - 10f32.powf(6.0 / 20.0)).abs() < 1e-3);
    }

    #[test]
    fn a_fade_in_starts_silent() {
        let mut d = WaveDoc::new("t", Arc::new(vec![0.5; 2000]), 100, 2);
        d.fade(0, 500, "in", false).unwrap();
        let pcm = d.render();
        assert!(pcm[0].abs() < 0.01);
        assert!((pcm[900 * 2] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn peaks_cover_the_audio() {
        let pcm: Vec<f32> = (0..64)
            .flat_map(|i| [(i as f32 / 64.0), -(i as f32 / 64.0)])
            .collect();
        let w = wave_data("t", &pcm, 100, 2);
        assert_eq!(w.length, 64);
        assert_eq!(w.levels[0].0, 32);
        // Block 0 of the left channel: 0 up to 31/64.
        assert_eq!(w.levels[0].1[0], 0);
        assert_eq!(w.levels[0].1[1], to_i16(31.0 / 64.0));
    }
}

/// The audio made `ratio` times as long with its pitch kept (the app's own stretcher).
pub fn stretched(pcm: &[f32], rate: u32, ratio: f64) -> Vec<f32> {
    let mut s = crate::stretch::Stretcher::new(ratio, rate);
    s.push(pcm);
    s.finish();
    let mut out = Vec::new();
    s.pull(&mut out);
    out
}

/// A length typed as seconds ("90", "12.5") or minutes and seconds ("1:30.5"), in seconds.
pub fn parse_length(text: &str) -> Option<f64> {
    let t = text.trim();
    let secs = match t.split_once(':') {
        Some((m, s)) => m.trim().parse::<f64>().ok()? * 60.0 + s.trim().parse::<f64>().ok()?,
        None => t.parse::<f64>().ok()?,
    };
    (secs.is_finite() && secs > 0.0).then_some(secs)
}

#[cfg(test)]
mod length_tests {
    use super::*;

    #[test]
    fn lengths_read_as_seconds_or_minutes() {
        assert_eq!(parse_length("90"), Some(90.0));
        assert_eq!(parse_length(" 1:30.5 "), Some(90.5));
        assert_eq!(parse_length("0"), None);
        assert_eq!(parse_length("x"), None);
    }

    #[test]
    fn stretching_changes_the_length_and_keeps_a_tone() {
        let rate = 8000u32;
        let pcm: Vec<f32> = (0..rate as usize * 2)
            .flat_map(|i| {
                let v = (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5;
                [v, v]
            })
            .collect();
        let out = stretched(&pcm, rate, 1.5);
        let frames = out.len() / 2;
        assert!(
            (frames as f64 - 24_000.0).abs() < 1_000.0,
            "about 1.5 times as long: {frames}"
        );
        // Still a tone: loud, not silence.
        let peak = out.iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.3 && peak < 0.8, "{peak}");
    }
}
