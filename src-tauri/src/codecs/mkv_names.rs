// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reads the language and the title of each track from a Matroska or WebM file's header.
//! The decoder does not pass the title on. Only the track list at the start of the file
//! is read, never the media data.

use super::mp4_names::TrackNames;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const ID_SEGMENT: u32 = 0x1853_8067;
const ID_TRACKS: u32 = 0x1654_AE6B;
const ID_CLUSTER: u32 = 0x1F43_B675;
const ID_ENTRY: u32 = 0xAE;
const ID_NUMBER: u32 = 0xD7;
const ID_LANGUAGE: u32 = 0x0022_B59C;
const ID_LANGUAGE_BCP47: u32 = 0x0022_B59D;
const ID_NAME: u32 = 0x536E;

/// The largest track list read into memory.
const MAX_TRACKS: u64 = 16 * 1024 * 1024;

/// Track number to names, for every track in the file. Empty when the file is not
/// Matroska or cannot be read.
pub fn read_track_names(path: &Path) -> HashMap<u32, TrackNames> {
    read(path).unwrap_or_default()
}

/// Element id (marker bits kept) and size (None when unknown), with the header length.
fn header(f: &mut impl Read) -> Option<(u32, Option<u64>, u64)> {
    let mut b = [0u8; 1];
    f.read_exact(&mut b).ok()?;
    let n = b[0].leading_zeros() as usize + 1;
    if n > 4 {
        return None;
    }
    let mut id = u32::from(b[0]);
    for _ in 1..n {
        f.read_exact(&mut b).ok()?;
        id = (id << 8) | u32::from(b[0]);
    }
    f.read_exact(&mut b).ok()?;
    let m = b[0].leading_zeros() as usize + 1;
    if m > 8 {
        return None;
    }
    let mut size = u64::from(b[0]) & (0xFF >> m);
    let mut all_ones = size == (0xFF >> m);
    for _ in 1..m {
        f.read_exact(&mut b).ok()?;
        size = (size << 8) | u64::from(b[0]);
        all_ones &= b[0] == 0xFF;
    }
    Some((id, (!all_ones).then_some(size), (n + m) as u64))
}

fn read(path: &Path) -> Option<HashMap<u32, TrackNames>> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut pos = 0u64;
    let mut in_segment = false;
    // Top level: the EBML header, then the Segment, whose children are walked in order.
    for _ in 0..512 {
        if pos >= len {
            return None;
        }
        f.seek(SeekFrom::Start(pos)).ok()?;
        let (id, size, hl) = header(&mut f)?;
        match id {
            ID_SEGMENT => {
                in_segment = true;
                pos += hl;
                continue;
            }
            ID_CLUSTER => return None,
            ID_TRACKS if in_segment => {
                let size = size?;
                if size > MAX_TRACKS || pos + hl + size > len {
                    return None;
                }
                let mut body = vec![0u8; size as usize];
                f.read_exact(&mut body).ok()?;
                return Some(parse_tracks(&body));
            }
            _ => {}
        }
        pos += hl + size?;
    }
    None
}

fn children(mut data: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = Vec::new();
    while !data.is_empty() {
        let mut cur = std::io::Cursor::new(data);
        let Some((id, Some(size), hl)) = header(&mut cur) else {
            break;
        };
        let Some(end) = hl.checked_add(size).filter(|e| *e <= data.len() as u64) else {
            break;
        };
        out.push((id, &data[hl as usize..end as usize]));
        data = &data[end as usize..];
    }
    out
}

fn parse_tracks(body: &[u8]) -> HashMap<u32, TrackNames> {
    let mut map = HashMap::new();
    for (id, entry) in children(body) {
        if id != ID_ENTRY {
            continue;
        }
        let (mut number, mut lang, mut bcp, mut name) = (None, None, None, None);
        for (cid, val) in children(entry) {
            match cid {
                ID_NUMBER => number = Some(val.iter().fold(0u64, |a, b| (a << 8) | u64::from(*b))),
                ID_LANGUAGE => lang = text(val),
                ID_LANGUAGE_BCP47 => bcp = text(val),
                ID_NAME => name = text(val),
                _ => {}
            }
        }
        let Some(n) = number.and_then(|n| u32::try_from(n).ok()) else {
            continue;
        };
        let language = bcp.or(lang).filter(|l| l != "und");
        map.insert(n, TrackNames { language, name });
    }
    map
}

fn text(v: &[u8]) -> Option<String> {
    let end = v.iter().position(|&b| b == 0).unwrap_or(v.len());
    let s = String::from_utf8_lossy(&v[..end]).trim().to_string();
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(id: &[u8], body: &[u8]) -> Vec<u8> {
        let mut v = id.to_vec();
        v.push(0x80 | body.len() as u8);
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn reads_title_and_language() {
        let mut e1 = el(&[0xD7], &[1]);
        e1.extend(el(&[0x22, 0xB5, 0x9C], b"eng"));
        e1.extend(el(&[0x53, 0x6E], b"Host mic"));
        let mut e2 = el(&[0xD7], &[2]);
        e2.extend(el(&[0x22, 0xB5, 0x9C], b"und"));
        let mut tracks = el(&[0xAE], &e1);
        tracks.extend(el(&[0xAE], &e2));
        let m = parse_tracks(&tracks);
        assert_eq!(m[&1].name.as_deref(), Some("Host mic"));
        assert_eq!(m[&1].language.as_deref(), Some("eng"));
        assert_eq!(m[&2], TrackNames::default());
    }

    #[test]
    fn a_file_that_is_not_matroska_gives_nothing() {
        let p = std::env::temp_dir().join("aae-not-mkv.bin");
        std::fs::write(&p, [0u8; 64]).unwrap();
        assert!(read_track_names(&p).is_empty());
        let _ = std::fs::remove_file(p);
    }
}
