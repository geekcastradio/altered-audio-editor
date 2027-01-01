// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The tabs over each group of panels, moving panels by them, and the Window menu's panels and
//! workspaces.

use crate::dock::Dock;
use crate::shell::{r, tab_strip_rects, Scene, View, P};
use crate::theme::*;
use egui::{pos2, Color32, Pos2, Rect};

pub(crate) fn title(id: &str) -> &'static str {
    crate::docking::panel_def(id).map_or("", |p| p.title.as_str())
}

/// The panel a Window menu row names.
pub fn panel_named(label: &str) -> Option<&'static str> {
    crate::docking::registry()
        .panels
        .iter()
        .find(|p| p.title == label)
        .map(|p| p.id.as_str())
}

pub(crate) fn draw(p: &P, w: f32, h: f32, view: &View) {
    let mut all = Vec::new();
    let mut lists = Vec::new();
    for g in view.dock.groups(w, h) {
        let center = g.ids.iter().any(|i| i == "editor" || i == "mixer");
        // The Editor's own drawing titles its tab with the session or file, and knows its focus.
        let names: Vec<String> = g
            .ids
            .iter()
            .map(|i| match i.as_str() {
                "editor" => editor_title(view),
                i => title(i).to_string(),
            })
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let at = if center
            && g.ids.iter().any(|i| i == "mixer")
            && view.scene == Scene::Mixer
            && editor_front(&g)
        {
            g.ids.iter().position(|i| i == "mixer").unwrap_or(0)
        } else {
            g.front
        };
        // Tabs that do not fit run off the end, moved along so that the one in front shows whole;
        // the arrow and their number at the right open the list of the hidden ones.
        let wide = |i: usize| p.width(names[i], FONT_SIZE) + if i == at { 26.0 } else { 10.0 };
        let upto = |n: usize| (0..n).map(wide).sum::<f32>();
        let over = upto(names.len()) + 5.0 > g.rect.width();
        let room = g.rect.width() - if over { 28.0 } else { 0.0 };
        let along = match over {
            true => (upto(at + 1) - room).clamp(0.0, upto(at)),
            false => 0.0,
        };
        let shown = r(
            g.rect.min.x,
            g.rect.min.y,
            g.rect.min.x + room,
            g.rect.max.y,
        );
        p.rect(
            r(shown.min.x, g.rect.min.y, g.rect.max.x, g.rect.min.y + 24.0),
            SURFACE_0,
        );
        let clipped = p.p.with_clip_rect(p.p.clip_rect().intersect(shown));
        let lit = g.ids.contains(&view.lit_group);
        let moved = r(
            g.rect.min.x - along,
            g.rect.min.y,
            g.rect.max.x,
            g.rect.max.y,
        );
        let (_, boxes) = tab_strip_rects(&P { p: &clipped }, moved, &names, at, lit);
        let mut more = Vec::new();
        for (id, b) in g.ids.iter().zip(boxes) {
            let seen = b.intersect(shown);
            // One that shows in part can be pressed, and is in the list too.
            if seen.width() >= 12.0 {
                all.push((id.clone(), seen));
            }
            if seen.width() < b.width() - 1.0 {
                more.push(id.clone());
            }
        }
        if !more.is_empty() {
            let clipped = p.p.with_clip_rect(p.p.clip_rect().intersect(g.rect));
            let strip = P { p: &clipped };
            let b = r(
                g.rect.max.x - 26.0,
                g.rect.min.y,
                g.rect.max.x,
                g.rect.min.y + 24.0,
            );
            strip.chevron(b.min.x + 7.0, b.center().y, TEXT_DIM);
            strip.text(
                b.min.x + 15.0,
                b.center().y,
                &more.len().to_string(),
                FONT_SIZE,
                TEXT_DIM,
            );
            lists.push((b, more));
        }
    }
    *view.tabs.borrow_mut() = all;
    if let Some(n) = view.tab_list {
        if let Some((from, ids)) = lists.get(n) {
            let b = list_box(*from, ids.len());
            p.rect(b, SURFACE_2);
            p.outline(b, BORDER_STRONG);
            for (i, id) in ids.iter().enumerate() {
                p.text(
                    b.min.x + 10.0,
                    b.min.y + 14.0 + i as f32 * 22.0,
                    title(id),
                    FONT_SIZE,
                    TEXT,
                );
            }
        }
    }
    *view.tab_lists.borrow_mut() = lists;
    if let Some((id, _, at, true)) = &view.tab_drag {
        moving(p, w, h, view, id, *at);
    }
}

/// A tab being moved: the rest goes darker, every group that can take it has a line around it, the
/// place it would go lights up at its real size, and words by the pointer say which place that is.
fn moving(p: &P, w: f32, h: f32, view: &View, id: &str, at: Pos2) {
    let mut says = "This panel stays here";
    if Dock::can_move(id) {
        p.rect(
            crate::dock::area(w, h),
            Color32::from_rgba_unmultiplied(0, 0, 0, 80),
        );
        for g in view.dock.drop_groups(w, h, id) {
            p.outline(g, ACCENT.gamma_multiply(0.6));
        }
        says = "Cannot go here";
        if let Some((place, lit)) = view.dock.drop_at(w, h, id, at) {
            p.rect(lit, Color32::from_rgba_unmultiplied(63, 169, 245, 90));
            p.outline(lit, ACCENT);
            p.outline(lit.shrink(1.0), ACCENT);
            says = match &place {
                crate::docking::Placement::Beside { direction, .. } => match direction.as_str() {
                    "left" => "To the left of this panel",
                    "right" => "To the right of this panel",
                    "above" => "Above this panel",
                    "below" => "Below this panel",
                    _ => "As a tab in this group",
                },
                crate::docking::Placement::Edge { .. } => "",
            };
        }
        if let Some((_, b)) = view.tabs.borrow().iter().find(|t| t.0 == id) {
            p.outline(*b, ACCENT);
        }
    }
    // The name and the place beside the pointer, kept in the window.
    let name = title(id);
    let long = p.width(name, FONT_SIZE).max(p.width(says, FONT_SIZE_SMALL)) + 20.0;
    let x = (at.x + 14.0).min(w - long - 4.0).max(4.0);
    let y = (at.y + 14.0).min(h - 46.0);
    let b = r(x, y, x + long, y + 42.0);
    p.rect(b, SURFACE_2);
    p.outline(b, ACCENT);
    p.text(x + 10.0, y + 13.0, name, FONT_SIZE, TEXT);
    p.text(x + 10.0, y + 30.0, says, FONT_SIZE_SMALL, TEXT_DIM);
}

/// The Editor or the Mixer is in front of this group, not a panel docked beside them.
fn editor_front(g: &crate::dock::Group) -> bool {
    let front = g.ids.get(g.front).map(String::as_str);
    matches!(front, Some("editor" | "mixer"))
}

/// The list a group's arrow opens, under it.
fn list_box(from: Rect, rows: usize) -> Rect {
    r(
        from.max.x - 160.0,
        from.max.y,
        from.max.x,
        from.max.y + 6.0 + rows as f32 * 22.0,
    )
}

fn editor_title(view: &View) -> String {
    match view.scene {
        Scene::Waveform => format!("Editor - {}", view.wave.name),
        _ => {
            let name = match view.name.is_empty() {
                true => "Untitled Session",
                false => &view.name,
            };
            let star = if view.session_dirty() { " *" } else { "" };
            let read = view.read_percent().unwrap_or_default();
            format!("Editor - {name}{star}{read}")
        }
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    fn read_percent(&self) -> Option<String> {
        None
    }
}

impl View {
    /// Tells `layout` where the panels are now, and that the arrangement is to be saved.
    pub(crate) fn dock_now(&mut self) {
        crate::dock::set_now(&self.dock);
        self.dock_changed = true;
    }

    /// The group under a press is the one whose tab is lit.
    pub(crate) fn light_group(&mut self, w: f32, h: f32, at: Pos2) {
        if self.dialog.is_some() || self.context.is_some() || self.open.is_some() {
            return;
        }
        let groups = self.dock.groups(w, h);
        if let Some(id) = groups
            .iter()
            .find(|g| g.rect.contains(at))
            .and_then(|g| g.ids.first())
        {
            self.lit_group.clone_from(id);
        }
    }

    /// Brings a panel to the front, opening it first if needed.
    pub fn show_panel(&mut self, id: &str) {
        self.dock.show(id);
        self.lit_group = id.to_string();
        self.dock_now();
    }

    /// The Window menu's panel rows: an open panel closes, a closed one opens at its home.
    pub fn toggle_panel(&mut self, id: &str) {
        if self.dock.is_open(id) {
            self.dock.close(id);
        } else {
            self.dock.show(id);
            self.lit_group = id.to_string();
        }
        self.dock_now();
    }

    /// A press on a group's arrow, or in the list it opened. True when it was one.
    pub(crate) fn tab_list_pressed(&mut self, at: Pos2) -> bool {
        let lists = self.tab_lists.borrow().clone();
        if let Some(n) = self.tab_list.take() {
            if let Some((from, ids)) = lists.get(n) {
                let b = list_box(*from, ids.len());
                if b.contains(at) {
                    let i = ((at.y - b.min.y - 3.0) / 22.0).max(0.0) as usize;
                    if let Some(id) = ids.get(i) {
                        let id = id.clone();
                        self.go_to_tab(&id);
                    }
                }
            }
            return true;
        }
        self.tab_list = lists.iter().position(|(b, _)| b.contains(at));
        self.tab_list.is_some()
    }

    pub(crate) fn tab_pressed(&mut self, id: &str, at: Pos2) {
        self.tab_drag = Some((id.to_string(), at, at, false));
        self.go_to_tab(id);
    }

    /// Shows the panel a tab stands for.
    fn go_to_tab(&mut self, id: &str) {
        match id {
            "mixer" if self.scene == Scene::Mixer => self.set_scene(Scene::Mixer),
            // With no session the Mixer has nothing to show, so its tab stays behind.
            "mixer" if !self.has_session() => {}
            "mixer" => {
                self.behind_mixer = self.scene;
                self.set_scene(Scene::Mixer);
            }
            "editor" => self.leave_mixer(),
            _ => self.show_panel(id),
        }
    }

    /// Back to the editor the Mixer was opened from.
    fn leave_mixer(&mut self) {
        let to = match self.scene {
            Scene::Mixer if self.behind_mixer == Scene::Waveform && !self.files.is_empty() => {
                Scene::Waveform
            }
            Scene::Mixer => Scene::Multitrack,
            scene => scene,
        };
        self.set_scene(to);
    }

    /// Brings the editors to the front of whatever is docked beside them.
    pub(crate) fn front_editor(&mut self) {
        let groups = self.dock.groups(self.size.0, self.size.1);
        let has = |g: &&crate::dock::Group| g.ids.iter().any(|i| i == "editor");
        if groups.iter().find(has).is_some_and(|g| !editor_front(g)) {
            self.show_panel("editor");
        }
    }

    pub(crate) fn tab_released(&mut self) {
        let Some((id, _, at, true)) = self.tab_drag.take() else {
            return;
        };
        let (w, h) = self.size;
        if !Dock::can_move(&id) {
            return;
        }
        if let Some((place, _)) = self.dock.drop_at(w, h, &id, at) {
            self.dock.add(&id, &place, None, None, true);
            self.dock_now();
        }
    }

    /// Goes to a workspace, keeping the one left as it is.
    pub fn go_to_workspace(&mut self, id: &str) {
        // The Music workspace is the music tools' home: going there turns them on, and leaving it
        // turns them off again.
        if (id == "music") != (self.dock.workspace == "music") {
            self.set_music(id == "music");
        }
        self.docks
            .insert(self.dock.workspace.clone(), self.dock.clone());
        let next = self.docks.get(id).cloned();
        #[cfg(all(feature = "media", not(test)))]
        let next = next.or_else(|| self.workspace_start(id));
        #[cfg(not(all(feature = "media", not(test))))]
        let next = next.or_else(|| Dock::workspace(id));
        if let Some(d) = next {
            self.dock = d;
            // A workspace with the Mixer in front shows it when there is a session.
            let mixer = self.dock.is_front("mixer");
            self.dock.show("editor");
            if mixer && self.scene == Scene::Multitrack {
                self.set_scene(Scene::Mixer);
            } else if !mixer && self.scene == Scene::Mixer {
                self.set_scene(Scene::Multitrack);
            }
            self.dock_now();
        }
    }

    pub(crate) fn panel_command(&mut self, path: &str) -> bool {
        if let Some(name) = path.strip_prefix("Window > Workspace > ") {
            if name == "Reset Workspace" {
                let id = self.dock.workspace.clone();
                self.reset_workspace(&id);
                return true;
            }
            let Some(p) = crate::docking::registry()
                .presets
                .iter()
                .find(|p| p.name == name)
            else {
                return false;
            };
            self.go_to_workspace(&p.id);
            return true;
        }
        match path {
            "Window > Reset to Default Layout" => {
                self.reset_workspace("default");
                return true;
            }
            "Window > Mixer" => {
                let front = self.dock.is_front("editor") || self.dock.is_front("mixer");
                if self.scene == Scene::Mixer && front {
                    self.leave_mixer();
                } else {
                    self.go_to_tab("mixer");
                }
                return true;
            }
            "Window > Editor" => {
                self.leave_mixer();
                return true;
            }
            "Effects > Voice Chain" => self.show_panel("voice-chain"),
            "Effects > Audio FX" => self.show_panel("audio-fx"),
            "Effects > Sound Types" => self.show_panel("sound-types"),
            "Effects > QuickPass (find and fix silence, noise, clicks)" => {
                self.show_panel("quickpass");
            }
            _ => {
                let Some(id) = path.strip_prefix("Window > ").and_then(panel_named) else {
                    return false;
                };
                self.toggle_panel(id);
            }
        }
        true
    }

    fn reset_workspace(&mut self, id: &str) {
        #[cfg(all(feature = "media", not(test)))]
        let start = self.workspace_start(id);
        #[cfg(not(all(feature = "media", not(test))))]
        let start = Dock::workspace(id);
        if let Some(d) = start {
            self.docks.remove(id);
            self.dock = d;
            self.dock.show("editor");
            self.dock_now();
        }
    }

    /// The pointer the window shows over `at`: a resize arrow over a line between panels.
    pub fn pointer_shape(&self, w: f32, h: f32, at: Pos2) -> Option<egui::CursorIcon> {
        if self.dialog.is_some() || self.open.is_some() || self.context.is_some() {
            return None;
        }
        // An effect's window lies over the lanes and the panels.
        #[cfg(all(feature = "media", not(test)))]
        if self.fx.is_some() || self.modal.is_some() {
            if let Some(c) = self.over_pointer(w, h, at) {
                return c;
            }
        }
        #[cfg(all(feature = "media", not(test)))]
        if let Some(c) = self.spectrum_cursor(w, h, at) {
            return Some(c);
        }
        if self.dragging_files() || self.tab_drag.as_ref().is_some_and(|t| t.3) {
            return Some(egui::CursorIcon::Grabbing);
        }
        // An open hand over a tab that can be moved.
        let tabs = self.tabs.borrow();
        if tabs
            .iter()
            .any(|(id, b)| b.contains(at) && Dock::can_move(id))
        {
            return Some(egui::CursorIcon::Grab);
        }
        drop(tabs);
        if self.over_file_edge(w, h, at) {
            return Some(egui::CursorIcon::ResizeHorizontal);
        }
        let Some(d) = self.dock.divider_at(w, h, at) else {
            return self
                .lane_cursor(w, h, at)
                .or_else(|| self.plain_pointer(w, h, at));
        };
        Some(if d.row {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::ResizeVertical
        })
    }

    /// Arrangements as they are saved, and read back.
    pub fn saved_docks(&self) -> serde_json::Value {
        let mut all = self.docks.clone();
        all.insert(self.dock.workspace.clone(), self.dock.clone());
        serde_json::json!({ "now": self.dock.workspace, "docks": all })
    }

    pub fn restore_docks(&mut self, v: &serde_json::Value) {
        let Ok(docks) =
            serde_json::from_value::<std::collections::BTreeMap<String, Dock>>(v["docks"].clone())
        else {
            return;
        };
        // One that lost its Editor could not be worked in, so it is not taken.
        self.docks = docks
            .into_iter()
            .filter(|(_, d)| d.is_open("editor"))
            .map(|(id, d)| match d.is_old_start() {
                true => (id.clone(), Dock::workspace(&id).unwrap_or(d)),
                false => (id, d),
            })
            .collect();
        if let Some(d) = v["now"].as_str().and_then(|n| self.docks.get(n)) {
            self.dock = d.clone();
            self.dock.show("editor");
            crate::dock::set_now(&self.dock);
        }
    }
}

/// The middle of a panel's tab, for tests and pictures.
pub fn tab_point(view: &View, id: &str) -> Option<Pos2> {
    let tabs = view.tabs.borrow();
    let (_, b) = tabs.iter().find(|(i, _)| i == id)?;
    Some(pos2(b.min.x + 8.0, b.center().y))
}
