// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What happens around the start: unsaved work of a run that did not end well is offered back, the
//! cache is tidied, the Network Library is looked at when Settings ask for it, and files opened
//! from the system's file manager go to the window that is open already instead of to another one.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::form::Form;
use crate::modal::{foot, Foot, Kind, Modal};
use crate::session::file::{clear_autosave, find_recoverable, Recoverable};
use crate::shell::View;
use crate::theme::*;

/// How long after the start the cache is tidied, once nothing is being opened, and how often its
/// size is looked at after that.
const TIDY_AFTER: Duration = Duration::from_secs(30);
const LOOK_EVERY: Duration = Duration::from_secs(600);
/// Freeing less than this is not worth a word.
const WORTH_SAYING: u64 = 50_000_000;

/// Where the audio the engine makes for itself goes: reversed and masked copies of files, and
/// pre-rendered tracks. Until this is set a reversed clip has no copy to play.
pub fn use_cache(root: &Path) {
    crate::engine::reverse::set_dir(root.join("Reversed"));
    crate::engine::clip_mask::set_dir(root.join("Masked"));
    crate::prerender::set_cache(root);
}

/// What every start does for the settings folder, once this is the only window: half-written
/// exports of a run that died are removed, and the settings are backed up, always before a new
/// version first uses them.
#[cfg(all(feature = "media", not(test)))]
pub fn look_after(dir: &Path, version: &'static str) {
    crate::export::parts::set_folder(dir);
    crate::export::parts::sweep();
    let Some(backups) = backups_of(dir) else {
        return;
    };
    let dir = dir.to_path_buf();
    // Read before the window writes any setting: the copying itself is quick, a few small files.
    crate::backup::on_launch(&dir, &backups, version);
}

/// Where the backups of the settings in `own` are kept: beside the settings of a portable copy, or
/// in Documents.
pub fn backups_of(own: &Path) -> Option<PathBuf> {
    if own.ends_with(Path::new("data").join("config")) {
        return Some(own.parent()?.join("Backups"));
    }
    // Settings kept anywhere but the usual place keep their backups beside them.
    let usual = crate::ui_switch::settings_dir();
    let docs = dirs::document_dir().filter(|_| usual.as_deref() == Some(own));
    Some(
        docs.map_or(own.to_path_buf(), |d| d.join("Altered Audio"))
            .join("Backups"),
    )
}

/// The question about work that was not saved.
#[derive(Clone, Debug)]
pub struct Recover(Recoverable);

impl Recover {
    pub(crate) fn body(&self, f: &mut Form) {
        let note = &self.0.note;
        let file = note.original_path.as_deref().and_then(Path::file_stem);
        let name = file.map_or(note.name.clone(), |n| n.to_string_lossy().into_owned());
        let at = note.saved_at.with_timezone(&chrono::Local);
        let at = at.format("%B %-d, %Y at %-I:%M %p");
        f.para(
            &format!("Altered Audio Editor did not close normally. \"{name}\" has unsaved work from {at}. Recover it?"),
            TEXT,
        );
    }

    pub(crate) fn feet() -> Vec<Foot> {
        vec![
            foot("Discard", "discard"),
            foot("Recover", "recover").main(),
        ]
    }
}

/// Recovered work that is on its way to the window.
#[derive(Clone, Debug)]
pub struct Recovered {
    /// The file it is read from.
    pub file: PathBuf,
    /// Where Save puts it: beside the session it was made from. None asks.
    target: Option<PathBuf>,
    from: Recoverable,
}

/// The place for a session recovered from `original`, which is never written over from here.
fn beside(original: &Path) -> PathBuf {
    let stem = original.file_stem().unwrap_or_default().to_string_lossy();
    match stem.ends_with(" (native edit)") {
        true => original.to_path_buf(),
        false => original.with_file_name(format!("{stem} (native edit).altaudio")),
    }
}

/// What is looked at on another thread after the start.
#[derive(Debug, Default)]
pub struct Tidy {
    next: Option<Instant>,
    heard: Option<Receiver<Vec<String>>>,
    first: bool,
    warned: bool,
}

impl View {
    /// Takes the language named in the saved settings. A list that cannot be read is said, and the
    /// interface is English.
    pub fn speak(&mut self) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        let code = self.saved_value(crate::lang::PREF_KEY);
        let Some(code) = code.as_str().filter(|c| !c.is_empty() && *c != "en") else {
            return crate::lang::set(None);
        };
        match crate::lang::read(&dir, code) {
            Ok(words) => crate::lang::set(Some(words)),
            Err(e) => self.went_wrong(&format!("The language could not be used: {e}")),
        }
    }

    fn autosaves(&self) -> Option<PathBuf> {
        Some(self.settings_dir.as_ref()?.join("autosave"))
    }

    /// Offers the newest work a run left behind. True when there is some.
    pub fn offer_recovery(&mut self) -> bool {
        let found = self.autosaves().map(|d| find_recoverable(&d));
        let Some(first) = found.and_then(|f| f.into_iter().next()) else {
            return false;
        };
        self.modal = Some(Modal::of(Kind::Recover(Recover(first))));
        true
    }

    pub(crate) fn recover_act(&mut self, what: &str) {
        let Some(Kind::Recover(r)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        let from = r.0.clone();
        match what {
            "discard" => {
                self.close_modal();
                if let Some(dir) = self.autosaves() {
                    clear_autosave(&dir, from.note.session_id);
                }
                // An older one is asked about next.
                if !self.offer_recovery() {
                    self.open_welcome();
                }
            }
            "recover" => {
                self.close_modal();
                if let Err(e) = self.recover(from) {
                    self.went_wrong(&e);
                }
            }
            _ => {}
        }
    }

    /// Opens a copy of the autosave, as a session that has not been saved.
    fn recover(&mut self, from: Recoverable) -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("aae-new-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join(format!("{}.altaudio", from.note.session_id));
        std::fs::copy(&from.autosave, &file).map_err(|e| e.to_string())?;
        self.recovered = Some(Recovered {
            file: file.clone(),
            target: from.note.original_path.as_deref().map(beside),
            from,
        });
        self.want_session = Some((file, true));
        Ok(())
    }

    /// The session at `path` is in the window. Recovered work is not saved, and has a copy of its
    /// own before the one it came from goes.
    pub fn recovered_opened(&mut self, path: &Path) {
        let Some(r) = self.recovered.take_if(|r| r.file == path) else {
            return;
        };
        self.unsaved_new = r.target.is_none();
        self.save_to = r.target;
        self.history.clear(Some("Recovered"));
        self.history.mark_unsaved();
        self.chosen = Some("Recovered. Save it to keep it.".into());
        self.keep_copy();
        let kept = self.session_source.as_ref().map(|s| &s.0);
        let kept = kept.is_some_and(|p| self.autosave.has(p));
        if let (true, Some(dir)) = (kept, self.autosaves()) {
            clear_autosave(&dir, r.from.note.session_id);
        }
    }

    /// What the window's title bar says.
    pub fn window_title(&self) -> String {
        let wave = self.scene == crate::shell::Scene::Waveform;
        let (name, dirty) = match self.has_session() || !wave {
            true => (self.name.as_str(), self.session_dirty()),
            false => (self.wave.name.as_str(), false),
        };
        let star = if dirty { " *" } else { "" };
        match name.is_empty() {
            true => "Altered Audio Editor".into(),
            false => format!("{name}{star} - Altered Audio Editor"),
        }
    }

    /// Once a frame: looks after the cache and the Network Library away from the window.
    pub fn tidy_tick(&mut self) -> Option<Duration> {
        if let Some(said) = self.tidy.heard.as_ref().map(|r| r.try_recv()) {
            match said {
                Ok(all) => {
                    self.tidy.heard = None;
                    self.tidy_said(all);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    return Some(Duration::from_secs(1));
                }
                Err(_) => self.tidy.heard = None,
            }
        }
        let now = Instant::now();
        let next = *self.tidy.next.get_or_insert(now + TIDY_AFTER);
        if now < next {
            return Some(next - now);
        }
        self.tidy.next = Some(now + LOOK_EVERY);
        let first = !std::mem::replace(&mut self.tidy.first, true);
        self.start_tidy(first);
        Some(Duration::from_secs(1))
    }

    fn tidy_said(&mut self, all: Vec<String>) {
        for text in all {
            // The cache being over its limit is said once, until it has been under it.
            let over = text.starts_with("The cache is ");
            if over && std::mem::replace(&mut self.tidy.warned, true) {
                continue;
            }
            self.say_center(text, None);
        }
    }

    fn start_tidy(&mut self, first: bool) {
        let Some(root) = crate::taking::cache_root(self.settings_dir.as_deref()) else {
            return;
        };
        let app = self.saved_value("app.settings");
        let clean = first && app["autoCleanCache"] != false;
        let limit = crate::settings_clean::cache_limit_mb(&app) as f64 * 1e6;
        let shared = first && app["networkLibraryCheckOnOpen"] == true;
        let shared = shared.then(|| self.shared_check()).flatten();
        if !clean && limit <= 0.0 && shared.is_none() {
            return;
        }
        let (mut keep, recent) = (self.files_in_use(), self.recent.clone());
        let (tx, rx) = channel();
        self.tidy.heard = Some(rx);
        std::thread::spawn(move || {
            let mut said = Vec::new();
            let mut clear = || crate::cache_clean::clear_results(&root, &mut keep, &recent, false);
            if clean {
                let freed = clear();
                if freed > WORTH_SAYING {
                    let gb = freed as f64 / 1e9;
                    said.push(format!("Cleared {gb:.1} GB of old cache files."));
                }
            }
            let size = || crate::live_pages::size_of(&root) as f64;
            if limit > 0.0 && size() > limit {
                clear();
                let now = size();
                if now > limit {
                    said.push(format!(
                        "The cache is {:.1} GB, over your {:.1} GB limit. Open Settings > Cache and Files to clear space or raise the limit.",
                        now / 1e9,
                        limit / 1e9
                    ));
                }
            }
            said.extend(shared.and_then(|look| look()));
            let _ = tx.send(said);
        });
    }
}

/// The window that is open answers for its settings folder until it closes.
#[derive(Debug)]
pub struct Only {
    _lock: File,
    pub asked: Receiver<Vec<PathBuf>>,
}

const LOCK: &str = "native.lock";
const ASKS: &str = "native-open";

/// Makes this the window files are opened in. When one is open already it is handed `files` (or
/// just asked to come to the front) and there is nothing for this one to do: `None`. `wake` is
/// called when something is asked.
pub fn only_one(
    dir: &Path,
    files: &[PathBuf],
    wake: impl Fn() + Send + 'static,
) -> std::io::Result<Option<Only>> {
    std::fs::create_dir_all(dir)?;
    let asks = dir.join(ASKS);
    let lock = File::create(dir.join(LOCK))?;
    if lock.try_lock().is_err() {
        std::fs::create_dir_all(&asks)?;
        let name = format!(
            "{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_millis()
        );
        let all: Vec<_> = files.iter().map(|f| f.to_string_lossy()).collect();
        // Whole before it has the name that is looked for.
        let made = asks.join(format!("{name}.part"));
        std::fs::write(&made, serde_json::to_vec(&all)?)?;
        std::fs::rename(&made, asks.join(format!("{name}.json")))?;
        return Ok(None);
    }
    // What was asked of a window that has gone is not for this one.
    let _ = std::fs::remove_dir_all(&asks);
    let (tx, asked) = channel();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(400));
        for e in std::fs::read_dir(&asks).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let all = std::fs::read(&p).ok();
            let all = all.and_then(|d| serde_json::from_slice::<Value>(&d).ok());
            let _ = std::fs::remove_file(&p);
            let all = all.unwrap_or_default();
            let all = all
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str);
            if tx.send(all.map(PathBuf::from).collect()).is_err() {
                return;
            }
            wake();
        }
    });
    Ok(Some(Only { _lock: lock, asked }))
}

/// The files among the program's arguments (`--file` and `--session`, any number).
pub fn files_in(args: &[String]) -> Vec<PathBuf> {
    let pairs = args.windows(2);
    let file = |p: &&[String]| p[0] == "--file" || p[0] == "--session";
    pairs.filter(file).map(|p| absolute(&p[1])).collect()
}

/// A path as it is from any folder, since the window that opens it may have started in another.
fn absolute(path: &str) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path))
}
