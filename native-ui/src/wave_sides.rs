// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Working on one side of a stereo file in the Waveform editor: with the left or the right
//! switched off (its badge beside the level scale, or Edit > Activate Left or Right Channel) an
//! edit reaches only the side still on. The rules are those of `wave-channels.ts`.

use crate::shell::{r, Scene, View};
use crate::sound::{mix_into, Source};
use crate::waveedit::WaveDoc;
use egui::{Pos2, Rect};
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Mutex;

/// Where each side of a file comes from after an edit: the edited audio or the audio before it,
/// and which side of that.
pub(crate) type Take = [(bool, usize); 2];

/// A label with the side it reached, kept once for each.
fn sided(label: &'static str, side: usize) -> &'static str {
    static KEPT: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let name = format!("{label} ({} Channel)", ["Left", "Right"][side]);
    let Ok(mut kept) = KEPT.lock() else {
        return label;
    };
    if let Some(s) = kept.get(name.as_str()) {
        return s;
    }
    let s: &'static str = Box::leak(name.into_boxed_str());
    kept.insert(s);
    s
}

/// The file as it was before an edit that is to reach some sides only.
pub(crate) struct Before {
    sources: Vec<Source>,
    length: u64,
    take: Take,
}

impl Before {
    /// Puts the sides that were not to change back as they were. An edit that changed the length
    /// reached both sides, so it is left. True when anything was put back.
    pub(crate) fn put_back(&self, doc: &mut WaveDoc) -> bool {
        if doc.length() != self.length {
            return false;
        }
        let mut at = 0;
        let mut scratch = Vec::new();
        let mut old = Vec::new();
        doc.bake(0, self.length, false, &mut |new, _| {
            old.clear();
            old.resize(new.len(), 0.0);
            mix_into(&self.sources, at, &mut old, &mut scratch, false);
            at += new.len() as u64 / 2;
            let mut out = Vec::with_capacity(new.len());
            for (n, o) in new.as_chunks::<2>().0.iter().zip(old.as_chunks::<2>().0) {
                for (after, side) in self.take {
                    out.push(if after { n[side] } else { o[side] });
                }
            }
            out
        })
        .is_some()
    }
}

impl View {
    /// The one side that is on, when the other is off.
    pub(crate) fn one_side(&self) -> Option<usize> {
        if self.wave_doc.as_ref()?.channels < 2 {
            return None;
        }
        match self.spectrum.sides {
            [true, false] => Some(0),
            [false, true] => Some(1),
            _ => None,
        }
    }

    /// The file before an edit, when the edit is to reach some sides only.
    pub(crate) fn before_sides(&self) -> Option<Before> {
        let one = self.one_side();
        let take = match (self.spectrum.taking, one) {
            (Some(t), _) => t,
            (None, Some(k)) => [(k == 0, 0), (k == 1, 1)],
            (None, None) => return None,
        };
        let doc = self.wave_doc.as_ref()?;
        Some(Before {
            sources: doc.clip_sources(),
            length: doc.length(),
            take,
        })
    }

    pub(crate) fn side_label(&self, label: &'static str) -> &'static str {
        self.one_side().map_or(label, |k| sided(label, k))
    }

    /// Edit > Activate Left or Right Channel: that side alone, or both again.
    pub(crate) fn solo_side(&mut self, side: usize) {
        let only = [side == 0, side == 1];
        self.spectrum.sides = if self.spectrum.sides == only {
            [true; 2]
        } else {
            only
        };
    }

    /// A press on the L or R badge beside the level scale turns that side on or off.
    pub(crate) fn side_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.scene != Scene::Waveform || self.wave.channels != 2 || self.wave_doc.is_none() {
            return false;
        }
        let Some(side) = self
            .side_badges(w, h)
            .iter()
            .position(|b| b.expand(3.0).contains(at))
        else {
            return false;
        };
        let mut next = self.spectrum.sides;
        next[side] = !next[side];
        if next == [false; 2] {
            next[1 - side] = true;
        }
        self.spectrum.sides = next;
        true
    }

    fn side_badges(&self, w: f32, h: f32) -> [Rect; 2] {
        let (x0, width, top, bottom) = self.wave_box(w, h);
        let x = x0 + width as f32 + 14.0;
        let second = top + (bottom - top - 1.0) - ((bottom - top - 1.0) / 2.0).floor() + 1.0;
        [top, second].map(|y| r(x, y + 4.0, x + 16.0, y + 20.0))
    }

    /// Paste onto one side, or a copy of one side: over the audio, the file staying as long as it
    /// is. None when this is an ordinary paste.
    pub(crate) fn paste_on_side(&mut self, board: &Value) -> Option<bool> {
        let one = self.one_side();
        let from = self.spectrum.board_side;
        let doc = self.wave_doc.as_ref()?;
        if doc.channels < 2 || (one.is_none() && from.is_none()) {
            return None;
        }
        let at = match self.doc_range() {
            Some((a, _)) => a,
            None => (f64::from(self.playhead) * f64::from(doc.rate)).round() as u64,
        };
        let long = board.get("length").and_then(Value::as_f64).unwrap_or(0.0) as u64;
        let end = (at + long).min(doc.length());
        if end <= at {
            return Some(false);
        }
        self.spectrum.taking = Some([0, 1].map(|k| match one {
            Some(on) if on != k => (false, k),
            _ => (true, from.unwrap_or(k)),
        }));
        let board = board.clone();
        let done = self.edit_doc("Paste", |d| {
            let before = d.silence(at, end)?;
            let mixed = d.edit(|doc, id| {
                crate::wave_edit::mix_paste_at(doc, &board, at as f64, 0.0, id).map(|(op, _)| op)
            });
            // What hung over the end is cut off, so the file keeps its length.
            if mixed.is_none() {
                d.doc = before;
                return None;
            }
            if let Some(over) = (d.length() > end).then(|| d.length()) {
                let was = crate::wave_edit::session_end(&before) as u64;
                if over > was {
                    d.delete(was, over);
                }
            }
            Some(before)
        });
        self.spectrum.taking = None;
        if done {
            self.selection = Some((at as f64, end as f64));
        }
        Some(done)
    }

    /// Paste of audio copied from another file: its sound is put in as it is.
    pub(crate) fn paste_from_elsewhere(
        &mut self,
        board: &Value,
        from: &crate::audio::Audio,
    ) -> bool {
        let Some(doc) = self.wave_doc.as_ref() else {
            return false;
        };
        let mut other = WaveDoc::new("Copied", from.clone(), doc.rate, 2);
        let whole = other.length();
        if other.paste(board, 0).is_none() {
            return false;
        }
        let long = other.length().saturating_sub(whole);
        let mut sink = crate::audio::Sink::new(doc.rate);
        let sources = other.clip_sources();
        let (mut at, mut scratch) = (0, Vec::new());
        let mut buf = vec![0.0f32; 65_536 * 2];
        while at < long {
            let n = (long - at).min(65_536) as usize;
            let piece = &mut buf[..n * 2];
            piece.fill(0.0);
            mix_into(&sources, at, piece, &mut scratch, false);
            if sink.push(piece).is_err() {
                return false;
            }
            at += n as u64;
        }
        let Ok(add) = sink.finish() else { return false };
        let over = self.doc_range();
        let playhead = (f64::from(self.playhead) * f64::from(doc.rate)).round() as u64;
        let Some(doc) = self.wave_doc.as_mut() else {
            return false;
        };
        let was = doc.clone();
        if let Some((a, b)) = over {
            doc.delete(a, b);
        }
        let at = over.map_or(playhead, |r| r.0).min(doc.length());
        if doc.insert_audio(at, &add).is_none() {
            *doc = was;
            return false;
        }
        let (after, src_after) = (doc.doc.clone(), doc.source.clone());
        self.refresh_wave();
        self.record(crate::edits::Edit::Doc {
            before: was.doc,
            after,
            src_before: Some(was.source),
            src_after: Some(src_after),
            label: "Paste",
        });
        self.selection = Some((at as f64, (at + long) as f64));
        self.chosen = Some("Paste".into());
        true
    }
}
