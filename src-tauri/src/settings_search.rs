// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Settings search: which settings pages have every word of a query, and a short snippet of the
//! page text around the first match. The Rust copy of `words`, `searchSettings` and
//! `snippetAround` in `src/app/settings/search.ts`, tested against
//! `shared-fixtures/settings-search.json`. Reading the page text out of the dialog's markup
//! stays with the page build; a native settings window supplies its own text. Positions are
//! counted in UTF-16 units, as in the TypeScript, so text with emoji or accents cuts the same.

use crate::js_compat::is_js_space;

/// One page and everything it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageText {
    pub page: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub page: String,
    /// A short stretch of the page's text around the first match.
    pub snippet: String,
}

/// The words of a query, lower case.
pub fn words(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(is_js_space)
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The pages that have every word of the query, in the list's order, each with a snippet.
pub fn search_settings(index: &[PageText], query: &str) -> Vec<Hit> {
    let ws = words(query);
    if ws.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for p in index {
        let low = p.text.to_lowercase();
        let name = p.page.to_lowercase();
        if !ws
            .iter()
            .all(|w| low.contains(w.as_str()) || name.contains(w.as_str()))
        {
            continue;
        }
        hits.push(Hit {
            page: p.page.clone(),
            snippet: snippet_around(&p.text, &ws),
        });
    }
    hits
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `haystack.indexOf(needle, from)` on UTF-16 units.
fn index_of(haystack: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from.min(haystack.len()));
    }
    if needle.len() > haystack.len() {
        return None;
    }
    (from..=haystack.len() - needle.len()).find(|&i| haystack[i..i + needle.len()] == *needle)
}

/// `haystack.lastIndexOf(needle, from)` for a one-unit needle.
fn last_index_of(haystack: &[u16], needle: u16, from: usize) -> Option<usize> {
    if haystack.is_empty() {
        return None;
    }
    let start = from.min(haystack.len() - 1);
    (0..=start).rev().find(|&i| haystack[i] == needle)
}

/// A short stretch of `text` around the first of the words found in it.
pub fn snippet_around(text: &str, ws: &[String]) -> String {
    let t = units(text);
    let low = units(&text.to_lowercase());
    let Some(first) = ws.iter().filter_map(|w| index_of(&low, &units(w), 0)).min() else {
        return String::new();
    };
    let space = u16::from(b' ');
    let mut from = first.saturating_sub(28);
    let mut to = (first + 84).min(t.len());
    // Start and end on word breaks.
    if from > 0 {
        if let Some(sp) = index_of(&t, &[space], from) {
            if sp < first {
                from = sp + 1;
            }
        }
    }
    if to < t.len() {
        if let Some(sp) = last_index_of(&t, space, to) {
            if sp > first {
                to = sp;
            }
        }
    }
    let body = String::from_utf16_lossy(&t[from..to]);
    format!(
        "{}{}{}",
        if from > 0 { "…" } else { "" },
        crate::js_compat::js_trim(&body),
        if to < t.len() { "…" } else { "" }
    )
}
