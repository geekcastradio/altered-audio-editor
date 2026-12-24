// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The swap seam: a way to run the Rust copy of an interface rule from the interface, and to
//! compare it with what the TypeScript just worked out.
//!
//! The interface asks for a mode once (`mode`): `off` (the default; nothing here is ever called),
//! `shadow` (the TypeScript answer is used, the Rust answer is worked out as well and any
//! difference is logged) or `swap` (async callers may use the Rust answer and fall back to the
//! TypeScript when it fails). The mode comes from the choice under Experimental in Settings, or the environment variable `AAE_TWIN_CHECK`:
//! `1` or `shadow`, or `swap`. Anything else, or nothing, is off.
//!
//! `rust_output` answers by rule name with the same JSON the TypeScript returns, so the
//! comparison is plain JSON against JSON. The shapes are checked against the shared fixtures in
//! `tests/twin_check_fixture.rs`.

use crate::assistant_read::{answer_read, History, ReadView};
use crate::marker_attach::{clip_for_marker, AttachClip};
use crate::marker_follow::{follow_markers, FollowMarker, FollowOp};
use crate::network_updates::network_update_notice;
use crate::normalize::{normalize_label, plan_normalize, ChannelLevels, NormalizeKind};
use crate::settings_search::{search_settings, PageText};
use crate::shell_rules::effective_theme;
use crate::stretch_settings::{settings_of, AdvancedIn, StretchIn};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// How the swap seam runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Shadow,
    Swap,
}

impl Mode {
    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Shadow => "shadow",
            Self::Swap => "swap",
        }
    }
}

/// The mode a value of `AAE_TWIN_CHECK` asks for.
pub fn mode_from(value: Option<&str>) -> Mode {
    match value.map(str::trim) {
        Some("1") | Some("shadow") => Mode::Shadow,
        Some("swap") => Mode::Swap,
        _ => Mode::Off,
    }
}

/// The preference the choice under Experimental keeps: `shadow` or `swap`.
pub const PREF_KEY: &str = "experimental.rust-rules";

/// The variable wins when it is set to anything; otherwise the saved preference counts.
pub fn resolve(env: Option<&str>, saved: Option<&str>) -> Mode {
    match env.filter(|v| !v.trim().is_empty()) {
        Some(v) => mode_from(Some(v)),
        None => mode_from(saved),
    }
}

/// The mode this run is in. The saved preference is read once, so a change applies from the next
/// start, the same as the interface asking once.
pub fn mode() -> Mode {
    static SAVED: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let saved = SAVED.get_or_init(|| {
        let dir = crate::ui_switch::settings_dir()?;
        crate::session::preferences::load_preferences(&dir)
            .get(PREF_KEY)
            .and_then(|v| v.as_str())
            .map(str::to_string)
    });
    resolve(
        std::env::var("AAE_TWIN_CHECK").ok().as_deref(),
        saved.as_deref(),
    )
}

/// The rules the seam can answer.
pub const NAMES: [&str; 9] = [
    "normalize.plan",
    "normalize.label",
    "settings.search",
    "network.notice",
    "stretch.settings",
    "marker.follow",
    "marker.attach",
    "theme.effective",
    "assistant.read",
];

fn num_pair(v: &Value) -> [Option<f64>; 2] {
    [v[0].as_f64(), v[1].as_f64()]
}

fn levels(v: &Value) -> ChannelLevels {
    ChannelLevels {
        peak: num_pair(&v["peak"]),
        rms: num_pair(&v["rms"]),
        lufs: num_pair(&v["lufs"]),
        peak_both: v["peakBoth"].as_f64(),
        rms_both: v["rmsBoth"].as_f64(),
        lufs_both: v["lufsBoth"].as_f64(),
    }
}

fn kind(v: &Value) -> Result<NormalizeKind, String> {
    v.as_str()
        .and_then(NormalizeKind::from_id)
        .ok_or_else(|| format!("Unknown Normalize kind: {v}"))
}

fn text(v: &Value, what: &str) -> Result<String, String> {
    v.as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("Missing {what}"))
}

fn stretch(v: &Value) -> Option<StretchIn> {
    v.is_object().then(|| {
        let a = &v["advanced"];
        StretchIn {
            ratio: v["ratio"].as_f64().unwrap_or(1.0),
            keep_pitch: v["keep_pitch"].as_bool().unwrap_or(true),
            pitch: v["pitch"].as_f64(),
            polyphonic: v["polyphonic"].as_bool(),
            rendered: v["rendered"].as_bool(),
            advanced: a.is_object().then(|| AdvancedIn {
                window_ms: a["window_ms"].as_f64(),
                transient_sensitivity: a["transient_sensitivity"].as_f64(),
                preserve_formants: a["preserve_formants"].as_bool(),
                high_precision: a["high_precision"].as_bool(),
            }),
        }
    })
}

/// The parts of an edit the marker follow rule reads, from the edit as the interface holds it.
fn follow_op(v: &Value) -> FollowOp {
    let changes = |key: &str| -> Vec<(String, Option<f64>)> {
        v["changes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|c| Some((c["id"].as_str()?.to_string(), c[key].as_f64())))
                    .collect()
            })
            .unwrap_or_default()
    };
    match v["op"].as_str() {
        Some("set_clips") => FollowOp::SetClips(changes("start")),
        Some("set_markers") => FollowOp::SetMarkers(changes("position")),
        Some("batch") => FollowOp::Batch(
            v["ops"]
                .as_array()
                .map(|a| a.iter().map(follow_op).collect())
                .unwrap_or_default(),
        ),
        _ => FollowOp::Other,
    }
}

/// What the Rust rule `name` gives for `input`, as the JSON the TypeScript returns.
pub fn rust_output(name: &str, input: &Value) -> Result<Value, String> {
    match name {
        "normalize.plan" => {
            let r = plan_normalize(
                &levels(&input["l"]),
                kind(&input["kind"])?,
                // JSON has no NaN: a target that is not a number arrives as null, and the rule
                // refuses it the same way the TypeScript does.
                input["target"].as_f64().unwrap_or(f64::NAN),
                input["pc"].as_bool().unwrap_or(false),
            );
            Ok(match r {
                Ok(p) => json!({ "ok": true, "plan": {
                    "gains": p.gains, "perChannel": p.per_channel, "peakAfter": p.peak_after } }),
                Err(reason) => json!({ "ok": false, "reason": reason }),
            })
        }
        "normalize.label" => Ok(json!(normalize_label(
            kind(&input["kind"])?,
            input["target"].as_f64().ok_or("Missing target")?,
            input["pc"].as_bool().unwrap_or(false),
        ))),
        "settings.search" => {
            let index: Vec<PageText> = input["index"]
                .as_array()
                .ok_or("Missing index")?
                .iter()
                .map(|p| {
                    Ok(PageText {
                        page: text(&p["page"], "page")?,
                        text: text(&p["text"], "text")?,
                    })
                })
                .collect::<Result<_, String>>()?;
            let hits = search_settings(&index, &text(&input["query"], "query")?);
            Ok(Value::Array(
                hits.into_iter()
                    .map(|h| json!({ "page": h.page, "snippet": h.snippet }))
                    .collect(),
            ))
        }
        "network.notice" => {
            let counts: Vec<(String, usize)> = input["counts"]
                .as_array()
                .ok_or("Missing counts")?
                .iter()
                .map(|c| {
                    Ok((
                        text(&c["name"], "name")?,
                        c["count"].as_u64().ok_or("Missing count")? as usize,
                    ))
                })
                .collect::<Result<_, String>>()?;
            Ok(network_update_notice(&counts).map_or(Value::Null, Value::String))
        }
        "stretch.settings" => {
            let s = settings_of(
                input["looped"].as_bool().unwrap_or(false),
                stretch(&input["stretch"]).as_ref(),
            );
            Ok(json!({
                "mode": s.mode.id(), "type": s.kind.id(), "percent": s.percent, "pitch": s.pitch,
                "advanced": {
                    "window_ms": s.advanced.window_ms,
                    "transient_sensitivity": s.advanced.transient_sensitivity,
                    "preserve_formants": s.advanced.preserve_formants,
                    "high_precision": s.advanced.high_precision,
                }
            }))
        }
        "marker.follow" => {
            let starts: HashMap<String, f64> = input["starts"]
                .as_array()
                .ok_or("Missing starts")?
                .iter()
                .filter_map(|p| Some((p[0].as_str()?.to_string(), p[1].as_f64()?)))
                .collect();
            let markers: Vec<FollowMarker> = input["markers"]
                .as_array()
                .ok_or("Missing markers")?
                .iter()
                .map(|m| {
                    Ok(FollowMarker {
                        id: text(&m["id"], "marker id")?,
                        clip_id: m["clip_id"].as_str().map(str::to_string),
                        position: m["position"].as_f64().ok_or("Missing position")?,
                    })
                })
                .collect::<Result<_, String>>()?;
            Ok(
                follow_markers(&starts, &markers, &follow_op(&input["op"])).map_or(
                    Value::Null,
                    |moves| {
                        Value::Array(
                            moves
                                .into_iter()
                                .map(|m| json!({ "id": m.id, "position": m.position }))
                                .collect(),
                        )
                    },
                ),
            )
        }
        "marker.attach" => {
            let clips: Vec<AttachClip> = input["clips"]
                .as_array()
                .ok_or("Missing clips")?
                .iter()
                .map(|c| {
                    Ok(AttachClip {
                        id: text(&c["id"], "clip id")?,
                        start: c["start"].as_f64().ok_or("Missing start")?,
                        end: c["end"].as_f64().ok_or("Missing end")?,
                    })
                })
                .collect::<Result<_, String>>()?;
            let preferred: HashSet<String> = input["preferred"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|p| p.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let position = input["position"].as_f64().ok_or("Missing position")?;
            Ok(clip_for_marker(&clips, position, &preferred).map_or(Value::Null, Value::String))
        }
        "assistant.read" => {
            let strings = |v: &Value| -> Vec<String> {
                v.as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let session = input["session"].is_object().then_some(&input["session"]);
            let view = ReadView {
                session,
                playhead: input["playhead"].as_f64().unwrap_or(0.0),
                selected_clips: strings(&input["selectedClips"]),
                selected_track: input["selectedTrack"].as_str().map(str::to_string),
                selected_markers: strings(&input["selectedMarkers"]),
                history: History {
                    base_label: input["history"]["baseLabel"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    entries: input["history"]["entries"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .map(|e| e["label"].as_str().unwrap_or("").to_string())
                                .collect()
                        })
                        .unwrap_or_default(),
                    position: input["history"]["position"].as_u64().unwrap_or(0) as usize,
                },
                actions: input["actions"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|x| {
                                (
                                    x["id"].as_str().unwrap_or("").to_string(),
                                    x["path"].as_str().unwrap_or("").to_string(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            };
            Ok(
                match answer_read(&text(&input["method"], "method")?, &input["params"], &view) {
                    Ok(v) => json!({ "ok": v }),
                    Err(e) => json!({ "error": e }),
                },
            )
        }
        "theme.effective" => Ok(json!(effective_theme(
            &text(&input["choice"], "choice")?,
            input["light"].as_bool().unwrap_or(false),
        ))),
        _ => Err(format!("No Rust copy named {name}")),
    }
}

/// The first difference between the TypeScript answer and the Rust one, as plain text, or
/// `None` when they agree. A missing key counts as null, and numbers agree to 1e-9.
pub fn diff(ts: &Value, rust: &Value) -> Option<String> {
    fn walk(path: &str, a: &Value, b: &Value) -> Option<String> {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64()?, y.as_f64()?);
                (x != y && (x - y).abs() > 1e-9 * x.abs().max(y.abs()).max(1.0))
                    .then(|| format!("{path}: TypeScript {a}, Rust {b}"))
            }
            (Value::Array(x), Value::Array(y)) => {
                if x.len() != y.len() {
                    return Some(format!(
                        "{path}: TypeScript has {} items, Rust has {}",
                        x.len(),
                        y.len()
                    ));
                }
                x.iter()
                    .zip(y)
                    .enumerate()
                    .find_map(|(i, (p, q))| walk(&format!("{path}[{i}]"), p, q))
            }
            (Value::Object(x), Value::Object(y)) => {
                let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
                keys.sort();
                keys.dedup();
                keys.into_iter().find_map(|k| {
                    walk(
                        &format!("{path}.{k}"),
                        x.get(k).unwrap_or(&Value::Null),
                        y.get(k).unwrap_or(&Value::Null),
                    )
                })
            }
            _ => (a != b).then(|| format!("{path}: TypeScript {a}, Rust {b}")),
        }
    }
    walk("", ts, rust)
}

/// Compares the TypeScript answer with the Rust one for `name`. `Ok(None)` is agreement,
/// `Ok(Some(text))` a difference, `Err` a rule the Rust side could not answer.
pub fn compare(name: &str, input: &Value, ts: &Value) -> Result<Option<String>, String> {
    let rust = rust_output(name, input)?;
    Ok(diff(ts, &rust))
}

/// One line for the parity log: when, what, and the input (cut short).
pub fn log_line(when: &str, name: &str, message: &str, input: &Value) -> String {
    let mut shown = input.to_string();
    if shown.chars().count() > 2000 {
        shown = shown.chars().take(2000).collect::<String>() + "...";
    }
    format!("{when} {name}: {message} | input {shown}\n")
}

#[cfg(test)]
mod choice_tests {
    use super::*;

    #[test]
    fn the_variable_wins_over_the_saved_choice() {
        assert_eq!(resolve(None, None), Mode::Off);
        assert_eq!(resolve(None, Some("swap")), Mode::Swap);
        assert_eq!(resolve(Some(""), Some("shadow")), Mode::Shadow);
        assert_eq!(resolve(Some("off"), Some("swap")), Mode::Off);
    }
}
