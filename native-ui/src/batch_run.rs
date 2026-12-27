// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Batch Convert at work: each file is converted by the app's own converter on a thread beside the
//! window, which hears how far it is.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;

use serde_json::{json, Value};

use crate::batch::{context, Status};
use crate::batch_carry::{carry, finish_tags, BatchJob};
use crate::batch_rules as rules;
use crate::export::convert::{convert_with, Converted, Shaping};
use crate::export::encode::OutputFormat;
use crate::session::model::EffectChain;
use crate::shell::View;

/// A file's id, where it stands, its share and a note.
type Report = (String, Status, f64, Option<String>);

pub struct Running {
    told: Receiver<Report>,
    stop: Arc<AtomicBool>,
    working: &'static str,
    done: usize,
    failed: usize,
    stopped: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

struct Work {
    jobs: Vec<BatchJob>,
    format: OutputFormat,
    overwrite: bool,
    copy: bool,
    chain: Option<EffectChain>,
    shape: Shaping,
}

fn run(w: Work, stop: &AtomicBool, tx: &Sender<Report>) {
    for job in w.jobs {
        if stop.load(Ordering::Relaxed) {
            let _ = tx.send((job.id, Status::Stopped, 0.0, None));
            continue;
        }
        let say = |status, share, note| {
            let _ = tx.send((job.id.clone(), status, share, note));
        };
        say(Status::Running, 0.0, None);
        let carried = carry(&job, w.copy);
        let mut last = 0.0;
        // A file the program plays from does not stand in the way of the new one.
        if job.dest.exists() {
            let _ = crate::audio::let_go(&job.dest);
        }
        let out = convert_with(
            &job.source,
            &job.dest,
            &w.format,
            w.overwrite,
            w.chain.as_ref(),
            &w.shape,
            stop,
            |d, all| {
                let p = if all > 0 { d as f64 / all as f64 } else { 0.0 };
                if p - last >= 0.02 {
                    last = p;
                    say(Status::Running, p, None);
                }
            },
        );
        match out {
            // A tag problem is a note on a finished file, not a failure.
            Ok(Converted::Done { .. }) => {
                say(Status::Done, 1.0, finish_tags(&job, carried).err());
            }
            Ok(Converted::Cancelled) => say(Status::Stopped, 0.0, None),
            Err(e) => say(Status::Failed, 0.0, Some(e.to_string())),
        }
    }
}

/// What the level work asks of the converter.
fn shaping(l: &rules::Level) -> Shaping {
    let Some(s) = rules::shaping_for(l) else {
        return Shaping::default();
    };
    Shaping {
        normalize_db: s.normalize_db,
        fade_in_ms: s.fade_in_ms,
        fade_out_ms: s.fade_out_ms,
        loudness_lufs: s.loudness_lufs,
        ceiling_db: Some(s.ceiling_db),
        trim_db: s.trim_db,
        trim_keep_ms: s.trim_keep_ms,
    }
}

impl View {
    /// Puts files on the list: a folder gives the audio in it, and a zip what is packed in it.
    pub fn batch_add(&mut self, paths: Vec<PathBuf>) {
        let mut plain = Vec::new();
        for p in paths {
            let zip = |e: &std::ffi::OsStr| e.eq_ignore_ascii_case("zip");
            if p.extension().is_some_and(zip) {
                match crate::codecs::extract_audio(&p) {
                    Ok(all) => plain.extend(all),
                    Err(e) => return self.went_wrong(&e),
                }
            } else {
                plain.push(p);
            }
        }
        let files = crate::codecs::expand_paths(&plain);
        if files.is_empty() && !plain.is_empty() {
            self.chosen = Some("There are no audio files there.".into());
            return;
        }
        let had = self.batch.add(files);
        if had > 0 {
            self.chosen = Some(format!("{had} already in the list."));
        }
    }

    /// The chain the picked preset stands for. An error when that preset is gone.
    fn batch_chain(&self) -> Result<Option<EffectChain>, String> {
        let Some(name) = &self.batch.settings.process else {
            return Ok(None);
        };
        let gone = || format!("The preset \"{name}\" is gone. Pick another, or None.");
        let preset = self.batch_preset(name).ok_or_else(gone)?;
        let known = crate::dsp::effects::full_catalog();
        let known = known.into_iter().map(|e| e.id.to_string()).collect();
        let mut id = || uuid::Uuid::new_v4().to_string();
        let chain: Value = crate::voice_chain::preset_chain(&preset, &known, &mut id);
        let bad = |e| format!("The preset could not be read: {e}");
        serde_json::from_value(chain).map(Some).map_err(bad)
    }

    /// Converts every file that is not done and has nothing in its way.
    pub(crate) fn batch_start(&mut self) {
        let ids = self.batch.waiting();
        if self.batch.busy() || ids.is_empty() {
            return;
        }
        let chain = match self.batch_chain() {
            Ok(c) => c,
            Err(e) => return self.chosen = Some(e),
        };
        let b = &mut self.batch;
        let s = &b.settings;
        let format = match crate::export_run::encoder_format(&s.format) {
            Ok(f) => f,
            Err(e) => return self.chosen = Some(e),
        };
        let shape = shaping(&s.level);
        let (dests, count) = (b.dests(), b.files.len());
        let mut jobs = Vec::new();
        for (i, f) in b.files.iter_mut().enumerate() {
            if !ids.contains(&f.id) {
                continue;
            }
            let tags = rules::tags_for(&s.tags, &f.source, s.format.kind, &context(i + 1, count));
            let tags = tags.map(|all| all.into_iter().map(|(k, v)| (k.to_string(), json!(v))));
            let tags = tags.map(|all| Value::Object(all.collect()));
            jobs.push(BatchJob {
                id: f.id.clone(),
                source: PathBuf::from(&f.source),
                dest: PathBuf::from(&dests[i].1),
                tags: tags.and_then(|t| serde_json::from_value(t).ok()),
            });
            (f.status, f.share, f.stage, f.note) = (Status::Waiting, 0.0, "Waiting", None);
        }
        let working = match chain.is_some() || shape != Shaping::default() {
            true => "Processing",
            false => "Converting",
        };
        let work = Work {
            jobs,
            format,
            overwrite: s.overwrite,
            copy: s.copy_tags,
            chain,
            shape,
        };
        let (tx, told) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let halt = stop.clone();
        std::thread::spawn(move || run(work, &halt, &tx));
        b.running = Some(Running {
            told,
            stop,
            working,
            done: 0,
            failed: 0,
            stopped: false,
        });
    }

    pub(crate) fn batch_stop(&mut self) {
        if let Some(r) = &self.batch.running {
            r.stop.store(true, Ordering::Relaxed);
        }
    }

    fn batch_told(&mut self, (id, status, share, note): Report) {
        let b = &mut self.batch;
        let Some(run) = b.running.as_mut() else {
            return;
        };
        match status {
            Status::Done => run.done += 1,
            Status::Failed => run.failed += 1,
            Status::Stopped => run.stopped = true,
            _ => {}
        }
        let stage = match status {
            Status::Running => run.working,
            Status::Done => "Saved",
            Status::Failed => "Not saved",
            _ => "",
        };
        if let Some(f) = b.files.iter_mut().find(|f| f.id == id) {
            (f.status, f.share, f.stage, f.note) = (status, share, stage, note);
        }
    }

    fn batch_ended(&mut self) {
        let b = &mut self.batch;
        let Some(run) = b.running.take() else { return };
        if b.settings.remove_done {
            b.files.retain(|f| f.status != Status::Done);
        }
        let files = if run.done == 1 { "file" } else { "files" };
        let mut said = format!("Converted {} {files}", run.done);
        if run.failed > 0 {
            said.push_str(&format!(", {} failed", run.failed));
        }
        if run.stopped {
            said.push_str(", stopped early");
        }
        self.chosen = Some(format!("{said}."));
    }

    /// Takes what the worker has said. True while it is still at work.
    pub fn batch_poll(&mut self) -> bool {
        loop {
            let Some(run) = self.batch.running.as_ref() else {
                return false;
            };
            match run.told.try_recv() {
                Ok(r) => self.batch_told(r),
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => self.batch_ended(),
            }
        }
    }

    /// Waits for the whole run (tests and picture rendering).
    pub fn batch_wait(&mut self) {
        while let Some(run) = self.batch.running.as_ref() {
            match run.told.recv() {
                Ok(r) => self.batch_told(r),
                Err(_) => self.batch_ended(),
            }
        }
    }

    /// The folder the picker starts in for Output Settings.
    pub fn batch_folder(&self) -> Option<&Path> {
        self.batch.settings.folder.as_deref().map(Path::new)
    }
}
