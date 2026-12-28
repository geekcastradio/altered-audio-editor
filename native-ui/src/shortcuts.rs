// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The keyboard shortcuts in use: the shipped ones with the user's changes, kept in the same file
//! as the web page's. A key finds its command, and the command its menu row.

use crate::chord::parse_chord;
use crate::keymap_state::{default_bindings, Keymap};
use crate::menu_model::{command_list, menus, CommandEntry};
use crate::menus::{Kind, Menu, Row};
use crate::shell::View;
use std::sync::OnceLock;

pub struct Shortcuts {
    pub map: Keymap,
}

impl std::fmt::Debug for Shortcuts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Shortcuts({} changed)", self.map.overrides().len())
    }
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            map: Keymap::new(default_bindings()),
        }
    }
}

/// Every command of the menus with where it is, in the menus' order.
pub fn commands() -> &'static [CommandEntry] {
    static ALL: OnceLock<Vec<CommandEntry>> = OnceLock::new();
    ALL.get_or_init(|| command_list(menus()))
}

pub fn path_of(id: &str) -> &str {
    let c = commands().iter().find(|c| c.id == id);
    c.map_or(id, |c| c.path.as_str())
}

/// A menu row's name as the command list writes it.
fn bare(label: &str) -> &str {
    label
        .trim_end_matches("...")
        .trim_end_matches('\u{2026}')
        .trim_end()
}

/// Whether the row is the command called `name`: "Undo Delete Clip" is Undo.
fn is(row: &Row, name: &str) -> bool {
    let label = bare(&row.label);
    crate::menus::steady(label) == crate::menus::steady(name)
        || (matches!(name, "Undo" | "Redo" | "Repeat Last Command")
            && label.starts_with(name)
            && label[name.len()..].starts_with(' '))
        // A Soundboard pad's row also says what it holds.
        || (name.starts_with("Pad ")
            && label
                .strip_prefix(name)
                .is_some_and(|r| r == " (empty)" || r.starts_with(": ")))
}

/// The row of the command at `path` ("Menu > Item" or "Menu > Submenu > Item"), and how it is
/// chosen.
pub(crate) fn row_at<'a>(menus: &'a mut [Menu], path: &str) -> Option<(&'a mut Row, String)> {
    let parts: Vec<&str> = path.split(" > ").collect();
    let ([top, between @ .., last], true) = (parts.as_slice(), parts.len() > 1) else {
        return None;
    };
    let m = menus.iter_mut().find(|m| m.label == *top)?;
    // The rows on the way down, as the key of the submenu they lead to.
    let mut key = String::new();
    for name in between {
        let rows = match m.subs.get(&key) {
            Some(d) => &d.rows,
            None => &m.dropdown.rows,
        };
        let at = rows.iter().position(|r| is(r, name))?;
        if !key.is_empty() {
            key.push('/');
        }
        key += &at.to_string();
        m.subs.get(&key)?;
    }
    let mut how = format!("{top} > ");
    if !key.is_empty() {
        how += &format!("{} > ", m.sub_path(&key));
    }
    let rows = match m.subs.get_mut(&key) {
        Some(d) => &mut d.rows,
        None => &mut m.dropdown.rows,
    };
    let row = rows
        .iter_mut()
        .find(|r| r.kind == Kind::Item && is(r, last))?;
    how += &row.label;
    Some((row, how))
}

impl Shortcuts {
    /// The menus say the shortcuts the user gave.
    pub fn show(&self, menus: &mut [Menu]) {
        for (id, chords) in self.map.overrides() {
            if let Some((row, _)) = row_at(menus, path_of(&id)) {
                row.shortcut = chords.first().cloned().unwrap_or_default();
            }
        }
    }
}

impl View {
    /// What a key chooses in the menus now: `None` when it is no command's, an empty name when its
    /// command cannot be used now.
    pub fn command_for(&self, press: &crate::keys::Press) -> Option<String> {
        let chord = parse_chord(&press.text())?;
        let id = self.shortcuts.map.action_for(&chord)?;
        let mut menus = self.live_menus().into_owned();
        let (row, how) = row_at(&mut menus, path_of(id))?;
        Some(if row.disabled { String::new() } else { how })
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    /// Reads the user's changes from the settings folder.
    pub fn load_shortcuts(&mut self) {
        let Some(dir) = &self.settings_dir else {
            return;
        };
        match crate::session::keymap::load_user_keymap(dir) {
            Ok(b) => self
                .shortcuts
                .map
                .set_overrides(&b.into_iter().collect::<Vec<_>>()),
            Err(e) => self.chosen = Some(e.to_string()),
        }
    }

    pub(crate) fn save_shortcuts(&mut self) {
        let Some(dir) = &self.settings_dir else {
            return;
        };
        let changed = self.shortcuts.map.overrides().into_iter().collect();
        if let Err(e) = crate::session::keymap::save_user_keymap(dir, changed) {
            self.chosen = Some(e.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Press;
    use crate::shell::Scene;

    fn press(ctrl: bool, shift: bool, key: &str) -> Press {
        Press {
            ctrl,
            alt: false,
            shift,
            key: key.into(),
        }
    }

    #[test]
    fn a_pad_is_found_whatever_it_holds() {
        let mut v = View::demo(Scene::Multitrack);
        v.shortcuts.map.assign("soundboard.pad-2", "J").unwrap();
        let how = v.command_for(&press(false, false, "J"));
        let empty = "Multitrack > Soundboard > Pad 2 (empty)";
        assert_eq!(how.as_deref(), Some(empty));
        v.set_pad(1, Some("/sounds/Sting.wav"));
        let how = v.command_for(&press(false, false, "J"));
        let full = "Multitrack > Soundboard > Pad 2: Sting";
        assert_eq!(how.as_deref(), Some(full));
    }

    #[test]
    fn a_second_key_and_a_changed_key_find_their_command() {
        let mut v = View::demo(Scene::Multitrack);
        // F8 is a second key for a cue marker, which no menu row shows.
        let how = v.command_for(&press(false, false, "F8"));
        assert!(how.is_some_and(|h| h.contains("Cue Marker")));
        let id = commands()
            .iter()
            .find(|c| c.path == "File > New Session")
            .unwrap();
        v.shortcuts.map.assign(&id.id, "Ctrl+Shift+F9").unwrap();
        let how = v.command_for(&press(true, true, "F9"));
        assert_eq!(how.as_deref(), Some("File > New Session..."));
        assert_ne!(
            v.command_for(&press(true, false, "N")).as_deref(),
            Some("File > New Session...")
        );
        let menus = v.live_menus();
        let row = menus[0].dropdown.rows.iter();
        let mut row = row.filter(|r| r.label == "New Session...");
        assert_eq!(row.next().unwrap().shortcut, "Ctrl+Shift+F9");
    }

    #[test]
    fn most_commands_have_their_row() {
        let v = View::demo(Scene::Multitrack);
        let mut menus = v.live_menus().into_owned();
        let missing: Vec<&str> = commands()
            .iter()
            .map(|c| c.path.as_str())
            .filter(|p| row_at(&mut menus, p).is_none())
            .collect();
        let share = missing.len() * 100 / commands().len();
        assert!(share < 12, "{share}% have none: {missing:#?}");
    }
}
