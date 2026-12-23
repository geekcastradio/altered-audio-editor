// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Named app actions. Menus, shortcuts and buttons all run actions by id, so each behavior has
//! one implementation. A menu item whose id has no registered action shows disabled: the
//! feature is not built yet. The Rust copy of `ActionRegistry` in `src/app/actions.ts`, tested
//! against `shared-fixtures/action-registry.json`. `run` is synchronous here; a caller with
//! async work starts it inside the action.

use std::collections::HashMap;
use std::rc::Rc;

/// An action. Every part but `id` and `run` is optional.
pub struct Action {
    pub id: String,
    pub run: Box<dyn Fn()>,
    /// Defaults to enabled.
    pub enabled: Option<Box<dyn Fn() -> bool>>,
    /// For toggle items. `None` means not a toggle.
    pub checked: Option<Box<dyn Fn() -> Option<bool>>>,
    /// Overrides the menu label, for example "Undo Add Track".
    pub label: Option<Box<dyn Fn() -> Option<String>>>,
    /// Tooltip while disabled.
    pub reason: Option<Box<dyn Fn() -> Option<String>>>,
    /// Defaults to shown. Hidden items are left out of menus.
    pub visible: Option<Box<dyn Fn() -> bool>>,
}

impl Action {
    pub fn new(id: &str, run: impl Fn() + 'static) -> Self {
        Self {
            id: id.to_string(),
            run: Box::new(run),
            enabled: None,
            checked: None,
            label: None,
            reason: None,
            visible: None,
        }
    }

    fn is_enabled(&self) -> bool {
        self.enabled.as_ref().is_none_or(|f| f())
    }
}

/// Commands Repeat Last Command can run again: the edits and effects that change audio or
/// clips. Views, panels, saving and transport are left out.
const REPEATABLE: &[&str] = &[
    "fx.invert",
    "fx.reverse",
    "fx.silence",
    "fx.fade-in",
    "fx.fade-out",
    "fx.amplify",
    "fx.normalize",
    "fx.fill-click",
    "fx.pitch-tune",
    "fx.pitch-curve",
    "fx.gen.tone",
    "fx.gen.noise",
    "fx.gen.silence",
    "edit.crop",
    "edit.mix-paste",
    "edit.silence-time-clips",
    "clip.split",
    "clip.split-all",
    "clip.merge",
    "clip.fade-in",
    "clip.fade-out",
    "clip.nudge-left",
    "clip.nudge-right",
    "clip.trim.selection",
    "clip.trim.start",
    "clip.trim.end",
    "clip.gain",
    "clip.mute",
    "clip.lock",
    "clip.loop",
    "clip.stretch-reset",
    "clip.phase-align",
    "clip.to-track-above",
    "clip.to-track-below",
    "clip.bring-front",
    "clip.send-back",
];

pub fn is_repeatable(id: &str) -> bool {
    REPEATABLE.contains(&id)
}

/// What `register` and `overlay` give back; pass it to `unregister` or `remove_overlay`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle(u64);

struct Overlay {
    handle: Handle,
    when: Box<dyn Fn() -> bool>,
    action: Rc<Action>,
}

#[derive(Default)]
pub struct ActionRegistry {
    actions: HashMap<String, (Handle, Rc<Action>)>,
    overlays: HashMap<String, Vec<Overlay>>,
    next: u64,
    version: u64,
    last_repeat: Option<String>,
}

impl ActionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Changes whenever any action's state may have changed. Menus re-read on change.
    pub fn version(&self) -> u64 {
        self.version
    }

    fn handle(&mut self) -> Handle {
        self.next += 1;
        Handle(self.next)
    }

    pub fn register(&mut self, action: Action) -> Handle {
        let h = self.handle();
        self.actions.insert(action.id.clone(), (h, Rc::new(action)));
        self.invalidate();
        h
    }

    /// Takes the action back out, unless another has been registered under its id since.
    pub fn unregister(&mut self, id: &str, handle: Handle) {
        if self.actions.get(id).is_some_and(|(h, _)| *h == handle) {
            self.actions.remove(id);
        }
        self.invalidate();
    }

    /// Lets another action stand in for `action.id` while `when()` is true. The newest overlay
    /// whose condition holds wins.
    pub fn overlay(&mut self, when: impl Fn() -> bool + 'static, action: Action) -> Handle {
        let h = self.handle();
        self.overlays
            .entry(action.id.clone())
            .or_default()
            .push(Overlay {
                handle: h,
                when: Box::new(when),
                action: Rc::new(action),
            });
        self.invalidate();
        h
    }

    pub fn remove_overlay(&mut self, id: &str, handle: Handle) {
        if let Some(list) = self.overlays.get_mut(id) {
            list.retain(|o| o.handle != handle);
        }
        self.invalidate();
    }

    fn get(&self, id: &str) -> Option<Rc<Action>> {
        if let Some(list) = self.overlays.get(id) {
            if let Some(o) = list.iter().rev().find(|o| (o.when)()) {
                return Some(o.action.clone());
            }
        }
        self.actions.get(id).map(|(_, a)| a.clone())
    }

    pub fn has(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.get(id).is_some_and(|a| a.is_enabled())
    }

    pub fn is_checked(&self, id: &str) -> Option<bool> {
        self.get(id)?.checked.as_ref()?()
    }

    pub fn label(&self, id: &str) -> Option<String> {
        self.get(id)?.label.as_ref()?()
    }

    pub fn is_visible(&self, id: &str) -> bool {
        self.get(id)
            .and_then(|a| a.visible.as_ref().map(|f| f()))
            .unwrap_or(true)
    }

    /// Why a registered action is disabled right now, if it says.
    pub fn reason(&self, id: &str) -> Option<String> {
        let a = self.get(id)?;
        if a.is_enabled() {
            return None;
        }
        a.reason.as_ref()?()
    }

    /// Runs an action if it exists and is enabled. Returns whether it ran.
    pub fn run(&mut self, id: &str) -> bool {
        let Some(a) = self.get(id) else { return false };
        if !a.is_enabled() {
            return false;
        }
        (a.run)();
        if is_repeatable(id) {
            self.last_repeat = Some(id.to_string());
        }
        self.invalidate();
        true
    }

    /// The command Repeat Last Command would run: the last repeatable one that ran.
    pub fn repeat_target(&self) -> Option<&str> {
        self.last_repeat.as_deref()
    }

    /// Tells menus to re-read enabled, checked and label state.
    pub fn invalidate(&mut self) {
        self.version += 1;
    }
}
