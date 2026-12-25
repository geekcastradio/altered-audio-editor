// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The updater for the native interface. That interface has no Tauri app of its own, so it starts
//! this same program with `AAE_UPDATE` set; no window opens, the signed updater does its work, and
//! the answer goes back as lines of JSON. The signature check, the one address it reads and the
//! rule that nothing is installed without a click are the same as in the web interface.
//!
//! - `check` answers `{"found": ...}` (null when up to date) or `{"error": "..."}`.
//! - `install` downloads, answers `{"ready": true}`, and waits for a line on its input. By then the
//!   window that asked has closed, so the installer finds no open copy of the program.

use std::io::{BufRead, Write};

use serde_json::json;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

use crate::commands::update::{can_install, info_of};

pub const ENV: &str = "AAE_UPDATE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Check,
    Install,
}

fn job_of(v: &str) -> Option<Job> {
    match v {
        "check" => Some(Job::Check),
        "install" => Some(Job::Install),
        _ => None,
    }
}

/// What this run was started for. The name is taken out of the environment, so the program an
/// installer starts afterwards opens as usual.
pub fn asked() -> Option<Job> {
    let job = job_of(&std::env::var(ENV).ok()?);
    std::env::remove_var(ENV);
    job
}

fn say(v: &serde_json::Value) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

async fn work(app: &AppHandle, job: Job) -> Result<(), String> {
    let text = |e: tauri_plugin_updater::Error| e.to_string();
    let found = app.updater().map_err(text)?.check().await.map_err(text)?;
    if job == Job::Check {
        say(&json!({ "found": found.as_ref().map(info_of) }));
        return Ok(());
    }
    if !can_install() {
        return Err(
            "This copy cannot update itself. Download the new version from the releases page."
                .into(),
        );
    }
    let update = found.ok_or("There is no newer version.")?;
    let bytes = update.download(|_, _| {}, || {}).await.map_err(text)?;
    say(&json!({ "ready": true }));
    // Only the word that the window is about to close starts the installer. If the window went
    // away without saying it, nothing is installed.
    let mut line = String::new();
    let told = std::io::stdin().lock().read_line(&mut line);
    if told.is_err() || line.trim() != "go" {
        return Ok(());
    }
    std::thread::sleep(std::time::Duration::from_secs(2));
    update.install(bytes).map_err(text)?;
    app.restart()
}

pub fn run(job: Job, mut context: tauri::Context) {
    context.config_mut().app.windows.clear();
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let done = work(&app, job).await;
                if let Err(e) = &done {
                    say(&json!({ "error": e }));
                }
                app.exit(i32::from(done.is_err()));
            });
            Ok(())
        })
        .build(context);
    match built {
        Ok(app) => app.run(|_, _| {}),
        Err(e) => say(&json!({ "error": e.to_string() })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_jobs_are_taken() {
        assert_eq!(job_of("check"), Some(Job::Check));
        assert_eq!(job_of("install"), Some(Job::Install));
        assert_eq!(job_of(""), None);
        assert_eq!(job_of("1"), None);
    }
}
