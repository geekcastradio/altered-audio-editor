// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The workspaces a user saves. A panel arrangement here is described differently from the web
//! view's, so these are kept on their own and do not carry across.

use crate::dock::Dock;
use crate::menus::{Kind, Menu};
use crate::shell::View;

const KEY: &str = "native.workspaces";
/// What a saved workspace's id starts with, so none can stand in for a built-in one.
pub const USER: &str = "user:";
const PROMPT: &str = "prompt:save-workspace";
const SAVE_CHANGES: &str = "Save Changes to Workspace";
const SAVE_NEW: &str = "Save as New Workspace...";
const DELETE: &str = "Delete Workspace";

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
