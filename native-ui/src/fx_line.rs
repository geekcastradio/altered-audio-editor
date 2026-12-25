// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The line on a clip that moves a setting of one of its own effects: which setting shows, its
//! range, and the small menu on a clip's title bar that picks it. The same rules as the web page.

use egui::{vec2, Pos2, Rect};
use serde_json::Value;

use crate::envelope::EnvRange;
use crate::multitrack::{DemoClip, FxLine};
use crate::shell::View;

/// The id of the menu's list.
pub(crate) const ID: &str = "clip-lines";

/// The effect setting whose line shows on a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub slot: uuid::Uuid,
    pub param: String,
    /// The effect's name and the control's.
    pub name: String,
    pub unit: String,
    pub range: EnvRange,
    /// Where the line sits while it has no points: the control's own setting.
    pub rest: f64,
    /// Holds each value until the next point: the chain's power.
    pub steps: bool,
}

impl Shown {
    pub fn is(&self, l: &FxLine) -> bool {
        l.slot == self.slot && l.param == self.param
    }
}

/// The settings of an effect that can move over time.
fn settings(info: &Value) -> impl Iterator<Item = &Value> {
    let all = info["params"].as_array().map_or(&[][..], Vec::as_slice);
    all.iter()
        .filter(|p| p["hidden"] != true && p["retimes"] != true)
}

/// Every effect setting of the clip's chain that can move, in order, with its effect's place.
pub fn choices(k: &DemoClip) -> Vec<(usize, Shown)> {
    let all = crate::auto_rows::catalog();
    let mut out = Vec::new();
    for (n, s) in k.chain.iter().enumerate() {
        let Some(info) = all.iter().find(|e| e["id"] == s.effect.as_str()) else {
            continue;
        };
        for p in settings(info) {
            let text = |v: &Value| v.as_str().unwrap_or("").to_string();
            let key = text(&p["key"]);
            let step = p["step"].as_f64().filter(|s| *s > 0.0).unwrap_or(0.01);
            let usual = p["default"].as_f64().unwrap_or(0.0);
            out.push((
                n,
                Shown {
                    slot: s.id.0,
                    name: format!("{} {}", text(&info["name"]), text(&p["name"])),
                    unit: text(&p["unit"]),
                    range: EnvRange {
                        top: p["max"].as_f64().unwrap_or(1.0),
                        bottom: p["min"].as_f64().unwrap_or(0.0),
                        step,
                    },
                    rest: s.params.get(&key).copied().unwrap_or(usual),
                    steps: false,
                    param: key,
                },
            ));
        }
    }
    out
}

/// A setting of the clip's whole Voice Chain: its gains, mix or power.
fn chain_line(k: &DemoClip, param: &str) -> Option<Shown> {
    let info = crate::auto_lanes::chain_info();
    let p = info["params"]
        .as_array()?
        .iter()
        .find(|p| p["key"] == param)?;
    let l = &k.levels;
    Some(Shown {
        slot: uuid::Uuid::nil(),
        param: param.to_string(),
        name: format!("Chain {}", p["name"].as_str()?),
        unit: p["unit"].as_str()?.to_string(),
        range: EnvRange {
            top: p["max"].as_f64()?,
            bottom: p["min"].as_f64()?,
            step: p["step"].as_f64()?,
        },
        rest: match param {
            "input_gain" => f64::from(l.input_db),
            "output_gain" => f64::from(l.output_db),
            "mix" => f64::from(l.mix) * 100.0,
            _ => f64::from(u8::from(l.on)),
        },
        steps: param == "power",
    })
}

/// What a picked chain line is kept under: the clip itself, since the chain has no slot of its own.
fn own_key(k: &DemoClip) -> Option<uuid::Uuid> {
    k.more.id.parse().ok()
}

impl crate::auto_rows::Look {
    /// The effect setting that shows on `k`: the one picked for it, or the first that moves.
    pub fn fx_line(&self, k: &DemoClip, on: bool) -> Option<Shown> {
        if !on {
            return None;
        }
        let own = own_key(k).and_then(|id| self.fx_lanes.get(&id));
        if let Some(param) = own {
            return chain_line(k, param);
        }
        let picked = k
            .chain
            .iter()
            .find_map(|s| Some((s.id.0, self.fx_lanes.get(&s.id.0)?.clone())));
        let first = || {
            let l = k.more.fx.iter().find(|l| !l.points.is_empty())?;
            Some((l.slot, l.param.clone()))
        };
        let (slot, param) = picked.or_else(first)?;
        if slot.is_nil() {
            return chain_line(k, &param);
        }
        choices(k)
            .into_iter()
            .map(|(_, s)| s)
            .find(|s| s.slot == slot && s.param == param)
    }
}

/// `label` for as long as the program runs. The same words are kept once.
pub(crate) fn kept(label: String) -> &'static str {
    static ALL: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut all) = ALL.lock() else {
        return "Move Points";
    };
    if let Some(l) = all.iter().find(|l| **l == label) {
        return l;
    }
    let l: &'static str = label.leak();
    all.push(l);
    l
}

fn marked(on: bool, label: &str) -> String {
    format!("{}{label}", if on { "\u{2713} " } else { "" })
}

impl View {
    /// The button went down at `at`: true when it was on a clip's small menu of lines.
    pub(crate) fn chip_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some((i, j, chip)) = self.chip_under(w, h, at) else {
            return false;
        };
        self.selected_track = Some(i);
        self.selected_clip = Some((i, j));
        let c = self.choices;
        let mut rows = vec![
            (marked(c.volume, "Volume"), "volume".into()),
            (marked(c.pan, "Pan"), "pan".into()),
            (marked(c.fx, "Effect Setting..."), "settings".into()),
            ("Add or Remove Effects".into(), "chain".into()),
        ];
        let now = self.picked_clip().and_then(|k| self.auto.fx_line(k, c.fx));
        for p in crate::auto_lanes::chain_info()["params"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let key = p["key"].as_str().unwrap_or_default();
            let on = now
                .as_ref()
                .is_some_and(|n| n.slot.is_nil() && n.param == key);
            let label = format!("Chain {}", p["name"].as_str().unwrap_or_default());
            rows.push((marked(on, &label), format!("own:{key}")));
        }
        let from = Rect::from_min_size(chip.min, vec2(190.0, chip.height()));
        self.small.list = Some((ID, from, rows));
        true
    }

    /// The effects of the picked clip, or the settings of one of them.
    fn settings_list(&mut self, only: Option<usize>, from: Rect) {
        let Some(k) = self.picked_clip() else {
            return;
        };
        let all = choices(k);
        let Some((first, _)) = all.first() else {
            self.chosen = Some("Add an effect to this clip's Voice Chain first".into());
            return;
        };
        let several = all.iter().any(|(n, _)| n != first);
        let now = self.auto.fx_line(k, self.choices.fx);
        let mut rows = vec![(
            marked(!self.choices.fx, "Hide Effect Envelopes"),
            "hide".to_string(),
        )];
        match only {
            // A long chain has more settings than fit on a screen, so its effects come first.
            None if several => {
                for (n, s) in k.chain.iter().enumerate() {
                    if all.iter().any(|(m, _)| *m == n) {
                        let on = now.as_ref().is_some_and(|o| o.slot == s.id.0);
                        let name = effect(&s.effect);
                        rows.push((
                            format!("{}...", marked(on, &format!("{}. {name}", n + 1))),
                            format!("of:{n}"),
                        ));
                    }
                }
            }
            _ => {
                for (at, (n, s)) in all.iter().enumerate() {
                    if only.is_none_or(|o| o == *n) {
                        rows.push((
                            marked(now.as_ref() == Some(s), &s.name),
                            format!("pick:{at}"),
                        ));
                    }
                }
            }
        }
        self.small.list = Some((ID, from, rows));
    }

    fn picked_clip(&self) -> Option<&DemoClip> {
        let (i, j) = self.selected_clip?;
        self.tracks.get(i)?.clips.get(j)
    }

    /// A row of the menu of lines was picked.
    pub(crate) fn chip_act(&mut self, act: &str, w: f32, h: f32) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let n = rest.parse::<usize>().ok();
        let from = self.chip_box_of(w, h).unwrap_or(Rect::ZERO);
        match what {
            "volume" => self.choose("View > Envelopes > Clip Volume", w, h),
            "pan" => self.choose("View > Envelopes > Clip Pan", w, h),
            "chain" => self.dock.show("voice-chain"),
            "settings" => self.settings_list(None, from),
            "of" => self.settings_list(n, from),
            "hide" => self.choices.fx = false,
            "point" => {
                self.delete_point();
            }
            "reset" => self.reset_line(),
            "clip" => {
                if let Some(at) = self.last_at {
                    self.open_context("clip", at);
                }
            }
            "pick" => {
                let Some(k) = self.picked_clip() else {
                    return;
                };
                let mut slots: Vec<_> = k.chain.iter().map(|s| s.id.0).collect();
                slots.extend(own_key(k));
                let Some((_, s)) = n.and_then(|n| choices(k).into_iter().nth(n)) else {
                    return;
                };
                self.auto.fx_lanes.retain(|id, _| !slots.contains(id));
                self.auto.fx_lanes.insert(s.slot, s.param);
                self.choices.fx = true;
            }
            "own" => {
                let Some((i, j)) = self.selected_clip else {
                    return;
                };
                let Some(k) = self.tracks.get_mut(i).and_then(|t| t.clips.get_mut(j)) else {
                    return;
                };
                let id = crate::marker_clips::name_clip(k);
                if let Ok(id) = id.parse() {
                    self.auto.fx_lanes.insert(id, rest.to_string());
                }
                self.choices.fx = true;
            }
            _ => {}
        }
    }
}

/// An effect's name, or its id when it is not here.
fn effect(id: &str) -> String {
    let all = crate::auto_rows::catalog();
    let info = all.iter().find(|e| e["id"] == id);
    info.and_then(|e| e["name"].as_str())
        .unwrap_or(id)
        .to_string()
}
