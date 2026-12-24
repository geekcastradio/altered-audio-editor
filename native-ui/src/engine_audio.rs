// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack playback through the app's own engine: what the window shows is put into the app's
//! session type (the way saving does it) and handed to the app's transport, so the native window
//! plays, mixes and runs Voice Chains exactly as the app does. When it cannot (a clip with no
//! audio behind it, no output device), the window plays on its own path and says why.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::audio::MediaSrc;
use crate::engine::transport::Transport;
use crate::multitrack::{DemoTrack, Master};
use crate::session::model::{MediaRef, Session};
use crate::session_save::{build, media_ref, MediaUse};

/// A press further than this from where the engine is (seconds) starts playback again there.
const JUMP: f64 = 0.25;

#[derive(Default)]
pub struct EngineAudio {
    transport: Transport,
    /// The session file the window opened, read once.
    base: Option<(PathBuf, Session)>,
    /// The media entry made for each piece of added audio, so a WAV is written only once.
    files: HashMap<usize, MediaRef>,
}

/// What the window shows.
pub struct Shown<'a> {
    pub original: Option<&'a std::path::Path>,
    pub tracks: &'a [DemoTrack],
    pub master: &'a Master,
    pub added: &'a [(usize, MediaSrc)],
    pub rate: u32,
}

/// Where audio that only lives in memory is written so the engine can read it.
fn cache_dir() -> PathBuf {
    std::env::temp_dir().join(format!("aae-native-play-{}", std::process::id()))
}

impl EngineAudio {
    fn session(&mut self, shown: &Shown) -> Result<Session, String> {
        if let Some(path) = shown.original {
            if self.base.as_ref().is_none_or(|b| b.0 != path) {
                let opened = crate::session::file::open(path).map_err(|e| e.to_string())?;
                self.base = Some((path.to_path_buf(), opened.session));
                self.files.clear();
            }
        } else if self.base.as_ref().is_none_or(|b| b.0 != PathBuf::new()) {
            self.base = Some((PathBuf::new(), Session::new("Playback", shown.rate)));
            self.files.clear();
        }
        let Some((_, base)) = self.base.as_ref() else {
            return Err("there is no session to play".into());
        };
        let media = MediaUse {
            added: shown.added,
            rate: shown.rate,
        };
        let files = &mut self.files;
        let dir = cache_dir();
        build(base, shown.tracks, shown.master, &media, &mut |idx, src| {
            if let Some(entry) = files.get(&idx) {
                return Ok(entry.clone());
            }
            let entry = media_ref(src, shown.rate, &dir)?;
            files.insert(idx, entry.clone());
            Ok(entry)
        })
    }

    /// Plays `shown` from `seconds`, or brings a running playback up to date with it.
    pub fn play(&mut self, shown: &Shown, seconds: f64) -> Result<(), String> {
        let session = self.session(shown)?;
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
        let rate = self.base.as_ref()?.1.sample_rate.max(1);
        Some(self.transport.status().position as f64 / f64::from(rate))
    }
}

impl Drop for EngineAudio {
    fn drop(&mut self) {
        self.transport.stop();
        let _ = std::fs::remove_dir_all(cache_dir());
    }
}
