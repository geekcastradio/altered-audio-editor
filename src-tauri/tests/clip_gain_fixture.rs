// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust clip level and view rules must agree with
//! `shared-fixtures/clip-gain.json`, the same file the TypeScript tests read.

use altered_audio_editor_lib::clip_gain::*;
use altered_audio_editor_lib::clip_layers::{place_in_bands, row_at_y, LayerClip};
use altered_audio_editor_lib::clip_overlap::{overlap_spans, OverlapClip};
use altered_audio_editor_lib::follow_rules::*;
use serde_json::Value;
use std::collections::BTreeMap;

fn fixture() -> Value {
    named("clip-gain.json")
}

fn named(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn i(v: &Value) -> i64 {
    v.as_i64().unwrap()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn gain_box_matches() {
    for c in fixture()["gainBox"].as_array().unwrap() {
        let got = gain_box(f(&c["x0"]), f(&c["x1"]), f(&c["bottom"]), f(&c["top"]));
        match (&c["want"], got) {
            (Value::Null, None) => {}
            (w, Some(g)) if !w.is_null() => {
                assert!(close(g.x, f(&w["x"])) && close(g.y, f(&w["y"])), "{c}");
                assert!(close(g.w, f(&w["w"])) && close(g.h, f(&w["h"])), "{c}");
            }
            _ => panic!("mismatch: {c}"),
        }
    }
}

#[test]
fn drag_gain_matches() {
    for c in fixture()["dragGain"].as_array().unwrap() {
        let got = drag_gain(
            f(&c["start"]),
            f(&c["dx"]),
            f(&c["dy"]),
            c["fine"].as_bool().unwrap(),
        );
        assert!(close(got, f(&c["want"])), "{c}: {got}");
    }
}

#[test]
fn gain_text_matches() {
    for c in fixture()["gainText"].as_array().unwrap() {
        assert_eq!(gain_text(f(&c["db"])), c["want"].as_str().unwrap(), "{c}");
    }
}

fn view(v: &Value) -> ViewDoc {
    ViewDoc {
        scroll: f(&v["scroll"]),
        samples_per_pixel: f(&v["samples_per_pixel"]),
    }
}

#[test]
fn view_range_matches() {
    for c in fixture()["viewRange"].as_array().unwrap() {
        let (s, e) = view_range(view(&c["v"]), f(&c["width"]));
        assert!(
            close(s, f(&c["want"]["start"])) && close(e, f(&c["want"]["end"])),
            "{c}"
        );
    }
}

#[test]
fn view_for_matches() {
    for c in fixture()["viewFor"].as_array().unwrap() {
        let got = view_for(f(&c["start"]), f(&c["end"]), f(&c["width"]));
        let w = view(&c["want"]);
        assert!(
            close(got.scroll, w.scroll) && close(got.samples_per_pixel, w.samples_per_pixel),
            "{c}"
        );
    }
}

#[test]
fn edit_selection_matches() {
    for c in fixture()["editSelection"].as_array().unwrap() {
        let part = match c["part"].as_str().unwrap() {
            "start" => SelectionPart::Start,
            "end" => SelectionPart::End,
            _ => SelectionPart::Duration,
        };
        let (a, b) = edit_selection(
            (f(&c["sel"]["start"]), f(&c["sel"]["end"])),
            part,
            f(&c["value"]),
        );
        assert!(
            close(a, f(&c["want"]["start"])) && close(b, f(&c["want"]["end"])),
            "{c}"
        );
    }
}

#[test]
fn overlap_spans_match() {
    for c in named("clip-overlap.json")["overlap"].as_array().unwrap() {
        let clips: Vec<OverlapClip> = c["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| OverlapClip {
                id: k["id"].as_str().unwrap().to_string(),
                start: i(&k["start"]),
                length: i(&k["length"]),
                fade_in: i(&k["fade_in"]),
                fade_out: i(&k["fade_out"]),
            })
            .collect();
        let want: BTreeMap<String, Vec<(i64, i64)>> = c["want"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                let spans = v
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| (i(&s[0]), i(&s[1])))
                    .collect();
                (k.clone(), spans)
            })
            .collect();
        assert_eq!(overlap_spans(&clips), want, "{}", c["name"]);
    }
}

#[test]
fn handle_at_rest_matches() {
    for c in named("clip-gain.json")["handleAtRest"].as_array().unwrap() {
        let handle = match c["handle"].as_str().unwrap() {
            "gain" => Handle::Gain,
            "fade-in" => Handle::FadeIn,
            _ => Handle::FadeOut,
        };
        let got = handle_at_rest(
            handle,
            c["gain_db"].as_f64().unwrap(),
            c["fade_length"].as_f64().unwrap(),
            c["fade_curve"].as_f64().unwrap(),
        );
        assert_eq!(got, c["want"].as_bool().unwrap(), "{c}");
    }
}

#[test]
fn layer_bands_match() {
    for c in named("clip-layers.json")["bands"].as_array().unwrap() {
        let clips: Vec<LayerClip> = c["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| LayerClip {
                id: t[0].as_str().unwrap().into(),
                start: t[1].as_i64().unwrap(),
                length: t[2].as_i64().unwrap(),
            })
            .collect();
        let (row, rows) = place_in_bands(&clips);
        assert_eq!(rows as i64, c["rows"].as_i64().unwrap(), "{}", c["name"]);
        for (id, want) in c["row"].as_object().unwrap() {
            assert_eq!(
                row[id] as i64,
                want.as_i64().unwrap(),
                "{} {}",
                c["name"],
                id
            );
        }
        assert_eq!(
            row.len(),
            c["row"].as_object().unwrap().len(),
            "{}",
            c["name"]
        );
    }
}

#[test]
fn layer_row_at_y_matches() {
    for c in named("clip-layers.json")["rowAtY"].as_array().unwrap() {
        let got = row_at_y(
            c["y"].as_f64().unwrap(),
            c["height"].as_f64().unwrap(),
            c["rows"].as_u64().unwrap() as usize,
        );
        assert_eq!(got as i64, c["want"].as_i64().unwrap(), "{}", c["y"]);
    }
}

fn opt(v: &Value) -> Option<f64> {
    v.as_f64()
}

#[test]
fn follow_rules_match() {
    let fx = named("follow.json");
    for c in fx["followEffect"].as_array().unwrap() {
        let change = ViewChange {
            spp: opt(&c["change"]["spp"]),
            scroll: opt(&c["change"]["scroll"]),
            playhead: opt(&c["change"]["playhead"]),
        };
        let got = follow_effect(f(&c["now"]["spp"]), f(&c["now"]["scroll"]), change);
        let want = match c["want"].as_str().unwrap() {
            "release" => FollowEffect::Release,
            "hold" => FollowEffect::Hold,
            _ => FollowEffect::None,
        };
        assert_eq!(got, want, "{c}");
    }
    for c in fx["maxScroll"].as_array().unwrap() {
        let got = max_scroll(
            f(&c["total"]),
            f(&c["width"]),
            f(&c["spp"]),
            opt(&c["liveEnd"]),
            c["following"].as_bool().unwrap(),
            opt(&c["lead"]),
        );
        assert!(close(got, f(&c["want"])), "{c}");
    }
    for c in fx["smoothScroll"].as_array().unwrap() {
        let got = smooth_scroll(
            f(&c["position"]),
            f(&c["scroll"]),
            f(&c["spp"]),
            f(&c["width"]),
            f(&c["max"]),
        );
        assert!(close(got, f(&c["want"])), "{c}");
    }
    for c in fx["contentOffset"].as_array().unwrap() {
        let got = content_offset(
            f(&c["scroll"]),
            f(&c["contentStart"]),
            f(&c["spp"]),
            f(&c["dpr"]),
        );
        assert!(close(got, f(&c["want"])), "{c}");
    }
    for c in fx["contentPlan"].as_array().unwrap() {
        let (s, w) = content_plan(
            f(&c["scroll"]),
            f(&c["spp"]),
            f(&c["width"]),
            f(&c["dir"]),
            f(&c["dpr"]),
        );
        assert!(
            close(s, f(&c["want"]["start"])) && close(w, f(&c["want"]["width"])),
            "{c}"
        );
    }
}
