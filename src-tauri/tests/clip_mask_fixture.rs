// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust mask box rules must agree with `shared-fixtures/clip-mask.json`, the same
//! file the TypeScript test reads.

use altered_audio_editor_lib::clip_mask::*;
use serde_json::Value;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn mask_box_matches() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/clip-mask.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = fx["cases"].as_array().unwrap();
    assert!(cases.len() > 100);
    for c in cases {
        let (len, rate) = (f(&c["len"]), f(&c["rate"]));
        let i = &c["f"];
        let b = mask_box(
            MaskFields {
                start_seconds: f(&i["startSeconds"]),
                end_seconds: f(&i["endSeconds"]),
                low_hz: f(&i["lowHz"]),
                high_hz: f(&i["highHz"]),
            },
            len,
            rate,
        );
        let w = &c["box"];
        assert_eq!(
            (b.start, b.end, b.low_hz, b.high_hz),
            (
                f(&w["start"]),
                f(&w["end"]),
                f(&w["low_hz"]),
                f(&w["high_hz"])
            ),
            "{c}"
        );
        let fl = fields_of(b, rate);
        let w = &c["fields"];
        // The fixture's numbers are read back by serde_json, which can be one step off in the last digit.
        for (got, key) in [
            (fl.start_seconds, "startSeconds"),
            (fl.end_seconds, "endSeconds"),
            (fl.low_hz, "lowHz"),
            (fl.high_hz, "highHz"),
        ] {
            assert!((got - f(&w[key])).abs() < 1e-9, "{key}: {c}");
        }
        assert_eq!(describe_box(b, rate), c["text"].as_str().unwrap(), "{c}");
    }
}
