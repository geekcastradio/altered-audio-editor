// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The window's recorder: the app's own one (`engine/record.rs`), which writes each armed track's
//! take to disk as it runs. Opening inputs for the meters and finishing a take can take a moment,
//! so both are done off the window's thread.

use crate::engine::{keys, record as engine};
use crate::midi_take::Played;
use crate::session::model::Track;
use crate::sound::{Recorder, TakeAsk, TakeDone, TakesNow};
use serde_json::Value;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

type Finished = Result<Vec<TakeDone>, String>;

#[derive(Default)]
pub struct AppRecorder {
    inner: Arc<engine::Recorder>,
    ending: Option<Receiver<Finished>>,
    /// The inputs being opened or closed for their meters: the recorder is not asked meanwhile,
    /// because it would wait.
    metering: Option<Receiver<()>>,
}

fn target(ask: TakeAsk) -> engine::RecordTarget {
    engine::RecordTarget {
        key: ask.key,
        input: ask.input,
        channels: ask.channels,
        name: ask.name,
        monitor: ask.monitor,
        chain: ask.chain.and_then(|c| serde_json::from_value(c).ok()),
        keep_secs: ask.keep,
    }
}

impl AppRecorder {
    fn meter(&mut self, work: impl FnOnce(&engine::Recorder) + Send + 'static) {
        let before = self.metering.take();
        let inner = self.inner.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            // One after another, in the order they were asked for.
            if let Some(before) = before {
                let _ = before.recv();
            }
            work(&inner);
            let _ = tx.send(());
        });
        self.metering = Some(rx);
    }
}

impl Recorder for AppRecorder {
    fn start(&mut self, asks: Vec<TakeAsk>, dir: Option<&Path>) -> Result<(), String> {
        let targets: Vec<_> = asks.into_iter().map(target).collect();
        let Some(dir) = dir else {
            self.meter(move |r| {
                let _ = r.start(targets, None);
            });
            return Ok(());
        };
        if let Some(before) = self.metering.take() {
            let _ = before.recv();
        }
        self.inner.start(targets, Some(dir.to_path_buf()))
    }

    fn stop(&mut self) {
        let (tx, rx) = channel();
        let inner = self.inner.clone();
        std::thread::spawn(move || {
            let done = |t: engine::Take| TakeDone {
                key: t.key,
                path: t.path,
                rate: t.sample_rate,
                channels: t.channels,
                frames: t.length,
                lead: t.lead,
            };
            let takes = inner.stop();
            let _ = tx.send(takes.map(|all| all.into_iter().map(done).collect()));
        });
        self.ending = Some(rx);
    }

    fn finished(&mut self) -> Option<Finished> {
        let got = match self.ending.as_ref()?.try_recv() {
            Ok(got) => got,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("the recorder stopped".into()),
        };
        self.ending = None;
        Some(got)
    }

    fn now(&mut self) -> TakesNow {
        if self.ending.is_some() {
            return TakesNow::default();
        }
        if let Some(m) = &self.metering {
            if matches!(m.try_recv(), Err(TryRecvError::Empty)) {
                return TakesNow::default();
            }
            self.metering = None;
        }
        let s = self.inner.status();
        TakesNow {
            seconds: s.seconds,
            peak: s.peak,
            peaks: s.live.iter().map(|(k, l)| (k.clone(), l.peak)).collect(),
            note: s.monitor_note.or_else(keys::take_note),
            lost: s.lost_note,
            silent: s.silent,
            kept: s.kept.into_iter().collect(),
            rate: s.rate,
            block: engine::LIVE_BLOCK,
            live: match s.recording {
                true => s
                    .live
                    .into_iter()
                    .map(|(k, l)| (k, l.channels, l.blocks))
                    .collect(),
                false => Vec::new(),
            },
        }
    }

    fn chains(&mut self, asks: Vec<TakeAsk>) {
        let targets: Vec<_> = asks.into_iter().map(target).collect();
        if self.metering.is_none() && self.ending.is_none() {
            self.inner.follow(&targets);
        } else {
            self.meter(move |r| r.follow(&targets));
        }
    }

    fn keys(&mut self, tracks: Vec<(usize, Value)>, tempo: Value, bound: Vec<(u8, u8)>) {
        let armed = tracks.into_iter().filter_map(|(i, t)| {
            let t: Track = serde_json::from_value(t).ok()?;
            keys::armed_of(&[t], |_, _| i.to_string()).pop()
        });
        let tempo = serde_json::from_value(tempo).unwrap_or_default();
        keys::follow(armed.collect(), tempo, bound.into_iter().collect());
    }

    fn keys_begin(&mut self) {
        keys::begin();
    }

    fn keys_took(&mut self) -> Vec<(usize, Vec<Played>)> {
        crate::keys_in::by_track(keys::finish())
    }

    fn close_meters(&mut self) {
        self.meter(|r| r.stop_monitor());
    }
}
