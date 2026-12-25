// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Properties > Source Channels: how much of each channel of a clip's file goes to the track's left
//! and right, for files of more than two channels. The rules are the app's own
//! (`channel_rules.rs`), and so are the edits.

use egui::vec2;
use serde_json::{json, Value};

use crate::channel_rules::{channel_labels, mix_of, preset_for, presets, Send};
use crate::form::{Face, Form};
use crate::multitrack::DemoClip;
use crate::shell::View;
use crate::theme::*;

fn doc_of(mix: &[Send]) -> Value {
    let one = |s: &Send| json!({ "left": s.left, "right": s.right });
    json!({ "sends": mix.iter().map(one).collect::<Vec<_>>() })
}

/// What a clip plays its file's channels with now.
fn own_mix(c: &DemoClip, n: usize) -> Vec<Send> {
    let send = |s: &(f64, f64)| Send {
        left: s.0,
        right: s.1,
    };
    let own: Option<Vec<Send>> = c.more.mix.as_ref().map(|m| m.iter().map(send).collect());
    mix_of(own.as_deref(), n)
}

fn percent(v: f64) -> String {
    let v = (v * 1000.0).round() / 10.0;
    format!("{v}")
}

impl View {
    fn channels_of(&self, c: &DemoClip) -> usize {
        let file = c.media.and_then(|m| self.media.get(m)?.as_ref());
        file.map_or(0, |w| w.channels)
    }

    /// The picked clips and how many channels the first one's file has, when any has more than two.
    fn many_channels(&self) -> Option<(Vec<(usize, usize)>, usize)> {
        let mut at = self.chosen_clips();
        let first = self.selected_clip?;
        at.sort_by_key(|c| *c != first);
        let clip = |c: &(usize, usize)| self.tracks.get(c.0)?.clips.get(c.1);
        let of = |c: &(usize, usize)| clip(c).map_or(0, |k| self.channels_of(k));
        let any = at.iter().any(|c| of(c) > 2);
        let n = of(at.first()?);
        any.then_some((at, n))
    }

    pub(crate) fn source_section(&self, f: &mut Form, open: bool) {
        let Some((at, n)) = self.many_channels() else {
            return;
        };
        let state = format!("{n} channels");
        f.head("Source Channels", &state, open, "section:channels");
        if !open {
            return;
        }
        if n == 0 {
            f.note("The clip's file is missing.");
            return;
        }
        let clips: Vec<&DemoClip> = at.iter().map(|c| &self.tracks[c.0].clips[c.1]).collect();
        if clips.iter().any(|c| self.channels_of(c) != n) {
            f.note("The selected clips' files have different channels. Select clips of one kind to set their Source Channels.");
            return;
        }
        let mix = own_mix(clips[0], n);
        let s = if n == 1 { "" } else { "s" };
        f.note(&format!("{n} channel{s}. How much of each goes to the track's left and right. Negative flips polarity."));
        f.gap(6.0);
        let b = f.at(0.0, 60.0, 22.0);
        f.text(b, "Preset", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let b = f.at(66.0, f.width() - 66.0, 22.0);
        let now = preset_for(&mix, n);
        let all = presets(n);
        let shown = all.iter().find(|p| Some(&p.id) == now.as_ref());
        f.pick(
            b,
            shown.map_or("Custom", |p| p.label.as_str()),
            true,
            "list:mixes",
        );
        f.gap(28.0);
        let wide = ((f.width() - 48.0 - 26.0) / 2.0).max(30.0);
        for (name, x) in [("Left", 48.0), ("Right", 48.0 + wide)] {
            let b = f.at(x, wide, 14.0);
            f.text(b, name, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
        }
        f.gap(16.0);
        for (k, name) in channel_labels(n).iter().enumerate() {
            let s = mix[k];
            let b = f.at(0.0, 46.0, 20.0);
            f.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            for (x, side, v) in [(48.0, "left", s.left), (48.0 + wide, "right", s.right)] {
                let b = f.at(x, wide - 4.0, 20.0);
                f.field(b, &percent(v), &format!("number:send:{k}:{side}"));
                let mut bar = f.at(x, (wide - 4.0) * v.abs() as f32, 2.0);
                bar = bar.translate(vec2(0.0, 18.0));
                f.fill(bar, if v < 0.0 { DANGER } else { ACCENT });
            }
            let b = f.at(f.width() - 22.0, 22.0, 20.0);
            let on = s.left < 0.0 || s.right < 0.0;
            f.icon(
                b,
                "polarity",
                if on { ACCENT } else { TEXT_DIM },
                &format!("mix:flip:{k}"),
            );
            f.gap(24.0);
        }
        let custom = clips.iter().any(|c| c.more.mix.is_some());
        let b = f.at(0.0, 60.0, 22.0);
        f.button(b, "Reset", custom, "mix:reset");
        f.gap(28.0);
    }

    pub(crate) fn mix_rows(&self) -> Vec<(String, String)> {
        let n = self.many_channels().map_or(0, |m| m.1);
        let row = |p: crate::channel_rules::MixPreset| (p.label, format!("mix:preset:{}", p.id));
        presets(n).into_iter().map(row).collect()
    }

    fn set_mix(&mut self, label: String, mix: Option<Vec<Send>>) {
        let Some((at, _)) = self.many_channels() else {
            return;
        };
        let keep = at.clone();
        self.run_ops_said(crate::fx_line::kept(label), "", |s, _| {
            let ids = at.iter().filter_map(|c| View::clip_id(s, *c));
            let change = |id: String| match &mix {
                Some(m) => json!({ "id": id, "channel_mix": doc_of(m) }),
                None => json!({ "id": id, "clear_channel_mix": true }),
            };
            let changes: Vec<Value> = ids.map(change).collect();
            Ok(vec![json!({ "op": "set_clips", "changes": changes })])
        });
        self.choose_clips(&keep);
    }

    fn mix_now(&self) -> Option<(Vec<Send>, usize)> {
        let (at, n) = self.many_channels()?;
        let c = &self.tracks[at[0].0].clips[at[0].1];
        Some((own_mix(c, n), n))
    }

    /// "preset:ID", "flip:CHANNEL" or "reset".
    pub(crate) fn mix_act(&mut self, act: &str) {
        let Some((mut mix, n)) = self.mix_now() else {
            return;
        };
        match act.split_once(':') {
            Some(("preset", id)) => {
                if let Some(p) = presets(n).into_iter().find(|p| p.id == id) {
                    let label = format!("Source Channels: {}", p.label);
                    self.set_mix(label, (id != "default").then_some(p.mix));
                }
            }
            Some(("flip", k)) => {
                if let Some(s) = k.parse().ok().and_then(|k: usize| mix.get_mut(k)) {
                    (s.left, s.right) = (-s.left, -s.right);
                    self.set_mix("Source Channels".into(), Some(mix));
                }
            }
            _ => self.set_mix("Source Channels: Reset".into(), None),
        }
    }

    /// A percentage typed for "CHANNEL:left" or "CHANNEL:right".
    pub(crate) fn mix_typed(&mut self, of: &str, now: &str) {
        let v = now.trim().trim_end_matches('%').trim().parse::<f64>();
        let (Ok(v), Some((k, side)), Some((mut mix, _))) = (v, of.split_once(':'), self.mix_now())
        else {
            return;
        };
        let v = v.clamp(-100.0, 100.0) / 100.0;
        if let Some(s) = k.parse().ok().and_then(|k: usize| mix.get_mut(k)) {
            match side {
                "left" => s.left = v,
                _ => s.right = v,
            }
            self.set_mix("Source Channels".into(), Some(mix));
        }
    }
}
