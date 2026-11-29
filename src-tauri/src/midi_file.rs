// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Standard MIDI Files (`.mid`): reading them into notes in beats and writing notes out.
//! Written from the public file layout (header chunk, track chunks, variable-length times,
//! running status, meta events); no outside code is used.
//!
//! Beats are quarter notes, as in MIDI clips. A file with a time division in frames per second
//! (SMPTE) is refused: its times are not tied to beats.

use crate::session::model::Note;
use serde::{Deserialize, Serialize};

/// Ticks per quarter note in files this module writes.
const WRITE_PPQ: u16 = 480;
const MAX_TRACKS: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub enum MidiError {
    NotMidi,
    Smpte,
    Damaged(&'static str),
}

impl std::fmt::Display for MidiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MidiError::NotMidi => write!(f, "This is not a MIDI file."),
            MidiError::Smpte => write!(
                f,
                "This MIDI file counts time in frames, not beats, so it cannot be placed on the tempo grid."
            ),
            MidiError::Damaged(w) => write!(f, "This MIDI file is damaged ({w})."),
        }
    }
}

impl std::error::Error for MidiError {}

/// The notes of one track and channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiTrack {
    pub name: String,
    /// Channel 1 to 16 as musicians count them.
    pub channel: u8,
    /// Beats from the start of the file, sorted by start.
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiFile {
    /// Tempo changes as (beat, quarter notes per minute), the first at beat 0.
    pub tempos: Vec<(f64, f64)>,
    /// Time signature as written in the file: (top, bottom).
    pub time_signature: Option<(u8, u8)>,
    pub tracks: Vec<MidiTrack>,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Option<u8> {
        let b = *self.d.get(self.at)?;
        self.at += 1;
        Some(b)
    }
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn u16(&mut self) -> Option<u16> {
        let b = self.bytes(2)?;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        let b = self.bytes(4)?;
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// A variable-length number of up to four bytes.
    fn var(&mut self) -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..4 {
            let b = self.u8()?;
            v = (v << 7) | u32::from(b & 0x7f);
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
}

/// Reads a Standard MIDI File (formats 0, 1 and 2). A track chunk that is cut short keeps the
/// notes read so far.
pub fn parse(d: &[u8]) -> Result<MidiFile, MidiError> {
    let mut r = Reader { d, at: 0 };
    if r.bytes(4) != Some(b"MThd") {
        return Err(MidiError::NotMidi);
    }
    let hlen = r.u32().ok_or(MidiError::Damaged("header"))? as usize;
    if hlen < 6 {
        return Err(MidiError::Damaged("header"));
    }
    let _format = r.u16().ok_or(MidiError::Damaged("header"))?;
    let ntracks = r.u16().ok_or(MidiError::Damaged("header"))? as usize;
    let division = r.u16().ok_or(MidiError::Damaged("header"))?;
    r.bytes(hlen - 6).ok_or(MidiError::Damaged("header"))?;
    if division & 0x8000 != 0 {
        return Err(MidiError::Smpte);
    }
    if division == 0 {
        return Err(MidiError::Damaged("time division"));
    }
    let ppq = f64::from(division);

    let mut tempos: Vec<(f64, f64)> = Vec::new();
    let mut time_signature = None;
    let mut tracks = Vec::new();
    for _ in 0..ntracks.min(MAX_TRACKS) {
        let Some(tag) = r.bytes(4) else { break };
        let Some(len) = r.u32() else { break };
        let len = (len as usize).min(d.len().saturating_sub(r.at));
        let chunk = r.bytes(len).unwrap_or(&[]);
        if tag != b"MTrk" {
            continue;
        }
        read_track(chunk, ppq, &mut tempos, &mut time_signature, &mut tracks);
    }
    tempos.sort_by(|a, b| a.0.total_cmp(&b.0));
    tempos.dedup_by(|b, a| a.0 == b.0);
    if tempos.first().is_none_or(|t| t.0 > 0.0) {
        tempos.insert(0, (0.0, 120.0));
    }
    Ok(MidiFile {
        tempos,
        time_signature,
        tracks,
    })
}

fn read_track(
    chunk: &[u8],
    ppq: f64,
    tempos: &mut Vec<(f64, f64)>,
    time_signature: &mut Option<(u8, u8)>,
    out: &mut Vec<MidiTrack>,
) {
    let mut r = Reader { d: chunk, at: 0 };
    let mut tick = 0u64;
    let mut status = 0u8;
    let mut name = String::new();
    // Open notes by (channel, pitch): start tick and velocity, oldest first.
    let mut open: Vec<(u8, u8, u64, u8)> = Vec::new();
    // Finished notes by channel.
    let mut done: Vec<(u8, Note)> = Vec::new();
    let close = |open: &mut Vec<(u8, u8, u64, u8)>,
                 ch: u8,
                 pitch: u8,
                 at: u64,
                 done: &mut Vec<(u8, Note)>| {
        if let Some(i) = open.iter().position(|o| o.0 == ch && o.1 == pitch) {
            let (_, _, start, vel) = open.remove(i);
            let length = ((at.saturating_sub(start)) as f64 / ppq).max(1.0 / ppq);
            done.push((
                ch,
                Note {
                    pitch,
                    velocity: vel.clamp(1, 127),
                    start: start as f64 / ppq,
                    length,
                },
            ));
        }
    };
    while let Some(delta) = r.var() {
        tick += u64::from(delta);
        let Some(first) = r.u8() else { break };
        let (st, data1) = if first & 0x80 != 0 {
            (first, None)
        } else if status != 0 {
            (status, Some(first))
        } else {
            break;
        };
        match st {
            0xff => {
                status = 0;
                let (Some(kind), Some(len)) = (r.u8(), r.var()) else {
                    break;
                };
                let Some(body) = r.bytes(len as usize) else {
                    break;
                };
                match (kind, body) {
                    (0x03, b) if name.is_empty() => {
                        name = String::from_utf8_lossy(b).trim().to_string();
                    }
                    (0x51, [a, b, c]) => {
                        let us = u32::from_be_bytes([0, *a, *b, *c]);
                        if us > 0 {
                            tempos.push((tick as f64 / ppq, 60_000_000.0 / f64::from(us)));
                        }
                    }
                    (0x58, [nn, dd, ..]) if time_signature.is_none() && *dd < 8 => {
                        *time_signature = Some((*nn, 1u8 << *dd));
                    }
                    (0x2f, _) => break,
                    _ => {}
                }
            }
            0xf0 | 0xf7 => {
                status = 0;
                let Some(len) = r.var() else { break };
                if r.bytes(len as usize).is_none() {
                    break;
                }
            }
            0x80..=0xef => {
                status = st;
                let ch = st & 0x0f;
                let Some(a) = data1.or_else(|| r.u8()) else {
                    break;
                };
                let b = if matches!(st & 0xf0, 0xc0 | 0xd0) {
                    0
                } else {
                    let Some(b) = r.u8() else { break };
                    b
                };
                match st & 0xf0 {
                    0x90 if b > 0 => open.push((ch, a & 0x7f, tick, b)),
                    0x90 | 0x80 => close(&mut open, ch, a & 0x7f, tick, &mut done),
                    _ => {}
                }
            }
            _ => break,
        }
    }
    // Notes still held at the end of the track end with it.
    let held: Vec<(u8, u8)> = open.iter().map(|o| (o.0, o.1)).collect();
    for (ch, pitch) in held {
        close(&mut open, ch, pitch, tick, &mut done);
    }
    let mut channels: Vec<u8> = done.iter().map(|(c, _)| *c).collect();
    channels.sort_unstable();
    channels.dedup();
    let many = channels.len() > 1;
    let base = if name.is_empty() {
        format!("Track {}", out.len() + 1)
    } else {
        name.clone()
    };
    for ch in channels {
        let mut notes: Vec<Note> = done
            .iter()
            .filter(|(c, _)| *c == ch)
            .map(|(_, n)| *n)
            .collect();
        notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
        out.push(MidiTrack {
            name: if many {
                format!("{base} ch {}", ch + 1)
            } else {
                base.clone()
            },
            channel: ch + 1,
            notes,
        });
    }
}

fn put_var(out: &mut Vec<u8>, mut v: u32) {
    let mut bytes = [0u8; 5];
    let mut n = 0;
    loop {
        bytes[n] = (v & 0x7f) as u8;
        v >>= 7;
        n += 1;
        if v == 0 {
            break;
        }
    }
    for i in (0..n).rev() {
        out.push(bytes[i] | if i > 0 { 0x80 } else { 0 });
    }
}

fn chunk(out: &mut Vec<u8>, events: &[(u64, u8, Vec<u8>)]) {
    // `events` are (tick, order, bytes) sorted by the caller. Lower order goes first at a tick.
    let mut body = Vec::new();
    let mut last = 0u64;
    for (tick, _, bytes) in events {
        put_var(
            &mut body,
            (tick - last).min(u64::from(u32::MAX >> 4)) as u32,
        );
        last = *tick;
        body.extend(bytes);
    }
    put_var(&mut body, 0);
    body.extend([0xff, 0x2f, 0x00]);
    out.extend(b"MTrk");
    out.extend((body.len() as u32).to_be_bytes());
    out.extend(body);
}

fn ticks(beats: f64) -> u64 {
    (beats.max(0.0) * f64::from(WRITE_PPQ)).round() as u64
}

/// Writes a format 1 file: a tempo track, then one track per entry of `file.tracks`. Each
/// track keeps its channel.
pub fn write(file: &MidiFile) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(b"MThd");
    out.extend(6u32.to_be_bytes());
    out.extend(1u16.to_be_bytes());
    out.extend(((file.tracks.len() + 1).min(usize::from(u16::MAX)) as u16).to_be_bytes());
    out.extend(WRITE_PPQ.to_be_bytes());

    let mut conductor: Vec<(u64, u8, Vec<u8>)> = Vec::new();
    if let Some((nn, dd)) = file.time_signature {
        let power = (0..8u8)
            .find(|p| (1u16 << p) >= u16::from(dd.max(1)))
            .unwrap_or(2);
        conductor.push((0, 0, vec![0xff, 0x58, 4, nn, power, 24, 8]));
    }
    for &(beat, bpm) in &file.tempos {
        let us = (60_000_000.0 / bpm.clamp(1.0, 1000.0)).round() as u32;
        let b = us.to_be_bytes();
        conductor.push((ticks(beat), 0, vec![0xff, 0x51, 3, b[1], b[2], b[3]]));
    }
    conductor.sort_by_key(|e| (e.0, e.1));
    chunk(&mut out, &conductor);

    for t in &file.tracks {
        let ch = t.channel.clamp(1, 16) - 1;
        let mut ev: Vec<(u64, u8, Vec<u8>)> = Vec::new();
        let name = t.name.as_bytes();
        let mut n = vec![0xff, 0x03];
        put_var(&mut n, name.len() as u32);
        n.extend(name);
        ev.push((0, 0, n));
        for note in &t.notes {
            let on = ticks(note.start);
            let off = on + ticks(note.length).max(1);
            ev.push((
                on,
                2,
                vec![0x90 | ch, note.pitch & 0x7f, note.velocity.clamp(1, 127)],
            ));
            ev.push((off, 1, vec![0x80 | ch, note.pitch & 0x7f, 0]));
        }
        ev.sort_by_key(|e| (e.0, e.1));
        chunk(&mut out, &ev);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(pitch: u8, velocity: u8, start: f64, length: f64) -> Note {
        Note {
            pitch,
            velocity,
            start,
            length,
        }
    }

    fn file() -> MidiFile {
        MidiFile {
            tempos: vec![(0.0, 120.0), (8.0, 90.0)],
            time_signature: Some((3, 4)),
            tracks: vec![
                MidiTrack {
                    name: "Bass".into(),
                    channel: 1,
                    notes: vec![note(36, 100, 0.0, 1.0), note(43, 90, 1.5, 0.5)],
                },
                MidiTrack {
                    name: "Keys".into(),
                    channel: 3,
                    notes: vec![note(60, 64, 0.0, 4.0), note(64, 64, 0.0, 4.0)],
                },
            ],
        }
    }

    #[test]
    fn a_written_file_reads_back_the_same() {
        let f = file();
        let mut back = parse(&write(&f)).unwrap();
        // Tempo is stored in whole microseconds per beat, so it is close, not exact.
        for (a, b) in back.tempos.iter().zip(&f.tempos) {
            assert!((a.1 - b.1).abs() < 1e-3, "{a:?} {b:?}");
        }
        back.tempos = f.tempos.clone();
        assert_eq!(back, f);
    }

    #[test]
    fn running_status_and_note_on_with_zero_velocity_are_read() {
        // One track: note on 60 (vel 80), then 62 by running status, both ended by velocity 0.
        let trk = [
            0x00, 0x90, 60, 80, 0x00, 62, 80, 0x60, 60, 0, 0x00, 62, 0, 0x00, 0xff, 0x2f, 0x00,
        ];
        let mut d = b"MThd".to_vec();
        d.extend([0, 0, 0, 6, 0, 0, 0, 1, 0, 96]);
        d.extend(b"MTrk");
        d.extend((trk.len() as u32).to_be_bytes());
        d.extend(trk);
        let f = parse(&d).unwrap();
        assert_eq!(f.tracks.len(), 1);
        let n = &f.tracks[0].notes;
        assert_eq!((n[0].pitch, n[0].start, n[0].length), (60, 0.0, 1.0));
        assert_eq!((n[1].pitch, n[1].length), (62, 1.0));
        assert_eq!(f.tempos, vec![(0.0, 120.0)]);
    }

    #[test]
    fn one_track_with_two_channels_becomes_two_tracks() {
        let trk = [
            0x00, 0x90, 60, 80, 0x00, 0x91, 40, 90, 0x60, 0x80, 60, 0, 0x00, 0x81, 40, 0, 0x00,
            0xff, 0x2f, 0x00,
        ];
        let mut d = b"MThd".to_vec();
        d.extend([0, 0, 0, 6, 0, 0, 0, 1, 0, 96]);
        d.extend(b"MTrk");
        d.extend((trk.len() as u32).to_be_bytes());
        d.extend(trk);
        let f = parse(&d).unwrap();
        let names: Vec<_> = f
            .tracks
            .iter()
            .map(|t| (t.name.as_str(), t.channel))
            .collect();
        assert_eq!(names, [("Track 1 ch 1", 1), ("Track 1 ch 2", 2)]);
    }

    #[test]
    fn a_held_note_ends_with_its_track() {
        let trk = [0x00, 0x90, 60, 80, 0x81, 0x00, 0xff, 0x2f, 0x00];
        let mut d = b"MThd".to_vec();
        d.extend([0, 0, 0, 6, 0, 0, 0, 1, 0, 128]);
        d.extend(b"MTrk");
        d.extend((trk.len() as u32).to_be_bytes());
        d.extend(trk);
        let f = parse(&d).unwrap();
        assert_eq!(f.tracks[0].notes[0].length, 1.0);
    }

    #[test]
    fn frame_based_files_and_other_files_are_refused() {
        let mut d = b"MThd".to_vec();
        d.extend([0, 0, 0, 6, 0, 1, 0, 0, 0xe7, 0x28]);
        assert_eq!(parse(&d), Err(MidiError::Smpte));
        assert_eq!(parse(b"RIFF....").unwrap_err(), MidiError::NotMidi);
        assert!(parse(&[]).is_err());
    }

    #[test]
    fn damaged_files_never_panic() {
        let bytes = write(&file());
        for cut in 0..bytes.len() {
            let _ = parse(&bytes[..cut]);
        }
        let mut bad = bytes.clone();
        for (i, b) in bad.iter_mut().enumerate().skip(14) {
            *b = (i as u8).wrapping_mul(37);
        }
        let _ = parse(&bad);
    }

    #[test]
    fn note_offs_come_before_note_ons_at_the_same_tick() {
        let f = MidiFile {
            tempos: vec![(0.0, 120.0)],
            time_signature: None,
            tracks: vec![MidiTrack {
                name: "x".into(),
                channel: 1,
                notes: vec![note(60, 80, 0.0, 1.0), note(60, 80, 1.0, 1.0)],
            }],
        };
        let back = parse(&write(&f)).unwrap();
        assert_eq!(back.tracks[0].notes.len(), 2);
        assert_eq!(back.tracks[0].notes[0].length, 1.0);
    }
}
