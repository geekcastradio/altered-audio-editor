// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust Spectrum overview rules must agree with `shared-fixtures/spectrum-overview.json`,
//! the same file the TypeScript test reads.

use altered_audio_editor_lib::spectrum_overview::*;
use serde_json::Value;

fn fixture() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/spectrum-overview.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn u(v: &Value) -> u64 {
    v.as_u64().unwrap_or_else(|| v.as_f64().unwrap() as u64)
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn plan(v: &Value) -> Plan {
    Plan {
        spc: u(&v["spc"]),
        chunk_samples: u(&v["chunkSamples"]),
        chunk_count: u(&v["chunkCount"]),
        bytes: u(&v["bytes"]),
    }
}

fn overview(total: u64, key: &str, file: &str, filled: &[u64]) -> Overview {
    let pl = plan_overview(total, OVERVIEW_BUDGET as f64, OVERVIEW_ROWS, MAX_SHARE);
    Overview {
        file: file.to_string(),
        key: key.to_string(),
        plan: pl,
        total,
        chunks: (0..pl.chunk_count)
            .map(|i| filled.contains(&i).then_some(1000 * (i + 1)))
            .collect(),
        last_used: 0.0,
    }
}

#[test]
fn plans() {
    for c in fixture()["plan"].as_array().unwrap() {
        let got = plan_overview(
            u(&c["total"]),
            f(&c["budget"]),
            u(&c["rows"]),
            f(&c["share"]),
        );
        assert_eq!(got, plan(&c["out"]), "{c}");
    }
}

#[test]
fn chunk_ranges() {
    for c in fixture()["chunks"].as_array().unwrap() {
        let got = chunks_for(
            &plan(&c["plan"]),
            u(&c["total"]),
            u(&c["start"]),
            u(&c["end"]),
        );
        let want: Vec<u64> = c["out"].as_array().unwrap().iter().map(u).collect();
        assert_eq!(got, want, "{c}");
    }
}

#[test]
fn build_orders() {
    for c in fixture()["order"].as_array().unwrap() {
        let built: Vec<bool> = c["built"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b.as_bool().unwrap())
            .collect();
        let got = build_order(&built, &plan(&c["plan"]), f(&c["centre"]), u(&c["head"]));
        let want: Vec<u64> = c["out"].as_array().unwrap().iter().map(u).collect();
        assert_eq!(got, want, "{c}");
    }
}

#[test]
fn coverage() {
    for c in fixture()["cover"].as_array().unwrap() {
        let filled: Vec<u64> = c["filled"].as_array().unwrap().iter().map(u).collect();
        let o = overview(u(&c["total"]), "f1", "f", &filled);
        assert_eq!(
            o.covers(u(&c["start"]), u(&c["end"])),
            c["out"].as_bool().unwrap(),
            "{c}"
        );
        assert_eq!(o.bytes(), u(&c["bytes"]), "{c}");
    }
}

#[test]
fn cache_scenarios() {
    for sc in fixture()["scenarios"].as_array().unwrap() {
        let mut cache = OverviewCache::new(u(&sc["budget"]), f(&sc["idle"]));
        let mut outs = sc["out"].as_array().unwrap().iter();
        for st in sc["steps"].as_array().unwrap() {
            match st["op"].as_str().unwrap() {
                "put" => {
                    let filled: Vec<u64> = st["filled"].as_array().unwrap().iter().map(u).collect();
                    let ov = overview(
                        u(&st["total"]),
                        st["key"].as_str().unwrap(),
                        st["file"].as_str().unwrap(),
                        &filled,
                    );
                    cache.put(ov, f(&st["now"]));
                }
                "get" => {
                    let hit = cache
                        .get(st["key"].as_str().unwrap(), f(&st["now"]))
                        .is_some();
                    assert_eq!(
                        if hit { "hit" } else { "miss" },
                        outs.next().unwrap().as_str().unwrap()
                    );
                }
                "sweep" => {
                    let got = cache.sweep(f(&st["now"]), st["active"].as_str());
                    let want: Vec<String> = outs
                        .next()
                        .unwrap()
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|k| k.as_str().unwrap().to_string())
                        .collect();
                    assert_eq!(got, want, "{st}");
                }
                _ => cache.clear(),
            }
            let st_out = outs.next().unwrap();
            assert_eq!(cache.bytes(), u(&st_out["bytes"]), "{st}");
            assert_eq!(cache.size() as u64, u(&st_out["size"]), "{st}");
        }
    }
}
