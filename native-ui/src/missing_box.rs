// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Files Not Found: the audio files a session plays that are not where it says, one to a line.
//! They are linked from here, one by one or by looking through a folder, and the box stays open
//! and says how far each is.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

use crate::form::{Face, Form};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::{r, View};
use crate::theme::*;

/// The green of a file that is ready.
const LINKED: egui::Color32 = egui::Color32::from_rgb(0x5c, 0xbf, 0x92);
/// Starts as every part of a dialog does, so its place is let go of when the box closes.
const ROWS: &str = "modal:missing";
const LINE: f32 = 22.0;
/// How many lines are seen at once, and how many folder entries a search looks at.
const SEEN: usize = 8;
const MOST: usize = 200_000;

#[derive(Clone, Debug, PartialEq)]
enum State {
    Missing,
    Reading,
    Linked,
    Failed,
}

#[derive(Clone, Debug)]
struct One {
    /// Where the session says it is, and where it is now.
    was: PathBuf,
    now: Option<PathBuf>,
    state: State,
}

#[derive(Clone, Debug)]
pub struct Missing {
    files: Vec<One>,
    all: usize,
    chosen: usize,
    said: String,
    looking: bool,
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

impl Missing {
    fn left(&self) -> usize {
        self.files.iter().filter(|f| f.now.is_none()).count()
    }

    pub(crate) fn body(&self, view: &View, f: &mut Form) {
        f.para(
            &format!(
                "{} of the {} files in this session were not found. Their clips stay where they are. Link one, and others in the same folder are linked with it.",
                self.files.len(),
                self.all
            ),
            TEXT,
        );
        f.y += 4.0;
        let b = f.at(0.0, f.width(), LINE);
        let (name, state) = (b.width() * 0.4, b.width() * 0.17);
        let cols = [
            (b.min.x + 8.0, name - 14.0),
            (b.min.x + name, state - 8.0),
            (b.min.x + name + state, b.width() - name - state - 8.0),
        ];
        f.fill(b, SURFACE_3);
        for (k, head) in ["Name", "Status", "Folder"].iter().enumerate() {
            let at = r(cols[k].0, b.min.y, cols[k].0 + cols[k].1, b.max.y);
            f.text(at, head, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        }
        f.y += LINE;
        let high = LINE * self.files.len().clamp(3, SEEN) as f32;
        let pane = f.at(0.0, f.width(), high);
        f.fill(pane, SURFACE_0);
        let scroll = view.small.scroll.get(ROWS).copied().unwrap_or(0.0);
        f.pane(ROWS, pane, 0.0, scroll, |f| {
            for (i, one) in self.files.iter().enumerate() {
                let b = f.at(0.0, f.width(), LINE);
                if i == self.chosen {
                    f.fill(b, ACCENT_DIM);
                }
                let (words, ink) = match one.state {
                    State::Missing => ("Not found", DANGER),
                    State::Reading => ("Reading...", TEXT_DIM),
                    State::Linked => ("Linked", LINKED),
                    State::Failed => ("Cannot be read", DANGER),
                };
                let ink = if i == self.chosen { TEXT } else { ink };
                let path = one.now.as_ref().unwrap_or(&one.was);
                let folder = path.parent().map(|p| p.display().to_string());
                let own = |s: String, k: usize| {
                    let room = cols[k].1.min(b.max.x - 6.0 - cols[k].0);
                    crate::menus::shorten(&s, FONT_SIZE_SMALL, room)
                };
                let texts = [
                    (own(name_of(path), 0), TEXT),
                    (words.to_string(), ink),
                    (own(folder.unwrap_or_default(), 2), TEXT_DIM),
                ];
                for (k, (text, ink)) in texts.iter().enumerate() {
                    let at = r(cols[k].0, b.min.y, cols[k].0 + cols[k].1, b.max.y);
                    f.text(at, text, FONT_SIZE_SMALL, *ink, Face::Plain);
                }
                f.press(b, &format!("missing:pick:{i}"));
                f.y += LINE;
            }
        });
        f.y += high + 10.0;
        let said = match (self.looking, self.left()) {
            (true, _) => "Looking through the folder...",
            (_, 0) => "All files are linked. Save the session to keep it.",
            _ if !self.said.is_empty() => &self.said,
            _ => "Pick a file and press Link Media, or let a folder be searched for all of them.",
        };
        f.para(said, TEXT_DIM);
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        if self.left() == 0 {
            return vec![foot("Close", "close").main()];
        }
        let one = self.files.get(self.chosen);
        let can = one.is_some_and(|o| matches!(o.state, State::Missing | State::Failed));
        vec![
            foot("Close", "close"),
            foot("Search a Folder...", "missing:folder").when(!self.looking),
            foot("Link Media...", "missing:link").when(can).main(),
        ]
    }
}

/// The files of `wanted` that are in `dir` or under it, by name: each with where it is.
pub fn search(dir: &Path, wanted: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
    let mut left: Vec<(String, &PathBuf)> = wanted
        .iter()
        .map(|p| (name_of(p).to_lowercase(), p))
        .collect();
    let (mut found, mut dirs, mut seen) = (Vec::new(), VecDeque::from([dir.to_path_buf()]), 0);
    // The folder nearest to the one picked comes first.
    while let Some(dir) = dirs.pop_front() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            seen += 1;
            if left.is_empty() || seen > MOST {
                return found;
            }
            // Links to folders are not followed, so it cannot go round.
            match e.file_type() {
                Ok(t) if t.is_dir() => dirs.push_back(e.path()),
                Ok(_) => {
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    if let Some(i) = left.iter().position(|l| l.0 == name) {
                        found.push((left.remove(i).1.clone(), e.path()));
                    }
                }
                Err(_) => {}
            }
        }
    }
    found
}

impl View {
    fn missing(&mut self) -> Option<&mut Missing> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Missing(m)) => Some(m),
            _ => None,
        }
    }

    /// Lists the files of the session just opened that were not found.
    pub fn ask_missing(&mut self) {
        let of = |f: &&crate::shell::FileRow| f.of_session.is_some();
        let bad = self.files.iter().filter(of).filter(|f| f.error.is_some());
        let files: Vec<One> = bad
            .filter_map(|f| f.path.clone())
            .map(|was| One {
                was,
                now: None,
                state: State::Missing,
            })
            .collect();
        if files.is_empty() {
            return;
        }
        let all = self.files.iter().filter(of).count();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::Missing(Missing {
            files,
            all,
            chosen: 0,
            said: String::new(),
            looking: false,
        })));
    }

    pub(crate) fn missing_act(&mut self, what: &str, rest: &str) {
        let Some(m) = self.missing().filter(|_| what == "missing") else {
            return;
        };
        if let Some(i) = rest.strip_prefix("pick:").and_then(|i| i.parse().ok()) {
            m.chosen = i;
            return;
        }
        m.said.clear();
        match rest {
            "link" => {
                let was = m.files.get(m.chosen).map(|o| o.was.clone());
                let at = |f: &crate::shell::FileRow| f.path == was;
                self.want_link = was.as_ref().and_then(|_| self.files.iter().position(at));
            }
            "folder" => self.want_search = true,
            _ => {}
        }
    }

    /// The files a folder is to be searched for. The box says it is being looked through.
    pub fn missing_searched_for(&mut self) -> Vec<PathBuf> {
        let Some(m) = self.missing() else {
            return Vec::new();
        };
        m.looking = true;
        let left = m.files.iter().filter(|f| f.now.is_none());
        let left = left.filter(|f| f.state != State::Reading);
        left.map(|f| f.was.clone()).collect()
    }

    /// A folder was looked through for them.
    pub fn missing_found(&mut self, found: usize) {
        if let Some(m) = self.missing() {
            m.looking = false;
            m.said = match found {
                0 => "None of the missing files are in that folder.".into(),
                1 => "Found 1 file.".into(),
                n => format!("Found {n} files."),
            };
        }
    }

    /// A file is read from its new place: `now` is empty while it is, then whether that worked.
    pub fn missing_linked(&mut self, was: &Path, new: &Path, worked: Option<bool>) {
        let next = |m: &Missing| m.files.iter().position(|f| f.state == State::Missing);
        if let Some(m) = self.missing() {
            let Some(one) = m.files.iter_mut().find(|f| f.was == was) else {
                return;
            };
            one.state = match worked {
                None => State::Reading,
                Some(true) => State::Linked,
                Some(false) => State::Failed,
            };
            one.now = (worked == Some(true)).then(|| new.to_path_buf());
            // The next one that is missing is ready to be linked.
            let done = m.files.get(m.chosen).is_some_and(|f| f.now.is_some());
            if let Some(i) = next(m).filter(|_| done) {
                m.chosen = i;
            }
        }
    }

    /// Whether a file still counts as missing.
    pub fn still_missing(&self, was: &Path) -> bool {
        let same = |f: &&crate::shell::FileRow| f.path.as_deref() == Some(was);
        self.files
            .iter()
            .find(same)
            .is_some_and(|f| f.error.is_some())
    }

    /// What a link brings with it: the file itself, then the missing ones in the same folder. None
    /// is given twice.
    pub fn links_with(&self, was: PathBuf, new: PathBuf) -> Vec<(PathBuf, PathBuf)> {
        let mut all = vec![(was.clone(), new.clone())];
        if was != new {
            all.extend(self.missing_beside(&new));
        }
        let mut seen = HashSet::new();
        all.retain(|(w, _)| seen.insert(w.clone()));
        all
    }
}
