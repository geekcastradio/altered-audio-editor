// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The searchable preset picker's rules. The Rust copy of
//! `src/panels/voice-chain/preset-picker.ts`, tested against `shared-fixtures/preset-picker.json`.

/// A named group of preset names, in the order they are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerGroup {
    pub label: String,
    pub names: Vec<String>,
}

/// The groups with only the names that match `query`. Every word typed has to appear somewhere in the
/// name, in any order, ignoring case. A group with no match is left out. An empty query keeps everything
/// that has a name.
pub fn filter_groups(groups: &[PickerGroup], query: &str) -> Vec<PickerGroup> {
    let lowered = query.to_lowercase();
    let words: Vec<&str> = lowered
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = Vec::new();
    for g in groups {
        let names: Vec<String> = g
            .names
            .iter()
            .filter(|n| {
                let lower = n.to_lowercase();
                words.iter().all(|w| lower.contains(w))
            })
            .cloned()
            .collect();
        if !names.is_empty() {
            out.push(PickerGroup {
                label: g.label.clone(),
                names,
            });
        }
    }
    out
}

/// Every name in `groups`, top to bottom, as the keyboard walks them.
pub fn flat_names(groups: &[PickerGroup]) -> Vec<String> {
    groups
        .iter()
        .flat_map(|g| g.names.iter().cloned())
        .collect()
}

/// How many columns a list of `count` presets is laid out in: one up to eight, then two, then three.
pub fn columns_for(count: usize) -> u8 {
    if count <= 8 {
        1
    } else if count <= 18 {
        2
    } else {
        3
    }
}

/// The highlighted row after moving `delta` rows, wrapping at both ends. -1 (nothing) moves to the first
/// or last row.
pub fn move_highlight(current: i64, delta: i64, count: i64) -> i64 {
    if count <= 0 {
        return -1;
    }
    if current < 0 {
        return if delta >= 0 { 0 } else { count - 1 };
    }
    (((current + delta) % count) + count) % count
}

/// The highlight to keep when the list changes: the same name if it is still there, else the first row.
pub fn keep_highlight(previous: Option<&str>, names: &[String]) -> i64 {
    if names.is_empty() {
        return -1;
    }
    match previous.and_then(|p| names.iter().position(|n| n == p)) {
        Some(i) => i as i64,
        None => 0,
    }
}
