// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Help menu's dialogs: the User Guide, Keyboard Shortcuts, About and the Log.

use crate::form::{Face, Form, Run};
use crate::guide::{parse_guide, search_guide, Block, GuideSection, Span};
use crate::keymap_state::default_bindings;
use crate::modal::{foot, Foot, Kind, ID};
use crate::shell::{r, View};
use crate::shortcuts::{commands, path_of};
use crate::theme::*;
use egui::Color32;
use std::sync::OnceLock;

/// The words the search box holds are those being typed.
fn typed(f: &Form, kept: &str) -> String {
    f.typed("words:query").unwrap_or(kept).to_string()
}

// --- User Guide

fn guide() -> &'static [GuideSection] {
    static ALL: OnceLock<Vec<GuideSection>> = OnceLock::new();
    ALL.get_or_init(|| parse_guide(include_str!("../../src/app/guide/guide.md")))
}

#[derive(Default)]
pub struct Guide {
    pub query: String,
    pub picked: String,
}

fn runs(spans: &[Span]) -> Vec<Run> {
    let run = |s: &Span| Run {
        text: s.text.clone(),
        strong: s.bold == Some(true),
        code: s.code == Some(true),
    };
    spans.iter().map(run).collect()
}

impl Guide {
    pub(crate) fn body(&self, view: &View, f: &mut Form) {
        let q = typed(f, &self.query);
        let b = f.at(0.0, f.width(), 26.0);
        f.search(b, &q, "Search the guide", "words:query");
        f.y += 36.0;
        let high = (view.size.1 - 210.0).clamp(200.0, 520.0);
        let all = f.at(0.0, f.width(), high);
        f.edge(all, BORDER);
        let split = all.min.x + 230.0;
        f.fill(
            r(split, all.min.y + 1.0, split + 1.0, all.max.y - 1.0),
            BORDER,
        );
        let shown = search_guide(guide(), &q);
        let now = shown
            .iter()
            .find(|s| s.id == self.picked)
            .or(shown.first())
            .copied();
        let side = r(all.min.x + 1.0, all.min.y + 1.0, split, all.max.y - 1.0);
        let scroll = |id: &str| view.small.scroll.get(id).copied().unwrap_or(0.0);
        f.pane("modal:nav", side, 6.0, scroll("modal:nav"), |f| {
            if shown.is_empty() {
                f.fine("No section has all of those words.");
            }
            for s in &shown {
                let on = now.is_some_and(|n| n.id == s.id);
                let lines = crate::form::wrap(&s.title, FONT_SIZE, on, f.width() - 20.0);
                let h = 12.0 + 16.9 * lines.len() as f32;
                let b = f.at(0.0, f.width(), h);
                if on {
                    f.fill(b, ACCENT_DIM);
                }
                f.press(b, &format!("page:{}", s.id));
                f.y += 5.0;
                for l in lines {
                    let b = f.at(10.0, f.width() - 10.0, 17.0);
                    let face = if on { Face::Strong } else { Face::Plain };
                    f.text(b, &l, FONT_SIZE, TEXT, face);
                    f.y += 16.9;
                }
                f.y += 9.0;
            }
        });
        let page = r(
            split + 1.0,
            all.min.y + 1.0,
            all.max.x - 1.0,
            all.max.y - 1.0,
        );
        f.pane("modal:page", page, 22.0, scroll("modal:page"), |f| {
            f.y -= 4.0;
            let Some(s) = now else { return };
            let b = f.at(0.0, f.width(), 25.0);
            f.text(b, &s.title, 18.0, TEXT, Face::Strong);
            f.y += 34.0;
            for b in &s.blocks {
                block(f, b);
            }
        });
        f.y += high + 10.0;
    }
}

fn block(f: &mut Form, b: &Block) {
    const HIGH: f32 = 19.5;
    match b {
        Block::P { spans } => {
            f.flow(&runs(spans), 0.0, HIGH);
            f.y += 8.0;
        }
        Block::Img { name, alt } => {
            f.y += 4.0;
            let w = f.width().min(640.0);
            let h = crate::guide_art::height(name, w);
            let b = f.at(0.0, w, h);
            f.art(b, name);
            f.y += h + 4.0;
            for l in crate::form::wrap(alt, 11.0, false, f.width()) {
                let b = f.at(0.0, f.width(), 16.5);
                f.text(b, &l, 11.0, TEXT_DIM, Face::Plain);
                f.y += 16.5;
            }
            f.y += 14.0;
        }
        Block::Ul { items } | Block::Ol { items } => {
            for (n, i) in items.iter().enumerate() {
                let mark = if matches!(b, Block::Ol { .. }) {
                    format!("{}.", n + 1)
                } else {
                    "•".into()
                };
                let w = crate::form::measure(&mark, FONT_SIZE, false);
                let at = f.at(16.0 - w, w + 2.0, HIGH);
                f.text(at, &mark, FONT_SIZE, TEXT, Face::Plain);
                f.flow(&runs(i), 22.0, HIGH);
                f.y += 8.0;
            }
            f.y += 8.0;
        }
    }
}

// --- Keyboard Shortcuts

#[derive(Default)]
pub struct Keys {
    pub query: String,
    /// The command waiting for its new keys.
    pub waiting: Option<String>,
    /// Keys another command holds: for which command, the keys, and whose they are.
    pending: Option<(String, String, String)>,
    notice: Option<String>,
}

impl Keys {
    /// Everything of this dialog is described here, its search box in the title bar too.
    pub(crate) fn body(&self, view: &View, f: &mut Form) {
        let (map, all) = (&view.shortcuts.map, f.body);
        let q = typed(f, &self.query);
        let b = r(
            all.min.x + 144.0,
            all.min.y + 8.0,
            all.max.x - 46.0,
            all.min.y + 32.0,
        );
        f.search(b, &q, "Search commands or keys", "words:query");
        f.y += 40.0;
        if self.pending.is_some() || self.notice.is_some() {
            let b = f.at(1.0, f.width() - 2.0, 34.0);
            f.fill(b, SURFACE_3);
            let words = f.at(14.0, f.width() - 28.0, 34.0);
            if let Some((id, chord, owner)) = &self.pending {
                let text = format!(
                    "{chord} is used by {}. Move it to {}?",
                    path_of(owner),
                    path_of(id)
                );
                f.text(words, &text, FONT_SIZE, TEXT, Face::Plain);
                let x = f.width() - 14.0;
                f.y += 6.0;
                let b = f.at(x - 126.0, 58.0, 22.0);
                f.small_button(b, "Move", true, "move");
                let b = f.at(x - 62.0, 62.0, 22.0);
                f.small_button(b, "Cancel", true, "keep");
                f.y -= 6.0;
            } else if let Some(n) = &self.notice {
                f.text(words, n, FONT_SIZE, TEXT_DIM, Face::Plain);
            }
            f.y += 34.0;
        }
        let bottom = all.max.y - 44.0;
        let list = r(all.min.x + 1.0, f.y, all.max.x - 1.0, bottom);
        let q = q.trim().to_lowercase();
        let shown = commands().iter().filter(|c| {
            let mut texts = vec![c.path.clone()];
            texts.extend(map.chords_for(&c.id));
            q.is_empty() || matches(&q, &texts)
        });
        let shown: Vec<_> = shown.collect();
        let scroll = view.small.scroll.get("modal:keys").copied().unwrap_or(0.0);
        f.pane("modal:keys", list, 0.0, scroll, |f| {
            const HIGH: f32 = 26.0;
            let wide = f.width();
            if shown.is_empty() {
                f.y += 10.0;
                let b = f.at(14.0, wide - 28.0, 18.0);
                f.text(b, "No commands match.", FONT_SIZE, TEXT_FAINT, Face::Plain);
            }
            for c in &shown {
                let waits = self.waiting.as_deref() == Some(c.id.as_str());
                let row = f.at(0.0, wide, HIGH);
                if waits {
                    f.fill(row, ACCENT_DIM);
                }
                let line = r(row.min.x, row.max.y - 1.0, row.max.x, row.max.y);
                f.fill(line, SURFACE_1);
                let b = f.at(14.0, 336.0, 25.0);
                f.text(b, &c.path, FONT_SIZE, TEXT, Face::Plain);
                let changed = map.is_changed(&c.id);
                if changed {
                    let x = 20.0 + crate::form::measure(&c.path, FONT_SIZE, false);
                    let b = f.at(x, 40.0, 25.0);
                    f.text(b, "edited", FONT_SIZE_SMALL, PLAYHEAD, Face::Plain);
                }
                let keys = map.chords_for(&c.id);
                let mut x = 363.0;
                if waits {
                    let b = f.at(x, 180.0, 25.0);
                    f.text(
                        b,
                        "Press keys. Esc cancels.",
                        FONT_SIZE_SMALL,
                        Color32::WHITE,
                        Face::Plain,
                    );
                } else if keys.is_empty() {
                    let b = f.at(x, 60.0, 25.0);
                    f.text(b, "None", FONT_SIZE, TEXT_FAINT, Face::Plain);
                } else {
                    for k in &keys {
                        x += f.key(x, 25.0, k) + 4.0;
                    }
                }
                f.y += 1.5;
                let b = f.at(wide - 197.0, 63.0, 22.0);
                f.small_button(b, "Change", true, &format!("change:{}", c.id));
                let b = f.at(wide - 130.0, 50.0, 22.0);
                f.small_button(b, "Clear", !keys.is_empty(), &format!("clear:{}", c.id));
                let b = f.at(wide - 76.0, 61.0, 22.0);
                f.small_button(b, "Default", changed, &format!("default:{}", c.id));
                f.y += HIGH - 1.5;
            }
        });
        f.fill(
            r(all.min.x + 1.0, bottom, all.max.x - 1.0, bottom + 1.0),
            BORDER,
        );
        let at = |x: f32, w: f32| r(x, bottom + 11.0, x + w, bottom + 33.0);
        f.small_button(
            at(all.min.x + 15.0, 129.0),
            "Reset All to Defaults",
            true,
            "reset",
        );
        f.small_button(
            at(all.min.x + 144.0, 123.0),
            "Import shortcuts...",
            true,
            "import",
        );
        let b = at(all.max.x - 87.0, 72.0);
        f.small_button(b, "Close", true, "close");
        f.edge(b, ACCENT);
    }
}

/// Every word of the search is somewhere in the texts.
fn matches(q: &str, texts: &[String]) -> bool {
    let all = texts.join(" ").to_lowercase();
    q.split_whitespace().all(|w| all.contains(w))
}

// --- About

#[derive(Default)]
pub struct About {
    notices: bool,
    pub query: String,
}

#[derive(serde::Deserialize)]
struct Notice {
    name: String,
    version: String,
    license: String,
}

fn notices() -> &'static [Notice] {
    static ALL: OnceLock<Vec<Notice>> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str(include_str!("../../src/assets/third-party.json")).unwrap_or_default()
    })
}

impl About {
    pub(crate) fn body(&self, view: &View, f: &mut Form) {
        let h = f.width() * 134.0 / 372.0;
        let b = f.at(0.0, f.width(), h);
        f.logo(b);
        f.y += h + 8.0;
        let para = |f: &mut Form, text: &str, size: f32, c: Color32, high: f32| {
            for l in crate::form::wrap(text, size, false, f.width()) {
                let b = f.at(0.0, f.width(), high);
                f.text(b, &l, size, c, Face::Plain);
                f.y += high;
            }
            f.y += 8.0;
        };
        let version = format!("Version {}", view.version());
        para(f, &version, FONT_SIZE, VALUE, 18.85);
        para(
            f,
            "A free, open-source multitrack audio editor for podcasters and voiceover.",
            FONT_SIZE,
            TEXT,
            18.85,
        );
        let words = "No account, no sign-in, no telemetry, no tracking. The app goes online only when you pick Help > Check for Updates or a link in the Help menu, or if you turn on the weekly update check (off by default). Your audio and sessions stay on your computer.";
        let lines = crate::form::wrap(words, FONT_SIZE_SMALL, false, f.width() - 18.0);
        let b = f.at(0.0, f.width(), 12.0 + 17.4 * lines.len() as f32);
        f.fill(b, SURFACE_1);
        f.fill(r(b.min.x, b.min.y, b.min.x + 2.0, b.max.y), ACCENT);
        f.y += 6.0;
        for l in lines {
            let b = f.at(10.0, f.width() - 18.0, 17.4);
            f.text(b, &l, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            f.y += 17.4;
        }
        f.y += 14.0;
        para(
            f,
            "Copyright (c) The GeekCast Radio Network, LLC.",
            FONT_SIZE,
            TEXT,
            18.85,
        );
        para(f, "Licensed under the GNU General Public License v3.0 or later. This program comes with no warranty. You may redistribute it under the terms of that license.", FONT_SIZE_SMALL, TEXT_DIM, 17.4);
        para(
            f,
            "Not affiliated with or endorsed by Adobe.",
            FONT_SIZE_SMALL,
            TEXT_DIM,
            17.4,
        );
        if !self.notices {
            return f.y += 3.0;
        }
        let all = notices();
        para(f, &format!("Altered Audio Editor is built on these open-source libraries, each under its own licence. {} are listed, including some used only on certain systems. Credit for code we adapted is in ATTRIBUTION.md in the source.", all.len()), FONT_SIZE_SMALL, TEXT_DIM, 17.4);
        let q = typed(f, &self.query);
        let b = f.at(0.0, f.width(), 26.0);
        f.search(b, &q, "Search by name or licence", "words:query");
        f.y += 32.0;
        let b = f.at(0.0, f.width(), 220.0);
        f.edge(b, BORDER);
        let q = q.trim().to_lowercase();
        let scroll = view.small.scroll.get("modal:notices").copied();
        f.pane(
            "modal:notices",
            b.shrink(1.0),
            0.0,
            scroll.unwrap_or(0.0),
            |f| {
                let has = |t: &str| t.to_lowercase().contains(&q);
                let mut any = false;
                for n in all.iter().filter(|n| has(&n.name) || has(&n.license)) {
                    any = true;
                    let b = f.at(8.0, f.width() - 16.0, 21.0);
                    let name = format!("{} {}", n.name, n.version);
                    f.text(b, &name, FONT_SIZE_SMALL, TEXT, Face::Plain);
                    f.text_right(b, &n.license, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
                    f.y += 21.0;
                }
                if !any {
                    f.fine("Nothing matches.");
                }
            },
        );
        f.y += 230.0;
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let label = if self.notices {
            "Hide open source notices"
        } else {
            "Open source notices"
        };
        vec![foot(label, "notices"), foot("OK", "close").main()]
    }
}

// --- Log

/// The time of day of a log entry.
fn clock(at: &str) -> &str {
    at.get(11..19).unwrap_or(at)
}

pub(crate) fn log_body(view: &View, f: &mut Form) {
    let head = |f: &mut Form, text: &str| {
        f.y += 10.0;
        let b = f.at(0.0, f.width(), 17.0);
        f.text(b, text, FONT_SIZE_SMALL, TEXT_DIM, Face::Strong);
        f.y += 21.0;
    };
    let lines = |f: &mut Form, all: Vec<String>, size: f32| {
        for t in all {
            for l in crate::form::wrap(&t, size, false, f.width() - 20.0) {
                let b = f.at(16.0, f.width() - 16.0, 17.0);
                f.text(b, &l, size, TEXT, Face::Plain);
                f.y += 17.0;
            }
        }
    };
    let none = |f: &mut Form, text: &str| {
        let b = f.at(0.0, f.width(), 17.0);
        f.text(b, text, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
        f.y += 17.0;
    };
    head(f, "Performance while playing");
    lines(f, view.perf.lines(crate::modal::now_ms()), FONT_SIZE_SMALL);
    head(f, "Slow moments");
    let slow = view.perf.events().iter().rev();
    let slow: Vec<String> = slow
        .map(|e| format!("{} {}", clock(&e.at), e.text))
        .collect();
    if slow.is_empty() {
        none(f, "None noted.");
    } else {
        lines(f, slow, 11.0);
    }
    head(f, "Errors since the app started");
    let wrong = view.errors.iter().rev();
    let wrong: Vec<String> = wrong
        .map(|e| format!("{} {}", clock(&e.at), e.message))
        .collect();
    if wrong.is_empty() {
        none(f, "None.");
    } else {
        lines(f, wrong, 11.0);
    }
    f.y += 14.0;
}

pub(crate) fn log_feet() -> Vec<Foot> {
    vec![
        foot("Refresh", "refresh"),
        foot("Clear numbers", "clear"),
        foot("Close", "close"),
        foot("Copy", "copy").main(),
    ]
}

/// The log as text, for a bug report.
fn log_text(view: &View) -> String {
    let mut out = vec!["Performance while playing:".to_string()];
    out.extend(view.perf.lines(crate::modal::now_ms()));
    out.push(String::new());
    let slow = view.perf.events();
    out.push(if slow.is_empty() {
        "No slow moments noted.".into()
    } else {
        "Slow moments (newest first):".into()
    });
    out.extend(slow.iter().rev().map(|e| format!("[{}] {}", e.at, e.text)));
    out.push(String::new());
    let n = view.errors.len();
    out.push(if n == 0 {
        "No errors since the app started.".into()
    } else {
        format!("Errors since the app started (newest first, {n}):")
    });
    for e in view.errors.iter().rev() {
        out.push(String::new());
        out.push(format!("[{}] {}", e.at, e.message));
    }
    out.join("\n")
}

impl View {
    pub(crate) fn help_dialog(path: &str) -> Option<Kind> {
        Some(match path {
            "Help > User Guide" => Kind::Guide(Guide::default()),
            "Help > Keyboard Shortcuts" | "Edit > Keyboard Shortcuts..." => {
                Kind::Keys(Keys::default())
            }
            "Help > About Altered Audio Editor" => Kind::About(About::default()),
            "Help > Show Log..." => Kind::Log,
            _ => return None,
        })
    }

    /// An error the window showed: said in the status line and kept for the log.
    pub fn went_wrong(&mut self, what: &str) {
        let at = crate::perf_log::iso_time(crate::modal::now_ms());
        crate::bug_info::record_error(&mut self.errors, &at, what, "");
        self.chosen = Some(what.to_string());
    }

    pub(crate) fn help_act(&mut self, what: &str, rest: &str) {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Guide(g)) => {
                if what == "page" {
                    g.picked = rest.to_string();
                    self.small.scroll.remove("modal:page");
                }
            }
            Some(Kind::About(a)) => {
                if what == "notices" {
                    a.notices = !a.notices;
                }
            }
            Some(Kind::Log) => match what {
                "clear" => self.perf.reset(crate::modal::now_ms()),
                "copy" => {
                    self.want_copy = Some(log_text(self));
                    self.chosen = Some("Copied the log.".into());
                }
                _ => {}
            },
            Some(Kind::Keys(k)) => {
                let map = &mut self.shortcuts.map;
                k.notice = None;
                match what {
                    "change" => {
                        k.pending = None;
                        k.waiting = Some(rest.to_string());
                        return;
                    }
                    "clear" => map.clear(rest),
                    "default" => map.reset(rest),
                    "reset" => {
                        map.reset_all();
                        k.notice = Some("All shortcuts are back to their defaults.".into());
                    }
                    "move" => {
                        if let Some((id, chord, _)) = k.pending.take() {
                            return self.give_keys(&id, &chord);
                        }
                    }
                    "import" => {
                        self.want_shortcuts = true;
                        return;
                    }
                    _ => {
                        k.pending = None;
                        return;
                    }
                }
                k.pending = None;
                self.save_shortcuts();
            }
            _ => {}
        }
    }

    fn give_keys(&mut self, id: &str, chord: &str) {
        let Some(Kind::Keys(k)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        k.waiting = None;
        k.notice = match self.shortcuts.map.assign(id, chord) {
            Ok(Some(lost)) => Some(format!("{chord} was removed from {}.", path_of(&lost))),
            Ok(None) => None,
            Err(e) => Some(e),
        };
        self.save_shortcuts();
    }

    /// A key while a command waits for its new ones. False when none does.
    pub fn catch_keys(&mut self, press: &crate::keys::Press) -> bool {
        let Some(Kind::Keys(k)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return false;
        };
        let Some(id) = k.waiting.clone() else {
            return false;
        };
        if press.key == "Escape" {
            k.waiting = None;
            return true;
        }
        let Some(chord) = crate::chord::parse_chord(&press.text()) else {
            return true;
        };
        match self.shortcuts.map.action_for(&chord) {
            Some(owner) if owner != id => {
                k.pending = Some((id, chord, owner.to_string()));
                k.waiting = None;
            }
            _ => self.give_keys(&id, &chord),
        }
        true
    }

    /// Shortcuts exported by another editor.
    pub fn import_shortcuts(&mut self, xml: &str) {
        let said = match crate::shortcut_import::parse_export(xml) {
            Err(e) => e,
            Ok(got) => {
                let map = &mut self.shortcuts.map;
                let done = crate::shortcut_import::apply_import(
                    &got.bindings,
                    &map.overrides().into_iter().collect(),
                    &default_bindings().into_iter().collect(),
                );
                map.set_overrides(&done.overrides.into_iter().collect());
                self.save_shortcuts();
                let mut t = format!("Brought in {} commands.", got.bindings.len());
                if !done.taken_from.is_empty() {
                    let n = done.taken_from.len();
                    t += &format!(" {n} of our own shortcuts gave way to them.");
                }
                if !got.unmapped.is_empty() {
                    let n = got.unmapped.len();
                    t += &format!(" {n} commands have no match here yet.");
                }
                t
            }
        };
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Keys(k)) => k.notice = Some(said),
            _ => self.chosen = Some(said),
        }
    }

    /// The search box of the open dialog.
    pub(crate) fn help_searched(&mut self, text: &str) {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Guide(g)) => g.query = text.into(),
            Some(Kind::Keys(k)) => k.query = text.into(),
            Some(Kind::About(a)) => a.query = text.into(),
            _ => return,
        }
        for p in ["nav", "page", "keys", "notices"] {
            self.small.scroll.remove(&format!("{ID}:{p}"));
        }
    }
}
