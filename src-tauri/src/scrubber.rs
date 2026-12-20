// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Audible scrubbing: dragging the playhead along the ruler plays the audio under it.
//! Playback restarts at the pointer at most every `gap` ms, and stops when the button is let
//! go with the playhead where the pointer ended. Only while stopped, and only when the
//! setting is on. The Rust copy of `src/panels/editor/scrubber.ts`, tested against
//! `shared-fixtures/scrubber.json`. It returns what the transport should do instead of
//! calling it, so the caller owns the (async) transport.

/// One thing the transport is asked to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrubAction {
    Play(f64),
    Pause,
    Seek(f64),
}

pub struct Scrubber {
    started: bool,
    last_at: f64,
    last_pos: f64,
    gap: f64,
    /// True when this drag plays audio: the setting is on and nothing was playing when it began.
    pub active: bool,
}

/// The default gap between restarts, in ms.
pub const DEFAULT_GAP_MS: f64 = 70.0;

impl Scrubber {
    pub fn new(enabled: bool, transport_playing: bool, gap: f64) -> Self {
        Self {
            started: false,
            last_at: f64::NEG_INFINITY,
            last_pos: f64::NAN,
            gap,
            active: enabled && !transport_playing,
        }
    }

    /// The pointer is at `pos` (samples) at time `now` (ms).
    pub fn move_to(&mut self, pos: f64, now: f64) -> Option<ScrubAction> {
        if !self.active || pos == self.last_pos {
            return None;
        }
        if now - self.last_at < self.gap {
            return None;
        }
        self.last_at = now;
        self.last_pos = pos;
        self.started = true;
        Some(ScrubAction::Play(pos))
    }

    /// The button was let go at `pos`: stop and leave the playhead there.
    pub fn end(&mut self, pos: f64) -> Vec<ScrubAction> {
        let mut out = Vec::new();
        if self.started {
            out.push(ScrubAction::Pause);
        }
        out.push(ScrubAction::Seek(pos));
        out
    }
}
