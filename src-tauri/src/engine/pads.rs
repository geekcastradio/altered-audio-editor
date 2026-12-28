// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Soundboard pads heard at once while the session plays or records. Each pad has a player of its
//! own, so pads can sound over each other and over the session. What was played goes on the
//! timeline after the stop, which the interface does.

use std::path::Path;

use super::preview::PreviewPlayer;
use crate::pads_bins::PAD_COUNT;

#[derive(Default)]
pub struct PadPlayers([PreviewPlayer; PAD_COUNT]);

impl PadPlayers {
    /// Plays pad `i` from its start; a pad still sounding starts over.
    pub fn play(&self, i: usize, path: &Path) -> Result<(), String> {
        match self.0.get(i) {
            Some(p) => p.play(path, 0.0, None),
            None => Ok(()),
        }
    }

    pub fn stop(&self) {
        self.0.iter().for_each(PreviewPlayer::stop);
    }
}
