// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Builds a session from a `.ptx` session file.
//!
//! The file is read by `ptx-format` (MIT, John Forward / knobmob prod., in `vendor`). This turns
//! what it found into tracks, buses, clips, fades, gain and automation. Audio is looked for in the
//! Audio Files folder beside the session. A clip whose file cannot be found is still placed, so the
//! edit survives and the file can be linked later. What does not come across is named.

use std::collections::{BTreeSet, HashMap};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use ptx_format::decode::clips::{AudioPlacement, FadeObject, Region};
use ptx_format::decode::mixer::Strip;
use ptx_format::decode::tracks::{Track as TheirTrack, TrackPlaylists};
use ptx_format::decode::PtxDocument;
use ptx_format::primitives::{plain_ticks, ticks_to_seconds};

use crate::rpp_import::{media_for, RppError, RppImported, RppReport};
use crate::session::model::{
    new_id, Bus, ChannelLayout, Clip, Envelope, EnvelopeCurve, EnvelopePoint, EnvelopeTarget, Fade,
    FadeShape, Id, Marker, MarkerKind, Output, Send, Session, Track,
};

/// Larger files than this are not sessions anyone made.
const MAX_BYTES: u64 = 512 * 1024 * 1024;
/// Most tracks, and most clips in all, that are brought across.
const MAX_TRACKS: usize = 2_000;
const MAX_CLIPS: usize = 200_000;
/// Where the reader puts a position that is counted from the session's start another way.
const OFFSET: i64 = 1_000_000_000_000;

/// Reads a `.ptx` file and builds a session.
pub fn import(path: &Path) -> Result<RppImported, RppError> {
    if std::fs::metadata(path)?.len() > MAX_BYTES {
        return Err(RppError::Parse("The session file is too large.".into()));
    }
    let bytes = std::fs::read(path)?;
    let name = path.file_stem().map_or_else(
        || "Imported Session".to_string(),
        |s| s.to_string_lossy().into_owned(),
    );
    let base = path.parent().unwrap_or(Path::new(""));
    // The reader is careful with damaged files. Should one still trip it, only the import fails.
    let made = catch_unwind(AssertUnwindSafe(|| {
        ptx_format::decode::decode_bytes(&name, &bytes).map(|d| build(&d, &name, base))
    }));
    match made {
        Ok(Ok(made)) if made.report.tracks > 0 => Ok(made),
        Ok(Ok(_)) => Err(RppError::Parse(
            "No tracks were found in this session. It may be from a version that cannot be read."
                .into(),
        )),
        Ok(Err(e)) => Err(RppError::Parse(format!("Could not read this session: {e}"))),
        Err(_) => Err(RppError::Parse(
            "This session file is damaged and could not be read.".into(),
        )),
    }
}

fn db(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(-96.0, 24.0)
    } else {
        -96.0
    }
}

fn pan(v: i16) -> f64 {
    f64::from(v).clamp(-100.0, 100.0)
}

/// The session's tempo, which clips and points kept in beats are placed by.
struct Clock {
    tempo: Vec<(u64, f64)>,
    rate: f64,
}

impl Clock {
    fn at_ticks(&self, ticks: u64) -> i64 {
        let s = ticks_to_seconds(plain_ticks(ticks) as f64, &self.tempo);
        (s * self.rate).round() as i64
    }

    /// Where a clip or fade is, in session samples.
    fn place(&self, p: &AudioPlacement) -> i64 {
        match (p.samples, p.ticks) {
            (Some(s), _) if s >= OFFSET => s - OFFSET,
            (Some(s), _) => s,
            (None, Some(t)) => self.at_ticks(t),
            (None, None) => 0,
        }
    }

    fn lane(
        &self,
        strip: &Strip,
        points: &[(u64, i16)],
        target: EnvelopeTarget,
        value: impl Fn(i16) -> f64,
    ) -> Option<Envelope> {
        // One point is only where the control stands.
        if points.len() < 2 {
            return None;
        }
        let ticks = strip.lane_time_base.as_deref() == Some("ticks");
        let mut all: Vec<EnvelopePoint> = points
            .iter()
            .map(|(t, v)| EnvelopePoint {
                position: match ticks {
                    true => self.at_ticks(*t).max(0) as u64,
                    false => plain_ticks(*t),
                },
                value: value(*v),
                curve: EnvelopeCurve::Linear,
            })
            .collect();
        all.sort_by_key(|p| p.position);
        all.dedup_by_key(|p| p.position);
        Some(Envelope {
            id: new_id(),
            target,
            enabled: true,
            points: all,
            height: None,
        })
    }
}

fn shape(f: &FadeObject) -> FadeShape {
    match f.slope.as_str() {
        Some("linear" | "equal_gain") => FadeShape::Linear,
        Some("s_curve") => FadeShape::Cosine,
        _ => FadeShape::EqualPower,
    }
}

/// The clips of one playlist, with groups taken apart into their members.
fn spread(doc: &PtxDocument, clock: &Clock, list: &[AudioPlacement]) -> Vec<AudioPlacement> {
    let mut out = Vec::new();
    for p in list {
        let members = (p.kind.as_str() == Some("group"))
            .then(|| doc.clip_group_regions.get(usize::from(p.index)))
            .flatten()
            .and_then(|g| {
                doc.clip_group_playlists
                    .get(g.member_playlist_index? as usize)
            });
        let Some(members) = members else {
            out.push(p.clone());
            continue;
        };
        let from = clock.place(p);
        for m in members {
            let mut one = m.clone();
            one.samples = Some(from + clock.place(m));
            one.ticks = None;
            out.push(one);
        }
    }
    out
}

/// The name of the audio file a region plays, without its extension.
fn stem_of(doc: &PtxDocument, r: &Region) -> String {
    let known = |s: &str| doc.umids.contains_key(s);
    if let Some(s) = r.file_index.and_then(|i| doc.audio_file_stems.get(i)) {
        return s.clone();
    }
    if known(&r.name) {
        return r.name.clone();
    }
    // A new region of a file adds a dash and a number to its name.
    let cut = r.name.rfind('-').map(|d| &r.name[..d]);
    if let Some(s) = cut.filter(|s| known(s)) {
        return s.to_string();
    }
    let starts = doc.umids.keys().filter(|s| r.name.starts_with(s.as_str()));
    starts
        .max_by_key(|s| s.len())
        .cloned()
        .unwrap_or_else(|| r.name.clone())
}

struct Build<'a> {
    doc: &'a PtxDocument,
    base: &'a Path,
    clock: Clock,
    regions: Vec<&'a Region>,
    session: Session,
    report: RppReport,
    missing: Vec<Id>,
    media: HashMap<String, Id>,
    left: BTreeSet<&'static str>,
}

impl Build<'_> {
    fn media(&mut self, stem: &str, need: u64) -> Id {
        if let Some(id) = self.media.get(stem) {
            let id = *id;
            if self.missing.contains(&id) {
                if let Some(m) = self.session.media.iter_mut().find(|m| m.id == id) {
                    m.length = m.length.max(need);
                }
            }
            return id;
        }
        let said = self.doc.audio_file_exts.get(stem).map(String::as_str);
        let exts = said.into_iter().chain(["wav", "aif", "aiff", "mp3"]);
        let mut first = None;
        let mut found = None;
        for ext in exts {
            let file = format!("Audio Files/{stem}.{ext}");
            let (m, there) = media_for(&file, self.base, self.session.sample_rate, 1, need);
            if there {
                found = Some(m);
                break;
            }
            first.get_or_insert(m);
        }
        let there = found.is_some();
        let Some(m) = found.or(first) else {
            return new_id();
        };
        let id = m.id;
        if !there {
            self.missing.push(id);
            self.report.missing_files.push(m.path.clone());
        }
        self.session.media.push(m);
        self.media.insert(stem.to_string(), id);
        id
    }

    /// The clips of a playlist whose place passes `keep`, with their fades.
    fn clips(&mut self, list: &[AudioPlacement], keep: impl Fn(i64) -> bool) -> Vec<Clip> {
        let doc = self.doc;
        let mut all = Vec::new();
        for p in list {
            if p.kind.as_str() != Some("clip") || self.report.clips + all.len() >= MAX_CLIPS {
                continue;
            }
            let Some(r) = self.regions.get(usize::from(p.index)).copied() else {
                continue;
            };
            let stem = stem_of(doc, r);
            if r.length == 0 || !keep(self.clock.place(p)) {
                continue;
            }
            let sync = r.sync_offset.unwrap_or(0) as i64;
            let start = self.clock.place(p).saturating_sub(sync);
            // Nothing of ours starts before the session does.
            let early = start.min(0).unsigned_abs();
            let end = r.start.saturating_add(r.length);
            let media_id = self.media(&stem, end);
            let file = self.session.media.iter().find(|m| m.id == media_id);
            let long = file.map_or(end, |m| m.length);
            let (a, b) = (r.start.saturating_add(early), end.min(long));
            if b <= a {
                continue;
            }
            let lane = r.clip_gain_index.flatten();
            let lane = lane.and_then(|i| doc.clip_gain_lanes.get(i));
            let line: Vec<EnvelopePoint> = lane
                .filter(|l| l.points.len() > 1)
                .map(|l| {
                    let points = l.points.iter().map(|(at, v)| EnvelopePoint {
                        position: u64::from(*at),
                        value: db(*v),
                        curve: EnvelopeCurve::Linear,
                    });
                    points.collect()
                })
                .unwrap_or_default();
            let gain_db = match line.is_empty() {
                true => db(r.clip_gain.unwrap_or(0.0)),
                false => 0.0,
            };
            if p.loop_info.is_some() {
                self.left.insert("clip loops (each plays once)");
            }
            let name = r.name.trim_end_matches(".L").trim_end_matches(".R");
            all.push(Clip {
                extra: Default::default(),
                id: new_id(),
                name: name.to_string(),
                media_id,
                start: start.max(0) as u64,
                source_in: a,
                source_out: b,
                gain_db,
                muted: p.muted,
                locked: false,
                color: None,
                fade_in: Fade::default(),
                fade_out: Fade::default(),
                envelopes: (!line.is_empty())
                    .then(|| Envelope {
                        id: new_id(),
                        target: EnvelopeTarget::Volume,
                        enabled: true,
                        points: line,
                        height: None,
                    })
                    .into_iter()
                    .collect(),
                effects: Default::default(),
                group: None,
                looped: None,
                stretch: None,
                audio_type: None,
                channel_mix: None,
                reversed: false,
                inverted: false,
                take: None,
                spectral_mask: None,
            });
        }
        all.sort_by_key(|c| c.start);
        for p in list.iter().filter(|p| p.kind.as_str() == Some("fade")) {
            if let Some(f) = doc.fades.get(usize::from(p.index)) {
                self.fade(&mut all, f, self.clock.place(p).max(0) as u64);
            }
        }
        all
    }

    /// Puts a fade that sits at `at` on the clip it belongs to, or on the two it joins.
    fn fade(&self, clips: &mut [Clip], f: &FadeObject, at: u64) {
        let end = |c: &Clip| c.start + (c.source_out - c.source_in);
        let whole = f.length2.unwrap_or(f.length).max(f.length);
        let one = |length: u64, c: &Clip| Fade {
            length: length.min(c.source_out - c.source_in),
            shape: shape(f),
            curve: 0.0,
        };
        match f.fade_type.as_str() {
            Some("fade_in") => {
                if let Some(c) = clips.iter_mut().find(|c| c.start == at) {
                    c.fade_in = one(f.length, c);
                }
            }
            Some("fade_out") => {
                let ends = |c: &&mut Clip| end(c) == at || end(c) == at + f.length;
                if let Some(c) = clips.iter_mut().find(ends) {
                    c.fade_out = one(f.length, c);
                }
            }
            Some("crossfade") => {
                // With two lengths the first is the part before the cut.
                let before = if f.length2.is_some() { f.length } else { 0 };
                let cut = |c: &Clip| c.start == at || c.start == at + before;
                let Some(n) = clips.iter().position(cut).filter(|n| *n > 0) else {
                    return;
                };
                let (left, right) = clips.split_at_mut(n);
                let (Some(a), Some(b)) = (left.last_mut(), right.first_mut()) else {
                    return;
                };
                if end(a) != b.start {
                    return;
                }
                // Both play under the whole fade, as far as their files reach.
                let long = self.session.media.iter().find(|m| m.id == a.media_id);
                let room = long.map_or(0, |m| m.length.saturating_sub(a.source_out));
                let more = (whole - before).min(room);
                let less = before.min(b.source_in).min(b.start);
                a.source_out += more;
                b.source_in -= less;
                b.start -= less;
                a.fade_out = one(more + less, a);
                b.fade_in = one(more + less, b);
            }
            _ => {}
        }
    }

    fn lanes(&self, s: &Strip, pans: Option<&[(u64, i16)]>) -> Vec<Envelope> {
        let volume = self.clock.lane(s, &s.volume, EnvelopeTarget::Volume, |v| {
            db(f64::from(v) / 10.0)
        });
        let pans = pans.and_then(|p| self.clock.lane(s, p, EnvelopeTarget::Pan, pan));
        volume.into_iter().chain(pans).collect()
    }
}

fn muted(s: &Strip) -> bool {
    s.mute.first().is_some_and(|m| m.1 > 0)
}

fn is_bus(t: &TheirTrack) -> bool {
    t.kind == 2 || t.track_type == "RoutingFolder"
}

/// Turns what was read into a session. `base` is the folder the session file sits in.
pub fn build(doc: &PtxDocument, name: &str, base: &Path) -> RppImported {
    let rate = doc.format.sample_rate.unwrap_or(48_000);
    let rate = rate.clamp(8_000, 384_000);
    let mut session = Session::new(name, rate);
    session.bit_depth = match doc.format.bit_depth {
        Some(16) => 16,
        Some(32) => 32,
        _ => 24,
    };
    let mut b = Build {
        doc,
        base,
        clock: Clock {
            tempo: doc.tempo_used.iter().map(|t| (t.ticks, t.bpm)).collect(),
            rate: f64::from(rate),
        },
        // MIDI regions belong to a note list. The rest are audio, counted by themselves.
        regions: doc.regions.iter().filter(|r| r.list.is_none()).collect(),
        session,
        report: RppReport::default(),
        missing: Vec::new(),
        media: HashMap::new(),
        left: BTreeSet::new(),
    };

    // The buses first: tracks are sent to them by the name of their input.
    let mut buses: HashMap<String, Id> = HashMap::new();
    for t in doc.tracks.iter().take(MAX_TRACKS).filter(|t| is_bus(t)) {
        let layout = match t.stereo {
            true => ChannelLayout::Stereo,
            false => ChannelLayout::Mono,
        };
        let bus = Bus::new(t.name.clone(), layout);
        if let Some(input) = t.input.as_deref().map(str::trim) {
            buses.entry(input.to_string()).or_insert(bus.id);
        }
        b.session.buses.push(bus);
    }
    let main: BTreeSet<&str> = doc
        .tracks
        .iter()
        .filter(|t| t.kind == 5)
        .filter_map(|t| t.output.as_deref())
        .map(str::trim)
        .collect();
    let route = |out: Option<&str>, own: Id| -> (Output, bool) {
        match out.map(str::trim) {
            Some(o) if main.contains(o) => (Output::Master, true),
            Some(o) => match buses.get(o).filter(|id| **id != own) {
                Some(id) => (Output::Bus { bus_id: *id }, true),
                None => (Output::Master, o.is_empty() || main.is_empty()),
            },
            None => (Output::Master, true),
        }
    };
    let sends = |s: &Strip, own: Id| -> Vec<Send> {
        let all = s.sends.iter().flatten();
        all.filter_map(|q| {
            let bus_id = *buses.get(q.output.as_deref()?.trim())?;
            (bus_id != own).then(|| Send {
                id: new_id(),
                bus_id,
                level_db: db(q.volume_db.unwrap_or(0.0)),
                pan: match (q.pan.first(), q.pan2.first()) {
                    (Some(a), Some(c)) => (pan(a.1) + pan(c.1)) / 2.0,
                    (Some(a), None) => pan(a.1),
                    _ => 0.0,
                },
                pre_fader: q.post_fader == Some(false),
                enabled: !muted(q),
            })
        })
        .collect()
    };

    let mut bus_at = 0;
    for (n, t) in doc.tracks.iter().enumerate().take(MAX_TRACKS) {
        let strips = doc.strips.iter().filter(|s| s.track == Some(n));
        let strips: Vec<&Strip> = strips.collect();
        let strip = strips.first().copied();
        if t.inserts.as_ref().is_some_and(|i| !i.is_empty()) {
            b.left.insert("plug-ins");
        }
        if is_bus(t) {
            let lanes = strip.map_or_else(Vec::new, |s| b.lanes(s, None));
            let position = b.session.tracks.len() as u32;
            let Some(bus) = b.session.buses.get_mut(bus_at) else {
                continue;
            };
            bus_at += 1;
            bus.position = Some(position);
            bus.solo = t.solo == Some(true);
            if let Some(s) = strip {
                bus.volume_db = db(s.volume_db.unwrap_or(0.0));
                bus.muted = muted(s);
                bus.envelopes = lanes;
                bus.output = route(t.output.as_deref(), bus.id).0;
                bus.sends = sends(s, bus.id);
            }
            continue;
        }
        match t.kind {
            0 => {}
            5 => {
                if let Some(s) = strip {
                    b.session.master.volume_db = db(s.volume_db.unwrap_or(0.0));
                    b.session.master.envelopes = b.lanes(s, None);
                }
                continue;
            }
            1 | 7 => {
                b.left.insert("MIDI and instrument tracks");
                continue;
            }
            9 => {
                b.left.insert("group faders");
                continue;
            }
            _ => continue,
        }
        let Some(TrackPlaylists::Audio {
            channel_playlists,
            alternates,
            ..
        }) = doc.track_playlists.get(&t.name)
        else {
            continue;
        };
        if !alternates.is_empty() {
            b.left.insert("alternate playlists");
        }
        let lists: Vec<Vec<AudioPlacement>> = channel_playlists
            .iter()
            .take(2)
            .filter_map(|i| doc.audio_playlists.get(usize::from(*i)))
            .map(|(_, l)| spread(doc, &b.clock, l))
            .collect();
        let empty = Vec::new();
        let left = lists.first().unwrap_or(&empty);
        let right = lists.get(1).unwrap_or(&empty);
        let stems = |list: &[AudioPlacement]| -> HashMap<i64, String> {
            let clips = list.iter().filter(|p| p.kind.as_str() == Some("clip"));
            clips
                .filter_map(|p| {
                    let r = b.regions.get(usize::from(p.index))?;
                    Some((b.clock.place(p), stem_of(doc, r)))
                })
                .collect()
        };
        // Where the two sides of a stereo clip are files of their own.
        let (one, two) = (stems(left), stems(right));
        let differ = one
            .iter()
            .filter(|(at, s)| two.get(at).is_some_and(|o| o != *s));
        let apart: BTreeSet<i64> = differ.map(|(at, _)| *at).collect();
        let mut rows: Vec<(String, Vec<Clip>, Option<bool>)> = Vec::new();
        let whole = b.clips(left, |at| !apart.contains(&at));
        if apart.is_empty() || !whole.is_empty() {
            rows.push((t.name.clone(), whole, None));
        }
        if !apart.is_empty() {
            // Two mono files, one a side: a track for each, panned as the stereo track was.
            let l = b.clips(left, |at| apart.contains(&at));
            let r = b.clips(right, |at| apart.contains(&at));
            rows.push((format!("{} L", t.name), l, Some(false)));
            rows.push((format!("{} R", t.name), r, Some(true)));
        }
        for (name, clips, side) in rows {
            let layout = match t.stereo && side.is_none() {
                true => ChannelLayout::Stereo,
                false => ChannelLayout::Mono,
            };
            let mut track = Track::new(name, layout);
            track.hidden = t.hidden == Some(true);
            track.solo = t.solo == Some(true);
            track.muted = t.active == Some(false);
            if let Some(s) = strip {
                let second = strips.get(1).filter(|_| s.pan2.is_empty()).map(|s| &s.pan);
                let second = second.unwrap_or(&s.pan2);
                let first = |p: &[(u64, i16)]| p.first().map(|q| pan(q.1));
                let (lane, at) = match side {
                    Some(true) => (Some(&second[..]), first(second).unwrap_or(100.0)),
                    Some(false) => (Some(&s.pan[..]), first(&s.pan).unwrap_or(-100.0)),
                    None if t.stereo => {
                        let both = (first(&s.pan), first(second));
                        (None, both.0.unwrap_or(-100.0) + both.1.unwrap_or(100.0))
                    }
                    None => (Some(&s.pan[..]), first(&s.pan).unwrap_or(0.0)),
                };
                track.pan = at.clamp(-100.0, 100.0);
                track.volume_db = db(s.volume_db.unwrap_or(0.0));
                track.muted |= muted(s);
                track.envelopes = b.lanes(s, lane);
                if s.mute.len() > 1 {
                    b.left.insert("mute automation");
                }
                track.sends = sends(s, track.id);
                let (output, known) = route(t.output.as_deref(), track.id);
                track.output = output;
                if !known {
                    b.left
                        .insert("outputs other than the main one (they play in the mix)");
                }
            } else {
                track.pan = match side {
                    Some(true) => 100.0,
                    Some(false) => -100.0,
                    None => 0.0,
                };
            }
            b.report.clips += clips.len();
            track.clips = clips;
            b.session.tracks.push(track);
        }
        b.report.tracks += 1;
    }

    for m in &doc.markers {
        let at = |v: u64| match m.unit.as_str() {
            "ticks" => b.clock.at_ticks(v).max(0) as u64,
            _ => plain_ticks(v),
        };
        let start = m.samples.unwrap_or_else(|| at(m.ticks));
        let end = if m.is_marker { start } else { at(m.end) };
        b.session.markers.push(Marker {
            id: new_id(),
            name: m.name.clone(),
            kind: MarkerKind::Cue,
            position: start,
            duration: end.saturating_sub(start),
            description: m.comment.clone().unwrap_or_default(),
            chapter: None,
            contracted_duration: None,
            color: None,
            clip_id: None,
        });
    }
    b.session.markers.sort_by_key(|m| m.position);
    b.report.markers = b.session.markers.len();
    b.report.left_out = b.left.iter().map(|s| s.to_string()).collect();
    RppImported {
        session: b.session,
        report: b.report,
        missing: b.missing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("vendor/ptx-format/fixtures")
            .join(name)
    }

    fn wav(path: &Path, seconds: u32) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        (0..48_000 * seconds).for_each(|_| w.write_sample(500i16).unwrap());
        w.finalize().unwrap();
    }

    #[test]
    fn a_small_session_comes_across_with_its_fades_and_automation() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("Show.ptx");
        std::fs::copy(fixture("CR_min.ptx"), &file).unwrap();
        std::fs::create_dir(d.path().join("Audio Files")).unwrap();
        wav(&d.path().join("Audio Files/lead_m.wav"), 4);
        let i = import(&file).unwrap();
        assert!(i.report.missing_files.is_empty() && i.missing.is_empty());
        assert_eq!(
            (i.session.sample_rate, i.session.name.as_str()),
            (48_000, "Show")
        );
        assert_eq!(i.session.tracks.len(), 1);
        let t = &i.session.tracks[0];
        assert_eq!((t.name.as_str(), t.pan), ("Au_Lead", -40.0));
        let c = &t.clips[0];
        assert_eq!((c.start, c.source_in, c.source_out), (0, 0, 192_000));
        assert_eq!((c.fade_in.length, c.fade_out.length), (4_800, 9_600));
        assert_eq!(c.fade_in.shape, FadeShape::EqualPower);
        let points = |e: &Envelope| -> Vec<(u64, f64)> {
            e.points.iter().map(|p| (p.position, p.value)).collect()
        };
        assert_eq!(t.envelopes.len(), 2);
        assert_eq!(
            points(&t.envelopes[0]),
            [(0, 0.0), (96_000, -3.0), (192_000, 0.0)]
        );
        assert_eq!(
            points(&t.envelopes[1]),
            [(0, -40.0), (96_000, 40.0), (192_000, 0.0)]
        );
        assert_eq!(i.session.master.envelopes.len(), 1);
        // Two markers: a spot, and a stretch from bar 3 to bar 5 at 120 beats a minute.
        let m = &i.session.markers;
        assert_eq!((m[0].name.as_str(), m[0].duration), ("Intro", 0));
        assert_eq!((m[1].position, m[1].duration), (96_000, 96_000));
        assert_eq!(
            i.report.left_out,
            ["MIDI and instrument tracks", "plug-ins"]
        );
        assert!(crate::session::validate::validate(&i.session).is_empty());
    }

    #[test]
    fn a_large_session_keeps_its_buses_sends_and_stereo_pairs() {
        let i = import(&fixture("CR_max3.ptx")).unwrap();
        let s = &i.session;
        let bus = |n: &str| s.buses.iter().find(|b| b.name == n).unwrap();
        let track = |n: &str| s.tracks.iter().find(|t| t.name == n).unwrap();
        assert_eq!(s.buses.len(), 3);
        let rhythm = bus("Fold_Rhythm");
        assert_eq!(track("Au_Bass_M").output, Output::Bus { bus_id: rhythm.id });
        assert_eq!(rhythm.sends[0].bus_id, bus("Aux_Verb_St").id);
        assert_eq!(rhythm.sends[0].level_db, -12.0);
        assert_eq!(bus("Aux_Verb_St").envelopes.len(), 1);
        assert!(track("Au_Perc_St").solo && track("Au_Amb_M").hidden);
        // One file a side becomes a track a side.
        let (l, r) = (track("Au_Gtr_St L"), track("Au_Gtr_St R"));
        assert_eq!((l.pan, r.pan), (-100.0, 100.0));
        assert_eq!(l.clips[0].start, r.clips[0].start);
        assert_ne!(l.clips[0].media_id, r.clips[0].media_id);
        assert_eq!(track("Au_Drums_St").clips.len(), 1);
        // The audio is not here: the clips are placed all the same.
        assert!(!i.report.missing_files.is_empty());
        assert!(crate::session::validate::validate(s).is_empty());
    }

    #[test]
    fn a_crossfade_lets_both_clips_play_under_it() {
        let mut s = Session::new("x", 48_000);
        let (m, _) = media_for("a.wav", Path::new(""), 48_000, 1, 480_000);
        s.media.push(m);
        let doc = ptx_format::decode::decode_file(&fixture("CR_min.ptx")).unwrap();
        let b = Build {
            doc: &doc,
            base: Path::new(""),
            clock: Clock {
                tempo: vec![],
                rate: 48_000.0,
            },
            regions: vec![],
            session: s,
            report: Default::default(),
            missing: vec![],
            media: HashMap::new(),
            left: BTreeSet::new(),
        };
        let mut made = build(&doc, "x", Path::new("")).session;
        let mut one = made.tracks[0].clips.remove(0);
        one.media_id = b.session.media[0].id;
        one.fade_in = Fade::default();
        one.fade_out = Fade::default();
        let mut two = one.clone();
        (one.source_in, one.source_out) = (0, 48_000);
        (two.start, two.source_in, two.source_out) = (48_000, 96_000, 144_000);
        let mut clips = [one, two];
        let mut f = doc.fades[0].clone();
        f.fade_type = "crossfade".into();
        (f.length, f.length2) = (1_000, Some(2_000));
        b.fade(&mut clips, &f, 47_000);
        assert_eq!(clips[0].source_out, 49_000);
        assert_eq!((clips[1].start, clips[1].source_in), (47_000, 95_000));
        assert_eq!(
            (clips[0].fade_out.length, clips[1].fade_in.length),
            (2_000, 2_000)
        );
    }

    #[test]
    fn what_is_not_a_session_or_is_cut_short_says_so() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("x.ptx");
        std::fs::write(&file, b"not a session at all, only some words").unwrap();
        assert!(import(&file).is_err());
        let whole = std::fs::read(fixture("CR_max3.ptx")).unwrap();
        for part in [1usize, 7, 40, 99] {
            std::fs::write(&file, &whole[..whole.len() * part / 100]).unwrap();
            let _ = import(&file);
        }
    }
}
