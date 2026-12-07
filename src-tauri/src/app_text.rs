// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Small text rules from the interface, in Rust: the close question, effect how-to text,
//! release note changes, platform names, theme files and the Amp Model summary.
//!
//! They mirror `src/app/close-prompt.ts`, `src/panels/voice-chain/effect-help.ts`,
//! `parseChanges` in `src/app/update.ts`, `src/lib/platform.ts`,
//! `src/app/settings/theme-file.ts` and `src/panels/voice-chain/amp.ts`, and are tested
//! against `shared-fixtures/app-text.json`, which the TypeScript test reads too.

use crate::js_compat::{is_js_space, js_round, js_trim};
use crate::update_notes::plain_notes;
use serde_json::{Map, Value};

/// Whether the close question also offers Save All and Don't Save Any.
pub fn offer_save_all(unsaved_files: u32) -> bool {
    unsaved_files > 1
}

const HELP: &[(&str, &str)] = &[
        ("altaudio.amp_model", "Input sets how hard the capture is driven. Level Match brings every capture to about the same loudness, so switching between them is fair. The capture plays in mono; both channels get the result."),
        ("altaudio.opto_leveler", "Turn up Peak Reduction until the needle shows a few dB of leveling, then set Gain for the level you want. Emphasis makes it listen harder to \"s\" sounds."),
        ("altaudio.tube_preamp", "Drive adds warmth; past halfway it starts to sound overdriven. The needle shows the output against a 0 mark at -18 dBFS."),
        ("altaudio.parametric_eq", "Drag a node to move its band. Drag the small handles either side of a band, or use the mouse wheel over its node, to change its width (Q). Double-click HP or LP to switch them on or off."),
        ("altaudio.shaped_noise", "Frequencies under the orange threshold are turned down. Drag a node to raise or lower the threshold around it, or pick it below to type its settings. The mouse wheel over a node changes its width; double-click switches it on or off."),
        ("altaudio.phase_curve", "Drag a point; click empty space to add one (up to 8); double-click or right-click a point to remove it."),
    ];

/// The text behind an effect's (i): its description, then any how-to. Empty when there is none.
pub fn effect_help(effect: &str, description: Option<&str>) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if let Some(d) = description.map(js_trim).filter(|d| !d.is_empty()) {
        parts.push(d);
    }
    if let Some((_, h)) = HELP.iter().find(|(k, _)| *k == effect) {
        parts.push(h);
    }
    parts.join("\n\n")
}

// ---- release note changes ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Fixed,
    Added,
    Changed,
    Inside,
}

impl ChangeKind {
    pub fn id(self) -> &'static str {
        match self {
            ChangeKind::Fixed => "fixed",
            ChangeKind::Added => "added",
            ChangeKind::Changed => "changed",
            ChangeKind::Inside => "inside",
        }
    }

    /// The label shown for each kind of change.
    pub fn label(self) -> &'static str {
        match self {
            ChangeKind::Fixed => "Fixed",
            ChangeKind::Added => "New",
            ChangeKind::Changed => "Changed",
            ChangeKind::Inside => "Under the hood",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub kind: ChangeKind,
    pub text: String,
}

fn kind_of(heading: &str) -> ChangeKind {
    let h = heading.to_lowercase();
    if h.starts_with("fix") {
        ChangeKind::Fixed
    } else if h.starts_with("add") || h.starts_with("new") {
        ChangeKind::Added
    } else if h.starts_with("inside") || h.starts_with("under") {
        ChangeKind::Inside
    } else {
        ChangeKind::Changed
    }
}

/// A line end as a JavaScript `.` sees it.
fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `^#{2,6}\s*(.+?)\s*$`: the heading text, or None when the line is not a heading.
fn heading_text(raw: &str) -> Option<String> {
    let c: Vec<char> = raw.chars().collect();
    let hashes = c.iter().take_while(|&&x| x == '#').count();
    let mut k = hashes.min(6);
    while k >= 2 {
        let rest = &c[k..];
        let ws = rest.iter().take_while(|&&x| is_js_space(x)).count();
        let body = &rest[ws..];
        if !body.is_empty() {
            let end = body
                .iter()
                .rposition(|&x| !is_js_space(x))
                .map_or(0, |p| p + 1);
            let text = &body[..end];
            if text.iter().any(|&x| is_line_end(x)) {
                return None;
            }
            return Some(text.iter().collect());
        }
        // Only white space is left. The lazy text takes the last white space that is not a line end.
        if let Some(j) = (0..ws).rev().find(|&j| !is_line_end(rest[j])) {
            return Some(rest[j].to_string());
        }
        // Otherwise a hash goes back to the text.
        k -= 1;
    }
    None
}

/// `^\s*[-*]\s+(.*)$`: the bullet's text, or None.
fn bullet_text(raw: &str) -> Option<String> {
    let c: Vec<char> = raw.chars().collect();
    let lead = c.iter().take_while(|&&x| is_js_space(x)).count();
    if !matches!(c.get(lead), Some('-') | Some('*')) {
        return None;
    }
    let after = &c[lead + 1..];
    let ws = after.iter().take_while(|&&x| is_js_space(x)).count();
    if ws == 0 {
        return None;
    }
    let rest = &after[ws..];
    if rest.iter().any(|&x| is_line_end(x)) {
        return None;
    }
    Some(rest.iter().collect())
}

/// The changes in release notes, one per bullet, each tagged by the section it sits under.
pub fn parse_changes(md: Option<&str>) -> Vec<Change> {
    let Some(md) = md.filter(|m| !m.is_empty()) else {
        return Vec::new();
    };
    let mut out: Vec<Change> = Vec::new();
    let mut kind = ChangeKind::Changed;
    let mut open = false;
    for raw in md.replace("\r\n", "\n").split('\n') {
        if let Some(h) = heading_text(raw) {
            kind = kind_of(&h);
            open = false;
            continue;
        }
        if let Some(b) = bullet_text(raw) {
            out.push(Change {
                kind,
                text: plain_notes(&b),
            });
            open = true;
        } else if js_trim(raw).is_empty() {
            open = false;
        } else if open && raw.chars().next().is_some_and(is_js_space) && !out.is_empty() {
            let add = plain_notes(raw);
            let last = out.last_mut().unwrap();
            last.text = format!("{} {}", last.text, add);
        } else {
            open = false;
        }
    }
    out
}

// ---- platform names ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
    Macos,
}

impl Platform {
    pub fn id(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::Linux => "linux",
            Platform::Macos => "macos",
        }
    }
}

pub fn detect_platform(user_agent: &str) -> Platform {
    let ua = user_agent.to_lowercase();
    if ua.contains("windows") {
        Platform::Windows
    } else if ua.contains("mac os x") || ua.contains("macintosh") {
        Platform::Macos
    } else {
        Platform::Linux
    }
}

/// What users call the system file browser.
pub fn file_manager_name(p: Platform) -> &'static str {
    match p {
        Platform::Windows => "File Explorer",
        Platform::Macos => "Finder",
        Platform::Linux => "your file manager",
    }
}

/// Menu label for opening a file's folder with the file selected.
pub fn reveal_label(p: Platform) -> &'static str {
    match p {
        Platform::Windows => "Show in Explorer",
        Platform::Macos => "Reveal in Finder",
        Platform::Linux => "Show in File Manager",
    }
}

/// Whether two paths that differ only in letter case are the same file.
pub fn paths_ignore_case(p: Platform) -> bool {
    p != Platform::Linux
}

// ---- theme file ----

pub const THEME_FILE_FORMAT: &str = "altaudio.theme";

/// The colors a person can pick, in the order the Appearance page keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppColors {
    pub wave: String,
    pub playhead: String,
    pub accent: String,
    pub lane_selected: String,
    pub editor_bg: String,
    pub selection_bg: String,
    pub selection_wave: String,
    pub spectrum_low: String,
    pub spectrum_high: String,
    pub spectrum_scheme: String,
    pub phase_low: String,
    pub phase_high: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeFile {
    /// "dark", "light" or "classic".
    pub base: String,
    pub colors: AppColors,
}

/// The text of a theme file. Keys keep this order, the same as the JavaScript writer's.
pub fn theme_to_text(base: &str, colors: &AppColors) -> String {
    #[derive(serde::Serialize)]
    struct File<'a> {
        format: &'a str,
        schema_version: u32,
        base: &'a str,
        colors: &'a AppColors,
    }
    serde_json::to_string_pretty(&File {
        format: THEME_FILE_FORMAT,
        schema_version: 1,
        base,
        colors,
    })
    .unwrap()
}

fn hex_color(v: Option<&Value>) -> String {
    match v.and_then(Value::as_str) {
        Some(s)
            if s.len() == 7
                && s.starts_with('#')
                && s[1..].chars().all(|c| c.is_ascii_hexdigit()) =>
        {
            s.to_lowercase()
        }
        _ => String::new(),
    }
}

/// Reads a theme file's text. Returns None when it is not a theme file.
pub fn theme_from_text(text: &str) -> Option<ThemeFile> {
    let v: Value = serde_json::from_str(text).ok()?;
    let r = v.as_object()?;
    if r.get("format").and_then(Value::as_str) != Some(THEME_FILE_FORMAT) {
        return None;
    }
    let base = match r.get("base").and_then(Value::as_str) {
        Some("light") => "light",
        Some("classic") => "classic",
        _ => "dark",
    };
    let empty = Map::new();
    let c = r.get("colors").and_then(Value::as_object).unwrap_or(&empty);
    let scheme = match c.get("spectrumScheme").and_then(Value::as_str) {
        Some(s @ ("" | "aae" | "classic")) => s.to_string(),
        _ => String::new(),
    };
    let h = |k: &str| hex_color(c.get(k));
    Some(ThemeFile {
        base: base.into(),
        colors: AppColors {
            wave: h("wave"),
            playhead: h("playhead"),
            accent: h("accent"),
            lane_selected: h("laneSelected"),
            editor_bg: h("editorBg"),
            selection_bg: h("selectionBg"),
            selection_wave: h("selectionWave"),
            spectrum_low: h("spectrumLow"),
            spectrum_high: h("spectrumHigh"),
            spectrum_scheme: scheme,
            phase_low: h("phaseLow"),
            phase_high: h("phaseHigh"),
        },
    })
}

// ---- Amp Model summary ----

#[derive(Clone, Debug, PartialEq)]
pub struct AmpModel {
    pub name: String,
    pub kind: String,
    pub rate: Option<f64>,
    pub gear: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AmpIr {
    pub name: String,
    pub rate: f64,
    pub ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AmpSummary {
    pub model: Option<AmpModel>,
    pub ir: Option<AmpIr>,
    /// Why a loaded capture will not play, if it will not.
    pub problem: Option<String>,
}

const PLAYS: [&str; 4] = ["WaveNet", "LSTM", "SlimmableContainer", "Container"];

/// JavaScript truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// What an Amp Model slot holds, for its window.
pub fn amp_summary(data: Option<&str>) -> AmpSummary {
    let mut sum = AmpSummary::default();
    let Some(data) = data.filter(|d| !d.is_empty()) else {
        return sum;
    };
    let unreadable = || Some("The amp's saved data could not be read.".to_string());
    let Ok(d) = serde_json::from_str::<Value>(data) else {
        sum.problem = unreadable();
        return sum;
    };
    if d.is_null() {
        sum.problem = unreadable();
        return sum;
    }
    let empty = Map::new();
    let top = d.as_object().unwrap_or(&empty);
    if let Some(model) = top.get("model").filter(|m| truthy(m)) {
        let mo = model.as_object().unwrap_or(&empty);
        let meta = mo
            .get("metadata")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let text = |k: &str| {
            meta.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let model_name = top
            .get("model_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let gear = [text("gear_make"), text("gear_model")]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let arch = mo
            .get("architecture")
            .and_then(Value::as_str)
            .unwrap_or("Unknown");
        let kind = if arch == "SlimmableContainer" || arch == "Container" {
            "WaveNet (sized)".to_string()
        } else {
            arch.to_string()
        };
        let by = text("modeled_by");
        let name = if !text("name").is_empty() {
            text("name")
        } else if !model_name.is_empty() {
            model_name.clone()
        } else {
            "Capture".to_string()
        };
        let by_note = if by.is_empty() {
            String::new()
        } else {
            format!("captured by {by}")
        };
        let detail = [model_name, gear.clone(), by_note]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        sum.model = Some(AmpModel {
            name,
            kind: kind.clone(),
            rate: mo.get("sample_rate").and_then(Value::as_f64),
            gear,
            detail,
        });
        if !PLAYS.contains(&arch) {
            sum.problem = Some(format!(
                "{kind} captures are not supported yet, so sound passes through without the amp. WaveNet and LSTM captures play."
            ));
        }
    }
    if let Some(ir) = top.get("ir").and_then(Value::as_object) {
        if let Some(rate) = ir.get("rate").filter(|r| truthy(r)).and_then(Value::as_f64) {
            let name = ir
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("Cabinet")
                .to_string();
            let n = ir
                .get("samples")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            sum.ir = Some(AmpIr {
                name,
                rate,
                ms: js_round((n as f64 / rate) * 1000.0),
            });
        }
    }
    sum
}
