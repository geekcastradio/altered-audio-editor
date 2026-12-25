// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What a file says about itself besides its sound: title, artist and the other tags, the cover
//! picture, and a WAV's broadcast information. Saving writes the sound anew, which used to leave
//! all of that behind. It is read before the save and put into the new file.
//!
//! Between two files of one kind everything goes over as it is, known here or not. Otherwise the
//! tags and the cover do. Chapters and markers are not part of this: they follow the edits.

use std::fs::{self, File, OpenOptions};
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::Path;

use super::chapters::{
    empty_id3, existing_id3, frame, id3_frames, replace, rewrite_flac, with_frames,
};
use super::cover::{read_cover, write_cover};
use super::tags::{read_tags, read_wav_info, write_tags, Tags};

/// The chunks of a WAV that go over. What marks places in the sound (`cue `, `smpl`) does not.
const CHUNKS: [&[u8; 4]; 5] = [b"bext", b"iXML", b"axml", b"id3 ", b"ID3 "];
/// Metadata larger than this is not read into memory.
const MOST: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Wav,
    Mp3,
    Flac,
    Other,
}

fn kind(path: &Path) -> Kind {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    match ext.to_ascii_lowercase().as_str() {
        "wav" | "wave" => Kind::Wav,
        "mp3" => Kind::Mp3,
        "flac" => Kind::Flac,
        _ => Kind::Other,
    }
}

#[derive(Debug, Clone)]
pub struct Kept {
    from: Kind,
    tags: Tags,
    cover: Option<Vec<u8>>,
    /// A WAV's chunks or an MP3's frames.
    raw: Vec<([u8; 4], Vec<u8>)>,
    /// A FLAC's comment, picture and application blocks.
    blocks: Vec<(u8, Vec<u8>)>,
}

/// The chunks of a WAV worth keeping, read without the sound between them.
fn wav_chunks(path: &Path) -> Result<Vec<([u8; 4], Vec<u8>)>> {
    let mut f = File::open(path)?;
    let mut head = [0u8; 12];
    f.read_exact(&mut head)?;
    let mut out = Vec::new();
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return Ok(out);
    }
    let mut at = [0u8; 8];
    while f.read_exact(&mut at).is_ok() {
        let id = [at[0], at[1], at[2], at[3]];
        let len = u64::from(u32::from_le_bytes([at[4], at[5], at[6], at[7]]));
        let end = f.stream_position()? + len + (len & 1);
        if (&id == b"LIST" || CHUNKS.contains(&&id)) && len <= MOST {
            let mut body = vec![0; len as usize];
            if f.read_exact(&mut body).is_err() {
                break;
            }
            if &id != b"LIST" || body.starts_with(b"INFO") {
                out.push((id, body));
            }
        }
        f.seek(SeekFrom::Start(end))?;
    }
    Ok(out)
}

/// Adds chunks to the end of a WAV, so its sound is not written again.
fn add_chunks(path: &Path, chunks: &[([u8; 4], Vec<u8>)]) -> Result<()> {
    let have = wav_chunks(path)?;
    let mut more = Vec::new();
    for (id, body) in chunks.iter().filter(|c| !have.iter().any(|h| h.0 == c.0)) {
        more.extend_from_slice(id);
        more.extend_from_slice(&(body.len() as u32).to_le_bytes());
        more.extend_from_slice(body);
        if body.len() % 2 == 1 {
            more.push(0);
        }
    }
    let mut f = OpenOptions::new().read(true).write(true).open(path)?;
    let mut head = [0u8; 4];
    f.read_exact(&mut head)?;
    let long = f.seek(SeekFrom::End(0))?;
    let pad = long & 1;
    // A file too long for a plain WAV counts its size in another place.
    let Ok(riff) = u32::try_from(long + pad + more.len() as u64 - 8) else {
        return Ok(());
    };
    if more.is_empty() || &head != b"RIFF" {
        return Ok(());
    }
    if pad == 1 {
        f.write_all(&[0])?;
    }
    f.write_all(&more)?;
    f.seek(SeekFrom::Start(4))?;
    f.write_all(&riff.to_le_bytes())
}

fn mp3_frames(path: &Path) -> Result<Vec<([u8; 4], Vec<u8>)>> {
    let mut f = File::open(path)?;
    let mut head = [0u8; 10];
    f.read_exact(&mut head)?;
    if &head[..3] != b"ID3" {
        return Ok(Vec::new());
    }
    let size = head[6..].iter();
    let size = size.fold(0u64, |n, b| (n << 7) | u64::from(b & 0x7f));
    let mut tag = head.to_vec();
    f.take(size.min(MOST)).read_to_end(&mut tag)?;
    let mut all = id3_frames(&tag);
    // Chapters are written from the markers there are now.
    all.retain(|(id, _)| id != b"CHAP" && id != b"CTOC");
    Ok(all)
}

fn add_frames(path: &Path, kept: &[([u8; 4], Vec<u8>)]) -> Result<()> {
    let data = fs::read(path)?;
    let n = existing_id3(&data);
    let mut frames = Vec::new();
    let own = id3_frames(&data[..n]);
    for (id, body) in own.iter().filter(|o| !kept.iter().any(|k| k.0 == o.0)) {
        frames.extend(frame(id, body));
    }
    for (id, body) in kept {
        frames.extend(frame(id, body));
    }
    let mut out = with_frames(&empty_id3(), &frames);
    out.extend_from_slice(&data[n..]);
    replace(path, &out)
}

/// The blocks of a FLAC that say something about it: 2 is a program's own, 4 the comments and 6 a
/// picture.
fn flac_blocks(path: &Path) -> Vec<(u8, Vec<u8>)> {
    let mut found = Vec::new();
    // Read through what rewrites them; stopping there changes nothing.
    let _ = rewrite_flac(path, |blocks| {
        found = blocks;
        Err(Error::new(ErrorKind::Interrupted, "only reading"))
    });
    found.retain(|b| matches!(b.0, 2 | 4 | 6));
    found
}

/// Vorbis comments without the chapters among them.
fn without_chapters(body: &[u8]) -> Vec<u8> {
    let mut items = super::chapters::vorbis_items(body);
    items.retain(|c| !c.to_ascii_uppercase().starts_with("CHAPTER"));
    super::chapters::vorbis_block(&items)
}

fn put_blocks(path: &Path, kept: &[(u8, Vec<u8>)]) -> Result<()> {
    rewrite_flac(path, |mut blocks| {
        blocks.retain(|b| !matches!(b.0, 2 | 4 | 6));
        let at = 1.min(blocks.len());
        let with = kept.iter().map(|(k, body)| match k {
            4 => (4, without_chapters(body)),
            k => (*k, body.clone()),
        });
        blocks.splice(at..at, with);
        Ok(blocks)
    })
}

impl Kept {
    /// What the file at `path` says about itself. A file that cannot be read says nothing.
    pub fn of(path: &Path) -> Self {
        let from = kind(path);
        let mut raw = Vec::new();
        let mut blocks = Vec::new();
        let tags = match from {
            Kind::Wav => {
                raw = wav_chunks(path).unwrap_or_default();
                let mut wav = b"RIFF\0\0\0\0WAVE".to_vec();
                for (_, body) in raw.iter().filter(|c| &c.0 == b"LIST") {
                    wav.extend_from_slice(b"LIST");
                    wav.extend_from_slice(&(body.len() as u32).to_le_bytes());
                    wav.extend_from_slice(body);
                }
                read_wav_info(&wav)
            }
            _ => read_tags(path),
        };
        match from {
            Kind::Mp3 => raw = mp3_frames(path).unwrap_or_default(),
            Kind::Flac => blocks = flac_blocks(path),
            _ => {}
        }
        Self {
            from,
            tags,
            cover: read_cover(path).map(|c| c.1),
            raw,
            blocks,
        }
    }

    /// Puts it into the newly written file at `path`.
    pub fn put(&self, path: &Path) -> Result<()> {
        let to = kind(path);
        if to == self.from {
            match to {
                Kind::Wav => return add_chunks(path, &self.raw),
                Kind::Mp3 if !self.raw.is_empty() => return add_frames(path, &self.raw),
                Kind::Flac if !self.blocks.is_empty() => return put_blocks(path, &self.blocks),
                _ => {}
            }
        }
        write_tags(path, &self.tags)?;
        if let Some(c) = &self.cover {
            write_cover(path, Some(c))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags() -> Tags {
        Tags {
            title: Some("Episode 12".into()),
            artist: Some("The Show".into()),
            ..Tags::default()
        }
    }

    fn wav(path: &Path, frames: usize) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        (0..frames).for_each(|i| w.write_sample(i as i16).unwrap());
        w.finalize().unwrap();
    }

    fn png() -> Vec<u8> {
        let mut p = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        p.extend_from_slice(b"a picture");
        p
    }

    #[test]
    fn a_wav_keeps_its_tags_and_its_broadcast_chunk() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
        wav(&a, 100);
        write_tags(&a, &tags()).unwrap();
        // An odd length, so the pad byte is looked after too.
        add_chunks(&a, &[(*b"bext", b"made by hand!".to_vec())]).unwrap();
        wav(&b, 900);
        let kept = Kept::of(&a);
        kept.put(&b).unwrap();
        // Putting it in again does not stack it.
        kept.put(&b).unwrap();
        assert_eq!(read_tags(&b).title.as_deref(), Some("Episode 12"));
        let bext = |c: &&([u8; 4], Vec<u8>)| &c.0 == b"bext";
        let all = wav_chunks(&b).unwrap();
        assert_eq!(all.iter().filter(bext).count(), 1);
        assert_eq!(all.iter().find(bext).unwrap().1, b"made by hand!");
        let read = hound::WavReader::open(&b).unwrap();
        assert_eq!(read.into_samples::<i16>().count(), 900);
        let long = fs::metadata(&b).unwrap().len() as u32;
        let head = fs::read(&b).unwrap();
        assert_eq!(head[4..8], (long - 8).to_le_bytes());
    }

    #[test]
    fn an_mp3_keeps_every_frame_but_its_chapters() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.mp3"), dir.path().join("b.mp3"));
        let mut own = frame(b"TXXX", b"\0something of its own");
        own.extend(frame(b"CHAP", b"an old chapter"));
        let mut data = with_frames(&empty_id3(), &own);
        data.extend_from_slice(b"old sound");
        fs::write(&a, data).unwrap();
        write_tags(&a, &tags()).unwrap();
        write_cover(&a, Some(&png())).unwrap();
        fs::write(&b, b"new sound").unwrap();
        Kept::of(&a).put(&b).unwrap();
        assert_eq!(read_cover(&b).unwrap().1, png());
        let data = fs::read(&b).unwrap();
        let n = existing_id3(&data);
        assert_eq!(&data[n..], b"new sound");
        let ids: Vec<_> = id3_frames(&data[..n]).iter().map(|f| f.0).collect();
        for id in [b"TIT2", b"TPE1", b"TXXX", b"APIC"] {
            assert_eq!(ids.iter().filter(|i| *i == id).count(), 1);
        }
        assert!(!ids.contains(b"CHAP"));
    }

    #[test]
    fn tags_and_the_cover_go_between_kinds() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.mp3"));
        wav(&a, 10);
        write_tags(&a, &tags()).unwrap();
        fs::write(&b, b"new sound").unwrap();
        Kept::of(&a).put(&b).unwrap();
        let data = fs::read(&b).unwrap();
        let ids: Vec<_> = id3_frames(&data).iter().map(|f| f.0).collect();
        assert_eq!(ids, [*b"TIT2", *b"TPE1"]);
        // From a file that says nothing, nothing is written.
        fs::write(&b, b"new sound").unwrap();
        wav(&a, 10);
        Kept::of(&a).put(&b).unwrap();
        assert_eq!(fs::read(&b).unwrap(), b"new sound");
    }

    /// A STREAMINFO block and then `sound`, with more blocks between.
    fn flac(path: &Path, more: &[(u8, Vec<u8>)], sound: &[u8]) {
        let mut f = b"fLaC".to_vec();
        let info = [(0u8, vec![0u8; 34])];
        let all: Vec<_> = info.iter().chain(more).collect();
        for (i, (k, body)) in all.iter().enumerate() {
            let last = if i + 1 == all.len() { 0x80 } else { 0 };
            f.push(k | last);
            f.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
            f.extend_from_slice(body);
        }
        f.extend_from_slice(sound);
        fs::write(path, f).unwrap();
    }

    #[test]
    fn a_flac_keeps_its_comments_and_pictures() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.flac"), dir.path().join("b.flac"));
        let said = ["TITLE=Episode 12", "MOOD=calm", "CHAPTER001NAME=Old"];
        let said = super::super::chapters::vorbis_block(&said.map(String::from));
        flac(&a, &[(4, said), (6, b"a picture".to_vec())], b"old sound");
        flac(&b, &[], b"new sound");
        Kept::of(&a).put(&b).unwrap();
        let got = flac_blocks(&b);
        assert_eq!(got.len(), 2);
        let words = super::super::chapters::vorbis_items(&got[0].1);
        assert_eq!(words, ["TITLE=Episode 12", "MOOD=calm"]);
        assert_eq!(got[1].1, b"a picture");
        assert!(fs::read(&b).unwrap().ends_with(b"new sound"));
    }
}
