// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Builds a session from an `.aaf` file, the exchange format video editors hand sound over in.
//! Written from the public object and storage specifications (AMWA AAF).
//!
//! The file is a storage inside a file, holding objects made of numbered properties. A composition
//! has slots (tracks); a slot has a sequence of clips, gaps and transitions; a clip points at another
//! object, and following those pointers ends at a description of a file on disk or at sound kept in
//! the file itself. Audio tracks, clips, gain (still or moving), fades, crossfades and markers come
//! across. Sound kept inside is written into a folder next to the file (`<name> media`).
//!
//! Lengths of the files themselves are not believed: some programs write them in pictures and not in
//! samples. The file on disk says how long it is.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::otio_import::{note, samples, url_to_path, OtioError, OtioImported, OtioReport};
use crate::rpp_import::media_for;
use crate::session::model::{
    new_id, ChannelLayout, ChannelMix, ChannelSend, Clip, Envelope, EnvelopeCurve, EnvelopePoint,
    EnvelopeTarget, Fade, Id, Marker, MarkerKind, Session, Track,
};

type Store = cfb::CompoundFile<fs::File>;

/// The most a single unpacked audio file may be, so a crafted file cannot fill the disk.
const MAX_AUDIO_BYTES: u64 = 4 << 30;
/// The most one property list may be.
const MAX_PROPERTIES: u64 = 64 << 20;
/// How many objects are read, and how deep they or the pointers between them may go.
const MAX_OBJECTS: usize = 400_000;
const MAX_DEPTH: usize = 24;

/// Class numbers: the byte that differs in the standard classes' ids.
mod class {
    pub const FILLER: u8 = 0x09;
    pub const OPERATION: u8 = 0x0a;
    pub const NESTED: u8 = 0x0b;
    pub const SELECTOR: u8 = 0x0e;
    pub const SEQUENCE: u8 = 0x0f;
    pub const SOURCE_CLIP: u8 = 0x11;
    pub const TRANSITION: u8 = 0x17;
    pub const COMPOSITION: u8 = 0x35;
    pub const SOURCE_MOB: u8 = 0x37;
}

/// Property numbers.
mod pid {
    pub const DATA_DEFINITION: u16 = 0x0201;
    pub const LENGTH: u16 = 0x0202;
    pub const CHOICES: u16 = 0x0501;
    pub const POSITION: u16 = 0x0601;
    pub const COMMENT: u16 = 0x0602;
    pub const OPERATION: u16 = 0x0b01;
    pub const INPUTS: u16 = 0x0b02;
    pub const PARAMETERS: u16 = 0x0b03;
    pub const NESTED_SLOTS: u16 = 0x0c01;
    pub const SELECTED: u16 = 0x0f01;
    pub const COMPONENTS: u16 = 0x1001;
    pub const SOURCE_ID: u16 = 0x1101;
    pub const SOURCE_SLOT: u16 = 0x1102;
    pub const START: u16 = 0x1201;
    pub const FADE_IN: u16 = 0x1202;
    pub const FADE_OUT: u16 = 0x1204;
    pub const MOBS: u16 = 0x1901;
    pub const ESSENCE: u16 = 0x1902;
    pub const POINT_VALUE: u16 = 0x1a02;
    pub const POINT_TIME: u16 = 0x1a03;
    pub const ESSENCE_MOB: u16 = 0x2701;
    pub const ESSENCE_STREAM: u16 = 0x2702;
    pub const LOCATORS: u16 = 0x2f01;
    pub const SAMPLE_RATE: u16 = 0x3001;
    pub const CONTENT: u16 = 0x3b03;
    pub const DICTIONARY: u16 = 0x3b04;
    pub const BITS: u16 = 0x3d01;
    pub const AUDIO_RATE: u16 = 0x3d03;
    pub const CHANNELS: u16 = 0x3d07;
    pub const URL: u16 = 0x4001;
    pub const MOB_ID: u16 = 0x4401;
    pub const NAME: u16 = 0x4402;
    pub const SLOTS: u16 = 0x4403;
    pub const USAGE: u16 = 0x4408;
    pub const DESCRIPTION: u16 = 0x4701;
    pub const SLOT_ID: u16 = 0x4801;
    pub const SLOT_NAME: u16 = 0x4802;
    pub const SEGMENT: u16 = 0x4803;
    pub const TRACK_NUMBER: u16 = 0x4804;
    pub const EVENT_RATE: u16 = 0x4901;
    pub const EDIT_RATE: u16 = 0x4b01;
    pub const ORIGIN: u16 = 0x4b02;
    pub const PARAMETER: u16 = 0x4c01;
    pub const CONSTANT: u16 = 0x4d01;
    pub const POINTS: u16 = 0x4e02;
}

/// The two names sound goes by, as stored.
const SOUND: [[u8; 16]; 2] = [
    [2, 2, 3, 1, 0, 2, 0, 0, 6, 0x0e, 0x2b, 0x34, 4, 1, 1, 1],
    [
        0xe1, 0xeb, 0xe1, 0x78, 0xef, 0x6c, 0xd2, 0x11, 0x80, 0x7d, 0x00, 0x60, 0x08, 0x14, 0x3e,
        0x6f,
    ],
];
/// The effect that puts single channels back together into one clip.
const COMBINER: [u8; 16] = [
    0x7a, 0xdd, 0x46, 0x6b, 0x2d, 0x13, 0x56, 0x48, 0xab, 0x21, 0x8b, 0x75, 0x1d, 0x84, 0x62, 0xec,
];
/// The settings a gain effect keeps its level in, as a factor.
const LEVELS: [[u8; 16]; 2] = [
    [
        0x21, 0x23, 0x96, 0xe4, 0x67, 0x22, 0xd3, 0x11, 0x8a, 0x4c, 0x00, 0x50, 0x04, 0x0e, 0xf7,
        0xd2,
    ],
    [
        0x20, 0x23, 0x96, 0xe4, 0x67, 0x22, 0xd3, 0x11, 0x8a, 0x4c, 0x00, 0x50, 0x04, 0x0e, 0xf7,
        0xd2,
    ],
];

fn broken(what: &str) -> OtioError {
    OtioError::Parse(format!("This AAF file could not be read ({what})."))
}

/// One object: its class, its properties, and where it is kept.
#[derive(Debug, Default)]
struct Obj {
    class: u8,
    at: String,
    props: HashMap<u16, Vec<u8>>,
    /// Objects it holds, by property.
    held: HashMap<u16, Vec<Obj>>,
}

fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

impl Obj {
    fn all(&self, p: u16) -> &[Obj] {
        self.held.get(&p).map_or(&[], Vec::as_slice)
    }

    fn one(&self, p: u16) -> Option<&Obj> {
        self.all(p).first()
    }

    fn text(&self, p: u16) -> String {
        self.props.get(&p).map_or_else(String::new, |b| utf16(b))
    }

    fn whole(&self, p: u16) -> Option<i64> {
        let b = self.props.get(&p)?;
        Some(match b.len() {
            8 => i64::from_le_bytes(b.as_slice().try_into().ok()?),
            4 => i64::from(u32::from_le_bytes(b.as_slice().try_into().ok()?)),
            2 => i64::from(u16::from_le_bytes(b.as_slice().try_into().ok()?)),
            _ => return None,
        })
    }

    fn ratio(&self, p: u16) -> Option<f64> {
        ratio(self.props.get(&p)?)
    }

    /// The name of what a weak reference points at: its last 16 bytes.
    fn points_at(&self, p: u16) -> Option<[u8; 16]> {
        let b = self.props.get(&p)?;
        b.get(b.len().checked_sub(16)?..)?.try_into().ok()
    }

    fn is_sound(&self) -> bool {
        self.points_at(pid::DATA_DEFINITION)
            .is_some_and(|d| SOUND.contains(&d))
    }
}

/// Two whole numbers, one over the other.
fn ratio(b: &[u8]) -> Option<f64> {
    let n = i32::from_le_bytes(b.get(..4)?.try_into().ok()?);
    let d = i32::from_le_bytes(b.get(4..8)?.try_into().ok()?);
    (d != 0).then(|| f64::from(n) / f64::from(d))
}

/// A value that carries its own type in front: a byte order and 16 bytes of type.
fn typed_ratio(b: &[u8]) -> Option<f64> {
    if b.len() == 8 {
        return ratio(b);
    }
    ratio(b.get(17..)?)
}

struct Reader {
    store: Store,
    left: usize,
}

impl Reader {
    fn bytes(&mut self, path: &str, most: u64) -> Option<Vec<u8>> {
        let s = self.store.open_stream(path).ok()?;
        let mut out = Vec::new();
        s.take(most).read_to_end(&mut out).ok()?;
        Some(out)
    }

    /// Reads the object kept at `path` and what it holds.
    fn object(&mut self, path: &str, depth: usize) -> Result<Obj, OtioError> {
        if depth > MAX_DEPTH {
            return Err(broken("it goes too deep"));
        }
        self.left = self
            .left
            .checked_sub(1)
            .ok_or_else(|| broken("it has too many parts"))?;
        let mut o = Obj {
            at: path.to_string(),
            ..Obj::default()
        };
        if let Ok(e) = self.store.entry(path) {
            let id = e.clsid().as_bytes();
            // 0d010101-0101-XX00-060e-2b3402060101
            if id[..6] == [0x0d, 1, 1, 1, 1, 1] && id[8..12] == [6, 0x0e, 0x2b, 0x34] {
                o.class = id[6];
            }
        }
        let list = self
            .bytes(&format!("{path}/properties"), MAX_PROPERTIES)
            .ok_or_else(|| broken("a part of it is missing"))?;
        if list.first() != Some(&0x4c) {
            return Err(broken(
                "it is stored in a byte order this app does not read",
            ));
        }
        let count = list
            .get(2..4)
            .map_or(0, |b| usize::from(u16::from_le_bytes([b[0], b[1]])));
        let mut at = 4 + count * 6;
        for i in 0..count {
            let Some(h) = list.get(4 + i * 6..10 + i * 6) else {
                return Err(broken("a list in it is cut short"));
            };
            let word = |n: usize| u16::from_le_bytes([h[n], h[n + 1]]);
            let (p, form, len) = (word(0), word(2), usize::from(word(4)));
            let Some(value) = list.get(at..at + len) else {
                return Err(broken("a list in it is cut short"));
            };
            at += len;
            match form {
                // One object, several in order, several in no order.
                0x22 => {
                    let name = utf16(value);
                    let inner = format!("{path}/{name}");
                    if p != pid::DICTIONARY {
                        let held = self.object(&inner, depth + 1)?;
                        o.held.insert(p, vec![held]);
                    }
                }
                0x32 | 0x3a => {
                    let name = utf16(value);
                    let keys = self.keys(&format!("{path}/{name} index"), form == 0x3a);
                    let mut held = Vec::with_capacity(keys.len().min(4096));
                    for k in keys {
                        held.push(self.object(&format!("{path}/{name}{{{k:x}}}"), depth + 1)?);
                    }
                    o.held.insert(p, held);
                }
                _ => {
                    o.props.insert(p, value.to_vec());
                }
            }
        }
        Ok(o)
    }

    /// The numbers of the objects in a list.
    fn keys(&mut self, path: &str, set: bool) -> Vec<u32> {
        let Some(b) = self.bytes(path, MAX_PROPERTIES) else {
            return Vec::new();
        };
        let word = |at: usize| {
            let w = b.get(at..at + 4)?;
            Some(u32::from_le_bytes(w.try_into().ok()?))
        };
        let count = word(0).unwrap_or(0) as usize;
        let (start, step) = match (set, b.get(14)) {
            (true, Some(key)) => (15, 8 + usize::from(*key)),
            (true, None) => return Vec::new(),
            _ => (12, 4),
        };
        (0..count.min(b.len() / 4))
            .map_while(|i| word(start + i * step))
            .collect()
    }
}

/// A stretch of sound found by following a clip to its file, in seconds.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    /// Where it plays, from the start of what was asked for.
    at: f64,
    length: f64,
    /// The source object the sound is in, and where in it.
    file: [u8; 32],
    from: f64,
    /// The channels of the file, counted from 0.
    channels: Vec<usize>,
    name: String,
    /// Level over the piece as (seconds, factor). One point is a still level.
    level: Vec<(f64, f64)>,
    fade_in: f64,
    fade_out: f64,
}

impl Piece {
    /// The level at `t` seconds.
    fn level_at(&self, t: f64) -> f64 {
        let Some(last) = self.level.last() else {
            return 1.0;
        };
        let Some(next) = self.level.iter().position(|p| p.0 >= t) else {
            return last.1;
        };
        if next == 0 {
            return self.level[0].1;
        }
        let (a, b) = (self.level[next - 1], self.level[next]);
        if b.0 <= a.0 {
            return b.1;
        }
        a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)
    }

    /// Only the part between `from` and `to`, which then counts from `from`.
    fn within(mut self, from: f64, to: f64) -> Option<Self> {
        let end = self.at + self.length;
        let (a, b) = (self.at.max(from), end.min(to));
        if b - a <= 1e-9 {
            return None;
        }
        let (cut, off) = (a - self.at, end - b);
        if cut > 0.0 && self.level.len() > 1 {
            let first = self.level_at(cut);
            self.level.retain(|p| p.0 > cut);
            for p in &mut self.level {
                p.0 -= cut;
            }
            self.level.insert(0, (0.0, first));
        }
        self.at = a - from;
        self.from += cut;
        self.length = b - a;
        self.fade_in = (self.fade_in - cut).max(0.0);
        self.fade_out = (self.fade_out - off).max(0.0);
        Some(self)
    }

    fn louder(&mut self, by: &[(f64, f64)]) {
        match (self.level.len() > 1, by) {
            (_, []) => {}
            (true, [(_, f)]) => self.level.iter_mut().for_each(|p| p.1 *= f),
            (true, _) => {}
            (false, _) => {
                let was = self.level.first().map_or(1.0, |p| p.1);
                let at = self.at;
                self.level = by.iter().map(|p| (p.0 - at, p.1 * was)).collect();
                if by.len() > 1 {
                    let first = self.level_at(0.0);
                    self.level.retain(|p| p.0 > 0.0);
                    self.level.insert(0, (0.0, first));
                }
            }
        }
    }
}

struct Follow<'a> {
    mobs: HashMap<[u8; 32], &'a Obj>,
    left_out: Vec<String>,
    budget: usize,
}

impl<'a> Follow<'a> {
    fn mob_id(o: &Obj, p: u16) -> Option<[u8; 32]> {
        o.props.get(&p)?.as_slice().try_into().ok()
    }

    /// What slot `slot` of an object plays for `length` seconds from `start`.
    fn slot(
        &mut self,
        id: [u8; 32],
        slot: i64,
        start: f64,
        length: f64,
        depth: usize,
    ) -> Vec<Piece> {
        let Some(mob) = self.mobs.get(&id).copied() else {
            return Vec::new();
        };
        let slots = mob.all(pid::SLOTS);
        let found = slots.iter().find(|s| s.whole(pid::SLOT_ID) == Some(slot));
        let Some(s) = found.or_else(|| slots.first().filter(|_| slots.len() == 1)) else {
            return Vec::new();
        };
        let rate = s
            .ratio(pid::EDIT_RATE)
            .filter(|r| *r > 0.0)
            .unwrap_or(48_000.0);
        let from = start + s.whole(pid::ORIGIN).unwrap_or(0) as f64 / rate;
        if mob.class == class::SOURCE_MOB {
            // Among the sound slots, or by the number the track carries.
            let nth = slots
                .iter()
                .filter(|x| x.one(pid::SEGMENT).is_some_and(Obj::is_sound))
                .position(|x| std::ptr::eq(x, s))
                .unwrap_or(0);
            let channel = s
                .whole(pid::TRACK_NUMBER)
                .and_then(|n| usize::try_from(n - 1).ok())
                .unwrap_or(nth);
            return vec![Piece {
                at: 0.0,
                length,
                file: id,
                from: from.max(0.0),
                channels: vec![channel],
                name: mob.text(pid::NAME),
                level: Vec::new(),
                fade_in: 0.0,
                fade_out: 0.0,
            }];
        }
        let Some(seg) = s.one(pid::SEGMENT) else {
            return Vec::new();
        };
        let mut found = self.segment(seg, rate, depth + 1).0;
        let name = mob.text(pid::NAME);
        for p in &mut found {
            if !name.is_empty() && mob.class != class::COMPOSITION {
                p.name.clone_from(&name);
            }
        }
        found
            .into_iter()
            .filter_map(|p| p.within(from, from + length))
            .collect()
    }

    /// The pieces of one segment and how long it is.
    fn segment(&mut self, o: &Obj, rate: f64, depth: usize) -> (Vec<Piece>, f64) {
        let units = |n: Option<i64>| n.unwrap_or(0).max(0) as f64 / rate;
        let length = units(o.whole(pid::LENGTH));
        self.budget = self.budget.saturating_sub(1);
        if depth > MAX_DEPTH || self.budget == 0 {
            return (Vec::new(), length);
        }
        match o.class {
            class::FILLER => (Vec::new(), length),
            class::SOURCE_CLIP => {
                let id = Self::mob_id(o, pid::SOURCE_ID).filter(|i| i.iter().any(|b| *b != 0));
                let Some(id) = id else {
                    return (Vec::new(), length);
                };
                let slot = o.whole(pid::SOURCE_SLOT).unwrap_or(1);
                let start = o.whole(pid::START).unwrap_or(0) as f64 / rate;
                let mut p = self.slot(id, slot, start, length, depth + 1);
                let (a, b) = (units(o.whole(pid::FADE_IN)), units(o.whole(pid::FADE_OUT)));
                if let Some(f) = p.first_mut().filter(|_| a > 0.0) {
                    f.fade_in = a;
                }
                if let Some(l) = p.last_mut().filter(|_| b > 0.0) {
                    l.fade_out = b;
                }
                (p, length)
            }
            class::SEQUENCE => {
                let (mut out, mut at): (Vec<Piece>, f64) = (Vec::new(), 0.0);
                let mut cross = 0.0;
                for c in o.all(pid::COMPONENTS) {
                    if c.class == class::TRANSITION {
                        // What is on both sides of it plays through it.
                        cross = units(c.whole(pid::LENGTH));
                        let edge = at;
                        for p in out.iter_mut().rev().take(4) {
                            if (p.at + p.length - edge).abs() < 0.5 / rate {
                                p.fade_out = cross.min(p.length);
                            }
                        }
                        at = (at - cross).max(0.0);
                        continue;
                    }
                    let (pieces, long) = self.segment(c, rate, depth + 1);
                    for mut p in pieces {
                        if cross > 0.0 && p.at < 0.5 / rate {
                            p.fade_in = cross.min(p.length);
                        }
                        p.at += at;
                        out.push(p);
                    }
                    cross = 0.0;
                    at += long;
                }
                (out, length.max(at))
            }
            class::OPERATION => {
                let inputs = o.all(pid::INPUTS);
                let combines = o.points_at(pid::OPERATION) == Some(COMBINER);
                let mut out: Vec<Piece> = Vec::new();
                for i in inputs.iter().take(if combines { 32 } else { 1 }) {
                    for p in self.segment(i, rate, depth + 1).0 {
                        let same = out.iter_mut().find(|q| {
                            q.file == p.file
                                && (q.at - p.at).abs() < 1e-6
                                && (q.from - p.from).abs() < 1e-6
                        });
                        match same {
                            Some(q) => q.channels.extend(p.channels),
                            None => out.push(p),
                        }
                    }
                }
                let level = o.all(pid::PARAMETERS).iter().find(|p| {
                    p.points_at(pid::PARAMETER)
                        .is_some_and(|d| LEVELS.contains(&d))
                });
                match level {
                    Some(l) => {
                        let by = levels(l, length);
                        out.iter_mut().for_each(|p| p.louder(&by));
                    }
                    None if !combines => note(&mut self.left_out, "effects other than gain"),
                    None => {}
                }
                // An effect can be longer than its input when it changes the speed.
                let out = out
                    .into_iter()
                    .filter_map(|p| p.within(0.0, length))
                    .collect();
                (out, length)
            }
            class::SELECTOR => match o.one(pid::SELECTED) {
                Some(s) => (self.segment(s, rate, depth + 1).0, length),
                None => (Vec::new(), length),
            },
            class::NESTED => match o.all(pid::NESTED_SLOTS).last() {
                Some(s) => (self.segment(s, rate, depth + 1).0, length),
                None => (Vec::new(), length),
            },
            _ => match o.one(pid::CHOICES) {
                Some(s) => (self.segment(s, rate, depth + 1).0, length),
                None => (Vec::new(), length),
            },
        }
    }
}

/// A gain setting over `length` seconds, as (seconds, factor).
fn levels(o: &Obj, length: f64) -> Vec<(f64, f64)> {
    let ok = |v: &f64| v.is_finite() && *v >= 0.0;
    if let Some(v) = o.props.get(&pid::CONSTANT).and_then(|b| typed_ratio(b)) {
        return if ok(&v) { vec![(0.0, v)] } else { Vec::new() };
    }
    let mut out: Vec<(f64, f64)> = o
        .all(pid::POINTS)
        .iter()
        .filter_map(|p| {
            let t = p.ratio(pid::POINT_TIME)?.clamp(0.0, 1.0);
            let v = p
                .props
                .get(&pid::POINT_VALUE)
                .and_then(|b| typed_ratio(b))?;
            ok(&v).then_some((t * length, v))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn db(factor: f64) -> f64 {
    if factor <= 0.0 {
        return -60.0;
    }
    (20.0 * factor.log10()).clamp(-60.0, 24.0)
}

/// The markers of an object's event slots, in seconds.
fn markers(mob: &Obj, rate: u32) -> Vec<Marker> {
    let mut out = Vec::new();
    for s in mob.all(pid::SLOTS) {
        let of = s.ratio(pid::EVENT_RATE).or_else(|| s.ratio(pid::EDIT_RATE));
        let Some(edit) = of.filter(|r| *r > 0.0) else {
            continue;
        };
        let Some(seg) = s.one(pid::SEGMENT) else {
            continue;
        };
        let alone = std::slice::from_ref(seg);
        let events = match seg.all(pid::COMPONENTS) {
            [] => alone,
            more => more,
        };
        for e in events {
            let Some(at) = e.whole(pid::POSITION).filter(|p| *p >= 0) else {
                continue;
            };
            let text = e.text(pid::COMMENT);
            let long = e.whole(pid::LENGTH).unwrap_or(0).max(0) as f64;
            out.push(Marker {
                id: new_id(),
                name: if text.is_empty() {
                    "Marker".into()
                } else {
                    text
                },
                kind: MarkerKind::Cue,
                position: samples(at as f64 / edit, rate),
                // One picture long is how these files write a point.
                duration: if long > 1.0 {
                    samples(long / edit, rate)
                } else {
                    0
                },
                description: String::new(),
                chapter: None,
                contracted_duration: None,
                color: None,
                clip_id: None,
            });
        }
    }
    out.sort_by_key(|m| m.position);
    out
}

/// The composition to open: one marked as the main one, or one no other uses, with the most sound.
fn main_composition(mobs: &[Obj]) -> (Option<&Obj>, usize) {
    fn used(o: &Obj, into: &mut Vec<[u8; 32]>) {
        if let Some(id) = Follow::mob_id(o, pid::SOURCE_ID) {
            into.push(id);
        }
        o.held.values().flatten().for_each(|c| used(c, into));
    }
    let all: Vec<&Obj> = mobs
        .iter()
        .filter(|m| m.class == class::COMPOSITION)
        .collect();
    let mut inside = Vec::new();
    all.iter().for_each(|m| used(m, &mut inside));
    let score = |m: &&Obj| {
        let own = Follow::mob_id(m, pid::MOB_ID);
        let sounds = m
            .all(pid::SLOTS)
            .iter()
            .filter(|s| s.one(pid::SEGMENT).is_some_and(Obj::is_sound))
            .count();
        (
            sounds > 0,
            own.is_some_and(|i| !inside.contains(&i)),
            m.props.contains_key(&pid::USAGE),
            sounds,
        )
    };
    let best = all.iter().copied().max_by_key(score);
    let top = all.iter().filter(|m| score(m).0 && score(m).1).count();
    (best, top.saturating_sub(1))
}

/// Sound kept in the file, written out next to it.
struct Kept<'a> {
    reader: &'a mut Reader,
    /// Where the sound of each source object is.
    streams: HashMap<[u8; 32], String>,
    dir: PathBuf,
}

impl Kept<'_> {
    fn write(&mut self, id: &[u8; 32], mob: &Obj, nth: usize) -> Option<Result<PathBuf, String>> {
        let stream = self.streams.get(id)?.clone();
        Some(self.write_stream(&stream, mob, nth))
    }

    fn write_stream(&mut self, stream: &str, mob: &Obj, nth: usize) -> Result<PathBuf, String> {
        let mut s = self
            .reader
            .store
            .open_stream(stream)
            .map_err(|e| format!("sound kept in the file could not be read ({e})"))?;
        let long = s.len().min(MAX_AUDIO_BYTES);
        let mut head = [0u8; 16];
        let got = s.read(&mut head).unwrap_or(0);
        let head = &head[..got];
        let d = mob.one(pid::DESCRIPTION);
        let (ext, front) = if head.starts_with(b"RIFF") || head.starts_with(b"RF64") {
            ("wav", Vec::new())
        } else if head.starts_with(b"FORM") {
            ("aif", Vec::new())
        } else if head.starts_with(&[6, 0x0e, 0x2b, 0x34]) {
            return Err("sound kept in the file as MXF".into());
        } else {
            let d = d.ok_or("sound kept in the file in an unknown form")?;
            let of = |p: u16| d.whole(p).and_then(|v| u32::try_from(v).ok());
            let rate = d
                .ratio(pid::AUDIO_RATE)
                .or_else(|| d.ratio(pid::SAMPLE_RATE))
                .filter(|r| (8_000.0..=384_000.0).contains(r));
            let (Some(rate), Some(bits), channels) = (
                rate,
                of(pid::BITS).filter(|b| [16, 24, 32].contains(b)),
                of(pid::CHANNELS).unwrap_or(1).clamp(1, 32),
            ) else {
                return Err("sound kept in the file in an unknown form".into());
            };
            ("wav", wav_front(rate.round() as u32, bits, channels, long))
        };
        let clean: String = mob
            .text(pid::NAME)
            .chars()
            .map(|c| {
                if c.is_control() || "\\/:*?\"<>|".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .take(80)
            .collect();
        let clean = clean.trim().trim_matches('.').trim();
        let clean = if clean.is_empty() { "Sound" } else { clean };
        let dest = self.dir.join(format!("{clean} {nth}.{ext}"));
        let size = front.len() as u64 + long;
        // Never written over: the same file opened again uses what is there.
        if fs::metadata(&dest).is_ok_and(|m| m.len() == size) {
            return Ok(dest);
        }
        let fail = |e: std::io::Error| format!("sound kept in the file could not be written ({e})");
        if dest.exists() {
            return Err(format!(
                "sound kept in the file, because {} is already there",
                dest.display()
            ));
        }
        fs::create_dir_all(&self.dir).map_err(fail)?;
        let part = dest.with_extension("part");
        let mut out = std::io::BufWriter::new(fs::File::create(&part).map_err(fail)?);
        out.write_all(&front)
            .and_then(|()| out.write_all(head))
            .and_then(|()| std::io::copy(&mut s.take(long - got as u64), &mut out).map(|_| ()))
            .and_then(|()| out.flush())
            .map_err(fail)?;
        drop(out);
        fs::rename(&part, &dest).map_err(fail)?;
        Ok(dest)
    }
}

/// The start of a WAV file holding `bytes` of plain samples.
fn wav_front(rate: u32, bits: u32, channels: u32, bytes: u64) -> Vec<u8> {
    let size = u32::try_from(bytes).unwrap_or(u32::MAX - 36);
    let frame = channels * bits / 8;
    let mut h = Vec::with_capacity(44);
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&(size.saturating_add(36)).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16u32.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&(channels as u16).to_le_bytes());
    h.extend_from_slice(&rate.to_le_bytes());
    h.extend_from_slice(&(rate * frame).to_le_bytes());
    h.extend_from_slice(&(frame as u16).to_le_bytes());
    h.extend_from_slice(&(bits as u16).to_le_bytes());
    h.extend_from_slice(b"data");
    h.extend_from_slice(&size.to_le_bytes());
    h
}

/// Reads an `.aaf` file and builds a session.
pub fn import(path: &Path) -> Result<OtioImported, OtioError> {
    let name = path.file_stem().map_or_else(
        || "Imported Project".into(),
        |s| s.to_string_lossy().into_owned(),
    );
    let base = path.parent().unwrap_or(Path::new(""));
    let store = cfb::CompoundFile::open(fs::File::open(path)?)
        .map_err(|_| broken("it is not an AAF file"))?;
    let mut reader = Reader {
        store,
        left: MAX_OBJECTS,
    };
    let root = root_header(&mut reader)?;
    let content = reader.object(&root, 0)?;
    let mobs = content.all(pid::MOBS);
    let (comp, others) = main_composition(mobs);
    let comp = comp.ok_or_else(|| {
        OtioError::Parse("This AAF file has no sequence, only a list of files.".into())
    })?;
    let mut report = OtioReport::default();
    if others > 0 {
        note(
            &mut report.left_out,
            &format!(
                "{others} other sequence{}",
                if others == 1 { "" } else { "s" }
            ),
        );
    }
    let mut follow = Follow {
        mobs: mobs
            .iter()
            .filter_map(|m| Some((Follow::mob_id(m, pid::MOB_ID)?, m)))
            .collect(),
        left_out: Vec::new(),
        budget: MAX_OBJECTS,
    };

    let mut lanes: Vec<(String, Vec<Piece>)> = Vec::new();
    for s in comp.all(pid::SLOTS) {
        let Some(seg) = s.one(pid::SEGMENT) else {
            continue;
        };
        if !seg.is_sound() {
            continue;
        }
        let Some(rate) = s.ratio(pid::EDIT_RATE).filter(|r| *r > 0.0) else {
            continue;
        };
        let pieces = follow.segment(seg, rate, 0).0;
        if !pieces.is_empty() {
            let label = s.text(pid::SLOT_NAME);
            let nth = lanes.len() + 1;
            lanes.push((
                if label.is_empty() {
                    format!("Audio {nth}")
                } else {
                    label
                },
                pieces,
            ));
        }
    }
    let by_id = follow.mobs;
    for what in &follow.left_out {
        note(&mut report.left_out, what);
    }

    let mut kept = Kept {
        streams: content
            .all(pid::ESSENCE)
            .iter()
            .filter_map(|e| {
                let id = Follow::mob_id(e, pid::ESSENCE_MOB)?;
                let named = e.props.get(&pid::ESSENCE_STREAM)?;
                // A byte order comes before the name.
                let named = utf16(&named[named.len() % 2..]);
                Some((id, format!("{}/{named}", e.at)))
            })
            .collect(),
        reader: &mut reader,
        dir: base.join(format!("{name} media")),
    };

    // Each file once: its session entry, or nothing when it could not be used.
    let mut session = Session::new(comp_name(comp, &name), 48_000);
    let mut missing: Vec<Id> = Vec::new();
    let mut media: HashMap<[u8; 32], Option<Id>> = HashMap::new();
    let mut paths: HashMap<String, Id> = HashMap::new();
    for p in lanes.iter().flat_map(|l| &l.1) {
        if media.contains_key(&p.file) {
            continue;
        }
        let mob = by_id[&p.file];
        let nth = media.len() + 1;
        let file = match kept.write(&p.file, mob, nth) {
            Some(Ok(f)) => Some(f.to_string_lossy().into_owned()),
            Some(Err(why)) => {
                note(&mut report.left_out, &why);
                None
            }
            None => Some(where_is(mob).unwrap_or_else(|| mob.text(pid::NAME))),
        };
        let id = file.map(|f| {
            *paths.entry(f.clone()).or_insert_with(|| {
                let (m, found) = media_for(&f, base, 48_000, 2, 0);
                let id = m.id;
                if !found {
                    missing.push(id);
                    report.missing_files.push(m.path.clone());
                }
                session.media.push(m);
                id
            })
        });
        media.insert(p.file, id);
    }
    // The session runs at the rate of its files.
    let rate = session
        .media
        .iter()
        .find(|m| !missing.contains(&m.id))
        .map_or(48_000, |m| m.sample_rate.clamp(8_000, 384_000));
    session.sample_rate = rate;

    for (label, pieces) in lanes {
        let mut clips = Vec::new();
        for p in pieces {
            let Some(id) = media[&p.file] else { continue };
            let Some(m) = session.media.iter_mut().find(|m| m.id == id) else {
                continue;
            };
            let source_in = samples(p.from, m.sample_rate);
            let mut source_out = samples(p.from + p.length, m.sample_rate);
            if missing.contains(&id) {
                m.length = m.length.max(source_out);
            } else {
                source_out = source_out.min(m.length);
            }
            if source_out <= source_in {
                continue;
            }
            clips.push(clip_of(&p, id, m.channels, rate, source_in, source_out));
        }
        if clips.is_empty() {
            continue;
        }
        clips.sort_by_key(|c| c.start);
        report.clips += clips.len();
        report.tracks += 1;
        let mut track = Track::new(label, ChannelLayout::Stereo);
        track.clips = clips;
        session.tracks.push(track);
    }
    if report.tracks == 0 {
        return Err(OtioError::Parse(
            "This AAF file has no audio clips to bring in.".into(),
        ));
    }
    session.markers = markers(comp, rate);
    report.markers = session.markers.len();
    Ok(OtioImported {
        session,
        report,
        missing,
    })
}

/// Where the list of objects is kept: the file's root names its header, and the header its content.
fn root_header(r: &mut Reader) -> Result<String, OtioError> {
    let name = |r: &mut Reader, at: &str, p: u16| -> Option<String> {
        let list = r.bytes(&format!("{at}/properties"), MAX_PROPERTIES)?;
        let count = usize::from(u16::from_le_bytes([*list.get(2)?, *list.get(3)?]));
        let mut from = 4 + count * 6;
        for i in 0..count {
            let h = list.get(4 + i * 6..10 + i * 6)?;
            let len = usize::from(u16::from_le_bytes([h[4], h[5]]));
            if u16::from_le_bytes([h[0], h[1]]) == p {
                return Some(utf16(list.get(from..from + len)?));
            }
            from += len;
        }
        None
    };
    let header = name(r, "", 2).ok_or_else(|| broken("it is not an AAF file"))?;
    let content =
        name(r, &format!("/{header}"), pid::CONTENT).ok_or_else(|| broken("it has no content"))?;
    Ok(format!("/{header}/{content}"))
}

fn comp_name(comp: &Obj, file: &str) -> String {
    let own = comp.text(pid::NAME);
    if own.trim().is_empty() {
        file.to_string()
    } else {
        own
    }
}

/// The path a source object names for its file.
fn where_is(mob: &Obj) -> Option<String> {
    let d = mob.one(pid::DESCRIPTION)?;
    let url = d
        .all(pid::LOCATORS)
        .iter()
        .map(|l| l.text(pid::URL))
        .find(|u| !u.is_empty())?;
    Some(url_to_path(&url))
}

fn clip_of(p: &Piece, media: Id, in_file: u16, rate: u32, from: u64, to: u64) -> Clip {
    let still = match p.level.as_slice() {
        [] => 0.0,
        [(_, v)] => db(*v),
        _ => 0.0,
    };
    let mut envelopes = Vec::new();
    if p.level.len() > 1 {
        envelopes.push(Envelope {
            id: new_id(),
            target: EnvelopeTarget::Volume,
            enabled: true,
            points: p
                .level
                .iter()
                .map(|(t, v)| EnvelopePoint {
                    position: samples(*t, rate),
                    value: db(*v).min(12.0),
                    curve: EnvelopeCurve::Linear,
                })
                .collect(),
            height: None,
        });
    }
    // One channel of a file with several, on a track of its own.
    let count = usize::from(in_file);
    let one = match p.channels.as_slice() {
        [c] if count > 1 && *c < count => Some(ChannelMix {
            sends: (0..count)
                .map(|i| {
                    let v = if i == *c { 1.0 } else { 0.0 };
                    ChannelSend { left: v, right: v }
                })
                .collect(),
        }),
        _ => None,
    };
    let fade = |s: f64| Fade {
        length: samples(s, rate),
        ..Fade::default()
    };
    Clip {
        extra: Default::default(),
        id: new_id(),
        name: if p.name.is_empty() {
            "Clip".into()
        } else {
            p.name.clone()
        },
        media_id: media,
        start: samples(p.at, rate),
        source_in: from,
        source_out: to,
        gain_db: still,
        muted: false,
        locked: false,
        color: None,
        fade_in: fade(p.fade_in),
        fade_out: fade(p.fade_out),
        envelopes,
        effects: Default::default(),
        group: None,
        looped: None,
        stretch: None,
        audio_type: None,
        channel_mix: one,
        reversed: false,
        inverted: false,
        take: None,
        spectral_mask: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/premiere-external-audio.aaf")
    }

    fn write_wav(path: &Path, rate: u32, channels: u16, seconds: f64) {
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for _ in 0..(seconds * f64::from(rate)) as usize * usize::from(channels) {
            w.write_sample(0i16).unwrap();
        }
        w.finalize().unwrap();
    }

    /// A file from a real video editor: three clips one after another on three tracks, two of
    /// them from one recording. It counts lengths in pictures (30000/1001 a second).
    #[test]
    fn a_file_from_a_video_editor_opens() {
        let got = import(&real()).unwrap();
        let s = &got.session;
        let names: Vec<_> = s.tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Audio 1", "Audio 2", "Audio 3"]);
        assert_eq!((got.report.clips, got.report.tracks), (3, 3));
        let frame = 1001.0 / 30_000.0;
        let at = |frames: f64| (frames * frame * 48_000.0).round() as u64;
        let c: Vec<_> = s.tracks.iter().map(|t| &t.clips[0]).collect();
        assert_eq!((c[0].start, c[0].source_in), (0, 0));
        assert_eq!(c[0].source_out, at(616.0));
        assert_eq!((c[1].start, c[1].source_out), (at(616.0), at(374.0)));
        assert_eq!((c[2].start, c[2].source_out), (at(990.0), at(164.0)));
        assert!(c
            .iter()
            .all(|c| c.gain_db == 0.0 && c.channel_mix.is_none()));
        // The sound is not here, so its clips are placed and it is named.
        assert_eq!(got.missing.len(), s.media.len());
        assert!(!got.report.missing_files.is_empty());
        assert!(crate::session::validate::validate(s).is_empty());
    }

    #[test]
    fn a_file_beside_it_is_found_and_says_how_long_it_is() {
        let first = import(&real()).unwrap();
        let wanted = first.session.media[0].path.clone();
        let d = tempfile::tempdir().unwrap();
        let aaf = d.path().join("cut.aaf");
        fs::copy(real(), &aaf).unwrap();
        let near = d.path().join(wanted.file_name().unwrap());
        write_wav(&near, 44_100, 2, 38.5);
        let got = import(&aaf).unwrap();
        assert_eq!(got.session.media[0].path, near);
        assert_eq!(got.session.sample_rate, 44_100);
        assert!(got.missing.len() < got.session.media.len());
    }

    fn id(n: u8) -> [u8; 32] {
        [n; 32]
    }

    fn obj(class: u8) -> Obj {
        let mut o = Obj {
            class,
            ..Obj::default()
        };
        o.props.insert(pid::DATA_DEFINITION, SOUND[0].to_vec());
        o
    }

    impl Obj {
        fn num(mut self, p: u16, v: i64) -> Self {
            self.props.insert(p, v.to_le_bytes().to_vec());
            self
        }
        fn rate(mut self, p: u16, n: i32, d: i32) -> Self {
            let b = [n.to_le_bytes(), d.to_le_bytes()].concat();
            self.props.insert(p, b);
            self
        }
        fn raw(mut self, p: u16, b: &[u8]) -> Self {
            self.props.insert(p, b.to_vec());
            self
        }
        fn with(mut self, p: u16, held: Vec<Obj>) -> Self {
            self.held.insert(p, held);
            self
        }
    }

    fn source(mob: u8, slot: i64, start: i64, length: i64) -> Obj {
        obj(class::SOURCE_CLIP)
            .raw(pid::SOURCE_ID, &id(mob))
            .num(pid::SOURCE_SLOT, slot)
            .num(pid::START, start)
            .num(pid::LENGTH, length)
    }

    fn slot(n: i64, rate: i32, seg: Obj) -> Obj {
        obj(0x3b)
            .num(pid::SLOT_ID, n)
            .rate(pid::EDIT_RATE, rate, 1)
            .num(pid::TRACK_NUMBER, n)
            .with(pid::SEGMENT, vec![seg])
    }

    /// A recording (3), its clip in the bin (2), which starts a second in.
    fn mobs() -> Vec<Obj> {
        let nowhere = || source(0, 0, 0, 480_000);
        vec![
            obj(class::SOURCE_MOB).raw(pid::MOB_ID, &id(3)).with(
                pid::SLOTS,
                vec![slot(1, 48_000, nowhere()), slot(2, 48_000, nowhere())],
            ),
            obj(0x36).raw(pid::MOB_ID, &id(2)).with(
                pid::SLOTS,
                vec![
                    slot(1, 48_000, source(3, 1, 48_000, 432_000)),
                    slot(2, 48_000, source(3, 2, 48_000, 432_000)),
                ],
            ),
        ]
    }

    fn follow(mobs: &[Obj]) -> Follow<'_> {
        Follow {
            mobs: mobs
                .iter()
                .map(|m| (Follow::mob_id(m, pid::MOB_ID).unwrap(), m))
                .collect(),
            left_out: Vec::new(),
            budget: 1000,
        }
    }

    #[test]
    fn a_clip_is_followed_to_its_place_in_the_recording() {
        let mobs = mobs();
        let mut f = follow(&mobs);
        // At 25 pictures a second: 2 seconds from 1 second into the bin's clip.
        let (p, long) = f.segment(&source(2, 2, 25, 50), 25.0, 0);
        assert_eq!((p.len(), long), (1, 2.0));
        assert_eq!((p[0].from, p[0].length, p[0].file), (2.0, 2.0, id(3)));
        assert_eq!(p[0].channels, [1]);
    }

    #[test]
    fn a_transition_crosses_the_clips_beside_it() {
        let mobs = mobs();
        let mut f = follow(&mobs);
        let gap = |n| obj(class::FILLER).num(pid::LENGTH, n);
        let cross = |n| obj(class::TRANSITION).num(pid::LENGTH, n);
        let seq = obj(class::SEQUENCE).with(
            pid::COMPONENTS,
            vec![
                gap(25),
                source(2, 1, 0, 100),
                cross(25),
                source(2, 1, 100, 75),
                cross(5),
                gap(30),
            ],
        );
        let (p, _) = f.segment(&seq, 25.0, 0);
        assert_eq!((p[0].at, p[0].length, p[0].fade_out), (1.0, 4.0, 1.0));
        assert_eq!((p[1].at, p[1].fade_in, p[1].fade_out), (4.0, 1.0, 0.2));
    }

    #[test]
    fn gain_moves_and_channels_join() {
        let mobs = mobs();
        let mut f = follow(&mobs);
        let point = |t: i32, v: i32| {
            obj(0x19)
                .rate(pid::POINT_TIME, t, 2)
                .raw(pid::POINT_VALUE, &{
                    let mut b = vec![0x4c];
                    b.extend_from_slice(&[0; 16]);
                    b.extend_from_slice(&v.to_le_bytes());
                    b.extend_from_slice(&10i32.to_le_bytes());
                    b
                })
        };
        let level = obj(0x3e)
            .raw(pid::PARAMETER, &LEVELS[0])
            .with(pid::POINTS, vec![point(0, 0), point(2, 10)]);
        let both = obj(class::OPERATION)
            .num(pid::LENGTH, 100)
            .raw(pid::OPERATION, &COMBINER)
            .with(
                pid::INPUTS,
                vec![source(2, 1, 0, 100), source(2, 2, 0, 100)],
            );
        let gain = obj(class::OPERATION)
            .num(pid::LENGTH, 100)
            .raw(pid::OPERATION, &[9; 16])
            .with(pid::INPUTS, vec![both])
            .with(pid::PARAMETERS, vec![level]);
        let (p, _) = f.segment(&gain, 25.0, 0);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].channels, [0, 1]);
        assert_eq!(p[0].level, [(0.0, 0.0), (4.0, 1.0)]);
        // Half of it starts half way up.
        let half = p[0].clone().within(2.0, 4.0).unwrap();
        assert_eq!(half.level, [(0.0, 0.5), (2.0, 1.0)]);
        assert_eq!((half.at, half.from), (0.0, 3.0));
        assert!(f.left_out.is_empty());
    }

    #[test]
    fn a_ring_of_pointers_ends() {
        let ring = vec![obj(class::COMPOSITION)
            .raw(pid::MOB_ID, &id(7))
            .with(pid::SLOTS, vec![slot(1, 25, source(7, 1, 0, 100))])];
        let mut f = follow(&ring);
        assert!(f.segment(&source(7, 1, 0, 100), 25.0, 0).0.is_empty());
    }

    #[test]
    fn a_damaged_file_says_so() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.aaf");
        fs::write(&p, b"not one").unwrap();
        assert!(import(&p).is_err());
        let whole = fs::read(real()).unwrap();
        for cut in [600, 5_000, 60_000, 200_000, 300_000] {
            fs::write(&p, &whole[..cut]).unwrap();
            let _ = import(&p);
        }
        for step in [997usize, 4001] {
            let mut bad = whole.clone();
            for b in bad.iter_mut().skip(2048).step_by(step) {
                *b ^= 0x5a;
            }
            fs::write(&p, &bad).unwrap();
            let _ = import(&p);
        }
    }

    #[test]
    fn sound_kept_in_the_file_is_written_beside_it() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("k.aaf");
        let mut store = cfb::create(&p).unwrap();
        store
            .create_stream("/pcm")
            .unwrap()
            .write_all(&[1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0, 7, 0, 8, 0, 9, 0, 10, 0])
            .unwrap();
        store.flush().unwrap();
        drop(store);
        let mut reader = Reader {
            store: cfb::CompoundFile::open(fs::File::open(&p).unwrap()).unwrap(),
            left: 10,
        };
        let mut kept = Kept {
            reader: &mut reader,
            streams: HashMap::from([(id(3), "/pcm".to_string())]),
            dir: d.path().join("k media"),
        };
        let about = obj(0x48)
            .rate(pid::AUDIO_RATE, 48_000, 1)
            .num(pid::BITS, 16)
            .num(pid::CHANNELS, 2);
        let name: Vec<u8> = "Host: 1"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let mob = obj(class::SOURCE_MOB)
            .raw(pid::NAME, &name)
            .with(pid::DESCRIPTION, vec![about]);
        let out = kept.write(&id(3), &mob, 1).unwrap().unwrap();
        assert_eq!(out.file_name().unwrap(), "Host_ 1 1.wav");
        let got: Vec<i16> = hound::WavReader::open(&out)
            .unwrap()
            .samples()
            .map(Result::unwrap)
            .collect();
        assert_eq!(got, (1..=10).collect::<Vec<i16>>());
        assert_eq!(kept.write(&id(3), &mob, 1).unwrap().unwrap(), out);
        assert!(kept.write(&id(4), &mob, 1).is_none());
    }
}
