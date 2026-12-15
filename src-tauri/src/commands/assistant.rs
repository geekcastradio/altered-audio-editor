// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Commands for the assistant bridge (`crate::mcp_bridge`). Thin: the
//! interface turns the two Settings switches into `assistant_configure`,
//! and answers tool calls with `assistant_answer`.

use serde_json::Value;
use tauri::State;

use crate::mcp_bridge::{Bridge, Status};

/// Applies the two switches (read, change). Off for both closes the pipe.
#[tauri::command]
pub fn assistant_configure(
    bridge: State<'_, Bridge>,
    read: bool,
    change: bool,
) -> Result<Status, String> {
    bridge.configure(read, change)
}

/// Whether the pipe is open and how many programs are connected.
#[tauri::command]
pub fn assistant_status(bridge: State<'_, Bridge>) -> Status {
    bridge.status()
}

/// The interface says whether it can answer tool calls.
#[tauri::command]
pub fn assistant_ready(bridge: State<'_, Bridge>, ready: bool) {
    bridge.forward().set_ready(ready);
}

/// The interface's answer to one `assistant-request` event. False when the
/// caller had already given up waiting.
#[tauri::command]
pub fn assistant_answer(
    bridge: State<'_, Bridge>,
    id: u64,
    ok: bool,
    result: Option<Value>,
    error: Option<String>,
) -> bool {
    let answer = if ok {
        Ok(result.unwrap_or(Value::Null))
    } else {
        Err(error.unwrap_or_else(|| "The editor could not do that.".into()))
    };
    bridge.forward().answer(id, answer)
}

/// Where the companion program sits: next to the editor's own file. None when
/// this build has no companion (a development build, or a failed release step).
#[tauri::command]
pub fn assistant_companion() -> Option<String> {
    companion_beside(&std::env::current_exe().ok()?)
}

fn companion_beside(exe: &std::path::Path) -> Option<String> {
    let name = if cfg!(windows) {
        "altered-audio-mcp.exe"
    } else {
        "altered-audio-mcp"
    };
    let path = exe.parent()?.join(name);
    path.is_file().then(|| path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_companion_is_found_only_when_it_sits_beside_the_editor() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Altered Audio Editor.exe");
        std::fs::write(&exe, b"").unwrap();
        assert_eq!(companion_beside(&exe), None);
        let name = if cfg!(windows) {
            "altered-audio-mcp.exe"
        } else {
            "altered-audio-mcp"
        };
        std::fs::write(dir.path().join(name), b"").unwrap();
        let found = companion_beside(&exe).unwrap();
        assert!(found.ends_with(name));
    }
}
