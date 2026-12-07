// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust spectral box must agree with `shared-fixtures/spectrum-box.json`, the same
//! file the TypeScript test reads.

use altered_audio_editor_lib::spectrum_box::*;
use serde_json::Value;

fn fixture() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/spectrum-box.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn shape(v: &Value) -> BoxShape {
    BoxShape {
        start: f(&v["start"]),
        end: f(&v["end"]),
        bottom: f(&v["bottom"]),
        top: f(&v["top"]),
    }
}

/// Samples are whole numbers and must match exactly. The axis positions go through
/// logarithms and powers, so they match to a hair.
fn same(got: &BoxShape, want: &Value, what: &Value) {
    let w = shape(want);
    assert_eq!(got.start, w.start, "start {what}");
    assert_eq!(got.end, w.end, "end {what}");
    assert!(
        (got.bottom - w.bottom).abs() < 1e-9,
        "bottom {} vs {} for {what}",
        got.bottom,
        w.bottom
    );
    assert!(
        (got.top - w.top).abs() < 1e-9,
        "top {} vs {} for {what}",
        got.top,
        w.top
    );
}

type View = fn(f64) -> f64;

fn rect(v: &Value) -> PixelBox {
    PixelBox {
        left: f(&v["left"]),
        right: f(&v["right"]),
        top: f(&v["top"]),
        bottom: f(&v["bottom"]),
    }
}

#[test]
fn what_the_pointer_is_on() {
    let fx = fixture();
    for c in fx["hit"].as_array().unwrap() {
        let got = hit_box(&rect(&c["r"]), f(&c["x"]), f(&c["y"]), f(&c["grab"])).map(BoxHit::id);
        assert_eq!(got, c["out"].as_str(), "{c}");
    }
    for c in fx["cursor"].as_array().unwrap() {
        let hit = c["h"].as_str().and_then(BoxHit::from_id);
        assert_eq!(cursor_for(hit), c["out"].as_str());
    }
}

#[test]
fn dragging_a_box() {
    let fx = fixture();
    for c in fx["adjust"].as_array().unwrap() {
        let hit = BoxHit::from_id(c["h"].as_str().unwrap()).unwrap();
        let got = adjust_box(
            &shape(&c["box"]),
            hit,
            f(&c["ds"]),
            f(&c["df"]),
            f(&c["total"]),
        );
        same(&got, &c["out"], c);
    }
    for c in fx["move"].as_array().unwrap() {
        let (to, from): (View, View) = match c["m"].as_str().unwrap() {
            "id" => (|x| x, |x| x),
            "lin" => (|x| 0.1 + 0.8 * x, |x| (x - 0.1) / 0.8),
            _ => (|x| x * x, |x| f64::max(0.0, x).sqrt()),
        };
        let got = move_box(
            &shape(&c["box"]),
            f(&c["ds"]),
            f(&c["df"]),
            f(&c["dv"]),
            f(&c["total"]),
            &to,
            &from,
        );
        same(&got, &c["out"], c);
    }
}

fn values(v: &Value) -> BoxValues {
    let g = |k: &str| v[k].as_f64().unwrap_or(f64::NAN);
    BoxValues {
        start: g("start"),
        end: g("end"),
        low: g("low"),
        high: g("high"),
    }
}

#[test]
fn typed_numbers_and_bands() {
    let fx = fixture();
    for c in fx["values"].as_array().unwrap() {
        let got = box_values(&shape(&c["box"]), f(&c["rate"]), f(&c["ny"]));
        let w = values(&c["out"]);
        assert!(
            (got.start - w.start).abs() < 1e-9 && (got.end - w.end).abs() < 1e-9,
            "{c}"
        );
        assert!((got.low - w.low).abs() <= 1e-9 * w.low.max(1.0), "{c}");
        assert!((got.high - w.high).abs() <= 1e-9 * w.high.max(1.0), "{c}");
    }
    for c in fx["from"].as_array().unwrap() {
        let got = box_from_values(&values(&c["v"]), f(&c["rate"]), f(&c["total"]), f(&c["ny"]));
        match (&got, &c["out"]) {
            (None, Value::Null) => {}
            (Some(g), w) => same(g, w, c),
            (g, w) => panic!("{g:?} vs {w}"),
        }
    }
    for c in fx["band"].as_array().unwrap() {
        let time = c["t"].as_object().map(|t| (f(&t["start"]), f(&t["end"])));
        same(
            &band_box(f(&c["a"]), f(&c["b"]), time, f(&c["total"])),
            &c["out"],
            c,
        );
    }
    for c in fx["range"].as_array().unwrap() {
        let v = BoxValues {
            start: 0.0,
            end: 0.0,
            low: f(&c["low"]),
            high: f(&c["high"]),
        };
        assert_eq!(range_text(&v), c["out"].as_str().unwrap());
    }
}
