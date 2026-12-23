// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The menu bar as data, for a native shell. The menus are defined in `src/app/menus/model.ts`;
//! `shared-fixtures/menus.json` is that definition written out, and a test on the TypeScript
//! side fails when the two differ (run it with `UPDATE_FIXTURE=1` to write the file again).
//! This module reads the file and answers the same questions as `menuActionIds` and
//! `commandList` in the TypeScript, so a native menu bar can be built from it and the two
//! shells can never disagree about what the menus hold.

use serde::Deserialize;
use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum MenuItem {
    Item {
        id: String,
        label: String,
        /// Why the item is disabled until its feature is built.
        #[serde(default)]
        pending: Option<String>,
        #[serde(default)]
        placeholder: bool,
    },
    Submenu {
        label: String,
        items: Vec<MenuItem>,
    },
    /// A list the app builds when it opens (scanned plug-ins).
    Popup {
        id: String,
        label: String,
    },
    /// A divider. With an id it shows only while that action is visible.
    Sep {
        #[serde(default)]
        id: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Menu {
    pub label: String,
    /// Letter that opens the menu with Alt.
    pub mnemonic: String,
    pub items: Vec<MenuItem>,
}

/// A command that can take a shortcut, with where it lives in the menus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntry {
    pub id: String,
    /// Menu path, for example "Edit > Select > Select All".
    pub path: String,
}

const FILE: &str = include_str!("../../shared-fixtures/menus.json");

#[derive(Deserialize)]
struct MenuFile {
    menus: Vec<Menu>,
    #[serde(rename = "menusWithSettings")]
    with_settings: Vec<Menu>,
}

fn file() -> &'static MenuFile {
    static F: OnceLock<MenuFile> = OnceLock::new();
    F.get_or_init(|| serde_json::from_str(FILE).expect("shared-fixtures/menus.json is valid"))
}

/// The menus as the menu bar shows them with the Settings menu left out.
pub fn menus() -> &'static [Menu] {
    &file().menus
}

/// The menus with the Settings menu placed before Help.
pub fn menus_with_settings() -> &'static [Menu] {
    &file().with_settings
}

/// Every action id the menus refer to.
pub fn menu_action_ids(menus: &[Menu]) -> Vec<String> {
    fn walk(items: &[MenuItem], out: &mut Vec<String>) {
        for it in items {
            match it {
                MenuItem::Item { id, .. } => out.push(id.clone()),
                MenuItem::Submenu { items, .. } => walk(items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for m in menus {
        walk(&m.items, &mut out);
    }
    out
}

/// Every real command in the menus, once each, in menu order.
pub fn command_list(menus: &[Menu]) -> Vec<CommandEntry> {
    fn walk(
        items: &[MenuItem],
        trail: &mut Vec<String>,
        seen: &mut HashSet<String>,
        out: &mut Vec<CommandEntry>,
    ) {
        for it in items {
            match it {
                MenuItem::Submenu { label, items } => {
                    trail.push(label.clone());
                    walk(items, trail, seen, out);
                    trail.pop();
                }
                MenuItem::Item {
                    id,
                    label,
                    placeholder: false,
                    ..
                } if seen.insert(id.clone()) => {
                    let name = label.strip_suffix("...").unwrap_or(label);
                    let mut parts = trail.clone();
                    parts.push(name.to_string());
                    out.push(CommandEntry {
                        id: id.clone(),
                        path: parts.join(" > "),
                    });
                }
                _ => {}
            }
        }
    }
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    for m in menus {
        walk(&m.items, &mut vec![m.label.clone()], &mut seen, &mut out);
    }
    out
}
