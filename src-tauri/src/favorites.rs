// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The commands a person pins for quick access. The Rust copy of the list rules in
//! `src/app/favorites.ts`; both are tested against `shared-fixtures/favorites.json`.

use crate::js_compat::js_trim;
use serde_json::Value;

/// Most commands one person can pin.
pub const MAX_FAVORITES: usize = 24;

/// Prefix of the Favorites menu's own rows, which are never pinned themselves.
pub const FAVORITE_SLOT_PREFIX: &str = "favorites.slot.";

/// Whether a menu command can be pinned. The Favorites rows, Open Recent rows and empty slots cannot.
pub fn is_pinnable(id: &str) -> bool {
    !id.is_empty() && !id.starts_with("favorites.") && !id.starts_with("file.recent.")
}

/// Cleans a saved list: text ids only, no repeats, nothing unpinnable, at most `MAX_FAVORITES`.
pub fn sanitize(value: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(list) = value.as_array() else {
        return out;
    };
    for v in list {
        if let Some(s) = v.as_str() {
            if is_pinnable(s) && !out.iter().any(|x| x == s) {
                out.push(s.to_string());
            }
        }
        if out.len() >= MAX_FAVORITES {
            break;
        }
    }
    out
}

/// The list with `id` added at the end, or removed when it is already there. A full list stays as it is.
pub fn toggle(list: &[String], id: &str) -> Vec<String> {
    if list.iter().any(|x| x == id) {
        return list.iter().filter(|x| *x != id).cloned().collect();
    }
    let mut out = list.to_vec();
    if is_pinnable(id) && list.len() < MAX_FAVORITES {
        out.push(id.to_string());
    }
    out
}

/// The text a button shows: the menu label without the trailing dots that mean "asks first".
pub fn short_label(label: &str) -> String {
    let t = js_trim(label);
    let t = t
        .strip_suffix("...")
        .or_else(|| t.strip_suffix('…'))
        .unwrap_or(t);
    js_trim(t).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_list_still_unpins() {
        let full: Vec<String> = (0..MAX_FAVORITES).map(|i| format!("x.{i}")).collect();
        assert_eq!(toggle(&full, "x.new"), full);
        assert_eq!(toggle(&full, "x.0").len(), MAX_FAVORITES - 1);
    }
}
