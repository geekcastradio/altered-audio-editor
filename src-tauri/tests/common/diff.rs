// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Where two JSON values differ, for the fixture tests.

use serde_json::Value;

/// The first difference between the TypeScript answer and the Rust one, as plain text, or
/// `None` when they agree. A missing key counts as null, and numbers agree to 1e-9.
pub fn diff(ts: &Value, rust: &Value) -> Option<String> {
    fn walk(path: &str, a: &Value, b: &Value) -> Option<String> {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64()?, y.as_f64()?);
                (x != y && (x - y).abs() > 1e-9 * x.abs().max(y.abs()).max(1.0))
                    .then(|| format!("{path}: TypeScript {a}, Rust {b}"))
            }
            (Value::Array(x), Value::Array(y)) => {
                if x.len() != y.len() {
                    return Some(format!(
                        "{path}: TypeScript has {} items, Rust has {}",
                        x.len(),
                        y.len()
                    ));
                }
                x.iter()
                    .zip(y)
                    .enumerate()
                    .find_map(|(i, (p, q))| walk(&format!("{path}[{i}]"), p, q))
            }
            (Value::Object(x), Value::Object(y)) => {
                let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
                keys.sort();
                keys.dedup();
                keys.into_iter().find_map(|k| {
                    walk(
                        &format!("{path}.{k}"),
                        x.get(k).unwrap_or(&Value::Null),
                        y.get(k).unwrap_or(&Value::Null),
                    )
                })
            }
            _ => (a != b).then(|| format!("{path}: TypeScript {a}, Rust {b}")),
        }
    }
    walk("", ts, rust)
}
