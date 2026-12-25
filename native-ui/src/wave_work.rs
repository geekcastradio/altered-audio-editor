// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Changes to a long stretch of the open file (an effect, the Voice Chain, Stretch, Reverse): they
//! run beside the window with their share shown and a Cancel button, so the window never stops
//! answering. A short stretch is done at once.

use crate::form::Form;
use crate::modal::{foot, working, Foot, Kind, Modal, Told};
use crate::shell::View;

/// Stretches longer than this run beside the window.
const AT_ONCE_SECONDS: u64 = 20;

/// What is shown when it is done, in place of the label.
pub type Said = Box<dyn FnOnce() -> Option<String> + Send>;

/// Changes audio a piece at a time (see `WaveDoc::bake`).
pub type Changer = Box<dyn FnMut(&[f32], bool) -> Vec<f32>>;

pub struct Work {
    label: &'static str,
}

impl Work {
    pub(crate) fn body(&self, share: f32, f: &mut Form) {
        working(f, share, self.label);
    }

    pub(crate) fn feet() -> Vec<Foot> {
        vec![foot("Cancel", "stop")]
    }
}

/// `f`, saying how far it is of `frames`. Once it is to stop it does nothing more.
fn told(mut f: Changer, frames: u64, told: &Told) -> impl FnMut(&[f32], bool) -> Vec<f32> + '_ {
    let mut done = 0;
    move |piece, last| {
        if told.stopped() {
            return Vec::new();
        }
        done += piece.len() as u64 / 2;
        told.share(done as f32 / frames.max(1) as f32);
        f(piece, last)
    }
}

impl View {
    /// Work on the open file is running beside the window.
    pub(crate) fn working_beside(&self) -> bool {
        matches!(self.modal.as_ref().map(|m| &m.kind), Some(Kind::Work(_)))
    }

    /// The selection, or the whole file without one.
    pub(crate) fn work_range(&self) -> Option<(u64, u64)> {
        let whole = self.wave_doc.as_ref().map(|d| (0, d.length()));
        self.doc_range().or(whole)
    }

    /// Changes `a..b` of the open file as one step. `make` builds what changes it, where it runs;
    /// `said` is what is shown afterwards in place of the label.
    pub(crate) fn bake_work(
        &mut self,
        label: &'static str,
        (a, b): (u64, u64),
        backwards: bool,
        said: Option<String>,
        make: impl FnOnce() -> Result<Changer, String> + Send + 'static,
    ) -> bool {
        let Some(doc) = &self.wave_doc else {
            return false;
        };
        if b.saturating_sub(a) > AT_ONCE_SECONDS * u64::from(doc.rate) {
            return self.bake_beside(label, (a, b), backwards, Box::new(|| said), make);
        }
        let mut f = match make() {
            Ok(f) => f,
            Err(e) => {
                self.chosen = Some(format!("{label}: {e}"));
                return false;
            }
        };
        let done = self.bake_between(label, a, b, backwards, &mut f);
        if let (true, Some(said)) = (done, said) {
            self.chosen = Some(said);
        }
        done
    }

    /// The same, always beside the window.
    pub(crate) fn bake_beside(
        &mut self,
        label: &'static str,
        (a, b): (u64, u64),
        backwards: bool,
        said: Said,
        make: impl FnOnce() -> Result<Changer, String> + Send + 'static,
    ) -> bool {
        let Some(doc) = &self.wave_doc else {
            return false;
        };
        let was = doc.clone();
        self.chain_waits = false;
        let sides = self.before_sides();
        let label = self.side_label(label);
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::Work(Work { label })));
        self.modal_work(move |t| {
            let mut doc = was.clone();
            let done = make().and_then(|f| {
                let before = doc
                    .bake(a, b, backwards, &mut told(f, b - a, t))
                    .ok_or("Nothing was changed.")?;
                if let (Some(sides), false) = (sides, t.stopped()) {
                    sides.put_back(&mut doc);
                }
                Ok(before)
            });
            let stopped = t.stopped();
            Box::new(move |v: &mut View| {
                v.close_modal();
                let chain = std::mem::take(&mut v.chain_waits);
                let (before, src_before) = match done {
                    _ if stopped => {
                        v.chosen = Some("Cancelled. Nothing changed.".into());
                        return;
                    }
                    Err(e) => {
                        v.chosen = Some(format!("{label}: {e}"));
                        return;
                    }
                    Ok(d) => d,
                };
                let same = v.wave_doc.as_ref().is_some_and(|d| {
                    std::sync::Arc::ptr_eq(&d.doc, &was.doc) && d.source.same(&was.source)
                });
                if !same {
                    v.chosen = Some(
                        "You switched files while that was running, so it was not applied.".into(),
                    );
                    return;
                }
                v.wave_doc = Some(doc);
                v.baked(label, (a, b), was.length(), before, src_before);
                if let Some(said) = said() {
                    v.chosen = Some(said);
                }
                if chain {
                    v.chain_applied(label);
                }
            })
        });
        true
    }
}
