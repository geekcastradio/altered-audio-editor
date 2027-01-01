// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Settings pages described here in place of a picture: Appearance, with its colours, and those
//! that show what is on this computer now: Network Library, Cache and Files,
//! Backup and Restore and Music Remover. Their right side is described here in place of the picture
//! of the page the other settings are filled into. What reads or writes folders runs off the
//! window's thread and comes back as a change to the window.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Pos2, Rect};
use serde_json::{json, Value};

use crate::backup::{self, Manifest, Mode, Options, Report, SnapshotInfo};
use crate::form::{Face, Form};
use crate::library::network;
use crate::music_remover::{self as remover, Engine};
use crate::settings_pages::{get, page_of, put};
use crate::shell::{r, View, P};
use crate::theme::*;
use crate::time_panel::size_text;

pub const ID: &str = "settings-page";
const PAGES: [&str; 8] = [
    "Audio Devices",
    "Channel Routing",
    "Appearance",
    "Network Library",
    "Cache and Files",
    "Backup and Restore",
    "Music Remover",
    "MCP and Tools",
];
/// What each folder of the cache holds.
const FOLDERS: [(&str, &str); 7] = [
    ("peaks", "Waveform drawings"),
    ("spectral", "Spectrum edit results"),
    ("wave-fx", "Voice Chain apply results"),
    ("streams", "Audio streams copied out of videos"),
    ("pre-render", "Pre-rendered tracks"),
    ("untitled", "Untitled Waveform files"),
    ("recordings", "Recordings not yet saved with a session"),
];
const LIMITS: [(i64, &str); 7] = [
    (0, "No limit"),
    (500, "500 MB"),
    (1024, "1 GB"),
    (2048, "2 GB"),
    (5120, "5 GB"),
    (10240, "10 GB"),
    (20480, "20 GB"),
];

/// The colours of the Appearance page: where each is kept, its name, and what the theme has.
const COLOURS: [(&str, &str, &str); 11] = [
    ("wave", "Waveform (Waveform editor)", "#53c28b"),
    ("playhead", "Playhead", "#f2c14e"),
    ("accent", "Accent (focus and selection)", "#3fa9f5"),
    ("laneSelected", "Selected track lane", "#34343b"),
    ("editorBg", "Waveform editor background", "#17171a"),
    ("selectionBg", "Selected area background", "#2a2a30"),
    ("selectionWave", "Waveform in selected area", "#53c28b"),
    ("spectrumLow", "Spectrogram, quiet", "#4a1470"),
    ("spectrumHigh", "Spectrogram, loud", "#ffd23f"),
    ("phaseLow", "Phase Wheel, low notes", "#ff2a2a"),
    ("phaseHigh", "Phase Wheel, high notes", "#e02aff"),
];
const THEMES: [(&str, &str); 4] = [
    ("dark", "Dark"),
    ("light", "Light"),
    ("system", "Sync with System"),
    ("classic", "Classic"),
];
/// What a theme is called in the list. Other languages have one word for a light theme and another
/// for a light effect, so there the View menu's names are used.
fn theme_name(t: &(&'static str, &'static str)) -> String {
    let name = match (crate::lang::is_on(), t.0) {
        (true, "dark") => "Dark Mode",
        (true, "light") => "Light Mode",
        _ => t.1,
    };
    name.to_string()
}
const SIZES: [i64; 7] = [90, 100, 110, 125, 150, 175, 200];

/// A file or folder these pages ask the system's window for.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    ConnectFolder,
    CreateFolder,
    RestoreExport,
    /// Where the export just picked is to go.
    RestoreInto(PathBuf),
    CacheFolder,
    SaveBackup,
    OpenBackup,
    SyncFolder,
    Model(Engine),
    SaveTheme(String),
    OpenTheme,
    /// A file for the effect whose window is open.
    ForEffect(crate::fx_files::Kind),
}

type Change = Box<dyn FnOnce(&mut View) + Send>;

/// A backup chosen to bring in, with the kinds of settings to take.
#[derive(Clone, Debug)]
struct Incoming {
    path: PathBuf,
    manifest: Manifest,
    picked: Vec<String>,
    replace: bool,
}

#[derive(Default)]
pub struct Pages {
    pub want: Option<Want>,
    jobs: Vec<Receiver<Change>>,
    /// The page that was read last.
    read: String,
    note: Option<String>,
    net_name: String,
    /// The connected library in words, and what of it could not be used.
    net: Option<(String, Vec<String>)>,
    cache: Option<(PathBuf, Vec<u64>)>,
    /// The button pressed once that has to be pressed again.
    sure: Option<&'static str>,
    options: Option<Options>,
    snapshots: Vec<SnapshotInfo>,
    secrets: bool,
    incoming: Option<Incoming>,
    report: Option<Report>,
    models: Option<Models>,
    /// The colour being picked on the Appearance page.
    colour: Option<usize>,
    pub(crate) audio: crate::audio_page::AudioPage,
}

#[derive(Clone, Debug, Default)]
struct Models {
    separator: bool,
    ready: [bool; 2],
    bundled: bool,
}

pub(crate) fn size_of(dir: &Path) -> u64 {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => size_of(&e.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    })
    .sum()
}

fn plural(n: usize, one: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    }
}

/// The page of a dialog, when it is one of these.
pub fn page(key: &str) -> Option<&'static str> {
    let p = page_of(key)?;
    PAGES.iter().find(|x| **x == p).copied()
}

/// Where the page is in a Settings dialog that has its top left corner at `corner`.
fn area(corner: Pos2) -> Rect {
    r(
        corner.x + 171.0,
        corner.y + 86.0,
        corner.x + 859.0,
        corner.y + 636.0,
    )
}

fn corner(w: f32, h: f32) -> Pos2 {
    let d = |all: f32, made: f32, at: f32| (((all - made) / 2.0).round()).max(4.0 - at) + at;
    egui::pos2(d(w, 1600.0, 370.0), d(h, 900.0, 110.0))
}

/// Moves what the picture shows of the page out of the way.
pub fn clear(d: &mut crate::dialogs::Snapshot, w: f32, h: f32) {
    let a = area(corner(w, h));
    for op in &mut d.ops {
        let (x, y, _) = op.spot();
        if x > a.min.x && x < a.max.x && y >= a.min.y - 1.0 && y < a.max.y {
            op.shift(0.0, 100_000.0);
        }
    }
}

pub(crate) fn draw(p: &P, w: f32, h: f32, view: &View) {
    if let Some((form, a)) = view.live_page(w, h) {
        form.draw_in(p, a);
        view.draw_bars(p, &view.scroll_bars(w, h));
    }
}

/// A row of buttons, each as wide as its words.
pub(crate) fn buttons(f: &mut Form, all: &[(&str, bool, &str)]) {
    let mut x = 0.0;
    for (label, on, act) in all {
        let wide = crate::form::measure(label, FONT_SIZE, false) + 24.0;
        if x > 0.0 && x + wide > f.width() {
            f.gap(28.0);
            x = 0.0;
        }
        let b = f.at(x, wide, 22.0);
        f.button(b, label, *on, act);
        x += wide + 6.0;
    }
    f.gap(30.0);
}

pub(crate) fn tick(f: &mut Form, on: bool, label: &str, act: &str, why: &str) {
    let b = f.at(0.0, f.width(), 18.0);
    f.tick(b, on, label, act);
    f.gap(20.0);
    // The reason is under the words, not under the box.
    for l in crate::form::wrap(why, 11.0, false, f.width() - 18.0) {
        let b = f.at(18.0, f.width() - 18.0, 15.0);
        f.text(b, &l, 11.0, TEXT_FAINT, Face::Plain);
        f.gap(15.0);
    }
    f.gap(if why.is_empty() { 0.0 } else { 8.0 });
}

/// A short note under what it is about, as narrow as on the web page.
pub(crate) fn note(f: &mut Form, text: &str) {
    const SIZE: f32 = 11.0;
    const WIDE: f32 = 318.0;
    f.gap(3.0);
    for l in crate::form::wrap(text, SIZE, false, WIDE.min(f.width())) {
        let b = f.at(0.0, WIDE.min(f.width()), 15.0);
        f.text(b, &l, SIZE, TEXT_FAINT, Face::Plain);
        f.gap(15.0);
    }
    f.gap(9.0);
}

impl View {
    /// Runs `work` off the window's thread. What it gives back is done to the window.
    pub(crate) fn page_job(&mut self, work: impl FnOnce() -> Change + Send + 'static) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        self.pages.jobs.push(rx);
    }

    /// Takes what is done. True while something is still at work.
    pub fn poll_pages(&mut self) -> bool {
        let mut done = Vec::new();
        self.pages.jobs.retain(|rx| match rx.try_recv() {
            Ok(change) => {
                done.push(change);
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        });
        for change in done {
            change(self);
        }
        !self.pages.jobs.is_empty()
    }

    /// Waits for what is at work (tests).
    pub fn wait_pages(&mut self) {
        while self.poll_pages() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Where backups are kept.
    fn backups_dir(&self) -> Option<PathBuf> {
        crate::startup::backups_of(self.settings_dir.as_deref()?)
    }

    pub(crate) fn page_setting(&self, key: &str) -> Value {
        let draft = self.settings_draft.as_ref();
        draft.map_or(Value::Null, |d| get(d, &format!("app/{key}")).clone())
    }

    pub(crate) fn set_page_setting(&mut self, key: &str, to: Value) {
        if let Some(d) = self.settings_draft.as_mut() {
            put(d, &format!("app/{key}"), to);
        }
    }

    fn net_dir(&self) -> Option<PathBuf> {
        let dir = self.page_setting("networkLibraryPath");
        dir.as_str().filter(|d| !d.is_empty()).map(PathBuf::from)
    }

    /// Reads what a page shows, when it is opened.
    pub(crate) fn open_live_page(&mut self, key: &str) {
        let Some(name) = page(key) else {
            return;
        };
        self.small.scroll.remove(ID);
        self.pages.read = name.into();
        self.pages.note = None;
        self.pages.sure = None;
        self.pages.colour = None;
        match name {
            "Network Library" => {
                if self.pages.net_name.is_empty() {
                    self.pages.net_name = "Network Library".into();
                }
                self.read_net();
            }
            "Audio Devices" => self.read_audio(true),
            "Channel Routing" => self.read_routing(),
            "Cache and Files" => self.read_cache(),
            "Backup and Restore" => {
                self.pages.incoming = None;
                self.pages.report = None;
                self.read_backups();
            }
            "Music Remover" => self.read_models(),
            _ => {}
        }
    }

    fn read_net(&mut self) {
        self.pages.net = None;
        let Some(dir) = self.net_dir() else {
            return;
        };
        self.page_job(move || {
            let said = match network::scan(&dir) {
                Err(e) => ("Not connected.".to_string(), vec![e.to_string()]),
                Ok(s) => {
                    let (items, bins) = (s.library.items.len(), s.library.collections.len());
                    let text = format!(
                        "{}: {}, {}.",
                        s.library.name,
                        plural(items, "item"),
                        plural(bins, "collection")
                    );
                    let mut bad: Vec<String> =
                        s.problems.iter().map(|p| p.message.clone()).collect();
                    let more = bad.len().saturating_sub(5);
                    bad.truncate(5);
                    if more > 0 {
                        bad.push(format!("And {more} more things that could not be used."));
                    }
                    (text, bad)
                }
            };
            Box::new(move |v| v.pages.net = Some(said))
        });
    }

    fn read_cache(&mut self) {
        let Some(root) = crate::taking::cache_root(self.settings_dir.as_deref()) else {
            self.pages.note = Some("The cache folder was not found.".into());
            return;
        };
        self.page_job(move || {
            let sizes = FOLDERS.iter().map(|f| size_of(&root.join(f.0))).collect();
            Box::new(move |v| v.pages.cache = Some((root, sizes)))
        });
    }

    fn read_backups(&mut self) {
        let (Some(config), Some(dir)) = (self.settings_dir.clone(), self.backups_dir()) else {
            return;
        };
        self.page_job(move || {
            let (options, all) = (backup::load_options(&config), backup::list(&dir));
            Box::new(move |v| {
                v.pages.options = Some(options);
                v.pages.snapshots = all;
            })
        });
    }

    fn models_dir(&self) -> Option<PathBuf> {
        Some(self.settings_dir.as_deref()?.join("models"))
    }

    fn read_models(&mut self) {
        let Some(dir) = self.models_dir() else {
            return;
        };
        self.pages.models = Some(Models {
            separator: remover::separator_path().is_some(),
            ready: [Engine::Demucs, Engine::Mdx].map(|e| remover::model_path(e, &dir).is_some()),
            bundled: remover::model_is_bundled(Engine::Mdx),
        });
    }

    /// The page as it is now, and where it shows.
    pub fn live_page(&self, w: f32, h: f32) -> Option<(Form, Rect)> {
        let name = page(self.dialog.as_deref()?)?;
        let a = area(corner(w, h));
        Some((self.page_form(name, a), a))
    }

    /// What one of these pages says, for the search. None for another page.
    pub(crate) fn live_words(&self, key: &str) -> Option<Vec<String>> {
        let a = area(corner(1600.0, 900.0));
        let form = self.page_form(page(key)?, a);
        let says = |w: (String, Rect)| w.0;
        Some(form.placed_words().into_iter().map(says).collect())
    }

    fn page_form(&self, name: &str, a: Rect) -> Form {
        let body = r(a.min.x + 20.0, a.min.y, a.max.x - 18.0, a.max.y);
        let typing = self.small.typing.as_ref().filter(|t| t.0 == ID);
        let typing = typing.map(|t| (t.1.clone(), t.2.clone()));
        let scroll = self.small.scroll.get(ID).copied().unwrap_or(0.0);
        let mut f = Form::dialog(body, scroll, typing);
        match name {
            "Appearance" => self.looks_page(&mut f),
            "Audio Devices" => self.audio_page(&mut f),
            "Channel Routing" => self.routing_page(&mut f),
            "Network Library" => self.net_page(&mut f),
            "Cache and Files" => self.cache_page(&mut f),
            "Backup and Restore" => self.backup_page(&mut f),
            "Music Remover" => self.models_page(&mut f),
            _ => self.assistant_page(&mut f),
        }
        f
    }

    fn said(&self, f: &mut Form) {
        if let Some(n) = &self.pages.note {
            f.para(n, ACCENT);
        }
    }

    fn net_page(&self, f: &mut Form) {
        note(f, "A folder of bumpers, promos, legal reads and beds shared by every show. It can be on an external drive, a network drive, or a folder that OneDrive, Dropbox or Google Drive keeps in step. This program only reads and writes the folder. It never goes online itself.");
        note(f, "The folder you choose is saved on this computer only, because the same drive can have a different path on another one.");
        let dir = self.net_dir();
        buttons(
            f,
            &[
                ("Connect to a folder...", true, "net:connect"),
                ("Disconnect", dir.is_some(), "net:off"),
            ],
        );
        let b = f.at(0.0, 104.0, 22.0);
        f.text(b, "New library name", FONT_SIZE, TEXT, Face::Plain);
        let b = f.at(108.0, 170.0, 22.0);
        f.field(b, &self.pages.net_name, "words:net-name");
        let b = f.at(286.0, 206.0, 22.0);
        f.button(b, "Create a new one in a folder...", true, "net:create");
        f.gap(28.0);
        buttons(
            f,
            &[("Restore from an export (.aaelib)...", true, "net:restore")],
        );
        self.said(f);
        match (&dir, &self.pages.net) {
            (None, _) => f.para("Not connected.", TEXT_DIM),
            (Some(d), net) => {
                f.para(&d.to_string_lossy(), TEXT);
                match net {
                    None => f.para("Reading the folder...", TEXT_DIM),
                    Some((text, bad)) => {
                        f.para(text, TEXT_DIM);
                        for b in bad {
                            f.para(b, DANGER);
                        }
                    }
                }
            }
        }
        let on = |k: &str| self.page_setting(k) == true;
        tick(f, on("networkLibraryReadOnly"), "Open it read-only on this computer", "check:networkLibraryReadOnly", "Nothing in the shared folder is added, changed or removed from here. Items can still be copied into your sessions. This is a guard against slips. Only the folder's own permissions stop another program from changing it.");
        tick(f, on("networkLibraryCheckOnOpen"), "When the editor starts, tell me if library items copied from the Network Library have newer versions", "check:networkLibraryCheckOnOpen", "Off: nothing changes or nags until you choose Update from Network Library. On: you get one notice at start. It never replaces anything without asking.");
        note(f, "To let other people use the library, share this folder from your drive's own Share menu (Google Drive, Dropbox, OneDrive or a network drive). The editor never signs in or shares anything itself. Libraries panel menu: Open Network Library, Export Network Library, Show Network Library Folder.");
    }

    fn cache_page(&self, f: &mut Form) {
        let idle = self.pages.jobs.is_empty();
        match &self.pages.cache {
            None => f.para("Reading the cache folder\u{2026}", TEXT_DIM),
            Some((path, sizes)) => {
                f.para(
                    &format!("Working files live in {}", path.to_string_lossy()),
                    TEXT_DIM,
                );
                for ((_, name), bytes) in FOLDERS.iter().zip(sizes) {
                    let b = f.at(0.0, 300.0, 18.0);
                    f.text(b, name, FONT_SIZE, TEXT, Face::Plain);
                    let b = f.at(300.0, 90.0, 18.0);
                    f.text_right(b, &size_text(*bytes), FONT_SIZE, TEXT_DIM, Face::Number);
                    f.gap(20.0);
                }
                f.gap(8.0);
            }
        }
        self.said(f);
        buttons(f, &[("Clear Waveform Drawings", idle, "cache:peaks")]);
        note(f, "Edit results, untitled files and unsaved recordings stay: an open file or session may use them.");
        let b = f.at(0.0, 110.0, 24.0);
        f.text(b, "Limit the cache to", FONT_SIZE, TEXT, Face::Plain);
        let now = self.page_setting("cacheLimitMb").as_f64().unwrap_or(0.0) as i64;
        let shown = LIMITS
            .iter()
            .find(|l| l.0 == now)
            .map_or("No limit", |l| l.1);
        let b = f.at(114.0, 110.0, 24.0);
        f.pick(b, shown, true, "list:limits");
        f.gap(30.0);
        note(f, "When the working files grow past this, the program first clears the ones it can rebuild. If that is not enough it asks you, and never deletes recordings or untitled files on its own.");
        let on = |k: &str| self.page_setting(k) == true;
        tick(f, on("cleanCacheOnClose"), "When the app closes, remove edit results and stream copies", "check:cleanCacheOnClose", "Everything that can be rebuilt goes, except what a recent saved session uses. Recordings and untitled files stay. Reopening a video's audio stream copies it again.");
        tick(f, on("autoCleanCache"), "When the app starts, remove old edit results and stream copies nothing uses", "check:autoCleanCache", "Only files over a day old that no open file or recent session uses. They are rebuilt when needed.");
        let sure = |k: &str, usual: &'static str, again: &'static str| match self.pages.sure {
            Some(s) if s == k => again,
            _ => usual,
        };
        let label = sure(
            "all",
            "Clear Everything Not In Use",
            "Click again to delete",
        );
        buttons(f, &[(label, idle, "cache:all")]);
        note(f, "Deletes every cache file that no open session or Waveform file uses, including recordings and untitled files. Anything not saved into a session or exported is lost, and older saved sessions that point into the cache will show missing media. Files from the last minute stay.");
        tick(f, on("compressCache"), "When saving, store recordings and untitled files as FLAC", "check:compressCache", "Each file is written as 24-bit FLAC (16-bit stays 16-bit), compared with the original sample by sample, and used only if it matches. Audio that goes over full scale, or files with markers, stay WAV. The WAV is removed by Clear Unused Edit Results a day later.");
        let label = sure(
            "unused",
            "Clear Unused Edit Results",
            "Click again to clear",
        );
        buttons(f, &[(label, idle, "cache:unused")]);
        note(f, "Deletes Spectrum and Voice Chain results, and WAVs already saved as FLAC, over a day old that no open file or recent session uses. A session saved somewhere you have not opened lately may still need its results, so keep those sessions' files if in doubt. Untitled files and recordings that exist only as WAV are never touched.");
        buttons(
            f,
            &[
                ("Change Folder...", idle, "cache:folder"),
                ("Use Default", idle, "cache:default"),
            ],
        );
        note(f, "The default is Documents\\Altered Audio\\Cache. If Documents syncs to a cloud service, pick a local folder instead.");
    }

    fn backup_page(&self, f: &mut Form) {
        let idle = self.pages.jobs.is_empty();
        let Some(config) = &self.settings_dir else {
            f.para("There is no settings folder.", TEXT_DIM);
            return;
        };
        let stays = if config.ends_with(Path::new("data").join("config")) {
            "Portable mode is on: they stay beside the program."
        } else {
            "An uninstall or an upgrade leaves that folder alone."
        };
        f.para(
            &format!(
                "Your settings, presets, shortcuts, layouts and templates live in {}. {stays}",
                config.to_string_lossy()
            ),
            TEXT_DIM,
        );
        buttons(
            f,
            &[
                ("Back Up Now", idle, "backup:now"),
                ("Export Everything...", idle, "backup:export"),
                ("Import a Backup...", idle, "backup:import"),
            ],
        );
        tick(
            f,
            self.pages.secrets,
            "Include keys and tokens when exporting",
            "backup:secrets",
            "Leave this off for a backup you will share.",
        );
        self.said(f);
        if let Some(i) = &self.pages.incoming {
            let m = &i.manifest;
            f.para(
                &format!("Bring in {} (version {})", m.created, m.app_version),
                TEXT,
            );
            for (name, n) in backup::by_category(m) {
                let on = i.picked.contains(&name);
                let label = format!("{name}  ({})", plural(n, "file"));
                tick(f, on, &label, &format!("backup:take:{name}"), "");
            }
            f.gap(4.0);
            tick(
                f,
                !i.replace,
                "Merge: keep what I have, add what is missing",
                "backup:merge",
                "Safe. A file that differs comes in renamed.",
            );
            tick(
                f,
                i.replace,
                "Replace: use the backup's version",
                "backup:replace",
                "A snapshot of your current settings is taken first.",
            );
            buttons(
                f,
                &[
                    ("Bring In", idle && !i.picked.is_empty(), "backup:bring"),
                    ("Not Now", idle, "backup:drop"),
                ],
            );
        }
        if let Some(r) = &self.pages.report {
            f.para(
                &format!("Done: {}. Restart the app to use them.", told(r)),
                TEXT,
            );
            buttons(f, &[("Quit Now", true, "backup:quit")]);
        }
        let b = f.at(0.0, f.width(), 18.0);
        f.text(b, "Automatic snapshots", FONT_SIZE, TEXT, Face::Strong);
        f.gap(22.0);
        let dir = self.backups_dir().unwrap_or_default();
        note(f, &format!("A snapshot is saved on start-up whenever something changed, and always before the first start of a new version. Backups live in {}.", dir.to_string_lossy()));
        let Some(o) = &self.pages.options else {
            return;
        };
        let b = f.at(0.0, 96.0, 22.0);
        f.text(b, "Keep the newest", FONT_SIZE, TEXT, Face::Plain);
        let b = f.at(100.0, 50.0, 22.0);
        f.field(b, &o.keep.to_string(), "words:keep");
        f.gap(28.0);
        note(f, "Backups you export by hand are never removed.");
        let to = o.sync_folder.as_deref().unwrap_or("nowhere");
        f.para(&format!("Also copy snapshots to: {to}"), TEXT);
        let mut row = vec![("Choose Folder...", idle, "backup:sync")];
        if o.sync_folder.is_some() {
            row.push(("Stop", idle, "backup:sync-off"));
        }
        buttons(f, &row);
        note(
            f,
            "A Dropbox, OneDrive or network folder protects you from a lost drive.",
        );
        if self.pages.snapshots.is_empty() {
            f.para("No snapshots yet.", TEXT_DIM);
        }
        for (n, s) in self.pages.snapshots.iter().enumerate() {
            let why = match s.reason.as_str() {
                "launch" => "On start-up",
                "before-upgrade" => "Before an upgrade",
                "before-restore" => "Before a restore",
                "manual" => "Made by you",
                other => other,
            };
            let cell = |f: &mut Form, x: f32, w: f32, t: &str| {
                let b = f.at(x, w, 22.0);
                f.text(b, t, FONT_SIZE, TEXT_DIM, Face::Plain);
            };
            cell(f, 0.0, 170.0, &s.created);
            cell(f, 176.0, 130.0, why);
            cell(f, 310.0, 80.0, &format!("v{}", s.app_version));
            cell(f, 394.0, 70.0, &size_text(s.bytes));
            let b = f.at(f.width() - 90.0, 86.0, 20.0);
            f.button(b, "Restore...", idle, &format!("backup:snapshot:{n}"));
            f.gap(24.0);
        }
    }

    fn models_page(&self, f: &mut Form) {
        note(f, "Remove Music (Clip menu) splits a recording into voice and music on this computer's graphics card. Nothing is sent anywhere. A model that is not built in is a file you download once by hand and add here. The editor keeps a copy in its own folder, so you can delete the download afterwards.");
        let Some(m) = &self.pages.models else {
            return;
        };
        if !m.separator {
            f.advice("This build of the editor does not include the separator program, so Remove Music is not available in it.");
            return;
        }
        self.said(f);
        let engine = self.page_setting("musicRemoverEngine");
        let engine = engine.as_str().unwrap_or("demucs");
        let folder = self.models_dir().unwrap_or_default();
        let folder = folder.to_string_lossy();
        for (n, (id, name, size, about)) in [
            ("demucs", "Demucs", "about 84 MB", "Made by Meta's Demucs project, trained on songs. The licence of the trained file is not clear: its author says it is provided for scientific purposes and is not covered by the MIT licence the code has. Check that your use of it is allowed."),
            ("mdx", "MDX-Net (Voc FT)", "built in", "From the Ultimate Vocal Remover project, whose code is MIT licensed. It takes the voice out of a recording and keeps the rest as the music. The editor runs it with its own code, so it needs nothing else installed. It is built into the installer. It was trained on songs, so try a short clip of your own recording first."),
        ]
        .into_iter()
        .enumerate()
        {
            let ready = m.ready[n];
            let b = f.at(0.0, 140.0, 18.0);
            f.text(b, name, FONT_SIZE, TEXT, Face::Strong);
            let b = f.at(144.0, 300.0, 18.0);
            let meta = format!("{size}, splits into voice and music");
            f.text(b, &meta, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let b = f.at(0.0, f.width(), 18.0);
            let (state, c) = match ready {
                true => ("In place", ACCENT),
                false => ("Needs its file", TEXT_FAINT),
            };
            f.text_right(b, state, FONT_SIZE_SMALL, c, Face::Plain);
            f.gap(22.0);
            note(f, about);
            if n == 1 && m.bundled {
                note(f, "Built into this installer. Nothing to download.");
            } else {
                if ready {
                    note(f, &format!("The editor's copy is in {folder}."));
                } else {
                    let file = [remover::MODEL_FILE, remover::MDX_MODEL_FILE][n];
                    note(f, &format!("1) Get {file}. 2) Choose that file here. The editor keeps a copy in {folder}."));
                }
                let pick = match ready {
                    true => "Choose a Different File...",
                    false => "Choose Model File...",
                };
                let act = format!("model:pick:{id}");
                let mut row = vec![(pick, true, act.as_str())];
                if n == 0 {
                    row.insert(0, ("Open Download Page", true, "model:page"));
                }
                buttons(f, &row);
            }
            tick(
                f,
                engine == id,
                "Use this model for Remove Music",
                &format!("model:use:{id}"),
                "",
            );
            f.gap(14.0);
        }
    }

    /// The colour a row of the Appearance page has now, and whether the person chose it.
    fn colour_of(&self, n: usize) -> (String, bool) {
        let (key, _, theme) = COLOURS[n];
        let own = self.page_setting(&format!("colors/{key}"));
        match own.as_str().filter(|c| !c.is_empty()) {
            Some(c) => (c.to_string(), true),
            None => (theme.to_string(), false),
        }
    }

    fn looks_page(&self, f: &mut Form) {
        note(f, "Colors set to Theme use the built-in one.");
        let top = f.y;
        for (n, (key, name, _)) in COLOURS.iter().enumerate() {
            let (now, own) = self.colour_of(n);
            let b = f.at(0.0, 300.0, 24.0);
            f.text(b, name, FONT_SIZE, TEXT, Face::Plain);
            let b = f.at(312.0, 44.0, 20.0);
            let edge = match self.pages.colour == Some(n) {
                true => ACCENT,
                false => BORDER_STRONG,
            };
            f.fill(b, SURFACE_3);
            f.edge(b, edge);
            let ink = crate::model::parse_hex(&now).unwrap_or(TEXT);
            f.fill(b.shrink2(egui::vec2(4.0, 5.0)), ink);
            f.press(b, &format!("look:pick:{n}"));
            let b = f.at(370.0, 60.0, 22.0);
            f.button(b, "Theme", own, &format!("look:theme:{key}"));
            f.gap(28.0);
        }
        let under = f.y;
        if let Some(n) = self.pages.colour {
            // The colours to pick from, beside the rows.
            f.y = top;
            let x = 446.0;
            let now = crate::model::parse_hex(&self.colour_of(n).0);
            f.colours(x, "look:to:", now);
            f.gap(106.0);
            let b = f.at(x, 90.0, 24.0);
            f.field(b, &self.colour_of(n).0, "words:colour");
            let b = f.at(x + 98.0, 94.0, 24.0);
            f.button(b, "Done", true, "look:done");
            f.gap(28.0);
            let b = f.at(x, 192.0, 17.0);
            let said = "Or type it, such as #7fa7d9.";
            f.text(b, said, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            f.y = under;
        }
        f.gap(4.0);
        buttons(
            f,
            &[
                ("Export Theme\u{2026}", true, "look:export"),
                ("Import Theme\u{2026}", true, "look:import"),
            ],
        );
        f.gap(4.0);
        let theme = self.page_setting("theme");
        let shown = THEMES.iter().find(|t| theme == *t.0).unwrap_or(&THEMES[0]);
        let size = self.page_setting("textSize").as_i64().unwrap_or(100);
        let lang = self.page_setting("language");
        let lang = crate::lang::name_of(lang.as_str().unwrap_or("en"));
        for (x, shown, list, name, why) in [
            (
                130.0,
                theme_name(shown),
                "list:theme",
                "Theme",
                "Dark is the default. Classic is a darker, older look and is chosen here only.",
            ),
            (
                70.0,
                format!("{size}%"),
                "list:size",
                "Interface size",
                "Scales all text and controls. Applies when you press OK.",
            ),
            (
                130.0,
                lang,
                "list:lang",
                "Language",
                "A beta is not checked by a speaker yet. Applies when you press OK.",
            ),
        ] {
            let b = f.at(0.0, x, 22.0);
            f.pick(b, &shown, true, list);
            let wide = crate::form::measure(name, FONT_SIZE, false);
            let b = f.at(x + 8.0, wide + 6.0, 22.0);
            f.text(b, name, FONT_SIZE, TEXT, Face::Plain);
            let from = x + wide + 18.0;
            let b = f.at(from, f.width() - from, 22.0);
            f.text(b, why, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            f.gap(34.0);
        }
        let on = self.page_setting("loadingBox") == true;
        tick(f, on, "Show a box while files load", "check:loadingBox", "Off, the clips, the Files panel and the status bar say how far it is. On, a box says it too. It never stops you from working.");
    }

    fn look_act(&mut self, rest: &str) {
        let (what, to) = rest.split_once(':').unwrap_or((rest, ""));
        match what {
            "pick" => {
                let n = to.parse().ok().filter(|n| *n < COLOURS.len());
                self.pages.colour = n.filter(|_| self.pages.colour != n);
            }
            "to" => self.set_colour(to),
            "done" => self.pages.colour = None,
            "theme" => self.set_page_setting(&format!("colors/{to}"), json!("")),
            "export" => self.pages.want = Some(Want::SaveTheme(self.theme_text())),
            "import" => self.pages.want = Some(Want::OpenTheme),
            "base" => self.set_page_setting("theme", json!(to)),
            "lang" => self.set_page_setting("language", json!(to)),
            "size" => {
                let size: i64 = to.parse().unwrap_or(100);
                self.set_page_setting("textSize", json!(size));
            }
            _ => {}
        }
    }

    fn set_colour(&mut self, hex: &str) {
        if let Some(n) = self.pages.colour {
            self.set_page_setting(&format!("colors/{}", COLOURS[n].0), json!(hex));
        }
    }

    /// A press in the page. True when it was in it.
    pub(crate) fn live_page_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some((form, a)) = self.live_page(w, h) else {
            return false;
        };
        if !a.contains(at) {
            return false;
        }
        let act = form.hit(at).unwrap_or_default();
        let sure = self.pages.sure.take();
        if let Some(which) = act.strip_prefix("words:") {
            let now = form.field_text(&act);
            let _ = which;
            self.small.typing = Some((ID, act, now, true));
        } else if act == "list:theme" || act == "list:size" || act == "list:lang" {
            let rows = match act.as_str() {
                "list:theme" => {
                    let row = |t: &(&'static str, &'static str)| {
                        (theme_name(t), format!("look:base:{}", t.0))
                    };
                    THEMES.iter().map(row).collect()
                }
                "list:lang" => crate::lang::all(self.settings_dir.as_deref())
                    .iter()
                    .map(|c| (crate::lang::name_of(c), format!("look:lang:{c}")))
                    .collect(),
                _ => {
                    let row = |s: &i64| (format!("{s}%"), format!("look:size:{s}"));
                    SIZES.iter().map(row).collect()
                }
            };
            let from = form.under(at).unwrap_or(Rect::NOTHING);
            self.small.list = Some((ID, from, rows));
        } else if act == "list:limits" {
            let row = |l: &(i64, &str)| (l.1.to_string(), format!("limit:{}", l.0));
            let from = form.under(at).unwrap_or(Rect::NOTHING);
            self.small.list = Some((ID, from, LIMITS.iter().map(row).collect()));
        } else if self.audio_list(&act, form.under(at).unwrap_or(Rect::NOTHING)) {
            // Its list is open.
        } else {
            self.live_page_act(&act, sure);
        }
        true
    }

    pub(crate) fn live_page_wheel(&mut self, w: f32, h: f32, lines: f32) -> bool {
        let Some((form, _)) = self.live_page(w, h) else {
            return false;
        };
        let most = form.most();
        let s = self.small.scroll.entry(ID.into()).or_default();
        *s = (*s - lines * 40.0).clamp(0.0, most);
        true
    }

    pub(crate) fn live_page_typed(&mut self, what: &str, text: &str) {
        match what {
            "words:colour" => {
                let t = text.trim().to_lowercase();
                let t = if t.starts_with('#') {
                    t
                } else {
                    format!("#{t}")
                };
                let plain = t.len() == 7 && t[1..].chars().all(|c| c.is_ascii_hexdigit());
                if plain {
                    self.set_colour(&t);
                }
            }
            "words:net-name" => self.pages.net_name = text.chars().take(80).collect(),
            "words:keep" => {
                let keep = text.trim().parse::<f64>().ok().filter(|v| *v >= 1.0);
                let keep = keep.map_or(10, |v| v.round().min(100.0) as u32);
                self.keep_backup_options(|o| o.keep = keep);
            }
            _ => {}
        }
    }

    pub(crate) fn live_page_act(&mut self, act: &str, sure: Option<&'static str>) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        match (what, rest) {
            ("check", key) => {
                let on = self.page_setting(key) == true;
                self.set_page_setting(key, json!(!on));
            }
            ("limit", mb) => {
                let mb: i64 = mb.parse().unwrap_or(0);
                self.set_page_setting("cacheLimitMb", json!(mb));
            }
            ("look", rest) => self.look_act(rest),
            ("audio", rest) => self.audio_act(rest),
            ("net", "connect") => self.pages.want = Some(Want::ConnectFolder),
            ("net", "create") => self.pages.want = Some(Want::CreateFolder),
            ("net", "restore") => self.pages.want = Some(Want::RestoreExport),
            ("net", "off") => {
                self.set_page_setting("networkLibraryPath", json!(""));
                self.pages.net = None;
            }
            ("cache", "peaks") => self.clear_peaks(),
            ("cache", "all") if sure == Some("all") => self.clear_some(true),
            ("cache", "all") => self.pages.sure = Some("all"),
            ("cache", "unused") if sure == Some("unused") => self.clear_some(false),
            ("cache", "unused") => self.pages.sure = Some("unused"),
            ("cache", "folder") => self.pages.want = Some(Want::CacheFolder),
            ("cache", "default") => self.set_cache_folder(None),
            ("backup", rest) => self.backup_act(rest),
            ("mcp", rest) => self.assistant_act(rest),
            ("model", "page") => self.want_page = Some(crate::settings_pages::MODEL_PAGE),
            ("model", rest) => {
                if let Some(id) = rest.strip_prefix("use:") {
                    self.set_page_setting("musicRemoverEngine", json!(id));
                } else if let Some(e) = rest.strip_prefix("pick:") {
                    self.pages.want = Engine::from_id(Some(e)).ok().map(Want::Model);
                }
            }
            _ => {}
        }
    }

    fn connect_net(&mut self, dir: &Path) {
        self.set_page_setting("networkLibraryPath", json!(dir.to_string_lossy()));
        self.read_net();
    }

    fn clear_peaks(&mut self) {
        let Some((root, _)) = self.pages.cache.clone() else {
            return;
        };
        self.page_job(move || {
            let dir = root.join("peaks");
            let freed = size_of(&dir);
            let gone = match dir.exists() {
                true => std::fs::remove_dir_all(&dir).map_err(|e| e.to_string()),
                false => Ok(()),
            };
            Box::new(move |v| {
                v.pages.note = Some(match gone {
                    Ok(()) => format!(
                        "Cleared {} of waveform drawings. They are rebuilt as files are shown.",
                        size_text(freed)
                    ),
                    Err(e) => e,
                });
                v.read_cache();
            })
        });
    }

    /// Clears what nothing uses: edit results over a day old, or everything.
    fn clear_some(&mut self, everything: bool) {
        let Some((root, _)) = self.pages.cache.clone() else {
            return;
        };
        let mut keep = self.files_in_use();
        let recent = self.recent.clone();
        self.page_job(move || {
            let freed: u64 = if everything {
                // Files written in the last minute may still be filling, so they stay.
                let age = std::time::Duration::from_secs(60);
                let all = FOLDERS.iter().filter(|f| f.0 != "peaks");
                all.map(|f| crate::cache_clean::clear_unused_in(&root.join(f.0), &keep, age))
                    .sum()
            } else {
                crate::cache_clean::clear_results(&root, &mut keep, &recent, false)
            };
            Box::new(move |v| {
                v.pages.note = Some(match (freed, everything) {
                    (0, true) => "Nothing in the cache was free to clear.".into(),
                    (0, false) => "No unused edit results were found.".into(),
                    (n, true) => format!("Cleared {} from the cache.", size_text(n)),
                    (n, false) => format!("Cleared {} of unused edit results.", size_text(n)),
                });
                v.read_cache();
            })
        });
    }

    fn set_cache_folder(&mut self, dir: Option<&Path>) {
        let Some(own) = self.settings_dir.clone() else {
            return;
        };
        let file = own.join("cache-folder.txt");
        let set = || -> Result<(), String> {
            let Some(dir) = dir else {
                return match std::fs::remove_file(&file) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                    _ => Ok(()),
                };
            };
            let test = dir.join(".write-test");
            std::fs::write(&test, b"x").map_err(|e| format!("That folder isn't writable: {e}"))?;
            let _ = std::fs::remove_file(test);
            std::fs::write(&file, &*dir.to_string_lossy()).map_err(|e| e.to_string())
        };
        self.pages.note = Some(match set() {
            Ok(()) => "Working files will go to the new folder from now on. Waveform drawings are rebuilt as files are shown.".into(),
            Err(e) => e,
        });
        if let Some(root) = crate::taking::cache_root(Some(&own)) {
            crate::prerender::set_cache(&root);
        }
        self.read_cache();
    }

    fn keep_backup_options(&mut self, change: impl FnOnce(&mut Options)) {
        let (Some(own), Some(mut o)) = (self.settings_dir.clone(), self.pages.options.clone())
        else {
            return;
        };
        change(&mut o);
        if let Err(e) = backup::save_options(&own, &o) {
            self.pages.note = Some(e);
        }
        self.pages.options = Some(o);
    }

    fn backup_act(&mut self, act: &str) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let version = self.version();
        match what {
            "secrets" => self.pages.secrets = !self.pages.secrets,
            "export" => self.pages.want = Some(Want::SaveBackup),
            "import" => self.pages.want = Some(Want::OpenBackup),
            "sync" => self.pages.want = Some(Want::SyncFolder),
            "sync-off" => self.keep_backup_options(|o| o.sync_folder = None),
            "quit" => self.choose("File > Exit", self.size.0, self.size.1),
            "drop" => self.pages.incoming = None,
            "snapshot" => {
                let n = rest.parse::<usize>().ok();
                let s = n.and_then(|n| self.pages.snapshots.get(n));
                if let Some(path) = s.map(|s| s.path.clone()) {
                    self.look_at_backup(&path);
                }
            }
            "take" => {
                if let Some(i) = &mut self.pages.incoming {
                    match i.picked.iter().position(|p| p == rest) {
                        Some(n) => {
                            i.picked.remove(n);
                        }
                        None => i.picked.push(rest.to_string()),
                    }
                }
            }
            "merge" | "replace" => {
                if let Some(i) = &mut self.pages.incoming {
                    i.replace = what == "replace";
                }
            }
            "now" => {
                let (Some(own), Some(dir)) = (self.settings_dir.clone(), self.backups_dir()) else {
                    return;
                };
                self.page_job(move || {
                    let o = backup::load_options(&own);
                    let made = backup::snapshot(&own, &dir, version, "manual", true, &o);
                    Box::new(move |v| {
                        v.pages.note = Some(match made {
                            Ok(Some(_)) => "Snapshot saved.".into(),
                            Ok(None) => "Nothing to back up yet.".into(),
                            Err(e) => e,
                        });
                        v.read_backups();
                    })
                });
            }
            "bring" => {
                let (Some(own), Some(dir), Some(i)) = (
                    self.settings_dir.clone(),
                    self.backups_dir(),
                    self.pages.incoming.take(),
                ) else {
                    return;
                };
                self.page_job(move || {
                    let mode = if i.replace {
                        Mode::Replace
                    } else {
                        Mode::Merge
                    };
                    let o = backup::load_options(&own);
                    // What is there now is set aside first, so this can be taken back.
                    let done = backup::snapshot(&own, &dir, version, "before-restore", true, &o)
                        .and_then(|_| backup::restore(&i.path, &own, mode, Some(&i.picked)));
                    Box::new(move |v| {
                        match done {
                            Ok(r) => {
                                v.pages.report = Some(r);
                                v.brought_in();
                            }
                            Err(e) => v.pages.note = Some(e),
                        }
                        v.read_backups();
                    })
                });
            }
            _ => {}
        }
    }

    /// The settings on disk are others now: the open dialog must not write its old ones over them.
    fn brought_in(&mut self) {
        self.settings_draft = None;
        if let Some(key) = self.dialog.clone() {
            self.fill_settings(&key);
        }
    }

    fn look_at_backup(&mut self, path: &Path) {
        self.pages.report = None;
        self.pages.incoming = match backup::read_manifest(path) {
            Ok(manifest) => Some(Incoming {
                path: path.to_path_buf(),
                picked: backup::by_category(&manifest).into_keys().collect(),
                manifest,
                replace: false,
            }),
            Err(e) => {
                self.pages.note = Some(e);
                None
            }
        };
        self.small.scroll.remove(ID);
    }

    /// The person picked a file or folder for `want`.
    pub fn page_picked(&mut self, want: Want, path: &Path) {
        let path = path.to_path_buf();
        match want {
            Want::ConnectFolder => self.connect_net(&path),
            Want::CreateFolder => {
                let name = self.pages.net_name.trim().to_string();
                let name = if name.is_empty() {
                    "Network Library".into()
                } else {
                    name
                };
                match network::create(&path, &name) {
                    Ok(_) => self.connect_net(&path),
                    Err(e) => self.pages.note = Some(e.to_string()),
                }
            }
            Want::RestoreExport => self.pages.want = Some(Want::RestoreInto(path)),
            Want::RestoreInto(file) => {
                self.pages.note = Some("Restoring...".into());
                self.page_job(move || {
                    let done = network::import(&file, &path, |_, _| {});
                    Box::new(move |v| match done {
                        Ok(r) => {
                            let kept = match r.kept {
                                0 => String::new(),
                                n => format!(", {n} already there were kept"),
                            };
                            let files = plural(r.written, "file");
                            v.pages.note =
                                Some(format!("Restored {files}{kept}. The folder is connected."));
                            v.connect_net(&path);
                        }
                        Err(e) => v.pages.note = Some(e.to_string()),
                    })
                });
            }
            Want::CacheFolder => self.set_cache_folder(Some(&path)),
            Want::SaveBackup => {
                let Some(own) = self.settings_dir.clone() else {
                    return;
                };
                let (version, secrets) = (self.version(), self.pages.secrets);
                self.page_job(move || {
                    let made = backup::create(&own, &path, version, "manual", secrets);
                    Box::new(move |v| {
                        v.pages.note = Some(match made {
                            Ok(m) => {
                                let too = match m.includes_secrets {
                                    true => " (including keys and tokens)",
                                    false => "",
                                };
                                format!("Saved {}{too}.", plural(m.entries.len(), "file"))
                            }
                            Err(e) => e,
                        });
                        v.read_backups();
                    })
                });
            }
            Want::OpenBackup => self.look_at_backup(&path),
            Want::SyncFolder => {
                let to = path.to_string_lossy().into_owned();
                self.keep_backup_options(|o| o.sync_folder = Some(to));
            }
            Want::Model(engine) => {
                let Some(dir) = self.models_dir() else {
                    return;
                };
                self.pages.note = Some("Copying the model file...".into());
                self.page_job(move || {
                    let done = keep_model(engine, &path, &dir);
                    Box::new(move |v| {
                        v.pages.note = done.err();
                        v.read_models();
                    })
                });
            }
            Want::SaveTheme(text) => {
                self.chosen = Some(match std::fs::write(&path, text) {
                    Ok(()) => "Theme saved.".into(),
                    Err(e) => format!("Could not save the theme: {e}"),
                });
            }
            Want::OpenTheme => {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                self.take_theme(&text);
            }
            Want::ForEffect(kind) => self.fx_load(kind, &path),
        }
    }

    /// The colors and the theme of the Appearance page as a file.
    pub(crate) fn theme_text(&self) -> String {
        let base = match self.page_setting("theme").as_str() {
            Some(t @ ("light" | "classic")) => t.to_string(),
            _ => "dark".into(),
        };
        let file = json!({
            "format": "altaudio.theme", "schema_version": 1,
            "base": base, "colors": self.page_setting("colors"),
        });
        serde_json::to_string_pretty(&file).unwrap_or_default()
    }

    /// Puts a theme file's colors on the Appearance page. Anything in it that is not a plain color
    /// is left out.
    fn take_theme(&mut self, text: &str) {
        let raw: Value = serde_json::from_str(text).unwrap_or_default();
        if raw["format"] != "altaudio.theme" {
            self.chosen = Some("That file is not an Altered Audio theme.".into());
            return;
        }
        let base = raw["base"].as_str().unwrap_or_default();
        let base = ["light", "classic"]
            .into_iter()
            .find(|b| *b == base)
            .unwrap_or("dark");
        let hex = |v: &Value| {
            let t = v.as_str().unwrap_or_default().to_lowercase();
            let digits = t.strip_prefix('#').unwrap_or_default();
            let fine = digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit());
            json!(if fine { t } else { String::new() })
        };
        let scheme = raw["colors"]["spectrumScheme"].as_str().unwrap_or_default();
        let scheme = if matches!(scheme, "aae" | "classic") {
            scheme
        } else {
            ""
        };
        let mut colors = json!({ "spectrumScheme": scheme });
        for k in [
            "wave",
            "playhead",
            "accent",
            "laneSelected",
            "editorBg",
            "selectionBg",
            "selectionWave",
            "spectrumLow",
            "spectrumHigh",
            "phaseLow",
            "phaseHigh",
        ] {
            colors[k] = hex(&raw["colors"][k]);
        }
        self.set_page_setting("colors", colors);
        self.set_page_setting("theme", json!(base));
        self.dialog_fields.clear();
        self.dialog_texts.clear();
        if let Some(key) = self.dialog.clone() {
            self.fill_settings(&key);
        }
        self.chosen = Some("Theme loaded. Press OK to keep it.".into());
    }
}

fn told(r: &Report) -> String {
    let all = [
        (r.added.len(), "added"),
        (r.merged.len(), "merged"),
        (r.replaced.len(), "replaced"),
        (r.renamed.len(), "kept beside yours as \"(restored)\""),
        (r.unchanged.len(), "already the same"),
    ];
    let said: Vec<String> = all
        .iter()
        .filter(|a| a.0 > 0)
        .map(|a| format!("{} {}", a.0, a.1))
        .collect();
    match said.is_empty() {
        true => "Nothing needed changing".into(),
        false => said.join(", "),
    }
}

/// Checks a model file and keeps a copy of it.
fn keep_model(engine: Engine, file: &Path, dir: &Path) -> Result<(), String> {
    match engine {
        Engine::Demucs => remover::check_model_file(file)?,
        Engine::Mdx => remover::check_onnx_file(file)?,
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let name = engine.file_name();
    let part = dir.join(format!("{name}.part"));
    std::fs::copy(file, &part).map_err(|e| format!("Could not copy the model: {e}"))?;
    std::fs::rename(&part, dir.join(name)).map_err(|e| format!("Could not keep the model: {e}"))
}
