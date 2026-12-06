// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The columns must match the interface's own math (`src/panels/editor/timeline.ts`).
//! The fixture is written by `src/panels/editor/columns-fixture.test.ts`.

use altered_os_draw::{wave_columns, PeakLevel};

#[test]
fn columns_match_the_interface_math() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/columns.json"
    ))
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let channels = v["channels"].as_u64().unwrap() as usize;
    let levels: Vec<(usize, Vec<i16>)> = v["levels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["block"].as_u64().unwrap() as usize,
                l["data"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_i64().unwrap() as i16)
                    .collect(),
            )
        })
        .collect();
    let mut checked = 0;
    for c in v["cases"].as_array().unwrap() {
        let (block, data) = &levels[c["level"].as_u64().unwrap() as usize];
        let level = PeakLevel {
            block: *block,
            data,
        };
        let cols = wave_columns(
            level,
            channels,
            c["ch"].as_u64().unwrap() as usize,
            c["first"].as_f64().unwrap(),
            c["fpp"].as_f64().unwrap(),
            c["count"].as_u64().unwrap() as usize,
        );
        for (i, (lo, hi)) in c["lo"]
            .as_array()
            .unwrap()
            .iter()
            .zip(c["hi"].as_array().unwrap())
            .enumerate()
        {
            assert!(
                (cols.lo[i] as f64 - lo.as_f64().unwrap()).abs() < 1e-5,
                "lo {i} of {c}"
            );
            assert!(
                (cols.hi[i] as f64 - hi.as_f64().unwrap()).abs() < 1e-5,
                "hi {i} of {c}"
            );
            checked += 1;
        }
    }
    assert!(checked > 100);
}
