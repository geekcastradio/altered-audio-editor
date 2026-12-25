// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the main button of a dialog does. Each does what the web page does with the same answers,
//! by the app's own rules and session operations.

use crate::dialogs::{Op, Snapshot};
use crate::shell::View;
#[cfg(all(feature = "media", not(test)))]
use serde_json::{json, Value};

/// A dialog's answers in the order they are on it.
#[derive(Clone, Debug, Default)]
pub struct Answers {
    pub texts: Vec<String>,
    pub picks: Vec<usize>,
    pub ticks: Vec<bool>,
}

impl Answers {
    pub fn text(&self, n: usize) -> &str {
        self.texts.get(n).map_or("", |t| t.trim())
    }

    pub fn number(&self, n: usize) -> Option<f64> {
        self.text(n).replace(',', ".").parse().ok()
    }

    pub fn pick(&self, n: usize) -> usize {
        self.picks.get(n).copied().unwrap_or(0)
    }

    pub fn tick(&self, n: usize) -> bool {
        self.ticks.get(n).copied().unwrap_or(false)
    }

    /// A length typed as seconds, or as minutes and seconds with a colon.
    pub fn seconds(&self, n: usize) -> Option<f64> {
        let mut total = 0.0;
        for part in self.text(n).split(':') {
            total = total * 60.0 + part.trim().replace(',', ".").parse::<f64>().ok()?;
        }
        (total.is_finite() && total > 0.0).then_some(total)
    }
}

#[cfg(all(feature = "media", not(test)))]
const RATES: [u32; 6] = [22_050, 32_000, 44_100, 48_000, 88_200, 96_000];
#[cfg(all(feature = "media", not(test)))]
const DEPTHS: [u32; 3] = [16, 24, 32];
#[cfg(all(feature = "media", not(test)))]
const LAWS: [&str; 2] = ["constant_power", "balance"];
#[cfg(all(feature = "media", not(test)))]
const TARGETS: [&str; 6] = [
    "",
    "podcast-stereo",
    "podcast-mono",
    "spotify",
    "broadcast",
    "custom",
];

#[cfg(all(feature = "media", not(test)))]
fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl View {
    /// What is in the open dialog now.
    pub fn answers(&self, d: &Snapshot) -> Answers {
        let mut a = Answers::default();
        for (i, o) in d.ops.iter().enumerate() {
            let set = self.dialog_fields.get(&i).copied();
            match o {
                Op::Text {
                    input: true,
                    text,
                    empty,
                    ..
                } => a.texts.push(match self.dialog_texts.get(&i) {
                    Some(t) => t.clone(),
                    None if *empty => String::new(),
                    None => text.clone(),
                }),
                Op::Arrow { sel, .. } => a.picks.push(set.map_or(*sel, |v| v as usize)),
                Op::Check { on, .. } | Op::Radio { on, .. } => {
                    a.ticks.push(set.map_or(*on, |v| v > 0.5));
                }
                _ => {}
            }
        }
        a
    }

    fn say(&mut self, what: impl Into<String>) {
        self.chosen = Some(what.into());
    }

    /// Puts what is true now in a dialog that is about to be shown.
    pub(crate) fn fill_dialog(&mut self, key: &str) {
        if crate::settings_pages::page_of(key).is_some() {
            self.settings_draft = None;
            self.fill_settings(key);
            return;
        }
        let Some(d) = crate::dialogs::dialog_for(self.scene, key) else {
            return;
        };
        let boxes: Vec<usize> = d
            .ops
            .iter()
            .enumerate()
            .filter(|(_, o)| matches!(o, Op::Text { input: true, .. }))
            .map(|(i, _)| i)
            .collect();
        let picks: Vec<usize> = d
            .ops
            .iter()
            .enumerate()
            .filter(|(_, o)| matches!(o, Op::Arrow { .. }))
            .map(|(i, _)| i)
            .collect();
        match key {
            "Multitrack > Session Properties..." => self.fill_properties(d, &boxes, &picks),
            "Edit > Markers > Add Ad Slot..." => {
                if let (Some((a, b)), Some(i)) = (self.mt_selection, boxes.first()) {
                    self.dialog_texts
                        .insert(*i, format!("{:.1}", (b - a).abs()));
                }
            }
            "File > Save as Session Template..." => {
                if let Some(i) = boxes.first() {
                    self.dialog_texts.insert(*i, self.name.clone());
                }
            }
            "Clip > Stretch > Stretch Selection or File..."
            | "Effects > Pitch and Time > Stretch Selection or File..." => {
                let picked = self
                    .selection
                    .map(|(a, b)| (b - a).abs() as f32 / self.wave.rate.max(1) as f32);
                let (what, long) = match picked.filter(|s| *s > 0.0) {
                    Some(s) => ("the selection", s),
                    None => ("the whole file", self.end),
                };
                let now = format!("{long:.3}");
                for (i, o) in d.ops.iter().enumerate() {
                    if let Op::Text { text, .. } = o {
                        if text.starts_with("New length for the whole file, now ") {
                            self.dialog_texts.insert(
                                i,
                                format!("New length for {what}, now {now} s. Seconds, or"),
                            );
                        }
                    }
                }
                if let Some(i) = boxes.first() {
                    self.dialog_texts.insert(*i, now);
                }
            }
            _ => {}
        }
    }

    /// The main button of a dialog. False when this dialog is not one of these.
    pub(crate) fn dialog_act(&mut self, key: &str, label: &str, d: &Snapshot) -> bool {
        let a = self.answers(d);
        match (key, label) {
            ("Multitrack > Close Dead Space...", "OK") => self.act_dead_space(&a),
            (
                "Multitrack > Insert Silence at Playhead..." | "Effects > Generate > Silence...",
                "Insert",
            ) => self.act_silence(&a),
            ("Effects > Generate > Tone...", "Generate") => self.act_generate(&a, false),
            ("Effects > Generate > Noise...", "Generate") => self.act_generate(&a, true),
            ("Multitrack > Session Properties...", "OK") => self.act_properties(&a),
            ("Edit > Markers > Add Ad Slot...", "OK") => self.act_ad_slot(&a),
            ("Clip > Stretch > Stretch Selection or File...", "OK") => {
                self.close_dialog();
                match a.seconds(0) {
                    Some(s) => {
                        self.stretch_to(s);
                    }
                    None => self.say("Type a length like 30 or 1:15.5."),
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    fn fill_properties(&mut self, d: &Snapshot, boxes: &[usize], picks: &[usize]) {
        let Ok(s) = self.session_now() else { return };
        let Ok(doc) = serde_json::to_value(&s) else {
            return;
        };
        let p = crate::session_rules::current_properties(&doc);
        if let (Some(i), Some(n)) = (boxes.first(), p["name"].as_str()) {
            self.dialog_texts.insert(*i, n.to_string());
        }
        let place =
            |list: &[u32], v: &Value| list.iter().position(|r| Some(u64::from(*r)) == v.as_u64());
        let word = |list: &[&str], v: &Value| list.iter().position(|r| Some(*r) == v.as_str());
        let found = [
            place(&RATES, &p["sampleRate"]),
            place(&DEPTHS, &p["bitDepth"]),
            word(&LAWS, &p["panLaw"]),
            word(&TARGETS, &p["loudnessTarget"]),
        ];
        for (at, i) in found.iter().zip(picks) {
            if let Some(at) = at {
                self.dialog_fields.insert(*i, *at as f32);
            }
        }
        // The facts under the choices: the value stands right after its name.
        let clips: usize = self.tracks.iter().map(|t| t.clips.len()).sum();
        let frames = f64::from(self.end) * f64::from(s.sample_rate);
        let bytes = frames * 2.0 * f64::from(s.bit_depth) / 8.0;
        let size = if bytes >= 1024.0 * 1024.0 * 1024.0 {
            format!("{:.2} GB", bytes / 1024.0 / 1024.0 / 1024.0)
        } else {
            format!("{:.1} MB", bytes / 1024.0 / 1024.0)
        };
        let saved = match &self.session_source {
            Some((p, _)) if !self.unsaved_new => p.display().to_string(),
            _ => "Not saved yet".into(),
        };
        let facts = [
            ("Tracks", self.tracks.len().to_string()),
            ("Clips", clips.to_string()),
            ("Files used", s.media.len().to_string()),
            ("Length", crate::choices::readout(f64::from(self.end))),
            ("Stereo mixdown", size),
            ("Saved at", saved),
        ];
        for (name, value) in facts {
            let at = d
                .ops
                .iter()
                .position(|o| matches!(o, Op::Text { text, .. } if text == name));
            if let Some(i) = at {
                self.dialog_texts.insert(i + 1, value);
            }
        }
    }

    fn act_properties(&mut self, a: &Answers) {
        self.close_dialog();
        let next = json!({
            "name": a.text(0),
            "sampleRate": RATES[a.pick(0).min(5)],
            "bitDepth": DEPTHS[a.pick(1).min(2)],
            "panLaw": LAWS[a.pick(2).min(1)],
            "loudnessTarget": TARGETS[a.pick(3).min(5)],
        });
        self.run_ops_said("Session Properties", "Nothing changed", |_, doc| {
            Ok(crate::session_rules::properties_op(doc, &next)
                .into_iter()
                .collect())
        });
    }

    fn act_dead_space(&mut self, a: &Answers) {
        self.close_dialog();
        let Some(secs) = a.number(0).filter(|s| (0.0..=2.0).contains(s)) else {
            self.say("Enter a pause between 0 and 2 seconds.");
            return;
        };
        let mut said = None;
        let done = self.run_ops("Close Dead Space", |s, doc| {
            use crate::dead_space::Closed;
            let rate = f64::from(s.sample_rate);
            let ids: Vec<String> = s
                .tracks
                .iter()
                .filter(|t| !t.clips.is_empty() || !t.midi_clips.is_empty())
                .map(|t| t.id.to_string())
                .collect();
            if ids.is_empty() {
                return Err("There is no audio on the tracks yet.".into());
            }
            let pause = (secs * rate).round();
            let least = (0.1 * rate).round();
            match crate::dead_space::close_dead_space(doc, &ids, pause, least) {
                Err(_) => Err("A clip that would move is locked. Unlock it first.".into()),
                Ok(None) => {
                    Err("There is no dead space longer than the pause. Nothing changed.".into())
                }
                Ok(Some(Closed::Blocked)) => Err(
                    "A track has MIDI clips, which cannot be moved this way yet. Nothing changed."
                        .into(),
                ),
                Ok(Some(Closed::Done {
                    op,
                    spaces,
                    removed,
                    ..
                })) => {
                    let n = spaces.len();
                    said = Some(format!(
                        "Closed {n} stretch{}, {:.1} s shorter in all.",
                        if n == 1 { "" } else { "es" },
                        removed / rate
                    ));
                    Ok(vec![op])
                }
            }
        });
        match done {
            Ok(_) => self.chosen = said,
            Err(e) => self.chosen = Some(e),
        }
    }

    fn act_silence(&mut self, a: &Answers) {
        self.close_dialog();
        let Some(secs) = a.seconds(0) else {
            self.say("Type a length like 5 or 1:15.5.");
            return;
        };
        let every = a.tick(0);
        let (at, track) = (f64::from(self.playhead), self.selected_track);
        self.run_ops_said("Insert Silence", "Nothing to move.", |s, doc| {
            let rate = f64::from(s.sample_rate);
            let ids: Vec<String> = s
                .tracks
                .iter()
                .enumerate()
                .filter(|(i, _)| every || Some(*i) == track)
                .map(|(_, t)| t.id.to_string())
                .collect();
            if ids.is_empty() {
                return Err("Select a track first".into());
            }
            crate::clip_edit::insert_time(
                doc,
                &ids,
                (at * rate).round(),
                (secs * rate).round(),
                &mut new_id,
            )
            .map(|op| op.into_iter().collect())
            .map_err(|_| "A clip that would move is locked. Unlock it first.".to_string())
        });
    }

    fn act_generate(&mut self, a: &Answers, noise: bool) {
        use crate::generate::{samples, GenerateKind, GenerateRequest};
        self.close_dialog();
        // Tone: length, frequency, level, channels. Noise: length, type, level, channels.
        let level = a.number(if noise { 1 } else { 2 });
        let (Some(seconds), Some(level_db)) = (a.seconds(0), level) else {
            self.say("Type a length like 5 or 1:15.5, and a level like -18.");
            return;
        };
        if seconds > 3_600.0 {
            self.say("The length can be up to an hour.");
            return;
        }
        let frequency = if noise {
            1_000.0
        } else {
            a.number(1).unwrap_or(1_000.0).clamp(1.0, 20_000.0)
        };
        let pink = a.pick(0) == 0;
        let channels = if a.pick(usize::from(noise)) == 0 {
            1
        } else {
            2
        };
        let kind = match (noise, pink) {
            (false, _) => GenerateKind::Tone,
            (true, true) => GenerateKind::Pink,
            (true, false) => GenerateKind::White,
        };
        let rate = self.rate_now();
        let made = samples(&GenerateRequest {
            kind,
            seconds,
            frequency,
            level_db,
            sample_rate: rate,
            channels: 2,
        });
        let name = match kind {
            GenerateKind::Pink => "Pink noise".to_string(),
            GenerateKind::White => "White noise".to_string(),
            _ => format!("Tone {frequency:.0} Hz"),
        };
        let wave = crate::waveedit::wave_data(&name, &made, rate, channels);
        let audio = crate::audio::Audio::from(made);
        self.pending_src = Some(crate::audio::MediaSrc::Audio(audio.clone(), name));
        self.insert_audio(false, wave, Some((audio, rate)));
    }

    fn act_ad_slot(&mut self, a: &Answers) {
        self.close_dialog();
        let Some(secs) = a.number(0).filter(|s| *s > 0.0 && *s <= 3_600.0) else {
            self.say("Enter a length in seconds, for example 30 or 60.");
            return;
        };
        let (sel, head) = (self.mt_selection, f64::from(self.playhead));
        self.run_ops_said("Add Ad Slot", "Nothing to add", |s, _| {
            let rate = f64::from(s.sample_rate);
            let contracted = (secs * rate).round();
            let used: Vec<&str> = s.markers.iter().map(|m| m.name.as_str()).collect();
            let name = (s.markers.len() + 1..)
                .map(|n| format!("Ad {n}"))
                .find(|n| !used.contains(&n.as_str()))
                .unwrap_or_default();
            let (start, long) = match sel {
                Some((a, b)) => (
                    (f64::from(a.min(b)) * rate).round(),
                    (f64::from((b - a).abs()) * rate).round(),
                ),
                None => ((head * rate).round(), contracted),
            };
            Ok(vec![json!({ "op": "add_markers", "markers": [{
                "id": new_id(), "name": name, "kind": "ad_slot", "position": start,
                "duration": long, "description": "", "chapter": null,
                "contracted_duration": contracted, "color": null,
            }] })])
        });
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    fn fill_properties(&mut self, _: &Snapshot, _: &[usize], _: &[usize]) {}
    fn act_properties(&mut self, _: &Answers) {
        self.close_dialog();
    }
    fn act_dead_space(&mut self, _: &Answers) {
        self.close_dialog();
    }
    fn act_silence(&mut self, _: &Answers) {
        self.close_dialog();
    }
    fn act_generate(&mut self, _: &Answers, _: bool) {
        self.close_dialog();
    }
    fn act_ad_slot(&mut self, _: &Answers) {
        self.close_dialog();
    }
}
