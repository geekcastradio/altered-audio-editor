// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The dialogs that work across tracks: Match EQ, Auto Mic Mix, Reduce Bleed and Find Isolated
//! Short Clips. The measuring, cleaning and finding are the app's own code.

use crate::export::mixdown::MixdownRequest;
use crate::form::{Face, Form};
use crate::isolated_clips::{isolated_clips, ClipIn, Isolated, Options, TrackIn};
use crate::match_eq::{match_eq, voice_target_eq, MatchFit, MatchOptions, Spectrum};
use crate::mic_tools::{analyze, clean_clip, BleedSettings, MixAnalysis, MixOptions};
use crate::modal::{foot, working, Foot, Kind};
use crate::session::model::{Session, TrackKind};
use crate::shell::{r, View};
use crate::theme::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// A track offered in a list: where it is and its name.
type Offered = (usize, String);

fn rows(what: &str, tracks: &[Offered]) -> Vec<(String, String)> {
    let row = |(n, t): (usize, &Offered)| (t.1.clone(), format!("{what}:{n}"));
    tracks.iter().enumerate().map(row).collect()
}

fn name(tracks: &[Offered], n: usize) -> &str {
    tracks.get(n).map_or("", |t| t.1.as_str())
}

fn bullets(f: &mut Form, lines: &[String]) {
    for l in lines {
        let b = f.at(24.0, f.width() - 24.0, 18.0);
        f.text(b, l, FONT_SIZE, TEXT, Face::Plain);
        let dot = f.at(10.0, 8.0, 18.0);
        f.text(dot, "•", FONT_SIZE, TEXT, Face::Plain);
        f.y += 18.0;
    }
    f.y += 10.0;
}

// --- Match EQ

pub struct MatchEq {
    tracks: Vec<Offered>,
    source: usize,
    reference: usize,
    /// Toward the built-in speech tone instead of another track.
    voice: bool,
    pub fit: Option<MatchFit>,
    message: String,
}

/// The EQ's bands in plain words, left out when they do nothing.
fn in_words(fit: &MatchFit) -> Vec<String> {
    let p = |k: &str| fit.params.get(k).copied().unwrap_or(0.0);
    let or = |k: &str, d: f64| fit.params.get(k).copied().unwrap_or(d);
    let sign = |v: f64| format!("{}{v:.1} dB", if v > 0.0 { "+" } else { "" });
    let hz = |v: f64| {
        if v >= 1000.0 {
            format!("{:.1} kHz", v / 1000.0)
        } else {
            format!("{v:.0} Hz")
        }
    };
    let mut out = Vec::new();
    if p("ls_gain") != 0.0 {
        let at = hz(or("ls_freq", 150.0));
        out.push(format!("Low shelf {} below {at}", sign(p("ls_gain"))));
    }
    for n in 1..=3 {
        let gain = p(&format!("b{n}_gain"));
        if gain != 0.0 {
            let at = hz(or(&format!("b{n}_freq"), 1000.0));
            out.push(format!("Band {n}: {} at {at}", sign(gain)));
        }
    }
    if p("hs_gain") != 0.0 {
        let at = hz(or("hs_freq", 7000.0));
        out.push(format!("High shelf {} above {at}", sign(p("hs_gain"))));
    }
    out
}

impl MatchEq {
    pub(crate) fn body(&self, share: Option<f32>, view: &View, f: &mut Form) {
        const NAMES: f32 = 120.0;
        let scope = if view.mt_selection.is_some() {
            "the time selection"
        } else {
            "the whole session"
        };
        f.para(&if self.voice {
            format!("Nudges a voice toward a neutral speech tone. It measures the track over {scope}, then builds a gentle Parametric EQ (no band moves more than 6 dB). The target is a starting point: trust your ears over the numbers.")
        } else {
            format!("Makes one voice sound more like another. It measures both tracks over {scope}, then builds a Parametric EQ for the track you want to change. The volume stays the same; only the tone moves.")
        }, TEXT_DIM);
        let idle = share.is_none();
        let b = f.row("Match to", NAMES);
        let to = if self.voice {
            "Neutral voice target"
        } else {
            "Another track"
        };
        f.pick(b, to, idle, "list:mode");
        let b = f.row("Change this track", NAMES);
        f.pick(b, name(&self.tracks, self.source), idle, "list:source");
        if !self.voice {
            let b = f.row("To sound like", NAMES);
            f.pick(
                b,
                name(&self.tracks, self.reference),
                idle,
                "list:reference",
            );
            if self.source == self.reference {
                f.para("Pick two different tracks.", TEXT_DIM);
            }
        }
        if let Some(s) = share {
            return working(f, s, "Measuring");
        }
        if !self.message.is_empty() {
            f.para(&self.message, TEXT);
        }
        let Some(fit) = &self.fit else { return };
        let lines = in_words(fit);
        if lines.is_empty() {
            return f.para(
                if self.voice {
                    "This voice is already close to the target. No EQ is needed."
                } else {
                    "These two already sound alike. No EQ is needed."
                },
                TEXT,
            );
        }
        let cap = if self.voice { 6 } else { 12 };
        f.para(&format!("The tone differed by {:.1} dB on average; this EQ brings it to {:.1} dB (limit {cap} dB per band).", fit.error_before, fit.error_after), TEXT);
        bullets(f, &lines);
        f.para("Hear it before you trust it: the numbers match the average sound, not every word. Fine-tune it in the Parametric EQ afterward.", TEXT_DIM);
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let able = !self.tracks.is_empty() && (self.voice || self.source != self.reference);
        let run = |label| foot(label, "run").when(able);
        let mut out = vec![foot("Close", "close")];
        match &self.fit {
            None => out.push(run("Match").main()),
            Some(fit) => {
                out.push(run("Measure Again"));
                if fit.error_after < fit.error_before {
                    out.push(foot("Add EQ to Track", "apply").main());
                }
            }
        }
        out
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        match which {
            "mode" => vec![
                ("Another track".into(), "mode:0".into()),
                ("Neutral voice target".into(), "mode:1".into()),
            ],
            w => rows(w, &self.tracks),
        }
    }
}

// --- Auto Mic Mix

const REDUCE: [(&str, f32); 3] = [
    ("Gentle (8 dB)", 8.0),
    ("Standard (12 dB)", 12.0),
    ("Firm (18 dB)", 18.0),
];

pub struct MicMix {
    tracks: Vec<Offered>,
    off: BTreeSet<usize>,
    reduce: usize,
    pub result: Option<MixAnalysis>,
    message: String,
}

/// Minutes and seconds, or hours when long.
fn long(seconds: f32) -> String {
    let s = seconds.max(0.0).round() as u64;
    let (h, m, s) = (s / 3600, s % 3600 / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

impl MicMix {
    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        f.para("For a recording with one mic per person. It finds who is talking and turns the other mics down, so room sound and bleed stop stacking up. Each mic is judged against its own quiet level. When nobody talks, everything stays open.", TEXT_DIM);
        let top = f.y + 8.0;
        let b = f.at(13.0, 100.0, 18.0);
        f.text(b, "Mic tracks", FONT_SIZE, TEXT_DIM, Face::Plain);
        f.y += 25.0;
        for (n, t) in self.tracks.iter().enumerate() {
            let b = f.at(13.0, f.width() - 26.0, 19.0);
            f.tick(b, !self.off.contains(&n), &t.1, &format!("mic:{n}"));
            f.y += 23.0;
        }
        f.y += 6.0;
        let left = f.body.min.x;
        // The group's edge leaves room for its name.
        let (right, low) = (left + f.width(), f.y);
        for e in [
            r(left, top, left + 8.0, top + 1.0),
            r(left + 78.0, top, right, top + 1.0),
            r(left, low - 1.0, right, low),
            r(left, top, left + 1.0, low),
            r(right - 1.0, top, right, low),
        ] {
            f.fill(e, BORDER);
        }
        f.y += 10.0;
        let b = f.row("Turn down by", 120.0);
        f.pick(b, REDUCE[self.reduce].0, share.is_none(), "list:reduce");
        if self.tracks.len() - self.off.len() < 2 {
            f.para("Tick at least two tracks.", TEXT_DIM);
        }
        if let Some(s) = share {
            return working(f, s, "Listening to every track");
        }
        if !self.message.is_empty() {
            f.para(&self.message, TEXT);
        }
        let Some(a) = &self.result else { return };
        f.para("Who talked, from most to least:", TEXT);
        let mut all: Vec<_> = a.tracks.iter().collect();
        all.sort_by(|x, y| y.talk_seconds.total_cmp(&x.talk_seconds));
        let said = |t: &&crate::mic_tools::TrackMix| {
            let part = (t.share * 100.0).round();
            format!("{}: {} ({part}%)", t.name, long(t.talk_seconds))
        };
        bullets(f, &all.iter().map(said).collect::<Vec<_>>());
        f.para("This is by level, so laughing and crosstalk count as talking. Listen before you trust it. Writing the mix replaces each picked track's volume lane, and one undo restores them all.", TEXT_DIM);
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let able = self.tracks.len() - self.off.len() >= 2;
        let mut out = vec![foot("Close", "close")];
        if self.result.is_some() {
            out.push(foot("Measure Again", "run").when(able));
            out.push(foot("Write Volume Lanes", "apply").main());
        } else {
            out.push(foot("Measure", "run").main().when(able));
        }
        out
    }

    pub(crate) fn list(&self, _: &str) -> Vec<(String, String)> {
        let row = |(n, c): (usize, &(&str, f32))| (c.0.to_string(), format!("reduce:{n}"));
        REDUCE.iter().enumerate().map(row).collect()
    }
}

// --- Reduce Bleed

pub struct Bleed {
    tracks: Vec<Offered>,
    target: usize,
    reference: usize,
    pub message: String,
}

impl Bleed {
    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        const NAMES: f32 = 170.0;
        f.para("For recordings where each mic also hears the other speakers. It learns how the other mic's sound reaches this one and takes that out, keeping the voice on this mic. Run it before Auto Mic Mix. Each clip is cleaned into a copy; your original files are not changed, and one undo puts them back. The two tracks should be in step: use Sync Tracks first if they are not.", TEXT_DIM);
        let idle = share.is_none();
        let b = f.row("Clean this mic", NAMES);
        f.pick(b, name(&self.tracks, self.target), idle, "list:target");
        let b = f.row("Taking out the sound of", NAMES);
        f.pick(
            b,
            name(&self.tracks, self.reference),
            idle,
            "list:reference",
        );
        if self.target == self.reference {
            f.para("Pick two different tracks.", TEXT_DIM);
        }
        if let Some(s) = share {
            return working(f, s, "Cleaning");
        }
        if !self.message.is_empty() {
            f.para(&self.message, TEXT);
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        vec![
            foot("Close", "close"),
            foot("Reduce Bleed", "run")
                .main()
                .when(self.target != self.reference),
        ]
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        rows(which, &self.tracks)
    }
}

// --- Find Isolated Short Clips

pub struct Lone {
    longest: f64,
    gap: f64,
    rate: f64,
    pub items: Option<Vec<Isolated>>,
    ticked: BTreeSet<usize>,
}

impl Lone {
    pub(crate) fn body(&self, f: &mut Form) {
        f.para("Finds very short clips with nothing else near them on their own track, the stray bumps and breaths QuickPass can leave behind. Play each one, check the ones to remove, then remove them. Nothing is checked for you.", TEXT_DIM);
        let show = crate::js_compat::js_number_to_string;
        let b = f.row("Shorter than (s)", 138.0);
        f.field(b, &show(self.longest), "number:longest");
        let b = f.row("Empty around it (s)", 138.0);
        f.field(b, &show(self.gap), "number:gap");
        let Some(items) = &self.items else { return };
        if items.is_empty() {
            return f.para("No isolated short clips found. Nothing to clean up.", TEXT);
        }
        for (n, c) in items.iter().enumerate() {
            let wide = f.width();
            let s = c.start / self.rate;
            let m = (s / 60.0).floor();
            let at = format!("{} at {m}:{:04.1}", c.track_name, s - m * 60.0);
            let b = f.at(0.0, 220.0, 24.0);
            f.tick(b, self.ticked.contains(&n), &at, &format!("one:{n}"));
            let line = f.at(0.0, wide - 80.0, 24.0);
            f.press(line, &format!("one:{n}"));
            let b = f.at(228.0, 60.0, 24.0);
            let seconds = (c.end - c.start) / self.rate;
            f.text(
                b,
                &format!("{seconds:.2} s"),
                FONT_SIZE,
                TEXT_DIM,
                Face::Plain,
            );
            if c.overlaps_others {
                let b = f.at(290.0, wide - 370.0, 24.0);
                f.text(
                    b,
                    "under another track",
                    FONT_SIZE_SMALL,
                    TEXT_FAINT,
                    Face::Plain,
                );
            }
            let b = f.at(wide - 60.0, 60.0, 22.0);
            f.button(b, "Play", true, &format!("play:{n}"));
            f.y += 26.0;
        }
        f.y += 10.0;
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let n = self.ticked.len();
        let again = if self.items.is_some() {
            "Search Again"
        } else {
            "Search"
        };
        vec![
            foot(again, "run"),
            foot(&format!("Remove Checked ({n})"), "remove").when(n > 0),
            foot("Close", "close").main(),
        ]
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        let Ok(v) = text.trim().replace(',', ".").parse::<f64>() else {
            return;
        };
        match what {
            "longest" => self.longest = v.clamp(0.1, 3.0),
            "gap" => self.gap = v.clamp(0.5, 30.0),
            _ => {}
        }
    }
}

fn find(s: &Session, l: &Lone) -> Vec<Isolated> {
    let clip = |c: &crate::session::model::Clip| ClipIn {
        id: c.id.to_string(),
        name: c.name.clone(),
        span: crate::clip_math::ClipSpan {
            start: c.start as f64,
            source_in: c.source_in as f64,
            source_out: c.source_out as f64,
            looped: c.looped.as_ref().map(|_| {
                let rate = s.media.iter().find(|m| m.id == c.media_id);
                let rate = rate.map_or(s.sample_rate, |m| m.sample_rate);
                c.timeline_length(rate, s.sample_rate) as f64
            }),
            stretch: c.stretch.as_ref().map(|x| x.ratio),
        },
        media_rate: s
            .media
            .iter()
            .find(|m| m.id == c.media_id)
            .map(|m| f64::from(m.sample_rate)),
        locked: c.locked,
        muted: c.muted,
    };
    let tracks: Vec<TrackIn> = s
        .tracks
        .iter()
        .map(|t| TrackIn {
            id: t.id.to_string(),
            name: t.name.clone(),
            clips: t.clips.iter().map(clip).collect(),
        })
        .collect();
    let rate = f64::from(s.sample_rate);
    let o = Options {
        max_len: (l.longest * rate).round(),
        gap: (l.gap * rate).round(),
    };
    isolated_clips(&tracks, rate, o)
}

// --- What they do

/// The notice after Reduce Bleed.
fn bleed_said(removed: &[f32], locked: usize, unsuitable: usize) -> String {
    let left = |n: usize, what: &str| {
        let one = if n == 1 { "clip was" } else { "clips were" };
        format!("{n} {what} {one} left alone")
    };
    let mut notes = Vec::new();
    if locked > 0 {
        notes.push(left(locked, "locked"));
    }
    if unsuitable > 0 {
        notes.push(left(unsuitable, "looped or stretched"));
    }
    let tail = if notes.is_empty() {
        String::new()
    } else {
        format!(" {}.", notes.join(", "))
    };
    let n = removed.len();
    if n == 0 {
        return format!(
            "That mic picked up almost none of the other one, so nothing was changed.{tail}"
        );
    }
    let most = removed.iter().copied().fold(f32::MIN, f32::max);
    let one = if n == 1 { "clip" } else { "clips" };
    format!("Cleaned {n} {one}, up to {most:.1} dB quieter overall. One undo puts the originals back. Listen before you keep it.{tail}")
}

impl View {
    /// One of these dialogs for a menu item: none of them (`None`), one that cannot open now (the
    /// status line says why), or the dialog.
    pub(crate) fn mic_dialog(&mut self, path: &str) -> Option<Option<Kind>> {
        let which = match path {
            "Effects > Match EQ..." => 0,
            "Multitrack > Auto Mic Mix and Talk Time..." => 1,
            "Multitrack > Reduce Bleed..." => 2,
            "Multitrack > Find Isolated Short Clips..." => 3,
            _ => return None,
        };
        let s = match self.session_now() {
            Ok(s) => s,
            Err(e) => {
                self.chosen = Some(e);
                return Some(None);
            }
        };
        let some = |f: &dyn Fn(&crate::session::model::Track) -> bool| -> Vec<Offered> {
            let all = s.tracks.iter().enumerate();
            all.filter(|(_, t)| f(t))
                .map(|(i, t)| (i, t.name.clone()))
                .collect()
        };
        let clips = some(&|t| !t.clips.is_empty());
        let first = |of: &[Offered]| {
            let at = self.selected_track;
            let n = of.iter().position(|t| Some(t.0) == at).unwrap_or(0);
            (n, usize::from(n == 0).min(of.len().saturating_sub(1)))
        };
        let (kind, why) = match which {
            0 => {
                let tracks = some(&|_| true);
                let (source, reference) = first(&tracks);
                let empty = clips.is_empty();
                let k = Kind::MatchEq(MatchEq {
                    tracks,
                    source,
                    reference,
                    voice: false,
                    fit: None,
                    message: String::new(),
                });
                ((!empty).then_some(k), "Needs clips on the tracks.")
            }
            1 => {
                let tracks = some(&|t| t.kind != TrackKind::Midi && !t.clips.is_empty());
                let enough = tracks.len() >= 2;
                let k = Kind::MicMix(MicMix {
                    tracks,
                    off: BTreeSet::new(),
                    reduce: 1,
                    result: None,
                    message: String::new(),
                });
                (
                    enough.then_some(k),
                    "Needs two or more tracks with audio on them, one per mic.",
                )
            }
            2 => {
                let (target, reference) = first(&clips);
                let enough = clips.len() >= 2;
                let k = Kind::Bleed(Bleed {
                    tracks: clips,
                    target,
                    reference,
                    message: String::new(),
                });
                (enough.then_some(k), "Needs two tracks with audio on them.")
            }
            _ => {
                let k = Kind::Isolated(Lone {
                    longest: 0.8,
                    gap: 2.0,
                    rate: f64::from(s.sample_rate),
                    items: None,
                    ticked: BTreeSet::new(),
                });
                (
                    (!clips.is_empty()).then_some(k),
                    "Needs clips on the tracks.",
                )
            }
        };
        if kind.is_none() {
            self.chosen = Some(why.into());
        }
        Some(kind)
    }

    pub(crate) fn mics_act(&mut self, what: &str, rest: &str) {
        let n = rest.parse::<usize>().unwrap_or(0);
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::MatchEq(m)) => {
                match what {
                    "mode" => m.voice = n == 1,
                    "source" => m.source = n,
                    "reference" => m.reference = n,
                    "run" => return self.run_match_eq(),
                    "apply" => return self.add_match_eq(),
                    _ => return,
                }
                m.fit = None;
            }
            Some(Kind::MicMix(m)) => {
                match what {
                    "mic" => {
                        if !m.off.remove(&n) {
                            m.off.insert(n);
                        }
                    }
                    "reduce" => m.reduce = n.min(2),
                    "run" => return self.run_mic_mix(),
                    "apply" => return self.write_mic_mix(),
                    _ => return,
                }
                m.result = None;
            }
            Some(Kind::Bleed(b)) => match what {
                "target" => b.target = n,
                "reference" => b.reference = n,
                "run" => self.run_bleed(),
                _ => {}
            },
            Some(Kind::Isolated(l)) => match what {
                "one" => {
                    if !l.ticked.remove(&n) {
                        l.ticked.insert(n);
                    }
                }
                "play" => {
                    let Some(c) = l.items.as_ref().and_then(|i| i.get(n)) else {
                        return;
                    };
                    // From a second before it, as in the web page.
                    let at = (c.start / l.rate - 1.0).max(0.0) as f32;
                    if self.playing {
                        self.press(crate::shell::Transport::Play);
                    }
                    self.playhead = at;
                    self.press(crate::shell::Transport::Play);
                }
                "run" => self.search_lone(),
                "remove" => self.remove_lone(),
                _ => {}
            },
            _ => {}
        }
    }

    fn search_lone(&mut self) {
        let s = match self.session_now() {
            Ok(s) => s,
            Err(e) => return self.chosen = Some(e),
        };
        if let Some(Kind::Isolated(l)) = self.modal.as_mut().map(|m| &mut m.kind) {
            l.ticked.clear();
            l.items = Some(find(&s, l));
        }
    }

    fn remove_lone(&mut self) {
        let Some(Kind::Isolated(l)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        // The session is made anew for the edit, so the clips are found in it again.
        let (ticked, look) = (
            l.ticked.clone(),
            Lone {
                longest: l.longest,
                gap: l.gap,
                rate: l.rate,
                items: None,
                ticked: BTreeSet::new(),
            },
        );
        let mut n = 0;
        let done = self.run_ops_said(
            "Remove Isolated Clips",
            "Those clips are gone already.",
            |s, _| {
                let all = find(s, &look);
                let ids: Vec<&String> = ticked
                    .iter()
                    .filter_map(|i| all.get(*i))
                    .map(|c| &c.id)
                    .collect();
                n = ids.len();
                Ok(if ids.is_empty() {
                    Vec::new()
                } else {
                    vec![json!({"op": "remove_clips", "ids": ids})]
                })
            },
        );
        if done {
            let one = if n == 1 { "clip" } else { "clips" };
            self.chosen = Some(format!("Removed {n} isolated {one}"));
        }
        self.search_lone();
    }

    /// Says in the open dialog why something could not be done.
    fn modal_said(&mut self, why: String) {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::MatchEq(m)) => m.message = why,
            Some(Kind::MicMix(m)) => m.message = why,
            Some(Kind::Bleed(b)) => b.message = why,
            _ => self.chosen = Some(why),
        }
    }

    fn run_match_eq(&mut self) {
        let s = match self.session_on_disk(self.rate_now()) {
            Ok(s) => s,
            Err(e) => return self.modal_said(e),
        };
        let range = self.selected_span(s.sample_rate);
        let Some(Kind::MatchEq(m)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        m.fit = None;
        m.message.clear();
        let id = |n: usize| {
            let t = m.tracks.get(n).and_then(|t| s.tracks.get(t.0));
            t.map(|t| t.id)
        };
        let (Some(a), b) = (id(m.source), id(m.reference)) else {
            return;
        };
        let b = b.filter(|_| !m.voice);
        self.modal_work(move |told| {
            let parts = if b.is_some() { 2.0 } else { 1.0 };
            let look = |track, first: f32| -> Result<Option<Spectrum>, String> {
                let req = MixdownRequest {
                    track: Some(track),
                    range,
                    ..Default::default()
                };
                let rep = crate::export::analysis::analyze(&s, &req, &told.stop, |d, all| {
                    told.share((first + d as f32 / all.max(1) as f32) / parts);
                })
                .map_err(|e| e.to_string())?;
                let wide = |v: &[f32]| v.iter().map(|x| f64::from(*x)).collect();
                Ok((!rep.cancelled).then(|| Spectrum {
                    hz: wide(&rep.spectrum_hz),
                    db: wide(&rep.spectrum_db),
                }))
            };
            let out = (|| -> Result<Option<MatchFit>, String> {
                let stopped = || "Cancelled. Nothing changed.".to_string();
                let src = look(a, 0.0)?.ok_or_else(stopped)?;
                Ok(match b {
                    None => voice_target_eq(&src),
                    Some(b) => {
                        let to = look(b, 1.0)?.ok_or_else(stopped)?;
                        match_eq(&src, &to, MatchOptions::default())
                    }
                })
            })();
            Box::new(move |v| {
                if let Some(Kind::MatchEq(m)) = v.modal.as_mut().map(|m| &mut m.kind) {
                    match out {
                        Ok(Some(fit)) => m.fit = Some(fit),
                        Ok(None) => {
                            m.message =
                                "There was not enough audio on those tracks to measure.".into();
                        }
                        Err(e) => m.message = e,
                    }
                }
            })
        });
    }

    fn add_match_eq(&mut self) {
        let Some(Kind::MatchEq(m)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        let (Some(fit), Some(at)) = (m.fit.as_ref(), m.tracks.get(m.source).map(|t| t.0)) else {
            return;
        };
        let params: Vec<(String, f64)> = fit.params.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let mut to = String::new();
        let done = self.run_ops_said("Match EQ", "That track is gone.", |s, doc| {
            let Some(t) = s.tracks.get(at) else {
                return Ok(Vec::new());
            };
            to.clone_from(&t.name);
            let set: Vec<(&str, f64)> = params.iter().map(|(k, v)| (k.as_str(), *v)).collect();
            let chain = &doc["tracks"][at]["effects"];
            let next = crate::modal_match::with_effect(
                chain,
                "altaudio.parametric_eq",
                &set,
                Some("Match EQ"),
            )
            .ok_or("That Voice Chain is full: it holds 16 effects.")?;
            Ok(vec![json!({"op": "set_effects", "target": {"kind": "track", "id": t.id.to_string()}, "chain": next})])
        });
        if done {
            self.close_modal();
            self.selected_track = Some(at);
            self.chosen = Some(format!("Added a Parametric EQ to {to}. Listen with it on and off; adjust the bands if a word sounds off."));
        }
    }

    fn run_mic_mix(&mut self) {
        let s = match self.session_on_disk(self.rate_now()) {
            Ok(s) => s,
            Err(e) => return self.modal_said(e),
        };
        let Some(Kind::MicMix(m)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        m.result = None;
        m.message.clear();
        let on = m.tracks.iter().enumerate();
        let ids: Vec<_> = on
            .filter(|(n, _)| !m.off.contains(n))
            .filter_map(|(_, t)| s.tracks.get(t.0).map(|t| t.id))
            .collect();
        let options = MixOptions {
            reduce_db: Some(REDUCE[m.reduce].1),
            ..Default::default()
        };
        self.modal_work(move |told| {
            let out = analyze(&s, &ids, options, |v| told.share(v));
            let stopped = told.stopped();
            Box::new(move |v| {
                if let Some(Kind::MicMix(m)) = v.modal.as_mut().map(|m| &mut m.kind) {
                    match out {
                        Ok(_) if stopped => {}
                        Ok(a) => m.result = Some(a),
                        Err(e) => m.message = e,
                    }
                }
            })
        });
    }

    fn write_mic_mix(&mut self) {
        let Some(Kind::MicMix(m)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        let Some(a) = m.result.take() else { return };
        let on: Vec<usize> = (0..m.tracks.len()).filter(|n| !m.off.contains(n)).collect();
        let at: Vec<usize> = on.iter().map(|n| m.tracks[*n].0).collect();
        let n = a.tracks.len();
        let done = self.run_ops_said("Auto Mic Mix", "Nothing needed changing.", |s, doc| {
            let mut ops = Vec::new();
            for (i, mix) in at.iter().zip(&a.tracks) {
                let Some(t) = s.tracks.get(*i).filter(|_| !mix.points.is_empty()) else {
                    continue;
                };
                let mut lanes = doc["tracks"][*i]["envelopes"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let points = serde_json::to_value(&mix.points).map_err(|e| e.to_string())?;
                let volume = |l: &&mut Value| l["target"]["type"] == "volume";
                match lanes.iter_mut().find(volume) {
                    Some(l) => {
                        l["enabled"] = json!(true);
                        l["points"] = points;
                    }
                    None => lanes.push(json!({
                        "id": crate::session::model::new_id().to_string(),
                        "target": {"type": "volume"},
                        "enabled": true,
                        "points": points,
                    })),
                }
                ops.push(
                    json!({"op": "set_envelopes", "owner": t.id.to_string(), "envelopes": lanes}),
                );
            }
            Ok(ops)
        });
        if done {
            self.close_modal();
            self.chosen = Some(format!("Wrote volume lanes for {n} tracks. Quiet mics drop while someone else talks; undo takes it all back. Adjust the lanes by hand where a word sounds off."));
        }
    }

    /// The folder for files a tool makes, beside the session.
    pub(crate) fn beside_session(&self, name: &str) -> Option<std::path::PathBuf> {
        let (path, _) = self.session_source.as_ref()?;
        Some(path.parent()?.join(name))
    }

    /// Takes a file a tool made into the window. Gives its number and its place in the list of
    /// audio the window added.
    pub(crate) fn take_in(&mut self, path: &std::path::Path) -> Result<usize, String> {
        let wave = std::sync::Arc::new(crate::media::wave_data(path)?);
        let rate = self.sink.as_ref().map_or(wave.rate, |s| s.rate());
        let audio = crate::sound::decode_stream(path, rate, None)?;
        self.media.push(Some(wave.clone()));
        let n = self.media.len() - 1;
        self.media_src
            .push((n, crate::audio::MediaSrc::File(path.to_path_buf())));
        self.set_pcm(&wave, audio);
        Ok(n)
    }

    fn run_bleed(&mut self) {
        let s = match self.session_on_disk(self.rate_now()) {
            Ok(s) => s,
            Err(e) => return self.modal_said(e),
        };
        let folder = self.beside_session("Bleed Reduced");
        let Some(Kind::Bleed(b)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        b.message.clear();
        let Some(folder) = folder else {
            b.message =
                "Save the session first. Cleaned audio is kept in a folder next to it.".into();
            return;
        };
        let (Some(&(i, _)), Some(&(o, _))) = (b.tracks.get(b.target), b.tracks.get(b.reference))
        else {
            return;
        };
        let (Some(track), Some(other)) = (s.tracks.get(i), s.tracks.get(o).map(|t| t.id)) else {
            return;
        };
        let locked = track.clips.iter().filter(|c| c.locked).count();
        let work: Vec<(usize, _, String)> = track
            .clips
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.locked && c.looped.is_none() && c.stretch.is_none())
            .map(|(j, c)| (j, c.id, format!("{} Cleaned", c.name)))
            .collect();
        let unsuitable = track.clips.len() - locked - work.len();
        if work.is_empty() {
            b.message = format!("Nothing to clean: {locked} locked and {unsuitable} looped or stretched clips are left alone.");
            return;
        }
        self.modal_work(move |told| {
            let mut done = Vec::new();
            let mut wrong = None;
            for (k, (j, id, name)) in work.iter().enumerate() {
                if told.stopped() {
                    wrong = Some("Cancelled. Nothing changed.".to_string());
                    break;
                }
                match clean_clip(&s, *id, other, &folder, name, &BleedSettings::default()) {
                    Ok(c) => done.push((*j, c)),
                    Err(e) => {
                        wrong = Some(e);
                        break;
                    }
                }
                told.share((k + 1) as f32 / work.len() as f32);
            }
            Box::new(move |v| {
                let said = match wrong {
                    Some(e) => e,
                    None => v
                        .use_cleaned(i, done, locked, unsuitable)
                        .unwrap_or_else(|e| e),
                };
                if let Some(Kind::Bleed(b)) = v.modal.as_mut().map(|m| &mut m.kind) {
                    b.message = said;
                }
            })
        });
    }

    /// Points the cleaned clips of track `i` at their copies, as one undo step.
    fn use_cleaned(
        &mut self,
        i: usize,
        done: Vec<(usize, crate::mic_tools::BleedCopy)>,
        locked: usize,
        unsuitable: usize,
    ) -> Result<String, String> {
        // Copies that hardly differ are not used.
        let keep: Vec<_> = done.into_iter().filter(|d| d.1.removed_db >= 0.2).collect();
        let removed: Vec<f32> = keep.iter().map(|d| d.1.removed_db).collect();
        if !keep.is_empty() {
            let first = self.media_src.len();
            for (_, c) in &keep {
                self.take_in(&c.path)?;
            }
            let added = self.media_src.len();
            self.run_ops("Reduce Bleed", |s, doc| {
                // What the window added comes last in the session, in the same order.
                let start = s.media.len() - added + first;
                let t = s.tracks.get(i).ok_or("the track is gone")?;
                let (mut ids, mut clips) = (Vec::new(), Vec::new());
                for (k, (j, _)) in keep.iter().enumerate() {
                    let m = &s.media[start + k];
                    let mut c = doc["tracks"][i]["clips"][*j].clone();
                    ids.push(c["id"].clone());
                    c["media_id"] = json!(m.id.to_string());
                    c["source_in"] = json!(0);
                    c["source_out"] = json!(m.length);
                    clips.push(json!([t.id.to_string(), c]));
                }
                Ok(vec![
                    json!({"op": "remove_clips", "ids": ids}),
                    json!({"op": "restore_clips", "clips": clips}),
                ])
            })?;
        }
        Ok(bleed_said(&removed, locked, unsuitable))
    }
}
