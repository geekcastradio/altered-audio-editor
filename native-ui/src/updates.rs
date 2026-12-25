// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Help > Check for Updates. The check and the install are the app's own signed updater, run by
//! this same program started without a window (`update_helper.rs`). Nothing here goes online, and
//! nothing is installed without a click.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use serde_json::Value;

use crate::app_text::{parse_changes, Change};
use crate::form::{Face, Form};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::View;
use crate::theme::*;
use crate::update_notes::{update_due, UpdateEvery};

const PAGE: &str = "https://github.com/geekcastradio/altered-audio-editor/releases";

/// A newer version, as the updater describes it.
#[derive(Clone, Debug)]
pub struct Newer {
    version: String,
    current: String,
    changes: Vec<Change>,
    can_install: bool,
}

/// The program at work on an update, without a window.
#[derive(Debug)]
struct Helper {
    child: Child,
    /// What it said, once.
    said: Receiver<Value>,
    input: Option<ChildStdin>,
}

#[derive(Debug, Default)]
pub struct Updates {
    helper: Option<Helper>,
    /// It is a check that was not asked for by hand: an answer that is not news stays quiet.
    quiet: bool,
    /// Leaving is for an update: once nothing unsaved is left, download instead of closing.
    pub leaving: bool,
    /// The program to start, when it is not this one (tests).
    pub program: Option<PathBuf>,
    looked: bool,
}

impl Drop for Updates {
    fn drop(&mut self) {
        // An installer waiting for the word is left to itself only when it was given.
        if let Some(h) = self.helper.as_mut().filter(|h| h.input.is_some()) {
            let _ = h.child.kill();
        }
    }
}

impl Newer {
    fn read(v: &Value) -> Option<Self> {
        let text = |k: &str| v[k].as_str().map(String::from);
        Some(Self {
            version: text("version")?,
            current: text("current").unwrap_or_default(),
            changes: parse_changes(v["notes"].as_str()),
            can_install: v["canInstall"] == true,
        })
    }

    pub(crate) fn body(&self, f: &mut Form) {
        f.para(
            &format!(
                "Version {} is available. You have version {}.",
                self.version, self.current
            ),
            TEXT,
        );
        let mut last = None;
        for c in &self.changes {
            if last != Some(c.kind) {
                last = Some(c.kind);
                let b = f.at(0.0, f.width(), 20.0);
                f.text(b, c.kind.label(), FONT_SIZE, TEXT, Face::Strong);
                f.y += 24.0;
            }
            f.para(&format!("\u{2022} {}", c.text), TEXT_DIM);
        }
        f.para(
            if self.can_install {
                "Save your work first. The update downloads, installs and restarts the app."
            } else {
                "This copy cannot update itself (the portable zip, or a system without installer updates). Download the new version from the releases page."
            },
            TEXT_DIM,
        );
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let mut out = vec![foot("Later", "close"), foot("Release Page", "update-page")];
        if self.can_install {
            out.push(foot("Install and Restart", "update-install").main());
        }
        out
    }
}

/// This program. An AppImage is started from its own file, so it outlives this window.
fn this_program() -> std::io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE").filter(|p| !p.is_empty()) {
        Some(p) => Ok(p.into()),
        None => std::env::current_exe(),
    }
}

fn start(program: Option<&PathBuf>, job: &str) -> std::io::Result<Helper> {
    let exe = match program {
        Some(p) => p.clone(),
        None => this_program()?,
    };
    let mut child = Command::new(exe)
        .env("AAE_UPDATE", job)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let input = child.stdin.take();
    let out = child.stdout.take();
    let (tx, said) = channel();
    std::thread::spawn(move || {
        let lines = out.into_iter().flat_map(|o| BufReader::new(o).lines());
        // Anything else a library prints is not an answer.
        let answer = lines.map_while(Result::ok).find_map(|l| {
            serde_json::from_str::<Value>(&l)
                .ok()
                .filter(Value::is_object)
        });
        if let Some(v) = answer {
            let _ = tx.send(v);
        }
    });
    Ok(Helper { child, said, input })
}

impl View {
    /// Runs Help > Check for Updates. False when `path` is something else.
    pub(crate) fn update_command(&mut self, path: &str) -> bool {
        if path != "Help > Check for Updates..." {
            return false;
        }
        self.check_update(false);
        true
    }

    fn check_update(&mut self, quiet: bool) {
        if self.updates.helper.is_some() {
            return;
        }
        match start(self.updates.program.as_ref(), "check") {
            Ok(h) => {
                self.updates.helper = Some(h);
                self.updates.quiet = quiet;
                if !quiet {
                    self.chosen = Some("Checking for updates\u{2026}".into());
                }
            }
            Err(e) if !quiet => self.went_wrong(&format!("Could not check for updates: {e}")),
            Err(_) => {}
        }
    }

    /// Once, after the window opened: the check that is off unless it was turned on in Settings.
    pub fn look_for_updates(&mut self) {
        if std::mem::replace(&mut self.updates.looked, true) {
            return;
        }
        let s = self.saved_value("app.settings");
        let every = if s["updateEvery"] == "launch" {
            UpdateEvery::Launch
        } else {
            UpdateEvery::Week
        };
        let last = s["lastUpdateCheck"].as_f64().unwrap_or(0.0);
        let now = crate::modal::now_ms();
        if update_due(s["updateCheck"] == true, last, now, every) && !self.playing {
            self.check_update(true);
        }
    }

    /// Takes in what the updater said. True while it is at work.
    pub fn poll_updates(&mut self) -> bool {
        let Some(h) = &mut self.updates.helper else {
            return false;
        };
        let said = match h.said.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {
                serde_json::json!({ "error": "the updater stopped without an answer" })
            }
        };
        let quiet = self.updates.quiet;
        if said["ready"] == true {
            // Downloaded and its signature checked. The installer starts once this has closed.
            if let Some(mut i) = h.input.take() {
                let _ = writeln!(i, "go");
            }
            self.want_exit = true;
            return false;
        }
        if let Some(h) = self.updates.helper.take() {
            // Its answer is all that was wanted. Reaped on a thread of its own.
            let mut child = h.child;
            std::thread::spawn(move || child.wait());
        }
        if let Some(e) = said["error"].as_str() {
            self.discard = false;
            if !quiet {
                self.went_wrong(&format!("Could not check for or install the update: {e}"));
            }
            return false;
        }
        let now = crate::modal::now_ms();
        self.save_preference("app.settings", |v| v["lastUpdateCheck"] = now.into());
        match Newer::read(&said["found"]) {
            None if quiet => {}
            None => {
                self.chosen = Some(format!(
                    "You have the latest version ({}).",
                    env!("AAE_VERSION")
                ));
            }
            // Chosen in Settings. It asks about unsaved work first, as File > Exit does.
            Some(n) if quiet && self.prefs.install && n.can_install => {
                self.chosen = Some(format!(
                    "Installing version {} and restarting...",
                    n.version
                ));
                self.update_act("update-install");
            }
            // Nothing opens over the work when nobody asked.
            Some(n) if quiet => {
                self.chosen = Some(format!(
                    "Version {} is available. Help > Check for Updates shows what is new.",
                    n.version
                ));
            }
            Some(n) => {
                self.close_modal();
                self.dialog = None;
                self.modal = Some(Modal {
                    kind: Kind::Newer(n),
                    job: None,
                });
                self.chosen = None;
            }
        }
        false
    }

    pub(crate) fn update_act(&mut self, what: &str) {
        match what {
            "update-page" => self.want_page = Some(PAGE),
            "update-install" => {
                self.close_modal();
                // The same questions about unsaved work as File > Exit.
                self.leave(crate::window_commands::After::Exit);
                self.updates.leaving = true;
            }
            _ => {}
        }
    }

    /// The window is about to close. True when it is for an update that has yet to be
    /// downloaded: the window stays until that is done.
    pub fn update_instead(&mut self) -> bool {
        if !std::mem::take(&mut self.updates.leaving) || self.updates.helper.is_some() {
            return false;
        }
        match start(self.updates.program.as_ref(), "install") {
            Ok(h) => {
                self.updates.helper = Some(h);
                self.updates.quiet = false;
                self.chosen = Some(
                    "Downloading the update\u{2026} The program restarts when it is in.".into(),
                );
            }
            Err(e) => self.went_wrong(&format!("The update did not install: {e}")),
        }
        true
    }
}
