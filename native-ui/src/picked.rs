// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Several clips selected at once: Ctrl and a press adds or takes away one, and moving, deleting
//! and the clip commands act on all of them.

use crate::multitrack::DemoClip;
use crate::shell::View;

/// The clip the others were selected with, and those others.
pub type Also = ((usize, usize), Vec<(usize, usize)>);

impl View {
    /// M, S, R or Mono on a track (`which` as in `Edit::Toggle`). With one solo at a time, S on a
    /// track takes the others' off, in the same step.
    pub fn press_toggle(&mut self, track: usize, which: usize) {
        let on = self.tracks.get(track).is_some_and(|t| t.solo);
        let others = self
            .tracks
            .iter()
            .enumerate()
            .any(|(i, t)| i != track && t.solo);
        if which == 1 && self.solo_exclusive && !on && others {
            let mut after = self.tracks.clone();
            for (i, t) in after.iter_mut().enumerate() {
                t.solo = i == track;
            }
            self.arrange("Solo Track", after);
            return;
        }
        self.edit(crate::edits::Edit::Toggle { track, which });
    }

    /// Every selected clip, as track and place, the first being the one last pressed.
    pub fn chosen_clips(&self) -> Vec<(usize, usize)> {
        let there = |c: &(usize, usize)| self.tracks.get(c.0).is_some_and(|t| c.1 < t.clips.len());
        let Some(first) = self.selected_clip.filter(there) else {
            return Vec::new();
        };
        let mut out = vec![first];
        if let Some((_, more)) = self.also.as_ref().filter(|(of, _)| *of == first) {
            out.extend(more.iter().copied().filter(|c| *c != first && there(c)));
        }
        out
    }

    /// Selects these clips.
    pub fn choose_clips(&mut self, clips: &[(usize, usize)]) {
        self.selected_clip = clips.first().copied();
        self.also = clips
            .split_first()
            .filter(|(_, rest)| !rest.is_empty())
            .map(|(first, rest)| (*first, rest.to_vec()));
    }

    /// The chosen clips themselves, to find them again after a step back or forward.
    pub(crate) fn chosen_kept(&self) -> Vec<((usize, usize), DemoClip)> {
        let of = |c: (usize, usize)| (c, self.tracks[c.0].clips[c.1].clone());
        self.chosen_clips().into_iter().map(of).collect()
    }

    /// Chooses the clips that are still there.
    pub(crate) fn choose_kept(&mut self, was: Vec<((usize, usize), DemoClip)>) {
        let same = |a: &DemoClip, b: &DemoClip| {
            a.more.id == b.more.id && a.origin == b.origin && a.media == b.media && a.name == b.name
        };
        let mut now: Vec<(usize, usize)> = Vec::new();
        for (at, clip) in &was {
            let there = |c: &(usize, usize)| {
                let k = self.tracks.get(c.0).and_then(|t| t.clips.get(c.1));
                k.is_some_and(|k| same(k, clip))
            };
            let all = self.tracks.iter().enumerate();
            let mut all = all.flat_map(|(i, t)| (0..t.clips.len()).map(move |j| (i, j)));
            let found = Some(*at)
                .filter(there)
                .or_else(|| all.find(|c| there(c) && !now.contains(c)));
            now.extend(found);
        }
        self.choose_clips(&now);
    }

    /// A press on a clip. Alone it selects it (or keeps a selection it is part of, to be dragged);
    /// with Ctrl it adds or takes it away, and true says there is nothing to drag.
    pub(crate) fn pick_clip(&mut self, at: (usize, usize)) -> bool {
        let mut now = self.chosen_clips();
        let had = now.contains(&at);
        if self.ctrl {
            now.retain(|c| *c != at);
            if !had {
                now.insert(0, at);
            }
            self.choose_clips(&now);
            return true;
        }
        if had {
            now.retain(|c| *c != at);
            now.insert(0, at);
            self.choose_clips(&now);
        } else {
            self.selected_clip = Some(at);
            #[cfg(all(feature = "media", not(test)))]
            self.follow_group(at);
        }
        false
    }

    /// Takes every selected clip off its track.
    pub(crate) fn delete_chosen(&mut self) {
        let gone = self.chosen_clips();
        let mut after = self.tracks.clone();
        for (i, t) in after.iter_mut().enumerate() {
            let mut j = 0;
            t.clips.retain(|_| {
                j += 1;
                !gone.contains(&(i, j - 1))
            });
        }
        self.arrange("Delete Clips", after);
        self.selected_clip = None;
        self.also = None;
    }
}
