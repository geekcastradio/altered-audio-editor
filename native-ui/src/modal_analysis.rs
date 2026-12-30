// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Analysis menu: spectrum, statistics, histogram and problems of the mix or the time
//! selection, measured by the app's own code.

use crate::analysis::*;
use crate::export::analysis::AnalysisReport;
use crate::export::mixdown::MixdownRequest;
use crate::form::{Face, Form};
use crate::modal::{cells, foot, working, Foot, Kind};
use crate::shell::Scene;
use crate::shell::{r, View};
use crate::theme::*;
use egui::pos2;
use serde_json::json;

const TABS: [&str; 4] = ["Frequency", "Statistics", "Histogram", "Problems"];
pub(crate) const WARNING: egui::Color32 = egui::Color32::from_rgb(0xc9, 0xa2, 0x27);

pub struct Analysis {
    pub tab: usize,
    pub report: Option<AnalysisReport>,
    scope: &'static str,
    /// It is the panel, not the box from the menu.
    panel: bool,
}

/// One finding: what it is, where, what to do, and the effect that does it.
pub struct Finding {
    pub found: bool,
    pub text: String,
    pub at: Vec<String>,
    pub advice: String,
    pub fix: Option<HumCutFix>,
}

/// 1234567 as "1,234,567".
fn grouped(n: u64) -> String {
    let t = n.to_string();
    let mut out = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn plural(n: u64, one: &str) -> String {
    format!("{} {one}{}", grouped(n), if n == 1 { "" } else { "s" })
}

pub fn findings(rep: &AnalysisReport) -> Vec<Finding> {
    let p = &rep.problems;
    let none = |text: &str| Finding {
        found: false,
        text: text.into(),
        at: Vec::new(),
        advice: String::new(),
        fix: None,
    };
    let first = |all: u64, listed: usize| {
        if all > listed as u64 {
            format!(", the first {listed} listed")
        } else {
            String::new()
        }
    };
    let times = |t: &[f64]| t.iter().map(|s| fmt_at(*s)).collect();
    let mut out = Vec::new();
    out.push(if p.clicks == 0 {
        none("No clicks found.")
    } else {
        Finding {
            found: true,
            text: format!("{} found{}.", plural(p.clicks, "click"), first(p.clicks, p.click_times.len())),
            at: times(&p.click_times),
            advice: "Click Repair (Effects) fills clicks from the sound on each side, and QuickPass can repair them in a copy of the clip.".into(),
            fix: None,
        }
    });
    out.push(if p.clip_regions == 0 {
        none("No flattened peaks found.")
    } else {
        Finding {
            found: true,
            text: format!(
                "{} ({} at full scale){}.",
                plural(p.clip_regions, "flattened peak"),
                plural(p.clip_samples, "sample"),
                first(p.clip_regions, p.clip_times.len())
            ),
            at: times(&p.clip_times),
            advice: "Clip Repair (Effects) and QuickPass rebuild flattened peaks from the shape on either side. Lower the clip gain a little afterward, and record lower next time.".into(),
            fix: None,
        }
    });
    out.push(match &p.hum {
        None => none("No mains hum found."),
        Some(h) => {
            let hum = Hum {
                base_hz: f64::from(h.base_hz),
                strength_db: f64::from(h.strength_db),
                tones: h
                    .tones
                    .iter()
                    .map(|t| HumTone {
                        hz: f64::from(t.hz),
                        excess_db: f64::from(t.excess_db),
                    })
                    .collect(),
            };
            let loud: Vec<String> = h
                .tones
                .iter()
                .filter(|t| t.excess_db >= 8.0)
                .map(|t| format!("{} Hz", t.hz))
                .collect();
            Finding {
                found: true,
                text: format!("Possible {} Hz mains hum: tones at {}, the strongest {:.0} dB above the sound around it.", h.base_hz, loud.join(", "), h.strength_db),
                at: Vec::new(),
                advice: format!("Hum Cut (Effects, Filter and EQ) set to {} Hz removes it with narrow notches. Music with a steady bass note can look like hum, so listen first.", h.base_hz),
                fix: Some(hum_cut_fix(&hum)),
            }
        }
    });
    let dc = rep.left.dc_offset.abs().max(rep.right.dc_offset.abs());
    out.push(if dc > 0.005 {
        Finding {
            found: true,
            text: format!("DC offset of {dc:.4} (a steady push off center)."),
            at: Vec::new(),
            advice: "DC Offset Fix (Effects) removes it.".into(),
            fix: None,
        }
    } else {
        none("No DC offset.")
    });
    out
}

impl Analysis {
    pub(crate) fn for_item(path: &str) -> Option<Self> {
        let tab = match path.strip_prefix("Analysis > ")? {
            "Frequency Analysis..." => 0,
            "Amplitude Statistics..." => 1,
            "Histogram..." => 2,
            "Find Problems (Clicks, Clipping, Hum)..." => 3,
            _ => return None,
        };
        Some(Self {
            tab,
            report: None,
            scope: "the whole session",
            panel: false,
        })
    }

    fn for_panel() -> Self {
        Self {
            tab: 0,
            report: None,
            scope: "the whole session",
            panel: true,
        }
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        self.tabs(f);
        if !self.panel || self.report.is_some() || share.is_some() {
            f.fine(&format!("Measuring {}.", self.scope));
        }
        if let Some(share) = share {
            return working(f, share, "Analyzing");
        }
        let Some(rep) = &self.report else {
            return f.fine(match self.panel {
                true => "Measure looks at the time selection, or at everything when none is made.",
                false => "Measure to see the results.",
            });
        };
        // In the panel the whole plot shows, with a line of words under it.
        let room = match self.panel {
            true => (f.body.max.y - f.y - f.scroll - 48.0).max(120.0),
            false => f32::INFINITY,
        };
        match self.tab {
            0 => spectrum(f, rep, room),
            1 => statistics(f, rep),
            2 => histogram(f, rep, room),
            _ => problems(f, rep),
        }
    }

    fn tabs(&self, f: &mut Form) {
        let mut x = 0.0;
        let under = f.at(0.0, f.width(), 25.0);
        f.fill(
            r(under.min.x, under.max.y - 1.0, under.max.x, under.max.y),
            BORDER,
        );
        // Closer together in a narrow panel.
        let fit = (f.width() / 324.0).min(1.0);
        for (i, (t, w)) in TABS.iter().zip([82.9, 74.9, 82.2, 78.0]).enumerate() {
            let w = w * fit;
            let b = f.at(x, w, 24.0);
            let on = i == self.tab;
            if on {
                f.fill(b, BORDER);
                f.fill(
                    r(b.min.x + 1.0, b.min.y + 1.0, b.max.x - 1.0, b.max.y + 1.0),
                    SURFACE_1,
                );
            }
            let words = r(b.min.x + 13.0 * fit * fit, b.min.y, b.max.x, b.max.y);
            f.text(
                words,
                t,
                FONT_SIZE,
                if on { TEXT } else { TEXT_DIM },
                Face::Plain,
            );
            f.press(b, &format!("tab:{i}"));
            x += w + 2.0;
        }
        f.y += 35.0;
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let again = if self.report.is_some() {
            "Measure Again"
        } else {
            "Measure"
        };
        vec![foot(again, "measure"), foot("Close", "close").main()]
    }
}

/// The plot's box, with room under it for what its ends mean.
/// At most `room` high.
fn plot(f: &mut Form, room: f32) -> egui::Rect {
    let high = (f.width() * 242.0 / 560.0).min(room);
    let b = f.at(0.0, f.width(), high);
    f.fill(b, SURFACE_0);
    f.edge(b, BORDER);
    f.y += high + 10.0;
    r(
        b.min.x,
        b.min.y,
        b.max.x,
        b.min.y + high - f.width().min(560.0) * 22.0 / 560.0,
    )
}

fn label(f: &mut Form, x: f32, y: f32, text: &str) {
    let b = r(x, y - 6.0, x + 40.0, y + 6.0);
    f.text(b, text, 10.0, TEXT_FAINT, Face::Plain);
}

fn spectrum(f: &mut Form, rep: &AnalysisReport, room: f32) {
    let b = plot(f, room);
    for d in [0, -20, -40, -60, -80, -100] {
        let y = b.min.y + b.height() * db_y(f64::from(d), 0.0, -100.0) as f32;
        f.fill(r(b.min.x, y, b.max.x, y + 0.5), BORDER);
        label(f, b.min.x + 3.0, y - 7.0, &d.to_string());
    }
    for hz in FREQ_TICKS {
        let x = b.min.x + b.width() * log_x(hz, 20.0, 20_000.0) as f32;
        f.fill(r(x, b.min.y, x + 0.5, b.max.y), BORDER);
        label(f, x - 8.0, b.max.y + 11.0, &fmt_hz(hz));
    }
    let at = |hz: f32, db: f32| {
        pos2(
            b.min.x + b.width() * log_x(f64::from(hz), 20.0, 20_000.0) as f32,
            b.min.y + b.height() * db_y(f64::from(db), 0.0, -100.0) as f32,
        )
    };
    let points = rep
        .spectrum_hz
        .iter()
        .zip(&rep.spectrum_db)
        .map(|(h, d)| at(*h, *d));
    f.curve(b, points.collect(), ACCENT);
    f.fine("Average level at each frequency, in dB below full scale. A steady full-scale sine reads about 0 dB.");
}

fn statistics(f: &mut Form, rep: &AnalysisReport) {
    let db = |v: f64| fmt_db(Some(v), DEFAULT_DB_FLOOR);
    let (l, c) = (&rep.left, &rep.right);
    let cols = [190.0, 110.0, 110.0];
    let sample = |v: f64| fmt_sample(v);
    let rows = [
        [String::new(), "Left".into(), "Right".into()],
        ["Peak".into(), db(l.peak_db), db(c.peak_db)],
        [
            "Min sample".into(),
            sample(f64::from(l.min_sample)),
            sample(f64::from(c.min_sample)),
        ],
        [
            "Max sample".into(),
            sample(f64::from(l.max_sample)),
            sample(f64::from(c.max_sample)),
        ],
        ["RMS (average power)".into(), db(l.rms_db), db(c.rms_db)],
        ["DC offset".into(), sample(l.dc_offset), sample(c.dc_offset)],
        [
            "Clipped samples".into(),
            l.clipped.to_string(),
            c.clipped.to_string(),
        ],
    ];
    for (i, row) in rows.iter().enumerate() {
        let bad = i == 6 && l.clipped + c.clipped > 0;
        let line = f.at(0.0, 410.0, 1.0);
        cells(
            f,
            &cols,
            &[&row[0], &row[1], &row[2]],
            if bad { DANGER } else { VALUE },
            21.0,
        );
        f.fill(line.translate(egui::vec2(0.0, 20.0)), BORDER);
    }
    f.y += 10.0;
    let long = rep.seconds.floor() as u64;
    let length = format!("{}:{:02} at {} Hz", long / 60, long % 60, rep.sample_rate);
    for (name, value) in [
        ("Quietest 50 ms", db(rep.min_window_db)),
        ("Average 50 ms", db(rep.avg_window_db)),
        ("Loudest 50 ms", db(rep.max_window_db)),
        ("Peak over average (crest)", db(rep.crest_db)),
        ("Length", length),
    ] {
        let b = f.at(0.0, 160.0, 17.0);
        f.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let b = f.at(160.0, f.width() - 160.0, 17.0);
        f.text_right(b, &value, FONT_SIZE_SMALL, VALUE, Face::Number);
        f.y += 19.0;
    }
    f.y += 8.0;
    if l.dc_offset.abs() > 0.005 || c.dc_offset.abs() > 0.005 {
        f.fine("There is a noticeable DC offset. The DC Offset Fix effect removes it.");
    }
}

fn histogram(f: &mut Form, rep: &AnalysisReport, room: f32) {
    let b = plot(f, room);
    let bins: Vec<f64> = rep.histogram.iter().map(|n| *n as f64).collect();
    let bars = histogram_bars(&bins);
    let w = b.width() / bars.len().max(1) as f32;
    for (i, v) in bars.iter().enumerate() {
        let x = b.min.x + i as f32 * w;
        let top = b.max.y - b.height() * *v as f32;
        f.fill(r(x, top, x + (w - 1.0).max(0.5), b.max.y), ACCENT);
    }
    for i in [0, 20, 40, 60, 80] {
        label(
            f,
            b.min.x + i as f32 * w,
            b.max.y + 11.0,
            &crate::js_compat::js_number_to_string(bin_db(i)),
        );
    }
    f.fine(&format!("How many samples sit at each level, in 1 dB steps from full scale (left) down to quiet (right). Counts use a log scale so quiet detail shows. {} samples are exactly zero.", grouped(rep.silent_samples)));
}

fn problems(f: &mut Form, rep: &AnalysisReport) {
    for x in findings(rep) {
        let top = f.y;
        let left = f.body.min.x;
        let wide = f.width() - 18.0;
        f.y += 7.0;
        let put = |f: &mut Form, text: &str, colour, face| {
            for l in crate::form::lines(text, wide * 0.98) {
                let b = f.at(9.0, wide, 18.0);
                f.text(b, &l, FONT_SIZE, colour, face);
                f.y += 18.0;
            }
            f.y += 2.0;
        };
        let c = if x.found { TEXT } else { TEXT_DIM };
        put(f, &x.text, c, Face::Strong);
        if !x.at.is_empty() {
            put(
                f,
                &format!("At {}", x.at.join(", ")),
                TEXT_FAINT,
                Face::Plain,
            );
        }
        if x.found {
            put(f, &x.advice, TEXT_FAINT, Face::Plain);
        }
        if let Some(fix) = &x.fix {
            let w = fix.label.chars().count() as f32 * 5.6 + 22.0;
            let b = f.at(9.0, w, 24.0);
            f.button(b, &fix.label, true, "fix");
            f.y += 26.0;
        }
        f.y += 5.0;
        f.edge(
            r(left, top, left + f.width(), f.y),
            if x.found { WARNING } else { BORDER },
        );
        f.y += 8.0;
    }
    f.fine("A quick check, not a verdict: it flags what is worth a listen. Times count from the start of what was analyzed.");
}

impl View {
    /// The left channel's peak in the shown report (tests).
    pub fn analysis_peak(&mut self) -> Option<f64> {
        Some(self.the_analysis()?.report.as_ref()?.left.peak_db)
    }

    /// The Analysis panel: the same tool as the menu's box, with its button over the results.
    pub(crate) fn analysis_form(&self, f: &mut Form) {
        let m = self.analysis_panel.as_ref();
        let share = m.and_then(|m| m.share());
        let fresh = Analysis::for_panel();
        let a = match m.map(|m| &m.kind) {
            Some(Kind::Analysis(a)) => a,
            _ => &fresh,
        };
        let b = f.at(0.0, 110.0, 22.0);
        match share {
            Some(_) => f.button(b, "Cancel", true, "stop"),
            None => f.main_button(b, &a.feet()[0].label, true, "measure"),
        }
        f.y += 30.0;
        a.body(share, f);
    }

    fn with_analysis_panel<T>(&mut self, work: impl FnOnce(&mut Self) -> T) -> T {
        std::mem::swap(&mut self.modal, &mut self.analysis_panel);
        let out = work(self);
        std::mem::swap(&mut self.modal, &mut self.analysis_panel);
        out
    }

    pub fn analysis_panel_act(&mut self, act: &str) {
        self.analysis_panel
            .get_or_insert_with(|| crate::modal::Modal {
                kind: Kind::Analysis(Analysis::for_panel()),
                job: None,
            });
        self.with_analysis_panel(|v| v.modal_act(act));
    }

    /// Once a frame: takes in what the panel measured. True while it works.
    pub(crate) fn analysis_panel_tick(&mut self) -> bool {
        let busy = |m: &crate::modal::Modal| m.job.is_some();
        self.analysis_panel.as_ref().is_some_and(busy)
            && self.with_analysis_panel(|v| v.modal_job())
    }

    fn the_analysis(&mut self) -> Option<&mut Analysis> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Analysis(a)) => Some(a),
            _ => None,
        }
    }

    pub(crate) fn analysis_act(&mut self, what: &str, rest: &str) {
        match what {
            "tab" => {
                if let Some(a) = self.the_analysis() {
                    a.tab = rest.parse().unwrap_or(0).min(3);
                }
            }
            "measure" => self.analyze(),
            "fix" => self.fix_hum(),
            _ => {}
        }
    }

    fn analyze(&mut self) {
        if self.scene == Scene::Waveform {
            return self.analyze_file();
        }
        let rate = self.rate_now();
        let s = match self.session_on_disk(rate) {
            Ok(s) => s,
            Err(e) => return self.chosen = Some(e),
        };
        let range = self.selected_span(s.sample_rate);
        if let Some(a) = self.the_analysis() {
            a.scope = if range.is_some() {
                "the time selection"
            } else {
                "the whole session"
            };
        }
        self.modal_work(move |told| {
            let req = MixdownRequest {
                range,
                ..Default::default()
            };
            let out = crate::export::analysis::analyze(&s, &req, &told.stop, |d, all| {
                told.share(d as f32 / all.max(1) as f32);
            });
            Box::new(move |v| match out {
                Ok(rep) if rep.cancelled => {}
                Ok(rep) => {
                    if let Some(a) = v.the_analysis() {
                        a.report = Some(rep);
                    }
                }
                Err(e) => v.chosen = Some(e.to_string()),
            })
        });
    }

    /// The Waveform editor's measurement: the open file as it sounds, or its selection.
    fn analyze_file(&mut self) {
        let Some(doc) = self.wave_doc.as_ref() else {
            self.chosen = Some("Open an audio file first".into());
            return;
        };
        let (sources, rate, length) = (doc.clip_sources(), doc.rate, doc.length());
        let range = self.doc_range();
        if let Some(a) = self.the_analysis() {
            a.scope = if range.is_some() {
                "the selection"
            } else {
                "the whole file"
            };
        }
        self.modal_work(move |told| {
            let req = MixdownRequest {
                range,
                ..Default::default()
            };
            let out = file_session(&sources, rate, length).and_then(|(s, scratch)| {
                let out = crate::export::analysis::analyze(&s, &req, &told.stop, |d, all| {
                    told.share(d as f32 / all.max(1) as f32);
                });
                let _ = std::fs::remove_file(scratch);
                out.map_err(|e| e.to_string())
            });
            Box::new(move |v| match out {
                Ok(rep) if rep.cancelled => {}
                Ok(rep) => {
                    if let Some(a) = v.the_analysis() {
                        a.report = Some(rep);
                    }
                }
                Err(e) => v.chosen = Some(e),
            })
        });
    }

    /// Adds Hum Cut, set for the hum that was found, to the selected track (the first one with
    /// clips when none is).
    fn fix_hum(&mut self) {
        let Some(fix) = self
            .the_analysis()
            .and_then(|a| a.report.as_ref())
            .and_then(|r| findings(r).into_iter().find_map(|f| f.fix))
        else {
            return;
        };
        if !self.the_analysis().is_some_and(|a| a.panel) {
            self.close_modal();
        }
        if self.scene == Scene::Waveform {
            self.chosen = Some(
                "Add Hum Cut from the Multitrack editor. It is not added to a single file here."
                    .into(),
            );
            return;
        }
        let at = self
            .selected_track
            .or_else(|| self.tracks.iter().position(|t| !t.clips.is_empty()));
        let mut name = String::new();
        let done = self.run_ops_said("Add Effect", "There is no track to add it to.", |s, doc| {
            let Some(t) = at.and_then(|i| s.tracks.get(i).map(|t| (i, t))) else {
                return Ok(Vec::new());
            };
            name.clone_from(&t.1.name);
            let set = [("mains", fix.mains), ("harmonics", fix.harmonics)];
            let chain = &doc["tracks"][t.0]["effects"];
            let next = crate::modal_match::with_effect(chain, &fix.effect, &set, None)
                .ok_or("That Voice Chain is full: it holds 16 effects.")?;
            Ok(vec![json!({"op": "set_effects", "target": {"kind": "track", "id": t.1.id.to_string()}, "chain": next})])
        });
        if done {
            self.chosen = Some(format!("Added Hum Cut to {name}"));
        }
    }
}

/// The open file as a session of one clip, for the app's analysis: its audio is written to a
/// temporary float WAV a second at a time. The second value is that file, to be removed after.
pub(crate) fn file_session(
    sources: &[crate::sound::Source],
    rate: u32,
    length: u64,
) -> Result<(crate::session::model::Session, std::path::PathBuf), String> {
    use crate::session::model::{new_id, ChannelLayout, MediaRef, Session, Track};
    let id = new_id();
    let path = crate::ram::temp_folder()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join(format!("aae-analysis-{id}.wav"));
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).map_err(|e| e.to_string())?;
    let step = u64::from(rate.max(1));
    let mut buf = vec![0.0f32; step as usize * 2];
    let mut read = Vec::new();
    let mut at = 0;
    while at < length {
        let n = step.min(length - at) as usize;
        let piece = &mut buf[..n * 2];
        piece.fill(0.0);
        crate::sound::mix_into(sources, at, piece, &mut read, false);
        for v in piece.iter() {
            wav.write_sample(*v).map_err(|e| e.to_string())?;
        }
        at += n as u64;
    }
    wav.finalize().map_err(|e| e.to_string())?;
    let mut s = Session::new("analysis", rate);
    let track = Track::new("File", ChannelLayout::Stereo);
    let track_id = track.id;
    s.tracks.push(track);
    s.media.push(MediaRef {
        id,
        path: path.clone(),
        relative_path: None,
        sample_rate: rate,
        channels: 2,
        length,
        stream: None,
    });
    let op = serde_json::json!({ "op": "add_clips", "track_id": track_id.to_string(), "clips": [{
        "id": new_id().to_string(), "name": "File", "media_id": id.to_string(),
        "start": 0, "source_in": 0, "source_out": length,
    }] });
    let op = serde_json::from_value(op).map_err(|e| e.to_string())?;
    crate::session::ops::apply(&mut s, &op).map_err(|e| e.to_string())?;
    Ok((s, path))
}
