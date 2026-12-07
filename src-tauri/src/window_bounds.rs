// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Where the window reopens: the Rust copy of `src/app/window-bounds.ts`, tested against
//! `shared-fixtures/window-bounds.json`. Sizes and positions are physical pixels. A saved
//! position is used only when part of the window would still be on a connected screen.

use serde_json::Value;

use crate::js_compat::js_round;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub size: (f64, f64),
    pub position: Option<(f64, f64)>,
    pub maximized: bool,
}

pub const MIN_WIDTH: f64 = 1024.0;
pub const MIN_HEIGHT: f64 = 640.0;
/// How much of the title bar must be on a screen, in pixels, for a saved position to count.
const VISIBLE: f64 = 120.0;

fn int(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .map(js_round)
}

/// Reads a saved value. Anything that is not a whole, sensible window is dropped (None).
pub fn sanitize_bounds(raw: &Value) -> Option<WindowBounds> {
    let o = raw.as_object()?;
    let x = int(o.get("x"))?;
    let y = int(o.get("y"))?;
    let w = int(o.get("width"))?;
    let h = int(o.get("height"))?;
    if !(MIN_WIDTH..=20000.0).contains(&w) || !(MIN_HEIGHT..=20000.0).contains(&h) {
        return None;
    }
    if x.abs() > 40000.0 || y.abs() > 40000.0 {
        return None;
    }
    Some(WindowBounds {
        x,
        y,
        width: w,
        height: h,
        maximized: o.get("maximized") == Some(&Value::Bool(true)),
    })
}

/// Whether the title bar has at least `VISIBLE` pixels across and some height on one screen.
pub fn on_a_screen(b: &WindowBounds, screens: &[Screen]) -> bool {
    screens.iter().any(|s| {
        let across = (b.x + b.width).min(s.x + s.width) - b.x.max(s.x);
        let down = b.y >= s.y - 20.0 && b.y <= s.y + s.height - 40.0;
        across >= VISIBLE && down
    })
}

/// What to do at start: None leaves the window as the app made it.
pub fn plan_restore(saved: Option<&WindowBounds>, screens: &[Screen]) -> Option<Plan> {
    let s = saved?;
    Some(Plan {
        size: (s.width, s.height),
        position: on_a_screen(s, screens).then_some((s.x, s.y)),
        maximized: s.maximized,
    })
}
