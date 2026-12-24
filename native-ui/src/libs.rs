// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Libraries panel of the native window: make or open a library folder, add audio to it, and
//! put an item on a track. The library files are read and written by the app's own `library`
//! module, so both windows share them.

use std::path::{Path, PathBuf};

use egui::{Pos2, Rect};

use crate::quickpass::button;
use crate::shell::{r, View, P};
use crate::theme::*;

const ROW: f32 = 19.0;
const FIRST_ROW: f32 = 76.0;

pub struct Row {
    pub name: String,
    pub path: PathBuf,
    pub seconds: f64,
}

/// What only the window can do, because it owns the system's dialogs and the file reading.
#[derive(Debug, Clone, PartialEq)]
pub enum Want {
    New,
    Open,
    Add,
    Place(PathBuf),
}

#[derive(Default)]
pub struct Panel {
    pub dir: Option<PathBuf>,
    pub name: String,
    pub rows: Vec<Row>,
    pub selected: Option<usize>,
    pub scroll: usize,
    pub status: String,
    pub want: Option<Want>,
}

/// A library's name and audio items.
type Listing = (String, Vec<Row>);

impl Panel {
    pub fn create(&mut self, dir: &Path) {
        let name = dir
            .file_name()
            .map_or_else(|| "Library".into(), |n| n.to_string_lossy().into_owned());
        match make(dir, &name) {
            Ok(()) => self.open(dir),
            Err(e) => self.status = e,
        }
    }

    pub fn open(&mut self, dir: &Path) {
        match list(dir) {
            Ok((name, rows)) => {
                self.dir = Some(dir.to_path_buf());
                self.name = name;
                self.rows = rows;
                self.selected = None;
                self.scroll = 0;
                self.status.clear();
            }
            Err(e) => self.status = e,
        }
    }

    /// Copies files into the open library.
    pub fn add(&mut self, files: &[PathBuf]) {
        let Some(dir) = self.dir.clone() else { return };
        match add(&dir, files) {
            Ok(note) => {
                self.open(&dir);
                self.status = note;
            }
            Err(e) => self.status = e,
        }
    }

    fn close(&mut self) {
        *self = Panel::default();
    }

    /// Scrolls the list by `lines` rows.
    pub fn wheel(&mut self, lines: isize) {
        let last = self.rows.len().saturating_sub(1);
        self.scroll = self.scroll.saturating_add_signed(lines).min(last);
    }
}

#[cfg(all(feature = "media", not(test)))]
fn make(dir: &Path, name: &str) -> Result<(), String> {
    crate::library::store::create(dir, name)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(all(feature = "media", not(test)))]
fn list(dir: &Path) -> Result<Listing, String> {
    use crate::library::{store, LibraryItemKind};
    let lib = store::open(dir).map_err(|e| e.to_string())?;
    let rows = lib
        .items
        .iter()
        .filter(|i| i.kind == LibraryItemKind::Audio)
        .map(|i| Row {
            name: i.name.clone(),
            path: store::item_path(dir, i),
            seconds: i.length as f64 / f64::from(i.sample_rate.max(1)),
        })
        .collect();
    Ok((lib.name, rows))
}

#[cfg(all(feature = "media", not(test)))]
fn add(dir: &Path, files: &[PathBuf]) -> Result<String, String> {
    use crate::library::store;
    let mut lib = store::open(dir).map_err(|e| e.to_string())?;
    let (items, skipped) = store::import(dir, files, true).map_err(|e| e.to_string())?;
    let n = items.len();
    lib.items.extend(items);
    store::save(dir, &lib).map_err(|e| e.to_string())?;
    Ok(match skipped.first() {
        Some(s) => format!("Added {n}, skipped {}: {}", skipped.len(), s.reason),
        None => format!("Added {n}"),
    })
}

#[cfg(not(all(feature = "media", not(test))))]
const NONE: &str = "This build cannot read libraries.";

#[cfg(not(all(feature = "media", not(test))))]
fn make(_: &Path, _: &str) -> Result<(), String> {
    Err(NONE.into())
}

#[cfg(not(all(feature = "media", not(test))))]
fn list(_: &Path) -> Result<Listing, String> {
    Err(NONE.into())
}

#[cfg(not(all(feature = "media", not(test))))]
fn add(_: &Path, _: &[PathBuf]) -> Result<String, String> {
    Err(NONE.into())
}

/// The parts of the panel that take a press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    New,
    Open,
    Add,
    ToTrack,
    Close,
    Row(usize),
}

/// Where a part of the panel is. `New` and `Open` sit lower while no library is open.
pub fn place(rect: Rect, open: bool, hit: Hit) -> Rect {
    let b = |x0: f32, y0: f32, x1: f32, y1: f32| {
        r(
            rect.min.x + x0,
            rect.min.y + y0,
            rect.min.x + x1,
            rect.min.y + y1,
        )
    };
    match hit {
        Hit::New if !open => b(10.0, 92.0, rect.width() - 10.0, 114.0),
        Hit::Open if !open => b(10.0, 122.0, rect.width() - 10.0, 144.0),
        Hit::New | Hit::Open => Rect::NOTHING,
        Hit::Add => b(6.0, 28.0, 90.0, 49.0),
        Hit::ToTrack => b(94.0, 28.0, 178.0, 49.0),
        Hit::Close => b(182.0, 28.0, 240.0, 49.0),
        Hit::Row(i) => {
            let y = FIRST_ROW + ROW * i as f32;
            b(0.0, y, rect.width(), y + ROW)
        }
    }
}

fn shown(rect: Rect) -> usize {
    ((rect.height() - FIRST_ROW - 22.0) / ROW).max(0.0) as usize
}

pub(crate) fn draw(p: &P, rect: Rect, panel: &Panel) {
    let clipped = P {
        p: &p.p.with_clip_rect(rect),
    };
    let open = panel.dir.is_some();
    if !open {
        for (y, t) in [
            (54.0, "Keep intros, beds, promos and legal reads in a"),
            (71.0, "library and reuse them in every episode."),
        ] {
            clipped.text_center(rect.center().x, rect.min.y + y, t, FONT_SIZE, TEXT_DIM);
        }
        button(
            p,
            place(rect, open, Hit::New),
            "New Library...",
            true,
            false,
        );
        button(
            p,
            place(rect, open, Hit::Open),
            "Open Library...",
            true,
            false,
        );
        clipped.text(
            rect.min.x + 8.0,
            rect.min.y + 160.0,
            &panel.status,
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
        return;
    }
    button(p, place(rect, open, Hit::Add), "Add Files...", true, false);
    button(
        p,
        place(rect, open, Hit::ToTrack),
        "To Track",
        panel.selected.is_some(),
        false,
    );
    button(p, place(rect, open, Hit::Close), "Close", true, false);
    clipped.text(
        rect.min.x + 8.0,
        rect.min.y + 63.0,
        &panel.name,
        FONT_SIZE,
        TEXT,
    );
    for (n, row) in panel
        .rows
        .iter()
        .enumerate()
        .skip(panel.scroll)
        .take(shown(rect))
    {
        let at = place(rect, open, Hit::Row(n - panel.scroll));
        if panel.selected == Some(n) {
            p.rect(at, SURFACE_3);
        }
        let secs = row.seconds.round() as u64;
        clipped.text(
            rect.min.x + 8.0,
            at.center().y,
            &format!("{}:{:02}", secs / 60, secs % 60),
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
        clipped.text(
            rect.min.x + 52.0,
            at.center().y,
            &row.name,
            FONT_SIZE_SMALL,
            TEXT,
        );
    }
    let foot = rect.max.y - 20.0;
    p.hline(foot, rect.min.x, rect.max.x, BORDER);
    let text = if !panel.status.is_empty() {
        panel.status.as_str()
    } else if panel.rows.is_empty() {
        "Nothing in it yet. Add some audio."
    } else {
        "Pick an item, then To Track."
    };
    clipped.text(
        rect.min.x + 8.0,
        foot + 10.0,
        text,
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
}

impl View {
    /// A press on the Libraries panel.
    pub(crate) fn libs_click(&mut self, rect: Rect, at: Pos2) {
        let panel = &mut self.libs;
        let open = panel.dir.is_some();
        let fixed: &[Hit] = if open {
            &[Hit::Add, Hit::ToTrack, Hit::Close]
        } else {
            &[Hit::New, Hit::Open]
        };
        match fixed
            .iter()
            .find(|h| place(rect, open, **h).contains(at))
            .copied()
        {
            Some(Hit::New) => panel.want = Some(Want::New),
            Some(Hit::Open) => panel.want = Some(Want::Open),
            Some(Hit::Add) => panel.want = Some(Want::Add),
            Some(Hit::Close) => panel.close(),
            Some(Hit::ToTrack) => {
                if let Some(row) = panel.selected.and_then(|i| panel.rows.get(i)) {
                    panel.want = Some(Want::Place(row.path.clone()));
                }
            }
            _ if open => {
                if let Some(n) = (0..shown(rect))
                    .find(|n| place(rect, open, Hit::Row(*n)).contains(at))
                    .map(|n| n + panel.scroll)
                    .filter(|n| *n < panel.rows.len())
                {
                    panel.selected = Some(n);
                    panel.status.clear();
                }
            }
            _ => {}
        }
    }
}
