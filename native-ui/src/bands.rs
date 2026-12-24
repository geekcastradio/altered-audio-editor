// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Split into Frequency Bands. The split is the app's own (`band_split.rs`), so both
//! interfaces make the same tracks and filters.

use crate::band_split::{band_split_op, band_splittable, check_edges, parse_edges, Located};
use crate::form::Form;
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::View;
use crate::theme::*;

/// The dialog that asks where to split.
#[derive(Clone, Debug)]
pub struct Bands {
    at: Vec<(usize, usize)>,
    text: String,
}

/// The edges typed, or what is wrong with them.
fn edges(text: &str) -> Result<Vec<f64>, String> {
    let Some(e) = parse_edges(text) else {
        return Err("Type one or two frequencies in Hz, such as 200, 2000.".into());
    };
    match check_edges(&e) {
        Some(bad) => Err(bad),
        None => Ok(e),
    }
}

impl Bands {
    pub(crate) fn body(&self, f: &mut Form) {
        f.para(
            "Crossover frequencies in Hz: one for two bands, or two for three (such as 200, 2000).",
            TEXT,
        );
        let b = f.row("Split at", 96.0);
        f.search(b, &self.text, "200, 2000", "words:bands");
        if let Err(bad) = edges(&self.text) {
            f.para(&bad, TEXT_DIM);
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        vec![
            foot("Cancel", "close"),
            foot("Split", "apply")
                .main()
                .when(edges(&self.text).is_ok()),
        ]
    }

    pub(crate) fn typed(&mut self, text: &str) {
        self.text = text.to_string();
    }
}

impl View {
    /// The picked clips that can be split: not locked and not reversed.
    fn band_clips(&self) -> Vec<(usize, usize)> {
        self.chosen_clips()
            .into_iter()
            .filter(|(i, j)| {
                let c = &self.tracks[*i].clips[*j];
                !c.locked && !c.more.reversed
            })
            .collect()
    }

    pub(crate) fn can_split_bands(&self) -> bool {
        !self.band_clips().is_empty()
    }

    pub(crate) fn open_bands(&mut self) {
        let at = self.band_clips();
        if at.is_empty() {
            self.chosen = Some("Select a clip that is not locked or reversed.".into());
            return;
        }
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Bands(Bands {
                at,
                text: "200, 2000".into(),
            }),
            job: None,
        });
    }

    pub fn bands_act(&mut self, what: &str) {
        if what != "apply" {
            return;
        }
        let Some(Kind::Bands(b)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        let at = b.at.clone();
        let Ok(edges) = edges(&b.text) else {
            return;
        };
        self.close_modal();
        let done = self.run_ops_said(
            "Split into Frequency Bands",
            "Select a clip that is not locked or reversed.",
            |_, doc| {
                let found: Vec<Located> = at
                    .iter()
                    .filter_map(|(i, j)| {
                        let track = doc["tracks"].get(*i)?;
                        Some(Located {
                            track: track.clone(),
                            clip: track["clips"].get(*j)?.clone(),
                            track_index: *i,
                        })
                    })
                    .collect();
                debug_assert_eq!(band_splittable(&found).len(), found.len());
                let mut new_id = || crate::session::model::new_id().to_string();
                Ok(band_split_op(&found, &edges, &mut new_id)
                    .into_iter()
                    .collect())
            },
        );
        if done {
            self.chosen = Some(
                "Split into one track per band, each with Precision Filters. The original clip \
                 is muted. The bands add back to the original level."
                    .into(),
            );
        }
    }
}
