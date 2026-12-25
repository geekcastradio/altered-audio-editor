// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What an assistant may read, once the person turns reading on in Settings, MCP and Tools.
//! Every answer is plain JSON built from the open session; nothing here changes anything.
//! Times are in seconds. Lists are cut at `LIMIT` rows and say so. The Rust copy of
//! `answerRead` in `src/app/assistant/read-tools.ts`, tested against
//! `shared-fixtures/assistant-read.json`, so the bridge to an assistant can answer without the
//! web view. The session is read as JSON in the shape the interface holds it.
//!
//! `get_loudness` needs a measurement of the audio and is not answered here; this module only
//! checks its clip id and then reports that the measurement answers it.

use crate::clip_math::{clip_length, ClipSpan};
use crate::js_compat::js_round;
use serde_json::{json, Map, Value};

/// Lists are cut at this many rows.
pub const LIMIT: usize = 500;

const NO_SESSION: &str = "No session is open.";

/// What the history panel holds.
pub struct History {
    pub base_label: String,
    pub entries: Vec<String>,
    pub position: usize,
}

/// What the tools look at.
pub struct ReadView<'a> {
    pub session: Option<&'a Value>,
    /// The playhead, in session samples.
    pub playhead: f64,
    pub selected_clips: Vec<String>,
    pub selected_track: Option<String>,
    pub selected_markers: Vec<String>,
    pub history: History,
    /// Every menu command: id and menu path.
    pub actions: Vec<(String, String)>,
}

fn round(n: f64, places: i32) -> f64 {
    let f = 10f64.powi(places);
    js_round(n * f) / f
}

fn seconds_of(samples: f64, rate: f64) -> f64 {
    if rate > 0.0 {
        round(samples / rate, 3)
    } else {
        0.0
    }
}

fn pick(rows: Vec<Value>) -> (Vec<Value>, bool, usize) {
    let total = rows.len();
    let truncated = total > LIMIT;
    (rows.into_iter().take(LIMIT).collect(), truncated, total)
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

fn media_of<'a>(doc: &'a Value, id: &Value) -> Option<&'a Value> {
    list(doc, "media").iter().find(|m| m["id"] == *id)
}

fn length_of(clip: &Value, media: Option<&Value>, rate: f64) -> f64 {
    let span = ClipSpan {
        start: num(&clip["start"]),
        source_in: num(&clip["source_in"]),
        source_out: num(&clip["source_out"]),
        looped: clip["looped"]
            .is_object()
            .then(|| num(&clip["looped"]["length"])),
        stretch: clip["stretch"]["ratio"]
            .as_f64()
            .filter(|_| clip["stretch"].is_object()),
    };
    clip_length(&span, media.and_then(|m| m["sample_rate"].as_f64()), rate)
}

fn session_length(doc: &Value, rate: f64) -> f64 {
    let mut end = 0f64;
    for t in list(doc, "tracks") {
        for c in list(t, "clips") {
            let media = media_of(doc, &c["media_id"]);
            end = end.max(num(&c["start"]) + length_of(c, media, rate));
        }
    }
    end
}

fn track_ids(doc: &Value, key: &str) -> Vec<String> {
    let q = crate::js_compat::js_trim(key).to_lowercase();
    list(doc, "tracks")
        .iter()
        .filter(|t| {
            t["id"].as_str() == Some(key)
                || t["name"].as_str().is_some_and(|n| n.to_lowercase() == q)
        })
        .filter_map(|t| t["id"].as_str().map(str::to_string))
        .collect()
}

/// The file name part of a path, split at either kind of slash.
fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Copies the keys of `from` that are present, so an absent value stays absent.
fn with(mut m: Map<String, Value>, key: &str, v: &Value) -> Map<String, Value> {
    if !v.is_null() {
        m.insert(key.to_string(), v.clone());
    }
    m
}

/// Answers one read tool. `Err` holds words an assistant can pass on.
pub fn answer_read(method: &str, params: &Value, view: &ReadView) -> Result<Value, String> {
    match method {
        "list_actions" => {
            let rows = view
                .actions
                .iter()
                .map(|(id, path)| json!({ "id": id, "menu": path }))
                .collect();
            let (rows, truncated, total) = pick(rows);
            return Ok(json!({ "total": total, "truncated": truncated, "actions": rows }));
        }
        "get_history" => {
            let h = &view.history;
            let rows = h
                .entries
                .iter()
                .enumerate()
                .map(|(i, label)| json!({ "step": i + 1, "label": label, "applied": i < h.position }))
                .collect();
            let (rows, truncated, total) = pick(rows);
            return Ok(json!({
                "start": h.base_label, "applied": h.position, "total": total,
                "truncated": truncated, "entries": rows
            }));
        }
        _ => {}
    }

    let doc = view.session.ok_or_else(|| NO_SESSION.to_string())?;
    let rate = num(&doc["sample_rate"]);

    match method {
        "get_session" => Ok(json!({
            "name": doc["name"],
            "sampleRate": rate,
            "bitDepth": doc["bit_depth"],
            "lengthSeconds": seconds_of(session_length(doc, rate), rate),
            "trackCount": list(doc, "tracks").len(),
            "busCount": list(doc, "buses").len(),
            "markerCount": list(doc, "markers").len(),
            "hasVideo": !doc["video"].is_null() && doc["video"] != json!(false),
            "loudnessTarget": doc["loudness_target"],
            "tracks": list(doc, "tracks").iter().map(|t| json!({
                "id": t["id"], "name": t["name"],
                "clips": list(t, "clips").len()
            })).collect::<Vec<_>>(),
        })),
        "get_tracks" => {
            let rows = list(doc, "tracks")
                .iter()
                .map(|t| {
                    json!({
                        "id": t["id"], "name": t["name"], "role": t["role"],
                        "channels": t["channels"],
                        "volumeDb": round(num(&t["volume_db"]), 2),
                        "pan": round(num(&t["pan"]) / 100.0, 2),
                        "muted": t["muted"], "solo": t["solo"], "armed": t["record_armed"],
                        "clips": list(t, "clips").len()
                    })
                })
                .collect();
            let (rows, truncated, total) = pick(rows);
            Ok(json!({ "total": total, "truncated": truncated, "tracks": rows }))
        }
        "get_clips" => {
            let want = params["track"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(|k| (k, track_ids(doc, k)));
            if let Some((key, ids)) = &want {
                if ids.is_empty() {
                    return Err(format!("No track is named or numbered {key}."));
                }
            }
            let from = params["from"].as_f64().unwrap_or(f64::NEG_INFINITY);
            let to = params["to"].as_f64().unwrap_or(f64::INFINITY);
            let mut out = Vec::new();
            for t in list(doc, "tracks") {
                if let Some((_, ids)) = &want {
                    if !t["id"]
                        .as_str()
                        .is_some_and(|id| ids.iter().any(|w| w == id))
                    {
                        continue;
                    }
                }
                for c in list(t, "clips") {
                    let media = media_of(doc, &c["media_id"]);
                    let start = num(&c["start"]) / rate;
                    let len = length_of(c, media, rate) / rate;
                    if start + len < from || start > to {
                        continue;
                    }
                    let mut row = Map::new();
                    row = with(row, "id", &c["id"]);
                    row = with(row, "track", &t["name"]);
                    row = with(row, "trackId", &t["id"]);
                    row = with(row, "name", &c["name"]);
                    row.insert("startSeconds".into(), json!(round(start, 3)));
                    row.insert("lengthSeconds".into(), json!(round(len, 3)));
                    row.insert(
                        "file".into(),
                        media
                            .and_then(|m| m["path"].as_str())
                            .map_or(Value::Null, |p| json!(file_name(p))),
                    );
                    row.insert("gainDb".into(), json!(round(num(&c["gain_db"]), 2)));
                    row = with(row, "muted", &c["muted"]);
                    row.insert("audioType".into(), c["audio_type"].clone());
                    out.push(Value::Object(row));
                }
            }
            let (rows, truncated, total) = pick(out);
            Ok(json!({ "total": total, "truncated": truncated, "clips": rows }))
        }
        "get_markers" => {
            let rows = list(doc, "markers")
                .iter()
                .map(|m| {
                    json!({
                        "id": m["id"], "name": m["name"], "kind": m["kind"],
                        "timeSeconds": seconds_of(num(&m["position"]), rate),
                        "lengthSeconds": seconds_of(num(&m["duration"]), rate),
                        "notes": m["description"]
                    })
                })
                .collect();
            let (rows, truncated, total) = pick(rows);
            Ok(json!({ "total": total, "truncated": truncated, "markers": rows }))
        }
        "get_selection_and_playhead" => {
            let sel = &doc["view"]["selection"];
            Ok(json!({
                "playheadSeconds": seconds_of(view.playhead, rate),
                "timeSelection": if sel.is_object() { json!({
                    "startSeconds": seconds_of(num(&sel["start"]), rate),
                    "endSeconds": seconds_of(num(&sel["end"]), rate),
                }) } else { Value::Null },
                "selectedClips": view.selected_clips,
                "selectedTrack": view.selected_track,
                "selectedMarkers": view.selected_markers,
            }))
        }
        "get_loudness" => {
            if let Some(id) = params["clip"].as_str().filter(|s| !s.is_empty()) {
                let found = list(doc, "tracks").iter().any(|t| {
                    list(t, "clips")
                        .iter()
                        .any(|c| c["id"].as_str() == Some(id))
                });
                if !found {
                    return Err(format!("No clip has the id {id}."));
                }
            }
            Err("get_loudness is answered by the measurement, not by this module.".to_string())
        }
        _ => Err(format!("The editor does not know the tool {method}.")),
    }
}
