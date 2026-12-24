// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The swap seam's commands. Unless it is switched on (Settings, Experimental, or
//! `AAE_TWIN_CHECK`) they refuse, so a normal run never reaches the Rust copies. See
//! `crate::twin_check` for the modes.

use std::io::Write;

use serde_json::Value;
use tauri::State;

use crate::app_core::AppCore;
use crate::twin_check::{self, Mode};

/// The log of differences, in the settings folder.
const LOG_FILE: &str = "twin-parity.log";
/// Stop writing when the log is this big, so it can never fill the disk.
const LOG_LIMIT: u64 = 1_000_000;

/// `off`, `shadow` or `swap`.
#[tauri::command]
pub fn twin_mode() -> String {
    twin_check::mode().id().to_string()
}

/// Opens the native window beside this one, so the two can be compared side by side.
#[tauri::command]
pub fn open_native_ui() -> Result<(), String> {
    crate::ui_switch::launch_native()
}

/// Works out the Rust answer for `name` and compares it with the TypeScript one. Returns the
/// difference, if any; a difference or a rule Rust cannot answer is also written to the log.
#[tauri::command]
pub fn twin_compare(
    core: State<'_, AppCore>,
    name: String,
    input: Value,
    ts: Value,
) -> Result<Option<String>, String> {
    if twin_check::mode() == Mode::Off {
        return Err("The swap seam is off.".into());
    }
    let result = twin_check::compare(&name, &input, &ts);
    let message = match &result {
        Ok(Some(d)) => Some(d.clone()),
        Err(e) => Some(format!("Rust could not answer: {e}")),
        Ok(None) => None,
    };
    if let Some(m) = message {
        log(&core, &name, &m, &input);
    }
    result
}

/// The Rust answer for `name`, for callers that use it in place of the TypeScript one.
#[tauri::command]
pub fn twin_run(name: String, input: Value) -> Result<Value, String> {
    if twin_check::mode() != Mode::Swap {
        return Err("The swap seam is not in swap mode.".into());
    }
    twin_check::rust_output(&name, &input)
}

/// Best effort: a log that cannot be written never gets in the way.
fn log(core: &AppCore, name: &str, message: &str, input: &Value) {
    let Ok(dir) = core.config_dir() else { return };
    let path = dir.join(LOG_FILE);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LOG_LIMIT) {
        return;
    }
    let line = twin_check::log_line(&chrono::Utc::now().to_rfc3339(), name, message, input);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = f.write_all(line.as_bytes());
    }
}
