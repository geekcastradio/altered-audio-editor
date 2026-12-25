// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! VST3 plug-ins in the native interface: the Plug-in Manager, the list an effect is added from,
//! plug-ins' own windows, and bringing what is set in those back into the Voice Chain. Finding
//! and running them is the app's own (`plugins`); the rules of the last part are those of
//! `plugin-sync.ts`.

use crate::edits::Edit;
use crate::form::{Face, Form};
use crate::modal::{foot, working, Foot, Kind, Modal};
use crate::multitrack::{Slot, SlotId, BUS, MASTER};
use crate::plugins::{self, instance};
use crate::shell::View;
use crate::theme::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The amplifier, listed only in Music Mode.
const AMP: &str = "altaudio.amp_model";
/// How often running plug-ins are asked what changed.
const EVERY: Duration = Duration::from_millis(400);
/// Open windows are asked for all their settings every this many rounds: many plug-ins never say
/// that something changed.
const LOOK_EVERY: u32 = 5;

type States = Vec<(Uuid, String)>;
type Opened = Receiver<Result<(), String>>;

/// What the window remembers about running plug-ins.
#[derive(Default)]
pub struct Plug {
    /// The main window, for plug-in windows to stay above (Windows only; 0 elsewhere).
    pub owner: u64,
    /// The plug-in folder is to be asked for.
    pub want_folder: bool,
    /// Slots whose plug-in window is open.
    pub windows: HashSet<Uuid>,
    /// Why a slot's plug-in stopped.
    pub stopped: HashMap<Uuid, String>,
    opening: Vec<(Uuid, String, Opened)>,
    asked: Option<Instant>,
    rounds: u32,
    /// Controls moved, waiting for the settings that go with them.
    moved: Vec<(Uuid, Vec<(String, f64)>)>,
    states: Option<Receiver<States>>,
    kept: HashSet<Uuid>,
}

/// Where a chain is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Master,
    Bus(usize),
    Track(usize),
    /// What plays a MIDI track's notes.
    Instrument(usize),
    Clip(usize, usize),
    File(usize),
    Loose,
}

/// The effect list and the Plug-in Manager.
#[derive(Clone, Debug, Default)]
pub struct Picker {
    query: String,
    /// Only the plug-ins (Effects > VST3).
    plugins: bool,
    /// Music Mode is on, so its effects are listed.
    music: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Manager {
    query: String,
}

fn has(query: &str, words: &[&str]) -> bool {
    let all = words.join(" ").to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|w| all.contains(w))
}

fn heading(f: &mut Form, text: &str) {
    let b = f.at(0.0, f.width(), 18.0);
    f.text(
        b,
        &text.to_uppercase(),
        FONT_SIZE_SMALL,
        TEXT_DIM,
        Face::Strong,
    );
    f.y += 22.0;
}

/// Buttons three to a row, each adding what it names.
fn three(f: &mut Form, all: &[(String, String)]) {
    let w = (f.width() - 16.0) / 3.0;
    for row in all.chunks(3) {
        for (i, (name, id)) in row.iter().enumerate() {
            let b = f.at(i as f32 * (w + 8.0), w, 24.0);
            // A name too long for its button is shown without what stands in brackets.
            let short = match name.split_once(" (") {
                Some((s, _)) if name.chars().count() > 30 => s,
                _ => name.as_str(),
            };
            f.button(b, short, true, &format!("add:{id}"));
        }
        f.y += 28.0;
    }
    f.y += 6.0;
}

impl Picker {
    pub(crate) fn body(&self, f: &mut Form) {
        let query = f
            .typed("words:find")
            .map_or_else(|| self.query.clone(), str::to_string);
        let b = f.at(0.0, f.width(), 26.0);
        f.search(b, &query, "Search effects and plug-ins", "words:find");
        f.y += 36.0;
        let mut any = false;
        if !self.plugins {
            let mut groups: BTreeMap<&str, Vec<(String, String)>> = BTreeMap::new();
            for e in crate::dsp::effects::catalog() {
                let off = e.id == AMP && !self.music;
                if !off && !plugins::is_plugin(e.id) && has(&query, &[e.name, e.category]) {
                    let row = (e.name.to_string(), e.id.to_string());
                    groups.entry(e.category).or_default().push(row);
                }
            }
            for (name, rows) in groups {
                any = true;
                heading(f, name);
                three(f, &rows);
            }
        }
        let reg = plugins::snapshot();
        let mut makers: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for p in reg.plugins.iter().filter(|p| !p.info.instrument) {
            let i = &p.info;
            if !has(&query, &[&i.name, &i.vendor, &i.sub_categories]) {
                continue;
            }
            let maker = match i.vendor.trim() {
                "" => "Other",
                m => m,
            };
            let id = format!("{}{}", plugins::PREFIX, i.cid);
            makers
                .entry(maker.to_string())
                .or_default()
                .push((i.name.clone(), id));
        }
        for (maker, mut rows) in makers {
            any = true;
            rows.sort_by_key(|r| r.0.to_lowercase());
            heading(f, &format!("{maker} (VST3)"));
            three(f, &rows);
        }
        if !reg.plugins.iter().any(|p| !p.info.instrument) {
            f.para(
                "No VST3 plug-ins found yet. Scan for them in the Plug-in Manager.",
                TEXT_DIM,
            );
        } else if !any {
            f.para("Nothing has all of those words.", TEXT_DIM);
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        vec![
            foot("Plug-in Manager...", "manager"),
            foot("Cancel", "close"),
        ]
    }
}

impl Manager {
    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        let reg = plugins::snapshot();
        let idle = share.is_none();
        heading(f, "Folders searched");
        let standard = plugins::standard_folders();
        for (i, path) in standard.iter().enumerate() {
            let on = !reg.skipped.contains(path);
            let b = f.at(0.0, f.width() - 70.0, 22.0);
            let act = format!("standard:{i}");
            f.tick(
                b,
                on,
                &path.display().to_string(),
                if idle { &act } else { "none" },
            );
            let b = f.at(f.width() - 60.0, 60.0, 22.0);
            f.text_right(b, "standard", FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            f.y += 24.0;
        }
        for (i, path) in reg.folders.iter().enumerate() {
            let b = f.at(0.0, f.width() - 80.0, 22.0);
            f.text(
                b,
                &path.display().to_string(),
                FONT_SIZE_SMALL,
                TEXT,
                Face::Plain,
            );
            let b = f.at(f.width() - 70.0, 70.0, 20.0);
            f.button(b, "Remove", idle, &format!("remove:{i}"));
            f.y += 24.0;
        }
        f.y += 6.0;
        let b = f.at(0.0, 110.0, 24.0);
        f.button(b, "Add Folder...", idle, "folder");
        let w = f.width();
        let b = f.at(w - 176.0, 76.0, 24.0);
        f.main_button(b, "Scan", idle, "scan");
        let b = f.at(w - 92.0, 92.0, 24.0);
        f.button(b, "Rescan All", idle, "rescan");
        f.y += 34.0;
        if let Some(share) = share {
            working(f, share, "Reading plug-ins");
            f.y += 6.0;
        }
        heading(f, &format!("Plug-ins ({})", reg.plugins.len()));
        if reg.plugins.is_empty() {
            f.para(
                "No plug-ins yet. Install VST3 plug-ins (or add the folder they are in) and press Scan.",
                TEXT_DIM,
            );
        } else {
            let query = f
                .typed("words:find")
                .map_or_else(|| self.query.clone(), str::to_string);
            let b = f.at(0.0, f.width(), 24.0);
            f.search(b, &query, "Find", "words:find");
            f.y += 30.0;
            let cols = [0.0, 0.34, 0.56, 0.76, 0.87].map(|k| k * w);
            let row = |f: &mut Form, words: [&str; 5], colour| {
                for (i, t) in words.iter().enumerate() {
                    let end = cols.get(i + 1).copied().unwrap_or(w);
                    let b = f.at(cols[i], end - cols[i] - 6.0, 20.0);
                    f.text(b, t, FONT_SIZE_SMALL, colour, Face::Plain);
                }
                f.y += 20.0;
            };
            row(f, ["Name", "Maker", "Kind", "Delay", "Window"], TEXT_FAINT);
            for p in &reg.plugins {
                let i = &p.info;
                if !has(&query, &[&i.name, &i.vendor, &i.sub_categories]) {
                    continue;
                }
                let name = match i.note {
                    Some(_) => format!("! {}", i.name),
                    None => i.name.clone(),
                };
                let delay = match i.latency {
                    0 => "none".to_string(),
                    n => format!("{n} smp"),
                };
                let window = if i.has_editor { "yes" } else { "controls" };
                let kind = i.sub_categories.replace('|', ", ");
                row(f, [&name, &i.vendor, &kind, &delay, window], TEXT);
            }
            f.y += 8.0;
        }
        let makers = makers(&reg);
        if !makers.is_empty() {
            heading(f, "Run together");
            f.para(
                "Some plug-ins talk to each other while they play, for example a panner on each track and the renderer on the mix. Tick a maker to run all its plug-ins in one process. If one of them crashes, the others from that maker stop too. Takes effect from the next playback.",
                TEXT_DIM,
            );
            let shared = instance::shared_maker_list();
            let third = f.width() / 3.0;
            for (n, (key, name)) in makers.iter().enumerate() {
                let b = f.at((n % 3) as f32 * third, third - 8.0, 22.0);
                let act = format!("together:{key}");
                f.tick(
                    b,
                    shared.contains(key),
                    name,
                    if idle { &act } else { "none" },
                );
                if n % 3 == 2 || n + 1 == makers.len() {
                    f.y += 24.0;
                }
            }
            f.y += 8.0;
        }
        if !reg.failed.is_empty() {
            heading(f, &format!("Could not be read ({})", reg.failed.len()));
            for bad in &reg.failed {
                let name = bad
                    .bundle
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                f.para(&format!("{name}: {}", bad.error), TEXT_DIM);
            }
        }
        f.para(
            "Effects are added from the Voice Chain's effect list or Effects > VST3. An exclamation mark shows a plug-in that crashed while it was read; it is listed anyway. Each runs in a process of its own, so one that crashes is bypassed and the editor carries on. VST2 plug-ins are not supported.",
            TEXT_FAINT,
        );
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        vec![foot("Close", "close")]
    }
}

/// Each maker with plug-ins installed: as it is kept (lower case) and as it is shown.
fn makers(reg: &plugins::Registry) -> BTreeMap<String, String> {
    reg.plugins
        .iter()
        .map(|p| p.info.vendor.trim())
        .filter(|v| !v.is_empty())
        .map(|v| (v.to_lowercase(), v.to_string()))
        .collect()
}

fn scanned(report: &plugins::ScanReport) -> String {
    let many = if report.found == 1 { "" } else { "s" };
    let failed = match report.failed {
        0 => String::new(),
        n => format!(", {n} could not be read"),
    };
    let stopped = if report.stopped {
        " Stopped early: Scan again to read the rest."
    } else {
        ""
    };
    format!(
        "Plug-in scan: {} plug-in{many} found{failed}.{stopped}",
        report.found
    )
}

impl View {
    /// Opens the list of effects to put in the next free slot.
    pub(crate) fn open_effects(&mut self, plugins: bool) {
        self.close_modal();
        self.dialog = None;
        let music = self.settings_dir.as_deref().is_some_and(|dir| {
            crate::session::preferences::load_preferences(dir)
                .get("app.settings")
                .is_some_and(|s| s["musicMode"] == true)
        });
        self.modal = Some(Modal {
            kind: Kind::Effects(Picker {
                music,
                query: String::new(),
                plugins,
            }),
            job: None,
        });
    }

    /// The menu items here. False when `path` is none of them.
    pub(crate) fn plug_command(&mut self, path: &str) -> bool {
        match path {
            "Effects > Plug-in Manager..." => {
                self.close_modal();
                self.dialog = None;
                self.modal = Some(Modal {
                    kind: Kind::Plugins(Manager::default()),
                    job: None,
                });
            }
            "Effects > VST3" => {
                if self.chain_target().is_none() {
                    self.chosen = Some("Select a track or one clip first.".into());
                } else {
                    self.open_effects(true);
                }
            }
            "Effects > VST" => {
                self.chosen = Some(
                    "VST2 is not supported: it is no longer licensed. Most plug-ins also come as VST3."
                        .into(),
                );
            }
            _ if path.ends_with("Hide All Effect Windows") => self.hide_effect_windows(),
            _ => return false,
        }
        true
    }

    /// The settings of a slot and every plug-in's own window.
    fn hide_effect_windows(&mut self) {
        if self.chain_edit.is_some() {
            self.close_dialog();
        }
        for id in std::mem::take(&mut self.plug.windows) {
            if let Some(h) = instance::running(id) {
                std::thread::spawn(move || {
                    if let Ok(mut h) = h.lock() {
                        h.close_window();
                    }
                });
            }
        }
    }

    pub(crate) fn plug_act(&mut self, what: &str, rest: &str) {
        match what {
            "add" => {
                self.close_modal();
                self.add_effect(rest);
            }
            "manager" => {
                self.plug_command("Effects > Plug-in Manager...");
            }
            "folder" => self.plug.want_folder = true,
            "scan" => self.scan_plugins(false),
            "rescan" => self.scan_plugins(true),
            "standard" => {
                let folders = plugins::standard_folders();
                if let Some(p) = rest.parse::<usize>().ok().and_then(|i| folders.get(i)) {
                    let on = plugins::snapshot().skipped.contains(p);
                    plugins::set_folder(p, on);
                }
            }
            "remove" => {
                let folders = plugins::snapshot().folders;
                if let Some(p) = rest.parse::<usize>().ok().and_then(|i| folders.get(i)) {
                    plugins::set_folder(p, false);
                }
            }
            "together" => {
                let mut now = instance::shared_maker_list();
                let on = !now.iter().any(|m| m == rest);
                if on {
                    now.push(rest.to_string());
                } else {
                    now.retain(|m| m != rest);
                }
                // Its running plug-ins start again the new way: what they are set to is kept.
                self.capture_plugins();
                plugins::set_shared_makers(now);
                self.chosen = Some(
                    if on {
                        "Plug-ins from that maker run together from the next playback."
                    } else {
                        "Plug-ins from that maker each run on their own from the next playback."
                    }
                    .into(),
                );
            }
            _ => {}
        }
    }

    pub(crate) fn plug_typed(&mut self, text: &str) {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Effects(p)) => p.query = text.to_string(),
            Some(Kind::Plugins(p)) => p.query = text.to_string(),
            _ => {}
        }
    }

    /// Reads the folders for plug-ins, beside the window.
    pub fn scan_plugins(&mut self, all: bool) {
        self.modal_work(move |told| {
            let report = plugins::scan(all, |done, total, _| {
                told.share(done as f32 / total.max(1) as f32);
                if told.stopped() {
                    plugins::stop_scan();
                }
            });
            Box::new(move |v: &mut View| v.chosen = Some(scanned(&report)))
        });
    }

    /// The folder picked for Add Folder.
    pub fn plugin_folder(&mut self, folder: &Path) {
        plugins::set_folder(folder, true);
        self.scan_plugins(false);
    }

    /// Puts a plug-in in the Voice Chain the panel shows and opens its window.
    pub(crate) fn add_plugin(&mut self, track: usize, id: &str) {
        let mut chain = self.chain_of(track).map(|c| c.0).unwrap_or_default();
        chain.push(Slot {
            effect: id.to_string(),
            ..Default::default()
        });
        let row = chain.len() - 1;
        self.set_chain(track, chain);
        self.open_plugin(track, row);
    }

    /// Opens a slot's plug-in in its own window, or its controls as a list when it has none.
    /// A plug-in that stopped is started again. False when the slot is not a plug-in's.
    pub(crate) fn open_plugin(&mut self, track: usize, row: usize) -> bool {
        let Some(slot) = self.chain_of(track).and_then(|c| c.0.get(row).cloned()) else {
            return false;
        };
        self.open_plugin_slot(&slot)
    }

    pub(crate) fn open_plugin_slot(&mut self, slot: &Slot) -> bool {
        if !slot.is_plugin() {
            return false;
        }
        let Some(found) = plugins::find(&slot.effect) else {
            self.chosen = Some(
                "This plug-in is not installed, or not scanned yet. It is kept in the file and skipped. See Effects > Plug-in Manager."
                    .into(),
            );
            return true;
        };
        if self.plug.stopped.remove(&slot.id.0).is_some() {
            instance::restart(slot.id.0);
        }
        if !found.info.has_editor {
            return false;
        }
        let made = crate::chain::effect_slot(slot);
        let title = found.info.name.clone();
        let (owner, rate) = (self.plug.owner, self.plugin_rate());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(made.and_then(|slot| {
                let host = instance::running(slot.id)
                    .or_else(|| instance::host_for(&slot, rate))
                    .ok_or("The plug-in would not start.")?;
                let mut h = host.lock().map_err(|e| e.to_string())?;
                h.open_window(&title, owner)
            }));
        });
        self.chosen = Some(format!("Opening {}\u{2026}", found.info.name));
        self.plug.opening.push((slot.id.0, found.info.name, rx));
        true
    }

    /// The rate plug-ins run at: that of the sound they are heard through.
    fn plugin_rate(&self) -> u32 {
        self.sink
            .as_ref()
            .map_or_else(crate::engine::output::device_rate, |s| s.rate())
    }

    fn places(&self) -> Vec<Place> {
        let mut out = vec![Place::Master, Place::Loose];
        for (i, t) in self.tracks.iter().enumerate() {
            out.push(Place::Track(i));
            if t.midi.is_some() {
                out.push(Place::Instrument(i));
            }
            out.extend((0..t.clips.len()).map(|j| Place::Clip(i, j)));
        }
        out.extend((0..self.master.buses.len()).map(Place::Bus));
        out.extend((0..self.files.len()).map(Place::File));
        out
    }

    fn chain_at(&mut self, p: Place) -> Option<&mut Vec<Slot>> {
        Some(match p {
            Place::Master => &mut self.master.chain,
            Place::Bus(b) => &mut self.master.buses.get_mut(b)?.chain,
            Place::Track(i) => &mut self.tracks.get_mut(i)?.chain,
            Place::Instrument(i) => &mut self.tracks.get_mut(i)?.midi.as_mut()?.instrument,
            Place::Clip(i, j) => &mut self.tracks.get_mut(i)?.clips.get_mut(j)?.chain,
            Place::File(i) => &mut self.files.get_mut(i)?.chain.0,
            Place::Loose => &mut self.wave_chain.0,
        })
    }

    /// Every plug-in slot there is. Copies of a track, a clip or a preset come with the same ids,
    /// and two slots cannot share one running plug-in, so a second one gets an id of its own.
    fn plugin_slots(&mut self) -> Vec<(Place, Slot)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for p in self.places() {
            for s in self.chain_at(p).into_iter().flatten() {
                if s.is_plugin() {
                    if !seen.insert(s.id.0) {
                        s.id = SlotId::default();
                        seen.insert(s.id.0);
                    }
                    out.push((p, s.clone()));
                }
            }
        }
        out
    }

    /// Starts the session's plug-ins in the background, so Play does not wait for them.
    pub fn warm_plugins(&mut self) {
        let slots = self
            .plugin_slots()
            .iter()
            .filter(|(_, s)| s.enabled && plugins::find(&s.effect).is_some())
            .filter_map(|(_, s)| crate::chain::effect_slot(s).ok())
            .collect();
        instance::warm(slots);
    }

    /// Once a frame: what plug-ins reported goes into the chains, and the ones no longer used stop.
    /// Gives how soon to look again, while there are plug-ins.
    pub fn poll_plugins(&mut self) -> Option<Duration> {
        let mut said = None;
        let windows = &mut self.plug.windows;
        self.plug
            .opening
            .retain(|(id, name, rx)| match rx.try_recv() {
                Err(TryRecvError::Empty) => true,
                Ok(Ok(())) => {
                    windows.insert(*id);
                    said = Some(name.clone());
                    false
                }
                Ok(Err(e)) => {
                    said = Some(format!("{name}: {e}"));
                    false
                }
                Err(TryRecvError::Disconnected) => false,
            });
        if said.is_some() {
            self.chosen = said;
        }
        match self.plug.states.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(states)) => {
                self.plug.states = None;
                self.plugin_settings(states);
            }
            Some(Err(TryRecvError::Disconnected)) => self.plug.states = None,
            _ => {}
        }
        if self.plug.asked.is_some_and(|t| t.elapsed() < EVERY) {
            return (!self.plug.kept.is_empty()).then_some(EVERY);
        }
        self.plug.asked = Some(Instant::now());
        let slots: HashSet<Uuid> = self.plugin_slots().iter().map(|(_, s)| s.id.0).collect();
        if slots != self.plug.kept {
            instance::retain(&slots);
            self.plug.windows.retain(|id| slots.contains(id));
            self.plug.kept = slots;
        }
        if self.plug.kept.is_empty() {
            return None;
        }
        if self.plug.states.is_some() {
            return Some(EVERY);
        }
        let mut ask = HashSet::new();
        for (id, e) in instance::take_events() {
            if e.dirty || e.window_closed || !e.edits.is_empty() {
                ask.insert(id);
            }
            if e.window_closed {
                self.plug.windows.remove(&id);
            }
            if !e.edits.is_empty() {
                self.plug.moved.push((id, e.edits));
            }
            if let Some(why) = e.stopped {
                self.chosen = Some(format!(
                    "A plug-in stopped: {why} Press its name in the Voice Chain to start it again."
                ));
                self.plug.windows.remove(&id);
                self.plug.stopped.insert(id, why);
            }
            if e.latency_changed && self.playing {
                // Its delay changed: start again where it is, so every track lines up.
                self.sync_sound();
            }
        }
        self.plug.rounds = self.plug.rounds.wrapping_add(1);
        if self.plug.rounds.is_multiple_of(LOOK_EVERY) && !self.playing {
            ask.extend(self.plug.windows.iter().copied());
        }
        if !ask.is_empty() {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(states_of(ask));
            });
            self.plug.states = Some(rx);
        }
        Some(EVERY)
    }

    /// Reads every running plug-in's settings into its slot now (before a save, an export or an
    /// apply).
    pub fn capture_plugins(&mut self) {
        let ids: HashSet<Uuid> = self.plugin_slots().iter().map(|(_, s)| s.id.0).collect();
        if !ids.is_empty() {
            let states = states_of(ids);
            self.plugin_settings(states);
        }
    }

    /// Puts moved controls and settings in their slots, as one step for each chain they change.
    fn plugin_settings(&mut self, states: States) {
        let moved = std::mem::take(&mut self.plug.moved);
        if moved.is_empty() && states.is_empty() {
            return;
        }
        for p in self.places() {
            let Some(before) = self.chain_at(p).map(|c| c.clone()) else {
                continue;
            };
            let mut after = before.clone();
            for s in &mut after {
                for (_, edits) in moved.iter().filter(|(id, _)| *id == s.id.0) {
                    s.params.extend(edits.iter().cloned());
                    s.preset = None;
                }
                if let Some((_, data)) = states.iter().find(|(id, _)| *id == s.id.0) {
                    s.state = Some(data.clone());
                }
            }
            if after == before {
                continue;
            }
            let (track, clip, levels) = match p {
                Place::Master => (MASTER, None, self.master.levels),
                Place::Bus(b) => (BUS + b, None, self.master.buses[b].levels),
                Place::Track(i) => (i, None, self.tracks[i].levels),
                Place::Clip(i, j) => (i, Some(j), self.tracks[i].clips[j].levels),
                Place::File(_) | Place::Loose | Place::Instrument(_) => {
                    // A file's chain is a preview, not an edit; an instrument's settings are kept
                    // in its track.
                    if let Some(c) = self.chain_at(p) {
                        *c = after;
                    }
                    continue;
                }
            };
            self.edit(Edit::Chain {
                track,
                clip,
                before,
                after,
                levels_before: levels,
                levels_after: levels,
            });
        }
    }
}

/// The settings of the plug-ins running in these slots.
fn states_of(ids: HashSet<Uuid>) -> States {
    ids.into_iter()
        .filter_map(|id| {
            let host = instance::running(id)?;
            let state = host.lock().ok()?.state()?;
            Some((id, state))
        })
        .collect()
}
