// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack playback through the app's own engine: what the window shows is put into the app's
//! session type (the way saving does it) and handed to the app's transport, so the native window
//! plays, mixes and runs Voice Chains exactly as the app does. When it cannot (a clip with no
//! audio behind it, no output device), the window plays on its own path and says why.

use std::sync::{Arc, Mutex};

use crate::engine::transport::Transport;
use crate::session::model::Session;
use crate::session_mix::PlayFiles;
pub use crate::session_mix::Shown;

/// A press further than this from where the engine is (seconds) starts playback again there.
const JUMP: f64 = 0.25;

#[derive(Default)]
pub struct EngineAudio {
    transport: Transport,
    files: Arc<Mutex<PlayFiles>>,
    /// The rate of the session that plays: positions come in its samples.
    rate: u32,
}

impl EngineAudio {
    /// Shares the files the window already keeps for its mixes.
    pub fn new(files: Arc<Mutex<PlayFiles>>) -> Self {
        Self {
            transport: Transport::default(),
            files,
            rate: 0,
        }
    }

    fn session(&mut self, shown: &Shown) -> Result<Session, String> {
        self.files.lock().map_err(|e| e.to_string())?.session(shown)
    }

    /// Plays `shown` from `seconds`, or brings a running playback up to date with it.
    pub fn play(&mut self, shown: &Shown, seconds: f64) -> Result<(), String> {
        let session = self.session(shown)?;
        self.rate = session.sample_rate;
        let near = self
            .position()
            .is_some_and(|at| (at - seconds).abs() < JUMP);
        if near {
            return self.transport.sync(&session);
        }
        let from = (seconds.max(0.0) * f64::from(session.sample_rate)) as u64;
        self.transport.play(&session, from, None)
    }

    pub fn stop(&mut self) {
        self.transport.stop();
    }

    /// The master output's peaks for the audio just heard, while it plays.
    pub fn master_peaks(&self) -> Option<[f32; 2]> {
        self.transport
            .is_playing()
            .then(|| self.transport.status().master)
    }

    /// Where playback is, in seconds, while it runs.
    pub fn position(&self) -> Option<f64> {
        if !self.transport.is_playing() {
            return None;
        }
        let rate = self.rate.max(1);
        Some(self.transport.status().position as f64 / f64::from(rate))
    }
}

impl Drop for EngineAudio {
    fn drop(&mut self) {
        self.transport.stop();
    }
}
