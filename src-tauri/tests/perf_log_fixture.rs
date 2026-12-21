// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust performance log must agree with `shared-fixtures/perf-log.json`, the same file the
//! TypeScript test keeps in step with its own log.

use altered_audio_editor_lib::perf_log::*;
use serde_json::Value;

const T0: f64 = 1_766_000_000_000.0;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn log_matches() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/perf-log.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();

    for (n, sc) in fx["scenarios"].as_array().unwrap().iter().enumerate() {
        let mut log = PerfLog::new();
        let mut line_sets = sc["lines"].as_array().unwrap().iter();
        for s in sc["steps"].as_array().unwrap() {
            let now = s.get("at").map_or(T0, f);
            match s["op"].as_str().unwrap() {
                "active" => log.set_active(s["on"].as_bool().unwrap(), now),
                "picture" => log.record_picture(f(&s["ms"]), f(&s["budget"]), now),
                "size" => log.record_picture_size(f(&s["w"]), f(&s["h"])),
                "draw" => log.record_draw(s["name"].as_str().unwrap(), f(&s["ms"]), 0.0, now),
                "menu" => log.record_menu_open(s["name"].as_str().unwrap(), f(&s["ms"]), now),
                "reset" => log.reset(now),
                "lines" => {
                    let want: Vec<&str> = line_sets
                        .next()
                        .unwrap()
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|l| l.as_str().unwrap())
                        .collect();
                    assert_eq!(log.lines(now), want, "scenario {n}: {s}");
                }
                other => panic!("unknown step {other}"),
            }
        }
        let want = sc["events"].as_array().unwrap();
        assert_eq!(log.events().len(), want.len(), "scenario {n} events");
        for (g, w) in log.events().iter().zip(want) {
            assert_eq!(g.at, w["at"].as_str().unwrap(), "scenario {n}");
            assert_eq!(g.text, w["text"].as_str().unwrap(), "scenario {n}");
        }
    }

    for c in fx["inside"].as_array().unwrap() {
        let list: Vec<RecentDraw> = c["list"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| RecentDraw {
                name: d["name"].as_str().unwrap().to_string(),
                end: f(&d["end"]),
                ms: f(&d["ms"]),
            })
            .collect();
        assert_eq!(
            draws_inside(f(&c["start"]), f(&c["duration"]), &list),
            c["out"].as_str().unwrap(),
            "{c}"
        );
    }
}
