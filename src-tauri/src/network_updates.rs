// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Which copied library items have a newer version in the Network Library, and the one-line
//! notice for that. The Rust copy of `src/stores/network-library.ts`, tested against
//! `shared-fixtures/network-updates.json`. It reads only the few fields it needs, so the
//! caller can pass any library shape.

use std::collections::HashMap;

/// Where a copied item came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// Id of the Network Library.
    pub library: String,
    /// Id of the item in it.
    pub item: String,
    pub version: u64,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemView {
    pub id: String,
    pub origin: Option<Origin>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryView {
    pub id: String,
    pub name: String,
    pub items: Vec<ItemView>,
}

/// One copied item (by id) whose Network Library original (by id) has changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkUpdate {
    pub item: String,
    pub latest: String,
}

/// Items in `lib` that were copied from the Network Library `net` and whose original has since
/// changed (a newer version, or different audio). Items from another network library, items
/// that no longer exist there, and items that are already current are left out.
pub fn network_updates(lib: &LibraryView, net: &LibraryView) -> Vec<NetworkUpdate> {
    let mut latest: HashMap<&str, &ItemView> = HashMap::new();
    for it in &net.items {
        if let Some(o) = &it.origin {
            latest.insert(o.item.as_str(), it);
        }
    }
    let mut out = Vec::new();
    for item in &lib.items {
        let Some(o) = &item.origin else { continue };
        if o.library != net.id {
            continue;
        }
        let Some(now) = latest.get(o.item.as_str()) else {
            continue;
        };
        let Some(now_o) = &now.origin else { continue };
        if now_o.version != o.version || now_o.hash != o.hash {
            out.push(NetworkUpdate {
                item: item.id.clone(),
                latest: now.id.clone(),
            });
        }
    }
    out
}

/// How many copied items in each library have a newer version in the Network Library.
/// Libraries with none are left out.
pub fn network_update_counts(libs: &[LibraryView], net: &LibraryView) -> Vec<(String, usize)> {
    libs.iter()
        .map(|l| (l.name.clone(), network_updates(l, net).len()))
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// The one-line notice for those counts, or `None` when nothing has changed.
pub fn network_update_notice(counts: &[(String, usize)]) -> Option<String> {
    if counts.is_empty() {
        return None;
    }
    let total: usize = counts.iter().map(|(_, n)| n).sum();
    let place = if counts.len() == 1 {
        counts[0].0.clone()
    } else {
        format!("{} libraries", counts.len())
    };
    Some(format!(
        "{total} {} in {place} {} a newer version in the Network Library. Nothing changes until you choose Update from Network Library in the Libraries panel.",
        if total == 1 { "item" } else { "items" },
        if total == 1 { "has" } else { "have" },
    ))
}
