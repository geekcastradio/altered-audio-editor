// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The dialogs that ask for a few numbers and act: Insert Silence, Generate, Session Properties,
//! Close Dead Space, Add Ad Slot, Normalize, Amplify, Stretch and Sync Tracks. Each shows what is
//! true now, says what is wrong with an answer while it is typed, and acts by the app's own rules.

use serde_json::json;

use crate::choices::readout;
use crate::form::{Face, Form};
use crate::mix_routing::{describe_sync, trust, TrackSync};
use crate::modal::{foot, working, Foot, Kind};
use crate::modal_start::rate_name;
use crate::multitrack::MASTER;
use crate::normalize::{
    kind_info, level_of, normalize_label, plan_normalize, show, ChannelLevels, NormalizeKind,
    NormalizePlan, Side,
};
use crate::shell::View;
use crate::theme::*;

/// Where both interfaces keep the last Generate answers.
const GENERATED: &str = "generate.last";
/// And the last Normalize answers.
const NORMALIZED: &str = "normalize.defaults";
/// What each way to normalize is called there.
const KIND_IDS: [&str; 3] = ["peak", "rms", "lufs"];
const NAMES: f32 = 96.0;
const RATES: [u32; 6] = [22_050, 32_000, 44_100, 48_000, 88_200, 96_000];
const DEPTHS: [(u32, &str); 3] = [(16, "16-bit"), (24, "24-bit"), (32, "32-bit float")];
const LAWS: [(&str, &str, &str); 2] = [
    (
        "constant_power",
        "-3 dB at center",
        "A sound keeps the same loudness as it moves across the mix.",
    ),
    (
        "balance",
        "Balance (full level at center)",
        "Centered plays both sides at full level; panning turns the far side down.",
    ),
];
const TARGETS: [(&str, &str); 6] = [
    ("", "Use my Settings choice"),
    ("podcast-stereo", "Podcast, stereo (-16 LUFS)"),
    ("podcast-mono", "Podcast, mono (-19 LUFS)"),
    ("spotify", "Louder platforms (-14 LUFS)"),
    ("broadcast", "Broadcast (your region)"),
    ("custom", "Custom (from Settings)"),
];
const LEVELS: [(NormalizeKind, &str); 3] = [
    (NormalizeKind::Peak, "Peak (dB)"),
    (NormalizeKind::Rms, "Average (RMS) (dB)"),
    (NormalizeKind::Lufs, "Loudness (LUFS)"),
];
const NOISES: [(&str, &str); 2] = [
    ("pink", "Pink (softer, like room tone)"),
    ("white", "White (even, bright)"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Silence,
    Tone,
    Noise,
    Properties,
    DeadSpace,
    AdSlot,
    Normalize,
    Amplify,
    Stretch,
    Sync,
}

/// A dialog and its answers. Which of them it shows depends on what it is.
#[derive(Clone, Debug)]
pub struct Quick {
    pub what: What,
    /// The length, pause, gain or target as it is typed.
    pub number: String,
    pub frequency: String,
    pub level: String,
    /// Pink noise, not white.
    pink: bool,
    stereo: bool,
    /// On every track, not only the picked one.
    every: bool,
    /// Silence what is selected and move nothing.
    over: bool,
    /// Seconds of the time selection, or of the selected part of the file.
    picked: Option<f64>,
    name: String,
    rate: u32,
    depth: usize,
    law: usize,
    was: (u32, usize),
    target: usize,
    kind: NormalizeKind,
    sides: bool,
    levels: Option<ChannelLevels>,
    /// The two tracks of Sync Tracks: the one that stays and the one that moves.
    pair: (usize, usize),
    found: Option<TrackSync>,
    message: String,
}

fn number(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".");
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A length typed as seconds, or as minutes and seconds with a colon.
fn seconds(text: &str) -> Option<f64> {
    let mut total = 0.0;
    for part in text.split(':') {
        total = total * 60.0 + number(part)?;
    }
    (total > 0.0).then_some(total)
}

fn plain(v: f64) -> String {
    crate::js_compat::js_number_to_string((v * 1000.0).round() / 1000.0)
}

/// "+11.04 dB".
fn gain(v: f64) -> String {
    format!("{}{v:.2} dB", if v >= 0.0 { "+" } else { "" })
}

impl Quick {
    fn new(what: What) -> Self {
        Self {
            what,
            number: "5".into(),
            frequency: "1000".into(),
            level: "-18".into(),
            pink: true,
            stereo: false,
            every: true,
            over: false,
            picked: None,
            name: String::new(),
            rate: 48_000,
            depth: 1,
            law: 1,
            was: (48_000, 1),
            target: 0,
            kind: NormalizeKind::Peak,
            sides: false,
            levels: None,
            pair: (0, 1),
            found: None,
            message: String::new(),
        }
    }

    pub fn title(&self) -> &'static str {
        match self.what {
            What::Silence => "Insert Silence",
            What::Tone => "Generate Tone",
            What::Noise => "Generate Noise",
            What::Properties => "Session Properties",
            What::DeadSpace => "Close Dead Space",
            What::AdSlot => "Add Ad Slot",
            What::Normalize => "Normalize",
            What::Amplify => "Amplify",
            What::Stretch => "Stretch",
            What::Sync => "Sync Tracks",
        }
    }

    pub fn width(&self) -> f32 {
        match self.what {
            What::Normalize => 520.0,
            What::Sync => 440.0,
            What::DeadSpace | What::AdSlot | What::Amplify | What::Stretch => 380.0,
            _ => 420.0,
        }
    }

    /// Insert Silence turns the selection into silence and moves nothing.
    fn replacing(&self) -> bool {
        self.what == What::Silence && self.over && self.picked.is_some()
    }

    fn plan(&self, two: bool) -> Option<Result<NormalizePlan, String>> {
        let target = number(&self.number).unwrap_or(f64::NAN);
        let levels = self.levels.as_ref()?;
        Some(plan_normalize(levels, self.kind, target, self.sides && two))
    }

    /// Whether the main button can be pressed, and what is wrong when it cannot.
    fn ready(&self, view: &View) -> Result<(), String> {
        let hour = |s: f64| s <= 3600.0;
        match self.what {
            What::Silence if self.replacing() => Ok(()),
            What::Silence | What::Tone | What::Noise => {
                if seconds(&self.number).is_none() {
                    return Err("Type a length like 5, 2.5 or 1:30.".into());
                }
                if !seconds(&self.number).is_some_and(hour) {
                    return Err("The length can be up to an hour.".into());
                }
                let hz = number(&self.frequency).filter(|f| (1.0..=20_000.0).contains(f));
                if self.what == What::Tone && hz.is_none() {
                    return Err("The frequency can be from 1 to 20000 Hz.".into());
                }
                let db = number(&self.level).filter(|l| (-96.0..=0.0).contains(l));
                match self.what != What::Silence && db.is_none() {
                    true => Err("The level can be from -96 to 0 dB.".into()),
                    false => Ok(()),
                }
            }
            What::Properties => match self.name.trim().is_empty() {
                true => Err(String::new()),
                false => Ok(()),
            },
            What::DeadSpace => match number(&self.number) {
                Some(v) if (0.0..=2.0).contains(&v) => Ok(()),
                _ => Err("Enter a pause between 0 and 2 seconds.".into()),
            },
            What::AdSlot => match number(&self.number) {
                Some(v) if v > 0.0 && hour(v) => Ok(()),
                _ => Err("Enter a length in seconds, for example 30 or 60.".into()),
            },
            What::Normalize => match self.plan(view.file_is_stereo()) {
                None => Err(String::new()),
                Some(r) => r.map(|_| ()),
            },
            What::Amplify => match number(&self.number) {
                Some(v) if (-96.0..=48.0).contains(&v) => Ok(()),
                _ => Err("Type the change in dB, like -3 or 2.5.".into()),
            },
            What::Stretch => {
                let (Some(to), Some(have)) = (seconds(&self.number), self.picked) else {
                    return Err("Type a length like 30 or 1:15.5.".into());
                };
                match (0.25..=4.0).contains(&(to / have.max(1e-6))) {
                    true => Ok(()),
                    false => Err("Stretch works from a quarter to four times the length.".into()),
                }
            }
            What::Sync => match self.pair.0 == self.pair.1 {
                true => Err("Pick two different tracks.".into()),
                false => Ok(()),
            },
        }
    }

    /// The answers with what is being typed now in place of what the field held.
    fn live(&self, view: &View) -> Quick {
        let mut q = self.clone();
        let typing = view.small.typing.as_ref();
        if let Some((_, what, text, _)) = typing.filter(|t| t.0 == crate::modal::ID) {
            q.typed(what.trim_start_matches("number:"), text);
        }
        q
    }

    pub(crate) fn body(&self, view: &View, share: Option<f32>, f: &mut Form) {
        self.live(view).filled(view, share, f);
    }

    fn filled(&self, view: &View, share: Option<f32>, f: &mut Form) {
        match self.what {
            What::Silence => self.silence_body(view, f),
            What::Tone | What::Noise => self.make_body(view, f),
            What::Properties => self.facts_body(view, f),
            What::DeadSpace => {
                let ask = "Pause to leave where nobody is talking, in seconds (0 to 2). Stretches where every track is empty get shortened to this.";
                f.ask(ask, &self.number, "number:value");
            }
            What::AdSlot => {
                let ask = "Contracted length of the read (seconds)";
                f.ask(ask, &self.number, "number:value");
            }
            What::Normalize => return self.normalize_body(view, f),
            What::Amplify => {
                let ask = match self.picked.is_some() {
                    true => "Change the selection by (dB)",
                    false => "Change the whole file by (dB)",
                };
                f.ask(ask, &self.number, "number:value");
            }
            What::Stretch => {
                let part = match view.selection.is_some() {
                    true => "the selection",
                    false => "the whole file",
                };
                let now = self.picked.unwrap_or(0.0);
                let ask = format!("New length for {part}, now {now:.3} s. Seconds, or minutes:seconds. The pitch stays the same.");
                f.ask(&ask, &self.number, "number:value");
                if let (Some(to), Some(have)) = (seconds(&self.number), self.picked) {
                    let ratio = to / have.max(1e-6);
                    let far = match (ratio - 1.0).abs() > 0.25 {
                        true => " Beyond about 25% either way, speech starts to sound processed.",
                        false => "",
                    };
                    f.fine(&format!(
                        "That is {:.1}% of its length now.{far}",
                        ratio * 100.0
                    ));
                }
            }
            What::Sync => return self.sync_body(view, share, f),
        }
        if let Err(why) = self.ready(view) {
            if !why.is_empty() {
                f.para(&why, DANGER);
            }
        }
    }

    fn typed_row(&self, f: &mut Form, name: &str, unit: &str) {
        self.field_row(f, name, unit, &self.number, "number:value");
    }

    fn field_row(&self, f: &mut Form, name: &str, unit: &str, value: &str, act: &str) {
        let b = f.row(name, NAMES);
        let mut field = b;
        field.max.x = b.min.x + 110.0;
        f.field(field, value, act);
        let mut rest = b;
        rest.min.x = field.max.x + 8.0;
        f.text(rest, unit, FONT_SIZE, TEXT_DIM, Face::Plain);
    }

    fn silence_body(&self, view: &View, f: &mut Form) {
        let over = self.replacing();
        let words = match over {
            true => "Replaces the time selection with silence. Nothing moves; audio in the selection is removed.",
            false => "Makes room at the playhead. Clips after it move later; a clip under the playhead is split.",
        };
        f.para(words, TEXT_DIM);
        if let Some(s) = self.picked {
            f.boxed("", |f| {
                let words = format!("Silence the time selection ({s:.2} s), moving nothing");
                f.answer(self.over, &words, "over:1");
                let words = "Insert new silence at the playhead, pushing audio later";
                f.answer(!self.over, words, "over:0");
            });
        }
        if !over {
            self.typed_row(f, "Length", "seconds, or m:ss");
        }
        let words = match over {
            true => "On every track",
            false => "On every track (keeps them in sync; markers move too)",
        };
        f.boxed("", |f| {
            f.answer(self.every, words, "every:1");
            match view.picked_track() {
                Some(t) => f.answer(!self.every, &format!("Only on {}", t.name), "every:0"),
                None => f.no_answer("Only on the selected track (select one first)"),
            }
        });
    }

    fn make_body(&self, view: &View, f: &mut Form) {
        let on = view.picked_track().map(|t| format!(" on {}", t.name));
        let on = on.unwrap_or_default();
        let words = format!("Creates a new audio file in the session's Generated folder and places it at the playhead{on}.");
        f.para(&words, TEXT_DIM);
        self.typed_row(f, "Length", "seconds, or m:ss");
        let average = match self.what {
            What::Tone => {
                self.field_row(f, "Frequency", "Hz", &self.frequency, "number:frequency");
                "dBFS peak"
            }
            _ => {
                let b = f.row("Type", NAMES);
                f.pick(b, NOISES[usize::from(!self.pink)].1, true, "list:noise");
                "dBFS average"
            }
        };
        self.field_row(f, "Level", average, &self.level, "number:level");
        let b = f.row("Channels", NAMES);
        f.pick(
            b,
            if self.stereo { "Stereo" } else { "Mono" },
            true,
            "list:channels",
        );
    }

    fn facts_body(&self, view: &View, f: &mut Form) {
        let b = f.stack("Name", 0.0, f.width());
        f.field(b, &self.name, "words:name");
        f.gap(58.0);
        let half = (f.width() - 10.0) / 2.0;
        let b = f.stack("Sample rate", 0.0, half);
        f.pick(b, &rate_name(self.rate), true, "list:rate");
        let b = f.stack("Bit depth", half + 10.0, half);
        f.pick(b, DEPTHS[self.depth].1, true, "list:depth");
        f.gap(58.0);
        let b = f.stack("Pan law", 0.0, f.width());
        f.pick(b, LAWS[self.law].1, true, "list:law");
        f.gap(58.0);
        let changed = match self.law != self.was.1 {
            true => " Changing it changes how every panned track sounds in the mix.",
            false => "",
        };
        f.small(&format!("{}{changed}", LAWS[self.law].2));
        let b = f.stack("Loudness target", 0.0, f.width());
        f.pick(b, TARGETS[self.target].1, true, "list:target");
        f.gap(58.0);
        f.small("What File > Check Loudness measures this session against. It is saved with the session and with a template made from it.");
        if self.rate != self.was.0 {
            f.small("Clips keep their place in time. Files at a different rate are converted as they play, so nothing on disk changes.");
        }
        let clips: usize = view.tracks.iter().map(|t| t.clips.len()).sum();
        let end = f64::from(view.end);
        let bytes = end * f64::from(self.rate) * 2.0 * f64::from(DEPTHS[self.depth].0) / 8.0;
        let mb = bytes / 1024.0 / 1024.0;
        let size = match mb >= 1024.0 {
            true => format!("{:.2} GB", mb / 1024.0),
            false => format!("{mb:.1} MB"),
        };
        let mut files: Vec<usize> = view
            .tracks
            .iter()
            .flat_map(|t| &t.clips)
            .filter_map(|c| c.media)
            .collect();
        files.sort_unstable();
        files.dedup();
        let saved = match &view.session_source {
            Some((p, _)) if !view.unsaved_new => p.display().to_string(),
            _ => "Not saved yet".into(),
        };
        // A long place keeps its end, which tells more than its start.
        let long = saved.chars().count().saturating_sub(40);
        let saved = match long {
            0 => saved,
            _ => format!("...{}", saved.chars().skip(long + 3).collect::<String>()),
        };
        f.facts(&[
            ("Tracks", view.tracks.len().to_string()),
            ("Clips", clips.to_string()),
            ("Files used", files.len().to_string()),
            ("Length", readout(end)),
            ("Stereo mixdown", size),
            ("Saved at", saved),
        ]);
    }

    fn normalize_body(&self, view: &View, f: &mut Form) {
        let two = view.file_is_stereo();
        let names: &[(&str, Side)] = match two {
            true => &[
                ("Left", Side::Left),
                ("Right", Side::Right),
                ("Both", Side::Both),
            ],
            false => &[("Level", Side::Both)],
        };
        let place = |k: usize| 200.0 + 90.0 * k as f32;
        for (k, (name, _)) in names.iter().enumerate() {
            let b = f.at(place(k), 80.0, 20.0);
            f.text_right(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Strong);
        }
        f.y += 21.0;
        for (kind, name) in LEVELS {
            let line = f.at(0.0, f.width(), 21.0);
            let ink = match kind == self.kind {
                true => {
                    f.fill(line, SURFACE_3);
                    TEXT
                }
                false => TEXT_DIM,
            };
            let b = f.at(6.0, 190.0, 21.0);
            f.text(b, name, FONT_SIZE_SMALL, ink, Face::Plain);
            for (k, (_, side)) in names.iter().enumerate() {
                let level = self.levels.as_ref();
                let shown = level.map_or("...".into(), |l| show(level_of(l, kind, *side)));
                let b = f.at(place(k), 80.0, 21.0);
                f.text_right(b, &shown, FONT_SIZE_SMALL, ink, Face::Number);
            }
            f.y += 22.0;
        }
        f.y += 8.0;
        let info = kind_info(self.kind);
        let b = f.row("Normalize to", NAMES);
        f.pick(b, info.label, true, "list:kind");
        self.typed_row(f, "Target", info.unit);
        f.fine(info.hint);
        if two {
            let words = "Each side on its own (left and right each reach the target)";
            let b = f.at(0.0, f.width(), 20.0);
            f.tick(b, self.sides, words, "sides:");
            f.y += 25.0;
        }
        match self.plan(two) {
            None => f.para("Measuring the file\u{2026}", TEXT_DIM),
            Some(Err(why)) => f.para(&why, DANGER),
            Some(Ok(p)) => {
                let change = match p.per_channel {
                    true => format!("Left {}, right {}.", gain(p.gains[0]), gain(p.gains[1])),
                    false => format!("{}.", gain(p.gains[0])),
                };
                let after = p.peak_after.map_or(String::new(), |v| {
                    format!(" Highest peak afterwards: {v:.1} dB.")
                });
                f.para(&format!("{change}{after}"), VALUE);
                if p.peak_after.is_some_and(|v| v > 0.0) {
                    f.para("That pushes the peaks above 0 dB, so an export will clip. Add a Limiter in the Voice Chain, or aim lower.", DANGER);
                }
            }
        }
    }

    fn sync_body(&self, view: &View, share: Option<f32>, f: &mut Form) {
        f.para("Lines up two recordings of the same conversation, such as a call recording and a local mic. The first track stays put and is never changed. Both tracks must have heard some of the same audio, and each needs at least two minutes of it.", TEXT_DIM);
        let free = share.is_none();
        let name = |i: usize| view.tracks.get(i).map_or("", |t| t.name.as_str());
        let b = f.row("Keep in place", 110.0);
        f.pick(b, name(self.pair.0), free, "list:first");
        let b = f.row("Move this one", 110.0);
        f.pick(b, name(self.pair.1), free, "list:second");
        if let Err(why) = self.ready(view) {
            f.fine(&why);
        }
        if !self.message.is_empty() {
            f.advice(&self.message);
        }
        if let Some(r) = &self.found {
            for line in describe_sync(r, f64::from(view.session_rate)) {
                f.para(&line, VALUE);
            }
            f.para(
                match trust(r) {
                    "weak" => {
                        "This match is weak. Listen to both tracks together before you trust it."
                    }
                    "fair" => "This match is fair.",
                    _ => "This is a strong match.",
                },
                TEXT_DIM,
            );
        }
        if let Some(share) = share {
            working(f, share, "Listening to both tracks\u{2026}");
        }
    }

    pub(crate) fn feet(&self, view: &View, busy: bool) -> Vec<Foot> {
        let now = self.live(view);
        let ok = !busy && now.ready(view).is_ok();
        let label = match self.what {
            What::Silence if now.replacing() => "Silence",
            What::Silence => "Insert",
            What::Tone | What::Noise => "Generate",
            What::Normalize => "Normalize",
            What::Sync if busy => return vec![foot("Cancel", "close")],
            What::Sync => {
                let moves = self.found.as_ref().is_some_and(|r| r.offset.round() != 0.0);
                let again = match self.found {
                    Some(_) => foot("Measure Again", "measure"),
                    None => foot("Measure", "measure").main(),
                };
                let mut all = vec![foot("Close", "close"), again.when(ok)];
                if moves {
                    all.push(foot("Move Track", "apply").main());
                }
                return all;
            }
            _ => "OK",
        };
        vec![
            foot("Cancel", "close"),
            foot(label, "apply").main().when(ok),
        ]
    }

    pub(crate) fn list(&self, which: &str, view: &View) -> Vec<(String, String)> {
        let names: Vec<String> = match which {
            "noise" => NOISES.iter().map(|n| n.1.into()).collect(),
            "channels" => vec!["Mono".into(), "Stereo".into()],
            "rate" => self.rates().into_iter().map(rate_name).collect(),
            "depth" => DEPTHS.iter().map(|d| d.1.into()).collect(),
            "law" => LAWS.iter().map(|d| d.1.into()).collect(),
            "target" => TARGETS.iter().map(|d| d.1.into()).collect(),
            "kind" => LEVELS.iter().map(|k| kind_info(k.0).label.into()).collect(),
            _ => view.tracks.iter().map(|t| t.name.clone()).collect(),
        };
        let row = |(i, n): (usize, String)| (n, format!("{which}:{i}"));
        names.into_iter().enumerate().map(row).collect()
    }

    /// The usual rates, with the session's own when it is another.
    fn rates(&self) -> Vec<u32> {
        let mut all = RATES.to_vec();
        if !all.contains(&self.was.0) {
            all.push(self.was.0);
            all.sort_unstable();
        }
        all
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        match what {
            "words:name" => self.name = text.to_string(),
            "frequency" => self.frequency = text.trim().to_string(),
            "level" => self.level = text.trim().to_string(),
            _ => self.number = text.trim().to_string(),
        }
    }

    fn choose(&mut self, what: &str, rest: &str) {
        let n = rest.parse::<usize>().unwrap_or(0);
        match what {
            "over" => self.over = n == 1,
            "every" => self.every = n == 1,
            "noise" => self.pink = n == 0,
            "channels" => self.stereo = n == 1,
            "rate" => self.rate = self.rates().get(n).copied().unwrap_or(self.rate),
            "depth" => self.depth = n.min(2),
            "law" => self.law = n.min(1),
            "target" => self.target = n.min(TARGETS.len() - 1),
            "sides" => self.sides = !self.sides,
            "kind" => {
                self.kind = LEVELS[n.min(2)].0;
                self.number = plain(kind_info(self.kind).initial);
            }
            "first" => self.pair.0 = n,
            "second" => self.pair.1 = n,
            _ => return,
        }
        if matches!(what, "first" | "second") {
            (self.found, self.message) = (None, String::new());
        }
    }
}

fn new_id() -> String {
    crate::session::model::new_id().to_string()
}

fn locked<T>(_: T) -> String {
    "A clip that would move is locked. Unlock it first.".into()
}

impl View {
    /// The track the dialogs that can work on one would work on.
    fn picked_track(&self) -> Option<&crate::multitrack::DemoTrack> {
        let i = self.selected_track.filter(|i| *i != MASTER)?;
        self.tracks.get(i)
    }

    fn file_is_stereo(&self) -> bool {
        self.wave_doc.as_ref().is_some_and(|d| d.channels > 1)
    }

    /// One of these dialogs for a menu row: `None` when it is not one, `Some(None)` when it cannot
    /// open now (the status line says why).
    pub(crate) fn quick_dialog(&mut self, path: &str) -> Option<Option<Kind>> {
        let what = match path {
            "Multitrack > Insert Silence at Playhead..." | "Effects > Generate > Silence..." => {
                What::Silence
            }
            "Effects > Generate > Tone..." => What::Tone,
            "Effects > Generate > Noise..." => What::Noise,
            "Multitrack > Session Properties..." => What::Properties,
            "Multitrack > Close Dead Space..." => What::DeadSpace,
            "Edit > Markers > Add Ad Slot..." => What::AdSlot,
            "Effects > Amplitude > Normalize..." => What::Normalize,
            "Effects > Amplitude > Amplify..." => What::Amplify,
            "Clip > Stretch > Stretch Selection or File..."
            | "Effects > Pitch and Time > Stretch Selection or File..." => What::Stretch,
            crate::mics::SYNC => What::Sync,
            _ => return None,
        };
        let of_file = matches!(what, What::Normalize | What::Amplify | What::Stretch);
        if of_file && !self.wave_doc.as_ref().is_some_and(|d| d.length() > 0) {
            self.chosen = Some("There is no audio to change. Open a file first.".into());
            return Some(None);
        }
        if !of_file && !self.has_session() {
            self.chosen = Some("Open a session first.".into());
            return Some(None);
        }
        let mut q = Quick::new(what);
        let picked = self.mt_selection.map(|(a, b)| f64::from((b - a).abs()));
        q.picked = picked.filter(|s| *s > 0.0);
        match what {
            What::Silence | What::Tone | What::Noise => {
                let kept = self.saved_value(GENERATED);
                let num = |k: &str, or: f64| plain(kept[k].as_f64().unwrap_or(or));
                q.number = num("seconds", 5.0);
                q.frequency = num("frequency", 1000.0);
                q.level = num("levelDb", -18.0);
                q.pink = kept["noise"] != "white";
                q.stereo = kept["channels"] != 1;
                q.every = kept["allTracks"] != false || self.picked_track().is_none();
                q.over = q.picked.is_some();
            }
            What::Properties => {
                let doc = self.session_now();
                let doc = doc.and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()));
                let doc = match doc {
                    Ok(d) => d,
                    Err(e) => {
                        self.chosen = Some(e);
                        return Some(None);
                    }
                };
                let p = crate::session_rules::current_properties(&doc);
                q.name = p["name"].as_str().unwrap_or("").to_string();
                q.rate = p["sampleRate"].as_u64().unwrap_or(48_000) as u32;
                let depth = DEPTHS.iter().position(|d| p["bitDepth"] == d.0);
                let law = LAWS.iter().position(|d| p["panLaw"] == d.0);
                let target = TARGETS.iter().position(|d| p["loudnessTarget"] == d.0);
                q.depth = depth.unwrap_or(1);
                q.law = law.unwrap_or(1);
                q.target = target.unwrap_or(0);
                q.was = (q.rate, q.law);
            }
            What::DeadSpace => q.number = "0.5".into(),
            What::AdSlot => q.number = q.picked.map_or("30".into(), |s| format!("{s:.1}")),
            What::Normalize => {
                let kept = self.saved_value(NORMALIZED);
                let n = KIND_IDS.iter().position(|k| kept["kind"] == *k);
                q.kind = LEVELS[n.unwrap_or(0)].0;
                let target = kept["target"].as_f64();
                q.number = plain(target.unwrap_or(kind_info(q.kind).initial));
                q.sides = kept["perChannel"] == true;
            }
            What::Amplify => {
                q.number = format!("{:.1}", self.last_amplify);
                q.picked = self.doc_range().map(|_| 0.0);
            }
            What::Stretch => {
                let (a, b) = self.work_range()?;
                let rate = self.wave_doc.as_ref().map_or(1, |d| d.rate.max(1));
                let have = (b - a) as f64 / f64::from(rate);
                (q.picked, q.number) = (Some(have), plain(have));
            }
            What::Sync => {
                if self.tracks.len() < 2 {
                    self.chosen = Some("Sync Tracks needs two tracks with audio.".into());
                    return Some(None);
                }
                let second = self.selected_track.filter(|i| *i < self.tracks.len());
                let second = second.unwrap_or(1);
                q.pair = (usize::from(second == 0), second);
            }
        }
        Some(Some(Kind::Quick(Box::new(q))))
    }

    pub fn quick_box(&mut self) -> Option<&mut Quick> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Quick(q)) => Some(q),
            _ => None,
        }
    }

    pub(crate) fn quick_box_act(&mut self, what: &str, rest: &str) {
        let Some(q) = self.quick_box() else { return };
        if !matches!(what, "apply" | "measure") {
            return q.choose(what, rest);
        }
        let q = q.clone();
        if q.ready(self).is_err() && what == "apply" {
            return;
        }
        match (what, q.what) {
            ("measure", What::Normalize) => self.quick_levels(),
            ("measure", _) => self.quick_sync(q.pair),
            (_, What::Sync) => self.quick_move(&q),
            _ => {
                self.close_modal();
                self.quick_apply(&q);
            }
        }
    }

    fn quick_apply(&mut self, q: &Quick) {
        let value = number(&q.number).unwrap_or(0.0);
        match q.what {
            What::Silence => self.quick_silence(q),
            What::Tone | What::Noise => self.quick_make(q),
            What::Properties => {
                let next = json!({
                    "name": q.name.trim(), "sampleRate": q.rate, "bitDepth": DEPTHS[q.depth].0,
                    "panLaw": LAWS[q.law].0, "loudnessTarget": TARGETS[q.target].0,
                });
                self.run_ops_said("Session Properties", "Nothing changed", |_, doc| {
                    let op = crate::session_rules::properties_op(doc, &next);
                    Ok(op.into_iter().collect())
                });
            }
            What::DeadSpace => self.quick_dead_space(value),
            What::AdSlot => self.quick_ad_slot(value),
            What::Normalize => {
                if let Some(Ok(p)) = q.plan(self.file_is_stereo()) {
                    let n = LEVELS.iter().position(|k| k.0 == q.kind).unwrap_or(0);
                    self.save_value(
                        NORMALIZED,
                        json!({ "kind": KIND_IDS[n], "target": value, "perChannel": q.sides }),
                    );
                    self.quick_gain(q.kind, value, p);
                }
            }
            What::Amplify => {
                self.last_amplify = value;
                let label = format!(
                    "Amplify {}{value:.1} dB",
                    if value > 0.0 { "+" } else { "" }
                );
                self.amplify_range_as(crate::fx_line::kept(label), value);
            }
            What::Stretch => {
                self.stretch_to(seconds(&q.number).unwrap_or(0.0));
            }
            What::Sync => {}
        }
    }

    fn quick_kept(&mut self, q: &Quick) {
        let v = json!({
            "seconds": seconds(&q.number).unwrap_or(5.0),
            "frequency": number(&q.frequency), "levelDb": number(&q.level),
            "noise": if q.pink { "pink" } else { "white" },
            "channels": if q.stereo { 2 } else { 1 },
            "allTracks": q.every, "overwrite": q.over,
        });
        self.save_value(GENERATED, v);
    }

    fn quick_silence(&mut self, q: &Quick) {
        self.quick_kept(q);
        let secs = seconds(&q.number).unwrap_or(0.0);
        let every = q.every || self.picked_track().is_none();
        let (at, track) = (f64::from(self.playhead), self.selected_track);
        let picked = self.mt_selection.filter(|_| q.replacing());
        let (label, nothing) = match picked {
            Some(_) => (
                "Silence Time Selection",
                "There is no audio in the time selection.",
            ),
            None => ("Insert Silence", "Nothing to move."),
        };
        self.run_ops_said(label, nothing, |s, doc| {
            let rate = f64::from(s.sample_rate);
            let ids: Vec<String> = s
                .tracks
                .iter()
                .enumerate()
                .filter(|(i, _)| every || Some(*i) == track)
                .map(|(_, t)| t.id.to_string())
                .collect();
            let frame = |t: f64| (t * rate).round();
            use crate::clip_edit::{clear_range, insert_time};
            let op = match picked {
                Some((a, b)) => {
                    let (a, b) = (f64::from(a.min(b)), f64::from(a.max(b)));
                    clear_range(doc, &ids, frame(a), frame(b), &mut new_id)
                }
                None => insert_time(doc, &ids, frame(at), frame(secs), &mut new_id),
            };
            op.map(|op| op.into_iter().collect()).map_err(locked)
        });
    }

    fn quick_make(&mut self, q: &Quick) {
        use crate::generate::{samples, GenerateKind, GenerateRequest};
        self.quick_kept(q);
        let seconds = seconds(&q.number).unwrap_or(5.0);
        let frequency = number(&q.frequency).unwrap_or(1000.0);
        let (kind, name) = match (q.what, q.pink) {
            (What::Tone, _) => (GenerateKind::Tone, format!("Tone {frequency:.0} Hz")),
            (_, true) => (GenerateKind::Pink, "Pink noise".to_string()),
            _ => (GenerateKind::White, "White noise".to_string()),
        };
        let rate = self.rate_now();
        let made = samples(&GenerateRequest {
            kind,
            seconds,
            frequency,
            level_db: number(&q.level).unwrap_or(-18.0),
            sample_rate: rate,
            channels: 2,
        });
        let wave = crate::waveedit::wave_data(&name, &made, rate, if q.stereo { 2 } else { 1 });
        let audio = crate::audio::Audio::from(made);
        self.pending_src = Some(crate::audio::MediaSrc::Audio(audio.clone(), name));
        self.insert_audio(false, wave, Some((audio, rate)));
    }

    fn quick_dead_space(&mut self, secs: f64) {
        use crate::dead_space::{close_dead_space, Closed};
        let mut said = String::new();
        let done = self.run_ops("Close Dead Space", |s, doc| {
            let rate = f64::from(s.sample_rate);
            let full = s
                .tracks
                .iter()
                .filter(|t| !t.clips.is_empty() || !t.midi_clips.is_empty());
            let ids: Vec<String> = full.map(|t| t.id.to_string()).collect();
            if ids.is_empty() {
                return Err("There is no audio on the tracks yet.".into());
            }
            let (pause, least) = ((secs * rate).round(), (0.1 * rate).round());
            match close_dead_space(doc, &ids, pause, least).map_err(locked)? {
                None => {
                    Err("There is no dead space longer than the pause. Nothing changed.".into())
                }
                Some(Closed::Blocked) => Err(
                    "A track has MIDI clips, which cannot be moved this way yet. Nothing changed."
                        .into(),
                ),
                Some(Closed::Done {
                    op,
                    spaces,
                    removed,
                    ..
                }) => {
                    let n = spaces.len();
                    let many = if n == 1 { "" } else { "es" };
                    said = format!(
                        "Closed {n} stretch{many}, {:.1} s shorter in all.",
                        removed / rate
                    );
                    Ok(vec![op])
                }
            }
        });
        self.chosen = Some(done.err().unwrap_or(said));
    }

    fn quick_ad_slot(&mut self, secs: f64) {
        let (sel, head) = (self.mt_selection, f64::from(self.playhead));
        self.run_ops_said("Add Ad Slot", "Nothing to add", |s, _| {
            let rate = f64::from(s.sample_rate);
            let frame = |t: f64| (t * rate).round();
            let used: Vec<&str> = s.markers.iter().map(|m| m.name.as_str()).collect();
            let name = (s.markers.len() + 1..)
                .map(|n| format!("Ad {n}"))
                .find(|n| !used.contains(&n.as_str()))
                .unwrap_or_default();
            let (start, long) = match sel {
                Some((a, b)) => (f64::from(a.min(b)), f64::from((b - a).abs())),
                None => (head, secs),
            };
            Ok(vec![json!({ "op": "add_markers", "markers": [{
                "id": new_id(), "name": name, "kind": "ad_slot", "position": frame(start),
                "duration": frame(long), "description": "", "chapter": null,
                "contracted_duration": frame(secs), "color": null,
            }] })])
        });
    }

    /// Measures the selection, or the whole file, beside the window.
    fn quick_levels(&mut self) {
        let Some((a, b)) = self.work_range() else {
            return;
        };
        let Some(doc) = &self.wave_doc else { return };
        let (sources, rate) = (doc.clip_sources(), doc.rate);
        self.modal_work(move |_| {
            let l = crate::loudness::measure_sources(&sources, a, b, rate);
            Box::new(move |v: &mut View| {
                if let Some(q) = v.quick_box() {
                    q.levels = Some(l);
                }
            })
        });
    }

    fn quick_gain(&mut self, kind: NormalizeKind, target: f64, p: NormalizePlan) {
        let label = crate::fx_line::kept(normalize_label(kind, target, p.per_channel));
        if !p.per_channel || (p.gains[0] - p.gains[1]).abs() < 0.005 {
            self.amplify_range_as(label, p.gains[0]);
            return;
        }
        let Some(range) = self.work_range() else {
            return;
        };
        let by = p.gains.map(|g| 10f32.powf(g as f32 / 20.0));
        self.bake_work(label, range, false, None, move || {
            Ok(Box::new(move |piece: &[f32], _| {
                let mut out = piece.to_vec();
                for f in out.as_chunks_mut::<2>().0 {
                    (f[0], f[1]) = (f[0] * by[0], f[1] * by[1]);
                }
                out
            }))
        });
    }

    fn quick_sync(&mut self, (first, second): (usize, usize)) {
        let rate = self.rate_now();
        let own = f64::from(self.session_rate.max(1));
        let (fixed, moving) = (self.alone(first, rate), self.alone(second, rate));
        if let Some(q) = self.quick_box() {
            (q.found, q.message) = (None, String::new());
            if fixed.is_empty() || moving.is_empty() {
                q.message = "Both tracks need audio.".into();
                return;
            }
        }
        self.modal_work(move |_| {
            let found = crate::mics::hear_sync(&fixed, &moving, rate);
            Box::new(move |v: &mut View| {
                let Some(q) = v.quick_box() else { return };
                match found {
                    Ok(mut r) => {
                        r.offset *= own / f64::from(rate);
                        q.found = Some(r);
                    }
                    Err(e) => q.message = e,
                }
            })
        });
    }

    fn quick_move(&mut self, q: &Quick) {
        let Some(r) = q.found else { return };
        self.close_modal();
        let by = (r.offset / f64::from(self.session_rate.max(1))) as f32;
        let Some(t) = self.tracks.get(q.pair.1) else {
            return;
        };
        if t.clips.iter().any(|c| c.locked) {
            self.chosen = Some(locked(()));
            return;
        }
        if t.clips.iter().any(|c| c.start - by < 0.0) {
            self.chosen = Some("Moving that track would push a clip before the start of the session. Move everything later first, then sync.".into());
            return;
        }
        let mut tracks = self.tracks.clone();
        for c in &mut tracks[q.pair.1].clips {
            c.start -= by;
        }
        self.replace_tracks("Sync Tracks", tracks);
        let way = if by > 0.0 { "earlier" } else { "later" };
        self.chosen = Some(format!("Moved the track {:.3} s {way}.", by.abs()));
    }

    /// Raises or lowers the selection, or the whole file without one, as a step called `label`.
    fn amplify_range_as(&mut self, label: &'static str, db: f64) {
        if let Some((a, b)) = self.work_range() {
            self.edit_doc(label, |d| d.amplify(a, b, db));
        }
    }
}
