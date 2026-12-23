// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The edit stack: every state change is a command with `do` and `undo`, run through one stack
//! that keeps the undo history. The Rust copy of `UndoStack` (`src/commands/undo-stack.ts`) and
//! `CompoundCommand` (`src/commands/compound.ts`), on top of the history rules in
//! `undo_history.rs`, tested against `shared-fixtures/undo-stack.json` and the history fixture.
//!
//! The TypeScript stack queues asynchronous commands so they run one at a time, and refuses a
//! command that calls back into the stack. Here commands run synchronously and the stack is
//! borrowed mutably while one runs, so both guarantees hold by construction.

use crate::undo_history::{History, Snapshot, Stashed, Step};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

/// One state change. `do_` is also used for redo, so it must be repeatable.
pub trait Command {
    /// Name shown in the History panel and the Edit menu, e.g. "Move Clip".
    fn label(&self) -> String;
    /// Applies the change.
    fn do_(&mut self) -> Result<(), String>;
    /// Reverses exactly what `do_` changed.
    fn undo(&mut self) -> Result<(), String>;
    /// Lets a rapid series of edits collapse into one history entry. Called on the newest entry
    /// with the incoming command, after the incoming command has run. Return true if this
    /// command absorbed `next`; it then stays as the single entry and must undo both changes.
    fn merge_with(&mut self, _next: &dyn Command) -> bool {
        false
    }
    /// For `merge_with` to look at the other command's own type.
    fn as_any(&self) -> &dyn Any;
}

/// Several commands recorded as one history entry, such as deleting five selected clips. Runs
/// children in order and undoes them in reverse. If a child fails partway, the children that
/// already ran are rolled back before the error is returned.
pub struct CompoundCommand {
    label: String,
    children: Vec<Box<dyn Command>>,
}

impl CompoundCommand {
    pub fn new(label: &str, children: Vec<Box<dyn Command>>) -> Self {
        Self {
            label: label.to_string(),
            children,
        }
    }
}

impl Command for CompoundCommand {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn do_(&mut self) -> Result<(), String> {
        for i in 0..self.children.len() {
            if let Err(e) = self.children[i].do_() {
                for done in self.children[..i].iter_mut().rev() {
                    done.undo()?;
                }
                return Err(e);
            }
        }
        Ok(())
    }

    fn undo(&mut self) -> Result<(), String> {
        for child in self.children.iter_mut().rev() {
            child.undo()?;
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

type Shared = Rc<RefCell<Box<dyn Command>>>;

/// Undo history for one document, with its commands.
pub struct UndoStack {
    history: History<Shared>,
    now: Box<dyn Fn() -> i64>,
}

impl UndoStack {
    /// Defaults are the interface's: base label "Open", 1000 entries, 750 ms to merge.
    pub fn new(
        base_label: Option<&str>,
        limit: Option<usize>,
        merge_window_ms: Option<i64>,
        now: impl Fn() -> i64 + 'static,
    ) -> Self {
        Self {
            history: History::new(base_label, limit, merge_window_ms),
            now: Box::new(now),
        }
    }

    /// Runs a command and records it. Anything that was undone is discarded. If the command
    /// fails, nothing is recorded and the error is returned.
    pub fn execute(&mut self, mut command: Box<dyn Command>) -> Result<(), String> {
        command.do_()?;
        let label = command.label();
        let shared: Shared = Rc::new(RefCell::new(command));
        let incoming = shared.clone();
        self.history
            .record(&label, (self.now)(), shared, move |top| {
                top.borrow_mut().merge_with(&**incoming.borrow())
            });
        Ok(())
    }

    /// Steps back one entry. `Ok(false)` if there was nothing to undo.
    pub fn undo(&mut self) -> Result<bool, String> {
        self.history.step(Step::Undo, |c| c.borrow_mut().undo())
    }

    /// Steps forward one entry. `Ok(false)` if there was nothing to redo.
    pub fn redo(&mut self) -> Result<bool, String> {
        self.history.step(Step::Redo, |c| c.borrow_mut().do_())
    }

    /// Moves to a point in history, as when clicking a row in the History panel. 0 is the base
    /// state; n means the first n entries applied.
    pub fn jump_to(&mut self, target: usize) -> Result<(), String> {
        self.history.jump_to(target, |dir, c| match dir {
            Step::Undo => c.borrow_mut().undo(),
            Step::Redo => c.borrow_mut().do_(),
        })
    }

    /// Forgets all history and makes the current state the new base. Changes no state.
    pub fn clear(&mut self, base_label: Option<&str>) {
        self.history.clear(base_label);
    }

    /// Takes the whole history out and leaves this stack empty.
    pub fn stash(&mut self) -> Stashed<Shared> {
        self.history.stash()
    }

    pub fn restore(&mut self, st: Stashed<Shared>) {
        self.history.restore(st);
    }

    pub fn mark_unsaved(&mut self) {
        self.history.mark_unsaved();
    }

    pub fn mark_saved(&mut self) {
        self.history.mark_saved();
    }

    pub fn snapshot(&self) -> Snapshot {
        self.history.snapshot()
    }
}
