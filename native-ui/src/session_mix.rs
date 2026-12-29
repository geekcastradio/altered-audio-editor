// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The session's mix made by the app's own engine, for everything that is not listened to live:
//! exports, stems, the package, the video's sound and loudness checks. It reads like an audio file.
//! Pan, volume lines, buses, sends, ducking, stretched and looped clips are in it as they are heard.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::audio::{Audio, LiveSource, MediaSrc};
use crate::engine::graph::{Graph, Mix};
use crate::engine::plan;
use crate::engine::render::Renderer;
use crate::multitrack::{DemoTrack, Master};
use crate::session::model::{MediaRef, Session};
use crate::session_save::{build, media_ref, MediaUse};
use crate::shell::View;
use crate::sound::Source;

const BLOCK: usize = 8_192;

/// What the window shows.
pub struct Shown<'a> {
    pub original: Option<&'a std::path::Path>,
    pub tracks: &'a [DemoTrack],
    pub master: &'a Master,
    pub added: &'a [(usize, MediaSrc)],
    pub rate: u32,
}

/// The session as the engine needs it: every clip's audio in a file. Audio that only lives in
/// memory is written once, to a folder that goes when this does.
#[derive(Debug, Default)]
pub struct PlayFiles {
    /// The session file the window opened, read once.
    pub base: Option<(PathBuf, Session)>,
    /// The media entry made for each piece of added audio.
    files: HashMap<usize, MediaRef>,
    dir: Option<PathBuf>,
}

impl PlayFiles {
    /// The file at `path` was written over: what is known of it is no longer true.
    pub fn forget(&mut self, path: &std::path::Path) {
        self.files.retain(|_, m| m.path != path);
    }

    pub fn session(&mut self, shown: &Shown) -> Result<Session, String> {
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
        let dir = self
            .dir
            .get_or_insert_with(|| {
                static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let own = crate::ram::temp_folder();
                let own = own.unwrap_or_else(|_| std::env::temp_dir());
                own.join(format!("play-{n}"))
            })
            .clone();
        build(base, shown.tracks, shown.master, &media, &mut |idx, src| {
            if let Some(entry) = files.get(&idx) {
                return Ok(entry.clone());
            }
            let entry = media_ref(src, shown.rate, &dir)?;
            files.insert(idx, entry.clone());
            Ok(entry)
        })
    }
}

impl Drop for PlayFiles {
    fn drop(&mut self) {
        if let Some(dir) = &self.dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// The mix of a session at one rate, made as it is read.
pub struct SessionMix {
    session: Session,
    rate: u32,
    total: u64,
    /// Where the next frame comes from, and what was made past the last read.
    at: Mutex<Option<Running>>,
}

struct Running {
    pos: u64,
    mix: Mix,
    left: Vec<f32>,
}

impl std::fmt::Debug for SessionMix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SessionMix({} frames)", self.total)
    }
}

impl SessionMix {
    pub fn new(session: Session, rate: u32) -> Self {
        let end = plan::build(&session, rate)
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter().map(|c| c.start + c.len))
            .max()
            .unwrap_or(0);
        let midi = plan::to_out(plan::midi_end(&session), session.sample_rate, rate);
        Self {
            total: end.max(midi),
            session,
            rate,
            at: Mutex::new(None),
        }
    }

    fn start(&self, from: u64) -> Running {
        let renderer = Renderer::new(plan::build(&self.session, self.rate), from);
        let graph = Graph::new(&self.session, self.rate, true);
        Running {
            pos: from,
            mix: Mix::new(renderer, graph),
            left: Vec::new(),
        }
    }
}

impl LiveSource for SessionMix {
    fn frames(&self) -> u64 {
        self.total
    }

    fn read(&self, frame: u64, out: &mut [f32]) {
        out.fill(0.0);
        let Ok(mut at) = self.at.lock() else { return };
        if at.as_ref().is_none_or(|r| r.pos != frame) {
            *at = Some(self.start(frame));
        }
        let Some(run) = at.as_mut() else { return };
        let gain = plan::master_gain(&self.session);
        let want = self.total.saturating_sub(frame).min(out.len() as u64 / 2) as usize * 2;
        let mut made = vec![Vec::with_capacity(BLOCK * 2)];
        while run.left.len() < want {
            let n = run.mix.render(BLOCK, &mut made);
            if n == 0 {
                break;
            }
            run.left.extend(made[0][..n * 2].iter().map(|v| v * gain));
        }
        let n = want.min(run.left.len());
        out[..n].copy_from_slice(&run.left[..n]);
        run.left.drain(..n);
        run.pos = frame + out.len() as u64 / 2;
    }

    fn read_rt(&self, _: u64, out: &mut [f32]) -> bool {
        // Not for the sound thread: the engine plays the session itself.
        out.fill(0.0);
        false
    }

    fn dropouts(&self) -> u64 {
        0
    }
}

impl View {
    /// The session for the engine, with a file behind every clip.
    pub fn session_on_disk(&self, rate: u32) -> Result<Session, String> {
        let shown = Shown {
            original: self.session_source.as_ref().map(|s| s.0.as_path()),
            tracks: &self.tracks,
            master: &self.master,
            added: &self.media_src,
            rate,
        };
        self.play_files
            .lock()
            .map_err(|e| e.to_string())?
            .session(&shown)
    }

    /// What an export or a loudness check hears: the session through the app's engine, or the open
    /// file. When the engine cannot have it (a clip with no audio behind it), the window's own
    /// simpler mix is used and the status line says so.
    pub fn mix_sources(&mut self, rate: u32) -> Vec<Source> {
        let own = self.sources(rate);
        // Without clips there is nothing to mix. A file that is still being read has none of its
        // sound here yet, but the engine plays it from the disk.
        let silent = own.is_empty() && self.tracks.iter().all(|t| t.clips.is_empty());
        if self.scene == crate::shell::Scene::Waveform || silent {
            return own;
        }
        match self.session_on_disk(rate) {
            Ok(s) => {
                let mix: Arc<dyn LiveSource> = Arc::new(SessionMix::new(s, rate));
                let total = mix.frames();
                vec![Source::plain(Audio::Live(mix), 0, 0, total, 1.0)]
            }
            Err(e) => {
                self.chosen = Some(format!("Mixed without pan and automation: {e}"));
                own
            }
        }
    }
}
