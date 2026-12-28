// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What an MP4 or MOV file says of its picture track, and a way around one limit of the file
//! reader: it refuses a whole file, its sound too, when the H.265 settings in it are longer than
//! a kilobyte. A common encoder writes a long note about itself there. The settings are read
//! here, and kept from the file reader.
//!
//! Used by the sound decoder and, through its path, by the video crate.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// A box: its name, and where what is in it begins and ends.
type Box4 = ([u8; 4], u64, u64);

/// The longest settings the file reader takes.
const MOST: u64 = 1024;

/// A picture track.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PictureTrack {
    /// The name of the format: `avc1`, `hvc1`, `av01` and so on.
    pub kind: [u8; 4],
    /// The decoder settings (`avcC`, `hvcC`, `av1C`, `vpcC`), empty when there are none.
    pub config: Vec<u8>,
    /// Clockwise quarter turns that stand the picture upright. Phones film sideways and say so.
    pub turns: u32,
    /// Where the name of settings too long for the file reader is.
    too_long: Option<u64>,
}

fn bytes(f: &mut File, at: u64, n: usize) -> Vec<u8> {
    let mut b = vec![0; n];
    let ok = f.seek(SeekFrom::Start(at)).is_ok() && f.read_exact(&mut b).is_ok();
    if ok {
        b
    } else {
        Vec::new()
    }
}

fn number(b: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(..4)?.try_into().ok()?))
}

fn boxes(f: &mut File, mut at: u64, end: u64) -> Vec<Box4> {
    let mut out = Vec::new();
    while at.saturating_add(8) <= end && out.len() < 4096 {
        let h = bytes(f, at, 8);
        let (Some(size), Some(name)) = (number(&h), h.get(4..8)) else {
            break;
        };
        let (mut size, mut from) = (u64::from(size), at + 8);
        if size == 1 {
            let long: Option<[u8; 8]> = bytes(f, at + 8, 8).try_into().ok();
            size = long.map_or(0, u64::from_be_bytes);
            from += 8;
        } else if size == 0 {
            size = end - at;
        }
        let to = at.checked_add(size).filter(|t| *t >= from && *t <= end);
        let (Some(to), Ok(name)) = (to, name.try_into()) else {
            break;
        };
        out.push((name, from, to));
        at = to;
    }
    out
}

fn inside(f: &mut File, of: Box4, path: &[&[u8; 4]]) -> Option<Box4> {
    path.iter().try_fold(of, |b, name| {
        boxes(f, b.1, b.2).into_iter().find(|x| &x.0 == *name)
    })
}

/// How a track says its picture turns: a matrix, of which four numbers matter.
fn turns(f: &mut File, tkhd: Box4) -> u32 {
    // Version 1 has longer times.
    let long = bytes(f, tkhd.1, 1).first() == Some(&1);
    let m = bytes(f, tkhd.1 + if long { 52 } else { 40 }, 20);
    let n = |i: usize| number(m.get(i * 4..).unwrap_or_default()).map_or(0, |v| v as i32);
    match (n(0).signum(), n(1).signum(), n(3).signum(), n(4).signum()) {
        (0, 1, -1, 0) => 1,
        (-1, 0, 0, -1) => 2,
        (0, -1, 1, 0) => 3,
        _ => 0,
    }
}

fn track(f: &mut File, trak: Box4) -> Option<PictureTrack> {
    let hdlr = inside(f, trak, &[b"mdia", b"hdlr"])?;
    if bytes(f, hdlr.1 + 8, 4) != b"vide" {
        return None;
    }
    let stsd = inside(f, trak, &[b"mdia", b"minf", b"stbl", b"stsd"])?;
    let entry = *boxes(f, stsd.1 + 8, stsd.2).first()?;
    let config = boxes(f, entry.1 + 78, entry.2)
        .into_iter()
        .find(|b| [b"avcC", b"hvcC", b"av1C", b"vpcC"].contains(&&b.0));
    let mut t = PictureTrack {
        kind: entry.0,
        ..Default::default()
    };
    if let Some((_, from, to)) = config {
        let long = to - from;
        if long <= 1 << 20 {
            t.config = bytes(f, from, long as usize);
        }
        t.too_long = (long > MOST).then(|| from - 4);
    }
    if let Some(tkhd) = inside(f, trak, &[b"tkhd"]) {
        t.turns = turns(f, tkhd);
    }
    Some(t)
}

/// The picture tracks of an MP4 or MOV file, in order. None for any other file.
pub fn picture_tracks(f: &mut File) -> Vec<PictureTrack> {
    let first = bytes(f, 4, 4);
    let known = [b"ftyp", b"moov", b"mdat", b"free", b"wide", b"skip"];
    if !known.iter().any(|k| first == k.as_slice()) {
        return Vec::new();
    }
    let end = f.metadata().map_or(0, |m| m.len());
    let Some(moov) = boxes(f, 0, end).into_iter().find(|b| &b.0 == b"moov") else {
        return Vec::new();
    };
    boxes(f, moov.1, moov.2)
        .into_iter()
        .filter(|b| &b.0 == b"trak")
        .filter_map(|b| track(f, b))
        .collect()
}

/// A file whose too long settings read as a box to pass over.
pub struct Quiet {
    file: File,
    at: u64,
    names: Vec<u64>,
}

impl Quiet {
    pub fn new(mut file: File) -> std::io::Result<Self> {
        let tracks = picture_tracks(&mut file);
        file.seek(SeekFrom::Start(0))?;
        Ok(Self {
            names: tracks.iter().filter_map(|t| t.too_long).collect(),
            file,
            at: 0,
        })
    }

    pub fn byte_len(&self) -> Option<u64> {
        self.file.metadata().ok().map(|m| m.len())
    }
}

impl Read for Quiet {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.file.read(buf)?;
        for name in &self.names {
            for (k, b) in b"free".iter().enumerate() {
                let i = (name + k as u64).checked_sub(self.at);
                if let Some(o) = i.and_then(|i| buf[..n].get_mut(usize::try_from(i).ok()?)) {
                    *o = *b;
                }
            }
        }
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Quiet {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.at = self.file.seek(to)?;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(name: &str) -> File {
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let at = at.ancestors().find_map(|d| {
            let there = d.join("src-tauri/os-video/tests/fixtures").join(name);
            there.exists().then_some(there)
        });
        File::open(at.unwrap()).unwrap()
    }

    #[test]
    fn a_picture_track_says_what_it_is_and_how_it_lies() {
        let one = |name: &str| picture_tracks(&mut video(name)).pop().unwrap();
        let t = one("hevc-turned.mp4");
        assert_eq!((&t.kind, t.turns), (b"hvc1", 1));
        assert!(t.config.len() > 1024 && t.too_long.is_some());
        let t = one("h264-testsrc.mp4");
        assert_eq!((&t.kind, t.turns, t.too_long), (b"avc1", 0, None));
        assert!(!t.config.is_empty());
        assert_eq!(&one("av1.mp4").kind, b"av01");
        assert!(picture_tracks(&mut video("vp9.webm")).is_empty());
    }

    #[test]
    fn the_long_settings_are_passed_over_however_the_file_is_read() {
        let mut plain = Vec::new();
        video("hevc-open.mp4").read_to_end(&mut plain).unwrap();
        let at = plain.windows(4).position(|w| w == b"hvcC").unwrap();
        for piece in [1, 3, 7, 4096] {
            let mut q = Quiet::new(video("hevc-open.mp4")).unwrap();
            let mut got = vec![0; plain.len()];
            for p in got.chunks_mut(piece) {
                q.read_exact(p).unwrap();
            }
            assert_eq!(&got[at..at + 4], b"free");
            got[at..at + 4].copy_from_slice(b"hvcC");
            assert!(got == plain);
            q.seek(SeekFrom::Start(at as u64 + 2)).unwrap();
            let mut two = [0; 2];
            q.read_exact(&mut two).unwrap();
            assert_eq!(&two, b"ee");
        }
    }
}
