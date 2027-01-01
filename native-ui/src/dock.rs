// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Where the panels are: a tree of splits with groups of tabbed panels at its ends. Workspaces are
//! built from the same list of steps the web interface uses (`src-tauri/src/docking.rs`), a panel
//! turned on goes to the same home, and the Default comes out where the web page puts it.

use crate::docking::{self, LayoutStep, Placement};
use crate::shell::r;
use egui::{Pos2, Rect};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashSet;

/// Which side of a split keeps its size when the window changes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Hold {
    /// The first side is this many pixels.
    First(f32),
    /// The second side is.
    Second(f32),
    /// The first side is this share of the whole.
    Share(f32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Node {
    Tabs {
        ids: Vec<String>,
        front: usize,
    },
    Split {
        /// Side by side, or one above the other.
        row: bool,
        hold: Hold,
        a: Box<Node>,
        b: Box<Node>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dock {
    /// The workspace this began as.
    pub workspace: String,
    pub root: Node,
}

/// A group of panels as it lies in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub rect: Rect,
    pub ids: Vec<String>,
    pub front: usize,
}

/// A line between two sides that can be dragged: the way to its split from the root (false is the
/// first side), whether the sides are next to each other, the space of both, and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Divider {
    pub path: Vec<bool>,
    pub row: bool,
    pub whole: Rect,
    pub at: f32,
}

/// The place around the panels: under the menu and tool strips, over the status line.
pub fn area(w: f32, h: f32) -> Rect {
    r(0.0, 54.0, w, h - 22.0)
}

/// A panel that is not showing. Nothing is inside it.
pub const HIDDEN: Rect = Rect {
    min: Pos2 {
        x: -9000.0,
        y: -9000.0,
    },
    max: Pos2 {
        x: -9000.0,
        y: -9000.0,
    },
};

impl Node {
    fn tabs(id: &str) -> Self {
        Self::Tabs {
            ids: vec![id.to_string()],
            front: 0,
        }
    }

    pub(crate) fn has(&self, id: &str) -> bool {
        match self {
            Self::Tabs { ids, .. } => ids.iter().any(|i| i == id),
            Self::Split { a, b, .. } => a.has(id) || b.has(id),
        }
    }

    fn group_mut(&mut self, id: &str) -> Option<&mut Node> {
        if let Self::Tabs { ids, .. } = self {
            return ids.iter().any(|i| i == id).then_some(self);
        }
        let Self::Split { a, b, .. } = self else {
            return None;
        };
        if a.has(id) {
            a.group_mut(id)
        } else {
            b.group_mut(id)
        }
    }

    /// Groups under each other that no step gave a height share theirs evenly, however many. For
    /// those the panel `id` has just joined.
    fn even(&mut self, id: &str) {
        if !self.has(id) {
            return;
        }
        fn count(n: &Node) -> f32 {
            match n {
                Node::Split {
                    row: false,
                    hold: Hold::Share(_),
                    a,
                    b,
                } => count(a) + count(b),
                _ => 1.0,
            }
        }
        if let Self::Split { row, hold, a, b } = self {
            if let (false, Hold::Share(s)) = (*row, hold) {
                *s = count(a) / (count(a) + count(b));
            }
            a.even(id);
            b.even(id);
        }
    }

    fn collect(&self, out: &mut Vec<String>) {
        match self {
            Self::Tabs { ids, .. } => out.extend(ids.iter().cloned()),
            Self::Split { a, b, .. } => {
                a.collect(out);
                b.collect(out);
            }
        }
    }

    /// The tree without `id`; None when nothing is left.
    fn without(self, id: &str) -> Option<Node> {
        match self {
            Self::Tabs { mut ids, front } => {
                let at = ids.iter().position(|i| i == id);
                if let Some(at) = at {
                    ids.remove(at);
                }
                if ids.is_empty() {
                    return None;
                }
                let front = match at {
                    Some(k) if k < front => front - 1,
                    _ => front,
                }
                .min(ids.len() - 1);
                Some(Self::Tabs { ids, front })
            }
            Self::Split { row, hold, a, b } => match (a.without(id), b.without(id)) {
                (Some(a), Some(b)) => Some(Self::Split {
                    row,
                    hold,
                    a: Box::new(a),
                    b: Box::new(b),
                }),
                (a, b) => a.or(b),
            },
        }
    }

    fn place(
        &self,
        rect: Rect,
        path: &mut Vec<bool>,
        groups: &mut Vec<Group>,
        lines: &mut Vec<Divider>,
    ) {
        match self {
            Self::Tabs { ids, front } => groups.push(Group {
                // Two pixels of gutter on every side.
                rect: rect.shrink(2.0),
                ids: ids.clone(),
                front: *front,
            }),
            Self::Split { row, hold, a, b } => {
                let whole = if *row { rect.width() } else { rect.height() };
                let first = match hold {
                    Hold::First(px) => *px,
                    Hold::Second(px) => whole - px,
                    Hold::Share(s) => (whole * s).round(),
                }
                .clamp(40.0f32.min(whole / 2.0), (whole - 40.0).max(whole / 2.0));
                let (mut ra, mut rb) = (rect, rect);
                let at = if *row {
                    ra.max.x = rect.min.x + first;
                    rb.min.x = ra.max.x;
                    ra.max.x
                } else {
                    ra.max.y = rect.min.y + first;
                    rb.min.y = ra.max.y;
                    ra.max.y
                };
                lines.push(Divider {
                    path: path.clone(),
                    row: *row,
                    whole: rect,
                    at,
                });
                path.push(false);
                a.place(ra, path, groups, lines);
                path.pop();
                path.push(true);
                b.place(rb, path, groups, lines);
                path.pop();
            }
        }
    }
}

impl Default for Dock {
    fn default() -> Self {
        Self::workspace("default").expect("the Default workspace is built in")
    }
}

impl Dock {
    /// A built-in workspace as it ships.
    pub fn workspace(id: &str) -> Option<Self> {
        Some(Self::laid_out(docking::preset_by_id(id)?))
    }

    /// It is the workspace as it shipped before it was laid out anew: nobody changed it.
    pub fn is_old_start(&self) -> bool {
        Self::before(&self.workspace).is_some_and(|mut was| {
            was.show("editor");
            let mut now = self.clone();
            now.show("editor");
            was == now
        })
    }

    /// The workspace as it shipped before, when it was laid out anew.
    pub fn before(id: &str) -> Option<Self> {
        docking::preset_before(id).map(|p| Self::laid_out(&p))
    }

    fn laid_out(preset: &docking::Preset) -> Self {
        let mut steps = preset.steps.iter();
        let mut dock = Self {
            workspace: preset.id.clone(),
            root: Node::tabs(steps.next().map_or("editor", |s| s.id.as_str())),
        };
        for s in steps {
            dock.step(s);
        }
        dock
    }

    fn step(&mut self, s: &LayoutStep) {
        let Some(place) = &s.placement else { return };
        self.add(
            &s.id,
            place,
            s.width,
            s.height,
            !s.inactive.unwrap_or(false),
        );
    }

    /// Puts a panel somewhere, taking it from where it was.
    pub fn add(
        &mut self,
        id: &str,
        place: &Placement,
        width: Option<f64>,
        height: Option<f64>,
        front: bool,
    ) {
        if self.root.has(id) {
            // The last panel stays: a window with nothing in it could not be used.
            match self.root.clone().without(id) {
                Some(rest) => self.root = rest,
                None => return,
            }
        }
        match place {
            Placement::Edge { edge } => {
                let old = std::mem::replace(&mut self.root, Node::tabs(id));
                self.root = split(edge, Node::tabs(id), old, width, height);
            }
            Placement::Beside {
                reference,
                direction,
            } => {
                let Some(group) = self.root.group_mut(reference) else {
                    return;
                };
                if direction == "within" {
                    if let Node::Tabs { ids, front: f } = group {
                        ids.push(id.to_string());
                        if front {
                            *f = ids.len() - 1;
                        }
                    }
                } else {
                    let old = std::mem::replace(group, Node::tabs(id));
                    *group = split(direction, Node::tabs(id), old, width, height);
                    if height.is_none() {
                        self.root.even(id);
                    }
                }
            }
        }
    }

    pub fn open(&self) -> HashSet<String> {
        let mut v = Vec::new();
        self.root.collect(&mut v);
        v.into_iter().collect()
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.root.has(id)
    }

    /// Open, and the one of its group that shows.
    pub fn is_front(&self, id: &str) -> bool {
        self.groups(1600.0, 900.0)
            .iter()
            .any(|g| g.ids.get(g.front).is_some_and(|f| f == id))
    }

    /// Opens a panel in its home if it is closed, and brings it to the front.
    pub fn show(&mut self, id: &str) {
        if !self.is_open(id) {
            let place = docking::resolve_home(id, &self.open());
            self.add(id, &place, None, None, true);
        }
        if let Some(Node::Tabs { ids, front }) = self.root.group_mut(id) {
            if let Some(i) = ids.iter().position(|i| i == id) {
                *front = i;
            }
        }
    }

    /// Closes a panel. The Editor always stays.
    pub fn close(&mut self, id: &str) {
        if id == "editor" {
            return;
        }
        if let Some(rest) = self.root.clone().without(id) {
            self.root = rest;
        }
    }

    fn placed(&self, w: f32, h: f32) -> (Vec<Group>, Vec<Divider>) {
        let (mut groups, mut lines) = (Vec::new(), Vec::new());
        self.root
            .place(area(w, h), &mut Vec::new(), &mut groups, &mut lines);
        (groups, lines)
    }

    pub fn groups(&self, w: f32, h: f32) -> Vec<Group> {
        self.placed(w, h).0
    }

    /// The box of a panel that shows, or `HIDDEN`.
    pub fn rect(&self, w: f32, h: f32, id: &str) -> Rect {
        self.groups(w, h)
            .into_iter()
            .find(|g| g.ids.get(g.front).is_some_and(|f| f == id))
            .map_or(HIDDEN, |g| g.rect)
    }

    /// The line between panels under the pointer.
    pub fn divider_at(&self, w: f32, h: f32, at: Pos2) -> Option<Divider> {
        self.placed(w, h).1.into_iter().find(|d| {
            let (along, off) = if d.row {
                (at.y >= d.whole.min.y && at.y < d.whole.max.y, at.x - d.at)
            } else {
                (at.x >= d.whole.min.x && at.x < d.whole.max.x, at.y - d.at)
            };
            along && off.abs() <= 2.5
        })
    }

    /// Moves a line to the pointer. Each side keeps the smallest size its panels need.
    pub fn drag_divider(&mut self, d: &Divider, at: Pos2) {
        let mut node = &mut self.root;
        for second in &d.path {
            let Node::Split { a, b, .. } = node else {
                return;
            };
            node = if *second { b } else { a };
        }
        let Node::Split { hold, a, b, .. } = node else {
            return;
        };
        let (start, whole, to) = if d.row {
            (d.whole.min.x, d.whole.width(), at.x)
        } else {
            (d.whole.min.y, d.whole.height(), at.y)
        };
        let need = |n: &Node| smallest(n, d.row);
        let low = need(a).min(whole / 2.0);
        let high = (whole - need(b)).max(whole / 2.0);
        let first = (to - start).clamp(low, high).round();
        *hold = match hold {
            Hold::First(_) => Hold::First(first),
            Hold::Second(_) => Hold::Second(whole - first),
            Hold::Share(_) => Hold::Share(first / whole.max(1.0)),
        };
    }

    /// Where a tab let go at `at` would go: beside the group under it when near an edge, in it
    /// otherwise. With the box to light up while it is held there.
    pub fn drop_at(&self, w: f32, h: f32, id: &str, at: Pos2) -> Option<(Placement, Rect)> {
        let g = self
            .groups(w, h)
            .into_iter()
            .find(|g| g.rect.contains(at))?;
        let reference = g.ids.iter().find(|i| i.as_str() != id)?.clone();
        let b = g.rect;
        let (fx, fy) = (
            (at.x - b.min.x) / b.width().max(1.0),
            (at.y - b.min.y) / b.height().max(1.0),
        );
        // On the strip of tabs it always joins them.
        let strip = at.y < b.min.y + 24.0;
        let (direction, lit) = if strip {
            ("within", b)
        } else if fx < 0.22 {
            ("left", r(b.min.x, b.min.y, b.center().x, b.max.y))
        } else if fx > 0.78 {
            ("right", r(b.center().x, b.min.y, b.max.x, b.max.y))
        } else if fy < 0.22 {
            ("above", r(b.min.x, b.min.y, b.max.x, b.center().y))
        } else if fy > 0.78 {
            ("below", r(b.min.x, b.center().y, b.max.x, b.max.y))
        } else {
            ("within", b)
        };
        let place = Placement::Beside {
            reference,
            direction: direction.into(),
        };
        // Half of the group is a guess: it lights up as wide or as high as it will be.
        let mut then = self.clone();
        then.add(id, &place, None, None, true);
        let size = then.rect(w, h, id).size();
        let (wide, high) = (size.x.min(b.width()), size.y.min(b.height()));
        let lit = match direction {
            "left" => r(b.min.x, b.min.y, b.min.x + wide, b.max.y),
            "right" => r(b.max.x - wide, b.min.y, b.max.x, b.max.y),
            "above" => r(b.min.x, b.min.y, b.max.x, b.min.y + high),
            "below" => r(b.min.x, b.max.y - high, b.max.x, b.max.y),
            _ => lit,
        };
        Some((place, lit))
    }

    /// The groups the panel `id` can be dropped on: all but one where it is alone.
    pub fn drop_groups(&self, w: f32, h: f32, id: &str) -> Vec<Rect> {
        let groups = self.groups(w, h).into_iter();
        let open = groups.filter(|g| g.ids.iter().any(|i| i != id));
        open.map(|g| g.rect).collect()
    }

    /// The Editor and the Mixer are one place, which stays.
    pub fn can_move(id: &str) -> bool {
        !matches!(id, "editor" | "mixer")
    }
}

fn smallest(n: &Node, row: bool) -> f32 {
    match n {
        Node::Tabs { ids, .. } => {
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            let (w, h) = docking::group_min(&ids);
            (if row { w } else { h }) as f32 + 4.0
        }
        Node::Split { row: r2, a, b, .. } => {
            let (a, b) = (smallest(a, row), smallest(b, row));
            if *r2 == row {
                a + b
            } else {
                a.max(b)
            }
        }
    }
}

/// `new` put on the `side` of `old`.
fn split(side: &str, new: Node, old: Node, width: Option<f64>, height: Option<f64>) -> Node {
    let row = side == "left" || side == "right";
    let first = side == "left" || side == "above";
    let size = if row { width } else { height };
    let hold = match size {
        Some(px) if first => Hold::First(px as f32),
        Some(px) => Hold::Second(px as f32),
        // The row under the timeline is wide: Levels shares it.
        None if row
            && matches!(&old, Node::Tabs { ids, .. } if ids.iter().any(|i| i == "levels")) =>
        {
            Hold::Share(0.5)
        }
        // A side panel turned on by itself takes a side panel's width.
        None if row && first => Hold::First(270.0),
        None if row => Hold::Second(270.0),
        None => Hold::Share(0.5),
    };
    let (a, b) = if first { (new, old) } else { (old, new) };
    Node::Split {
        row,
        hold,
        a: Box::new(a),
        b: Box::new(b),
    }
}

thread_local! {
    /// The arrangement on this window's thread, read by `shell::layout`.
    static NOW: RefCell<Dock> = RefCell::new(Dock::default());
}

/// Makes `dock` the arrangement `shell::layout` answers for.
pub fn set_now(dock: &Dock) {
    NOW.with(|n| {
        if *n.borrow() != *dock {
            *n.borrow_mut() = dock.clone();
        }
    });
}

pub fn now<T>(f: impl FnOnce(&Dock) -> T) -> T {
    NOW.with(|n| f(&n.borrow()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_where_the_web_page_puts_it() {
        for (w, h) in [(1600.0, 900.0), (1366.0, 768.0), (1280.0, 720.0)] {
            let d = Dock::default();
            let bottom = h - 24.0;
            // Both side columns are halved, the right one over the Levels row.
            let half = 54.0 + ((h - 76.0f32) / 2.0).round();
            let up = 54.0 + ((h - 76.0f32 - 128.0) / 2.0).round();
            for (id, want) in [
                ("files", r(2.0, 56.0, 268.0, half - 2.0)),
                ("voice-chain", r(2.0, half + 2.0, 268.0, bottom)),
                ("editor", r(272.0, 56.0, w - 272.0, bottom - 128.0)),
                ("levels", r(272.0, bottom - 124.0, w - 272.0, bottom)),
                ("audio-fx", r(w - 268.0, 56.0, w - 2.0, up - 2.0)),
                ("libraries", r(w - 268.0, up + 2.0, w - 2.0, bottom - 128.0)),
                ("time-info", r(w - 268.0, bottom - 124.0, w - 2.0, bottom)),
                ("mixer", HIDDEN),
                ("markers", HIDDEN),
            ] {
                assert_eq!(d.rect(w, h, id), want, "{id} at {w}x{h}");
            }
        }
    }

    #[test]
    fn every_workspace_builds_with_all_its_panels_and_no_overlap() {
        for p in &docking::registry().presets {
            let d = Dock::workspace(&p.id).unwrap();
            let want: HashSet<_> = p.steps.iter().map(|s| s.id.clone()).collect();
            assert_eq!(d.open(), want, "{}", p.id);
            let g = d.groups(1600.0, 900.0);
            for (i, a) in g.iter().enumerate() {
                assert!(a.rect.width() > 30.0 && a.rect.height() > 30.0, "{}", p.id);
                for b in &g[i + 1..] {
                    let both = a.rect.intersect(b.rect);
                    assert!(both.width() <= 0.0 || both.height() <= 0.0, "{}", p.id);
                }
            }
        }
    }

    #[test]
    fn panels_open_at_home_close_and_leave_their_room() {
        let mut d = Dock::default();
        d.show("markers");
        assert!(d.is_front("markers") && !d.is_front("voice-chain"));
        assert_eq!(
            d.rect(1600.0, 900.0, "markers"),
            r(2.0, 468.0, 268.0, 876.0)
        );
        d.close("markers");
        assert!(
            d.is_front("quickpass") || d.is_front("voice-chain") || d.is_front("batch-convert")
        );
        d.close("libraries");
        assert_eq!(d.rect(1600.0, 900.0, "audio-fx").max.y, 748.0);
        d.close("editor");
        assert!(d.is_open("editor"));
    }

    #[test]
    fn a_line_moves_within_the_smallest_sizes() {
        let mut d = Dock::default();
        let line = d
            .divider_at(1600.0, 900.0, Pos2::new(270.0, 300.0))
            .unwrap();
        d.drag_divider(&line, Pos2::new(400.0, 300.0));
        assert_eq!(d.rect(1600.0, 900.0, "files").max.x, 398.0);
        d.drag_divider(&line, Pos2::new(1.0, 300.0));
        assert_eq!(d.rect(1600.0, 900.0, "files").max.x, 50.0);
    }

    #[test]
    fn a_tab_can_be_dropped_beside_or_into_a_group() {
        let mut d = Dock::default();
        let editor = d.rect(1600.0, 900.0, "editor");
        let (place, _) = d
            .drop_at(
                1600.0,
                900.0,
                "quickpass",
                Pos2::new(editor.max.x - 5.0, 300.0),
            )
            .unwrap();
        d.add("quickpass", &place, None, None, true);
        let q = d.rect(1600.0, 900.0, "quickpass");
        assert!(q.min.x > d.rect(1600.0, 900.0, "editor").max.x);
        let back = serde_json::to_string(&d).unwrap();
        assert_eq!(serde_json::from_str::<Dock>(&back).unwrap(), d);
    }
}
