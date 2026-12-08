// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Hybrid step A1 spike. A web view fills the window. A native child window with a wgpu
//! surface sits over a placeholder box in the page. The page sends the box rectangle, and
//! says when a menu, floating panel, dialog or tooltip opens. The log records what happened
//! so the six checks in the plan can be answered from it. Windows only.

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    println!("The airspace spike runs on Windows only.");
}
