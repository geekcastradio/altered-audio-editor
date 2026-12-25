// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Pull from Network Library and Update from Network Library: which bins to copy, or which copies
//! to replace with a newer version. Nothing is ticked to begin with.

use std::path::PathBuf;

use serde_json::Value;

use crate::form::{Face, Form};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::View;
use crate::theme::*;

/// One line that can be ticked.
#[derive(Clone, Debug)]
pub struct Line {
    pub name: String,
    pub note: String,
    pub on: bool,
    pub goes: Goes,
}

#[derive(Clone, Debug)]
pub enum Goes {
    /// The new items of a bin of the shared folder.
    Items(Vec<Value>),
    /// The item of one's own library that has a newer version.
    Newer(String),
}

impl Line {
    fn usable(&self) -> bool {
        !matches!(&self.goes, Goes::Items(i) if i.is_empty())
    }
}

#[derive(Clone, Debug)]
pub struct Shared {
    /// The library the bins are copied into, and its name. Nothing for an update.
    pub into: Option<(PathBuf, String)>,
    pub lines: Vec<Line>,
}

impl Shared {
    pub fn title(&self) -> &'static str {
        match self.into {
            Some(_) => "Pull from Network Library",
            None => "Update from Network Library",
        }
    }

    fn any(&self) -> bool {
        self.lines.iter().any(Line::usable)
    }

    fn all_on(&self) -> bool {
        self.lines.iter().all(|l| l.on)
    }

    /// What is ticked: the new items of the bins, each once, though two bins may hold it.
    fn items(&self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        for l in self.lines.iter().filter(|l| l.on) {
            let Goes::Items(items) = &l.goes else {
                continue;
            };
            for i in items {
                if !out.iter().any(|o| o["id"] == i["id"]) {
                    out.push(i.clone());
                }
            }
        }
        out
    }

    fn newer(&self) -> Vec<String> {
        let on = self.lines.iter().filter(|l| l.on);
        on.filter_map(|l| match &l.goes {
            Goes::Newer(id) => Some(id.clone()),
            Goes::Items(_) => None,
        })
        .collect()
    }

    fn count(&self) -> usize {
        self.items().len() + self.newer().len()
    }

    pub(crate) fn body(&self, f: &mut Form) {
        let into = self.into.as_ref().map(|i| i.1.as_str());
        let words = match into {
            Some(_) if self.lines.is_empty() => {
                "The Network Library has no bins yet. Items can still be copied one at a time."
                    .to_string()
            }
            Some(name) if !self.any() => {
                format!("{name} already has a copy of everything in the Network Library bins.")
            }
            Some(name) => format!("Tick the bins to copy into {name}. Only items it does not have yet are added. Copies you already have are never replaced here, and nothing in your sessions changes."),
            None if self.lines.is_empty() => {
                "Everything copied from the Network Library is up to date.".to_string()
            }
            None => "These items have a newer version in the Network Library. Tick the ones to replace. Your copy is replaced in this library only, and Undo puts it back.".to_string(),
        };
        f.para(&words, TEXT);
        if !self.any() {
            return;
        }
        for (n, l) in self.lines.iter().enumerate() {
            let b = f.at(0.0, f.width() - 130.0, 20.0);
            match l.usable() {
                true => f.tick(b, l.on, &l.name, &format!("tick:{n}")),
                false => {
                    let b = b.translate(egui::vec2(20.0, 0.0));
                    f.text(b, &l.name, FONT_SIZE, TEXT_FAINT, Face::Plain);
                }
            }
            let b = f.at(f.width() - 126.0, 126.0, 20.0);
            f.text_right(b, &l.note, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            f.y += 24.0;
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        if !self.any() {
            return vec![foot("Close", "close").main()];
        }
        let n = self.count();
        let named = |word: &str| match n {
            0 => word.to_string(),
            n => format!("{word} {n}"),
        };
        let mut out = vec![foot("Cancel", "close")];
        if self.into.is_none() {
            let all = if self.all_on() { "Clear" } else { "Select All" };
            out.push(foot(all, "all"));
        }
        let word = if self.into.is_some() {
            "Copy"
        } else {
            "Update"
        };
        out.push(foot(&named(word), "apply").main().when(n > 0));
        out
    }
}

impl View {
    pub fn open_shared(&mut self, s: Shared) {
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::Shared(s)));
    }

    pub(crate) fn shared_act(&mut self, what: &str, rest: &str) {
        let Some(Kind::Shared(s)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        match what {
            "tick" => {
                let l = rest.parse().ok().and_then(|n: usize| s.lines.get_mut(n));
                if let Some(l) = l.filter(|l| l.usable()) {
                    l.on = !l.on;
                }
            }
            "all" => {
                let on = !s.all_on();
                s.lines.iter_mut().for_each(|l| l.on = on);
            }
            "apply" if s.count() > 0 => {
                let s = s.clone();
                self.close_modal();
                match &s.into {
                    Some((dir, _)) => self.copy_shared(s.items(), dir),
                    None => self.update_from_network(&s.newer()),
                }
            }
            _ => {}
        }
    }
}
