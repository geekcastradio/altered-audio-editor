// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Audio FX and Sound Types panels: a few plain choices that write ordinary Voice Chain
//! effects, on the selected clip, the selected track or the open file. The choices and the effects
//! they stand for are the app's own (`audio_looks`, `sound_types`). Also the open file's own Voice
//! Chain, and applying it.

use crate::audio_looks as looks;
use crate::chain_json::{from_json, to_json};
use crate::form::{Face, Form};
use crate::multitrack::{Levels, Slot, WAVE};
use crate::shell::{Scene, View};
use crate::sound_types as types;
use crate::theme::*;
use serde_json::{json, Value};

const STRENGTHS: [&str; 4] = ["Off", "Light", "Medium", "Strong"];
/// What each strength of each look means, beside its name.
const HINTS: [[&str; 3]; 4] = [
    ["6 dB", "10 dB", "14 dB"],
    ["Gentle", "Medium", "Firm"],
    ["Subtle", "Medium", "Bright"],
    ["-6 dB ceiling", "-3 dB ceiling", "-1.5 dB ceiling"],
];
const MAX_SLOTS: usize = 16;

/// Choices not put in the chain yet (Auto is off), and whether Auto is off for each panel.
#[derive(Clone, Debug, Default)]
pub struct Looks {
    pub fx: Option<(String, Value)>,
    pub sound: Option<(String, types::Setup)>,
    pub fx_by_hand: bool,
    pub sound_by_hand: bool,
    pub changed: bool,
}

/// What the choices go on.
pub struct Aim {
    pub track: usize,
    pub clip: Option<usize>,
    pub name: String,
    /// The clip's audio type, when it has one.
    pub kind: Option<&'static str>,
    pub slots: Vec<Slot>,
}

impl Aim {
    fn key(&self) -> String {
        format!("{}/{:?}", self.track, self.clip)
    }
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// What a change by the Sound Types panel is called in the history.
fn sound_label(kind: &str) -> &'static str {
    let info = types::type_info(kind);
    let name = info.as_ref().and_then(|i| i["label"].as_str());
    crate::fx_line::kept(format!("Sound Types: {}", name.unwrap_or("Dialogue")))
}

impl View {
    /// The open file's Voice Chain.
    pub fn wave_chain_now(&self) -> &(Vec<Slot>, Levels) {
        self.shown_file()
            .and_then(|i| self.files.get(i))
            .map_or(&self.wave_chain, |f| &f.chain)
    }

    pub(crate) fn wave_chain_mut(&mut self) -> &mut (Vec<Slot>, Levels) {
        match self.shown_file().and_then(|i| self.files.get_mut(i)) {
            Some(f) => &mut f.chain,
            None => &mut self.wave_chain,
        }
    }

    /// What the two panels work on: the open file, one selected clip, or the selected track.
    pub fn looks_aim(&self) -> Option<Aim> {
        if self.scene == Scene::Waveform {
            return Some(Aim {
                track: WAVE,
                clip: None,
                name: "the open file (preview)".into(),
                kind: None,
                slots: self.wave_chain_now().0.clone(),
            });
        }
        if !matches!(self.scene, Scene::Multitrack | Scene::Mixer) {
            return None;
        }
        if let [(i, j)] = self.chosen_clips()[..] {
            use crate::multitrack::ClipKind;
            let c = &self.tracks[i].clips[j];
            return Some(Aim {
                track: i,
                clip: Some(j),
                name: c.name.clone(),
                kind: match c.kind {
                    ClipKind::None => None,
                    ClipKind::Dialogue => Some("dialogue"),
                    ClipKind::Music => Some("music"),
                    ClipKind::Sfx => Some("sfx"),
                    ClipKind::Ambience => Some("ambience"),
                },
                slots: c.chain.clone(),
            });
        }
        let i = self.selected_track?;
        let t = self.tracks.get(i)?;
        Some(Aim {
            track: i,
            clip: None,
            name: t.name.clone(),
            kind: None,
            slots: t.chain.clone(),
        })
    }

    /// Puts a chain where the panels aim, whichever tab the Voice Chain panel shows.
    fn put_chain(&mut self, label: &'static str, aim: &Aim, next: &Value) {
        let (slots, _) = from_json(next, &aim.slots);
        let was = self.clip_scope;
        self.clip_scope = aim.clip.is_some();
        self.set_chain_as(label, aim.track, slots);
        self.clip_scope = was;
    }

    fn fx_now(&self, aim: &Aim) -> Value {
        match &self.looks.fx {
            Some((k, v)) if *k == aim.key() => v.clone(),
            _ => looks::read_looks(Some(&to_json(&aim.slots, Levels::default()))),
        }
    }

    pub(crate) fn fx_form(&self, f: &mut Form) {
        let Some(aim) = self.looks_aim() else {
            f.y += 2.0;
            for l in [
                "Select a track or a clip, or open a file in the",
                "Waveform editor, to shape a voice.",
            ] {
                let b = f.at(-3.0, f.width() + 6.0, 18.0);
                f.text(b, l, FONT_SIZE, TEXT_DIM, Face::Plain);
                f.gap(18.0);
            }
            return;
        };
        let b = f.at(0.0, f.width(), 17.0);
        f.text(b, "DIALOGUE", 10.0, TEXT_FAINT, Face::Plain);
        f.gap(15.0);
        let b = f.at(0.0, f.width(), 17.0);
        f.text(b, &aim.name, FONT_SIZE, TEXT, Face::Strong);
        f.gap(24.0);
        if let Some(k) = aim.kind.filter(|k| *k != "dialogue") {
            f.note(&format!("This clip is marked as {k}. These looks are made for voices. Change it with Clip > Audio Type, or use Loudness Match to set its level."));
            f.gap(6.0);
        }
        let saved = looks::read_looks(Some(&to_json(&aim.slots, Levels::default())));
        let now = self.fx_now(&aim);
        for (g, (id, label)) in looks::LOOKS.iter().enumerate() {
            let s = now[*id].as_u64().unwrap_or(0) as usize;
            let b = f.at(0.0, f.width(), 20.0);
            f.text(b, label, FONT_SIZE, TEXT, Face::Strong);
            if s > 0 {
                f.text_right(
                    b,
                    HINTS[g][s.min(3) - 1],
                    FONT_SIZE_SMALL,
                    TEXT_FAINT,
                    Face::Plain,
                );
            }
            f.gap(22.0);
            f.choices(&STRENGTHS, s, 20.0, |k| format!("look:{id}/{k}"));
            f.gap(27.0);
        }
        f.gap(50.0);
        let any = looks::LOOKS
            .iter()
            .any(|(id, _)| saved[*id].as_u64().unwrap_or(0) > 0);
        self.looks_footer(f, self.looks.fx_by_hand, now != saved, any);
    }

    /// Auto, the Apply button when it is off, and Remove.
    fn looks_footer(&self, f: &mut Form, by_hand: bool, changed: bool, any: bool) {
        let b = f.at(2.0, 46.0, 17.0);
        f.tick(b, !by_hand, "Auto", "auto:");
        let mut x = 51.0;
        if by_hand {
            let label = if self.scene == Scene::Waveform {
                "Preview"
            } else {
                "Apply"
            };
            let b = f.at(x, 62.0, 20.0);
            f.button(b, label, changed, "apply:");
            x += 66.0;
        }
        let b = f.at(x, 67.0, 20.0);
        f.button(b, "Remove", any, "remove:");
        f.gap(24.0);
    }

    pub(crate) fn fx_act(&mut self, what: &str, rest: &str) {
        let Some(aim) = self.looks_aim() else { return };
        match what {
            "look" => {
                let Some((id, k)) = rest.split_once('/') else {
                    return;
                };
                let mut next = self.fx_now(&aim);
                next[id] = json!(k.parse::<u64>().unwrap_or(0));
                self.looks.fx = Some((aim.key(), next));
                if !self.looks.fx_by_hand {
                    self.apply_fx(&aim);
                }
            }
            "auto" => {
                self.looks.fx_by_hand = !self.looks.fx_by_hand;
                self.looks.changed = true;
                if !self.looks.fx_by_hand && self.looks.fx.is_some() {
                    self.apply_fx(&aim);
                }
            }
            "apply" => self.apply_fx(&aim),
            _ => {
                self.looks.fx = None;
                let next = looks::without_looks(&to_json(&aim.slots, Levels::default()));
                self.put_chain("Audio FX", &aim, &next);
            }
        }
    }

    fn apply_fx(&mut self, aim: &Aim) {
        let now = self.fx_now(aim);
        self.looks.fx = None;
        match looks::with_looks(
            &to_json(&aim.slots, Levels::default()),
            &now,
            &mut new_id,
            MAX_SLOTS,
        ) {
            Some(next) => self.put_chain("Audio FX", aim, &next),
            None => self.say_full(),
        }
    }

    fn say_full(&mut self) {
        self.chosen = Some("That Voice Chain is full: it holds 16 effects.".into());
    }

    fn sound_now(&self, aim: &Aim) -> Option<types::Setup> {
        if let Some((k, s)) = &self.looks.sound {
            if *k == aim.key() {
                return Some(s.clone());
            }
        }
        types::read_setup(Some(&to_json(&aim.slots, Levels::default()))).or_else(|| {
            let kind = aim.kind.unwrap_or("dialogue");
            let first = types::type_info(kind)?["presets"][0]["id"].as_str()?;
            types::preset_setup(kind, first)
        })
    }

    pub(crate) fn sound_form(&self, f: &mut Form) {
        let Some(aim) = self.looks_aim() else {
            f.empty("Select a track or a clip, or open a file in the Waveform editor, to shape its sound.");
            return;
        };
        let Some(now) = self.sound_now(&aim) else {
            return;
        };
        let b = f.at(0.0, f.width(), 17.0);
        f.text(b, &aim.name, FONT_SIZE, TEXT, Face::Strong);
        f.gap(24.0);
        let all = types::types();
        let names: Vec<&str> = all.iter().filter_map(|t| t["label"].as_str()).collect();
        let at = all.iter().position(|t| t["id"] == now.kind.as_str());
        f.choices(&names, at.unwrap_or(0), 20.0, |k| {
            format!("kind:{}", all[k]["id"].as_str().unwrap_or(""))
        });
        f.gap(28.0);
        let Some(info) = types::type_info(&now.kind) else {
            return;
        };
        let chain = to_json(&aim.slots, Levels::default());
        let saved = types::read_setup(Some(&chain));
        let custom = types::is_custom(Some(&chain), saved.as_ref());
        let b = f.at(0.0, 56.0, 22.0);
        f.text(b, "Preset", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let preset = info["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == now.preset.as_str())
            .and_then(|p| p["label"].as_str())
            .unwrap_or("(Custom)");
        let b = f.at(60.0, f.width() - 60.0, 22.0);
        f.pick(b, preset, true, "list:presets");
        f.gap(30.0);
        if custom && self.looks.sound.is_none() {
            f.note("These effects were changed in the Voice Chain. Changing anything here rebuilds them from the settings below.");
            f.gap(6.0);
        }
        for s in info["sections"].as_array().into_iter().flatten() {
            let id = s["id"].as_str().unwrap_or("");
            let b = f.at(0.0, f.width(), 17.0);
            let on = now.sections.iter().any(|x| x == id);
            f.tick(
                b,
                on,
                s["label"].as_str().unwrap_or(id),
                &format!("part:{id}"),
            );
            f.gap(22.0);
        }
        f.gap(4.0);
        let b = f.at(0.0, 56.0, 20.0);
        f.text(b, "Amount", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let b = f.at(60.0, f.width() - 100.0, 20.0);
        f.slide(b, (now.amount / 100.0) as f32, "amount:");
        let b = f.at(f.width() - 36.0, 36.0, 20.0);
        f.text_right(
            b,
            &format!("{:.0}%", now.amount),
            FONT_SIZE_SMALL,
            TEXT,
            Face::Number,
        );
        f.gap(30.0);
        let changed = self.looks.sound.as_ref().is_some_and(|s| s.0 == aim.key());
        self.looks_footer(f, self.looks.sound_by_hand, changed, saved.is_some());
    }

    pub(crate) fn sound_presets(&self) -> Vec<(String, String)> {
        let kind = self
            .looks_aim()
            .and_then(|a| self.sound_now(&a))
            .map_or_else(String::new, |s| s.kind);
        types::type_info(&kind)
            .and_then(|i| i["presets"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|p| {
                Some((
                    p["label"].as_str()?.to_string(),
                    format!("preset:{}", p["id"].as_str()?),
                ))
            })
            .collect()
    }

    /// `share` is how far along the thing pressed the press was.
    pub(crate) fn sound_act(&mut self, what: &str, rest: &str, share: f32) {
        let Some(aim) = self.looks_aim() else { return };
        let Some(mut now) = self.sound_now(&aim) else {
            return;
        };
        match what {
            "kind" => {
                let first = types::type_info(rest)
                    .and_then(|i| i["presets"][0]["id"].as_str())
                    .unwrap_or("");
                let Some(s) = types::preset_setup(rest, first) else {
                    return;
                };
                now = s;
            }
            "preset" => {
                let Some(s) = types::preset_setup(&now.kind, rest) else {
                    return;
                };
                now = s;
            }
            "part" => {
                now.preset = "custom".into();
                if now.sections.iter().any(|s| s == rest) {
                    now.sections.retain(|s| s != rest);
                } else {
                    now.sections.push(rest.to_string());
                }
            }
            "amount" => now.amount = f64::from((share * 100.0).round()),
            "auto" => {
                self.looks.sound_by_hand = !self.looks.sound_by_hand;
                self.looks.changed = true;
                if self.looks.sound_by_hand || self.looks.sound.is_none() {
                    return;
                }
                self.apply_sound(&aim, &now);
                return;
            }
            "apply" => {
                self.apply_sound(&aim, &now);
                return;
            }
            _ => {
                self.looks.sound = None;
                let next = types::without_setup(&to_json(&aim.slots, Levels::default()));
                self.put_chain(sound_label(&now.kind), &aim, &next);
                return;
            }
        }
        if self.looks.sound_by_hand {
            self.looks.sound = Some((aim.key(), now));
        } else {
            self.apply_sound(&aim, &now);
        }
    }

    fn apply_sound(&mut self, aim: &Aim, now: &types::Setup) {
        self.looks.sound = None;
        let chain = to_json(&aim.slots, Levels::default());
        let next = if now.sections.is_empty() {
            Some(types::without_setup(&chain))
        } else {
            types::with_setup(&chain, now, &mut new_id, MAX_SLOTS)
        };
        match next {
            Some(next) => self.put_chain(sound_label(&now.kind), aim, &next),
            None => self.say_full(),
        }
    }

    /// Writes the open file's Voice Chain into the selection, or the whole file without one, and
    /// clears the preview. One undo step.
    pub fn apply_wave_chain(&mut self) {
        #[cfg(all(feature = "media", not(test)))]
        self.capture_plugins();
        let (slots, levels) = self.wave_chain_now().clone();
        if slots.is_empty() {
            self.chosen = Some("Put an effect in the Voice Chain first".into());
            return;
        }
        let label = if self.selection.is_some() {
            "Apply Voice Chain to Selection"
        } else {
            "Apply Voice Chain"
        };
        if self.bake_chain(label, slots, levels) {
            // A long file is still being worked on: cancelled, it keeps its chain.
            #[cfg(all(feature = "media", not(test)))]
            if self.working_beside() {
                self.chain_waits = true;
                return;
            }
            self.chain_applied(label);
        } else {
            self.chosen = Some("There is no audio to apply it to".into());
        }
    }

    /// The open file has its Voice Chain written into it.
    pub(crate) fn chain_applied(&mut self, label: &str) {
        self.clear_wave_chain();
        self.chosen = Some(format!("{label}: done. Undo takes it back."));
    }

    /// Empties the open file's Voice Chain, once it is in the file.
    pub(crate) fn clear_wave_chain(&mut self) {
        *self.wave_chain_mut() = Default::default();
        self.preset_of.remove(&WAVE);
        self.chain_slot = None;
    }
}
