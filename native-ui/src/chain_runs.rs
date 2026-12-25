// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack > Run Process Chain: a saved list of steps, run one after another on a copy of the
//! session and taken in as one undo step. A step that fails stops the chain and nothing changes,
//! unless the file marks it to be skipped. The steps are the app's own (`chain_actions.rs`).

use std::path::Path;
use std::sync::atomic::AtomicBool;

use serde_json::{Map, Value};

use crate::chain_actions::{
    loudness_target_op, mic_options, quick_pass_clips, quick_pass_op, quick_pass_settings,
    voice_chain_preset_op, Step,
};
use crate::chain_file::{load, ChainLoaded, OnError};
use crate::chain_run_notes::{chain_summary, preflight, Problem, Report, Status};
use crate::export::mixdown::{render_mix, session_end, MixdownRequest};
use crate::quickpass_scan::{window_db, window_peak, ClipLevels};
use crate::session::model::{new_id, MediaRef, Session};
use crate::shell::{Scene, View};

const ACTIONS: [(&str, &str); 5] = [
    ("multitrack.close-dead-space", "Close Dead Space"),
    ("multitrack.auto-mic-mix", "Auto Mic Mix"),
    ("multitrack.voice-chain-preset", "Voice Chain Preset"),
    ("multitrack.quickpass", "QuickPass"),
    ("multitrack.loudness-target", "Loudness Target"),
];
/// The window the QuickPass panel measures in.
const WINDOW_MS: u64 = 10;

/// A chain at work: the session as the steps so far left it.
struct Run {
    s: Session,
    /// The session's media with a file behind each, to listen to.
    files: Vec<MediaRef>,
    presets: Vec<Value>,
}

fn text<'a>(p: &'a Map<String, Value>, key: &str, other: &'a str) -> &'a str {
    p.get(key).and_then(Value::as_str).unwrap_or(other)
}

impl Run {
    /// The session with audio that can be read.
    fn heard(&self) -> Session {
        let mut s = self.s.clone();
        for (m, f) in s.media.iter_mut().zip(&self.files) {
            *m = MediaRef {
                id: m.id,
                ..f.clone()
            };
        }
        s
    }

    fn step(&self, action: &str, p: &Map<String, Value>) -> Result<Step, String> {
        let doc = serde_json::to_value(&self.s).map_err(|e| e.to_string())?;
        let mut id = || new_id().to_string();
        let locked = |_| "A clip that would move is locked. Unlock it first.".to_string();
        match action {
            "multitrack.close-dead-space" => self.dead_space(&doc, p),
            "multitrack.auto-mic-mix" => {
                let tracks = crate::stretch_mix::mic_tracks(&doc);
                let ids: Vec<_> = tracks
                    .iter()
                    .filter_map(|t| serde_json::from_value(t["id"].clone()).ok())
                    .collect();
                if ids.len() < 2 {
                    let why = "needs two or more tracks with audio, one per mic.";
                    return Ok((None, why.into()));
                }
                let options = serde_json::from_value(mic_options(&p.clone().into()))
                    .map_err(|e| e.to_string())?;
                let found = crate::mic_tools::analyze(&self.heard(), &ids, options, |_| {})?;
                let found = serde_json::to_value(found).map_err(|e| e.to_string())?;
                let op = crate::stretch_mix::mix_ops(&doc, &found, &mut id);
                let said = match op {
                    Some(_) => crate::stretch_mix::describe_mix(&found),
                    None => "nothing to write.".into(),
                };
                Ok((op, said))
            }
            "multitrack.voice-chain-preset" => {
                let known = crate::dsp::effects::full_catalog()
                    .into_iter()
                    .map(|e| e.id.to_string())
                    .collect();
                voice_chain_preset_op(
                    &doc,
                    text(p, "preset", "Podcast Voice"),
                    text(p, "tracks", "all"),
                    &self.presets,
                    &known,
                    &mut id,
                )
            }
            "multitrack.quickpass" => {
                let preset = text(p, "preset", "Clean Up Podcast Interview");
                let settings = quick_pass_settings(preset, text(p, "ripple", "none"))?;
                let (ids, _) = quick_pass_clips(&doc);
                if ids.is_empty() {
                    return Ok((None, "no clips to scan.".into()));
                }
                let heard = self.heard();
                let levels = ids
                    .iter()
                    .filter_map(|id| levels(&heard, id).transpose())
                    .collect::<Result<Vec<_>, _>>()?;
                quick_pass_op(&doc, &levels, &settings, &mut id).map_err(locked)
            }
            "multitrack.loudness-target" => {
                let none = AtomicBool::new(false);
                let all = Default::default();
                let r = crate::export::loudness::measure(&self.heard(), &all, &none, |_, _| {})
                    .map_err(|e| e.to_string())?;
                Ok(loudness_target_op(
                    crate::loudness_check::Report {
                        integrated: r.integrated,
                        integrated_mono: r.integrated_mono,
                        true_peak: r.true_peak,
                    },
                    self.s.master.volume_db,
                    text(p, "target", "podcast-stereo"),
                    p.get("tolerance_db").and_then(Value::as_f64).unwrap_or(0.5),
                    crate::loudness_check::DEFAULT_REGION,
                    (-18.0, -1.0),
                ))
            }
            other => Err(format!("The app cannot run \"{other}\" yet.")),
        }
    }

    fn dead_space(&self, doc: &Value, p: &Map<String, Value>) -> Result<Step, String> {
        use crate::dead_space::{close_dead_space, Closed};
        let ids: Vec<String> = self
            .s
            .tracks
            .iter()
            .filter(|t| !t.clips.is_empty() || !t.midi_clips.is_empty())
            .map(|t| t.id.to_string())
            .collect();
        if ids.is_empty() {
            return Ok((None, "no audio on the tracks.".into()));
        }
        let rate = f64::from(self.s.sample_rate);
        let pause = p.get("pause_seconds").and_then(Value::as_f64);
        let pause = (pause.unwrap_or(0.5) * rate).round();
        match close_dead_space(doc, &ids, pause, (0.1 * rate).round()) {
            Err(_) => Err("A clip that would move is locked. Unlock it first.".into()),
            Ok(None) => Ok((None, "no dead space longer than the pause.".into())),
            Ok(Some(Closed::Blocked)) => {
                Err("A track has MIDI clips, which cannot be moved this way yet.".into())
            }
            Ok(Some(Closed::Done {
                op,
                spaces,
                removed,
                ..
            })) => {
                let n = spaces.len();
                let many = if n == 1 { "" } else { "es" };
                let said = format!("closed {n} stretch{many}, {:.1} s shorter.", removed / rate);
                Ok((Some(op), said))
            }
        }
    }
}

/// How loud a clip is as it plays, window by window. None when it plays nothing.
fn levels(s: &Session, id: &str) -> Result<Option<ClipLevels>, String> {
    let mut alone = s.clone();
    for t in &mut alone.tracks {
        t.clips.retain(|c| c.id.to_string() == id);
    }
    let start = alone
        .tracks
        .iter()
        .find_map(|t| Some(t.clips.first()?.start));
    let end = session_end(&alone);
    let Some(start) = start.filter(|s| end > *s) else {
        return Ok(None);
    };
    let req = MixdownRequest {
        range: Some((start, end)),
        clip_only: true,
        ..Default::default()
    };
    let mut audio = Vec::with_capacity(((end - start) * 2) as usize);
    let none = AtomicBool::new(false);
    render_mix(
        &alone,
        &req,
        &none,
        |_, _| {},
        |b| {
            audio.extend_from_slice(b);
            Ok(())
        },
    )
    .map_err(|e| e.to_string())?;
    let window = (u64::from(s.sample_rate) * WINDOW_MS / 1000).max(1);
    let wide = |v: Vec<f32>| v.into_iter().map(f64::from).collect();
    Ok(Some(ClipLevels {
        clip_id: id.to_string(),
        start: start as f64,
        window: window as f64,
        db: wide(window_db(&audio, window as usize)),
        peak: wide(window_peak(&audio, window as usize)),
    }))
}

/// Runs every step. The session as they left it, whether anything changed, and what to say.
fn run(loaded: &ChainLoaded, mut r: Run) -> Result<(Session, bool, String), String> {
    let mut reports = Vec::new();
    let mut changed = false;
    for (i, step) in loaded.chain.steps.iter().enumerate() {
        let title = ACTIONS
            .iter()
            .find(|a| a.0 == step.action)
            .map_or(step.action.as_str(), |a| a.1);
        let none = Map::new();
        let done = r
            .step(&step.action, loaded.resolved.get(i).unwrap_or(&none))
            .and_then(|(op, said)| match op {
                Some(op) => View::apply_op(&mut r.s, op).map(|()| (Status::Done, said)),
                None => Ok((Status::Nothing, said)),
            });
        let (status, message) = match done {
            Ok(d) => d,
            Err(e) if matches!(step.on_error, OnError::Skip) => (Status::Skipped, e),
            Err(e) => {
                return Err(format!(
                    "Step {} ({title}) stopped the chain: {e} Nothing was changed.",
                    i + 1
                ));
            }
        };
        changed |= matches!(status, Status::Done);
        reports.push(Report {
            title: title.into(),
            status,
            message,
        });
    }
    Ok((r.s, changed, chain_summary(&loaded.chain.name, &reports)))
}

impl View {
    pub(crate) fn chain_command(&mut self, path: &str) -> bool {
        if path != "Multitrack > Run Process Chain..." {
            return false;
        }
        if self.scene != Scene::Multitrack || self.tracks.iter().all(|t| t.clips.is_empty()) {
            self.chosen = Some("Needs clips on the tracks.".into());
        } else {
            self.want_chain = true;
        }
        true
    }

    /// Runs the chain in the file at `path`.
    pub fn run_chain(&mut self, path: &Path) {
        if let Err(e) = self.start_chain(path) {
            self.went_wrong(&e);
        }
    }

    fn start_chain(&mut self, path: &Path) -> Result<(), String> {
        let loaded = load(path)?;
        let problems: Vec<Problem> = loaded
            .problems
            .iter()
            .map(|p| Problem {
                step: p.step,
                message: p.message.clone(),
            })
            .collect();
        let steps: Vec<String> = loaded
            .chain
            .steps
            .iter()
            .map(|s| s.action.clone())
            .collect();
        let known = ACTIONS.map(|a| a.0.to_string());
        if let Some(why) = preflight(&problems, &steps, &known) {
            return Err(why);
        }
        self.capture_plugins();
        let s = self.session_now()?;
        let ids = self.media_numbers(&s);
        let files = self.session_on_disk(s.sample_rate)?.media;
        let presets = match self.saved_value(crate::presets::USER_KEY) {
            Value::Array(a) => a,
            _ => Vec::new(),
        };
        let run_on = Run { s, files, presets };
        // Nothing may change under it: the edit is made on the session as it was.
        let was = (self.tracks.clone(), self.master.clone());
        self.work("Running the chain\u{2026}", move || {
            let (s, changed, said) = run(&loaded, run_on)?;
            Ok(Box::new(move |v: &mut View| {
                if !changed {
                    v.chosen = Some(said);
                } else if (&v.tracks, &v.master) != (&was.0, &was.1) {
                    v.went_wrong("The session changed while the chain ran. Nothing was changed.");
                } else if let Err(e) = v.take_session("Run Process Chain", s, ids) {
                    v.went_wrong(&e);
                } else {
                    v.chosen = Some(said);
                }
            }))
        });
        Ok(())
    }
}
