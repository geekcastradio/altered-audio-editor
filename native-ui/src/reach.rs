// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Everything on screen a person can press, with its name: what Tab steps through, what Enter and
//! Space press, and what a screen reader reads. A browser gives a web page this by itself; here the
//! window is one drawing, so the list is made from the same descriptions the drawing is.

use egui::{pos2, Pos2, Rect};

use crate::shell::{layout, Scene, View, TOOL_CENTRES};

/// The list last made, and when.
pub(crate) type Kept = std::cell::RefCell<Option<(std::time::Instant, std::rc::Rc<Vec<Reach>>)>>;

/// What kind of thing it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Button,
    /// A tick box, and whether it is ticked.
    Check(bool),
    /// One of a few answers.
    Radio(bool),
    /// Something to type in.
    Field,
    /// One of a list to pick from.
    Pick,
    Slide(f32),
    /// A panel's tab.
    Tab(bool),
    /// A row of a menu or list.
    Row,
    /// Words only.
    Words,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    pub name: String,
    /// What it holds: the text of a field, the choice of a list.
    pub value: String,
    pub rect: Rect,
    pub role: Role,
    /// It can be pressed now.
    pub on: bool,
    /// All of it shows; the rest is scrolled away.
    pub seen: bool,
    /// What a press on it asks for, where that is known.
    pub act: String,
}

impl Reach {
    pub fn new(name: impl Into<String>, rect: Rect, role: Role) -> Self {
        Self {
            name: name.into(),
            value: String::new(),
            rect,
            role,
            on: true,
            seen: true,
            act: String::new(),
        }
    }

    /// Whether Tab stops at it.
    fn stop(&self) -> bool {
        self.on && self.role != Role::Words
    }
}

/// The text a thing without words of its own goes by: on its line to the left, else just above it.
/// A tick box has it on the right.
pub(crate) fn beside(b: Rect, words: &[(String, Rect)], right: bool) -> String {
    let line = |t: &&(String, Rect)| (t.1.center().y - b.center().y).abs() < 10.0;
    let found = if right {
        let after = |t: &&(String, Rect)| t.1.min.x >= b.max.x - 2.0 && t.1.min.x < b.max.x + 24.0;
        words.iter().filter(line).find(after)
    } else {
        let before = |t: &&(String, Rect)| t.1.min.x < b.min.x && t.1.max.x <= b.min.x + 60.0;
        let same = words.iter().filter(line).filter(before);
        let above = |t: &&(String, Rect)| {
            let gap = b.min.y - t.1.max.y;
            (-4.0..22.0).contains(&gap) && t.1.min.x < b.max.x && t.1.max.x > b.min.x
        };
        let after = |t: &&(String, Rect)| (0.0..16.0).contains(&(t.1.min.x - b.max.x));
        same.max_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x))
            .or_else(|| words.iter().filter(line).find(after))
            .or_else(|| words.iter().rev().find(above))
    };
    found.map_or_else(String::new, |t| t.0.trim_end_matches(':').to_string())
}

/// Leaves out the words on a button or in a list's box: they are its name.
pub(crate) fn tidy(all: Vec<Reach>) -> Vec<Reach> {
    let held: Vec<Rect> = all
        .iter()
        .filter(|r| r.role != Role::Words)
        .map(|r| r.rect.expand(1.0))
        .collect();
    let own = |r: &Reach| r.role == Role::Words && held.iter().any(|b| b.contains_rect(r.rect));
    all.into_iter().filter(|r| !own(r)).collect()
}

/// The name in a hint: what is before what it is for, and before its shortcut.
fn short(hint: &str) -> String {
    let line = hint.lines().next().unwrap_or(hint);
    let end = [": ", ". ", " ("].iter().filter_map(|c| line.find(c)).min();
    line[..end.unwrap_or(line.len())].to_string()
}

/// The name of what has neither words nor a picture's name beside it.
pub(crate) fn plain(act: &str, value: &str) -> String {
    let n = |from: &str| act.strip_prefix(from).and_then(|n| n.parse::<usize>().ok());
    match act {
        "words:query" | "number:query" => "Search".into(),
        "number:path" => "Folder".into(),
        "list:filter" => "Show".into(),
        "list:theme" => "Theme".into(),
        "list:size" => "Interface size".into(),
        _ => match n("pad:") {
            Some(n) => format!("Pad {}", n + 1),
            // Nothing to pick from yet: what it says is all there is.
            None => value.into(),
        },
    }
}

impl View {
    /// What can be reached now, in the order Tab takes: only the dialog's while one is open, as
    /// nothing under it can be pressed.
    pub fn reachable(&self, w: f32, h: f32) -> Vec<Reach> {
        let mut out = Vec::new();
        if let Some((_, from, rows)) = &self.small.list {
            let b = crate::small_panels::list_box(*from, rows.len(), h);
            let first = self.small.list_first(*from, rows.len(), h);
            let high = crate::small_panels::ROW;
            for (n, (label, act)) in rows.iter().enumerate() {
                let top = b.min.y + 2.0 + (n as f32 - first as f32) * high;
                let rect = Rect::from_min_max(pos2(b.min.x, top), pos2(b.max.x, top + high));
                let mut one = Reach::new(label.clone(), rect, Role::Row);
                one.on = !act.is_empty();
                one.seen = b.contains(rect.center());
                one.act = act.clone();
                out.push(one);
            }
            return out;
        }
        if let Some(o) = &self.open {
            let menus = self.live_menus();
            if let Some(m) = menus.get(o.menu) {
                for (_, d) in m.opened(o) {
                    for row in &d.rows {
                        if matches!(row.kind, crate::menus::Kind::Sep) {
                            continue;
                        }
                        let from = pos2(d.x + row.x, d.y + row.y);
                        let b = Rect::from_min_size(from, egui::vec2(row.w, row.h));
                        let mut one = Reach::new(row.label.clone(), b, Role::Row);
                        one.value.clone_from(&row.shortcut);
                        one.on = !row.disabled;
                        out.push(one);
                    }
                }
            }
            return out;
        }
        if let Some(c) = &self.context {
            for (b, rows) in c.shown(w, h) {
                for (rect, item) in b.rows.iter().zip(rows) {
                    if !item.is_sep() {
                        let mut one = Reach::new(item.label.clone(), *rect, Role::Row);
                        one.on = !item.off;
                        out.push(one);
                    }
                }
            }
            return out;
        }
        #[cfg(all(feature = "media", not(test)))]
        if let Some(p) = self.modal_placed(w, h) {
            out.extend(p.body.reach(p.inside, &|_| None));
            out.extend(p.feet.reach(p.outer, &|_| None));
            out.push(Reach::new("Close", p.close, Role::Button));
            return out;
        }
        if let Some((_, b, options, _)) = &self.select_open {
            let list = crate::dialogs::list_rect(*b, options.len(), h);
            for (n, o) in options.iter().enumerate() {
                let top = list.min.y + 2.0 + n as f32 * crate::dialogs::OPTION_H;
                let from = pos2(list.min.x, top);
                let size = egui::vec2(list.width(), crate::dialogs::OPTION_H);
                out.push(Reach::new(
                    o.clone(),
                    Rect::from_min_size(from, size),
                    Role::Row,
                ));
            }
            return out;
        }
        if self.dialog.is_some() {
            if let Some((d, pane)) = self.dialog_shown(w, h) {
                let key = self.dialog.as_deref().unwrap_or_default();
                let live = crate::dialogs::live(key, &d, &self.dialog_texts);
                out = crate::dialogs::reach(
                    &live,
                    pane.as_ref(),
                    &self.dialog_fields,
                    &self.dialog_texts,
                );
            }
            #[cfg(all(feature = "media", not(test)))]
            if let Some((f, at)) = self.live_page(w, h) {
                // Before the buttons at the foot of the dialog.
                let n = out.iter().position(|r| r.rect.min.y > at.max.y);
                let n = n.unwrap_or(out.len());
                out.splice(n..n, f.reach(at, &|_| None));
            }
            return out;
        }
        crate::hints::bare(|| self.reach_window(w, h, &mut out));
        out
    }

    /// The window with nothing open over it.
    fn reach_window(&self, w: f32, h: f32, out: &mut Vec<Reach>) {
        for m in self.live_menus().iter() {
            let b = Rect::from_min_size(pos2(m.bar.x, 0.0), egui::vec2(m.bar.width, 22.0));
            out.push(Reach::new(format!("{} menu", m.label), b, Role::Button));
        }
        let mut one = Reach::new("Workspace", crate::shell::workspace_box(w), Role::Pick);
        one.value = self.dock.workspace.trim_start_matches("user:").to_string();
        out.push(one);
        let mut named = |at: Pos2, wide: f32, high: f32, role: Role| {
            if let Some(words) = self.hint_at(w, h, at).filter(|w| !w.is_empty()) {
                let b = Rect::from_center_size(at, egui::vec2(wide, high));
                out.push(Reach::new(short(&words), b, role));
            }
        };
        let wave = self.scene == Scene::Waveform;
        named(pos2(54.0, 39.0), 91.0, 22.0, Role::Radio(wave));
        named(pos2(146.0, 39.0), 90.0, 22.0, Role::Radio(!wave));
        for (i, x) in TOOL_CENTRES.iter().enumerate() {
            if crate::shell::tool_enabled(self.scene, i) {
                let on = i > 1 && self.tool == i;
                named(pos2(*x, 39.0), 26.0, 24.0, Role::Radio(on));
            }
        }
        let l = layout(w, h);
        for g in self.dock.groups(w, h) {
            for (n, id) in g.ids.iter().enumerate() {
                let Some(at) = crate::panel_tabs::tab_point(self, id) else {
                    continue;
                };
                let b = Rect::from_center_size(at, egui::vec2(40.0, 20.0));
                let name = crate::panel_tabs::title(id);
                out.push(Reach::new(name, b, Role::Tab(n == g.front)));
            }
            let Some(id) = g.ids.get(g.front) else {
                continue;
            };
            if id == "files" {
                self.reach_files(w, h, g.rect, out);
            } else if id == "editor" || id == "mixer" {
                self.reach_editor(w, h, l.editor, out);
            } else if crate::small_panels::BUILT.contains(&id.as_str()) {
                let form = self.small_form(id, g.rect);
                let inside = g.rect.with_min_y(g.rect.min.y + 24.0);
                let of = |act: &str| crate::hints::part(id, act).map(short);
                out.extend(form.reach(inside, &of));
            }
        }
    }

    fn reach_files(&self, w: f32, h: f32, rect: Rect, out: &mut Vec<Reach>) {
        for n in 0..5 {
            let at = rect.min + egui::vec2(4.0 + 24.0 * n as f32 + 12.0, 38.0);
            if let Some(words) = self.hint_at(w, h, at) {
                let b = Rect::from_center_size(at, egui::vec2(24.0, 24.0));
                out.push(Reach::new(short(&words), b, Role::Button));
            }
        }
        for (n, i) in self.shown_files().into_iter().enumerate() {
            let top = rect.min.y + self.first_file() + n as f32 * 20.0;
            let from = pos2(rect.min.x, top);
            let b = Rect::from_min_size(from, egui::vec2(rect.width(), 20.0));
            let Some(f) = self.files.get(i) else { continue };
            let mut one = Reach::new(f.name.clone(), b, Role::Row);
            one.value = match (&f.error, self.selected_file == Some(i)) {
                (Some(e), _) => e.clone(),
                (None, true) => "selected".into(),
                _ => String::new(),
            };
            one.seen = b.min.y >= rect.min.y + 70.0 && b.max.y <= rect.max.y - 46.0;
            out.push(one);
        }
    }

    /// The transport, and the headers of the tracks that show.
    fn reach_editor(&self, w: f32, h: f32, e: Rect, out: &mut Vec<Reach>) {
        let add = |b: Rect, out: &mut Vec<Reach>| {
            if let Some(words) = self.hint_at(w, h, b.center()) {
                out.push(Reach::new(short(&words), b, Role::Button));
            }
        };
        if self.scene == Scene::Multitrack {
            self.reach_headers(e, out);
        }
        let wave = self.scene == Scene::Waveform;
        for (_, _, at) in crate::transport_bar::buttons(e, wave, self.recording) {
            add(Rect::from_center_size(at, egui::vec2(24.0, 24.0)), out);
        }
    }

    /// The headers say what is where only to a press, so their lines are felt along: the same answer
    /// in neighbouring places is one thing.
    fn reach_headers(&self, e: Rect, out: &mut Vec<Reach>) {
        use crate::multitrack::{hit, Hit};
        const STEP: f32 = 6.0;
        /// The middles of a header's lines of buttons.
        const LINES: [f32; 5] = [11.0, 34.0, 57.0, 78.0, 99.0];
        let (tracks, buses, tl) = (&self.tracks, &self.master.buses, self.timeline());
        let long = crate::rows::length(tracks, buses);
        let top = e.min.y + 96.0 + tl.head - crate::multitrack::scrolled(e, long, tl);
        let mut lines: Vec<f32> = Vec::new();
        for p in crate::rows::places(tracks, buses) {
            lines.extend(
                LINES
                    .iter()
                    .filter(|y| **y < p.high)
                    .map(|y| top + p.top + y),
            );
        }
        lines.push(top + long + 11.0);
        let shows = e.min.y + 96.0 + tl.head..e.max.y - crate::transport_bar::high(e.width());
        let mut found: Vec<(Hit, Rect)> = Vec::new();
        for y in lines.into_iter().filter(|y| shows.contains(y)) {
            let mut x = e.min.x + 4.0;
            while x < e.min.x + crate::multitrack::header_w() - 6.0 {
                let what = hit(e, tracks, buses, tl, pos2(x, y));
                let here = Rect::from_center_size(pos2(x, y), egui::vec2(STEP, 18.0));
                match found.iter_mut().rev().find(|f| f.0 == what) {
                    Some(f) => f.1 = f.1.union(here),
                    None => found.push((what, here)),
                }
                x += STEP;
            }
        }
        for (what, b) in found {
            let track = |i: usize| tracks.get(i).map(|t| t.name.clone()).unwrap_or_default();
            let bus = |i: usize| buses.get(i).map(|t| t.name.clone()).unwrap_or_default();
            let on = |is: bool| Role::Check(is);
            let (name, role) = match what {
                Hit::Header(i) => (format!("Track {}", track(i)), Role::Row),
                Hit::Bus(i) => (format!("Bus {}", bus(i)), Role::Row),
                Hit::Master => ("Master".to_string(), Role::Row),
                Hit::Button(i, k) => {
                    let t = tracks.get(i);
                    match k {
                        0 => (format!("Mute {}", track(i)), on(t.is_some_and(|t| t.muted))),
                        1 => (format!("Solo {}", track(i)), on(t.is_some_and(|t| t.solo))),
                        2 => (
                            format!("Record {}", track(i)),
                            on(t.is_some_and(|t| t.armed)),
                        ),
                        3 => (format!("Mono {}", track(i)), Role::Button),
                        4 => (format!("Monitor {}", track(i)), Role::Button),
                        5 => (format!("Sync Lock {}", track(i)), Role::Button),
                        6 => (format!("Invert Polarity {}", track(i)), Role::Button),
                        _ => continue,
                    }
                }
                Hit::BusButton(i, 0) => (format!("Mute {}", bus(i)), Role::Button),
                Hit::BusButton(i, 1) => (format!("Solo {}", bus(i)), Role::Button),
                Hit::Fold(_) => ("Fold track".to_string(), Role::Button),
                Hit::Lanes(_) => ("Automation lanes".to_string(), Role::Button),
                Hit::Pick(i, 0) => (format!("Input of {}", track(i)), Role::Pick),
                Hit::Pick(i, 1) => (format!("Output of {}", track(i)), Role::Pick),
                Hit::Pick(i, _) => (format!("Automation of {}", track(i)), Role::Pick),
                Hit::BusPick(i, 0) => (format!("Output of {}", bus(i)), Role::Pick),
                Hit::BusPick(i, _) => (format!("Automation of {}", bus(i)), Role::Pick),
                _ => continue,
            };
            let mut one = Reach::new(name, b, role);
            // A header is what its buttons leave of it: its name is at the top left.
            if role == Role::Row {
                one.rect = Rect::from_min_size(b.min, egui::vec2(b.width().min(120.0), 16.0));
            }
            out.push(one);
        }
    }

    /// The field being typed in, by what it asks for.
    pub(crate) fn typed_act(&self) -> Option<String> {
        if self.dialog.is_some() {
            if let Some(i) = self.text_focus {
                return Some(format!("text:{i}"));
            }
        }
        self.small.typing.as_ref().map(|t| t.1.clone())
    }

    /// The list as it was up to a sixth of a second ago, for what is asked at every picture.
    pub(crate) fn reachable_lately(&self, w: f32, h: f32) -> std::rc::Rc<Vec<Reach>> {
        const FRESH: std::time::Duration = std::time::Duration::from_millis(160);
        let mut kept = self.reach_kept.borrow_mut();
        let now = std::time::Instant::now();
        match &*kept {
            Some((at, all)) if now - *at < FRESH => all.clone(),
            _ => {
                let all = std::rc::Rc::new(self.reachable(w, h));
                *kept = Some((now, all.clone()));
                all
            }
        }
    }

    /// Where the ring is drawn.
    pub(crate) fn reach_ring(&self, w: f32, h: f32) -> Option<Rect> {
        let (name, n) = self.reach_at.as_ref()?;
        let all = self.reachable_lately(w, h);
        let mut same = all.iter().filter(|r| r.stop() && r.name == *name);
        same.nth(*n).map(|r| r.rect)
    }

    /// Something was pressed or stepped to: the list is made anew.
    fn reach_anew(&self) {
        *self.reach_kept.borrow_mut() = None;
    }

    /// Where the keyboard is: at the field being typed in, or where Tab brought it.
    pub fn reach_now(&self, w: f32, h: f32) -> Option<Reach> {
        if let Some(act) = self.typed_act() {
            let mut all = self.reachable(w, h).into_iter();
            return all.find(|r| r.role == Role::Field && r.act == act);
        }
        let (name, n) = self.reach_at.clone()?;
        let all = self.reachable(w, h).into_iter();
        all.filter(|r| r.stop() && r.name == name).nth(n)
    }

    /// Tab, or Shift+Tab.
    pub fn reach_step(&mut self, w: f32, h: f32, back: bool) {
        self.reach_anew();
        let typed = self.typed_act();
        let all: Vec<_> = self
            .reachable(w, h)
            .into_iter()
            .filter(Reach::stop)
            .collect();
        let now = match (&typed, self.reach_now(w, h)) {
            (Some(act), _) => all
                .iter()
                .position(|r| r.role == Role::Field && r.act == *act),
            (None, Some(r)) => all.iter().position(|a| *a == r),
            _ => None,
        };
        let n = all.len();
        if n == 0 {
            return;
        }
        let to = match (now, back) {
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
            (None, false) => 0,
            (None, true) => n - 1,
        };
        self.reach_go(w, h, &all, to);
    }

    fn reach_go(&mut self, w: f32, h: f32, all: &[Reach], to: usize) {
        if self.small.typing.is_some() {
            self.small_commit();
        }
        self.text_focus = None;
        let Some(one) = all.get(to) else { return };
        let same = all[..to].iter().filter(|r| r.name == one.name).count();
        self.reach_at = Some((one.name.clone(), same));
        // What is scrolled away comes into view first.
        let mut left = 60;
        while let Some(r) = self.reach_now(w, h).filter(|r| !r.seen) {
            let shown = self.reachable(w, h).into_iter().find(|a| {
                a.seen && a.stop() && (a.rect.center().x - r.rect.center().x).abs() < 300.0
            });
            let Some(at) = shown.map(|a| a.rect.center()) else {
                break;
            };
            let by = if r.rect.center().y < at.y { 1.0 } else { -1.0 };
            self.wheel(w, h, at, by);
            left -= 1;
            if left == 0 {
                break;
            }
        }
        // A field is typed in as soon as it is reached.
        if let Some(r) = self.reach_now(w, h) {
            if r.role == Role::Field && r.seen {
                self.click(w, h, r.rect.center());
                self.let_go_of_press();
            }
        }
    }

    /// Presses the thing the keyboard is at. False when it is at none.
    pub fn reach_press(&mut self, w: f32, h: f32) -> bool {
        let Some(r) = self.reach_now(w, h) else {
            return false;
        };
        let (at, over) = (self.reach_at.clone(), self.over_window());
        self.click(w, h, r.rect.center());
        self.let_go_of_press();
        // In another dialog the keyboard starts anew: Enter must not answer what was not read yet.
        self.reach_at = at.filter(|_| over == self.over_window());
        true
    }

    /// A key while something is reached. True when it was for that.
    pub fn reach_key(&mut self, press: &crate::keys::Press, w: f32, h: f32) -> bool {
        if press.ctrl || press.alt {
            return false;
        }
        let menu = self.open.is_some() || self.context.is_some();
        match press.key.as_str() {
            "Tab" if !menu => {
                // The settings of an effect have fields of their own to step through.
                let of = self.small.typing.as_ref().map(|t| t.0);
                if of.is_some_and(|id| id == "fx") {
                    return false;
                }
                self.reach_step(w, h, press.shift);
                true
            }
            "ArrowDown" | "ArrowUp" if self.small.list.is_some() || self.select_open.is_some() => {
                self.reach_step(w, h, press.key == "ArrowUp");
                true
            }
            "Enter" | "Space" if !menu && self.typed_act().is_none() => self.reach_press(w, h),
            "ArrowLeft" | "ArrowRight" if !menu && self.typed_act().is_none() => {
                let Some(r) = self.reach_now(w, h) else {
                    return false;
                };
                let Role::Slide(share) = r.role else {
                    return false;
                };
                let by = if press.key == "ArrowLeft" {
                    -0.05
                } else {
                    0.05
                };
                let x = r.rect.min.x + (share + by).clamp(0.0, 1.0) * r.rect.width();
                let at = self.reach_at.clone();
                self.click(w, h, pos2(x, r.rect.center().y));
                self.let_go_of_press();
                self.reach_at = at;
                true
            }
            _ => false,
        }
    }

    /// What is open over the window.
    fn over_window(&self) -> (Option<String>, String, bool) {
        #[cfg(all(feature = "media", not(test)))]
        let modal = self.modal.as_ref().map_or("", |m| m.title());
        #[cfg(not(all(feature = "media", not(test))))]
        let modal = "";
        let list = self.small.list.is_some() || self.select_open.is_some();
        (self.dialog.clone(), modal.to_string(), list)
    }

    /// The end of a press made with the keyboard.
    fn let_go_of_press(&mut self) {
        self.reach_anew();
        self.released();
    }
}
