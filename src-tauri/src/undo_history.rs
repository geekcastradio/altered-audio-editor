// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The bookkeeping of the undo history: the entries, where we are in them, merging of quick
//! edits, the cap on length, and which state was saved. Ported from `src/commands/undo-stack.ts`.
//!
//! This holds no commands and runs nothing. The caller runs a command and then tells the history
//! about it, so the same rules serve the Svelte interface and a native one. The queue that keeps
//! asynchronous commands in order stays in the interface.
//!
//! Save point ids: 0 is the base state, -1 is a state that can no longer be reached, and -2 is
//! the base after old entries were trimmed (a state nobody saved).

/// One recorded edit. `payload` is whatever the caller needs to undo and redo it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry<T> {
    pub id: i64,
    pub label: String,
    /// Milliseconds since the epoch when the entry was last changed.
    pub time: i64,
    pub payload: T,
}

/// A row for the History panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: i64,
    pub label: String,
    pub time: i64,
}

/// What the History panel and the Edit menu need to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub base_label: String,
    pub entries: Vec<Row>,
    pub position: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<String>,
    pub redo_label: Option<String>,
    pub dirty: bool,
}

/// Which way a step goes: `Undo` reverses the entry, `Redo` applies it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Undo,
    Redo,
}

/// A whole history taken out with [`History::stash`].
#[derive(Debug)]
pub struct Stashed<T> {
    entries: Vec<Entry<T>>,
    position: usize,
    saved_id: i64,
    base_label: String,
    base_shifted: bool,
}

#[derive(Debug, Clone)]
pub struct History<T> {
    entries: Vec<Entry<T>>,
    position: usize,
    next_id: i64,
    saved_id: i64,
    base_label: String,
    limit: usize,
    merge_window_ms: i64,
    base_shifted: bool,
}

impl<T> History<T> {
    /// The defaults are the interface's: base label "Open", 1000 entries, 750 ms to merge.
    pub fn new(
        base_label: Option<&str>,
        limit: Option<usize>,
        merge_window_ms: Option<i64>,
    ) -> Self {
        History {
            entries: Vec::new(),
            position: 0,
            next_id: 1,
            saved_id: 0,
            base_label: base_label.unwrap_or("Open").to_string(),
            limit: limit.unwrap_or(1000).max(1),
            merge_window_ms: merge_window_ms.unwrap_or(750),
            base_shifted: false,
        }
    }

    /// Records a command that has just run. What was undone is dropped first. `merge` is given
    /// the newest entry's payload and says whether it absorbed the new command, which it may
    /// only do for a recent entry that is not the saved state.
    pub fn record(
        &mut self,
        label: &str,
        time: i64,
        payload: T,
        merge: impl FnOnce(&mut T) -> bool,
    ) {
        if self.position < self.entries.len() {
            let dropped = self.entries.split_off(self.position);
            if dropped.iter().any(|e| e.id == self.saved_id) {
                self.saved_id = -1;
            }
        }
        let saved = self.saved_id;
        let window = self.merge_window_ms;
        let merged = match self.entries.last_mut() {
            Some(top) if top.id != saved && time - top.time <= window => {
                if merge(&mut top.payload) {
                    top.time = time;
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        if !merged {
            let id = self.next_id;
            self.next_id += 1;
            self.entries.push(Entry {
                id,
                label: label.to_string(),
                time,
                payload,
            });
            self.position = self.entries.len();
            self.trim();
        }
    }

    /// Steps one entry in the given direction. `apply` runs the entry's undo or redo; when it
    /// fails the position does not move and the error is passed on. Ok(false) when there was
    /// nothing to step to.
    pub fn step<E>(
        &mut self,
        dir: Step,
        apply: impl FnOnce(&T) -> Result<(), E>,
    ) -> Result<bool, E> {
        let index = match dir {
            Step::Undo => self.position.checked_sub(1),
            Step::Redo => Some(self.position),
        };
        let Some(entry) = index.and_then(|i| self.entries.get(i)) else {
            return Ok(false);
        };
        apply(&entry.payload)?;
        match dir {
            Step::Undo => self.position -= 1,
            Step::Redo => self.position += 1,
        }
        Ok(true)
    }

    /// Moves to a point in history: 0 is the base state, n means the first n entries applied.
    /// The target is kept inside the history.
    pub fn jump_to<E>(
        &mut self,
        target: usize,
        mut apply: impl FnMut(Step, &T) -> Result<(), E>,
    ) -> Result<(), E> {
        let goal = target.min(self.entries.len());
        while self.position > goal {
            self.step(Step::Undo, |p| apply(Step::Undo, p))?;
        }
        while self.position < goal {
            self.step(Step::Redo, |p| apply(Step::Redo, p))?;
        }
        Ok(())
    }

    /// The entry `n` before the newest applied one.
    pub fn back(&self, n: usize) -> Option<&T> {
        self.entries
            .get(self.position.checked_sub(n + 1)?)
            .map(|e| &e.payload)
    }

    /// Lets the oldest entries go while what `weigh` gives for all of them is more than `most`. Its
    /// two numbers are looked at apart, and the newest `least` entries stay for each.
    pub fn lighten(
        &mut self,
        weigh: impl Fn(&T) -> (usize, usize),
        most: (usize, usize),
        least: (usize, usize),
    ) {
        let (mut a, mut b) = (0usize, 0usize);
        let mut keep = self.entries.len();
        for (n, e) in self.entries.iter().rev().enumerate() {
            let w = weigh(&e.payload);
            (a, b) = (a.saturating_add(w.0), b.saturating_add(w.1));
            if (a > most.0 && n >= least.0) || (b > most.1 && n >= least.1) {
                keep = n;
                break;
            }
        }
        // What was undone is not for this to drop.
        let gone = (self.entries.len() - keep).min(self.position);
        self.drop_oldest(gone);
    }

    /// Forgets all history and makes the current state the new base.
    pub fn clear(&mut self, base_label: Option<&str>) {
        self.entries.clear();
        self.position = 0;
        self.saved_id = 0;
        self.base_shifted = false;
        if let Some(l) = base_label {
            self.base_label = l.to_string();
        }
    }

    /// Takes the whole history out and leaves this one empty.
    pub fn stash(&mut self) -> Stashed<T> {
        let st = Stashed {
            entries: std::mem::take(&mut self.entries),
            position: self.position,
            saved_id: self.saved_id,
            base_label: self.base_label.clone(),
            base_shifted: self.base_shifted,
        };
        self.position = 0;
        self.saved_id = 0;
        self.base_shifted = false;
        st
    }

    /// Puts a stashed history back exactly, unsaved state included.
    pub fn restore(&mut self, st: Stashed<T>) {
        self.entries = st.entries;
        self.position = st.position;
        self.saved_id = st.saved_id;
        self.base_label = st.base_label;
        self.base_shifted = st.base_shifted;
    }

    /// Marks the current state as not saved, for example after recovering an autosave.
    pub fn mark_unsaved(&mut self) {
        self.saved_id = -1;
    }

    pub fn mark_saved(&mut self) {
        self.saved_id = self.current_id();
    }

    pub fn snapshot(&self) -> Snapshot {
        let undo = self
            .position
            .checked_sub(1)
            .and_then(|i| self.entries.get(i));
        let redo = self.entries.get(self.position);
        Snapshot {
            base_label: self.base_label.clone(),
            entries: self
                .entries
                .iter()
                .map(|e| Row {
                    id: e.id,
                    label: e.label.clone(),
                    time: e.time,
                })
                .collect(),
            position: self.position,
            can_undo: undo.is_some(),
            can_redo: redo.is_some(),
            undo_label: undo.map(|e| e.label.clone()),
            redo_label: redo.map(|e| e.label.clone()),
            dirty: self.current_id() != self.saved_id,
        }
    }

    fn trim(&mut self) {
        let Some(excess) = self
            .entries
            .len()
            .checked_sub(self.limit)
            .filter(|&n| n > 0)
        else {
            return;
        };
        self.drop_oldest(excess);
    }

    fn drop_oldest(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let dropped: Vec<Entry<T>> = self.entries.drain(..n).collect();
        self.position -= n;
        self.base_shifted = true;
        if dropped.iter().any(|e| e.id == self.saved_id) {
            self.saved_id = -1;
        }
    }

    fn current_id(&self) -> i64 {
        if self.position == 0 {
            return if self.base_shifted { -2 } else { 0 };
        }
        self.entries[self.position - 1].id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_old_entries_go_and_the_newest_stay() {
        let mut h: History<(usize, usize)> = History::new(None, None, Some(0));
        for i in 0..10 {
            h.record("a", i * 1000, (10, 1), |_| false);
        }
        h.mark_saved();
        assert_eq!(h.back(0), Some(&(10, 1)));
        assert_eq!(h.back(10), None);
        // 100 in all, 45 may stay: the newest four.
        h.lighten(|w| *w, (45, 100), (2, 2));
        assert_eq!((h.snapshot().entries.len(), h.snapshot().position), (4, 4));
        assert!(!h.snapshot().dirty);
        // Never fewer than asked for, and the second number counts apart.
        h.lighten(|w| *w, (0, 100), (3, 1));
        assert_eq!(h.snapshot().entries.len(), 3);
        h.lighten(|w| *w, (1000, 0), (3, 1));
        assert_eq!(h.snapshot().entries.len(), 1);
        // What was undone is not dropped.
        h.record("b", 90_000, (10, 1), |_| false);
        for _ in 0..2 {
            h.step(Step::Undo, |_| Ok::<(), ()>(())).unwrap();
        }
        h.lighten(|w| *w, (0, 0), (0, 0));
        assert_eq!((h.snapshot().entries.len(), h.snapshot().position), (2, 0));
    }

    fn no_merge(_: &mut u8) -> bool {
        false
    }

    #[test]
    fn a_new_history_is_clean_and_empty() {
        let h: History<u8> = History::new(None, None, None);
        let s = h.snapshot();
        assert_eq!(s.base_label, "Open");
        assert!(!s.can_undo && !s.can_redo && !s.dirty);
    }

    #[test]
    fn recording_after_an_undo_drops_the_redo_side() {
        let mut h = History::new(None, None, None);
        h.record("A", 0, 1u8, no_merge);
        h.record("B", 10_000, 2, no_merge);
        assert!(h.step(Step::Undo, |_| Ok::<(), ()>(())).unwrap());
        h.record("C", 20_000, 3, no_merge);
        let labels: Vec<_> = h.snapshot().entries.into_iter().map(|r| r.label).collect();
        assert_eq!(labels, ["A", "C"]);
    }

    #[test]
    fn a_failed_apply_leaves_the_position() {
        let mut h = History::new(None, None, None);
        h.record("A", 0, 1u8, no_merge);
        assert!(h.step(Step::Undo, |_| Err::<(), _>("no")).is_err());
        assert_eq!(h.snapshot().position, 1);
    }

    #[test]
    fn stash_and_restore_keep_the_unsaved_state() {
        let mut h = History::new(None, None, None);
        h.record("A", 0, 1u8, no_merge);
        assert!(h.snapshot().dirty);
        let st = h.stash();
        assert!(!h.snapshot().dirty);
        h.restore(st);
        assert!(h.snapshot().dirty);
    }
}
