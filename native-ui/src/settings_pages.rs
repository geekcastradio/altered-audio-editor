// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Settings pages: each control shows and sets the same saved setting as on the web page. Which
//! control is which setting was found out from the web page itself (`reference/settings-map.cjs`).
//! Changes are held until OK, over all the pages, and cleaned by the app's own rules.

use crate::dialogs::{Op, Snapshot};
use crate::settings_clean::{default_settings, sanitize_settings};
use crate::shell::View;
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

const PAGE: &str = "Edit > Settings > ";
const APP: &str = "app.settings";

#[derive(serde::Deserialize)]
struct Row {
    /// Which control of the page, counted from its top.
    n: usize,
    kind: String,
    /// Where it is saved: `app/...` in the app's settings, `other/...` in the other preferences.
    at: String,
    /// The value a radio button stands for.
    #[serde(default)]
    is: Value,
    /// The values of a list's rows.
    #[serde(default)]
    values: Vec<Value>,
    #[serde(default)]
    min: f64,
    #[serde(default)]
    max: f64,
}

/// Where the Music Remover model files are, as `src/app/music-remover.ts` has it.
pub(crate) const MODEL_PAGE: &str =
    "https://huggingface.co/set-soft/audio_separation/tree/main/Demucs";

fn rows(page: &str) -> &'static [Row] {
    static D: OnceLock<std::collections::BTreeMap<String, Vec<Row>>> = OnceLock::new();
    let all = D.get_or_init(|| {
        serde_json::from_str(include_str!("../data/settings-map.json")).expect("settings-map.json")
    });
    let page = if page == "Settings..." {
        "General"
    } else {
        page
    };
    all.get(page).map_or(&[], Vec::as_slice)
}

/// The settings page a dialog key names.
pub fn page_of(key: &str) -> Option<&str> {
    key.strip_prefix(PAGE)
}

/// The places in a dialog's list of the things a person can set, in order.
fn controls(d: &Snapshot) -> Vec<usize> {
    d.ops
        .iter()
        .enumerate()
        .filter(|(_, o)| {
            matches!(
                o,
                Op::Check { .. }
                    | Op::Radio { .. }
                    | Op::Range { .. }
                    | Op::Arrow { .. }
                    | Op::Text { input: true, .. }
            )
        })
        .map(|(i, _)| i)
        .collect()
}

/// Everything saved, with the app's settings complete and clean.
fn whole(saved: Map<String, Value>) -> Value {
    let app = sanitize_settings(saved.get(APP).unwrap_or(&Value::Null));
    json!({ "app": app, "other": saved })
}

pub(crate) fn get<'a>(all: &'a Value, at: &str) -> &'a Value {
    let mut v = all;
    for k in at.split('/') {
        v = match k.parse::<usize>() {
            Ok(i) if v.is_array() => &v[i],
            _ => &v[k],
        };
    }
    v
}

pub(crate) fn put(all: &mut Value, at: &str, to: Value) {
    let mut v = all;
    let parts: Vec<&str> = at.split('/').collect();
    for (n, k) in parts.iter().enumerate() {
        if let (Ok(i), true) = (k.parse::<usize>(), v.is_array()) {
            if let Some(x) = v.get_mut(i) {
                *x = to;
            }
            return;
        }
        if !v.is_object() {
            *v = json!({});
        }
        let Some(o) = v.as_object_mut() else { return };
        if n + 1 == parts.len() {
            if to.is_null() {
                o.remove(*k);
            } else {
                o.insert(k.to_string(), to);
            }
            return;
        }
        v = o.entry(k.to_string()).or_insert(json!({}));
    }
}

/// Settings kept outside the app's own that have a value before they are first saved.
fn other_default(at: &str) -> Value {
    match at {
        "other/editor.settings/followPlayhead" | "other/editor.settings/autoCrossfade" => {
            json!(true)
        }
        "other/editor.settings/timeFormat" => json!("time"),
        "other/record.options/offsetMs" => json!(0),
        "other/record.options/prerollSec" => json!(2),
        "other/record.options/keepSec" => json!(0),
        "other/record.options/punch" => json!(true),
        "other/loudness.region" => json!("us"),
        "other/loudness.target" => json!("podcast-stereo"),
        "other/experimental.rust-rules" => json!("off"),
        _ => Value::Null,
    }
}

fn now(all: &Value, at: &str) -> Value {
    match get(all, at) {
        Value::Null => other_default(at),
        v => v.clone(),
    }
}

/// Whole numbers written whole, as the web page writes them.
#[cfg(all(feature = "media", not(test)))]
fn plain(v: Value) -> Value {
    match v {
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 9e15 => json!(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(a) => a.into_iter().map(plain).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, plain(v))).collect(),
        v => v,
    }
}

fn number_text(v: &Value) -> String {
    match v.as_f64() {
        Some(f) if f.fract() == 0.0 => format!("{f:.0}"),
        Some(f) => f.to_string(),
        None => String::new(),
    }
}

/// Settings that are looked up where they matter.
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// How large the whole interface is, 1 as it is made.
    pub size: f32,
    /// An added effect shows the Voice Chain panel.
    pub chain_on_add: bool,
    /// What new markers are called, before their number.
    pub marker: String,
    /// The Takes panel and its commands.
    pub take_lanes: bool,
    /// Editing a clip in the Waveform editor opens only its part.
    pub clip_part: bool,
    /// Each open session has a tab over the Multitrack editor.
    pub session_tabs: bool,
    /// The Amp Model is offered without Music Mode.
    pub amp_always: bool,
    /// Settings has a menu of its own on the bar.
    pub settings_menu: bool,
    /// A found update installs at the start of the program.
    pub install: bool,
    /// The session's video shows its pictures.
    pub video_picture: bool,
    /// A box shows how far files are read, besides the clips and the status bar.
    pub loading_box: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            size: 1.0,
            chain_on_add: true,
            marker: "Marker".into(),
            take_lanes: true,
            clip_part: false,
            session_tabs: false,
            amp_always: false,
            video_picture: true,
            loading_box: false,
            settings_menu: false,
            install: false,
        }
    }
}

impl View {
    fn saved_preferences(&self) -> Map<String, Value> {
        #[cfg(all(feature = "media", not(test)))]
        if let Some(dir) = &self.settings_dir {
            return crate::session::preferences::load_preferences(dir)
                .into_iter()
                .collect();
        }
        Map::new()
    }

    /// Finds the devices and puts them in the Audio Devices page's two lists. A saved device
    /// that is not connected stays in its list, so leaving the page does not forget it.
    fn fill_devices(&mut self, saved: &Value) {
        let Some(list) = self.list_devices else {
            return;
        };
        self.devices = list();
        let choices = |found: Vec<String>, at: &str| {
            let mut all = found;
            if let Some(v) = saved["app"][at].as_str() {
                if !all.iter().any(|x| x == v) {
                    all.push(v.to_string());
                }
            }
            all
        };
        let outputs = choices(self.devices.outputs.clone(), "output");
        let inputs = choices(self.devices.input_choices(), "waveInput");
        crate::dialogs::set_device_choices(self.scene, &outputs, &inputs);
    }

    /// The values behind a list's lines: the fixed ones, or the devices the page shows.
    fn values_of(&self, r: &Row, saved: &Value) -> Vec<Value> {
        let found = match r.kind.as_str() {
            "device-out" => self.devices.outputs.clone(),
            "device-in" => self.devices.input_choices(),
            _ => return r.values.clone(),
        };
        let mut all = vec![Value::Null];
        all.extend(found.into_iter().map(Value::from));
        let v = now(saved, &r.at);
        if !all.contains(&v) {
            all.push(v);
        }
        all
    }

    /// Shows a page as the settings are, with the changes made on other pages since it was opened.
    pub(crate) fn fill_settings(&mut self, key: &str) {
        let Some(page) = page_of(key) else {
            return;
        };
        if self.settings_draft.is_none() {
            self.settings_draft = Some(whole(self.saved_preferences()));
        }
        let Some(all) = self.settings_draft.clone() else {
            return;
        };
        if page == "Audio Devices" {
            self.fill_devices(&all);
        }
        #[cfg(all(feature = "media", not(test)))]
        if crate::live_pages::page(key).is_some() {
            return self.open_live_page(key);
        }
        let Some(d) = crate::dialogs::dialog_for(self.scene, key) else {
            return;
        };
        let at = controls(d);
        for r in rows(page) {
            let Some(i) = at.get(r.n).copied() else {
                continue;
            };
            let v = now(&all, &r.at);
            match r.kind.as_str() {
                "check" => {
                    let on = v.as_bool().unwrap_or(false);
                    self.dialog_fields.insert(i, f32::from(on));
                }
                "radio" => {
                    self.dialog_fields.insert(i, f32::from(v == r.is));
                }
                "select" | "device-out" | "device-in" => {
                    if let Some(k) = self.values_of(r, &all).iter().position(|x| *x == v) {
                        self.dialog_fields.insert(i, k as f32);
                    }
                }
                "range" => {
                    let share = (v.as_f64().unwrap_or(r.min) - r.min) / (r.max - r.min).max(1e-9);
                    self.dialog_fields.insert(i, share.clamp(0.0, 1.0) as f32);
                }
                "number" => {
                    self.dialog_texts.insert(i, number_text(&v));
                }
                _ => {
                    if let Some(t) = v.as_str().filter(|t| !t.is_empty()) {
                        self.dialog_texts.insert(i, t.to_string());
                    }
                }
            }
        }
    }

    /// The parts of a page that do nothing until another control of it is on: drawn dim, and a press
    /// there does nothing.
    pub(crate) fn settings_dimmed(&self, key: &str, d: &Snapshot) -> Vec<egui::Rect> {
        let at = controls(d);
        let on = |n: usize| {
            at.get(n)
                .and_then(|i| self.dialog_fields.get(i))
                .is_some_and(|v| *v > 0.5)
        };
        // The first control of each part, the last, how far past them it goes, and whether it is dim.
        let parts: &[(usize, usize, f32, f32, bool)] = match page_of(key) {
            Some("Privacy") => &[(2, 4, 622.0, 50.0, !on(1))],
            Some("Autosave") => &[(2, 2, 70.0, 4.0, !on(1)), (4, 4, 70.0, 4.0, !on(3))],
            Some("Session Media") => &[(5, 5, 16.0, 2.0, on(1))],
            _ => &[],
        };
        let spot = |n: usize| {
            let op = d.ops.get(*at.get(n)?)?;
            let (x, y, h) = op.spot();
            let x = match op {
                Op::Text { boxx, .. } => *boxx,
                _ => x,
            };
            Some((x, y, h))
        };
        let part = |p: &(usize, usize, f32, f32, bool)| {
            let ((x, y, _), (_, y2, h)) = (spot(p.0)?, spot(p.1)?);
            Some(egui::Rect::from_min_max(
                egui::pos2(x - 1.0, y - 2.0),
                egui::pos2(x + p.2, y2 + h + p.3),
            ))
        };
        parts.iter().filter(|p| p.4).filter_map(part).collect()
    }

    /// Takes what is on the page into the changes that wait for OK.
    pub(crate) fn keep_settings(&mut self, key: &str) {
        // These keep their changes as they are made.
        #[cfg(all(feature = "media", not(test)))]
        if crate::live_pages::page(key).is_some() {
            return;
        }
        let (Some(page), Some(d), Some(mut all)) = (
            page_of(key),
            crate::dialogs::dialog_for(self.scene, key),
            self.settings_draft.take(),
        ) else {
            return;
        };
        let at = controls(d);
        for r in rows(page) {
            let Some(i) = at.get(r.n).copied() else {
                continue;
            };
            let field = self.dialog_fields.get(&i).copied();
            let text = self.dialog_texts.get(&i).map(|t| t.trim());
            let to = match r.kind.as_str() {
                "check" => field.map(|v| json!(v > 0.5)),
                "radio" => field.filter(|v| *v > 0.5).map(|_| r.is.clone()),
                "select" | "device-out" | "device-in" => {
                    field.and_then(|v| self.values_of(r, &all).get(v as usize).cloned())
                }
                "range" => field.map(|v| {
                    let v = r.min + f64::from(v) * (r.max - r.min);
                    json!((v * 10.0).round() / 10.0)
                }),
                "number" => text
                    .and_then(|t| t.replace(',', ".").parse::<f64>().ok())
                    .map(|v| {
                        if v.fract() == 0.0 {
                            json!(v as i64)
                        } else {
                            json!(v)
                        }
                    }),
                _ => text.map(|t| json!(t)),
            };
            if let Some(to) = to {
                if now(&all, &r.at) != to {
                    put(&mut all, &r.at, to);
                }
            }
        }
        self.settings_draft = Some(all);
    }

    /// OK, Cancel and Reset This Page. False for the page's other buttons.
    pub(crate) fn settings_act(&mut self, key: &str, label: &str) -> bool {
        let Some(page) = page_of(key) else {
            return false;
        };
        match label {
            "OK" => {
                self.keep_settings(key);
                self.save_settings();
                self.close_dialog();
            }
            "Cancel" | "×" => {
                self.settings_draft = None;
                self.close_dialog();
            }
            // Channel Routing's Reset: the first two outputs, and no speaker chosen by name.
            "Reset" => {
                self.keep_settings(key);
                if let Some(all) = self.settings_draft.as_mut() {
                    put(all, "app/outputPair", json!([0, 1]));
                    put(all, "app/speakerOutputs", json!({}));
                }
                self.dialog_fields.clear();
                self.dialog_texts.clear();
                self.fill_settings(key);
            }
            "Open System Sound Settings" => {
                if let Err(e) = crate::system_sound::open() {
                    self.chosen = Some(e);
                }
            }
            "Refresh Devices" => {
                self.keep_settings(key);
                self.dialog_fields.clear();
                self.dialog_texts.clear();
                self.fill_settings(key);
            }
            #[cfg(all(feature = "media", not(test)))]
            "Export Theme\u{2026}" => {
                self.keep_settings(key);
                self.pages.want = Some(crate::live_pages::Want::SaveTheme(self.theme_text()));
            }
            #[cfg(all(feature = "media", not(test)))]
            "Import Theme\u{2026}" => {
                self.keep_settings(key);
                self.pages.want = Some(crate::live_pages::Want::OpenTheme);
            }
            "i" => {
                self.chosen = Some("How the middle of a filled click sounds. Natural adds back a little noise matched to the sound around it, so a longer fill blends into room tone. Smooth adds none: the cleanest curve, best on very quiet or very clean recordings, but a longer fill can sound like a short dip.".into());
            }
            "Open Download Page" => self.want_page = Some(MODEL_PAGE),
            "Open the Rust Window Now" => {
                self.chosen = Some("This is the native window".into());
            }
            "Reset This Page" => {
                let base = json!({ "app": default_settings(), "other": {} });
                if let Some(all) = self.settings_draft.as_mut() {
                    for r in rows(page) {
                        let to = now(&base, &r.at);
                        put(all, &r.at, to);
                    }
                }
                self.dialog_fields.clear();
                self.dialog_texts.clear();
                self.fill_settings(key);
            }
            _ => return false,
        }
        true
    }

    #[cfg(all(feature = "media", not(test)))]
    fn save_settings(&mut self) {
        let Some(mut all) = self.settings_draft.take() else {
            return;
        };
        let app = plain(sanitize_settings(&all["app"]));
        let Some(mut saved) = all["other"].as_object_mut().map(std::mem::take) else {
            return;
        };
        saved.insert(APP.into(), app.clone());
        if let Some(v) = saved.get_mut("record.options") {
            let keep = crate::recording::sanitize_record_options(v).keep_sec;
            v["keepSec"] = json!(keep.round());
        }
        self.use_settings(&app);
        let Some(dir) = self.settings_dir.clone() else {
            self.chosen = Some("There is no settings folder, so nothing was saved".into());
            return;
        };
        if let Err(e) =
            crate::session::preferences::save_preferences(&dir, saved.into_iter().collect())
        {
            self.chosen = Some(format!("The settings were not saved: {e}"));
            return;
        }
        self.load_choices(&dir);
        self.chosen = Some("Settings saved".into());
    }

    #[cfg(not(all(feature = "media", not(test))))]
    fn save_settings(&mut self) {
        self.settings_draft = None;
    }

    /// The settings that are looked up where they matter.
    fn read_prefs(&mut self, app: &Value) {
        let on = |k: &str| app[k] == true;
        let unless_off = |k: &str| app[k] != false;
        let name = app["markerName"].as_str().map(str::trim);
        let size = app["textSize"].as_f64().unwrap_or(100.0) as f32;
        self.prefs = Prefs {
            size: if (50.0..=300.0).contains(&size) {
                size / 100.0
            } else {
                1.0
            },
            chain_on_add: unless_off("openChainOnAdd"),
            marker: name
                .filter(|n| !n.is_empty())
                .unwrap_or("Marker")
                .chars()
                .take(40)
                .collect(),
            take_lanes: unless_off("takeLanes"),
            clip_part: on("clipEditPart"),
            session_tabs: on("sessionTabs"),
            amp_always: on("ampModelAlways"),
            settings_menu: on("showSettingsMenu"),
            install: on("updateAutoInstall"),
            video_picture: unless_off("videoPicture"),
            loading_box: on("loadingBox"),
        };
    }

    /// Shows the interface in `code`. A list that cannot be read is said, and then it is English.
    pub(crate) fn speak(&mut self, code: &str) {
        if code == "en" {
            return crate::lang::set(None);
        }
        match crate::lang::read(self.settings_dir.as_deref(), code) {
            Ok(words) => crate::lang::set(Some(words)),
            Err(e) => {
                crate::lang::set(None);
                #[cfg(all(feature = "media", not(test)))]
                self.say_wrong(format!("The language could not be used: {e}"));
                #[cfg(not(all(feature = "media", not(test))))]
                let _ = e;
            }
        }
    }

    /// What this window does by the app's settings.
    pub(crate) fn use_settings(&mut self, app: &Value) {
        let on = |k: &str| app[k].as_bool().unwrap_or(false);
        self.read_prefs(app);
        #[cfg(all(feature = "video", not(test)))]
        self.use_video_settings(app);
        #[cfg(all(feature = "media", not(test)))]
        {
            self.media_rules = crate::session_media::Rules::read(app);
        }
        let code = app["language"].as_str().unwrap_or("en").to_string();
        self.speak(&code);
        self.return_on_stop = on("returnOnStop");
        self.stop_at_selection = on("stopAtSelectionEnd");
        self.scrub_audio = on("scrubAudio");
        self.solo_exclusive = on("soloExclusive");
        #[cfg(all(feature = "media", not(test)))]
        self.assistant_switch(on("assistantRead"), on("assistantChange"));
        self.autosave_minutes =
            on("autosave").then(|| app["autosaveMinutes"].as_f64().unwrap_or(2.0));
        self.keep_copies = match on("backups") {
            true => app["backupCount"].as_u64().unwrap_or(0).min(50) as u32,
            false => 0,
        };
        self.zoom_step = app["zoomStep"].as_f64().unwrap_or(25.0) as f32;
        self.drop_side_by_side = app["dropMany"].as_str() != Some("sequence");
        self.wheel_zooms = app["wheelZooms"].as_bool().unwrap_or(true);
        self.wheel_anchor = app["wheelAnchor"].as_str().unwrap_or("between").into();
        self.new_fade = app["fadeShape"].as_str().unwrap_or("cosine").to_string();
        crate::choices::set_new_fade(crate::multitrack::FadeShape::from_file(&self.new_fade));
        let text = |k: &str| app[k].as_str().map(str::to_string);
        self.wave_input = text("waveInput");
        self.wave_monitor = on("waveMonitor");
        let db = |k: &str, usual: f64| app[k].as_f64().unwrap_or(usual) as f32;
        self.board.manner = crate::meters::Manner::of(
            app["meterSpeed"].as_str().unwrap_or("fast"),
            db("meterYellowDb", -12.0),
            db("meterRedDb", -3.0),
        );
        self.board.manner.range = db("meterRangeDb", 60.0).max(24.0);
        self.count_secs = app["countdownSec"].as_u64().unwrap_or(0).min(10) as u32;
        let output = text("output");
        self.devices_changed |= output != self.output_name;
        self.output_name = output;
        // The app's engine (Multitrack playback and previews) goes by the same choices.
        #[cfg(all(feature = "sound", not(test)))]
        engine_devices(app);
    }

    /// Reads the saved settings when the window starts.
    pub fn load_settings(&mut self) {
        let all = whole(self.saved_preferences());
        self.use_settings(&all["app"]);
    }
}

/// Tells the app's engine the driver, buffer, output and channel routing, in the web's order.
#[cfg(all(feature = "sound", not(test)))]
fn engine_devices(app: &Value) {
    use crate::engine::{host, output};
    host::set_asio(app["driver"] == "asio");
    host::set_buffer_frames(app["bufferFrames"].as_u64().unwrap_or(0) as u32);
    output::set_choice(app["output"].as_str().map(str::to_string));
    let channel = |v: &Value| v.as_u64().and_then(|n| u16::try_from(n).ok());
    let pair = &app["outputPair"];
    output::set_map(output::OutputMap {
        stereo: [
            channel(&pair[0]).unwrap_or(0),
            channel(&pair[1]).unwrap_or(1),
        ],
        speakers: app["speakerOutputs"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((k.clone(), channel(v)?)))
            .collect(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_of_the_map_is_on_its_page_and_is_of_its_kind() {
        use crate::shell::Scene;
        for scene in [Scene::Multitrack, Scene::Waveform] {
            for page in [
                "General",
                "Appearance",
                "Time Display",
                "Audio Devices",
                "Channel Routing",
                "Playback and Recording",
                "Video",
                "Multitrack",
                "Effects",
                "Loudness",
                "Music Remover",
                "Network Library",
                "Autosave",
                "Session Media",
                "Privacy",
                "MCP and Tools",
            ] {
                let key = format!("{PAGE}{page}");
                let d = crate::dialogs::dialog_for(scene, &key).expect(page);
                let at = controls(d);
                assert!(!rows(page).is_empty(), "{page}");
                for r in rows(page) {
                    let o = &d.ops[at[r.n]];
                    let right = match r.kind.as_str() {
                        "check" => matches!(o, Op::Check { .. }),
                        "radio" => matches!(o, Op::Radio { .. }),
                        "range" => matches!(o, Op::Range { .. }),
                        "device-out" | "device-in" => matches!(o, Op::Arrow { .. }),
                        "select" => {
                            matches!(o, Op::Arrow { options, .. } if options.len() == r.values.len())
                        }
                        _ => matches!(o, Op::Text { input: true, .. }),
                    };
                    assert!(right, "{page} {} {} {o:?}", r.n, r.kind);
                    if let Some(app) = r.at.strip_prefix("app/") {
                        let first = app.split('/').next().unwrap_or("");
                        assert!(default_settings().get(first).is_some(), "{}", r.at);
                    }
                }
            }
        }
    }
}
