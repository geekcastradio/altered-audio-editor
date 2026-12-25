// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What an assistant may change, once the person turns changes on in Settings, MCP and Tools:
//! markers and track mix controls. Every call is one edit labelled "Assistant: ..." in History, so
//! one Undo takes it back. Nothing here runs while a recording is going. Times are in seconds. The
//! Rust copy of `src/app/assistant/change-tools.ts`: it checks a call and says which edit to make,
//! and the interface makes it.

use serde_json::{json, Map, Value};

use crate::js_compat::js_round;

/// The names the companion offers, in the order it lists them.
pub const CHANGE_TOOLS: [&str; 4] = [
    "add_marker",
    "update_marker",
    "remove_markers",
    "update_track",
];

const NAME_MAX: usize = 200;
const NOTES_MAX: usize = 2000;
const IDS_MAX: usize = 100;
/// The mixer fader range, so an assistant cannot set a gain the fader cannot show.
const DB: (f64, f64) = (-60.0, 12.0);

/// An edit an assistant asked for, and what to answer once it is made.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub label: String,
    pub op: Value,
    pub answer: Value,
}

fn seconds(v: &Value, what: &str) -> Result<f64, String> {
    v.as_f64()
        .filter(|s| s.is_finite() && *s >= 0.0)
        .ok_or_else(|| format!("{what} must be a number of seconds, zero or more."))
}

fn text<'a>(v: &'a Value, what: &str, max: usize) -> Result<&'a str, String> {
    let s = v.as_str().ok_or_else(|| format!("{what} must be text."))?;
    // Counted as the interface counts, in UTF-16 units.
    if s.encode_utf16().count() > max {
        return Err(format!("{what} can be at most {max} characters."));
    }
    Ok(s)
}

fn flag(v: &Value, what: &str) -> Result<bool, String> {
    v.as_bool()
        .ok_or_else(|| format!("{what} must be true or false."))
}

fn within(v: &Value, range: (f64, f64), why: &str) -> Result<f64, String> {
    v.as_f64()
        .filter(|n| (range.0..=range.1).contains(n))
        .ok_or_else(|| why.to_string())
}

fn find<'a>(doc: &'a Value, id: &Value) -> Result<&'a Value, String> {
    let id = id
        .as_str()
        .ok_or("A marker id is needed. Use get_markers to see them.")?;
    let mut all = doc["markers"].as_array().into_iter().flatten();
    all.find(|m| m["id"] == id)
        .ok_or_else(|| format!("No marker has the id {id}."))
}

/// What of `params` was given.
fn given<'a>(params: &'a Value, key: &str) -> Option<&'a Value> {
    params.get(key)
}

/// Checks one change tool's call. `Err` holds words an assistant can pass on.
pub fn plan_change(
    method: &str,
    params: &Value,
    doc: Option<&Value>,
    playhead: f64,
    recording: bool,
    new_id: &str,
) -> Result<Change, String> {
    if !CHANGE_TOOLS.contains(&method) {
        return Err(format!("The editor has no change tool named {method}."));
    }
    let doc = doc.ok_or("No session is open.")?;
    if recording {
        return Err("A recording is running, so changes wait until it stops.".into());
    }
    let rate = doc["sample_rate"].as_f64().unwrap_or(48_000.0);
    let samples = |s: f64| js_round(s * rate);
    match method {
        "add_marker" => {
            let at = match given(params, "timeSeconds") {
                Some(v) => samples(seconds(v, "timeSeconds")?),
                None => playhead,
            };
            let long = match given(params, "lengthSeconds") {
                Some(v) => samples(seconds(v, "lengthSeconds")?),
                None => 0.0,
            };
            let kind = given(params, "kind").map_or(Some("cue"), Value::as_str);
            let kind = kind
                .filter(|k| ["cue", "chapter"].contains(k))
                .ok_or("kind must be one of: cue, chapter.")?;
            let count = doc["markers"].as_array().map_or(0, Vec::len);
            let name = match given(params, "name") {
                Some(v) => text(v, "name", NAME_MAX)?.to_string(),
                None => format!("Marker {}", count + 1),
            };
            let notes = match given(params, "notes") {
                Some(v) => text(v, "notes", NOTES_MAX)?,
                None => "",
            };
            let marker = json!({
                "id": new_id, "name": name, "kind": kind, "position": at, "duration": long,
                "description": notes, "chapter": null, "contracted_duration": null,
            });
            Ok(Change {
                label: "Assistant: Add Marker".into(),
                op: json!({ "op": "add_markers", "markers": [marker] }),
                answer: json!({ "id": new_id, "name": name, "timeSeconds": at / rate }),
            })
        }
        "update_marker" => {
            let id = &find(doc, &params["id"])?["id"];
            let mut c = Map::new();
            if let Some(v) = given(params, "name") {
                c.insert("name".into(), json!(text(v, "name", NAME_MAX)?));
            }
            for (from, to) in [("timeSeconds", "position"), ("lengthSeconds", "duration")] {
                if let Some(v) = given(params, from) {
                    c.insert(to.into(), json!(samples(seconds(v, from)?)));
                }
            }
            if let Some(v) = given(params, "notes") {
                c.insert("description".into(), json!(text(v, "notes", NOTES_MAX)?));
            }
            if c.is_empty() {
                return Err(
                    "Nothing to change. Give a name, timeSeconds, lengthSeconds or notes.".into(),
                );
            }
            let changed: Vec<String> = c.keys().cloned().collect();
            c.insert("id".into(), id.clone());
            Ok(Change {
                label: "Assistant: Edit Marker".into(),
                op: json!({ "op": "set_markers", "changes": [c] }),
                answer: json!({ "id": id, "changed": changed }),
            })
        }
        "update_track" => {
            let id = params["id"]
                .as_str()
                .ok_or("A track id is needed. Use get_tracks to see them.")?;
            let mut all = doc["tracks"].as_array().into_iter().flatten();
            if !all.any(|t| t["id"] == id) {
                return Err(format!("No track has the id {id}."));
            }
            let mut c = Map::new();
            if let Some(v) = given(params, "name") {
                c.insert("name".into(), json!(text(v, "name", NAME_MAX)?));
            }
            for key in ["muted", "solo"] {
                if let Some(v) = given(params, key) {
                    c.insert(key.into(), json!(flag(v, key)?));
                }
            }
            if let Some(v) = given(params, "volumeDb") {
                let why = format!("volumeDb must be a number from {} to {}.", DB.0, DB.1);
                c.insert("volume_db".into(), json!(within(v, DB, &why)?));
            }
            if let Some(v) = given(params, "pan") {
                let why = "pan must be a number from -1 (left) to 1 (right).";
                // The session counts pan from -100 to 100.
                let pan = within(v, (-1.0, 1.0), why)?;
                c.insert("pan".into(), json!(pan * 100.0));
            }
            if c.is_empty() {
                return Err("Nothing to change. Give a name, muted, solo, volumeDb or pan.".into());
            }
            let changed: Vec<String> = c.keys().cloned().collect();
            Ok(Change {
                label: "Assistant: Edit Track".into(),
                op: json!({ "op": "set_track", "id": id, "changes": c }),
                answer: json!({ "id": id, "changed": changed }),
            })
        }
        _ => {
            let ids = params["ids"]
                .as_array()
                .filter(|l| !l.is_empty() && l.len() <= IDS_MAX)
                .ok_or_else(|| format!("ids must list 1 to {IDS_MAX} marker ids."))?;
            let found: Vec<&Value> = ids
                .iter()
                .map(|id| find(doc, id).map(|m| &m["id"]))
                .collect::<Result<_, _>>()?;
            let n = found.len();
            Ok(Change {
                label: match n {
                    1 => "Assistant: Remove Marker".into(),
                    n => format!("Assistant: Remove {n} Markers"),
                },
                op: json!({ "op": "remove_markers", "ids": found }),
                answer: json!({ "removed": n }),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Value {
        json!({
            "name": "Episode 12", "sample_rate": 48_000,
            "markers": [
                { "id": "k1", "name": "Intro", "kind": "chapter", "position": 48_000 },
                { "id": "k2", "name": "Outro", "kind": "cue", "position": 96_000 },
            ],
            "tracks": [{ "id": "t1", "name": "Host" }],
        })
    }

    fn plan(method: &str, params: Value) -> Result<Change, String> {
        plan_change(method, &params, Some(&doc()), 24_000.0, false, "new1")
    }

    #[test]
    fn markers_are_added_edited_and_removed() {
        let c = plan("add_marker", json!({ "name": "Ad break" })).unwrap();
        assert_eq!(c.label, "Assistant: Add Marker");
        assert_eq!(
            c.answer,
            json!({ "id": "new1", "name": "Ad break", "timeSeconds": 0.5 })
        );
        assert_eq!(c.op["markers"][0]["position"], 24_000.0);
        let c = plan(
            "add_marker",
            json!({ "timeSeconds": 2, "lengthSeconds": 1.5, "kind": "chapter", "notes": "Cold open" }),
        );
        let m = c.unwrap().op["markers"][0].clone();
        assert_eq!(
            (&m["position"], &m["duration"]),
            (&json!(96_000.0), &json!(72_000.0))
        );
        assert_eq!(
            (&m["name"], &m["description"]),
            (&json!("Marker 3"), &json!("Cold open"))
        );
        let c = plan(
            "update_marker",
            json!({ "id": "k1", "name": "Welcome", "timeSeconds": 3 }),
        )
        .unwrap();
        assert_eq!(
            c.answer,
            json!({ "id": "k1", "changed": ["name", "position"] })
        );
        let c = plan("remove_markers", json!({ "ids": ["k1", "k2"] })).unwrap();
        assert_eq!(c.label, "Assistant: Remove 2 Markers");
        assert_eq!(c.op, json!({ "op": "remove_markers", "ids": ["k1", "k2"] }));
    }

    #[test]
    fn a_track_is_changed_in_the_sessions_own_units() {
        let c = plan(
            "update_track",
            json!({ "id": "t1", "muted": true, "volumeDb": -6, "pan": -0.5, "name": "Steve" }),
        )
        .unwrap();
        let want = json!({ "name": "Steve", "muted": true, "volume_db": -6.0, "pan": -50.0 });
        assert_eq!(c.op["changes"], want);
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for (method, params, why) in [
            ("add_marker", json!({ "timeSeconds": -1 }), "seconds"),
            ("add_marker", json!({ "kind": "ad_slot" }), "kind"),
            ("add_marker", json!({ "name": "x".repeat(201) }), "200"),
            (
                "update_marker",
                json!({ "id": "nope", "name": "a" }),
                "No marker",
            ),
            ("update_marker", json!({ "id": "k1" }), "Nothing to change"),
            ("remove_markers", json!({ "ids": [] }), "ids"),
            (
                "remove_markers",
                json!({ "ids": ["k1", "nope"] }),
                "No marker",
            ),
            ("delete_clips", json!({}), "no change tool"),
            ("update_track", json!({}), "track id"),
            (
                "update_track",
                json!({ "id": "nope", "muted": true }),
                "No track",
            ),
            ("update_track", json!({ "id": "t1" }), "Nothing to change"),
            (
                "update_track",
                json!({ "id": "t1", "volumeDb": 40 }),
                "volumeDb",
            ),
            ("update_track", json!({ "id": "t1", "pan": 2 }), "pan"),
            (
                "update_track",
                json!({ "id": "t1", "muted": "yes" }),
                "true or false",
            ),
        ] {
            let e = plan(method, params).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        let d = doc();
        let e = plan_change("add_marker", &json!({}), Some(&d), 0.0, true, "x").unwrap_err();
        assert!(e.contains("recording"));
        let e = plan_change("add_marker", &json!({}), None, 0.0, false, "x").unwrap_err();
        assert!(e.contains("No session"));
    }
}
