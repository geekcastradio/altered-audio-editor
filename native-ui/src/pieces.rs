// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A long compressed file (MP3, M4A, FLAC, OGG) that is decoded a second at a time, as it is asked
//! for. Nothing of it is on the drive a second time, and only the pieces last used are in memory.
//!
//! This only works when the sound of a piece does not depend on where decoding began. `open` finds
//! that out for each file, and gives None when it is not so (some AAC files hold noise that comes
//! out new each time). Such a file is decoded whole, as before.

use crate::codecs::AudioReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How many pieces stay in memory: about 9 MB of stereo.
const KEPT: usize = 24;
/// Two ways to the same sound may differ by this much (the last bit of the arithmetic).
const SAME: f32 = 1e-6;
/// How long before a piece decoding starts, in quarters of a second. The first that works is used.
const LEAD: [u64; 2] = [1, 4];

type Piece = Arc<Vec<f32>>;

pub struct Pieces {
    path: PathBuf,
    stream: Option<u32>,
    rate: u32,
    lead: u64,
    reader: Option<AudioReader>,
    /// What the reader gives next: the piece, and the start of it that was read already.
    next: (u64, Vec<f32>),
    /// The pieces last used, the newest at the end.
    kept: Vec<(u64, Piece)>,
}

impl std::fmt::Debug for Pieces {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Pieces({}, {} kept)",
            self.path.display(),
            self.kept.len()
        )
    }
}

impl Pieces {
    /// The file with its length in frames at `rate`, when it can be read this way.
    pub fn open(path: &Path, stream: Option<u32>, rate: u32) -> Option<(Self, u64)> {
        let own = AudioReader::open_stream(path, 2, None, stream).ok()?;
        let src = own.source_rate();
        // A quarter of a second has to be a whole number of frames on both sides.
        if src == 0 || rate == 0 || !src.is_multiple_of(4) || !rate.is_multiple_of(4) {
            return None;
        }
        drop(own);
        let known = crate::codecs::probe_stream(path, stream).ok()?;
        if known.sample_rate != src {
            return None;
        }
        let mut frames = crate::codecs::unbroken(path, stream)?;
        if known.length > 0 {
            frames = frames.min(known.length);
        }
        let frames = (frames as f64 * f64::from(rate) / f64::from(src)).round() as u64;
        let mut me = Self {
            path: path.to_path_buf(),
            stream,
            rate,
            lead: 0,
            reader: None,
            next: (0, Vec::new()),
            kept: Vec::new(),
        };
        let last = (frames / u64::from(rate)).saturating_sub(2);
        let spots = [4, last / 3, last / 2, last];
        me.lead = *LEAD.iter().find(|l| me.holds(**l, &spots))?;
        me.reader = None;
        me.kept.clear();
        Some((me, frames))
    }

    /// One more decoder of the same file.
    pub fn another(&self) -> Self {
        Self {
            path: self.path.clone(),
            stream: self.stream,
            rate: self.rate,
            lead: self.lead,
            reader: None,
            next: (0, Vec::new()),
            kept: Vec::new(),
        }
    }

    /// Whether the pieces at `spots` come out the same started `lead` before them as from well
    /// before, and as read on from the one in front.
    fn holds(&mut self, lead: u64, spots: &[u64]) -> bool {
        spots.iter().filter(|s| **s >= 4).all(|s| {
            let near = self.decode_from(*s, lead);
            let far = self.decode_from(*s, 12);
            match (near, far) {
                (Some(a), Some(b)) => {
                    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= SAME)
                }
                _ => false,
            }
        })
    }

    /// Frames in a piece.
    fn long(&self) -> usize {
        self.rate as usize
    }

    /// Decodes piece `n`, starting `lead` quarters of a second before it.
    fn decode_from(&mut self, n: u64, lead: u64) -> Option<Vec<f32>> {
        let lead = lead.min(n * 4);
        if self.reader.is_none() {
            let r = AudioReader::open_stream(&self.path, 2, Some(self.rate), self.stream);
            self.reader = r.ok();
        }
        let reader = self.reader.as_mut()?;
        let at = (n * 4 - lead) as f64 / 4.0;
        if reader.seek(at).is_err() {
            self.reader = None;
            return None;
        }
        self.next = (n, Vec::new());
        let early = lead as usize * self.long() / 4 * 2;
        self.read_on(early)
    }

    /// The next piece of the reader, after leaving out `early` samples.
    fn read_on(&mut self, early: usize) -> Option<Vec<f32>> {
        let want = early + self.long() * 2;
        let mut data = std::mem::take(&mut self.next.1);
        let reader = self.reader.as_mut()?;
        while data.len() < want {
            match reader.read_into(&mut data) {
                Ok(true) => {}
                Ok(false) => break,
                Err(_) => {
                    self.reader = None;
                    break;
                }
            }
        }
        // Past the end is silence.
        if data.len() < want {
            data.resize(want, 0.0);
        }
        self.next = (self.next.0 + 1, data[want..].to_vec());
        data.truncate(want);
        data.drain(..early);
        data.shrink_to_fit();
        Some(data)
    }

    fn piece(&mut self, n: u64) -> Option<Piece> {
        if let Some(i) = self.kept.iter().position(|p| p.0 == n) {
            let p = self.kept.remove(i);
            self.kept.push(p.clone());
            return Some(p.1);
        }
        // Reading on is less work than starting again.
        let data = if self.reader.is_some() && self.next.0 == n && n > 0 {
            self.read_on(0)
        } else {
            self.decode_from(n, self.lead)
        };
        let p: Piece = Arc::new(data?);
        if self.kept.len() >= KEPT {
            self.kept.remove(0);
        }
        self.kept.push((n, p.clone()));
        Some(p)
    }

    /// Reads stereo from a frame on. Silence where the file cannot be read.
    pub fn read(&mut self, frame: u64, out: &mut [f32]) {
        let long = self.long() as u64;
        let (mut at, mut done) = (frame, 0);
        while done < out.len() {
            let inside = (at % long) as usize * 2;
            let n = (self.long() * 2 - inside).min(out.len() - done);
            match self.piece(at / long) {
                Some(p) => out[done..done + n].copy_from_slice(&p[inside..inside + n]),
                None => out[done..done + n].fill(0.0),
            }
            done += n;
            at += (n / 2) as u64;
        }
    }

    /// Goes on with a copy of the file, and closes the file itself.
    pub fn move_to(&mut self, copy: PathBuf) {
        self.path = copy;
        self.reader = None;
    }

    /// Nothing plays: the pieces and the open reader can go.
    pub fn rest(&mut self) {
        self.kept = Vec::new();
        self.next = (0, Vec::new());
        self.reader = None;
    }
}
