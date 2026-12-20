// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Voice Chain's Presets pop-out as a tree: starred presets, the user's own, the Voice
//! Chains grouped by category (they replace the chain) and the single-effect groups (each adds
//! one effect), then the import and export rows. The Rust copy of `presetMenu` in
//! `src/panels/voice-chain/preset-menu.ts`, tested against
//! `shared-fixtures/preset-menu.json`. The rows carry what choosing them does as data
//! (`RowAction`), so any menu toolkit can draw the tree and act on a pick.

use std::collections::HashMap;

const CATEGORIES: [&str; 4] = ["Podcast Voices", "Character Types", "Cleanup", "Voice Over"];
const ADD_GROUPS: [&str; 5] = ["Breath gates", "Processing", "Delay", "Repair", "EQ"];

/// A preset as the menu sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetRef {
    pub name: String,
    /// "Voice chains" replace the chain; the others add one effect.
    pub group: String,
}

/// What choosing a row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowAction {
    /// Use the preset with this name.
    Pick(String),
    ExportPresets,
    ImportPresets,
    ImportChainsFromXml,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuRow {
    Item {
        label: String,
        /// The short description shown on the right.
        hint: Option<String>,
        action: RowAction,
    },
    Sub {
        label: String,
        items: Vec<MenuRow>,
    },
    Sep,
}

/// Category and blurb for each built-in voice chain.
pub type PresetInfo = HashMap<String, (String, String)>;

/// Reads the `info` table of `data/voice-presets.json` (name to category and blurb).
pub fn info_from_json(info: &serde_json::Value) -> PresetInfo {
    info.as_object()
        .map(|o| {
            o.iter()
                .map(|(name, v)| {
                    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
                    (name.clone(), (text("category"), text("blurb")))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The Presets menu. `pack` is whether Export and Import My Presets rows show, `import_xml`
/// whether the import-from-file row shows.
pub fn preset_menu(
    user: &[PresetRef],
    builtin: &[PresetRef],
    info: &PresetInfo,
    favorites: &[String],
    pack: bool,
    import_xml: bool,
) -> Vec<MenuRow> {
    let row = |p: &PresetRef, hint: Option<&str>| MenuRow::Item {
        label: p.name.clone(),
        hint: hint.map(str::to_string),
        action: RowAction::Pick(p.name.clone()),
    };
    let blurb = |p: &PresetRef| info.get(&p.name).map(|(_, b)| b.as_str());
    let mut out = Vec::new();
    // Starred presets first, in the order they were starred. A name that no longer exists is skipped.
    let all: Vec<&PresetRef> = user.iter().chain(builtin).collect();
    let starred: Vec<&PresetRef> = favorites
        .iter()
        .filter_map(|n| all.iter().find(|p| &p.name == n).copied())
        .collect();
    if !starred.is_empty() {
        out.push(MenuRow::Sub {
            label: "Favorites".into(),
            items: starred.iter().map(|p| row(p, None)).collect(),
        });
    }
    if !user.is_empty() {
        out.push(MenuRow::Sub {
            label: "Yours".into(),
            items: user.iter().map(|p| row(p, None)).collect(),
        });
    }
    let voice: Vec<&PresetRef> = builtin
        .iter()
        .filter(|p| p.group == "Voice chains")
        .collect();
    let categories = CATEGORIES
        .iter()
        .map(|c| MenuRow::Sub {
            label: (*c).to_string(),
            items: voice
                .iter()
                .filter(|p| info.get(&p.name).map_or("Cleanup", |(cat, _)| cat.as_str()) == *c)
                .map(|p| row(p, blurb(p)))
                .collect(),
        })
        .filter(|s| matches!(s, MenuRow::Sub { items, .. } if !items.is_empty()))
        .collect();
    out.push(MenuRow::Sub {
        label: "Voice Chains (replace the chain)".into(),
        items: categories,
    });
    for g in ADD_GROUPS {
        let list: Vec<MenuRow> = builtin
            .iter()
            .filter(|p| p.group == g)
            .map(|p| row(p, blurb(p)))
            .collect();
        if !list.is_empty() {
            out.push(MenuRow::Sub {
                label: format!("{g} (add one effect)"),
                items: list,
            });
        }
    }
    if pack || import_xml {
        out.push(MenuRow::Sep);
    }
    if pack {
        out.push(MenuRow::Item {
            label: "Export My Presets...".into(),
            hint: None,
            action: RowAction::ExportPresets,
        });
        out.push(MenuRow::Item {
            label: "Import Presets...".into(),
            hint: None,
            action: RowAction::ImportPresets,
        });
    }
    if import_xml {
        out.push(MenuRow::Item {
            label: "Import chains from a .xml file...".into(),
            hint: None,
            action: RowAction::ImportChainsFromXml,
        });
    }
    out
}
