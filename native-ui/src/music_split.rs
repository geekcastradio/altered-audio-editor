// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Remove Music: the selected clips, or recordings from disk, split into voice and music on
//! this computer, and the part to keep. The splitting (`remover_run.rs`) and its words are the
//! app's own; the model file is set up in Settings > Music Remover.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::audio::MediaSrc;
use crate::export::encode::FormatKind;
use crate::form::Face;
use crate::form::Form;
use crate::modal::{foot, working, Foot, Kind, Modal, Told};
use crate::multitrack::DemoClip;
use crate::music_midi_rules::{
    files_summary, overall_progress, remover_summary, result_name, Keep, RemoverFiles as FilesDone,
};
use crate::music_remover::{model_path, separator_path, Engine};
use crate::remover_run::{split_clip, split_files, RemoverJob, Say, Tools};
use crate::shell::{Scene, View};
use crate::theme::*;

const APP: &str = "app.settings";
const ENGINES: [(&str, Engine, &str); 2] = [
    ("demucs", Engine::Demucs, "Demucs"),
    ("mdx", Engine::Mdx, "MDX-Net (Voc FT)"),
];
const KEEPS: [(&str, Keep, &str); 2] = [
    ("voice", Keep::Voice, "The voice (takes the music out)"),
    ("music", Keep::Music, "The music (takes the voice out)"),
];
const FORMATS: [(&str, &str); 4] = [
    ("wav", "WAV (largest, no loss)"),
    ("flac", "FLAC (about half the size, no loss)"),
    ("mp3", "MP3 (smallest, a little loss)"),
    ("m4a", "M4A, AAC (small, a little loss)"),
];

#[derive(Clone)]
pub struct Split {
    engine: usize,
    /// This build has the separator, and which models are in place.
    separator: bool,
    models: [bool; 2],
    /// Recordings from disk rather than clips.
    disk: bool,
    clips: usize,
    pub files: Vec<PathBuf>,
    keep: usize,
    format: usize,
    said: String,
    job: RemoverJob,
}

/// The folder of the models people add.
fn models_dir(v: &View) -> PathBuf {
    let dir = v.settings_dir.clone().unwrap_or_default();
    dir.join("models")
}

/// What an answer means, in small print under it.
fn why(f: &mut Form, text: &str) {
    let b = f.at(18.0, f.width() - 18.0, 17.0);
    f.text(b, text, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
    f.y += 22.0;
}

impl Split {
    fn ready(&self) -> bool {
        self.separator && self.models[self.engine]
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        f.para("Splits recordings into voice and music, then keeps the part you pick. It runs on this computer's graphics card, so nothing is sent anywhere. Your original files are not changed. Long recordings take a few minutes, so try a short one first.", TEXT_DIM);
        if !self.separator {
            f.advice("This build of the editor does not include the separator program, so Remove Music is not available in it.");
            return;
        }
        if self.models == [false, false] {
            f.advice(
                "No model is set up yet. Add one in Settings > Music Remover, then come back here.",
            );
            let b = f.at(0.0, 230.0, 26.0);
            f.main_button(b, "Open Settings > Music Remover", true, "split-settings");
            f.y += 36.0;
            return;
        }
        const NAMES: f32 = 150.0;
        let free = share.is_none();
        let b = f.row("Model", NAMES);
        f.pick(b, ENGINES[self.engine].2, free, "list:engine");
        if !self.models[self.engine] {
            f.advice("This model has no file yet. Add it in Settings > Music Remover, or pick another model.");
            let b = f.at(0.0, 190.0, 26.0);
            f.button(b, "Music Remover Settings...", free, "split-settings");
            f.y += 36.0;
        }
        f.boxed("Split", |f| {
            let on = |act: &'static str| if free { act } else { "none" };
            let n = self.clips;
            match n {
                0 => f.no_answer("The selected clips in this session (none selected)"),
                _ => {
                    let words = format!("The selected clips in this session ({n})");
                    f.answer(!self.disk, &words, on("split-source:0"));
                }
            }
            why(f, "Each clip is swapped for a copy on the new file. One undo puts the originals back.");
            f.answer(self.disk, "Recordings from disk", on("split-source:1"));
            why(f, "No session needed. Each result is a new file in a folder you pick.");
        });
        let b = f.row("Keep", NAMES);
        f.pick(b, KEEPS[self.keep].2, free, "list:keep");
        if self.disk {
            let b = f.row("Save as", NAMES);
            f.pick(b, FORMATS[self.format].1, free, "list:format");
            let said = match self.files.len() {
                0 => "No recordings chosen yet.".to_string(),
                1 => "1 recording chosen.".to_string(),
                n => format!("{n} recordings chosen."),
            };
            let wide = f.width();
            let b = f.at(0.0, wide - 170.0, 26.0);
            f.text(b, &said, FONT_SIZE, TEXT_DIM, Face::Plain);
            let b = f.at(wide - 160.0, 160.0, 26.0);
            f.button(b, "Choose Recordings...", free, "split-choose");
            f.y += 36.0;
        }
        if let Some(share) = share {
            working(f, share, "Splitting into voice and music");
        }
        for line in self.said.lines() {
            f.advice(line);
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let mut out = vec![foot("Close", "close")];
        let any = if self.disk {
            !self.files.is_empty()
        } else {
            self.clips > 0
        };
        out.push(
            foot("Remove Music", "split-go")
                .main()
                .when(self.ready() && any),
        );
        out
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let rows = |names: Vec<String>| {
            names
                .into_iter()
                .enumerate()
                .map(|(i, n)| (n, format!("split-{which}:{i}")))
                .collect()
        };
        match which {
            "engine" => rows(
                ENGINES
                    .iter()
                    .zip(self.models)
                    .map(|(e, has)| {
                        format!("{}{}", e.2, if has { "" } else { " (needs its file)" })
                    })
                    .collect(),
            ),
            "keep" => rows(KEEPS.iter().map(|k| k.2.to_string()).collect()),
            "format" => rows(FORMATS.iter().map(|k| k.1.to_string()).collect()),
            _ => {
                let mut all = rows(vec![
                    format!("The selected clips in this session ({})", self.clips),
                    "Recordings from disk".into(),
                ]);
                if self.clips == 0 {
                    all.remove(0);
                }
                all
            }
        }
    }

    /// Cancel was pressed.
    pub(crate) fn stop(&self) {
        self.job.cancel();
    }
}

/// The clips that can be split, and how many are locked or looped or stretched.
fn sorted(v: &View) -> (Vec<(usize, usize)>, usize, usize) {
    if v.scene != Scene::Multitrack {
        return Default::default();
    }
    let all = v.chosen_clips();
    let clip = |at: &(usize, usize)| &v.tracks[at.0].clips[at.1];
    let open: Vec<_> = all.iter().copied().filter(|a| !clip(a).locked).collect();
    let work: Vec<_> = open
        .iter()
        .copied()
        .filter(|a| clip(a).looped.is_none() && clip(a).stretch.is_none())
        .collect();
    let (locked, unsuitable) = (all.len() - open.len(), open.len() - work.len());
    (work, locked, unsuitable)
}

impl View {
    /// Runs Clip > Remove Music. False when `path` is something else.
    pub(crate) fn split_command(&mut self, path: &str) -> bool {
        if path != "Clip > Remove Music..." {
            return false;
        }
        let dir = models_dir(self);
        let clips = sorted(self).0.len();
        let saved = self.saved_value(APP);
        let engine = ENGINES
            .iter()
            .position(|e| saved["musicRemoverEngine"] == e.0)
            .unwrap_or(1);
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Split(Split {
                engine,
                separator: separator_path().is_some(),
                models: ENGINES.map(|e| model_path(e.1, &dir).is_some()),
                disk: clips == 0,
                clips,
                files: Vec::new(),
                keep: 0,
                format: 1,
                said: String::new(),
                job: RemoverJob::default(),
            }),
            job: None,
        });
        true
    }

    fn split_now(&mut self) -> Option<&mut Split> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Split(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn split_act(&mut self, what: &str, rest: &str) {
        let n: usize = rest.parse().unwrap_or(0);
        let Some(s) = self.split_now() else { return };
        match what {
            "split-engine" => {
                s.engine = n.min(1);
                let id = ENGINES[s.engine].0;
                self.save_preference(APP, |v| v["musicRemoverEngine"] = id.into());
            }
            "split-source" => s.disk = n == 1,
            "split-keep" => s.keep = n.min(1),
            "split-format" => s.format = n.min(3),
            "split-choose" => self.want_split_files = true,
            "split-settings" => {
                self.close_modal();
                let (w, h) = (self.size.0, self.size.1);
                self.choose("Edit > Settings > Music Remover", w, h);
            }
            "split-go" => {
                s.said.clear();
                if s.disk {
                    self.want_split_folder = true;
                } else if let Err(e) = self.split_clips() {
                    self.split_said(&e);
                }
            }
            _ => {}
        }
    }

    fn split_said(&mut self, what: &str) {
        if let Some(s) = self.split_now() {
            s.said = what.to_string();
        }
    }

    pub fn split_files_picked(&mut self, files: Vec<PathBuf>) {
        if let Some(s) = self.split_now().filter(|_| !files.is_empty()) {
            s.files = files;
        }
    }

    /// Splits the recordings from disk into `folder`.
    pub fn split_into(&mut self, folder: &Path) {
        let models = models_dir(self);
        let Some(s) = self.split_now() else { return };
        let (s, folder) = (s.clone(), folder.to_path_buf());
        self.modal_work(move |told| {
            let (id, keep, _) = KEEPS[s.keep];
            let format = FORMATS[s.format].0;
            let kind = FormatKind::from_extension(format).unwrap_or(FormatKind::Wav);
            let n = s.files.len() as f64;
            let tell = teller(told, move |file, p| {
                overall_progress(file.unwrap_or(0) as f64, n, p)
            });
            let said = Tools::find(ENGINES[s.engine].1, &models, id)
                .and_then(|t| split_files(&s.files, &folder, id, kind, &t, &s.job, &tell))
                .map_or_else(
                    |e| e,
                    |r| {
                        let done = FilesDone {
                            done: r.done.len(),
                            failed: r.failed.into_iter().map(|f| (f.name, f.reason)).collect(),
                            stopped: r.stopped,
                        };
                        files_summary(&done, keep, &folder.to_string_lossy(), format)
                    },
                );
            Box::new(move |v: &mut View| v.split_said(&said))
        });
    }

    fn split_clips(&mut self) -> Result<(), String> {
        let (work, locked, unsuitable) = sorted(self);
        if work.is_empty() {
            return Err("Select a clip that is not locked, looped or stretched.".into());
        }
        let beside = self
            .session_folder()
            .ok_or("Save the session first. The new audio is kept in a folder next to it.")?;
        let folder = beside.join("Music Removed");
        let rate = self.session_now()?.sample_rate;
        let session = self.session_on_disk(rate)?;
        let (models, play) = (models_dir(self), self.rate_now());
        let was: Vec<DemoClip> = work
            .iter()
            .map(|(i, j)| self.tracks[*i].clips[*j].clone())
            .collect();
        let Some(s) = self.split_now().map(|s| s.clone()) else {
            return Ok(());
        };
        s.job.1.store(false, std::sync::atomic::Ordering::SeqCst);
        self.modal_work(move |told| {
            let (id, keep, _) = KEEPS[s.keep];
            let n = work.len() as f64;
            let make = || {
                let tools = Tools::find(ENGINES[s.engine].1, &models, id)?;
                let mut made = Vec::new();
                for (k, (at, clip)) in work.iter().zip(&was).enumerate() {
                    if s.job.1.load(std::sync::atomic::Ordering::SeqCst) {
                        return Err("Cancelled. Nothing changed.".to_string());
                    }
                    let own = session
                        .tracks
                        .get(at.0)
                        .and_then(|t| t.clips.get(at.1))
                        .ok_or("The clip is gone.")?;
                    let tell = teller(told, move |_, p| overall_progress(k as f64, n, p));
                    let name = result_name(&clip.name, keep);
                    let path =
                        split_clip(&session, own.id, &folder, &name, id, &tools, &s.job, &tell)?;
                    let wave = crate::media::wave_data(&path)?;
                    let audio = crate::sound::decode(&path, play)?;
                    made.push((path, wave, audio));
                }
                Ok(made)
            };
            let made = make();
            Box::new(move |v: &mut View| {
                let made = match made {
                    Ok(m) => m,
                    Err(e) => return v.split_said(&e),
                };
                let same = work.iter().zip(&was).all(|(at, c)| {
                    v.tracks.get(at.0).and_then(|t| t.clips.get(at.1)) == Some(c)
                });
                if !same {
                    return v.split_said("The clips changed while they were being split. Nothing was changed; the new files are kept.");
                }
                let mut tracks = v.tracks.clone();
                for (at, (path, wave, audio)) in work.iter().zip(made) {
                    let wave = Arc::new(wave);
                    v.media.push(Some(wave.clone()));
                    let number = v.media.len() - 1;
                    v.set_pcm(&wave, audio);
                    v.media_src.push((number, MediaSrc::File(path)));
                    let clip = &mut tracks[at.0].clips[at.1];
                    clip.media = Some(number);
                    clip.offset = 0.0;
                }
                v.replace_tracks("Remove Music", tracks);
                v.choose_clips(&work);
                v.split_said(&remover_summary(work.len(), keep, locked, unsuitable));
            })
        });
        Ok(())
    }
}

/// Passes on how far it is to the dialog's bar.
fn teller(told: &Told, share: impl Fn(Option<usize>, f64) -> f64) -> impl Fn(Option<usize>, Say) {
    let told = told.clone();
    move |file, say| {
        if let Say::Progress(p) = say {
            told.share(share(file, p) as f32);
        }
    }
}
