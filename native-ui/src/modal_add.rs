// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Add Tracks, New Audio File and Recording Options: dialogs that ask for a few things.

use crate::form::Form;
use crate::modal::{foot, Foot, Kind};
use crate::shell::View;
use crate::theme::*;
use crate::track_names::new_track_names;

pub const PATH: &str = "Multitrack > Tracks > Add Track > Add Tracks...";

const KINDS: [&str; 3] = [
    "Mono audio (one voice or mic)",
    "Stereo audio (music, beds, mixes)",
    "Stereo bus (groups tracks, takes sends)",
];

#[derive(Clone, Debug)]
pub struct AddTracks {
    count: usize,
    kind: usize,
    base: String,
}

impl Default for AddTracks {
    fn default() -> Self {
        Self {
            count: 2,
            kind: 0,
            base: String::new(),
        }
    }
}

impl AddTracks {
    fn base(&self) -> &str {
        match (self.base.as_str(), self.kind) {
            ("", 2) => "Bus",
            (b, _) => b,
        }
    }

    pub(crate) fn body(&self, view: &View, f: &mut Form) {
        const NAMES: f32 = 96.0;
        let b = f.row("How many", NAMES);
        f.field(b, &self.count.to_string(), "number:count");
        let b = f.row("Type", NAMES);
        f.pick(b, KINDS[self.kind], true, "list:kind");
        let b = f.row("Name", NAMES);
        f.search(b, &self.base, "Track", "words:base");
        let have: Vec<String> = view.tracks.iter().map(|t| t.name.clone()).collect();
        let n = self.count;
        let first = new_track_names(&have, n.min(4), self.base()).join(", ");
        let more = if n > 4 {
            format!(", and {} more", n - 4)
        } else {
            String::new()
        };
        let after = view.selected_track.and_then(|i| view.tracks.get(i));
        let place = match after {
            _ if self.kind == 2 => " below the audio tracks".into(),
            Some(t) => format!(" after {}", t.name),
            None => " at the bottom".to_string(),
        };
        f.para(&format!("Adds {first}{more}{place}."), TEXT_DIM);
    }

    pub(crate) fn feet() -> Vec<Foot> {
        vec![foot("Cancel", "close"), foot("Add", "apply").main()]
    }

    pub(crate) fn list() -> Vec<(String, String)> {
        let row = |(i, k): (usize, &&str)| ((*k).to_string(), format!("kind:{i}"));
        KINDS.iter().enumerate().map(row).collect()
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        match what {
            "count" => {
                let n = text.trim().parse::<f64>().unwrap_or(1.0);
                self.count = n.round().clamp(1.0, 32.0) as usize;
            }
            _ => self.base = text.trim().to_string(),
        }
    }
}

impl View {
    pub(crate) fn add_act(&mut self, what: &str, rest: &str) {
        let Some(Kind::Add(a)) = self.modal.as_mut().map(|m| &mut m.kind) else {
            return;
        };
        match what {
            "kind" => a.kind = rest.parse().unwrap_or(0).min(2),
            "apply" => {
                let a = a.clone();
                self.close_modal();
                let label = match (a.count, a.kind) {
                    (1, 2) => "Add Bus Track",
                    (_, 2) => "Add Bus Tracks",
                    (1, _) => "Add Track",
                    _ => "Add Tracks",
                };
                self.add_tracks(label, a.count, a.kind != 0, a.kind == 2, a.base());
            }
            _ => {}
        }
    }
}
