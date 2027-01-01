// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The welcome on a fresh install, and the new pages only after a release that adds some. When it
//! shows is decided by the app's own rule (`welcome.rs`), and both interfaces keep the same note of
//! what was seen. The pages are read from the web interface's list, so there is one of them.

use std::sync::OnceLock;

use serde_json::{json, Value};

use crate::form::{Face, Form};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::View;
use crate::theme::*;
use crate::welcome::{welcome_plan, PlanKind};

const SOURCE: &str = include_str!("../assets/welcome-pages.txt");

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub rev: f64,
    pub title: String,
    pub body: Vec<String>,
    pub image: Option<String>,
}

/// The pages in the web interface's file. Its list is plain text in double quotes, one thing to a
/// line, which a test holds it to.
pub fn pages() -> &'static [Page] {
    static ALL: OnceLock<Vec<Page>> = OnceLock::new();
    ALL.get_or_init(|| {
        let list = SOURCE
            .split("WELCOME_PAGES: readonly WelcomePage[] = [")
            .nth(1);
        let list = list.and_then(|l| l.split("\n];").next()).unwrap_or("");
        let mut out: Vec<Page> = Vec::new();
        for line in list.lines().map(|l| l.trim().trim_end_matches(',')) {
            let said = |t: &str| serde_json::from_str::<String>(t.trim()).ok();
            if let Some(n) = line.strip_prefix("rev:") {
                out.push(Page {
                    rev: n.trim().parse().unwrap_or(0.0),
                    ..Default::default()
                });
            }
            let Some(page) = out.last_mut() else { continue };
            if let Some(t) = line.strip_prefix("title:") {
                page.title = said(t).unwrap_or_default();
            } else if let Some(t) = line.strip_prefix("image:") {
                page.image = said(t);
            } else if line.starts_with('"') {
                page.body.extend(said(line));
            }
        }
        out
    })
}

#[derive(Clone, Debug)]
pub struct Welcome {
    fresh: bool,
    pages: Vec<usize>,
    at: usize,
}

impl Welcome {
    /// What to show at start-up, from the settings as they were saved.
    pub fn plan(saved: Option<&Value>) -> Option<Self> {
        let revs: Vec<f64> = pages().iter().map(|p| p.rev).collect();
        let (kind, pages) = welcome_plan(saved, &revs)?;
        Some(Self {
            fresh: kind == PlanKind::Install,
            pages,
            at: 0,
        })
    }

    fn page(&self) -> &'static Page {
        &pages()[self.pages[self.at]]
    }

    pub fn title(&self) -> &'static str {
        &self.page().title
    }

    pub(crate) fn body(&self, f: &mut Form) {
        if !self.fresh {
            let b = f.at(0.0, f.width(), 16.0);
            f.text(b, "WHAT'S NEW", 10.0, ACCENT, Face::Strong);
            f.y += 20.0;
        }
        if let Some(name) = &self.page().image {
            let w = f.width();
            let h = crate::guide_art::height(name, w);
            let b = f.at(0.0, w, h);
            f.art(b, name);
            f.y += h + 10.0;
        }
        for t in &self.page().body {
            f.para(t, TEXT);
        }
        if self.pages.len() > 1 {
            f.fine(&format!("{} / {}", self.at + 1, self.pages.len()));
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let mut out = vec![foot("Open the User Guide", "guide")];
        if self.at > 0 {
            out.push(foot("Back", "back"));
        }
        out.push(match (self.at + 1 < self.pages.len(), self.fresh) {
            (true, _) => foot("Next", "next").main(),
            (_, true) => foot("Start Editing", "close").main(),
            _ => foot("Got It", "close").main(),
        });
        out
    }
}

impl View {
    /// Shows the welcome if there is one to show. It is noted as seen once it closes.
    pub fn open_welcome(&mut self) {
        if self.modal.is_some() || self.settings_dir.is_none() {
            return;
        }
        let saved = self.saved_value("app.settings");
        if let Some(w) = Welcome::plan(Some(&saved)) {
            self.modal = Some(Modal::of(Kind::Welcome(w)));
        }
    }

    pub(crate) fn welcome_seen(&mut self) {
        let last = pages().iter().map(|p| p.rev).fold(0.0, f64::max);
        self.save_preference("app.settings", |v| {
            v["welcomeRev"] = json!(last as u64);
        });
    }

    pub(crate) fn welcome_act(&mut self, what: &str) {
        let Some(Kind::Welcome(w)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        match what {
            "next" => w.at = (w.at + 1).min(w.pages.len() - 1),
            "back" => w.at = w.at.saturating_sub(1),
            "guide" => {
                self.close_modal();
                self.open_modal("Help > User Guide");
            }
            _ => {}
        }
    }
}
