// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The workspaces a user saves. A panel arrangement here is described differently from the web
//! view's, so these are kept on their own. Those saved in the web view are put beside them, and
//! read again when they were saved there again since.

use serde_json::Value;

use crate::dock::{Dock, Hold, Node};
use crate::menus::{Kind, Menu};
use crate::shell::View;

const KEY: &str = "native.workspaces";
/// What a saved workspace's id starts with, so none can stand in for a built-in one.
pub const USER: &str = "user:";
const PROMPT: &str = "prompt:save-workspace";
const SAVE_CHANGES: &str = "Save Changes to Workspace";
const SAVE_NEW: &str = "Save as New Workspace...";
const DELETE: &str = "Delete Workspace";

/// The saved workspaces of the web view that have been read, by name, with when each was saved. An
/// older version kept a list of names.
const READ: &str = "native.workspaces-read";

fn when_read(v: &Value) -> std::collections::BTreeMap<String, Option<u64>> {
    match v.as_array() {
        Some(names) => {
            let names = names.iter().filter_map(Value::as_str);
            names.map(|n| (n.to_string(), None)).collect()
        }
        None => serde_json::from_value(v.clone()).unwrap_or_default(),
    }
}

fn side(at: &Value) -> Option<f32> {
    let n = at["size"].as_f64()? as f32;
    (n >= 1.0).then_some(n)
}

/// A part of the web view's arrangement: panels in tabs, or parts beside or above each other. The
/// side with the editor takes the space that is left, the others keep their size.
fn node(part: &Value, row: bool, known: &dyn Fn(&str) -> bool) -> Option<Node> {
    if part["type"] == "leaf" {
        let data = &part["data"];
        let ids: Vec<String> = data["views"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .filter(|id| known(id))
            .map(Into::into)
            .collect();
        let front = ids.iter().position(|i| data["activeView"] == i.as_str());
        let front = front.unwrap_or(0);
        return (!ids.is_empty()).then_some(Node::Tabs { ids, front });
    }
    let mut parts: Vec<(f32, Node)> = part["data"]
        .as_array()?
        .iter()
        .filter_map(|p| Some((side(p)?, node(p, !row, known)?)))
        .collect();
    let split = |hold: Hold, a: Node, b: Node| Node::Split {
        row,
        hold,
        a: Box::new(a),
        b: Box::new(b),
    };
    let main = parts.iter().position(|p| p.1.has("editor"));
    let Some(main) = main else {
        // No editor in it: every part keeps its share.
        let (mut all, mut made) = parts.pop()?;
        while let Some((n, p)) = parts.pop() {
            all += n;
            made = split(Hold::Share(n / all), p, made);
        }
        return Some(made);
    };
    let after = parts.split_off(main + 1);
    let mut made = parts.pop()?.1;
    for (n, p) in after {
        made = split(Hold::Second(n), made, p);
    }
    while let Some((n, p)) = parts.pop() {
        made = split(Hold::First(n), p, made);
    }
    Some(made)
}

/// The name and arrangement in a workspace file of the web view, when a user saved it.
pub fn from_web(file: &Value) -> Option<(String, Dock)> {
    if file["built_in"] != false {
        return None;
    }
    let name = file["name"].as_str()?.trim();
    let layout = &file["layout"];
    let grid = match &layout["dockview"]["grid"] {
        Value::Null => &layout["grid"],
        g => g,
    };
    let all = &crate::docking::registry().panels;
    let known = |id: &str| all.iter().any(|p| p.id == id);
    let root = node(&grid["root"], grid["orientation"] == "HORIZONTAL", &known)?;
    (!name.is_empty() && root.has("editor")).then(|| {
        let workspace = format!("{USER}{name}");
        (name.to_string(), Dock { workspace, root })
    })
}

impl View {
    /// Reads the saved workspaces. Called at the start.
    pub fn read_workspaces(&mut self) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        self.workspaces = crate::session::preferences::load_preferences(&dir)
            .get(KEY)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
    }

    /// Takes over the workspaces saved in the web view, after the arrangements in use were read.
    pub fn read_web_workspaces(&mut self) {
        let Some(dir) = self.settings_dir.as_ref().map(|d| d.join("workspaces")) else {
            return;
        };
        let read = self.saved_value(READ);
        let mut read = when_read(&read);
        let mut changed = false;
        let current = self.saved_value("workspace.current");
        let mut go = None;
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let text = std::fs::read_to_string(f.path()).unwrap_or_default();
            let saved = f.metadata().and_then(|m| m.modified()).ok();
            let saved = saved.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            let saved = saved.map_or(0, |d| d.as_secs());
            let file: Value = serde_json::from_str(&text).unwrap_or_default();
            let Some((name, dock)) = from_web(&file) else {
                continue;
            };
            let again = match read.get(&name) {
                // Read before it was noted when: that is the one here.
                Some(None) => {
                    changed = true;
                    read.insert(name, Some(saved));
                    continue;
                }
                // One that was changed or deleted here stays so, until it is saved there again.
                Some(Some(at)) if saved <= *at => continue,
                Some(_) => true,
                None => false,
            };
            let there = |k: &&String| k.eq_ignore_ascii_case(&name);
            let there = self.workspaces.keys().find(there).cloned();
            if again || there.is_none() {
                let key = there.unwrap_or_else(|| name.clone());
                let id = format!("{USER}{key}");
                // What is on screen, or was left there, was of the one before.
                self.docks.remove(&id);
                if again && self.dock.workspace == id {
                    self.dock = dock.clone();
                    self.dock_now();
                }
                self.workspaces.insert(key, dock);
                // The one in use there is the one to start in here.
                if !again && current.is_string() && file["id"] == current {
                    go = Some(name.clone());
                }
            }
            changed = true;
            read.insert(name, Some(saved));
        }
        if changed {
            self.write_workspaces();
            self.save_value(READ, serde_json::json!(read));
        }
        if let Some(name) = go {
            self.go_to_workspace(&format!("{USER}{name}"));
        }
    }

    fn write_workspaces(&mut self) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        let mut all = crate::session::preferences::load_preferences(&dir);
        all.insert(KEY.into(), serde_json::json!(self.workspaces));
        if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
            self.chosen = Some(format!("The workspace was not saved: {e}"));
        }
    }

    /// The arrangement a workspace starts from: as saved for a user's, as shipped for the others.
    pub(crate) fn workspace_start(&self, id: &str) -> Option<Dock> {
        match id.strip_prefix(USER) {
            Some(name) => self.workspaces.get(name).cloned(),
            None => Dock::workspace(id),
        }
    }

    /// Saves the arrangement on screen as a workspace of this name, and goes to it.
    pub fn save_workspace_as(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            self.chosen = Some("Type a name for the workspace.".into());
            return;
        }
        let built_in = crate::docking::registry()
            .presets
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(name));
        if built_in || self.workspaces.keys().any(|k| k.eq_ignore_ascii_case(name)) {
            self.chosen = Some(format!("There is already a workspace called {name}."));
            return;
        }
        let mut dock = self.dock.clone();
        dock.workspace = format!("{USER}{name}");
        self.workspaces.insert(name.to_string(), dock.clone());
        // The one left keeps the arrangement it had.
        self.docks
            .insert(self.dock.workspace.clone(), self.dock.clone());
        self.dock = dock;
        self.dock_now();
        self.write_workspaces();
        self.chosen = Some(format!("Saved the workspace {name}."));
    }

    /// Opens the list of the picker in the menu bar.
    pub(crate) fn workspace_list(&mut self, w: f32) {
        let built_in = crate::docking::registry().presets.iter().map(|p| &p.name);
        let rows = built_in.chain(self.workspaces.keys());
        let rows = rows.map(|n| (n.clone(), format!("ws:{n}"))).collect();
        self.small.list = Some((crate::row_press::ID, crate::shell::workspace_box(w), rows));
    }

    fn current_user_workspace(&self) -> Option<String> {
        self.dock.workspace.strip_prefix(USER).map(String::from)
    }

    /// Lists the saved workspaces under the built-in ones, and turns on the rows that apply.
    pub(crate) fn fill_workspaces(&self, menu: &mut Menu) {
        if menu.label != "Window" {
            return;
        }
        let keys: Vec<String> = menu.subs.keys().cloned().collect();
        let Some(key) = keys
            .into_iter()
            .find(|k| menu.sub_path(k).ends_with("Workspace"))
        else {
            return;
        };
        let Some(sub) = menu.subs.get_mut(&key) else {
            return;
        };
        let mine = self.current_user_workspace().is_some();
        for row in &mut sub.rows {
            match row.label.as_str() {
                SAVE_CHANGES | DELETE => row.disabled = !mine,
                _ => {}
            }
        }
        let Some(at) = sub.rows.iter().position(|r| r.kind == Kind::Sep) else {
            return;
        };
        let Some(template) = sub.rows.first().cloned() else {
            return;
        };
        let added = self.workspaces.len() as f32 * template.h;
        let mut y = sub.rows[at].y;
        for row in &mut sub.rows[at..] {
            row.y += added;
        }
        let rows: Vec<_> = self
            .workspaces
            .keys()
            .map(|name| {
                let mut row = template.clone();
                row.label.clone_from(name);
                row.disabled = false;
                row.check = if self.current_user_workspace().as_ref() == Some(name) {
                    "✓".into()
                } else {
                    String::new()
                };
                row.y = y;
                y += row.h;
                row
            })
            .collect();
        sub.rows.splice(at..at, rows);
        sub.h += added;
    }

    pub(crate) fn workspace_command(&mut self, path: &str) -> bool {
        let Some(name) = path.strip_prefix("Window > Workspace > ") else {
            return false;
        };
        match name {
            SAVE_NEW => {
                crate::dialogs::prompt(PROMPT, "Save as New Workspace", "Name", "Save");
                self.dialog = Some(PROMPT.to_string());
                self.dialog_fields.clear();
                self.dialog_texts.clear();
                self.select_open = None;
                self.text_focus = crate::dialogs::dialog_for(self.scene, PROMPT).and_then(|d| {
                    d.ops
                        .iter()
                        .position(|o| matches!(o, crate::dialogs::Op::Text { input: true, .. }))
                });
            }
            SAVE_CHANGES => {
                let Some(name) = self.current_user_workspace() else {
                    return true;
                };
                self.workspaces.insert(name.clone(), self.dock.clone());
                self.write_workspaces();
                self.chosen = Some(format!("Saved the changes to {name}."));
            }
            DELETE => {
                let Some(name) = self.current_user_workspace() else {
                    return true;
                };
                self.workspaces.remove(&name);
                self.write_workspaces();
                self.go_to_workspace("default");
                // Going there kept the deleted one as left; drop that too.
                self.docks.remove(&format!("{USER}{name}"));
                self.dock_now();
                self.chosen = Some(format!("Deleted the workspace {name}."));
            }
            name if self.workspaces.contains_key(name) => {
                self.go_to_workspace(&format!("{USER}{name}"));
            }
            _ => return false,
        }
        true
    }
}
