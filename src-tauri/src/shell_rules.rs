// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Small interface rules a native shell needs: the theme choices and which theme to draw, which
//! side the L and R listening buttons show as the only one heard and what a press does, and the
//! channel names read from an ASIO driver. The Rust copy of `src/app/theme.ts`,
//! `src/stores/mono-check.ts` and `src/app/asio-names.ts`, tested against
//! `shared-fixtures/shell-rules.json`.

use crate::js_compat::js_round;
use std::collections::HashMap;

/// The theme choices, in the order the tool strip shows them, with their hover text.
pub const THEME_CHOICES: [(&str, &str, &str); 3] = [
    ("light", "Light Mode", "Light panels, for bright rooms."),
    (
        "system",
        "Sync with System",
        "Follow your computer's light or dark setting, and change when it does.",
    ),
    (
        "dark",
        "Dark Mode",
        "Dark panels, easier on the eyes for long sessions.",
    ),
];

/// The theme to draw: light, dark or classic. `choice` is one of `light`, `system`, `dark` or
/// `classic`; `system_light` is whether the computer is set to light.
pub fn effective_theme(choice: &str, system_light: bool) -> String {
    if choice == "system" {
        return if system_light { "light" } else { "dark" }.to_string();
    }
    choice.to_string()
}

/// Which sides are muted while listening. Not saved, and exports never see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListenMute {
    pub left: bool,
    pub right: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Which side is the only one heard, or `None` when both are. The L and R buttons show this.
pub fn solo_side(m: ListenMute) -> Option<Side> {
    match (m.left, m.right) {
        (false, true) => Some(Side::Left),
        (true, false) => Some(Side::Right),
        _ => None,
    }
}

/// Hear one side only. Picking the side that is already the only one heard brings both back.
pub fn solo(m: ListenMute, side: Side) -> ListenMute {
    if solo_side(m) == Some(side) {
        ListenMute::default()
    } else {
        ListenMute {
            left: side == Side::Right,
            right: side == Side::Left,
        }
    }
}

/// Mutes or unmutes one side.
pub fn toggle(m: ListenMute, side: Side) -> ListenMute {
    match side {
        Side::Left => ListenMute { left: !m.left, ..m },
        Side::Right => ListenMute {
            right: !m.right,
            ..m
        },
    }
}

/// Input channel names read from ASIO drivers, kept for this run so pickers can show "Mic 1"
/// in place of "Channel 1".
#[derive(Debug, Default)]
pub struct AsioNames {
    names: HashMap<String, Vec<String>>,
}

impl AsioNames {
    /// Remembers a driver's input channel names.
    pub fn remember(&mut self, driver: &str, inputs: &[String]) {
        self.names.insert(driver.to_string(), inputs.to_vec());
    }

    /// The driver's own name for input channel `c` (counted from 1), or "" when unknown.
    pub fn input_name(&self, driver: &str, c: i64) -> String {
        usize::try_from(c - 1)
            .ok()
            .and_then(|i| self.names.get(driver)?.get(i))
            .cloned()
            .unwrap_or_default()
    }

    /// A picker label: the driver's name for the channel, else `Channel 3`.
    pub fn channel_label(&self, driver: &str, c: i64) -> String {
        let n = self.input_name(driver, c);
        if n.is_empty() {
            format!("Channel {c}")
        } else {
            format!("{n} ({c})")
        }
    }
}

/// How long a request to open a Properties section stays valid, in milliseconds.
pub const FRESH_MS: f64 = 2000.0;

/// True when a section request made at `at` (ms) is still valid at `now`. A request made
/// before now by less than `FRESH_MS` counts; one from the future never does.
pub fn is_fresh(at: Option<f64>, now: f64) -> bool {
    at.is_some_and(|at| now - at >= 0.0 && now - at < FRESH_MS)
}

/// Keeps a floating window of `w` x `h` with its title bar on screen in a view of `vw` x `vh`.
pub fn clamp_box(x: f64, y: f64, w: f64, _h: f64, vw: f64, vh: f64) -> (f64, f64) {
    let cx = x.max(0.0).min((vw - w.min(vw)).max(0.0));
    let cy = y.max(0.0).min((vh - 32.0).max(0.0));
    (js_round(cx), js_round(cy))
}
