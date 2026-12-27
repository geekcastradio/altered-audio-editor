// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The session's tracks as the undo history keeps them. An edit of one clip in a session of
//! thousands takes the memory of one clip: the others are the same ones the step before it holds.
//! The session file under the window is kept packed once a step is a little old.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::multitrack::{DemoClip, DemoTrack};

/// Tracks, each with its clips beside it.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    /// Without their clips.
    tracks: Vec<DemoTrack>,
    clips: Vec<Vec<Arc<DemoClip>>>,
    /// Clips no other step has.
    own: usize,
}

impl From<Vec<DemoTrack>> for Kept {
    fn from(mut tracks: Vec<DemoTrack>) -> Self {
        // Not collected straight from the clips: that would keep their whole room for the pointers.
        let apart = |t: &mut DemoTrack| {
            let mut out = Vec::with_capacity(t.clips.len());
            out.extend(t.clips.drain(..).map(Arc::new));
            t.clips = Vec::new();
            out
        };
        let clips: Vec<Vec<_>> = tracks.iter_mut().map(apart).collect();
        let own = clips.iter().map(Vec::len).sum();
        Self { tracks, clips, own }
    }
}

impl Kept {
    /// The tracks as they were.
    pub fn tracks(&self) -> Vec<DemoTrack> {
        let whole = |(t, clips): (&DemoTrack, &Vec<Arc<DemoClip>>)| DemoTrack {
            clips: clips.iter().map(|c| (**c).clone()).collect(),
            ..t.clone()
        };
        self.tracks.iter().zip(&self.clips).map(whole).collect()
    }

    /// Holds the clips `other` has instead of its own copies of them.
    pub fn share(&mut self, other: &Kept) {
        self.own = 0;
        for (i, mine) in self.clips.iter_mut().enumerate() {
            let near: &[_] = other.clips.get(i).map_or(&[], Vec::as_slice);
            // Nearly always the clip is where it was, counted from one end or the other.
            let shift = near.len() as isize - mine.len() as isize;
            let mut rest = Vec::new();
            for (j, c) in mine.iter_mut().enumerate() {
                let end = usize::try_from(j as isize + shift).ok();
                let same = [Some(j), end].into_iter().flatten();
                let found = same.filter_map(|k| near.get(k)).find(|o| ***o == **c);
                match found {
                    Some(o) => *c = o.clone(),
                    None => rest.push(j),
                }
            }
            // Else it may have another place, or come from another track.
            if rest.is_empty() {
                continue;
            }
            let all = other.clips.iter().flatten();
            let named: HashMap<&str, &Arc<DemoClip>> = all
                .filter(|c| !c.more.id.is_empty())
                .map(|c| (c.more.id.as_str(), c))
                .collect();
            for j in rest {
                match named.get(mine[j].more.id.as_str()) {
                    Some(o) if ***o == *mine[j] => mine[j] = (*o).clone(),
                    _ => self.own += 1,
                }
            }
        }
    }

    /// About how much memory only this takes.
    pub fn bytes(&self) -> usize {
        // A clip's name, id and lines are about as much again as a third of it.
        let clip = std::mem::size_of::<DemoClip>() * 4 / 3;
        let places: usize = self.clips.iter().map(Vec::len).sum();
        self.own * clip + places * std::mem::size_of::<usize>() + self.tracks.len() * 1024
    }
}

/// The session file under what the window shows, shared by the steps that have the same one.
#[derive(Clone, Debug, Default)]
pub struct Base(Arc<Mutex<Slot>>);

#[derive(Debug)]
enum Slot {
    Open(crate::doc::Base),
    /// As packed text.
    #[cfg(all(feature = "media", not(test)))]
    Packed(Vec<u8>),
}

impl Default for Slot {
    fn default() -> Self {
        Slot::Open(None)
    }
}

impl From<crate::doc::Base> for Base {
    fn from(s: crate::doc::Base) -> Self {
        Self(Arc::new(Mutex::new(Slot::Open(s))))
    }
}

impl Base {
    pub fn session(&self) -> crate::doc::Base {
        match &*self.0.lock().ok()? {
            Slot::Open(s) => s.clone(),
            #[cfg(all(feature = "media", not(test)))]
            Slot::Packed(p) => unpacked(p).map(Arc::new),
        }
    }

    /// Without the reader of session files there is nothing to share or pack.
    #[cfg(not(all(feature = "media", not(test))))]
    pub fn share(&mut self, _: &Base) {}
    #[cfg(not(all(feature = "media", not(test))))]
    pub fn pack(&self) {}

    /// Is the one `other` is, when both hold the same session.
    #[cfg(all(feature = "media", not(test)))]
    pub fn share(&mut self, other: &Base) {
        let same = match (self.0.lock(), other.0.try_lock()) {
            (Ok(a), Ok(b)) => match (&*a, &*b) {
                (Slot::Open(Some(a)), Slot::Open(Some(b))) => Arc::ptr_eq(a, b),
                _ => false,
            },
            _ => false,
        };
        if same {
            self.0 = other.0.clone();
        }
    }

    /// Packs it on a thread of its own, unless it is or is about to be. One that would not come
    /// back the same stays as it is.
    #[cfg(all(feature = "media", not(test)))]
    pub fn pack(&self) {
        let open = match self.0.lock().as_deref() {
            Ok(Slot::Open(Some(s))) => s.clone(),
            _ => return,
        };
        let slot = self.0.clone();
        std::thread::spawn(move || {
            let packed = packed(&open).filter(|p| unpacked(p).is_some_and(|b| b == *open));
            if let (Some(p), Ok(mut slot)) = (packed, slot.lock()) {
                *slot = Slot::Packed(p);
            }
        });
    }

    pub fn bytes(&self) -> usize {
        match self.0.lock().as_deref() {
            // A clip in the file's own form, with its fades, chain and lines.
            #[cfg(all(feature = "media", not(test)))]
            Ok(Slot::Open(Some(s))) => {
                4096 + s.tracks.iter().map(|t| t.clips.len()).sum::<usize>() * 1024
            }
            #[cfg(all(feature = "media", not(test)))]
            Ok(Slot::Packed(p)) => p.len(),
            _ => 0,
        }
    }
}

#[cfg(all(feature = "media", not(test)))]
fn packed(s: &crate::session::model::Session) -> Option<Vec<u8>> {
    use std::io::Write;
    let text = serde_json::to_vec(s).ok()?;
    let mut to = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    to.write_all(&text).ok()?;
    to.finish().ok()
}

#[cfg(all(feature = "media", not(test)))]
fn unpacked(p: &[u8]) -> Option<crate::session::model::Session> {
    let text = std::io::BufReader::new(flate2::read::ZlibDecoder::new(p));
    serde_json::from_reader(text).ok()
}
