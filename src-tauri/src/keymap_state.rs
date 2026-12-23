// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The active keymap: shipped defaults plus the user's changes. The Rust copy of the `Keymap`
//! class in `src/keymap/keymap.ts`, tested against `shared-fixtures/keymap.json`.
//!
//! Only the user's changes are saved, so new defaults in later versions still reach users who
//! never touched them. An action the user cleared is stored as an empty list. Bindings keep the
//! order they were added in, because the first action to hold a chord keeps it when a
//! hand-edited file lists the same chord twice, exactly as the TypeScript does.

use crate::chord::parse_chord;
use std::collections::HashMap;

/// Action id to chords, in the order the ids were added.
pub type Bindings = Vec<(String, Vec<String>)>;

fn get<'a>(b: &'a Bindings, id: &str) -> Option<&'a Vec<String>> {
    b.iter().find(|(k, _)| k == id).map(|(_, v)| v)
}

fn set(b: &mut Bindings, id: &str, chords: Vec<String>) {
    match b.iter_mut().find(|(k, _)| k == id) {
        Some((_, v)) => *v = chords,
        None => b.push((id.to_string(), chords)),
    }
}

fn remove(b: &mut Bindings, id: &str) {
    b.retain(|(k, _)| k != id);
}

const DEFAULT_FILE: &str = include_str!("../../src/keymap/default.json");

/// The shortcuts shipped with the app, read from `src/keymap/default.json` and canonicalized,
/// in the file's order.
pub fn default_bindings() -> Bindings {
    let v: serde_json::Value =
        serde_json::from_str(DEFAULT_FILE).expect("src/keymap/default.json is valid");
    let raw: Bindings = v["bindings"]
        .as_object()
        .expect("default.json has bindings")
        .iter()
        .map(|(id, chords)| {
            let list = chords
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|c| c.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            (id.clone(), list)
        })
        .collect();
    normalize_bindings(&raw)
}

/// Canonicalizes every chord and drops invalid or duplicate ones.
pub fn normalize_bindings(input: &Bindings) -> Bindings {
    let mut out = Bindings::new();
    for (id, chords) in input {
        let mut clean: Vec<String> = Vec::new();
        for c in chords {
            if let Some(p) = parse_chord(c) {
                if !clean.contains(&p) {
                    clean.push(p);
                }
            }
        }
        set(&mut out, id, clean);
    }
    out
}

pub struct Keymap {
    defaults: Bindings,
    overrides: Bindings,
    by_chord: HashMap<String, String>,
    version: u64,
}

impl Keymap {
    /// `defaults` are used as given; pass them through `normalize_bindings` first if needed.
    pub fn new(defaults: Bindings) -> Self {
        let mut k = Self {
            defaults,
            overrides: Bindings::new(),
            by_chord: HashMap::new(),
            version: 0,
        };
        k.rebuild();
        k
    }

    /// Changes whenever any binding changes.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Replaces the user's changes, for example after loading them from disk.
    pub fn set_overrides(&mut self, overrides: &Bindings) {
        self.overrides = normalize_bindings(overrides);
        self.rebuild();
    }

    /// The user's changes, ready to save.
    pub fn overrides(&self) -> Bindings {
        self.overrides.clone()
    }

    /// Chords bound to an action, in display order.
    pub fn chords_for(&self, id: &str) -> Vec<String> {
        get(&self.overrides, id)
            .or_else(|| get(&self.defaults, id))
            .cloned()
            .unwrap_or_default()
    }

    /// First chord for menus and tooltips.
    pub fn display_for(&self, id: &str) -> Option<String> {
        self.chords_for(id).into_iter().next()
    }

    /// Action bound to a chord, if any.
    pub fn action_for(&self, chord: &str) -> Option<&str> {
        self.by_chord.get(chord).map(String::as_str)
    }

    pub fn is_changed(&self, id: &str) -> bool {
        get(&self.overrides, id).is_some()
    }

    /// Makes `chord` the only shortcut for `id`. If another action held the chord, it loses it.
    /// Returns the id of the action that lost it.
    pub fn assign(&mut self, id: &str, chord_text: &str) -> Result<Option<String>, String> {
        let chord =
            parse_chord(chord_text).ok_or_else(|| format!("Not a valid shortcut: {chord_text}"))?;
        let previous = self.by_chord.get(&chord).cloned();
        if let Some(prev) = previous.as_deref().filter(|p| *p != id) {
            let rest = self.without(prev, &chord);
            self.set_for(prev, rest);
        }
        self.set_for(id, vec![chord]);
        self.rebuild();
        Ok(previous.filter(|p| p != id))
    }

    /// Removes every shortcut from an action.
    pub fn clear(&mut self, id: &str) {
        self.set_for(id, Vec::new());
        self.rebuild();
    }

    /// Puts one action back to its shipped shortcut, taking it from anyone who holds it.
    pub fn reset(&mut self, id: &str) {
        remove(&mut self.overrides, id);
        let shipped = get(&self.defaults, id).cloned().unwrap_or_default();
        for chord in shipped {
            let holder = self.by_chord.get(&chord).cloned();
            if let Some(h) = holder.filter(|h| h != id) {
                let rest = self.without(&h, &chord);
                self.set_for(&h, rest);
            }
        }
        self.rebuild();
    }

    pub fn reset_all(&mut self) {
        self.overrides.clear();
        self.rebuild();
    }

    fn without(&self, id: &str, chord: &str) -> Vec<String> {
        self.chords_for(id)
            .into_iter()
            .filter(|c| c != chord)
            .collect()
    }

    fn set_for(&mut self, id: &str, chords: Vec<String>) {
        let shipped = get(&self.defaults, id).cloned().unwrap_or_default();
        if chords == shipped {
            remove(&mut self.overrides, id);
        } else {
            set(&mut self.overrides, id, chords);
        }
    }

    fn rebuild(&mut self) {
        self.by_chord.clear();
        let mut ids: Vec<&String> = Vec::new();
        for (k, _) in self.defaults.iter().chain(self.overrides.iter()) {
            if !ids.contains(&k) {
                ids.push(k);
            }
        }
        let mut map = HashMap::new();
        for id in ids {
            for chord in self.chords_for(id) {
                // First one wins if a hand-edited file has a duplicate.
                map.entry(chord).or_insert_with(|| id.clone());
            }
        }
        self.by_chord = map;
        self.version += 1;
    }
}
