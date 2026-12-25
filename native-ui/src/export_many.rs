// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Exports of more than one file: a WAV for each track (stems), and a file for each range of the
//! Playlist panel. Each is mixed by the app's own code beside the window, one after another.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::export::mixdown::MixdownRequest;
use crate::export_box::file_safe;
use crate::export_run::{self, encoder_format, MixJob};
use crate::form::Form;
use crate::modal::{foot, working, Foot, Kind, Modal};
use crate::output_format::{self as of, Src};
use crate::session::model::Session;
use crate::shell::View;
use crate::theme::*;

/// One file to write, and what is shown while it is.
struct One {
    path: PathBuf,
    req: MixdownRequest,
    title: String,
}

/// Files to write, asked about first when some are there already.
pub struct Many {
    title: &'static str,
    session: Option<Box<Session>>,
    files: Vec<One>,
    /// How many are there already, while that is asked about.
    there: usize,
    /// "stem" or "file", and what follows how many were written.
    one: &'static str,
    ending: String,
    doing: Arc<Mutex<String>>,
}

impl Many {
    pub fn title(&self) -> &'static str {
        if self.there > 0 {
            "Replace files?"
        } else {
            self.title
        }
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        if self.there > 0 {
            let n = self.there;
            return f.para(
                &format!("{n} of these files already exist in that folder."),
                TEXT,
            );
        }
        let doing = self.doing.lock().map(|d| d.clone()).unwrap_or_default();
        working(f, share.unwrap_or(0.0), &doing);
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        vec![foot("Cancel", "close"), foot("Replace", "go").main()]
    }
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl View {
    /// The session with a file behind every clip, at its own rate.
    fn session_to_mix(&mut self) -> Result<Session, String> {
        self.capture_plugins();
        let rate = self.session_now()?.sample_rate;
        self.session_on_disk(rate)
    }

    fn realtime_mix(&self, s: &Session) -> bool {
        self.saved_value("app.settings")["realtimePlugins"] == true && export_run::has_plugins(s)
    }

    /// File > Export > Track Stems: every track with clips that is not muted, each as long as the
    /// whole session so they line up elsewhere.
    pub fn export_stems(&mut self, folder: &Path) {
        let s = match self.session_to_mix() {
            Ok(s) => s,
            Err(e) => return self.went_wrong(&e),
        };
        let realtime = self.realtime_mix(&s);
        let heard: Vec<_> = s
            .tracks
            .iter()
            .filter(|t| !t.muted && !(t.clips.is_empty() && t.midi_clips.is_empty()))
            .collect();
        if heard.is_empty() {
            return self.say_center("No unmuted tracks with clips to export.".into(), None);
        }
        let (n, name) = (heard.len(), file_safe(&self.name));
        let files = heard
            .iter()
            .enumerate()
            .map(|(i, t)| One {
                path: folder.join(format!("{name} - {:02} {}.wav", i + 1, file_safe(&t.name))),
                req: MixdownRequest {
                    track: Some(t.id),
                    realtime,
                    ..Default::default()
                },
                title: format!("Exporting stem {} of {n}: {}", i + 1, t.name),
            })
            .collect();
        let ending = format!(" to {}.", folder.display());
        self.export_many("Export Track Stems", s, files, "stem", ending);
    }

    /// The Playlist panel's Export Each: every range as its own file, numbered in the playlist's
    /// order, in the format of the last export.
    pub fn export_playlist(&mut self, folder: &Path) {
        let s = match self.session_to_mix() {
            Ok(s) => s,
            Err(e) => return self.went_wrong(&e),
        };
        let kept = of::sanitize_format(&self.saved_value("export.mixdown")["format"]);
        let format = match encoder_format(&kept) {
            Ok(f) => f,
            Err(e) => return self.went_wrong(&e),
        };
        let realtime = self.realtime_mix(&s);
        let markers = self.plain_markers();
        let items = crate::playlist::playlist_items(&markers, &self.master.playlist);
        let names = crate::playlist::export_names(&items);
        let rate = f64::from(s.sample_rate);
        let n = items.len();
        let files: Vec<One> = items
            .iter()
            .zip(&names)
            .enumerate()
            .map(|(i, (m, name))| {
                let at = |t: f64| (t * rate).round().max(0.0) as u64;
                One {
                    path: folder.join(format!("{name}.{}", kept.kind.as_str())),
                    req: MixdownRequest {
                        range: Some((at(m.position), at(m.position + m.duration))),
                        format: Some(format.clone()),
                        realtime,
                        ..Default::default()
                    },
                    title: format!("Exporting {} of {n}: {}", i + 1, m.name),
                }
            })
            .collect();
        if files.is_empty() {
            return;
        }
        let src = Src {
            sample_rate: rate,
            channels: 2.0,
            bit_depth: f64::from(s.bit_depth),
        };
        let ending = format!(" as {}.", of::describe_format(&kept, src));
        self.export_many("Export Playlist", s, files, "file", ending);
    }

    fn export_many(
        &mut self,
        title: &'static str,
        session: Session,
        files: Vec<One>,
        one: &'static str,
        ending: String,
    ) {
        let there = files.iter().filter(|f| f.path.exists()).count();
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::Many(Many {
            title,
            session: Some(Box::new(session)),
            files,
            there,
            one,
            ending,
            doing: Arc::default(),
        })));
        if there == 0 {
            self.many_go();
        }
    }

    pub(crate) fn many_go(&mut self) {
        let Some(Kind::Many(m)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        m.there = 0;
        let Some(session) = m.session.take() else {
            return;
        };
        let files = std::mem::take(&mut m.files);
        let (one, ending, doing) = (m.one, m.ending.clone(), m.doing.clone());
        self.modal_work(move |told| {
            let (all, mut done, mut clipped) = (files.len(), 0, 0);
            let mut last = None;
            let mut stopped = false;
            let mut failed = None;
            let mut job = MixJob {
                session: *session,
                req: MixdownRequest::default(),
                path: PathBuf::new(),
                chapters: false,
                markers: false,
                verify: false,
            };
            for f in files {
                if let Ok(mut d) = doing.lock() {
                    d.clone_from(&f.title);
                }
                (job.req, job.path) = (f.req, f.path);
                match export_run::write_mix(&job, told) {
                    Ok(Some(w)) => {
                        done += 1;
                        clipped += usize::from(w.clipped);
                        last = Some(job.path.clone());
                    }
                    Ok(None) => stopped = true,
                    Err(e) => failed = Some(format!("{}: {e}", job.path.display())),
                }
                if stopped || failed.is_some() {
                    break;
                }
            }
            Box::new(move |v| {
                v.close_modal();
                if let Some(e) = failed {
                    return v.went_wrong(&e);
                }
                if stopped {
                    return v.say_center(
                        format!("Export stopped after {done} of {}.", plural(all, one)),
                        None,
                    );
                }
                let mut said = format!("Exported {}{ending}", plural(done, one));
                if clipped > 0 {
                    said.push_str(&format!(
                        " {clipped} of them clipped; turn those down and export again."
                    ));
                }
                v.say_center(said, last.as_deref());
            })
        });
    }
}
