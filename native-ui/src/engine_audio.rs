// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack playback through the app's own engine: what the window shows is put into the app's
//! session type (the way saving does it) and handed to the app's transport, so the native window
//! plays, mixes and runs Voice Chains exactly as the app does. When it cannot (a clip with no
//! audio behind it, no output device), the window plays on its own path and says why.

use std::sync::{Arc, Mutex};

use crate::engine::transport::{Jump, Transport};
use crate::meters::Readings;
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
    /// The levels heard since they were last taken. Asking the transport for its position takes
    /// its levels too, so they are kept here until the meters are fed.
    heard: Option<Readings>,
    /// The loop or skip that plays.
    jump: Option<Jump>,
    /// How often the sound broke up in this playback.
    pub dropouts: u64,
}

impl EngineAudio {
    /// Shares the files the window already keeps for its mixes.
    pub fn new(files: Arc<Mutex<PlayFiles>>) -> Self {
        Self {
            transport: Transport::default(),
            files,
            rate: 0,
            heard: None,
            jump: None,
            dropouts: 0,
        }
    }

    fn session(&mut self, shown: &Shown) -> Result<Session, String> {
        self.files.lock().map_err(|e| e.to_string())?.session(shown)
    }

    /// Plays `shown` from `seconds`, or brings a running playback up to date with it. `span` is the
    /// time selection, which a loop repeats (the whole session without one) and Skip Selection
    /// leaves out.
    pub fn play(
        &mut self,
        shown: &Shown,
        seconds: f64,
        (looping, skipping): (bool, bool),
        span: Option<(f32, f32)>,
    ) -> Result<(), String> {
        let session = self.session(shown)?;
        self.rate = session.sample_rate;
        let at = |s: f32| (f64::from(s.max(0.0)) * f64::from(session.sample_rate)) as u64;
        let span = span.map(|(a, b)| (at(a), at(b)));
        let whole = crate::export::mixdown::session_end(&session);
        let jump = match span {
            Some((start, end)) if looping => Some(Jump::Loop { start, end }),
            Some((start, end)) if skipping => Some(Jump::Skip { start, end }),
            None if looping && whole > 0 => Some(Jump::Loop {
                start: 0,
                end: whole,
            }),
            _ => None,
        };
        let same = self.jump == jump;
        self.jump = jump;
        let near = self
            .position()
            .is_some_and(|at| (at - seconds).abs() < JUMP);
        if near && same {
            return self.transport.sync(&session);
        }
        let from = (seconds.max(0.0) * f64::from(session.sample_rate)) as u64;
        self.transport.play(&session, from, jump)
    }

    pub fn stop(&mut self) {
        self.transport.stop();
    }

    /// The levels heard since the last time, while it plays.
    pub fn take_heard(&mut self) -> Option<Readings> {
        self.position();
        self.heard.take()
    }

    /// Where playback is, in seconds, while it runs.
    pub fn position(&mut self) -> Option<f64> {
        if !self.transport.is_playing() {
            self.heard = None;
            return None;
        }
        let now = self.transport.status();
        self.dropouts = now.underruns;
        let heard = self.heard.get_or_insert_default();
        let more = |kept: &mut [f32; 2], new: [f32; 2]| {
            for (k, n) in kept.iter_mut().zip(new) {
                *k = k.max(n);
            }
        };
        more(&mut heard.master, now.master);
        for (kept, new) in [
            (&mut heard.tracks, now.meters),
            (&mut heard.buses, now.bus_meters),
        ] {
            kept.resize(new.len(), [0.0; 2]);
            for (k, n) in kept.iter_mut().zip(new) {
                more(k, n);
            }
        }
        heard.bed.resize(now.bed_meters.len(), 0.0);
        for (k, n) in heard.bed.iter_mut().zip(now.bed_meters) {
            *k = k.max(n);
        }
        // The chains' readings hold until something new is played.
        heard.track_chains = now.chain_meters;
        heard.bus_chains = now.bus_chain_meters;
        heard.master_chain = now.master_chain_meter;
        Some(now.position as f64 / f64::from(self.rate.max(1)))
    }
}

impl Drop for EngineAudio {
    fn drop(&mut self) {
        self.transport.stop();
    }
}
