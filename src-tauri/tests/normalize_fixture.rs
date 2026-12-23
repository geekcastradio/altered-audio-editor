// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust Normalize rules must agree with `shared-fixtures/normalize.json`, the same file
//! the TypeScript test reads.

use altered_audio_editor_lib::normalize::*;
use serde_json::Value;

fn fixture() -> Value {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/normalize.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn opt(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn pair(v: &Value) -> [Option<f64>; 2] {
    [opt(&v[0]), opt(&v[1])]
}

fn levels(v: &Value) -> ChannelLevels {
    ChannelLevels {
        peak: pair(&v["peak"]),
        rms: pair(&v["rms"]),
        lufs: pair(&v["lufs"]),
        peak_both: opt(&v["peakBoth"]),
        rms_both: opt(&v["rmsBoth"]),
        lufs_both: opt(&v["lufsBoth"]),
    }
}

fn kind(v: &Value) -> NormalizeKind {
    NormalizeKind::from_id(v.as_str().unwrap()).unwrap()
}

#[test]
fn plans() {
    for c in fixture()["plans"].as_array().unwrap() {
        let got = plan_normalize(
            &levels(&c["l"]),
            kind(&c["kind"]),
            c["target"].as_f64().unwrap(),
            c["pc"].as_bool().unwrap(),
        );
        let out = &c["out"];
        if out["ok"].as_bool().unwrap() {
            let p = got.unwrap_or_else(|e| panic!("{e} for {c}"));
            let want = &out["plan"];
            assert_eq!(
                p.gains,
                [
                    want["gains"][0].as_f64().unwrap(),
                    want["gains"][1].as_f64().unwrap()
                ],
                "{c}"
            );
            assert_eq!(p.per_channel, want["perChannel"].as_bool().unwrap(), "{c}");
            assert_eq!(p.peak_after, opt(&want["peakAfter"]), "{c}");
        } else {
            assert_eq!(got.unwrap_err(), out["reason"].as_str().unwrap(), "{c}");
        }
    }
}

#[test]
fn levels_shows_and_labels() {
    let fx = fixture();
    for c in fx["levels"].as_array().unwrap() {
        let side = match &c["side"] {
            Value::String(_) => Side::Both,
            v if v.as_u64() == Some(0) => Side::Left,
            _ => Side::Right,
        };
        assert_eq!(
            level_of(&levels(&c["l"]), kind(&c["kind"]), side),
            opt(&c["out"]),
            "{c}"
        );
    }
    for c in fx["shows"].as_array().unwrap() {
        assert_eq!(show(opt(&c["v"])), c["out"].as_str().unwrap(), "{c}");
    }
    for c in fx["labels"].as_array().unwrap() {
        assert_eq!(
            normalize_label(
                kind(&c["kind"]),
                c["t"].as_f64().unwrap(),
                c["pc"].as_bool().unwrap()
            ),
            c["out"].as_str().unwrap(),
            "{c}"
        );
    }
}
