// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reads older `.ses` multitrack sessions (the `COOLNESS` file layout).
//!
//! Only what was checked against real files is read. Two layouts are read so
//! far: the one with a `TRKS` chunk and a `bk25` clip list (a 3.0-era
//! session, UTF-16 names), and the older one with a `trks` chunk and a `blk `
//! clip list (Cool Edit Pro 1.2 to 2.1, ANSI names; see `OLD LAYOUT` below).
//! An older layout with `trks` and `bk20` is recognised and refused with a
//! plain message, because its clip records do not say which track a clip is
//! on in any way that has been proven.
//!
//! Layout, little-endian throughout:
//! - 8 bytes `COOLNESS`, a u32, then chunks of: 4-character tag, u32 length,
//!   data. The `LISTFILE` chunk has an 8-character tag.
//! - `hdr `: first u32 is the session sample rate.
//! - `TRKS`: one record per track, each marked by the UTF-16 text
//!   `AudioTrack`. A u32 track id sits 26 bytes after the marker and the
//!   NUL-ended UTF-16 track name 34 bytes after it. The first record is the
//!   master bus.
//! - `WLST`: entries of tag `wav `, u32 size, then 16 bytes (a handle, two
//!   flags, and the file length in samples at byte 12) and the NUL-ended
//!   UTF-16 path.
//! - `bk25`: u32 count, u32 record size, then records. In a record: the
//!   handle of its file at byte 4, start in session samples at byte 24,
//!   length at 28 and the id of the track it is on at 40. The handle equals
//!   the first u32 of exactly one `WLST` entry; that is how a clip finds its
//!   file. A 1-based file number sits at byte 100, but a real eight-file
//!   session had 1 there in every clip, so it is only a fallback for a clip
//!   whose handle is zero or matches no single entry.
//!
//! Nothing here touches the interface or the app handle, so it moves into a
//! native shell unchanged.

use std::path::{Path, PathBuf};

use crate::codecs::probe;
use crate::session::model::{
    new_id, ChannelLayout, Clip, Envelope, EnvelopeCurve, EnvelopePoint, EnvelopeTarget, Fade, Id,
    MediaRef, Session, Track,
};
use crate::sesx::{ImportReport, Imported, SesxError};

const MAGIC: &[u8; 8] = b"COOLNESS";
const MARKER: &str = "AudioTrack";

struct Chunk<'a> {
    tag: String,
    data: &'a [u8],
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Splits the file into chunks. Stops quietly at damaged data.
fn chunks(d: &[u8]) -> Result<Vec<Chunk<'_>>, SesxError> {
    if d.len() < 12 || &d[..8] != MAGIC {
        return Err(SesxError::Ses(
            "This is not a .ses session file.".to_string(),
        ));
    }
    let mut out = Vec::new();
    let mut pos = 12usize;
    while pos + 8 <= d.len() {
        let (tag, len_at, data_at) =
            if &d[pos..pos + 4] == b"LIST" && &d[pos + 4..pos + 8] == b"FILE" {
                ("LISTFILE".to_string(), pos + 8, pos + 12)
            } else {
                (
                    String::from_utf8_lossy(&d[pos..pos + 4]).into_owned(),
                    pos + 4,
                    pos + 8,
                )
            };
        let Some(len) = u32_at(d, len_at) else { break };
        let end = data_at.saturating_add(len as usize);
        if end > d.len() {
            break;
        }
        out.push(Chunk {
            tag,
            data: &d[data_at..end],
        });
        pos = end;
    }
    Ok(out)
}

/// UTF-16 text up to a NUL, from `at`.
fn utf16_z(b: &[u8], at: usize) -> String {
    let mut units = Vec::new();
    let mut i = at;
    while let Some(p) = b.get(i..i + 2) {
        let u = u16::from_le_bytes([p[0], p[1]]);
        if u == 0 {
            break;
        }
        units.push(u);
        i += 2;
        if units.len() > 4096 {
            break;
        }
    }
    String::from_utf16_lossy(&units)
}

struct TrackRec {
    id: u32,
    name: String,
    /// Fader in dB and balance (-1 left to 1 right). Only the old layout carries them.
    volume_db: f64,
    pan: f64,
}

/// The tracks in file order, master bus first.
fn track_records(trks: &[u8]) -> Vec<TrackRec> {
    let needle: Vec<u8> = MARKER.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + needle.len() <= trks.len() {
        if trks[i..i + needle.len()] == needle[..] {
            if let Some(id) = u32_at(trks, i + 26) {
                out.push(TrackRec {
                    id,
                    name: utf16_z(trks, i + 34),
                    volume_db: 0.0,
                    pan: 0.0,
                });
            }
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

struct FileRec {
    /// The file's handle, the first u32 of its list entry. Clips point at it.
    handle: u32,
    path: String,
    /// The file's length in its own samples, as the file list notes it.
    length: u64,
}

fn file_list(wlst: &[u8]) -> Vec<FileRec> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o + 8 <= wlst.len() {
        let Some(len) = u32_at(wlst, o + 4) else {
            break;
        };
        let (s, e) = (o + 8, (o + 8).saturating_add(len as usize));
        let Some(entry) = wlst.get(s..e) else { break };
        if &wlst[o..o + 4] == b"wav " && entry.len() >= 16 {
            out.push(FileRec {
                handle: u32_at(entry, 0).unwrap_or(0),
                length: u64::from(u32_at(entry, 12).unwrap_or(0)),
                path: utf16_z(entry, 16),
            });
        } else {
            out.push(FileRec {
                handle: 0,
                length: 0,
                path: String::new(),
            });
        }
        o = e;
    }
    out
}

struct ClipRec {
    start: u64,
    length: u64,
    track_id: u32,
    file: usize,
    /// Where the clip starts inside its file, in samples (old layout only).
    source_start: u64,
    /// Place in the session's clip list: the number of its entry in `envp`.
    index: usize,
}

/// The 1-based place of the file whose handle is `handle`, when exactly one
/// entry has it. A zero handle means the clip names no file.
fn file_by_handle(files: &[FileRec], handle: u32) -> Option<usize> {
    if handle == 0 {
        return None;
    }
    let mut hits = files.iter().enumerate().filter(|(_, f)| f.handle == handle);
    match (hits.next(), hits.next()) {
        (Some((i, _)), None) => Some(i + 1),
        _ => None,
    }
}

/// `file` is the 1-based place of the clip's file in `files`: found by the
/// clip's handle first, then by the number at byte 100.
fn clip_records(bk: &[u8], files: &[FileRec]) -> Vec<ClipRec> {
    let (Some(n), Some(size)) = (u32_at(bk, 0), u32_at(bk, 4)) else {
        return Vec::new();
    };
    let size = size as usize;
    if size < 104 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..(n as usize).min(100_000) {
        let Some(r) = bk.get(8 + i * size..8 + (i + 1) * size) else {
            break;
        };
        out.push(ClipRec {
            start: u64::from(u32_at(r, 24).unwrap_or(0)),
            length: u64::from(u32_at(r, 28).unwrap_or(0)),
            track_id: u32_at(r, 40).unwrap_or(0),
            file: file_by_handle(files, u32_at(r, 4).unwrap_or(0))
                .unwrap_or_else(|| u32_at(r, 100).unwrap_or(0) as usize),
            source_start: 0,
            index: i,
        });
    }
    out
}

// OLD LAYOUT (`trks` and `blk `), checked against three real sessions of
// Cool Edit Pro 1.2a and 2.0 (two to eight tracks, up to eleven clips):
// - `hdr `: first u32 is the session sample rate.
// - `trks`: u32 count, then equal records of (length - 4) / count bytes. The
//   ANSI track name starts 20 bytes into a record and ends at a NUL.
// - `LISTFILE`: entries of `wav `, u32 size, u32 handle, u32 flags, then the
//   NUL-ended ANSI path. The file's own length is not in the entry.
// - `blk `: u32 count, then equal 88-byte records. In a record: start in
//   session samples at byte 32, length at 36, the file's handle at 48 and
//   the 1-based number of the track at 52. The number was checked against
//   the track names of an eleven-clip session (a bass clip sits on the
//   bass track and so on). Where a clip starts inside its file is not read.

fn ansi_z(b: &[u8], at: usize, max: usize) -> String {
    let Some(rest) = b.get(at..) else {
        return String::new();
    };
    let rest = &rest[..rest.len().min(max)];
    let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
    rest[..end].iter().map(|&c| char::from(c)).collect()
}

/// Tracks of the old layout, numbered from 1 in file order.
fn old_track_records(trks: &[u8]) -> Vec<TrackRec> {
    let Some(n) = u32_at(trks, 0).map(|n| n as usize) else {
        return Vec::new();
    };
    if n == 0 || n > 4096 || !trks.len().saturating_sub(4).is_multiple_of(n) {
        return Vec::new();
    }
    let size = (trks.len() - 4) / n;
    if size < 24 {
        return Vec::new();
    }
    (0..n)
        .map(|i| {
            let rec = &trks[4 + i * size..4 + (i + 1) * size];
            let (volume_db, pan) = old_fader(rec);
            TrackRec {
                id: i as u32 + 1,
                name: ansi_z(rec, 20, size - 20),
                volume_db,
                pan,
            }
        })
        .collect()
}

// A track record of the old layout starts with two f64 gains, left then
// right. The louder side is the fader (the values sit on whole dB steps such
// as -11 and -12) and the quieter side is the balance: (R - L) / louder, so
// 0 is the middle. It is scaled to the session's -100..100, so both sides
// play at the levels in the file. The original program's pan readout is on
// another curve (a balance of 6.8 reads as 10 there), so ours can be smaller.
fn old_fader(rec: &[u8]) -> (f64, f64) {
    let (Some(l), Some(r)) = (f64_at(rec, 0), f64_at(rec, 8)) else {
        return (0.0, 0.0);
    };
    let top = l.max(r);
    if top.is_nan() || top <= 0.0 || l < 0.0 || r < 0.0 {
        return (0.0, 0.0);
    }
    (
        linear_to_db(top).clamp(-96.0, 12.0),
        ((r - l) / top * 100.0).clamp(-100.0, 100.0),
    )
}

/// The file list of the old layout: each file with its handle.
fn old_file_list(list: &[u8]) -> Vec<(u32, FileRec)> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o + 8 <= list.len() {
        let Some(len) = u32_at(list, o + 4) else {
            break;
        };
        let (s, e) = (o + 8, (o + 8).saturating_add(len as usize));
        let Some(entry) = list.get(s..e) else { break };
        if &list[o..o + 4] == b"wav " && entry.len() >= 9 {
            out.push((
                u32_at(entry, 0).unwrap_or(0),
                FileRec {
                    handle: u32_at(entry, 0).unwrap_or(0),
                    length: 0,
                    path: ansi_z(entry, 8, entry.len() - 8),
                },
            ));
        }
        o = e;
    }
    out
}

/// Clips of the old layout. `file` is the 1-based place of the clip's file
/// in `handles`, 0 when its handle is not in the list.
fn old_clip_records(blk: &[u8], handles: &[u32]) -> Vec<ClipRec> {
    let Some(n) = u32_at(blk, 0).map(|n| n as usize) else {
        return Vec::new();
    };
    if n == 0 || n > 100_000 || !blk.len().saturating_sub(4).is_multiple_of(n) {
        return Vec::new();
    }
    let size = (blk.len() - 4) / n;
    if size < 56 {
        return Vec::new();
    }
    (0..n)
        .map(|i| {
            let r = &blk[4 + i * size..4 + (i + 1) * size];
            let handle = u32_at(r, 48).unwrap_or(0);
            ClipRec {
                start: u64::from(u32_at(r, 32).unwrap_or(0)),
                length: u64::from(u32_at(r, 36).unwrap_or(0)),
                track_id: u32_at(r, 52).unwrap_or(0),
                file: handles
                    .iter()
                    .position(|&h| h == handle)
                    .map_or(0, |p| p + 1),
                source_start: u64::from(u32_at(r, 64).unwrap_or(0)),
                index: i,
            }
        })
        .collect()
}

/// One clip's volume and pan lines from `envp`: (position in the file in
/// samples, raw value).
#[derive(Default, Clone)]
struct ClipLines {
    volume: Vec<(u64, f64)>,
    pan: Vec<(u64, f64)>,
}

fn f64_at(b: &[u8], at: usize) -> Option<f64> {
    let v = f64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?);
    v.is_finite().then_some(v)
}

// `envp` of the old layout, read from ten real Cool Edit Pro 1.2 sessions
// (every entry parsed to the exact end of the chunk): u32 count (one entry
// per clip, in the order of `blk `), then per entry a 16-byte header of four
// u32 (16, a number, volume point count, pan point count) and the points, 24
// bytes each: u32 position in samples from the start of the file, u32 zero,
// f64 value, 8 zero bytes. The volume points come first. Volume values run
// 0 to 1 and are taken as linear gain; pan values run 0 to 1 and are taken
// as 0.5 in the middle. Neither meaning has been checked against the
// original program, so the import says so.
fn old_envelopes(envp: &[u8], clips: usize) -> Vec<ClipLines> {
    let mut out = vec![ClipLines::default(); clips];
    let Some(n) = u32_at(envp, 0).map(|n| n as usize) else {
        return out;
    };
    if n != clips {
        return out;
    }
    let mut o = 4usize;
    for line in out.iter_mut() {
        let (Some(0x10), Some(nv), Some(np)) =
            (u32_at(envp, o), u32_at(envp, o + 8), u32_at(envp, o + 12))
        else {
            return vec![ClipLines::default(); clips];
        };
        let (nv, np) = (nv as usize, np as usize);
        if nv + np > 100_000 {
            return vec![ClipLines::default(); clips];
        }
        o += 16;
        let mut one = ClipLines::default();
        for j in 0..nv + np {
            let (Some(t), Some(v)) = (u32_at(envp, o), f64_at(envp, o + 8)) else {
                return vec![ClipLines::default(); clips];
            };
            o += 24;
            let target = if j < nv {
                &mut one.volume
            } else {
                &mut one.pan
            };
            target.push((u64::from(t), v));
        }
        *line = one;
    }
    out
}

/// Line points moved so they count from `shift`: earlier points go, and a
/// point is put on the start where the line crosses it.
fn from_clip_start(pts: &[(u64, f64)], shift: u64) -> Vec<(u64, f64)> {
    if shift == 0 {
        return pts.to_vec();
    }
    let mut out = Vec::new();
    for (i, &(t, v)) in pts.iter().enumerate() {
        if t >= shift {
            if out.is_empty() && t > shift {
                if let Some(&(pt, pv)) = i.checked_sub(1).and_then(|k| pts.get(k)) {
                    let f = (shift - pt) as f64 / (t - pt) as f64;
                    out.push((0, pv + (v - pv) * f));
                }
            }
            out.push((t - shift, v));
        }
    }
    out
}

fn linear_to_db(g: f64) -> f64 {
    if g <= 0.000_015_8 {
        -96.0
    } else {
        ((20.0 * g.log10()) * 10.0).round() / 10.0
    }
}

/// Points moved into the clip and cut at its length. A clip shorter than its
/// line gets a point on the cut so the line does not jump.
fn clip_envelope(
    target: EnvelopeTarget,
    pts: &[(u64, f64)],
    length: u64,
    flat: f64,
) -> Option<Envelope> {
    if pts.is_empty() || pts.iter().all(|&(_, v)| (v - flat).abs() < 1e-9) {
        return None;
    }
    let mut out: Vec<EnvelopePoint> = Vec::new();
    for (i, &(t, v)) in pts.iter().enumerate() {
        if t <= length {
            out.push(EnvelopePoint {
                position: t,
                value: v,
                curve: EnvelopeCurve::Linear,
            });
        } else {
            if let Some(&(pt, pv)) = i.checked_sub(1).and_then(|k| pts.get(k)) {
                if pt < length && t > pt {
                    let f = (length - pt) as f64 / (t - pt) as f64;
                    out.push(EnvelopePoint {
                        position: length,
                        value: pv + (v - pv) * f,
                        curve: EnvelopeCurve::Linear,
                    });
                }
            }
            break;
        }
    }
    (!out.is_empty()).then(|| Envelope {
        id: new_id(),
        target,
        enabled: true,
        points: out,
        height: None,
    })
}

/// Finds a file next to the session, or where the session says it was.
fn find_file(stored: &str, base: &Path) -> Option<PathBuf> {
    let name = stored.rsplit(['\\', '/']).next().unwrap_or(stored);
    let mut tries = vec![PathBuf::from(stored)];
    if !name.is_empty() {
        tries.push(base.join(name));
    }
    tries.into_iter().find(|p| p.is_file())
}

/// Reads a `.ses` session and builds a session from it.
pub fn import(path: &Path) -> Result<Imported, SesxError> {
    let bytes = std::fs::read(path)?;
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Imported Session".into());
    import_bytes(&bytes, path.parent().unwrap_or(Path::new("")), name)
}

pub(crate) fn import_bytes(d: &[u8], base: &Path, name: String) -> Result<Imported, SesxError> {
    let chunks = chunks(d)?;
    let find = |tag: &str| chunks.iter().find(|c| c.tag == tag).map(|c| c.data);
    let old_layout = find("trks").is_some() && find("blk ").is_some() && find("TRKS").is_none();
    let (Some(hdr), Some(trks), Some(bk)) = (
        find("hdr "),
        find(if old_layout { "trks" } else { "TRKS" }),
        find(if old_layout { "blk " } else { "bk25" }),
    ) else {
        if find("trks").is_some() && find("bk20").is_some() {
            return Err(SesxError::Ses(
                "This is an older Cool Edit Pro 2 session. Which track each clip is on is not readable in that layout yet, so it is not imported. If you can export the session as .sesx or save it from Audition, that opens.".to_string(),
            ));
        }
        return Err(SesxError::Ses(
            "This .ses layout is not one this version can read.".to_string(),
        ));
    };
    let rate = u32_at(hdr, 0).unwrap_or(48_000).clamp(8_000, 384_000);
    let mut session = Session::new(name, rate);
    let mut report = ImportReport::default();

    let mut lines: Vec<ClipLines> = Vec::new();
    let mut envelopes_read = 0usize;
    let (files, tracks, clips) = if old_layout {
        let listed = find("LISTFILE").map(old_file_list).unwrap_or_default();
        let handles: Vec<u32> = listed.iter().map(|(h, _)| *h).collect();
        let clips = old_clip_records(bk, &handles);
        lines = find("envp").map_or_else(Vec::new, |e| old_envelopes(e, clips.len()));
        let files: Vec<FileRec> = listed.into_iter().map(|(_, f)| f).collect();
        (files, old_track_records(trks), clips)
    } else {
        // Skip the first record, the master bus.
        let files = find("WLST").map(file_list).unwrap_or_default();
        let clips = clip_records(bk, &files);
        (
            files,
            track_records(trks).into_iter().skip(1).collect(),
            clips,
        )
    };

    // One media entry per file in the list, made when a clip first uses it.
    let mut media: Vec<Option<Id>> = vec![None; files.len()];
    let mut missing = Vec::new();
    let mut trimmed = 0usize;
    let mut levels_read = 0usize;

    for t in &tracks {
        let mut track = Track::new(t.name.clone(), ChannelLayout::Stereo);
        track.volume_db = t.volume_db;
        track.pan = t.pan;
        if t.volume_db != 0.0 || t.pan != 0.0 {
            levels_read += 1;
        }
        let mut mine: Vec<&ClipRec> = clips.iter().filter(|c| c.track_id == t.id).collect();
        mine.sort_by_key(|c| c.start);
        for c in mine {
            let Some(file) = c
                .file
                .checked_sub(1)
                .and_then(|i| files.get(i).map(|f| (i, f)))
            else {
                continue;
            };
            let (idx, rec) = file;
            let media_id = match media[idx] {
                Some(id) => id,
                None => {
                    let found = find_file(&rec.path, base);
                    let m = match found.as_ref().and_then(|p| probe(p).ok().map(|i| (p, i))) {
                        Some((p, info)) => MediaRef {
                            id: new_id(),
                            path: p.clone(),
                            relative_path: None,
                            sample_rate: info.sample_rate,
                            channels: info.channels,
                            length: info.length,
                            stream: None,
                        },
                        None => {
                            let m = MediaRef {
                                id: new_id(),
                                path: PathBuf::from(&rec.path),
                                relative_path: None,
                                sample_rate: rate,
                                channels: 2,
                                length: rec.length.max(c.length),
                                stream: None,
                            };
                            missing.push(m.id);
                            report.missing_files.push(m.path.clone());
                            m
                        }
                    };
                    let id = m.id;
                    session.media.push(m);
                    media[idx] = Some(id);
                    id
                }
            };
            let file_rate = session
                .media
                .iter()
                .find(|m| m.id == media_id)
                .map_or(rate, |m| m.sample_rate.max(1));
            // A clip as long as its file is the whole file. A shorter one is
            // trimmed, and where it starts inside the file is not read yet,
            // so it starts at the beginning of the file.
            let whole = rec.length > 0 && c.length == rec.length;
            let source_in =
                (c.source_start as f64 * f64::from(file_rate) / f64::from(rate)).round() as u64;
            let source_out = if whole {
                rec.length
            } else {
                // Without a length in the list (the old layout) nothing says the clip is trimmed.
                if rec.length > 0 {
                    trimmed += 1;
                }
                source_in
                    + (c.length as f64 * f64::from(file_rate) / f64::from(rate)).round() as u64
            };
            if source_out == 0 {
                continue;
            }
            let stem = Path::new(&rec.path.replace('\\', "/"))
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Clip".into());
            let mut envs = Vec::new();
            if let Some(l) = lines.get(c.index) {
                // The lines count from the start of the file, the clip from where it starts inside it.
                let vol: Vec<(u64, f64)> = from_clip_start(&l.volume, c.source_start)
                    .iter()
                    .map(|&(t, v)| (t, linear_to_db(v)))
                    .collect();
                let pan: Vec<(u64, f64)> = from_clip_start(&l.pan, c.source_start)
                    .iter()
                    .map(|&(t, v)| (t, ((v - 0.5) * 200.0).clamp(-100.0, 100.0)))
                    .collect();
                // A line at the flat value (0 dB, centre) is the default and brings nothing.
                envs.extend(clip_envelope(EnvelopeTarget::Volume, &vol, c.length, 0.0));
                envs.extend(clip_envelope(EnvelopeTarget::Pan, &pan, c.length, 0.0));
            }
            envelopes_read += envs.len();
            track.clips.push(Clip {
                extra: Default::default(),
                id: new_id(),
                name: stem,
                media_id,
                start: c.start,
                source_in,
                source_out,
                gain_db: 0.0,
                muted: false,
                locked: false,
                color: None,
                fade_in: Fade::default(),
                fade_out: Fade::default(),
                envelopes: envs,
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
            report.clips += 1;
        }
        session.tracks.push(track);
        report.tracks += 1;
    }

    // Said once in the notice, so nothing looks like it came across when it did not.
    report.skipped_names.push(if envelopes_read > 0 {
        "effects and EQ".to_string()
    } else {
        "track volume, pan, effects, EQ and envelopes".to_string()
    });
    if envelopes_read > 0 || levels_read > 0 {
        report.skipped_names.push(format!(
            "(Experimental) {levels_read} track levels and {envelopes_read} clip volume and pan lines were read from the file's data and have not been checked against the original program. Look over them before you rely on them"
        ));
    }
    report.skipped_effects = 1;
    if trimmed > 0 {
        report.skipped_names.push(format!(
            "where {trimmed} trimmed {} start inside the file (they start at its beginning)",
            if trimmed == 1 { "clip" } else { "clips" }
        ));
    }
    Ok(Imported {
        session,
        report,
        missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect()
    }

    fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut v = tag.to_vec();
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    fn track(id: u32, name: &str) -> Vec<u8> {
        let mut v = vec![0u8; 16];
        v.extend(utf16(MARKER)[..20].iter());
        v.extend([0u8; 6]);
        // The marker is 20 bytes, so the id sits at marker + 26.
        let mut rec = v;
        rec.extend(id.to_le_bytes());
        rec.extend(utf16(name).len().to_le_bytes()[..4].iter());
        rec.extend(utf16(name));
        rec.extend([0u8; 12]);
        rec
    }

    fn clip(start: u32, len: u32, track_id: u32, file: u32) -> Vec<u8> {
        let mut r = vec![0u8; 112];
        r[24..28].copy_from_slice(&start.to_le_bytes());
        r[28..32].copy_from_slice(&len.to_le_bytes());
        r[40..44].copy_from_slice(&track_id.to_le_bytes());
        r[100..104].copy_from_slice(&file.to_le_bytes());
        r
    }

    fn wlst_entry(path: &str, length: u32) -> Vec<u8> {
        let mut data = vec![0u8; 16];
        data[12..16].copy_from_slice(&length.to_le_bytes());
        data.extend(utf16(path));
        chunk(b"wav ", &data)
    }

    fn sample(clips: &[Vec<u8>]) -> Vec<u8> {
        let mut hdr = vec![0u8; 16];
        hdr[..4].copy_from_slice(&48_000u32.to_le_bytes());
        let mut trks = Vec::new();
        for (id, name) in [
            (10000, "Master"),
            (10001, "Track 1"),
            (10002, "Track 2"),
            (10003, "Track 3"),
        ] {
            trks.extend(track(id, name));
        }
        let mut bk = Vec::new();
        bk.extend((clips.len() as u32).to_le_bytes());
        bk.extend(112u32.to_le_bytes());
        for c in clips {
            bk.extend(c);
        }
        let mut body = Vec::new();
        body.extend(chunk(b"hdr ", &hdr));
        body.extend(chunk(b"TRKS", &trks));
        body.extend(chunk(
            b"WLST",
            &wlst_entry("C:\\Music\\Closing Theme.mp3", 2_340_864),
        ));
        body.extend(chunk(b"bk25", &bk));
        let mut f = MAGIC.to_vec();
        f.extend((body.len() as u32).to_le_bytes());
        f.extend(body);
        f
    }

    fn run(bytes: &[u8]) -> Result<Imported, SesxError> {
        import_bytes(bytes, Path::new("/nonexistent"), "t".into())
    }

    #[test]
    fn two_clips_land_on_their_own_tracks() {
        let f = sample(&[
            clip(0, 2_340_864, 10001, 1),
            clip(306_948, 2_340_864, 10002, 1),
        ]);
        let i = run(&f).unwrap();
        assert_eq!(i.session.sample_rate, 48_000);
        let names: Vec<_> = i.session.tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Track 1", "Track 2", "Track 3"]);
        assert_eq!(i.session.tracks[0].clips.len(), 1);
        assert_eq!(i.session.tracks[1].clips.len(), 1);
        assert!(i.session.tracks[2].clips.is_empty());
        assert_eq!(i.session.tracks[0].clips[0].start, 0);
        assert_eq!(i.session.tracks[1].clips[0].start, 306_948);
        assert_eq!(i.session.tracks[1].clips[0].source_out, 2_340_864);
        assert_eq!(i.session.media.len(), 1);
        assert_eq!(i.report.tracks, 3);
        assert_eq!(i.report.clips, 2);
        assert_eq!(i.report.missing_files.len(), 1);
        assert_eq!(i.session.tracks[0].clips[0].name, "Closing Theme");
    }

    #[test]
    fn a_clip_on_track_two_with_track_one_empty_stays_on_track_two() {
        let f = sample(&[clip(1000, 2_340_864, 10002, 1)]);
        let i = run(&f).unwrap();
        assert!(i.session.tracks[0].clips.is_empty());
        assert_eq!(i.session.tracks[1].clips[0].start, 1000);
    }

    #[test]
    fn a_trimmed_clip_is_reported() {
        let f = sample(&[clip(0, 1_000_000, 10001, 1)]);
        let i = run(&f).unwrap();
        assert_eq!(i.session.tracks[0].clips[0].source_out, 1_000_000);
        assert!(i
            .report
            .skipped_names
            .iter()
            .any(|n| n.contains("1 trimmed clip")));
    }

    #[test]
    fn a_clip_for_an_unknown_file_or_track_is_left_out() {
        let f = sample(&[clip(0, 10, 10001, 9), clip(0, 10, 99999, 1)]);
        let i = run(&f).unwrap();
        assert_eq!(i.report.clips, 0);
    }

    /// A clip record that names its file by handle (byte 4) and carries the
    /// given, possibly wrong, file number at byte 100.
    fn clip_h(start: u32, len: u32, track_id: u32, number: u32, handle: u32) -> Vec<u8> {
        let mut r = clip(start, len, track_id, number);
        r[4..8].copy_from_slice(&handle.to_le_bytes());
        r
    }

    /// A list entry with a handle, as a real session writes it.
    fn wlst_entry_h(path: &str, length: u32, handle: u32) -> Vec<u8> {
        let mut data = vec![0u8; 16];
        data[..4].copy_from_slice(&handle.to_le_bytes());
        data[12..16].copy_from_slice(&length.to_le_bytes());
        data.extend(utf16(path));
        chunk(b"wav ", &data)
    }

    /// `sample` with several listed files.
    fn sample_files(files: &[(&str, u32, u32)], clips: &[Vec<u8>]) -> Vec<u8> {
        let mut hdr = vec![0u8; 16];
        hdr[..4].copy_from_slice(&48_000u32.to_le_bytes());
        let mut trks = Vec::new();
        for (id, name) in [
            (10000, "Master"),
            (10001, "Track 1"),
            (10002, "Track 2"),
            (10003, "Track 3"),
        ] {
            trks.extend(track(id, name));
        }
        let mut wlst = Vec::new();
        for (path, length, handle) in files {
            wlst.extend(wlst_entry_h(path, *length, *handle));
        }
        let mut bk = Vec::new();
        bk.extend((clips.len() as u32).to_le_bytes());
        bk.extend(112u32.to_le_bytes());
        for c in clips {
            bk.extend(c);
        }
        let mut body = Vec::new();
        body.extend(chunk(b"hdr ", &hdr));
        body.extend(chunk(b"TRKS", &trks));
        body.extend(chunk(b"WLST", &wlst));
        body.extend(chunk(b"bk25", &bk));
        let mut f = MAGIC.to_vec();
        f.extend((body.len() as u32).to_le_bytes());
        f.extend(body);
        f
    }

    fn file_name_of(i: &Imported, track: usize, clip: usize) -> String {
        let id = i.session.tracks[track].clips[clip].media_id;
        let m = i.session.media.iter().find(|m| m.id == id).unwrap();
        m.path.to_string_lossy().into_owned()
    }

    #[test]
    fn clips_find_their_files_by_handle_when_the_number_is_one_throughout() {
        // The shape of a real eight-file session: the number at byte 100 was 1
        // in every clip, so only the handle says which file a clip plays.
        let files = [
            ("C:\\Rec\\Track 1_015.wav", 1_000_000, 0x1111),
            ("C:\\Rec\\Track 2_015.wav", 2_000_000, 0x2222),
            ("C:\\Rec\\Track 3_015.wav", 3_000_000, 0x3333),
            ("C:\\Rec\\Track 1_016.wav", 500_000, 0x4444),
        ];
        let f = sample_files(
            &files,
            &[
                clip_h(0, 1_000_000, 10001, 1, 0x1111),
                clip_h(2_000_000, 500_000, 10001, 1, 0x4444),
                clip_h(0, 2_000_000, 10002, 1, 0x2222),
                clip_h(0, 3_000_000, 10003, 1, 0x3333),
            ],
        );
        let i = run(&f).unwrap();
        assert_eq!(i.report.clips, 4);
        assert!(file_name_of(&i, 0, 0).ends_with("Track 1_015.wav"));
        assert!(file_name_of(&i, 0, 1).ends_with("Track 1_016.wav"));
        assert!(file_name_of(&i, 1, 0).ends_with("Track 2_015.wav"));
        assert!(file_name_of(&i, 2, 0).ends_with("Track 3_015.wav"));
        // Each clip is as long as its own file, so none is reported as trimmed.
        assert!(!i.report.skipped_names.iter().any(|n| n.contains("trimmed")));
        assert_eq!(i.session.media.len(), 4);
    }

    #[test]
    fn a_clip_without_a_usable_handle_falls_back_to_the_file_number() {
        let files = [
            ("C:\\Rec\\a.wav", 100, 0x10),
            ("C:\\Rec\\b.wav", 200, 0x20),
            ("C:\\Rec\\c.wav", 300, 0x20),
        ];
        let f = sample_files(
            &files,
            &[
                // Handle zero: the number says file 2.
                clip_h(0, 200, 10001, 2, 0),
                // A handle no entry has: the number says file 1.
                clip_h(0, 100, 10002, 1, 0x99),
                // A handle two entries share is not trusted: the number says file 3.
                clip_h(0, 300, 10003, 3, 0x20),
            ],
        );
        let i = run(&f).unwrap();
        assert_eq!(i.report.clips, 3);
        assert!(file_name_of(&i, 0, 0).ends_with("b.wav"));
        assert!(file_name_of(&i, 1, 0).ends_with("a.wav"));
        assert!(file_name_of(&i, 2, 0).ends_with("c.wav"));
    }

    #[test]
    fn a_clip_with_neither_a_handle_nor_a_valid_number_is_left_out() {
        let files = [("C:\\Rec\\a.wav", 100, 0x10)];
        let f = sample_files(&files, &[clip_h(0, 100, 10001, 7, 0x77)]);
        let i = run(&f).unwrap();
        assert_eq!(i.report.clips, 0);
    }

    /// A session in the old layout (`trks`, `blk `, `LISTFILE`): two tracks, two files.
    fn old_sample(clips: &[(u32, u32, u32, u32)]) -> Vec<u8> {
        let mut hdr = vec![0u8; 64];
        hdr[..4].copy_from_slice(&44_100u32.to_le_bytes());
        let mut trks = 2u32.to_le_bytes().to_vec();
        for name in ["Drums", "Voice"] {
            let mut rec = vec![0u8; 96];
            rec[20..20 + name.len()].copy_from_slice(name.as_bytes());
            trks.extend(rec);
        }
        let mut blk = (clips.len() as u32).to_le_bytes().to_vec();
        for &(start, len, handle, track) in clips {
            let mut r = vec![0u8; 88];
            r[32..36].copy_from_slice(&start.to_le_bytes());
            r[36..40].copy_from_slice(&len.to_le_bytes());
            r[48..52].copy_from_slice(&handle.to_le_bytes());
            r[52..56].copy_from_slice(&track.to_le_bytes());
            blk.extend(r);
        }
        let mut list = Vec::new();
        for (handle, path) in [
            (5u32, "C:\\Loops\\Kick.wav"),
            (3u32, "C:\\Loops\\Hello.wav"),
        ] {
            let mut e = handle.to_le_bytes().to_vec();
            e.extend(18u32.to_le_bytes());
            e.extend(path.as_bytes());
            e.push(0);
            list.extend(chunk(b"wav ", &e));
        }
        let mut body = Vec::new();
        body.extend(chunk(b"hdr ", &hdr));
        body.extend(chunk(b"trks", &trks));
        body.extend(b"LISTFILE");
        body.extend((list.len() as u32).to_le_bytes());
        body.extend(list);
        body.extend(chunk(b"blk ", &blk));
        let mut f = MAGIC.to_vec();
        f.extend((body.len() as u32).to_le_bytes());
        f.extend(body);
        f
    }

    #[test]
    fn the_old_layout_puts_each_clip_on_its_track_by_number_and_file_by_handle() {
        let f = old_sample(&[(1_525_877, 864_000, 5, 2), (0, 1_199_124, 3, 1)]);
        let i = run(&f).unwrap();
        assert_eq!(i.session.sample_rate, 44_100);
        let names: Vec<_> = i.session.tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Drums", "Voice"]);
        let (a, b) = (&i.session.tracks[0].clips, &i.session.tracks[1].clips);
        assert_eq!((a.len(), b.len()), (1, 1));
        assert_eq!((a[0].name.as_str(), a[0].start), ("Hello", 0));
        assert_eq!((b[0].name.as_str(), b[0].start), ("Kick", 1_525_877));
        assert_eq!(i.session.media.len(), 2);
        assert_eq!(i.report.clips, 2);
        assert!(!i.report.skipped_names.iter().any(|n| n.contains("trimmed")));
    }

    /// An `envp` chunk body: one entry per clip of (volume points, pan points).
    type Line<'a> = &'a [(u32, f64)];

    fn envp(entries: &[(Line, Line)]) -> Vec<u8> {
        let mut b = (entries.len() as u32).to_le_bytes().to_vec();
        for (v, p) in entries {
            for x in [16u32, 1, v.len() as u32, p.len() as u32] {
                b.extend(x.to_le_bytes());
            }
            for &(t, val) in v.iter().chain(p.iter()) {
                b.extend(t.to_le_bytes());
                b.extend(0u32.to_le_bytes());
                b.extend(val.to_le_bytes());
                b.extend([0u8; 8]);
            }
        }
        b
    }

    fn with_envp(mut f: Vec<u8>, e: &[u8]) -> Vec<u8> {
        f.extend(chunk(b"envp", e));
        let n = (f.len() - 12) as u32;
        f[8..12].copy_from_slice(&n.to_le_bytes());
        f
    }

    fn pos(f: &[u8], tag: &[u8]) -> usize {
        f.windows(tag.len()).position(|w| w == tag).unwrap()
    }

    #[test]
    fn the_old_layout_reads_track_levels_and_where_a_clip_starts_in_its_file() {
        let mut f = old_sample(&[(1_000, 5_000, 5, 1)]);
        // First track: left 10^(-11/20), right 10^(-12/20): the fader is the louder side.
        let t = pos(&f, b"trks") + 8 + 4;
        f[t..t + 8].copy_from_slice(&10f64.powf(-11.0 / 20.0).to_le_bytes());
        f[t + 8..t + 16].copy_from_slice(&10f64.powf(-12.0 / 20.0).to_le_bytes());
        // The clip starts 300 samples into its file.
        let b = pos(&f, b"blk ") + 8 + 4;
        f[b + 64..b + 68].copy_from_slice(&300u32.to_le_bytes());
        // Its volume line: 1.0 at 100, then 0.5 at 500, counted from the file start.
        let e = envp(&[(&[(100, 1.0), (500, 0.5)], &[])]);
        let i = run(&with_envp(f, &e)).unwrap();
        let tr = &i.session.tracks[0];
        assert!((tr.volume_db + 11.0).abs() < 0.11);
        // 1 dB down on the right: a balance of about 11 to the left.
        assert!((tr.pan + 10.87).abs() < 0.01, "{}", tr.pan);
        let c = &tr.clips[0];
        assert_eq!((c.source_in, c.source_out), (300, 5_300));
        let p: Vec<_> = c.envelopes[0].points.iter().map(|p| p.position).collect();
        assert_eq!(p, [0, 200]);
    }

    #[test]
    fn the_old_layout_reads_volume_and_pan_lines() {
        let f = old_sample(&[(0, 1_000_000, 5, 1), (0, 1_000_000, 3, 2)]);
        let e = envp(&[
            (&[(0, 1.0), (100, 0.5), (200, 1.0)], &[(0, 0.5), (200, 0.5)]),
            (&[(0, 1.0), (500, 1.0)], &[(0, 0.5), (500, 1.0)]),
        ]);
        let i = run(&with_envp(f, &e)).unwrap();
        let a = &i.session.tracks[0].clips[0].envelopes;
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].target, EnvelopeTarget::Volume);
        let v: Vec<_> = a[0].points.iter().map(|p| (p.position, p.value)).collect();
        assert_eq!(v, [(0, 0.0), (100, -6.0), (200, 0.0)]);
        let b = &i.session.tracks[1].clips[0].envelopes;
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].target, EnvelopeTarget::Pan);
        assert_eq!(b[0].points[1].value, 100.0);
        assert!(i
            .report
            .skipped_names
            .iter()
            .any(|n| n.contains("Experimental")));
    }

    #[test]
    fn flat_or_damaged_envelope_data_adds_nothing() {
        let f = old_sample(&[(0, 100, 5, 1)]);
        let flat = envp(&[(&[(0, 1.0), (50, 1.0)], &[(0, 0.5)])]);
        let i = run(&with_envp(f.clone(), &flat)).unwrap();
        assert!(i.session.tracks[0].clips[0].envelopes.is_empty());
        let mut cut = flat.clone();
        cut.truncate(cut.len() - 10);
        let j = run(&with_envp(f, &cut)).unwrap();
        assert!(j.session.tracks[0].clips[0].envelopes.is_empty());
    }

    #[test]
    fn a_line_longer_than_its_clip_is_cut_on_the_clip_end() {
        let f = old_sample(&[(0, 100, 5, 1)]);
        let e = envp(&[(&[(0, 1.0), (200, 0.0)], &[])]);
        let i = run(&with_envp(f, &e)).unwrap();
        let p = &i.session.tracks[0].clips[0].envelopes[0].points;
        // The line runs in dB, so halfway from 0 dB to the floor is -48 dB.
        assert_eq!((p[1].position, p[1].value), (100, -48.0));
    }

    #[test]
    fn an_old_layout_clip_with_an_unknown_handle_or_track_is_left_out() {
        let f = old_sample(&[(0, 100, 99, 1), (0, 100, 5, 7)]);
        assert_eq!(run(&f).unwrap().report.clips, 0);
    }

    #[test]
    fn the_old_layout_never_panics_on_damage() {
        let f = old_sample(&[(0, 100, 5, 1)]);
        for cut in (0..f.len()).step_by(5) {
            let _ = run(&f[..cut]);
        }
    }

    #[test]
    fn the_older_cool_edit_layout_is_refused_plainly() {
        let mut body = Vec::new();
        body.extend(chunk(b"hdr ", &[0u8; 16]));
        body.extend(chunk(b"trks", &[0u8; 8]));
        body.extend(chunk(b"bk20", &[0u8; 8]));
        let mut f = MAGIC.to_vec();
        f.extend((body.len() as u32).to_le_bytes());
        f.extend(body);
        let e = run(&f).unwrap_err().to_string();
        assert!(e.contains("older Cool Edit Pro 2"), "{e}");
    }

    #[test]
    fn other_files_and_damaged_files_never_panic() {
        assert!(run(b"not a session").is_err());
        assert!(run(&[]).is_err());
        let f = sample(&[clip(0, 2_340_864, 10001, 1)]);
        for cut in (0..f.len()).step_by(7) {
            let _ = run(&f[..cut]);
        }
        let mut bad = f.clone();
        for b in bad.iter_mut().skip(12) {
            *b = 0xff;
        }
        let _ = run(&bad);
    }
}
