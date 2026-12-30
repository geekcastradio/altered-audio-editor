// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Check Loudness: the mix, the time selection or the open file against a publishing
//! target or the audiobook rules, with the Master gain that would reach it. Measured by the app's
//! own code, beside the window.

use serde_json::json;

use crate::delivery;
use crate::export::loudness::LoudnessReport;
use crate::export::mixdown::MixdownRequest;
use crate::form::{Face, Form};
use crate::loudness_check::{evaluate, region_by_id, targets_for, Grade, Report, Target};
use crate::loudness_check::{DEFAULT_REGION, REGIONS};
use crate::modal::{foot, working, Foot, Kind, Modal};
use crate::shell::{r, Scene, View};
use crate::theme::*;

pub const PATH: &str = "File > Check Loudness...";
const KEY_TARGET: &str = "loudness.target";
const KEY_REGION: &str = "loudness.region";
/// The audiobook check has its own rules (average level, peak and noise floor).
const ACX: &str = "acx";
const ACX_NAME: &str = "Audiobook, ACX (RMS, peak, noise floor)";
const NAMES: f32 = 60.0;
const PASS: egui::Color32 = egui::Color32::from_rgb(0x3d, 0x8f, 0x6a);
const CLOSE: egui::Color32 = egui::Color32::from_rgb(0xb8, 0xa2, 0x3f);

#[derive(Clone, Debug)]
pub struct Check {
    target: String,
    region: &'static str,
    /// The custom target from Settings.
    custom: (f64, f64),
    /// The session has a target of its own: another picked here is for this check only.
    own: bool,
    scope: &'static str,
    file: bool,
    pub report: Option<LoudnessReport>,
    failed: Option<String>,
}

/// Three grades, however the rules that gave them name them.
#[derive(Clone, Copy)]
struct Mark(&'static str, egui::Color32);

impl From<Grade> for Mark {
    fn from(g: Grade) -> Self {
        match g {
            Grade::Pass => Mark("PASS", PASS),
            Grade::Close => Mark("CLOSE", CLOSE),
            Grade::Fail => Mark("FIX", DANGER),
        }
    }
}

impl From<delivery::Grade> for Mark {
    fn from(g: delivery::Grade) -> Self {
        match g {
            delivery::Grade::Pass => Mark("PASS", PASS),
            delivery::Grade::Close => Mark("CLOSE", CLOSE),
            delivery::Grade::Fail => Mark("FIX", DANGER),
        }
    }
}

fn number(v: Option<f64>, unit: &str) -> String {
    match v.filter(|v| v.is_finite()) {
        Some(v) => format!("{v:.1} {unit}"),
        None => "-".into(),
    }
}

fn length(seconds: f64) -> String {
    let t = seconds.floor() as u64;
    format!("{}:{:02}", t / 60, t % 60)
}

fn region_name(r: &crate::loudness_check::Region) -> String {
    format!(
        "{}: {}, {} LUFS, peaks {} dBTP",
        r.name, r.standard, r.lufs, r.peak
    )
}

impl Check {
    fn targets(&self) -> Vec<Target> {
        targets_for(self.region, self.custom.0, self.custom.1)
    }

    fn goal(&self) -> Target {
        let mut all = self.targets();
        let at = all.iter().position(|t| t.id == self.target).unwrap_or(0);
        all.swap_remove(at)
    }

    fn acx(&self) -> bool {
        self.target == ACX
    }

    fn audiobook(&self) -> Option<delivery::Verdict> {
        let r = self.report.as_ref().filter(|_| self.acx())?;
        Some(delivery::acx_check(&delivery::Report {
            rms: r.rms,
            noise_floor: r.noise_floor,
            sample_peak: Some(r.sample_peak),
            silent_seconds: Some(r.silent_seconds),
        }))
    }

    fn verdict(&self) -> Option<crate::loudness_check::Verdict> {
        let r = self.report.as_ref().filter(|_| !self.acx())?;
        let short = Report {
            integrated: r.integrated,
            integrated_mono: r.integrated_mono,
            true_peak: r.true_peak,
        };
        Some(evaluate(short, &self.goal()))
    }

    /// The Master gain that alone would reach the target, when that is safe.
    fn gain(&self) -> Option<f64> {
        if self.file {
            return None;
        }
        if let Some(a) = self.audiobook() {
            let level = a.rules.first().map(|r| r.grade);
            let off = level != Some(delivery::Grade::Pass) && a.gain_is_safe;
            return a.gain_to_target.filter(|_| off);
        }
        let v = self.verdict()?;
        (v.loudness != Grade::Pass && v.gain_is_safe).then_some(v.gain_to_target)
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        let free = share.is_none();
        let goal = self.goal();
        let b = f.row("Target", NAMES);
        let shown = if self.acx() { ACX_NAME } else { &goal.name };
        f.pick(b, shown, free, "list:target");
        if goal.id == "broadcast" && !self.acx() {
            let region = region_by_id(Some(self.region));
            let b = f.row("Region", NAMES);
            f.pick(b, &region_name(region), free, "list:region");
            f.fine(&format!("Broadcasters can set their own rules. Check the delivery spec you were given; {} is the usual starting point.", region.standard));
        }
        f.fine(&match self.acx() {
            true => format!("Measuring: {}. Narration is judged on average level, peak and room tone, not LUFS. Measure the whole finished file, with room tone at the start and end.", self.scope),
            false => format!("Measuring: {}. True peaks should stay at or below {} dBTP.", self.scope, goal.peak),
        });
        if let Some(share) = share {
            return working(f, share, "Measuring the mix");
        }
        if let Some(why) = &self.failed {
            f.para(why, CLOSE);
        }
        let Some(rep) = &self.report else {
            return f.fine("Measure the mix to see how it compares with the target.");
        };
        if let Some(a) = self.audiobook() {
            let of = |x: &delivery::Rule| {
                (
                    x.name.to_string(),
                    number(x.value, "dB"),
                    x.limit.clone(),
                    Mark::from(x.grade),
                )
            };
            cards(f, &a.rules.iter().map(of).collect::<Vec<_>>());
            for line in &a.advice {
                advice(f, line);
            }
            f.fine(&format!(
                "Length {}. A pass here is a good sign, not a guarantee: ACX also listens.",
                length(rep.seconds)
            ));
        } else if let Some(v) = self.verdict() {
            let mono = if goal.mono { " (mono)" } else { "" };
            let plus = if v.offset > 0.0 { "+" } else { "" };
            cards(
                f,
                &[
                    (
                        format!("Integrated{mono}"),
                        number(Some(v.measured), "LUFS"),
                        format!("{plus}{:.1} LU from {}", v.offset, goal.lufs),
                        v.loudness.into(),
                    ),
                    (
                        "True peak".into(),
                        number(Some(rep.true_peak), "dBTP"),
                        format!("limit {} dBTP", goal.peak),
                        v.peak.into(),
                    ),
                ],
            );
            let (other, value) = match goal.mono {
                true => ("Stereo integrated", rep.integrated),
                false => ("Mono integrated", rep.integrated_mono),
            };
            for (name, value) in [
                ("Loudness range", number(Some(rep.range), "LU")),
                ("Sample peak", number(Some(rep.sample_peak), "dBFS")),
                (other, number(Some(value), "LUFS")),
                ("Length", length(rep.seconds)),
            ] {
                let b = f.at(0.0, f.width(), 17.0);
                f.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
                f.text_right(b, &value, FONT_SIZE_SMALL, VALUE, Face::Number);
                f.y += 19.0;
            }
            f.y += 8.0;
            advice(f, &v.advice);
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let mut out = vec![foot("Close", "close")];
        if let Some(g) = self.gain() {
            let way = if g > 0.0 { "Raise" } else { "Lower" };
            out.push(foot(&format!("{way} Master {:.1} dB", g.abs()), "gain"));
        }
        out.push(match self.report {
            Some(_) => foot("Measure Again", "measure"),
            None => foot("Measure", "measure").main(),
        });
        out
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let row = |(i, n): (usize, String)| (n, format!("{which}:{i}"));
        let names: Vec<String> = match which {
            "target" => self
                .targets()
                .into_iter()
                .map(|t| t.name)
                .chain([ACX_NAME.to_string()])
                .collect(),
            _ => REGIONS.iter().map(region_name).collect(),
        };
        names.into_iter().enumerate().map(row).collect()
    }
}

/// Boxes side by side: a name, the number, what it is held to, and its grade.
fn cards(f: &mut Form, all: &[(String, String, String, Mark)]) {
    let gap = 8.0;
    let wide = (f.width() - gap * (all.len() - 1) as f32) / all.len().max(1) as f32;
    for (i, (name, value, limit, grade)) in all.iter().enumerate() {
        let x = i as f32 * (wide + gap);
        let b = f.at(x, wide, 68.0);
        f.fill(b, SURFACE_1);
        f.edge(b, BORDER);
        f.fill(r(b.min.x, b.min.y, b.min.x + 3.0, b.max.y), grade.1);
        let line = |dy: f32, h: f32| {
            r(
                b.min.x + 11.0,
                b.min.y + dy,
                b.max.x - 8.0,
                b.min.y + dy + h,
            )
        };
        f.text(
            line(7.0, 16.0),
            name,
            FONT_SIZE_SMALL,
            TEXT_DIM,
            Face::Plain,
        );
        let badge = if all.len() > 2 { 47.0 } else { 5.0 };
        f.text_right(line(badge, 14.0), grade.0, 10.0, grade.1, Face::Strong);
        f.text(line(24.0, 22.0), value, 18.0, VALUE, Face::Number);
        f.text(line(48.0, 14.0), limit, 10.0, TEXT_FAINT, Face::Plain);
    }
    f.y += 78.0;
}

/// What to do next, set apart by a bar.
fn advice(f: &mut Form, text: &str) {
    let top = f.y;
    let n = crate::form::lines(text, f.width() - 20.0).len() as f32;
    let b = f.at(0.0, f.width(), n * 17.0 + 12.0);
    f.fill(b, SURFACE_1);
    f.fill(r(b.min.x, b.min.y, b.min.x + 2.0, b.max.y), ACCENT);
    for (i, l) in crate::form::lines(text, f.width() - 20.0)
        .iter()
        .enumerate()
    {
        let y = top + 6.0 + i as f32 * 17.0;
        let line = r(b.min.x + 10.0, y, b.max.x - 8.0, y + 17.0);
        f.text(line, l, FONT_SIZE_SMALL, TEXT, Face::Plain);
    }
    f.y = b.max.y + 8.0;
}

impl View {
    pub(crate) fn loudness_command(&mut self, path: &str) -> bool {
        if path != PATH {
            return false;
        }
        let file = self.scene == Scene::Waveform;
        if file && self.wave_doc.is_none() {
            self.chosen = Some("Open an audio file first".into());
            return true;
        }
        let own = self.session_now().ok().and_then(|s| s.loudness_target);
        let own = own.filter(|t| !t.is_empty() && !file);
        let kept = self.saved_value(KEY_TARGET);
        let target = own
            .clone()
            .or_else(|| kept.as_str().map(str::to_string))
            .unwrap_or_else(|| "podcast-stereo".into());
        let region = self.saved_value(KEY_REGION);
        // Until one is picked, the one this computer's time zone is in.
        let zone = iana_time_zone::get_timezone().ok();
        let guess = crate::loudness_check::region_for_zone(zone.as_deref());
        let region = region.as_str().unwrap_or(guess);
        let custom = self.loudness_targets().pop();
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::Loudness(Check {
            target,
            region: region_by_id(Some(region)).id,
            custom: custom.map_or((-18.0, -1.0), |t| (t.lufs, t.peak)),
            own: own.is_some(),
            scope: "",
            file,
            report: None,
            failed: None,
        })));
        self.measure_loudness();
        true
    }

    pub fn loudness_box(&mut self) -> Option<&mut Check> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Loudness(c)) => Some(c),
            _ => None,
        }
    }

    pub(crate) fn loudness_act(&mut self, what: &str, rest: &str) {
        let n = rest.parse::<usize>().unwrap_or(0);
        let Some(c) = self.loudness_box() else { return };
        match what {
            "measure" => self.measure_loudness(),
            "target" => {
                c.target = match c.targets().get(n) {
                    Some(t) => t.id.clone(),
                    None => ACX.into(),
                };
                let (keep, id) = (!c.own, json!(c.target));
                if keep {
                    self.save_value(KEY_TARGET, id);
                }
            }
            "region" => {
                c.region = REGIONS.get(n).map_or(DEFAULT_REGION, |r| r.id);
                let id = json!(c.region);
                self.save_value(KEY_REGION, id);
            }
            "gain" => {
                let Some(by) = c.gain() else { return };
                let mut next = 0.0;
                let done = self.run_ops("Master Volume", |s, _| {
                    next = ((s.master.volume_db + by) * 10.0).round() / 10.0;
                    Ok(vec![
                        json!({ "op": "set_master_volume", "volume_db": next }),
                    ])
                });
                match done {
                    Ok(_) => {
                        let plus = if next > 0.0 { "+" } else { "" };
                        self.chosen = Some(format!(
                            "Master set to {plus}{next:.1} dB. Measuring again."
                        ));
                        if let Some(c) = self.loudness_box() {
                            c.report = None;
                        }
                        self.measure_loudness();
                    }
                    Err(e) => self.went_wrong(&e),
                }
            }
            _ => {}
        }
    }

    fn measure_loudness(&mut self) {
        type Made = Result<LoudnessReport, String>;
        type Work = Box<dyn FnOnce(&crate::modal::Told) -> Made + Send>;
        let file = self.scene == Scene::Waveform;
        let (scope, work): (_, Result<Work, String>) = if file {
            let Some(doc) = self.wave_doc.as_ref() else {
                return;
            };
            let (sources, rate, length) = (doc.clip_sources(), doc.rate, doc.length());
            let range = self.doc_range();
            let scope = match range {
                Some(_) => "the selection",
                None => "the whole file",
            };
            let work: Work = Box::new(move |told| {
                let (s, scratch) = crate::modal_analysis::file_session(&sources, rate, length)?;
                let out = measure(&s, range, told);
                let _ = std::fs::remove_file(scratch);
                out
            });
            (scope, Ok(work))
        } else {
            let made = self
                .session_now()
                .map(|s| s.sample_rate)
                .and_then(|rate| self.session_on_disk(rate));
            let range = made
                .as_ref()
                .ok()
                .and_then(|s| self.selected_span(s.sample_rate));
            let scope = match range {
                Some(_) => "the time selection",
                None => "the whole session",
            };
            let work = made.map(|s| -> Work { Box::new(move |told| measure(&s, range, told)) });
            (scope, work)
        };
        let Some(c) = self.loudness_box() else { return };
        (c.scope, c.failed) = (scope, None);
        let work = match work {
            Ok(w) => w,
            Err(why) => return c.failed = Some(why),
        };
        self.modal_work(move |told| {
            let out = work(told);
            Box::new(move |v| {
                let Some(c) = v.loudness_box() else { return };
                match out {
                    Ok(r) if r.cancelled => {}
                    Ok(r) => c.report = Some(r),
                    Err(why) => c.failed = Some(why),
                }
            })
        });
    }
}

fn measure(
    s: &crate::session::model::Session,
    range: Option<(u64, u64)>,
    told: &crate::modal::Told,
) -> Result<LoudnessReport, String> {
    let req = MixdownRequest {
        range,
        ..Default::default()
    };
    let step = |d: u64, all: u64| told.share(d as f32 / all.max(1) as f32);
    crate::export::loudness::measure(s, &req, &told.stop, step).map_err(|e| e.to_string())
}
