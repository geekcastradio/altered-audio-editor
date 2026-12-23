// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Keyboard shortcuts for the menu items. The menu dumps hold each item's shortcut as the web
//! interface shows it ("Ctrl+Shift+N", "Alt+0", "M", "ArrowDown"); a key press that matches the
//! shortcut of an item that is on in the scene chooses that item, as a click on it would.

use crate::menus::{menus_for, Kind};
use crate::shell::Scene;

/// A key press, in the web interface's terms: held modifiers and the key's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl Press {
    /// The text a menu shows for this press: `Ctrl+Alt+Shift+Key`.
    pub fn text(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        s.push_str(&self.key);
        s
    }
}

/// The menu item whose shortcut is `press`, and that is on in `scene`: its choice path
/// (`Menu > Item` or `Menu > Submenu > Item`).
pub fn choice_for(scene: Scene, press: &Press) -> Option<String> {
    let want = press.text();
    for m in menus_for(scene) {
        for row in &m.dropdown.rows {
            if row.kind == Kind::Item && !row.disabled && row.shortcut == want {
                return Some(format!("{} > {}", m.label, row.label));
            }
        }
        for (k, sub) in &m.subs {
            let parent = k.parse::<usize>().ok().and_then(|i| m.dropdown.rows.get(i));
            for row in &sub.rows {
                if row.kind == Kind::Item && !row.disabled && row.shortcut == want {
                    let p = parent.map_or("", |r| r.label.as_str());
                    return Some(format!("{} > {} > {}", m.label, p, row.label));
                }
            }
        }
    }
    None
}

/// The shortcut name of an egui key, as the menus write it.
pub fn key_name(key: egui::Key) -> Option<String> {
    use egui::Key::*;
    let s = match key {
        ArrowDown => "ArrowDown",
        ArrowLeft => "ArrowLeft",
        ArrowRight => "ArrowRight",
        ArrowUp => "ArrowUp",
        Backspace => "Backspace",
        Delete => "Delete",
        End => "End",
        Enter => "Enter",
        Home => "Home",
        PageDown => "PageDown",
        PageUp => "PageUp",
        Space => "Space",
        Tab => "Tab",
        Comma => ",",
        Minus => "-",
        Period => ".",
        Slash => "/",
        Equals | Plus => "=",
        Backslash => "\\",
        Num0 => "0",
        Num1 => "1",
        Num2 => "2",
        Num3 => "3",
        Num4 => "4",
        Num5 => "5",
        Num6 => "6",
        Num7 => "7",
        Num8 => "8",
        Num9 => "9",
        F1 => "F1",
        F2 => "F2",
        F3 => "F3",
        F4 => "F4",
        F5 => "F5",
        F6 => "F6",
        F7 => "F7",
        F8 => "F8",
        F9 => "F9",
        F10 => "F10",
        F11 => "F11",
        F12 => "F12",
        other => {
            let n = format!("{other:?}");
            return (n.len() == 1 && n.chars().all(|c| c.is_ascii_uppercase())).then_some(n);
        }
    };
    Some(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(ctrl: bool, alt: bool, shift: bool, key: &str) -> Press {
        Press {
            ctrl,
            alt,
            shift,
            key: key.into(),
        }
    }

    #[test]
    fn a_press_finds_the_menu_item_with_that_shortcut() {
        // Ctrl+Shift+N is New Audio File in the File menu.
        assert_eq!(
            choice_for(Scene::Waveform, &press(true, false, true, "N")).as_deref(),
            Some("File > New Audio File...")
        );
        // Shift+T is Convert Sample Type, but it is off with no file open.
        assert_eq!(
            choice_for(Scene::Empty, &press(false, false, true, "T")),
            None
        );
        assert!(choice_for(Scene::Waveform, &press(false, false, true, "T")).is_some());
        // A key with no shortcut finds nothing.
        assert_eq!(
            choice_for(Scene::Waveform, &press(true, true, true, "Q")),
            None
        );
    }

    #[test]
    fn keys_are_named_as_the_menus_name_them() {
        assert_eq!(key_name(egui::Key::A).as_deref(), Some("A"));
        assert_eq!(key_name(egui::Key::Num0).as_deref(), Some("0"));
        assert_eq!(key_name(egui::Key::ArrowDown).as_deref(), Some("ArrowDown"));
        assert_eq!(key_name(egui::Key::Comma).as_deref(), Some(","));
    }
}
