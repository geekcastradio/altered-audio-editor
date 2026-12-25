// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Properties > Remix (Clip > Stretch > Fit Music to Length): makes a music clip an exact length
//! by cutting out or repeating whole sections where the music lines up. Finding the joins
//! (`fit_plan.rs`) and the edit (`music_fit.rs`) are the app's own.

use std::sync::mpsc::{channel, Receiver, TryRecvError};

use serde_json::Value;

use crate::form::{Face, Form};
use crate::multitrack::DemoClip;
use crate::music_fit::{describe_joins, describe_plan, fit_ops, same_length, FitPlan, FIT_XFADE};
use crate::shell::{Scene, View};
use crate::stretch_mix::parse_seconds;
use crate::theme::*;

type Found = Result<Vec<FitPlan>, String>;

/// What the section holds for the clip it was last shown for.
#[derive(Default)]
pub struct Remix {
    clip: Option<(usize, usize, DemoClip)>,
    /// The length typed; none is the clip's own.
    text: Option<String>,
    plans: Vec<FitPlan>,
    pick: usize,
    /// The length the plans were made for.
    planned: Option<f64>,
    error: Option<String>,
    job: Option<Receiver<Found>>,
}

/// "42.500" under a minute, "1:05.250" from a minute up.
fn clock(s: f64) -> String {
    let s = if s.is_finite() { s.max(0.0) } else { 0.0 };
    let m = (s / 60.0).floor();
    if m > 0.0 {
        format!("{m}:{:06.3}", s - m * 60.0)
    } else {
        format!("{s:.3}")
    }
}

/// Seconds a plan plays once it is on the track.
fn plays(p: &FitPlan) -> f64 {
    if p.segments.is_empty() {
        return 0.0;
    }
    let body: f64 = p.segments.iter().map(|s| (s.1 - s.0).max(0.0)).sum();
    ((body - (p.segments.len() - 1) as f64 * FIT_XFADE) * p.stretch).max(0.0)
}

impl View {
    /// The one selected clip, when it can be remixed.
    pub(crate) fn remixable(&self) -> Option<(usize, usize)> {
        let [at] = self.chosen_clips()[..] else {
            return None;
        };
        let c = self.tracks.get(at.0)?.clips.get(at.1)?;
        (self.scene == Scene::Multitrack && !c.locked && c.looped.is_none()).then_some(at)
    }

    pub(crate) fn show_remix(&mut self) {
        if self.remixable().is_none() {
            self.chosen = Some(match self.chosen_clips().as_slice() {
                [(i, j)] if self.tracks[*i].clips[*j].locked => {
                    "The clip is locked. Unlock it first (Clip > Lock Position).".into()
                }
                [_] => "Turn off Loop Clip first.".into(),
                _ => "Select one music clip.".into(),
            });
            return;
        }
        if !self.small.closed.iter().any(|c| c == "remix") {
            self.small.closed.push("remix".into());
        }
        self.show_panel("properties");
        // Down to the section, which is under the clip's facts and Stretch.
        self.small.scroll.insert("properties".into(), 312.0);
    }

    /// What the section holds, when it is still about `at`.
    fn remix_of(&self, at: (usize, usize)) -> Option<&Remix> {
        let now = self.tracks.get(at.0)?.clips.get(at.1)?;
        let c = self.remix.clip.as_ref()?;
        ((c.0, c.1) == at && c.2 == *now).then_some(&self.remix)
    }

    fn remix_target(&self, r: Option<&Remix>, own: f64) -> Option<f64> {
        match r.and_then(|r| r.text.as_deref()) {
            Some(t) => parse_seconds(t),
            None => Some(own),
        }
    }

    /// What the section's head says while it is closed.
    pub(crate) fn remix_state(&self) -> String {
        self.remixable()
            .and_then(|at| self.remix_of(at))
            .and_then(|r| r.plans.get(r.pick))
            .map_or_else(|| "Off".into(), |p| format!("{} s", clock(plays(p))))
    }

    pub(crate) fn remix_section(&self, f: &mut Form, clip: &DemoClip) {
        let [at] = self.chosen_clips()[..] else {
            f.note("Select one clip to remix.");
            return;
        };
        if clip.looped.is_some() {
            f.note("Looped clips cannot be remixed. Turn off Loop Clip first.");
            return;
        }
        if clip.locked {
            f.note("The clip is locked. Unlock it first (Clip > Lock Position).");
            return;
        }
        let own = f64::from(clip.length);
        let r = self.remix_of(at);
        let target = self.remix_target(r, own);
        let same = target.is_some_and(|t| same_length(t, own));
        f.note("Makes a music clip an exact length by cutting out or repeating whole sections where the music lines up, so the speed and pitch stay the same.");
        f.fact("Current length", &format!("{} s", clock(own)), 98.0);
        let b = f.at(0.0, 98.0, 22.0);
        f.text(b, "Target length", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let shown = r.and_then(|r| r.text.clone()).unwrap_or_else(|| clock(own));
        let b = f.at(98.0, (f.width() - 98.0).min(110.0), 22.0);
        f.search(b, &shown, "", "words:remix");
        f.gap(28.0);
        let mut x = 0.0;
        for s in [15, 30, 60] {
            let b = f.at(x, 42.0, 20.0);
            f.small_button(b, &format!("{s} s"), true, &format!("remix:for:{s}"));
            x += 46.0;
        }
        if self.mt_selection.is_some() {
            let b = f.at(x, 70.0, 20.0);
            f.small_button(b, "Selection", true, "remix:selection");
        }
        f.gap(28.0);
        if target.is_none() {
            f.note("Type a length like 30 or 1:15.5.");
        } else if same {
            f.note("That is already this clip's length. Type the length you want.");
        }
        let busy = self.remix.job.is_some();
        let b = f.at(0.0, 90.0, 22.0);
        f.button(
            b,
            "Find Joins",
            target.is_some() && !same && !busy,
            "remix:find",
        );
        f.gap(30.0);
        if busy {
            f.note("Listening for the beat and the sections...");
            return;
        }
        let Some(r) = r else { return };
        if let Some(e) = &r.error {
            f.note(e);
            return;
        }
        let Some(chosen) = r.plans.get(r.pick) else {
            return;
        };
        let stale = r.planned != target;
        if stale {
            f.note("The length changed: find joins again.");
        }
        let origin = f64::from(clip.offset);
        for (k, p) in r.plans.iter().enumerate() {
            let name = match k {
                0 => "Best".to_string(),
                _ => format!("Option {}", k + 1),
            };
            let row = f.at(0.0, f.width(), 36.0);
            if k == r.pick {
                f.fill(row, SURFACE_3);
            }
            f.press(row, &format!("remix:pick:{k}"));
            let b = f.at(6.0, f.width() - 8.0, 18.0);
            let line = format!("{name}: {}", describe_plan(p));
            f.text(b, &line, FONT_SIZE_SMALL, TEXT, Face::Plain);
            let b = b.translate(egui::vec2(0.0, 17.0));
            f.text(
                b,
                &describe_joins(p, origin),
                FONT_SIZE_SMALL,
                TEXT_DIM,
                Face::Plain,
            );
            f.gap(38.0);
        }
        f.fact("Remix length", &format!("{} s", clock(plays(chosen))), 98.0);
        if chosen.quality < 0.8 && !stale {
            f.note("The join is not a close match and may be heard. A length a few seconds either way, or one that fits whole bars, often joins cleaner.");
        }
        let b = f.at(0.0, 100.0, 22.0);
        f.button(b, "Apply Remix", !stale, "remix:apply");
        f.gap(28.0);
        f.note("Apply puts the pieces on the track, joined with short crossfades, as one undo.");
    }

    /// Makes the section about the clip that is selected now.
    fn remix_here(&mut self) -> Option<(usize, usize)> {
        let at = self.remixable()?;
        if self.remix_of(at).is_none() {
            self.remix = Remix {
                clip: Some((at.0, at.1, self.tracks[at.0].clips[at.1].clone())),
                ..Default::default()
            };
        }
        Some(at)
    }

    /// The target length was typed.
    pub(crate) fn remix_typed(&mut self, text: &str) {
        if self.remix_here().is_some() {
            self.remix.text = Some(text.trim().to_string());
        }
    }

    pub fn remix_press(&mut self, rest: &str) {
        let Some(at) = self.remix_here() else { return };
        match rest.split_once(':').unwrap_or((rest, "")) {
            ("for", s) => self.remix.text = Some(clock(s.parse().unwrap_or(30.0))),
            ("selection", _) => {
                if let Some((a, b)) = self.mt_selection {
                    self.remix.text = Some(clock(f64::from((b - a).abs())));
                }
            }
            ("pick", k) => self.remix.pick = k.parse().unwrap_or(0),
            ("find", _) => {
                if let Err(e) = self.find_joins(at) {
                    self.remix.error = Some(e);
                }
            }
            ("apply", _) => self.apply_remix(at),
            _ => {}
        }
    }

    /// Why no joins were found (tests).
    pub fn remix_error(&self) -> Option<&str> {
        self.remix.error.as_deref()
    }

    fn find_joins(&mut self, at: (usize, usize)) -> Result<(), String> {
        let own = f64::from(self.tracks[at.0].clips[at.1].length);
        let Some(target) = self
            .remix_target(Some(&self.remix), own)
            .filter(|t| !same_length(*t, own) && self.remix.job.is_none())
        else {
            return Ok(());
        };
        let rate = self.session_now()?.sample_rate;
        let s = self.session_on_disk(rate)?;
        let clip = s
            .tracks
            .get(at.0)
            .and_then(|t| t.clips.get(at.1))
            .ok_or("The clip is not there")?;
        let media = s
            .media_by_id(clip.media_id)
            .filter(|m| m.path.is_file())
            .ok_or("The clip's file is missing.")?;
        let own_rate = f64::from(media.sample_rate.max(1));
        let (from, to) = (
            clip.source_in as f64 / own_rate,
            clip.source_out as f64 / own_rate,
        );
        let (path, stream) = (media.path.clone(), media.stream);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let found = crate::fit_plan::plan(&path, stream, from, to, target, FIT_XFADE);
            let _ = tx.send(found.map(|all| {
                all.into_iter()
                    .map(|p| FitPlan {
                        segments: p.segments.iter().map(|s| (s.start, s.end)).collect(),
                        length: p.length,
                        stretch: p.stretch,
                        joins: p.joins as u32,
                        quality: p.quality,
                        tempo: p.tempo,
                    })
                    .collect()
            }));
        });
        let r = &mut self.remix;
        (r.job, r.planned, r.error) = (Some(rx), Some(target), None);
        (r.plans, r.pick) = (Vec::new(), 0);
        Ok(())
    }

    /// Once a frame: takes in the joins that were found. True while it is listening.
    pub fn poll_remix(&mut self) -> bool {
        let Some(rx) = &self.remix.job else {
            return false;
        };
        let found = match rx.try_recv() {
            Err(TryRecvError::Empty) => return true,
            Ok(f) => f,
            Err(TryRecvError::Disconnected) => Err("That could not be finished.".into()),
        };
        self.remix.job = None;
        match found {
            Ok(plans) => self.remix.plans = plans,
            Err(e) => self.remix.error = Some(e),
        }
        false
    }

    fn apply_remix(&mut self, at: (usize, usize)) {
        let own = f64::from(self.tracks[at.0].clips[at.1].length);
        let target = self.remix_target(Some(&self.remix), own);
        let r = &self.remix;
        let Some(plan) = r.plans.get(r.pick).filter(|_| r.planned == target).cloned() else {
            return;
        };
        let done = self.run_ops_said("Fit Music to Length", "Select one music clip.", |_, doc| {
            let track = &doc["tracks"][at.0];
            let clip = &track["clips"][at.1];
            let media = doc["media"]
                .as_array()
                .and_then(|all| all.iter().find(|m| m["id"] == clip["media_id"]))
                .ok_or("The clip's file is not in the session.")?;
            let id = track["id"].as_str().unwrap_or_default();
            let mut new_id = || crate::session::model::new_id().to_string();
            let op: Value = fit_ops(doc, id, clip, media, &plan, &mut new_id);
            Ok(vec![op])
        });
        if done {
            self.remix = Remix::default();
        }
    }
}
