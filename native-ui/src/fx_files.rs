// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the windows of some effects show besides their settings: the impulse response of the
//! Convolution Reverb, the capture and cabinet of the Amp Model, and the meters inside the Opto
//! Leveler, the Tube Preamp and the Vox Strip. Files are read away from the window's thread.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;

use crate::dsp::effects::amp;
use crate::dsp::effects::reverb::{describe, ReverbIr};
use crate::live_pages::Want;
use crate::shell::View;

/// A file an effect takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Impulse,
    Capture,
    Cabinet,
}

impl Kind {
    fn of(name: &str) -> Option<Self> {
        match name {
            "impulse" => Some(Self::Impulse),
            "capture" => Some(Self::Capture),
            "cabinet" => Some(Self::Cabinet),
            _ => None,
        }
    }
    /// The title of the system's window that asks for it, and the files it may be.
    pub fn asks(self) -> (&'static str, &'static str, &'static [&'static str]) {
        match self {
            Self::Impulse => (
                "Load Impulse Response",
                "Impulse responses (audio files)",
                &[
                    "wav", "aif", "aiff", "flac", "mp3", "ogg", "opus", "m4a", "aac",
                ],
            ),
            Self::Capture => ("Load Amp Capture", "Amp captures", &["nam"]),
            Self::Cabinet => (
                "Load Cabinet",
                "Impulse responses",
                &["wav", "aif", "aiff", "flac"],
            ),
        }
    }
}

/// What an Amp Model holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Amp {
    pub model: Option<Capture>,
    /// The cabinet's name, its length in ms and its rate.
    pub cabinet: Option<(String, u32, f64)>,
    /// Why what is loaded will not play, if it will not.
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Capture {
    pub name: String,
    pub kind: String,
    pub rate: Option<f64>,
    pub gear: String,
}

/// Reads what the data of an Amp Model's slot says.
pub fn amp_of(data: Option<&str>) -> Amp {
    let mut out = Amp::default();
    let Some(data) = data else { return out };
    let Ok(d) = serde_json::from_str::<Value>(data) else {
        out.problem = Some("The amp's saved data could not be read.".into());
        return out;
    };
    let m = &d["model"];
    if m.is_object() {
        let text = |k: &str| m["metadata"][k].as_str().unwrap_or_default().to_string();
        let made = m["architecture"].as_str().unwrap_or("Unknown");
        // A container holds one capture at several sizes; the full one plays.
        let kind = match made {
            "SlimmableContainer" | "Container" => "WaveNet (sized)",
            other => other,
        };
        let named = d["model_name"].as_str().unwrap_or("Capture").to_string();
        let gear = [text("gear_make"), text("gear_model")];
        let gear: Vec<_> = gear.into_iter().filter(|t| !t.is_empty()).collect();
        out.model = Some(Capture {
            name: Some(text("name"))
                .filter(|t| !t.is_empty())
                .unwrap_or(named),
            kind: kind.into(),
            rate: m["sample_rate"].as_f64(),
            gear: gear.join(" "),
        });
        if !["WaveNet", "LSTM", "SlimmableContainer", "Container"].contains(&made) {
            out.problem = Some(format!("{kind} captures are not supported yet, so sound passes through without the amp. WaveNet and LSTM captures play."));
        }
    }
    let rate = d["ir"]["rate"].as_f64().unwrap_or(0.0);
    if rate > 0.0 {
        let long = d["ir"]["samples"].as_array().map_or(0, Vec::len);
        let name = d["ir"]["name"].as_str().filter(|n| !n.is_empty());
        out.cabinet = Some((
            name.unwrap_or("Cabinet").into(),
            (long as f64 / rate * 1000.0).round() as u32,
            rate,
        ));
    }
    out
}

/// "44.1": a rate in kHz.
pub fn khz(rate: f64) -> String {
    format!("{}", (rate / 1000.0 * 1000.0).round() / 1000.0)
}

impl Default for Extra {
    fn default() -> Self {
        Self {
            ir: None,
            named: None,
            missing: None,
            amp: Amp::default(),
            failed: None,
            busy: false,
            // Nothing is heard yet.
            meter: [0.0, -120.0, 0.0],
            needle: 0.0,
            tempo: None,
            rate: 48_000,
            of: None,
            coming: None,
            loading: None,
            turned: None,
        }
    }
}

type Loaded = Result<(Kind, String, Option<ReverbIr>), String>;

pub struct Extra {
    pub ir: Option<ReverbIr>,
    /// The name of the response the slot names, whether or not it was found.
    pub named: Option<String>,
    pub missing: Option<String>,
    pub amp: Amp,
    /// Why the last file did not load.
    pub failed: Option<String>,
    pub busy: bool,
    /// Gain reduction in dB, the level that comes out in dBFS, and de-essing in dB.
    pub meter: [f32; 3],
    /// Where the needle is, in dB from its 0 mark.
    pub needle: f32,
    pub tempo: Option<f64>,
    pub rate: u32,
    /// The slot's data as it was last looked at.
    of: Option<Option<Arc<str>>>,
    coming: Option<Receiver<Result<ReverbIr, String>>>,
    loading: Option<Receiver<Loaded>>,
    turned: Option<Instant>,
}

fn load(kind: Kind, path: &Path, data: Option<&str>) -> Loaded {
    match kind {
        Kind::Impulse => {
            let ir = describe(path).map_err(|e| format!("That file did not load: {e}"))?;
            Ok((kind, ir.data.clone(), Some(ir)))
        }
        Kind::Capture => amp::load_model(path, data)
            .map(|d| (kind, d, None))
            .map_err(|e| format!("That capture did not load: {e}")),
        Kind::Cabinet => amp::load_ir(path, data)
            .map(|d| (kind, d, None))
            .map_err(|e| format!("That cabinet did not load: {e}")),
    }
}

impl View {
    /// "Load..." was pressed: the system's window asks for the file.
    pub(crate) fn fx_ask(&mut self, kind: &str) {
        let busy = self.fx.as_ref().is_none_or(|f| f.extra.busy);
        if let (Some(kind), false) = (Kind::of(kind), busy) {
            self.pages.want = Some(Want::ForEffect(kind));
        }
    }

    /// Reads the file picked for the window's effect.
    pub fn fx_load(&mut self, kind: Kind, path: &Path) {
        let Some((_, slot, _)) = self.fx_here() else {
            return;
        };
        let Some(f) = &mut self.fx else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        let path = path.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(load(kind, &path, slot.data.as_deref()));
        });
        f.extra.busy = true;
        f.extra.failed = None;
        f.extra.loading = Some(rx);
    }

    /// Takes a loaded file out of the effect.
    pub(crate) fn fx_clear(&mut self, kind: &str) {
        let Some((at, slot, _)) = self.fx_here() else {
            return;
        };
        let mut d: Value = slot
            .data
            .as_deref()
            .and_then(|d| serde_json::from_str(d).ok())
            .unwrap_or_default();
        let (gone, label): (&[&str], _) = match Kind::of(kind) {
            Some(Kind::Impulse) => (&["path", "name"], "Clear Impulse Response"),
            Some(Kind::Capture) => (&["model", "model_name"], "Clear Amp Capture"),
            Some(Kind::Cabinet) => (&["ir"], "Clear Cabinet"),
            None => return,
        };
        let left = d.as_object_mut().is_some_and(|m| {
            for k in gone {
                m.remove(*k);
            }
            !m.is_empty()
        });
        let data = left.then(|| d.to_string().into());
        self.fx_slot(at, label, |s| s.data = data);
    }

    /// Keeps what these windows show up to date. True while something is on its way.
    pub(crate) fn fx_extra_tick(&mut self) -> bool {
        let tempo = self.master.tempo.as_ref().map(|t| t.bpm);
        let rate = self.output_rate().unwrap_or(48_000);
        let Some((at, slot, _)) = self.fx_here() else {
            return false;
        };
        let playing = self.playing;
        let Some(f) = &mut self.fx else { return false };
        let x = &mut f.extra;
        (x.tempo, x.rate) = (tempo, rate);
        let mut waits = false;
        let mut done = None;
        if let Some(rx) = &x.loading {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => waits = true,
                got => {
                    (x.loading, x.busy) = (None, false);
                    match got {
                        Ok(Ok(v)) => done = Some(v),
                        Ok(Err(e)) => x.failed = Some(e),
                        Err(_) => x.failed = Some("That file did not load.".into()),
                    }
                }
            }
        }
        if let Some((kind, data, ir)) = done {
            let data: Arc<str> = data.into();
            let label = match (kind, &ir) {
                (_, Some(ir)) => format!("Load Impulse Response: {}", ir.name),
                (Kind::Cabinet, _) => "Load Cabinet".into(),
                _ => "Load Amp Capture".into(),
            };
            if let Some(ir) = ir {
                x.named = Some(ir.name.clone());
                (x.ir, x.missing, x.of) = (Some(ir), None, Some(Some(data.clone())));
            }
            self.fx_slot(at, &label, |s| s.data = Some(data));
            return true;
        }
        if x.of.as_ref() != Some(&slot.data) {
            x.of = Some(slot.data.clone());
            match slot.effect.as_str() {
                amp::AMP => x.amp = amp_of(slot.data.as_deref()),
                crate::dsp::effects::reverb::ID => {
                    let d: Value = slot
                        .data
                        .as_deref()
                        .and_then(|d| serde_json::from_str(d).ok())
                        .unwrap_or_default();
                    x.named = d["name"].as_str().map(str::to_string);
                    (x.ir, x.missing, x.coming) = (None, None, None);
                    if let Some(path) = d["path"].as_str().map(PathBuf::from) {
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let _ = tx.send(describe(&path));
                        });
                        x.coming = Some(rx);
                    }
                }
                _ => {}
            }
        }
        if let Some(rx) = &x.coming {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => waits = true,
                Ok(Ok(ir)) => (x.ir, x.coming) = (Some(ir), None),
                Ok(Err(e)) => {
                    let name = x.named.as_deref().unwrap_or("The response");
                    x.missing = Some(format!("{name} could not be read ({e}). Only the dry sound plays until it is loaded again."));
                    x.coming = None;
                }
                Err(_) => x.coming = None,
            }
        }
        let metered = matches!(
            slot.effect.as_str(),
            "altaudio.opto_leveler" | "altaudio.tube_preamp" | "altaudio.vox_strip"
        );
        if !metered {
            return waits;
        }
        if let Some(m) = crate::dsp::meters::read(slot.id.0) {
            x.meter = m;
        }
        // About 300 ms to settle, like a needle with some weight.
        let now = Instant::now();
        let out = slot.effect == "altaudio.tube_preamp"
            || slot.params.get("meter").is_some_and(|m| *m >= 0.5);
        let to = if out { x.meter[1] + 18.0 } else { -x.meter[0] };
        let to = to.clamp(-20.0, 3.0);
        match x.turned.replace(now) {
            Some(t) => {
                let dt = (now - t).as_secs_f32().min(0.1);
                x.needle += (to - x.needle) * (1.0 - (-dt / 0.12).exp());
            }
            None => x.needle = to,
        }
        waits || playing || (to - x.needle).abs() > 0.02
    }
}
