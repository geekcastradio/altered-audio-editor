// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What was played on a MIDI keyboard, made into clips: the sustain pedal, the moment of each key
//! against the moving playhead, and where the notes go on the track.

use crate::midi_edit::{self, Clip, Note};
use crate::tempo_map::{bar_at, bar_start, seconds_to_beats, Tempo};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// A key pressed or let go. `velocity` is 1 to 127 when pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub on: bool,
    pub pitch: u8,
    pub velocity: u8,
}

/// One keyboard's sustain pedal: keys let go while it is down sound until it comes up.
#[derive(Debug, Default)]
pub struct Pedal {
    down: bool,
    /// Keys under a finger, and keys only the pedal still holds.
    pressed: BTreeSet<u8>,
    held: BTreeSet<u8>,
}

fn off(pitch: u8) -> Key {
    Key {
        on: false,
        pitch,
        velocity: 0,
    }
}

impl Pedal {
    /// A key moved: what sounds because of it.
    pub fn key(&mut self, k: Key) -> Vec<Key> {
        if k.on {
            // The same key again ends its earlier sound first.
            let again = self.held.remove(&k.pitch) | !self.pressed.insert(k.pitch);
            return again.then(|| off(k.pitch)).into_iter().chain([k]).collect();
        }
        if !self.pressed.remove(&k.pitch) {
            return Vec::new();
        }
        if self.down {
            self.held.insert(k.pitch);
            return Vec::new();
        }
        vec![k]
    }

    /// The pedal went down or up: the notes that end.
    pub fn pedal(&mut self, down: bool) -> Vec<Key> {
        self.down = down;
        if down {
            return Vec::new();
        }
        std::mem::take(&mut self.held)
            .into_iter()
            .map(off)
            .collect()
    }
}

/// A note as it was played, in seconds of the session.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Played {
    pub pitch: u8,
    pub velocity: u8,
    pub from: f64,
    pub to: f64,
}

/// Where the playhead was at which moment, told now and then. The device reports it in steps, so
/// the steps are evened out over the take.
#[derive(Debug, Default)]
pub struct Clock {
    /// From this moment on, the playhead is this far ahead of the clock: a sum and a count.
    runs: Vec<(f64, f64, u32)>,
}

/// A step larger than this is a jump of the playhead.
const JUMP: f64 = 0.15;

impl Clock {
    /// The playhead is at `position` seconds at the moment `now`.
    pub fn tell(&mut self, now: f64, position: f64) {
        let ahead = position - now;
        match self.runs.last_mut() {
            Some((_, sum, n)) if (*sum / f64::from(*n) - ahead).abs() < JUMP => {
                *sum += ahead;
                *n += 1;
            }
            _ => self.runs.push((now, ahead, 1)),
        }
    }

    /// Where the playhead was at the moment `t`. None when it never moved.
    pub fn at(&self, t: f64) -> Option<f64> {
        let run = self.runs.iter().rev().find(|r| r.0 <= t);
        let (_, sum, n) = run.or(self.runs.first())?;
        Some(t + sum / f64::from(*n))
    }
}

/// Pairs keys pressed with keys let go. Each comes with its place in the session; keys still down
/// at the end stop there.
pub fn notes(keys: &[(f64, Key)], end: f64) -> Vec<Played> {
    let mut open: HashMap<u8, usize> = HashMap::new();
    let mut out: Vec<Played> = Vec::new();
    for (at, k) in keys {
        if let Some(i) = open.remove(&k.pitch) {
            out[i].to = at.max(out[i].from);
        }
        if k.on {
            open.insert(k.pitch, out.len());
            out.push(Played {
                pitch: k.pitch,
                velocity: k.velocity,
                from: *at,
                to: end.max(*at),
            });
        }
    }
    out
}

/// A key pressed this much before the start still belongs to the take: people play ahead of a beat.
const EARLY: f64 = 0.15;

/// The shortest note kept, in beats.
const SHORTEST: f64 = 1.0 / 64.0;

/// Puts what was played between `from` and `to` (seconds) on a track with `clips`. Notes that all
/// lie in one clip join it; else they get a clip of their own, made of whole bars.
pub fn place(
    clips: &[Clip],
    played: &[Played],
    (from, to): (f64, f64),
    tempo: &Tempo,
    id: &str,
    name: &str,
) -> Option<Vec<Clip>> {
    let beat = |s: f64| seconds_to_beats(tempo, s);
    // In beats of the session: start, end, note.
    let kept: Vec<(f64, f64, &Played)> = played
        .iter()
        .filter(|n| n.from >= from - EARLY && n.from < to && n.to > from)
        .map(|n| {
            let a = beat(n.from.max(from));
            (a, beat(n.to.min(to)).max(a + SHORTEST), n)
        })
        .collect();
    let first = kept.iter().map(|k| k.0).fold(f64::INFINITY, f64::min);
    let last = kept.iter().map(|k| k.0).fold(f64::NEG_INFINITY, f64::max);
    let end = kept.iter().map(|k| k.1).fold(f64::NEG_INFINITY, f64::max);
    if kept.is_empty() {
        return None;
    }
    let mut all = clips.to_vec();
    let holds = |c: &Clip| {
        c.muted != Some(true) && c.start <= first && last < c.start + c.length && {
            // A note may ring a little past the end, and is cut there.
            end <= c.start + c.length + 1.0
        }
    };
    let i = match all.iter().position(holds) {
        Some(i) => i,
        None => {
            let start = bar_start(tempo, bar_at(tempo, first.max(0.0)).bar);
            let bar = bar_at(tempo, (end - 1e-6).max(0.0)).bar;
            let mut c = midi_edit::new_clip(id, start, tempo, name);
            c.start = start;
            c.length = bar_start(tempo, bar + 1.0) - start;
            all.push(c);
            all.len() - 1
        }
    };
    let c = &mut all[i];
    c.notes.extend(kept.iter().map(|(a, b, n)| Note {
        pitch: f64::from(n.pitch),
        velocity: f64::from(n.velocity.clamp(1, 127)),
        start: a - c.start,
        length: b.min(c.start + c.length) - a,
    }));
    c.notes = midi_edit::sort_notes(&c.notes);
    Some(midi_edit::sorted(&all))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(on: bool, pitch: u8) -> Key {
        Key {
            on,
            pitch,
            velocity: if on { 90 } else { 0 },
        }
    }

    fn tempo() -> Tempo {
        Tempo {
            bpm: 120.0,
            beats_per_bar: 4.0,
            beat_unit: None,
            changes: None,
        }
    }

    #[test]
    fn the_pedal_holds_what_is_let_go() {
        let mut p = Pedal::default();
        assert_eq!(p.key(key(true, 60)), [key(true, 60)]);
        assert!(p.pedal(true).is_empty());
        assert!(p.key(key(false, 60)).is_empty());
        // The same key again starts over.
        assert_eq!(p.key(key(true, 60)), [key(false, 60), key(true, 60)]);
        assert_eq!(p.key(key(true, 64)), [key(true, 64)]);
        assert!(p.key(key(false, 64)).is_empty());
        // The key under the finger goes on when the pedal comes up.
        assert_eq!(p.pedal(false), [key(false, 64)]);
        assert_eq!(p.key(key(false, 60)), [key(false, 60)]);
        // A key that was down before listening began.
        assert!(p.key(key(false, 40)).is_empty());
    }

    #[test]
    fn the_clock_evens_out_steps_and_follows_jumps() {
        let mut c = Clock::default();
        assert_eq!(c.at(1.0), None);
        // The playhead really is 5 seconds ahead, told in steps of 10 ms.
        for k in 0..100 {
            let now = f64::from(k) * 0.0137;
            c.tell(now, ((now + 5.0) * 100.0).floor() / 100.0 + 0.005);
        }
        assert!((c.at(0.5).unwrap() - 5.5).abs() < 0.002);
        c.tell(2.0, 1.0);
        assert!((c.at(2.5).unwrap() - 1.5).abs() < 1e-9);
        assert!((c.at(1.0).unwrap() - 6.0).abs() < 0.002);
    }

    #[test]
    fn notes_pair_up_and_the_last_ends_with_the_take() {
        let got = notes(
            &[
                (0.0, key(true, 60)),
                (0.5, key(true, 64)),
                (1.0, key(false, 60)),
            ],
            3.0,
        );
        let ends: Vec<_> = got.iter().map(|n| (n.pitch, n.from, n.to)).collect();
        assert_eq!(ends, [(60, 0.0, 1.0), (64, 0.5, 3.0)]);
    }

    #[test]
    fn a_take_gets_a_clip_of_whole_bars_and_a_second_one_joins_it() {
        let t = tempo();
        let n = |pitch, from, to| Played {
            pitch,
            velocity: 100,
            from,
            to,
        };
        // 120 to the minute: a bar is 2 seconds. The first key came a little early.
        let first = [n(60, 1.9, 2.5), n(62, 4.5, 5.0), n(1, 1.0, 1.2)];
        let one = place(&[], &first, (2.0, 60.0), &t, "a", "Keys").unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].start, one[0].length), (4.0, 8.0));
        let notes: Vec<_> = one[0].notes.iter().map(|n| (n.start, n.length)).collect();
        assert_eq!(notes, [(0.0, 1.0), (5.0, 1.0)]);
        let two = place(&one, &[n(65, 3.0, 9.0)], (2.0, 6.0), &t, "b", "Keys").unwrap();
        assert_eq!(two.len(), 1, "it joins the clip that is there");
        assert_eq!(two[0].notes.len(), 3);
        let more = place(&two, &[n(65, 7.0, 7.5)], (0.0, 9.0), &t, "b", "Keys").unwrap();
        assert_eq!(more.len(), 2);
        assert!(place(&two, &[], (0.0, 9.0), &t, "b", "Keys").is_none());
    }
}
