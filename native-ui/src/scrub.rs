// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Dragging the playhead along a ruler in the native window. With "Play audio while scrubbing"
//! on, the sound follows the drag, by the same rule as the web interface
//! (`src-tauri/src/scrubber.rs`).

use crate::scrubber::{ScrubAction, Scrubber, DEFAULT_GAP_MS};
use crate::shell::{Transport, View};
use std::time::Instant;

pub struct Scrub {
    rule: Scrubber,
    /// The pointer's time, in seconds.
    at: f32,
    began: Instant,
}

/// The saved "Play audio while scrubbing" setting, shared with the web interface. Off by default.
#[cfg(all(feature = "media", not(test)))]
pub fn setting(dir: &std::path::Path) -> bool {
    crate::session::preferences::load_preferences(dir)
        .get("app.settings")
        .and_then(|s| s.get("scrubAudio"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

impl View {
    /// The button went down on a ruler at `t` seconds.
    pub(crate) fn scrub_begin(&mut self, t: f32) {
        self.scrub = Some(Scrub {
            rule: Scrubber::new(self.scrub_audio, self.playing, DEFAULT_GAP_MS),
            at: t,
            began: Instant::now(),
        });
        self.playhead = t;
        if self.playing {
            // Already playing: it jumps now, and again where the button is let go.
            self.seek_sound(t);
        }
        self.scrub_to(t);
    }

    /// The pointer is at `t` seconds with the button held.
    pub(crate) fn scrub_to(&mut self, t: f32) {
        let Some(s) = self.scrub.as_mut() else { return };
        s.at = t;
        let now = s.began.elapsed().as_secs_f64() * 1000.0;
        let action = s.rule.move_to(f64::from(t), now);
        // The line stays under the pointer while the short pieces play.
        self.playhead = t;
        if let Some(ScrubAction::Play(at)) = action {
            self.playing = true;
            self.seek_sound(at as f32);
        }
    }

    /// The button was let go.
    pub(crate) fn scrub_end(&mut self) {
        let Some(mut s) = self.scrub.take() else {
            return;
        };
        for action in s.rule.end(f64::from(s.at)) {
            match action {
                ScrubAction::Pause => {
                    if self.playing {
                        self.press(Transport::Play);
                    }
                }
                ScrubAction::Seek(at) => self.seek_sound(at as f32),
                ScrubAction::Play(_) => {}
            }
        }
    }
}
