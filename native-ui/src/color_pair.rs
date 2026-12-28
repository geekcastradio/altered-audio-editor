// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The two colours of the Phase Wheel or of the spectrum, from a right press on it. They show at
//! once and are kept with the settings. The same ones are in Settings > Appearance.

use egui::Color32;

use crate::colors::{hex_to_rgb, ramp, PHASE_HIGH, PHASE_LOW, SPECTRUM_HIGH, SPECTRUM_LOW};
use crate::form::Form;
use crate::modal::{foot, Foot, Kind};
use crate::modal_analysis::WARNING;
use crate::shell::View;

const ACTS: [&str; 2] = ["words:low", "words:high"];
const STEPS: usize = 48;

/// The two colours. Empty is the built-in one.
#[derive(Clone, Debug)]
pub struct Pair {
    pub own: [String; 2],
    /// The spectrum's quiet and loud, not the wheel's low and high notes.
    pub spectrum: bool,
    /// Which of the two the colors under them change.
    pub side: usize,
}

fn ink(c: [f64; 3]) -> Color32 {
    let [r, g, b] = c.map(|v| v.round() as u8);
    Color32::from_rgb(r, g, b)
}

impl Pair {
    pub fn title(&self) -> &'static str {
        match self.spectrum {
            true => "Spectrogram Colors",
            false => "Phase Wheel Colors",
        }
    }

    /// The name and the built-in colour of each.
    fn names(&self) -> [(&'static str, &'static str); 2] {
        match self.spectrum {
            true => [("Quiet", SPECTRUM_LOW), ("Loud", SPECTRUM_HIGH)],
            false => [
                ("Low notes (20 Hz)", PHASE_LOW),
                ("High notes (20 kHz)", PHASE_HIGH),
            ],
        }
    }

    fn shown(&self, k: usize) -> &str {
        match self.own[k].is_empty() {
            true => self.names()[k].1,
            false => &self.own[k],
        }
    }

    fn rgb(&self, k: usize) -> [f64; 3] {
        let built = || hex_to_rgb(self.names()[k].1).unwrap_or([255.0; 3]);
        hex_to_rgb(self.shown(k)).unwrap_or_else(built)
    }

    fn wrong(&self) -> bool {
        (0..2).any(|k| hex_to_rgb(self.shown(k)).is_none())
    }

    pub(crate) fn body(&self, f: &mut Form) {
        for (k, (name, _)) in self.names().iter().enumerate() {
            let b = f.row(name, 130.0);
            let mut chip = b;
            chip.max.x = b.min.x + 34.0;
            f.fill(chip, ink(self.rgb(k)));
            if k == self.side {
                f.edge(chip.expand(2.0), crate::theme::ACCENT);
            }
            f.press(chip, &format!("side:{k}"));
            let mut field = b;
            field.min.x = chip.max.x + 8.0;
            f.field(field, self.shown(k), ACTS[k]);
        }
        let wide = f.width() / STEPS as f32;
        for i in 0..STEPS {
            let at = i as f64 / (STEPS - 1) as f64;
            let b = f.at(i as f32 * wide, wide + 0.5, 10.0);
            f.fill(b, ink(ramp(self.rgb(0), self.rgb(1), at)));
        }
        f.y += 18.0;
        f.colours(0.0, "to:", Some(ink(self.rgb(self.side))));
        f.y += 110.0;
        if self.wrong() {
            f.para(
                "Type a color as # and six digits, such as #7fa7d9.",
                WARNING,
            );
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let own = self.own.iter().any(|c| !c.is_empty());
        vec![
            foot("Default", "default").when(own),
            foot("Done", "close").main(),
        ]
    }
}

impl View {
    pub(crate) fn pair_act(&mut self, what: &str, rest: &str) {
        if what == "side" {
            if let Some(Kind::Pair(p)) = self.modal.as_mut().map(|m| &mut m.kind) {
                p.side = usize::from(rest == "1");
            }
        }
        if what == "to" {
            let Some(Kind::Pair(p)) = self.modal.as_ref().map(|m| &m.kind) else {
                return;
            };
            let field = ACTS[p.side.min(1)];
            self.pair_typed(field, rest);
        }
        if what == "default" {
            let Some(Kind::Pair(p)) = self.modal.as_ref().map(|m| &m.kind) else {
                return;
            };
            let own = Default::default();
            self.pair_set(Pair { own, ..p.clone() });
        }
    }

    pub(crate) fn pair_typed(&mut self, what: &str, text: &str) {
        let Some(Kind::Pair(p)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        let mut p = p.clone();
        // The other one is kept as it is shown, so a pair is always a pair.
        p.own = [p.shown(0).to_string(), p.shown(1).to_string()];
        let text = text.trim().trim_start_matches('#').to_lowercase();
        p.own[usize::from(what == "words:high")] = format!("#{text}");
        self.pair_set(p);
    }

    fn pair_set(&mut self, p: Pair) {
        if !p.wrong() {
            match p.spectrum {
                true => self.spectrum_pair(p.own.clone()),
                false => self.wheel_colours(p.own.clone()),
            }
        }
        if let Some(Kind::Pair(now)) = self.modal.as_mut().map(|m| &mut m.kind) {
            *now = p;
        }
    }
}
