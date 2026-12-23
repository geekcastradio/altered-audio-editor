// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust stretch settings must agree with `shared-fixtures/stretch-settings.json`, the
//! same file the TypeScript test reads.

use altered_audio_editor_lib::stretch_settings::*;
use serde_json::Value;

fn stretch_in(v: &Value) -> StretchIn {
    let a = &v["advanced"];
    StretchIn {
        ratio: v["ratio"].as_f64().unwrap(),
        keep_pitch: v["keep_pitch"].as_bool().unwrap(),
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
}

#[test]
fn settings_and_varispeed_match() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/stretch-settings.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for c in fx["settings"].as_array().unwrap() {
        let stretch = c["stretch"].is_object().then(|| stretch_in(&c["stretch"]));
        let got = settings_of(c["looped"].as_bool().unwrap(), stretch.as_ref());
        let o = &c["out"];
        assert_eq!(got.mode.id(), o["mode"].as_str().unwrap(), "{c}");
        assert_eq!(got.kind.id(), o["type"].as_str().unwrap(), "{c}");
        assert_eq!(got.percent, o["percent"].as_f64().unwrap(), "{c}");
        assert_eq!(got.pitch, o["pitch"].as_f64().unwrap(), "{c}");
        let a = &o["advanced"];
        assert_eq!(
            got.advanced.window_ms,
            a["window_ms"].as_f64().unwrap(),
            "{c}"
        );
        assert_eq!(
            got.advanced.transient_sensitivity,
            a["transient_sensitivity"].as_f64().unwrap(),
            "{c}"
        );
        assert_eq!(
            got.advanced.preserve_formants,
            a["preserve_formants"].as_bool().unwrap(),
            "{c}"
        );
        assert_eq!(
            got.advanced.high_precision,
            a["high_precision"].as_bool().unwrap(),
            "{c}"
        );
    }
    for c in fx["vs"].as_array().unwrap() {
        let got = varispeed_semitones(c["r"].as_f64().unwrap());
        assert!((got - c["out"].as_f64().unwrap()).abs() < 1e-12, "{c}");
    }
}
