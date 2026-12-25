// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Waveform editor's edits in the native window, made with the app's own `wave_edit` (the
//! rules that decide what delete, crop, silence, amplify and fades do to a file). A file is a
//! one-track session whose clips are the edit list; an edit is an operation built by `wave_edit`
//! and applied here to that session. The audio is never changed: `render` plays the clips over the
//! decoded source, so every edit is undone by going back to the session before it.

use crate::audio::Audio;
use crate::sound::Source;
use crate::waveform::WaveData;
use serde_json::{json, Value};
use std::sync::Arc;

/// An open file as a session of clips over its decoded audio.
/// A marker in a file: where it starts and how long it is, in frames, and its name.
pub type Mark = (u64, u64, String);

#[derive(Clone, Debug)]

pub struct WaveDoc {
    pub doc: Arc<Value>,
    /// The decoded audio: stereo, interleaved, at `rate`.
    pub source: Audio,
    pub rate: u32,
    /// How many channels the file has (the pictures show one or two lanes).
    pub channels: usize,
    pub name: String,
    /// Set once the audio or its edit has been changed here.
    pub edited: bool,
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
    pub fn new(name: &str, source: impl Into<Audio>, rate: u32, channels: usize) -> Self {
        let source = source.into();
        let frames = source.frames();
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
            edited: false,
            ids: 0,
        }
    }

    /// The file's markers as cue points, in this document's frames.
    pub fn cues(&self) -> Vec<Mark> {
        let text = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        self.doc
            .get("markers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|m| {
                (
                    num(m, "position").max(0.0) as u64,
                    num(m, "duration").max(0.0) as u64,
                    text(m, "name"),
                )
            })
            .collect()
    }

    /// Puts cue points (in this document's frames) in as its markers.
    pub fn set_cues(&mut self, cues: &[Mark]) {
        let list: Vec<Value> = cues
            .iter()
            .enumerate()
            .map(|(i, (position, duration, name))| {
                json!({ "id": format!("cue{i}"), "name": name,
                        "position": position, "duration": duration })
            })
            .collect();
        if let Some(doc) = Arc::make_mut(&mut self.doc).as_object_mut() {
            doc.insert("markers".into(), Value::Array(list));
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
        self.edited = true;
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

    /// Changes the audio itself over a range (Invert, Reverse, an effect, Stretch): the file is
    /// read as it sounds now, a piece at a time, `f` changes the range (it gets each piece and
    /// whether it is the last, and gives back what replaces it), and the result is written to a
    /// new audio file under a fresh single clip. Nothing is held whole in memory. Returns the
    /// session and audio from before.
    pub fn bake(
        &mut self,
        a: u64,
        b: u64,
        backwards: bool,
        f: &mut dyn FnMut(&[f32], bool) -> Vec<f32>,
    ) -> Option<(Arc<Value>, Audio)> {
        let sources = self.clip_sources();
        let total = self.length();
        let mut scratch = Vec::new();
        let audio = bake_stream(
            total,
            self.rate,
            &mut |at, out| {
                out.fill(0.0);
                crate::sound::mix_into(&sources, at, out, &mut scratch, false);
            },
            a,
            b,
            backwards,
            f,
        )?;
        let mut fresh = WaveDoc::new(&self.name, audio, self.rate, self.channels);
        let cues = self.cues();
        fresh.set_cues(&cues);
        let before = (self.doc.clone(), self.source.clone());
        self.doc = fresh.doc;
        self.source = fresh.source;
        self.edited = true;
        Some(before)
    }

    /// Puts other audio at the same rate in at `at`, moving what follows to the right. A file here
    /// has one piece of audio behind it, so the new audio goes on the end of that and a clip plays
    /// it from there. Returns the session and audio from before.
    pub fn insert_audio(&mut self, at: u64, add: &Audio) -> Option<(Arc<Value>, Audio)> {
        let old = self.source.frames();
        let mut sink = crate::audio::Sink::new(self.rate);
        let mut block = vec![0.0f32; 65_536 * 2];
        for audio in [&self.source, add] {
            let mut frame = 0;
            while frame < audio.frames() {
                let n = (audio.frames() - frame).min(65_536) as usize;
                audio.read(frame, &mut block[..n * 2]);
                sink.push(&block[..n * 2]).ok()?;
                frame += n as u64;
            }
        }
        let source = sink.finish().ok()?;
        let media = json!({ "id": "take", "sample_rate": self.rate, "length": add.frames() });
        let before = self.edit(|d, id| {
            let (mut op, _) = crate::wave_edit::insert_file(d, at as f64, &media, "Take", id)
                .ok()
                .flatten()?;
            for op in op["ops"].as_array_mut()? {
                for c in op["clips"].as_array_mut().into_iter().flatten() {
                    if c["media_id"] == "take" {
                        c["media_id"] = json!("m1");
                        for k in ["source_in", "source_out"] {
                            c[k] = json!(num(c, k) + old as f64);
                        }
                    }
                }
            }
            Some(op)
        })?;
        if let Some(doc) = Arc::make_mut(&mut self.doc).as_object_mut() {
            doc["media"][0]["length"] = json!(source.frames());
        }
        Some((before, std::mem::replace(&mut self.source, source)))
    }

    /// The clips of the session as sources over the file's audio, with their gain and fades.
    pub fn clip_sources(&self) -> Vec<Source> {
        let mut out = Vec::new();
        for t in self
            .doc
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
                let (from, to) = (num(c, "source_in") as u64, num(c, "source_out") as u64);
                let have = self.source.frames();
                let env: Vec<(f64, f64)> = c
                    .get("volume")
                    .and_then(|v| {
                        serde_json::from_value::<Vec<crate::envelope::Point>>(v.clone()).ok()
                    })
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| (p.position, p.value))
                    .collect();
                out.push(Source {
                    pcm: self.source.clone(),
                    start: num(c, "start") as u64,
                    offset: from,
                    frames: to.min(have).saturating_sub(from),
                    gain: 10f32.powf(num(c, "gain_db") as f32 / 20.0),
                    env: (!env.is_empty()).then(|| Arc::new(env)),
                });
            }
        }
        out
    }

    /// A fade over the range: "in" or "out", with the equal-power shape.
    pub fn fade(&mut self, a: u64, b: u64, dir: &str, linear: bool) -> Option<Arc<Value>> {
        let shape = if linear { "linear" } else { "power" };
        self.edit(|d, id| {
            crate::wave_edit::fade_range(d, a as f64, b as f64, dir, id, shape).ok()?
        })
    }

    /// The whole edited file as it sounds, in memory: for tests and short files only.
    pub fn render_all(&self) -> Vec<f32> {
        let mut out = vec![0.0; self.length() as usize * 2];
        crate::sound::mix_into(&self.clip_sources(), 0, &mut out, &mut Vec::new(), false);
        out
    }

    /// What the Waveform editor draws for the edited file, built a piece at a time.
    pub fn wave_data(&self) -> WaveData {
        let sources = self.clip_sources();
        let total = self.length();
        let mut b = PeakBuilder::new(total, self.rate, self.channels);
        let mut buf = vec![0.0f32; 65_536 * 2];
        let mut scratch = Vec::new();
        let mut at = 0;
        while at < total {
            let n = 65_536u64.min(total - at) as usize;
            buf[..n * 2].fill(0.0);
            crate::sound::mix_into(&sources, at, &mut buf[..n * 2], &mut scratch, false);
            b.push(&buf[..n * 2]);
            at += n as u64;
        }
        b.finish(&self.name)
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
        "set_markers" => {
            let changes = op.get("changes").and_then(Value::as_array);
            for m in markers_mut(doc) {
                let change = changes
                    .into_iter()
                    .flatten()
                    .find(|c| c.get("id") == m.get("id"));
                if let (Some(m), Some(c)) = (m.as_object_mut(), change.and_then(Value::as_object)) {
                    for (k, v) in c {
                        m.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        "remove_markers" => {
            let ids = op.get("ids").and_then(Value::as_array);
            if let Some(list) = doc.get_mut("markers").and_then(Value::as_array_mut) {
                list.retain(|m| !ids.into_iter().flatten().any(|id| m.get("id") == Some(id)));
            }
        }
        "add_clips" => {
            let to = op.get("track_id").and_then(Value::as_str);
            let new = op.get("clips").and_then(Value::as_array);
            let track = tracks_mut(doc)
                .into_iter()
                .find(|t| t.get("id").and_then(Value::as_str) == to)
                .ok_or("no such track")?;
            let list = track
                .get_mut("clips")
                .and_then(Value::as_array_mut)
                .ok_or("no clips")?;
            for given in new.into_iter().flatten().filter_map(Value::as_object) {
                // What a clip has when nothing is said about it.
                let mut whole = clip("", 0, 0, 0);
                if let Some(whole) = whole.as_object_mut() {
                    whole.extend(given.clone());
                }
                list.push(whole);
            }
            list.sort_by(|a, b| num(a, "start").total_cmp(&num(b, "start")));
        }
        "add_media" => {
            // Media does not change what is heard.
        }
        other => return Err(format!("unknown operation {other}")),
    }
    Ok(())
}

fn markers_mut(doc: &mut Value) -> impl Iterator<Item = &mut Value> {
    doc.get_mut("markers")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
}

fn tracks_mut(doc: &mut Value) -> Vec<&mut Value> {
    doc.get_mut("tracks")
        .and_then(Value::as_array_mut)
        .map(|t| t.iter_mut().collect())
        .unwrap_or_default()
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

/// Builds the peak levels of a file as its audio goes by, a piece at a time.
pub struct PeakBuilder {
    sizes: Vec<u32>,
    channels: usize,
    rate: u32,
    level0: Vec<i16>,
    lo: [f32; 2],
    hi: [f32; 2],
    in_block: usize,
    frames: u64,
}

impl PeakBuilder {
    /// For a file of `length` frames (it fixes the block sizes).
    pub fn new(length: u64, rate: u32, channels: usize) -> Self {
        Self {
            sizes: block_sizes(length, rate),
            channels: channels.clamp(1, 2),
            rate,
            level0: Vec::new(),
            lo: [f32::MAX; 2],
            hi: [f32::MIN; 2],
            in_block: 0,
            frames: 0,
        }
    }

    fn flush(&mut self) {
        for c in 0..self.channels {
            self.level0.push(to_i16(self.lo[c]));
            self.level0.push(to_i16(self.hi[c]));
        }
        self.lo = [f32::MAX; 2];
        self.hi = [f32::MIN; 2];
        self.in_block = 0;
    }

    /// Adds interleaved stereo audio.
    pub fn push(&mut self, pcm: &[f32]) {
        let b0 = self.sizes[0] as usize;
        for f in pcm.as_chunks::<2>().0 {
            for c in 0..2 {
                self.lo[c] = self.lo[c].min(f[c]);
                self.hi[c] = self.hi[c].max(f[c]);
            }
            self.in_block += 1;
            self.frames += 1;
            if self.in_block == b0 {
                self.flush();
            }
        }
    }

    pub fn finish(mut self, name: &str) -> WaveData {
        if self.in_block > 0 {
            self.flush();
        }
        let mut levels = vec![(self.sizes[0], std::mem::take(&mut self.level0))];
        for w in self.sizes.windows(2) {
            let prev = &levels.last().expect("level 0").1;
            let next = merge(prev, self.channels, (w[1] / w[0]) as usize);
            levels.push((w[1], next));
        }
        WaveData {
            name: name.to_string(),
            rate: self.rate,
            channels: self.channels,
            length: self.frames,
            levels,
        }
    }
}

/// Peak levels of stereo audio, in the form the Waveform editor draws from (per block, per
/// channel, min then max). A mono file shows its left channel.
pub fn wave_data(name: &str, pcm: &[f32], rate: u32, channels: usize) -> WaveData {
    let mut b = PeakBuilder::new((pcm.len() / 2) as u64, rate, channels);
    b.push(pcm);
    b.finish(name)
}

/// Peak levels of audio read a piece at a time.
pub fn wave_data_audio(name: &str, audio: &Audio, rate: u32, channels: usize) -> WaveData {
    let total = audio.frames();
    let mut b = PeakBuilder::new(total, rate, channels);
    let mut buf = vec![0.0f32; 65_536 * 2];
    let mut at = 0;
    while at < total {
        let n = 65_536u64.min(total - at) as usize;
        audio.read(at, &mut buf[..n * 2]);
        b.push(&buf[..n * 2]);
        at += n as u64;
    }
    b.finish(name)
}

/// Writes a new audio file made from `read` (a file of `total` frames): what comes before `a` and
/// after `b` is copied as it is and what is between is changed by `f` (backwards: read from the end
/// and turned round first). Short results stay in memory, long ones go to a temporary file.
#[allow(clippy::too_many_arguments)]
pub fn bake_stream(
    total: u64,
    rate: u32,
    read: &mut dyn FnMut(u64, &mut [f32]),
    a: u64,
    b: u64,
    backwards: bool,
    f: &mut dyn FnMut(&[f32], bool) -> Vec<f32>,
) -> Option<Audio> {
    const STEP: u64 = 65_536;
    let (a, b) = (a.min(total), b.min(total));
    if b <= a {
        return None;
    }
    let mut sink = crate::audio::Sink::new(rate);
    let mut buf = vec![0.0f32; STEP as usize * 2];
    let mut copy = |sink: &mut crate::audio::Sink,
                    from: u64,
                    to: u64,
                    read: &mut dyn FnMut(u64, &mut [f32])| {
        let mut at = from;
        while at < to {
            let n = STEP.min(to - at) as usize;
            read(at, &mut buf[..n * 2]);
            sink.push(&buf[..n * 2]).ok()?;
            at += n as u64;
        }
        Some(())
    };
    copy(&mut sink, 0, a, read)?;
    let mut piece = vec![0.0f32; STEP as usize * 2];
    if backwards {
        let mut end = b;
        while end > a {
            let n = STEP.min(end - a) as usize;
            read(end - n as u64, &mut piece[..n * 2]);
            let frames = &mut piece[..n * 2];
            for i in 0..n / 2 {
                let j = n - 1 - i;
                frames.swap(i * 2, j * 2);
                frames.swap(i * 2 + 1, j * 2 + 1);
            }
            sink.push(&f(frames, false)).ok()?;
            end -= n as u64;
        }
    } else {
        let mut at = a;
        while at < b {
            let n = STEP.min(b - at) as usize;
            read(at, &mut piece[..n * 2]);
            sink.push(&f(&piece[..n * 2], false)).ok()?;
            at += n as u64;
        }
    }
    sink.push(&f(&[], true)).ok()?;
    copy(&mut sink, b, total, read)?;
    sink.finish().ok()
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
        let pcm = d.render_all();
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
        let pcm = d.render_all();
        assert_eq!(pcm[550 * 2], 0.0);
        assert!(pcm[450 * 2] > 0.0);
        let mut d = WaveDoc::new("t", ramp(1000), 100, 2);
        d.amplify(0, 1000, 6.0).unwrap();
        let pcm = d.render_all();
        assert!((pcm[500 * 2] / 0.5 - 10f32.powf(6.0 / 20.0)).abs() < 1e-3);
    }

    #[test]
    fn a_fade_in_starts_silent() {
        let mut d = WaveDoc::new("t", Arc::new(vec![0.5; 2000]), 100, 2);
        d.fade(0, 500, "in", false).unwrap();
        let pcm = d.render_all();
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

/// A stretcher as the piece-by-piece changer `WaveDoc::bake` takes: the audio made `ratio` times
/// as long with its pitch kept (the app's own stretcher).
pub fn stretching(ratio: f64, rate: u32) -> impl FnMut(&[f32], bool) -> Vec<f32> {
    let mut s = crate::stretch::Stretcher::new(ratio, rate);
    move |piece, last| {
        s.push(piece);
        if last {
            s.finish();
        }
        let mut out = Vec::new();
        s.pull(&mut out);
        out
    }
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
        let mut f = stretching(1.5, rate);
        let mut out = f(&pcm, false);
        out.extend(f(&[], true));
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
