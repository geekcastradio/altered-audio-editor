// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Settings > Audio Devices and Settings > Channel Routing: the devices of this computer, the
//! driver, what an ASIO driver says about itself, and which outputs the mix and the speakers play
//! on. Devices are asked off the window's thread, one question after the other.

use egui::Rect;
use serde_json::{json, Value};

use crate::form::{Face, Form};
use crate::live_pages::{buttons, note, ID};
use crate::shell::View;
use crate::theme::*;

const SPEAKERS: [&str; 16] = [
    "L", "R", "C", "LFE", "Ls", "Rs", "Lrs", "Rrs", "Lss", "Rss", "Ltm", "Rtm", "Ltf", "Rtf",
    "Ltr", "Rtr",
];
const BUFFERS: [i64; 7] = [0, 64, 128, 256, 512, 1024, 2048];
/// How often a driver that opened nothing is asked again by itself.
const TRIES: u8 = 2;

/// What there is to play and record with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// The driver these belong to.
    pub asio: bool,
    pub outputs: Vec<String>,
    pub default_output: Option<String>,
    /// Each input with how many channels it has.
    pub inputs: Vec<(String, u16)>,
    /// Whether this build can use ASIO, and the drivers installed.
    pub asio_built: bool,
    pub drivers: Vec<String>,
}

/// What an ASIO driver says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub driver: String,
    pub name: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub rates: Vec<u32>,
    pub rate: Option<u32>,
    /// Smallest, largest and preferred.
    pub buffer: Option<(i32, i32, i32)>,
    pub latency: Option<(i32, i32)>,
}

/// How the window asks for them. The pictures and tests have their own answers.
#[derive(Clone, Copy)]
pub struct Ask {
    pub found: fn(bool) -> Found,
    pub details: fn(&str) -> Result<Details, String>,
    pub set_rate: fn(&str, u32) -> Result<u32, String>,
    pub panel: fn(&str) -> Result<(), String>,
    /// How many outputs the playback device has.
    pub channels: fn() -> u16,
}

#[derive(Clone, Debug, Default)]
pub struct AudioPage {
    found: Option<Found>,
    /// The lists last seen for the system driver and for ASIO.
    kept: [Option<Found>; 2],
    stale: bool,
    tries: u8,
    channels: Option<u16>,
    pick: String,
    details: Option<Details>,
    busy: bool,
    note: String,
}

fn system_driver() -> &'static str {
    if cfg!(windows) {
        "WASAPI"
    } else if cfg!(target_os = "macos") {
        "Core Audio"
    } else {
        "ALSA"
    }
}

/// 48000 becomes "48,000".
fn grouped(n: u32) -> String {
    match n / 1000 {
        0 => n.to_string(),
        k => format!("{k},{:03}", n % 1000),
    }
}

fn ms(frames: f64, rate: f64) -> f64 {
    (frames / rate * 10_000.0).round() / 10.0
}

fn buffer_says(n: i64) -> String {
    match n {
        0 => "Driver default".into(),
        n => format!("{n} frames ({} ms at 48 kHz)", ms(n as f64, 48_000.0)),
    }
}

impl View {
    fn asio_chosen(&self) -> bool {
        self.page_setting("driver") == "asio"
    }

    fn own_output(&self) -> Option<String> {
        self.page_setting("output").as_str().map(String::from)
    }

    /// Asks for the devices of the driver the page has now.
    pub(crate) fn read_audio(&mut self, again: bool) {
        let Some(ask) = self.ask_audio else { return };
        if again {
            self.pages.audio.tries = 0;
        }
        let asio = self.asio_chosen();
        self.pages.audio.found = None;
        self.page_job(move || {
            let mut found = (ask.found)(asio);
            found.asio = asio;
            Box::new(move |v| v.audio_was_read(found))
        });
    }

    fn audio_was_read(&mut self, mut found: Found) {
        // The driver was changed while this one was asked.
        if found.asio != self.asio_chosen() {
            return;
        }
        let silent = found.outputs.is_empty() || found.inputs.is_empty();
        let ask_again = found.asio && !found.drivers.is_empty() && silent;
        let a = &mut self.pages.audio;
        a.stale = false;
        // A driver that is busy lists nothing: what it had before is shown.
        let kept = &mut a.kept[usize::from(found.asio)];
        if let Some(old) = kept.as_ref() {
            if found.outputs.is_empty() && !old.outputs.is_empty() {
                found.outputs.clone_from(&old.outputs);
                a.stale = true;
            }
            if found.inputs.is_empty() && !old.inputs.is_empty() {
                found.inputs.clone_from(&old.inputs);
                a.stale = true;
            }
        }
        *kept = Some(found.clone());
        a.found = Some(found);
        if ask_again && a.tries < TRIES {
            a.tries += 1;
            self.page_job(|| {
                std::thread::sleep(std::time::Duration::from_secs(2));
                Box::new(|v| {
                    if v.dialog.as_deref() == Some("Edit > Settings > Audio Devices") {
                        v.read_audio(false);
                    }
                })
            });
        }
    }

    pub(crate) fn read_routing(&mut self) {
        let Some(ask) = self.ask_audio else { return };
        self.page_job(move || {
            let n = (ask.channels)();
            Box::new(move |v| v.pages.audio.channels = Some(n))
        });
    }

    fn asio_name(&self) -> Option<String> {
        let a = &self.pages.audio;
        let all = &a.found.as_ref()?.drivers;
        let there = |n: &String| all.contains(n);
        Some(a.pick.clone())
            .filter(there)
            .or_else(|| self.own_output().filter(there))
            .or_else(|| all.first().cloned())
    }

    /// The driver's own name for an input channel, once it was read; else its number.
    fn channel_says(&self, device: &str, c: u16) -> String {
        let d = self.pages.audio.details.as_ref();
        let own = d
            .filter(|d| d.driver == device)
            .and_then(|d| d.inputs.get(usize::from(c) - 1))
            .filter(|n| !n.is_empty());
        own.cloned().unwrap_or_else(|| format!("channel {c}"))
    }

    /// The lines of the input list: a device's name over its channels and pairs.
    fn device_rows(&self) -> Vec<(String, Option<String>)> {
        let mut rows = vec![("System default input".to_string(), Some(String::new()))];
        let found = self.pages.audio.found.as_ref();
        for (name, n) in found.iter().flat_map(|f| &f.inputs) {
            rows.push((name.clone(), None));
            rows.extend((1..=*n).map(|c| {
                let says = format!("   Mono, {}", self.channel_says(name, c));
                (says, Some(format!("Mono: {name} {c}")))
            }));
            rows.extend((1..*n).step_by(2).map(|c| {
                let to = c + 1;
                let says = format!("   Stereo, channels {c}-{to}");
                (says, Some(format!("Stereo: {name} {c}-{to}")))
            }));
        }
        let own = self.page_setting("waveInput");
        if let (Some(own), Some(f)) = (own.as_str(), found) {
            if !f.inputs.iter().any(|d| own.contains(&d.0)) {
                rows.push((format!("{own} (not connected)"), Some(own.into())));
            }
        }
        rows
    }

    fn output_rows(&self) -> Vec<(String, String)> {
        let found = self.pages.audio.found.as_ref();
        let usual = found.and_then(|f| f.default_output.as_ref());
        let usual = usual.map_or(String::new(), |n| format!(" ({n})"));
        let mut rows = vec![(format!("System default{usual}"), String::new())];
        rows.extend(
            found
                .iter()
                .flat_map(|f| &f.outputs)
                .map(|o| (o.clone(), o.clone())),
        );
        if let (Some(own), Some(f)) = (self.own_output(), found) {
            if !f.outputs.contains(&own) {
                rows.push((format!("{own} (not connected)"), own));
            }
        }
        rows
    }

    pub(crate) fn audio_page(&self, f: &mut Form) {
        let a = &self.pages.audio;
        f.gap(6.0);
        let row = |f: &mut Form, label: &str, shown: &str, on: bool, act: &str| {
            let wide = crate::form::measure(label, FONT_SIZE, false) + 8.0;
            let long = match act {
                "list:buffer" => 195.0,
                _ => f.width() - wide,
            };
            let b = f.at(0.0, wide, 22.0);
            let ink = if on { TEXT } else { TEXT_FAINT };
            f.text(b, label, FONT_SIZE, ink, Face::Plain);
            let b = f.at(wide, long, 22.0);
            f.pick(b, shown, on, act);
            f.gap(26.0);
        };
        let own = self.own_output().unwrap_or_default();
        let outs = self.output_rows();
        let shown = outs.iter().find(|r| r.1 == own).map_or(&own, |r| &r.0);
        row(f, "Play through", shown, true, "list:out");
        note(f, "Used for playback, file previews and input monitoring from the next time they start. If it is unplugged, the system default plays instead.");
        let own = self.page_setting("waveInput");
        let own = own.as_str().unwrap_or("");
        let ins = self.device_rows();
        let shown = ins.iter().find(|r| r.1.as_deref() == Some(own));
        // The list has a device's name over its channels; here both are in one line.
        let shown = match (own, shown) {
            ("", _) | (_, None) => shown.map_or(own.to_string(), |r| r.0.clone()),
            (own, Some(_)) => own.replacen(": ", ", ", 1),
        };
        row(f, "Waveform editor records from", &shown, true, "list:in");
        note(
            f,
            "In the multitrack view, each track picks its own input in its track header.",
        );
        let built = a.found.as_ref().is_some_and(|f| f.asio_built);
        let asio = self.asio_chosen();
        let system = format!("System ({})", system_driver());
        let shown = if asio { "ASIO" } else { system.as_str() };
        row(f, "Driver", shown, built, "list:driver");
        if a.found.is_none() && self.ask_audio.is_some() {
            note(f, "Looking for devices...");
        }
        if a.stale {
            note(f, "The driver is busy (for example while it records), so the last known device lists are shown.");
        }
        let none = Vec::new();
        let drivers = a.found.as_ref().map_or(&none, |f| &f.drivers);
        if !built {
            note(
                f,
                "ASIO is in the Windows release builds. This build uses the system driver.",
            );
        } else if asio {
            let said = if drivers.is_empty() {
                "No ASIO drivers found. Install your interface's ASIO driver.".to_string()
            } else {
                format!("ASIO drivers found: {}.", drivers.join(", "))
            };
            note(f, &format!("{said} The sample rate can be set below after reading the driver's details, or in the driver's own control panel; the buffer size can be requested below. Takes effect from the next playback or recording. If the ASIO driver can't open, the system driver plays instead."));
        }
        if asio && !drivers.is_empty() {
            self.asio_part(f, drivers);
        }
        let frames = self.page_setting("bufferFrames").as_i64().unwrap_or(0);
        row(
            f,
            "Buffer size (experimental)",
            &buffer_says(frames),
            true,
            "list:buffer",
        );
        note(f, "Smaller buffers lower the delay when recording and monitoring but can crackle. Larger ones are steadier. This is a request: many drivers keep their own size, and ASIO drivers may use the size from their own control panel. It takes effect from the next playback or recording. If sound stops working, set it back to Driver default. Experimental: tested on few devices.");
        f.gap(4.0);
        let b = f.at(0.0, f.width(), 18.0);
        f.tick(
            b,
            false,
            "Native ASIO streams (experimental, not built yet)",
            "",
        );
        f.gap(20.0);
        note(f, "Planned as an off-by-default test. If it fails it falls back to the current driver path, and it can be turned off at any time.");
        note(
            f,
            "ASIO is a trademark of Steinberg Media Technologies GmbH.",
        );
        let silent = a
            .found
            .as_ref()
            .is_some_and(|f| f.outputs.is_empty() || f.inputs.is_empty());
        if asio && !drivers.is_empty() && silent {
            note(f, "The ASIO driver is installed but did not open. Another program may be using it, or the last plug-in that failed may have left it busy. Choose Refresh Devices; if it stays empty, restart the app.");
        }
        buttons(
            f,
            &[
                ("Open System Sound Settings", true, "audio:system"),
                ("Refresh Devices", true, "audio:refresh"),
            ],
        );
    }

    /// What one ASIO driver says, and its rates.
    fn asio_part(&self, f: &mut Form, drivers: &[String]) {
        let a = &self.pages.audio;
        f.gap(4.0);
        if drivers.len() > 1 {
            let b = f.at(0.0, 260.0, 22.0);
            let name = self.asio_name().unwrap_or_default();
            f.pick(b, &name, true, "list:asio");
            f.gap(28.0);
        }
        let read = if a.busy {
            "Asking the driver\u{2026}"
        } else {
            "Read Driver Details"
        };
        buttons(
            f,
            &[
                (read, !a.busy, "audio:read"),
                ("Driver Control Panel\u{2026}", !a.busy, "audio:panel"),
            ],
        );
        if let Some(d) = &a.details {
            let name = if d.name.is_empty() {
                &d.driver
            } else {
                &d.name
            };
            let mut text = format!("{name}: {} in, {} out.", d.inputs.len(), d.outputs.len());
            if let Some((least, most, likes)) = d.buffer {
                text += &format!(" Buffer {least} to {most} frames (the driver prefers {likes}).");
            }
            if let Some((i, o)) = d.latency {
                let rate = d.rate.unwrap_or(48_000);
                let one = |n: i32| ms(f64::from(n), f64::from(rate));
                text += &format!(" Reported delay {} ms in, {} ms out at {} Hz. Drivers often report this fully only once a stream is open.", one(i), one(o), grouped(rate));
            }
            note(f, &text);
            for (what, all) in [("Inputs", &d.inputs), ("Outputs", &d.outputs)] {
                if !all.is_empty() {
                    note(f, &format!("{what}: {}.", all.join(", ")));
                }
            }
            if !d.rates.is_empty() {
                f.gap(2.0);
                let b = f.at(0.0, 84.0, 22.0);
                f.text(b, "Sample rate", FONT_SIZE, TEXT, Face::Plain);
                for (n, rate) in d.rates.iter().enumerate() {
                    let b = f.at(86.0 + n as f32 * 72.0, 68.0, 22.0);
                    let says = format!("{} kHz", f64::from(*rate) / 1000.0);
                    let now = d.rate == Some(*rate);
                    let act = format!("audio:rate:{rate}");
                    f.button(b, &says, !a.busy && !now, &act);
                    if now {
                        f.edge(b, ACCENT);
                    }
                }
                f.gap(28.0);
            }
        }
        if !a.note.is_empty() {
            f.para(&a.note, ACCENT);
        }
    }

    fn pair(&self) -> [i64; 2] {
        let p = self.page_setting("outputPair");
        [0, 1].map(|k| p[k].as_i64().unwrap_or(k as i64))
    }

    /// The outputs there are to pick from, counting those already picked.
    fn outs(&self) -> i64 {
        let [l, r] = self.pair();
        let speakers = self.page_setting("speakerOutputs");
        let far = speakers.as_object().into_iter().flatten();
        let far = far.filter_map(|(_, v)| v.as_i64()).map(|v| v + 1).max();
        let own = i64::from(self.pages.audio.channels.unwrap_or(0));
        own.max(2).max(l + 1).max(r + 1).max(far.unwrap_or(0))
    }

    pub(crate) fn routing_page(&self, f: &mut Form) {
        let device = self.own_output();
        let device = device.as_deref().unwrap_or("the playback device");
        let has = match self.pages.audio.channels {
            Some(n) if n > 0 => format!(" It has {n} outputs."),
            _ => String::new(),
        };
        note(f, &format!("Which outputs of {device} the mix plays on.{has} Takes effect from the next playback. For a single speaker or a mono rig, tick Mono: left and right play together on one output. A playback device with only one output always plays that way."));
        f.gap(6.0);
        let pair = self.pair();
        let mono = pair[0] == pair[1];
        let head = |f: &mut Form, t: &str| {
            let b = f.at(0.0, 300.0, 20.0);
            f.text(b, t, FONT_SIZE, TEXT, Face::Strong);
            f.gap(24.0);
        };
        let line = |f: &mut Form, name: &str, shown: &str, on: bool, act: &str| {
            let b = f.at(0.0, 40.0, 22.0);
            f.text(b, name, FONT_SIZE, TEXT, Face::Plain);
            let b = f.at(42.0, 318.0, 22.0);
            f.pick(b, shown, on, act);
            f.gap(26.0);
        };
        head(f, "Stereo mix");
        for (k, name) in ["Left", "Right"].into_iter().enumerate() {
            let shown = format!("Output {}", pair[k] + 1);
            line(f, name, &shown, k == 0 || !mono, &format!("list:pair:{k}"));
        }
        let b = f.at(0.0, 48.0, 20.0);
        f.text(b, "Mono", FONT_SIZE, TEXT, Face::Plain);
        let b = f.at(42.0, f.width() - 42.0, 20.0);
        f.tick(
            b,
            mono,
            "Both sides together on the Left output",
            "audio:mono",
        );
        f.gap(28.0);
        head(f, "3D Space speakers");
        let speakers = self.page_setting("speakerOutputs");
        for name in SPEAKERS {
            let shown = match speakers[name].as_i64() {
                Some(n) => format!("Output {}", n + 1),
                None => "Its place in the layout".into(),
            };
            line(f, name, &shown, true, &format!("list:spk:{name}"));
        }
        note(f, "Speakers are used by 3D Space sessions whose Listen is set to Speakers: each speaker plays on its own output, with no fold-down. A speaker left at its place plays on the output with its number in the layout's order (L on 1, R on 2, C on 3, LFE on 4, then the surrounds and heights). The metronome plays on the stereo pair.");
        buttons(f, &[("Reset", true, "audio:unroute")]);
    }

    /// Opens one of these pages' lists. False when `act` is none of them.
    pub(crate) fn audio_list(&mut self, act: &str, from: Rect) -> bool {
        let Some(which) = act.strip_prefix("list:") else {
            return false;
        };
        let outs = |v: &View, to: &str| -> Vec<(String, String)> {
            (0..v.outs())
                .map(|o| (format!("Output {}", o + 1), format!("audio:{to}:{o}")))
                .collect()
        };
        let rows = match which {
            "out" => {
                let rows = self.output_rows().into_iter();
                rows.map(|(l, v)| (l, format!("audio:out:{v}"))).collect()
            }
            "in" => {
                let one = |(l, v): (String, Option<String>)| {
                    (l, v.map_or(String::new(), |v| format!("audio:in:{v}")))
                };
                self.device_rows().into_iter().map(one).collect()
            }
            "driver" => vec![
                (
                    format!("System ({})", system_driver()),
                    "audio:driver:system".into(),
                ),
                ("ASIO".into(), "audio:driver:asio".into()),
            ],
            "asio" => {
                let f = self.pages.audio.found.as_ref();
                let all = f.into_iter().flat_map(|f| &f.drivers);
                all.map(|d| (d.clone(), format!("audio:pick:{d}")))
                    .collect()
            }
            "buffer" => BUFFERS
                .iter()
                .map(|n| (buffer_says(*n), format!("audio:buffer:{n}")))
                .collect(),
            w if w.starts_with("pair:") => outs(self, w),
            w => {
                let Some(name) = w.strip_prefix("spk:") else {
                    return false;
                };
                let mut rows = vec![(
                    "Its place in the layout".to_string(),
                    format!("audio:spk:{name}:"),
                )];
                rows.extend(outs(self, &format!("spk:{name}")));
                rows
            }
        };
        self.small.list = Some((ID, from, rows));
        true
    }

    pub(crate) fn audio_act(&mut self, act: &str) {
        let (what, to) = act.split_once(':').unwrap_or((act, ""));
        let name = |to: &str| match to {
            "" => Value::Null,
            t => json!(t),
        };
        match what {
            "out" => self.set_page_setting("output", name(to)),
            "in" => self.set_page_setting("waveInput", name(to)),
            "driver" => {
                self.set_page_setting("driver", json!(to));
                // Device names differ between drivers, so both go back to the default.
                self.set_page_setting("output", Value::Null);
                self.set_page_setting("waveInput", Value::Null);
                self.read_audio(true);
            }
            "pick" => {
                let a = &mut self.pages.audio;
                a.pick = to.into();
                a.details = None;
                a.note.clear();
            }
            "buffer" => {
                let n: i64 = to.parse().unwrap_or(0);
                self.set_page_setting("bufferFrames", json!(n));
            }
            "refresh" => self.read_audio(true),
            "system" => {
                if let Err(e) = crate::system_sound::open() {
                    self.chosen = Some(e);
                }
            }
            "read" => self.ask_driver(None),
            "rate" => self.ask_driver(to.parse().ok()),
            "panel" => self.driver_panel(),
            "mono" => {
                let [l, r] = self.pair();
                let to = if l == r { (l + 1).min(63) } else { l };
                self.set_page_setting("outputPair", json!([l, to]));
            }
            "pair" => {
                let Some((side, Ok(n))) = to.split_once(':').map(|(s, n)| (s, n.parse::<i64>()))
                else {
                    return;
                };
                let [l, r] = self.pair();
                let pair = match (side, l == r) {
                    ("0", true) => [n, n],
                    ("0", false) => [n, r],
                    _ => [l, n],
                };
                self.set_page_setting("outputPair", json!(pair));
            }
            "spk" => {
                let Some((name, n)) = to.split_once(':') else {
                    return;
                };
                let mut all = self.page_setting("speakerOutputs");
                if !all.is_object() {
                    all = json!({});
                }
                if let Some(all) = all.as_object_mut() {
                    match n.parse::<i64>() {
                        Ok(n) => all.insert(name.into(), json!(n)),
                        Err(_) => all.remove(name),
                    };
                }
                self.set_page_setting("speakerOutputs", all);
            }
            "unroute" => {
                self.set_page_setting("outputPair", json!([0, 1]));
                self.set_page_setting("speakerOutputs", json!({}));
            }
            _ => {}
        }
    }

    /// The driver to ask, when it is free. No driver is read while sound plays.
    fn free_driver(&mut self) -> Option<(Ask, String)> {
        let (ask, name) = (self.ask_audio?, self.asio_name()?);
        if self.pages.audio.busy {
            return None;
        }
        if self.playing || self.recording || self.drive.playing.is_some() {
            self.pages.audio.note = "Stop playback and recording first. The driver can only be used by one thing at a time.".into();
            return None;
        }
        self.pages.audio.note.clear();
        self.pages.audio.busy = true;
        Some((ask, name))
    }

    /// Reads the driver, after setting its rate when one is given.
    fn ask_driver(&mut self, rate: Option<u32>) {
        let Some((ask, name)) = self.free_driver() else {
            return;
        };
        self.page_job(move || {
            let said = (|| {
                let got = rate.map(|r| (ask.set_rate)(&name, r)).transpose()?;
                let mut d = (ask.details)(&name)?;
                d.driver = name;
                Ok::<_, String>((d, got))
            })();
            Box::new(move |v| {
                let a = &mut v.pages.audio;
                a.busy = false;
                match said {
                    Ok((d, got)) => {
                        a.details = Some(d);
                        if let (Some(want), Some(got)) = (rate, got) {
                            a.note = if want == got {
                                format!("The driver now runs at {} Hz. It applies from the next playback or recording.", grouped(got))
                            } else {
                                format!("The driver reports {} Hz.", grouped(got))
                            };
                        }
                    }
                    Err(e) => a.note = e,
                }
            })
        });
    }

    fn driver_panel(&mut self) {
        let Some((ask, name)) = self.free_driver() else {
            return;
        };
        self.page_job(move || {
            let said = (ask.panel)(&name);
            Box::new(move |v| {
                let a = &mut v.pages.audio;
                a.busy = false;
                a.note = match said {
                    Ok(()) => "The driver's own window should be open. If it is not, it may be behind this one.".into(),
                    Err(e) => e,
                };
            })
        });
    }
}
