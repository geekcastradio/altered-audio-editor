// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Sessions made while AAC files (M4A, MP4, MOV) were read with the encoder's delay, the 21 to 48
//! thousandths of a second of silence an encoder puts in front of the sound.
//!
//! Such a session counts its clips' places in the file from before that silence. When it is opened,
//! `settle` counts them from the sound, so everything plays exactly when it always did. The sound
//! then still starts that little bit late, as it did, and `move_ops` is the edit that puts it where
//! it belongs, once the user says so.

use serde_json::{json, Value};

use super::model::{Clip, EnvelopePoint, Id, LateFile, MediaRef, Session, SoundStarts};
use crate::envelope::{slice_volume, Point};

/// Reads how long the delay of a file is, in its own samples.
type DelayOf<'a> = &'a dyn Fn(&MediaRef) -> u64;

/// Counts the clips of an older session from where the sound of their files begins.
pub fn settle(s: &mut Session) {
    settle_with(s, &|m| {
        crate::codecs::lead_in(&m.path, m.stream, m.sample_rate)
    });
}

fn settle_with(s: &mut Session, delay_of: DelayOf) {
    let mut starts = s.sound_starts.take().unwrap_or_else(|| SoundStarts {
        waiting: s.media.iter().map(|m| m.id).collect(),
        late: Vec::new(),
    });
    let rate = f64::from(s.sample_rate.max(1));
    for id in std::mem::take(&mut starts.waiting) {
        let Some(m) = s.media.iter_mut().find(|m| m.id == id) else {
            continue;
        };
        if !m.path.is_file() {
            starts.waiting.push(id);
            continue;
        }
        let delay = delay_of(m);
        if delay == 0 || delay >= m.length {
            continue;
        }
        m.length -= delay;
        let (length, own) = (m.length, f64::from(m.sample_rate.max(1)));
        let mut late = false;
        for t in &mut s.tracks {
            t.clips.retain_mut(|c| {
                if c.media_id != id {
                    return true;
                }
                late |= !c.reversed;
                count_from_sound(c, delay, length, rate, own)
            });
        }
        if late {
            starts.late.push(LateFile {
                media_id: id,
                samples: delay,
            });
        }
    }
    s.sound_starts = Some(starts);
}

/// Counts one clip from the sound. False when it held nothing but the delay.
fn count_from_sound(c: &mut Clip, delay: u64, length: u64, rate: f64, own: f64) -> bool {
    if c.reversed {
        // It counts from the end, and the delay was the last thing in it.
        c.source_out = c.source_out.min(length);
        return c.source_in < c.source_out;
    }
    if c.source_out <= delay {
        return false;
    }
    let before = delay.saturating_sub(c.source_in);
    let shown = shown_length(c, rate, own);
    if before > 0 {
        // The clip began inside the delay: it now begins with the sound, at the same moment.
        let gone = match &mut c.looped {
            Some(l) => {
                let quiet = before.saturating_sub(l.phase);
                l.phase = l.phase.saturating_sub(before);
                quiet
            }
            None => before,
        };
        let d = (gone as f64 * rate / own * ratio_of(c)).round() as u64;
        if d >= shown {
            return false;
        }
        cut_front(c, d, shown);
    }
    c.source_in = c.source_in.max(delay) - delay;
    c.source_out -= delay;
    true
}

fn ratio_of(c: &Clip) -> f64 {
    match (&c.looped, &c.stretch) {
        (None, Some(s)) => s
            .ratio
            .clamp(super::model::STRETCH_MIN, super::model::STRETCH_MAX),
        _ => 1.0,
    }
}

/// A clip's length on the timeline.
fn shown_length(c: &Clip, rate: f64, own: f64) -> u64 {
    match &c.looped {
        Some(l) => l.length,
        None => {
            let natural = (c.source_out.saturating_sub(c.source_in) as f64 * rate / own).round();
            (natural * ratio_of(c)).round() as u64
        }
    }
}

/// Takes `d` session samples off a clip's left side, apart from its place in the file: what is
/// on the clip stays at the moment it was.
fn cut_front(c: &mut Clip, d: u64, shown: u64) {
    c.start += d;
    if let Some(l) = &mut c.looped {
        l.length = l.length.saturating_sub(d);
    }
    c.fade_in.length = c.fade_in.length.saturating_sub(d);
    c.fade_out.length = c.fade_out.length.min(shown - d);
    for e in &mut c.envelopes {
        e.points = sliced(&e.points, d, shown);
    }
    if let Some(mask) = &mut c.spectral_mask {
        for b in &mut mask.boxes {
            (b.start, b.end) = (b.start.saturating_sub(d), b.end.saturating_sub(d));
        }
        mask.boxes.retain(|b| b.end > b.start);
        if mask.boxes.is_empty() {
            c.spectral_mask = None;
        }
    }
}

fn sliced(points: &[EnvelopePoint], from: u64, to: u64) -> Vec<EnvelopePoint> {
    let all: Vec<Point> = points
        .iter()
        .map(|p| Point {
            position: p.position as f64,
            value: p.value,
            curve: serde_json::to_value(p.curve)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default(),
        })
        .collect();
    slice_volume(&all, from as f64, to as f64)
        .into_iter()
        .map(|p| EnvelopePoint {
            position: p.position.max(0.0) as u64,
            value: p.value,
            curve: serde_json::from_value(Value::String(p.curve)).unwrap_or_default(),
        })
        .collect()
}

/// The clips that sound late: how many there are and the longest delay, in seconds. None when
/// there is nothing to ask.
pub fn late(s: &Session) -> Option<(usize, f64)> {
    let files = &s.sound_starts.as_ref()?.late;
    let (mut clips, mut most) = (0, 0.0f64);
    for f in files {
        let Some(m) = s.media.iter().find(|m| m.id == f.media_id) else {
            continue;
        };
        let used = s.tracks.iter().flat_map(|t| &t.clips);
        let n = used
            .filter(|c| c.media_id == f.media_id && !c.reversed)
            .count();
        if n > 0 {
            clips += n;
            most = most.max(f.samples as f64 / f64::from(m.sample_rate.max(1)));
        }
    }
    (clips > 0).then_some((clips, most))
}

/// The edit that answers the question: with `move_them`, each late clip moves earlier by its
/// file's delay. Either way the question is not asked again.
pub fn answer_ops(s: &Session, move_them: bool) -> Vec<Value> {
    let starts = s.sound_starts.clone().unwrap_or_default();
    let mut moved = Vec::new();
    let mut lock_again: Vec<Id> = Vec::new();
    let rate = f64::from(s.sample_rate.max(1));
    for f in starts.late.iter().filter(|_| move_them) {
        let Some(m) = s.media.iter().find(|m| m.id == f.media_id) else {
            continue;
        };
        let own = f64::from(m.sample_rate.max(1));
        for c in s.tracks.iter().flat_map(|t| &t.clips) {
            if c.media_id != f.media_id || c.reversed {
                continue;
            }
            let by = (f.samples as f64 * rate / own * ratio_of(c)).round() as u64;
            if let Some(change) = moved_earlier(c, by, rate, own) {
                if c.locked {
                    lock_again.push(c.id);
                }
                moved.push(change);
            }
        }
    }
    let mut ops = Vec::new();
    if !moved.is_empty() {
        ops.push(json!({ "op": "set_clips", "changes": moved }));
    }
    if !lock_again.is_empty() {
        let back: Vec<Value> = lock_again
            .iter()
            .map(|id| json!({ "id": id, "locked": true }))
            .collect();
        ops.push(json!({ "op": "set_clips", "changes": back }));
    }
    let left = SoundStarts {
        late: Vec::new(),
        ..starts
    };
    ops.push(json!({ "op": "set_sound_starts", "sound_starts": left }));
    ops
}

fn moved_earlier(c: &Clip, by: u64, rate: f64, own: f64) -> Option<Value> {
    let mut change = json!({ "id": c.id, "start": c.start.saturating_sub(by) });
    if c.locked {
        change["locked"] = json!(false);
    }
    let over = by.saturating_sub(c.start);
    if over == 0 {
        return Some(change);
    }
    // It would begin before the session does, so it loses that much of its front.
    let shown = shown_length(c, rate, own);
    if over >= shown {
        return None;
    }
    let mut cut = c.clone();
    cut_front(&mut cut, over, shown);
    let in_file = (over as f64 * own / rate / ratio_of(c)).round() as u64;
    match &mut cut.looped {
        Some(l) => {
            let region = c.source_out.saturating_sub(c.source_in).max(1);
            l.phase = (l.phase + in_file) % region;
            change["looped"] = json!(l);
        }
        None => change["source_in"] = json!(c.source_in + in_file),
    }
    change["fade_in"] = json!(cut.fade_in);
    change["fade_out"] = json!(cut.fade_out);
    let mut effects = Vec::new();
    for e in &cut.envelopes {
        use super::model::EnvelopeTarget as To;
        match &e.target {
            _ if e.points.is_empty() => {}
            To::Volume => change["volume"] = json!(e.points),
            To::Pan => change["pan"] = json!(e.points),
            To::EffectParam { slot_id, param } => {
                effects.push(json!({ "slot_id": slot_id, "param": param, "points": e.points }));
            }
            To::Space { .. } => {}
        }
    }
    if !effects.is_empty() {
        change["effect_points"] = json!(effects);
    }
    match (&c.spectral_mask, &cut.spectral_mask) {
        (Some(_), Some(m)) => change["spectral_mask"] = json!(m),
        (Some(_), None) => change["clear_spectral_mask"] = json!(true),
        _ => {}
    }
    Some(change)
}

/// The question's title.
pub const TITLE: &str = "Move clips to their exact start?";

/// The question, in words.
pub fn question(clips: usize, seconds: f64) -> String {
    let ms = (seconds * 1000.0).round();
    let body = if clips == 1 {
        format!("1 clip plays AAC audio (an M4A or video file) {ms} ms late. It sounds as it always did. Move it to where it belongs?")
    } else {
        format!("{clips} clips play AAC audio (M4A or video files) up to {ms} ms late. They sound as they always did. Move them to where they belong?")
    };
    format!("This session is from an older version. {body} You can undo it.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::model::{ChannelLayout, ClipLoop, ClipStretch, Track};
    use crate::session::ops::{apply, Op};

    fn clip(m: Id, start: u64, from: u64, to: u64) -> Clip {
        serde_json::from_value(json!({
            "id": uuid::Uuid::new_v4(), "name": "c", "media_id": m, "start": start,
            "source_in": from, "source_out": to, "gain_db": 0.0, "muted": false, "locked": false,
            "color": null, "envelopes": [], "effects": crate::session::model::EffectChain::default(),
            "fade_in": crate::session::model::Fade::default(),
            "fade_out": crate::session::model::Fade::default(),
        }))
        .unwrap()
    }

    /// An older session at 48 kHz with one 44.1 kHz file, and its clips.
    fn old(d: &tempfile::TempDir, make: impl Fn(Id) -> Vec<Clip>) -> Session {
        let path = d.path().join("a.m4a");
        std::fs::write(&path, b"x").unwrap();
        let id = uuid::Uuid::new_v4();
        let mut s = Session::new("Old", 48_000);
        s.sound_starts = None;
        s.media.push(MediaRef {
            id,
            path,
            relative_path: None,
            sample_rate: 44_100,
            channels: 2,
            length: 441_000,
            stream: None,
        });
        let mut t = Track::new("T", ChannelLayout::Stereo);
        t.clips = make(id);
        s.tracks.push(t);
        s
    }

    fn run(s: &mut Session, ops: Vec<Value>) {
        for op in ops {
            let op: Op = serde_json::from_value(op).unwrap();
            apply(s, &op).unwrap();
        }
    }

    #[test]
    fn an_old_session_sounds_as_it_did_and_can_be_put_right() {
        let d = tempfile::tempdir().unwrap();
        let mut s = old(&d, |m| {
            vec![clip(m, 0, 0, 44_100), clip(m, 96_000, 88_200, 132_300)]
        });
        s.tracks[0].clips[1].locked = true;
        settle_with(&mut s, &|_| 441);
        let c = &s.tracks[0].clips;
        // The first began in the delay: 441 of 44100 is 480 of 48000.
        assert_eq!(
            (c[0].start, c[0].source_in, c[0].source_out),
            (480, 0, 43_659)
        );
        assert_eq!(
            (c[1].start, c[1].source_in, c[1].source_out),
            (96_000, 87_759, 131_859)
        );
        assert_eq!(s.media[0].length, 440_559);
        assert_eq!(late(&s), Some((2, 0.01)));

        // Opened again after a save nothing more changes, and it is asked again until answered.
        let before = s.clone();
        settle_with(&mut s, &|_| 441);
        assert_eq!(s, before);

        let ops = answer_ops(&s, true);
        run(&mut s, ops);
        let c = &s.tracks[0].clips;
        assert_eq!((c[0].start, c[0].source_in), (0, 0));
        assert_eq!((c[1].start, c[1].locked), (95_520, true));
        assert_eq!(late(&s), None);
    }

    #[test]
    fn leaving_them_only_ends_the_question() {
        let d = tempfile::tempdir().unwrap();
        let mut s = old(&d, |m| vec![clip(m, 0, 0, 44_100)]);
        settle_with(&mut s, &|_| 441);
        let tracks = s.tracks.clone();
        let ops = answer_ops(&s, false);
        run(&mut s, ops);
        assert_eq!(s.tracks, tracks);
        assert_eq!(late(&s), None);
    }

    #[test]
    fn a_new_session_and_other_files_are_left_alone() {
        let d = tempfile::tempdir().unwrap();
        let mut s = old(&d, |m| vec![clip(m, 0, 0, 44_100)]);
        s.sound_starts = Some(SoundStarts::default());
        let before = s.clone();
        settle_with(&mut s, &|_| 441);
        assert_eq!(s, before);
        s.sound_starts = None;
        settle_with(&mut s, &|_| 0);
        assert_eq!(s, before);
    }

    #[test]
    fn a_file_that_is_away_waits() {
        let d = tempfile::tempdir().unwrap();
        let mut s = old(&d, |m| vec![clip(m, 0, 0, 44_100)]);
        let path = s.media[0].path.clone();
        std::fs::remove_file(&path).unwrap();
        settle_with(&mut s, &|_| 441);
        assert_eq!(s.tracks[0].clips[0].source_out, 44_100);
        assert_eq!(late(&s), None);
        std::fs::write(&path, b"x").unwrap();
        settle_with(&mut s, &|_| 441);
        assert_eq!(s.tracks[0].clips[0].source_out, 43_659);
        assert_eq!(late(&s), Some((1, 0.01)));
    }

    #[test]
    fn stretched_looped_and_backwards_clips() {
        let d = tempfile::tempdir().unwrap();
        let mut s = old(&d, |m| {
            let mut stretched = clip(m, 0, 0, 44_100);
            stretched.stretch = Some(ClipStretch {
                ratio: 2.0,
                ..Default::default()
            });
            let mut looped = clip(m, 0, 0, 44_100);
            looped.looped = Some(ClipLoop {
                length: 200_000,
                phase: 1000,
            });
            let mut back = clip(m, 0, 430_000, 441_000);
            back.reversed = true;
            vec![stretched, looped, back]
        });
        settle_with(&mut s, &|_| 441);
        let c = &s.tracks[0].clips;
        assert_eq!((c[0].start, c[0].source_in), (960, 0));
        let l = c[1].looped.unwrap();
        assert_eq!((c[1].start, l.phase, l.length), (0, 559, 200_000));
        assert_eq!((c[2].source_in, c[2].source_out), (430_000, 440_559));
        // A looped clip at the start of the session loses its front instead.
        let ops = answer_ops(&s, true);
        run(&mut s, ops);
        let c = &s.tracks[0].clips;
        assert_eq!(c[0].start, 0);
        let l = c[1].looped.unwrap();
        assert_eq!((c[1].start, l.phase, l.length), (0, 1000, 199_520));
        assert_eq!(c[2].start, 0);
    }

    #[test]
    fn what_is_on_a_clip_stays_at_its_moment() {
        let d = tempfile::tempdir().unwrap();
        let mut s = old(&d, |m| {
            let mut c = clip(m, 0, 0, 44_100);
            c.fade_in.length = 4800;
            c.envelopes = serde_json::from_value(json!([{
                "id": uuid::Uuid::new_v4(), "target": { "type": "volume" }, "enabled": true,
                "points": [
                    { "position": 0, "value": 0.0, "curve": "linear" },
                    { "position": 4800, "value": -10.0, "curve": "linear" }
                ]
            }]))
            .unwrap();
            vec![c]
        });
        settle_with(&mut s, &|_| 441);
        let c = &s.tracks[0].clips[0];
        assert_eq!(c.fade_in.length, 4320);
        let p = &c.envelopes[0].points;
        assert_eq!((p[0].position, p[0].value), (0, -1.0));
        assert_eq!((p[1].position, p[1].value), (4320, -10.0));
    }
}
