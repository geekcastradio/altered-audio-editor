// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Effects > Loudness Match: each selected clip, or each track when none is, is measured and its
//! clip gain set so it reaches the target. The measuring and the arithmetic are the app's own.

use crate::export::mixdown::MixdownRequest;
use crate::form::{Face, Form};
use crate::loudness_check::{region_by_id, targets_for, Target, DEFAULT_REGION, REGIONS};
use crate::loudness_match::*;
use crate::modal::{foot, working, Foot, Told};
use crate::session::model::Session;
use crate::shell::View;
use crate::theme::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    Loudness,
    Peak,
    TruePeak,
    Rms,
}

const BASES: [(Basis, &str); 4] = [
    (Basis::Loudness, "Loudness (LUFS)"),
    (Basis::Peak, "Peak (loudest sample)"),
    (Basis::TruePeak, "True Peak (between samples)"),
    (Basis::Rms, "Total RMS (average level)"),
];

/// The choices; kept while the window is open, so the dialog opens as it was left.
#[derive(Clone, Debug)]
pub struct Choices {
    pub basis: Basis,
    pub level: f64,
    pub tolerance: f64,
    pub target: usize,
    pub region: &'static str,
    /// The person's own target: its loudness and highest peak.
    pub custom: (f64, f64),
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            basis: Basis::Loudness,
            level: BASIS_LEVEL_PEAK,
            tolerance: DEFAULT_TOLERANCE,
            target: 0,
            region: DEFAULT_REGION,
            custom: (-18.0, -1.0),
        }
    }
}

/// Where both interfaces keep these choices, and what each way to match is called there.
const KEYS: [&str; 4] = [
    "loudness.match-basis",
    "loudness.match-target",
    "loudness.match-tolerance",
    "loudness.region",
];
const BASIS_IDS: [&str; 4] = ["loudness", "peak", "truepeak", "rms"];

impl Choices {
    /// The choices kept from last time: `kept` is what is saved under each of `KEYS`.
    fn from_kept(kept: [Value; 4], custom: (f64, f64)) -> Self {
        let mut c = Self {
            custom,
            ..Self::default()
        };
        let n = BASIS_IDS.iter().position(|id| kept[0] == *id).unwrap_or(0);
        c.basis = BASES[n].0;
        c.level = level_of(c.basis);
        c.region = region_by_id(kept[3].as_str()).id;
        let all = targets_for(c.region, custom.0, custom.1);
        c.target = all.iter().position(|t| kept[1] == *t.id).unwrap_or(0);
        c.tolerance = kept[2].as_f64().unwrap_or(c.tolerance).max(0.0);
        c
    }

    fn to_keep(&self) -> [Value; 4] {
        let n = BASES.iter().position(|b| b.0 == self.basis).unwrap_or(0);
        [
            json!(BASIS_IDS[n]),
            json!(self.target().id),
            json!(self.tolerance),
            json!(self.region),
        ]
    }

    fn target(&self) -> Target {
        let mut all = targets_for(self.region, self.custom.0, self.custom.1);
        let n = self.target.min(all.len().saturating_sub(1));
        all.swap_remove(n)
    }
}

pub struct Match {
    /// One by one, or a whole track at a time.
    pub clips: bool,
    pub items: Vec<MatchItem>,
    pub rows: Option<Vec<MatchRow>>,
    pub pick: Choices,
    skip: BTreeSet<String>,
    limit: bool,
    /// What Apply is doing: the rows it set out with, the pass it is on and what it said.
    again: Option<(BTreeSet<String>, usize, String, bool)>,
    /// It stands in the Loudness Match panel, not in a dialog.
    panel: bool,
    /// The clips it was measured on, to know when they are others.
    of: u64,
}

/// The level a way to match starts at.
fn level_of(b: Basis) -> f64 {
    match b {
        Basis::Rms => BASIS_LEVEL_RMS,
        Basis::TruePeak => BASIS_LEVEL_TRUE_PEAK,
        _ => BASIS_LEVEL_PEAK,
    }
}

fn signed(v: f64) -> String {
    if v.is_finite() {
        format!("{}{v:.1}", if v > 0.0 { "+" } else { "" })
    } else {
        "-".into()
    }
}

/// A number as the page writes one: no zeros it does not need.
fn short(v: f64) -> String {
    crate::js_compat::js_number_to_string(v)
}

/// Where a clip is, as the rows name it. Its place, not its id: a track or clip made in the window
/// is given an id only when the session is saved.
fn place(track: usize, clip: usize) -> String {
    format!("{track}:{clip}")
}

/// What to measure in `s`: the clips `chosen`, or each track that has clips and is not muted.
pub fn items(s: &Session, chosen: &[(usize, usize)]) -> (bool, Vec<MatchItem>) {
    if !chosen.is_empty() {
        let mut out = Vec::new();
        for (i, t) in s.tracks.iter().enumerate() {
            for (j, c) in t.clips.iter().enumerate() {
                if chosen.contains(&(i, j)) {
                    out.push(MatchItem {
                        key: place(i, j),
                        label: format!("{} ({})", c.name, t.name),
                        clip_ids: vec![place(i, j)],
                    });
                }
            }
        }
        return (true, out);
    }
    let all = s.tracks.iter().enumerate();
    let out = all
        .filter(|(_, t)| !t.clips.is_empty() && !t.muted)
        .map(|(i, t)| MatchItem {
            key: i.to_string(),
            label: t.name.clone(),
            clip_ids: (0..t.clips.len()).map(|j| place(i, j)).collect(),
        });
    (false, out.collect())
}

/// The clip gains that make the rows' changes, as the app's operation wants them.
fn changes(s: &Session, rows: &[&MatchRow]) -> Vec<Value> {
    let mut out = Vec::new();
    for row in rows.iter().filter(|r| r.measurable && r.change != 0.0) {
        for (i, t) in s.tracks.iter().enumerate() {
            for (j, c) in t.clips.iter().enumerate() {
                if !row.item.clip_ids.contains(&place(i, j)) {
                    continue;
                }
                let next = (c.gain_db + row.change).clamp(GAIN_MIN, GAIN_MAX);
                let next = crate::js_compat::js_round(next * 10.0) / 10.0;
                if next != c.gain_db {
                    out.push(json!({"id": c.id.to_string(), "gain_db": next}));
                }
            }
        }
    }
    out
}

/// Measures every item. Nothing when it was stopped.
fn measure(
    s: &Session,
    items: &[MatchItem],
    clips: bool,
    pick: &Choices,
    told: &Told,
) -> Result<Option<Vec<MatchRow>>, String> {
    let t = pick.target();
    let goal = LoudnessTarget {
        lufs: t.lufs,
        mono: t.mono,
        peak: t.peak,
    };
    let mut rows = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let mut at = item.key.split(':').map(|n| n.parse::<usize>().unwrap_or(0));
        let track = at.next().and_then(|i| s.tracks.get(i));
        let track = track.ok_or("a track is gone")?;
        let mut req = MixdownRequest {
            clip_only: true,
            ..Default::default()
        };
        if clips {
            let c = at.next().and_then(|j| track.clips.get(j));
            let c = c.ok_or("a clip is gone")?;
            let mut alone = s.clone();
            for t in &mut alone.tracks {
                t.clips.retain(|x| x.id == c.id);
                t.midi_clips.clear();
            }
            req.clips = Some(vec![c.id]);
            req.range = Some((c.start, crate::export::mixdown::session_end(&alone)));
        } else {
            req.track = Some(track.id);
        }
        let n = items.len() as f32;
        let step = |d: u64, all: u64| {
            told.share((i as f32 + d as f32 / all.max(1) as f32) / n);
        };
        let row = match pick.basis {
            Basis::Loudness | Basis::TruePeak => {
                let r = crate::export::loudness::measure(s, &req, &told.stop, step)
                    .map_err(|e| e.to_string())?;
                if r.cancelled {
                    return Ok(None);
                }
                let read = LoudnessReading {
                    integrated: r.integrated,
                    integrated_mono: r.integrated_mono,
                    true_peak: r.true_peak,
                };
                if pick.basis == Basis::Loudness {
                    match_row(item, &read, &goal, pick.tolerance)
                } else {
                    true_peak_row(item, pick.level, &read, pick.tolerance)
                }
            }
            Basis::Peak | Basis::Rms => {
                let r = crate::export::analysis::analyze(s, &req, &told.stop, step)
                    .map_err(|e| e.to_string())?;
                if r.cancelled {
                    return Ok(None);
                }
                let side = |c: &crate::export::analysis::ChannelStats| ChannelLevels {
                    peak_db: c.peak_db,
                    rms_db: c.rms_db,
                };
                let by = if pick.basis == Basis::Peak {
                    LevelBasis::Peak
                } else {
                    LevelBasis::Rms
                };
                let both = StereoLevels {
                    left: side(&r.left),
                    right: side(&r.right),
                };
                level_row(item, by, pick.level, &both, pick.tolerance)
            }
        };
        rows.push(row);
        if told.stopped() {
            return Ok(None);
        }
    }
    Ok(Some(rows))
}

impl Match {
    fn take(&mut self, rows: Vec<MatchRow>) {
        // Rows that would peak over start unticked, unless a limiter will catch them.
        self.skip = rows
            .iter()
            .filter(|r| !r.measurable || (r.peak_warning && !self.limit))
            .map(|r| r.item.key.clone())
            .collect();
        self.rows = Some(rows);
    }

    fn chosen(&self) -> Vec<&MatchRow> {
        self.rows
            .iter()
            .flatten()
            .filter(|r| r.measurable && r.change != 0.0 && !self.skip.contains(&r.item.key))
            .collect()
    }

    /// The limiter's ceiling: the target's own limit, or the level chosen for the match.
    fn ceiling(&self) -> f64 {
        match self.pick.basis {
            Basis::Loudness => self.pick.target().peak,
            Basis::Rms => -1.0,
            _ => self.pick.level.min(0.0),
        }
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        const NAMES: f32 = 72.0;
        let narrow = f.width() < 420.0;
        let idle = share.is_none();
        let on = |a: &'static str| if idle { a } else { "" };
        f.para(
            if self.panel {
                "Measures each selected clip, or each whole track when no clip is selected, and sets clip gain so it reaches the target."
            } else if self.clips {
                "Each selected clip is measured on its own and its gain set to reach the target."
            } else {
                "Each track is measured as a whole and the same gain change goes to every clip on it. Select clips first to match them one by one."
            },
            TEXT_DIM,
        );
        let shown = BASES.iter().find(|b| b.0 == self.pick.basis);
        let b = f.row("Match by", NAMES);
        f.pick(b, shown.map_or("", |b| b.1), idle, on("list:basis"));
        let short_box = |b: egui::Rect| crate::shell::r(b.min.x, b.min.y, b.min.x + 64.0, b.max.y);
        if self.pick.basis != Basis::Loudness {
            let b = f.row("Level", NAMES);
            f.field(b, &short(self.pick.level), "number:level");
        }
        let b = f.row("Tolerance", NAMES);
        f.field(
            short_box(b),
            &short(self.pick.tolerance),
            "number:tolerance",
        );
        let hint = crate::shell::r(b.min.x + 72.0, b.min.y, b.max.x, b.max.y);
        f.text(
            hint,
            match narrow {
                true => "dB",
                false => "dB. Items already this close are left alone.",
            },
            FONT_SIZE_SMALL,
            TEXT_FAINT,
            Face::Plain,
        );
        let target = self.pick.target();
        if self.pick.basis == Basis::Loudness {
            let b = f.row("Target", NAMES);
            f.pick(b, &target.name, idle, on("list:target"));
            if target.id == "broadcast" {
                let g = region_by_id(Some(self.pick.region));
                let b = f.row("Region", NAMES);
                let name = format!("{}: {}, {} LUFS", g.name, g.standard, short(g.lufs));
                f.pick(b, &name, idle, on("list:region"));
            }
        }
        if let Some(share) = share {
            working(f, share, "Measuring");
            return;
        }
        let Some(rows) = &self.rows else {
            let one = if self.clips { "clip" } else { "track" };
            let level = short(self.pick.level);
            let goal = match self.pick.basis {
                Basis::Loudness => format!("{} LUFS", short(target.lufs)),
                Basis::TruePeak => format!("{level} dBTP true peak"),
                Basis::Peak => format!("{level} dB peak"),
                Basis::Rms => format!("{level} dB RMS"),
            };
            f.para(
                &format!("Measure to see how far each {one} is from {goal}."),
                TEXT_DIM,
            );
            return;
        };
        self.table(f, rows);
        if rows.iter().any(|r| r.peak_warning) {
            let over = match self.pick.basis {
                Basis::Loudness => format!("{} dBTP", short(target.peak)),
                Basis::TruePeak => "full scale (0 dBTP)".into(),
                _ => "full scale (0 dB)".into(),
            };
            f.para(&format!("Rows marked in red would peak above {over}, so they start unticked. Tick the limiter option below to catch those peaks, lower their loudest moments, or tick the rows to apply anyway."), DANGER);
            let y = f.y;
            let b = f.at(0.0, f.width(), 18.0);
            f.tick(b, self.limit, "", "limit");
            f.y = y;
            let words = format!("Add a True Peak limiter at {} dBTP to the track of every row marked in red. A clip's whole track gets it, and its Limiter can be changed or removed in the track's Voice Chain.", short(self.ceiling()));
            for l in crate::form::lines(&words, f.width() - 21.0) {
                let b = f.at(21.0, f.width() - 21.0, 17.0);
                f.text(b, &l, FONT_SIZE_SMALL, TEXT, Face::Plain);
                f.y += 17.0;
            }
            f.y += 10.0;
        }
    }

    fn table(&self, f: &mut Form, rows: &[MatchRow]) {
        const HIGH: f32 = 24.0;
        let (top, wide) = (f.y, f.width());
        if wide < 420.0 {
            return self.narrow_table(f, rows);
        }
        let name_w = wide - 16.0 - 22.0 - 86.0 - 74.0 - 86.0 - 24.0;
        let xs = [36.0, 42.0 + name_w, 134.0 + name_w, 214.0 + name_w];
        let ws = [name_w, 86.0, 74.0, 86.0];
        let all = f.at(0.0, wide, HIGH * (rows.len() + 1) as f32);
        f.fill(all, SURFACE_0);
        let b = f.at(0.0, wide, HIGH);
        f.fill(b, SURFACE_1);
        let first = if self.clips { "Clip" } else { "Track" };
        for ((x, w), t) in xs
            .iter()
            .zip(ws)
            .zip([first, "Now", "Change", "Peak after"])
        {
            let b = f.at(*x, w, HIGH);
            f.text(b, t, FONT_SIZE, TEXT_DIM, Face::Plain);
        }
        f.y += HIGH;
        let now = match self.pick.basis {
            Basis::Loudness => "LUFS",
            Basis::TruePeak => "dBTP",
            _ => "dB",
        };
        let after = match self.pick.basis {
            Basis::Loudness | Basis::TruePeak => "dBTP",
            _ => "dB",
        };
        for (i, r) in rows.iter().enumerate() {
            let c = if !r.measurable {
                TEXT_FAINT
            } else if r.peak_warning {
                DANGER
            } else {
                TEXT
            };
            let b = f.at(8.0, 13.0, HIGH);
            let ticked = r.measurable && !self.skip.contains(&r.item.key);
            f.tick(b, ticked, "", &format!("row:{i}"));
            let line = f.at(0.0, wide, HIGH);
            f.press(line, &format!("row:{i}"));
            let texts = if r.measurable {
                [
                    r.item.label.clone(),
                    format!("{:.1} {now}", r.measured),
                    if r.change == 0.0 {
                        "In range".into()
                    } else {
                        format!("{} dB", signed(r.change))
                    },
                    format!("{} {after}", signed(r.peak_after)),
                ]
            } else {
                [
                    r.item.label.clone(),
                    "Silent".into(),
                    "-".into(),
                    "-".into(),
                ]
            };
            for ((x, w), t) in xs.iter().zip(ws).zip(&texts) {
                let b = f.at(*x, w, HIGH);
                f.text(b, t, FONT_SIZE, c, Face::Plain);
            }
            f.y += HIGH;
        }
        let edge = crate::shell::r(all.min.x, top, all.max.x, f.y);
        f.edge(edge, BORDER);
        f.y += 10.0;
    }

    /// In a panel a row is two lines: the name, and what was measured under it.
    fn narrow_table(&self, f: &mut Form, rows: &[MatchRow]) {
        const HIGH: f32 = 40.0;
        let (top, wide) = (f.y, f.width());
        let [now, after] = match self.pick.basis {
            Basis::Loudness => ["LUFS", "dBTP"],
            Basis::TruePeak => ["dBTP", "dBTP"],
            _ => ["dB", "dB"],
        };
        let all = f.at(0.0, wide, HIGH * rows.len() as f32);
        f.fill(all, SURFACE_0);
        for (i, r) in rows.iter().enumerate() {
            let c = match (r.measurable, r.peak_warning) {
                (false, _) => TEXT_FAINT,
                (_, true) => DANGER,
                _ => TEXT,
            };
            let act = format!("row:{i}");
            let b = f.at(8.0, 13.0, 22.0);
            f.tick(
                b,
                r.measurable && !self.skip.contains(&r.item.key),
                "",
                &act,
            );
            let line = f.at(0.0, wide, HIGH);
            f.press(line, &act);
            let b = f.at(30.0, wide - 36.0, 22.0);
            f.line(b, &r.item.label, FONT_SIZE, c);
            let words = match r.measurable {
                false => "Silent".to_string(),
                true if r.change == 0.0 => format!("{:.1} {now}, in range", r.measured),
                true => {
                    let (by, peak) = (signed(r.change), signed(r.peak_after));
                    format!("{:.1} {now}, {by} dB, peak {peak} {after}", r.measured)
                }
            };
            let b = f
                .at(30.0, wide - 36.0, 18.0)
                .translate(egui::vec2(0.0, 19.0));
            f.line(
                b,
                &words,
                FONT_SIZE_SMALL,
                if c == TEXT { TEXT_DIM } else { c },
            );
            f.y += HIGH;
            let edge = f.at(0.0, wide, 1.0).translate(egui::vec2(0.0, -1.0));
            f.fill(edge, BORDER);
        }
        let edge = crate::shell::r(all.min.x, top, all.max.x, f.y);
        f.edge(edge, BORDER);
        f.y += 10.0;
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let n = self.chosen().len();
        let again = if self.rows.is_some() {
            "Measure Again"
        } else {
            "Measure"
        };
        let apply = format!("Apply to {n} {}", if n == 1 { "item" } else { "items" });
        vec![
            foot("Close", "close"),
            foot(again, "measure"),
            foot(&apply, "apply").main().when(n > 0),
        ]
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let numbered = |what: &str, names: Vec<String>| {
            names
                .into_iter()
                .enumerate()
                .map(|(i, n)| (n, format!("{what}:{i}")))
                .collect()
        };
        match which {
            "basis" => numbered("basis", BASES.iter().map(|b| b.1.to_string()).collect()),
            "target" => {
                let all = targets_for(self.pick.region, self.pick.custom.0, self.pick.custom.1);
                numbered("target", all.into_iter().map(|t| t.name).collect())
            }
            _ => {
                let name = |g: &crate::loudness_check::Region| {
                    format!("{}: {}, {} LUFS", g.name, g.standard, short(g.lufs))
                };
                numbered("region", REGIONS.iter().map(name).collect())
            }
        }
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        let v = text.trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
        let v = if v.is_finite() { v } else { 0.0 };
        match what {
            "level" => self.pick.level = v.clamp(-60.0, 0.0),
            "tolerance" => self.pick.tolerance = v.clamp(0.0, 12.0),
            _ => return,
        }
        self.rows = None;
    }
}

impl View {
    pub(crate) fn new_match(&mut self) -> Option<Match> {
        let s = match self.session_on_disk(self.rate_now()) {
            Ok(s) => s,
            Err(e) => {
                self.chosen = Some(e);
                return None;
            }
        };
        let (clips, items) = items(&s, &self.chosen_clips());
        if items.is_empty() {
            self.chosen = Some("There are no clips to match.".into());
            return None;
        }
        let own = self.loudness_targets().pop();
        let own = own.map_or((-18.0, -1.0), |t| (t.lufs, t.peak));
        let pick = Choices::from_kept(KEYS.map(|k| self.saved_value(k)), own);
        self.match_choices = pick.clone();
        Some(Match {
            clips,
            items,
            rows: None,
            pick,
            skip: BTreeSet::new(),
            limit: false,
            again: None,
            of: self.clips_mark(),
            panel: false,
        })
    }

    fn the_match(&mut self) -> Option<&mut Match> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(crate::modal::Kind::Match(m)) => Some(m),
            _ => None,
        }
    }

    pub(crate) fn match_act(&mut self, what: &str, rest: &str) {
        let n = rest.parse::<usize>().unwrap_or(0);
        let Some(m) = self.the_match() else { return };
        // In the panel a choice only measures again what was measured before.
        let at_once = !m.panel || m.rows.is_some();
        match what {
            "basis" => {
                m.pick.basis = BASES[n.min(3)].0;
                m.pick.level = level_of(m.pick.basis);
                m.rows = None;
            }
            "target" => {
                m.pick.target = n;
                m.rows = None;
            }
            "region" => {
                m.pick.region = REGIONS[n.min(REGIONS.len() - 1)].id;
                m.rows = None;
            }
            "row" => {
                let Some(row) = m.rows.as_ref().and_then(|r| r.get(n)) else {
                    return;
                };
                let key = row.item.key.clone();
                if row.measurable && !m.skip.remove(&key) {
                    m.skip.insert(key);
                }
            }
            "limit" => {
                m.limit = !m.limit;
                let on = m.limit;
                for r in m.rows.iter().flatten() {
                    if r.measurable && r.peak_warning {
                        if on {
                            m.skip.remove(&r.item.key);
                        } else {
                            m.skip.insert(r.item.key.clone());
                        }
                    }
                }
            }
            "measure" => {
                m.again = None;
                return self.measure_match();
            }
            "apply" => return self.apply_match(),
            _ => return,
        }
        // A new choice is measured at once, as in the web page.
        if matches!(what, "basis" | "target" | "region") {
            match at_once {
                true => self.measure_match(),
                false => self.keep_match(),
            }
        }
    }

    /// A number that changes when a track or clip is added, taken away, moved or cut. Levels do not
    /// change it.
    fn clips_mark(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.front_id.hash(&mut h);
        for t in &self.tracks {
            (&t.name, t.clips.len()).hash(&mut h);
            for c in &t.clips {
                (&c.name, c.media).hash(&mut h);
                [c.start, c.length, c.offset].map(f32::to_bits).hash(&mut h);
            }
        }
        h.finish()
    }

    /// What changed is kept for next time, in the web page's own places.
    fn keep_match(&mut self) {
        let Some(pick) = self.the_match().map(|m| m.pick.clone()) else {
            return;
        };
        let (was, now) = (self.match_choices.to_keep(), pick.to_keep());
        for (n, v) in now.into_iter().enumerate() {
            if v != was[n] {
                self.save_value(KEYS[n], v);
            }
        }
        self.match_choices = pick;
    }

    /// The panel's own match, as it was left; with nothing measured yet when there is none.
    fn panel_match(&self) -> Match {
        let own = self.loudness_targets().pop();
        let own = own.map_or((-18.0, -1.0), |t| (t.lufs, t.peak));
        Match {
            clips: !self.chosen_clips().is_empty(),
            items: Vec::new(),
            rows: None,
            pick: Choices::from_kept(KEYS.map(|k| self.saved_value(k)), own),
            skip: BTreeSet::new(),
            limit: false,
            again: None,
            of: 0,
            panel: true,
        }
    }

    /// The Loudness Match panel: the choices, what was measured, and its buttons.
    pub(crate) fn match_form(&self, f: &mut Form) {
        let fresh = self.panel_match();
        let share = self.match_panel.as_ref().and_then(|m| m.share());
        let m = match self.match_panel.as_ref().map(|m| &m.kind) {
            Some(crate::modal::Kind::Match(m)) => m,
            _ => &fresh,
        };
        m.body(share, f);
        if share.is_some() {
            let b = f.at(0.0, f.width(), 24.0);
            f.button(b, "Cancel", true, "stop");
            f.y += 32.0;
            return;
        }
        for foot in m.feet().into_iter().filter(|b| b.act != "close") {
            let b = f.at(0.0, f.width(), 24.0);
            match foot.main {
                true => f.main_button(b, &foot.label, foot.on, &foot.act),
                false => f.button(b, &foot.label, foot.on, &foot.act),
            }
            f.y += 30.0;
        }
    }

    /// Does `work` with the panel's match where a dialog's would be, so both are one tool.
    fn with_match_panel<T>(&mut self, work: impl FnOnce(&mut Self) -> T) -> T {
        std::mem::swap(&mut self.modal, &mut self.match_panel);
        let out = work(self);
        std::mem::swap(&mut self.modal, &mut self.match_panel);
        out
    }

    pub(crate) fn match_panel_act(&mut self, act: &str) {
        let busy = self.match_panel.as_ref().is_some_and(|m| m.job.is_some());
        let mark = self.clips_mark();
        if let Some(crate::modal::Kind::Match(m)) = self.match_panel.as_mut().map(|m| &mut m.kind) {
            // The session can be edited beside the panel: what was measured must still be there.
            if !busy && m.rows.is_some() && m.of != mark && act != "measure" {
                m.rows = None;
                if act == "apply" {
                    self.chosen =
                        Some("The clips changed since they were measured. Measure again.".into());
                    return;
                }
            }
        }
        if !busy && act == "measure" {
            // What is selected now is what is measured.
            let Some(mut m) = self.new_match() else {
                return;
            };
            m.panel = true;
            if let Some(crate::modal::Kind::Match(old)) = self.match_panel.as_ref().map(|m| &m.kind)
            {
                (m.pick, m.limit) = (old.pick.clone(), old.limit);
            }
            self.put_match_panel(m);
        } else if self.match_panel.is_none() {
            let m = self.panel_match();
            self.put_match_panel(m);
        }
        self.with_match_panel(|v| v.modal_act(act));
    }

    fn put_match_panel(&mut self, m: Match) {
        self.match_panel = Some(crate::modal::Modal {
            kind: crate::modal::Kind::Match(m),
            job: None,
        });
    }

    pub(crate) fn match_panel_typed(&mut self, what: &str, text: &str) {
        if self.match_panel.is_none() {
            let m = self.panel_match();
            self.put_match_panel(m);
        }
        self.with_match_panel(|v| {
            if let Some(m) = v.the_match() {
                m.typed(what, text);
            }
            v.keep_match();
        });
    }

    pub(crate) fn match_panel_list(&self, which: &str) -> Vec<(String, String)> {
        match self.match_panel.as_ref().map(|m| &m.kind) {
            Some(crate::modal::Kind::Match(m)) => m.list(which),
            _ => self.panel_match().list(which),
        }
    }

    /// Once a frame: takes in what the panel measured. True while it works.
    pub(crate) fn match_panel_tick(&mut self) -> bool {
        if !self.match_panel.as_ref().is_some_and(|m| m.job.is_some()) {
            return false;
        }
        self.with_match_panel(|v| v.modal_job())
    }

    fn measure_match(&mut self) {
        let s = match self.session_on_disk(self.rate_now()) {
            Ok(s) => s,
            Err(e) => return self.chosen = Some(e),
        };
        let Some(m) = self.the_match() else { return };
        let (list, clips, pick) = (m.items.clone(), m.clips, m.pick.clone());
        self.keep_match();
        self.modal_work(move |told| {
            let out = measure(&s, &list, clips, &pick, told);
            Box::new(move |v| match out {
                Ok(Some(rows)) => {
                    if let Some(m) = v.the_match() {
                        m.take(rows);
                    }
                    v.match_pass();
                }
                Ok(None) => {
                    if let Some(m) = v.the_match() {
                        m.again = None;
                    }
                }
                Err(e) => v.chosen = Some(e),
            })
        });
    }

    fn apply_match(&mut self) {
        let Some(m) = self.the_match() else { return };
        let rows: Vec<MatchRow> = m.chosen().into_iter().cloned().collect();
        let limit = (m.limit && rows.iter().any(|r| r.peak_warning)).then(|| m.ceiling());
        let (mut n, mut limited, mut full) = (0, Vec::new(), Vec::new());
        let done = self.run_ops_said("Loudness Match", "Nothing needed changing.", |s, doc| {
            let gains = changes(s, &rows.iter().collect::<Vec<_>>());
            n = gains.len();
            let mut ops = Vec::new();
            if n > 0 {
                ops.push(json!({"op": "set_clips", "changes": gains}));
            }
            let Some(ceiling) = limit else { return Ok(ops) };
            let over: Vec<&String> = rows
                .iter()
                .filter(|r| r.peak_warning)
                .flat_map(|r| &r.item.clip_ids)
                .collect();
            for (i, t) in s.tracks.iter().enumerate() {
                if !(0..t.clips.len()).any(|j| over.contains(&&place(i, j))) {
                    continue;
                }
                let chain = &doc["tracks"][i]["effects"];
                let there = chain["slots"].as_array().is_some_and(|a| {
                    a.iter().any(|s| {
                        s["effect"] == "altaudio.limiter"
                            && s["enabled"] == true
                            && s["params"]["true_peak"].as_f64() == Some(1.0)
                    })
                });
                if there {
                    continue;
                }
                let set = [("true_peak", 1.0), ("ceiling", ceiling)];
                match with_effect(chain, "altaudio.limiter", &set, None) {
                    Some(next) => {
                        ops.push(json!({"op": "set_effects", "target": {"kind": "track", "id": t.id.to_string()}, "chain": next}));
                        limited.push(t.name.clone());
                    }
                    None => full.push(t.name.clone()),
                }
            }
            Ok(ops)
        });
        if !done {
            return;
        }
        let mut said = String::new();
        if n > 0 {
            let one = if n == 1 { "clip" } else { "clips" };
            said += &format!("Clip gain changed on {n} {one}. ");
        }
        if !limited.is_empty() {
            said += &format!("Added a True Peak limiter to {}. ", limited.join(", "));
        }
        if !full.is_empty() {
            let names = full.join(", ");
            said += &format!("{names} was skipped because its Voice Chain is full. ");
        }
        self.chosen = Some(format!("{said}Measuring again."));
        if let Some(m) = self.the_match() {
            let keys = rows.iter().map(|r| r.item.key.clone()).collect();
            m.again = Some((keys, 1, said, limit.is_some()));
            m.rows = None;
        }
        self.measure_match();
    }

    /// After Apply: quiet clips can land short, as more of them counts once they are louder. What is
    /// still off is measured and set again, up to four times.
    fn match_pass(&mut self) {
        let Some(m) = self.the_match() else { return };
        let Some((keys, pass, said, limit)) = m.again.take() else {
            return;
        };
        let left: Vec<MatchRow> = m
            .rows
            .iter()
            .flatten()
            .filter(|r| {
                keys.contains(&r.item.key)
                    && r.measurable
                    && r.change != 0.0
                    && (limit || !r.peak_warning)
            })
            .cloned()
            .collect();
        let more = if pass < 4 && !left.is_empty() {
            self.run_ops("Loudness Match", |s, _| {
                let gains = changes(s, &left.iter().collect::<Vec<_>>());
                Ok(if gains.is_empty() {
                    Vec::new()
                } else {
                    vec![json!({"op": "set_clips", "changes": gains})]
                })
            })
            .unwrap_or(false)
        } else {
            false
        };
        if more {
            if let Some(m) = self.the_match() {
                m.again = Some((keys, pass + 1, said, limit));
                m.rows = None;
            }
            return self.measure_match();
        }
        self.chosen = Some(if left.is_empty() || pass < 4 {
            format!("{said}Everything chosen is within the tolerance.")
        } else {
            let n = left.len();
            let one = if n == 1 { "item" } else { "items" };
            format!("{said}{n} {one} still not within the tolerance after {pass} passes (very quiet clips may need a higher gain than the clip limit).")
        });
    }
}

/// A Voice Chain with one more effect at its end, set as the effect starts except for `set`.
/// Nothing when the chain is full or there is no such effect.
pub(crate) fn with_effect(
    chain: &Value,
    effect: &str,
    set: &[(&str, f64)],
    preset: Option<&str>,
) -> Option<Value> {
    let info = crate::dsp::effects::catalog()
        .into_iter()
        .find(|e| e.id == effect)?;
    let mut params: serde_json::Map<String, Value> = info
        .params
        .iter()
        .map(|p| (p.key.to_string(), json!(p.default)))
        .collect();
    for (k, v) in set {
        params.insert((*k).to_string(), json!(v));
    }
    let mut next = if chain.is_object() {
        chain.clone()
    } else {
        json!({"enabled": true, "input_gain_db": 0, "output_gain_db": 0, "mix": 1, "slots": []})
    };
    let slots = next["slots"].as_array_mut()?;
    if slots.len() >= 16 {
        return None;
    }
    slots.push(json!({
        "id": crate::session::model::new_id().to_string(),
        "effect": effect,
        "enabled": true,
        "params": params,
        "preset": preset,
    }));
    Some(next)
}
